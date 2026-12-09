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
pub(crate) mod tests {
    use super::*;

    /// Not a check: fills the folder named by `CLIPCRAFT_SYNTH_DIR` with a large history and
    /// many snippets, to measure startup by hand (docs/dev/testing.md, "Startup time").
    /// `CLIPCRAFT_SYNTH_CLIPS` (default 10000) and `CLIPCRAFT_SYNTH_FOLDERS` (default 50).
    #[test]
    #[ignore = "writes a large data folder for measuring startup by hand"]
    fn write_synthetic_data_folder() {
        let Some(dir) = std::env::var_os("CLIPCRAFT_SYNTH_DIR") else {
            return;
        };
        let num = |k: &str, d: usize| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        let (clips, folders) = (
            num("CLIPCRAFT_SYNTH_CLIPS", 10_000),
            num("CLIPCRAFT_SYNTH_FOLDERS", 50),
        );
        let mut s = Store::load_from(Some(PathBuf::from(dir)));
        s.settings.max_history = clips + 1;
        s.settings.max_age_days = 0;
        for i in 0..clips {
            s.add_text(format!(
                "Clip number {i}: {}",
                "lorem ipsum dolor sit amet ".repeat(8)
            ));
        }
        for f in 0..folders {
            let id = s.new_id();
            s.folders.push(Folder {
                id,
                name: format!("Folder {f}"),
                enabled: true,
                ..Default::default()
            });
            for n in 0..20 {
                s.add_text_snippet(
                    Some(id),
                    &format!("Snippet {f}.{n}"),
                    &"snippet text ".repeat(20),
                );
            }
        }
        s.touch();
        assert!(s.save().is_ok());
    }

    /// #47: the masked length is a whole, translated word.
    #[test]
    fn masked_length_is_spelled_out_and_translated() {
        use crate::i18n::{Language, set_language};
        set_language(Language::English);
        assert_eq!(
            mask("hunter2-Secret", Sensitive::Password),
            "•••••••• (14 characters)"
        );
        assert_eq!(mask("x", Sensitive::Manual), "•••••••• (1 character)");
        assert_eq!(
            mask("sk-abcdefgh", Sensitive::SecretKey),
            "sk-a•••••••• (11 characters)"
        );
        set_language(Language::Portuguese);
        assert_eq!(
            mask("hunter2-Secret", Sensitive::Password),
            "•••••••• (14 caracteres)"
        );
        assert_eq!(mask("x", Sensitive::Manual), "•••••••• (1 caractere)");
        set_language(Language::English);
    }

    /// #235: the new languages write the same date in their own order and month names, and
    /// every month has one.
    #[test]
    fn dates_in_spanish_german_and_french() {
        use crate::i18n::{Language, set_language};
        let at = |d: &str| jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M", d).unwrap();
        let now = at("2026-11-25 09:15");
        for (lang, today, day, sep) in [
            (Language::Spanish, "Hoy 20:37", "22 nov 2026", "4 sep 2025"),
            (
                Language::German,
                "Heute 20:37",
                "22. Nov. 2026",
                "4. Sept. 2025",
            ),
            (
                Language::French,
                "Aujourd’hui 20:37",
                "22 nov. 2026",
                "4 sept. 2025",
            ),
        ] {
            set_language(lang);
            assert_eq!(shown_date_at(at("2026-11-25 20:37"), now), today);
            assert_eq!(shown_date_at(at("2026-11-22 08:00"), now), day);
            assert_eq!(shown_date_at(at("2025-09-04 10:00"), now), sep);
            for m in MONTHS {
                assert_ne!(crate::i18n::tc("month", m), m, "{lang:?} {m}");
            }
        }
        set_language(Language::English);
    }

    /// #38: dates in the reader's language, with a fixed "now".
    #[test]
    fn dates_are_shown_in_the_current_language() {
        use crate::i18n::{Language, set_language};
        let at = |d: &str| jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M", d).unwrap();
        let now = at("2026-11-25 09:15");
        set_language(Language::English);
        assert_eq!(shown_date_at(at("2026-11-25 00:00"), now), "Today 00:00");
        assert_eq!(
            shown_date_at(at("2026-11-24 20:37"), now),
            "Yesterday 20:37"
        );
        assert_eq!(shown_date_at(at("2026-11-23 23:59"), now), "23 Nov 2026");
        assert_eq!(shown_date_at(at("2025-05-04 10:00"), now), "4 May 2025");
        // Across a month and a year.
        assert_eq!(
            shown_date_at(at("2026-12-31 18:05"), at("2027-01-01 08:00")),
            "Yesterday 18:05"
        );
        set_language(Language::Portuguese);
        assert_eq!(shown_date_at(at("2026-11-25 20:37"), now), "Hoje 20:37");
        assert_eq!(shown_date_at(at("2026-11-24 20:37"), now), "Ontem 20:37");
        assert_eq!(
            shown_date_at(at("2026-11-22 08:00"), now),
            "22 de nov. de 2026"
        );
        // Every month has its Portuguese short name.
        let months: Vec<String> = (1..=12)
            .map(|m| shown_date_at(at(&format!("2020-{m:02}-01 12:00")), now))
            .collect();
        assert_eq!(
            months,
            [
                "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.",
                "nov.", "dez."
            ]
            .map(|m| format!("1 de {m} de 2020"))
        );
        set_language(Language::English);
        let months: Vec<String> = (1..=12)
            .map(|m| shown_date_at(at(&format!("2020-{m:02}-01 12:00")), now))
            .collect();
        assert_eq!(months, MONTHS.map(|m| format!("1 {m} 2020")));
    }

    /// #83: instants that matter for local dates: the epoch, DST changes in Berlin (2026) and
    /// São Paulo (2018/19, when Brazil still had DST), a year boundary, and a later day.
    const PINNED_INSTANTS: [u64; 14] = [
        0,
        1_774_745_999, // 2026-03-29 00:59:59 UTC, Berlin springs forward
        1_774_746_000,
        1_792_889_999, // 2026-10-25 00:59:59 UTC, Berlin falls back
        1_792_890_000,
        1_541_300_399, // 2018-11-04 02:59:59 UTC, São Paulo springs forward at midnight
        1_541_300_400,
        1_550_368_799, // 2019-02-17 01:59:59 UTC, São Paulo falls back at midnight
        1_550_368_800,
        1_798_757_999, // 2026-12-31 22:59:59 UTC, the new year in Berlin
        1_798_758_000,
        1_795_549_020, // 2026-11-24 19:37 UTC
        1_795_563_000, // 2026-11-24 23:30 UTC
        1_800_000_000, // 2027-01-15 08:00 UTC
    ];

    /// (shown, seen at) pairs for "Today"/"Yesterday" across local midnights, DST and the year.
    const PINNED_SEEN: [(u64, u64); 8] = [
        (1_798_757_999, 1_798_758_000), // a second apart, either side of Berlin's new year
        (1_798_757_999, 1_798_758_000 + 3_600), // and an hour later: past UTC's new year too
        (1_550_368_799, 1_550_368_800 + 3_600), // São Paulo: 23:59:59 (-02), then 00:00 (-03)
        (1_541_300_399, 1_541_300_400), // São Paulo: 23:59:59 (-03), then 01:00 (-02)
        (1_774_745_999, 1_774_746_000 + 86_400),
        (1_792_889_999, 1_792_890_000 + 82_800),
        (1_795_549_020, 1_795_563_000),
        (1_795_549_020, 1_800_000_000),
    ];

    /// Every local date ClipCraft shows or writes, for the instants above, in the zone this
    /// process runs in (set with TZ by `local_dates_are_pinned_in_every_zone`).
    fn local_dates_report() -> String {
        use crate::i18n::{Language, set_language};
        let mut out = String::new();
        for &t in &PINNED_INSTANTS {
            out += &format!(
                "{t} export={} placeholders={}\n",
                local_time(t),
                expand_placeholders_at("{date} {time} {clipboard}", Some("c"), t)
            );
        }
        for lang in [Language::English, Language::Portuguese] {
            set_language(lang);
            for &t in &PINNED_INSTANTS {
                out += &format!("{t} day={}\n", shown_day(t));
            }
            for &(t, now) in &PINNED_SEEN {
                out += &format!("{t}@{now} shown={}\n", shown_date_seen_at(t, now));
            }
        }
        set_language(Language::English);
        out + &old_data_report()
    }

    /// A data file that is there but isn't valid JSON (a crash mid-write by an older version, a
    /// bad hand edit) is kept aside, never overwritten by the next save; the others still load.
    #[test]
    fn unreadable_files_are_kept_aside_not_overwritten() {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let broken = br#"[{"id": 3, "name": "Replies", "snippets": [{"id": 4, "#;
        std::fs::write(dir.join("snippets.json"), broken).unwrap();
        std::fs::write(dir.join("secrets.json"), "not json").unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"max_history": 321}"#).unwrap();

        let mut s = Store::load_from(Some(dir.clone()));
        assert_eq!(s.settings.max_history, 321, "a valid file still loads");
        assert!(s.folders.is_empty() && s.secrets.is_empty());
        s.touch();
        s.save().unwrap();

