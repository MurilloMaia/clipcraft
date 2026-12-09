//! Snippets on disk: one JSON file per folder (#273).
//!
//! ```text
//! <data dir>/snippets/
//!   Python.json
//!   Python/
//!     Django.json                a sub-folder (#229) lives in a directory named after its parent
//!   Respostas rápidas.json       accents and spaces kept
//!   _top-level.json              the snippets in no folder, only while there are any
//! ```
//!
//! # Names
//!
//! A file is named after its folder, as the app shows it ([`file_stem`]): only what a file system
//! can't hold is replaced (`/ \ : * ? " < > |`, control characters, leading and trailing dots and
//! spaces, Windows reserved names), and a name is cut at 120 characters. Two folders with the same
//! name (compared without regard to case, as macOS and Windows do) get ` (2)`, ` (3)`. Names that
//! start with `_` are ClipCraft's own, so a folder called `_x` is saved as `_x (folder).json`.
//!
//! # Identity
//!
//! The `id` inside a file is the folder, never its file name: a renamed or copied file still
//! works, and a file name that doesn't match its folder any more is put right by the next save.
//! A file holds [`Folder`] as it always was (`id`, `name`, `enabled`, `hotkey`, `snippets`, and
//! the tree fields of #229) plus `position`, the place among its siblings. Positions are kept as
//! they are while the order doesn't change, so deleting a folder doesn't rewrite the others.
//!
//! # Safety
//!
//! * Every file is written next to itself and renamed into place ([`Host::write_atomic`]); a crash
//!   leaves the old file or the new one.
//! * A rename or move is one `rename` of the file, never a copy and a delete, so a crash can't
//!   leave two files for one folder. (Two files with one id, such as a copied file, are both kept
//!   when loading: the second gets a new id.)
//! * Only files ClipCraft knows (it loaded or wrote them) are ever changed or removed, and a
//!   file is removed only when its folder is gone from the snapshot being saved, after every
//!   write of that save worked, and when it still holds that folder.
//! * A file that can't be read as a folder is set aside (`<name>.unreadable-<time>`) like
//!   `snippets.json` always was, and only its own folder is missing.
//! * Moving from `snippets.json` ([`migrate`]) is done in a staging folder, read back and
//!   compared, and only then put in place; `snippets.json` is renamed, never deleted.

use clipcraft_model::{Folder, Snippet};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What the files need from the app, which owns the data folder's rules: how a file is made
/// private and written, how an unreadable file is set aside, the hash that tells whether a file
/// still holds what was last written, and the clock (which a `--screenshot` run pins). The app
/// answers with its own functions; the tests of this crate with plain ones.
pub trait Host {
    /// Make `dir` (and its parents) if needed, for its owner only.
    fn make_dir(&self, dir: &Path) -> std::io::Result<()>;
    /// Write `bytes` to `path` through a temporary file in the same folder, so a crash leaves
    /// the old file or the new one.
    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    /// Read `dir/name` and give it to `parse`: `Ok(true)` when it accepted it. When it did not,
    /// the file is set aside (`<name>.unreadable-<time>`), left in the folder, and the answer is
    /// `Ok(false)`. Err: the file couldn't be read at all (usually: it isn't there).
    fn read_or_set_aside(
        &self,
        dir: &Path,
        name: &str,
        parse: &mut dyn FnMut(&[u8]) -> bool,
    ) -> std::io::Result<bool>;
    /// A hash of `bytes`, only ever compared with another one made in the same run.
    fn content_hash(&self, bytes: &[u8]) -> u64;
    /// The time now, in Unix seconds.
    fn now_secs(&self) -> u64;
}

/// The folder of snippet files, in the data folder.
pub const DIR: &str = "snippets";
/// What 0.9.0 and earlier kept all snippets in.
pub const LEGACY: &str = "snippets.json";
/// `snippets.json` after it moved to [`DIR`].
pub const MIGRATED: &str = "snippets.json.migrated";
const STAGING: &str = "snippets.migrating";
/// The file (without `.json`) of the snippets that are in no folder.
pub const TOP_LEVEL: &str = "_top-level";

