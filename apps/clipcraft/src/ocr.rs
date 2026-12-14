//! Text from pictures (#227): "Copy text" in a picture's details, and finding pictures by the
//! text in them.
//!
//! Everything happens on this computer. The reading is done by the system's own recogniser
//! (`ocr_native`: Vision on macOS, Windows.Media.Ocr on Windows, the `tesseract` program on Linux
//! when it is installed), never by a network service, and a picture never leaves the process but
//! as bytes handed to that recogniser. Nothing is read unless the person asks ("Copy text") or
//! turned on Settings → Content types → "Find pictures by their text", which is off by default.
//!
//! What this module owns, besides the [`Engine`] trait the tests fake:
//! - the limits (a picture's size, how long one reading may take, how much text is kept);
//! - what may be kept: text that looks like a secret, or that a rule for copied text turns away,
//!   is never stored ([`Store::ocr_record`]);
//! - the background worker ([`spawn_indexer`]): one picture at a time, with a pause between,
//!   never while the computer runs on battery, never blocking the window;
//! - "Copy text" ([`OnDemand`]) and the search side ([`matching_line`]).

use crate::i18n::{t, tf};
use crate::store::{AppRef, Clip, Store, detect_sensitive, now_secs};
use crate::sync::LockExt;
use clipcraft_model::{OcrFailure, Sensitive};
use clipcraft_search::Query;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// The largest picture that is read, in pixels (about 4000 × 4000). A bigger one is skipped: a
/// recogniser holds several copies of it while it works.
pub const MAX_PIXELS: usize = 16_000_000;
/// The longest a reading may take before it is given up on.
pub const TIME_LIMIT: Duration = Duration::from_secs(30);
/// The most text kept from one picture, in characters.
pub const MAX_CHARS: usize = 20_000;
/// The background worker looks for work this often...
const IDLE_WAIT: Duration = Duration::from_secs(3);
/// ...rests this long after each picture (so a long history is read slowly, at low priority)...
const REST: Duration = Duration::from_secs(1);
/// ...and this long when the computer runs on battery.
const BATTERY_WAIT: Duration = Duration::from_secs(60);

/// How many readings of one picture may fail before it is given up on (#325).
pub const MAX_ATTEMPTS: u8 = 4;
/// A picture that failed twice or more waits this long (a day) after its last failure; one that
/// failed once waits for the next start of the app.
const RETRY_AFTER: u64 = 24 * 60 * 60;

/// A decoded picture as the store holds it: width, height, RGBA.
pub type Pixels = Arc<(usize, usize, Vec<u8>)>;

/// A picture as the recogniser is given it: 8-bit RGBA, row after row.
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    pub rgba: &'a [u8],
}

#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    /// More than [`MAX_PIXELS`], or more than the recogniser takes.
    #[error("the picture is too large to read")]
    TooLarge,
    /// More than [`TIME_LIMIT`].
    #[error("reading the picture took too long")]
    TimedOut,
    /// The recogniser said no, in its own words.
    #[error("{0}")]
    Engine(String),
}

/// A recogniser. The real ones are in `ocr_native`; the tests use fakes.
pub trait Engine: Send + Sync {
    /// The text in the picture, lines separated by `\n` (empty when there is none). It runs on a
    /// thread of its own, which [`read`] stops waiting for after [`TIME_LIMIT`].
    fn recognise(&self, pic: &Picture<'_>) -> Result<String, OcrError>;

    /// Why this recogniser can't work right now (English; shown translated), or `None` when it
    /// can: Windows with no recognition language installed. Asked before pictures are given to
    /// it, so a missing language does not use up their retries (#325).
    fn unavailable(&self) -> Option<&'static str> {
        None
    }
}

/// Why there is no recogniser at all on this computer (#325).
pub fn missing_reason() -> &'static str {
    if cfg!(target_os = "linux") {
        "the tesseract program is not installed"
    } else {
        "this computer has no way to read text from pictures"
    }
}

/// How the reading of text from pictures last went (#325).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OcrStatus {
    /// Nothing has been read since the app started.
    #[default]
    Idle,
    /// The last reading worked.
    Working,
    /// The last reading failed, in the recogniser's words.
    Failed(String),
}

