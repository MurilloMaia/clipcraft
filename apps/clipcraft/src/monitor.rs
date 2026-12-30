//! Background clipboard watcher: notices new copies (text and pictures), and
//! removes expiring sensitive items even while the window is hidden.
//!
//! The system clipboard (`arboard`, `platform::clipboard_marks`) is only read or cleared with
//! the store unlocked (#126): each pass reads what it needs from the store, lets go, talks to
//! the clipboard, then locks again to record what it found. Saving goes to the save thread.

use crate::store::{AppRef, Store, hash_files, hash_image, hash_text, now_secs};
use crate::sync::LockExt;
use eframe::egui;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Start the watcher thread. An error means the system would not give us a thread: the caller
/// says so (`App::clipboard_watcher_failed`), and the app runs without watching.
pub fn spawn(store: Arc<Mutex<Store>>, ctx: egui::Context) -> std::io::Result<()> {
    spawn_with(
        std::thread::Builder::new().name("clipboard-watch".into()),
        store,
        ctx,
    )
}

fn spawn_with(
    builder: std::thread::Builder,
    store: Arc<Mutex<Store>>,
    ctx: egui::Context,
) -> std::io::Result<()> {
    builder
        .spawn(move || {
            let cb = match arboard::Clipboard::new() {
                Ok(cb) => cb,
                Err(e) => {
                    eprintln!("clipboard unavailable: {e}");
                    return;
                }
            };
            let mut w = Watcher {
                store,
                ctx,
                cb,
                first: true,
                prev_front: None,
                gate: Gate::default(),
                shots: crate::screen_capture::Tracker::default(),
            };
            loop {
                if !w.first {
                    std::thread::sleep(Duration::from_millis(500));
                }
                // A panic in one pass (say, an odd payload) must not end the watcher: the store
                // lock recovers from it (`sync::LockExt`), and the next pass goes on.
                let pass = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.pass()));
                if pass.is_err() {
                    eprintln!("the clipboard watcher hit a problem; going on with the next copy");
                    w.first = false;
                    w.gate = Gate::default();
                }
            }
        })
        .map(|_| ())
}

struct Watcher {
    store: Arc<Mutex<Store>>,
    ctx: egui::Context,
    cb: arboard::Clipboard,
    /// Whatever is on the clipboard at start-up counts as already seen.
    first: bool,
    /// The app that was in front on the previous check (in case you switch right after copying).
    prev_front: Option<AppRef>,
    /// When the clipboard need not be read again (#346).
    gate: Gate,
    /// The screenshot folder, when Settings asks for it to be watched (#427).
    shots: crate::screen_capture::Tracker,
}

