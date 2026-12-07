//! A text that is one absolute file path (#226): `/Users/ana/notes.txt`, `~/Documents`,
//! `C:\Users\ana\notes.txt`, `\\server\share\notes.txt`. It is only read as text: nothing here
//! looks at the file system, so whether the file exists is not known (the app finds out when the
//! person asks to reveal it, and not before).

/// Where the path starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    /// `/usr/bin`
    Unix,
    /// `~/Documents`: the person's home folder.
    Home,
    /// `C:\Users` or `C:/Users`
    Drive,
    /// `\\server\share\file`
    Network,
}

/// A recognised path, split into its parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    /// The path as written, without a separator at the end.
    pub full: String,
    pub root: Root,
    /// The last part: `notes.txt`.
    pub file_name: String,
    /// What is before it: `/Users/ana`, `~`, `C:\Users\ana`. For a path directly under the
    /// root, the root itself: `/`, `C:\`.
    pub parent: String,
    /// What follows the last dot of the name, if the name has one that is not its first
    /// character: `txt`.
    pub extension: Option<String>,
}

/// The path `text` is, if it is one and nothing else.
pub fn parse(text: &str) -> Option<Path> {
    let t = text.trim();
    if t.len() < 3 || t.len() > 4096 || t.chars().any(char::is_control) {
        return None;
    }
    // Characters no path of a clipboard item has, and a sign that it is something else: a
    // link, a pattern, a redirect, a question.
    if t.contains(['<', '>', '"', '|', '*', '?']) || t.contains("://") {
        return None;
    }
    let (root, skip) = root_of(t)?;
    // Windows reads both separators; on Unix a backslash is a regular expression or an escape
    // far more often than a file name.
    let seps: &[char] = match root {
        Root::Unix | Root::Home => &['/'],
        Root::Drive | Root::Network => &['/', '\\'],
    };
    if matches!(root, Root::Unix | Root::Home) && t.contains('\\') {
        return None;
    }
    let rest = &t[skip..];
    let trimmed = rest.trim_end_matches(seps);
    // A name with two spaces in a row, or a space before a separator, is prose.
    if trimmed.is_empty() || trimmed.contains("  ") {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(seps).collect();
    if parts.iter().any(|p| p.is_empty() || p.trim() != *p) {
        return None;
    }
    // One part under `/` is `/help`, a command, not a path; two parts are a place.
    let needed = match root {
        Root::Unix => 2,
        Root::Network => 2,
        Root::Home | Root::Drive => 1,
    };
    if parts.len() < needed {
        return None;
    }
    let file_name = (*parts.last()?).to_string();
    if file_name == "." || file_name == ".." {
        return None;
    }
    let full = t[..skip + trimmed.len()].to_string();
    let parent = if parts.len() > 1 {
        full[..full.len() - file_name.len() - 1].to_string()
    } else if root == Root::Home {
        "~".to_string()
    } else {
        // Directly under the root: the root itself.
        t[..skip].to_string()
    };
    let extension = file_name
        .rfind('.')
        .filter(|i| *i > 0 && *i + 1 < file_name.len())
        .map(|i| file_name[i + 1..].to_string());
    Some(Path {
        full,
        root,
        file_name,
        parent,
        extension,
    })
}

/// The root, and the length of the root as written.
fn root_of(t: &str) -> Option<(Root, usize)> {
    let b = t.as_bytes();
    if let Some(r) = t.strip_prefix("\\\\") {
        return (!r.starts_with(['\\', '/'])).then_some((Root::Network, 2));
    }
    if t.starts_with("~/") {
        return Some((Root::Home, 2));
    }
    if let Some(r) = t.strip_prefix('/') {
        return (!r.starts_with('/')).then_some((Root::Unix, 1));
    }
    if b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/') {
        return Some((Root::Drive, 3));
    }
    None
}

#[cfg(test)]
mod tests {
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
}