/// Longest file name stem, in characters, and in bytes (file systems count bytes).
const MAX_CHARS: usize = 120;
const MAX_BYTES: usize = 200;
/// Directories are read this deep: `snippets/Folder/Sub.json` is level 1.
const MAX_DEPTH: usize = 3;

// ------------------------------------------------------------------------------ file names

/// The file name (without `.json`) for a folder called `name`.
fn file_stem(name: &str) -> String {
    let mut chars: Vec<char> = name
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    // Cut, by characters and by bytes.
    let mut bytes = 0;
    let mut keep = 0;
    for c in chars.iter().take(MAX_CHARS) {
        if bytes + c.len_utf8() > MAX_BYTES {
            break;
        }
        bytes += c.len_utf8();
        keep += 1;
    }
    chars.truncate(keep);
    // Leading and trailing dots and spaces.
    let is_edge = |c: &char| *c == '.' || *c == ' ';
    let lead = chars.iter().take_while(|c| is_edge(c)).count();
    for c in chars.iter_mut().take(lead) {
        *c = '_';
    }
    let trail = chars.iter().rev().take_while(|c| is_edge(c)).count();
    let n = chars.len();
    for c in chars.iter_mut().skip(n - trail) {
        *c = '_';
    }
    let mut s: String = chars.into_iter().collect();
    if s.is_empty() {
        s = "Folder".into();
    }
    // Windows: CON, NUL, COM1 … are reserved with any extension, so what comes before the first
    // dot is what counts.
    let (head, rest) = match s.find('.') {
        Some(i) => s.split_at(i),
        None => (s.as_str(), ""),
    };
    if is_reserved(head) {
        s = format!("{head}_{rest}");
    }
    // Names that start with `_` are ClipCraft's own.
    if s.starts_with('_') {
        s.push_str(" (folder)");
    }
    s
}