impl Watcher {
    fn pass(&mut self) {
        let ctx = &self.ctx;
        let (paused, save_images, save_files, keep_formatting, last_seen, expired) = {
            let mut s = self.store.lock_or_recover();
            let changed = s.expire(now_secs());
            let mut hashes = std::mem::take(&mut s.expired_hashes);
            // Secrets copied to the clipboard are wiped after the temporary time.
            let now = now_secs();
            s.clipboard_wipes.retain(|(h, at)| {
                if now >= *at {
                    hashes.push(*h);
                    false
                } else {
                    true
                }
            });
            if changed {
                ctx.request_repaint();
            }
            // Save here too: the window may be hidden and not drawing. The save thread writes
            // it; a failure is kept in `save_error`, and the window shows it.
            s.save_in_background(now_secs());
            // "Clear history periodically".
            if s.auto_clear_due(now_secs()) {
                ctx.request_repaint();
            }
            // AI tools (#314): the 7-day cleanup of the activity log, and requests nobody answered.
            if s.ai_housekeeping(now_secs()) {
                ctx.request_repaint();
            }
            (
                s.paused,
                s.settings.save_images,
                s.settings.save_files,
                s.settings.keep_formatting,
                s.last_seen,
                hashes,
            )
        };
        // Automatic backups (#328): a pass is the app's tick; this only looks at the clock.
        crate::auto_backup::poll(&self.store, ctx);
        // The store edition cannot ask the system where screenshots go: the person picks.
        #[cfg(feature = "app-store")]
        let folder = || {
            let s = self.store.lock_or_recover();
            let st = &s.settings;
            // A folder picked in the website edition can't be opened here yet (#512).
            if crate::chosen_folders::reachable(
                &st.screenshot_folder,
                &st.screenshot_folder_bookmark,
            ) {
                std::path::PathBuf::from(&st.screenshot_folder)
            } else {
                std::path::PathBuf::new()
            }
        };
        #[cfg(not(feature = "app-store"))]
        let folder = crate::screen_capture::current_folder;
        // Screenshots saved as files (#427): looked at every few seconds, and only when on.
        if self.shots.due(std::time::Instant::now())
            && crate::screen_capture::poll_store(
                &self.store,
                &mut self.shots,
                crate::screen_capture::SUPPORTED,
                folder,
                std::time::SystemTime::now(),
            )
        {
            ctx.request_repaint();
        }
        if !expired.is_empty() {
            // Clear the system clipboard if it still holds an expired secret.
            if let Ok(t) = self.cb.get_text()
                && expired.contains(&hash_text(&t))
            {
                let _ = self.cb.clear();
                self.store.lock_or_recover().last_seen = 0;
                ctx.request_repaint();
            }
        }

        // Which app is in front, to skip excluded apps and to offer recent ones in Settings.
        let target =
            crate::platform::frontmost_target().filter(|t| !crate::platform::is_self(&t.app));
        let front = target.as_ref().map(|t| t.app.clone());
        // Where `{selection}` is read from when ClipCraft's window comes forward (#375).
        if let Some(t) = target {
            crate::platform::remember_front(t);
        }
        if let Some(a) = &front {
            self.store.lock_or_recover().note_recent_app(a);
        }
        let before = self.prev_front.clone();
        if front.is_some() {
            self.prev_front = front.clone();
        }
        let first = std::mem::replace(&mut self.first, false);

        // The clipboard's change counter, taken before anything is read from it: the formatting
        // read after the text is kept only when no other copy landed in between (#327), and
        // while the counter has not moved there is nothing new to read (#346).
        let generation = crate::clip_rich::generation();
        let mut inputs = Inputs {
            paused,
            save_images,
            save_files,
            keep_formatting,
            last_seen,
        };
        if !first
            && self
                .gate
                .can_skip(generation, &inputs, std::time::Instant::now())
        {
            return;
        }
        let settled =
            self.read_clipboard(&inputs, generation, front.as_ref(), before.as_ref(), first);
        // The seen hash the pass itself left behind, not whatever the store holds by now: a
        // change made by the window while the pass ran must still count as a change next time.
        if let Some(seen) = settled {
            inputs.last_seen = seen;
        }
        self.gate.record(
            generation,
            inputs,
            std::time::Instant::now(),
            settled.is_some(),
        );
    }

