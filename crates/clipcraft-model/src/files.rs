//! Copied files (#221): the paths a file manager put on the clipboard, and how they are told
//! apart and shown.
//!
//! Only text is looked at here: a path is never opened, listed or tested for existence. What a
//! path names is the app's business, and it asks the system only when the person acts (Reveal,
//! Check, Paste). Paths come from any system and are read the same way on every one, so a
//! Windows path copied on Windows is shown right by a test on Linux: a path is Windows' (drive
//! letter or `\\`) or POSIX', never both.

/// The most files one copy keeps. A copy of more is not saved at all, not cut short: pasting
/// back a part of what was copied would look like success.
pub const MAX_FILES: usize = 1000;

/// The longest path kept, in bytes (Windows' extended limit is 32,767 UTF-16 units).
pub const MAX_PATH_BYTES: usize = 32_768;

/// Is this a path of Windows (`C:\x`, `C:/x`, `\\server\share`, `\\?\C:\x`)?
fn is_windows(path: &str) -> bool {
    let b = path.as_bytes();
    path.starts_with("\\\\")
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'\\' | b'/'))
}

/// Is `path` absolute, in the way of either system? A file manager copies only absolute paths.
pub fn is_absolute(path: &str) -> bool {
    path.starts_with('/') || is_windows(path)
}

/// The paths of one copy, made safe to keep: every path absolute, free of control characters
/// (a line break would split it in a text paste, a NUL would end it), not longer than
/// [`MAX_PATH_BYTES`], twice-listed ones once, in the order given. None when there is nothing,
/// when one path is not like that, or when there are more than [`MAX_FILES`]: the copy is then
/// not saved, never saved in part.
pub fn clean(paths: impl IntoIterator<Item = String>) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for p in paths {
        if p.len() > MAX_PATH_BYTES || !is_absolute(&p) || p.chars().any(char::is_control) {
            return None;
        }
        if !out.contains(&p) {
            out.push(p);
            if out.len() > MAX_FILES {
                return None;
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Where a path's name begins, and its folder: `(folder, name)`. A trailing separator is not
/// part of the name (`/a/b/` is `b` in `/a`), a root is its own name with no folder (`/`,
/// `C:\`), and a path with no separator at all is a name with no folder.
pub fn split(path: &str) -> (&str, &str) {
    let win = is_windows(path);
    let sep = |c: char| if win { c == '\\' || c == '/' } else { c == '/' };
    let trimmed = path.trim_end_matches(sep);
    if trimmed.is_empty() {
        // "/" (or "\\" and the like): a root.
        return ("", path);
    }
    if win && trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
        // "C:\": the drive.
        return ("", path);
    }
    match trimmed.rfind(sep) {
        None => ("", trimmed),
        Some(i) => {
            let name = &trimmed[i + 1..];
            let folder = &trimmed[..i];
            match folder {
                // "/name": the root is the folder; "C:\name": so is the drive's.
                "" => (&trimmed[..=i], name),
                f if win && f.len() == 2 && f.as_bytes()[1] == b':' => (&trimmed[..=i], name),
                f => (f, name),
            }
        }
    }
}

/// The name of the file or folder a path ends in.
pub fn name(path: &str) -> &str {
    split(path).1
}

/// What a row says of the copy: the name of the one file, or how many there are.
pub fn title(paths: &[String]) -> String {
    match paths {
        [one] => name(one).to_string(),
        _ => clipcraft_i18n::tn(paths.len(), "{} file", "{} files"),
    }
}

/// The folder every file is in, if it is one folder; None when they are in several (or when
/// there is no folder: a root).
pub fn common_folder(paths: &[String]) -> Option<&str> {
    let first = split(paths.first()?).0;
    (!first.is_empty() && paths.iter().all(|p| split(p).0 == first)).then_some(first)
}

/// What a row shows under its title: the folder, or that there are several.
pub fn folder_line(paths: &[String]) -> String {
    match common_folder(paths) {
        Some(f) => f.to_string(),
        None if paths.len() > 1 => clipcraft_i18n::t("Several folders").to_string(),
        None => String::new(),
    }
}

/// The paths as one text, one to a line: what "Copy path" and a paste where files are not
/// taken put down.
pub fn as_text(paths: &[String]) -> String {
    paths.join("\n")
}

/// What to put on the clipboard when a Files item is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Paste {
    /// The files that are still there, as a file list (the file manager copies them when it
    /// pastes); `missing` is how many of the item's files are not.
    Files { found: Vec<String>, missing: usize },
    /// None is there any more (or the system took no file list): their paths, as text, so a
    /// paste still puts something useful down.
    Text(String),
}

/// The payload of using `paths`, given what the system says about each one (`exists`; the
/// caller asks it only now, because the person used the item). Order is kept.
pub fn paste_payload(paths: &[String], mut exists: impl FnMut(&str) -> bool) -> Paste {
    let found: Vec<String> = paths.iter().filter(|p| exists(p)).cloned().collect();
    if found.is_empty() {
        return Paste::Text(as_text(paths));
    }
    Paste::Files {
        missing: paths.len() - found.len(),
        found,
    }
}

#[cfg(test)]
mod tests {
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
}
