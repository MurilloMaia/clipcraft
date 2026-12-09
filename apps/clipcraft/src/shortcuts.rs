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
//! * **Type the shortcut.** If another program already owns a combination, its key press never
//!   reaches this app; the keyboard button next to each box opens a pop-over that builds the
//!   shortcut from tick boxes and a key instead.

use crate::app::ShelfApp;
use crate::hotkeys::HotAction;
use crate::i18n::t;
use crate::platform;
use crate::sync::LockExt;
use eframe::egui::{self, Key, Modifiers, RichText};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Recording a shortcut: which box is waiting for keys, and what it caught.
#[derive(Default)]
pub(crate) struct RecorderState {
    /// Which shortcut is waiting for keys to be pressed.
    pub(crate) key: Option<RecKey>,
    /// A shortcut just captured for the box that is recording.
    pub(crate) recorded: Option<String>,
    /// Why the last keys pressed for the recording box can't be a shortcut (shown under it).
    pub(crate) refused: Option<String>,
    /// The box that is recording was drawn this frame.
    pub(crate) alive: bool,
    /// Global shortcuts are switched off while a box is recording.
    pub(crate) suspended: bool,
    /// The by-hand shortcut builder (▾ next to each shortcut box).
    pub(crate) manual: Manual,
}

/// Which shortcut box is waiting for keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum RecKey {
    Action(HotAction),
    Folder(u64),
    Snippet(u64),
    /// A row of Settings → Shortcuts (#366): an action of the keymap and which of its keys
    /// (`u8::MAX`: one more). Any chord can be heard here (`RecorderState::raw`); the keymap
    /// says whether it may be used.
    Keymap(&'static str, u8),
    /// "Find by keys" on that page: it hears one chord to look up, saving nothing.
    Find,
}

/// Does this box hear every chord, named as the window matches a key (by what it types)? Only
/// the in-app rows of Settings → Shortcuts and "Find by keys". A row of a shortcut that works
/// from any app (`global.*`) is a global shortcut like the boxes of General and Snippets: the
/// system registers it by the key's place and reads only the names the global-shortcut library
/// knows, so it is recorded as those boxes record (on a Mac with a QWERTZ layout the key printed
/// Z was otherwise saved as "Z" and registered on the key printed Y; ⌘⇧/ was saved as
/// "Question", which never registers).
pub(crate) fn hears_raw(key: Option<RecKey>) -> bool {
    match key {
        Some(RecKey::Keymap(id, _)) => !is_global_row(id),
        Some(RecKey::Find) => true,
        _ => false,
    }
}

/// Is keymap action `id` one of the shortcuts that work from any app?
pub(crate) fn is_global_row(id: &str) -> bool {
    id.starts_with("global.")
}

/// What a capture produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Captured {
    /// A shortcut, as text the global-shortcut library understands ("Cmd+Ctrl+Shift+P").
    Combo(String),
    /// Keys that can't be a shortcut, and why (`hotkeys::check_shortcut`).
    Refused(String),
    /// Esc: stop recording.
    Cancel,
}

/// True while a box is recording (the system monitor swallows key presses then).
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The box that is recording hears every chord (see `RecorderState::raw`).
static RAW: AtomicBool = AtomicBool::new(false);
/// A global row of Settings → Shortcuts is recording: Tab leaves it (see `capture`).
static TAB_LEAVES: AtomicBool = AtomicBool::new(false);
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
        Mods {
            ctrl: m.ctrl,
            alt: m.alt,
            shift: m.shift,
            cmd: cfg!(target_os = "macos") && m.mac_cmd,
        }
    }

    fn any_real(self) -> bool {
        self.ctrl || self.alt || self.cmd
    }
}

/// Build the shortcut text from modifiers and a key name ("P", "1", "Space", "F5", "Comma"…).
/// None for what may not be a global shortcut (`hotkeys::check_shortcut`, the one rule for
/// every source): a plain key or Shift + key, which would fire while typing anywhere (function
/// keys are fine alone), or a combination the system relies on, such as ⌘V.
#[cfg(test)]
pub fn combo_text(m: Mods, key: &str) -> Option<String> {
    combo_check(m, key)?.ok()
}

/// Keys that can't be a global shortcut. `Display` is the sentence the recorder shows
/// (`hotkeys::refused_text`), in the language at the time it is shown.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", crate::hotkeys::refused_text(.text, .why))]
pub(crate) struct ComboRefused {
    /// The shortcut text the keys make (`Ctrl+Shift+X`).
    text: String,
    why: crate::hotkeys::Refused,
}

