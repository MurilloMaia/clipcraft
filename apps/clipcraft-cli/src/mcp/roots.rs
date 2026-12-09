//! `--automation-read-root` and `--automation-write-root` (docs/dev/mcp.md decision 5): the two
//! folders an AI tool's file access is limited to. They are required from the first version so
//! that the file tools (exporting and importing snippets, #319) are scoped from day one. Neither
//! may overlap ClipCraft's data folder, in either direction: a root that is the data folder,
//! inside it, or holds it, would make the history, the settings and the control socket reachable
//! as files.
//!
//! [`Roots::read_file`] and [`Roots::write_new_file`] are the only two places the MCP server
//! touches a path a tool named, and every rule is here:
//!
//! * The path is a path: not empty, with no control character, and with **no `..`** in it, ever
//!   (not even one that would stay inside). It may be absolute or relative to the root.
//! * It is **resolved with the file system** (links followed) and must then be inside the root as
//!   the file system names it, so a link inside the root that points out of it is refused, and so
//!   is anything that resolves into ClipCraft's data folder, whichever root it was reached from.
//! * Only `.json` files are written, and `.json` and `.xml` files read (ClipCraft's export and
//!   backup, Clipy's export); a name that is a dot-file, has a character the systems treat
//!   specially, or is a Windows device name is refused. So even a root that is a person's home
//!   folder cannot be made to write `.zshrc` or `authorized_keys`.
//! * A written file is made with `create_new`: it never replaces anything, and a link (even a
//!   dangling one) with that name is an existing file, not a place to write through. No folder
//!   on the way to it, below the write root, may be a hidden one (`.ssh`, `.vscode`, `.claude`):
//!   a new `.json` file there can be a program's settings, which would run what the file says.
//! * A read file must be a regular file of at most [`MAX_FILE_BYTES`], read from the handle that
//!   was opened (never a pipe or a device).
//! * The file system is asked twice: the path is resolved and checked, then the file is opened,
//!   then the path is resolved again and must still name the file that was opened (and still be
//!   inside the root). A swap of a folder for a link between the two is refused (a written file
//!   is removed again), which leaves only a swap that is undone in the same instant.
//! * On Windows, a path a tool gives is only ever on a drive (`C:\…`, or `\\?\C:\…`): a
//!   network path (`\\server\share`) or a device path (`\\.\…`) is refused before anything is
//!   opened, since even looking one up makes the system connect to that server.

use clipcraft_bridge::files::{MAX_FILE_BYTES, RootRefusal};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// The two folders, checked, and the data folder they were checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roots {
    pub read: PathBuf,
    pub write: PathBuf,
    /// ClipCraft's data folder as the file system names it: nothing in it is ever read or
    /// written, however a path gets there.
    pub data: PathBuf,
}

/// Why a root is refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RootError {
    #[error("{flag} {path:?} is not an existing folder")]
    NotAFolder { flag: &'static str, path: PathBuf },
    #[error(
        "{flag} {path:?} overlaps ClipCraft's data folder {data:?}: use a folder of its own, one that is neither inside it nor holds it"
    )]
    OverlapsData {
        flag: &'static str,
        path: PathBuf,
        data: PathBuf,
    },
}

/// A path as the file system names it (links resolved), as far as it exists: the part that does
/// not exist yet is added back as written, so a data folder that is about to be made still counts.
fn resolved(path: &Path) -> PathBuf {
    if let Ok(p) = path.canonicalize() {
        return p;
    }
    let mut tail = Vec::new();
    let mut at = path;
    while let Some(parent) = at.parent() {
        if let Some(name) = at.file_name() {
            tail.push(name.to_owned());
        }
        if let Ok(mut base) = parent.canonicalize() {
            base.extend(tail.iter().rev());
            return base;
        }
        at = parent;
    }
    path.to_path_buf()
}

/// Does one of `a`, `b` contain the other (or are they the same folder)?
fn overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

