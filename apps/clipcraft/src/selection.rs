//! `{selection}`: the text selected in the app that was in front when a snippet was chosen
//! (#375).
//!
//! The reading comes in two steps, and the second is off unless the person turned it on:
//! 1. The system's accessibility reading (`platform::read_selected_text`: Accessibility on
//!    macOS, UI Automation on Windows, PRIMARY on Linux, only when the app in front is known). No key is pressed and the clipboard
//!    is not touched.
//! 2. The copy-key fallback (Settings → Pasting → Snippets): ClipCraft steps aside, presses
//!    ⌘C / Ctrl+C in the app that comes back to the front, reads the copy and puts the
//!    clipboard back. The watcher leaves those two copies alone (see [`Claim`]).
//!
//! Nothing read here is saved, logged or put in the history, except as part of the pasted text.
//! An app in Exclusions → Apps, a password field and a copy marked confidential give an empty
//! `{selection}` and a message. The AI tools' `snippet_render` never gets here.
//!
//! The reading runs on its own thread (an app that does not answer must not freeze the window);
//! [`ShelfApp::poll_selection`] picks the result up and goes on with the snippet.
#![cfg_attr(
    feature = "app-store",
    allow(
        dead_code,
        reason = "the store edition reads no selection (#475); the types stay for the snippet flow"
    )
)]

use crate::app::{How, ShelfApp};
use crate::platform::{FrontTarget, SelectionRead};
use crate::store::{Store, hash_text};
use crate::sync::LockExt;
use eframe::egui;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Why `{selection}` is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gap {
    /// Nothing is selected, or the app shows no selection.
    Nothing,
    /// The app is excluded (Exclusions → Apps).
    Excluded,
    /// A password field, or a copy its app marked confidential.
    Confidential,
    /// macOS: the permission to control other apps is not granted.
    NoPermission,
    /// Linux: the app in front can't be told (Wayland, or no window information), so it can't
    /// be checked against Exclusions and the selection is not read (#387).
    UnknownApp,
    /// The clipboard holds a picture or files, which ClipCraft could not put back after a
    /// copy, so the fallback did not press the key.
    BusyClipboard,
    /// The Mac App Store edition, which cannot read another app's selection (#475).
    #[cfg(feature = "app-store")]
    NotInThisEdition,
}

impl Gap {
    /// The short message shown when `{selection}` came out empty.
    pub(crate) fn message(self) -> String {
        use crate::i18n::t;
        match self {
            Gap::Nothing => {
                t("No text is selected in the app in front, so {selection} is empty.").to_string()
            }
            Gap::Excluded => {
                t("The app in front is excluded, so {selection} is empty.").to_string()
            }
            Gap::Confidential => {
                t("The selection is marked confidential, so {selection} is empty.").to_string()
            }
            Gap::NoPermission => crate::i18n::tf(
                "ClipCraft isn't allowed to read the selection (Privacy & Security → {}), so {selection} is empty.",
                &[&crate::platform::permission_pane_name()],
            ),
            Gap::UnknownApp => t(
                "ClipCraft can't tell which app is in front on this system, so it can't check Exclusions and did not read the selection. {selection} is empty.",
            )
            .to_string(),
            Gap::BusyClipboard => t(
                "The clipboard holds a picture or files, so ClipCraft did not press copy to read the selection. {selection} is empty.",
            )
            .to_string(),
            #[cfg(feature = "app-store")]
            Gap::NotInThisEdition => t(
                "The Mac App Store edition can't read another app's selection, so {selection} is empty.",
            )
            .to_string(),
        }
    }
}

/// What reading the selection came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    Text(String),
    Empty(Gap),
}

/// The accessibility step's verdict.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Done(Found),
    /// Nothing was found and the person allows the copy-key fallback.
    NeedsCopy,
}

/// Is `target` (or, with no target, an unknown app) one the person excluded? It follows the
/// rules of a copy: the list, and "Ignore all apps except the listed ones".
pub(crate) fn is_excluded(s: &Store, target: Option<&FrontTarget>) -> bool {
    s.excluded_copy(target.map(|t| &t.app), None, &[]).is_some()
}

/// The system, as `{selection}` needs it. The real one asks the OS; the tests use fakes.
pub(crate) trait System: Send {
    /// The accessibility reading of `target`.
    fn read(&mut self, target: Option<&FrontTarget>) -> SelectionRead;
    /// The copy-key fallback, once the other app is in front again.
    fn copy_selection(&mut self, store: &Mutex<Store>) -> Copied;
}