/// Like `combo_text`, but says why keys were refused: None without a key, else the shortcut
/// text or the error whose text is the sentence the recorder shows.
pub(crate) fn combo_check(m: Mods, key: &str) -> Option<Result<String, ComboRefused>> {
    if key.is_empty() {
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
    let text = parts.join("+");
    Some(match crate::hotkeys::check_shortcut(&text) {
        Ok(_) => Ok(text),
        Err(why) => Err(ComboRefused { text, why }),
    })
}

/// The text of a chord with no rule applied: `Cmd+Ctrl+Alt+Shift+K`.
fn raw_text(m: Mods, key: &str) -> Option<String> {
    if key.is_empty() {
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

/// A capture result for keys pressed in the recording box.
fn capture(m: Mods, key: &str) -> Option<Captured> {
    if RAW.load(Ordering::Relaxed) {
        return raw_text(m, key).map(Captured::Combo);
    }
    // On Settings → Shortcuts, Tab leaves a row without changing it; a global row there is not
    // heard raw, so it is said here (the boxes of General refuse Tab, as they always did).
    if TAB_LEAVES.load(Ordering::Relaxed) && key == "Tab" && !m.any_real() {
        return Some(Captured::Cancel);
    }
    combo_check(m, key).map(|r| match r {
        Ok(text) => Captured::Combo(text),
        Err(why) => Captured::Refused(why.to_string()),
    })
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

/// The keymap key a typed character is, with the Shift that typing it needs: `!` is Shift+1,
/// `{` is Shift+[ (the pairs of a US keyboard, which every layout's shifted symbols are folded
/// onto, so recording and matching name them alike). None for a character that is no key of the
/// keymap (a space, a control character, a letter outside A to Z).
pub(crate) fn typed_key(c: char) -> Option<(String, bool)> {
    let named = |name: &str, shift: bool| Some((name.to_string(), shift));
    match c {
        'a'..='z' | 'A'..='Z' => Some((c.to_ascii_uppercase().to_string(), false)),
        '0'..='9' => Some((c.to_string(), false)),
        '!' => named("1", true),
        '@' => named("2", true),
        '#' => named("3", true),
        '$' => named("4", true),
        '%' => named("5", true),
        '^' => named("6", true),
        '&' => named("7", true),
        '*' => named("8", true),
        '(' => named("9", true),
        ')' => named("0", true),
        '-' | '\u{2212}' => named("Minus", false),
        '_' => named("Minus", true),
        '=' => named("Equal", false),
        '+' => named("Equal", true),
        '[' => named("BracketLeft", false),
        '{' => named("BracketLeft", true),
        ']' => named("BracketRight", false),
        '}' => named("BracketRight", true),
        '\\' => named("Backslash", false),
        '|' => named("Backslash", true),
        ';' => named("Semicolon", false),
        ':' => named("Semicolon", true),
        '\'' => named("Quote", false),
        '"' => named("Quote", true),
        ',' => named("Comma", false),
        '<' => named("Comma", true),
        '.' => named("Period", false),
        '>' => named("Period", true),
        '/' => named("Slash", false),
        '?' => named("Slash", true),
        '`' => named("Backquote", false),
        '~' => named("Backquote", true),
        _ => None,
    }
}

/// The keymap key an egui key event is, and the Shift typing it implies (`!` is Shift+1), for a
/// chord: the one rule recording (on Windows and Linux, from the window's events) and matching
/// share, so a key that is recorded is a key that fires. `physical` is the key's place on a
/// US keyboard.
///
/// On a Mac ⌥ changes what a key types (⌥P is π), so with ⌥ alone the key is its place, and the
/// recorder of the Mac (`mac_recorded_key`) names it by its place too. Otherwise the key is what
/// it types, as egui's own `Key` says.
pub(crate) fn event_key(
    key: Key,
    physical: Option<Key>,
    m: Modifiers,
    mac: bool,
) -> Option<(String, bool)> {
    let alt_only = m.alt && !m.ctrl && !m.mac_cmd && !m.command;
    let key = if mac && alt_only {
        physical.unwrap_or(key)
    } else {
        key
    };
    if key == Key::Questionmark {
        return Some(("Question".to_string(), false));
    }
    let typed = key.symbol_or_name();
    let mut chars = typed.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && let Some(found) = typed_key(c)
    {
        return Some(found);
    }
    Some((key_name(key), false))
}

/// The key a Mac's key-down event is, for a chord of the keymap: the one named by what the key
/// types on the person's layout (`typed`, from `charactersIgnoringModifiers`), the way the
/// window reports it when the press is matched. So ⌘A on AZERTY, where the key printed A sits
/// where a US keyboard has Q, is recorded as ⌘A and the press of that key matches it. A named key
/// (Enter, Tab, an arrow, F5…), a press with ⌥ alone (⌥ changes what a key types) and a layout
/// whose characters are not Latin go by the key's place (`mac_key_name`), as the window does.
/// Returns the name and the Shift the character itself implies.
///
/// The window (egui-winit) names a key by its character only when egui has a key for that
/// character, and otherwise by its place: AZERTY's `&` (the key printed 1) arrives as `1`,
/// QWERTZ's ⇧2 (`"`) as ⇧2. So a character egui has no key for is named by its place here too,
/// and a key with no place of its own on a US keyboard (ABNT2's `/?` key) by its character.
pub(crate) fn mac_recorded_key(code: u16, typed: Option<&str>, m: Mods) -> Option<(String, bool)> {
    let by_place = mac_key_name(code);
    let alt_only = m.alt && !m.ctrl && !m.cmd;
    let one = typed
        .filter(|t| !alt_only && Key::from_name(t).is_some())
        .and_then(|t| {
            let mut chars = t.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Some(c),
                _ => None,
            }
        })
        .and_then(typed_key);
    one.or_else(|| by_place.map(|p| (p.to_string(), false)))
}

/// Shortcut text from an egui key press.
#[cfg(test)]
pub fn shortcut_text(key: Key, m: Modifiers) -> Option<String> {
    combo_text(Mods::from_egui(m), &key_name(key))
}

/// The modifier keys held right now, as symbols, for the live preview while recording.
pub fn held_modifiers(m: Mods) -> String {
    held_modifiers_on(crate::keymap::os(), m)
}

/// [`held_modifiers`] for a system: ⌘ on a Mac, `Win+` on Windows, `Super+` on Linux (Q8).
pub fn held_modifiers_on(os: clipcraft_keymap::Os, m: Mods) -> String {
    let mac = os == clipcraft_keymap::Os::Mac;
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
        out.push_str(platform::super_key_word(os));
        if !mac {
            out.push('+');
        }
    }
    out
}

/// macOS key codes (positions on the keyboard) → key names. Shortcuts are registered by key
/// position, so this works the same on every keyboard layout.
// Only the macOS key recorder calls these; the tests run them everywhere.
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "used on macOS only; the tests run it everywhere")
)]
pub fn mac_key_name(code: u16) -> Option<&'static str> {
    Some(match code {
        0 => "A",
        1 => "S",
        2 => "D",
        3 => "F",
        4 => "H",
        5 => "G",
        6 => "Z",
        7 => "X",
        8 => "C",
        9 => "V",
        11 => "B",
        12 => "Q",
        13 => "W",
        14 => "E",
        15 => "R",
        16 => "Y",
        17 => "T",
        18 => "1",
        19 => "2",
        20 => "3",
        21 => "4",
        22 => "6",
        23 => "5",
        24 => "Equal",
        25 => "9",
        26 => "7",
        27 => "Minus",
        28 => "8",
        29 => "0",
        30 => "BracketRight",
        31 => "O",
        32 => "U",
        33 => "BracketLeft",
        34 => "I",
        35 => "P",
        36 => "Enter",
        37 => "L",
        38 => "J",
        39 => "Quote",
        40 => "K",
        41 => "Semicolon",
        42 => "Backslash",
        43 => "Comma",
        44 => "Slash",
        45 => "N",
        46 => "M",
        47 => "Period",
        48 => "Tab",
        49 => "Space",
        50 => "Backquote",
        51 => "Backspace",
        53 => "Escape",
        122 => "F1",
        120 => "F2",
        99 => "F3",
        118 => "F4",
        96 => "F5",
        97 => "F6",
        98 => "F7",
        100 => "F8",
        101 => "F9",
        109 => "F10",
        103 => "F11",
        111 => "F12",
        115 => "Home",
        116 => "PageUp",
        117 => "Delete",
        119 => "End",
        121 => "PageDown",
        123 => "ArrowLeft",
        124 => "ArrowRight",
        125 => "ArrowDown",
        126 => "ArrowUp",
        _ => return None,
    })
}

/// Keys offered when building a shortcut by hand.
pub fn manual_keys() -> Vec<String> {
    let mut v: Vec<String> = ('A'..='Z').map(|c| c.to_string()).collect();
    v.extend(('0'..='9').map(|c| c.to_string()));
    v.extend((1..=12).map(|n| format!("F{n}")));
    for k in [
        "Space",
        "Enter",
        "Tab",
        "Backspace",
        "Delete",
        "ArrowLeft",
        "ArrowRight",
        "ArrowUp",
        "ArrowDown",
        "Comma",
        "Period",
        "Slash",
        "Semicolon",
        "Minus",
        "Equal",
        "BracketLeft",
        "BracketRight",
        "Backslash",
        "Quote",
        "Backquote",
        "Home",
        "End",
        "PageUp",
        "PageDown",
    ] {
        v.push(k.to_string());
    }
    v
}

/// Turn a raw macOS key press into a capture result.
#[cfg(test)]
fn mac_capture(code: u16, m: Mods) -> Option<Captured> {
    mac_capture_typed(code, m, None)
}

/// [`mac_capture`] with what the key types on this layout. Only a row of Settings → Shortcuts
/// (the keymap's, `RAW`) goes by it: a global shortcut is registered by the key's place, so its
/// box keeps naming the place.
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "used on macOS only; the tests run it everywhere")
)]
fn mac_capture_typed(code: u16, m: Mods, typed: Option<&str>) -> Option<Captured> {
    let name = mac_key_name(code);
    if name == Some("Escape") && !m.any_real() {
        return Some(Captured::Cancel);
    }
    if RAW.load(Ordering::Relaxed) {
        let (name, shift) = mac_recorded_key(code, typed, m)?;
        let m = Mods {
            shift: m.shift || shift,
            ..m
        };
        return capture(m, &name);
    }
    capture(m, name?)
}