fn check_one(flag: &'static str, root: &Path, data: &Path) -> Result<PathBuf, RootError> {
    let Ok(resolved_root) = root.canonicalize() else {
        return Err(RootError::NotAFolder {
            flag,
            path: root.to_path_buf(),
        });
    };
    if !resolved_root.is_dir() {
        return Err(RootError::NotAFolder {
            flag,
            path: root.to_path_buf(),
        });
    }
    if overlap(&resolved_root, data) {
        return Err(RootError::OverlapsData {
            flag,
            path: root.to_path_buf(),
            data: data.to_path_buf(),
        });
    }
    Ok(resolved_root)
}

/// Check both roots against the data folder; the roots as the file system names them.
pub fn check(read: &Path, write: &Path, data_dir: &Path) -> Result<Roots, RootError> {
    let data = resolved(data_dir);
    Ok(Roots {
        read: check_one("--automation-read-root", read, &data)?,
        write: check_one("--automation-write-root", write, &data)?,
        data,
    })
}

/// Why a path was not used. The words go to the tool (and so to the model): they say what is
/// wrong with the path and which folder it must be in, and nothing about other places.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FileError {
    #[error("`path` is empty or has a control character")]
    BadPath,
    #[error("`path` must not have `..` in it")]
    DotDot,
    #[error("`path` is not inside the folder this tool may {0}")]
    Outside(&'static str),
    #[error("`path` is in ClipCraft's own data folder, which no tool may touch")]
    DataFolder,
    #[error(
        "the file name must be a plain name ending in {0}: no dot-file, and none of < > : \" / \\ | ? *"
    )]
    BadName(&'static str),
    #[error("there is no such file in the folder this tool may read")]
    NoSuchFile,
    #[error("there is no such folder to write in, inside the folder this tool may write to")]
    NoSuchFolder,
    #[error("`path` is not a regular file")]
    NotAFile,
    #[error("the file is longer than {MAX_FILE_BYTES} bytes, which is the most a tool can use")]
    TooLarge,
    #[error("the file is not text")]
    NotText,
    #[error("there is a file with that name already: a tool never replaces a file")]
    Exists,
    #[error("a tool never writes in a hidden folder (one whose name starts with a dot)")]
    HiddenFolder,
    #[error("the file could not be read or written: {0}")]
    Io(String),
}

/// What no part of a file name may hold: the characters the systems give a meaning to.
const NAME_BAD: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
/// The names Windows treats as devices, whatever the extension.
const DEVICES: &[&str] = &[
    "con",
    "prn",
    "aux",
    "nul",
    "com1",
    "com2",
    "com3",
    "com4",
    "com5",
    "com6",
    "com7",
    "com8",
    "com9",
    "lpt1",
    "lpt2",
    "lpt3",
    "lpt4",
    "lpt5",
    "lpt6",
    "lpt7",
    "lpt8",
    "lpt9",
    "com\u{b9}",
    "com\u{b2}",
    "com\u{b3}",
    "lpt\u{b9}",
    "lpt\u{b2}",
    "lpt\u{b3}",
    "conin$",
    "conout$",
];
const MAX_PATH_CHARS: usize = 1_024;
const MAX_NAME_CHARS: usize = 100;

/// `path` as the tool wrote it, checked as text, and joined to `root` when it is relative.
fn named(root: &Path, path: &str) -> Result<PathBuf, FileError> {
    let t = path.trim();
    if t.is_empty() || t.chars().count() > MAX_PATH_CHARS || t.chars().any(char::is_control) {
        return Err(FileError::BadPath);
    }
    let p = Path::new(t);
    // Also by text, on either separator: in a Windows `\\?\` path `/` is no separator, so
    // `components` would not see a `..` written after one.
    if p.components().any(|c| matches!(c, Component::ParentDir))
        || t.split(['/', '\\']).any(|seg| seg.trim() == "..")
    {
        return Err(FileError::DotDot);
    }
    // Only a drive: a network or device path is reached by looking it up (Windows; on the other
    // systems a path has no prefix).
    if p.components().any(|c| {
        matches!(c, Component::Prefix(pre) if !matches!(
            pre.kind(),
            std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
        ))
    }) {
        return Err(FileError::BadPath);
    }
    Ok(if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    })
}

