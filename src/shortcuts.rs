//! The one place that records keyboard shortcuts.
//!
//! Every "press the keys" box in the app (Settings → Shortcuts, snippet folders, single
//! snippets) goes through here:
//!
//! * **Capture.** On macOS the key press is read straight from the system (an event monitor
//!   that sees keys before the window toolkit does), so nothing can take it first — not the
//!   app's own shortcuts, not copy / cut / paste handling (⌘C, ⌘X, ⌘V and any mix with them),
//!   not text fields. Elsewhere the window's key events are used, including the copy / cut /
//!   paste ones. While a box records, the app's shortcuts are skipped and its global shortcuts
//!   are switched off, so a combination already in use can be recorded again.
//! * **Any mix of modifiers** (⌃ ⌥ ⇧ ⌘ in any combination) plus a key; function keys can be
//!   used alone.
//! * **By hand.** If another program already owns a combination, its key press never reaches
//!   this app; the ▾ button next to each box builds the shortcut from tick boxes instead.

use crate::theme::Named as _;
use crate::app::{RecKey, ShelfApp};
use crate::i18n::t;
use crate::platform;
use eframe::egui::{self, Key, Modifiers, RichText};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What a capture produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Captured {
    /// A shortcut, as text the global-shortcut library understands ("Cmd+Ctrl+Shift+P").
    Combo(String),
    /// Esc: stop recording.
    Cancel,
}

/// True while a box is recording (the system monitor swallows key presses then).
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// A key press caught by the system monitor, waiting to be picked up.
static SLOT: Mutex<Option<Captured>> = Mutex::new(None);

/// Modifiers of a shortcut, independent of where they were read from.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// ⌘ on a Mac (the Windows / Super key elsewhere).
    pub cmd: bool,
}

impl Mods {
    pub fn from_egui(m: Modifiers) -> Self {
        Mods { ctrl: m.ctrl, alt: m.alt, shift: m.shift, cmd: cfg!(target_os = "macos") && m.mac_cmd }
    }

    fn any_real(self) -> bool {
        self.ctrl || self.alt || self.cmd
    }
}