/// The state of the recogniser as Settings and About show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// `false` when something is wrong (not available, or the last reading failed).
    pub ok: bool,
    /// The sentence, translated.
    pub text: String,
}

/// What to tell about the recogniser: `unavailable` is [`Engine::unavailable`] (or
/// [`missing_reason`]), `on` is Settings → "Find pictures by their text". `None` when there is
/// nothing to say (the setting is off and nothing is wrong).
pub fn state(unavailable: Option<&str>, status: &OcrStatus, on: bool) -> Option<State> {
    if let Some(why) = unavailable {
        return Some(State {
            ok: false,
            text: tf("Text from pictures is not available: {}.", &[&t(why)]),
        });
    }
    if !on {
        return None;
    }
    Some(match status {
        OcrStatus::Idle => State {
            ok: true,
            text: t("Text from pictures is on; no picture has been read since ClipCraft started.")
                .to_string(),
        },
        OcrStatus::Working => State {
            ok: true,
            text: t("Text from pictures is working.").to_string(),
        },
        OcrStatus::Failed(why) => State {
            ok: false,
            text: tf(
                "The last reading failed: {}. Pictures that failed are tried again later.",
                &[why],
            ),
        },
    })
}

/// Is a picture that failed ready to be tried again (#325)? After the first failure it waits for
/// the next start of the app (`tried_now`: it was given to the recogniser during this run);
/// after later ones, a day since the last; after [`MAX_ATTEMPTS`] it is given up on.
pub fn due(f: OcrFailure, now: u64, tried_now: bool) -> bool {
    match f.attempts {
        0 => true,
        1 => !tried_now,
        n if n < MAX_ATTEMPTS => now >= f.at.saturating_add(RETRY_AFTER),
        _ => false,
    }
}

/// A decoded picture as
/// The recogniser of this system, when it has one (found once).
pub fn system() -> Option<Arc<dyn Engine>> {
    static ENGINE: OnceLock<Option<Arc<dyn Engine>>> = OnceLock::new();
    ENGINE.get_or_init(crate::ocr_native::system).clone()
}

/// Read the text in a picture with `engine`, tidied (see [`tidy`]). Refuses a picture over
/// [`MAX_PIXELS`] and gives up after `limit`; a reading that does not finish is left to end by
/// itself on its own thread, and its result is dropped.
pub fn read(engine: &Arc<dyn Engine>, pic: Pixels, limit: Duration) -> Result<String, OcrError> {
    let (w, h, rgba) = (&pic.0, &pic.1, &pic.2);
    if w.saturating_mul(*h) > MAX_PIXELS || rgba.len() < w.saturating_mul(*h).saturating_mul(4) {
        return Err(OcrError::TooLarge);
    }
    let (tx, rx) = channel();
    let engine = engine.clone();
    std::thread::Builder::new()
        .name("ocr".into())
        .spawn(move || {
            let pic = Picture {
                width: pic.0,
                height: pic.1,
                rgba: &pic.2,
            };
            // A panic inside a system library must not take the app down.
            let r =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine.recognise(&pic)))
                    .unwrap_or_else(|_| Err(OcrError::Engine("the recogniser stopped".into())));
            let _ = tx.send(r);
        })
        .map_err(|e| OcrError::Engine(e.to_string()))?;
    match rx.recv_timeout(limit) {
        Ok(r) => r.map(|t| tidy(&t)),
        Err(RecvTimeoutError::Timeout) => Err(OcrError::TimedOut),
        Err(RecvTimeoutError::Disconnected) => Err(OcrError::Engine("no answer".into())),
    }
}

