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
#[cfg(target_os = "macos")]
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
#[cfg(target_os = "macos")]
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

fn press_paste() {
    press_command_key(Letter::V);
}

#[cfg(test)]
mod spawn_tests {
    use super::spawn_with;
    use crate::store::Store;
    use std::sync::{Arc, Mutex};

    /// A thread the system refuses to start is an error for the caller, not a panic.
    #[test]
    fn a_thread_that_cannot_start_is_an_error() {
        let store = Arc::new(Mutex::new(Store::empty(None)));
        // A stack of this size cannot be reserved on any system.
        let builder = std::thread::Builder::new().stack_size(usize::MAX / 2);
        let result = spawn_with(builder, store, eframe::egui::Context::default());
        assert!(result.is_err());
    }
}

#[cfg(test)]
mod mark_tests {
    use super::note_text_copy;
    use crate::platform::marks_from_types;
    use crate::store::Store;

    fn copy(types: &[&str], data: &[(&str, &[u8])]) -> Store {
        let mut s = Store::empty(None);
        let marks = marks_from_types(types.iter().map(|t| (*t).to_string()).collect(), |t| {
            data.iter().find(|(n, _)| *n == t).map(|(_, d)| d.to_vec())
        });
        note_text_copy(
            &mut s,
            "an ordinary phrase".into(),
            &marks,
            None,
            None,
            false,
            false,
        );
        s
    }

    /// Password managers' marks on Windows and Linux go through the same steps as macOS's.
    #[test]
    fn windows_and_linux_marks_reach_the_history_rules() {
        let s = copy(&["CF_UNICODETEXT"], &[]);
        assert_eq!(s.clips.len(), 1);
        assert!(
            s.clips[0].sensitive.is_none(),
            "an unmarked copy is saved as is"
        );

        let s = copy(&["ExcludeClipboardContentFromMonitorProcessing"], &[]);
        assert!(s.clips.is_empty(), "excluded from monitoring: never saved");
        assert!(!s.last_copy.saved);

        let zero = 0u32.to_le_bytes();
        let s = copy(
            &["CanIncludeInClipboardHistory"],
            &[("CanIncludeInClipboardHistory", &zero)],
        );
        assert_eq!(s.clips.len(), 1);
        assert!(
            s.clips[0].sensitive.is_some(),
            "kept out of Win+V history: temporary here"
        );

        let s = copy(
            &["x-kde-passwordManagerHint"],
            &[("x-kde-passwordManagerHint", b"secret")],
        );
        assert_eq!(s.clips.len(), 1);
        assert!(
            s.clips[0].sensitive.is_some(),
            "KDE password hint: temporary"
        );
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    /// Building the Cmd+V event off the main thread must not crash (it is not posted here).
    #[test]
    fn paste_event_builds_off_main_thread() {
        std::thread::spawn(|| {
            use core_graphics::event::{CGEvent, CGEventFlags};
            use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
            let src = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).unwrap();
            let ev = CGEvent::new_keyboard_event(src, 9, true).unwrap();
            ev.set_flags(CGEventFlags::CGEventFlagCommand);
            assert!(ev.get_flags().contains(CGEventFlags::CGEventFlagCommand));
        })
        .join()
        .unwrap();
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    use crate::store::ConfidentialAction;

    fn picture(px: u8) -> arboard::ImageData<'static> {
        arboard::ImageData {
            width: 2,
            height: 1,
            bytes: std::borrow::Cow::Owned(vec![px; 8]),
        }
    }