/// The store edition cannot read another app's selection (#475): the system is never asked.
#[cfg(feature = "app-store")]
pub(crate) fn plan(
    _excluded: bool,
    _copy_allowed: bool,
    _target: Option<&FrontTarget>,
    _system: &mut dyn System,
) -> Step {
    Step::Done(Found::Empty(Gap::NotInThisEdition))
}

/// The accessibility step. An excluded app is never asked.
#[cfg(not(feature = "app-store"))]
pub(crate) fn plan(
    excluded: bool,
    copy_allowed: bool,
    target: Option<&FrontTarget>,
    system: &mut dyn System,
) -> Step {
    if excluded {
        return Step::Done(Found::Empty(Gap::Excluded));
    }
    match system.read(target) {
        SelectionRead::Text(t) if !t.is_empty() => Step::Done(Found::Text(t)),
        SelectionRead::Secure => Step::Done(Found::Empty(Gap::Confidential)),
        SelectionRead::NoPermission => Step::Done(Found::Empty(Gap::NoPermission)),
        SelectionRead::UnknownApp => Step::Done(Found::Empty(Gap::UnknownApp)),
        SelectionRead::Text(_) | SelectionRead::Nothing if copy_allowed => Step::NeedsCopy,
        SelectionRead::Text(_) | SelectionRead::Nothing => Step::Done(Found::Empty(Gap::Nothing)),
    }
}

// ------------------------------------------------------------------ the copy-key fallback

/// How long the other app gets to come back to the front after ClipCraft steps aside (the
/// same wait the paste key has).
pub(crate) const FOCUS_WAIT: Duration = Duration::from_millis(350);
/// How long the copy is waited for.
const COPY_WAIT: Duration = Duration::from_millis(800);
/// How often the clipboard is looked at while waiting.
const POLL: Duration = Duration::from_millis(15);
/// How long ClipCraft's own two copies stay recognised after the fallback, for a watcher pass
/// that read the clipboard before them and takes the store's lock after.
const KEEP: Duration = Duration::from_secs(3);
/// The longest the watcher is held off, whatever happens to the fallback.
const HOLD_MAX: Duration = Duration::from_secs(5);

/// The copies ClipCraft itself makes while it reads a selection, so the watcher saves neither
/// the temporary copy nor the restored clipboard (#374's `claimed_meanwhile` asks it).
#[derive(Default)]
pub(crate) struct Claim {
    /// While the fallback runs every text copy is ClipCraft's own: until this time.
    hold_until: Option<Instant>,
    /// The hashes of the two copies, kept a few seconds after.
    seen: Vec<(u64, Instant)>,
}

impl Claim {
    /// The fallback starts: copies are ClipCraft's own until [`Claim::release`] (or a deadline,
    /// so a thread that dies cannot silence the watcher for good).
    pub(crate) fn hold(&mut self, now: Instant) {
        self.hold_until = Some(now + HOLD_MAX);
    }

    pub(crate) fn release(&mut self) {
        self.hold_until = None;
    }

    /// ClipCraft made (or is about to make) a copy with this hash.
    pub(crate) fn note(&mut self, hash: u64, now: Instant) {
        self.seen.retain(|(_, at)| now.duration_since(*at) < KEEP);
        self.seen.push((hash, now));
    }

    /// Is a copy with this hash ClipCraft's own, made for a selection?
    pub(crate) fn covers(&self, hash: u64, now: Instant) -> bool {
        self.hold_until.is_some_and(|until| now < until)
            || self
                .seen
                .iter()
                .any(|(h, at)| *h == hash && now.duration_since(*at) < KEEP)
    }
}

/// What the clipboard held before the fallback, to put back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Snapshot {
    Text {
        text: String,
        rich: Option<clipcraft_model::Rich>,
    },
    /// No text: put back by clearing.
    Empty,
    /// A picture, files or something unreadable: ClipCraft can't put it back, so it is not
    /// touched.
    Unsupported,
}

/// The system clipboard as the fallback uses it.
pub(crate) trait Board {
    fn snapshot(&mut self) -> Snapshot;
    /// The change counter, where the system has one.
    fn counter(&mut self) -> Option<u64>;
    fn text(&mut self) -> Option<String>;
    fn marks(&mut self) -> crate::platform::Marks;
    fn restore(&mut self, snapshot: &Snapshot) -> bool;
}

