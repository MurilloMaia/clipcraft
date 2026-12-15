use super::*;
use crate::app::Tab;
use eframe::egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};

fn os() -> clipcraft_keymap::Os {
    crate::keymap::os()
}

fn chord(text: &str) -> Chord {
    Chord::parse(text, os()).unwrap()
}

/// A chord that is free in every scope on every system.
fn free() -> Chord {
    chord("Ctrl+Alt+J")
}

/// A row of a shortcut that works from any app saves only what the system can register:
/// its text goes into `hotkey_*`, which the global-shortcut library reads. ⇧ with the `/`
/// key stays "Shift+Slash" (an in-app row calls it `Question`, a name that library does not
/// have: the row showed the key as assigned and it never worked), and a chord named `?` is
/// refused with the reason instead of saved.
#[test]
fn a_global_row_saves_only_keys_the_system_can_register() {
    use crate::hotkeys::check_shortcut;
    for id in [
        "global.history",
        "global.snippets",
        "global.secrets",
        "global.clear",
        "global.settings",
        "global.queue_next",
    ] {
        // As the recorder of a global shortcut names ⇧ and the `/` key.
        let HeardChord::Chord(chord) = heard_chord(id, "Ctrl+Alt+Shift+Slash", os()) else {
            panic!("{id}: a chord the system registers");
        };
        let mut st = Settings::default();
        let mut km = crate::keymap::build(&st);
        let change = km.set(id, vec![chord]);
        write_back(&mut st, &km, &change);
        let mut read = st.clone();
        let field = global_field(&mut read, id).unwrap().clone();
        // The id only: CodeQL reads any field of `Settings` as possibly secret.
        assert!(check_shortcut(&field).is_ok(), "{id}");
        // Named by what it types (typed by hand, or heard from the window): not saved.
        for text in ["Ctrl+Alt+Shift+Questionmark", "Ctrl+Alt+Question"] {
            assert!(
                matches!(heard_chord(id, text, os()), HeardChord::Refused(..)),
                "{id}: {text}"
            );
        }
    }
    // An in-app row keeps the window's one spelling.
    let HeardChord::Chord(inside) = heard_chord("window.pause", "Ctrl+Shift+Slash", os()) else {
        panic!("an in-app chord");
    };
    assert_eq!(inside.key.name(), "Question");
    assert!(matches!(
        heard_chord("window.pause", "no such key", os()),
        HeardChord::Nothing
    ));
}

fn saved(heard: Heard) -> Change {
    match heard {
        Heard::Saved(change) => change,
        other => panic!("expected a saved change, got {other:?}"),
    }
}

fn ask(heard: Heard) -> Pending {
    match heard {
        Heard::Ask(p) => *p,
        other => panic!("expected a question, got {other:?}"),
    }
}

/// A free key is saved at once, written into the settings, and read back as it was.
#[test]
fn a_free_key_is_saved_and_written_back() {
    let mut st = Settings::default();
    let mut km = crate::keymap::build(&st);
    let change = saved(hear(&mut km, vec![], "window.pause", Some(0), free(), 1));
    write_back(&mut st, &km, &change);
    let json = serde_json::to_string(&st.keymap).unwrap();
    assert!(json.contains("window.pause"), "{json}");
    assert_eq!(crate::keymap::build(&st).chords("window.pause"), [free()]);
    // Undo: the keymap field goes away again.
    let mut km = crate::keymap::build(&st);
    km.revert(&change);
    write_back(&mut st, &km, &change);
    assert!(st.keymap.is_empty());
    assert!(
        !serde_json::to_string(&st).unwrap().contains("\"keymap\""),
        "a file with no change has no `keymap`"
    );
}

/// What cannot be used is said, and nothing is saved.
#[test]
fn a_refused_key_is_said_not_saved() {
    let st = Settings::default();
    let mut km = crate::keymap::build(&st);
    let paste = if os() == clipcraft_keymap::Os::Mac {
        chord("Cmd+V")
    } else {
        chord("Ctrl+V")
    };
    match hear(&mut km, vec![], "window.pause", Some(0), paste, 1) {
        Heard::Blocked(sentence) => assert!(!sentence.is_empty()),
        other => panic!("{other:?}"),
    }
    assert!(!km.is_changed("window.pause"));
    // Esc is never recorded.
    let esc = chord("Escape");
    assert!(matches!(
        hear(&mut km, vec![], "window.pause", Some(0), esc, 1),
        Heard::Blocked(_)
    ));
    // The key that is already there is no change.
    let own = km.chords("window.pause")[0];
    assert!(matches!(
        hear(&mut km, vec![], "window.pause", Some(0), own, 1),
        Heard::Same
    ));
}