fn is_reserved(head: &str) -> bool {
    let up = head.to_uppercase();
    matches!(up.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((up.starts_with("COM") || up.starts_with("LPT"))
            && up.len() == 4
            && up.as_bytes()[3].is_ascii_digit()
            && up.as_bytes()[3] != b'0')
}

/// Is `stem` what [`file_stem`] gave for a folder whose stem is `base`, or that with ` (n)`?
fn is_variant_of(stem: &str, base: &str) -> bool {
    if stem == base {
        return true;
    }
    stem.strip_prefix(base)
        .and_then(|r| r.strip_prefix(" ("))
        .and_then(|r| r.strip_suffix(')'))
        .is_some_and(|n| n.parse::<u32>().is_ok_and(|n| n >= 2))
}

fn key(stem: &str) -> String {
    stem.to_lowercase()
}

fn same_ignoring_case(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

// ------------------------------------------------------------------------------ file format

/// What is written: the folder as it always was, with its place among its siblings first.
#[derive(Serialize)]
struct FileOut<'a> {
    position: u64,
    #[serde(flatten)]
    folder: &'a Folder,
}

/// What is read. More forgiving than [`Folder`], for files written by hand: everything but the
/// snippets' own fields may be left out.
#[derive(Deserialize)]
struct FileIn {
    #[serde(default)]
    id: u64,
    name: Option<String>,
    #[serde(default = "yes")]
    enabled: bool,
    snippets: Option<Vec<Snippet>>,
    #[serde(default)]
    hotkey: String,
    #[serde(default)]
    parent: Option<u64>,
    #[serde(default)]
    loose: bool,
    #[serde(default)]
    collapsed: bool,
    /// Missing: shared with AI tools (#360); read as `Folder` reads it.
    #[serde(default = "yes", deserialize_with = "clipcraft_model::lenient_shared")]
    share_with_ai: bool,
    /// Who made the folder (#360), read as `Folder` reads it.
    #[serde(default, deserialize_with = "clipcraft_model::lenient_origin")]
    origin: Option<clipcraft_model::Origin>,
    /// Kept away by a tool's deletion (#368), read as `Folder` reads it.
    #[serde(default, deserialize_with = "clipcraft_model::lenient_flag")]
    kept_by_deletion: bool,
    #[serde(default)]
    position: Option<u64>,
}

fn yes() -> bool {
    true
}

fn canonical(folder: &Folder, position: u64) -> Vec<u8> {
    let mut b = serde_json::to_vec_pretty(&FileOut { position, folder }).unwrap_or_default();
    b.push(b'\n');
    b
}

/// A folder file that was read.
pub struct Entry {
    folder: Folder,
    /// Where it is, relative to the `snippets` folder.
    rel: PathBuf,
    position: Option<u64>,
    /// The hash of what [`canonical`] makes of it as read: the same as what a save would write
    /// when nothing changed (None: it has no position yet).
    hash: Option<u64>,
}

/// What reading the `snippets` folder found.
pub struct Loaded {
    pub entries: Vec<Entry>,
    /// Files that weren't folders (file name, why), set aside or left alone.
    pub aside: Vec<(String, String)>,
}

/// Read every folder file under `dir/snippets`. Ok(None): there is no such folder. Err: it is
/// there but can't be read at all.
pub fn load(dir: &Path, host: &dyn Host) -> std::io::Result<Option<Loaded>> {
    load_root(&dir.join(DIR), host)
}

fn load_root(root: &Path, host: &dyn Host) -> std::io::Result<Option<Loaded>> {
    match std::fs::metadata(root) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotADirectory,
                "it is a file, not a folder",
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    }
    let mut files = Vec::new();
    walk(root, Path::new(""), 0, &mut files)?;
    files.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    let mut out = Loaded {
        entries: Vec::new(),
        aside: Vec::new(),
    };
    for rel in files {
        let path = root.join(&rel);
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            continue;
        };
        let name = name.to_string_lossy().into_owned();
        let shown = rel.to_string_lossy().replace('\\', "/");
        let stem = name.strip_suffix(".json").unwrap_or(&name).to_string();
        let mut read = None;
        let parsed = host.read_or_set_aside(parent, &name, &mut |b| {
            read = serde_json::from_slice::<FileIn>(b)
                .ok()
                // Some JSON that isn't a folder at all (an array, a settings file) is not one.
                .filter(|f| f.name.is_some() || f.snippets.is_some());
            read.is_some()
        });
        match parsed {
            Ok(true) => {
                let Some(f) = read else { continue };
                let folder = Folder {
                    id: f.id,
                    name: f.name.unwrap_or(stem),
                    enabled: f.enabled,
                    snippets: f.snippets.unwrap_or_default(),
                    hotkey: f.hotkey,
                    parent: f.parent,
                    loose: f.loose,
                    collapsed: f.collapsed,
                    share_with_ai: f.share_with_ai,
                    origin: f.origin,
                    kept_by_deletion: f.kept_by_deletion,
                };
                let hash = f
                    .position
                    .map(|p| host.content_hash(&canonical(&folder, p)));
                out.entries.push(Entry {
                    folder,
                    rel,
                    position: f.position,
                    hash,
                });
            }
            Ok(false) => out
                .aside
                .push((shown, "not a folder of snippets".to_string())),
            // Can't be read (permissions): left exactly as it is.
            Err(e) => out.aside.push((shown, e.to_string())),
        }
    }
    Ok(Some(out))
}