/// What the recogniser said, made plain: `\n` line ends, no blanks around lines, no run of more
/// than one empty line, no control characters, at most [`MAX_CHARS`] characters.
pub fn tidy(raw: &str) -> String {
    let mut out = String::new();
    let mut blank = false;
    for line in raw.lines() {
        let line: String = line
            .chars()
            .filter(|c| !c.is_control() || *c == '\t')
            .collect();
        let line = line.trim();
        if line.is_empty() {
            blank = !out.is_empty();
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
            if blank {
                out.push('\n');
            }
        }
        blank = false;
        out.push_str(line);
        if out.chars().count() >= MAX_CHARS {
            break;
        }
    }
    if out.chars().count() > MAX_CHARS {
        out = out
            .chars()
            .take(MAX_CHARS)
            .collect::<String>()
            .trim_end()
            .to_string();
    }
    out
}

/// Does text read from a picture look like a secret? The rules for copied text
/// ([`detect_sensitive`]) are applied to the whole text, to each line, and, for the shapes that
/// stand alone (a card number, a key or token), to each word: a screenshot of a password
/// manager or a terminal rarely holds the secret alone. They apply whatever Settings → Privacy
/// says about hiding copied secrets, because this text would otherwise be kept without anyone
/// seeing it.
pub fn looks_secret(text: &str) -> Option<Sensitive> {
    if let Some(k) = detect_sensitive(text) {
        return Some(k);
    }
    for line in text.lines() {
        if let Some(k) = detect_sensitive(line) {
            return Some(k);
        }
        for word in line.split_whitespace() {
            if let Some(k @ (Sensitive::Card | Sensitive::SecretKey)) = detect_sensitive(word) {
                return Some(k);
            }
        }
    }
    None
}

/// What a reading comes to once the rules have looked at it.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    /// Stored with the picture.
    Text(String),
    /// Nothing is stored (no text, or text the rules turn away): the picture is not read again.
    Nothing,
}

/// The first line of `text` that matches the search (the line a row shows under a picture's
/// name), at most 80 characters.
pub fn matching_line(text: &str, q: &Query) -> Option<String> {
    text.lines().map(str::trim).find(|l| q.matches(l)).map(|l| {
        let mut s: String = l.chars().take(80).collect();
        if l.chars().count() > 80 {
            s.push('…');
        }
        s
    })
}

// ---------------------------------------------------------------- the store's side

impl Store {
    /// May the text of a picture that came from `source` be kept? Not when the app is on the
    /// Exclude list (or, with "Ignore all apps except the listed ones", is not on it, or is not
    /// known): a copy from such an app is never saved, and the text of one that was saved
    /// before the app was excluded is not read either.
    fn ocr_source_allowed(&self, source: Option<&AppRef>) -> bool {
        let listed =
            source.is_some_and(|a| self.settings.excluded_apps.iter().any(|e| e.matches(a)));
        if self.settings.exclude_all_except {
            listed
        } else {
            !listed
        }
    }

    /// The text rules for what was read: a secret-looking text, a text the Ignore patterns match
    /// and a saved secret's value are turned away.
    fn ocr_vet(&mut self, text: &str) -> Kept {
        if text.is_empty()
            || looks_secret(text).is_some()
            || self.ignored_by_pattern(text)
            || self.recognize_secret(text).is_some()
        {
            return Kept::Nothing;
        }
        Kept::Text(text.to_string())
    }

    /// The next picture to read for the search: the newest one nobody has looked at yet (or one
    /// whose failed reading is due again, see [`due`]), when Settings asks for it, the picture
    /// may be read (it is not hidden, its app is not excluded) and its file is there. Returns
    /// the id and the picture.
    pub fn ocr_next(&mut self) -> Option<(u64, Pixels)> {
        self.ocr_next_at(now_secs())
    }

    fn ocr_next_at(&mut self, now: u64) -> Option<(u64, Pixels)> {
        if !self.settings.ocr_index {
            return None;
        }
        let ids: Vec<u64> = self
            .clips
            .iter()
            .filter(|c| c.is_image() && c.ocr_text.is_none() && c.sensitive.is_none())
            .filter(|c| {
                c.ocr_failed
                    .is_none_or(|f| due(f, now, self.ocr_tried.contains(&c.id)))
            })
            .map(|c| c.id)
            .collect();
        for id in ids {
            let allowed = self
                .clips
                .iter()
                .find(|c| c.id == id)
                .is_some_and(|c| self.ocr_source_allowed(c.source.as_ref()));
            if !allowed {
                // Never to be read: remember that, so it is not asked again.
                self.ocr_mark(id, "");
                continue;
            }
            if let Some(img) = self.image(id) {
                self.ocr_tried.insert(id);
                return Some((id, img));
            }
        }
        None
    }

