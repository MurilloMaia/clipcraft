use super::*;
use eframe::egui::{Event, Key as K, Modifiers, RawInput};

/// The first key of `id` as an egui press: what a test sends to use the action.
pub(crate) fn first_press(id: &str) -> (K, Modifiers) {
    let chord = current().chords(id)[0];
    (
        egui_key(chord.key.name()).unwrap_or(K::Escape),
        egui_mods(&chord),
    )
}

/// The egui key that types the keymap key `name` with no Shift (`1`, `Comma`, `Enter`).
pub(crate) fn egui_key(name: &str) -> Option<K> {
    K::ALL.iter().copied().find(|k| {
        crate::shortcuts::event_key(*k, None, Modifiers::NONE, false)
            .is_some_and(|(n, shift)| n == name && !shift)
    })
}

/// The press of the chord `text` ("Mod+Alt+J"), as a test sends it.
pub(crate) fn chord_press(text: &str) -> (K, Modifiers) {
    let chord = Chord::parse(text, os()).expect("a chord");
    let key = egui_key(chord.key.name()).expect("a key egui knows");
    (key, egui_mods(&chord))
}

/// `st` with each of `changes` (an action's id and its one new key; "" for none) saved, as
/// the Shortcuts page saves them. For a test that hands the settings to an app, which builds
/// its keymap from them at the start of each frame.
pub(crate) fn remap_settings(st: &mut Settings, changes: &[(&str, &str)]) {
    let mut km = build(st);
    for (id, text) in changes {
        let chords = Chord::parse(text, os()).into_iter().collect();
        km.set(id, chords);
    }
    st.keymap = km.to_file(&st.keymap);
}

/// The live keymap changed as [`remap_settings`] says, for a test that reads keys without an
/// app; put back to the defaults when it is dropped.
pub(crate) struct Remapped;

impl Drop for Remapped {
    fn drop(&mut self) {
        install(build(&Settings::default()));
    }
}

pub(crate) fn remap(changes: &[(&str, &str)]) -> Remapped {
    let mut st = Settings::default();
    remap_settings(&mut st, changes);
    install(build(&st));
    Remapped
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
    let ctx = crate::theme::tests::a11y_check::context();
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

/// A key recorded as Shift+/ (the Mac's monitor) or "?" with Shift (the window) is the key
/// egui reports for ⌘?, so it works once saved.
#[test]
fn a_recorded_question_mark_is_the_pressed_one() {
    let pressed = chord_from_egui(
        K::Questionmark,
        Modifiers {
            shift: true,
            ..egui_mods(&Chord::parse("Mod+J", os()).unwrap())
        },
    )
    .unwrap();
    for text in [
        "CmdOrCtrl+Shift+Slash",
        "CmdOrCtrl+Shift+?",
        "CmdOrCtrl+Question",
    ] {
        let recorded = canonical(Chord::parse(text, os()).unwrap());
        assert_eq!(recorded, pressed, "{text}");
    }
    // A plain Shift+/ (no command key) is left as it is.
    let plain = Chord::parse("Shift+Slash", os()).unwrap();
    assert_eq!(canonical(plain), plain);
}

#[test]
fn labels_follow_the_keymap() {
    let l = shown("window.pause").unwrap();
    assert_eq!(l, current().chords("window.pause")[0].compact(os()));
    assert_eq!(shown("no.such.action"), None);
}

/// ⇧⌘1 is recorded as Shift, ⌘ and 1, and the window reports the press as the key `!`: a
/// symbol that is no key of the keymap, so the chord never fired (#376).
#[test]
fn a_shifted_digit_fires_the_action_it_was_given_to() {
    let mut st = Settings::default();
    let mut km = build(&st);
    let new = Chord::parse("Mod+Shift+1", os()).unwrap();
    km.set("window.pause", vec![new]);
    st.keymap = km.to_file(&st.keymap);
    install(build(&st));
    let shifted = Modifiers {
        shift: true,
        ..egui_mods(&Chord::parse("Mod+1", os()).unwrap())
    };
    assert!(frame(vec![press(K::Exclamationmark, shifted)], |ctx| take(
        ctx,
        "window.pause"
    )));
    install(build(&Settings::default()));
}