/// A clash is asked about, never decided: Take leaves the other action with no key, Swap
/// trades the two, both as one change that Undo puts back whole.
#[test]
fn a_clash_is_asked_then_taken_or_swapped() {
    let st = Settings::default();
    let km = crate::keymap::build(&st);
    let pause = km.chords("window.pause")[0];
    let tab_one = km.chords("window.tab_1")[0];

    // Take: "Settings" gets pause's keys; pause has none.
    let mut take = km.clone();
    let mut p = ask(hear(
        &mut take,
        vec![],
        "window.settings",
        Some(0),
        pause,
        1,
    ));
    assert_eq!(p.report.clashes.len(), 1);
    assert_eq!(p.report.clashes[0].id, "window.pause");
    assert!(
        resolve(&mut take, &p).is_none(),
        "nothing is chosen for the person"
    );
    p.choice = Some(Choice::Take);
    let change = resolve(&mut take, &p).unwrap();
    assert_eq!(take.chords("window.settings"), [pause]);
    assert!(take.chords("window.pause").is_empty());
    let mut st2 = st.clone();
    write_back(&mut st2, &take, &change);
    assert_eq!(
        crate::keymap::build(&st2).chords("window.settings"),
        [pause]
    );
    take.revert(&change);
    assert_eq!(take.chords("window.pause"), [pause]);

    // Swap: tab 1 and pause trade keys.
    let mut swap = km.clone();
    let mut p = ask(hear(&mut swap, vec![], "window.pause", Some(0), tab_one, 2));
    assert!(p.can_swap);
    p.choice = Some(Choice::Swap);
    let change = resolve(&mut swap, &p).unwrap();
    assert_eq!(swap.chords("window.pause"), [tab_one]);
    assert_eq!(swap.chords("window.tab_1"), [pause]);
    swap.revert(&change);
    assert_eq!(swap.chords("window.pause"), [pause]);
    assert_eq!(swap.chords("window.tab_1"), [tab_one]);
}

/// A key that works from any app meets every screen: the window's own keys are checked
/// against it (C8), and a snippet's own shortcut is named.
#[test]
fn a_global_shortcut_is_checked_against_the_window_and_snippets() {
    let st = Settings::default();
    let mut km = crate::keymap::build(&st);
    let pause = km.chords("window.pause")[0];
    let p = ask(hear(&mut km, vec![], "global.settings", None, pause, 1));
    assert_eq!(p.report.clashes[0].id, "window.pause");
    let snippet = Dynamic {
        kind: OtherKind::Snippet(4),
        name: "Greeting".into(),
        chord: free(),
    };
    let p = ask(hear(
        &mut km,
        vec![snippet],
        "window.pause",
        Some(0),
        free(),
        2,
    ));
    assert_eq!(p.report.clashes[0].kind, OtherKind::Snippet(4));
    assert_eq!(p.report.clashes[0].name, "Greeting");
}

/// The six global shortcuts keep living in their old fields, in the old text form; a
/// default is written back as the text it always was.
#[test]
fn global_shortcuts_stay_in_their_old_fields() {
    let mut st = Settings::default();
    let mut km = crate::keymap::build(&st);
    let change = saved(hear(&mut km, vec![], "global.secrets", None, free(), 1));
    write_back(&mut st, &km, &change);
    assert_eq!(st.hotkey_secrets, free().stored());
    assert!(st.keymap.is_empty(), "global shortcuts are not in `keymap`");
    let change = saved(hear(
        &mut km,
        vec![],
        "global.history",
        Some(0),
        chord("Ctrl+Alt+V"),
        2,
    ));
    write_back(&mut st, &km, &change);
    assert_eq!(st.hotkey_history, chord("Ctrl+Alt+V").stored());
    let back = km.restore(Which::One("global.history"));
    write_back(&mut st, &km, &back);
    assert_eq!(st.hotkey_history, Settings::default().hotkey_history);
}