    fn ocr_mark(&mut self, id: u64, text: &str) {
        if let Some(c) = self.clips.iter_mut().find(|c| c.id == id && c.is_image()) {
            c.ocr_text = Some(text.to_string());
            c.ocr_failed = None;
            self.touch();
        }
    }

    /// The recogniser failed on picture `id` (#325): count it, and keep the picture unread so it
    /// is tried again when [`due`]. The last allowed failure gives up on it instead: it is
    /// marked as looked at (`""`), the failure stays so it can be told from "no text".
    fn ocr_fail(&mut self, id: u64, now: u64) {
        let Some(c) = self.clips.iter_mut().find(|c| c.id == id && c.is_image()) else {
            return;
        };
        let attempts = c.ocr_failed.map_or(0, |f| f.attempts).saturating_add(1);
        c.ocr_failed = Some(OcrFailure { attempts, at: now });
        if attempts >= MAX_ATTEMPTS {
            c.ocr_text = Some(String::new());
        }
        self.touch();
    }

    /// Keep what was read from picture `id`, if the rules allow it: the picture must still be
    /// there, Settings must still ask for the search, its app must not be excluded, and the text
    /// must pass [`Store::ocr_vet`]. Otherwise an empty text is kept, which means "looked at,
    /// nothing kept". A picture that is too large is kept the same way (it never will be read).
    /// A recogniser's complaint or a reading that took too long is not: it is counted as a
    /// failure and the picture is tried again later, up to [`MAX_ATTEMPTS`] times (#325), and
    /// the state shown in Settings says what went wrong. Returns what was kept.
    pub fn ocr_record(&mut self, id: u64, outcome: Result<String, OcrError>) -> Kept {
        self.ocr_record_at(id, outcome, now_secs())
    }

    fn ocr_record_at(&mut self, id: u64, outcome: Result<String, OcrError>, now: u64) -> Kept {
        let Some(source) = self
            .clips
            .iter()
            .find(|c| c.id == id && c.is_image())
            .map(|c| c.source.clone())
        else {
            return Kept::Nothing;
        };
        if !self.settings.ocr_index {
            return Kept::Nothing;
        }
        let kept = match outcome {
            Ok(text) => {
                self.ocr_status = OcrStatus::Working;
                if self.ocr_source_allowed(source.as_ref()) {
                    self.ocr_vet(&tidy(&text))
                } else {
                    Kept::Nothing
                }
            }
            Err(OcrError::TooLarge) => Kept::Nothing,
            Err(e @ (OcrError::TimedOut | OcrError::Engine(_))) => {
                self.ocr_status = OcrStatus::Failed(e.to_string());
                self.ocr_fail(id, now);
                return Kept::Nothing;
            }
        };
        match &kept {
            Kept::Text(t) => self.ocr_mark(id, t),
            Kept::Nothing => self.ocr_mark(id, ""),
        }
        kept
    }

    /// What to tell about the reading of text from pictures now (see [`state`]).
    pub fn ocr_state(&self) -> Option<State> {
        let unavailable = if system().is_none() {
            Some(missing_reason())
        } else {
            self.ocr_unavailable
        };
        state(unavailable, &self.ocr_status, self.settings.ocr_index)
    }

    /// Forget every text read from a picture (Settings → "Find pictures by their text" turned
    /// off). Returns how many pictures had some.
    pub fn clear_ocr_text(&mut self) -> usize {
        let mut n = 0;
        for c in &mut self.clips {
            c.ocr_failed = None;
            if c.ocr_text.take().is_some_and(|t| !t.is_empty()) {
                n += 1;
            }
        }
        self.ocr_tried.clear();
        self.touch();
        // The text may still be in history.db's log.
        self.request_scrub(crate::db::Scrub::Checkpoint);
        n
    }
}

