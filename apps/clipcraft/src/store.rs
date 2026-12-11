//! Data model: clipboard history, snippet folders and settings, plus saving to disk
//! and the sensitive-content detector (card numbers, passwords, secret keys).

use crate::sync::LockExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

// The plain data types are in `clipcraft-model`; they are re-exported here, so the rest of the app
// keeps reaching them as `store::Clip`, `store::Folder` and so on.
#[cfg(test)]
pub use clipcraft_model::TrayIconStyle;
pub use clipcraft_model::{
    AppRef, ClearEvery, Clip, ClipData, ConfidentialAction, Folder, Highlight, OpenMode,
    PopupPosition, Rich, SearchMode, Sensitive, SensitiveAction, Settings, Snippet, SnippetRef,
    SortBy, ThemeChoice, TrayIconMark, default_picture_name,
};
// The date forms and the local time zone are in `clipcraft-model` too (`dates`), for the same
// reason.
#[cfg(test)]
pub use clipcraft_model::dates::parse_local_time;
#[cfg(test)]
use clipcraft_model::dates::{MONTHS, shown_date_at};
pub(crate) use clipcraft_model::dates::{day_month_year, local_datetime, shown_date_seen_at};
pub use clipcraft_model::dates::{local_time, local_zone, shown_day};
// The content hashes saved in `history.db` (#127).
pub use clipcraft_model::hash::{
    HASH_SCHEME, hash_files, hash_image, hash_text, rehash_clips, secret_hash,
};
// What is not as it should be after the move of the snippets to files (#273), and the snippets a
// new install starts with.
pub use clipcraft_snippets::{SnippetProblem, starter_folders};
// A text a source brings for the history (see `Store::import_text`).
pub use clipcraft_import::ImportText;

/// Why a secret couldn't be added, read, changed or deleted.
#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    /// Without the saved names, a new id could be one already used in the vault.
    #[error("secrets.json couldn't be read, so no secret can be added now")]
    NamesUnreadable,
    #[error("this secret no longer exists")]
    Unknown,
    #[error("the new value is empty")]
    EmptyValue,
    /// The system's secure store refused (its own words).
    #[error(transparent)]
    Vault(#[from] crate::secrets::VaultError),
}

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