    /// Read what is on the clipboard and record a new copy. `Some(seen)` when the pass found
    /// something on the clipboard and reached a verdict on it, `seen` being the seen hash it
    /// left (taken under the same lock as the verdict). None when a read failed for a reason
    /// that may pass, or nothing was found: on macOS the change count moves when an app clears
    /// the pasteboard, not when it then writes to it, so an empty read may be the moment in
    /// between, and the next pass must look again even if the counter holds (#346).
    fn read_clipboard(
        &mut self,
        inputs: &Inputs,
        generation: Option<u64>,
        front: Option<&AppRef>,
        before: Option<&AppRef>,
        first: bool,
    ) -> Option<u64> {
        let ctx = &self.ctx;
        let Inputs {
            paused,
            save_images,
            save_files,
            keep_formatting,
            last_seen,
        } = *inputs;
        let mut complete = true;

        // Files copied in a file manager come before the text beside them (Finder also puts the
        // file's name on the clipboard as text), so the copy is one Files item, not a name.
        // Only the list of paths is read: never a file (#221).
        if save_files {
            match self.cb.get().file_list() {
                Ok(list) if !list.is_empty() => {
                    if files_hash(&list) != last_seen {
                        let marks = crate::platform::clipboard_marks();
                        let mut s = self.store.lock_or_recover();
                        if claimed_meanwhile(&s, files_hash(&list)) {
                            return complete.then_some(s.last_seen);
                        }
                        if note_files_copy(&mut s, &list, &marks, front, before, paused, first) {
                            ctx.request_repaint();
                        }
                        return complete.then_some(s.last_seen);
                    }
                    return complete.then_some(last_seen);
                }
                Ok(_) | Err(arboard::Error::ContentNotAvailable) => {}
                Err(_) => complete = false,
            }
        }

        match self.cb.get_text() {
            Ok(text) if !text.is_empty() => {
                if hash_text(&text) != last_seen {
                    let marks = crate::platform::clipboard_marks();
                    // The formatting beside the text (#220), read with the store unlocked, and
                    // not at all for a copy its app marked confidential or short-lived.
                    let rich = if keep_formatting && !marks.confidential && !marks.transient {
                        crate::clip_rich::read(&mut self.cb, generation)
                    } else {
                        None
                    };
                    let mut s = self.store.lock_or_recover();
                    if record_text(&mut s, text, rich, &marks, front, before, paused, first) {
                        ctx.request_repaint();
                    }
                    return complete.then_some(s.last_seen);
                }
                return complete.then_some(last_seen);
            }
            Ok(_) | Err(arboard::Error::ContentNotAvailable) => {}
            Err(_) => complete = false,
        }
        if save_images && let Ok(img) = self.cb.get_image() {
            let h = hash_image(img.width, img.height, &img.bytes);
            if h != last_seen {
                let marks = crate::platform::clipboard_marks();
                let mut s = self.store.lock_or_recover();
                if claimed_meanwhile(&s, h) {
                    return complete.then_some(s.last_seen);
                }
                if note_image_copy(&mut s, img, h, &marks, front, before, paused) {
                    ctx.request_repaint();
                }
                return complete.then_some(s.last_seen);
            }
            return complete.then_some(last_seen);
        }
        None
    }
}

/// How long the clipboard's change counter is trusted: after this, one full read, whatever the
/// counter says. A counter that wrapped onto its old value, or an owner that changed the
/// clipboard without bumping it, then costs a delay, never a lost copy (#346).
const COUNTER_TRUST: Duration = Duration::from_secs(30);

/// What a pass reads from the store besides the clipboard. The same clipboard under other
/// inputs can lead to another verdict (a setting turned on, `last_seen` reset), so the skip
/// below needs them equal too.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Inputs {
    paused: bool,
    save_images: bool,
    save_files: bool,
    keep_formatting: bool,
    last_seen: u64,
}

/// Decides when a pass may skip reading the clipboard (#346): the system's change counter is
/// the same as after the last complete read, nothing else the pass depends on has changed, and
/// that read is not older than [`COUNTER_TRUST`]. Where the system has no counter (Linux), it
/// never skips.
#[derive(Default)]
struct Gate {
    done: Option<(u64, Inputs, std::time::Instant)>,
}

impl Gate {
    fn can_skip(&self, generation: Option<u64>, inputs: &Inputs, now: std::time::Instant) -> bool {
        // Equality, not "newer": the counter may wrap, and is only ever compared for change.
        match (generation, &self.done) {
            (Some(g), Some((dg, di, at))) => {
                g == *dg && inputs == di && now.saturating_duration_since(*at) < COUNTER_TRUST
            }
            _ => false,
        }
    }

    /// Remember a read taken at `generation` (read before the clipboard was touched, so a copy
    /// that landed during the read shows as a change). An incomplete read is not remembered.
    fn record(
        &mut self,
        generation: Option<u64>,
        inputs: Inputs,
        now: std::time::Instant,
        complete: bool,
    ) {
        self.done = generation.filter(|_| complete).map(|g| (g, inputs, now));
    }
}

/// Whether ClipCraft itself put this copy on the clipboard after the pass took its `last_seen`
/// (#374). The pass reads `last_seen` once at its start, with the store unlocked afterwards. A
/// snippet, an item or a secret the window pastes in the middle of the pass marks its own hash
/// as seen before it lands, so the pass, comparing with the value it took earlier, would take
/// ClipCraft's own copy for a new one and save it (a pasted snippet then turned up in the
/// history as plain text). With the store locked, the current mark decides.
///
/// The copies ClipCraft makes to read a selection (#375: the temporary copy of the copy-key
/// fallback, and the clipboard it puts back) are its own too: `selection_claim` knows them.
fn claimed_meanwhile(s: &Store, h: u64) -> bool {
    s.last_seen == h || s.selection_claim.covers(h, std::time::Instant::now())
}

