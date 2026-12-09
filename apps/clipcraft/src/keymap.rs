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
pub(crate) fn chord_from_egui(key: egui::Key, mods: egui::Modifiers) -> Option<Chord> {
    let mut name = crate::shortcuts::key_name(key);
    let mut shift = mods.shift;
    // "?" is Shift+/ on a US keyboard and a key of its own on others: either way it is the one
    // key, with the Shift it needs not counted (as egui's own matching does).
    if key == egui::Key::Questionmark || (key == egui::Key::Slash && shift && mods.command) {
        name = "Question".to_string();
        shift = false;
    }
    // egui's `command` is ⌘ on a Mac and Ctrl elsewhere (a window system fills both it and
    // `mac_cmd` / `ctrl`; a test may set only `command`).
    let mac = os() == Os::Mac;
    Some(Chord::new(
        Mods {
            ctrl: mods.ctrl || (!mac && mods.command),
            alt: mods.alt,
            shift,
            meta: mac && (mods.mac_cmd || mods.command),
        },
        Key::parse(&name)?,
    ))
}

/// What the keymap needs to know about this moment: only whether a text field is being edited
/// (the settings that switch a binding on or off are not read by the screens that use `take`
/// yet).
fn state(typing: bool) -> State {
    State {
        typing,
        ..State::default()
    }
}

/// Take the press of `id`'s key from this frame's events, if there is one: the four modifiers
/// match exactly (`⌘P` is not `⇧⌘P`), and the press leaves the frame, with the character it
/// would have typed when it has ⌥ alone on a Mac (⌥P types π). For code that holds the input.
pub(crate) fn take_in(i: &mut egui::InputState, id: &str, typing: bool) -> bool {
    let km = current();
    let st = state(typing);
    let at = i.events.iter().position(|e| {
        matches!(
            e,
            egui::Event::Key { key, pressed: true, modifiers, .. }
                if chord_from_egui(*key, *modifiers)
                    .is_some_and(|c| km.matches(id, &c, &st))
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
    let os = km.os();
    match (km.bound(first).first(), km.bound(second).first()) {
        (Some(a), Some(b)) if a.chord.mods == b.chord.mods => {
            let all = a.chord.compact(os);
            let head = all.strip_suffix(&a.chord.key.label(os)).unwrap_or(&all);
            Some(format!(
                "{head}{} {}",
                a.chord.key.label(os),
                b.chord.key.label(os)
            ))
        }
        (Some(a), Some(b)) => Some(format!("{} / {}", a.chord.compact(os), b.chord.compact(os))),
        (Some(one), None) | (None, Some(one)) => Some(one.chord.compact(os)),
        (None, None) => None,
    }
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
    if chords.len() == ids.len() && chords.iter().all(|c| c.mods == first.mods) {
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
        let now = (file, texts);
        if self.keys.seen.as_ref() != Some(&now) {
            install(build(&st));
            self.keys.seen = Some(now);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use eframe::egui::{Event, Key as K, Modifiers, RawInput};

    /// The first key of `id` as an egui press: what a test sends to use the action.
    pub(crate) fn first_press(id: &str) -> (K, Modifiers) {
        let chord = current().chords(id)[0];
        let key = K::ALL
            .iter()
            .copied()
            .find(|k| crate::shortcuts::key_name(*k) == chord.key.name())
            .unwrap_or(K::Escape);
        (key, egui_mods(&chord))
    }

    /// The egui modifiers of `chord` on this system.
    pub(crate) fn egui_mods(c: &Chord) -> Modifiers {
        let mac = os() == Os::Mac;
        Modifiers {
            alt: c.mods.alt,
            ctrl: c.mods.ctrl,
            shift: c.mods.shift,
            mac_cmd: mac && c.mods.meta,
            command: if mac { c.mods.meta } else { c.mods.ctrl },
        }
    }

    pub(crate) fn press(key: K, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// One frame with these events; what `f` returns.
    pub(crate) fn frame<R>(events: Vec<Event>, f: impl FnOnce(&egui::Context) -> R) -> R {
        let ctx = crate::theme::a11y_check::context();
        let mut out = None;
        let mut f = Some(f);
        let mut output = ctx.run_ui(
            RawInput {
                events,
                ..RawInput::default()
            },
            |ui| {
                if let Some(f) = f.take() {
                    out = Some(f(ui.ctx()));
                }
            },
        );
        output.textures_delta.clear(); // nothing is painted in a test
        out.expect("the frame ran")
    }

    #[test]
    fn a_press_is_taken_only_with_exactly_its_modifiers() {
        // Pause is ⌥⌘P on a Mac and Ctrl+Alt+P elsewhere.
        let c = current().chords("window.pause")[0];
        let exact = egui_mods(&c);
        assert!(frame(vec![press(K::P, exact)], |ctx| take(
            ctx,
            "window.pause"
        )));
        // With Shift added, or without Alt, it is another key.
        let with_shift = Modifiers {
            shift: true,
            ..exact
        };
        assert!(!frame(vec![press(K::P, with_shift)], |ctx| take(
            ctx,
            "window.pause"
        )));
        let no_alt = Modifiers {
            alt: false,
            ..exact
        };
        assert!(!frame(vec![press(K::P, no_alt)], |ctx| take(
            ctx,
            "window.pause"
        )));
        // A press that is taken is gone from the frame.
        frame(vec![press(K::P, exact)], |ctx| {
            assert!(take(ctx, "window.pause"));
            assert!(!take(ctx, "window.pause"), "taken once");
        });
    }

    #[test]
    fn a_changed_key_works_and_the_old_one_does_not() {
        let mut st = Settings::default();
        let mut km = build(&st);
        let new = Chord::parse("Ctrl+Alt+J", os()).unwrap();
        km.set("window.pause", vec![new]);
        st.keymap = km.to_file(&st.keymap);
        install(build(&st));
        let old = current().default_chords("window.pause")[0];
        assert!(frame(vec![press(K::J, egui_mods(&new))], |ctx| take(
            ctx,
            "window.pause"
        )));
        assert!(!frame(vec![press(K::P, egui_mods(&old))], |ctx| take(
            ctx,
            "window.pause"
        )));
        install(build(&Settings::default()));
    }

    #[test]
    fn the_question_mark_is_one_key_with_or_without_shift() {
        let cmd = Modifiers {
            command: true,
            mac_cmd: os() == Os::Mac,
            ctrl: os() != Os::Mac,
            ..Modifiers::NONE
        };
        let a = chord_from_egui(K::Questionmark, Modifiers { shift: true, ..cmd });
        let b = chord_from_egui(K::Slash, Modifiers { shift: true, ..cmd });
        assert_eq!(a, b);
        assert_eq!(a.unwrap().key.name(), "Question");
        assert!(!a.unwrap().mods.shift);
    }

    #[test]
    fn labels_follow_the_keymap() {
        let l = shown("window.pause").unwrap();
        assert_eq!(l, current().chords("window.pause")[0].compact(os()));
        assert_eq!(shown("no.such.action"), None);
    }
}
