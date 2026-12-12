use super::*;

#[test]
fn unix_paths() {
    let p = parse("/Users/ana/Documents/notes.txt").expect("a path");
    assert_eq!(p.root, Root::Unix);
    assert_eq!(p.file_name, "notes.txt");
    assert_eq!(p.parent, "/Users/ana/Documents");
    assert_eq!(p.extension.as_deref(), Some("txt"));
    assert_eq!(p.full, "/Users/ana/Documents/notes.txt");
    let dir = parse("  /usr/local/bin/\n").expect("a folder with a slash at the end");
    assert_eq!(dir.full, "/usr/local/bin");
    assert_eq!(
        (dir.file_name.as_str(), dir.parent.as_str()),
        ("bin", "/usr/local")
    );
    assert_eq!(dir.extension, None);
    let top = parse("/Users/ana").expect("two parts");
    assert_eq!(
        (top.file_name.as_str(), top.parent.as_str()),
        ("ana", "/Users")
    );
    let spaces = parse("/Users/ana/My Documents/Q3 report (final).pdf").expect("spaces");
    assert_eq!(spaces.file_name, "Q3 report (final).pdf");
    assert_eq!(spaces.extension.as_deref(), Some("pdf"));
}

#[test]
fn home_paths() {
    let p = parse("~/Downloads/archive.tar.gz").expect("a path");
    assert_eq!(p.root, Root::Home);
    assert_eq!(p.parent, "~/Downloads");
    assert_eq!(p.extension.as_deref(), Some("gz"));
    let top = parse("~/Documents").expect("one part under home");
    assert_eq!(
        (top.file_name.as_str(), top.parent.as_str()),
        ("Documents", "~")
    );
    let hidden = parse("~/.zshrc").expect("a dot file");
    assert_eq!(hidden.extension, None, "a leading dot is not an extension");
    assert_eq!(parse("~/"), None);
    assert_eq!(parse("~"), None);
    assert_eq!(parse("~ana/x"), None);
}

#[test]
fn windows_paths() {
    let p = parse(r"C:\Users\ana\notes.txt").expect("a path");
    assert_eq!(p.root, Root::Drive);
    assert_eq!(p.file_name, "notes.txt");
    assert_eq!(p.parent, r"C:\Users\ana");
    let top = parse(r"D:\data").expect("under the drive");
    assert_eq!(
        (top.file_name.as_str(), top.parent.as_str()),
        ("data", r"D:\")
    );
    assert_eq!(
        parse("c:/Users/ana/x.rs").map(|p| p.parent).as_deref(),
        Some("c:/Users/ana")
    );
    let net = parse(r"\\server\share\folder\file.docx").expect("a network path");
    assert_eq!(net.root, Root::Network);
    assert_eq!(net.parent, r"\\server\share\folder");
    assert_eq!(net.extension.as_deref(), Some("docx"));
    let share = parse(r"\\server\share").expect("a share");
    assert_eq!(share.file_name, "share");
    assert_eq!(share.parent, r"\\server");
    // Windows reads both separators in one path (found by the fuzzer).
    let mixed = parse("C:\\Users~/.c\\").expect("mixed separators");
    assert_eq!(
        (mixed.file_name.as_str(), mixed.parent.as_str()),
        (".c", "C:\\Users~")
    );
    assert_eq!(parse(r"C:\"), None);
    assert_eq!(parse(r"C:"), None);
    assert_eq!(parse(r"\\server"), None);
    assert_eq!(parse(r"\\\server\share"), None);
}

#[test]
fn what_is_not_a_path() {
    for t in [
        "",
        "/",
        "//",
        "/help", // a slash command
        "/clear",
        "/tmp", // one part under the root
        "//server/share",
        "/a//b",
        "src/main.rs", // relative
        "./src/main.rs",
        "../x/y",
        "main.rs",
        "https://example.com/a/b",
        "file:///Users/ana/x",
        "/Users/ana/x?y=1",
        "/Users/ana/*.txt",
        "/Users/ana/<x>",
        "/Users/ana/a|b",
        "/Users/ana/\"quoted\"",
        "/Users/ana/x\n/Users/ana/y",
        "/Users/ana/x /Users/ana/y  and more",
        "/Users/ana/ /x",
        "/Users/ana/..",
        "/Users/ana/.",
        "C:Users\\ana",
        "1:\\x\\y",
        "and then /Users/ana/x",
        "1/2/3",
        "a/b",
        "\t",
        "/usr/bin/\\d+", // a regular expression
        "/Users/ana/a\\b",
        "~/a\\b",
    ] {
        assert_eq!(parse(t), None, "{t:?}");
    }
    assert_eq!(parse(&format!("/{}", "a/".repeat(3000))), None);
}

#[test]
fn the_extension_is_the_last_dot_of_the_name() {
    for (path, ext) in [
        ("/x/y/a.txt", Some("txt")),
        ("/x/y/a.b.c", Some("c")),
        ("/x/y/.hidden", None),
        ("/x/y/a.", None),
        ("/x/y.d/a", None),
        ("/x/y/.config.json", Some("json")),
    ] {
        assert_eq!(
            parse(path).and_then(|p| p.extension).as_deref(),
            ext,
            "{path:?}"
        );
    }
}