/// Build the shortcut text from modifiers and a key name ("P", "1", "Space", "F5", "Comma"…).
/// A plain key (or Shift + key) would fire while typing anywhere, so it needs a real modifier —
/// except function keys, which are fine alone.
pub fn combo_text(m: Mods, key: &str) -> Option<String> {
    let function_key = key.len() >= 2 && key.starts_with('F') && key[1..].chars().all(|c| c.is_ascii_digit());
    if key.is_empty() || !(m.any_real() || function_key) {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    if m.cmd {
        parts.push("Cmd");
    }
    if m.ctrl {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift {
        parts.push("Shift");
    }
    parts.push(key);
    Some(parts.join("+"))
}

/// The name the global-shortcut library uses for an egui key.
pub fn key_name(key: Key) -> String {
    match key.name() {
        "," => "Comma".into(),
        "." => "Period".into(),
        "/" => "Slash".into(),
        ";" => "Semicolon".into(),
        "=" => "Equal".into(),
        "-" => "Minus".into(),
        "[" => "BracketLeft".into(),
        "]" => "BracketRight".into(),
        "\\" => "Backslash".into(),
        "'" => "Quote".into(),
        "`" => "Backquote".into(),
        "Left" => "ArrowLeft".into(),
        "Right" => "ArrowRight".into(),
        "Up" => "ArrowUp".into(),
        "Down" => "ArrowDown".into(),
        other => other.to_string(),
    }
}

/// Shortcut text from an egui key press.
pub fn shortcut_text(key: Key, m: Modifiers) -> Option<String> {
    combo_text(Mods::from_egui(m), &key_name(key))
}

/// The modifier keys held right now, as symbols, for the live preview while recording.
pub fn held_modifiers(m: Mods) -> String {
    let mac = cfg!(target_os = "macos");
    let mut out = String::new();
    if m.ctrl {
        out.push_str(if mac { "⌃" } else { "Ctrl+" });
    }
    if m.alt {
        out.push_str(if mac { "⌥" } else { "Alt+" });
    }
    if m.shift {
        out.push_str(if mac { "⇧" } else { "Shift+" });
    }
    if m.cmd {
        out.push_str(if mac { "⌘" } else { "Win+" });
    }
    out
}

/// macOS key codes (positions on the keyboard) → key names. Shortcuts are registered by key
/// position, so this works the same on every keyboard layout.
// Only the macOS key recorder calls these; the tests run them everywhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn mac_key_name(code: u16) -> Option<&'static str> {
    Some(match code {
        0 => "A", 1 => "S", 2 => "D", 3 => "F", 4 => "H", 5 => "G", 6 => "Z", 7 => "X", 8 => "C", 9 => "V",
        11 => "B", 12 => "Q", 13 => "W", 14 => "E", 15 => "R", 16 => "Y", 17 => "T",
        18 => "1", 19 => "2", 20 => "3", 21 => "4", 22 => "6", 23 => "5", 24 => "Equal", 25 => "9", 26 => "7",
        27 => "Minus", 28 => "8", 29 => "0", 30 => "BracketRight", 31 => "O", 32 => "U", 33 => "BracketLeft",
        34 => "I", 35 => "P", 36 => "Enter", 37 => "L", 38 => "J", 39 => "Quote", 40 => "K", 41 => "Semicolon",
        42 => "Backslash", 43 => "Comma", 44 => "Slash", 45 => "N", 46 => "M", 47 => "Period", 48 => "Tab",
        49 => "Space", 50 => "Backquote", 51 => "Backspace", 53 => "Escape",
        122 => "F1", 120 => "F2", 99 => "F3", 118 => "F4", 96 => "F5", 97 => "F6", 98 => "F7", 100 => "F8",
        101 => "F9", 109 => "F10", 103 => "F11", 111 => "F12",
        115 => "Home", 116 => "PageUp", 117 => "Delete", 119 => "End", 121 => "PageDown",
        123 => "ArrowLeft", 124 => "ArrowRight", 125 => "ArrowDown", 126 => "ArrowUp",
        _ => return None,
    })
}

/// Keys offered when building a shortcut by hand.
pub fn manual_keys() -> Vec<String> {
    let mut v: Vec<String> = ('A'..='Z').map(|c| c.to_string()).collect();
    v.extend(('0'..='9').map(|c| c.to_string()));
    v.extend((1..=12).map(|n| format!("F{n}")));
    for k in ["Space", "Enter", "Tab", "Backspace", "Delete", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Comma", "Period", "Slash", "Semicolon", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Quote", "Backquote", "Home", "End", "PageUp", "PageDown"] {
        v.push(k.to_string());
    }
    v
}

/// Turn a raw macOS key press into a capture result.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn mac_capture(code: u16, m: Mods) -> Option<Captured> {
    let name = mac_key_name(code)?;
    if name == "Escape" && !m.any_real() {
        return Some(Captured::Cancel);
    }
    combo_text(m, name).map(Captured::Combo)
}

/// Install the system-level key monitor (macOS). Call once, on the main thread. It lets every
/// key through untouched unless a box is recording.
pub fn install(ctx: &egui::Context) {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags};
        use std::ptr::NonNull;
        let ctx = ctx.clone();
        let block = block2::RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            if !ACTIVE.load(Ordering::Relaxed) {
                return event.as_ptr();
            }
            let ev = unsafe { event.as_ref() };
            let flags = ev.modifierFlags();
            let m = Mods {
                ctrl: flags.contains(NSEventModifierFlags::Control),
                alt: flags.contains(NSEventModifierFlags::Option),
                shift: flags.contains(NSEventModifierFlags::Shift),
                cmd: flags.contains(NSEventModifierFlags::Command),
            };
            let captured = mac_capture(ev.keyCode(), m);
            // Test hook: CLIPCRAFT_TEST_RECORD prints what the system monitor caught and quits.
            if std::env::var_os("CLIPCRAFT_TEST_RECORD").is_some() {
                println!("monitor caught key code {} with {:?} -> {:?}", ev.keyCode(), m, captured);
                std::process::exit(0);
            }
            if let Some(c) = captured {
                *SLOT.lock().unwrap() = Some(c);
            }
            ctx.request_repaint();
            // Swallow the key: nothing else in the app should react to it.
            std::ptr::null_mut()
        });
        if std::env::var_os("CLIPCRAFT_TEST_RECORD").is_some() {
            ACTIVE.store(true, Ordering::Relaxed);
        }
        // The monitor stays for the life of the app.
        let token = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &block) };
        std::mem::forget(token);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = ctx;
    }
}