/// Install the system-level key monitor (macOS). Call once, on the main thread. It lets every
/// key through untouched unless a box is recording.
#[cfg_attr(
    target_os = "macos",
    allow(unsafe_code, reason = "an AppKit event monitor (objc2)")
)]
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
            // SAFETY: AppKit hands the handler a valid NSEvent that lives for the whole call.
            let ev = unsafe { event.as_ref() };
            let flags = ev.modifierFlags();
            let m = Mods {
                ctrl: flags.contains(NSEventModifierFlags::Control),
                alt: flags.contains(NSEventModifierFlags::Option),
                shift: flags.contains(NSEventModifierFlags::Shift),
                cmd: flags.contains(NSEventModifierFlags::Command),
            };
            let typed = ev.charactersIgnoringModifiers().map(|t| t.to_string());
            let captured = mac_capture_typed(ev.keyCode(), m, typed.as_deref());
            // Test hook: CLIPCRAFT_TEST_RECORD prints what the system monitor caught and quits.
            if crate::hooks::is_set("CLIPCRAFT_TEST_RECORD") {
                println!(
                    "monitor caught key code {} with {:?} -> {:?}",
                    ev.keyCode(),
                    m,
                    captured
                );
                std::process::exit(0);
            }
            if let Some(c) = captured {
                *SLOT.lock_or_recover() = Some(c);
            }
            ctx.request_repaint();
            // Swallow the key: nothing else in the app should react to it.
            std::ptr::null_mut()
        });
        if crate::hooks::is_set("CLIPCRAFT_TEST_RECORD") {
            ACTIVE.store(true, Ordering::Relaxed);
        }
        // The monitor stays for the life of the app.
        // SAFETY: called on the main thread (see above); the block returns either the event it
        // was given or null, as AppKit expects, and the monitor is never removed.
        let token = unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &block)
        };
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
    let from_monitor = SLOT.lock_or_recover().take();
    let from_window = ctx.input_mut(|i| {
        let m = i.modifiers;
        let found = i.events.iter().find_map(|e| match e {
            egui::Event::Key {
                key,
                physical_key,
                pressed: true,
                modifiers,
                ..
            } => Some((*key, *physical_key, *modifiers)),
            egui::Event::Copy => Some((Key::C, None, m)),
            egui::Event::Cut => Some((Key::X, None, m)),
            egui::Event::Paste(_) | egui::Event::PasteImage(_) => Some((Key::V, None, m)),
            _ => None,
        });
        i.events.retain(|e| {
            !matches!(
                e,
                egui::Event::Key { .. }
                    | egui::Event::Text(_)
                    | egui::Event::Copy
                    | egui::Event::Cut
                    | egui::Event::Paste(_)
                    | egui::Event::PasteImage(_)
            )
        });
        found
    });
    from_monitor.or_else(|| {
        let (key, physical, m) = from_window?;
        if key == Key::Escape && !Mods::from_egui(m).any_real() {
            Some(Captured::Cancel)
        } else if RAW.load(Ordering::Relaxed) {
            // The keymap's own rows name a key as the window matches it (`event_key`).
            let (name, shift) = event_key(key, physical, m, cfg!(target_os = "macos"))?;
            let mods = Mods::from_egui(m);
            capture(
                Mods {
                    shift: mods.shift || shift,
                    ..mods
                },
                &name,
            )
        } else {
            capture(Mods::from_egui(m), &key_name(key))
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
        if self.recorder.key.is_some() && !std::mem::take(&mut self.recorder.alive) {
            self.recorder.key = None;
        }
        // Only a row of Settings → Shortcuts hears every chord: the boxes for a global, folder or
        // snippet shortcut keep the rules of a global shortcut.
        RAW.store(hears_raw(self.recorder.key), Ordering::Relaxed);
        TAB_LEAVES.store(
            matches!(self.recorder.key, Some(RecKey::Keymap(id, _)) if is_global_row(id)),
            Ordering::Relaxed,
        );
        if self.recorder.key.is_none() {
            ACTIVE.store(false, Ordering::Relaxed);
            *SLOT.lock_or_recover() = None;
            self.recorder.recorded = None;
            self.recorder.refused = None;
            if self.recorder.suspended {
                self.recorder.suspended = false;
                self.apply_hotkeys();
            }
            return;
        }
        ACTIVE.store(true, Ordering::Relaxed);
        if !self.recorder.suspended {
            self.recorder.suspended = true;
            self.hotkeys.suspend();
        }
        match poll(ctx) {
            Some(Captured::Cancel) => {
                self.recorder.key = None;
                ACTIVE.store(false, Ordering::Relaxed);
            }
            Some(Captured::Combo(text)) => {
                // Test hook: CLIPCRAFT_TEST_RECORD prints what was captured and quits.
                if crate::hooks::is_set("CLIPCRAFT_TEST_RECORD") {
                    println!("captured {text}");
                    std::process::exit(0);
                }
                self.recorder.refused = None;
                self.recorder.recorded = Some(text);
            }
            Some(Captured::Refused(why)) => {
                // Keep recording, and say why those keys can't be used.
                self.recorder.refused = Some(why);
            }
            None => {}
        }
    }
}

impl RecorderState {
    /// A box that records a global shortcut: click it and press the keys, or use the keyboard
    /// button beside it to type the shortcut in a pop-over (for combinations another app already
    /// owns). The clear button's slot is kept even when there is nothing to clear, so recorders
    /// line up. Returns true when `value` changed (recorded, typed or removed).
    pub(crate) fn record_field(
        &mut self,
        ui: &mut egui::Ui,
        key: RecKey,
        value: &mut String,
        width: f32,
    ) -> bool {
        use crate::icons::Icon;
        use crate::theme::{self as th, Step, Weight, tok};
        use crate::widgets as w;
        let recording = self.key == Some(key);
        let mut changed = false;
        let pal = th::pal(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let held = if recording {
                held_modifiers(Mods::from_egui(ui.input(|i| i.modifiers)))
            } else {
                String::new()
            };
            let (text, color, step) = if recording && !held.is_empty() {
                // Show the modifiers as they are held, so it's clear the keys are being heard.
                (format!("{held}…"), pal.accent_text, Step::Body)
            } else if recording {
                (
                    t("Press the keys…  (Esc cancels)").to_string(),
                    pal.accent_text,
                    Step::Label,
                )
            } else if value.is_empty() {
                (
                    t("Click to record").to_string(),
                    pal.text_tertiary,
                    Step::Body,
                )
            } else {
                (platform::pretty_hotkey(value), pal.text_primary, Step::Body)
            };
            // The rest of the row: the keyboard button and the clear slot (32 each, 8 apart).
            let w_box = width
                .min(ui.available_width() - 2.0 * (tok::CONTROL_H + 8.0))
                .max(120.0);
            let (rect, r) =
                ui.allocate_exact_size(egui::vec2(w_box, tok::CONTROL_H), egui::Sense::click());
            let radius = th::control_radius();
            let hover = r.hovered();
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(radius),
                if hover && !recording {
                    pal.hover
                } else {
                    pal.surface
                },
            );
            let edge = if recording {
                egui::Stroke::new(2.0, pal.accent_fill)
            } else {
                egui::Stroke::new(tok::STROKE_CONTROL, pal.border_control)
            };
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(radius),
                edge,
                egui::StrokeKind::Inside,
            );
            th::text_elided(
                ui.painter(),
                rect.center(),
                egui::Align2::CENTER_CENTER,
                &text,
                th::font_at(ui.ctx(), step, Weight::Medium),
                color,
                rect.width() - 16.0,
            );
            th::accessible(
                ui,
                &r,
                rect,
                radius,
                egui::Role::Button,
                &text,
                Some(recording),
            );
            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() {
                self.key = if recording { None } else { Some(key) };
                self.alive = true;
            } else if recording {
                self.alive = true;
                // Clicking anywhere else stops recording.
                if r.clicked_elsewhere() {
                    self.key = None;
                }
            }
            // "Type the shortcut": tick the modifiers and choose the key (07-10).
            let button = w::icon_button(ui, Icon::Keyboard, "Type the shortcut");
            // The builder is shared with Settings → Shortcuts, which builds any chord: here it
            // builds only what can be a global shortcut.
            self.manual.raw = false;
            let hook = matches!(key, RecKey::Action(HotAction::History))
                && ui
                    .ctx()
                    .data_mut(|d| d.remove_temp::<bool>(type_shortcut_hook_id()))
                    .is_some();
            if let Some(text) =
                type_shortcut_popover(ui, &button, type_shortcut_id(key), &mut self.manual, hook)
            {
                *value = text;
                self.key = None;
                changed = true;
            }
            if !value.is_empty() {
                if w::ghost_icon_button(ui, Icon::Close, "Remove this shortcut").clicked() {
                    value.clear();
                    self.key = None;
                    changed = true;
                }
            } else {
                ui.allocate_exact_size(
                    egui::vec2(tok::CONTROL_H, tok::CONTROL_H),
                    egui::Sense::hover(),
                );
            }
        });
        if recording {
            if let Some(text) = self.recorded.take() {
                *value = text;
                self.key = None;
                changed = true;
            }
            if let Some(why) = &self.refused {
                w::status(ui, w::StatusKind::Danger, why);
            }
            let pal = th::pal(ui.ctx());
            ui.add(
                egui::Label::new(
                    RichText::new(t("If the keys do nothing, another app already uses that combination: use the keyboard button to type the shortcut."))
                        .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                        .color(pal.text_secondary),
                )
                .wrap(),
            );
            ui.ctx().request_repaint();
        }
        changed
    }
}