/// Is `inside` the folder `root` or below it?
fn within(inside: &Path, root: &Path) -> bool {
    inside.starts_with(root)
}

/// Do `a` and `b` name the same file? On Unix by device and inode; elsewhere the resolved paths
/// were compared already, which is what is left to go by.
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        a.dev() == b.dev() && a.ino() == b.ino()
    }
    #[cfg(not(unix))]
    {
        a.is_file() == b.is_file() && a.len() == b.len()
    }
}

/// A file name a tool may write: `.json`, a plain name.
fn writable_name(name: &std::ffi::OsStr) -> Result<(), FileError> {
    let bad = FileError::BadName("`.json`");
    let Some(n) = name.to_str() else {
        return Err(bad);
    };
    let (stem, ext) = n.rsplit_once('.').unwrap_or((n, ""));
    if !ext.eq_ignore_ascii_case("json")
        || stem.is_empty()
        || stem.starts_with('.')
        || n.chars().count() > MAX_NAME_CHARS
        || n.chars().any(|c| c.is_control() || NAME_BAD.contains(&c))
        || n.ends_with([' ', '.'])
        || stem.ends_with(' ')
        || DEVICES.contains(&stem.split('.').next().unwrap_or("").to_lowercase().as_str())
    {
        return Err(bad);
    }
    Ok(())
}

/// The last part of a path, as it is (a planned target always has one).
fn name_of(p: &Path) -> std::ffi::OsString {
    p.file_name()
        .map(std::ffi::OsStr::to_owned)
        .unwrap_or_default()
}

impl Roots {
    /// `path` resolved as the file system names it, and checked to be inside `root` and outside
    /// the data folder.
    fn resolve_existing(
        &self,
        root: &Path,
        path: &str,
        verb: &'static str,
    ) -> Result<PathBuf, FileError> {
        let joined = named(root, path)?;
        let real = joined.canonicalize().map_err(|_| {
            // A path that is not there, and one that is somewhere nobody may look, answer alike:
            // a tool learns nothing about a place outside its folder.
            if within(&joined, root) {
                FileError::NoSuchFile
            } else {
                FileError::Outside(verb)
            }
        })?;
        if within(&real, &self.data) {
            return Err(FileError::DataFolder);
        }
        if !within(&real, root) || real == root {
            return Err(FileError::Outside(verb));
        }
        Ok(real)
    }

