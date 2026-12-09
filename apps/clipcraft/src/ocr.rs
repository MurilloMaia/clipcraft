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
        let query = self.history.search.trim();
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
mod tests {
    use super::*;
    use clipcraft_model::SearchMode;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A recogniser that answers what it was told, and counts its readings.
    struct Fake {
        answer: Option<String>,
        calls: AtomicUsize,
        nap: Duration,
    }

    impl Fake {
        fn saying(text: &str) -> Arc<Fake> {
            Arc::new(Fake {
                answer: Some(text.to_string()),
                calls: AtomicUsize::new(0),
                nap: Duration::ZERO,
            })
        }
    }

    impl Engine for Fake {
        fn recognise(&self, _: &Picture<'_>) -> Result<String, OcrError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(self.nap);
            self.answer
                .clone()
                .ok_or_else(|| OcrError::Engine("no".into()))
        }
    }

    fn engine(f: &Arc<Fake>) -> Arc<dyn Engine> {
        f.clone()
    }

    fn picture() -> Pixels {
        Arc::new((2, 2, vec![255; 16]))
    }

    /// A store with the search on and one picture in it; returns the picture's id.
    fn store_with_picture() -> (Store, u64) {
        let mut s = Store::empty(None);
        s.settings.ocr_index = true;
        assert!(s.add_image(2, 2, vec![255; 16], 4242));
        let id = s.clips[0].id;
        (s, id)
    }

    fn text_of(s: &Store, id: u64) -> Option<String> {
        s.clips
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .ocr_text
            .clone()
    }

    #[test]
    fn tidy_makes_the_text_plain() {
        assert_eq!(
            tidy("  Hello \r\n\r\n\r\n\r\n world\u{7} \n"),
            "Hello\n\nworld"
        );
        assert_eq!(tidy("\n\n  \n"), "");
        let long = "word ".repeat(MAX_CHARS);
        let cut = tidy(&long);
        assert!(cut.chars().count() <= MAX_CHARS && cut.chars().count() > MAX_CHARS - 10);
        assert!(!cut.ends_with(' '), "cut, then trimmed");
    }