/// Read what was captured this frame, if anything. Uses the system monitor's result when there
/// is one, else the window's own key events (including copy / cut / paste, which arrive as
/// their own kind of event). Also removes key events so nothing else reacts while recording.
fn poll(ctx: &egui::Context) -> Option<Captured> {
    let from_monitor = SLOT.lock().unwrap().take();
    let from_window = ctx.input_mut(|i| {
        let m = i.modifiers;
        let found = i.events.iter().find_map(|e| match e {
            egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
            egui::Event::Copy => Some((Key::C, m)),
            egui::Event::Cut => Some((Key::X, m)),
            egui::Event::Paste(_) | egui::Event::PasteImage(_) => Some((Key::V, m)),
            _ => None,
        });
        i.events.retain(|e| {
            !matches!(
                e,
                egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) | egui::Event::PasteImage(_)
            )
        });
        found
    });
    from_monitor.or_else(|| {
        let (key, m) = from_window?;
        if key == Key::Escape && !Mods::from_egui(m).any_real() {
            Some(Captured::Cancel)
        } else {
            shortcut_text(key, m).map(Captured::Combo)
        }
    })
}

impl ShelfApp {
    /// Run at the very start of each frame. While a box is recording: the app's own shortcuts
    /// are skipped, its global shortcuts are switched off (so a combination already in use
    /// still reaches the box), and the key press is taken here before anything else.
    pub(crate) fn capture_recording(&mut self, ctx: &egui::Context) {
        // The recording box wasn't drawn last frame (the screen changed): stop recording, so keys
        // are never swallowed with no box to receive them.
        if self.recording.is_some() && !std::mem::take(&mut self.rec_alive) {
            self.recording = None;
        }
        if self.recording.is_none() {
            ACTIVE.store(false, Ordering::Relaxed);
            *SLOT.lock().unwrap() = None;
            self.recorded = None;
            if self.hotkeys_suspended {
                self.hotkeys_suspended = false;
                self.apply_hotkeys();
            }
            return;
        }
        ACTIVE.store(true, Ordering::Relaxed);
        if !self.hotkeys_suspended {
            self.hotkeys_suspended = true;
            self.suspend_hotkeys();
        }
        match poll(ctx) {
            Some(Captured::Cancel) => {
                self.recording = None;
                ACTIVE.store(false, Ordering::Relaxed);
            }
            Some(Captured::Combo(text)) => {
                // Test hook: CLIPCRAFT_TEST_RECORD prints what was captured and quits.
                if std::env::var_os("CLIPCRAFT_TEST_RECORD").is_some() {
                    println!("captured {text}");
                    std::process::exit(0);
                }
                self.recorded = Some(text)
            }
            None => {}
        }
    }