        let aside = |name: &str| -> Vec<Vec<u8>> {
            let prefix = format!("{name}.unreadable-");
            let mut v: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
                .map(|e| std::fs::read(e.path()).unwrap())
                .collect();
            v.sort();
            v
        };
        assert_eq!(
            aside("snippets.json"),
            vec![broken.to_vec()],
            "kept byte for byte"
        );
        assert_eq!(aside("secrets.json"), vec![b"not json".to_vec()]);
        assert!(
            aside("settings.json").is_empty(),
            "nothing set aside for a valid file"
        );
        // A missing file is not "unreadable": a new install still gets the starter snippets.
        let fresh = dir.join("fresh");
        std::fs::create_dir_all(&fresh).unwrap();
        assert!(!Store::load_from(Some(fresh)).folders.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #367: an old settings.json with "Don't save text like this" loads as rules, is saved with
    /// both the rules and the old `ignore_patterns` key, and loads again as the same rules; the
    /// key alone (what an older build keeps) still holds every pattern.
    #[test]
    fn the_old_ignore_patterns_are_saved_as_rules_and_as_the_old_key() {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("dont-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("settings.json"),
            r#"{"max_history": 321, "ignore_patterns": ["^\\d{6}$", "(?i)password"]}"#,
        )
        .unwrap();
        let mut s = Store::load_from(Some(dir.clone()));
        assert_eq!(s.settings.max_history, 321);
        assert!(!s.add_text("482913".into()) && !s.add_text("My Password".into()));
        s.touch();
        s.save().unwrap();
        let file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(
            file["ignore_patterns"],
            serde_json::json!(["^\\d{6}$", "(?i)password"]),
            "an older build still has them"
        );
        assert_eq!(file["sensitive_rules"][0]["id"], "six_digits");
        assert_eq!(file["sensitive_rules"][0]["action"], "dont_save");
        assert_eq!(file["sensitive_rules"][1]["pattern"], "(?i)password");
        // Loaded again: the same two rules, not four.
        let mut back = Store::load_from(Some(dir.clone()));
        assert_eq!(back.settings.sensitive_rules, s.settings.sensitive_rules);
        assert!(!back.add_text("482913".into()));
        // The person takes the code rule away in this version: the old key follows.
        back.settings.sensitive_rules.0.remove(0);
        back.touch();
        back.save().unwrap();
        let file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(file["ignore_patterns"], serde_json::json!(["(?i)password"]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #229, #273: a snippets.json from before folders in folders loads as it was and moves to
    /// one file per folder (kept as snippets.json.migrated); a change that doesn't use the tree
    /// writes the files without any of the tree's fields.
    #[test]
    fn an_old_snippets_file_loads_unchanged_and_is_saved_without_the_tree() {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("nested-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old = r#"[
  {"id": 1, "name": "Replies", "enabled": true, "snippets": [
    {"id": 2, "title": "Thanks", "content": "Thank you", "image": null, "hotkey": "", "created": 5, "uses": 3, "lang": null, "description": ""}
  ], "hotkey": "Ctrl+Alt+R"},
  {"id": 3, "name": "Code", "enabled": false, "snippets": [
    {"id": 4, "title": "Hello", "content": "println!()", "image": null, "hotkey": "", "created": 6, "uses": 0, "lang": null, "description": ""}
  ], "hotkey": ""}
]"#;
        std::fs::write(dir.join("snippets.json"), old).unwrap();
        let mut s = Store::load_from(Some(dir.clone()));
        // The same folders and snippets, plus the (empty) place for snippets in no folder.
        let real: Vec<&Folder> = s.folders.iter().filter(|f| !f.loose).collect();
        assert_eq!(real.len(), 2);
        assert_eq!(real[0].name, "Replies");
        assert_eq!(real[0].hotkey, "Ctrl+Alt+R");
        assert_eq!(real[1].snippets[0].content, "println!()");
        assert!(real.iter().all(|f| f.parent.is_none() && !f.collapsed));
        assert!(s.folders[0].loose && s.folders[0].snippets.is_empty());
        // Moved to one file per folder; the old file is kept as it was.
        assert!(!dir.join("snippets.json").exists());
        assert_eq!(
            std::fs::read(dir.join("snippets.json.migrated")).unwrap(),
            old.as_bytes()
        );
        assert!(dir.join("snippets/Replies.json").is_file());
        assert!(dir.join("snippets/Code.json").is_file());
        assert!(!dir.join("snippets/_top-level.json").exists());
        // Something changes that has nothing to do with the tree: the file is written, with the
        // same folders and none of the new fields.
        let added = s.add_text_snippet(Some(3), "Another", "text");
        s.save().unwrap();
        let text = std::fs::read_to_string(dir.join("snippets/Code.json")).unwrap();
        for key in ["parent", "loose", "collapsed", "No folder"] {
            assert!(!text.contains(key), "{key} in {text}");
        }
        let back = Store::load_from(Some(dir.clone()));
        assert_eq!(back.snippet(4).map(|(f, _)| f.id), Some(3));
        assert_eq!(back.snippet(added).map(|(f, _)| f.id), Some(3));
        // Using the tree writes it, and it comes back whole.
        let mut s = back;
        let sub = s.new_id();
        crate::folder_tree::add_folder(
            &mut s.folders,
            Folder {
                id: sub,
                name: "Greetings".into(),
                enabled: true,
                ..Default::default()
            },
            Some(1),
        );
        let loose = s.ensure_loose();
        let kept = s.add_text_snippet(Some(loose), "Loose", "no folder");
        let deep = s.add_text_snippet(Some(sub), "Deep", "in a sub-folder");
        s.save().unwrap();
        let back = Store::load_from(Some(dir.clone()));
        assert_eq!(
            back.snippet(kept).map(|(f, _)| (f.loose, f.id)),
            Some((true, loose))
        );
        let (f, _) = back.snippet(deep).unwrap();
        assert_eq!((f.id, f.parent), (sub, Some(1)));
        assert_eq!(
            crate::folder_tree::snippet_count(&back.folders),
            crate::folder_tree::snippet_count(&s.folders)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A fresh data folder (tests only: never the person's own).
    pub(crate) fn test_dir(name: &str) -> std::path::PathBuf {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A history.db as 0.6.0 wrote it: the schema frozen by hand, no `hash_scheme` in `meta`,
    /// and the rows given (id, JSON) from the top of the list down.
    fn write_0_6_0_history(dir: &std::path::Path, rows: &[(i64, &str)]) {
        let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
             CREATE INDEX clips_rank ON clips(rank);
             CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta (key, value) VALUES ('next_id', '60');",
        )
        .unwrap();
        for (i, (id, json)) in rows.iter().enumerate() {
            conn.execute(
                "INSERT INTO clips (id, rank, data) VALUES (?1, ?2, ?3)",
                rusqlite::params![id, 100 - i as i64, json],
            )
            .unwrap();
        }
    }

    /// #127: a data folder written by 0.6.0 (old hashes in history.db, old fingerprints in
    /// secrets.json, values literal here) keeps working after the upgrade. Copies already in
    /// the history are still found (text, picture), copies of saved secrets are still shown by
    /// name, and what is saved afterwards is in the new schemes, with their version markers.
    /// The vault is the in-memory one: the system's is never opened.
    #[test]
    fn data_from_0_6_0_keeps_working_after_the_upgrade() {
        let dir = test_dir("from-0.6.0");
        std::fs::write(
            dir.join("fingerprint.key"),
            "0123456789abcdef-fedcba9876543210",
        )
        .unwrap();
        // Fingerprints as 0.6.0 saved them (DefaultHasher; see secrets.rs's pinned values).
        std::fs::write(
            dir.join("secrets.json"),
            r#"[
  {"id": 40, "name": "Wi-Fi", "created": 1790000000, "last_used": 0, "uses": 0, "fp": 12294673658374257908},
  {"id": 41, "name": "Router", "created": 1790000001, "last_used": 0, "uses": 0, "fp": 893591495573735227}
]"#,
        )
        .unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"settings_rev": 2}"#).unwrap();
        std::fs::create_dir_all(dir.join("images")).unwrap();
        write_0_6_0_history(
            &dir,
            &[
                // 0.6.0's hash of "meeting notes".
                (
                    52,
                    r#"{"id":52,"data":{"Text":"meeting notes"},"hash":644727850420431080,"created":1790000100}"#,
                ),
                // A hash that doesn't match its text (made by some other build): made again.
                (
                    51,
                    r#"{"id":51,"data":{"Text":"old note"},"hash":1,"created":1790000050}"#,
                ),
                // A picture: its pixels aren't loaded, so its saved hash must stay as it was.
                (
                    50,
                    r#"{"id":50,"data":{"Image":{"width":3,"height":2}},"hash":11774531605988737272,"created":1790000000}"#,
                ),
            ],
        );

        let mut s = Store::load_from(Some(dir.clone()));
        // Never the system's vault in a test.
        s.vault = crate::secrets::Vault::memory(HashMap::from([
            (40, "correct horse".to_string()),
            (41, "router-pass".to_string()),
        ]));
        assert_eq!(s.clips.len(), 3);
        assert_eq!(s.clips[1].hash, hash_text("old note"), "remade on load");
        assert_eq!(s.clips[2].hash, 11_774_531_605_988_737_272, "kept");
        assert!(
            s.secrets
                .iter()
                .all(|x| x.fp.is_some() && x.fp_mac.is_none()),
            "starting up reads no secret value"
        );

        // Duplicates are still found: nothing new is added, the copy moves to the top.
        s.add_text("old note".into());
        s.add_text("meeting notes".into());
        let px: Vec<u8> = (0..24).collect();
        s.add_image(3, 2, px.clone(), hash_image(3, 2, &px));
        assert_eq!(s.clips.len(), 3, "no duplicates");
        assert!(s.clips[0].is_image());
        assert_eq!(s.clips[1].text(), Some("meeting notes"));

        // A plain copy of a saved secret is still recognized (by its 0.6.0 fingerprint),
        // shown by name, and that secret now has the new fingerprint.
        s.add_text("  correct horse\n".into());
        assert_eq!(s.clips[0].secret_id(), Some(40));
        assert!(
            s.clips
                .iter()
                .all(|c| c.text() != Some("  correct horse\n"))
        );
        let wifi = s.secrets.iter().find(|x| x.id == 40).unwrap();
        assert_eq!(wifi.fp, None);
        assert_eq!(
            wifi.fp_mac.as_deref(),
            Some("v2:e1a21ebb3a9f2f8f653bf27fde6796fd")
        );
        // A secret not copied or used keeps its 0.6.0 fingerprint, and still matches with it.
        let router = s.secrets.iter().find(|x| x.id == 41).unwrap();
        assert!(router.fp.is_some() && router.fp_mac.is_none());
        assert_eq!(s.secret_for_text("router-pass"), Some(41));
        s.save().unwrap();

        // Saved: the new schemes, with their markers; the old fingerprint only where the value
        // hasn't been seen yet.
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("secrets.json")).unwrap()).unwrap();
        assert_eq!(
            saved[0]["fp_mac"],
            serde_json::json!("v2:e1a21ebb3a9f2f8f653bf27fde6796fd")
        );
        assert!(saved[0].get("fp").is_none());
        assert_eq!(saved[1]["fp"], serde_json::json!(893591495573735227u64));
        assert!(saved[1].get("fp_mac").is_none());
        let db = crate::db::HistoryDb::open(&dir.join("history.db")).unwrap();
        assert_eq!(db.schema_version().unwrap(), crate::db::SCHEMA_VERSION);
        drop(db);
        drop(s);

        // After a restart: everything still recognized, and using the other secret upgrades it.
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::from([
            (40, "correct horse".to_string()),
            (41, "router-pass".to_string()),
        ]));
        assert_eq!(s.secret_for_text("correct horse"), Some(40));
        assert_eq!(s.secret_for_text("router-pass"), Some(41));
        assert_eq!(s.secret_for_text("something else"), None);
        s.read_secret(41).unwrap();
        let router = s.secrets.iter().find(|x| x.id == 41).unwrap();
        assert!(router.fp.is_none());
        assert!(
            router
                .fp_mac
                .as_deref()
                .is_some_and(|m| m.starts_with("v2:"))
        );
        assert_eq!(s.secret_for_text("router-pass"), Some(41));
        let n = s.clips.len();
        s.add_text("meeting notes".into());
        assert_eq!(s.clips.len(), n, "still no duplicate after a restart");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A new data folder is saved in the new schemes from the start.
    #[test]
    fn a_new_data_folder_is_saved_in_the_new_schemes() {
        let dir = test_dir("new-schemes");
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        s.add_text("hello".into());
        s.add_secret("PIN", "1234").unwrap();
        s.save().unwrap();
        let db = crate::db::HistoryDb::open(&dir.join("history.db")).unwrap();
        assert_eq!(db.schema_version().unwrap(), crate::db::SCHEMA_VERSION);
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("secrets.json")).unwrap()).unwrap();
        assert!(
            saved[0]["fp_mac"]
                .as_str()
                .is_some_and(|m| m.starts_with("v2:"))
        );
        assert!(saved[0].get("fp").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A `fingerprint.key` that is there but can't be read (here: mode 000, and write-only) is
    /// never replaced, and the fingerprints made with it are kept: the session uses a key of
    /// its own, saves no fingerprint made with it, and says the file couldn't be read. Once the
    /// file is readable again, every secret is recognized as before.
    #[cfg(unix)]
    #[test]
    fn an_unreadable_fingerprint_key_is_kept_with_its_fingerprints() {
        use std::os::unix::fs::PermissionsExt;
        for mode in [0o000, 0o200] {
            let dir = test_dir(&format!("fp-key-{mode:o}"));
            let key_text = "0123456789abcdef-fedcba9876543210";
            let key = [0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210];
            let path = dir.join("fingerprint.key");
            std::fs::write(&path, key_text).unwrap();
            let mac = crate::secrets::fingerprint(&key, "correct horse");
            std::fs::write(
                dir.join("secrets.json"),
                format!(
                    r#"[{{"id": 40, "name": "Wi-Fi", "created": 1, "fp_mac": "{mac}"}},
                        {{"id": 41, "name": "Router", "created": 2, "fp": 893591495573735227}}]"#
                ),
            )
            .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            if std::fs::read(&path).is_ok() {
                eprintln!("skipped for mode {mode:o}: readable by this user (root?)");
                let _ = std::fs::remove_dir_all(&dir);
                continue;
            }

            let mut s = Store::load_from(Some(dir.clone()));
            s.vault = crate::secrets::Vault::memory(HashMap::from([
                (40, "correct horse".to_string()),
                (41, "router-pass".to_string()),
            ]));
            assert!(
                s.unreadable.iter().any(|(f, _)| *f == "fingerprint.key"),
                "said once, in the start-up toast"
            );
            assert_eq!(s.secrets[0].fp_mac.as_deref(), Some(mac.as_str()), "kept");
            assert_eq!(s.secrets[1].fp, Some(893_591_495_573_735_227), "kept");
            // Using a secret, adding one and changing one save no fingerprint made with the
            // session's key.
            s.read_secret(41).unwrap();
            let id = s.add_secret("New", "new value").unwrap();
            s.change_secret_value(40, "correct horse").unwrap();
            assert_eq!(s.secrets[1].fp, Some(893_591_495_573_735_227));
            let new = s.secrets.iter().find(|x| x.id == id).unwrap();
            assert!(!new.has_fingerprint());
            s.save().unwrap();

            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                key_text,
                "key untouched"
            );
            // Readable again: the saved fingerprints still match.
            let mut s = Store::load_from(Some(dir.clone()));
            assert!(s.unreadable.is_empty());
            assert_eq!(s.secret_for_text("router-pass"), Some(41));
            s.vault = crate::secrets::Vault::memory(HashMap::from([
                (40, "correct horse".to_string()),
                (id, "new value".to_string()),
            ]));
            assert_eq!(
                s.secret_for_text("correct horse"),
                None,
                "value changed: refilled on use"
            );
            s.read_secret(40).unwrap();
            s.read_secret(id).unwrap();
            assert_eq!(s.secret_for_text("correct horse"), Some(40));
            assert_eq!(s.secret_for_text("new value"), Some(id));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A data file that is there but can't be read (here: mode 000) is never written over: the
    /// session uses the defaults, says so, and the file is left byte for byte (#H5 follow-up).
    #[cfg(unix)]
    #[test]
    fn unreadable_data_files_are_never_written() {
        use std::os::unix::fs::PermissionsExt;
        for file in ["snippets.json", "secrets.json", "settings.json"] {
            let dir = test_dir(&format!("mode-000-{file}"));
            let content: &[u8] = match file {
                "snippets.json" => {
                    br#"[{"id": 3, "name": "Mine", "enabled": true, "snippets": []}]"#
                }
                "secrets.json" => br#"[{"id": 9, "name": "Wi-Fi", "created": 1}]"#,
                _ => br#"{"max_history": 321, "settings_rev": 2}"#,
            };
            let path = dir.join(file);
            std::fs::write(&path, content).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
            if std::fs::read(&path).is_ok() {
                // Running as root (as in a container): mode 000 doesn't stop reading.
                eprintln!("skipped for {file}: mode 000 is readable by this user");
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
                let _ = std::fs::remove_dir_all(&dir);
                continue;
            }

            let mut s = Store::load_from(Some(dir.clone()));
            s.vault = crate::secrets::Vault::memory(HashMap::new());
            assert_eq!(s.unreadable.len(), 1, "{file}");
            assert_eq!(s.unreadable[0].0, file);
            assert!(!s.may_write(file));
            if file == "settings.json" {
                assert!(
                    !s.first_run,
                    "the file is there, so it is not a new install"
                );
            }
            assert!(
                crate::app::unreadable_note(&s.unreadable, None)
                    .is_some_and(|(m, _)| m.contains(file))
            );
            if file == "secrets.json" {
                assert!(
                    s.add_secret("New", "value").is_err(),
                    "could reuse a saved id"
                );
            }
            // Change everything and save, twice.
            s.add_text("a new copy".into());
            s.settings.max_history = 77;
            s.folders.clear();
            s.touch();
            s.save().unwrap();
            s.save().unwrap();

            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), content, "{file} untouched");
            let names: Vec<String> = std::fs::read_dir(&dir)
                .unwrap()
                .filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            assert!(
                !names
                    .iter()
                    .any(|n| n.contains("unreadable") || n == &format!("{file}.tmp")),
                "{file}: nothing set aside or left half-written: {names:?}"
            );
            // The other files are saved as usual.
            for other in ["snippets.json", "secrets.json", "settings.json"] {
                if other != file {
                    // The snippets are one file per folder in `snippets/` (#273).
                    let saved = if other == "snippets.json" {
                        dir.join("snippets").is_dir()
                    } else {
                        dir.join(other).exists()
                    };
                    assert!(saved, "{other} saved");
                }
            }
            // An unreadable snippets.json is never hidden by a `snippets` folder.
            assert_eq!(dir.join("snippets").exists(), file != "snippets.json");
            // Readable again: the next start loads it.
            let s = Store::load_from(Some(dir.clone()));
            assert!(s.unreadable.is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A data folder with a history.db of `n` saved text items ("saved 0" … at the bottom),
    /// written the way the app writes it; the connection is closed again.
    fn history_db_with(name: &str, n: usize, text_len: usize) -> std::path::PathBuf {
        let dir = test_dir(name);
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        s.settings.max_history = 10_000;
        for i in 0..n {
            s.add_text(format!("saved {i} {}", "x".repeat(text_len)));
        }
        s.touch();
        s.save().unwrap();
        assert!(s.unreadable.is_empty());
        drop(s);
        dir
    }

    /// Load `dir` (whose history.db holds `content` and can't be fully read), make changes and
    /// save twice: the session says history.db couldn't be read, keeps history in memory, and
    /// leaves the file byte for byte, with nothing written in its place (#135).
    fn assert_history_db_left_alone(dir: &std::path::Path, content: &[u8], what: &str) {
        let before: std::collections::BTreeSet<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        let mut s = Store::load_from(Some(dir.to_path_buf()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(
            s.unreadable.iter().any(|(f, _)| *f == "history.db"),
            "{what}: {:?}",
            s.unreadable
        );
        assert!(!s.has_history_db(), "{what}: no database to write to");
        assert!(
            crate::app::unreadable_note(&s.unreadable, None)
                .is_some_and(|(m, _)| m.contains("history.db")),
            "{what}: the toast names history.db"
        );
        // History works in memory for the session.
        s.add_text("a new copy".into());
        s.add_text("another".into());
        assert_eq!(s.clips[0].text(), Some("another"), "{what}");
        let ids: std::collections::HashSet<u64> = s.clips.iter().map(|c| c.id).collect();
        assert_eq!(ids.len(), s.clips.len(), "{what}: ids are unique");
        s.touch();
        s.save().unwrap();
        s.save().unwrap();
        drop(s);

        let mode = |m| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(
                    dir.join("history.db"),
                    std::fs::Permissions::from_mode(m),
                );
            }
            let _ = m;
        };
        mode(0o644);
        assert_eq!(
            std::fs::read(dir.join("history.db")).unwrap(),
            content,
            "{what}: history.db untouched"
        );
        let after: std::collections::BTreeSet<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(!after.contains("history.json"), "{what}: {after:?}");
        let new: Vec<&String> = after
            .difference(&before)
            .filter(|n| n.starts_with("history"))
            .collect();
        assert!(new.is_empty(), "{what}: nothing new next to it: {new:?}");
    }

    /// #135, case 1: a history.db that is there but can't be opened (mode 000).
    #[cfg(unix)]
    #[test]
    fn a_history_db_without_permission_is_left_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = history_db_with("history-db-mode-000", 5, 0);
        let path = dir.join("history.db");
        let content = std::fs::read(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&path).is_ok() {
            // Running as root (as in a container): mode 000 doesn't stop reading.
            eprintln!("skipped: mode 000 is readable by this user (root?)");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        assert_history_db_left_alone(&dir, &content, "mode 000");
        // Readable again: the next start has every saved item, and none of that session's.
        let s = Store::load_from(Some(dir.clone()));
        assert!(s.unreadable.is_empty());
        assert!(s.has_history_db());
        let texts: Vec<&str> = s.clips.iter().filter_map(|c| c.text()).collect();
        assert_eq!(texts.len(), 5);
        assert!(texts.iter().all(|t| t.starts_with("saved ")), "{texts:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #135, case 1: a history.db of random bytes (not a database) is neither replaced nor
    /// set aside.
    #[test]
    fn a_corrupt_history_db_is_left_alone() {
        let dir = test_dir("history-db-corrupt");
        // Fixed "random" bytes (an LCG), so a failure can be run again.
        let mut x: u64 = 0x2545_f491_4f6c_dd1d;
        let content: Vec<u8> = (0..16_384)
            .map(|_| {
                x = x
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (x >> 33) as u8
            })
            .collect();
        assert!(!content.starts_with(b"SQLite format 3\0"));
        std::fs::write(dir.join("history.db"), &content).unwrap();
        assert_history_db_left_alone(&dir, &content, "random bytes");
        // Still unreadable on the next start, and still said.
        let s = Store::load_from(Some(dir.clone()));
        assert!(s.unreadable.iter().any(|(f, _)| *f == "history.db"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #135, case 2: a history.db that opens, but a row can't be read part way down the list
    /// (here: a picture of the wrong type in `data`, which only a foreign writer could put
    /// there). Nothing is written to it, so no new item can take a stored row's id.
    #[test]
    fn a_history_db_that_fails_mid_read_is_never_written() {
        let dir = history_db_with("history-db-bad-row", 6, 0);
        {
            let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
            let mid: i64 = conn
                .query_row(
                    "SELECT rank FROM clips ORDER BY rank DESC LIMIT 1 OFFSET 3",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            // Shift the bottom rows down to make room in the middle of the list.
            conn.execute("UPDATE clips SET rank = rank - 10 WHERE rank < ?1", [mid])
                .unwrap();
            conn.execute(
                "INSERT INTO clips (id, rank, data) VALUES (900, ?1, x'00ff00ff')",
                [mid - 5],
            )
            .unwrap();
        }
        let content = std::fs::read(dir.join("history.db")).unwrap();
        assert_history_db_left_alone(&dir, &content, "a bad row");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #135, case 2: a history.db that opens, but whose pages past the first are damaged (as a
    /// disk error would leave them): the rows can't all be read, so nothing is written.
    #[test]
    fn a_history_db_with_damaged_pages_is_never_written() {
        let dir = history_db_with("history-db-damaged", 200, 600);
        let path = dir.join("history.db");
        let mut content = std::fs::read(&path).unwrap();
        let page = u16::from_be_bytes([content[16], content[17]]) as usize;
        let page = if page == 1 { 65_536 } else { page };
        assert!(content.len() > page * 8, "several pages: {}", content.len());
        // Keep the header and the schema (page 1); scribble over every other page.
        for (i, b) in content[page..].iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(31) ^ 0xa5;
        }
        std::fs::write(&path, &content).unwrap();
        assert_history_db_left_alone(&dir, &content, "damaged pages");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #135, case 2: a row whose JSON isn't an item is a read failure too (not skipped), so the
    /// database is left byte for byte.
    #[test]
    fn a_history_db_with_a_row_that_isnt_an_item_is_never_written() {
        let dir = history_db_with("history-db-bad-json", 3, 0);
        {
            let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
            conn.execute(
                "INSERT INTO clips (id, rank, data) VALUES (500, 0, '{\"not\": \"an item\"}')",
                [],
            )
            .unwrap();
        }
        let content = std::fs::read(dir.join("history.db")).unwrap();
        assert_history_db_left_alone(&dir, &content, "a row that isn't an item");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #135, case 2: a row keyed by another id than its item's (saving would duplicate it into
    /// a second row and delete this one) is a read failure: left byte for byte.
    #[test]
    fn a_history_db_with_a_mismatched_row_key_is_never_written() {
        let dir = history_db_with("history-db-bad-key", 3, 0);
        {
            let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
            conn.execute(
                "UPDATE clips SET id = id + 400 WHERE rank = (SELECT MIN(rank) FROM clips)",
                [],
            )
            .unwrap();
        }
        let content = std::fs::read(dir.join("history.db")).unwrap();
        assert_history_db_left_alone(&dir, &content, "a mismatched row key");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The next id is above every stored id even when `meta.next_id` is missing or too low, so
    /// a new item never takes a stored row's id and overwrites it (#135).
    #[test]
    fn new_ids_stay_above_every_stored_row() {
        let dir = history_db_with("history-db-next-id", 3, 0);
        let stored: Vec<(i64, String)> = {
            let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
            conn.execute("UPDATE meta SET value = '1' WHERE key = 'next_id'", [])
                .unwrap();
            let mut q = conn.prepare("SELECT id, data FROM clips").unwrap();
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let max = stored.iter().map(|(id, _)| *id).max().unwrap() as u64;
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
        assert!(s.next_id > max, "next id {} vs {max}", s.next_id);
        for i in 0..5 {
            s.add_text(format!("new {i}"));
        }
        s.touch();
        s.save().unwrap();
        drop(s);
        let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
        for (id, data) in &stored {
            let now: String = conn
                .query_row("SELECT data FROM clips WHERE id = ?1", [id], |r| r.get(0))
                .unwrap();
            assert_eq!(&now, data, "row {id} kept as it was");
        }
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3 + 5);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A history.db saved by a newer ClipCraft (a higher schema version) is neither migrated
    /// down nor written: history is kept in memory, the toast says why, in both languages.
    #[test]
    fn a_history_db_from_a_newer_clipcraft_is_never_written() {
        let dir = history_db_with("history-db-newer", 4, 0);
        let path = dir.join("history.db");
        rusqlite::Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", crate::db::SCHEMA_VERSION + 1)
            .unwrap();
        let content = std::fs::read(&path).unwrap();
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(!s.has_history_db());
        assert!(s.clips.is_empty());
        assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
        let why = s.newer_history.clone().expect("noted");
        let (msg, detail) = crate::app::unreadable_note(&s.unreadable, Some(&why)).unwrap();
        assert!(msg.contains("newer ClipCraft"), "{msg}");
        assert!(detail.contains("schema version"), "{detail}");
        crate::i18n::set_language(crate::i18n::Language::Portuguese);
        let (pt, _) = crate::app::unreadable_note(&s.unreadable, Some(&why)).unwrap();
        crate::i18n::set_language(crate::i18n::Language::English);
        assert!(pt.contains("ClipCraft mais novo"), "{pt}");
        s.add_text("a new copy".into());
        s.touch();
        s.save().unwrap();
        s.save().unwrap();
        drop(s);
        assert_eq!(std::fs::read(&path).unwrap(), content, "untouched");
        assert!(!dir.join("history.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #137: a history.db whose `-wal` holds a row from before (a crash) that can't be read:
    /// the session never folds the log into the file, so both are left byte for byte.
    #[test]
    fn a_history_db_with_a_leftover_wal_is_left_alone() {
        let dir = history_db_with("history-db-leftover-wal", 4, 0);
        let path = dir.join("history.db");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.set_db_config(
                rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
                true,
            )
            .unwrap();
            conn.execute(
                "UPDATE clips SET id = id + 400 WHERE rank = (SELECT MIN(rank) FROM clips)",
                [],
            )
            .unwrap();
        }
        let wal = dir.join("history.db-wal");
        let content = std::fs::read(&path).unwrap();
        let log = std::fs::read(&wal).unwrap();
        assert!(!log.is_empty(), "the change is only in the log");
        assert_history_db_left_alone(&dir, &content, "a bad row in a leftover log");
        assert_eq!(
            std::fs::read(&wal).unwrap(),
            log,
            "history.db-wal untouched"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A 0.6.0 history.db (step 2 pending) with a row step 2 accepts but loading doesn't (keyed
    /// 5, it says it is item 9), with and without a log left from before: the session doesn't
    /// keep the migration, so history.db, its log and its version stay as they were.
    #[test]
    fn a_0_6_0_history_db_that_wont_load_is_not_migrated() {
        for leftover_wal in [false, true] {
            let what = format!("0.6.0, row keyed 5 holding item 9, leftover log: {leftover_wal}");
            let dir = test_dir(&format!("history-db-0.6.0-wont-load-{leftover_wal}"));
            write_0_6_0_history(
                &dir,
                &[(
                    7,
                    r#"{"id":7,"data":{"Text":"top"},"hash":1,"created":100}"#,
                )],
            );
            {
                let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
                if leftover_wal {
                    conn.set_db_config(
                        rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
                        true,
                    )
                    .unwrap();
                }
                conn.execute(
                    "INSERT INTO clips (id, rank, data) VALUES (5, 1, ?1)",
                    [r#"{"id":9,"data":{"Text":"misfiled"},"hash":2,"created":90}"#],
                )
                .unwrap();
            }
            let wal = dir.join("history.db-wal");
            let read_wal = || std::fs::read(&wal).unwrap_or_default();
            let log = read_wal();
            assert_eq!(!log.is_empty(), leftover_wal, "{what}");
            let content = std::fs::read(dir.join("history.db")).unwrap();
            assert_history_db_left_alone(&dir, &content, &what);
            assert_eq!(read_wal(), log, "{what}: history.db-wal untouched");
            let version: u32 = rusqlite::Connection::open(dir.join("history.db"))
                .unwrap()
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap();
            assert_eq!(version, 0, "{what}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The names in `dir`, sorted.
    fn names_in(dir: &std::path::Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        v.sort();
        v
    }

    /// #137: "Set the old history aside and start fresh…" on a history.db that can't be read
    /// renames it with its `-wal` and `-shm` (the database and log byte for byte), deletes nothing, and makes a new
    /// history.db holding this session's items; the next start reads it with no notice.
    #[test]
    fn an_unreadable_history_db_is_set_aside_and_a_fresh_one_made() {
        let dir = test_dir("history-db-set-aside");
        let files: [(&str, &[u8]); 3] = [
            ("history.db", b"not a database, but maybe recoverable"),
            ("history.db-wal", b"an old log"),
            ("history.db-shm", b"an old index"),
        ];
        for (f, b) in files {
            std::fs::write(dir.join(f), b).unwrap();
        }
        // A picture of the old history: no new item may take its id.
        std::fs::create_dir_all(dir.join("images")).unwrap();
        std::fs::write(dir.join("images").join("500.png"), b"old picture").unwrap();

        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(s.history_can_be_set_aside());
        assert!(
            s.next_id > 500,
            "next id {} is past images/500.png",
            s.next_id
        );
        s.add_text("copied this session".into());
        s.add_text("and this".into());
        s.touch();
        s.save().unwrap();

        let name = s.set_history_aside(1_234).unwrap();
        assert_eq!(name, "history.db.unreadable-1234");
        assert_eq!(name, Store::history_aside_name(1_234));
        for (f, b) in files {
            let moved = dir.join(f.replace("history.db", &name));
            let now = std::fs::read(&moved).unwrap();
            if f.ends_with("-shm") {
                // SQLite's shared-memory index: rebuilt from the log by every open (it holds
                // no data), so only that it moved along is checked.
                assert!(!now.is_empty(), "{f} kept as {moved:?}");
            } else {
                assert_eq!(now, b, "{f} kept as {moved:?}");
            }
        }
        assert_eq!(
            std::fs::read(dir.join("images").join("500.png")).unwrap(),
            b"old picture"
        );
        assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
        assert!(s.has_history_db());
        assert!(
            !s.history_can_be_set_aside(),
            "offered only while it can't be used"
        );
        assert!(crate::app::unreadable_note(&s.unreadable, None).is_none());
        // New copies are saved from now on.
        s.add_text("after starting fresh".into());
        s.touch();
        s.save().unwrap();
        drop(s);

        let s = Store::load_from(Some(dir.clone()));
        assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
        let texts: Vec<&str> = s.clips.iter().filter_map(|c| c.text()).collect();
        assert_eq!(
            texts,
            ["after starting fresh", "and this", "copied this session"]
        );
        drop(s);
        // Nothing was deleted: the three old files, the new database, and the picture.
        let names = names_in(&dir);
        for f in [
            "history.db",
            "history.db.unreadable-1234",
            "history.db.unreadable-1234-wal",
            "history.db.unreadable-1234-shm",
            "images",
        ] {
            assert!(names.iter().any(|n| n == f), "{f} in {names:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #137: a history.db from a newer ClipCraft can be set aside too: it keeps its version
    /// under the new name (for that ClipCraft to use again), and a new one is made.
    #[test]
    fn a_newer_history_db_can_be_set_aside() {
        let dir = history_db_with("history-db-set-aside-newer", 3, 0);
        let path = dir.join("history.db");
        rusqlite::Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", crate::db::SCHEMA_VERSION + 1)
            .unwrap();
        let content = std::fs::read(&path).unwrap();
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(s.newer_history.is_some());
        assert!(s.history_can_be_set_aside());
        s.add_text("this session".into());
        let name = s.set_history_aside(99).unwrap();
        assert!(s.newer_history.is_none());
        assert_eq!(std::fs::read(dir.join(&name)).unwrap(), content);
        drop(s);
        let s = Store::load_from(Some(dir.clone()));
        assert!(s.newer_history.is_none());
        assert_eq!(s.clips.len(), 1);
        assert_eq!(s.clips[0].text(), Some("this session"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #137: never offered, and refused, for a history that works; refused without touching
    /// anything when the new name is taken.
    #[test]
    fn setting_history_aside_is_refused_when_not_needed_or_the_name_is_taken() {
        let dir = history_db_with("history-db-set-aside-refused", 3, 0);
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(!s.history_can_be_set_aside());
        let before = names_in(&dir);
        assert!(s.set_history_aside(5).is_err());
        assert!(s.has_history_db(), "the working database stays open");
        assert_eq!(names_in(&dir), before);
        drop(s);

        let dir = test_dir("history-db-set-aside-taken");
        std::fs::write(dir.join("history.db"), b"broken").unwrap();
        std::fs::write(dir.join("history.db-wal"), b"log").unwrap();
        std::fs::write(dir.join("history.db.unreadable-7-wal"), b"someone else's").unwrap();
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        let before = names_in(&dir);
        assert!(s.set_history_aside(7).is_err());
        assert_eq!(names_in(&dir), before, "nothing moved");
        assert_eq!(std::fs::read(dir.join("history.db")).unwrap(), b"broken");
        assert!(s.history_can_be_set_aside(), "still offered");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #137: the start-up toast for an unreadable history.db points to "Start fresh…" instead
    /// of a restart (which doesn't help a damaged file), in both languages; other files keep
    /// their sentence.
    #[test]
    fn the_unreadable_history_toast_points_to_start_fresh() {
        let unreadable = vec![
            ("history.db", "file is not a database".to_string()),
            ("settings.json", "Permission denied".to_string()),
        ];
        let (msg, detail) = crate::app::unreadable_note(&unreadable, None).unwrap();
        assert!(msg.contains("“Start fresh…” in History"), "{msg}");
        assert!(msg.contains("Couldn't read settings.json."), "{msg}");
        assert!(!msg.contains("history.db, settings.json"), "{msg}");
        assert_eq!(detail, "file is not a database");
        let (newer, _) = crate::app::unreadable_note(&[], Some("v9")).unwrap();
        assert!(newer.contains("“Start fresh…”"), "{newer}");
        crate::i18n::set_language(crate::i18n::Language::Portuguese);
        let (pt, _) = crate::app::unreadable_note(&unreadable[..1], None).unwrap();
        crate::i18n::set_language(crate::i18n::Language::English);
        assert!(pt.contains("“Recomeçar…” no Histórico"), "{pt}");
        assert!(!pt.contains("reiniciar"), "{pt}");
    }

    /// Make `dir` read-only (Unix 0500). False, with the mode put back, when it can still be
    /// written to (running as root, as in a container): the caller skips its test then.
    #[cfg(unix)]
    pub(crate) fn make_read_only(dir: &std::path::Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        let probe = dir.join("write-probe");
        if std::fs::write(&probe, b"x").is_ok() {
            eprintln!(
                "skipped: {} is writable while read-only (root?)",
                dir.display()
            );
            let _ = std::fs::remove_file(&probe);
            make_writable(dir);
            return false;
        }
        true
    }

    #[cfg(unix)]
    pub(crate) fn make_writable(dir: &std::path::Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// #128: a save into a folder that can't be written (a read-only folder; a full disk is
    /// the same) fails without a word lost: it says what failed, the files are as they were,
    /// the store stays dirty, no save is due again for `SAVE_RETRY_SECS`, and the next save
    /// once the folder can be written writes it all. A file that couldn't be read at start is
    /// still never written.
    #[cfg(unix)]
    #[test]
    fn a_failed_save_keeps_the_changes_and_tries_again() {
        use std::os::unix::fs::PermissionsExt;
        let dir = test_dir("save-read-only");
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        s.save().unwrap();
        // secrets.json can't be read this session: it must never be written.
        let secrets = dir.join("secrets.json");
        std::fs::write(&secrets, b"[]").unwrap();
        std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o000)).unwrap();
        s.unreadable
            .push(("secrets.json", "Permission denied".into()));
        let settings_before = std::fs::read(dir.join("settings.json")).unwrap();
        // One file per folder (#273): the folder of files can't be written either.
        let snippets_dir = dir.join("snippets");
        let snippet_files = |d: &std::path::Path| -> Vec<(String, Vec<u8>)> {
            let mut v: Vec<(String, Vec<u8>)> = std::fs::read_dir(d)
                .unwrap()
                .flatten()
                .map(|e| {
                    (
                        e.file_name().to_string_lossy().into_owned(),
                        std::fs::read(e.path()).unwrap(),
                    )
                })
                .collect();
            v.sort();
            v
        };
        let snippets_before = snippet_files(&snippets_dir);
        assert!(!snippets_before.is_empty());
        if !make_read_only(&dir) || !make_read_only(&snippets_dir) {
            make_writable(&dir);
            std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o644)).unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }

        s.settings.max_history = 321;
        s.add_text_snippet(None, "New", "a new snippet");
        let e = s.save().unwrap_err();
        let failed: Vec<String> =
            e.0.iter()
                .filter_map(|f| match f {
                    SaveFailure::File { file, source } => {
                        assert_eq!(source.kind(), std::io::ErrorKind::PermissionDenied);
                        Some((*file).to_string())
                    }
                    SaveFailure::Snippet { path, source } => {
                        assert_eq!(source.kind(), std::io::ErrorKind::PermissionDenied);
                        Some(path.clone())
                    }
                    _ => None,
                })
                .collect();
        assert_eq!(failed.len(), 2, "{e}");
        assert!(failed.iter().any(|f| f.starts_with("snippets/")), "{e}");
        assert!(failed.iter().any(|f| f == "settings.json"), "{e}");
        assert!(s.dirty, "still to be saved");
        let said = s.save_error.clone().unwrap();
        assert!(
            said.contains("settings.json") && said.contains("snippets/"),
            "{said}"
        );
        assert!(!s.save_due(now_secs()), "not again at once");
        assert!(s.save_due(now_secs() + SAVE_RETRY_SECS));
        assert_eq!(
            std::fs::read(dir.join("settings.json")).unwrap(),
            settings_before
        );
        assert_eq!(snippet_files(&snippets_dir), snippets_before);

        make_writable(&dir);
        make_writable(&snippets_dir);
        s.save().unwrap();
        assert!(!s.dirty);
        assert_eq!(s.save_error, None);
        assert!(!dir.join("settings.tmp").exists());
        assert!(
            snippet_files(&snippets_dir)
                .iter()
                .all(|(n, _)| !n.ends_with(".tmp"))
        );
        let again = Store::load_from(Some(dir.clone()));
        assert_eq!(again.settings.max_history, 321);
        assert!(
            again
                .folders
                .iter()
                .flat_map(|f| &f.snippets)
                .any(|sn| sn.content == "a new snippet")
        );
        std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(std::fs::read(&secrets).unwrap(), b"[]", "never written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #128: history.db refusing a write (here a full disk, made by a trigger) leaves the
    /// store dirty, and the next save writes every change the failed one should have.
    #[test]
    fn a_failed_history_write_is_saved_by_the_next_save() {
        let dir = test_dir("save-history-full");
        let mut s = Store::load_from(Some(dir.clone()));
        s.add_text("first".into());
        s.save().unwrap();
        s.disk
            .lock()
            .unwrap()
            .db
            .as_ref()
            .unwrap()
            .fail_writes(true);
        s.add_text("second".into());
        let e = s.save().unwrap_err();
        assert!(matches!(e.0.as_slice(), [SaveFailure::History(_)]), "{e:?}");
        assert!(s.dirty);
        assert!(s.save_error.as_deref().unwrap().starts_with("history.db: "));
        s.disk
            .lock()
            .unwrap()
            .db
            .as_ref()
            .unwrap()
            .fail_writes(false);
        s.save().unwrap();
        drop(s);
        let s = Store::load_from(Some(dir.clone()));
        let texts: Vec<&str> = s.clips.iter().filter_map(|c| c.text()).collect();
        assert_eq!(texts, ["second", "first"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #128: a picture whose file can't be written (copied, made a snippet, restored by Undo
    /// or imported) stays in memory and is written by the next save that can.
    #[cfg(unix)]
    #[test]
    fn a_picture_that_cant_be_written_is_written_later() {
        let dir = test_dir("save-images-read-only");
        let mut s = Store::load_from(Some(dir.clone()));
        s.save().unwrap();
        let images = dir.join("images");
        if !make_read_only(&images) {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let rgba = vec![200u8; 2 * 3 * 4];
        assert!(s.add_image(2, 3, rgba.clone(), hash_image(2, 3, &rgba)));
        let id = s.clips[0].id;
        let snip = s.add_snippet_from_clip(id, None).unwrap();
        assert!(s.image(id).is_some(), "kept in memory");
        let e = s.save().unwrap_err();
        let ids: Vec<u64> =
            e.0.iter()
                .filter_map(|f| match f {
                    SaveFailure::Image { id, .. } => Some(*id),
                    _ => None,
                })
                .collect();
        assert_eq!(ids, [id, snip], "{e}");
        assert!(s.dirty);

        make_writable(&images);
        s.save().unwrap();
        for n in [id, snip] {
            let img = image::open(images.join(format!("{n}.png")))
                .unwrap()
                .to_rgba8();
            assert_eq!(img.into_raw(), rgba, "picture {n}");
        }
        // A picture deleted before it could be written isn't written afterwards.
        make_read_only(&images);
        let rgba2 = vec![9u8; 4];
        s.add_image(1, 1, rgba2.clone(), hash_image(1, 1, &rgba2));
        let gone = s.clips[0].id;
        s.remove(gone);
        make_writable(&images);
        s.save().unwrap();
        assert!(!images.join(format!("{gone}.png")).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #128: a fingerprint key that can't be written at start is said like a failed save; no
    /// fingerprint made with it is saved until it is written, which the next save does.
    #[cfg(unix)]
    #[test]
    fn a_fingerprint_key_that_cant_be_written_is_written_later() {
        let dir = test_dir("save-key-read-only");
        if !make_read_only(&dir) {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(
            s.save_error
                .as_deref()
                .is_some_and(|e| e.starts_with("fingerprint.key: ")),
            "{:?}",
            s.save_error
        );
        assert!(
            s.unreadable.is_empty(),
            "nothing unreadable: it isn't there"
        );
        let id = s.add_secret("PIN", "1234").unwrap();
        assert!(
            !s.secrets[0].has_fingerprint(),
            "not saved with a key the next start wouldn't have"
        );
        let e = s.save().unwrap_err();
        assert!(e.0.iter().any(|f| matches!(f, SaveFailure::Key(_))), "{e}");

        make_writable(&dir);
        s.save().unwrap();
        assert_eq!(s.save_error, None);
        let key = s.fp_key.unwrap();
        assert_eq!(
            crate::secrets::local_fingerprint_key(Some(&dir)),
            (key, crate::secrets::KeyOrigin::Saved),
            "written"
        );
        // Lasting now: the fingerprint comes on the next use and is saved.
        s.read_secret(id).unwrap();
        assert!(s.secrets[0].has_fingerprint());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// PR #142 review follow-up: two saves both carry a key that couldn't be written at start
    /// (`save_now` taking a snapshot while the save thread writes). The older one writes the
    /// key; the newer one then finds it there, and its result is recorded first. The key is on
    /// disk, so it counts as written: fingerprints made with it are saved from here on, not
    /// kept for this session only.
    #[test]
    fn a_key_written_by_an_older_save_recorded_late_still_counts_as_written() {
        let dir = test_dir("save-key-two-jobs");
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        let key = s.fp_key.unwrap();
        // The state a key that couldn't be written at start leaves (as in the test above,
        // without needing a read-only folder, so it runs as root too).
        std::fs::remove_file(dir.join("fingerprint.key")).unwrap();
        s.unsaved_key = true;
        s.fp_key_session_only = true;
        let older = s.begin_save().unwrap();
        let newer = s.begin_save().unwrap();
        assert_eq!((older.key, newer.key), (Some(key), Some(key)));
        let older = older.run();
        let newer = newer.run();
        assert!(!newer.superseded);
        s.finish_save(newer).unwrap();
        s.finish_save(older).unwrap();
        assert_eq!(
            crate::secrets::local_fingerprint_key(Some(&dir)),
            (key, crate::secrets::KeyOrigin::Saved),
            "the key is on disk"
        );
        assert!(!s.unsaved_key);
        assert_eq!(s.lasting_fp_key(), Some(key), "not this session's only");
        let id = s.add_secret("PIN", "1234").unwrap();
        s.read_secret(id).unwrap();
        assert!(s.secrets[0].has_fingerprint(), "saved with the key");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A history.db that isn't there is made new, as on a first start, with no notice (#135).
    #[test]
    fn a_missing_history_db_is_made_new() {
        let dir = test_dir("history-db-missing");
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
        assert!(s.has_history_db());
        assert!(dir.join("history.db").exists());
        s.add_text("first".into());
        s.touch();
        s.save().unwrap();
        assert!(!dir.join("history.json").exists());
        let s = Store::load_from(Some(dir.clone()));
        assert_eq!(s.clips[0].text(), Some("first"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A data folder as ClipCraft 0.4.3 wrote it (files frozen here by hand), loaded the way the
    /// app loads it (`Store::load_from`), with every stored time and every date made from it.
    /// Run only in the one-zone process.
    fn old_data_report() -> String {
        let zone = std::env::var("CLIPCRAFT_TEST_ZONE")
            .unwrap()
            .replace('/', "-");
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("old-dates-{zone}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("settings.json"),
            r#"{"max_history":500,"settings_rev":2,"language":"English","check_updates":true,"update_last_check":1792889999}"#,
        )
        .unwrap();
        std::fs::write(dir.join("secrets.json"), r#"[{"id":40,"name":"Wi-Fi","created":1541300399,"last_used":1550368800,"uses":4,"fp":null}]"#)
            .unwrap();
        let clips = [
            r#"{"id":7,"data":{"Text":"newest"},"hash":1,"created":1798757999,"last_used":1798758000,"uses":2,"pinned":true,"sensitive":null,"expires_at":null,"name":null,"first_copied":1774745999,"copies":3,"source":null,"lang":null}"#,
            r#"{"id":6,"data":{"Text":"older"},"hash":2,"created":1550368800,"last_used":0,"uses":0,"pinned":false,"sensitive":null,"expires_at":null,"name":null,"first_copied":0,"copies":1,"source":null,"lang":null}"#,
            r#"{"id":5,"data":{"Image":{"width":3,"height":2}},"hash":3,"created":1795563000}"#,
        ];
        {
            let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
            conn.execute_batch(
                "CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
                 CREATE INDEX clips_rank ON clips(rank);
                 CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta (key, value) VALUES ('next_id', '50');",
            )
            .unwrap();
            for (i, c) in clips.iter().enumerate() {
                conn.execute(
                    "INSERT INTO clips (id, rank, data) VALUES (?1, ?2, ?3)",
                    rusqlite::params![7 - i as i64, 10 - i as i64, c],
                )
                .unwrap();
            }
        }
        let s = Store::load_from(Some(dir.clone()));
        let _ = std::fs::remove_dir_all(&dir);

        let now = 1_798_761_600; // 2027-01-01 00:00 UTC
        let mut out = String::from("old data:\n");
        let st = &s.settings;
        out += &format!(
            "update_last_check={} shown={}\n",
            st.update_last_check,
            shown_date_seen_at(st.update_last_check, now)
        );
        out += &format!(
            "update due at {now}: {}\n",
            crate::update::due(st.check_updates, st.update_last_check, now)
        );
        for x in &s.secrets {
            out += &format!(
                "secret {} created={} last_used={} shown={}\n",
                x.id,
                x.created,
                x.last_used,
                shown_date_seen_at(x.created, now)
            );
        }
        for c in &s.clips {
            out += &format!(
                "clip {} created={} first_copied={} last_used={} expires_at={:?} shown={} first={} day={} older than 30 days: {}\n",
                c.id,
                c.created,
                c.first_copied,
                c.last_used,
                c.expires_at,
                shown_date_seen_at(c.created, now),
                shown_date_seen_at(c.first_copied, now),
                shown_day(c.created),
                too_old(c, 30, now),
            );
        }
        out += &format!(
            "export: {}\n",
            String::from_utf8(s.history_export().unwrap())
                .unwrap()
                .replace('\n', " ")
        );
        let backup: serde_json::Value =
            serde_json::from_str(&crate::importer::backup_json(&s)).unwrap();
        out += &format!("backup: {}\n", backup["history"]);
        out
    }

    /// Run alone by `local_dates_are_pinned_in_every_zone`, with TZ set.
    #[test]
    #[ignore = "run by local_dates_are_pinned_in_every_zone with TZ set"]
    fn local_dates_in_one_zone() {
        let zone = std::env::var("CLIPCRAFT_TEST_ZONE")
            .expect("run by local_dates_are_pinned_in_every_zone");
        let got = local_dates_report();
        if std::env::var_os("CLIPCRAFT_TEST_PRINT").is_some() {
            println!("=== {zone}\n{got}===");
        }
        if zone != UNPINNED {
            assert_eq!(got, pinned_dates(&zone), "local dates in {zone}");
        }
    }

    /// For `local_dates_in_one_zone`: print only, compare nothing.
    const UNPINNED: &str = "unpinned";

    /// Runs `local_dates_in_one_zone` in its own process, with TZ set to `tz` (or unset), and
    /// returns the dates it printed. The local zone is read once per process, hence the process.
    fn dates_in_process(tz: Option<&str>, zone: &str) -> String {
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args([
            "--exact",
            "store::tests::local_dates_in_one_zone",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("CLIPCRAFT_TEST_ZONE", zone)
        .env("CLIPCRAFT_TEST_PRINT", "1");
        match tz {
            Some(tz) => cmd.env("TZ", tz),
            None => cmd.env_remove("TZ"),
        };
        let out = cmd.output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        assert!(
            out.status.success() && text.contains("1 passed"),
            "TZ={tz:?}:\n{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let start = format!("=== {zone}\n");
        let i = text.find(&start).expect("dates printed") + start.len();
        text[i..i + text[i..].find("===\n").unwrap()].to_string()
    }

    /// #83: local dates (exports, {date}/{time}, "Today 20:37", "24 Nov 2026") and the dates
    /// of a 0.4.3 data folder are the same as with chrono, in each zone, read from TZ the way
    /// the app reads it.
    #[test]
    fn local_dates_are_pinned_in_every_zone() {
        for zone in PINNED_ZONES {
            assert!(!pinned_dates(zone).is_empty(), "{zone} is pinned");
            assert_eq!(dates_in_process(Some(zone), zone), pinned_dates(zone));
        }
    }

    /// #83: an empty TZ means UTC, and an invalid one falls back to the computer's own zone
    /// (as with chrono) without a panic. Other spellings chrono accepted still work.
    #[test]
    fn local_zone_falls_back_like_chrono() {
        assert_eq!(dates_in_process(Some(""), UNPINNED), pinned_dates("UTC"));
        assert_eq!(
            dates_in_process(Some(":Europe/Berlin"), UNPINNED),
            pinned_dates("Europe/Berlin")
        );
        let own = dates_in_process(None, UNPINNED);
        for bad in ["Invalid/Zone", "garbage!!"] {
            let got = dates_in_process(Some(bad), UNPINNED);
            // Unix reads /etc/localtime again; Windows falls back to UTC (chrono ignored TZ there).
            if cfg!(unix) {
                assert_eq!(got, own, "TZ={bad}");
            } else {
                assert_eq!(got, pinned_dates("UTC"), "TZ={bad}");
            }
        }
    }

    /// #83: a corrupt time far outside any real one shows nothing rather than panicking. (chrono
    /// showed years past 9999; jiff stops there.) Above i64::MAX wraps as it did with chrono.
    #[test]
    fn impossible_times_show_nothing() {
        let far = 300_000_000_000; // the year 11476
        assert_eq!(local_time(far), "");
        assert_eq!(shown_day(far), "");
        assert_eq!(shown_date_seen_at(far, 1_800_000_000), "");
        assert_eq!(shown_date_seen_at(1_800_000_000, far), "");
        assert_eq!(
            expand_placeholders_at("{date} {time} {clipboard}", Some("c"), far),
            "{date} {time} c"
        );
        let wrapped = local_time(u64::MAX); // -1 s: the last second of 1969 in UTC
        assert!(
            wrapped.starts_with("1969-12-31 ") || wrapped.starts_with("1970-01-01 "),
            "{wrapped}"
        );
    }

    const PINNED_ZONES: [&str; 4] = ["UTC", "Europe/Berlin", "America/Sao_Paulo", "Asia/Kolkata"];

    /// The section of apps/clipcraft/src/testdata/local_dates.txt for `zone`.
    fn pinned_dates(zone: &str) -> String {
        let all = include_str!("testdata/local_dates.txt").replace("\r\n", "\n");
        let start = format!("=== {zone}\n");
        let Some(i) = all.find(&start) else {
            return String::new();
        };
        let rest = &all[i + start.len()..];
        rest[..rest.find("===\n").unwrap_or(rest.len())].to_string()
    }

    #[test]
    fn text_becomes_code_and_is_formatted() {
        let mut s = Store::empty(None);
        s.add_text("select a from t where b = 1".into());
        let id = s.clips[0].id;
        assert_eq!(s.clips[0].lang, None);
        // Turning it into code changes how it is shown, not the text.
        s.set_clip_lang(id, Some(crate::code::Lang::Sql));
        assert_eq!(s.clips[0].text(), Some("select a from t where b = 1"));
        assert!(s.format_clip(id).unwrap());
        assert_eq!(s.clips[0].text(), Some("SELECT a\nFROM t\nWHERE b = 1"));
        assert_eq!(s.clips[0].hash, hash_text("SELECT a\nFROM t\nWHERE b = 1"));
        assert!(!s.format_clip(id).unwrap()); // already tidy
        // Broken JSON is reported and the text is kept.
        s.add_text("{broken".into());
        let bad = s.clips[0].id;
        s.set_clip_lang(bad, Some(crate::code::Lang::Json));
        assert!(s.format_clip(bad).is_err());
        assert_eq!(s.clips[0].text(), Some("{broken"));
        // A snippet made from a code item keeps its language, and formats the same way.
        let sid = s.add_snippet_from_clip(id, None).unwrap();
        assert_eq!(s.snippet(sid).unwrap().1.lang, Some(crate::code::Lang::Sql));
        s.set_snippet_lang(sid, None);
        assert!(!s.format_snippet(sid).unwrap()); // plain text is never formatted
        // "Format when turning into code" and "mark copies as code".
        s.settings.code_format_on_convert = true;
        s.settings.code_auto_detect = true;
        s.add_text("{\"a\":1}".into());
        assert_eq!(s.clips[0].lang, Some(crate::code::Lang::Json));
        s.add_text("update t set a = 1".into());
        let u = s.clips[0].id;
        s.clips[0].lang = None;
        s.set_clip_lang(u, Some(crate::code::Lang::Sql));
        assert_eq!(s.clips[0].text(), Some("UPDATE t\nSET a = 1"));
        // Plain sentences and temporary items are left alone.
        s.add_text("Remember to water the plants".into());
        assert_eq!(s.clips[0].lang, None);
        // Items saved before this feature existed still load.
        let old: Clip =
            serde_json::from_str(r#"{"id":1,"data":{"Text":"x"},"hash":1,"created":1}"#).unwrap();
        assert_eq!(old.lang, None);
    }

    #[test]
    fn detects_cards() {
        assert_eq!(
            detect_sensitive("4111 1111 1111 1111"),
            Some(Sensitive::Card)
        );
        assert_eq!(detect_sensitive("4111-1111-1111-1112"), None);
        assert_eq!(detect_sensitive("1234"), None);
    }

    #[test]
    fn detects_passwords_and_keys() {
        assert_eq!(detect_sensitive("Tr0ub4dor&3x"), Some(Sensitive::Password));
        assert_eq!(detect_sensitive("hello world"), None);
        assert_eq!(detect_sensitive("https://example.com/a?b=C1"), None);
        assert_eq!(
            detect_sensitive("ghp_abcdefghijklmnop1234"),
            Some(Sensitive::SecretKey)
        );
        assert_eq!(detect_sensitive("someone@example.com"), None);
        assert_eq!(detect_sensitive("Vec::<u8>::new()"), None);
    }

    /// #219: a colour code mixes letters, digits and symbols like a password, and must not be
    /// hidden as one; a password that merely starts like one still is.
    #[test]
    fn colour_codes_are_not_passwords() {
        for t in [
            "#3999d8cc",
            "#3999D8CC",
            "#4078FF80",
            "rgb(57,153,216)",
            "rgba(57,153,216,0.8)",
            "hsl(204,67%,54%)",
            "hsla(204,67%,54%,0.8)",
            "RGB(57 153 216 / 80%)",
        ] {
            assert_eq!(detect_sensitive(t), None, "{t}");
        }
        assert_eq!(detect_sensitive("#3999d8cc!"), Some(Sensitive::Password));
        assert_eq!(detect_sensitive("Tr0ub4dor&3x"), Some(Sensitive::Password));
    }

    /// Made-up values, built at run time so no secret scanner mistakes them for real ones.
    fn fake(prefix: &str, unit: &str, n: usize) -> String {
        format!("{prefix}{}", unit.repeat(n))
    }

    #[test]
    fn detects_more_secret_shapes() {
        let key = |t: &str| detect_sensitive(t) == Some(Sensitive::SecretKey);
        // Long hex: API keys, a wallet's private key.
        assert!(key(&fake("", "9F86D081", 6)), "48 capital hex");
        assert!(key(&fake("0x", "a1b2c3d4", 4)), "0x and 32 hex");
        assert!(key(&fake("0x", "9f86d081", 8)), "0x and 64 hex");
        // The same lengths (and 40) with a word that names a secret in front.
        for h in [
            fake("", "a1b2c3d4", 4),
            fake("", "a1b2c3d4", 5),
            fake("", "9f86d081", 8),
        ] {
            for t in [
                format!("key={h}"),
                format!("api_key={h}"),
                format!("SECRET: {h}"),
                format!("token {h}"),
                format!("client_secret=\"{h}\""),
                format!("name: x\npassword: {h}\n"),
            ] {
                assert!(key(&t), "{t}");
            }
        }
        // More token prefixes, also longer than 64 characters.
        for t in [
            fake("ghu_", "aB3d", 9),
            fake("ghr_", "aB3d", 9),
            fake("sk_test_", "aB3d", 6),
            fake("rk_test_", "aB3d", 6),
            fake("npm_", "aB3d", 9),
            fake("hf_", "aB3d", 9),
            fake("shpat_", "a1b2", 8),
            fake("xapp-1-", "A0B1-", 6),
            fake("xoxs-", "1234-", 6),
            fake("pypi-", "AgEIcHlwaS5vcmc_", 5),
            fake("SG.", "aB3d-", 4) + &fake(".", "aB3d", 11),
            fake("ASIA", "Q7X2", 4),
            fake("sk_test_", "aB3d", 30),
        ] {
            assert!(key(&t), "{t}");
        }
        // Passwords in links.
        assert!(key("postgres://app:Hunter2pw@db.internal:5432/app"));
        assert!(key("redis://:s3cretpw@localhost:6379"));
        assert!(key(
            "DATABASE_URL is mysql://root:pw123456@10.0.0.2/x, use it"
        ));
        // Headers and .env blocks.
        let bearer = fake("Bearer ", "aB3d", 8);
        assert!(key(&bearer));
        assert!(key(&format!("curl -H 'Authorization: {bearer}' https://x")));
        assert!(key("Authorization: Basic dXNlcjpwYXNzd29yZA=="));
        assert!(key("Authorization: Custom a1b2c3d4e5f6g7h8i9"));
        assert!(key("authorization: Token abcd1234"));
        assert!(key(&format!(
            "DEBUG=true\nPORT=8080\nSTRIPE_SECRET={}\n",
            fake("", "aB3d", 6)
        )));
        assert!(key("export GITHUB_TOKEN=\"abc123def456ghi\""));
        assert!(key("DB_PASSWORD = correct-horse-battery"));
        // A private key whatever the size, also inside other text.
        let pem = format!(
            "-----BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----",
            fake("", "MIIJKAIBAAKCAgEA", 400)
        );
        assert!(pem.len() > 4096);
        assert!(key(&pem));
        assert!(key(&format!(
            "apiVersion: v1\nclient-key-data: x\n{pem}\nusers: []"
        )));
        assert!(key(&format!(
            "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n{pem}"
        )));
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        let none = |t: &str| detect_sensitive(t).is_none();
        // A git commit (40 hex) is copied all the time and is not secret; short ones neither.
        assert!(none("e251072b5d1c0e7a8f3b9c2d4e6f8a0b1c3d5e7f"));
        assert!(none("e251072"));
        assert!(none(
            "Reverts e251072b5d1c0e7a8f3b9c2d4e6f8a0b1c3d5e7f, which broke the build"
        ));
        // MD5 and SHA-256 checksums, bare or as `shasum` prints them, in either case.
        let md5 = fake("", "d41d8cd9", 4);
        let sha = fake("", "9f86d081", 8);
        assert!(none(&md5));
        assert!(none(&sha));
        assert!(none(&sha.to_uppercase()));
        assert!(none(&format!("{sha}  clipcraft-0.9.0.dmg")));
        assert!(none(&format!("SHA-256: {sha}")));
        assert!(none(&format!("MD5 (file.zip) = {md5}")));
        assert!(none(&format!("{sha}  public-key.asc")));
        // False positives from the header and .env rules.
        assert!(none("Authorization: Missing credentials"));
        assert!(none("Authorization: Invalid credentials provided"));
        assert!(none("SECRET_NAME=my-app-secret"));
        assert!(none("export DB_PASSWORD_FILE=secrets/db-password-v2"));
        assert!(none("AWS_SECRET_ID=prod-db-credentials"));
        // UUIDs, numbers, words that only look like prefixes.
        assert!(none("123e4567-e89b-12d3-a456-426614174000"));
        assert!(none("12345678901234567890123456789012"));
        assert!(none("abcdefabcdefabcdefabcdefabcdefab"));
        assert!(none("hf_model_name_for_the_checkpoint"));
        assert!(none("ASIAN_FOOD_MARKET_LIST"));
        assert!(none("sk_test_helpers_module"));
        // Links without a password.
        assert!(none("https://github.com/MurilloMaia/clipcraft/pull/12"));
        assert!(none("ssh://git@github.com/MurilloMaia/clipcraft.git"));
        assert!(none("https://user@example.com/x"));
        assert!(none("https://example.com/a:b@c"));
        assert!(none("http://localhost:8080/login?next=/a@b"));
        // Prose and code that mention these words.
        assert!(none("The bearer of this letter is my friend."));
        assert!(none("Send the Authorization: header with your token."));
        assert!(none(
            "curl -H \"Authorization: Bearer $GITHUB_TOKEN\" https://x"
        ));
        assert!(none("Authorization: Bearer <token>"));
        assert!(none("let token = std::env::var(\"API_TOKEN\")?;"));
        // .env lines that are not secrets.
        assert!(none(
            "PATH=/usr/local/bin:/usr/bin\nDEBUG=true\nHOME=/home/me"
        ));
        assert!(none("API_TOKEN=${API_TOKEN}"));
        assert!(none("TOKEN_TTL=3600"));
        assert!(none("GOOGLE_APPLICATION_CREDENTIALS=/etc/app/creds.json"));
        assert!(none("TOKEN_URL=https://example.com/oauth/token"));
        assert!(none("SECRET=short"));
        // A certificate or public key is not a private key.
        assert!(none(
            "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----"
        ));
        assert!(none(
            "-----BEGIN PUBLIC KEY-----\nMIIB\n-----END PUBLIC KEY-----"
        ));
        assert!(none(
            &"Notes about PRIVATE KEY handling.\nAnd about -----BEGIN markers.\n".repeat(100)
        ));
    }

    /// Hiding from screen sharing is off by default and settings files from before it load.
    #[test]
    fn hide_from_capture_is_off_unless_chosen() {
        assert!(!Settings::default().hide_from_capture);
        let old: Settings = serde_json::from_str(r#"{"max_history":300}"#).expect("loads");
        assert!(!old.hide_from_capture);
        let on: Settings = serde_json::from_str(r#"{"hide_from_capture":true}"#).expect("loads");
        assert!(on.hide_from_capture);
    }

    /// The splash screen is on by default (owner's decision, #294): a new install and a
    /// settings file from before it get it; one that turned it off keeps it off.
    #[test]
    fn show_splash_is_on_unless_turned_off() {
        assert!(Settings::default().show_splash);
        assert!(Settings::first_install(false).show_splash);
        let old: Settings = serde_json::from_str(r#"{"max_history":300}"#).expect("loads");
        assert!(old.show_splash);
        let off: Settings = serde_json::from_str(r#"{"show_splash":false}"#).expect("loads");
        assert!(!off.show_splash);
        let again = serde_json::to_string(&off).expect("saves");
        let back: Settings = serde_json::from_str(&again).expect("loads");
        assert!(!back.show_splash);
    }

    #[test]
    fn expiry_removes_sensitive() {
        let mut s = Store::empty(None);
        s.settings.sensitive_ttl_secs = 0;
        assert!(s.add_text("4111 1111 1111 1111".into()));
        assert!(s.add_text("plain note".into()));
        assert!(s.expire(now_secs() + 1));
        assert_eq!(s.clips.len(), 1);
        assert_eq!(s.expired_hashes.len(), 1);
    }

    #[test]
    fn trim_keeps_pinned() {
        let mut s = Store::empty(None);
        s.settings.max_history = 2;
        s.add_text("one".into());
        s.clips[0].pinned = true;
        s.add_text("two".into());
        s.add_text("three".into());
        s.add_text("four".into());
        assert_eq!(s.clips.len(), 3);
        assert!(s.clips.iter().any(|c| c.text() == Some("one")));
    }

    #[test]
    fn trim_count_matches_trim() {
        let mut s = Store::empty(None);
        s.settings.max_history = 100;
        for i in 0..40 {
            s.add_text(format!("item {i}"));
        }
        s.clips[5].pinned = true;
        // 39 unpinned items: raising the limit, or keeping it, removes nothing.
        assert_eq!(s.trim_count(500), 0);
        assert_eq!(s.trim_count(39), 0);
        assert_eq!(s.trim_count(10), 29);
        // A limit of 0 is treated as 1, like `trim` does.
        assert_eq!(s.trim_count(0), 38);
        // Asking doesn't remove anything.
        assert_eq!(s.clips.len(), 40);
        s.settings.max_history = 10;
        s.trim();
        assert_eq!(s.clips.len(), 11); // 10 unpinned + the pinned one
        assert!(s.clips.iter().any(|c| c.pinned));
        assert_eq!(s.clips[0].text(), Some("item 39")); // the newest stay
        assert_eq!(s.trim_count(10), 0);
    }

    #[test]
    fn age_count_matches_expire() {
        let mut s = Store::empty(None);
        let now = now_secs();
        for (i, days_ago) in [40u64, 10, 5, 2, 0].iter().enumerate() {
            s.add_text(format!("item {i}"));
            s.clips[0].created = now - days_ago * 86_400 - 60;
        }
        s.clips
            .iter_mut()
            .find(|c| c.text() == Some("item 0"))
            .unwrap()
            .pinned = true;
        assert_eq!(s.age_count(0, now), 0); // 0 days: keep everything
        assert_eq!(s.age_count(30, now), 0); // only the pinned one is that old
        assert_eq!(s.age_count(3, now), 2);
        assert_eq!(s.age_count(1, now), 3);
        assert_eq!(s.clips.len(), 5);
        s.settings.max_age_days = 3;
        assert!(s.expire(now));
        assert_eq!(s.clips.len(), 3);
        assert_eq!(s.age_count(3, now), 0);
    }

    #[test]
    fn delete_gestures_are_off_for_new_settings_only() {
        // New settings, and settings files without these fields, have them off.
        let d = Settings::default();
        assert!(!d.alt_deletes);
        assert!(!d.shift_paste_deletes);
        let missing: Settings = serde_json::from_str(r#"{"max_history": 80}"#).unwrap();
        assert_eq!(missing.max_history, 80);
        assert!(!missing.alt_deletes);
        assert!(!missing.shift_paste_deletes);
        // A saved choice is kept.
        let on: Settings =
            serde_json::from_str(r#"{"alt_deletes": true, "shift_paste_deletes": true}"#).unwrap();
        assert!(on.alt_deletes && on.shift_paste_deletes);
        // A whole file saved by an older version (both on, the old default) loads with them on.
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        old["alt_deletes"] = true.into();
        old["shift_paste_deletes"] = true.into();
        let old: Settings = serde_json::from_value(old).unwrap();
        assert!(old.alt_deletes && old.shift_paste_deletes);
        // And "off" round-trips.
        let back: Settings = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert!(!back.alt_deletes && !back.shift_paste_deletes);
    }

    /// Found with the `settings_file` fuzz target's round-trip check: a number too large for
    /// an f32 read as infinity, was saved as `null`, and the next start could read nothing of
    /// settings.json (it was set aside, and every setting went back to its default).
    #[test]
    fn a_number_too_large_gets_its_default_and_the_file_saves_readable() {
        let st = Settings::from_file(
            br#"{"ui_scale": 1e39, "glow": -1e39, "glass": 0.5, "popup_last_pos": [1e39, 2.0],
                "max_history": 77}"#,
        )
        .unwrap();
        let d = Settings::default();
        assert_eq!((st.ui_scale, st.glow, st.glass), (d.ui_scale, d.glow, 0.5));
        assert_eq!(st.popup_last_pos, None);
        assert_eq!(st.max_history, 77, "the rest of the file is kept");
        let saved = serde_json::to_vec_pretty(&st).unwrap();
        let back = Settings::from_file(&saved).expect("what is saved reads back");
        assert_eq!(back.max_history, 77);
        let kept = Settings::from_file(br#"{"popup_last_pos": [10.5, 2.0]}"#).unwrap();
        assert_eq!(kept.popup_last_pos, Some((10.5, 2.0)));
    }

    /// #366: the person's in-app shortcut changes are one optional field, `keymap`. A file with
    /// changes still reads in 0.4.4's `Settings` (which ignores the field: the file is not set
    /// aside and every other setting loads); this build reads it back as it was written; a file
    /// from before it has none, and one written with no changes has none either; a value of
    /// another shape reads as no changes and does not set the file aside.
    #[test]
    fn a_keymap_in_settings_json_reads_in_older_and_newer_builds() {
        let mut st = Settings {
            max_history: 123,
            ..Settings::default()
        };
        let mut km = crate::keymap::build(&st);
        let os = crate::keymap::os();
        let pause = clipcraft_keymap::Chord::parse("Ctrl+Alt+J", os).unwrap();
        let change = km.set("window.pause", vec![pause]);
        crate::settings_ui::keymap_page::write_back(&mut st, &km, &change);
        let file = serde_json::to_vec_pretty(&st).unwrap();
        assert!(String::from_utf8_lossy(&file).contains("\"keymap\""));
        // Version 0.4.4 (and every build since, until this one) reads it, and its own fields
        // come out as they were.
        let old: Settings044 = serde_json::from_slice(&file).expect("an older build reads it");
        assert_eq!(old.max_history, 123);
        // This build reads it back and writes the same.
        let loaded = Settings::from_file(&file).expect("this build reads it");
        assert_eq!(loaded.keymap, st.keymap);
        assert_eq!(
            crate::keymap::build(&loaded).chords("window.pause"),
            [pause]
        );
        // A file from before it, and one with no changes: no `keymap` key.
        let before = Settings::from_file(br#"{"max_history": 5}"#).unwrap();
        assert!(before.keymap.is_empty());
        assert!(!String::from_utf8_lossy(&serde_json::to_vec(&before).unwrap()).contains("keymap"));
        assert!(
            !String::from_utf8_lossy(&serde_json::to_vec(&Settings::default()).unwrap())
                .contains("keymap")
        );
        // Another shape is no changes, and the file still loads.
        for odd in ["null", "3", "\"x\"", "[1, 2]", "{}"] {
            let text = format!(r#"{{"max_history": 5, "keymap": {odd}}}"#);
            let st = Settings::from_file(text.as_bytes()).expect("not set aside");
            assert_eq!(st.max_history, 5);
            assert!(st.keymap.is_empty(), "{odd}");
        }
    }

    /// A `settings.json` as ClipCraft 0.14.0 itself wrote it (its `Store::save`, run from the
    /// 0.14.0 source: a history size of 124, four rules of the catalogue, and the tray mark
    /// "ClipboardLines", which 0.15.0 no longer offers), opened by this build: nothing is set
    /// aside, what the person chose is kept, every setting added since has its default (a pasted
    /// snippet is kept in the history, the copy key is not pressed for `{selection}`, no key is
    /// remapped), and the removed mark reads as the ClipCraft mark. What this build then writes
    /// keeps the keys 0.14.0 reads, with the values it would read back.
    #[test]
    fn a_settings_file_written_by_0_14_0_loads_and_is_written_back_for_it() {
        const SETTINGS_0_14_0: &str = include_str!("testdata/settings-0.14.0.json");
        let dir = test_dir("settings-0.14.0");
        std::fs::write(dir.join("settings.json"), SETTINGS_0_14_0).unwrap();
        let mut s = Store::load_from(Some(dir.clone()));
        let aside = |dir: &std::path::Path| {
            std::fs::read_dir(dir)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().contains("unreadable"))
                .count()
        };
        assert_eq!(aside(&dir), 0, "nothing was set aside");
        assert_eq!(s.settings.max_history, 124);
        assert_eq!(s.settings.sensitive_rules.0.len(), 4);
        assert_eq!(s.settings.auto_backup.id, "0a1b2c3d");
        assert!(s.settings.auto_backup.home.is_empty(), "a 0.14.0 mark");
        assert!(s.settings.keep_pasted_snippets);
        assert!(!s.settings.snippet_selection_copy);
        assert!(s.settings.keymap.is_empty());
        assert_eq!(s.settings.tray_icon_mark, Some(TrayIconMark::AppMark));
        // This build saves; the keys 0.14.0 wrote are all still there, with its values for the
        // ones this build did not have to change.
        s.settings.max_history = 125;
        s.touch();
        s.save().unwrap();
        assert_eq!(aside(&dir), 0);
        let old: serde_json::Value = serde_json::from_str(SETTINGS_0_14_0).unwrap();
        let new: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
        for (key, was) in old.as_object().unwrap() {
            let now = new.get(key).unwrap_or_else(|| panic!("{key} is gone"));
            if !matches!(key.as_str(), "max_history" | "tray_icon_mark" | "tours") {
                assert_eq!(now, was, "{key}");
            }
        }
        assert_eq!(
            new["tray_icon_style"], "Clipboard",
            "what 0.14.0 falls back to"
        );
        assert!(
            new.get("keymap").is_none(),
            "left out until a key is changed"
        );
    }

    /// #366: a file with a keymap on disk is read by the store, not set aside, and what it holds
    /// is what the keys answer to.
    #[test]
    fn a_settings_file_with_a_keymap_is_not_set_aside() {
        let dir = test_dir("keymap-file");
        let os = crate::keymap::os().storage_name();
        let text = format!(
            r#"{{"max_history": 77, "keymap": {{"{os}": {{"window.pause": ["Ctrl+Alt+J"], "later.action": ["F9"]}}}}}}"#
        );
        std::fs::write(dir.join("settings.json"), text).unwrap();
        let s = Store::load_from(Some(dir.clone()));
        assert_eq!(s.settings.max_history, 77);
        assert!(!s.settings.keymap.is_empty());
        let aside: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains("unreadable"))
            .collect();
        assert!(aside.is_empty(), "nothing was set aside");
        // An entry of a later version stays in the file when this build saves.
        let km = crate::keymap::build(&s.settings);
        let written = km.to_file(&s.settings.keymap);
        assert!(
            serde_json::to_string(&written)
                .unwrap()
                .contains("later.action")
        );
    }

    /// #364: the notice defaults to the system's, an older file reads as the default, a choice
    /// this build doesn't know (a later version's) reads as the default too and doesn't set the
    /// file aside, and the default is left out of the file so an older build sees nothing new.
    #[test]
    fn the_temporary_notice_setting_reads_leniently_and_defaults_to_the_system() {
        use clipcraft_model::TemporaryNotice as N;
        assert_eq!(Settings::default().temporary_notice, N::System);
        let old = Settings::from_file(br#"{"max_history": 77}"#).unwrap();
        assert_eq!(old.temporary_notice, N::System, "a file from before it");
        for (stored, want) in [("Off", N::Off), ("InApp", N::InApp), ("System", N::System)] {
            let file = format!(r#"{{"temporary_notice":"{stored}","max_history":9}}"#);
            let st = Settings::from_file(file.as_bytes()).unwrap();
            assert_eq!((st.temporary_notice, st.max_history), (want, 9));
        }
        for odd in [r#""Banner""#, "7", "null", r#"{"a":1}"#] {
            let file = format!(r#"{{"temporary_notice":{odd},"max_history":9}}"#);
            let st = Settings::from_file(file.as_bytes()).expect("not set aside");
            assert_eq!((st.temporary_notice, st.max_history), (N::System, 9));
        }
        let text = |n: N| {
            let st = Settings {
                temporary_notice: n,
                ..Settings::default()
            };
            String::from_utf8(serde_json::to_vec(&st).unwrap()).unwrap()
        };
        assert!(
            !text(N::System).contains("temporary_notice"),
            "left out at its default"
        );
        assert!(text(N::Off).contains(r#""temporary_notice":"Off""#));
    }

    #[test]
    fn secrets_round_trip_in_memory() {
        let mut s = Store::empty(None);
        let id = s.add_secret("  Wi-Fi  ", "hunter2!").unwrap();
        assert_eq!(s.secrets[0].name, "Wi-Fi");
        assert_eq!(s.use_secret(id).unwrap(), "hunter2!");
        assert_eq!(s.secrets[0].uses, 1);
        s.delete_secret(id).unwrap();
        assert!(s.secrets.is_empty());
        assert!(s.vault.get(id).is_err());
    }

    #[test]
    fn change_secret_value_keeps_name_pin_and_history_entry() {
        let mut s = Store::empty(None);
        let id = s.add_secret("Wi-Fi at home", "old-pass-1").unwrap();
        s.use_secret(id).unwrap();
        s.set_secret_pinned(id, true);
        let (created, uses) = (s.secrets[0].created, s.secrets[0].uses);
        let entry = s
            .clips
            .iter()
            .find(|c| c.secret_id() == Some(id))
            .map(|c| c.id);
        let old_fp = s.secrets[0].fp_mac.clone();

        s.change_secret_value(id, "new-pass-2").unwrap();
        assert_eq!(s.vault.get(id).unwrap(), "new-pass-2");
        assert_eq!(s.secrets.len(), 1);
        assert_eq!(s.secrets[0].id, id);
        assert_eq!(s.secrets[0].name, "Wi-Fi at home");
        assert_eq!((s.secrets[0].created, s.secrets[0].uses), (created, uses));
        assert_ne!(
            s.secrets[0].fp_mac, old_fp,
            "the fingerprint follows the new value"
        );
        assert!(s.secret_pinned(id), "the pin in the history stays");
        assert_eq!(
            s.clips
                .iter()
                .find(|c| c.secret_id() == Some(id))
                .map(|c| c.id),
            entry,
            "same history entry"
        );
        // Copies of the new value are recognized as this secret; the old value no longer is.
        assert_eq!(s.secret_for_text("new-pass-2"), Some(id));
        assert_eq!(s.secret_for_text("old-pass-1"), None);
    }

    #[test]
    fn change_secret_value_absorbs_plain_copies_of_the_new_value() {
        let mut s = Store::empty(None);
        let id = s.add_secret("Token", "first").unwrap();
        s.add_text("ghp_second_value_123".into());
        s.change_secret_value(id, "ghp_second_value_123").unwrap();
        assert!(
            s.clips
                .iter()
                .all(|c| c.text() != Some("ghp_second_value_123"))
        );
        assert_eq!(
            s.clips.iter().filter(|c| c.secret_id() == Some(id)).count(),
            1
        );
    }

    #[test]
    fn change_secret_value_refuses_unknown_or_empty() {
        let mut s = Store::empty(None);
        let id = s.add_secret("PIN", "1234").unwrap();
        assert!(s.change_secret_value(id + 100, "x").is_err());
        assert!(
            s.vault.get(id + 100).is_err(),
            "nothing written for an unknown id"
        );
        assert!(s.change_secret_value(id, "").is_err());
        assert_eq!(s.vault.get(id).unwrap(), "1234");
    }

    #[test]
    fn secrets_show_in_history_by_reference() {
        let mut s = Store::empty(None);
        s.add_text("Tr0ub4dor&3x!".into());
        let clip = s.clips[0].id;
        let id = s.add_secret("Email", "Tr0ub4dor&3x!").unwrap();
        s.convert_to_secret_ref(clip, id);
        assert_eq!(s.clips[0].secret_id(), Some(id));
        assert!(s.clips[0].text().is_none());
        s.add_text("note".into());
        s.use_secret(id).unwrap();
        assert_eq!(
            s.clips[0].secret_id(),
            Some(id),
            "used secret moves to the top"
        );
        assert_eq!(
            s.clips.iter().filter(|c| c.secret_id().is_some()).count(),
            1
        );
        s.delete_secret(id).unwrap();
        assert!(s.clips.iter().all(|c| c.secret_id().is_none()));
    }

    #[test]
    fn copies_of_a_secret_show_as_its_name() {
        let mut s = Store::empty(None);
        s.add_text("26091137965285410555964300000003316560000037000".into());
        s.add_text("note".into());
        let id = s
            .add_secret("boleto", "26091137965285410555964300000003316560000037000")
            .unwrap();
        // The plain copy was replaced in place by the name-only entry.
        assert!(
            s.clips
                .iter()
                .all(|c| c.text() != Some("26091137965285410555964300000003316560000037000"))
        );
        assert_eq!(
            s.clips.iter().filter(|c| c.secret_id() == Some(id)).count(),
            1
        );
        // Copying it again later moves the padlock entry to the top instead of adding plain text.
        s.add_text(" 26091137965285410555964300000003316560000037000\n".into());
        assert_eq!(s.clips[0].secret_id(), Some(id));
        assert!(
            s.clips
                .iter()
                .all(|c| c.text().is_none_or(|t| !t.contains("2609113796")))
        );
    }

    #[test]
    fn older_secrets_get_fingerprints_and_tidy_history() {
        let mut s = Store::empty(None);
        let id = s.add_secret("boleto", "12345 67890").unwrap();
        // Simulate a secret saved by an older version (no fingerprint) and a plain copy.
        s.secrets[0].clear_fingerprint();
        s.clips.clear();
        s.add_text("12345 67890".into());
        // Starting up doesn't read the vault, so the plain copy stays until the secret is used…
        s.init_fingerprints();
        assert!(s.clips[0].text().is_some());
        // …and the first use fills the fingerprint and tidies the history.
        s.read_secret(id).unwrap();
        assert_eq!(s.clips.len(), 1);
        assert_eq!(s.clips[0].secret_id(), Some(id));
    }

    #[test]
    fn pin_secret_and_name_picture() {
        let mut s = Store::empty(None);
        let id = s.add_secret("boleto", "123").unwrap();
        for i in 0..5 {
            s.add_text(format!("note {i}"));
        }
        s.settings.max_history = 2;
        s.set_secret_pinned(id, true);
        s.add_text("more".into());
        s.trim();
        assert!(s.secret_pinned(id), "pinned secret survives trimming");
        s.add_image(2, 1, vec![0; 8], 99);
        let pic = s.clips[0].id;
        assert_eq!(s.clips[0].display_name().unwrap(), "Picture 2 × 1");
        s.rename_clip(pic, "  Logo  ");
        assert_eq!(s.clips[0].display_name().unwrap(), "Logo");
        s.rename_clip(pic, "");
        assert_eq!(s.clips[0].display_name().unwrap(), "Picture 2 × 1");
    }

    #[test]
    fn duplicates_sorting_and_confidential() {
        let mut s = Store::empty(None);
        s.add_text("a".into());
        s.add_text("b".into());
        s.settings.save_duplicates = false;
        assert!(!s.add_text("a".into()));
        assert_eq!(s.clips[0].text(), Some("b"));
        s.settings.save_duplicates = true;
        s.settings.replace_duplicate = true;
        s.add_text("a".into());
        assert_eq!(s.clips[0].text(), Some("a"));
        s.clips[1].uses = 5;
        s.settings.sort_by = SortBy::MostUsed;
        assert_eq!(s.ordered()[0].text(), Some("b"));
        // Text marked confidential by its app becomes temporary.
        assert!(s.add_text_marked("plain words".into(), true));
        assert!(s.clips[0].expires_at.is_some());
        s.settings.confidential = ConfidentialAction::Ignore;
        assert!(!s.add_text_marked("other words".into(), true));
    }

    /// #233: a script's `copy --temporary` is kept hidden and temporary whatever "Confidential
    /// copies" says, and left out when saving is paused or the text is excluded.
    #[test]
    fn a_temporary_text_is_hidden_and_expires_whatever_confidential_copies_says() {
        for action in [
            ConfidentialAction::Temporary,
            ConfidentialAction::Ignore,
            ConfidentialAction::Record,
        ] {
            let mut s = Store::empty(None);
            s.settings.confidential = action;
            s.settings.sensitive_ttl_secs = 60;
            assert!(
                s.add_temporary_text("hunter2 for the build".into()),
                "{action:?}"
            );
            let c = &s.clips[0];
            assert!(c.sensitive.is_some(), "{action:?}: hidden");
            assert!(
                c.expires_at.is_some_and(|t| t > now_secs()),
                "{action:?}: temporary"
            );
            assert!(!c.pinned);
        }
        let mut s = Store::empty(None);
        s.paused = true;
        assert!(!s.add_temporary_text("not while paused".into()));
        s.paused = false;
        s.settings.save_text = false;
        assert!(!s.add_temporary_text("text is off".into()));
        s.settings.save_text = true;
        s.settings.add_dont_save_pattern("^private ");
        assert!(!s.add_temporary_text("private thing".into()));
        assert!(!s.add_temporary_text("   ".into()));
        assert!(s.clips.is_empty());
    }

    #[test]
    fn a_temporary_text_that_is_already_there_is_refreshed_or_left_alone() {
        let mut s = Store::empty(None);
        s.add_text("plain words".into());
        // An ordinary item stays ordinary: it is not hidden behind the person's back.
        assert!(!s.add_temporary_text("plain words".into()));
        assert!(s.clips[0].sensitive.is_none() && s.clips.len() == 1);
        assert!(s.add_temporary_text("a token".into()));
        s.add_text("newer words".into());
        s.clips
            .iter_mut()
            .find(|c| c.text() == Some("a token"))
            .unwrap()
            .expires_at = Some(1);
        assert!(s.add_temporary_text("a token".into()));
        assert_eq!(s.clips.len(), 3);
        assert_eq!(s.clips[0].text(), Some("a token"));
        assert!(s.clips[0].expires_at.is_some_and(|t| t > now_secs()));
    }

    #[test]
    fn periodic_clear_keeps_pinned() {
        let mut s = Store::empty(None);
        s.settings.clear_every = ClearEvery::Hour;
        s.add_text("keep".into());
        s.clips[0].pinned = true;
        s.add_text("drop".into());
        assert!(!s.auto_clear_due(1000));
        assert!(s.auto_clear_due(1000 + 3600));
        assert_eq!(s.clips.len(), 1);
        assert!(s.clips[0].pinned);
    }

    #[test]
    fn excluded_apps_match_by_id_or_name() {
        let mut s = Store::empty(None);
        s.settings.excluded_apps.push(AppRef {
            name: "Tor Browser".into(),
            ..Default::default()
        });
        assert!(s.is_excluded(&AppRef {
            name: "tor browser".into(),
            id: "org.x".into(),
            ..Default::default()
        }));
        assert!(!s.is_excluded(&AppRef {
            name: "Safari".into(),
            id: "com.apple.Safari".into(),
            ..Default::default()
        }));
    }

    #[test]
    fn ignore_rules_and_copy_counts() {
        let mut s = Store::empty(None);
        s.settings.add_dont_save_pattern(r"^\d{6}$");
        assert!(!s.add_text("123456".into()), "six-digit code is ignored");
        assert!(s.add_text("1234567".into()));
        s.add_text("hello".into());
        s.add_text("hello".into());
        let c = s.clips.iter().find(|c| c.text() == Some("hello")).unwrap();
        assert_eq!(c.copies, 2);
        // Allow-list mode: only listed apps count as "not excluded".
        let notes = AppRef {
            name: "Notes".into(),
            ..Default::default()
        };
        let other = AppRef {
            name: "Other".into(),
            ..Default::default()
        };
        s.settings.excluded_apps.push(notes.clone());
        assert!(s.is_excluded(&notes) && !s.is_excluded(&other));
        s.settings.exclude_all_except = true;
        assert!(!s.is_excluded(&notes) && s.is_excluded(&other));
    }

    #[test]
    fn excluded_apps_caught_even_when_not_in_front() {
        let mut s = Store::empty(None);
        let onepw = AppRef {
            name: "1Password".into(),
            id: "com.1password.1password".into(),
            ..Default::default()
        };
        s.settings.excluded_apps.push(onepw.clone());
        let safari = AppRef {
            name: "Safari".into(),
            id: "com.apple.Safari".into(),
            ..Default::default()
        };
        let types = |v: &[&str]| {
            v.iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>()
        };
        // In front: ignored.
        assert!(s.excluded_copy(Some(&onepw), None, &[]).is_some());
        // Copied from its quick-access panel while Safari stayed in front: caught by its clipboard type.
        assert!(
            s.excluded_copy(
                Some(&safari),
                None,
                &types(&["public.utf8-plain-text", "com.agilebits.onepassword"])
            )
            .is_some()
        );
        // Switched to Safari right after copying: caught by the app in front just before.
        assert!(s.excluded_copy(Some(&safari), Some(&onepw), &[]).is_some());
        // A helper process of the app.
        let helper = AppRef {
            name: "1Password Helper".into(),
            id: "com.1password.1password.helper".into(),
            ..Default::default()
        };
        assert!(s.excluded_copy(Some(&helper), None, &[]).is_some());
        // Ordinary copy in Safari: saved.
        assert!(
            s.excluded_copy(
                Some(&safari),
                Some(&safari),
                &types(&["public.utf8-plain-text", "public.html"])
            )
            .is_none()
        );
        // Allow-list mode flips it.
        s.settings.exclude_all_except = true;
        assert!(s.excluded_copy(Some(&safari), Some(&safari), &[]).is_some());
        assert!(s.excluded_copy(Some(&onepw), None, &[]).is_none());
    }

    #[test]
    fn history_items_become_snippets() {
        let mut s = Store::empty(None);
        s.add_text("Hello there\nsecond line".into());
        let text_clip = s.clips[0].id;
        s.add_image(2, 1, vec![9; 8], 77);
        let img_clip = s.clips[0].id;
        s.add_text("4111 1111 1111 1111".into());
        let card = s.clips[0].id;
        // No folder yet: one is made.
        let a = s.add_snippet_from_clip(text_clip, None).unwrap();
        assert_eq!(s.folders.len(), 1);
        let folder = s.folders[0].id;
        let b = s.add_snippet_from_clip(img_clip, Some(folder)).unwrap();
        assert!(
            s.add_snippet_from_clip(card, Some(folder)).is_none(),
            "temporary items can't be snippets"
        );
        let (_, sa) = s.snippet(a).unwrap();
        assert_eq!(sa.title, "Hello there");
        assert_eq!(sa.content, "Hello there\nsecond line");
        let (_, sb) = s.snippet(b).unwrap();
        assert_eq!(sb.image, Some((2, 1)));
        // The picture belongs to the snippet now, even if the history item goes away.
        s.remove(img_clip);
        assert!(s.image(b).is_some());
        s.remove_snippet(b);
        assert!(s.snippet(b).is_none());
        assert_eq!(s.folders[0].snippets.len(), 1);
    }

    /// The `Settings` of ClipCraft 0.4.4 (a65950a, the release before Slate), field by field and
    /// with its serde attributes: the shape an older build reads a new settings.json into.
    #[derive(serde::Deserialize)]
    #[allow(dead_code, reason = "only deserialized: the fields are never read")]
    struct Settings044 {
        pub max_history: usize,
        pub group_size: usize,
        pub title_length: usize,
        pub reorder_after_use: bool,
        pub hide_after_use: bool,
        pub auto_paste: bool,
        pub save_text: bool,
        pub save_images: bool,
        pub max_age_days: u32,
        pub max_age_days_last: u32,
        pub detect_sensitive: bool,
        pub sensitive_action: SensitiveAction,
        pub sensitive_ttl_secs: u32,
        pub clear_clipboard_on_expire: bool,
        pub mask_sensitive: bool,
        pub theme: ThemeChoice,
        pub hotkey_history: String,
        pub hotkey_snippets: String,
        pub show_numbers: bool,
        #[serde(default)] // missing in old files -> 0, so they get upgraded
        pub settings_rev: u32,
        pub show_tray: bool,
        pub close_to_tray: bool,
        pub start_in_tray: bool,
        pub hide_dock_in_tray: bool,
        pub close_hint_shown: bool,
        pub tray_inline: usize,
        pub tray_show_snippets: bool,
        pub launch_at_login: bool,
        pub sort_by: SortBy,
        pub clear_on_quit: bool,
        pub clear_every: ClearEvery,
        pub last_auto_clear: u64,
        pub tray_icon_style: TrayIconStyle,
        pub save_duplicates: bool,
        pub replace_duplicate: bool,
        pub tray_show_icons: bool,
        pub numbers_from_zero: bool,
        pub tray_number_shortcuts: bool,
        pub snippets_above_history: bool,
        pub tray_clear_item: bool,
        pub confirm_clear: bool,
        pub tray_show_images: bool,
        pub tray_image_w: u32,
        pub tray_image_h: u32,
        pub tray_color_preview: bool,
        pub confidential: ConfidentialAction,
        pub ignore_remote: bool,
        pub excluded_apps: Vec<AppRef>,
        pub hotkey_secrets: String,
        pub hotkey_clear: String,
        pub hotkey_settings: String,
        pub alt_deletes: bool,
        pub shift_paste_deletes: bool,
        pub reduce_motion: bool,
        pub open_mode: OpenMode,
        pub popup_position: PopupPosition,
        pub popup_last_pos: Option<(f32, f32)>,
        pub search_mode: SearchMode,
        pub highlight: Highlight,
        pub popup_preview: bool,
        pub popup_show_search: bool,
        pub popup_show_footer: bool,
        pub popup_app_icons: bool,
        pub popup_color_swatch: bool,
        pub popup_image_height: u32,
        pub exclude_all_except: bool,
        pub ignore_patterns: Vec<String>,
        pub clear_system_clipboard: bool,
        pub accent: crate::theme::Accent,
        pub glow: f32,
        pub glass: f32,
        pub backdrop: crate::theme::Backdrop,
        pub density: crate::theme::Density,
        pub ui_scale: f32,
        pub emoji_icons: bool,
        pub tab_icons: bool,
        pub mono_previews: bool,
        pub language: crate::i18n::Language,
        pub shortcut_badges: bool,
        pub shortcut_card: bool,
        pub code_auto_detect: bool,
        pub code_default_lang: Option<crate::code::Lang>,
        pub code_indent: usize,
        pub code_format_on_convert: bool,
        pub popup_desc_secs: u32,
        pub check_updates: bool,
        pub update_last_check: u64,
        pub update_known: Option<crate::update::Release>,
    }

    /// Slate §3.5 test 5: a settings.json written by this version (with `color_theme`, here for
    /// each theme card) reads without error in 0.4.4, which ignores the unknown field, and its
    /// `theme` is the card's base, so the older build shows the matching Light or Dark look.
    #[test]
    fn older_builds_can_read_a_new_file() {
        use crate::settings_ui::ThemeCard;
        for card in ThemeCard::ALL {
            let mut st = Settings::default();
            card.apply(&mut st);
            let file = serde_json::to_vec_pretty(&st).unwrap();
            assert!(String::from_utf8_lossy(&file).contains("\"color_theme\""));
            let old: Settings044 = serde_json::from_slice(&file)
                .unwrap_or_else(|e| panic!("{card:?}: 0.4.4 can't read it: {e}"));
            match card.fields().1.base_dark() {
                Some(true) => assert_eq!(old.theme, ThemeChoice::Dark, "{card:?}"),
                Some(false) => assert_eq!(old.theme, ThemeChoice::Light, "{card:?}"),
                None => assert_eq!(old.theme, st.theme, "{card:?}"),
            }
            assert_eq!((old.accent, old.max_history), (st.accent, st.max_history));
        }
    }

    /// The two system defaults the app passes: the monochrome ClipCraft mark on macOS, the
    /// colour icon on Windows and Linux. The model takes either, so both are tested here
    /// whichever system runs the tests.
    const DEFAULTS: [TrayIconMark; 2] = [TrayIconMark::AppMark, TrayIconMark::AppIcon];

    /// New icon marks are stored in an optional extension field. A previous release ignores that
    /// key and still sees one of the three historical values in `tray_icon_style`, whichever
    /// system default wrote the file.
    #[test]
    fn older_builds_can_read_every_new_tray_mark() {
        for default in DEFAULTS {
            for mark in TrayIconMark::ALL {
                let mut settings = Settings::default();
                settings.set_tray_icon_mark(mark, default);
                let file = serde_json::to_vec_pretty(&settings).unwrap();
                let old: Settings044 = serde_json::from_slice(&file).unwrap_or_else(|error| {
                    panic!("{mark:?}: previous release can't read it: {error}")
                });
                assert_eq!(
                    old.tray_icon_style,
                    mark.legacy_style(),
                    "previous release sees a known style for {mark:?}"
                );
                assert_eq!(old.max_history, settings.max_history);
                let loaded = Settings::from_file(&file).unwrap_or_else(|| {
                    panic!("{mark:?}: this build could not reopen its settings")
                });
                // The same system reads back what it wrote.
                assert_eq!(
                    loaded.effective_tray_icon_mark(default),
                    mark,
                    "{default:?}"
                );
            }
        }
    }

    /// The default follows the system: a fresh `Settings`, and a file from before the colour
    /// icon that only says `"tray_icon_style": "Clipboard"` (or nothing), show the mark the
    /// app passes. Nothing is stored for it.
    #[test]
    fn the_default_tray_mark_follows_the_system() {
        for default in DEFAULTS {
            assert_eq!(
                Settings::default().effective_tray_icon_mark(default),
                default
            );
            for file in [
                r#"{"max_history":321,"tray_icon_style":"Clipboard"}"#,
                r#"{"max_history":321}"#,
            ] {
                let settings = Settings::from_file(file.as_bytes()).unwrap();
                assert_eq!(settings.effective_tray_icon_mark(default), default);
            }
            // A file that chose another style keeps it on every system.
            let file = r#"{"max_history":321,"tray_icon_style":"Stack"}"#;
            let settings = Settings::from_file(file.as_bytes()).unwrap();
            assert_eq!(
                settings.effective_tray_icon_mark(default),
                TrayIconMark::Stack
            );
        }
        assert_eq!(Settings::default().tray_icon_mark, None, "nothing stored");
        // Both ClipCraft icons come first in the picker: colour, then monochrome.
        assert_eq!(
            &TrayIconMark::ALL[..2],
            &[TrayIconMark::AppIcon, TrayIconMark::AppMark]
        );
        assert_eq!(
            TrayIconMark::AppMark.legacy_style(),
            TrayIconStyle::Clipboard
        );
        // The app passes the right one for this system.
        assert_eq!(
            crate::tray::default_mark(),
            if cfg!(target_os = "macos") {
                TrayIconMark::AppMark
            } else {
                TrayIconMark::AppIcon
            }
        );
    }

    /// A choice that differs from the system default is stored explicitly, so it survives a
    /// save and a load on that system; the default itself and the two styles older releases
    /// know (Stack, Bookmark) need no extension. Storing the colour icon on macOS and the
    /// monochrome mark elsewhere round-trips, and an older release reads `Clipboard`.
    #[test]
    fn a_choice_other_than_the_system_default_is_stored_and_kept() {
        for (default, other) in [
            (TrayIconMark::AppMark, TrayIconMark::AppIcon),
            (TrayIconMark::AppIcon, TrayIconMark::AppMark),
        ] {
            for mark in [other, TrayIconMark::AppMarkTile] {
                let mut settings = Settings::default();
                settings.set_tray_icon_mark(mark, default);
                assert_eq!(
                    settings.tray_icon_mark,
                    Some(mark),
                    "{mark:?} on {default:?}"
                );
                let file = serde_json::to_vec_pretty(&settings).unwrap();
                let loaded = Settings::from_file(&file).unwrap();
                assert_eq!(loaded.effective_tray_icon_mark(default), mark);
                let old: Settings044 = serde_json::from_slice(&file).unwrap();
                assert_eq!(old.tray_icon_style, TrayIconStyle::Clipboard);

                // A previous release that saves the file again drops the key it does not
                // know; the file then reads as the system default, never as unreadable.
                let mut value: serde_json::Value = serde_json::from_slice(&file).unwrap();
                assert!(
                    value
                        .as_object_mut()
                        .unwrap()
                        .remove("tray_icon_mark")
                        .is_some()
                );
                let again = Settings::from_file(&serde_json::to_vec(&value).unwrap()).unwrap();
                assert_eq!(again.effective_tray_icon_mark(default), default);

                // Choosing the default again drops the extension.
                let mut back = loaded;
                back.set_tray_icon_mark(default, default);
                assert_eq!(back.tray_icon_mark, None);
                let file = serde_json::to_vec(&back).unwrap();
                assert_eq!(
                    Settings::from_file(&file)
                        .unwrap()
                        .effective_tray_icon_mark(default),
                    default
                );
            }
            for mark in [TrayIconMark::Stack, TrayIconMark::Bookmark] {
                let mut settings = Settings::default();
                settings.set_tray_icon_mark(mark, default);
                assert_eq!(settings.tray_icon_mark, None, "{mark:?} needs no extension");
            }
        }
    }

    /// A file written on one system opens on the other: the choice that was the default where
    /// it was saved (nothing stored) becomes the other system's default, and an explicit
    /// choice is kept. Nothing makes the file unreadable either way.
    #[test]
    fn a_settings_file_moves_between_systems() {
        let (mac, other) = (TrayIconMark::AppMark, TrayIconMark::AppIcon);
        // Saved on macOS with its default, opened elsewhere: the default there.
        let mut on_mac = Settings::default();
        on_mac.set_tray_icon_mark(mac, mac);
        let file = serde_json::to_vec(&on_mac).unwrap();
        let opened = Settings::from_file(&file).unwrap();
        assert_eq!(opened.effective_tray_icon_mark(other), other);
        // Saved on macOS with the colour icon chosen: kept elsewhere (the default there).
        on_mac.set_tray_icon_mark(TrayIconMark::AppIcon, mac);
        let file = serde_json::to_vec(&on_mac).unwrap();
        assert_eq!(
            Settings::from_file(&file)
                .unwrap()
                .effective_tray_icon_mark(other),
            TrayIconMark::AppIcon
        );
        // Saved elsewhere with the monochrome mark chosen: kept on macOS.
        let mut elsewhere = Settings::default();
        elsewhere.set_tray_icon_mark(TrayIconMark::AppMark, other);
        let file = serde_json::to_vec(&elsewhere).unwrap();
        assert_eq!(
            Settings::from_file(&file)
                .unwrap()
                .effective_tray_icon_mark(mac),
            TrayIconMark::AppMark
        );
        let old: Settings044 = serde_json::from_slice(&file).unwrap();
        assert_eq!(old.tray_icon_style, TrayIconStyle::Clipboard);
    }

    /// A file written by a previous release keeps the user's choice: its three styles open as
    /// themselves, and `Clipboard` (the old default) as the system's default now.
    #[test]
    fn a_previous_releases_tray_choice_is_kept() {
        for default in DEFAULTS {
            for (style, want) in [
                ("Stack", TrayIconMark::Stack),
                ("Bookmark", TrayIconMark::Bookmark),
                ("Clipboard", default),
            ] {
                let file = format!(r#"{{"max_history":321,"tray_icon_style":"{style}"}}"#);
                let settings = Settings::from_file(file.as_bytes()).unwrap();
                assert_eq!(settings.effective_tray_icon_mark(default), want, "{style}");
                // Saved again by this build, a previous release still reads the same style.
                let saved = serde_json::to_vec(&settings).unwrap();
                let old: Settings044 = serde_json::from_slice(&saved).unwrap();
                assert_eq!(old.tray_icon_style, want.legacy_style(), "{style}");
            }
        }
    }

    #[test]
    fn unknown_tray_marks_fall_back_without_dropping_other_settings() {
        for default in DEFAULTS {
            for bad in [r#""Ocean""#, "3", "null", r#"{"name":"Ocean"}"#] {
                let file = format!(r#"{{"max_history":321,"tray_icon_style":{bad}}}"#);
                let settings = Settings::from_file(file.as_bytes()).unwrap_or_else(|| {
                    panic!("unknown legacy mark {bad} dropped the settings file")
                });
                assert_eq!(settings.tray_icon_style, TrayIconStyle::Clipboard);
                assert_eq!(settings.effective_tray_icon_mark(default), default);
                assert_eq!(settings.max_history, 321);
            }

            // A later version's mark that this build does not know: the legacy style it wrote
            // beside it (its nearest known style) is kept and shown, and the rest of the file too.
            for (style, mark) in [
                ("Clipboard", default),
                ("Stack", TrayIconMark::Stack),
                ("Bookmark", TrayIconMark::Bookmark),
            ] {
                for unknown in [r#""Ocean""#, "7", r#"{"name":"Ocean"}"#, "null"] {
                    let file = format!(
                        r#"{{"max_history":321,"tray_icon_style":"{style}","tray_icon_mark":{unknown}}}"#
                    );
                    let settings = Settings::from_file(file.as_bytes()).unwrap_or_else(|| {
                        panic!("unknown mark {unknown} dropped the settings file")
                    });
                    assert_eq!(settings.tray_icon_mark, None, "{style} + {unknown}");
                    assert_eq!(settings.tray_icon_style, mark.legacy_style());
                    assert_eq!(
                        settings.effective_tray_icon_mark(default),
                        mark,
                        "{style} + {unknown}"
                    );
                    assert_eq!(settings.max_history, 321);
                    // Saved again, it stays readable by a previous release.
                    let saved = serde_json::to_vec(&settings).unwrap();
                    let old: Settings044 = serde_json::from_slice(&saved).unwrap();
                    assert_eq!(old.tray_icon_style, mark.legacy_style());
                }
            }
        }
    }

    /// Slate §3.5 test 4: an unknown colour theme (a later version's "Ocean") or a value of the
    /// wrong type reads as Default and keeps the rest of the file, where it used to reset all.
    #[test]
    fn unknown_color_theme_keeps_the_other_settings() {
        use crate::theme::{Accent, ColorTheme};
        for bad in [
            r#""Ocean""#,
            "5",
            "null",
            r#"{"name":"Ocean"}"#,
            r#"["Sepia"]"#,
        ] {
            let file = format!(
                r#"{{"max_history":300,"theme":"Light","accent":"Rose","glow":1.5,"color_theme":{bad}}}"#
            );
            let st = Settings::from_file(file.as_bytes())
                .unwrap_or_else(|| panic!("{bad}: the whole file was dropped"));
            assert_eq!(st.color_theme, ColorTheme::Default, "{bad}");
            assert_eq!(
                (st.max_history, st.theme, st.accent, st.glow),
                (300, ThemeChoice::Light, Accent::Rose, 1.5),
                "{bad}"
            );
        }
        // Each known name reads as itself and is written back under the same name.
        for (name, want) in [
            ("Default", ColorTheme::Default),
            ("Midnight", ColorTheme::Midnight),
            ("Sepia", ColorTheme::Sepia),
            ("Forest", ColorTheme::Forest),
            ("HighContrast", ColorTheme::HighContrast),
        ] {
            let st =
                Settings::from_file(format!(r#"{{"color_theme":"{name}"}}"#).as_bytes()).unwrap();
            assert_eq!(st.color_theme, want);
            assert_eq!(serde_json::to_value(&st).unwrap()["color_theme"], name);
        }
        // A file that isn't settings at all still falls back to the defaults, as before.
        assert!(Settings::from_file(b"not json").is_none());
    }

    /// Slate §3.5 test 6: a new install gets the calm Slate look; a 0.4 file (which always holds
    /// these fields) keeps its own: Cyan, Normal glow, half glass, the moving grid, mono previews.
    #[test]
    fn new_install_defaults() {
        use crate::theme::{Accent, Backdrop, ColorTheme};
        let d = Settings::default();
        assert_eq!(
            (
                d.accent,
                d.glow,
                d.glass,
                d.backdrop,
                d.mono_previews,
                d.color_theme
            ),
            (
                Accent::Coral,
                0.0,
                0.0,
                Backdrop::Plain,
                false,
                ColorTheme::Default
            )
        );
        // The owner's earlier decisions stay.
        assert!(d.check_updates && d.confirm_clear && d.auto_paste);
        assert_eq!(d.theme, ThemeChoice::System);
        let old = Settings::from_file(br#"{"accent":"Cyan","glow":1.0,"glass":0.5,"backdrop":"Animated","mono_previews":true,"settings_rev":2}"#).unwrap();
        assert_eq!(
            (
                old.accent,
                old.glow,
                old.glass,
                old.backdrop,
                old.mono_previews
            ),
            (Accent::Cyan, 1.0, 0.5, Backdrop::Animated, true)
        );
        assert_eq!(old.color_theme, ColorTheme::Default);
        // The first-install path builds on the same defaults.
        let first = first_install_settings();
        assert_eq!(
            (first.accent, first.glow, first.backdrop),
            (Accent::Coral, 0.0, Backdrop::Plain)
        );
    }

    /// Every byte of history.db and its log, to look for text that should be gone.
    fn history_bytes(dir: &std::path::Path) -> Vec<u8> {
        let mut all = Vec::new();
        for f in ["history.db", "history.db-wal"] {
            if let Ok(b) = std::fs::read(dir.join(f)) {
                all.extend(b);
            }
        }
        all
    }

    fn hits(hay: &[u8], needle: &str) -> usize {
        hay.windows(needle.len())
            .filter(|w| *w == needle.as_bytes())
            .count()
    }

    /// Security review (M2): text deleted by "Clear history", or saved to Secrets, can't be read
    /// back from history.db or its log, neither while ClipCraft runs nor after it closed.
    #[test]
    fn cleared_and_secret_text_is_gone_from_the_history_files() {
        const MARK: &str = "scrub-marker-qzx";
        const SECRET: &str = "plain-secret-zq7-hunter";
        let dir = test_dir("scrub-history");
        {
            let mut s = Store::load_from(Some(dir.clone()));
            s.vault = crate::secrets::Vault::memory(HashMap::new());
            s.settings.max_history = 1000;
            s.settings.detect_sensitive = false;
            for i in 0..40 {
                s.add_text(format!("{MARK} {i:02} some note text"));
            }
            s.add_text(SECRET.into());
            s.save().unwrap();
        }
        // Closed and opened again: the rows are in the database file itself now.
        assert!(hits(&history_bytes(&dir), MARK) >= 40);
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        let id = s
            .clips
            .iter()
            .find(|c| c.text() == Some(SECRET))
            .unwrap()
            .id;

        // Save to Secrets: the plain text goes from the files with the next save.
        s.convert_to_secret_ref(id, 9_999);
        assert_eq!(s.pending_scrub(), crate::db::Scrub::Checkpoint);
        s.save().unwrap();
        assert_eq!(
            s.pending_scrub(),
            crate::db::Scrub::None,
            "done by the save"
        );
        assert_eq!(hits(&history_bytes(&dir), SECRET), 0, "the secret's text");

        // Clear history: nothing of what was cleared is left in either file.
        s.clear(false);
        assert_eq!(s.pending_scrub(), crate::db::Scrub::Vacuum);
        s.save().unwrap();
        let open = history_bytes(&dir);
        assert_eq!(hits(&open, MARK), 0, "cleared text, while open");
        assert_eq!(hits(&open, SECRET), 0);
        drop(s);
        let closed = history_bytes(&dir);
        assert_eq!(hits(&closed, MARK), 0, "cleared text, after closing");
        assert_eq!(hits(&closed, SECRET), 0);
        // And what is there still loads.
        let s = Store::load_from(Some(dir.clone()));
        assert!(
            s.clips
                .iter()
                .all(|c| c.text().is_none_or(|t| !t.contains(MARK)))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A newer scrub request outlives the result of a save taken before it.
    #[test]
    fn a_scrub_request_stays_until_a_save_did_it() {
        let dir = test_dir("scrub-pending");
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        s.add_text("one".into());
        s.request_scrub(crate::db::Scrub::Checkpoint);
        let job = s.begin_save().unwrap();
        // Asked again (stronger) while that save is written: its result doesn't drop it.
        s.clear(false);
        let out = job.run();
        assert!(out.scrubbed.is_some());
        s.finish_save(out).unwrap();
        assert_eq!(s.pending_scrub(), crate::db::Scrub::Vacuum);
        s.save().unwrap();
        assert_eq!(s.pending_scrub(), crate::db::Scrub::None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Security review (L2): the data folder lets only its owner in, and every file ClipCraft
    /// writes there (the history and its log, pictures, the JSON files) is owner-only.
    #[cfg(unix)]
    #[test]
    fn data_files_are_owner_only() {
        use crate::private::tests::mode;
        let dir = test_dir("owner-only");
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        s.add_text("note".into());
        s.add_image(2, 1, vec![9; 8], 77);
        s.save().unwrap();
        let img = s.clips.iter().find(|c| c.is_image()).unwrap().id;
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join("images")), 0o700);
        for f in [
            "history.db".to_string(),
            "history.db-wal".to_string(),
            "history.db-shm".to_string(),
            "settings.json".to_string(),
            "secrets.json".to_string(),
            format!("images/{img}.png"),
        ] {
            assert_eq!(mode(&dir.join(&f)), 0o600, "{f}");
        }
        // One file per folder (#273): the folder and each file in it are the owner's alone.
        assert_eq!(mode(&dir.join("snippets")), 0o700);
        let in_snippets: Vec<_> = std::fs::read_dir(dir.join("snippets"))
            .unwrap()
            .flatten()
            .collect();
        assert!(!in_snippets.is_empty());
        for e in in_snippets {
            assert_eq!(mode(&e.path()), 0o600, "{:?}", e.path());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Security review (L3): what quitting must wipe from the clipboard: secrets waiting to be
    /// wiped, items that just expired and, with "Also wipe them from the clipboard", temporary
    /// items.
    #[test]
    fn quitting_wipes_pending_clipboard_values() {
        let mut s = Store::empty(None);
        s.settings.clear_clipboard_on_expire = true;
        s.clipboard_wipes
            .push((hash_text("secret value"), now_secs() + 60));
        s.expired_hashes.push(hash_text("just expired"));
        s.add_text_marked("from a password manager".into(), true);
        s.add_text("ordinary".into());
        let wipes = s.quit_wipes();
        for t in ["secret value", "just expired", "from a password manager"] {
            assert!(wipes.contains(&hash_text(t)), "{t}");
        }
        assert!(!wipes.contains(&hash_text("ordinary")));
        assert!(s.clipboard_wipes.is_empty() && s.expired_hashes.is_empty());

        // Off: temporary items stay on the clipboard, as they would when they expire.
        s.settings.clear_clipboard_on_expire = false;
        assert!(s.quit_wipes().is_empty());
    }
}

/// Kept formatting (#220): what is kept, what never is, and what the caps and the budget do.
#[cfg(test)]
mod rich_tests {
    use super::*;

    fn rich(html: &str) -> Option<Rich> {
        Rich::new(Some(html.into()), None)
    }

    fn html_of(c: &Clip) -> Option<&str> {
        c.rich.as_ref().and_then(|r| r.html.as_deref())
    }

    /// An ordinary copy keeps its formatting beside its text; the text decides the hash, so the
    /// same words copied plain are the same item.
    #[test]
    fn an_ordinary_copy_keeps_its_formatting() {
        let mut s = Store::empty(None);
        assert!(s.add_text_rich("hello world".into(), false, rich("<b>hello</b> world")));
        let c = &s.clips[0];
        assert_eq!(c.text(), Some("hello world"));
        assert_eq!(c.hash, hash_text("hello world"));
        assert!(c.is_formatted());
        assert_eq!(html_of(c), Some("<b>hello</b> world"));
        // The same words copied plain are the same item, not a second one.
        s.add_text("hello world".into());
        assert_eq!(s.clips.len(), 1);
    }

    /// The switch and the size cap fall back to the plain item, saved without an error.
    #[test]
    fn it_falls_back_to_plain_text() {
        let mut s = Store::empty(None);
        s.settings.keep_formatting = false;
        assert!(s.add_text_rich("off".into(), false, rich("<i>off</i>")));
        assert!(s.clips[0].rich.is_none(), "Keep formatting is off");
        s.settings.keep_formatting = true;
        let big = "x".repeat(clipcraft_model::rich::MAX_FORM_BYTES + 1);
        let built = Rich {
            html: Some(big.into()),
            rtf: None,
        };
        assert!(s.add_text_rich("big".into(), false, Some(built)));
        let c = &s.clips[0];
        assert_eq!(c.text(), Some("big"));
        assert!(c.rich.is_none(), "over the size cap: the text alone");
    }

    /// Hidden and confidential items never keep formatting: a card number, a copy the source
    /// marked confidential (kept as temporary or saved like any other), and an item made
    /// temporary later.
    #[test]
    fn hidden_and_confidential_items_never_keep_it() {
        let mut s = Store::empty(None);
        s.settings.detect_sensitive = true;
        s.settings.sensitive_action = SensitiveAction::Expire;
        s.add_text_rich(
            "4111 1111 1111 1111".into(),
            false,
            rich("<b>4111 1111 1111 1111</b>"),
        );
        assert!(s.clips[0].sensitive.is_some(), "a card number is hidden");
        assert!(s.clips[0].rich.is_none());
        s.settings.confidential = ConfidentialAction::Temporary;
        s.add_text_rich("from a manager".into(), true, rich("<b>x</b>"));
        assert!(s.clips[0].sensitive.is_some() && s.clips[0].rich.is_none());
        s.settings.confidential = ConfidentialAction::Record;
        s.add_text_rich("saved anyway".into(), true, rich("<b>x</b>"));
        assert!(s.clips[0].sensitive.is_none());
        assert!(s.clips[0].rich.is_none(), "marked confidential");
        // Made temporary later: the formatting goes with the next save, and never reaches a row.
        s.add_text_rich("ordinary".into(), false, rich("<b>ordinary</b>"));
        let id = s.clips[0].id;
        assert!(s.clips[0].rich.is_some());
        assert!(s.set_clip_temporary(id, true));
        let _ = s.begin_save();
        assert!(
            s.clips
                .iter()
                .all(|c| c.sensitive.is_none() || c.rich.is_none())
        );
    }

    /// Copying an item again takes the latest copy's formatting (a plain copy clears it); where
    /// duplicates are left alone, an item without any gains it.
    #[test]
    fn a_copy_again_follows_the_latest_copy() {
        let mut s = Store::empty(None);
        s.settings.save_duplicates = true;
        s.settings.replace_duplicate = true;
        s.add_text_rich("same".into(), false, rich("<b>same</b>"));
        s.add_text_rich("same".into(), false, rich("<i>same</i>"));
        assert_eq!(s.clips.len(), 1);
        assert_eq!(html_of(&s.clips[0]), Some("<i>same</i>"));
        s.add_text("same".into());
        assert!(s.clips[0].rich.is_none(), "the latest copy was plain");
        s.settings.save_duplicates = false;
        assert!(!s.add_text_rich("same".into(), false, rich("<u>same</u>")));
        assert_eq!(
            html_of(&s.clips[0]),
            Some("<u>same</u>"),
            "left in place, it gains the formatting"
        );
        assert!(!s.add_text_rich("same".into(), false, rich("<s>same</s>")));
        assert_eq!(
            html_of(&s.clips[0]),
            Some("<u>same</u>"),
            "one that has formatting keeps it"
        );
    }

    /// Over the budget, the oldest items lose their formatting first and keep their text; the
    /// pinned ones last.
    #[test]
    fn the_total_is_kept_within_the_budget() {
        let mut s = Store::empty(None);
        s.settings.max_history = 100;
        for name in ["old", "mid", "new"] {
            s.add_text_rich(
                name.into(),
                false,
                rich(&format!("<p>{name}{}</p>", "x".repeat(100))),
            );
        }
        let old = s
            .clips
            .iter()
            .position(|c| c.text() == Some("old"))
            .unwrap();
        s.clips[old].pinned = true;
        let one = s.clips[0].rich.as_ref().unwrap().bytes();
        s.enforce_rich_limit(one * 2 + 10);
        let has = |s: &Store, t: &str| {
            s.clips
                .iter()
                .find(|c| c.text() == Some(t))
                .unwrap()
                .rich
                .is_some()
        };
        assert!(!has(&s, "mid"), "the oldest unpinned item loses it first");
        assert!(has(&s, "old") && has(&s, "new"));
        assert_eq!(s.clips.len(), 3, "no item is removed");
        s.enforce_rich_limit(0);
        assert!(
            s.clips
                .iter()
                .all(|c| c.rich.is_none() && c.text().is_some())
        );
    }

    #[test]
    fn remove_formatting_keeps_the_text() {
        let mut s = Store::empty(None);
        s.add_text_rich("keep me".into(), false, rich("<b>keep me</b>"));
        let id = s.clips[0].id;
        assert!(s.strip_rich(id));
        assert_eq!(s.clips[0].text(), Some("keep me"));
        assert!(s.clips[0].rich.is_none());
        assert!(!s.strip_rich(id), "nothing left to remove");
        assert!(!s.strip_rich(9999));
        assert_eq!(s.pending_scrub(), crate::db::Scrub::Checkpoint);
    }

    /// Settings files without the new switches read as "on".
    #[test]
    fn the_switches_default_on_in_older_settings() {
        let st: Settings = serde_json::from_str("{}").unwrap();
        assert!(st.keep_formatting && st.paste_formatting);
        let st: Settings = serde_json::from_str(r#"{"keep_formatting": false}"#).unwrap();
        assert!(!st.keep_formatting && st.paste_formatting);
    }
}