/// The pop-over of a recorder's "Type the shortcut" button.
fn type_shortcut_id(key: RecKey) -> egui::Id {
    egui::Id::unique(("type-the-shortcut", key))
}

/// The "Type the shortcut" pop-over under `button` (432 wide), toggled by it. Returns the
/// shortcut when "Use this shortcut" was pressed.
///
/// Its open state is kept here (`ctx.data`, under `popup_id`), not in egui's popup memory: egui
/// keeps one open popup at a time, so the key drop-down inside (a `ComboBox`, which opens through
/// that memory) would otherwise close the pop-over before a key could be picked. For the same
/// reason it closes itself on a click outside, and not while the key list is open (a click in
/// that list lands outside the pop-over's rectangle). Esc, Cancel and "Use this shortcut" close it
/// too.
pub(crate) fn type_shortcut_popover(
    ui: &mut egui::Ui,
    button: &egui::Response,
    popup_id: egui::Id,
    manual: &mut Manual,
    force_open: bool,
) -> Option<String> {
    use crate::theme::{self as th, tok};
    use crate::widgets as w;
    let ctx = ui.ctx().clone();
    let open_key = popup_id.with("open");
    let was_open = ctx.data(|d| d.get_temp::<bool>(open_key)).unwrap_or(false);
    let mut open = was_open;
    if button.clicked() {
        open = !open;
    }
    if force_open {
        open = true;
    }
    // A drop-down inside was open when this frame began: its clicks are its own.
    let list_open = egui::Popup::is_any_open(&ctx);
    let mut out = None;
    let shown = egui::Popup::from_response(button)
        .id(popup_id)
        .open_bool(&mut open)
        .width(tok::POPOVER_W_WIDE)
        .frame(w::popover_frame(&th::pal(&ctx)))
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .show(|ui| type_shortcut(ui, manual));
    if let Some(r) = shown {
        out = r.inner;
        let click_outside = ctx.input(|i| {
            i.pointer.any_click()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !r.response.rect.contains(p))
        });
        if was_open && !list_open && click_outside && !button.clicked() {
            open = false;
        }
    }
    if out.is_some() {
        open = false;
    }
    ctx.data_mut(|d| d.insert_temp(open_key, open));
    out
}

/// Check pictures only (`CLIPCRAFT_OPEN_POPOVER=type-shortcut`): the next "Open ClipCraft"
/// recorder drawn opens its pop-over.
pub fn type_shortcut_hook_id() -> egui::Id {
    egui::Id::unique("clipcraft-open-type-shortcut")
}

/// "Type the shortcut" (spec §6.4, frame 07-10): the title, why it exists, the four modifiers in
/// one row, the key, the shortcut as keycaps, Cancel and "Use this shortcut". Returns the
/// shortcut when it was used (and closes the pop-over).
pub(crate) fn type_shortcut(ui: &mut egui::Ui, b: &mut Manual) -> Option<String> {
    use crate::theme::{self as th, Step, Weight};
    use crate::widgets as w;
    let pal = th::pal(ui.ctx());
    ui.spacing_mut().item_spacing.y = 12.0;
    th::dialog_title(ui, t("Type the shortcut"));
    ui.add(
        egui::Label::new(
            RichText::new(t(
                "For combinations another app already uses: its key press never reaches ClipCraft.",
            ))
            .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
            .color(pal.text_secondary),
        )
        .wrap(),
    );
    let mac = cfg!(target_os = "macos");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        w::checkbox(
            ui,
            &mut b.mods.ctrl,
            if mac { "⌃ Control" } else { "Ctrl" },
            None,
        );
        w::checkbox(
            ui,
            &mut b.mods.alt,
            crate::theme::os_word(crate::theme::Word::Alt),
            None,
        );
        w::checkbox(
            ui,
            &mut b.mods.shift,
            if mac { "⇧ Shift" } else { "Shift" },
            None,
        );
        w::checkbox(
            ui,
            &mut b.mods.cmd,
            if mac {
                "⌘ Command"
            } else {
                platform::super_key_word(crate::keymap::os())
            },
            None,
        );
    });
    let checked = if b.raw {
        raw_text(b.mods, &b.key).map(Ok)
    } else {
        combo_check(b.mods, &b.key)
    };
    let built = checked.clone().and_then(Result::ok);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t("Key"))
                .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                .color(pal.text_secondary),
        );
        let current = if b.key.is_empty() {
            "—".to_string()
        } else {
            platform::key_label(&b.key)
        };
        w::select_named(
            ui,
            "type-shortcut-key",
            Some(t("Key")),
            &current,
            120.0,
            |ui| {
                for k in manual_keys() {
                    let label = platform::key_label(&k);
                    let flags = w::MenuFlags {
                        checked: Some(b.key == k),
                        ..Default::default()
                    };
                    if w::menu_item(ui, None, &label, None, flags).clicked() {
                        b.key = k;
                    }
                }
            },
        );
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| match &built {
                Some(text) => {
                    let keys = crate::views::hotkey_keys(text);
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for k in keys.iter().rev() {
                        w::keycap(ui, k);
                    }
                }
                None => {
                    ui.label(
                        RichText::new(t("Pick ⌃, ⌥ or ⌘ and a key."))
                            .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                            .color(pal.text_secondary),
                    );
                }
            },
        );
    });
    // A modifier and a key were picked but the rule refuses them (⌘V…): say why.
    if let (Some(Err(why)), true) = (&checked, b.mods.any_real()) {
        w::status(ui, w::StatusKind::Danger, &why.to_string());
    }
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let use_it = |ui: &mut egui::Ui| {
                ui.add_enabled_ui(built.is_some(), |ui| {
                    w::button(ui, w::Kind::Primary, "Use this shortcut")
                })
                .inner
            };
            // Right to left: the last button of the row comes first (spec §5.2 order).
            let (cancel, confirm) = if w::cancel_first(th::os()) {
                let c = use_it(ui);
                (w::button(ui, w::Kind::Secondary, "Cancel"), c)
            } else {
                let x = w::button(ui, w::Kind::Secondary, "Cancel");
                (x, use_it(ui))
            };
            if confirm.clicked() {
                out = built.clone();
                ui.close();
            }
            if cancel.clicked() {
                ui.close();
            }
        });
    });
    out
}