// ---------------------------------------------------------------- the background worker

/// Read one picture for the search, as the worker does: take the next one (see
/// [`Store::ocr_next`]) with the store locked, read it with the store unlocked, and keep what
/// the rules allow. Returns the id of the picture it looked at, if there was one.
pub fn index_one(store: &Mutex<Store>, engine: &Arc<dyn Engine>, limit: Duration) -> Option<u64> {
    {
        // A recogniser that can't work (no language installed) is not given pictures: they
        // would use up their retries.
        let why = engine.unavailable();
        let mut s = store.lock_or_recover();
        s.ocr_unavailable = why;
        if why.is_some() {
            return None;
        }
    }
    let (id, img) = store.lock_or_recover().ocr_next()?;
    let outcome = read(engine, img, limit);
    store.lock_or_recover().ocr_record(id, outcome);
    Some(id)
}

/// Start the worker. It reads one picture at a time, rests between pictures, waits while the
/// computer runs on battery, and does nothing at all while Settings → "Find pictures by their
/// text" is off. An error means the system would not give us a thread: the search then simply
/// has no picture text.
pub fn spawn_indexer(
    store: Arc<Mutex<Store>>,
    engine: Arc<dyn Engine>,
    ctx: eframe::egui::Context,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("ocr-index".into())
        .spawn(move || {
            loop {
                std::thread::sleep(IDLE_WAIT);
                store.lock_or_recover().ocr_unavailable = engine.unavailable();
                if !store.lock_or_recover().settings.ocr_index {
                    continue;
                }
                if crate::ocr_native::on_battery() {
                    std::thread::sleep(BATTERY_WAIT);
                    continue;
                }
                let step = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    index_one(&store, &engine, TIME_LIMIT)
                }));
                match step {
                    Ok(Some(_)) => {
                        ctx.request_repaint();
                        // More may be waiting: rest, then go on without the idle wait.
                        std::thread::sleep(REST);
                        while store.lock_or_recover().settings.ocr_index
                            && !crate::ocr_native::on_battery()
                            && index_one(&store, &engine, TIME_LIMIT).is_some()
                        {
                            ctx.request_repaint();
                            std::thread::sleep(REST);
                        }
                    }
                    Ok(None) => {}
                    Err(_) => eprintln!("reading a picture's text hit a problem; going on"),
                }
            }
        })
        .map(|_| ())
}

// ---------------------------------------------------------------- "Copy text"

/// "Copy text" in progress: one reading at a time, run on its own thread.
#[derive(Default)]
pub struct OnDemand {
    running: Option<(u64, Receiver<Result<String, OcrError>>)>,
}

impl OnDemand {
    /// Is picture `id` being read now?
    pub fn busy(&self, id: u64) -> bool {
        self.running.as_ref().is_some_and(|(r, _)| *r == id)
    }

    /// Is any picture being read now?
    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    /// Start reading picture `id` (nothing happens while another is being read).
    pub fn start(
        &mut self,
        engine: Arc<dyn Engine>,
        id: u64,
        img: Pixels,
        ctx: eframe::egui::Context,
    ) {
        if self.running.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let started = std::thread::Builder::new()
            .name("ocr-copy".into())
            .spawn(move || {
                let _ = tx.send(read(&engine, img, TIME_LIMIT));
                ctx.request_repaint();
            });
        if started.is_ok() {
            self.running = Some((id, rx));
        }
    }

    /// The finished reading, if there is one: the picture's id and what came of it.
    pub fn poll(&mut self) -> Option<(u64, Result<String, OcrError>)> {
        let (id, rx) = self.running.as_ref()?;
        let id = *id;
        match rx.try_recv() {
            Ok(r) => {
                self.running = None;
                Some((id, r))
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.running = None;
                Some((id, Err(OcrError::Engine("no answer".into()))))
            }
        }
    }
}

// ---------------------------------------------------------------- the window's side