/// A key the system or a common app uses is allowed, with the warning, after one more step.
#[test]
fn a_warning_is_asked_about_before_it_is_saved() {
    let st = Settings::default();
    let mut km = crate::keymap::build(&st);
    let key = match os() {
        clipcraft_keymap::Os::Mac => chord("Cmd+H"),
        clipcraft_keymap::Os::Windows => chord("Alt+Space"),
        clipcraft_keymap::Os::Linux => chord("Alt+F2"),
    };
    let mut p = ask(hear(&mut km, vec![], "global.secrets", None, key, 1));
    assert!(p.report.clashes.is_empty() && !p.report.advice.is_empty());
    assert!(!km.is_changed("global.secrets"));
    p.choice = None;
    let change = resolve(&mut km, &p).unwrap();
    assert_eq!(km.chords("global.secrets"), [key]);
    assert!(!change.is_empty());
}

/// "Restore default" finds its keys taken by another action: it asks, and taking them
/// back gives the whole default back in one change, leaving the other without them.
#[test]
fn restoring_a_default_that_another_action_has_asks_first() {
    let st = Settings::default();
    let mut km = crate::keymap::build(&st);
    let default = km.chords("window.tab_1")[0];
    km.take("window.pause", Some(0), default);
    assert!(km.chords("window.tab_1").is_empty());
    assert_eq!(km.chords("window.pause"), [default]);
    let report = km.uses("window.tab_1", &default);
    assert_eq!(report.clashes.len(), 1);
    let mut p = Pending {
        id: "window.tab_1",
        index: None,
        chord: default,
        report,
        choice: Some(Choice::Take),
        can_swap: false,
        restoring: true,
        generation: 1,
    };
    let change = resolve(&mut km, &p).unwrap();
    assert_eq!(km.chords("window.tab_1"), [default]);
    assert!(
        !km.is_changed("window.tab_1"),
        "the default is not a change"
    );
    assert!(km.chords("window.pause").is_empty());
    km.revert(&change);
    assert!(km.chords("window.tab_1").is_empty());
    assert_eq!(km.chords("window.pause"), [default]);
    p.choice = None;
    assert!(resolve(&mut km, &p).is_none());
}

// ---- the page, with keys

fn frame(ctx: &egui::Context, app: &mut ShelfApp, t: f64, events: Vec<Event>) {
    let mut f = eframe::Frame::_new_kittest();
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1400.0))),
            time: Some(t),
            events,
            ..RawInput::default()
        },
        |ui| eframe::App::ui(app, ui, &mut f),
    );
    out.textures_delta.clear();
}

