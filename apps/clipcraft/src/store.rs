//! Data model: clipboard history, snippet folders and settings, plus saving to disk
//! and the sensitive-content detector (card numbers, passwords, secret keys).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

mod clock;
pub use clock::{now_secs, shown_date};
mod load;
pub(crate) use load::read_or_set_aside;
mod persist;
#[cfg(test)]
pub use persist::SAVE_RETRY_SECS;
pub use persist::{SaveError, SaveFailure};
mod sensitive;
mod snippets;
mod vault;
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

#[cfg(test)]
pub(crate) mod tests;