    /// A box that records a global shortcut: click it and press the keys, or use "By hand ▾" to
    /// build it. Returns true when `value` changed (recorded, built or removed).
    pub(crate) fn record_field(&mut self, ui: &mut egui::Ui, key: RecKey, value: &mut String, width: f32) -> bool {
        let recording = self.recording == Some(key);
        let mut changed = false;
        let pal = crate::theme::pal(ui.ctx());
        ui.horizontal(|ui| {
            let held = if recording { held_modifiers(Mods::from_egui(ui.input(|i| i.modifiers))) } else { String::new() };
            let text = if recording && !held.is_empty() {
                // Show the modifiers as they are held, so it's clear the keys are being heard.
                RichText::new(format!("{held}…")).size(15.0).color(pal.primary)
            } else if recording {
                RichText::new(t("Press the keys…  (Esc cancels)")).color(pal.primary)
            } else if value.is_empty() {
                RichText::new(t("Click to record")).color(ui.visuals().weak_text_color())
            } else {
                RichText::new(platform::pretty_hotkey(value)).size(15.0).color(pal.primary)
            };
            let r = ui.add_sized([width, crate::theme::FIELD_H], egui::Button::new(text).selected(recording));
            if r.clicked() {
                self.recording = if recording { None } else { Some(key) };
                self.rec_alive = true;
            } else if recording {
                self.rec_alive = true;
                // Clicking anywhere else stops recording.
                if r.clicked_elsewhere() {
                    self.recording = None;
                }
            }
            // By hand: tick the modifiers and choose the key. The button says so in words when
            // there is room, and shows a keyboard otherwise (#50); the tooltip explains either.
            let cfg = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
            let words = t("By hand ▾");
            let words_w = ui.painter().layout_no_wrap(words.to_string(), egui::TextStyle::Button.resolve(ui.style()), pal.text).size().x;
            let room_for_x = if value.is_empty() { 0.0 } else { 40.0 };
            let in_words = ui.available_width() >= words_w + ui.spacing().button_padding.x * 2.0 + room_for_x;
            // Without words: room for the keyboard icon (painted below), then the arrow.
            let caption = if in_words { words } else { "      ▾" };
            let by_hand = crate::theme::field_scope(ui, |ui| egui::containers::menu::MenuButton::new(caption).config(cfg).ui(ui, |ui| {
                // (The menu's own checkboxes keep their usual size.)
                ui.spacing_mut().interact_size.y = 26.0;
                ui.set_min_width(230.0);
                ui.label(RichText::new(t("Build the shortcut by hand")).strong());
                let b = &mut self.manual;
                ui.horizontal(|ui| {
                    let mac = cfg!(target_os = "macos");
                    ui.checkbox(&mut b.mods.ctrl, if mac { "⌃ Control" } else { "Ctrl" });
                    ui.checkbox(&mut b.mods.alt, if mac { "⌥ Option" } else { "Alt" });
                });
                ui.horizontal(|ui| {
                    let mac = cfg!(target_os = "macos");
                    ui.checkbox(&mut b.mods.shift, if mac { "⇧ Shift" } else { "Shift" });
                    ui.checkbox(&mut b.mods.cmd, if mac { "⌘ Command" } else { "Win" });
                });
                ui.horizontal(|ui| {
                    ui.label(t("Key"));
                    crate::theme::field_scope(ui, |ui| egui::ComboBox::from_id_salt(("manual-key", key))
                        .selected_text(if b.key.is_empty() { "—".to_string() } else { platform::key_label(&b.key) })
                        .height(260.0)
                        .show_ui(ui, |ui| {
                            for k in manual_keys() {
                                let label = platform::key_label(&k);
                                ui.selectable_value(&mut b.key, k, label);
                            }
                        }));
                });
                let built = combo_text(b.mods, &b.key);
                match &built {
                    Some(text) => {
                        ui.label(RichText::new(platform::pretty_hotkey(text)).size(15.0).color(pal.primary));
                    }
                    None => {
                        ui.label(RichText::new(t("Pick ⌃, ⌥ or ⌘ and a key.")).size(12.0).color(pal.weak));
                    }
                }
                if ui.add_enabled(built.is_some(), egui::Button::new(t("Use this shortcut"))).clicked() {
                    if let Some(text) = built {
                        *value = text;
                        self.recording = None;
                        changed = true;
                        ui.close();
                    }
                }
            }))
            .0;
            if !in_words {
                let r = by_hand.rect;
                let col = if by_hand.hovered() { pal.strong } else { pal.text };
                crate::icons::paint_at(ui.painter(), crate::icons::Icon::Keyboard, egui::pos2(r.left() + ui.spacing().button_padding.x + 7.0, r.center().y), 14.0, col);
            }
            let by_hand = by_hand.on_hover_text(t("Build the shortcut by hand (for combinations another app already uses)"));
            if !in_words {
                // Only a keyboard and ▾ are shown: say what it is (#41).
                by_hand.named(words.trim_end_matches('▾').trim());
            }
            if !value.is_empty()
                && crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Close), "", false).on_hover_text(t("Remove this shortcut")).named(t("Remove this shortcut")).clicked()
            {
                value.clear();
                self.recording = None;
                changed = true;
            }
        });
        if recording {
            if let Some(text) = self.recorded.take() {
                *value = text;
                self.recording = None;
                changed = true;
            }
            ui.label(
                RichText::new(t("If the letter does nothing, another app already uses that combination: use ▾ to set it by hand."))
                    .size(11.0)
                    .color(pal.weak),
            );
            ui.ctx().request_repaint();
        }
        changed
    }
}