fn press(c: &Chord) -> Event {
    let (key, modifiers) = {
        let key = crate::keymap::tests::egui_key(c.key.name()).unwrap();
        (key, crate::keymap::tests::egui_mods(c))
    };
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Recording on the page: a free key is saved, a clash is asked about and Cancel (which has
/// the focus) changes nothing, Esc ends the recording, and a refused key is said while the
/// box goes on listening.
#[test]
fn recording_a_key_on_the_page() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = crate::app::tests::test_app(&ctx);
    app.tab = Tab::Settings;
    app.settings.section = super::super::Section::Shortcuts;
    let mut t = 1.0;
    let mut next = |app: &mut ShelfApp, events: Vec<Event>| {
        t += 0.1;
        frame(&ctx, app, t, events);
    };
    next(&mut app, vec![]);
    let pause = crate::keymap::current().chords("window.pause")[0];

    // A free key.
    app.recorder.key = Some(RecKey::Keymap("window.pause", 0));
    app.recorder.alive = true;
    next(&mut app, vec![]);
    next(&mut app, vec![press(&free())]);
    next(&mut app, vec![]);
    let km = crate::keymap::build(&app.store.lock().unwrap().settings);
    assert_eq!(km.chords("window.pause"), [free()]);
    assert!(app.recorder.key.is_none());

    // A clash: asked, not decided; Cancel changes nothing.
    app.recorder.key = Some(RecKey::Keymap("window.settings", 0));
    app.recorder.alive = true;
    next(&mut app, vec![]);
    let tab_two = km.chords("window.tab_2")[0];
    next(&mut app, vec![press(&tab_two)]);
    next(&mut app, vec![]);
    assert!(app.keys.editor.pending.is_some(), "the question is open");
    let st = app.store.lock().unwrap().settings.clone();
    assert_eq!(
        crate::keymap::build(&st).chords("window.tab_2"),
        [tab_two],
        "nothing was taken"
    );
    app.keys.editor.pending = None;

    // A refused key: said, and still listening.
    app.recorder.key = Some(RecKey::Keymap("window.settings", 0));
    app.recorder.alive = true;
    next(&mut app, vec![]);
    let paste = if crate::keymap::os() == clipcraft_keymap::Os::Mac {
        chord("Cmd+V")
    } else {
        chord("Ctrl+V")
    };
    next(&mut app, vec![press(&paste)]);
    next(&mut app, vec![]);
    assert!(app.recorder.refused.is_some());
    assert!(app.recorder.key.is_some(), "it goes on listening");
    // Esc ends it with nothing changed.
    next(
        &mut app,
        vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    next(&mut app, vec![]);
    assert!(app.recorder.key.is_none());
    let st = app.store.lock().unwrap().settings.clone();
    assert_eq!(
        crate::keymap::build(&st).chords("window.settings"),
        crate::keymap::build(&st).default_chords("window.settings")
    );
    let _ = pause;
}

/// Only a row of this page hears any chord: after recording here, the box for a folder's
/// global shortcut still refuses a plain letter (it would be taken from every app).
#[test]
fn the_other_recorders_keep_the_global_rules_after_this_page() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = crate::app::tests::test_app(&ctx);
    app.tab = Tab::Settings;
    app.settings.section = super::super::Section::Shortcuts;
    let mut t = 1.0;
    let mut next = |app: &mut ShelfApp, events: Vec<Event>| {
        t += 0.1;
        frame(&ctx, app, t, events);
    };
    next(&mut app, vec![]);
    app.recorder.key = Some(RecKey::Keymap("window.pause", 0));
    app.recorder.alive = true;
    next(&mut app, vec![]);
    next(&mut app, vec![]);
    app.recorder.key = Some(RecKey::Folder(1));
    app.recorder.alive = true;
    next(&mut app, vec![press(&chord("K"))]);
    assert_eq!(
        app.recorder.recorded, None,
        "a plain K is not a global shortcut"
    );
    assert!(app.recorder.refused.is_some());
}

/// A changed key is the one the window answers to, and the old one no longer is.
#[test]
fn a_remapped_key_works_in_the_window_and_the_old_one_does_not() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = crate::app::tests::test_app(&ctx);
    app.tab = Tab::History;
    let mut t = 1.0;
    let mut next = |app: &mut ShelfApp, events: Vec<Event>| {
        t += 0.1;
        frame(&ctx, app, t, events);
    };
    next(&mut app, vec![]);
    let mut st = app.store.lock().unwrap().settings.clone();
    let mut km = crate::keymap::build(&st);
    let old = km.chords("window.tab_3")[0];
    let new = chord("Ctrl+Alt+Shift+J");
    let change = km.set("window.tab_3", vec![new]);
    write_back(&mut st, &km, &change);
    app.store.lock().unwrap().settings = st;
    next(&mut app, vec![]);
    next(&mut app, vec![press(&old)]);
    assert_eq!(app.tab, Tab::History, "the old key does nothing");
    next(&mut app, vec![press(&new)]);
    assert_eq!(app.tab, Tab::Secrets, "the new one goes to the third tab");
}

/// The page open on Shortcuts, with a frame helper that counts time.
fn page() -> (egui::Context, ShelfApp) {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = crate::app::tests::test_app(&ctx);
    app.tab = Tab::Settings;
    app.settings.section = super::super::Section::Shortcuts;
    frame(&ctx, &mut app, 1.0, vec![]);
    (ctx, app)
}

/// Everything the page says to a screen reader or shows as text, in one string.
fn page_text(ctx: &egui::Context, app: &mut ShelfApp, t: f64) -> String {
    let mut f = eframe::Frame::_new_kittest();
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 4000.0))),
            time: Some(t),
            events: vec![],
            ..RawInput::default()
        },
        |ui| eframe::App::ui(app, ui, &mut f),
    );
    out.textures_delta.clear();
    let nodes = out
        .platform_output
        .accesskit_update
        .take()
        .map(|u| u.nodes)
        .unwrap_or_default();
    nodes
        .iter()
        .flat_map(|(_, n)| [n.label(), n.value()])
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}

