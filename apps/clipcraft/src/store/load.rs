//! Loading the data folder at start, the migrations it does, and setting aside a file that can't be
//! read (`read_or_set_aside`, `Store::set_history_aside`).

use super::{
    HASH_SCHEME, HistoryFile, LastCopy, Settings, SnippetProblem, Store, first_install_settings,
    now_secs, rehash_clips, starter_folders,
};
use crate::sync::LockExt;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Why "Set the old history aside and start fresh…" didn't happen.
#[derive(Debug, thiserror::Error)]
pub enum SetAsideError {
    /// It isn't offered: history.db can be read.
    #[error("history.db can be read: nothing to set aside")]
    NotNeeded,
    #[error("no data folder")]
    NoDataFolder,
    /// A file of the new name is there already (nothing was moved).
    #[error("{} is there already", .0.display())]
    Taken(PathBuf),
    /// A rename failed (those done before it were undone).
    #[error("{}: {source}", .path.display())]
    Move {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The new history.db couldn't be made.
    #[error(transparent)]
    Open(#[from] crate::db::OpenError),
    /// This session's items couldn't be written into it.
    #[error(transparent)]
    Write(#[from] rusqlite::Error),
}

/// Read `dir/name` and `parse` it. Err: the file couldn't be read (usually: it isn't there).
/// Ok(None): it was read but isn't valid; it is renamed to `name.unreadable-<seconds>` and
/// left in the folder, so the next save can't overwrite what may still be recovered from it.
pub(crate) fn read_or_set_aside<T>(
    dir: &std::path::Path,
    name: &str,
    parse: impl FnOnce(&[u8]) -> Option<T>,
) -> std::io::Result<Option<T>> {
    let path = dir.join(name);
    let bytes = std::fs::read(&path)?;
    if let Some(v) = parse(&bytes) {
        return Ok(Some(v));
    }
    let aside = dir.join(format!("{name}.unreadable-{}", now_secs()));
    match std::fs::rename(&path, &aside) {
        Ok(()) => eprintln!("{name} couldn't be read; kept as {}", aside.display()),
        Err(e) => eprintln!("{name} couldn't be read, nor kept aside: {e}"),
    }
    Ok(None)
}

impl Store {
    pub fn empty(data_dir: Option<PathBuf>) -> Self {
        Self {
            clips: Vec::new(),
            folders: Vec::new(),
            settings: Settings::default(),
            next_id: 1,
            last_seen: 0,
            selection_claim: Default::default(),
            paused: false,
            dirty: false,
            images: HashMap::new(),
            data_dir,
            ocr_status: crate::ocr::OcrStatus::default(),
            ocr_unavailable: None,
            ocr_tried: std::collections::HashSet::new(),
            version: 0,
            clears: 0,
            expired_hashes: Vec::new(),
            secrets: Vec::new(),
            vault: crate::secrets::Vault::memory(HashMap::new()),
            clipboard_wipes: Vec::new(),
            fp_key: None,
            fp_key_session_only: false,
            recent_apps: Vec::new(),
            first_run: false,
            copy_source: None,
            ignore_next: false,
            last_copy: LastCopy::default(),
            copy_feedback: crate::feedback::Last::default(),
            temp_events: Vec::new(),
            ai_pairing: clipcraft_model::ai_tools::PairingQueue::default(),
            ai_confirm: crate::ai_bridge::ConfirmQueue::default(),
            auto_run: crate::auto_backup::Run::default(),
            ai_file_modes: HashMap::new(),
            ai_marks: crate::ai_bridge::ToolMarks::default(),
            ai_activity: crate::ai_activity::ActivityLog::default(),
            disk: Arc::default(),
            text_index: None,
            history_open: false,
            rules_cache: None,
            tool_texts: Default::default(),
            unreadable: Vec::new(),
            snippets_in_files: true,
            snippet_aside: Vec::new(),
            snippet_problem: None,
            newer_history: None,
            image_ops: std::collections::BTreeMap::new(),
            image_change: 0,
            scrub: crate::db::Scrub::None,
            scrub_change: 0,
            save_seq: 0,
            finished_seq: 0,
            saver: None,
            unsaved_key: false,
            save_error: None,
            retry_at: 0,
        }
    }

    /// `file` is there but couldn't be read (`e` is not NotFound): keep the defaults for this
    /// session and never write it.
    fn note_unreadable(&mut self, file: &'static str, e: &dyn std::fmt::Display) {
        eprintln!("{file} couldn't be read ({e}); it won't be saved over this session");
        self.unreadable.push((file, e.to_string()));
    }

    /// May `file` be written? Not when it couldn't be read at start.
    pub fn may_write(&self, file: &str) -> bool {
        !self.unreadable.iter().any(|(f, _)| *f == file)
    }

    pub fn default_dir() -> Option<PathBuf> {
        if let Some(d) = std::env::var_os("CLIPCRAFT_DATA_DIR") {
            return Some(PathBuf::from(d));
        }
        Self::default_dir_unset()
    }

    /// The real data folder: what [`Store::default_dir`] gives with `CLIPCRAFT_DATA_DIR` unset
    /// (the data guard compares against it, #288). Reads nothing and creates nothing.
    pub fn default_dir_unset() -> Option<PathBuf> {
        real_default_dir()
    }

    /// Every folder that holds the person's real data, whichever this run would pick: the data
    /// guard refuses all of them (#288, #512). Reads nothing and creates nothing.
    pub fn real_dirs() -> Vec<PathBuf> {
        #[cfg(all(target_os = "macos", not(feature = "app-store")))]
        if let Some(h) = dirs::home_dir() {
            return vec![
                clipcraft_bridge::folders::website_dir(&h),
                clipcraft_bridge::folders::shared_dir(&h),
            ];
        }
        Self::default_dir_unset().into_iter().collect()
    }

    /// The person's data, from [`Store::default_dir`].
    pub fn load() -> Self {
        Self::load_from(Self::default_dir())
    }

    /// The data in `dir` (None: memory only), loaded as the app loads it. A file that is there
    /// but can't be read as JSON is kept aside (see [`read_or_set_aside`]) rather than replaced
    /// by the next save.
    pub fn load_from(dir: Option<PathBuf>) -> Self {
        let mut s = Self::empty(dir.clone());
        // The folder files read (#273), and whether `snippets.json` is to move to files.
        let mut entries = None;
        let mut migrate = false;
        s.vault = crate::secrets::Vault::System;
        if let Some(dir) = &dir {
            match read_or_set_aside(dir, "secrets.json", |b| serde_json::from_slice(b).ok()) {
                Ok(Some(v)) => s.secrets = v,
                Ok(None) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => s.note_unreadable("secrets.json", &e),
            }
            // Only its owner may open the data folder and its files (Unix: 0700 / 0600).
            let _ = crate::private::dir(dir);
            crate::private::tighten_data_dir(dir);
            let _ = crate::private::dir(&dir.join("images"));
            match read_or_set_aside(dir, "settings.json", Settings::from_file) {
                Ok(Some(v)) => s.settings = v,
                Ok(None) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    // No settings saved yet: a new install, so show the welcome.
                    s.first_run = true;
                    s.settings = first_install_settings();
                }
                Err(e) => s.note_unreadable("settings.json", &e),
            }
            // The catalogue revision this install started at, set once (tours spec §8.2): a
            // new install starts at 0, so every tour is new to it; one from before tours at the
            // current revision, so nothing old is offered as new.
            if s.settings.tours.start_rev.is_none() {
                s.settings.tours.start_rev = Some(crate::tours::start_rev_for(s.first_run));
                s.touch();
            }
            s.ai_activity = crate::ai_activity::ActivityLog::load(Some(dir), now_secs());
            s.load_history(dir);
            // Starter snippets come in the computer's language.
            crate::i18n::set_language(s.settings.language);
            match crate::snippet_files::load(dir) {
                Ok(Some(l)) => {
                    s.snippet_aside = l.aside;
                    entries = Some(l.entries);
                }
                // No `snippets` folder yet: the snippets are in `snippets.json` (0.9.0), or this
                // is a new install.
                Ok(None) => match read_or_set_aside(dir, crate::snippet_files::LEGACY, |b| {
                    serde_json::from_slice(b).ok()
                }) {
                    Ok(Some(v)) => {
                        s.folders = v;
                        s.snippets_in_files = false;
                        migrate = true;
                    }
                    Ok(None) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        s.folders = starter_folders(&mut s.next_id);
                    }
                    Err(e) => {
                        // As if it were missing for this session, but never saved over, and
                        // never moved to files: `snippets/` would hide it from the next start.
                        s.note_unreadable("snippets.json", &e);
                        s.snippets_in_files = false;
                        s.folders = starter_folders(&mut s.next_id);
                    }
                },
                Err(e) => {
                    // The `snippets` folder is there but can't be read: nothing is written
                    // into it this session.
                    s.note_unreadable("snippets/", &e);
                    s.folders = starter_folders(&mut s.next_id);
                }
            }
        }
        for c in &s.clips {
            s.next_id = s.next_id.max(c.id + 1);
        }
        for x in &s.secrets {
            s.next_id = s.next_id.max(x.id + 1);
        }
        s.next_id_past_images();
        s.init_fingerprints();
        for f in &s.folders {
            s.next_id = s.next_id.max(f.id + 1);
            for sn in &f.snippets {
                s.next_id = s.next_id.max(sn.id + 1);
            }
        }
        if let Some(entries) = entries {
            let a = crate::snippet_files::assemble(entries, &mut s.next_id);
            if let Some(dir) = &dir {
                crate::snippet_files::copy_pictures(dir, &a.new_snippet_ids);
            }
            s.folders = a.folders;
            s.disk.lock_or_recover().snippet_files.known = a.known;
            // A copied file got new ids: they are saved with the next save.
            if a.reassigned {
                s.touch();
            }
        }
        // Folders in folders and loose snippets (#229): a file from 0.9.0 has neither, and a
        // hand-edited one may have a tree that doesn't hold together. Nothing is written until
        // something changes, and a "No folder" holder nobody used is never written.
        crate::folder_tree::repair(&mut s.folders);
        if migrate && let Some(dir) = &dir {
            s.move_snippets_to_files(dir);
        }
        if !s.folders.is_empty() {
            s.ensure_loose();
        }
        s
    }

    /// Move the snippets from `snippets.json` to one file per folder (#273), once: see
    /// [`crate::snippet_files::migrate`]. If that can't be done, the snippets stay in
    /// `snippets.json`, which keeps being saved, and About says why.
    fn move_snippets_to_files(&mut self, dir: &std::path::Path) {
        let folders = crate::folder_tree::for_disk(&self.folders);
        match crate::snippet_files::migrate(dir, &folders) {
            Ok(m) => {
                self.snippets_in_files = true;
                self.disk.lock_or_recover().snippet_files.known = m.known;
                if let Some(w) = m.warning {
                    eprintln!("snippets.json couldn't be renamed after the move: {w}");
                    self.snippet_problem = Some(SnippetProblem::NotRenamed(w));
                }
            }
            Err(why) => {
                eprintln!("snippets couldn't move to files ({why}); staying with snippets.json");
                self.snippet_problem = Some(SnippetProblem::Stayed(why.to_string()));
            }
        }
    }

    /// The history, from `dir/history.db` (SQLite). An older `history.json` is moved into an
    /// empty database once and then kept as `history.json.migrated`.
    ///
    /// A `history.db` that is there but can't be opened (no permission, not a database, locked)
    /// or can't be read to the end (an I/O error, a corrupt page, a bad row) is listed in
    /// `unreadable` and left exactly as it is: `db` stays None, so this session keeps its
    /// history in memory only and writes nothing, neither to the database nor a `history.json`
    /// in its place. A database that isn't there is made new, as on a first start. One saved
    /// by a newer ClipCraft (a schema version this build doesn't know) is treated the same way,
    /// with its own sentence in the toast (`newer_history`).
    fn load_history(&mut self, dir: &std::path::Path) {
        let path = dir.join("history.db");
        let old_json = dir.join("history.json");
        // Was it there? If even that can't be told, it may be: treat it as there.
        let existed = path.try_exists().unwrap_or(true);
        let mut db = match crate::db::HistoryDb::open(&path) {
            Ok(db) => db,
            Err(e @ crate::db::OpenError::Newer { .. }) => {
                // Saved by a newer ClipCraft: never migrated down nor written by this one.
                eprintln!("{e}; history is kept in memory only");
                self.newer_history = Some(e.to_string());
                return;
            }
            Err(e) if existed => return self.note_unreadable("history.db", &e),
            Err(e) => {
                // Not there and can't be made (a read-only folder): nothing on disk to lose.
                eprintln!("history.db couldn't be made ({e}); history is kept in memory only");
                return;
            }
        };
        let empty = match db.is_empty() {
            Ok(empty) => empty,
            Err(e) => return self.note_unreadable("history.db", &e),
        };
        if empty && old_json.exists() {
            if let Some(v) = std::fs::read(&old_json)
                .ok()
                .and_then(|b| serde_json::from_slice::<HistoryFile>(&b).ok())
            {
                self.clips = v.clips;
                self.next_id = v.next_id.max(1);
                if v.hash_scheme < HASH_SCHEME {
                    rehash_clips(&mut self.clips);
                }
                if db.sync(&self.clips, self.next_id).is_ok()
                    && let Err(e) = std::fs::rename(&old_json, dir.join("history.json.migrated"))
                {
                    // Harmless: an old history.json is only taken into an empty database.
                    eprintln!("history.json couldn't be renamed after moving it in: {e}");
                }
            }
        } else {
            // The schema (and the rows' hashes) were brought up to date by `open`.
            match db.load() {
                Ok((clips, next_id)) => {
                    self.clips = clips;
                    self.next_id = next_id.max(1);
                }
                // Part read: what is in the file isn't all known, so nothing is written to it.
                Err(e) => return self.note_unreadable("history.db", &e),
            }
        }
        self.text_index = Some(Arc::new(db.text_index()));
        self.disk.lock_or_recover().db = Some(db);
        self.history_open = true;
    }

    /// Is a history database open (false: the history is kept in memory only)?
    pub fn has_history_db(&self) -> bool {
        self.history_open
    }

    /// Can "Set the old history aside and start fresh…" be offered? Only when history.db is
    /// there but couldn't be read, or was saved by a newer ClipCraft: never for a history that
    /// works.
    pub fn history_can_be_set_aside(&self) -> bool {
        !self.may_write("history.db") || self.newer_history.is_some()
    }

    /// The name history.db gets when set aside at `secs` ([`Store::set_history_aside`]).
    pub fn history_aside_name(secs: u64) -> String {
        format!("history.db.unreadable-{secs}")
    }

    /// "Set the old history aside and start fresh…": close any connection, rename history.db
    /// and its `-wal` and `-shm` files together to [`Store::history_aside_name`] (with the same
    /// endings), then make a new history.db holding this session's items. Nothing is deleted.
    /// Returns the new name. Refused (and nothing touched) when it isn't offered, or when a
    /// file of that name is there already; if one of the renames fails, those done are undone.
    pub fn set_history_aside(&mut self, secs: u64) -> Result<String, SetAsideError> {
        if !self.history_can_be_set_aside() {
            return Err(SetAsideError::NotNeeded);
        }
        let Some(dir) = self.data_dir.clone() else {
            return Err(SetAsideError::NoDataFolder);
        };
        // No connection may hold the files while they move (there is none when the history
        // couldn't be read, but make sure). The disk lock is held to the end, so no save
        // writes meanwhile.
        let disk = self.disk.clone();
        let mut disk = disk.lock_or_recover();
        // No snapshot taken before now may write into the new database afterwards.
        disk.skip_up_to(self.save_seq);
        disk.db = None;
        self.text_index = None;
        self.history_open = false;
        let name = Self::history_aside_name(secs);
        let path = dir.join("history.db");
        let aside = dir.join(&name);
        let moves: Vec<(PathBuf, PathBuf)> = ["", "-wal", "-shm"]
            .iter()
            .map(|end| {
                (
                    crate::db::sidecar(&path, end),
                    crate::db::sidecar(&aside, end),
                )
            })
            .collect();
        for (_, to) in &moves {
            if to.try_exists().unwrap_or(true) {
                return Err(SetAsideError::Taken(to.clone()));
            }
        }
        let mut done: Vec<&(PathBuf, PathBuf)> = Vec::new();
        for (i, m) in moves.iter().enumerate() {
            match std::fs::rename(&m.0, &m.1) {
                Ok(()) => done.push(m),
                // No log beside it: fine (the database itself must be there).
                Err(e) if i > 0 && e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    // Put back what moved, so the database and its log stay together.
                    for (from, to) in done.iter().rev() {
                        if let Err(e) = std::fs::rename(to, from) {
                            eprintln!("couldn't move {} back: {e}", to.display());
                        }
                    }
                    return Err(SetAsideError::Move {
                        path: m.0.clone(),
                        source: e,
                    });
                }
            }
        }
        eprintln!("history.db set aside as {}", aside.display());
        self.unreadable.retain(|(f, _)| *f != "history.db");
        self.newer_history = None;
        // A new database, with this session's items in it.
        let mut db = crate::db::HistoryDb::open(&path)?;
        db.sync(&self.clips, self.next_id)?;
        self.text_index = Some(Arc::new(db.text_index()));
        disk.db = Some(db);
        self.history_open = true;
        self.touch();
        Ok(name)
    }

    /// Keep new ids above every picture in `images/`, which is named by its item's id: a
    /// picture of a history that couldn't be read (or was set aside) is never written over.
    fn next_id_past_images(&mut self) {
        let Some(dir) = &self.data_dir else { return };
        let Ok(entries) = std::fs::read_dir(dir.join("images")) else {
            return;
        };
        for e in entries.flatten() {
            if let Some(id) = e
                .file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(".png"))
                .and_then(|n| n.parse::<u64>().ok())
            {
                self.next_id = self.next_id.max(id.saturating_add(1));
            }
        }
    }
}

/// The website edition on macOS: its own folder, or the one it shares with the Mac App Store
/// edition once its data moved there (#512).
#[cfg(all(target_os = "macos", not(feature = "app-store")))]
fn real_default_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| clipcraft_bridge::folders::website_data_dir(&h))
}

/// Every other build (the store edition's `data_dir` is already its container).
#[cfg(not(all(target_os = "macos", not(feature = "app-store"))))]
fn real_default_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("ClipCraft"))
}