/// The watcher's text path once the store is locked: ClipCraft's own copy that landed during
/// the pass is left alone ([`claimed_meanwhile`]); anything else goes to
/// [`note_text_copy_rich`].
#[allow(
    clippy::too_many_arguments,
    reason = "the watcher's one call: the copy, what came with it and what is known about the moment"
)]
pub(crate) fn record_text(
    s: &mut Store,
    text: String,
    rich: Option<clipcraft_model::Rich>,
    marks: &crate::platform::Marks,
    front: Option<&AppRef>,
    before: Option<&AppRef>,
    paused: bool,
    first: bool,
) -> bool {
    if claimed_meanwhile(s, hash_text(&text)) {
        return false;
    }
    note_text_copy_rich(s, text, rich, marks, front, before, paused, first)
}

/// New text on the clipboard, with the store locked: remember it as seen, note what happened
/// to it (`decide`), and save it unless saving is paused, it is skipped, "Ignore next copy" takes
/// it, or (on the first pass) it is already the newest item. True when the window should look
/// again. Practice mode's tests drive the real store through this, as the watcher does
/// (docs/specs/tours.md §4.4).
#[cfg(test)]
pub(crate) fn note_text_copy(
    s: &mut Store,
    text: String,
    marks: &crate::platform::Marks,
    front: Option<&AppRef>,
    before: Option<&AppRef>,
    paused: bool,
    first: bool,
) -> bool {
    note_text_copy_rich(s, text, None, marks, front, before, paused, first)
}

/// `note_text_copy` for a text that came with formatting (#220). Whether it is kept is the
/// store's rule (`Store::add_text_rich`): never for a hidden or confidential item.
#[allow(
    clippy::too_many_arguments,
    reason = "the watcher's one call: the copy, what came with it and what is known about the moment"
)]
pub(crate) fn note_text_copy_rich(
    s: &mut Store,
    text: String,
    rich: Option<clipcraft_model::Rich>,
    marks: &crate::platform::Marks,
    front: Option<&AppRef>,
    before: Option<&AppRef>,
    paused: bool,
    first: bool,
) -> bool {
    let h = hash_text(&text);
    s.last_seen = h;
    let (skip, confidential) = decide(s, marks, front, before);
    let fresh = !first || s.clips.first().is_none_or(|c| c.hash != h);
    if paused || skip || !fresh {
        // What was on the clipboard when the app started is not a copy to react to.
        if !first {
            s.copy_feedback.note(crate::feedback::Kind::Skipped);
        }
        return false;
    }
    if std::mem::take(&mut s.ignore_next) {
        s.copy_feedback.note(crate::feedback::Kind::Skipped);
    } else {
        s.copy_source = front.cloned();
        let saved = s.add_text_rich(text, confidential, rich);
        s.copy_source = None;
        if !first {
            // A copy already in the history is left as it is and gets no mark; a copy the
            // rules turned away (a pattern, an empty text, "Don't save text") gets the calm one.
            if saved {
                s.copy_feedback.note(crate::feedback::Kind::Saved);
            } else if !s.clips.iter().any(|c| c.hash == h) {
                s.copy_feedback.note(crate::feedback::Kind::Skipped);
            }
        }
    }
    true
}

/// The seen-hash of a copy of files: the hash of the item `Store::add_files` makes of it (so a
/// paste from the history, which marks that hash as seen, is not taken for a new copy), or,
/// for a copy that is not kept (a path that isn't text, a relative one), of the paths as
/// written, lossily: it is noticed once, not on every pass.
pub(crate) fn files_hash(list: &[std::path::PathBuf]) -> u64 {
    let paths: Vec<String> = list
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    hash_files(&clipcraft_model::files::clean(paths.clone()).unwrap_or(paths))
}