fn walk(root: &Path, rel: &Path, depth: usize, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(root.join(rel))? {
        let e = e?;
        let name = e.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let rel = rel.join(&name);
        // `metadata` follows links: a file or folder linked from elsewhere (a dotfiles repo)
        // is read like any other.
        let Ok(meta) = std::fs::metadata(root.join(&rel)) else {
            continue;
        };
        if meta.is_dir() {
            if depth + 1 < MAX_DEPTH {
                // A folder that can't be listed is skipped, not fatal for the others.
                let _ = walk(root, &rel, depth + 1, out);
            }
        } else if meta.is_file()
            && Path::new(&name)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        {
            out.push(rel);
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------ what is on disk

/// What ClipCraft knows about the file of one folder.
#[derive(Clone, Debug)]
pub struct Known {
    pub rel: PathBuf,
    /// The hash of the bytes there (None: not what a save writes, rewrite it when saving).
    pub hash: Option<u64>,
    pub position: u64,
}

/// The files ClipCraft knows, by folder id. Lives in `save::Disk`.
#[derive(Default)]
pub struct State {
    pub known: HashMap<u64, Known>,
}

/// The folders read, in order, ready for [`crate::folder_tree::repair`].
pub struct Assembled {
    pub folders: Vec<Folder>,
    pub known: HashMap<u64, Known>,
    /// Folders or snippets got new ids (a copied file): the store has changes to save.
    pub reassigned: bool,
    /// Snippets given a new id: (old, new). A picture snippet's picture is copied to the new id.
    pub new_snippet_ids: Vec<(u64, u64)>,
}

/// Put what was read in order (by `position`, ties by name) and make every id unique: of two
/// folders (or snippets) with one id the first keeps it and the second gets one from `next_id`.
pub fn assemble(mut entries: Vec<Entry>, next_id: &mut u64) -> Assembled {
    entries.sort_by(|a, b| {
        let ka = (
            a.position.unwrap_or(u64::MAX),
            a.folder.name.to_lowercase(),
            a.rel.to_string_lossy().to_lowercase(),
        );
        let kb = (
            b.position.unwrap_or(u64::MAX),
            b.folder.name.to_lowercase(),
            b.rel.to_string_lossy().to_lowercase(),
        );
        ka.cmp(&kb)
    });
    for e in &entries {
        *next_id = (*next_id).max(e.folder.id + 1);
        for s in &e.folder.snippets {
            *next_id = (*next_id).max(s.id + 1);
        }
    }
    let mut seen_folders = HashSet::new();
    let mut seen_snippets = HashSet::new();
    let mut a = Assembled {
        folders: Vec::new(),
        known: HashMap::new(),
        reassigned: false,
        new_snippet_ids: Vec::new(),
    };
    let mut fresh = || {
        let id = *next_id;
        *next_id += 1;
        id
    };
    for mut e in entries {
        let mut changed = false;
        if e.folder.id == 0 || !seen_folders.insert(e.folder.id) {
            e.folder.id = fresh();
            seen_folders.insert(e.folder.id);
            changed = true;
        }
        for s in &mut e.folder.snippets {
            if s.id == 0 || !seen_snippets.insert(s.id) {
                let old = s.id;
                s.id = fresh();
                seen_snippets.insert(s.id);
                if old != 0 {
                    a.new_snippet_ids.push((old, s.id));
                }
                changed = true;
            }
        }
        a.reassigned |= changed;
        a.known.insert(
            e.folder.id,
            Known {
                rel: e.rel,
                hash: if changed { None } else { e.hash },
                position: e.position.unwrap_or(0),
            },
        );
        a.folders.push(e.folder);
    }
    a
}

// ------------------------------------------------------------------------------ the plan

struct Planned {
    id: u64,
    rel: PathBuf,
    position: u64,
    bytes: Vec<u8>,
    hash: u64,
}

/// Where each folder's file goes and what it holds. `folders` is in tree order (see
/// `folder_tree`). A folder keeps the file name it has while that still fits its name; a name
/// that is taken, by another folder or by a file ClipCraft doesn't know, gets ` (2)`, ` (3)`.
fn plan(
    root: &Path,
    folders: &[Folder],
    known: &HashMap<u64, Known>,
    host: &dyn Host,
) -> Vec<Planned> {
    // A folder is inside another only when that one is a top-level folder (not "No folder"):
    // anything else (which `repair` never leaves) is written as a top-level folder, so no
    // folder is ever left without a file.
    let by_id: HashMap<u64, &Folder> = folders.iter().map(|f| (f.id, f)).collect();
    let parent_id = |f: &Folder| {
        f.parent
            .filter(|p| *p != f.id && !f.loose)
            .and_then(|p| by_id.get(&p))
            .filter(|p| !p.loose && p.parent.is_none())
            .map(|p| p.id)
    };
    let tops: Vec<&Folder> = folders.iter().filter(|f| parent_id(f).is_none()).collect();

    // The stem of each folder, by id.
    let mut stems: HashMap<u64, String> = HashMap::new();
    let mut taken_top: HashSet<String> = HashSet::new();
    let claim = |group: &[&Folder],
                 dir: &Path,
                 taken: &mut HashSet<String>,
                 stems: &mut HashMap<u64, String>| {
        // First the folders whose file name still fits their name, so a reorder or a deleted
        // neighbour doesn't rename anything.
        for f in group {
            let base = file_stem(&f.name);
            let Some(k) = known.get(&f.id) else { continue };
            let Some(stem) = k.rel.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
                continue;
            };
            // Its own file, or (moved to another parent) a place nothing is in.
            let free = k.rel.parent().unwrap_or(Path::new("")) == dir
                || !root.join(dir).join(format!("{stem}.json")).exists();
            if free && is_variant_of(&stem, &base) && taken.insert(key(&stem)) {
                stems.insert(f.id, stem);
            }
        }
        for f in group {
            if stems.contains_key(&f.id) {
                continue;
            }
            let base = file_stem(&f.name);
            let own = known.get(&f.id).map(|k| root.join(&k.rel));
            let mut n = 1;
            loop {
                let stem = if n == 1 {
                    base.clone()
                } else {
                    format!("{base} ({n})")
                };
                let path = root.join(dir).join(format!("{stem}.json"));
                let is_own = own.as_ref().is_some_and(|o| same_ignoring_case(o, &path));
                if !taken.contains(&key(&stem)) && (is_own || !path.exists()) {
                    taken.insert(key(&stem));
                    stems.insert(f.id, stem);
                    break;
                }
                n += 1;
            }
        }
    };
    // "No folder" always has its own file.
    for f in tops.iter().filter(|f| f.loose) {
        stems.insert(f.id, TOP_LEVEL.to_string());
        taken_top.insert(key(TOP_LEVEL));
    }
    let named: Vec<&Folder> = tops.iter().copied().filter(|f| !f.loose).collect();
    claim(&named, Path::new(""), &mut taken_top, &mut stems);
    for p in &named {
        let subs: Vec<&Folder> = folders
            .iter()
            .filter(|f| parent_id(f) == Some(p.id))
            .collect();
        if subs.is_empty() {
            continue;
        }
        let dir = PathBuf::from(&stems[&p.id]);
        let mut taken = HashSet::new();
        claim(&subs, &dir, &mut taken, &mut stems);
    }

    // Places among siblings: kept while the order holds.
    let mut positions: HashMap<u64, u64> = HashMap::new();
    let place = |group: &[&Folder], positions: &mut HashMap<u64, u64>| {
        let mut last = 0;
        for f in group {
            let want = known.get(&f.id).map(|k| k.position).filter(|p| *p > last);
            last = want.unwrap_or(last + 1);
            positions.insert(f.id, last);
        }
    };
    place(&named, &mut positions);
    for p in &named {
        let subs: Vec<&Folder> = folders
            .iter()
            .filter(|f| parent_id(f) == Some(p.id))
            .collect();
        place(&subs, &mut positions);
    }

    let mut out = Vec::new();
    for f in folders {
        let Some(stem) = stems.get(&f.id) else {
            continue;
        };
        let rel = match parent_id(f) {
            Some(p) => PathBuf::from(&stems[&p]).join(format!("{stem}.json")),
            None => PathBuf::from(format!("{stem}.json")),
        };
        let position = if f.loose { 0 } else { positions[&f.id] };
        let bytes = canonical(f, position);
        out.push(Planned {
            id: f.id,
            rel,
            position,
            hash: host.content_hash(&bytes),
            bytes,
        });
    }
    out
}

// ------------------------------------------------------------------------------ saving

/// Bring the files in `root` in step with `folders`: write the files whose folder changed,
/// move the ones whose name or parent changed, and, once all of that worked, remove the ones of
/// folders that are gone. Returns what couldn't be done as (file, why); `state` always says what
/// is on disk, so the next save only does what is left.
pub fn save(
    root: &Path,
    folders: &[Folder],
    state: &mut State,
    host: &dyn Host,
) -> Vec<(String, std::io::Error)> {
    let mut failed: Vec<(String, std::io::Error)> = Vec::new();
    if let Err(e) = host.make_dir(root) {
        failed.push((DIR.to_string(), e));
        return failed;
    }
    let plan = plan(root, folders, &state.known, host);
    let shown = |rel: &Path| format!("{DIR}/{}", rel.to_string_lossy().replace('\\', "/"));
    // A parent folder whose name changed only in case: the directory is renamed, so its name
    // follows on file systems that don't tell the two apart.
    for p in &plan {
        let (Some(k), Some(new_dir)) = (state.known.get(&p.id), p.rel.parent()) else {
            continue;
        };
        let Some(old_dir) = k.rel.parent().map(Path::to_path_buf) else {
            continue;
        };
        if !new_dir.as_os_str().is_empty()
            && old_dir != new_dir
            && same_ignoring_case(&old_dir, new_dir)
            && root.join(&old_dir).is_dir()
        {
            let _ = std::fs::rename(root.join(&old_dir), root.join(new_dir));
            for k in state.known.values_mut() {
                if k.rel.parent() == Some(old_dir.as_path()) {
                    k.rel = new_dir.join(k.rel.file_name().unwrap_or_default());
                }
            }
        }
    }
    for p in &plan {
        let target = root.join(&p.rel);
        if let Some(dir) = target.parent()
            && let Err(e) = host.make_dir(dir)
        {
            failed.push((shown(&p.rel), e));
            continue;
        }
        let was = state.known.get(&p.id).cloned();
        let mut hash = was.as_ref().and_then(|k| k.hash);
        let mut current = was.as_ref().map(|k| k.rel.clone());
        // Moved or renamed: one rename of the file, so there is never a second copy.
        if let Some(k) = &was
            && k.rel != p.rel
        {
            match std::fs::rename(root.join(&k.rel), &target) {
                Ok(()) => current = Some(p.rel.clone()),
                // Gone from where it was: written new below.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    current = None;
                    hash = None;
                }
                Err(e) => {
                    failed.push((shown(&p.rel), e));
                    continue;
                }
            }
        }
        let in_place = current.as_deref() == Some(p.rel.as_path());
        if !(in_place && hash == Some(p.hash))
            && let Err(e) = host.write_atomic(&target, &p.bytes)
        {
            // The file was moved, but not rewritten: it is known where it is now.
            if in_place {
                state.known.insert(
                    p.id,
                    Known {
                        rel: p.rel.clone(),
                        hash,
                        position: p.position,
                    },
                );
            }
            failed.push((shown(&p.rel), e));
            continue;
        }
        state.known.insert(
            p.id,
            Known {
                rel: p.rel.clone(),
                hash: Some(p.hash),
                position: p.position,
            },
        );
    }
    // Files of folders that are gone, only when everything above worked.
    if failed.is_empty() {
        let keep: HashSet<u64> = plan.iter().map(|p| p.id).collect();
        let gone: Vec<u64> = state
            .known
            .keys()
            .copied()
            .filter(|id| !keep.contains(id))
            .collect();
        for id in gone {
            let Some(k) = state.known.get(&id).cloned() else {
                continue;
            };
            let path = root.join(&k.rel);
            // Only a file that still holds this folder: not one someone put there since.
            let still_it = match std::fs::read(&path) {
                Ok(b) => serde_json::from_slice::<FileIn>(&b).is_ok_and(|f| f.id == id),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                Err(e) => {
                    failed.push((shown(&k.rel), e));
                    continue;
                }
            };
            if still_it && let Err(e) = std::fs::remove_file(&path) {
                failed.push((shown(&k.rel), e));
                continue;
            }
            state.known.remove(&id);
        }
        // Directories nothing is left in (a parent that was renamed or deleted).
        let mut dirs: HashSet<PathBuf> = HashSet::new();
        if let Ok(rd) = std::fs::read_dir(root) {
            for e in rd.flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    dirs.insert(e.path());
                }
            }
        }
        for d in dirs {
            // Fails when there is anything in it, which is what is wanted.
            let _ = std::fs::remove_dir(&d);
        }
    }
    failed
}

