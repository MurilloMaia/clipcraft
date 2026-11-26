//! Background clipboard watcher: notices new copies (text and pictures), and
//! removes expiring sensitive items even while the window is hidden.

use crate::store::{Store, hash_image, hash_text, now_secs};
use eframe::egui;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub fn spawn(store: Arc<Mutex<Store>>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("clipboard-watch".into())
        .spawn(move || {
            let mut cb = match arboard::Clipboard::new() {
                Ok(cb) => cb,
                Err(e) => {
                    eprintln!("clipboard unavailable: {e}");
                    return;
                }
            };
            // Whatever is on the clipboard at start-up counts as already seen.
            let mut first = true;
            // The app that was in front on the previous check (in case you switch right after copying).
            let mut prev_front: Option<crate::store::AppRef> = None;
            loop {
                if !first {
                    std::thread::sleep(Duration::from_millis(500));
                }
                let (paused, save_images, last_seen) = {
                    let mut s = store.lock().unwrap();
                    let mut changed = s.expire(now_secs());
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
                    if !hashes.is_empty() {
                        // Clear the system clipboard if it still holds an expired secret.
                        if let Ok(t) = cb.get_text() {
                            if hashes.contains(&hash_text(&t)) {
                                let _ = cb.clear();
                                s.last_seen = 0;
                                changed = true;
                            }
                        }
                    }
                    if changed {
                        ctx.request_repaint();
                    }
                    // Save here too: the window may be hidden and not drawing.
                    if s.dirty {
                        s.save();
                    }
                    // "Clear history periodically".
                    if s.auto_clear_due(now_secs()) {
                        ctx.request_repaint();
                    }
                    (s.paused, s.settings.save_images, s.last_seen)
                };

                // Which app is in front, to skip excluded apps and to offer recent ones in Settings.
                let front =
                    crate::platform::frontmost_app().filter(|a| !crate::platform::is_self(a));
                if let Some(a) = &front {
                    store.lock().unwrap().note_recent_app(a);
                }
                let before = prev_front.clone();
                if front.is_some() {
                    prev_front = front.clone();
                }
                // Should a new copy be skipped? (excluded app, marked short-lived, or from another
                // device) Also notes what happened, for the Exclude apps page.
                let decide = |s: &mut Store| -> (bool, bool) {
                    let marks = crate::platform::clipboard_marks();
                    let excluded = s.excluded_copy(front.as_ref(), before.as_ref(), &marks.types);
                    let from = front.as_ref().map(|a| a.name.clone());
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
                };

                if let Ok(text) = cb.get_text() {
                    if !text.is_empty() {
                        let h = hash_text(&text);
                        if h != last_seen {
                            let mut s = store.lock().unwrap();
                            s.last_seen = h;
                            let (skip, confidential) = decide(&mut s);
                            let fresh = !first || s.clips.first().is_none_or(|c| c.hash != h);
                            if !paused && !skip && fresh {
                                if std::mem::take(&mut s.ignore_next) {
                                    ctx.request_repaint();
                                } else {
                                    s.copy_source = front.clone();
                                    s.add_text_marked(text, confidential);
                                    s.copy_source = None;
                                    ctx.request_repaint();
                                }
                            }
                        }
                        first = false;
                        continue;
                    }
                }
                if save_images {
                    if let Ok(img) = cb.get_image() {
                        let h = hash_image(img.width, img.height, &img.bytes);
                        if h != last_seen {
                            let mut s = store.lock().unwrap();
                            s.last_seen = h;
                            let (skip, _) = decide(&mut s);
                            if !paused
                                && !skip
                                && s.clips.first().is_none_or(|c| c.hash != h)
                                && !std::mem::take(&mut s.ignore_next)
                            {
                                s.copy_source = front.clone();
                                s.add_image(img.width, img.height, img.bytes.into_owned(), h);
                                s.copy_source = None;
                                ctx.request_repaint();
                            }
                        }
                    }
                }
                first = false;
            }
        })
        .expect("spawn clipboard thread");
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