    /// The file a tool names, inside the read root: its name and its text. Only a regular
    /// `.json` or `.xml` file of at most [`MAX_FILE_BYTES`].
    pub fn read_file(&self, path: &str) -> Result<(String, String), FileError> {
        let real = self.resolve_existing(&self.read, path, "read")?;
        let name = real
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or(FileError::NotAFile)?;
        let ext = real
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "json" && ext != "xml" {
            return Err(FileError::BadName("`.json` or `.xml`"));
        }
        let meta = std::fs::metadata(&real).map_err(|e| FileError::Io(e.kind().to_string()))?;
        if !meta.is_file() {
            return Err(FileError::NotAFile);
        }
        if meta.len() > MAX_FILE_BYTES as u64 {
            return Err(FileError::TooLarge);
        }
        let file = std::fs::File::open(&real).map_err(|e| FileError::Io(e.kind().to_string()))?;
        // What was opened is checked again: it must still be a regular file, and the path, looked
        // up once more, must still be inside the root and name that same file. A folder swapped
        // for a link in between is caught here.
        let opened = file
            .metadata()
            .map_err(|e| FileError::Io(e.kind().to_string()))?;
        if !opened.is_file() {
            return Err(FileError::NotAFile);
        }
        let again = self.resolve_existing(&self.read, path, "read")?;
        let now = std::fs::metadata(&again).map_err(|e| FileError::Io(e.kind().to_string()))?;
        if again != real || !same_file(&opened, &now) {
            return Err(FileError::Outside("read"));
        }
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| FileError::Io(e.kind().to_string()))?;
        if bytes.len() > MAX_FILE_BYTES {
            return Err(FileError::TooLarge);
        }
        let text = String::from_utf8(bytes).map_err(|_| FileError::NotText)?;
        Ok((name, text))
    }

    /// Where a new file would go, if `path` is one a tool may write: inside the write root, in a
    /// folder that is there, with a name that is allowed, and no file (or link) of that name.
    pub fn plan_new_file(&self, path: &str) -> Result<PathBuf, FileError> {
        let joined = named(&self.write, path)?;
        // The name as the tool wrote it too: on Windows `a:b.json` is `b.json` on drive A, and
        // the file name of the joined path would hide the `:`.
        let written = path.trim().rsplit(['/', '\\']).next().unwrap_or_default();
        writable_name(std::ffi::OsStr::new(written))?;
        let name = joined.file_name().ok_or(FileError::BadPath)?.to_owned();
        writable_name(&name)?;
        let parent = self.plan_parent(path)?;
        let target = parent.join(&name);
        // A link counts as a file that is there, even one that points at nothing.
        if std::fs::symlink_metadata(&target).is_ok() {
            return Err(FileError::Exists);
        }
        Ok(target)
    }

    /// The folder a new file named by `path` goes in, resolved and checked: inside the write
    /// root, outside the data folder, and with no hidden folder on the way below the root.
    fn plan_parent(&self, path: &str) -> Result<PathBuf, FileError> {
        let joined = named(&self.write, path)?;
        let parent = joined.parent().ok_or(FileError::BadPath)?;
        let parent = parent.canonicalize().map_err(|_| {
            if within(parent, &self.write) {
                FileError::NoSuchFolder
            } else {
                FileError::Outside("write")
            }
        })?;
        if within(&parent, &self.data) {
            return Err(FileError::DataFolder);
        }
        if !within(&parent, &self.write) {
            return Err(FileError::Outside("write"));
        }
        // No hidden folder on the way, below the root: `.vscode/tasks.json`, `.claude/settings.json`
        // and the like are a program's settings, not an export.
        if parent
            .strip_prefix(&self.write)
            .unwrap_or(Path::new(""))
            .components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
        {
            return Err(FileError::HiddenFolder);
        }
        Ok(parent)
    }

    /// A new file with these bytes, inside the write root; its path. Nothing is replaced, nothing
    /// is written through a link, and a file that could not be written whole is removed again.
    pub fn write_new_file(&self, path: &str, bytes: &[u8]) -> Result<PathBuf, FileError> {
        let target = self.plan_new_file(path)?;
        let mut open = std::fs::OpenOptions::new();
        open.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            open.mode(0o600);
        }
        let mut file = open.open(&target).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => FileError::Exists,
            k => FileError::Io(k.to_string()),
        })?;
        // The file that was made must be the one planned: its folder, looked up again, still
        // inside the root and outside the data folder, and the name there the file that is open.
        // If a folder on the way was swapped for a link in between, nothing is written into the
        // new file. It stays, empty: the name no longer surely leads to it, and removing by that
        // name could remove a file that is not this one.
        let made = file.metadata().ok();
        let still = self
            .plan_parent(path)
            .ok()
            .map(|p| p.join(name_of(&target)));
        let same = match (&made, &still) {
            (Some(m), Some(p)) => {
                *p == target && std::fs::symlink_metadata(p).is_ok_and(|n| same_file(m, &n))
            }
            _ => false,
        };
        if !same {
            return Err(FileError::Outside("write"));
        }
        if let Err(e) = file.write_all(bytes).and_then(|()| file.flush()) {
            drop(file);
            let _ = std::fs::remove_file(&target);
            return Err(FileError::Io(e.kind().to_string()));
        }
        Ok(target)
    }
}