/// "Find by keys": the next chord pressed is looked up, not saved, and the page lists what
/// has it; a key nothing has is free. ⌘Z takes back the last change; the fixed keys are
/// listed with their reasons.
#[test]
fn find_by_keys_undo_and_the_fixed_list() {
    let (ctx, mut app) = page();
    crate::i18n::set_language(crate::i18n::Language::English);
    let mut t = 2.0;
    let mut next = |app: &mut ShelfApp, events: Vec<Event>| {
        t += 0.1;
        frame(&ctx, app, t, events);
    };
    // Find: ⌘P is History's pin and the pop-up's, and Secrets' own pin.
    app.recorder.key = Some(RecKey::Find);
    app.recorder.alive = true;
    next(&mut app, vec![]);
    let pin = crate::keymap::current().chords("history.pin")[0];
    next(&mut app, vec![press(&pin)]);
    next(&mut app, vec![]);
    assert_eq!(
        app.keys.editor.find,
        Some(pin),
        "the chord is kept for the search"
    );
    assert!(app.recorder.key.is_none(), "and it stops listening");
    let st = app.store.lock().unwrap().settings.clone();
    assert!(st.keymap.is_empty(), "nothing is saved");
    // Time only moves forward, between `next`'s frames: egui fades the scroll bar by the time
    // between frames.
    let text = page_text(&ctx, &mut app, 2.35);
    assert!(text.contains("is used by 2 actions"), "{text}");
    assert!(text.contains("never work at the same time"), "{text}");
    // A key nothing has is free.
    app.keys.editor.find = Some(chord("Ctrl+Alt+Shift+F11"));
    let text = page_text(&ctx, &mut app, 2.36);
    assert!(text.contains("It is free."), "{text}");
    app.keys.editor.find = None;
    // The fixed keys and why.
    let text = page_text(&ctx, &mut app, 2.37);
    assert!(text.contains("Fixed shortcuts"), "{text}");
    assert!(text.contains("Esc always gets you out"), "{text}");
    // A change, then ⌘Z takes it back.
    app.recorder.key = Some(RecKey::Keymap("window.pause", 0));
    app.recorder.alive = true;
    next(&mut app, vec![]);
    next(&mut app, vec![press(&free())]);
    next(&mut app, vec![]);
    let km = crate::keymap::build(&app.store.lock().unwrap().settings);
    assert_eq!(km.chords("window.pause"), [free()]);
    assert_eq!(app.keys.editor.undo.len(), 1);
    let undo = crate::keymap::current().chords("window.undo_delete")[0];
    next(&mut app, vec![press(&undo)]);
    next(&mut app, vec![]);
    let km = crate::keymap::build(&app.store.lock().unwrap().settings);
    assert_eq!(
        km.chords("window.pause"),
        km.default_chords("window.pause"),
        "⌘Z put it back"
    );
    assert!(app.keys.editor.undo.is_empty());
}

/// "Restore this group" puts back a group's changed shortcuts and nothing else; the filter
/// shows what is changed.
#[test]
fn restore_this_group_and_the_filter() {
    use super::super::keymap_page::Filter;
    let (ctx, mut app) = page();
    crate::i18n::set_language(crate::i18n::Language::English);
    {
        let mut s = app.store.lock().unwrap();
        crate::keymap::tests::remap_settings(
            &mut s.settings,
            &[
                ("window.pause", "Mod+Alt+Shift+J"),
                ("history.pin", "Mod+Alt+Shift+K"),
            ],
        );
    }
    frame(&ctx, &mut app, 2.0, vec![]);
    app.keys.editor.filter = Filter::Changed;
    let text = page_text(&ctx, &mut app, 2.1);
    assert!(
        text.contains("Pause or resume saving") && text.contains("Pin / unpin"),
        "{text}"
    );
    assert!(
        !text.contains("Previous tab"),
        "only what changed is shown: {text}"
    );
    // Restore the window's group: Pause is back, Pin stays changed.
    let mut km = crate::keymap::build(&app.store.lock().unwrap().settings);
    let change = km.restore(clipcraft_keymap::Which::Group(Scope::Window));
    assert_eq!(change.steps.len(), 1);
    write_back(&mut app.store.lock().unwrap().settings, &km, &change);
    let km = crate::keymap::build(&app.store.lock().unwrap().settings);
    assert!(!km.is_changed("window.pause") && km.is_changed("history.pin"));
}