/// The copy key, sent to the app in front.
pub(crate) trait Keys {
    fn copy(&mut self);
}

/// What the fallback came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Copied {
    pub found: Found,
    /// The clipboard is what it was. False when it could not be put back.
    pub restored: bool,
}

/// Press the copy key in the app in front, read what it copied, and put the clipboard back.
/// Nothing is pressed when the clipboard holds something that can't be put back.
pub(crate) fn copy_selection(
    store: &Mutex<Store>,
    board: &mut dyn Board,
    keys: &mut dyn Keys,
    wait: Duration,
) -> Copied {
    let snapshot = board.snapshot();
    if snapshot == Snapshot::Unsupported {
        return Copied {
            found: Found::Empty(Gap::BusyClipboard),
            restored: true,
        };
    }
    store.lock_or_recover().selection_claim.hold(Instant::now());
    let _release = Release(store);
    let before = board.counter();
    let before_text = board.text();
    keys.copy();

    let deadline = Instant::now() + wait;
    let mut copied = None;
    let mut changed = false;
    loop {
        let moved = match (before, board.counter()) {
            (Some(b), Some(a)) => a != b,
            _ => false,
        };
        let text = board.text();
        // Without a counter, a copy is told by the text changing.
        changed = changed || moved || (before.is_none() && text != before_text);
        if changed && text.as_deref().is_some_and(|t| !t.is_empty()) {
            copied = text.map(|t| (t, board.marks()));
            break;
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(POLL);
    }

    // The copy is ClipCraft's own, whatever the watcher read of it.
    if let Some((text, _)) = &copied {
        claim(store, hash_text(text));
    }
    let mut restored = true;
    if changed {
        if let Snapshot::Text { text, .. } = &snapshot {
            claim(store, hash_text(text));
        }
        restored = board.restore(&snapshot);
        if restored && let Snapshot::Text { text, .. } = &snapshot {
            claim(store, hash_text(text));
        }
    }
    let found = match copied {
        Some((_, marks)) if marks.confidential || marks.transient => {
            Found::Empty(Gap::Confidential)
        }
        Some((text, _)) => Found::Text(text),
        None => Found::Empty(Gap::Nothing),
    };
    Copied { found, restored }
}

/// Mark `hash` as seen, and as ClipCraft's own.
fn claim(store: &Mutex<Store>, hash: u64) {
    let mut s = store.lock_or_recover();
    s.last_seen = hash;
    s.selection_claim.note(hash, Instant::now());
}

/// Ends the watcher's hold when the fallback is over, however it ends.
struct Release<'a>(&'a Mutex<Store>);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.lock_or_recover().selection_claim.release();
    }
}

// ------------------------------------------------------------------ the real system

/// The real clipboard, through its own `arboard` handle (the window's is on another thread).
struct SystemBoard(arboard::Clipboard);

impl Board for SystemBoard {
    fn snapshot(&mut self) -> Snapshot {
        // Files and pictures first: they often come with a text as well (a copied file's name,
        // a picture's address), and putting back only that text would lose them.
        let files = self.0.get().file_list().is_ok_and(|l| !l.is_empty());
        if files || self.0.get_image().is_ok() {
            return Snapshot::Unsupported;
        }
        match self.0.get_text() {
            Ok(text) if !text.is_empty() => {
                let rich = crate::clip_rich::read(&mut self.0, crate::clip_rich::generation());
                Snapshot::Text { text, rich }
            }
            Ok(_) | Err(arboard::Error::ContentNotAvailable) => Snapshot::Empty,
            Err(_) => Snapshot::Unsupported,
        }
    }

    fn counter(&mut self) -> Option<u64> {
        crate::clip_rich::generation()
    }

    fn text(&mut self) -> Option<String> {
        self.0.get_text().ok()
    }

    fn marks(&mut self) -> crate::platform::Marks {
        crate::platform::clipboard_marks()
    }

    fn restore(&mut self, snapshot: &Snapshot) -> bool {
        match snapshot {
            Snapshot::Text { text, rich } => {
                rich.as_ref()
                    .is_some_and(|r| crate::clip_rich::write(&mut self.0, text, r))
                    || self.0.set_text(text.clone()).is_ok()
            }
            Snapshot::Empty => self.0.clear().is_ok(),
            Snapshot::Unsupported => true,
        }
    }
}

/// The copy key, sent the way the paste key is.
struct SystemKeys;