/// New files on the clipboard (#221), with the store locked: remember them as seen, note what
/// happened to them (`decide`: an excluded app, a short-lived mark), and keep their paths unless
/// saving is paused, they are skipped, "Ignore next copy" takes them, or (on the first pass)
/// they are already the newest item. A copy that is not a clean list of paths (a path that
/// isn't text, a relative one, too many files) is skipped, not kept in part. True when the
/// window should look again.
pub(crate) fn note_files_copy(
    s: &mut Store,
    list: &[std::path::PathBuf],
    marks: &crate::platform::Marks,
    front: Option<&AppRef>,
    before: Option<&AppRef>,
    paused: bool,
    first: bool,
) -> bool {
    let seen = files_hash(list);
    s.last_seen = seen;
    let (skip, _) = decide(s, marks, front, before);
    let paths: Option<Vec<String>> = list
        .iter()
        .map(|p| p.to_str().map(str::to_string))
        .collect();
    let paths = paths.and_then(clipcraft_model::files::clean);
    let fresh = !first
        || paths
            .as_ref()
            .is_some_and(|p| s.clips.first().is_none_or(|c| c.hash != hash_files(p)));
    if paused || skip || !fresh {
        if !first {
            s.copy_feedback.note(crate::feedback::Kind::Skipped);
        }
        return false;
    }
    if std::mem::take(&mut s.ignore_next) {
        s.copy_feedback.note(crate::feedback::Kind::Skipped);
        return true;
    }
    let Some(paths) = paths else {
        if !first {
            s.copy_feedback.note(crate::feedback::Kind::Skipped);
        }
        return false;
    };
    let h = hash_files(&paths);
    s.copy_source = front.cloned();
    let saved = s.add_files(paths);
    s.copy_source = None;
    if !first {
        if saved {
            s.copy_feedback.note(crate::feedback::Kind::Saved);
        } else if !s.clips.iter().any(|c| c.hash == h) {
            s.copy_feedback.note(crate::feedback::Kind::Skipped);
        }
    }
    true
}

/// A new picture on the clipboard (hash `h`), with the store locked: remember it as seen, note
/// what happened to it (`decide`), and add it unless saving is paused, it is skipped, it is
/// already the newest item, or "Ignore next copy" takes it. A picture its app marked
/// confidential is never written to `images/`: pictures can't be temporary, so it is left out
/// unless "Confidential copies" is set to save them like anything else. True when it was added.
pub(crate) fn note_image_copy(
    s: &mut Store,
    img: arboard::ImageData,
    h: u64,
    marks: &crate::platform::Marks,
    front: Option<&AppRef>,
    before: Option<&AppRef>,
    paused: bool,
) -> bool {
    s.last_seen = h;
    let (mut skip, confidential) = decide(s, marks, front, before);
    if confidential && s.settings.confidential != crate::store::ConfidentialAction::Record {
        skip = true;
        if s.last_copy.reason == "marked confidential" {
            s.last_copy.saved = false;
        }
    }
    if s.clips.first().is_some_and(|c| c.hash == h) {
        return false;
    }
    if paused || skip || std::mem::take(&mut s.ignore_next) {
        s.copy_feedback.note(crate::feedback::Kind::Skipped);
        return false;
    }
    s.copy_source = front.cloned();
    // The picture is written by the next save, off the store lock.
    s.add_image(img.width, img.height, img.bytes.into_owned(), h);
    s.copy_source = None;
    s.copy_feedback.note(crate::feedback::Kind::Saved);
    true
}

/// Should a new copy be skipped? (excluded app, marked short-lived, or from another device)
/// Also notes what happened, for the Exclusions page. Returns (skip, confidential).
fn decide(
    s: &mut Store,
    marks: &crate::platform::Marks,
    front: Option<&AppRef>,
    before: Option<&AppRef>,
) -> (bool, bool) {
    let excluded = s.excluded_copy(front, before, &marks.types);
    let from = front.map(|a| a.name.clone());
    let (skip, reason) = if let Some(app) = &excluded {
        s.last_copy = crate::store::LastCopy {
            app: Some(app.clone()),
            saved: false,
            reason: "excluded app",
            at: crate::store::now_secs(),
        };
        (true, "")
    } else if marks.transient {
        (true, "marked short-lived")
    } else if marks.remote && s.settings.ignore_remote {
        (true, "from another device")
    } else {
        (
            false,
            if marks.confidential {
                "marked confidential"
            } else {
                ""
            },
        )
    };
    if excluded.is_none() {
        s.last_copy = crate::store::LastCopy {
            app: from,
            saved: !skip,
            reason,
            at: crate::store::now_secs(),
        };
    }
    (skip, marks.confidential)
}