impl crate::app::ShelfApp {
    /// "Copy text" on a picture: put the text in it on the clipboard. A picture that was read
    /// already (Settings → "Find pictures by their text") gives its text at once; any other is
    /// read now, in the background, and the text is copied when it is ready. The copy is marked
    /// as seen, so it never becomes a History item of its own, and it is concealed from
    /// clipboard watchers when it looks like a secret.
    pub(crate) fn copy_picture_text(&mut self, ctx: &eframe::egui::Context, id: u64) {
        let t = crate::i18n::t;
        if self.practising() {
            self.toasts
                .info(ctx, t("Practice: nothing was opened or copied"));
            return;
        }
        let Some(engine) = system() else {
            self.toasts.info(
                ctx,
                t("This computer has no way to read text from pictures."),
            );
            return;
        };
        if self.history.ocr.is_busy() {
            return;
        }
        let (known, img) = {
            let mut s = self.store.lock_or_recover();
            let Some(c) = s.clips.iter().find(|c| c.id == id && c.is_image()) else {
                return;
            };
            if c.sensitive.is_some() {
                return;
            }
            let known = c.picture_text().map(str::to_owned);
            let img = if known.is_none() { s.image(id) } else { None };
            (known, img)
        };
        if let Some(text) = known {
            self.put_picture_text(ctx, &text);
        } else if let Some(img) = img {
            self.toasts.info(ctx, t("Reading the text in the picture…"));
            self.history.ocr.start(engine, id, img, ctx.clone());
        }
    }

    /// The reading started by "Copy text", once it is done: copy it, and keep it for the search
    /// when Settings asks for that and the rules allow it.
    pub(crate) fn poll_picture_text(&mut self, ctx: &eframe::egui::Context) {
        let Some((id, outcome)) = self.history.ocr.poll() else {
            return;
        };
        let t = crate::i18n::t;
        match outcome {
            Ok(text) if text.is_empty() => {
                self.store
                    .lock_or_recover()
                    .ocr_record(id, Ok(String::new()));
                self.toasts.info(ctx, t("No text found in this picture"));
            }
            Ok(text) => {
                self.store
                    .lock_or_recover()
                    .ocr_record(id, Ok(text.clone()));
                self.put_picture_text(ctx, &text);
            }
            Err(OcrError::TooLarge) => {
                self.store
                    .lock_or_recover()
                    .ocr_record(id, Err(OcrError::TooLarge));
                self.toasts
                    .info(ctx, t("The picture is too large to read."));
            }
            Err(OcrError::TimedOut) => {
                self.store
                    .lock_or_recover()
                    .ocr_record(id, Err(OcrError::TimedOut));
                self.toasts
                    .info(ctx, t("Reading the picture took too long."));
            }
            Err(OcrError::Engine(why)) => {
                self.store
                    .lock_or_recover()
                    .ocr_record(id, Err(OcrError::Engine(why.clone())));
                self.toasts
                    .error(ctx, t("Couldn't read the text in this picture."), Some(why));
            }
        }
    }

    /// What a picture's row shows after its name while the search matches the text read from it
    /// and not its name: ` · ` and the line that matched. Nothing otherwise.
    pub(crate) fn picture_match_line(&self, c: &Clip) -> String {
        // The words only: a filter typed in the box is not something to find in the picture.
        let words = crate::search_filters::text_without_filters(&self.history.search);
        let query = words.trim();
        let Some(text) = c.picture_text().filter(|_| !query.is_empty()) else {
            return String::new();
        };
        let q = self.queries.get(query);
        if c.display_name().is_some_and(|n| q.matches(&n)) {
            return String::new();
        }
        matching_line(text, &q)
            .map(|l| format!(" · {l}"))
            .unwrap_or_default()
    }

    fn put_picture_text(&mut self, ctx: &eframe::egui::Context, text: &str) {
        if self.practising() {
            return;
        }
        let conceal = looks_secret(text).is_some();
        if !self.set_clipboard_text(text, conceal) {
            self.toasts.clipboard_error(ctx);
            return;
        }
        self.toasts.success(ctx, crate::i18n::t("Copied"));
        if self.store.lock_or_recover().settings.hide_after_use && self.screenshot.is_none() {
            self.hide_window(ctx);
        }
    }
}

#[cfg(test)]
mod tests;