// ---------------------------------------------------------------------------- the client's roots

/// The most roots a client may offer that are looked at (the rest are ignored), and the longest
/// URI of one, in characters.
const MAX_CLIENT_ROOTS: usize = 8;
const MAX_ROOT_URI_CHARS: usize = 2_048;

/// The folders of a client's roots (#358) that passed every rule, or none. A path a tool names is
/// held to them as it is to the two folders of the flags (they are both its read and its write
/// folder). A relative path is relative to the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootSet(Vec<Roots>);

/// What a client's list of roots came to: the folders that can be used, and, if one was not, the
/// first reason (for Settings; never the folder's path).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub roots: Option<RootSet>,
    pub refused: Option<RootRefusal>,
}

/// The local path a `file://` URI names, or None for any other URI (a remote host, a query, an
/// escape that is not text, a NUL). `windows_style`: a `/C:/dir` path is `C:/dir`.
fn file_uri_path(uri: &str, windows_style: bool) -> Option<PathBuf> {
    let t = uri.trim();
    if t.chars().count() > MAX_ROOT_URI_CHARS || t.chars().any(char::is_control) {
        return None;
    }
    let rest = t.get(..7).filter(|p| p.eq_ignore_ascii_case("file://"))?;
    let rest = &t[rest.len()..];
    if rest.contains(['?', '#']) {
        return None;
    }
    let (authority, path) = match rest.find('/') {
        Some(i) => rest.split_at(i),
        None => (rest, ""),
    };
    // Only this computer: no host, or `localhost`.
    if !(authority.is_empty() || authority.eq_ignore_ascii_case("localhost")) {
        return None;
    }
    let mut bytes = Vec::with_capacity(path.len());
    let raw = path.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' {
            let hex = std::str::from_utf8(raw.get(i + 1..i + 3)?).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            bytes.push(raw[i]);
            i += 1;
        }
    }
    let decoded = String::from_utf8(bytes).ok()?;
    if decoded.is_empty() || decoded.contains('\0') {
        return None;
    }
    let mut p = decoded.as_str();
    if windows_style {
        let b = p.as_bytes();
        if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' {
            p = &p[1..];
        }
    }
    Some(PathBuf::from(p))
}

/// One root, checked: the folder as the file system names it, or why it is not used.
fn client_root(uri: &str, data: &Path, home: Option<&Path>) -> Result<PathBuf, RootRefusal> {
    let path = file_uri_path(uri, cfg!(windows)).ok_or(RootRefusal::NotLocal)?;
    // Only a whole path on a drive of this computer: on Windows `//server/share` (or
    // `\\.\device`) is reached by looking it up, which makes the system connect to that server,
    // so it is refused before anything is asked of the file system; `C:dir` is no whole path.
    if !path.is_absolute()
        || path.components().any(|c| {
            matches!(c, Component::Prefix(pre) if !matches!(
                pre.kind(),
                std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
            ))
        })
    {
        return Err(RootRefusal::NotLocal);
    }
    // A root is a place, not a way to somewhere else.
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(RootRefusal::NotAFolder);
    }
    let real = path.canonicalize().map_err(|_| RootRefusal::NotAFolder)?;
    if !real.is_dir() {
        return Err(RootRefusal::NotAFolder);
    }
    // The top of a drive (or of a disk mounted in a folder), the home folder, and any folder
    // that holds it: a whole account or a whole disk is no project folder.
    let home = home.map(resolved);
    if real.parent().is_none()
        || is_mount_point(&real)
        || home
            .as_ref()
            .is_some_and(|h| *h == real || h.starts_with(&real))
    {
        return Err(RootRefusal::TooBroad);
    }
    if overlap(&real, data) {
        return Err(RootRefusal::OverlapsData);
    }
    // A hidden folder (`.vscode`, `.config`, `.ssh`) is no root: the rule of the flags that no file
    // is written in a hidden folder below the root must not be undone by a root that is one. A
    // root under a hidden folder (`.config/app`, a worktree in `<repo>/.claude/worktrees/x`) is
    // accepted only when it is a project of its own: it holds `.git`.
    if is_hidden_name(real.file_name()) {
        return Err(RootRefusal::Hidden);
    }
    if real
        .ancestors()
        .skip(1)
        .any(|a| is_hidden_name(a.file_name()))
        && !holds_git(&real)
    {
        return Err(RootRefusal::Hidden);
    }
    Ok(real)
}