// ------------------------------------------------------------------------------ migration

/// A successful move from `snippets.json`.
pub struct Migrated {
    pub known: HashMap<u64, Known>,
    /// The snippets are in files, but `snippets.json` couldn't be renamed (said in About).
    pub warning: Option<String>,
}

/// What is not as it should be after the move of the snippets to one file per folder (#273).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnippetProblem {
    /// They couldn't be moved (the system's words): they stay in `snippets.json`.
    Stayed(String),
    /// They are in files, but `snippets.json` couldn't be renamed (the system's words).
    NotRenamed(String),
}

/// Why [`migrate`] changed nothing. The texts are what About shows (`Display`).
#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    /// `dir/snippets` exists already.
    #[error("{} is already there", DIR)]
    TargetExists,
    /// A file couldn't be written into the staging folder.
    #[error("{file}: {source}")]
    Write {
        file: String,
        source: std::io::Error,
    },
    /// The staging folder couldn't be read back.
    #[error("reading back: {0}")]
    ReadBack(std::io::Error),
    /// A file read back from the staging folder was set aside as unreadable.
    #[error("{0} couldn't be read back")]
    Unreadable(String),
    /// The staging folder holds no snippet files.
    #[error("nothing was written")]
    NothingWritten,
    /// What was read back differs from what was written.
    #[error("what was read back isn't what was written")]
    Mismatch,
    /// The staging folder couldn't be renamed to `dir/snippets`.
    #[error("{dir}: {0}", dir = DIR)]
    Rename(std::io::Error),
}