impl Keys for SystemKeys {
    fn copy(&mut self) {
        crate::monitor::press_copy();
    }
}

/// What the app uses: the platform's reading and the real clipboard.
struct Real;

impl System for Real {
    fn read(&mut self, target: Option<&FrontTarget>) -> SelectionRead {
        crate::platform::read_selected_text(target)
    }

    fn copy_selection(&mut self, store: &Mutex<Store>) -> Copied {
        let Ok(cb) = arboard::Clipboard::new() else {
            return Copied {
                found: Found::Empty(Gap::Nothing),
                restored: true,
            };
        };
        // The other app needs a moment to be in front again.
        std::thread::sleep(FOCUS_WAIT);
        copy_selection(store, &mut SystemBoard(cb), &mut SystemKeys, COPY_WAIT)
    }
}

/// A `--screenshot` run (and a test with no fake) reads nothing from the computer.
struct Silent;

impl System for Silent {
    fn read(&mut self, _: Option<&FrontTarget>) -> SelectionRead {
        SelectionRead::Nothing
    }

    fn copy_selection(&mut self, _: &Mutex<Store>) -> Copied {
        Copied {
            found: Found::Empty(Gap::Nothing),
            restored: true,
        }
    }
}

// ------------------------------------------------------------------ in the app

/// What goes on once `{selection}` is known.
pub(crate) enum Then {
    One {
        /// The snippet, for the history item that points to it (#373).
        id: u64,
        content: String,
        paste: bool,
        answers: Option<Vec<(String, String)>>,
        /// The paste may be kept in the history (#373).
        keep: bool,
    },
    Joined {
        ids: Vec<u64>,
        how: How,
        transform: Option<clipcraft_text::transform::Transform>,
        answers: Option<Vec<(String, String)>>,
    },
    /// Several History items pasted together, some linked to snippets (#386).
    ClipsJoined {
        ids: Vec<u64>,
        how: How,
        transform: Option<clipcraft_text::transform::Transform>,
        answers: Option<Vec<(String, String)>>,
    },
    /// The linked item of the paste queue whose turn it is (#386).
    Queue {
        id: u64,
        content: String,
        answers: Option<Vec<(String, String)>>,
    },
}

/// A reading in progress.
pub(crate) struct Job {
    rx: Receiver<Msg>,
    then: Then,
    /// The window was hidden for the fallback.
    hid: bool,
    /// Pasting (not only copying): decides whether the window comes back if it was hidden.
    paste: bool,
    deadline: Instant,
}

enum Msg {
    Read(Step),
    Copied(Copied),
}

/// How long the accessibility reading is waited for, before `{selection}` is left empty.
const READ_WAIT: Duration = Duration::from_secs(3);

type Factory = Arc<dyn Fn() -> Box<dyn System> + Send + Sync>;

/// The reading of `{selection}` that is in progress, if one is.
#[derive(Default)]
pub(crate) struct Pending {
    job: Option<Job>,
    /// A fake system (tests).
    fake: Option<Factory>,
    /// The reasons given for an empty `{selection}` (tests).
    #[cfg(test)]
    pub(crate) told: Vec<Gap>,
}

impl Pending {
    #[cfg(test)]
    pub(crate) fn use_fake(&mut self, make: impl Fn() -> Box<dyn System> + Send + Sync + 'static) {
        self.fake = Some(Arc::new(make));
    }

    pub(crate) fn busy(&self) -> bool {
        self.job.is_some()
    }
}

impl ShelfApp {
    fn selection_system(&self) -> Box<dyn System> {
        match &self.clipboard.selection.fake {
            Some(make) => make(),
            None if self.screenshot.is_some() => Box::new(Silent),
            None => Box::new(Real),
        }
    }

