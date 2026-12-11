//! The app's side of the keymap (#366, docs/specs/shortcuts.md): the live `Keymap`, the
//! conversion between egui's key events and a `Chord`, and the two things every screen does
//! with it: *take* a key press (exact modifiers, the press leaves the frame) and *show* an
//! action's keys. `clipcraft-keymap` knows the defaults, the clashes and the person's changes;
//! nothing here decides what a key means.
//!
//! The keymap is kept per thread: egui runs on the main thread, and a test that remaps a key
//! on its own thread cannot change what another test sees.

use crate::store::Settings;
use clipcraft_keymap::{Chord, Desktop, Key, Keymap, Mods, Os, State};
use eframe::egui;
use std::cell::RefCell;
use std::sync::Arc;

thread_local! {
    static CURRENT: RefCell<Arc<Keymap>> = RefCell::new(Arc::new(build(&Settings::default())));
}

/// The system this build runs on, as the keymap knows it.
pub(crate) fn os() -> Os {
    match crate::theme::os() {
        crate::theme::Os::Mac => Os::Mac,
        crate::theme::Os::Windows => Os::Windows,
        crate::theme::Os::Gnome | crate::theme::Os::Kde => Os::Linux,
    }
}

/// The desktop on Linux (`XDG_CURRENT_DESKTOP`), for the warnings that depend on it.
fn desktop() -> Desktop {
    if cfg!(target_os = "linux") {
        Desktop::from_env_value(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
    } else {
        Desktop::Other
    }
}

/// The six global shortcuts' ids and where `Settings` keeps them.
pub(crate) fn global_fields(st: &Settings) -> [(&'static str, &str); 6] {
    [
        ("global.history", st.hotkey_history.as_str()),
        ("global.snippets", st.hotkey_snippets.as_str()),
        ("global.secrets", st.hotkey_secrets.as_str()),
        ("global.clear", st.hotkey_clear.as_str()),
        ("global.settings", st.hotkey_settings.as_str()),
        ("global.queue_next", st.hotkey_queue.as_str()),
    ]
}

/// The keymap `st` describes: the defaults of this system, the in-app changes in `st.keymap`
/// and the global shortcuts in their old fields.
pub(crate) fn build(st: &Settings) -> Keymap {
    Keymap::new(os(), desktop(), &st.keymap, &global_fields(st))
}

/// The keymap every screen reads.
pub(crate) fn current() -> Arc<Keymap> {
    CURRENT.with(|c| Arc::clone(&c.borrow()))
}

/// Make `km` the keymap every screen reads (from the next read on).
pub(crate) fn install(km: Keymap) {
    CURRENT.with(|c| *c.borrow_mut() = Arc::new(km));
}

/// The chord an egui key press is. None for a key the keymap has no name for. The Windows and
/// Super key is not seen by egui, so a press never has `meta` off a Mac.
#[cfg(test)]
pub(crate) fn chord_from_egui(key: egui::Key, mods: egui::Modifiers) -> Option<Chord> {
    chord_from_event(key, None, mods)
}

/// The chord of an egui key event, with the key's place on a US keyboard (`physical`) that a Mac
/// needs for ⌥ chords. Recording names a key by the same rule (`shortcuts::event_key`,
/// `shortcuts::mac_recorded_key`), so what is recorded is what fires.
pub(crate) fn chord_from_event(
    key: egui::Key,
    physical: Option<egui::Key>,
    mods: egui::Modifiers,
) -> Option<Chord> {
    chord_from_event_on(os(), key, physical, mods)
}

/// [`chord_from_event`] for a given system, so a test on one machine checks all three.
pub(crate) fn chord_from_event_on(
    os: Os,
    key: egui::Key,
    physical: Option<egui::Key>,
    mods: egui::Modifiers,
) -> Option<Chord> {
    // egui's `command` is ⌘ on a Mac and Ctrl elsewhere (a window system fills both it and
    // `mac_cmd` / `ctrl`; a test may set only `command`).
    let mac = os == Os::Mac;
    let (name, implied_shift) = crate::shortcuts::event_key(key, physical, mods, mac)?;
    Some(canonical(Chord::new(
        Mods {
            ctrl: mods.ctrl || (!mac && mods.command),
            alt: mods.alt,
            shift: mods.shift || implied_shift,
            meta: mac && (mods.mac_cmd || mods.command),
        },
        Key::parse(&name)?,
    )))
}

/// One spelling for the keys that have two: "?" is Shift+/ on a US keyboard and a key of its own
/// on others, so ⌘? is always `Question` with the Shift it needs not counted (as egui's own
/// matching does), whether it came from egui ("?" with Shift) or from the recorder (the Mac's
/// key monitor names the key "/" with Shift, and the window names it "?" with Shift).
pub(crate) fn canonical(mut c: Chord) -> Chord {
    let named = |n: &str| Key::parse(n);
    if Some(c.key) == named("Question") {
        c.mods.shift = false;
    } else if Some(c.key) == named("Slash")
        && c.mods.shift
        && (c.mods.ctrl || c.mods.meta)
        && let Some(q) = named("Question")
    {
        c.key = q;
        c.mods.shift = false;
    }
    c
}

/// The settings that switch a binding on or off, as of this frame (`sync_keymap` sets them): the
/// Vim letters, "hold ⌥ to delete it" and "hold ⇧ to paste it and then delete it".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) vim_keys: bool,
    pub(crate) alt_deletes: bool,
    pub(crate) shift_paste_deletes: bool,
}

thread_local! {
    static FLAGS: std::cell::Cell<Flags> = const { std::cell::Cell::new(Flags {
        vim_keys: false,
        alt_deletes: false,
        shift_paste_deletes: false,
    }) };
}

/// Tell the keymap which settings are on (from the next read on).
pub(crate) fn set_flags(flags: Flags) {
    FLAGS.with(|f| f.set(flags));
}

/// The flags in force.
pub(crate) fn flags() -> Flags {
    FLAGS.with(std::cell::Cell::get)
}

/// What the keymap needs to know about this moment: whether a text field is being edited and
/// which settings are on.
pub(crate) fn state(typing: bool) -> State {
    let f = flags();
    State {
        typing,
        vim_keys: f.vim_keys,
        alt_deletes: f.alt_deletes,
        shift_paste_deletes: f.shift_paste_deletes,
    }
}

/// Take the press of `id`'s key from this frame's events, if there is one: the four modifiers
/// match exactly (`⌘P` is not `⇧⌘P`), and the press leaves the frame, with the character it
/// would have typed when it has ⌥ alone on a Mac (⌥P types π). For code that holds the input.
/// A key that works in one place only (the pop-up's `⌥P`) is not read here: see [`take_scoped`].
pub(crate) fn take_in(i: &mut egui::InputState, id: &str, typing: bool) -> bool {
    take_with(i, id, &state(typing), None)
}

/// [`take_in`] on a screen of its own (`Scope::Popup`): the keys of the action that work only
/// there count too.
pub(crate) fn take_scoped(
    i: &mut egui::InputState,
    id: &str,
    typing: bool,
    scope: clipcraft_keymap::Scope,
) -> bool {
    take_with(i, id, &state(typing), Some(scope))
}

/// [`take_in`] with the state given: a screen that knows better than the settings (a test, or
/// the Vim letters only while no field has the keys).
pub(crate) fn take_with(
    i: &mut egui::InputState,
    id: &str,
    st: &State,
    scope: Option<clipcraft_keymap::Scope>,
) -> bool {
    let km = current();
    let at = i.events.iter().position(|e| {
        matches!(
            e,
            egui::Event::Key { key, physical_key, pressed: true, modifiers, .. }
                if chord_from_event(*key, *physical_key, *modifiers)
                    .is_some_and(|c| km.matches_in(id, &c, st, scope))
        )
    });
    let Some(at) = at else {
        return false;
    };
    if let egui::Event::Key { modifiers, .. } = i.events.remove(at)
        && modifiers.alt
        && !modifiers.ctrl
        && !modifiers.mac_cmd
        && !modifiers.command
    {
        i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
    }
    true
}

/// Is the key of `id` pressed in this frame's events? Nothing is taken: for a place that only
/// looks (a dialog closing on Esc while the text field it holds ends its own editing).
pub(crate) fn pressed_in(i: &egui::InputState, id: &str) -> bool {
    let km = current();
    let st = state(false);
    i.events.iter().any(|e| {
        matches!(
            e,
            egui::Event::Key { key, physical_key, pressed: true, modifiers, .. }
                if chord_from_event(*key, *physical_key, *modifiers)
                    .is_some_and(|c| km.matches_in(id, &c, &st, None))
        )
    })
}

/// A fixed mnemonic letter (the letters of the "Paste as" chooser): the bare key, as it is
/// shown. Not an action of the keymap: the person cannot change what the list shows.
pub(crate) fn take_letter_in(i: &mut egui::InputState, key: egui::Key) -> bool {
    i.consume_key(egui::Modifiers::NONE, key)
}

/// [`take_in`] for code that holds the context.
pub(crate) fn take(ctx: &egui::Context, id: &str) -> bool {
    let typing = ctx.text_edit_focused();
    ctx.input_mut(|i| take_in(i, id, typing))
}

/// Does this stored global shortcut (`CmdOrCtrl+Shift+V`) take paste from most Linux terminals?
/// Said in the welcome and in Settings → Shortcuts on Linux (Q1 of docs/specs/shortcuts.md: the
/// default is not changed until it has been tried on GNOME and KDE).
pub(crate) fn takes_terminal_paste(text: &str) -> bool {
    os() == Os::Linux
        && Chord::parse(text, Os::Linux).is_some_and(|c| {
            clipcraft_keymap::advice(Os::Linux, desktop(), &c, &[clipcraft_keymap::Scope::Global])
                .iter()
                .any(|n| n.id == "global_paste_linux")
        })
}

/// The first key of `id` as shown on this computer (`⌥⌘P`, `Ctrl+Alt+P`); None when it has no
/// key (the person removed it).
pub(crate) fn shown(id: &str) -> Option<String> {
    current().shown(id)
}

/// The keys of `id` for a sentence: as shown, or "(no key)" when the person removed them, so a
/// sentence never has a hole in it.
pub(crate) fn key_or_none(id: &str) -> String {
    shown(id).unwrap_or_else(|| crate::i18n::t("(no key)").to_string())
}

/// [`pair_label`] for a sentence: "(no key)" when neither action has a key.
pub(crate) fn pair_or_none(first: &str, second: &str) -> String {
    pair_label(first, second).unwrap_or_else(|| crate::i18n::t("(no key)").to_string())
}

/// [`run_label`] of the nine "Use item" actions for a sentence (`⌘1–9`).
pub(crate) fn quick_or_none() -> String {
    run_label(&crate::keys::QUICK).unwrap_or_else(|| crate::i18n::t("(no key)").to_string())
}

/// The second key of `id` (`⌃N` for "Move down" on a Mac), or "(no key)".
pub(crate) fn second_or_none(id: &str) -> String {
    let km = current();
    km.bound(id).get(1).map_or_else(
        || crate::i18n::t("(no key)").to_string(),
        |b| b.chord.compact(km.os()),
    )
}

/// The key of "Use item `n`" (1 to 9) as shown; None when it has none or `n` is out of range.
pub(crate) fn quick(n: usize) -> Option<String> {
    shown(crate::keys::QUICK.get(n.checked_sub(1)?)?)
}

/// The first key of `id` as a menu accelerator (`CmdOrCtrl+Comma`, `Ctrl+Alt+K`), for the
/// tray menu; the command key is written the way the menu library reads it on every system.
pub(crate) fn accelerator(id: &str) -> Option<String> {
    let km = current();
    let c = km.bound(id).first()?.chord;
    let command = if km.os() == Os::Mac {
        c.mods.meta
    } else {
        c.mods.ctrl
    };
    let mut parts: Vec<&str> = Vec::new();
    if command {
        parts.push("CmdOrCtrl");
    }
    if c.mods.ctrl && km.os() == Os::Mac {
        parts.push("Ctrl");
    }
    if c.mods.alt {
        parts.push("Alt");
    }
    if c.mods.shift {
        parts.push("Shift");
    }
    if c.mods.meta && km.os() != Os::Mac {
        parts.push("Super");
    }
    parts.push(c.key.name());
    Some(parts.join("+"))
}

/// The keys of two actions that go together, written once when they share their modifiers
/// (`⌥⌘← →`), else side by side (`⌥⌘← / ⌃⇥`). None when neither has a key.
pub(crate) fn pair_label(first: &str, second: &str) -> Option<String> {
    let km = current();
    pair_of(
        &km,
        km.bound(first).first().map(|b| b.chord),
        km.bound(second).first().map(|b| b.chord),
    )
}

/// The second key of each of two actions that go together (`⌃N P`: the keys beside the arrows).
pub(crate) fn second_pair_label(first: &str, second: &str) -> Option<String> {
    let km = current();
    pair_of(
        &km,
        km.bound(first).get(1).map(|b| b.chord),
        km.bound(second).get(1).map(|b| b.chord),
    )
}

fn pair_of(km: &Keymap, first: Option<Chord>, second: Option<Chord>) -> Option<String> {
    let os = km.os();
    match (first, second) {
        (Some(a), Some(b)) if a.mods == b.mods => {
            let all = a.compact(os);
            let head = all.strip_suffix(&a.key.label(os)).unwrap_or(&all);
            Some(format!("{head}{} {}", a.key.label(os), b.key.label(os)))
        }
        (Some(a), Some(b)) => Some(format!("{} / {}", a.compact(os), b.compact(os))),
        (Some(one), None) | (None, Some(one)) => Some(one.compact(os)),
        (None, None) => None,
    }
}

/// The first key of each of several actions, the modifiers written once when they share them
/// (`⇧⌘H R G`), else each in turn. None when none has a key.
pub(crate) fn joined_label(ids: &[&str]) -> Option<String> {
    let km = current();
    let os = km.os();
    let chords: Vec<Chord> = ids
        .iter()
        .filter_map(|id| km.bound(id).first().map(|b| b.chord))
        .collect();
    let first = chords.first()?;
    if chords.iter().all(|c| c.mods == first.mods) {
        let all = first.compact(os);
        let head = all.strip_suffix(&first.key.label(os)).unwrap_or(&all);
        let keys: Vec<String> = chords.iter().map(|c| c.key.label(os)).collect();
        return Some(format!("{head}{}", keys.join(" ")));
    }
    Some(
        chords
            .iter()
            .map(|c| c.compact(os))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// The keys of a run of actions (`⌥⌘1–4`): the shared modifiers and the first and last key
/// when every action has one with the same modifiers, else each key in turn.
pub(crate) fn run_label(ids: &[&str]) -> Option<String> {
    let km = current();
    let os = km.os();
    let chords: Vec<Chord> = ids
        .iter()
        .filter_map(|id| km.bound(id).first().map(|b| b.chord))
        .collect();
    let (first, last) = (chords.first()?, chords.last()?);
    // One digit after another (`1 2 3 4`), with the same modifiers: written as a run.
    let digit = |c: &Chord| {
        c.key
            .name()
            .parse::<u32>()
            .ok()
            .filter(|_| c.key.name().len() == 1)
    };
    let consecutive = chords.iter().enumerate().all(|(n, c)| {
        digit(c)
            .zip(digit(first))
            .is_some_and(|(d, f)| d == f + n as u32)
    });
    if chords.len() == ids.len() && consecutive && chords.iter().all(|c| c.mods == first.mods) {
        let all = first.compact(os);
        let head = all.strip_suffix(&first.key.label(os)).unwrap_or(&all);
        return Some(format!(
            "{head}{}–{}",
            first.key.label(os),
            last.key.label(os)
        ));
    }
    Some(
        chords
            .iter()
            .map(|c| c.compact(os))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// What the live keymap was built from, so a change to the settings (an edit on the Shortcuts
/// page, a restored backup, "Start over", a file edited by hand) is noticed on the next frame.
#[derive(Default)]
pub(crate) struct KeysState {
    /// The Shortcuts page's own state: Undo, the question for a clash, the search.
    pub(crate) editor: crate::settings_ui::keymap_page::Editor,
    seen: Option<(clipcraft_model::keymap_file::KeymapFile, Vec<String>)>,
}

impl crate::app::ShelfApp {
    /// Rebuild the keymap every screen reads when what it is made of has changed. Run at the
    /// start of each frame. The person's own settings, also in practice mode.
    pub(crate) fn sync_keymap(&mut self) {
        use crate::sync::LockExt;
        let (file, texts, st) = {
            let s = self.real_store().lock_or_recover();
            (
                s.settings.keymap.clone(),
                global_fields(&s.settings)
                    .iter()
                    .map(|(_, t)| (*t).to_string())
                    .collect::<Vec<_>>(),
                s.settings.clone(),
            )
        };
        set_flags(Flags {
            vim_keys: st.vim_keys,
            alt_deletes: st.alt_deletes,
            shift_paste_deletes: st.shift_paste_deletes,
        });
        let now = (file, texts);
        if self.keys.seen.as_ref() != Some(&now) {
            install(build(&st));
            self.keys.seen = Some(now);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
