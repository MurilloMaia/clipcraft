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
mod tests;
