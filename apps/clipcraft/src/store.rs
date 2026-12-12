//! Data model: clipboard history, snippet folders and settings, plus saving to disk
//! and the sensitive-content detector (card numbers, passwords, secret keys).
//!
//! This file has `Store` itself and the paths the rest of the app uses; what `Store` does is
//! in the private modules below, one per concern (see ARCHITECTURE.md, "The `store/` modules").

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

// The parts of `Store`'s implementation, one module per concern; none is visible outside `store`
// (the paths below keep `store::now_secs`, `store::detect_sensitive` and the others as they were).
mod clips;
mod clock;
mod copy_rules;
mod history;
mod import;
mod load;
mod persist;
mod sensitive;
mod snippets;
mod vault;

pub use clock::{now_secs, shown_date};
#[cfg(test)]
use history::too_old;
pub use import::ImportVerdict;
pub(crate) use load::read_or_set_aside;
pub use persist::{SaveError, SaveFailure};
pub use sensitive::{detect_sensitive, mask};
pub use vault::{
    add_secret_in, change_secret_value_in, delete_secret_in, read_secret_in, use_secret_in,
};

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

/// After a save that failed, the next one waits this long (seconds), so a full disk isn't
/// written to twice a second.
pub const SAVE_RETRY_SECS: u64 = 5;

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

#[cfg(test)]
pub(crate) mod tests;
