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

/// What a copied file is, worked out from its name's extension alone (#461): nothing is opened or
/// tested. A folder can't be told from its name, so it is [`FileKind::Other`] here; the app says
/// "Folder" only after the person checks the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    Picture,
    Pdf,
    Document,
    Spreadsheet,
    Presentation,
    Archive,
    Audio,
    Video,
    /// A program or an app bundle (`.app`, `.exe`, …).
    App,
    /// Anything else, and a name with no extension.
    Other,
}

impl FileKind {
    /// Can the app show a preview of it (#461)? Pictures and PDFs, after the person asks.
    pub fn previewable(self) -> bool {
        matches!(self, FileKind::Picture | FileKind::Pdf)
    }
}

/// The extension of a path's last part, lowercased: what comes after its last dot, when that dot
/// is neither the first character (`.bashrc`) nor the last.
fn extension(path: &str) -> Option<String> {
    let name = name(path.trim_end_matches(['/', '\\']));
    let dot = name.rfind('.')?;
    (dot > 0 && dot + 1 < name.len()).then(|| name[dot + 1..].to_ascii_lowercase())
}

/// What the file at `path` is, by its extension (#461).
pub fn kind(path: &str) -> FileKind {
    let Some(ext) = extension(path) else {
        return FileKind::Other;
    };
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "heic" | "heif"
        | "avif" | "svg" | "ico" => FileKind::Picture,
        "pdf" => FileKind::Pdf,
        "doc" | "docx" | "odt" | "rtf" | "pages" | "txt" | "md" => FileKind::Document,
        "xls" | "xlsx" | "ods" | "csv" | "tsv" | "numbers" => FileKind::Spreadsheet,
        "ppt" | "pptx" | "odp" | "key" => FileKind::Presentation,
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" | "zst" | "dmg" | "iso" => {
            FileKind::Archive
        }
        "mp3" | "m4a" | "aac" | "wav" | "flac" | "ogg" | "opus" | "aiff" | "aif" => FileKind::Audio,
        "mp4" | "m4v" | "mov" | "mkv" | "webm" | "avi" | "wmv" => FileKind::Video,
        "app" | "exe" | "msi" | "appimage" | "deb" | "rpm" | "pkg" => FileKind::App,
        _ => FileKind::Other,
    }
}

/// The one kind every path has, if they all have the same; None for an empty list.
pub fn common_kind(paths: &[String]) -> Option<FileKind> {
    let first = kind(paths.first()?);
    paths.iter().all(|p| kind(p) == first).then_some(first)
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
mod tests;