    /// Security review (L8): a picture its app marked confidential is not written to
    /// `images/` unless "Confidential copies" saves them like anything else.
    #[test]
    fn a_confidential_picture_is_not_saved() {
        let dir = crate::store::tests::test_dir("confidential-picture");
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(Default::default());
        let marks = crate::platform::Marks {
            confidential: true,
            ..Default::default()
        };
        for action in [ConfidentialAction::Temporary, ConfidentialAction::Ignore] {
            s.settings.confidential = action;
            assert!(!note_image_copy(
                &mut s,
                picture(1),
                101,
                &marks,
                None,
                None,
                false
            ));
            assert!(!s.last_copy.saved);
        }
        s.save().unwrap();
        assert!(s.clips.iter().all(|c| !c.is_image()));
        let images = std::fs::read_dir(dir.join("images")).unwrap().count();
        assert_eq!(images, 0, "nothing written to images/");

        // Saved like anything else when asked to, and an unmarked picture always.
        s.settings.confidential = ConfidentialAction::Record;
        assert!(note_image_copy(
            &mut s,
            picture(2),
            102,
            &marks,
            None,
            None,
            false
        ));
        s.settings.confidential = ConfidentialAction::Temporary;
        let plain = crate::platform::Marks::default();
        assert!(note_image_copy(
            &mut s,
            picture(3),
            103,
            &plain,
            None,
            None,
            false
        ));
        assert_eq!(s.clips.iter().filter(|c| c.is_image()).count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod file_tests {
    use super::*;
    use crate::platform::Marks;
    use crate::store::ClipData;
    use std::path::PathBuf;

    fn list(p: &[&str]) -> Vec<PathBuf> {
        p.iter().map(PathBuf::from).collect()
    }

    fn app(name: &str, id: &str) -> AppRef {
        AppRef {
            name: name.into(),
            id: id.into(),
            path: String::new(),
        }
    }

    fn copy(s: &mut Store, paths: &[&str]) -> bool {
        note_files_copy(s, &list(paths), &Marks::default(), None, None, false, false)
    }

    /// A copy of files becomes one Files item with its paths in order, and the app it came from.
    #[test]
    fn copied_files_are_saved_as_their_paths() {
        let mut s = Store::empty(None);
        let finder = app("Finder", "com.apple.finder");
        assert!(note_files_copy(
            &mut s,
            &list(&["/Users/a/My File.pdf", "/Users/a/b.txt"]),
            &Marks::default(),
            Some(&finder),
            None,
            false,
            false
        ));
        assert_eq!(s.clips.len(), 1);
        let c = &s.clips[0];
        assert_eq!(
            c.files().unwrap(),
            ["/Users/a/My File.pdf", "/Users/a/b.txt"]
        );
        assert_eq!(c.source.as_ref().map(|a| a.name.as_str()), Some("Finder"));
        assert_eq!(c.hash, hash_files(c.files().unwrap()));
        // The watcher knows it as seen, so the next pass leaves it alone.
        assert_eq!(
            s.last_seen,
            files_hash(&list(&["/Users/a/My File.pdf", "/Users/a/b.txt"]))
        );
        assert!(s.last_copy.saved);
        // The same files again are not added twice.
        copy(&mut s, &["/Users/a/My File.pdf", "/Users/a/b.txt"]);
        assert_eq!(s.clips.len(), 1);
    }

    /// An app on the Exclude list, a pause, "Ignore next copy" and the Files switch each keep
    /// the paths out; so does a copy that is not a clean list (never saved in part).
    #[test]
    fn files_follow_the_rules_of_text() {
        let mut s = Store::empty(None);
        s.settings
            .excluded_apps
            .push(app("Secret Notes", "com.x.notes"));
        let notes = app("Secret Notes", "com.x.notes");
        assert!(!note_files_copy(
            &mut s,
            &list(&["/a/b"]),
            &Marks::default(),
            Some(&notes),
            None,
            false,
            false
        ));
        assert!(s.clips.is_empty(), "from an excluded app");
        assert_eq!(s.last_copy.reason, "excluded app");
        // Switched away right after copying: the app that was in front before counts too.
        assert!(!note_files_copy(
            &mut s,
            &list(&["/a/c"]),
            &Marks::default(),
            None,
            Some(&notes),
            false,
            false
        ));
        assert!(s.clips.is_empty());

        assert!(!note_files_copy(
            &mut s,
            &list(&["/a/d"]),
            &Marks::default(),
            None,
            None,
            true,
            false
        ));
        assert!(s.clips.is_empty(), "paused");

        s.ignore_next = true;
        copy(&mut s, &["/a/e"]);
        assert!(s.clips.is_empty(), "ignore next copy");
        assert!(!s.ignore_next);

        s.settings.save_files = false;
        copy(&mut s, &["/a/f"]);
        assert!(s.clips.is_empty(), "Files switched off");
        s.settings.save_files = true;

        // Short-lived (one-time) copies are never saved.
        let marks = Marks {
            transient: true,
            ..Default::default()
        };
        note_files_copy(&mut s, &list(&["/a/g"]), &marks, None, None, false, false);
        assert!(s.clips.is_empty());

        // Not paths: relative, with a line break, or too many. Nothing is kept in part.
        copy(&mut s, &["/a/ok", "relative/x"]);
        copy(&mut s, &["/a/ok", "/a/line\nbreak"]);
        let many: Vec<String> = (0..=clipcraft_model::files::MAX_FILES)
            .map(|i| format!("/many/{i}"))
            .collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        copy(&mut s, &many);
        assert!(s.clips.is_empty());
        assert_eq!(s.last_seen, files_hash(&list(&many)), "noticed once");

        copy(&mut s, &["/a/ok"]);
        assert_eq!(s.clips.len(), 1);
    }

    /// "Don't save text like this" patterns apply to each path, as to text.
    #[test]
    fn ignore_patterns_apply_to_paths() {
        let mut s = Store::empty(None);
        s.settings.add_dont_save_pattern("(?i)password");
        copy(&mut s, &["/a/ok.txt", "/a/My Passwords.csv"]);
        assert!(s.clips.is_empty());
        copy(&mut s, &["/a/ok.txt"]);
        assert_eq!(s.clips.len(), 1);
    }

    /// What was on the clipboard when ClipCraft started is not a new copy; a different one is.
    #[test]
    fn the_first_pass_does_not_repeat_the_newest_item() {
        let mut s = Store::empty(None);
        copy(&mut s, &["/a/1"]);
        let id = s.clips[0].id;
        let again = |s: &mut Store, p: &[&str]| {
            note_files_copy(s, &list(p), &Marks::default(), None, None, false, true)
        };
        assert!(!again(&mut s, &["/a/1"]) && s.clips.len() == 1 && s.clips[0].id == id);
        assert!(again(&mut s, &["/a/2"]));
        assert!(matches!(&s.clips[0].data, ClipData::Files { paths } if paths == &["/a/2"]));
    }

    /// Windows and Linux paths are kept as they are written.
    #[test]
    fn paths_of_other_systems_are_kept_as_written() {
        let mut s = Store::empty(None);
        copy(
            &mut s,
            &["C:\\Users\\Ana\\a b.txt", "\\\\srv\\share\\c.txt"],
        );
        copy(&mut s, &["/home/ana/ü.txt"]);
        assert_eq!(s.clips.len(), 2);
        assert_eq!(s.clips[1].files().unwrap()[0], "C:\\Users\\Ana\\a b.txt");
        assert_eq!(s.clips[0].files().unwrap()[0], "/home/ana/ü.txt");
    }
}

#[cfg(test)]
mod rich_copy_tests {
    use super::*;
    use clipcraft_model::Rich;

    fn rich() -> Option<Rich> {
        Rich::new(Some("<b>styled</b> words".into()), None)
    }

    /// #374: a snippet the window pastes while a watcher pass is under way is marked as seen
    /// before it lands; the pass, which took `last_seen` before that, must not save it as a new
    /// copy. A copy from another app in the same moment is still saved.
    #[test]
    fn our_own_paste_during_a_pass_is_not_saved() {
        let mut s = Store::empty(None);
        let none = crate::platform::Marks::default();
        // The pass starts: it takes `last_seen` (nothing yet) and lets the store go.
        let seen_at_start = s.last_seen;
        // The window pastes a filled-in snippet in the meantime (`set_clipboard_text_rich`).
        s.last_seen = hash_text("Hi Zoë");
        // The pass reads the clipboard: new to it, so it goes on with the store locked.
        assert_ne!(hash_text("Hi Zoë"), seen_at_start);
        assert!(!record_text(
            &mut s,
            "Hi Zoë".into(),
            None,
            &none,
            None,
            None,
            false,
            false
        ));
        assert!(s.clips.is_empty(), "ClipCraft's own paste is not a copy");
        // A real copy from another app is saved as before.
        assert!(record_text(
            &mut s,
            "copied elsewhere".into(),
            None,
            &none,
            None,
            None,
            false,
            false
        ));
        assert_eq!(s.clips[0].text(), Some("copied elsewhere"));
    }

    /// The watcher's path (#220): a copy with formatting is kept beside its text; one its app
    /// marked confidential or short-lived keeps none (and a short-lived one is not saved).
    #[test]
    fn a_copy_keeps_its_formatting_unless_it_is_marked() {
        let mut s = Store::empty(None);
        let none = crate::platform::Marks::default();
        assert!(note_text_copy_rich(
            &mut s,
            "styled words".into(),
            rich(),
            &none,
            None,
            None,
            false,
            false
        ));
        assert!(s.clips[0].is_formatted());
        assert_eq!(s.clips[0].text(), Some("styled words"));

        let confidential = crate::platform::Marks {
            confidential: true,
            ..Default::default()
        };
        note_text_copy_rich(
            &mut s,
            "from a manager".into(),
            rich(),
            &confidential,
            None,
            None,
            false,
            false,
        );
        let c = s.clips.iter().find(|c| c.text() == Some("from a manager"));
        assert!(
            c.is_some_and(|c| c.rich.is_none()),
            "confidential: no formatting"
        );

        let transient = crate::platform::Marks {
            transient: true,
            ..Default::default()
        };
        assert!(!note_text_copy_rich(
            &mut s,
            "one time code".into(),
            rich(),
            &transient,
            None,
            None,
            false,
            false
        ));
        assert!(s.clips.iter().all(|c| c.text() != Some("one time code")));
    }

    /// Paused, or the first thing seen at start-up: nothing is kept, formatting included.
    #[test]
    fn a_paused_copy_keeps_nothing() {
        let mut s = Store::empty(None);
        let none = crate::platform::Marks::default();
        assert!(!note_text_copy_rich(
            &mut s,
            "paused".into(),
            rich(),
            &none,
            None,
            None,
            true,
            false
        ));
        assert!(s.clips.is_empty());
    }
}

/// The decision to skip a pass (#346), driven with invented counters and clocks: no clipboard.
#[cfg(test)]
mod gate_tests {
    use super::*;
    use std::time::Instant;

    fn inputs() -> Inputs {
        Inputs {
            paused: false,
            save_images: true,
            save_files: true,
            keep_formatting: true,
            last_seen: 7,
        }
    }

    /// A gate that has completed a read at `generation`, `t0` being that moment.
    fn read_at(generation: Option<u64>, t0: Instant) -> Gate {
        let mut g = Gate::default();
        g.record(generation, inputs(), t0, true);
        g
    }

    #[test]
    fn an_unchanged_counter_skips_the_read() {
        let t0 = Instant::now();
        let g = read_at(Some(41), t0);
        assert!(g.can_skip(Some(41), &inputs(), t0 + Duration::from_millis(500)));
    }

    #[test]
    fn a_changed_counter_reads_again_in_either_direction() {
        let t0 = Instant::now();
        let g = read_at(Some(41), t0);
        let later = t0 + Duration::from_millis(500);
        assert!(!g.can_skip(Some(42), &inputs(), later));
        // A counter that wrapped to a lower number is a change as well.
        assert!(!g.can_skip(Some(0), &inputs(), later));
        let g = read_at(Some(u64::from(u32::MAX)), t0);
        assert!(!g.can_skip(Some(0), &inputs(), later));
    }

    #[test]
    fn nothing_is_skipped_before_a_read_or_without_a_counter() {
        let t0 = Instant::now();
        assert!(!Gate::default().can_skip(Some(1), &inputs(), t0));
        // Linux: no counter, so every pass reads, as before.
        let g = read_at(None, t0);
        assert!(!g.can_skip(None, &inputs(), t0));
        let g = read_at(Some(1), t0);
        assert!(!g.can_skip(None, &inputs(), t0));
    }

    #[test]
    fn a_failed_read_is_tried_again_with_the_same_counter() {
        let t0 = Instant::now();
        let mut g = read_at(Some(5), t0);
        g.record(Some(6), inputs(), t0, false);
        assert!(!g.can_skip(Some(6), &inputs(), t0));
    }

    #[test]
    fn a_change_in_what_the_pass_depends_on_reads_again() {
        let t0 = Instant::now();
        let g = read_at(Some(5), t0);
        let same = inputs();
        for changed in [
            Inputs {
                paused: true,
                ..same
            },
            Inputs {
                save_images: false,
                ..same
            },
            Inputs {
                save_files: false,
                ..same
            },
            Inputs {
                keep_formatting: false,
                ..same
            },
            // "Clear history", an expired secret and the like reset the seen hash.
            Inputs {
                last_seen: 0,
                ..same
            },
        ] {
            assert!(!g.can_skip(Some(5), &changed, t0), "{changed:?}");
        }
    }

    #[test]
    fn the_counter_is_trusted_only_for_a_while() {
        let t0 = Instant::now();
        let g = read_at(Some(5), t0);
        assert!(g.can_skip(
            Some(5),
            &inputs(),
            t0 + COUNTER_TRUST - Duration::from_secs(1)
        ));
        assert!(!g.can_skip(Some(5), &inputs(), t0 + COUNTER_TRUST));
    }

    /// A watcher loop against a clipboard that changes: every copy is read, however many idle
    /// passes lie between, and idle passes after a read cost none.
    #[test]
    fn every_copy_is_read_and_idle_passes_are_not() {
        let t0 = Instant::now();
        let mut gate = Gate::default();
        let mut reads = 0;
        let mut seen = Vec::new();
        // (counter, what is on the clipboard); the counter repeats while nothing is copied.
        let script = [
            (10, "a"),
            (10, "a"),
            (10, "a"),
            (11, "b"),
            (11, "b"),
            (12, "c"),
            (0, "d"),
        ];
        for (i, (counter, content)) in script.into_iter().enumerate() {
            let now = t0 + Duration::from_millis(500 * i as u64);
            if gate.can_skip(Some(counter), &inputs(), now) {
                continue;
            }
            reads += 1;
            if seen.last() != Some(&content) {
                seen.push(content);
            }
            gate.record(Some(counter), inputs(), now, true);
        }
        assert_eq!(seen, ["a", "b", "c", "d"]);
        assert_eq!(reads, 4);
    }
}
