//! Background clipboard watcher: notices new copies (text and pictures), and
//! removes expiring sensitive items even while the window is hidden.
//!
//! The system clipboard (`arboard`, `platform::clipboard_marks`) is only read or cleared with
//! the store unlocked (#126): each pass reads what it needs from the store, lets go, talks to
//! the clipboard, then locks again to record what it found. Saving goes to the save thread.

use crate::store::{AppRef, Store, hash_image, hash_text, now_secs};
use crate::sync::LockExt;
use eframe::egui;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub fn spawn(store: Arc<Mutex<Store>>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("clipboard-watch".into())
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
                }
            }
        })
        .expect("spawn clipboard thread");
}

struct Watcher {
    store: Arc<Mutex<Store>>,
    ctx: egui::Context,
    cb: arboard::Clipboard,
    /// Whatever is on the clipboard at start-up counts as already seen.
    first: bool,
    /// The app that was in front on the previous check (in case you switch right after copying).
    prev_front: Option<AppRef>,
}

impl Watcher {
    fn pass(&mut self) {
        let ctx = &self.ctx;
        let (paused, save_images, last_seen, expired) = {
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
            (s.paused, s.settings.save_images, s.last_seen, hashes)
        };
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
        let front = crate::platform::frontmost_app().filter(|a| !crate::platform::is_self(a));
        if let Some(a) = &front {
            self.store.lock_or_recover().note_recent_app(a);
        }
        let before = self.prev_front.clone();
        if front.is_some() {
            self.prev_front = front.clone();
        }
        let first = std::mem::replace(&mut self.first, false);

        if let Ok(text) = self.cb.get_text()
            && !text.is_empty()
        {
            if hash_text(&text) != last_seen {
                let marks = crate::platform::clipboard_marks();
                let mut s = self.store.lock_or_recover();
                if note_text_copy(
                    &mut s,
                    text,
                    &marks,
                    front.as_ref(),
                    before.as_ref(),
                    paused,
                    first,
                ) {
                    ctx.request_repaint();
                }
            }
            return;
        }
        if save_images && let Ok(img) = self.cb.get_image() {
            let h = hash_image(img.width, img.height, &img.bytes);
            if h != last_seen {
                let marks = crate::platform::clipboard_marks();
                let mut s = self.store.lock_or_recover();
                s.last_seen = h;
                let (skip, _) = decide(&mut s, &marks, front.as_ref(), before.as_ref());
                if !paused
                    && !skip
                    && s.clips.first().is_none_or(|c| c.hash != h)
                    && !std::mem::take(&mut s.ignore_next)
                {
                    s.copy_source = front.clone();
                    // The picture is written by the next save, off the store lock.
                    s.add_image(img.width, img.height, img.bytes.into_owned(), h);
                    s.copy_source = None;
                    ctx.request_repaint();
                }
            }
        }
    }
}

/// New text on the clipboard, with the store locked: remember it as seen, note what happened
/// to it (`decide`), and save it unless saving is paused, it is skipped, "Ignore next copy" takes
/// it, or (on the first pass) it is already the newest item. True when the window should look
/// again. Practice mode's tests drive the real store through this, as the watcher does
/// (docs/specs/tours.md §4.4).
pub(crate) fn note_text_copy(
    s: &mut Store,
    text: String,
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
        return false;
    }
    if !std::mem::take(&mut s.ignore_next) {
        s.copy_source = front.cloned();
        s.add_text_marked(text, confidential);
        s.copy_source = None;
    }
    true
}

/// Should a new copy be skipped? (excluded app, marked short-lived, or from another device)
/// Also notes what happened, for the Exclude apps page. Returns (skip, confidential).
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

/// Press the system "paste" shortcut a moment after our window steps aside.
pub fn paste_into_front_app() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(350));
        press_paste();
    });
}

/// macOS: post Cmd+V straight to the system. Uses the fixed key position of V, so it never
/// asks for the keyboard layout (that lookup may only run on the main thread and crashed the app).
#[cfg(target_os = "macos")]
fn press_paste() {
    use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    const KEY_V: u16 = 9; // kVK_ANSI_V
    let Ok(src) = CGEventSource::new(CGEventSourceStateID::CombinedSessionState) else {
        return;
    };
    for down in [true, false] {
        if let Ok(ev) = CGEvent::new_keyboard_event(src.clone(), KEY_V, down) {
            ev.set_flags(CGEventFlags::CGEventFlagCommand);
            ev.post(CGEventTapLocation::HID);
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(not(target_os = "macos"))]
fn press_paste() {
    use enigo::{Direction, Key, Keyboard, Settings};
    let Ok(mut enigo) = enigo::Enigo::new(&Settings::default()) else {
        return;
    };
    let _ = enigo.key(Key::Control, Direction::Press);
    let _ = enigo.key(Key::Unicode('v'), Direction::Click);
    let _ = enigo.key(Key::Control, Direction::Release);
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