/// One thing a save couldn't write.
#[derive(Debug, thiserror::Error)]
pub enum SaveFailure {
    #[error("history.db: {0}")]
    History(#[source] rusqlite::Error),
    #[error("{file}: {source}")]
    File {
        file: &'static str,
        source: std::io::Error,
    },
    /// One folder's file under `snippets/` (#273).
    #[error("{path}: {source}")]
    Snippet {
        path: String,
        source: std::io::Error,
    },
    #[error("images/{id}.png: {source}")]
    Image { id: u64, source: image::ImageError },
    #[error("fingerprint.key: {0}")]
    Key(#[source] std::io::Error),
    /// The save thread panicked while writing (the next save tries again).
    #[error("the save stopped unexpectedly")]
    Panicked,
}

/// What [`Store::save`] couldn't write. The store stays dirty, so the next save tries again.
#[derive(Debug, thiserror::Error)]
#[error("{}", join_failures(.0))]
pub struct SaveError(pub Vec<SaveFailure>);

fn join_failures(f: &[SaveFailure]) -> String {
    f.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

/// After a save that failed, the next one waits this long (seconds), so a full disk isn't
/// written to twice a second.
pub const SAVE_RETRY_SECS: u64 = 5;

/// The time now, in Unix seconds. A `--screenshot` run answers its pinned clock instead
/// (`CLIPCRAFT_NOW`, see `hooks::now`), so check pictures don't change with the clock (#131).
pub fn now_secs() -> u64 {
    if let Some(t) = crate::hooks::now() {
        return t;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// What happened to the last copy (shown in Settings → Exclusions, and for a few seconds in
/// the status bar).
#[derive(Clone, Debug, Default)]
pub struct LastCopy {
    pub app: Option<String>,
    pub saved: bool,
    pub reason: &'static str,
    /// When (`now_secs`); 0 before the first copy.
    pub at: u64,
}

/// What an import may still add to the history (see [`Store::import_room`]).
pub struct ImportRoom {
    seen: std::collections::HashSet<u64>,
    room: usize,
    /// The highest place a pin has now: imported pins that come with a place go after it.
    pin_base: u32,
}

/// What an import does with one text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportVerdict {
    /// Added; `hidden`: it looks like a password or key, so it is kept temporary and hidden.
    Add { hidden: bool },
    /// The same text is already in the history (or came twice in the file).
    Already,
    /// Looks like a password or key, and Settings says never to keep those.
    LooksSecret,
    /// "Don't save text like this" matches it.
    Ignored,
    /// It is the value of a saved secret.
    SavedSecret,
    /// The history is full (nothing is removed to make room).
    Full,
    /// Saving text is off in Settings.
    SavingOff,
    /// Blank.
    Empty,
    /// Older than "Keep for N days": it would be removed again at once.
    TooOld,
}

/// The settings of a new install: the defaults, plus what the system already says about the
/// person (Reduce motion, #42). The system is asked here; `Settings` itself makes no system call.
pub fn first_install_settings() -> Settings {
    Settings::first_install(crate::platform::system_reduces_motion().unwrap_or(false))
}

#[derive(Default, Serialize, Deserialize)]
struct HistoryFile {
    next_id: u64,
    clips: Vec<Clip>,
    /// The scheme of the clips' hashes ([`HASH_SCHEME`]); 0 (missing) for 0.6.0 and earlier.
    #[serde(default)]
    hash_scheme: u32,
}

pub struct Store {
    pub clips: Vec<Clip>,
    pub folders: Vec<Folder>,
    pub settings: Settings,
    pub next_id: u64,
    /// Hash of whatever we last saw on (or put on) the system clipboard.
    pub last_seen: u64,
    /// The copies ClipCraft itself makes to read a selection (#375), which the watcher leaves
    /// alone; not saved.
    pub(crate) selection_claim: crate::selection::Claim,
    pub paused: bool,
    pub dirty: bool,
    /// Decoded images, loaded on demand: id -> (width, height, rgba).
    pub images: HashMap<u64, Arc<(usize, usize, Vec<u8>)>>,
    pub data_dir: Option<PathBuf>,
    /// How the reading of text from pictures went last (#325); not saved.
    pub ocr_status: crate::ocr::OcrStatus,
    /// Why the system's recogniser can't be used right now, if it can't (#325); not saved.
    pub ocr_unavailable: Option<&'static str>,
    /// Pictures the recogniser was given since the app started (a failed one waits for the next
    /// start, #325); not saved.
    pub ocr_tried: std::collections::HashSet<u64>,
    /// Bumped whenever the history changes (so the UI can notice).
    pub version: u64,
    /// Bumped by every Clear history (by hand, periodic, on quit or by a reset). A pending
    /// "Undo" from before a clear is dropped: what was cleared can't come back.
    pub clears: u64,
    /// Ids that the monitor should clear from the system clipboard after expiring.
    pub expired_hashes: Vec<u64>,
    /// Names of the saved secrets (their values live in `vault`).
    pub secrets: Vec<crate::secrets::SecretMeta>,
    pub vault: crate::secrets::Vault,
    /// (hash, when) — wipe the clipboard at `when` if it still holds that text.
    pub clipboard_wipes: Vec<(u64, u64)>,
    /// Key for recognizing secret values (from the vault).
    pub fp_key: Option<crate::secrets::FpKey>,
    /// `fp_key` is for this session only (`fingerprint.key` couldn't be read): no fingerprint
    /// made with it is saved, since it wouldn't match once the file reads again.
    fp_key_session_only: bool,
    /// Apps seen in front lately (for the Exclude list), newest first; not saved.
    pub recent_apps: Vec<AppRef>,
    /// No settings were saved yet: show the welcome.
    pub first_run: bool,
    /// The app in front when the copy being added was made (set by the clipboard watcher).
    pub copy_source: Option<AppRef>,
    /// Skip the next copy ("Ignore next copy" in the menu).
    pub ignore_next: bool,
    /// What happened to the last copy (for the Exclusions page).
    pub last_copy: LastCopy,
    /// The newest copy the tray icon may react to (#232); not saved.
    pub copy_feedback: crate::feedback::Last,
    /// Copies that became temporary by themselves and haven't been announced yet (#364); the
    /// window takes them (`temp_notice::drain`). Never the text. Not saved.
    pub temp_events: Vec<crate::temp_notice::TempEvent>,
    /// Clients asking to pair with AI tools, waiting for an answer in Settings (#314); not saved.
    pub ai_pairing: clipcraft_model::ai_tools::PairingQueue,
    /// Changes of snippets an AI tool asked for and the person has not answered yet (#316); not
    /// saved.
    pub ai_confirm: crate::ai_bridge::ConfirmQueue,
    /// The automatic backup in hand and how the last one went (#328); not saved.
    pub auto_run: crate::auto_backup::Run,
    /// How each paired tool's file tools find their files, by client id, as the tool last said
    /// (#358); not saved.
    pub ai_file_modes: HashMap<String, clipcraft_bridge::files::FileModeNote>,
    /// What the clipboard tools of AI tools added and pinned, for their limits (#318); not saved.
    pub ai_marks: crate::ai_bridge::ToolMarks,
    /// What AI tools asked for, kept 7 days in `ai_activity.jsonl` (#314).
    pub ai_activity: crate::ai_activity::ActivityLog,
    /// The history database and what is known of the files on disk, behind their own lock so
    /// a save writes with the store unlocked (see `save.rs`).
    pub(crate) disk: Arc<std::sync::Mutex<crate::save::Disk>>,
    /// `disk` has a history database open (kept here so drawing never waits for a save).
    history_open: bool,
    /// Asks history.db's full-text index (#234); None without a history database.
    pub(crate) text_index: Option<Arc<crate::text_index::TextIndex>>,
    /// Compiled "ignore text matching" patterns (the matcher the sensitive-text rules share,
    /// #360), and the settings text they were built from.
    /// The sensitive-text rules, compiled, and the settings text they were built from.
    rules_cache: Option<(String, std::sync::Arc<crate::rules::RuleSet>)>,
    /// The texts AI tools put on the clipboard or in the history themselves in this run (#360),
    /// so that what a tool is told about them never depends on the folders kept away from AI
    /// tools (`ai_bridge::withheld`). In memory only.
    pub(crate) tool_texts: crate::ai_bridge::withheld::ToolTexts,
    /// Data files that are there but couldn't be read at start (permission denied, an I/O
    /// error), with the system's words: this session uses the defaults in their place and never
    /// writes them, so the next save can't replace what is in them.
    pub unreadable: Vec<(&'static str, String)>,
    /// Snippets are kept as one file per folder in `snippets/` (#273). False while they are
    /// still in `snippets.json`: it couldn't be read, or moving them to files failed.
    pub snippets_in_files: bool,
    /// Folder files that couldn't be read as a folder at start (file, why). Each was set aside
    /// (or left alone, if it couldn't be read at all); the other folders loaded.
    pub snippet_aside: Vec<(String, String)>,
    /// Why the snippets are still in `snippets.json`, or what is left to do after moving them:
    /// said in About -> "Is everything working?".
    pub snippet_problem: Option<SnippetProblem>,
    /// history.db was saved by a newer ClipCraft (the reason, in the system's words): this
    /// session keeps history in memory and never writes it (said in the start-up toast).
    pub newer_history: Option<String>,
    /// Pictures whose file the next save writes or deletes, with the change number of that
    /// request (a newer request for the same picture replaces it).
    image_ops: std::collections::BTreeMap<u64, (u64, crate::save::ImageOp)>,
    /// The last change number given to `image_ops`.
    image_change: u64,
    /// What the next save must remove from history.db's files beyond the rows themselves
    /// (after "Clear history", "Save to Secrets", "Make temporary", quitting), and the number
    /// of the last such request: it is dropped only once a save did it for that request.
    scrub: crate::db::Scrub,
    scrub_change: u64,
    /// The last save number given out by [`Store::begin_save`], and the newest one whose
    /// result [`Store::finish_save`] took.
    pub(crate) save_seq: u64,
    pub(crate) finished_seq: u64,
    /// The background save thread, once started (`save::Saver::spawn`). Without it,
    /// [`Store::save_in_background`] saves in place.
    pub(crate) saver: Option<crate::save::Saver>,
    /// The fingerprint key couldn't be written (`KeyOrigin::Unsaved`): the next save tries again.
    unsaved_key: bool,
    /// What the last save couldn't write, in the system's words (None: everything it had to
    /// write went to disk). The window shows it once in an error toast.
    pub save_error: Option<String>,
    /// No save is due before this time (seconds) after one failed (see [`Store::save_due`]).
    retry_at: u64,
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
        dirs::data_dir().map(|d| d.join("ClipCraft"))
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

    /// The folder that holds the snippets that are in no folder, made if it isn't there yet.
    pub fn ensure_loose(&mut self) -> u64 {
        if let Some(f) = crate::folder_tree::loose(&self.folders) {
            return f.id;
        }
        let id = self.new_id();
        crate::folder_tree::ensure_loose(&mut self.folders, || id)
    }

    /// Where a new snippet goes when no folder was asked for: the first folder, else "No folder".
    pub fn default_folder_id(&self) -> Option<u64> {
        self.folders
            .iter()
            .find(|f| !f.loose)
            .or_else(|| self.folders.first())
            .map(|f| f.id)
    }

    /// How a folder is shown where there is room for a path: "Folder › Sub-folder", the name of
    /// a top-level folder, nothing for "No folder".
    pub fn folder_path(&self, id: u64) -> String {
        crate::folder_tree::path_label(&self.folders, id)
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

    /// "Export history…": saved text items as `[copied, text, pinned]`, with `copied` as
    /// `local_time` writes it.
    pub fn history_export(&self) -> serde_json::Result<Vec<u8>> {
        // `[copied, text, pinned]`, as it always was; a pin with a title has it as a fourth
        // element (#228). The pinned items come in the order they are shown.
        let mut texts: Vec<serde_json::Value> = Vec::new();
        for c in self.clips_pins_in_order() {
            if c.sensitive.is_some() {
                continue;
            }
            let Some(t) = c.text() else { continue };
            let mut row = vec![
                serde_json::Value::String(local_time(c.created)),
                serde_json::Value::String(t.to_string()),
                serde_json::Value::Bool(c.pinned),
            ];
            if let Some(title) = c.pin_title() {
                row.push(serde_json::Value::String(title.to_string()));
            }
            texts.push(serde_json::Value::Array(row));
        }
        serde_json::to_vec_pretty(&texts)
    }

    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.version += 1;
        self.note_kept_links();
    }

    /// Is a save due at `now`? When something changed, but not again within
    /// [`SAVE_RETRY_SECS`] of a save that failed.
    pub fn save_due(&self, now: u64) -> bool {
        self.dirty && now >= self.retry_at
    }

    /// Write what changed to disk, on this thread, with the store borrowed: tests and tools.
    /// The app saves through [`Store::save_in_background`] and [`crate::save::save_now`], which
    /// write with the store unlocked. What couldn't be written (a full disk, a read-only
    /// folder) is returned and kept in `save_error`, and the store stays dirty, so the next
    /// save tries all of it again. A file that couldn't be read at start is never written
    /// (see `unreadable`).
    pub fn save(&mut self) -> Result<(), SaveError> {
        match self.begin_save() {
            Some(job) => {
                let out = job.run();
                self.finish_save(out)
            }
            None => Ok(()),
        }
    }

    /// If a save is due ([`Store::save_due`]), hand a snapshot to the save thread, which writes
    /// it with the store unlocked; a failure ends up in `save_error`. Cheap: the caller may hold
    /// the lock. Without a save thread (not started, or couldn't be), saves in place.
    pub fn save_in_background(&mut self, now: u64) {
        if !self.save_due(now) {
            return;
        }
        match self.saver.clone() {
            Some(saver) => {
                if let Some(job) = self.begin_save() {
                    saver.submit(job);
                }
            }
            None => {
                let _ = self.save();
            }
        }
    }

    /// Step 1 of a save (see `save.rs`): a snapshot of everything that goes to disk, numbered
    /// after every earlier one. The store counts as saved from here (`dirty` is false) until
    /// [`Store::finish_save`] says otherwise; a change meanwhile marks it dirty again. None
    /// without a data folder (a memory-only store): nothing to write.
    pub fn begin_save(&mut self) -> Option<crate::save::SaveJob> {
        use crate::save::JsonFile;
        // A hidden item keeps no formatting (#220), whichever way it became hidden.
        for c in self.clips.iter_mut().filter(|c| c.sensitive.is_some()) {
            c.rich = None;
        }
        let Some(dir) = self.data_dir.clone() else {
            self.dirty = false;
            return None;
        };
        self.dirty = false;
        self.save_seq += 1;
        let mut files = Vec::new();
        if self.snippets_in_files {
            if self.may_write("snippets/") {
                files.push(JsonFile::SnippetFiles(crate::folder_tree::for_disk(
                    &self.folders,
                )));
            }
        } else if self.may_write("snippets.json") {
            files.push(JsonFile::Snippets(crate::folder_tree::for_disk(
                &self.folders,
            )));
        }
        if self.may_write("settings.json") {
            // The old `ignore_patterns` key is written from the "Don't save" rules, so an older
            // ClipCraft reading the file still does not save what it did not save before (#367).
            let mut settings = self.settings.clone();
            settings.sync_ignore_patterns();
            files.push(JsonFile::Settings(Box::new(settings)));
        }
        // Only names and dates; the values are in the system's secure store.
        if self.may_write("secrets.json") {
            files.push(JsonFile::Secrets(self.secrets.clone()));
        }
        Some(crate::save::SaveJob {
            seq: self.save_seq,
            dir,
            disk: self.disk.clone(),
            // Sensitive items live in memory only and are never written to disk.
            clips: self
                .clips
                .iter()
                .filter(|c| c.sensitive.is_none())
                .cloned()
                .collect(),
            next_id: self.next_id,
            files,
            images: self
                .image_ops
                .iter()
                .map(|(id, (change, op))| (*id, *change, op.clone()))
                .collect(),
            key: self.fp_key.filter(|_| self.unsaved_key),
            scrub: (self.scrub_change, self.scrub),
        })
    }

    /// Have the next save remove at least `how` of what was deleted from history.db's files
    /// (see [`crate::db::Scrub`]), with the store unlocked like the rest of the save.
    pub(crate) fn request_scrub(&mut self, how: crate::db::Scrub) {
        self.scrub = self.scrub.max(how);
        self.scrub_change += 1;
        self.dirty = true;
    }

    /// The scrub still waiting for a save (tests).
    #[cfg(test)]
    pub(crate) fn pending_scrub(&self) -> crate::db::Scrub {
        self.scrub
    }

    /// Step 3 of a save: take what [`crate::save::SaveJob::run`] did. A superseded job wrote
    /// nothing, and the newer one reports instead. A result older than one already taken
    /// still says which pictures and key are on disk, but not whether saving works: the newer
    /// result said that (so an old failure can't show the toast after a newer save worked).
    pub fn finish_save(&mut self, out: crate::save::SaveOutcome) -> Result<(), SaveError> {
        if out.superseded {
            return Ok(());
        }
        let stale = out.seq < self.finished_seq;
        self.finished_seq = self.finished_seq.max(out.seq);
        if out
            .scrubbed
            .is_some_and(|change| change == self.scrub_change)
        {
            self.scrub = crate::db::Scrub::None;
        }
        for (id, change) in out.images_done {
            // Unless the picture was asked for again since (put back, or deleted).
            if self.image_ops.get(&id).is_some_and(|(c, _)| *c == change) {
                self.image_ops.remove(&id);
            }
        }
        if let Some((key, written)) = out.key
            && self.unsaved_key
            && self.fp_key == Some(key)
        {
            self.unsaved_key = false;
            // Written now: fingerprints made with it may be saved from here on.
            // Otherwise the file holds another key now, and it stays this session's.
            self.fp_key_session_only = !written;
        }
        if stale {
            return Ok(());
        }
        self.saved(out.failed)
    }

    /// No save taken before now writes anything (a factory reset starts over); the store is
    /// marked dirty, so the next save writes what it holds now. Waits for a save being written.
    pub(crate) fn drop_pending_saves(&mut self) {
        self.disk.lock_or_recover().skip_up_to(self.save_seq);
        self.dirty = true;
    }

    /// Record how a save went: done, or what failed (logged once, kept for the toast). On
    /// success `dirty` is left as it is: a change made while writing still needs a save.
    fn saved(&mut self, failed: Vec<SaveFailure>) -> Result<(), SaveError> {
        if failed.is_empty() {
            if self.save_error.take().is_some() {
                eprintln!("saved again after the failure above");
            }
            self.retry_at = 0;
            return Ok(());
        }
        let e = SaveError(failed);
        let text = e.to_string();
        if self.save_error.as_deref() != Some(text.as_str()) {
            eprintln!("could not save: {text}; will try again");
        }
        self.save_error = Some(text);
        self.dirty = true;
        self.retry_at = now_secs() + SAVE_RETRY_SECS;
        Err(e)
    }

    /// Keep picture `id` in memory; the next save writes it to `images/<id>.png` (and, if that
    /// fails, the one after, reporting the failure).
    pub(crate) fn put_image(&mut self, id: u64, img: Arc<(usize, usize, Vec<u8>)>) {
        self.images.insert(id, img.clone());
        if self.data_dir.is_some() {
            self.image_change += 1;
            self.image_ops
                .insert(id, (self.image_change, crate::save::ImageOp::Write(img)));
            self.dirty = true;
        }
    }

    /// Save a named secret into the secure store. Plain copies of it in the history are
    /// replaced by one entry that shows only the name (with a padlock).
    /// (The app calls [`add_secret_in`], which asks the vault with the store unlocked.)
    pub fn add_secret(&mut self, name: &str, value: &str) -> Result<u64, SecretError> {
        let id = self.new_secret_id()?;
        self.vault.set(id, value)?;
        Ok(self.secret_added(id, name, value))
    }

    /// The id for a new secret, if one may be added.
    fn new_secret_id(&mut self) -> Result<u64, SecretError> {
        if !self.may_write("secrets.json") {
            // Without the saved names, a new id could be one already used in the vault, and
            // saving it would write over that secret's value.
            return Err(SecretError::NamesUnreadable);
        }
        Ok(self.new_id())
    }

    /// The vault holds secret `id` now: list it under `name`.
    fn secret_added(&mut self, id: u64, name: &str, value: &str) -> u64 {
        if self.fp_key.is_none() {
            self.init_fingerprint_key();
        }
        let fp_mac = self
            .lasting_fp_key()
            .map(|k| crate::secrets::fingerprint(&k, value));
        let name = if name.trim().is_empty() {
            "Untitled secret"
        } else {
            name.trim()
        };
        self.secrets.push(crate::secrets::SecretMeta {
            id,
            name: name.to_string(),
            created: now_secs(),
            last_used: 0,
            uses: 0,
            fp: None,
            fp_mac,
        });
        if !self.absorb_plain_copies() {
            self.add_secret_ref(id);
        }
        self.touch();
        id
    }

    /// Which saved secret this text is, if any (its index), and through which scheme.
    pub(crate) fn find_secret(&self, text: &str) -> Option<(usize, crate::secrets::FpMatch)> {
        let key = self.fp_key?;
        if self.secrets.is_empty() {
            return None;
        }
        let mac = crate::secrets::fingerprint(&key, text);
        self.secrets
            .iter()
            .enumerate()
            .find_map(|(i, x)| x.matches(&key, &mac, text).map(|m| (i, m)))
    }

    /// Does the history show this text as an item of its own: a text item that is neither hidden
    /// (sensitive) nor temporary? An MCP render (#315) hands the clipboard over only then, so a
    /// copy the history never kept (from an app in Exclusions, marked confidential or
    /// short-lived by its app, made while saving was paused) is never handed over either.
    pub(crate) fn shows_text(&self, text: &str) -> bool {
        self.clips
            .iter()
            .any(|c| clip_is_shown(c) && c.text() == Some(text))
    }

    /// Which saved secret this text is, if any (without upgrading a 0.6.0 fingerprint).
    #[cfg(test)]
    pub fn secret_for_text(&self, text: &str) -> Option<u64> {
        self.find_secret(text).map(|(i, _)| self.secrets[i].id)
    }

    /// Like [`Self::secret_for_text`]; and a secret recognized by its 0.6.0 fingerprint gets
    /// the current one, now that its value is at hand (#127).
    pub(crate) fn recognize_secret(&mut self, text: &str) -> Option<u64> {
        let (i, how) = self.find_secret(text)?;
        if how == crate::secrets::FpMatch::Legacy
            && let Some(key) = self.lasting_fp_key()
        {
            self.secrets[i].set_fingerprint(crate::secrets::fingerprint(&key, text));
            self.touch();
        }
        Some(self.secrets[i].id)
    }

    /// Turn plain-text history items that equal a saved secret into its name-only entry
    /// (the newest copy keeps its place; extra copies are dropped). Returns true if any changed.
    pub fn absorb_plain_copies(&mut self) -> bool {
        if self.fp_key.is_none() || self.secrets.is_empty() {
            return false;
        }
        let mut changed = false;
        let mut i = 0;
        while i < self.clips.len() {
            let text = self.clips[i].text().map(str::to_owned);
            let sid = text.and_then(|t| self.recognize_secret(&t));
            if let Some(sid) = sid {
                changed = true;
                if self.clips.iter().any(|c| c.secret_id() == Some(sid)) {
                    self.clips.remove(i);
                    continue;
                }
                let c = &mut self.clips[i];
                c.data = ClipData::Secret { secret_id: sid };
                c.hash = secret_hash(sid);
                c.sensitive = None;
                c.expires_at = None;
            }
            i += 1;
        }
        if changed {
            // The plain copies may still be in history.db's log.
            self.request_scrub(crate::db::Scrub::Checkpoint);
            self.touch();
        }
        changed
    }

    /// At start-up: load the fingerprint key from ClipCraft's folder and tidy the history.
    /// This never opens the Keychain (so macOS never asks for a password when the app starts):
    /// a secret without a fingerprint, or with only a 0.6.0 one, gets the current one the
    /// first time it is used or shown (or, for a 0.6.0 one, when a plain copy matches it).
    pub fn init_fingerprints(&mut self) {
        let new = self.init_fingerprint_key();
        if new
            && self
                .secrets
                .iter()
                .any(crate::secrets::SecretMeta::has_fingerprint)
        {
            // Made with an older key: they are refreshed as each secret is used.
            for x in &mut self.secrets {
                x.clear_fingerprint();
            }
            self.touch();
        }
        self.absorb_plain_copies();
    }

    /// Load (or make) the fingerprint key into `fp_key`. True if it was made now, so the
    /// fingerprints saved before can't be checked. A `fingerprint.key` that is there but can't
    /// be read is left as it is, and listed in `unreadable` (said in the start-up toast): this
    /// session uses a key of its own and saves no fingerprint made with it, so the saved ones
    /// keep working once the file reads again.
    fn init_fingerprint_key(&mut self) -> bool {
        use crate::secrets::KeyOrigin;
        let (key, origin) = crate::secrets::local_fingerprint_key(self.data_dir.as_deref());
        self.fp_key = Some(key);
        self.fp_key_session_only =
            matches!(origin, KeyOrigin::SessionOnly(_) | KeyOrigin::Unsaved(_));
        self.unsaved_key = matches!(origin, KeyOrigin::Unsaved(_));
        self.unreadable.retain(|(f, _)| *f != "fingerprint.key");
        match &origin {
            KeyOrigin::SessionOnly(why) if self.data_dir.is_some() => {
                self.unreadable.push(("fingerprint.key", why.clone()));
            }
            // Said like any failed save; the next save writes it.
            KeyOrigin::Unsaved(why) => {
                self.save_error = Some(format!("fingerprint.key: {why}"));
                self.dirty = true;
            }
            _ => {}
        }
        matches!(origin, KeyOrigin::New | KeyOrigin::Unsaved(_))
    }

    /// The fingerprint key, if fingerprints made with it may be saved (see `fp_key_session_only`).
    fn lasting_fp_key(&self) -> Option<crate::secrets::FpKey> {
        self.fp_key.filter(|_| !self.fp_key_session_only)
    }

    /// Read a secret's value from the vault (only when the person uses or shows it), filling
    /// in its fingerprint if it had none, or only the 0.6.0 one.
    /// (The app calls [`read_secret_in`], which asks the vault with the store unlocked.)
    #[cfg(test)]
    pub fn read_secret(&mut self, id: u64) -> Result<String, SecretError> {
        let v = self.vault.get(id)?;
        self.secret_was_read(id, &v);
        Ok(v)
    }

    /// Secret `id` was read from the vault: fill in its fingerprint if it had none.
    fn secret_was_read(&mut self, id: u64, v: &str) {
        if let (Some(key), Some(m)) = (
            self.lasting_fp_key(),
            self.secrets.iter_mut().find(|x| x.id == id),
        ) && m.fp_mac.is_none()
        {
            m.set_fingerprint(crate::secrets::fingerprint(&key, v));
            self.absorb_plain_copies();
            self.touch();
        }
    }

    /// Write a new value for an existing secret ("Change value…", #61). The name, dates, use
    /// count and its history entry (with its pin) stay as they are: only the value in the vault
    /// and its fingerprint change. Nothing changes if the vault refuses the new value.
    /// (The app calls [`change_secret_value_in`], which asks the vault with the store unlocked.)
    #[cfg(test)]
    pub fn change_secret_value(&mut self, id: u64, value: &str) -> Result<(), SecretError> {
        self.may_change_secret(id, value)?;
        self.vault.set(id, value)?;
        self.secret_value_changed(id, value);
        Ok(())
    }

    fn may_change_secret(&self, id: u64, value: &str) -> Result<(), SecretError> {
        if !self.secrets.iter().any(|x| x.id == id) {
            return Err(SecretError::Unknown);
        }
        if value.is_empty() {
            return Err(SecretError::EmptyValue);
        }
        Ok(())
    }

    /// The vault holds a new value for secret `id` now.
    fn secret_value_changed(&mut self, id: u64, value: &str) {
        if self.fp_key.is_none() {
            self.init_fingerprint_key();
        }
        // (None with a session-only key: the new value gets its fingerprint when next used.)
        let fp_mac = self
            .lasting_fp_key()
            .map(|k| crate::secrets::fingerprint(&k, value));
        if let Some(m) = self.secrets.iter_mut().find(|x| x.id == id) {
            m.fp = None;
            m.fp_mac = fp_mac;
        }
        // Plain copies of the new value in the history now show as this secret.
        self.absorb_plain_copies();
        self.touch();
    }

    /// (The app calls [`delete_secret_in`], which asks the vault with the store unlocked.)
    #[cfg(test)]
    pub fn delete_secret(&mut self, id: u64) -> Result<(), SecretError> {
        self.vault.delete(id)?;
        self.secret_deleted(id);
        Ok(())
    }

    /// The vault no longer holds secret `id`.
    fn secret_deleted(&mut self, id: u64) {
        self.secrets.retain(|x| x.id != id);
        self.clips.retain(|c| c.secret_id() != Some(id));
        self.touch();
    }

    /// Read a secret's value and count it as used.
    #[cfg(test)]
    pub fn use_secret(&mut self, id: u64) -> Result<String, SecretError> {
        let v = self.read_secret(id)?;
        self.secret_used(id);
        Ok(v)
    }

    /// Count secret `id` as used (nothing, if it is no longer saved).
    fn secret_used(&mut self, id: u64) {
        let Some(m) = self.secrets.iter_mut().find(|x| x.id == id) else {
            return;
        };
        m.uses += 1;
        m.last_used = now_secs();
        if self.settings.sort_by == SortBy::LastUsed {
            self.add_secret_ref(id);
        }
        self.touch();
    }

    /// A snippet by id, with the folder it is in.
    pub fn snippet(&self, id: u64) -> Option<(&Folder, &Snippet)> {
        self.folders
            .iter()
            .find_map(|f| f.snippets.iter().find(|s| s.id == id).map(|s| (f, s)))
    }

    pub fn snippet_mut(&mut self, id: u64) -> Option<&mut Snippet> {
        self.folders
            .iter_mut()
            .find_map(|f| f.snippets.iter_mut().find(|s| s.id == id))
    }

    /// The language a text would be shown in when turned into code: the default from the
    /// settings, or a guess from the text itself.
    pub fn code_lang_for(&self, text: &str) -> Option<crate::code::Lang> {
        self.settings
            .code_default_lang
            .or_else(|| crate::code::detect(text))
    }

    /// Show a text item as code in `lang` (None: back to plain text). With "format when
    /// turning into code" on, the text is tidied too (silently skipped if it can't be).
    pub fn set_clip_lang(&mut self, id: u64, lang: Option<crate::code::Lang>) {
        let auto = self.settings.code_format_on_convert;
        let Some(c) = self.clips.iter_mut().find(|c| c.id == id) else {
            return;
        };
        if !matches!(c.data, ClipData::Text(_)) || c.sensitive.is_some() {
            return;
        }
        let was = c.lang;
        c.lang = lang;
        self.touch();
        if auto && was.is_none() && lang.is_some() {
            let _ = self.format_clip(id);
        }
    }

    /// Run the standard formatter on a text item marked as code. Ok(true): the text changed;
    /// Ok(false): it was already tidy; Err: why it couldn't be formatted (the text is kept).
    pub fn format_clip(&mut self, id: u64) -> Result<bool, crate::code::FormatError> {
        let indent = self.settings.code_indent;
        let Some(c) = self.clips.iter_mut().find(|c| c.id == id) else {
            return Ok(false);
        };
        let (Some(lang), ClipData::Text(text)) = (c.lang, &c.data) else {
            return Ok(false);
        };
        let new = crate::code::format(text, lang, indent)?;
        if new == *text || new.trim().is_empty() {
            return Ok(false);
        }
        c.hash = hash_text(&new);
        c.data = ClipData::Text(new);
        self.touch();
        Ok(true)
    }

    /// Show a text snippet as code in `lang` (None: plain text again).
    pub fn set_snippet_lang(&mut self, id: u64, lang: Option<crate::code::Lang>) {
        let auto = self.settings.code_format_on_convert;
        let Some(sn) = self.snippet_mut(id) else {
            return;
        };
        if sn.image.is_some() {
            return;
        }
        let was = sn.lang;
        sn.lang = lang;
        self.touch();
        if auto && was.is_none() && lang.is_some() {
            let _ = self.format_snippet(id);
        }
    }

    /// Run the standard formatter on a code snippet (see `format_clip`).
    pub fn format_snippet(&mut self, id: u64) -> Result<bool, crate::code::FormatError> {
        let indent = self.settings.code_indent;
        let Some(sn) = self.snippet_mut(id) else {
            return Ok(false);
        };
        let Some(lang) = sn.lang else {
            return Ok(false);
        };
        let new = crate::code::format(&sn.content, lang, indent)?;
        if new == sn.content || new.trim().is_empty() {
            return Ok(false);
        }
        sn.content = new;
        // The person formatted it: a snippet an AI tool made says it was changed since.
        sn.mark_edited();
        self.touch();
        Ok(true)
    }

    /// Make sure there is at least one folder, and return the index of `folder` (or the first).
    fn folder_index(&mut self, folder: Option<u64>) -> usize {
        if self.folders.is_empty() {
            let id = self.new_id();
            self.folders.push(Folder {
                id,
                name: crate::i18n::t("Saved").into(),
                enabled: true,
                ..Default::default()
            });
        }
        let default = self.default_folder_id();
        folder
            .or(default)
            .and_then(|f| self.folders.iter().position(|x| x.id == f))
            .unwrap_or(0)
    }

    /// Add a new text snippet to a folder. Returns its id.
    pub fn add_text_snippet(&mut self, folder: Option<u64>, title: &str, content: &str) -> u64 {
        let id = self.new_id();
        let idx = self.folder_index(folder);
        self.folders[idx].snippets.push(Snippet {
            id,
            title: title.to_string(),
            content: content.to_string(),
            created: now_secs(),
            ..Default::default()
        });
        self.touch();
        id
    }

    /// Copy a history item (text or picture) into a snippet folder. Temporary items and
    /// secrets can't become snippets. Returns the new snippet's id.
    pub fn add_snippet_from_clip(&mut self, clip_id: u64, folder: Option<u64>) -> Option<u64> {
        let clip = self.clips.iter().find(|c| c.id == clip_id)?.clone();
        if clip.sensitive.is_some() {
            return None;
        }
        match &clip.data {
            ClipData::Text(t) => {
                let title: String = t
                    .trim()
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(40)
                    .collect();
                let id = self.add_text_snippet(folder, &title, t);
                if let Some(sn) = self.snippet_mut(id) {
                    sn.lang = clip.lang;
                }
                Some(id)
            }
            ClipData::Image { width, height } => {
                let img = self.image(clip_id)?;
                let id = self.new_id();
                self.put_image(id, img);
                let idx = self.folder_index(folder);
                self.folders[idx].snippets.push(Snippet {
                    id,
                    title: clip.display_name().unwrap_or_default(),
                    image: Some((*width, *height)),
                    created: now_secs(),
                    ..Default::default()
                });
                self.touch();
                Some(id)
            }
            // Files are where they are, not content to keep: a snippet of them would be a list
            // of paths that go stale.
            ClipData::Secret { .. } | ClipData::Files { .. } => None,
        }
    }

    /// Delete a snippet (and its picture file, if it had one).
    pub fn remove_snippet(&mut self, id: u64) {
        // Where it is now decides whether its history items stay kept from AI tools (#373),
        // also if that changed without a `touch` since.
        self.note_kept_links();
        self.keep_links_of_a_withheld_snippet(id);
        let mut had_image = false;
        for f in &mut self.folders {
            if let Some(pos) = f.snippets.iter().position(|s| s.id == id) {
                had_image = f.snippets[pos].image.is_some();
                f.snippets.remove(pos);
            }
        }
        if had_image {
            self.forget_image(id);
        }
        self.touch();
    }

    pub fn secret_name(&self, id: u64) -> Option<&str> {
        self.secrets
            .iter()
            .find(|x| x.id == id)
            .map(|x| x.name.as_str())
    }

    /// Put a secret at the top of the history (by name only), or move it there.
    pub fn add_secret_ref(&mut self, secret_id: u64) {
        let now = now_secs();
        if let Some(pos) = self
            .clips
            .iter()
            .position(|c| c.secret_id() == Some(secret_id))
        {
            let mut c = self.clips.remove(pos);
            c.created = now;
            self.clips.insert(0, c);
        } else {
            let id = self.new_id();
            self.clips.insert(
                0,
                Clip {
                    id,
                    data: ClipData::Secret { secret_id },
                    hash: secret_hash(secret_id),
                    created: now,
                    last_used: 0,
                    uses: 0,
                    pinned: false,
                    sensitive: None,
                    expires_at: None,
                    name: None,
                    first_copied: now,
                    copies: 1,
                    source: None,
                    lang: None,
                    pin_order: 0,
                    rich: None,
                    ocr_text: None,
                    ocr_failed: None,
                    snippet: None,
                },
            );
            self.trim();
        }
        self.touch();
    }

    /// Pin or unpin a secret's entry in the history (adding the entry if needed).
    pub fn set_secret_pinned(&mut self, secret_id: u64, pinned: bool) {
        if !self.clips.iter().any(|c| c.secret_id() == Some(secret_id)) {
            self.add_secret_ref(secret_id);
        }
        if let Some(c) = self
            .clips
            .iter_mut()
            .find(|c| c.secret_id() == Some(secret_id))
        {
            c.set_pinned(pinned);
        }
        self.touch();
    }

    pub fn secret_pinned(&self, secret_id: u64) -> bool {
        self.clips
            .iter()
            .any(|c| c.secret_id() == Some(secret_id) && c.pinned)
    }

    pub fn rename_clip(&mut self, id: u64, name: &str) {
        if let Some(c) = self.clips.iter_mut().find(|c| c.id == id) {
            let n = name.trim();
            c.name = if n.is_empty() {
                None
            } else {
                Some(n.to_string())
            };
        }
        self.touch();
    }

    /// Turn a history item into a secret entry in place (its text is dropped from the history).
    pub fn convert_to_secret_ref(&mut self, clip_id: u64, secret_id: u64) {
        if let Some(c) = self.clips.iter_mut().find(|c| c.id == clip_id) {
            c.data = ClipData::Secret { secret_id };
            c.hash = secret_hash(secret_id);
            c.sensitive = None;
            c.expires_at = None;
        } else {
            self.add_secret_ref(secret_id);
        }
        // The plain text may still be in history.db's log.
        self.request_scrub(crate::db::Scrub::Checkpoint);
        self.touch();
    }

    pub(crate) fn image_path(&self, id: u64) -> Option<PathBuf> {
        self.data_dir
            .as_ref()
            .map(|d| d.join("images").join(format!("{id}.png")))
    }

    pub fn image(&mut self, id: u64) -> Option<Arc<(usize, usize, Vec<u8>)>> {
        if let Some(i) = self.images.get(&id) {
            return Some(i.clone());
        }
        // Not written yet, or deleted and its file not yet removed.
        match self.image_ops.get(&id) {
            Some((_, crate::save::ImageOp::Write(img))) => return Some(img.clone()),
            Some((_, crate::save::ImageOp::Delete)) => return None,
            None => {}
        }
        let path = self.image_path(id)?;
        let img = image::open(path).ok()?.to_rgba8();
        let entry = Arc::new((img.width() as usize, img.height() as usize, img.into_raw()));
        self.images.insert(id, entry.clone());
        Some(entry)
    }

    /// Add copied text. Returns true if the history changed.
    pub fn add_text(&mut self, text: String) -> bool {
        self.add_text_marked(text, false)
    }

    /// Add copied text; `confidential` is set when the app it came from marked it so
    /// (password managers do).
    pub fn add_text_marked(&mut self, text: String, confidential: bool) -> bool {
        self.add_text_rich(text, confidential, None)
    }

    /// `add_text_marked` for a copy that came with formatting (#220). The formatting is kept
    /// only when "Keep formatting" is on and the item is an ordinary one: not marked
    /// confidential, not looking like a password or a card (a temporary item is never written
    /// and never keeps it), and within the size caps (`Rich::new`; anything over falls back to the
    /// text alone). The text decides everything else, as it always did: the hash (so the same
    /// text copied plain and copied formatted is one item), the detection and the search.
    pub fn add_text_rich(&mut self, text: String, confidential: bool, rich: Option<Rich>) -> bool {
        self.add_text_among(text, confidential, rich, &|_| true)
    }

    /// [`Store::add_text_rich`], where a copy of a text already in the history lands only on an
    /// item `lands_on` allows (an AI tool's copy lands only on an item the tool made, #360); with
    /// none allowed, it is a new item.
    pub(crate) fn add_text_among(
        &mut self,
        text: String,
        confidential: bool,
        rich: Option<Rich>,
        lands_on: &dyn Fn(&Clip) -> bool,
    ) -> bool {
        if text.trim().is_empty() || !self.settings.save_text {
            return false;
        }
        if confidential && self.settings.confidential == ConfidentialAction::Ignore {
            return false;
        }
        if self.ignored_by_pattern(&text) {
            return false;
        }
        // A copy of a saved secret shows up by its name with a padlock, never as plain text.
        if let Some(sid) = self.recognize_secret(&text) {
            self.add_secret_ref(sid);
            return true;
        }
        let hash = hash_text(&text);
        let sensitive = self.sensitive_for(&text);
        if sensitive.is_some() && self.settings.sensitive_action == SensitiveAction::Ignore {
            return false;
        }
        let sensitive =
            if confidential && self.settings.confidential == ConfidentialAction::Temporary {
                Some(sensitive.unwrap_or(Sensitive::Manual))
            } else {
                sensitive
            };
        // The formatting of an ordinary item only (see above); the size caps are checked again
        // here, whoever built it.
        let rich = rich
            .filter(|_| self.settings.keep_formatting && sensitive.is_none() && !confidential)
            .and_then(Rich::checked);
        let now = now_secs();
        if let Some(pos) = self
            .clips
            .iter()
            .position(|c| c.hash == hash && lands_on(c))
        {
            if !self.settings.save_duplicates {
                // Already in the history; leave it where it is. A copy with formatting gives an
                // item that has none its formatting, and changes nothing else.
                let c = &mut self.clips[pos];
                if rich.is_some() && c.rich.is_none() && c.sensitive.is_none() && c.text().is_some()
                {
                    c.rich = rich;
                    self.touch();
                    self.enforce_rich_budget();
                }
                return false;
            }
            if self.settings.replace_duplicate {
                // Same content copied again: move it to the top.
                let mut c = self.clips.remove(pos);
                c.created = now;
                c.copies = c.copies.max(1) + 1;
                if self.copy_source.is_some() {
                    c.source = self.copy_source.clone();
                }
                // The latest copy's formatting wins (a plain copy of the same words leaves the
                // item without any), unless keeping it is off or the item is hidden.
                if self.settings.keep_formatting && c.sensitive.is_none() && c.text().is_some() {
                    c.rich = rich;
                }
                self.clips.insert(0, c);
                self.touch();
                self.enforce_rich_budget();
                return true;
            }
        }
        self.insert_text_clip(text, hash, sensitive, confidential, rich, now);
        true
    }

    /// Keep a pasted snippet in the history (#373): one text item with the filled-in `text` and
    /// the link to snippet `id`. Only when "Keep pasted snippets in the history" is on, and held
    /// to what a copy of that text would be held to: nothing while saving is paused or "Text" is
    /// off, nothing for a text "Don't save" matches or a saved secret's value; a text that is
    /// sensitive is the hidden or temporary item a copy would make, with no link (it is never
    /// written). The same snippet pasted again with the same text moves its item to the top (or
    /// leaves it, or adds another) as the settings for copying the same thing say. The item is
    /// not from any app. True when the history changed.
    pub fn record_snippet_paste(&mut self, id: u64, text: String) -> bool {
        if !self.settings.keep_pasted_snippets
            || self.paused
            || text.trim().is_empty()
            || !self.settings.save_text
            || self.ignored_by_pattern(&text)
            || self.recognize_secret(&text).is_some()
        {
            return false;
        }
        let Some(kept) = self.snippet_kept(id) else {
            return false;
        };
        if self.sensitive_for(&text).is_some() {
            let before = self.copy_source.take();
            let changed = self.add_text(text);
            self.copy_source = before;
            if changed && let Some(c) = self.clips.first_mut() {
                c.source = None;
            }
            return changed;
        }
        let hash = hash_text(&text);
        let now = now_secs();
        let Some(link) = SnippetRef::new(id, kept) else {
            return false;
        };
        if let Some(pos) = self
            .clips
            .iter()
            .position(|c| c.hash == hash && c.snippet.is_some_and(|r| r.id() == id))
        {
            if !self.settings.save_duplicates {
                return false;
            }
            if self.settings.replace_duplicate {
                let mut c = self.clips.remove(pos);
                c.created = now;
                c.copies = c.copies.max(1) + 1;
                c.snippet = Some(link);
                self.clips.insert(0, c);
                self.touch();
                return true;
            }
        }
        let new = self.insert_text_clip(text, hash, None, false, None, now);
        if let Some(c) = self.clips.iter_mut().find(|c| c.id == new) {
            c.source = None;
            c.snippet = Some(link);
        }
        true
    }

    /// May the paste of a snippet with this `content` be kept in the history (#373), given the
    /// text its `{clipboard}` took in? A snippet without `{clipboard}`: always. With it, only
    /// when that text is nothing, or is itself an ordinary item of the history (not hidden, not
    /// temporary). Anything else is a text ClipCraft did not keep in plain sight: a copy an
    /// app marked confidential, one from an excluded app, one a "Don't save" rule stopped, a
    /// sensitive one, a saved secret's value, or one made while saving was paused or "Text"
    /// was off. Wrapped in the snippet's text it would be saved for good as an ordinary item,
    /// where neither the detector (which judges a text that is nothing else) nor the
    /// exclusions see it. A copy the watcher has not looked at yet is not kept either: not
    /// keeping is the safe side.
    pub(crate) fn paste_may_be_kept(&self, content: &str, clipboard: Option<&str>) -> bool {
        if !clipcraft_snippets::placeholders::uses_clipboard(content) {
            return true;
        }
        let Some(text) = clipboard.filter(|t| !t.trim().is_empty()) else {
            return true;
        };
        let hash = hash_text(text);
        self.clips.iter().any(|c| {
            c.hash == hash
                && c.sensitive.is_none()
                && c.expires_at.is_none()
                && c.text() == Some(text)
        })
    }

    /// Keep a pasted picture snippet in the history, as a copy of the picture would be kept
    /// (#373): only when pictures are saved, and a picture already there (the same pixels) is
    /// moved to the top and linked to the snippet. True when the history changed.
    pub fn record_snippet_image(&mut self, id: u64, img: &Arc<(usize, usize, Vec<u8>)>) -> bool {
        if !self.settings.keep_pasted_snippets || self.paused || !self.settings.save_images {
            return false;
        }
        let Some(kept) = self.snippet_kept(id) else {
            return false;
        };
        let hash = hash_image(img.0, img.1, &img.2);
        let added = self.add_image(img.0, img.1, img.2.clone(), hash);
        if added && let Some(c) = self.clips.iter_mut().find(|c| c.hash == hash) {
            c.snippet = SnippetRef::new(id, kept);
        }
        added
    }

    /// Is snippet `id` in a folder kept from AI tools? `None`: there is no such snippet.
    fn snippet_kept(&self, id: u64) -> Option<bool> {
        let (f, _) = self.snippet(id)?;
        Some(clipcraft_snippets::folder_tree::kept_from_ai(
            &self.folders,
            f.id,
        ))
    }

    /// The snippet a history item points to, if it still exists (#373). A text item whose
    /// snippet is gone is plain text.
    pub(crate) fn linked_snippet(&self, c: &Clip) -> Option<&Snippet> {
        self.snippet(c.snippet?.id()).map(|(_, sn)| sn)
    }

    /// The titles of the snippets history items point to, by snippet id, for the lists.
    pub(crate) fn linked_snippet_titles(&self) -> Vec<(u64, String)> {
        self.clips
            .iter()
            .filter_map(|c| {
                let (_, sn) = self.snippet(c.snippet?.id())?;
                Some((sn.id, sn.title.clone()))
            })
            .collect()
    }

    /// Must an AI tool not be given the text of this item because of the snippet it was pasted
    /// from: the snippet is in a folder kept from AI tools now, or was when it was deleted?
    pub(crate) fn link_kept_from_ai(&self, c: &Clip) -> bool {
        match c.snippet {
            None => false,
            Some(r) => self.snippet_kept(r.id()).unwrap_or(r.kept()),
        }
    }

    /// Snippet `id` is about to be deleted: if a rule keeps it back from AI tools now (hidden
    /// by its title or description, or its text withheld), its history items keep the `kept`
    /// mark, as those of a snippet in a kept folder do. While the snippet exists the rules are
    /// asked at read time (`ai_bridge::withheld::Gate::new`); afterwards only the mark is left.
    /// Undo puts the snippet back, and the next `touch` sets the mark by its folder again.
    fn keep_links_of_a_withheld_snippet(&mut self, id: u64) {
        let links = |c: &Clip| c.snippet.is_some_and(|r| r.id() == id && !r.kept());
        if !self.clips.iter().any(links) {
            return;
        }
        let kept_back = self.snippet(id).is_some_and(|(_, sn)| {
            crate::ai_bridge::withheld::kept_back_by_a_rule(&self.settings, sn)
        });
        if !kept_back {
            return;
        }
        for c in self.clips.iter_mut().filter(|c| links(c)) {
            c.snippet = SnippetRef::new(id, true);
        }
    }

    /// Bring every link's `kept` mark up to date with where its snippet is now, so that a
    /// snippet deleted later leaves an item that is still kept from AI tools (#373). Runs with
    /// every change (`touch`), and again right before a snippet is deleted (`remove_snippet`,
    /// `take_snippet`), so a change that skipped `touch` cannot leave a stale mark.
    pub(crate) fn note_kept_links(&mut self) {
        if !self.clips.iter().any(|c| c.snippet.is_some()) {
            return;
        }
        let now: Vec<(usize, bool)> = self
            .clips
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let r = c.snippet?;
                let k = self.snippet_kept(r.id())?;
                (k != r.kept()).then_some((i, k))
            })
            .collect();
        for (i, k) in now {
            if let Some(r) = self.clips[i].snippet {
                self.clips[i].snippet = SnippetRef::new(r.id(), k);
            }
        }
    }

    /// The new item of [`Store::add_text_rich`]: put first, temporary if it is sensitive and the
    /// settings say so. Its id.
    fn insert_text_clip(
        &mut self,
        text: String,
        hash: u64,
        sensitive: Option<Sensitive>,
        confidential: bool,
        rich: Option<Rich>,
        now: u64,
    ) -> u64 {
        let ttl = self.settings.sensitive_ttl_secs as u64;
        let expires_at = match (sensitive, self.settings.sensitive_action) {
            _ if confidential && self.settings.confidential == ConfidentialAction::Temporary => {
                Some(now + ttl)
            }
            (Some(_), SensitiveAction::Expire) => Some(now + ttl),
            _ => None,
        };
        let id = self.new_id();
        // Only ordinary text is looked at; temporary items stay as they are.
        let lang = if self.settings.code_auto_detect && sensitive.is_none() {
            crate::code::detect(&text)
        } else {
            None
        };
        self.clips.insert(
            0,
            Clip {
                id,
                data: ClipData::Text(text),
                hash,
                created: now,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive,
                expires_at,
                name: None,
                first_copied: now,
                copies: 1,
                source: self.copy_source.clone(),
                lang,
                pin_order: 0,
                rich,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        // Said to the person (#364) unless the system marked the copy confidential: a password
        // manager's copy is on purpose.
        if let (Some(kind), Some(at), false) = (sensitive, expires_at, confidential) {
            self.note_temporary(id, kind, at);
        }
        self.trim();
        self.enforce_rich_budget();
        self.touch();
        id
    }

    /// Note that item `id` became temporary by itself (#364), for the window to say. Capped, so
    /// a script copying secrets all day cannot grow it.
    fn note_temporary(&mut self, id: u64, kind: Sensitive, expires_at: u64) {
        if self.temp_events.len() < crate::temp_notice::MAX_PENDING {
            // A copy a rule of Settings made temporary is said by the rule's name (#368).
            let rule = match kind {
                Sensitive::Rule(i) => self.rules().shown_name(i),
                _ => None,
            };
            self.temp_events.push(crate::temp_notice::TempEvent {
                id,
                kind,
                expires_at,
                rule,
            });
        }
    }

    /// Keep `text` as a temporary item (hidden, gone after the temporary time) whatever
    /// "Confidential copies" says: the copy of a secret from a script (`clipcraft-cli copy
    /// --temporary`, #233). Left out, like any other copy, while saving is paused, when "Text"
    /// is off, or when "Don't save text like this" matches. A text that is already a temporary
    /// item gets its time and its place at the top again; one that is already an ordinary item
    /// is left as it is (it is not made hidden behind the person's back). True when the text is
    /// now a temporary item.
    pub fn add_temporary_text(&mut self, text: String) -> bool {
        self.add_temporary_among(text, &|_| true)
    }

    /// [`Store::add_temporary_text`], landing only on an item `lands_on` allows (see
    /// [`Store::add_text_among`]).
    pub(crate) fn add_temporary_among(
        &mut self,
        text: String,
        lands_on: &dyn Fn(&Clip) -> bool,
    ) -> bool {
        if self.paused
            || text.trim().is_empty()
            || !self.settings.save_text
            || self.ignored_by_pattern(&text)
        {
            return false;
        }
        // A saved secret shows up by its name with a padlock, as it does when it is copied.
        if let Some(sid) = self.recognize_secret(&text) {
            self.add_secret_ref(sid);
            return true;
        }
        let hash = hash_text(&text);
        let now = now_secs();
        let expires_at = Some(now + self.settings.sensitive_ttl_secs as u64);
        if let Some(pos) = self
            .clips
            .iter()
            .position(|c| c.hash == hash && lands_on(c))
        {
            if self.clips[pos].sensitive.is_none() || self.clips[pos].expires_at.is_none() {
                return false;
            }
            let mut c = self.clips.remove(pos);
            c.created = now;
            c.expires_at = expires_at;
            self.clips.insert(0, c);
            self.touch();
            return true;
        }
        let id = self.new_id();
        self.clips.insert(
            0,
            Clip {
                id,
                data: ClipData::Text(text),
                hash,
                created: now,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive: Some(Sensitive::Manual),
                expires_at,
                name: None,
                first_copied: now,
                copies: 1,
                source: None,
                lang: None,
                pin_order: 0,
                rich: None,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        self.trim();
        self.touch();
        true
    }

    /// Add files copied in a file manager (#221), as their paths: nothing is read from the
    /// files, and nothing is checked about them. Left out when "Files" is off in Settings, when
    /// the copy is not a clean list of paths (`files::clean`: too many, or one that isn't a
    /// path), or when "Don't save text like this" matches one of the paths. A list already in
    /// the history follows the same rules as a text copied twice. Returns true if the history
    /// changed.
    pub fn add_files(&mut self, paths: Vec<String>) -> bool {
        if !self.settings.save_files {
            return false;
        }
        let Some(paths) = clipcraft_model::files::clean(paths) else {
            return false;
        };
        if paths.iter().any(|p| self.ignored_by_pattern(p)) {
            return false;
        }
        let hash = hash_files(&paths);
        let now = now_secs();
        if let Some(pos) = self.clips.iter().position(|c| c.hash == hash) {
            if !self.settings.save_duplicates {
                return false; // already in the history; leave it where it is
            }
            if self.settings.replace_duplicate {
                let mut c = self.clips.remove(pos);
                c.created = now;
                c.copies = c.copies.max(1) + 1;
                if self.copy_source.is_some() {
                    c.source = self.copy_source.clone();
                }
                self.clips.insert(0, c);
                self.touch();
                return true;
            }
        }
        let id = self.new_id();
        self.clips.insert(
            0,
            Clip {
                id,
                data: ClipData::Files { paths },
                hash,
                created: now,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive: None,
                expires_at: None,
                name: None,
                first_copied: now,
                copies: 1,
                source: self.copy_source.clone(),
                lang: None,
                pin_order: 0,
                rich: None,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        self.trim();
        self.touch();
        true
    }

    /// Keep the formatting of the whole history within [`Rich`]'s total (`MAX_TOTAL_BYTES`): while
    /// over it, the oldest item that has any loses it (its text stays). Pinned items are the
    /// last to lose theirs.
    fn enforce_rich_budget(&mut self) {
        self.enforce_rich_limit(clipcraft_model::rich::MAX_TOTAL_BYTES);
    }

    fn enforce_rich_limit(&mut self, limit: usize) {
        let mut total: usize = self
            .clips
            .iter()
            .filter_map(|c| c.rich.as_ref())
            .map(Rich::bytes)
            .sum();
        if total <= limit {
            return;
        }
        for pinned in [false, true] {
            for c in self.clips.iter_mut().rev().filter(|c| c.pinned == pinned) {
                if total <= limit {
                    return;
                }
                if let Some(r) = c.rich.take() {
                    total -= r.bytes();
                }
            }
        }
    }

    /// Forget an item's formatting, keeping its text ("Remove formatting"). False when it had
    /// none.
    pub fn strip_rich(&mut self, id: u64) -> bool {
        let Some(c) = self.clips.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        if c.rich.take().is_none() {
            return false;
        }
        // The old row stays in the log until it is folded in: the formatting mustn't.
        self.request_scrub(crate::db::Scrub::Checkpoint);
        self.touch();
        true
    }

    /// How much of the history an import may use: the places left under "Keep up to N items"
    /// (pinned items don't count), and the items it has already brought in or seen. Made by
    /// [`Self::import_room`], handed to every [`Self::import_text`] of one import.
    pub fn import_room(&self) -> ImportRoom {
        let unpinned = self.clips.iter().filter(|c| !c.pinned).count();
        ImportRoom {
            seen: self.clips.iter().map(|c| c.hash).collect(),
            room: self.settings.max_history.max(1).saturating_sub(unpinned),
            pin_base: self.clips.iter().map(|c| c.pin_order).max().unwrap_or(0),
        }
    }

    /// Give every pin the place it is shown in (what a drag does), without changing what is
    /// shown. An import whose pins come with places calls it first, so they go after the pins
    /// you have instead of in among them.
    pub fn place_pins(&mut self) {
        let order = self.pin_ids();
        for (i, id) in order.into_iter().enumerate() {
            if let Some(c) = self.clips.iter_mut().find(|c| c.id == id) {
                c.pin_order = i as u32 + 1;
            }
        }
        self.touch();
    }

    /// One text from another app or a backup (#217), through the rules copied text goes through:
    /// "Don't save text like this", a saved secret's value, text that looks like a password or
    /// key (kept temporary and hidden, or left out, as Settings says), and "Copying the same
    /// thing". An item already in the history is never added a second time or moved (so reading
    /// the same file twice adds nothing), and nothing is ever dropped to make room: when the
    /// history is full the item is left out (`Full`). `add` false only judges (the preview).
    pub fn import_text(
        &mut self,
        item: &ImportText,
        room: &mut ImportRoom,
        add: bool,
    ) -> ImportVerdict {
        let text = item.text.as_str();
        // Copied files take the rules that fit them: "Files" in Settings, and the ignore
        // patterns on each path. Their paths are checked as `add_files` will keep them.
        let files = match &item.files {
            Some(paths) => match clipcraft_model::files::clean(paths.clone()) {
                Some(clean) => Some(clean),
                None => return ImportVerdict::Empty,
            },
            None => None,
        };
        if let Some(paths) = &files {
            if !self.settings.save_files {
                return ImportVerdict::SavingOff;
            }
            if paths.iter().any(|p| self.ignored_by_pattern(p)) {
                return ImportVerdict::Ignored;
            }
        } else {
            if text.trim().is_empty() {
                return ImportVerdict::Empty;
            }
            if !self.settings.save_text {
                return ImportVerdict::SavingOff;
            }
            if self.ignored_by_pattern(text) {
                return ImportVerdict::Ignored;
            }
            // Not saved as plain text: it would show a secret's value in the history.
            if self.find_secret(text).is_some() {
                return ImportVerdict::SavedSecret;
            }
        }
        let sensitive = match files {
            Some(_) => None,
            None => self.sensitive_for(text),
        };
        if sensitive.is_some() && self.settings.sensitive_action == SensitiveAction::Ignore {
            return ImportVerdict::LooksSecret;
        }
        let hash = match &files {
            Some(paths) => hash_files(paths),
            None => hash_text(text),
        };
        if room.seen.contains(&hash) {
            return ImportVerdict::Already;
        }
        let pinned = item.pinned && sensitive.is_none();
        let days = self.settings.max_age_days as u64;
        let when = item.copied.unwrap_or_else(now_secs);
        if !pinned && days > 0 && now_secs().saturating_sub(when) > days * 86_400 {
            return ImportVerdict::TooOld;
        }
        if !pinned && room.room == 0 {
            return ImportVerdict::Full;
        }
        room.seen.insert(hash);
        if !pinned {
            room.room -= 1;
        }
        let hidden = sensitive.is_some();
        if add {
            let now = now_secs();
            let created = item.copied.unwrap_or(now).min(now);
            // `add_text_marked` applies the temporary rules. Its trim is switched off: the room
            // was checked above, and a pin (added unpinned, pinned just below) would otherwise
            // push an older item out.
            let limit = std::mem::replace(&mut self.settings.max_history, usize::MAX);
            let added = match files {
                Some(paths) => self.add_files(paths),
                None => self.add_text_rich(item.text.clone(), false, item.rich.clone()),
            };
            self.settings.max_history = limit;
            if added && !self.clips.is_empty() {
                let mut c = self.clips.remove(0);
                c.created = created;
                c.first_copied = item.first_copied.unwrap_or(created).min(created);
                c.copies = item.copies.max(1);
                c.source = None;
                if pinned {
                    c.set_pinned(true);
                    if item.pin_order > 0 {
                        c.pin_order = room.pin_base.saturating_add(item.pin_order.min(1_000_000));
                    }
                    c.name = item
                        .title
                        .as_deref()
                        .map(|t| t.trim().chars().take(200).collect::<String>())
                        .filter(|t| !t.is_empty());
                }
                let at = self
                    .clips
                    .iter()
                    .position(|x| x.created < created)
                    .unwrap_or(self.clips.len());
                self.clips.insert(at, c);
                self.touch();
            }
        }
        ImportVerdict::Add { hidden }
    }

    pub fn add_image(&mut self, width: usize, height: usize, rgba: Vec<u8>, hash: u64) -> bool {
        if !self.settings.save_images {
            return false;
        }
        let now = now_secs();
        if let Some(pos) = self.clips.iter().position(|c| c.hash == hash) {
            let mut c = self.clips.remove(pos);
            c.created = now;
            c.copies = c.copies.max(1) + 1;
            self.clips.insert(0, c);
            self.touch();
            return true;
        }
        let id = self.new_id();
        self.put_image(id, Arc::new((width, height, rgba)));
        self.clips.insert(
            0,
            Clip {
                id,
                data: ClipData::Image { width, height },
                hash,
                created: now,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive: None,
                expires_at: None,
                name: None,
                first_copied: now,
                copies: 1,
                source: self.copy_source.clone(),
                lang: None,
                pin_order: 0,
                rich: None,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        self.trim();
        self.touch();
        true
    }

    /// How many items `trim` would remove if the history limit were `max`
    /// (pinned items don't count). Settings asks before lowering the limit below this.
    pub fn trim_count(&self, max: usize) -> usize {
        let unpinned = self.clips.iter().filter(|c| !c.pinned).count();
        unpinned.saturating_sub(max.max(1))
    }

    /// How many items `expire` would remove for being older than `days` (0: none).
    pub fn age_count(&self, days: u32, now: u64) -> usize {
        self.clips.iter().filter(|c| too_old(c, days, now)).count()
    }

    /// Keep the history within its size limit (pinned items don't count).
    pub fn trim(&mut self) {
        let max = self.settings.max_history.max(1);
        let mut unpinned = 0;
        let mut removed = Vec::new();
        self.clips.retain(|c| {
            if c.pinned {
                return true;
            }
            unpinned += 1;
            if unpinned > max {
                removed.push(c.id);
                false
            } else {
                true
            }
        });
        for id in removed {
            self.forget_image(id);
        }
    }

    /// Drop picture `id` from memory; the next save deletes its file.
    fn forget_image(&mut self, id: u64) {
        self.images.remove(&id);
        if self.data_dir.is_some() {
            self.image_change += 1;
            self.image_ops
                .insert(id, (self.image_change, crate::save::ImageOp::Delete));
            self.dirty = true;
        }
    }

    pub fn remove(&mut self, id: u64) {
        if let Some(pos) = self.clips.iter().position(|c| c.id == id) {
            let c = self.clips.remove(pos);
            if c.is_image() {
                self.forget_image(id);
            }
            self.touch();
        }
    }

    pub fn clear(&mut self, keep_pinned: bool) {
        self.clears += 1;
        // What was cleared mustn't stay readable in history.db's free pages or its log.
        self.request_scrub(crate::db::Scrub::Vacuum);
        let ids: Vec<u64> = self
            .clips
            .iter()
            .filter(|c| !(keep_pinned && c.pinned))
            .map(|c| c.id)
            .collect();
        for id in ids {
            self.remove(id);
        }
    }

    /// What must not stay on the clipboard once ClipCraft quits, as text hashes: the secrets
    /// copied and waiting to be wiped, items that just expired, and (when "Also wipe them from
    /// the clipboard" is on) temporary items, which would have expired meanwhile. The pending
    /// lists are emptied.
    pub fn quit_wipes(&mut self) -> Vec<u64> {
        let mut hashes: Vec<u64> = std::mem::take(&mut self.expired_hashes);
        hashes.extend(self.clipboard_wipes.drain(..).map(|(h, _)| h));
        if self.settings.clear_clipboard_on_expire {
            hashes.extend(
                self.clips
                    .iter()
                    .filter(|c| c.sensitive.is_some() && c.expires_at.is_some())
                    .map(|c| c.hash),
            );
        }
        hashes
    }

    /// Remove sensitive items whose time is up, and old items if an age limit is set.
    pub fn expire(&mut self, now: u64) -> bool {
        let days = self.settings.max_age_days;
        let mut gone = Vec::new();
        for c in &self.clips {
            let timed_out = c.expires_at.is_some_and(|t| now >= t) && !c.pinned;
            if timed_out || too_old(c, days, now) {
                gone.push((c.id, c.hash, timed_out));
            }
        }
        if gone.is_empty() {
            return false;
        }
        for (id, hash, timed_out) in gone {
            if timed_out && self.settings.clear_clipboard_on_expire {
                self.expired_hashes.push(hash);
            }
            self.remove(id);
        }
        true
    }

    /// The history in the order chosen in Settings ("Sort history by").
    pub fn ordered(&self) -> Vec<&Clip> {
        let mut v: Vec<&Clip> = self.clips.iter().collect();
        match self.settings.sort_by {
            SortBy::LastUsed => {}
            SortBy::Copied => v.sort_by_key(|c| std::cmp::Reverse(c.created)),
            SortBy::MostUsed => v.sort_by_key(|c| std::cmp::Reverse(c.uses)),
        }
        Self::pins_in_order(v)
    }

    /// The items as stored, with the pinned ones in the order the person gave them (what the
    /// export and the backup write).
    pub fn clips_pins_in_order(&self) -> Vec<&Clip> {
        Self::pins_in_order(self.clips.iter().collect())
    }

    /// The pinned items keep the order the person gave them (#228): they are taken out of their
    /// places in the list, put in order (the ones with a place first, the others after them in
    /// the order they had), and put back in the same places.
    fn pins_in_order(mut v: Vec<&Clip>) -> Vec<&Clip> {
        if v.iter().any(|c| c.pinned && c.pin_order > 0) {
            let slots: Vec<usize> = (0..v.len()).filter(|i| v[*i].pinned).collect();
            let mut pins: Vec<&Clip> = slots.iter().map(|i| v[*i]).collect();
            pins.sort_by_key(|c| (c.pin_order == 0, c.pin_order));
            for (slot, c) in slots.into_iter().zip(pins) {
                v[slot] = c;
            }
        }
        v
    }

    /// "Clear history periodically": returns true when it cleared now.
    pub fn auto_clear_due(&mut self, now: u64) -> bool {
        let Some(every) = self.settings.clear_every.secs() else {
            return false;
        };
        if self.settings.last_auto_clear == 0 {
            self.settings.last_auto_clear = now;
            self.touch();
            return false;
        }
        if now.saturating_sub(self.settings.last_auto_clear) >= every {
            self.settings.last_auto_clear = now;
            self.clear(true);
            return true;
        }
        false
    }

    /// AI tools (#314): a client asks to pair. It waits in Settings → AI tools until the person
    /// answers; the id it gets back is read with `ai_pairing.status_for`. Refused while AI tools
    /// are off and when too many wait. The bridge's door: `ai_bridge::pair_request` (#315).
    pub fn request_ai_pairing(
        &mut self,
        client_name: &str,
        scopes: &[clipcraft_model::ai_tools::Scope],
        now: u64,
    ) -> Result<u64, clipcraft_model::ai_tools::PairingError> {
        self.ai_pairing
            .request(&self.settings.ai_tools, client_name, scopes, now)
    }

    /// AI tools (#314): write down what a call asked for (`Entry` never holds content). A
    /// failure to write is said on stderr; the call is not held up by it.
    pub fn record_ai_call(&mut self, entry: clipcraft_model::ai_tools::activity::Entry) {
        if let Err(e) = self.ai_activity.record(entry) {
            eprintln!("ai_activity.jsonl couldn't be written ({e})");
        }
    }

    /// AI tools (#314), about once an hour and when the window asks: drop activity older than 7
    /// days and requests nobody answered. True if the Settings page has something new to show.
    pub fn ai_housekeeping(&mut self, now: u64) -> bool {
        let mut changed = self.ai_pairing.expire(now);
        if self.ai_activity.prune_due(now) {
            changed |= self.ai_activity.prune(now);
        }
        changed
    }

    /// Does the text match a "Don't save" rule (#367, once "Don't save text like this")? The same
    /// matcher as the other text rules, asked about the whole text, as before. Not tied to
    /// "Spot sensitive text automatically": that switch is for the Sensitive rules only.
    pub fn ignored_by_pattern(&mut self, text: &str) -> bool {
        self.rules().dont_save(text)
    }

    /// The sensitive-text rules in force, compiled once for as long as the list stays as it is.
    pub(crate) fn rules(&mut self) -> std::sync::Arc<crate::rules::RuleSet> {
        let key = serde_json::to_string(&self.settings.sensitive_rules).unwrap_or_default();
        match &self.rules_cache {
            Some((k, set)) if *k == key => set.clone(),
            _ => {
                let set = std::sync::Arc::new(crate::rules::RuleSet::new(&self.settings));
                self.rules_cache = Some((key, set.clone()));
                set
            }
        }
    }

    /// What makes a copy of `text` sensitive, if anything (#360): the built-in checks the list
    /// leaves on, then the rules whose action is Sensitive (decision D2). Nothing at all while
    /// "Spot sensitive text automatically" is off. A rule whose action is "AI only" never
    /// shows here: it only keeps a text from AI tools.
    pub(crate) fn sensitive_for(&mut self, text: &str) -> Option<Sensitive> {
        if !self.settings.detect_sensitive {
            return None;
        }
        let rules = self.rules();
        detect_sensitive(text)
            .filter(|found| rules.builtin_allows(*found))
            .or_else(|| rules.for_copy(text).map(Sensitive::Rule))
    }

    pub fn note_recent_app(&mut self, app: &AppRef) {
        if self.recent_apps.first().is_some_and(|a| a == app) {
            return;
        }
        self.recent_apps.retain(|a| a != app);
        self.recent_apps.insert(0, app.clone());
        self.recent_apps.truncate(15);
    }

    /// Should a copy be ignored because of the Exclude list? Checks the app in front now, the
    /// one in front just before (in case you switched right after copying), and the clipboard's
    /// data types (some apps copy without coming to the front). Returns the matching app name.
    pub fn excluded_copy(
        &self,
        front: Option<&AppRef>,
        before: Option<&AppRef>,
        types: &[String],
    ) -> Option<String> {
        let list = &self.settings.excluded_apps;
        let by_app = |a: Option<&AppRef>| a.and_then(|a| list.iter().find(|e| e.matches(a)));
        let by_type = list.iter().find(|e| types.iter().any(|t| e.owns_type(t)));
        let listed = by_app(front).or(by_app(before)).or(by_type);
        if self.settings.exclude_all_except {
            // Allow-list: ignore unless the copy comes from a listed app.
            match listed {
                Some(_) => None,
                None => Some(
                    front
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "another app".into()),
                ),
            }
        } else {
            listed.map(|e| e.name.clone())
        }
    }

    #[cfg(test)]
    pub fn is_excluded(&self, app: &AppRef) -> bool {
        let listed = self.settings.excluded_apps.iter().any(|a| a.matches(app));
        // "Ignore all apps except the listed ones" turns the list into an allow-list.
        if self.settings.exclude_all_except {
            !listed
        } else {
            listed
        }
    }

    pub fn mark_used(&mut self, id: u64) {
        let reorder = self.settings.sort_by == SortBy::LastUsed;
        if let Some(pos) = self.clips.iter().position(|c| c.id == id) {
            let now = now_secs();
            self.clips[pos].uses += 1;
            self.clips[pos].last_used = now;
            self.last_seen = self.clips[pos].hash;
            if reorder && pos > 0 && !self.clips[pos].pinned {
                let c = self.clips.remove(pos);
                self.clips.insert(0, c);
            }
            self.touch();
        }
    }
}

// The vault calls the app makes (#126). The system's store can be slow or wait on a password
// prompt, so each of these takes what it needs under the store lock, lets go, asks the vault
// through a copy of it, then locks again to record the result.

/// [`Store::read_secret`], with the store unlocked while the vault is read.
pub fn read_secret_in(store: &std::sync::Mutex<Store>, id: u64) -> Result<String, SecretError> {
    let vault = store.lock_or_recover().vault.clone();
    let v = vault.get(id)?;
    store.lock_or_recover().secret_was_read(id, &v);
    Ok(v)
}

/// Read a secret's value and count it as used, with the store unlocked while the vault is read.
pub fn use_secret_in(store: &std::sync::Mutex<Store>, id: u64) -> Result<String, SecretError> {
    let vault = store.lock_or_recover().vault.clone();
    let v = vault.get(id)?;
    let mut s = store.lock_or_recover();
    // Deleted while the vault was asked (the store was unlocked): not used, then.
    if !s.secrets.iter().any(|x| x.id == id) {
        return Err(SecretError::Unknown);
    }
    s.secret_was_read(id, &v);
    s.secret_used(id);
    Ok(v)
}

/// [`Store::add_secret`], with the store unlocked while the vault is written.
pub fn add_secret_in(
    store: &std::sync::Mutex<Store>,
    name: &str,
    value: &str,
) -> Result<u64, SecretError> {
    let (id, vault) = {
        let mut s = store.lock_or_recover();
        (s.new_secret_id()?, s.vault.clone())
    };
    vault.set(id, value)?;
    Ok(store.lock_or_recover().secret_added(id, name, value))
}

/// [`Store::change_secret_value`], with the store unlocked while the vault is written.
pub fn change_secret_value_in(
    store: &std::sync::Mutex<Store>,
    id: u64,
    value: &str,
) -> Result<(), SecretError> {
    let vault = {
        let s = store.lock_or_recover();
        s.may_change_secret(id, value)?;
        s.vault.clone()
    };
    vault.set(id, value)?;
    let mut s = store.lock_or_recover();
    // Deleted while the vault was written (the store was unlocked): leave no value behind.
    if !s.secrets.iter().any(|x| x.id == id) {
        drop(s);
        let _ = vault.delete(id);
        return Err(SecretError::Unknown);
    }
    s.secret_value_changed(id, value);
    Ok(())
}

/// [`Store::delete_secret`], with the store unlocked while the vault deletes it.
pub fn delete_secret_in(store: &std::sync::Mutex<Store>, id: u64) -> Result<(), SecretError> {
    let vault = store.lock_or_recover().vault.clone();
    vault.delete(id)?;
    store.lock_or_recover().secret_deleted(id);
    Ok(())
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

/// Whether "Remove items older than `days` days" removes this item (0 days: never).
fn too_old(c: &Clip, days: u32, now: u64) -> bool {
    days > 0 && !c.pinned && now.saturating_sub(c.created) > days as u64 * 86_400
}

/// The text of a snippet at `now` (Unix seconds), in local time, with no typed answers. Kept
/// for the tests that pin that snippets written before #225 expand as they always did; the
/// work is `placeholders::expand`.
#[cfg(test)]
fn expand_placeholders_at(content: &str, clipboard: Option<&str>, now: u64) -> String {
    let env = crate::placeholders::Env {
        clipboard,
        selection: None,
        now: local_datetime(now),
        answers: &[],
    };
    crate::placeholders::expand(content, &env).text
}

/// A date as people read it in the current language (#38): "Today 20:37", "Yesterday 20:37",
/// then "24 Nov 2026" / "24 de nov. de 2026".
pub fn shown_date(secs: u64) -> String {
    shown_date_seen_at(secs, now_secs())
}

// ---------------------------------------------------------------- sensitive detection

/// Does the history show this item as an item of its own: not hidden (sensitive) and not
/// temporary? The rule behind [`Store::shows_text`] (and the first test of `ai_bridge::history`).
fn clip_is_shown(c: &Clip) -> bool {
    c.sensitive.is_none() && c.expires_at.is_none()
}

pub fn detect_sensitive(text: &str) -> Option<Sensitive> {
    let t = text.trim();
    // A private key is one whatever the size (an 8192-bit RSA key, a kubeconfig).
    if is_private_key_block(t) {
        return Some(Sensitive::SecretKey);
    }
    if t.is_empty() || t.len() > 4096 {
        return None;
    }
    if is_card_number(t) {
        return Some(Sensitive::Card);
    }
    if is_secret_key(t) || has_embedded_secret(t) || has_hex_secret_context(t) {
        return Some(Sensitive::SecretKey);
    }
    if is_password_like(t) {
        return Some(Sensitive::Password);
    }
    None
}

fn is_card_number(t: &str) -> bool {
    if !t
        .chars()
        .all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
    {
        return false;
    }
    let digits: Vec<u32> = t.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    // Luhn checksum.
    let mut sum = 0;
    for (i, d) in digits.iter().rev().enumerate() {
        let mut v = *d;
        if i % 2 == 1 {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
    }
    sum % 10 == 0
}

/// `-----BEGIN … PRIVATE KEY-----` anywhere (PEM, OpenSSH, inside a kubeconfig or a chain).
fn is_private_key_block(t: &str) -> bool {
    t.match_indices("-----BEGIN").any(|(i, _)| {
        t[i..]
            .lines()
            .next()
            .is_some_and(|l| l.contains("PRIVATE KEY"))
    })
}

/// One word that is a key or token on its own.
fn is_secret_key(t: &str) -> bool {
    if t.contains(char::is_whitespace) || t.len() < 16 {
        return false;
    }
    const PREFIXES: [&str; 12] = [
        "sk-",
        "sk_live_",
        "rk_live_",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "xoxb-",
        "xoxp-",
        "AIza",
        "AKIA",
    ];
    if PREFIXES.iter().any(|p| t.starts_with(p)) || is_prefixed_token(t) || is_long_hex(t) {
        return true;
    }
    // JSON web token: three base64url parts.
    let parts: Vec<&str> = t.split('.').collect();
    parts.len() == 3
        && t.starts_with("eyJ")
        && parts.iter().all(|p| {
            p.len() >= 8
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// Shorter or more word-like prefixes: the rest must also look generated (long enough, only
/// the token's own characters, a digit somewhere), so `hf_model_name` is not a key.
fn is_prefixed_token(t: &str) -> bool {
    // (prefix, shortest rest, letters and digits only)
    const TOKENS: [(&str, usize, bool); 18] = [
        ("ghu_", 30, true),
        ("ghr_", 30, true),
        ("sk_test_", 16, true),
        ("rk_test_", 16, true),
        ("whsec_", 24, true),
        ("npm_", 30, true),
        ("hf_", 30, true),
        ("shpat_", 32, true),
        ("shpss_", 32, true),
        ("shpca_", 32, true),
        ("shppa_", 32, true),
        ("xoxa-", 20, false),
        ("xoxe-", 20, false),
        ("xoxs-", 20, false),
        ("xapp-", 20, false),
        ("pypi-", 50, false),
        ("SG.", 40, false),
        ("glrt-", 20, false),
    ];
    let generated = |rest: &str, min: usize, alnum: bool| {
        rest.len() >= min
            && rest.chars().any(|c| c.is_ascii_digit())
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || (!alnum && matches!(c, '-' | '_' | '.')))
    };
    if TOKENS.iter().any(|&(p, min, alnum)| {
        t.strip_prefix(p)
            .is_some_and(|rest| generated(rest, min, alnum))
    }) {
        return true;
    }
    // AWS temporary access key id: ASIA and 16 capitals or digits.
    t.len() == 20
        && t.starts_with("ASIA")
        && t[4..].chars().any(|c| c.is_ascii_digit())
        && t.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// 32 or more hex digits (an API key, a wallet's private key). Bare ones of length 32 (MD5), 40
/// (a git commit, an Ethereum address) and 64 (SHA-256) are left alone on purpose: those are
/// checksums and hashes, copied all the time and not secret. With a `0x` prefix, or with a
/// context word in front (see `has_hex_secret_context`), every length counts.
fn is_long_hex(t: &str) -> bool {
    let (h, prefixed) = match t.strip_prefix("0x") {
        Some(h) => (h, true),
        None => (t, false),
    };
    h.len() >= 32 && (prefixed || !matches!(h.len(), 32 | 40 | 64)) && is_mixed_hex(h)
}

/// Hex digits only, with at least one digit and one letter (so not a plain number or word).
fn is_mixed_hex(h: &str) -> bool {
    h.chars().all(|c| c.is_ascii_hexdigit())
        && h.chars().any(|c| c.is_ascii_digit())
        && h.chars().any(|c| c.is_ascii_alphabetic())
}

/// A hex string of 32 or more digits that something names as a secret: `key=<hex>`,
/// `secret: <hex>`, `token <hex>` (the naming word is right before it, or joined to it by
/// `=` or `:`). This is how a raw key is told from a copied MD5 or SHA-256 checksum.
fn has_hex_secret_context(t: &str) -> bool {
    const WORDS: [&str; 8] = [
        "key",
        "secret",
        "token",
        "password",
        "passwd",
        "credential",
        "auth",
        "private",
    ];
    let names_secret = |name: &str| {
        let name = name.to_ascii_lowercase();
        WORDS.iter().any(|w| name.contains(w))
    };
    let is_hex = |v: &str| {
        let v = v.trim_matches(['"', '\'', ',', ';']);
        let v = v.strip_prefix("0x").unwrap_or(v);
        v.len() >= 32 && is_mixed_hex(v)
    };
    t.lines().any(|line| {
        let mut prev: Option<&str> = None;
        line.split_whitespace().any(|word| {
            let joined = word
                .split_once(['=', ':'])
                .is_some_and(|(name, value)| names_secret(name) && is_hex(value));
            let after =
                prev.is_some_and(|p| names_secret(p.trim_end_matches([':', '=']))) && is_hex(word);
            prev = Some(word);
            joined || after
        })
    })
}

/// A secret inside longer text: a password in a link (`postgres://user:pass@host`), an
/// `Authorization:` or `Bearer` header, or a `.env` line such as `API_KEY=…`.
fn has_embedded_secret(t: &str) -> bool {
    t.split_whitespace().any(url_has_password)
        || t.lines().any(|l| is_auth_header(l) || is_env_secret(l))
}

/// `scheme://user:password@host…` (the user may be empty, as in `redis://:pw@host`).
fn url_has_password(word: &str) -> bool {
    let Some((scheme, rest)) = word.split_once("://") else {
        return false;
    };
    if !scheme.ends_with(|c: char| c.is_ascii_alphanumeric()) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.rsplit_once('@').is_some_and(|(user_info, host)| {
        !host.is_empty()
            && user_info
                .split_once(':')
                .is_some_and(|(_, pw)| !pw.is_empty())
    })
}

/// `Authorization: <scheme> <credential>`, or `Bearer <token>` on its own (curl -H, a header
/// value copied from the browser's tools).
fn is_auth_header(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if let Some(i) = lower.find("authorization:") {
        let words: Vec<&str> = line[i + "authorization:".len()..]
            .split_whitespace()
            .collect();
        // Not a placeholder: `Bearer $TOKEN`, `Bearer <token>`, `Bearer {token}`.
        let real = |c: &str, min: usize| {
            let c = c.trim_end_matches(['"', '\'', ',']);
            c.len() >= min && !c.starts_with(['$', '<', '{', '%'])
        };
        return match words.as_slice() {
            [credential] => real(credential, 16),
            [scheme, credential, ..] => {
                // Prose such as `Authorization: Missing credentials` is not a header: an
                // unknown scheme needs a credential that looks generated.
                const SCHEMES: [&str; 13] = [
                    "basic",
                    "bearer",
                    "digest",
                    "token",
                    "negotiate",
                    "ntlm",
                    "hawk",
                    "apikey",
                    "api-key",
                    "bot",
                    "mac",
                    "dpop",
                    "ssws",
                ];
                let scheme = scheme.to_ascii_lowercase();
                if SCHEMES.contains(&scheme.as_str()) || scheme.starts_with("aws4-") {
                    real(credential, 8)
                } else {
                    real(credential, 16) && credential.chars().any(|c| c.is_ascii_digit())
                }
            }
            [] => false,
        };
    }
    lower.match_indices("bearer ").any(|(i, _)| {
        let starts_word = lower[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        let token = line[i + "bearer ".len()..]
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches(['"', '\'', ',']);
        starts_word
            && token.len() >= 16
            && token.chars().any(|c| c.is_ascii_digit())
            && token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-._~+/=".contains(c))
    })
}

/// `NAME=value` (or `export NAME=value`) where the name says it holds a secret.
fn is_env_secret(line: &str) -> bool {
    let line = line.trim();
    let line = line.strip_prefix("export ").unwrap_or(line);
    let Some((name, value)) = line.split_once('=') else {
        return false;
    };
    let name = name.trim_end();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    {
        return false;
    }
    const SECRET_NAMES: [&str; 9] = [
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "API_KEY",
        "APIKEY",
        "PRIVATE_KEY",
        "ACCESS_KEY",
        "CREDENTIAL",
    ];
    if !SECRET_NAMES.iter().any(|n| name.contains(n)) {
        return false;
    }
    // `SECRET_NAME=my-app-secret`: the name says what is stored, the value is a reference.
    const REFERENCE_SUFFIXES: [&str; 12] = [
        "_NAME", "_ID", "_FILE", "_PATH", "_DIR", "_URL", "_URI", "_TTL", "_TYPE", "_REF",
        "_LABEL", "_FIELD",
    ];
    if REFERENCE_SUFFIXES.iter().any(|s| name.ends_with(s)) {
        return false;
    }
    // Not a placeholder (`${X}`, `<your key>`), a path, a link or a number (`TOKEN_TTL=3600`).
    let value = value.trim().trim_matches(['"', '\'']);
    value.chars().count() >= 8
        && !value.starts_with(['$', '<', '/', '~', '.'])
        && !value.contains("://")
        && !value.chars().all(|c| c.is_ascii_digit())
}

fn is_password_like(t: &str) -> bool {
    let n = t.chars().count();
    if !(8..=64).contains(&n) || t.contains(char::is_whitespace) {
        return false;
    }
    if t.contains("://") || t.starts_with('/') || t.starts_with('~') || t.starts_with('.') {
        return false;
    }
    // A colour code (`#3999d8cc`, `rgb(57,153,216)`) mixes letters, digits and symbols like a
    // password does, and would be hidden and expire as one (#219).
    if clipcraft_color::parse(t, clipcraft_color::Options::default()).is_some() {
        return false;
    }
    // A UUID (8-4-4-4-12 hex) is an identifier, not a password.
    let groups: Vec<usize> = t.split('-').map(str::len).collect();
    if groups == [8, 4, 4, 4, 12] && t.chars().all(|c| c == '-' || c.is_ascii_hexdigit()) {
        return false;
    }
    if t.contains('@') && t.rsplit('@').next().is_some_and(|d| d.contains('.')) && !t.contains('!')
    {
        return false; // looks like an e-mail address
    }
    let lower = t.chars().any(char::is_lowercase);
    let upper = t.chars().any(char::is_uppercase);
    let digit = t.chars().any(|c| c.is_ascii_digit());
    let symbol = t.chars().any(|c| !c.is_alphanumeric());
    let classes = [lower, upper, digit, symbol].iter().filter(|b| **b).count();
    if classes < 3 || !(digit || symbol) {
        return false;
    }
    // Code-like tokens (foo.bar(), a::b, x=y) are not passwords.
    let codey = ["()", "::", "->", "=>", "</", "/>", "{", "}", ";"];
    if codey.iter().any(|s| t.contains(s)) {
        return false;
    }
    // A setting such as `TOKEN_TTL=3600` or `LOG_LEVEL=debug2`: `is_env_secret` already
    // looked at it and found no secret.
    !t.split_once('=').is_some_and(|(name, _)| {
        name.len() >= 3
            && name.starts_with(|c: char| c.is_ascii_uppercase())
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    })
}

pub fn mask(text: &str, kind: Sensitive) -> String {
    let t = text.trim();
    match kind {
        Sensitive::Card => {
            let digits: String = t.chars().filter(char::is_ascii_digit).collect();
            let last = &digits[digits.len().saturating_sub(4)..];
            format!("•••• •••• •••• {last}")
        }
        Sensitive::SecretKey => {
            let head: String = t.chars().take(4).collect();
            format!(
                "{head}•••••••• {}",
                crate::i18n::tn(t.chars().count(), "({} character)", "({} characters)")
            )
        }
        _ => format!(
            "•••••••• {}",
            crate::i18n::tn(t.chars().count(), "({} character)", "({} characters)")
        ),
    }
}

#[cfg(test)]
pub(crate) mod tests;