/// Does a path component start with a dot?
fn is_hidden_name(name: Option<&std::ffi::OsStr>) -> bool {
    name.is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// Does the (resolved) folder hold its own `.git`, a folder or, in a worktree, a file? A link
/// named `.git` does not count: it could lead anywhere outside the folder.
fn holds_git(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir.join(".git")).is_ok_and(|m| m.is_dir() || m.is_file())
}

/// Is `dir` the top of a disk mounted in a folder (`/Volumes/USB`, `/mnt/disk`)? On Unix, by the
/// device of the folder and of the one above it; elsewhere a drive is a letter, seen above.
fn is_mount_point(dir: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let Some(parent) = dir.parent() else {
            return true;
        };
        match (std::fs::metadata(dir), std::fs::metadata(parent)) {
            (Ok(d), Ok(p)) => d.dev() != p.dev(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        false
    }
}

/// The roots a client listed (`roots/list`, as the URIs it gave), checked as a root of the flags
/// is, and for being too broad. `home` is the person's home folder (None when it is not known).
pub fn from_client(uris: &[String], data_dir: &Path, home: Option<&Path>) -> Offered {
    let data = resolved(data_dir);
    let mut usable = Vec::new();
    let mut refused = None;
    for uri in uris.iter().take(MAX_CLIENT_ROOTS) {
        match client_root(uri, &data, home) {
            Ok(root) => {
                if !usable.iter().any(|r: &Roots| r.read == root) {
                    usable.push(Roots {
                        read: root.clone(),
                        write: root,
                        data: data.clone(),
                    });
                }
            }
            Err(why) => {
                refused.get_or_insert(why);
            }
        }
    }
    Offered {
        roots: (!usable.is_empty()).then_some(RootSet(usable)),
        refused,
    }
}

impl RootSet {
    /// The two folders of the flags, as the one set of roots the file tools work in.
    pub fn from_flags(roots: Roots) -> Self {
        Self(vec![roots])
    }

    /// `f` on the root `path` belongs to: a relative path is the first root's; an absolute one is
    /// tried against each, and `Outside` only means "not in this one".
    fn each<T>(
        &self,
        path: &str,
        mut f: impl FnMut(&Roots) -> Result<T, FileError>,
    ) -> Result<T, FileError> {
        let absolute = Path::new(path.trim()).is_absolute();
        let roots = if absolute { &self.0[..] } else { &self.0[..1] };
        let mut first = None;
        for r in roots {
            match f(r) {
                Ok(v) => return Ok(v),
                Err(FileError::Outside(v)) => {
                    first.get_or_insert(FileError::Outside(v));
                }
                Err(other) => return Err(other),
            }
        }
        Err(first.unwrap_or(FileError::BadPath))
    }

    /// [`Roots::read_file`] in the root `path` belongs to.
    pub fn read_file(&self, path: &str) -> Result<(String, String), FileError> {
        self.each(path, |r| r.read_file(path))
    }

    /// [`Roots::plan_new_file`] in the root `path` belongs to.
    pub fn plan_new_file(&self, path: &str) -> Result<PathBuf, FileError> {
        self.each(path, |r| r.plan_new_file(path))
    }

    /// [`Roots::write_new_file`] in the root `path` belongs to.
    pub fn write_new_file(&self, path: &str, bytes: &[u8]) -> Result<PathBuf, FileError> {
        self.each(path, |r| r.write_new_file(path, bytes))
    }
}

#[cfg(test)]
mod tests {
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
}
