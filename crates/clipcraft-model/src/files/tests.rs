use super::*;

fn v(p: &[&str]) -> Vec<String> {
    p.iter().map(|s| (*s).to_string()).collect()
}

/// What each system's file manager copies: absolute paths in its own shape.
#[test]
fn paths_of_every_system_are_kept() {
    for p in [
        "/Users/ana/Documents/My File.pdf", // macOS, a space
        "/home/ana/ü ñ/日本.txt",           // Linux, not ASCII
        "C:\\Users\\Ana\\Desktop\\a.txt",   // Windows
        "D:/data/b.txt",                    // Windows with slashes
        "\\\\server\\share\\dir\\c.txt",    // Windows, a network share
        "\\\\?\\C:\\very\\long\\path.txt",  // Windows, the extended form
        "/",
    ] {
        assert_eq!(clean([p.to_string()]), Some(v(&[p])), "{p}");
    }
}

/// A copy that is not whole is not kept in part.
#[test]
fn a_copy_that_is_not_all_paths_is_refused() {
    for bad in [
        "relative/path.txt",
        "./x",
        "~/x",
        "",
        "file:///tmp/x",
        "C:relative",
        "/a\nb",
        "/a\0b",
        "/a\r/b",
    ] {
        assert_eq!(clean(v(&["/ok", bad])), None, "{bad:?}");
    }
    assert_eq!(clean(Vec::new()), None);
    assert_eq!(clean([format!("/{}", "a".repeat(MAX_PATH_BYTES))]), None);
}

#[test]
fn a_path_listed_twice_is_kept_once_in_order() {
    assert_eq!(
        clean(v(&["/b", "/a", "/b", "/c", "/a"])),
        Some(v(&["/b", "/a", "/c"]))
    );
}

#[test]
fn too_many_files_are_refused_not_cut() {
    let many = |n: usize| (0..n).map(|i| format!("/f/{i}"));
    assert_eq!(clean(many(MAX_FILES)).map(|l| l.len()), Some(MAX_FILES));
    assert_eq!(clean(many(MAX_FILES + 1)), None);
    // Counted after twice-listed ones are dropped.
    assert!(clean(many(MAX_FILES).chain(many(MAX_FILES))).is_some());
}

/// Name and folder, whatever system the path is from and whatever system reads it.
#[test]
fn a_path_splits_into_folder_and_name_in_its_own_way() {
    for (path, folder, name) in [
        ("/Users/ana/a.txt", "/Users/ana", "a.txt"),
        ("/a.txt", "/", "a.txt"),
        ("/Users/ana/Docs/", "/Users/ana", "Docs"),
        ("/", "", "/"),
        // On POSIX a backslash is part of a name.
        ("/tmp/a\\b.txt", "/tmp", "a\\b.txt"),
        ("C:\\Users\\Ana\\a.txt", "C:\\Users\\Ana", "a.txt"),
        ("C:/Users/Ana/a.txt", "C:/Users/Ana", "a.txt"),
        ("C:\\a.txt", "C:\\", "a.txt"),
        ("C:\\", "", "C:\\"),
        ("C:\\Folder\\", "C:\\", "Folder"),
        ("\\\\srv\\share\\d\\a.txt", "\\\\srv\\share\\d", "a.txt"),
        ("\\\\?\\C:\\x\\a.txt", "\\\\?\\C:\\x", "a.txt"),
        ("plain", "", "plain"),
        ("", "", ""),
    ] {
        assert_eq!(split(path), (folder, name), "{path:?}");
        assert_eq!(super::name(path), name);
    }
}