    /// Read the selection of the app that was in front, then go on with `then`. False when it
    /// is not read at all (practice mode), and the snippet is filled without it.
    pub(crate) fn start_selection(&mut self, ctx: &egui::Context, then: Then, paste: bool) -> bool {
        if self.practising() {
            return false;
        }
        if self.clipboard.selection.busy() {
            // One reading at a time: the second request is the same key pressed twice.
            return true;
        }
        let real = self.clipboard.selection.fake.is_none() && self.screenshot.is_none();
        if real {
            // A snippet's own shortcut works with ClipCraft's window hidden: the app in front
            // now is the one to read, even if the watcher has not looked since the person
            // switched to it. With ClipCraft in front this keeps the app remembered before it.
            crate::platform::note_front();
        }
        let target = if real {
            crate::platform::selection_target(
                cfg!(target_os = "linux"),
                crate::platform::frontmost_target,
                crate::platform::remembered_front(),
            )
        } else {
            crate::platform::remembered_front()
        };
        let (excluded, copy_allowed) = {
            let s = self.store.lock_or_recover();
            (
                is_excluded(&s, target.as_ref()),
                // A `--screenshot` run never steps aside to press a key.
                s.settings.snippet_selection_copy
                    && (real || self.clipboard.selection.fake.is_some()),
            )
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let mut system = self.selection_system();
        let repaint = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("selection".into())
            .spawn(move || {
                let step = plan(excluded, copy_allowed, target.as_ref(), &mut *system);
                let _ = tx.send(Msg::Read(step));
                repaint.request_repaint();
            });
        if spawned.is_err() {
            return false;
        }
        self.clipboard.selection.job = Some(Job {
            rx,
            then,
            hid: false,
            paste,
            deadline: Instant::now() + READ_WAIT,
        });
        ctx.request_repaint_after(Duration::from_millis(50));
        true
    }

    /// Pick up the reading's result, once per frame.
    pub(crate) fn poll_selection(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.clipboard.selection.job else {
            return;
        };
        match job.rx.try_recv() {
            Ok(Msg::Read(Step::Done(found))) => self.finish_selection(ctx, found, true),
            Ok(Msg::Read(Step::NeedsCopy)) => self.start_copy(ctx),
            Ok(Msg::Copied(c)) => {
                let restored = c.restored;
                self.finish_selection(ctx, c.found, restored);
            }
            Err(TryRecvError::Empty) if Instant::now() < job.deadline => {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Err(_) => self.finish_selection(ctx, Found::Empty(Gap::Nothing), true),
        }
    }

    /// The fallback: step aside so the other app is in front, and let a thread press copy.
    fn start_copy(&mut self, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        let store = self.store.clone();
        let mut system = self.selection_system();
        let repaint = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("selection-copy".into())
            .spawn(move || {
                let done = system.copy_selection(&store);
                let _ = tx.send(Msg::Copied(done));
                repaint.request_repaint();
            });
        if spawned.is_err() {
            self.finish_selection(ctx, Found::Empty(Gap::Nothing), true);
            return;
        }
        self.hide_window(ctx);
        if let Some(job) = &mut self.clipboard.selection.job {
            job.rx = rx;
            job.hid = true;
            job.deadline = Instant::now() + FOCUS_WAIT + COPY_WAIT + READ_WAIT;
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    /// Say why `{selection}` is empty, if it is, and go on with the snippet.
    fn finish_selection(&mut self, ctx: &egui::Context, found: Found, restored: bool) {
        let Some(job) = self.clipboard.selection.job.take() else {
            return;
        };
        if job.hid && !job.paste && self.screenshot.is_none() {
            // Only copying: the window was hidden to reach the other app, so it comes back.
            crate::platform::show(ctx);
        }
        if !restored {
            self.toasts.error(
                ctx,
                crate::i18n::t(
                    "ClipCraft could not put your clipboard back after reading the selection.",
                ),
                None,
            );
        }
        let text = match found {
            Found::Text(t) => Some(t),
            Found::Empty(gap) => {
                #[cfg(test)]
                self.clipboard.selection.told.push(gap);
                self.toasts.info(ctx, gap.message());
                None
            }
        };
        match job.then {
            Then::One {
                id,
                content,
                paste,
                answers,
                keep,
            } => self.use_snippet_filled(
                ctx,
                id,
                &content,
                paste,
                answers.as_deref(),
                keep,
                text.as_deref(),
            ),
            Then::Joined {
                ids,
                how,
                transform,
                answers,
            } => self.use_snippets_joined_filled(
                ctx,
                &ids,
                how,
                transform,
                answers.as_deref(),
                text.as_deref(),
            ),
            Then::ClipsJoined {
                ids,
                how,
                transform,
                answers,
            } => self.use_clips_joined_filled(
                ctx,
                &ids,
                how,
                transform,
                answers.as_deref(),
                text.as_deref(),
            ),
            Then::Queue {
                id,
                content,
                answers,
            } => self.queue_expanded(ctx, id, &content, answers.as_deref(), text.as_deref()),
        }
    }
}

#[cfg(test)]
mod tests;
