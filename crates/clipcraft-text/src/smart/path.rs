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
mod tests;