    #[test]
    fn a_reading_goes_through_the_engine_and_is_tidied() {
        let fake = Fake::saying("  Invoice 42  \n");
        let got = read(&engine(&fake), picture(), TIME_LIMIT).unwrap();
        assert_eq!(got, "Invoice 42");
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_picture_over_the_size_cap_is_never_given_to_the_engine() {
        let fake = Fake::saying("x");
        let big = Arc::new((5000, 5000, Vec::new()));
        assert!(matches!(
            read(&engine(&fake), big, TIME_LIMIT),
            Err(OcrError::TooLarge)
        ));
        // Pixels that are not all there are refused too.
        let short = Arc::new((10, 10, vec![0; 8]));
        assert!(matches!(
            read(&engine(&fake), short, TIME_LIMIT),
            Err(OcrError::TooLarge)
        ));
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_slow_reading_is_given_up_on() {
        let fake = Arc::new(Fake {
            answer: Some("late".into()),
            calls: AtomicUsize::new(0),
            nap: Duration::from_millis(600),
        });
        let t = std::time::Instant::now();
        let r = read(&engine(&fake), picture(), Duration::from_millis(50));
        assert!(matches!(r, Err(OcrError::TimedOut)));
        assert!(t.elapsed() < Duration::from_millis(500), "it did not wait");
    }

    #[test]
    fn an_engine_that_panics_is_an_error_not_a_crash() {
        struct Boom;
        impl Engine for Boom {
            #[allow(clippy::panic, reason = "a test: the recogniser's library crashing")]
            fn recognise(&self, _: &Picture<'_>) -> Result<String, OcrError> {
                panic!("boom")
            }
        }
        let e: Arc<dyn Engine> = Arc::new(Boom);
        assert!(matches!(
            read(&e, picture(), TIME_LIMIT),
            Err(OcrError::Engine(_))
        ));
    }

    #[test]
    fn secret_looking_text_is_found_in_a_line_or_a_word() {
        assert!(looks_secret("4111 1111 1111 1111").is_some());
        assert!(
            looks_secret("Account\nToken: ghp_abcdefghijklmnopqrstuvwxyz0123456789\nDone")
                .is_some()
        );
        assert!(looks_secret("see https://example.com and AKIAIOSFODNN7EXAMPLE here").is_some());
        assert!(
            looks_secret("-----BEGIN RSA PRIVATE KEY-----\nMIIE\n-----END RSA PRIVATE KEY-----")
                .is_some()
        );
        assert!(looks_secret("Meeting notes\nBring the laptop on Tuesday").is_none());
    }

    #[test]
    fn the_text_is_stored_with_the_picture() {
        let (mut s, id) = store_with_picture();
        let fake = Fake::saying("Quarterly report\nRevenue grew");
        let (id2, img) = s.ocr_next().unwrap();
        assert_eq!(id2, id);
        let out = read(&engine(&fake), img, TIME_LIMIT);
        assert_eq!(
            s.ocr_record(id, out),
            Kept::Text("Quarterly report\nRevenue grew".into())
        );
        assert_eq!(
            text_of(&s, id).as_deref(),
            Some("Quarterly report\nRevenue grew")
        );
        // Looked at: it is not asked for again.
        assert!(s.ocr_next().is_none());
    }

    #[test]
    fn nothing_is_read_while_the_setting_is_off() {
        let (mut s, id) = store_with_picture();
        s.settings.ocr_index = false;
        assert!(s.ocr_next().is_none());
        assert_eq!(s.ocr_record(id, Ok("text".into())), Kept::Nothing);
        assert_eq!(text_of(&s, id), None, "not even a mark");
        let shared = Mutex::new(s);
        let fake = Fake::saying("text");
        assert_eq!(index_one(&shared, &engine(&fake), TIME_LIMIT), None);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn text_that_looks_like_a_secret_is_not_stored() {
        for text in [
            "Password manager\nGitHub: ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            "4111 1111 1111 1111",
        ] {
            let (mut s, id) = store_with_picture();
            assert_eq!(s.ocr_record(id, Ok(text.into())), Kept::Nothing, "{text}");
            assert_eq!(
                text_of(&s, id).as_deref(),
                Some(""),
                "marked as looked at, nothing kept"
            );
            assert!(s.clips[0].picture_text().is_none());
            let json = serde_json::to_string(&s.clips[0]).unwrap();
            assert!(!json.contains("ghp_") && !json.contains("4111"), "{json}");
        }
    }

    #[test]
    fn the_ignore_patterns_and_saved_secrets_apply_to_picture_text() {
        let (mut s, id) = store_with_picture();
        s.settings.ignore_patterns = vec!["(?i)internal only".into()];
        assert_eq!(
            s.ocr_record(id, Ok("INTERNAL ONLY\nplan".into())),
            Kept::Nothing
        );
        let (mut s, id) = store_with_picture();
        s.add_secret("Bank", "correct horse 42").unwrap();
        assert_eq!(
            s.ocr_record(id, Ok("correct horse 42".into())),
            Kept::Nothing
        );
    }

    #[test]
    fn a_picture_from_an_excluded_app_is_never_read() {
        let app = AppRef {
            name: "Vault".into(),
            id: "com.example.vault".into(),
            path: String::new(),
        };
        let mut s = Store::empty(None);
        s.settings.ocr_index = true;
        s.copy_source = Some(app.clone());
        s.add_image(2, 2, vec![255; 16], 7);
        s.copy_source = None;
        let id = s.clips[0].id;
        // The app is put on the Exclude list after the picture was saved.
        s.settings.excluded_apps.push(app);
        assert!(s.ocr_next().is_none(), "never handed to the recogniser");
        assert_eq!(text_of(&s, id).as_deref(), Some(""));
        // Even a text that arrives for it is not kept.
        s.clips[0].ocr_text = None;
        assert_eq!(s.ocr_record(id, Ok("hello".into())), Kept::Nothing);
        assert_eq!(text_of(&s, id).as_deref(), Some(""));
    }

    #[test]
    fn with_the_allow_list_only_listed_apps_are_read() {
        let (mut s, id) = store_with_picture();
        s.settings.exclude_all_except = true;
        assert!(s.ocr_next().is_none(), "no known app: not on the list");
        assert_eq!(text_of(&s, id).as_deref(), Some(""));
    }

    #[test]
    fn a_picture_too_large_is_not_tried_again() {
        let (mut s, id) = store_with_picture();
        assert!(s.ocr_next().is_some());
        assert_eq!(s.ocr_record(id, Err(OcrError::TooLarge)), Kept::Nothing);
        assert_eq!(text_of(&s, id).as_deref(), Some(""));
        assert_eq!(s.clips[0].ocr_failed, None, "it is not a failure");
        assert!(s.ocr_next().is_none());
    }

    const DAY: u64 = RETRY_AFTER;

    /// A recogniser that can be broken and mended, and that may say it can't work at all.
    struct Flaky {
        working: std::sync::atomic::AtomicBool,
        unavailable: Option<&'static str>,
        calls: AtomicUsize,
    }

    impl Flaky {
        fn new(working: bool) -> Arc<Flaky> {
            Arc::new(Flaky {
                working: working.into(),
                unavailable: None,
                calls: AtomicUsize::new(0),
            })
        }
    }

    impl Engine for Flaky {
        fn recognise(&self, _: &Picture<'_>) -> Result<String, OcrError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.working.load(Ordering::SeqCst) {
                Ok("Receipt 7".into())
            } else {
                Err(OcrError::Engine("broken install".into()))
            }
        }

        fn unavailable(&self) -> Option<&'static str> {
            self.unavailable
        }
    }

    #[test]
    fn an_engine_error_is_a_failure_not_a_reading_with_no_text() {
        let (mut s, id) = store_with_picture();
        assert!(s.ocr_next().is_some());
        let err = Err(OcrError::Engine("no".into()));
        assert_eq!(s.ocr_record_at(id, err, 1000), Kept::Nothing);
        assert_eq!(text_of(&s, id), None, "not marked as looked at");
        assert_eq!(
            s.clips[0].ocr_failed,
            Some(OcrFailure {
                attempts: 1,
                at: 1000
            })
        );
        assert_eq!(s.ocr_status, OcrStatus::Failed("no".into()));
        // "Read, no text" is something else.
        let (mut s, id) = store_with_picture();
        s.ocr_record(id, Ok(String::new()));
        assert_eq!(text_of(&s, id).as_deref(), Some(""));
        assert_eq!(s.clips[0].ocr_failed, None);
        assert_eq!(s.ocr_status, OcrStatus::Working);
    }

    #[test]
    fn a_failed_picture_is_read_after_the_next_start_without_toggling_the_setting() {
        let (mut s, id) = store_with_picture();
        let fake = Flaky::new(false);
        let (id2, img) = s.ocr_next_at(1000).unwrap();
        assert_eq!(id2, id);
        let out = read(&(fake.clone() as Arc<dyn Engine>), img, TIME_LIMIT);
        s.ocr_record_at(id, out, 1000);
        // Not again in this run, however long it lasts...
        assert!(s.ocr_next_at(1000).is_none());
        assert!(s.ocr_next_at(1000 + 10 * DAY).is_none());
        // ...but after a restart (the set of pictures given out is empty), with the engine mended.
        s.ocr_tried.clear();
        fake.working.store(true, Ordering::SeqCst);
        let shared = Mutex::new(s);
        assert_eq!(
            index_one(&shared, &(fake as Arc<dyn Engine>), TIME_LIMIT),
            Some(id)
        );
        let s = shared.lock_or_recover();
        assert_eq!(text_of(&s, id).as_deref(), Some("Receipt 7"));
        assert_eq!(s.clips[0].ocr_failed, None, "the failure is forgotten");
        assert_eq!(s.ocr_status, OcrStatus::Working);
    }

    #[test]
    fn retries_wait_a_day_and_stop_after_the_cap() {
        let (mut s, id) = store_with_picture();
        let mut now = 1000;
        let fail = |s: &mut Store, now| {
            s.ocr_record_at(id, Err(OcrError::Engine("x".into())), now);
        };
        // First failure: waits for the next start.
        assert!(s.ocr_next_at(now).is_some());
        fail(&mut s, now);
        s.ocr_tried.clear();
        // Second failure (on the next start): now a day must pass.
        assert!(s.ocr_next_at(now).is_some());
        now += 5;
        fail(&mut s, now);
        s.ocr_tried.clear();
        assert!(s.ocr_next_at(now + DAY - 1).is_none(), "too early");
        now += DAY;
        assert!(s.ocr_next_at(now).is_some(), "a day later");
        fail(&mut s, now);
        // Third failure: a day again, even without a restart.
        assert!(s.ocr_next_at(now + DAY - 1).is_none());
        now += DAY;
        assert!(s.ocr_next_at(now).is_some());
        fail(&mut s, now);
        // The fourth failure is the last: given up on, and it says so.
        assert_eq!(s.clips[0].ocr_failed.unwrap().attempts, MAX_ATTEMPTS);
        assert_eq!(text_of(&s, id).as_deref(), Some(""));
        assert!(s.ocr_next_at(now + 100 * DAY).is_none());
    }

    #[test]
    fn due_follows_the_schedule() {
        let f = |attempts, at| OcrFailure { attempts, at };
        assert!(due(f(1, 5), 5, false) && !due(f(1, 5), 9_999_999, true));
        assert!(!due(f(2, 100), 100 + DAY - 1, false) && due(f(2, 100), 100 + DAY, true));
        assert!(!due(f(MAX_ATTEMPTS, 0), u64::MAX, false));
        // A clock that went back does not make it due.
        assert!(!due(f(3, 1_000_000), 10, false));
    }

    #[test]
    fn a_recogniser_that_cannot_work_is_not_given_pictures() {
        let (s, _) = store_with_picture();
        let shared = Mutex::new(s);
        let fake = Arc::new(Flaky {
            working: true.into(),
            unavailable: Some("no language"),
            calls: AtomicUsize::new(0),
        });
        assert_eq!(
            index_one(&shared, &(fake.clone() as Arc<dyn Engine>), TIME_LIMIT),
            None
        );
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
        let s = shared.lock_or_recover();
        assert_eq!(s.ocr_unavailable, Some("no language"));
        assert_eq!(s.clips[0].ocr_failed, None, "no retry was used up");
        assert_eq!(s.clips[0].ocr_text, None);
    }

    #[test]
    fn the_state_text_says_what_is_wrong() {
        let working = state(None, &OcrStatus::Working, true).unwrap();
        assert!(working.ok && working.text.contains("working"));
        let idle = state(None, &OcrStatus::Idle, true).unwrap();
        assert!(idle.ok);
        let failed = state(None, &OcrStatus::Failed("broken install".into()), true).unwrap();
        assert!(
            !failed.ok && failed.text.contains("broken install"),
            "{}",
            failed.text
        );
        // Off, and nothing wrong: nothing to say.
        assert_eq!(state(None, &OcrStatus::Working, false), None);
        // Can't work: said even with the setting off, with the reason.
        let gone = state(
            Some("the tesseract program is not installed"),
            &OcrStatus::Idle,
            false,
        )
        .unwrap();
        assert!(!gone.ok && gone.text.contains("tesseract"), "{}", gone.text);
        assert!(!missing_reason().is_empty());
    }

    #[test]
    fn a_failure_survives_a_round_trip_and_older_rows_have_none() {
        let (mut s, id) = store_with_picture();
        s.ocr_record_at(id, Err(OcrError::TimedOut), 77);
        let json = serde_json::to_string(&s.clips[0]).unwrap();
        let back: Clip = serde_json::from_str(&json).unwrap();
        assert_eq!(
            back.ocr_failed,
            Some(OcrFailure {
                attempts: 1,
                at: 77
            })
        );
        let old = r#"{"id":7,"data":{"Image":{"width":3,"height":2}},"hash":3,"created":80}"#;
        let old: Clip = serde_json::from_str(old).unwrap();
        assert_eq!(old.ocr_failed, None);
        assert!(!serde_json::to_string(&old).unwrap().contains("ocr_failed"));
    }

    #[test]
    fn turning_the_setting_off_forgets_failures_too() {
        let (mut s, id) = store_with_picture();
        s.ocr_record_at(id, Err(OcrError::TimedOut), 77);
        s.clear_ocr_text();
        assert_eq!(s.clips[0].ocr_failed, None);
        assert!(s.ocr_tried.is_empty());
    }

    #[test]
    fn hidden_pictures_and_other_items_are_left_alone() {
        let (mut s, id) = store_with_picture();
        s.add_text("hello".into());
        let text_id = s.clips[0].id;
        assert_eq!(s.ocr_record(text_id, Ok("x".into())), Kept::Nothing);
        assert_eq!(text_of(&s, text_id), None);
        s.clips.iter_mut().find(|c| c.id == id).unwrap().sensitive = Some(Sensitive::Manual);
        assert!(s.ocr_next().is_none());
    }

    #[test]
    fn index_one_reads_the_newest_picture_and_the_worker_path_stores_it() {
        let (s, id) = store_with_picture();
        let shared = Mutex::new(s);
        let fake = Fake::saying("Boarding pass\nGate 12");
        assert_eq!(index_one(&shared, &engine(&fake), TIME_LIMIT), Some(id));
        assert_eq!(index_one(&shared, &engine(&fake), TIME_LIMIT), None);
        assert_eq!(
            text_of(&shared.lock_or_recover(), id).as_deref(),
            Some("Boarding pass\nGate 12")
        );
        assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn turning_the_setting_off_forgets_the_text() {
        let (mut s, id) = store_with_picture();
        s.ocr_record(id, Ok("kept text".into()));
        assert_eq!(s.clear_ocr_text(), 1);
        assert_eq!(text_of(&s, id), None);
        assert!(s.clips[0].picture_text().is_none());
    }

    #[test]
    fn clear_history_takes_the_text_with_it() {
        let (mut s, id) = store_with_picture();
        s.ocr_record(id, Ok("kept text".into()));
        s.clear(false);
        assert!(s.clips.is_empty());
    }

    #[test]
    fn the_search_finds_the_picture_by_its_text_and_shows_the_line() {
        let q = |t: &str| Query::new(t, SearchMode::Exact);
        let text = "Quarterly report\nRevenue grew 12%\nThanks";
        assert_eq!(
            matching_line(text, &q("revenue")).as_deref(),
            Some("Revenue grew 12%")
        );
        assert_eq!(matching_line(text, &q("invoice")), None);
        let fuzzy = Query::new("rvnu", SearchMode::Fuzzy);
        assert_eq!(
            matching_line(text, &fuzzy).as_deref(),
            Some("Revenue grew 12%")
        );
        let long = format!("{}needle", "a".repeat(100));
        let line = matching_line(&long, &q("needle")).unwrap();
        assert_eq!(line.chars().count(), 81);
    }

    #[test]
    fn picture_text_survives_a_round_trip_and_older_rows_have_none() {
        let (mut s, id) = store_with_picture();
        s.ocr_record(id, Ok("round trip".into()));
        let json = serde_json::to_string(&s.clips[0]).unwrap();
        let back: Clip = serde_json::from_str(&json).unwrap();
        assert_eq!(back.picture_text(), Some("round trip"));
        // A row written before this field existed.
        let old = r#"{"id":7,"data":{"Image":{"width":3,"height":2}},"hash":3,"created":80}"#;
        let old: Clip = serde_json::from_str(old).unwrap();
        assert_eq!(old.ocr_text, None);
        assert!(!serde_json::to_string(&old).unwrap().contains("ocr_text"));
    }

    #[test]
    fn on_demand_reads_in_the_background_and_reports_once() {
        let fake = Fake::saying("copy me");
        let mut od = OnDemand::default();
        assert!(od.poll().is_none());
        od.start(
            engine(&fake),
            5,
            picture(),
            eframe::egui::Context::default(),
        );
        assert!(od.busy(5) && od.is_busy());
        let mut got = None;
        for _ in 0..200 {
            got = od.poll();
            if got.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let (id, text) = got.unwrap();
        assert_eq!((id, text.unwrap().as_str()), (5, "copy me"));
        assert!(!od.is_busy());
        assert!(od.poll().is_none());
    }

    /// The real recogniser of this computer, on a picture of words drawn here (macOS: Vision;
    /// Windows: Windows.Media.Ocr; Linux: `tesseract`). It needs the system's own engine and,
    /// on Windows, a recognition language, so it is not part of the normal run:
    /// `cargo test -p clipcraft ocr::tests::the_real_engine -- --ignored`.
    #[test]
    #[ignore = "needs the system's own recogniser; run it by hand (see the doc comment)"]
    fn the_real_engine_reads_a_drawn_word() {
        let Some(engine) = system() else {
            eprintln!("no recogniser on this computer: nothing to check");
            return;
        };
        let (w, h, rgba) = crate::ocr_native::sample_picture("HELLO CLIPCRAFT");
        let text = read(&engine, Arc::new((w, h, rgba)), TIME_LIMIT).unwrap();
        assert!(text.to_uppercase().contains("CLIPCRAFT"), "read: {text:?}");
    }
}
