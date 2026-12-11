use super::*;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cc-roots-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn folders_of_their_own_are_fine() {
    let base = scratch("fine");
    let (data, read, write) = (base.join("data"), base.join("read"), base.join("write"));
    for d in [&data, &read, &write] {
        std::fs::create_dir_all(d).unwrap();
    }
    let roots = check(&read, &write, &data).unwrap();
    assert_eq!(roots.read, read.canonicalize().unwrap());
    // The same folder may be both roots.
    assert!(check(&read, &read, &data).is_ok());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_root_that_overlaps_the_data_folder_is_refused_in_either_direction() {
    let base = scratch("overlap");
    let data = base.join("data");
    let inside = data.join("exports");
    let other = base.join("other");
    for d in [&data, &inside, &other] {
        std::fs::create_dir_all(d).unwrap();
    }
    // The data folder itself, inside it, and a folder that holds it.
    for bad in [&data, &inside, &base] {
        let e = check(bad, &other, &data).unwrap_err();
        assert!(
            matches!(
                e,
                RootError::OverlapsData {
                    flag: "--automation-read-root",
                    ..
                }
            ),
            "{bad:?}: {e}"
        );
        let e = check(&other, bad, &data).unwrap_err();
        assert!(
            matches!(
                e,
                RootError::OverlapsData {
                    flag: "--automation-write-root",
                    ..
                }
            ),
            "{bad:?}: {e}"
        );
    }
    // A name that only starts like the data folder's is another folder.
    let sibling = base.join("data-exports");
    std::fs::create_dir_all(&sibling).unwrap();
    assert!(check(&sibling, &other, &data).is_ok());
    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[test]
fn a_link_into_the_data_folder_does_not_hide_the_overlap() {
    let base = scratch("link");
    let data = base.join("data");
    let other = base.join("other");
    for d in [&data, &other] {
        std::fs::create_dir_all(d).unwrap();
    }
    let link = base.join("looks-harmless");
    std::os::unix::fs::symlink(&data, &link).unwrap();
    assert!(matches!(
        check(&link, &other, &data),
        Err(RootError::OverlapsData { .. })
    ));
    // And a data folder reached through a link is the same folder.
    let via = base.join("data-link");
    std::os::unix::fs::symlink(&data, &via).unwrap();
    assert!(matches!(
        check(&data, &other, &via),
        Err(RootError::OverlapsData { .. })
    ));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_root_that_is_not_a_folder_is_refused() {
    let base = scratch("missing");
    let data = base.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let file = base.join("a-file");
    std::fs::write(&file, b"x").unwrap();
    for bad in [base.join("nope"), file] {
        assert!(matches!(
            check(&bad, &base.join("data-ok"), &data),
            Err(RootError::NotAFolder { .. })
        ));
    }
    // A data folder that does not exist yet still counts.
    let later = base.join("later");
    assert!(matches!(
        check(&base, &base, &later),
        Err(RootError::OverlapsData { .. })
    ));
    let _ = std::fs::remove_dir_all(&base);
}

// ---- the client's roots (#358)

/// A `file:` URI for `p` as an MCP client writes it: `file:///a/b` on Unix and
/// `file:///C:/a/b` on Windows (no `\\?\` prefix, forward slashes).
fn uri(p: &Path) -> String {
    let s = p.display().to_string();
    if cfg!(windows) {
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/");
        format!("file:///{s}")
    } else {
        format!("file://{s}")
    }
}

#[test]
fn a_file_uri_is_a_local_path_and_nothing_else_is() {
    let p = |u: &str| file_uri_path(u, false);
    assert_eq!(p("file:///a/b"), Some(PathBuf::from("/a/b")));
    assert_eq!(p("FILE:///a/b"), Some(PathBuf::from("/a/b")));
    assert_eq!(p("file://localhost/a/b"), Some(PathBuf::from("/a/b")));
    assert_eq!(p("  file:///a  "), Some(PathBuf::from("/a")));
    // Escapes are decoded, as text.
    assert_eq!(
        p("file:///a%20b/%C3%A9"),
        Some(PathBuf::from("/a b/\u{e9}"))
    );
    // Not this computer, not a file, not a path.
    for no in [
        "file://server/share/x",
        "file://10.0.0.1/x",
        "http://localhost/a",
        "https://example.com/a",
        "ssh://host/a",
        "/just/a/path",
        "file:",
        "file://",
        "file:///a?x=1",
        "file:///a#frag",
        "file:///a%00b",
        "file:///a%zz",
        "file:///a%2",
        "file:///a%FF%FE",
        "file:///a\nb",
        "",
    ] {
        assert_eq!(p(no), None, "{no:?}");
    }
    assert_eq!(
        p(&format!("file:///{}", "a".repeat(MAX_ROOT_URI_CHARS))),
        None
    );
    // A drive on Windows: the slash before the letter is not part of the path.
    assert_eq!(
        file_uri_path("file:///C:/Users/me/p", true),
        Some(PathBuf::from("C:/Users/me/p"))
    );
    assert_eq!(
        file_uri_path("file:///C%3A/Users/me/p", true),
        Some(PathBuf::from("C:/Users/me/p"))
    );
    assert_eq!(
        file_uri_path("file:///C:/Users/me/p", false),
        Some(PathBuf::from("/C:/Users/me/p"))
    );
}

struct World {
    base: PathBuf,
    home: PathBuf,
    data: PathBuf,
    project: PathBuf,
}

/// A temporary home with a project in it, and a data folder beside the home.
fn world(name: &str) -> World {
    let base = scratch(name).canonicalize().unwrap();
    let (home, data) = (base.join("home"), base.join("data"));
    let project = home.join("work").join("project");
    for d in [&home, &data, &project] {
        std::fs::create_dir_all(d).unwrap();
    }
    World {
        base,
        home,
        data,
        project,
    }
}

#[test]
fn a_project_folder_in_the_home_folder_is_a_root() {
    let w = world("client-ok");
    let o = from_client(&[uri(&w.project)], &w.data, Some(&w.home));
    assert_eq!(o.refused, None);
    let set = o.roots.unwrap();
    assert_eq!(set.0.len(), 1);
    assert_eq!(set.0[0].read, w.project);
    assert_eq!(set.0[0].write, w.project);
    assert_eq!(set.0[0].data, w.data);
    // The same folder twice is one root; a second folder is another.
    let other = w.home.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let o = from_client(
        &[uri(&w.project), uri(&w.project), uri(&other)],
        &w.data,
        Some(&w.home),
    );
    assert_eq!(o.roots.unwrap().0.len(), 2);
    let _ = std::fs::remove_dir_all(&w.base);
}

#[test]
fn a_root_that_is_too_broad_is_refused_with_its_reason() {
    let w = world("client-broad");
    for broad in [
        // The home folder itself, a folder that holds it, and the top of the file system
        // (`/`, or a drive on Windows, where a bare `/` is no local path).
        w.home.clone(),
        w.base.clone(),
        PathBuf::from(if cfg!(windows) { r"C:\" } else { "/" }),
    ] {
        let o = from_client(&[uri(&broad)], &w.data, Some(&w.home));
        assert_eq!(o.roots, None, "{broad:?}");
        assert_eq!(o.refused, Some(RootRefusal::TooBroad), "{broad:?}");
    }
    // The folder above home is refused even when home is spelled through a link.
    #[cfg(unix)]
    {
        let via = w.base.join("home-link");
        std::os::unix::fs::symlink(&w.home, &via).unwrap();
        let o = from_client(&[uri(&via)], &w.data, Some(&w.home));
        assert_eq!(o.refused, Some(RootRefusal::TooBroad));
        // The top of a disk mounted in a folder (`/dev` is one on macOS and Linux), with or
        // without a known home.
        for home in [Some(w.home.as_path()), None] {
            let o = from_client(&["file:///dev".into()], &w.data, home);
            assert_eq!(o.refused, Some(RootRefusal::TooBroad));
        }
    }
    let _ = std::fs::remove_dir_all(&w.base);
}

/// A hidden folder as a root, or a root inside one, would undo the rule that nothing is
/// written in a hidden folder below a root (`.vscode/tasks.json` and the like).
#[test]
fn a_hidden_folder_or_one_inside_it_is_no_root() {
    let w = world("client-hidden");
    let vscode = w.project.join(".vscode");
    let inside = w.home.join(".config").join("app");
    for d in [&vscode, &inside] {
        std::fs::create_dir_all(d).unwrap();
        let o = from_client(&[uri(d)], &w.data, Some(&w.home));
        assert_eq!(
            (o.roots, o.refused),
            (None, Some(RootRefusal::Hidden)),
            "{d:?}"
        );
    }
    // A link with a plain name to a hidden folder is the hidden folder.
    #[cfg(unix)]
    {
        let link = w.home.join("plain");
        std::os::unix::fs::symlink(&vscode, &link).unwrap();
        let o = from_client(&[uri(&link)], &w.data, Some(&w.home));
        assert_eq!(o.refused, Some(RootRefusal::Hidden));
    }
    let _ = std::fs::remove_dir_all(&w.base);
}

/// A project under a hidden folder (a git worktree in `.claude/worktrees`) is a root when it
/// holds its own `.git`; a root that is itself hidden, or has no `.git` or a `.git` that is a
/// link, is not; and nothing below an accepted root is written in a hidden folder.
#[test]
fn a_project_under_a_hidden_folder_is_a_root_only_with_its_own_git() {
    let w = world("client-hidden-git");
    let tree = w.project.join(".claude").join("worktrees");
    let wt = tree.join("x");
    let bare = tree.join("bare");
    let no_git = w.home.join(".config").join("app");
    let app = w.home.join(".config").join("plain-app");
    for d in [&wt, &bare, &no_git, &app] {
        std::fs::create_dir_all(d).unwrap();
    }
    // A worktree has a `.git` file; a clone has a `.git` folder.
    std::fs::write(wt.join(".git"), b"gitdir: elsewhere\n").unwrap();
    std::fs::create_dir_all(app.join(".git")).unwrap();
    for d in [&wt, &app] {
        let o = from_client(&[uri(d)], &w.data, Some(&w.home));
        assert_eq!(o.refused, None, "{d:?}");
        assert!(o.roots.is_some(), "{d:?}");
    }
    // No `.git`: refused.
    for d in [&bare, &no_git] {
        let o = from_client(&[uri(d)], &w.data, Some(&w.home));
        assert_eq!(o.refused, Some(RootRefusal::Hidden), "{d:?}");
    }
    // A root that is hidden itself stays refused, `.git` or not.
    let dot = tree.join(".dot");
    std::fs::create_dir_all(dot.join(".git")).unwrap();
    let o = from_client(&[uri(&dot)], &w.data, Some(&w.home));
    assert_eq!(o.refused, Some(RootRefusal::Hidden));
    // A `.git` that is a link out of the root does not count.
    #[cfg(unix)]
    {
        let linked = tree.join("linked");
        std::fs::create_dir_all(&linked).unwrap();
        let outside = w.base.join("outside-git");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, linked.join(".git")).unwrap();
        let o = from_client(&[uri(&linked)], &w.data, Some(&w.home));
        assert_eq!(o.refused, Some(RootRefusal::Hidden));
    }
    // Below the accepted root, hidden folders are still not written in.
    let o = from_client(&[uri(&wt)], &w.data, Some(&w.home));
    let set = o.roots.unwrap();
    std::fs::create_dir_all(wt.join(".vscode")).unwrap();
    assert!(matches!(
        set.write_new_file(".vscode/x.json", b"x"),
        Err(FileError::HiddenFolder)
    ));
    let _ = std::fs::remove_dir_all(&w.base);
}

/// On Windows a network or device path is refused before the system is asked about it (that
/// would connect to the server), and a drive with no folder after it is no whole path.
#[cfg(windows)]
#[test]
fn a_network_or_device_root_is_not_local_on_windows() {
    let w = world("client-unc");
    for u in [
        "file:////server/share",
        "file://///server/share",
        "file:///%5C%5Cserver%5Cshare",
        "file:///%5C%5C.%5Cpipe%5Cx",
        "file:///%5C%5C%3F%5CUNC%5Cserver%5Cshare",
        "file:///C:",
        "file:///C:relative",
    ] {
        let o = from_client(&[u.to_string()], &w.data, Some(&w.home));
        assert_eq!(o.refused, Some(RootRefusal::NotLocal), "{u}");
    }
    let _ = std::fs::remove_dir_all(&w.base);
}

#[test]
fn a_root_of_the_data_folder_or_not_a_folder_or_not_local_is_refused() {
    let w = world("client-bad");
    let inside = w.data.join("exports");
    std::fs::create_dir_all(&inside).unwrap();
    let file = w.project.join("a-file");
    std::fs::write(&file, b"x").unwrap();
    // Data folders in the home folder: the data folder, inside it, and one that holds it.
    let data_in_home = w.home.join("data-here");
    std::fs::create_dir_all(data_in_home.join("deep")).unwrap();
    let cases: Vec<(String, &Path, RootRefusal)> = vec![
        (uri(&w.data), &w.data, RootRefusal::OverlapsData),
        (uri(&inside), &w.data, RootRefusal::OverlapsData),
        (uri(&data_in_home), &data_in_home, RootRefusal::OverlapsData),
        (
            uri(&data_in_home.join("deep")),
            &data_in_home,
            RootRefusal::OverlapsData,
        ),
        (
            uri(&w.project.join("nope")),
            &w.data,
            RootRefusal::NotAFolder,
        ),
        (uri(&file), &w.data, RootRefusal::NotAFolder),
        (
            format!("{}/../home", uri(&w.project)),
            &w.data,
            RootRefusal::NotAFolder,
        ),
        (
            "https://example.com/p".into(),
            &w.data,
            RootRefusal::NotLocal,
        ),
        ("file://server/share".into(), &w.data, RootRefusal::NotLocal),
        (
            w.project.display().to_string(),
            &w.data,
            RootRefusal::NotLocal,
        ),
    ];
    for (u, data, why) in cases {
        let o = from_client(std::slice::from_ref(&u), data, Some(&w.home));
        assert_eq!((o.roots, o.refused), (None, Some(why)), "{u}");
    }
    // A folder that holds the data folder, below home.
    let holder = w.home.join("holder");
    let data_below = holder.join("data");
    std::fs::create_dir_all(&data_below).unwrap();
    let o = from_client(&[uri(&holder)], &data_below, Some(&w.home));
    assert_eq!(o.refused, Some(RootRefusal::OverlapsData));
    let _ = std::fs::remove_dir_all(&w.base);
}

#[test]
fn one_good_root_is_used_and_the_refusal_of_another_is_still_told() {
    let w = world("client-mixed");
    let o = from_client(
        &[uri(&w.home), uri(&w.project), "https://x/y".into()],
        &w.data,
        Some(&w.home),
    );
    assert_eq!(o.roots.unwrap().0.len(), 1);
    assert_eq!(o.refused, Some(RootRefusal::TooBroad));
    // No roots at all: nothing to use, nothing refused.
    let o = from_client(&[], &w.data, Some(&w.home));
    assert_eq!((o.roots, o.refused), (None, None));
    let _ = std::fs::remove_dir_all(&w.base);
}

/// The rules of the flags hold for a client's roots too: the same code does the work.
#[test]
fn a_path_in_a_client_root_is_held_to_the_rules_of_a_root() {
    let w = world("client-paths");
    let other = w.home.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let set = from_client(&[uri(&w.project), uri(&other)], &w.data, Some(&w.home))
        .roots
        .unwrap();
    // A relative path is the first root's; an absolute one is in whichever root holds it.
    assert_eq!(
        set.write_new_file("a.json", b"[]").unwrap(),
        w.project.join("a.json")
    );
    let abs = other.join("b.json");
    assert_eq!(
        set.write_new_file(&abs.display().to_string(), b"[]")
            .unwrap(),
        abs
    );
    // Never over a file, never outside every root, never `..`, never a hidden folder, never
    // the data folder.
    assert_eq!(set.write_new_file("a.json", b"x"), Err(FileError::Exists));
    let outside = w.home.join("c.json").display().to_string();
    assert_eq!(
        set.write_new_file(&outside, b"x"),
        Err(FileError::Outside("write"))
    );
    assert_eq!(
        set.write_new_file("../c.json", b"x"),
        Err(FileError::DotDot)
    );
    std::fs::create_dir_all(w.project.join(".hidden")).unwrap();
    assert_eq!(
        set.write_new_file(".hidden/c.json", b"x"),
        Err(FileError::HiddenFolder)
    );
    assert_eq!(
        set.write_new_file("c.txt", b"x"),
        Err(FileError::BadName("`.json`"))
    );
    std::fs::write(w.data.join("secret.json"), b"[]").unwrap();
    let in_data = w.data.join("secret.json").display().to_string();
    assert!(set.read_file(&in_data).is_err());
    // Reading: the files of either root, nothing else.
    assert_eq!(set.read_file("a.json").unwrap().1, "[]");
    assert_eq!(set.read_file(&abs.display().to_string()).unwrap().1, "[]");
    assert!(set.read_file(&outside).is_err());
    let _ = std::fs::remove_dir_all(&w.base);
}