/// The by-hand shortcut builder's state.
#[derive(Default)]
pub struct Manual {
    pub mods: Mods,
    pub key: String,
    /// Build any chord, whether or not it could be a global shortcut (Settings → Shortcuts
    /// checks it with the keymap).
    pub raw: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use global_hotkey::hotkey::HotKey;
    use std::str::FromStr;

    fn egui_mods(ctrl: bool, alt: bool, shift: bool, cmd: bool) -> Modifiers {
        Modifiers {
            alt,
            ctrl,
            shift,
            mac_cmd: cmd && cfg!(target_os = "macos"),
            command: if cfg!(target_os = "macos") { cmd } else { ctrl },
        }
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
            assert!(
                HotKey::from_str(&text).is_ok(),
                "{text} should be a valid shortcut"
            );
        }
        #[cfg(target_os = "macos")]
        assert_eq!(
            shortcut_text(Key::P, egui_mods(true, false, true, true)).unwrap(),
            "Cmd+Ctrl+Shift+P"
        );
        // A plain letter (or Shift + letter) is refused; a function key alone is fine.
        assert!(shortcut_text(Key::P, egui_mods(false, false, true, false)).is_none());
        // So is a combination the system relies on (the same rule as imports and start-up).
        assert!(shortcut_text(Key::V, egui_mods(true, false, false, false)).is_none());
        #[cfg(target_os = "macos")]
        assert!(shortcut_text(Key::Space, egui_mods(false, false, false, true)).is_none());
        // ⌃Space and ⌥Space are ordinary launcher keys and stay allowed.
        assert!(shortcut_text(Key::Space, egui_mods(true, false, false, false)).is_some());
        assert!(shortcut_text(Key::Space, egui_mods(false, true, false, false)).is_some());
        let f5 = shortcut_text(Key::F5, egui_mods(false, false, false, false)).expect("F5 alone");
        assert!(HotKey::from_str(&f5).is_ok());
    }

    #[test]
    fn every_key_name_is_a_valid_shortcut() {
        let m = Mods {
            ctrl: true,
            alt: false,
            shift: true,
            cmd: true,
        };
        // Every macOS key position we know…
        for code in 0u16..130 {
            if let Some(name) = mac_key_name(code) {
                let text = combo_text(m, name).unwrap();
                assert!(
                    HotKey::from_str(&text).is_ok(),
                    "{text} (key code {code}) should be valid"
                );
            }
        }
        // …and every key offered by hand.
        for k in manual_keys() {
            let text = combo_text(m, &k).unwrap();
            assert!(HotKey::from_str(&text).is_ok(), "{text} should be valid");
        }
        // The system-level path: ⌃⇧⌘P (key code 35) and ⌃⇧⌘V (9, which the window turns into "paste").
        assert_eq!(
            mac_capture(35, m),
            Some(Captured::Combo("Cmd+Ctrl+Shift+P".into()))
        );
        assert_eq!(
            mac_capture(9, m),
            Some(Captured::Combo("Cmd+Ctrl+Shift+V".into()))
        );
        assert_eq!(mac_capture(53, Mods::default()), Some(Captured::Cancel));
        // Keys the rule refuses are not silently dropped: the recorder is told why.
        crate::i18n::set_language(crate::i18n::Language::English);
        let shift_p = mac_capture(
            35,
            Mods {
                shift: true,
                ..Default::default()
            },
        );
        assert!(
            matches!(&shift_p, Some(Captured::Refused(why)) if why.contains("fire while typing")),
            "{shift_p:?}"
        );
        let cmd_v = mac_capture(
            9,
            Mods {
                cmd: true,
                ..Default::default()
            },
        );
        assert!(
            matches!(&cmd_v, Some(Captured::Refused(why)) if why.contains("kept for the system")),
            "{cmd_v:?}"
        );
    }

    /// The error of `combo_check` reads exactly as the sentence `hotkeys::refused_text` made
    /// before it was typed (#281), for every kind of refusal.
    #[test]
    fn a_refused_combo_reads_as_the_sentence_the_recorder_showed() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let shift = Mods {
            shift: true,
            ..Default::default()
        };
        let cmd = Mods {
            cmd: true,
            ..Default::default()
        };
        for (m, key, text) in [
            (shift, "P", "Shift+P"),
            (cmd, "V", "Cmd+V"),
            (Mods::default(), "NoSuchKey", "NoSuchKey"),
        ] {
            let why = crate::hotkeys::check_shortcut(text).unwrap_err();
            let want = crate::hotkeys::refused_text(text, &why);
            let got = combo_check(m, key).unwrap().unwrap_err();
            assert_eq!(got.to_string(), want, "{text}");
            assert_eq!(capture(m, key), Some(Captured::Refused(want)), "{text}");
        }
        let keys = crate::platform::pretty_hotkey("Shift+P");
        assert_eq!(
            combo_check(shift, "P").unwrap().unwrap_err().to_string(),
            crate::i18n::tf(
                crate::theme::per_os(
                    "{} needs ⌘, ⌃ or ⌥, or it would fire while typing",
                    "{} needs Ctrl, Alt or Win, or it would fire while typing",
                ),
                &[&keys],
            )
        );
        assert_eq!(combo_check(Mods::default(), ""), None);
    }

    /// Pressing a refused combination in the window gives the reason, not nothing.
    #[test]
    fn a_refused_press_says_why() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        let m = egui_mods(true, false, false, false);
        raw.events.push(egui::Event::Key {
            key: Key::W,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: m,
        });
        let mut got = None;
        let mut out = ctx.run_ui(raw, |ui| {
            got = poll(ui.ctx());
        });
        out.textures_delta.clear();
        assert!(
            matches!(&got, Some(Captured::Refused(why)) if why.contains("kept for the system")),
            "{got:?}"
        );
    }

    #[test]
    fn copy_cut_paste_presses_are_recorded_too() {
        // ⌘⇧V reaches the window as a "paste" event, not a key; the recorder must still get it.
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::ModifiersChanged(egui_mods(
            false, false, true, true,
        )));
        raw.events
            .push(egui::Event::Paste("whatever is on the clipboard".into()));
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

    /// "Type the shortcut" (07-10): the four modifiers are named checkboxes, "Use this shortcut"
    /// stays disabled until a real modifier and a key are chosen, and pressing it gives the
    /// shortcut text.
    #[test]
    fn type_the_shortcut_builds_it_from_ticks_and_a_key() {
        use egui::accesskit::Role;
        let ctx = crate::theme::a11y_check::context();
        let mut m = Manual::default();
        let run = |m: &mut Manual, events: Vec<egui::Event>| {
            let mut got = None;
            let mut out = ctx.run_ui(crate::theme::a11y_check::input(events), |ui| {
                got = type_shortcut(ui, m);
            });
            out.textures_delta.clear();
            let nodes: Vec<(Role, Option<String>, bool, Option<egui::Rect>)> = out
                .platform_output
                .accesskit_update
                .take()
                .map(|u| {
                    u.nodes
                        .into_iter()
                        .map(|(_, n)| {
                            (
                                n.role(),
                                n.label().map(str::to_string),
                                n.is_disabled(),
                                n.bounds().map(|b| {
                                    egui::Rect::from_min_max(
                                        egui::pos2(b.x0 as f32, b.y0 as f32),
                                        egui::pos2(b.x1 as f32, b.y1 as f32),
                                    )
                                }),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            (got, nodes)
        };
        let (_, nodes) = run(&mut m, vec![]);
        let mac = cfg!(target_os = "macos");
        for name in if mac {
            ["⌃ Control", "⌥ Option", "⇧ Shift", "⌘ Command"]
        } else {
            [
                "Ctrl",
                "Alt",
                "Shift",
                platform::super_key_word(crate::keymap::os()),
            ]
        } {
            assert!(
                nodes
                    .iter()
                    .any(|(r, l, _, _)| *r == Role::CheckBox && l.as_deref() == Some(name)),
                "{name}"
            );
        }
        let use_it = |nodes: &[(Role, Option<String>, bool, Option<egui::Rect>)]| {
            nodes
                .iter()
                .find(|(r, l, _, _)| {
                    *r == Role::Button
                        && l.as_deref()
                            .is_some_and(|l| l == "Use this shortcut" || l == "Usar este atalho")
                })
                .cloned()
                .expect("the button")
        };
        assert!(use_it(&nodes).2, "disabled with nothing chosen");
        m.mods.shift = true;
        m.key = "R".into();
        let (_, nodes) = run(&mut m, vec![]);
        assert!(use_it(&nodes).2, "Shift alone is not enough");
        m.mods.ctrl = true;
        m.mods.alt = true;
        let (_, nodes) = run(&mut m, vec![]);
        let (_, _, disabled, rect) = use_it(&nodes);
        assert!(!disabled);
        let c = rect.unwrap().center();
        let button = |pressed| egui::Event::PointerButton {
            pos: c,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        run(&mut m, vec![egui::Event::PointerMoved(c)]);
        run(&mut m, vec![button(true)]);
        let (got, _) = run(&mut m, vec![button(false)]);
        assert_eq!(got.as_deref(), Some("Ctrl+Alt+Shift+R"));
        assert!(HotKey::from_str("Ctrl+Alt+Shift+R").is_ok());
    }

    /// The review's finding on #116: the pop-over and its key drop-down both used egui's popup
    /// memory, which keeps one open popup, so opening the key list closed the pop-over and no key
    /// could be picked. Here everything goes through the real controls, as a person would: open
    /// the pop-over with its button, tick ⌃ and ⌥, open the Key list, pick "D", press "Use this
    /// shortcut". The pop-over stays open throughout, and the result is a valid shortcut.
    #[test]
    fn type_the_shortcut_works_through_its_own_controls() {
        use egui::accesskit::Role;
        type Node = (
            Role,
            Option<String>,
            Option<String>,
            bool,
            Option<egui::Rect>,
        );
        let ctx = crate::theme::a11y_check::context();
        let mut m = Manual::default();
        let popup_id = egui::Id::unique("test-type-the-shortcut");
        let frame = |m: &mut Manual, events: Vec<egui::Event>| -> (Option<String>, Vec<Node>) {
            let mut got = None;
            let mut out = ctx.run_ui(crate::theme::a11y_check::input(events), |ui| {
                ui.add_space(20.0);
                let button = crate::widgets::icon_button(
                    ui,
                    crate::icons::Icon::Keyboard,
                    "Type the shortcut",
                );
                got = type_shortcut_popover(ui, &button, popup_id, m, false);
            });
            out.textures_delta.clear();
            let nodes = out
                .platform_output
                .accesskit_update
                .take()
                .map(|u| {
                    u.nodes
                        .into_iter()
                        .map(|(_, n)| {
                            let b = n.bounds().map(|b| {
                                egui::Rect::from_min_max(
                                    egui::pos2(b.x0 as f32, b.y0 as f32),
                                    egui::pos2(b.x1 as f32, b.y1 as f32),
                                )
                            });
                            (
                                n.role(),
                                n.label().map(str::to_string),
                                n.value().map(str::to_string),
                                n.is_disabled(),
                                b,
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            (got, nodes)
        };
        let find = |nodes: &[Node], role: Role, names: &[&str]| -> Option<Node> {
            nodes
                .iter()
                .find(|(r, l, v, _, _)| {
                    *r == role
                        && [l.as_deref(), v.as_deref()]
                            .into_iter()
                            .flatten()
                            .any(|s| names.contains(&s))
                })
                .cloned()
        };
        // Click at the centre of `rect`, over three frames (move, press, release); returns what
        // the last frame gave and the tree after it.
        let click = |m: &mut Manual, rect: egui::Rect| {
            let c = rect.center();
            let b = |pressed| egui::Event::PointerButton {
                pos: c,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(m, vec![egui::Event::PointerMoved(c)]);
            frame(m, vec![b(true)]);
            let (got, _) = frame(m, vec![b(false)]);
            let (_, nodes) = frame(m, vec![]);
            (got, nodes)
        };
        let use_names = ["Use this shortcut", "Usar este atalho"];
        let (_, nodes) = frame(&mut m, vec![]);
        assert!(
            find(&nodes, Role::Button, &use_names).is_none(),
            "closed at first"
        );
        let open = find(
            &nodes,
            Role::Button,
            &["Type the shortcut", "Digitar o atalho"],
        )
        .expect("the button")
        .4
        .unwrap();
        let (_, nodes) = click(&mut m, open);
        let (_, _, _, disabled, _) =
            find(&nodes, Role::Button, &use_names).expect("the pop-over opened");
        assert!(disabled, "nothing chosen yet");
        let mac = cfg!(target_os = "macos");
        for name in if mac {
            ["⌃ Control", "⌥ Option"]
        } else {
            ["Ctrl", "Alt"]
        } {
            let r = find(&nodes, Role::CheckBox, &[name])
                .expect(name)
                .4
                .unwrap();
            let (_, after) = click(&mut m, r);
            assert!(
                find(&after, Role::Button, &use_names).is_some(),
                "still open after ticking {name}"
            );
        }
        assert!(m.mods.ctrl && m.mods.alt);
        // The Key drop-down: open it, and the pop-over stays open with the list beside it.
        let (_, nodes) = frame(&mut m, vec![]);
        let select = nodes
            .iter()
            .find(|(r, ..)| *r == Role::ComboBox)
            .cloned()
            .expect("the Key drop-down")
            .4
            .unwrap();
        let (_, nodes) = click(&mut m, select);
        assert!(
            find(&nodes, Role::Button, &use_names).is_some(),
            "opening the key list keeps the pop-over open"
        );
        let d = find(&nodes, Role::MenuItemCheckBox, &["D"])
            .expect("the key list shows D")
            .4
            .unwrap();
        let (_, nodes) = click(&mut m, d);
        assert_eq!(m.key, "D");
        let (_, _, _, disabled, rect) =
            find(&nodes, Role::Button, &use_names).expect("still open after picking the key");
        assert!(!disabled, "a modifier and a key: ready");
        let (got, nodes) = click(&mut m, rect.unwrap());
        assert_eq!(got.as_deref(), Some("Ctrl+Alt+D"));
        assert!(HotKey::from_str("Ctrl+Alt+D").is_ok());
        assert!(
            find(&nodes, Role::Button, &use_names).is_none(),
            "using it closes the pop-over"
        );

        // A click outside closes it; Esc too.
        let (_, nodes) = click(&mut m, open);
        assert!(find(&nodes, Role::Button, &use_names).is_some());
        let (_, nodes) = click(
            &mut m,
            egui::Rect::from_center_size(egui::pos2(880.0, 580.0), egui::vec2(4.0, 4.0)),
        );
        assert!(
            find(&nodes, Role::Button, &use_names).is_none(),
            "a click outside closes it"
        );
        click(&mut m, open);
        let esc = |pressed| egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut m, vec![esc(true)]);
        frame(&mut m, vec![esc(false)]);
        let (_, nodes) = frame(&mut m, vec![]);
        assert!(
            find(&nodes, Role::Button, &use_names).is_none(),
            "Esc closes it"
        );
    }

    /// A keyboard layout as a fake: the character each Mac key code types with no modifier held
    /// (`charactersIgnoringModifiers`). Codes it does not list type what a US keyboard types.
    struct Layout(&'static [(u16, char)]);

    impl Layout {
        const US: Layout = Layout(&[]);
        /// French AZERTY: the keys printed A, Z, Q, W and M are where a US keyboard has Q, W, A,
        /// Z and ; (key codes 12, 13, 0, 6 and 41).
        const AZERTY: Layout = Layout(&[(12, 'a'), (13, 'z'), (0, 'q'), (6, 'w'), (41, 'm')]);

        fn typed(&self, code: u16) -> Option<char> {
            self.0
                .iter()
                .find(|(c, _)| *c == code)
                .map(|(_, ch)| *ch)
                .or_else(|| {
                    let name = mac_key_name(code)?;
                    (name.len() == 1).then(|| name.to_ascii_lowercase().chars().next())?
                })
        }

        /// What the window reports for pressing the key at `code`: the key it types, and the key
        /// at that place on a US keyboard (egui-winit sends both).
        fn event(&self, code: u16) -> Option<(Key, Option<Key>)> {
            window_event(code, &self.typed(code)?.to_string(), Mods::default())
        }
    }

    /// What egui-winit reports for the key at `code` typing `typed` (with ⌘ or ⌃ held, what
    /// `charactersIgnoringModifiers` gives, Shift included): the key egui has for the character,
    /// or else the key at that place (`logical_key.or(physical_key)`). With neither ⌘ nor ⌃ held,
    /// ⌥ changes the character (⌥P is π), which egui has no key for.
    fn window_event(code: u16, typed: &str, m: Mods) -> Option<(Key, Option<Key>)> {
        let physical = mac_key_name(code).and_then(Key::from_name);
        let alt_changes_it = m.alt && !m.ctrl && !m.cmd;
        let logical = Key::from_name(typed).filter(|_| !alt_changes_it);
        Some((logical.or(physical)?, physical))
    }

    /// The chord a press of `code` makes, recorded (by the Mac's key monitor) and as the window
    /// matches it.
    fn recorded_and_pressed(
        layout: &Layout,
        code: u16,
        m: Mods,
        typed_text: Option<String>,
    ) -> (
        Option<clipcraft_keymap::Chord>,
        Option<clipcraft_keymap::Chord>,
    ) {
        let typed = typed_text.or_else(|| layout.typed(code).map(String::from));
        let recorded = mac_recorded_key(code, typed.as_deref(), m).and_then(|(name, shift)| {
            raw_text(
                Mods {
                    shift: m.shift || shift,
                    ..m
                },
                &name,
            )
            .and_then(|t| clipcraft_keymap::Chord::parse(&t, clipcraft_keymap::Os::Mac))
        });
        let (key, physical) = window_event(code, typed.as_deref().unwrap_or_default(), m)
            .expect("a key of the layout");
        let mods = Modifiers {
            alt: m.alt,
            ctrl: m.ctrl,
            shift: m.shift,
            mac_cmd: m.cmd,
            command: m.cmd,
        };
        let pressed =
            crate::keymap::chord_from_event_on(clipcraft_keymap::Os::Mac, key, physical, mods)
                .map(crate::keymap::canonical);
        (recorded.map(crate::keymap::canonical), pressed)
    }

    /// On a Mac the recorder named a key by its place on a US keyboard while matching used the
    /// character it types, so on AZERTY ⌘A was recorded as ⌘Q and never fired (#376). Both now
    /// name the key the same way, on every layout, with every modifier that changes what it types.
    #[test]
    fn what_is_recorded_on_a_mac_is_what_fires_on_any_layout() {
        for (layout, name) in [(&Layout::US, "US"), (&Layout::AZERTY, "AZERTY")] {
            for code in 0u16..50 {
                let Some(key_name) = mac_key_name(code) else {
                    continue;
                };
                if key_name.len() != 1 || layout.event(code).is_none() {
                    continue; // named keys go by their place on every layout
                }
                for (ctrl, alt, shift, cmd) in [
                    (false, false, false, true),
                    (false, true, false, true),
                    (false, false, true, true),
                    (true, false, false, true),
                    (false, true, false, false),
                    (true, true, true, true),
                ] {
                    let m = Mods {
                        ctrl,
                        alt,
                        shift,
                        cmd,
                    };
                    let (recorded, pressed) = recorded_and_pressed(layout, code, m, None);
                    assert!(recorded.is_some(), "{name} code {code} {m:?} recorded");
                    assert_eq!(recorded, pressed, "{name} code {code} {m:?}");
                }
            }
        }
        // The case of the bug: the key printed A on AZERTY (code 12), with ⌘.
        let cmd = Mods {
            cmd: true,
            ..Mods::default()
        };
        let (recorded, _) = recorded_and_pressed(&Layout::AZERTY, 12, cmd, None);
        let a = clipcraft_keymap::Chord::parse("Cmd+A", clipcraft_keymap::Os::Mac);
        assert_eq!(recorded, a, "⌘ and the key printed A is ⌘A");
        // A global shortcut is registered by the key's place, so its box does not change.
        assert_eq!(mac_key_name(12), Some("Q"));
    }

    /// A row of Settings → Shortcuts for a shortcut that works from any app is recorded as the
    /// boxes of General are, by the key's place: the system registers it by the place. Heard
    /// "raw" (by what the key types), the key printed Z on a Mac's QWERTZ layout (code 16) was
    /// saved as Z and registered on the key printed Y. The in-app rows and "Find by keys" hear raw.
    #[test]
    fn a_global_row_of_the_shortcuts_page_is_recorded_by_the_keys_place() {
        for id in clipcraft_keymap::ACTIONS.iter().map(|a| a.id) {
            let raw = hears_raw(Some(RecKey::Keymap(id, 0)));
            assert_eq!(raw, !id.starts_with("global."), "{id}");
        }
        assert!(
            clipcraft_keymap::ACTIONS
                .iter()
                .any(|a| is_global_row(a.id))
        );
        assert!(hears_raw(Some(RecKey::Find)));
        assert!(!hears_raw(Some(RecKey::Action(HotAction::History))));
        assert!(!hears_raw(Some(RecKey::Snippet(1))));
        assert!(!hears_raw(None));
        // By place, code 16 is the key a US keyboard prints Y on, whatever it types.
        assert_eq!(mac_key_name(16), Some("Y"));
    }

    /// Characters egui has no key for (AZERTY's digit row, QWERTZ's and ABNT2's shifted symbols,
    /// Russian's ⇧2) arrive from the window as the key's place, so the recorder names them by it
    /// too: the AZERTY key printed 1 types `&`, and ⌘ with it was recorded as ⇧⌘7 and never fired.
    /// A key with no place on a US keyboard (ABNT2's `/?` key, code 94) is named by what it types.
    #[test]
    fn symbols_egui_has_no_key_for_go_by_the_place_on_every_layout() {
        let cmd = Mods {
            cmd: true,
            ..Mods::default()
        };
        let shift_cmd = Mods { shift: true, ..cmd };
        let mac = |t: &str| clipcraft_keymap::Chord::parse(t, clipcraft_keymap::Os::Mac);
        for (layout, code, m, typed, want) in [
            // AZERTY: the digit row types & é " ' ( § è ! ç à without Shift.
            ("AZERTY", 18, cmd, "&", "Cmd+1"),
            ("AZERTY", 19, cmd, "é", "Cmd+2"),
            ("AZERTY", 20, cmd, "\"", "Cmd+3"),
            ("AZERTY", 23, cmd, "(", "Cmd+5"),
            ("AZERTY", 29, cmd, "à", "Cmd+0"),
            ("AZERTY", 18, shift_cmd, "1", "Cmd+Shift+1"),
            ("AZERTY", 12, cmd, "a", "Cmd+A"),
            // QWERTZ: ⇧2 is ", ⇧6 is &, ⇧8 is (, and Z sits where US has Y.
            ("QWERTZ", 19, shift_cmd, "\"", "Cmd+Shift+2"),
            ("QWERTZ", 22, shift_cmd, "&", "Cmd+Shift+6"),
            ("QWERTZ", 28, shift_cmd, "(", "Cmd+Shift+8"),
            ("QWERTZ", 16, cmd, "z", "Cmd+Z"),
            ("QWERTZ", 27, cmd, "ß", "Cmd+Minus"),
            // ABNT2: ⇧ and the key left of 1 is ", the ç key, and the /? key.
            ("ABNT2", 50, shift_cmd, "\"", "Cmd+Shift+Backquote"),
            ("ABNT2", 41, cmd, "ç", "Cmd+Semicolon"),
            ("ABNT2", 94, cmd, "/", "Cmd+Slash"),
            ("ABNT2", 94, shift_cmd, "?", "Cmd+Question"),
            // Russian: ⇧2 is ", the letters are not Latin.
            ("Russian", 19, shift_cmd, "\"", "Cmd+Shift+2"),
            ("Russian", 0, cmd, "ф", "Cmd+A"),
        ] {
            let (recorded, pressed) =
                recorded_and_pressed(&Layout::US, code, m, Some(typed.into()));
            assert_eq!(recorded, pressed, "{layout} code {code} {m:?} {typed}");
            assert_eq!(recorded, mac(want), "{layout} code {code} {m:?} {typed}");
        }
    }

    /// A layout that types no Latin letter (Russian, Greek) is named by the key's place, as the
    /// window does when it finds no key for the character.
    #[test]
    fn a_layout_without_latin_letters_goes_by_the_place_of_the_key() {
        let cmd = Mods {
            cmd: true,
            ..Mods::default()
        };
        assert_eq!(
            mac_recorded_key(12, Some("й"), cmd),
            Some(("Q".to_string(), false))
        );
        assert_eq!(
            mac_recorded_key(36, Some("\r"), cmd),
            Some(("Enter".to_string(), false))
        );
        assert_eq!(
            mac_recorded_key(126, Some("\u{f700}"), cmd),
            Some(("ArrowUp".to_string(), false))
        );
    }

    /// ⇧⌘1 types "!": the window reports the key `!`, the recorder hears Shift and the key 1.
    /// The window's key was no key of the keymap, so the chord could be recorded and never fired
    /// (#376). Each shifted symbol is folded onto its key and the Shift it needs.
    #[test]
    fn a_shifted_digit_or_symbol_is_its_key_with_shift() {
        let shift_cmd = Modifiers {
            shift: true,
            mac_cmd: true,
            command: true,
            ..Modifiers::NONE
        };
        let heard = |key: Key| {
            crate::keymap::chord_from_event_on(clipcraft_keymap::Os::Mac, key, None, shift_cmd)
        };
        assert_eq!(
            heard(Key::Exclamationmark),
            clipcraft_keymap::Chord::parse("Cmd+Shift+1", clipcraft_keymap::Os::Mac)
        );
        assert_eq!(
            heard(Key::Colon),
            clipcraft_keymap::Chord::parse("Cmd+Shift+Semicolon", clipcraft_keymap::Os::Mac)
        );
        assert_eq!(
            heard(Key::OpenCurlyBracket),
            clipcraft_keymap::Chord::parse("Cmd+Shift+BracketLeft", clipcraft_keymap::Os::Mac)
        );
        assert_eq!(
            heard(Key::Plus),
            clipcraft_keymap::Chord::parse("Cmd+Shift+Equal", clipcraft_keymap::Os::Mac)
        );
        // The same key as the Mac's monitor hears it.
        let m = Mods {
            shift: true,
            cmd: true,
            ..Mods::default()
        };
        assert_eq!(
            mac_recorded_key(18, Some("!"), m),
            Some(("1".to_string(), true))
        );
        // Every shifted symbol of a US keyboard is a key the keymap knows.
        for c in "!@#$%^&*()_+{}|:\"<>?~".chars() {
            let (name, shift) = typed_key(c).expect("a key");
            assert!(shift, "{c}");
            assert!(
                clipcraft_keymap::Key::parse(&name).is_some(),
                "{c} is {name}"
            );
        }
        // And each plain one too, with no Shift of its own.
        for c in "abz09-=[]\\;',./`".chars() {
            let (name, shift) = typed_key(c).expect("a key");
            assert!(!shift, "{c}");
            assert!(
                clipcraft_keymap::Key::parse(&name).is_some(),
                "{c} is {name}"
            );
        }
    }

    /// The Super key is "Super" on Linux and "Win" on Windows, in the recorder's live preview
    /// and in a stored shortcut (P11, Q8 of docs/specs/shortcuts.md).
    #[test]
    fn the_super_key_is_named_for_the_system() {
        use clipcraft_keymap::Os;
        let held = Mods {
            cmd: true,
            shift: true,
            ..Mods::default()
        };
        assert_eq!(held_modifiers_on(Os::Linux, held), "Shift+Super+");
        assert_eq!(held_modifiers_on(Os::Windows, held), "Shift+Win+");
        assert_eq!(held_modifiers_on(Os::Mac, held), "⇧⌘");
    }
}