#[test]
fn a_row_says_the_name_or_the_count_and_the_folder() {
    let one = v(&["/Users/ana/Report final.pdf"]);
    assert_eq!(title(&one), "Report final.pdf");
    assert_eq!(folder_line(&one), "/Users/ana");
    let same = v(&["/Users/ana/a", "/Users/ana/b", "/Users/ana/c"]);
    assert_eq!(title(&same), "3 files");
    assert_eq!(folder_line(&same), "/Users/ana");
    let apart = v(&["/Users/ana/a", "/tmp/b"]);
    assert_eq!(title(&apart), "2 files");
    assert_eq!(folder_line(&apart), "Several folders");
    // A root has no folder to name.
    assert_eq!(folder_line(&v(&["/"])), "");
    assert_eq!(common_folder(&[]), None);
    assert_eq!(as_text(&same), "/Users/ana/a\n/Users/ana/b\n/Users/ana/c");
}

/// Using an item pastes the files that are there, in order, and falls back to the paths as
/// text only when none is.
#[test]
fn a_paste_takes_the_files_that_are_still_there() {
    let all = v(&["/a/1", "/a/2", "/a/3"]);
    assert_eq!(
        paste_payload(&all, |_| true),
        Paste::Files {
            found: all.clone(),
            missing: 0
        }
    );
    assert_eq!(
        paste_payload(&all, |p| p != "/a/2"),
        Paste::Files {
            found: v(&["/a/1", "/a/3"]),
            missing: 1
        }
    );
    assert_eq!(
        paste_payload(&all, |_| false),
        Paste::Text("/a/1\n/a/2\n/a/3".into())
    );
    // Windows paths go through as written.
    let win = v(&["C:\\Users\\Ana\\a b.txt"]);
    assert_eq!(
        paste_payload(&win, |_| false),
        Paste::Text("C:\\Users\\Ana\\a b.txt".into())
    );
}

/// Whatever the text is, the functions answer and never split inside a character.
#[test]
fn any_text_splits_without_panicking() {
    for p in [
        "",
        "/",
        "//",
        "\\\\",
        "C:",
        "C:\\\\",
        "é/ü",
        "/é/",
        "\\\\?\\",
        "a/b/c/",
        "😀/😀",
    ] {
        let (f, n) = split(p);
        assert!(p.contains(f) && (p.contains(n) || n.is_empty()));
        let _ = (is_absolute(p), name(p), folder_line(&[p.to_string()]));
    }
}

// ------------------------------------------------------------------ kinds (#461)

#[test]
fn the_kind_comes_from_the_extension_in_any_case_on_any_system() {
    for (path, k) in [
        ("/Users/a/Report.PDF", FileKind::Pdf),
        ("C:\\Users\\a\\photo.JPeG", FileKind::Picture),
        ("/home/a/shot.png", FileKind::Picture),
        ("/a/notes.docx", FileKind::Document),
        ("/a/sheet.xlsx", FileKind::Spreadsheet),
        ("/a/deck.key", FileKind::Presentation),
        ("/a/backup.tar.gz", FileKind::Archive),
        ("/a/song.flac", FileKind::Audio),
        ("/a/clip.mov", FileKind::Video),
        ("/Applications/Safari.app", FileKind::App),
        ("/Applications/Safari.app/", FileKind::App),
        ("\\\\server\\share\\setup.exe", FileKind::App),
    ] {
        assert_eq!(kind(path), k, "{path}");
    }
}

#[test]
fn a_name_without_an_extension_is_other() {
    for path in [
        "/a/README",
        "/a/.bashrc",
        "/a/trailing.",
        "/a/folder/",
        "/",
        "C:\\",
    ] {
        assert_eq!(kind(path), FileKind::Other, "{path}");
    }
    assert_eq!(kind("/a/unknown.xyz"), FileKind::Other);
}

#[test]
fn only_pictures_and_pdfs_can_be_previewed() {
    assert!(FileKind::Picture.previewable() && FileKind::Pdf.previewable());
    assert!(!FileKind::Document.previewable() && !FileKind::App.previewable());
}

#[test]
fn a_common_kind_needs_every_path_to_agree() {
    assert_eq!(
        common_kind(&v(&["/a/x.pdf", "/b/y.PDF"])),
        Some(FileKind::Pdf)
    );
    assert_eq!(common_kind(&v(&["/a/x.pdf", "/b/y.png"])), None);
    assert_eq!(common_kind(&[]), None);
}