/// The by-hand shortcut builder's state.
#[derive(Default)]
pub struct Manual {
    pub mods: Mods,
    pub key: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use global_hotkey::hotkey::HotKey;
    use std::str::FromStr;

    fn egui_mods(ctrl: bool, alt: bool, shift: bool, cmd: bool) -> Modifiers {
        Modifiers { alt, ctrl, shift, mac_cmd: cmd && cfg!(target_os = "macos"), command: if cfg!(target_os = "macos") { cmd } else { ctrl } }
    }

    #[test]
    fn records_any_mix_of_modifiers() {
        // Control + Shift + Command + P, and other mixes, become shortcuts the system accepts.
        for (c, a, s, m, key) in [
            (true, false, true, true, Key::P),
            (true, true, true, true, Key::V),
            (true, false, false, true, Key::Num1),
            (false, true, true, false, Key::Space),
            (true, false, false, false, Key::Comma),
        ] {
            let text = shortcut_text(key, egui_mods(c, a, s, m)).expect("a shortcut");
            assert!(HotKey::from_str(&text).is_ok(), "{text} should be a valid shortcut");
        }
        #[cfg(target_os = "macos")]
        assert_eq!(shortcut_text(Key::P, egui_mods(true, false, true, true)).unwrap(), "Cmd+Ctrl+Shift+P");
        // A plain letter (or Shift + letter) is refused; a function key alone is fine.
        assert!(shortcut_text(Key::P, egui_mods(false, false, true, false)).is_none());
        let f5 = shortcut_text(Key::F5, egui_mods(false, false, false, false)).expect("F5 alone");
        assert!(HotKey::from_str(&f5).is_ok());
    }

    #[test]
    fn every_key_name_is_a_valid_shortcut() {
        let m = Mods { ctrl: true, alt: false, shift: true, cmd: true };
        // Every macOS key position we know…
        for code in 0u16..130 {
            if let Some(name) = mac_key_name(code) {
                let text = combo_text(m, name).unwrap();
                assert!(HotKey::from_str(&text).is_ok(), "{text} (key code {code}) should be valid");
            }
        }
        // …and every key offered by hand.
        for k in manual_keys() {
            let text = combo_text(m, &k).unwrap();
            assert!(HotKey::from_str(&text).is_ok(), "{text} should be valid");
        }
        // The system-level path: ⌃⇧⌘P (key code 35) and ⌃⇧⌘V (9, which the window turns into "paste").
        assert_eq!(mac_capture(35, m), Some(Captured::Combo("Cmd+Ctrl+Shift+P".into())));
        assert_eq!(mac_capture(9, m), Some(Captured::Combo("Cmd+Ctrl+Shift+V".into())));
        assert_eq!(mac_capture(53, Mods::default()), Some(Captured::Cancel));
        assert_eq!(mac_capture(35, Mods { shift: true, ..Default::default() }), None);
    }

    #[test]
    fn copy_cut_paste_presses_are_recorded_too() {
        // ⌘⇧V reaches the window as a "paste" event, not a key; the recorder must still get it.
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::ModifiersChanged(egui_mods(false, false, true, true)));
        raw.events.push(egui::Event::Paste("whatever is on the clipboard".into()));
        let mut got = None;
        let mut out = ctx.run_ui(raw, |ui| {
            got = poll(ui.ctx());
        });
        out.textures_delta.clear();
        #[cfg(target_os = "macos")]
        assert_eq!(got, Some(Captured::Combo("Cmd+Shift+V".into())));
        #[cfg(not(target_os = "macos"))]
        let _ = got;
    }
}