/// ← and → move between the chips of a row.
#[test]
fn arrows_move_between_the_chips_of_a_row() {
    let (ctx, mut app) = page();
    let mut t = 2.0;
    // One frame; the label of the control that has the focus (what a screen reader says).
    let mut next = |app: &mut ShelfApp, events: Vec<Event>| -> (Option<egui::Id>, String) {
        t += 0.1;
        let mut f = eframe::Frame::_new_kittest();
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1400.0))),
                time: Some(t),
                events,
                ..RawInput::default()
            },
            |ui| eframe::App::ui(app, ui, &mut f),
        );
        out.textures_delta.clear();
        let focused = ctx.memory(egui::Memory::focused);
        let label = focused
            .and_then(|id| {
                out.platform_output.accesskit_update.take().and_then(|u| {
                    u.nodes
                        .iter()
                        .find(|(n, _)| *n == id.accesskit_id())
                        .and_then(|(_, n)| n.label().map(str::to_string))
                })
            })
            .unwrap_or_default();
        (focused, label)
    };
    let key = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    next(&mut app, vec![]);
    // Tab until a chip of "Previous tab" has the focus.
    let mut first = None;
    for _ in 0..80 {
        let (id, label) = next(&mut app, vec![key(Key::Tab, Modifiers::NONE)]);
        if label.contains("Previous tab, shortcut") {
            first = id;
            break;
        }
    }
    let first = first.expect("Tab reaches the chips of Previous tab");
    // The row's own arrows take effect once the chip has had the focus for a frame.
    next(&mut app, vec![]);
    let (second, label) = next(&mut app, vec![key(Key::ArrowRight, Modifiers::NONE)]);
    assert_ne!(second, Some(first), "→ moved to the next chip");
    assert!(
        label.contains("Previous tab, shortcut"),
        "{label}: the row's second key"
    );
    next(&mut app, vec![]);
    let (back, _) = next(&mut app, vec![key(Key::ArrowLeft, Modifiers::NONE)]);
    assert_eq!(back, Some(first), "← moved back");
}

/// A global shortcut the system refused says so on its row, and "Test it" waits for the
/// press and says it was heard, without doing what the shortcut does.
#[test]
fn a_global_shortcut_that_did_not_register_says_so_and_can_be_tested() {
    use crate::hotkeys::{HotAction, HotTarget};
    let (ctx, mut app) = page();
    crate::i18n::set_language(crate::i18n::Language::English);
    app.hotkeys
        .failed
        .push(HotTarget::Action(HotAction::History));
    let text = page_text(&ctx, &mut app, 2.0);
    assert!(
        text.contains("Not working: another app or the system has"),
        "{text}"
    );
    assert!(text.contains("1 shortcut is not working"), "{text}");
    // Test it: a press is heard, and the pop-up does not open.
    app.keys.editor.testing = Some(("global.history", false));
    app.on_global_hotkey(&ctx, Some(HotTarget::Action(HotAction::History)));
    assert_eq!(app.keys.editor.testing, Some(("global.history", true)));
    assert!(app.popup.open.is_none(), "a test only listens");
    let text = page_text(&ctx, &mut app, 2.1);
    assert!(text.contains("Heard it."), "{text}");
}

/// #264: the shortcuts search compares without case or accents, so Turkish text is found
/// however it is typed: "İçerik" by "içerik", "İÇERİK", "icerik" or "ICERIK" (a plain
/// `to_lowercase` turns "İ" into "i" and a combining dot, and "I" into "i", not "ı").
#[test]
fn the_shortcut_search_finds_turkish_text_typed_in_any_case() {
    use crate::i18n::{Language, fold, set_language};
    set_language(Language::Turkish);
    let shown = crate::i18n::t("Content types");
    assert!(shown.starts_with('İ'), "{shown}");
    for typed in ["içerik", "İÇERİK", "icerik", "ICERIK", "  Içerik "] {
        assert!(
            action_matches(&fold(typed.trim()), "Content types", "General"),
            "{typed}"
        );
    }
    // The English name still finds it, and a word that is not there does not.
    assert!(action_matches(&fold("content"), "Content types", "General"));
    assert!(!action_matches(&fold("kopya"), "Content types", "General"));
    set_language(Language::English);
}

/// #265: the same search finds Ukrainian and Russian text typed in capitals, in lower case or
/// with a capital first, and does not take one letter for another that looks alike (й is not
/// и, ї is not і).
#[test]
fn the_shortcut_search_finds_cyrillic_text_typed_in_any_case() {
    use crate::i18n::{Language, fold, set_language, t};
    for (lang, shown, typed, other) in [
        (
            Language::Ukrainian,
            "Типи вмісту",
            ["ТИПИ", "типи", "Вміст"],
            "типі",
        ),
        (
            Language::Russian,
            "Типы данных",
            ["ТИПЫ", "типы", "Данных"],
            "типи",
        ),
    ] {
        set_language(lang);
        assert_eq!(t("Content types"), shown, "{lang:?}");
        for q in typed {
            assert!(
                action_matches(&fold(q), "Content types", "General"),
                "{lang:?}: {q}"
            );
        }
        assert!(!action_matches(&fold(other), "Content types", "General"));
        // The English name still finds it.
        assert!(action_matches(&fold("content"), "Content types", "General"));
    }
    set_language(Language::English);
}