/// Press the system "paste" shortcut a moment after our window steps aside. With `back` above
/// 0 (a snippet's `{cursor}`, #225), then press the left arrow that many times, once the
/// other app has taken the text in, so the caret ends up where the `{cursor}` was.
pub fn paste_into_front_app(back: usize) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(350));
        press_paste();
        if back > 0 {
            std::thread::sleep(Duration::from_millis(CARET_WAIT_MS));
            press_left(back);
        }
    });
}

/// How long the other app gets to take in a paste before the caret is moved.
const CARET_WAIT_MS: u64 = 250;

/// macOS: post `n` bare left arrows (no ⌘, no ⇧: a held key must not turn them into a selection
/// or a jump to the start of the line).
#[cfg(all(
    target_os = "macos",
    any(not(feature = "app-store"), feature = "app-store-paste")
))]
fn press_left(n: usize) {
    use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    const KEY_LEFT: u16 = 123; // kVK_LeftArrow
    let Ok(src) = CGEventSource::new(CGEventSourceStateID::CombinedSessionState) else {
        return;
    };
    for _ in 0..n {
        for down in [true, false] {
            if let Ok(ev) = CGEvent::new_keyboard_event(src.clone(), KEY_LEFT, down) {
                ev.set_flags(CGEventFlags::empty());
                ev.post(CGEventTapLocation::HID);
            }
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

#[cfg(not(target_os = "macos"))]
fn press_left(n: usize) {
    use enigo::{Direction, Key, Keyboard, Settings};
    let Ok(mut enigo) = enigo::Enigo::new(&Settings::default()) else {
        return;
    };
    for _ in 0..n {
        let _ = enigo.key(Key::LeftArrow, Direction::Click);
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// Press the system "copy" shortcut in the app in front (⌘C, Ctrl+C), for the fallback that reads
/// a selection (#375). Sent the way the paste key is.
pub fn press_copy() {
    press_command_key(Letter::C);
}

/// The two letters the app presses together with ⌘ or Ctrl.
#[derive(Clone, Copy)]
enum Letter {
    C,
    V,
}

/// macOS: post ⌘+letter straight to the system. Uses the fixed key position of the letter, so it
/// never asks for the keyboard layout (that lookup may only run on the main thread and crashed
/// the app).
#[cfg(all(
    target_os = "macos",
    any(not(feature = "app-store"), feature = "app-store-paste")
))]
fn press_command_key(letter: Letter) {
    use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    const KEY_C: u16 = 8; // kVK_ANSI_C
    const KEY_V: u16 = 9; // kVK_ANSI_V
    let key = match letter {
        Letter::C => KEY_C,
        Letter::V => KEY_V,
    };
    let Ok(src) = CGEventSource::new(CGEventSourceStateID::CombinedSessionState) else {
        return;
    };
    for down in [true, false] {
        if let Ok(ev) = CGEvent::new_keyboard_event(src.clone(), key, down) {
            ev.set_flags(CGEventFlags::CGEventFlagCommand);
            ev.post(CGEventTapLocation::HID);
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(not(target_os = "macos"))]
fn press_command_key(letter: Letter) {
    use enigo::{Direction, Key, Keyboard, Settings};
    let Ok(mut enigo) = enigo::Enigo::new(&Settings::default()) else {
        return;
    };
    let _ = enigo.key(Key::Control, Direction::Press);
    let _ = enigo.key(
        Key::Unicode(match letter {
            Letter::C => 'c',
            Letter::V => 'v',
        }),
        Direction::Click,
    );
    let _ = enigo.key(Key::Control, Direction::Release);
}

/// The store edition that only copies posts no key (`platform::PASTES`): nothing is pressed.
#[cfg(all(feature = "app-store", not(feature = "app-store-paste")))]
fn press_left(_: usize) {}

#[cfg(all(feature = "app-store", not(feature = "app-store-paste")))]
fn press_command_key(_: Letter) {}

fn press_paste() {
    press_command_key(Letter::V);
}

#[cfg(test)]
mod tests;
