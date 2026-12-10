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
    /// macOS: Accessibility is not allowed for ClipCraft.
    NoPermission,
    /// Linux: the app in front can't be told (Wayland, or no window information), so it can't
    /// be checked against Exclusions and the selection is not read (#387).
    UnknownApp,
    /// The clipboard holds a picture or files, which ClipCraft could not put back after a
    /// copy, so the fallback did not press the key.
    BusyClipboard,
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
            Gap::NoPermission => t(
                "ClipCraft needs the Accessibility permission to read the selection, so {selection} is empty.",
            )
            .to_string(),
            Gap::UnknownApp => t(
                "ClipCraft can't tell which app is in front on this system, so it can't check Exclusions and did not read the selection. {selection} is empty.",
            )
            .to_string(),
            Gap::BusyClipboard => t(
                "The clipboard holds a picture or files, so ClipCraft did not press copy to read the selection. {selection} is empty.",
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

/// The accessibility step. An excluded app is never asked.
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
mod tests {
    use super::*;
    use crate::platform::Marks;
    use crate::store::AppRef;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn target(id: &str) -> FrontTarget {
        FrontTarget {
            app: AppRef {
                name: id.to_string(),
                id: id.to_string(),
                path: String::new(),
            },
            handle: 7,
        }
    }

    /// A system whose reading is fixed, and that counts how often it was asked.
    struct Fake {
        read: SelectionRead,
        asked: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl System for Fake {
        fn read(&mut self, _: Option<&FrontTarget>) -> SelectionRead {
            self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::mem::replace(&mut self.read, SelectionRead::Nothing)
        }
        fn copy_selection(&mut self, _: &Mutex<Store>) -> Copied {
            Copied {
                found: Found::Empty(Gap::Nothing),
                restored: true,
            }
        }
    }

    fn step(read: SelectionRead, excluded: bool, copy: bool) -> (Step, usize) {
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut f = Fake {
            read,
            asked: asked.clone(),
        };
        let t = target("app");
        let got = plan(excluded, copy, Some(&t), &mut f);
        (got, asked.load(std::sync::atomic::Ordering::SeqCst))
    }

    #[test]
    fn an_excluded_app_is_never_asked_and_gives_an_empty_result() {
        let (got, asked) = step(SelectionRead::Text("secret".into()), true, true);
        assert_eq!(got, Step::Done(Found::Empty(Gap::Excluded)));
        assert_eq!(
            asked, 0,
            "the selection of an excluded app is not even read"
        );
    }

    #[test]
    fn the_accessibility_step_gives_the_text_or_says_why_not() {
        let text = |t: &str| step(SelectionRead::Text(t.into()), false, false).0;
        assert_eq!(text("abc"), Step::Done(Found::Text("abc".into())));
        assert_eq!(
            step(SelectionRead::Secure, false, true).0,
            Step::Done(Found::Empty(Gap::Confidential)),
            "a password field is never read, not even by the fallback"
        );
        assert_eq!(
            step(SelectionRead::NoPermission, false, true).0,
            Step::Done(Found::Empty(Gap::NoPermission))
        );
        assert_eq!(
            step(SelectionRead::Nothing, false, false).0,
            Step::Done(Found::Empty(Gap::Nothing)),
            "the fallback is off by default"
        );
        assert_eq!(step(SelectionRead::Nothing, false, true).0, Step::NeedsCopy);
        // With text found, the key is never pressed.
        assert_eq!(
            step(SelectionRead::Text("x".into()), false, true).0,
            Step::Done(Found::Text("x".into()))
        );
    }

    /// #387 (review of 0.16.0): on Linux the app checked against Exclusions is the one in front
    /// when the snippet is chosen, looked up then; when that lookup fails there is no app, and
    /// the app remembered from earlier is not used in its place. Elsewhere the remembered app is
    /// the one, and the fresh lookup is not made.
    #[test]
    fn linux_uses_a_fresh_front_app_and_never_a_stale_one() {
        use crate::platform::selection_target;
        let old = target("old");
        let now = target("now");
        // Linux, the lookup works: the app in front now, whatever was remembered.
        assert_eq!(
            selection_target(true, || Some(now.clone()), Some(old.clone())),
            Some(now.clone())
        );
        // Linux, the lookup fails: no app (the reading then says the app is unknown).
        assert_eq!(selection_target(true, || None, Some(old.clone())), None);
        // Other systems: the remembered app, with no lookup.
        let looked = std::cell::Cell::new(false);
        let got = selection_target(
            false,
            || {
                looked.set(true);
                Some(now.clone())
            },
            Some(old.clone()),
        );
        assert_eq!(got, Some(old.clone()));
        assert!(!looked.get());
        // ClipCraft itself in front (its pop-up): the app before it is the one meant.
        let mut own = target("own");
        own.app.name = "ClipCraft".into();
        assert_eq!(
            selection_target(true, || Some(own.clone()), Some(old.clone())),
            Some(old)
        );
        // And what an unknown app comes to: nothing is read.
        assert_eq!(
            crate::platform::primary_selection_read(None, || Some("x".into())),
            SelectionRead::UnknownApp
        );
    }

    /// #387: the PRIMARY selection belongs to the system, so on Linux it is read only for an app
    /// that is known and was checked against Exclusions; an unknown app gives its own gap.
    #[test]
    fn the_primary_selection_is_read_only_for_a_known_app() {
        use crate::platform::primary_selection_read as read;
        let asked = std::cell::Cell::new(false);
        let unknown = read(None, || {
            asked.set(true);
            Some("secret".into())
        });
        assert_eq!(unknown, SelectionRead::UnknownApp);
        assert!(!asked.get(), "the selection is not even read");
        let t = target("app");
        assert_eq!(
            read(Some(&t), || Some("abc".into())),
            SelectionRead::Text("abc".into())
        );
        assert_eq!(
            read(Some(&t), || Some(String::new())),
            SelectionRead::Nothing
        );
        assert_eq!(read(Some(&t), || None), SelectionRead::Nothing);

        // What each case comes to, with the Exclusions check in front of it.
        let mut s = Store::empty(None);
        s.settings.excluded_apps.push(t.app.clone());
        let run = |target: Option<&FrontTarget>| {
            let mut f = Fake {
                read: read(target, || Some("text".into())),
                asked: Arc::default(),
            };
            plan(is_excluded(&s, target), true, target, &mut f)
        };
        assert_eq!(run(Some(&t)), Step::Done(Found::Empty(Gap::Excluded)));
        assert_eq!(run(None), Step::Done(Found::Empty(Gap::UnknownApp)));
        assert_eq!(
            run(Some(&target("other"))),
            Step::Done(Found::Text("text".into()))
        );
        assert!(!Gap::UnknownApp.message().is_empty());
    }

    #[test]
    fn exclusions_follow_the_rules_of_a_copy() {
        let mut s = Store::empty(None);
        let t = target("com.bank.app");
        assert!(!is_excluded(&s, Some(&t)));
        s.settings.excluded_apps.push(t.app.clone());
        assert!(is_excluded(&s, Some(&t)));
        assert!(!is_excluded(&s, Some(&target("other"))));
        // "Ignore all apps except the listed ones": an unlisted or unknown app is excluded.
        s.settings.exclude_all_except = true;
        assert!(!is_excluded(&s, Some(&t)));
        assert!(is_excluded(&s, Some(&target("other"))));
        assert!(is_excluded(&s, None));
    }

    // ---------------------------------------------------------------- the fallback

    type Landed = Box<dyn FnMut(&str)>;

    /// A clipboard and a copy key in one, sharing what is on the clipboard.
    struct Rig {
        text: Rc<RefCell<Option<String>>>,
        counter: Rc<RefCell<u64>>,
        /// What the app in front copies when the key is pressed (None: it copies nothing).
        selected: Option<String>,
        marks: Marks,
        snapshot: Snapshot,
        restore_ok: bool,
        pressed: u32,
        restored: Vec<Snapshot>,
        /// A watcher pass that read the clipboard just before the store's lock is taken: it
        /// is called with every text that lands on the clipboard.
        on_landed: Option<Landed>,
    }

    impl Rig {
        fn new(clipboard: Option<&str>, selected: Option<&str>) -> Self {
            Rig {
                text: Rc::new(RefCell::new(clipboard.map(str::to_string))),
                counter: Rc::new(RefCell::new(1)),
                selected: selected.map(str::to_string),
                marks: Marks::default(),
                snapshot: match clipboard {
                    Some(t) => Snapshot::Text {
                        text: t.to_string(),
                        rich: None,
                    },
                    None => Snapshot::Empty,
                },
                restore_ok: true,
                pressed: 0,
                restored: Vec::new(),
                on_landed: None,
            }
        }

        fn land(&mut self, text: Option<String>) {
            *self.text.borrow_mut() = text.clone();
            *self.counter.borrow_mut() += 1;
            if let (Some(t), Some(f)) = (text, self.on_landed.as_mut()) {
                f(&t);
            }
        }
    }

    struct RigBoard<'a>(&'a RefCell<Rig>);
    struct RigKeys<'a>(&'a RefCell<Rig>);

    impl Board for RigBoard<'_> {
        fn snapshot(&mut self) -> Snapshot {
            self.0.borrow().snapshot.clone()
        }
        fn counter(&mut self) -> Option<u64> {
            Some(*self.0.borrow().counter.borrow())
        }
        fn text(&mut self) -> Option<String> {
            self.0.borrow().text.borrow().clone()
        }
        fn marks(&mut self) -> Marks {
            self.0.borrow().marks.clone()
        }
        fn restore(&mut self, snapshot: &Snapshot) -> bool {
            let mut rig = self.0.borrow_mut();
            rig.restored.push(snapshot.clone());
            if !rig.restore_ok {
                return false;
            }
            let text = match snapshot {
                Snapshot::Text { text, .. } => Some(text.clone()),
                _ => None,
            };
            rig.land(text);
            true
        }
    }

    impl Keys for RigKeys<'_> {
        fn copy(&mut self) {
            let mut rig = self.0.borrow_mut();
            rig.pressed += 1;
            if let Some(t) = rig.selected.clone() {
                rig.land(Some(t));
            }
        }
    }

    fn run(rig: Rig) -> (Copied, Rig, Arc<Mutex<Store>>) {
        let store = Arc::new(Mutex::new(Store::empty(None)));
        let rig = RefCell::new(rig);
        let got = copy_selection(
            &store,
            &mut RigBoard(&rig),
            &mut RigKeys(&rig),
            Duration::from_millis(60),
        );
        (got, rig.into_inner(), store)
    }

    #[test]
    fn the_fallback_reads_the_copy_and_puts_the_clipboard_back() {
        let (got, rig, store) = run(Rig::new(Some("my clipboard"), Some("the selection")));
        assert_eq!(got.found, Found::Text("the selection".into()));
        assert!(got.restored);
        assert_eq!(rig.pressed, 1);
        assert_eq!(rig.text.borrow().as_deref(), Some("my clipboard"));
        assert_eq!(
            rig.restored,
            vec![Snapshot::Text {
                text: "my clipboard".into(),
                rich: None
            }]
        );
        let s = store.lock_or_recover();
        assert_eq!(s.last_seen, hash_text("my clipboard"));
        assert!(
            !s.selection_claim.covers(hash_text("other"), Instant::now()),
            "the hold ends with the fallback"
        );
    }

    #[test]
    fn an_empty_clipboard_is_left_empty_and_formatting_is_put_back() {
        let (got, rig, _) = run(Rig::new(None, Some("x")));
        assert_eq!(got.found, Found::Text("x".into()));
        assert_eq!(rig.restored, vec![Snapshot::Empty]);
        assert_eq!(*rig.text.borrow(), None);

        let rich = clipcraft_model::Rich::new(Some("<b>a</b>".into()), None);
        let mut r = Rig::new(Some("a"), Some("sel"));
        r.snapshot = Snapshot::Text {
            text: "a".into(),
            rich: rich.clone(),
        };
        let (_, rig, _) = run(r);
        assert_eq!(
            rig.restored,
            vec![Snapshot::Text {
                text: "a".into(),
                rich
            }],
            "what the snapshot held, formatting included, is what is restored"
        );
    }

    #[test]
    fn nothing_selected_changes_nothing() {
        let (got, rig, _) = run(Rig::new(Some("keep"), None));
        assert_eq!(got.found, Found::Empty(Gap::Nothing));
        assert!(got.restored);
        assert!(
            rig.restored.is_empty(),
            "an untouched clipboard is not rewritten"
        );
        assert_eq!(rig.text.borrow().as_deref(), Some("keep"));
    }

    #[test]
    fn a_picture_or_files_on_the_clipboard_stop_the_fallback_before_any_key() {
        let mut r = Rig::new(Some("x"), Some("sel"));
        r.snapshot = Snapshot::Unsupported;
        let (got, rig, _) = run(r);
        assert_eq!(got.found, Found::Empty(Gap::BusyClipboard));
        assert_eq!(rig.pressed, 0);
        assert!(rig.restored.is_empty());
    }

    #[test]
    fn a_copy_marked_confidential_is_dropped_and_the_clipboard_still_restored() {
        let mut r = Rig::new(Some("mine"), Some("hunter2"));
        r.marks.confidential = true;
        let (got, rig, _) = run(r);
        assert_eq!(got.found, Found::Empty(Gap::Confidential));
        assert_eq!(rig.text.borrow().as_deref(), Some("mine"));
        let mut r = Rig::new(Some("mine"), Some("otp"));
        r.marks.transient = true;
        assert_eq!(run(r).0.found, Found::Empty(Gap::Confidential));
    }

    #[test]
    fn a_clipboard_that_cannot_be_restored_is_reported() {
        let mut r = Rig::new(Some("mine"), Some("sel"));
        r.restore_ok = false;
        let (got, _, _) = run(r);
        assert_eq!(got.found, Found::Text("sel".into()));
        assert!(!got.restored);
    }

    #[test]
    fn the_watcher_saves_neither_the_temporary_copy_nor_the_restored_clipboard() {
        use crate::monitor::record_text;
        let store = Arc::new(Mutex::new(Store::empty(None)));
        let rig = RefCell::new(Rig::new(Some("my clipboard"), Some("the selection")));
        // Every text that lands is also read by a watcher pass that took `last_seen` before
        // it, and records it unless the store says it is ClipCraft's own.
        let seen_by_watcher = Rc::new(RefCell::new(Vec::<String>::new()));
        {
            let store = store.clone();
            let log = seen_by_watcher.clone();
            rig.borrow_mut().on_landed = Some(Box::new(move |t| {
                log.borrow_mut().push(t.to_string());
                let mut s = store.lock_or_recover();
                record_text(
                    &mut s,
                    t.to_string(),
                    None,
                    &Marks::default(),
                    None,
                    None,
                    false,
                    false,
                );
            }));
        }
        let got = copy_selection(
            &store,
            &mut RigBoard(&rig),
            &mut RigKeys(&rig),
            Duration::from_millis(60),
        );
        assert_eq!(got.found, Found::Text("the selection".into()));
        assert_eq!(
            *seen_by_watcher.borrow(),
            vec!["the selection".to_string(), "my clipboard".to_string()],
            "the watcher did see both copies land"
        );
        assert!(
            store.lock_or_recover().clips.is_empty(),
            "and saved neither of them"
        );
        // A pass that reads the restored clipboard later, after the hold ended, is ClipCraft's
        // own copy still (the last seen hash), and so is a late read of the temporary one.
        let mut s = store.lock_or_recover();
        assert!(!record_text(
            &mut s,
            "my clipboard".into(),
            None,
            &Marks::default(),
            None,
            None,
            false,
            false
        ));
        assert!(!record_text(
            &mut s,
            "the selection".into(),
            None,
            &Marks::default(),
            None,
            None,
            false,
            false
        ));
        assert!(s.clips.is_empty());
    }

    #[test]
    fn a_real_copy_after_the_claim_runs_out_is_saved() {
        use crate::monitor::record_text;
        let mut s = Store::empty(None);
        let t0 = Instant::now();
        s.selection_claim.note(hash_text("the selection"), t0);
        assert!(s.selection_claim.covers(hash_text("the selection"), t0));
        let later = t0 + KEEP + Duration::from_millis(1);
        assert!(
            !s.selection_claim.covers(hash_text("the selection"), later),
            "the same text copied by the person later is theirs"
        );
        // The hold has a deadline of its own, so a dead thread cannot silence the watcher.
        s.selection_claim.hold(t0);
        assert!(s.selection_claim.covers(1, t0));
        assert!(
            !s.selection_claim
                .covers(1, t0 + HOLD_MAX + Duration::from_millis(1))
        );
        s.selection_claim = Claim::default();
        assert!(record_text(
            &mut s,
            "copied by me".into(),
            None,
            &Marks::default(),
            None,
            None,
            false,
            false
        ));
        assert_eq!(s.clips.len(), 1);
    }

    // ---------------------------------------------------------------- in the app

    use crate::app::tests::test_app;

    /// A fake system reading `read`, whose fallback finds `copied`. Each stage (the reading,
    /// then the fallback) asks for a system of its own.
    fn fake(
        read: fn() -> SelectionRead,
        copied: Copied,
    ) -> impl Fn() -> Box<dyn System> + Send + Sync {
        struct F(fn() -> SelectionRead, Copied);
        impl System for F {
            fn read(&mut self, _: Option<&FrontTarget>) -> SelectionRead {
                (self.0)()
            }
            fn copy_selection(&mut self, _: &Mutex<Store>) -> Copied {
                self.1.clone()
            }
        }
        move || Box::new(F(read, copied.clone()))
    }

    fn settle(app: &mut ShelfApp, ctx: &egui::Context) {
        let end = Instant::now() + Duration::from_secs(5);
        while app.clipboard.selection.busy() && Instant::now() < end {
            app.poll_selection(ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.clipboard.selection.busy(), "the reading finished");
    }

    fn app_with(
        content: &str,
        system: impl Fn() -> Box<dyn System> + Send + Sync + 'static,
    ) -> (egui::Context, ShelfApp, u64) {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.clipboard.selection.use_fake(system);
        let id = app
            .store
            .lock_or_recover()
            .add_text_snippet(None, "S", content);
        (ctx, app, id)
    }

    #[test]
    fn a_snippet_is_filled_with_the_selection_and_the_cursor_still_works() {
        let (ctx, mut app, id) = app_with(
            "> {selection}{cursor} <",
            fake(
                || SelectionRead::Text("quoted".into()),
                Copied {
                    found: Found::Empty(Gap::Nothing),
                    restored: true,
                },
            ),
        );
        app.use_snippet_id(&ctx, id, false);
        settle(&mut app, &ctx);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("> quoted <"));
    }

    #[test]
    fn nothing_selected_fills_nothing_and_says_so() {
        let (ctx, mut app, id) = app_with(
            "[{selection}]",
            fake(
                || SelectionRead::Nothing,
                Copied {
                    found: Found::Empty(Gap::Nothing),
                    restored: true,
                },
            ),
        );
        app.use_snippet_id(&ctx, id, false);
        settle(&mut app, &ctx);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("[]"));
        assert_eq!(
            app.clipboard.selection.told,
            vec![Gap::Nothing],
            "a message says nothing was found"
        );
    }

    #[test]
    fn a_snippet_without_selection_never_reads_it() {
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let a = asked.clone();
        let (ctx, mut app, id) = app_with("plain {clipboard}", move || {
            a.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Box::new(Silent)
        });
        app.use_snippet_id(&ctx, id, false);
        assert!(!app.clipboard.selection.busy());
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("plain "));
    }

    #[test]
    fn the_fallback_runs_only_when_the_setting_is_on() {
        let found = Copied {
            found: Found::Text("copied".into()),
            restored: true,
        };
        let (ctx, mut app, id) = app_with(
            "<{selection}>",
            fake(|| SelectionRead::Nothing, found.clone()),
        );
        assert!(!app.store.lock_or_recover().settings.snippet_selection_copy);
        app.use_snippet_id(&ctx, id, false);
        settle(&mut app, &ctx);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("<>"));

        let (ctx, mut app, id) = app_with("<{selection}>", fake(|| SelectionRead::Nothing, found));
        app.store.lock_or_recover().settings.snippet_selection_copy = true;
        app.use_snippet_id(&ctx, id, false);
        settle(&mut app, &ctx);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("<copied>"));
    }

    /// #373 with #375: the history keeps the paste with the selection it was filled with, and
    /// using that item later acts as the snippet, so the selection is read again then.
    #[test]
    fn a_kept_paste_holds_its_text_and_using_it_reads_the_selection_again() {
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let r = reads.clone();
        let (ctx, mut app, id) = app_with("<{selection}>", move || {
            let n = r.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let text = if n == 0 { "first" } else { "second" };
            Box::new(Fixed(SelectionRead::Text(text.into())))
        });
        app.store.lock_or_recover().clips.clear();
        app.use_snippet_id(&ctx, id, false);
        settle(&mut app, &ctx);
        let item = {
            let s = app.store.lock_or_recover();
            assert_eq!(s.clips.len(), 1, "one item for the paste");
            assert_eq!(s.clips[0].text(), Some("<first>"));
            assert_eq!(
                s.clips[0].snippet.map(clipcraft_model::SnippetRef::id),
                Some(id)
            );
            s.clips[0].id
        };
        app.pick(&ctx, crate::app::Pick::Clip(item), How::CopyOnly);
        settle(&mut app, &ctx);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("<second>"));
        assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 2);
        // As with `{ask:...}` answers, the new filling is an item of its own, on top.
        let s = app.store.lock_or_recover();
        let texts: Vec<_> = s.clips.iter().map(|c| c.text()).collect();
        assert_eq!(texts, vec![Some("<second>"), Some("<first>")]);
    }

    /// A system whose reading is always the same.
    struct Fixed(SelectionRead);

    impl System for Fixed {
        fn read(&mut self, _: Option<&FrontTarget>) -> SelectionRead {
            std::mem::replace(&mut self.0, SelectionRead::Nothing)
        }
        fn copy_selection(&mut self, _: &Mutex<Store>) -> Copied {
            Copied {
                found: Found::Empty(Gap::Nothing),
                restored: true,
            }
        }
    }

    #[test]
    fn joined_snippets_share_one_selection() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.clipboard.selection.use_fake(fake(
            || SelectionRead::Text("S".into()),
            Copied {
                found: Found::Empty(Gap::Nothing),
                restored: true,
            },
        ));
        let ids: Vec<u64> = {
            let mut s = app.store.lock_or_recover();
            ["a {selection}", "b {selection}"]
                .iter()
                .map(|c| s.add_text_snippet(None, "S", c))
                .collect()
        };
        app.use_snippets_joined(&ctx, &ids, How::CopyOnly);
        settle(&mut app, &ctx);
        let text = app.clipboard.last_text.clone().unwrap_or_default();
        // No text in the message: the clipboard passes through the secrets path in other tests.
        assert!(text.contains("a S") && text.contains("b S"));
    }
}