/// Move `folders` (as loaded from `snippets.json`) to `dir/snippets`: write every file in a
/// staging folder, read them back and compare, put the folder in place, then rename
/// `snippets.json` to `snippets.json.migrated`. Err: nothing was changed (the staging folder is
/// gone), and `snippets.json` is still the file to use.
pub fn migrate(dir: &Path, folders: &[Folder], host: &dyn Host) -> Result<Migrated, MigrateError> {
    let staging = dir.join(STAGING);
    let target = dir.join(DIR);
    let fail = |staging: &Path, why: MigrateError| {
        let _ = std::fs::remove_dir_all(staging);
        Err(why)
    };
    // A staging folder from a start that was cut short holds only copies.
    let _ = std::fs::remove_dir_all(&staging);
    if target.exists() {
        return Err(MigrateError::TargetExists);
    }
    let mut state = State::default();
    let failed = save(&staging, folders, &mut state, host);
    if let Some((file, e)) = failed.into_iter().next() {
        return fail(&staging, MigrateError::Write { file, source: e });
    }
    // Read back and compare, folder by folder, in order.
    let back = match load_root(&staging, host) {
        Ok(Some(l)) if l.aside.is_empty() => l,
        Ok(Some(l)) => {
            let first = l.aside.first().map(|a| a.0.clone()).unwrap_or_default();
            return fail(&staging, MigrateError::Unreadable(first));
        }
        Ok(None) => return fail(&staging, MigrateError::NothingWritten),
        Err(e) => return fail(&staging, MigrateError::ReadBack(e)),
    };
    let mut next = 1;
    let back = assemble(back.entries, &mut next);
    let mut back_folders = back.folders;
    crate::folder_tree::repair(&mut back_folders);
    if back.reassigned || !same_folders(&back_folders, folders) {
        return fail(&staging, MigrateError::Mismatch);
    }
    if let Err(e) = std::fs::rename(&staging, &target) {
        return fail(&staging, MigrateError::Rename(e));
    }
    // Kept, never deleted.
    let mut kept = dir.join(MIGRATED);
    if kept.exists() {
        kept = dir.join(format!("{MIGRATED}-{}", host.now_secs()));
    }
    let warning = std::fs::rename(dir.join(LEGACY), &kept)
        .err()
        .map(|e| e.to_string());
    Ok(Migrated {
        known: state.known,
        warning,
    })
}

/// The same folders with the same snippets, in the same order.
fn same_folders(a: &[Folder], b: &[Folder]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(
            |(x, y)| match (serde_json::to_value(x), serde_json::to_value(y)) {
                (Ok(x), Ok(y)) => x == y,
                _ => false,
            },
        )
}

/// Pictures of snippets that got a new id (a copied file): copy `images/<old>.png`, so the
/// copy shows its picture and deleting one doesn't delete the other's.
pub fn copy_pictures(dir: &Path, ids: &[(u64, u64)]) {
    for (old, new) in ids {
        let from = dir.join("images").join(format!("{old}.png"));
        let to = dir.join("images").join(format!("{new}.png"));
        if from.is_file() && !to.exists() {
            let _ = std::fs::copy(&from, &to);
        }
    }
}

#[cfg(test)]
mod tests;
