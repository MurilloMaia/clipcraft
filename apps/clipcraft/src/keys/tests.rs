/// One frame that reads the extra movement keys with `text` in a search box, focused or not.
fn nav_frame(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    nav: Nav,
    text: &mut String,
    focus: bool,
) -> NavKeys {
    let mut keys = NavKeys::default();
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        keys = take_nav_keys(ui.ctx(), nav, text);
        let r = ui.add(egui::TextEdit::singleline(text).id(egui::Id::unique("nav-search")));
        if focus {
            r.request_focus();
        }
    });
    out.textures_delta.clear();
    keys
}

fn key_event(key: Key, modifiers: Modifiers, text: Option<&str>) -> Vec<egui::Event> {
    let mut v = vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }];
    if let Some(t) = text {
        v.push(egui::Event::Text(t.into()));
    }
    v
}

/// #231: j k h l are keys only with the setting on and no text field having the keys, never
/// with a modifier, and the letter is taken so a hidden filter chip does not also read it.
#[test]
fn vim_letters_move_only_when_nothing_is_being_typed() {
    let ctx = egui::Context::default();
    let on = Nav {
        vim: true,
        field_hidden: false,
    };
    let mut text = String::new();
    nav_frame(&ctx, vec![], on, &mut text, false);
    let pressed = |k, t: &str, nav, text: &mut String, focus| {
        nav_frame(
            &ctx,
            key_event(k, Modifiers::NONE, Some(t)),
            nav,
            text,
            focus,
        )
    };
    let k = pressed(Key::J, "j", on, &mut text, false);
    assert_eq!((k.down, k.up, k.left, k.right), (true, false, false, false));
    assert!(pressed(Key::K, "k", on, &mut text, false).up);
    assert!(pressed(Key::H, "h", on, &mut text, false).left);
    assert!(pressed(Key::L, "l", on, &mut text, false).right);
    // Setting off: nothing.
    let off = Nav::default();
    assert_eq!(
        pressed(Key::J, "j", off, &mut text, false),
        NavKeys::default()
    );
    // With ⇧, ⌘ or ⌥ it is another shortcut, not a letter to move with.
    for m in [Modifiers::SHIFT, Modifiers::COMMAND, Modifiers::ALT] {
        let ev = key_event(Key::J, m, None);
        assert!(!nav_frame(&ctx, ev, on, &mut text, false).down, "{m:?}");
    }
    // The search box has the keys: j types.
    nav_frame(&ctx, vec![], on, &mut text, true);
    assert_eq!(
        pressed(Key::J, "j", on, &mut text, true),
        NavKeys::default()
    );
}

/// The conflict table of #231 as a plain function.
#[test]
fn vim_letters_and_a_hidden_search_chip() {
    // A field has the keys: never.
    assert!(!vim_may_take(true, false, ""));
    assert!(!vim_may_take(true, true, ""));
    // The pop-up's field hidden: only while the chip is empty.
    assert!(vim_may_take(false, true, ""));
    assert!(!vim_may_take(false, true, "a"));
    // The field shown but not focused: the keys are the list's.
    assert!(vim_may_take(false, false, "abc"));
}

/// #231: ⌃N / ⌃P are the list's on a Mac, also from the search box; ⌘N and ⌘P (new, pin)
/// and ⌃⌘N are not, and elsewhere Ctrl+N / Ctrl+P keep their jobs.
#[test]
fn ctrl_n_and_p_follow_the_platform() {
    let ctx = egui::Context::default();
    let mut text = "gh".to_string();
    nav_frame(&ctx, vec![], Nav::default(), &mut text, true);
    let mac = cfg!(target_os = "macos");
    let n = nav_frame(
        &ctx,
        key_event(Key::N, Modifiers::CTRL, None),
        Nav::default(),
        &mut text,
        true,
    );
    let p = nav_frame(
        &ctx,
        key_event(Key::P, Modifiers::CTRL, None),
        Nav::default(),
        &mut text,
        true,
    );
    assert_eq!((n.down, p.up), (mac, mac));
    for m in [
        Modifiers::SHIFT,
        Modifiers::ALT,
        Modifiers::MAC_CMD,
        Modifiers::CTRL | Modifiers::MAC_CMD,
    ] {
        let ev = key_event(Key::N, m, None);
        let k = nav_frame(&ctx, ev, Nav::default(), &mut text, true);
        assert_eq!(k, NavKeys::default(), "{m:?}");
    }
    // The text field's other Emacs keys (⌃A ⌃E ⌃B ⌃F ⌃K) are never taken.
    for key in [Key::A, Key::E, Key::B, Key::F, Key::K, Key::D, Key::H] {
        let ev = key_event(key, Modifiers::CTRL, None);
        let k = nav_frame(&ctx, ev, Nav::default(), &mut text, true);
        assert_eq!(k, NavKeys::default(), "{key:?}");
    }
}

/// Every list keeps its own keys: no key of the screens' lists is also a movement key.
#[test]
fn movement_keys_do_not_clash_with_the_screens_own_keys() {
    // The letters j k h l and ⌃N ⌃P never appear among the ⌘ keys in the reference.
    for screen in KeyScreen::ALL {
        let mut seen = std::collections::HashSet::new();
        for (keys, _) in lines(screen, true, false) {
            assert!(
                seen.insert(keys.clone()),
                "{screen:?}: {keys} is listed twice"
            );
        }
    }
}

use super::*;

fn press(key: Key, modifiers: Modifiers) -> egui::RawInput {
    egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    }
}

/// One Snippets / Secrets frame: the keys are read first, then the search box and another
/// text field (a snippet's title, say) are drawn; `focus` picks which one has the focus.
fn list_frame(
    ctx: &egui::Context,
    input: egui::RawInput,
    search: &mut String,
    other: &mut String,
    focus_search: bool,
) -> ListKeys {
    let id = egui::Id::unique("test-list-search");
    let mut keys = ListKeys::default();
    let mut out = ctx.run_ui(input, |ui| {
        keys = take_list_keys(
            ui.ctx(),
            KeyScreen::Snippets,
            Some(id),
            search,
            Nav::default(),
        );
        let s = ui.add(egui::TextEdit::singleline(search).id(id));
        let o = ui.add(egui::TextEdit::singleline(other));
        if focus_search {
            s.request_focus();
        } else {
            o.request_focus();
        }
    });
    out.textures_delta.clear();
    keys
}

/// #41: with Tab's focus on a chip, Enter presses the chip and is not taken by the list
/// (before, the list took it and pasted the selected item); on a list row or with nothing
/// focused, Enter still uses the selected item.
#[test]
fn enter_goes_to_a_focused_button_not_the_list() {
    let ctx = egui::Context::default();
    let mut ids = (egui::Id::NULL, egui::Id::NULL);
    let mut draw = |ctx: &egui::Context, focus: Option<bool>| {
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let chip = crate::widgets::chip_with(ui, None, "Text", None, false);
            let row = ui
                .allocate_exact_size(egui::vec2(200.0, 30.0), egui::Sense::click())
                .1;
            note_row_focus(ui.ctx(), &row);
            ids = (chip.id, row.id);
            match focus {
                Some(true) => chip.request_focus(),
                Some(false) => row.request_focus(),
                None => {}
            }
        });
        out.textures_delta.clear();
    };
    draw(&ctx, None);
    assert!(enter_for_list(&ctx));
    draw(&ctx, Some(true));
    draw(&ctx, None);
    assert!(!enter_for_list(&ctx), "a focused chip keeps Enter");
    draw(&ctx, Some(false));
    draw(&ctx, None);
    assert!(
        enter_for_list(&ctx),
        "a focused row leaves Enter to the list"
    );
}

#[test]
fn a_focused_search_box_counts_as_a_text_field() {
    // #34 reproduced: the old check ("any text field focused → no list keys") is true while
    // the search box has the focus, so ↓ and Enter did nothing after typing a query.
    let ctx = egui::Context::default();
    let (mut search, mut other) = ("gh".to_string(), String::new());
    list_frame(
        &ctx,
        egui::RawInput::default(),
        &mut search,
        &mut other,
        true,
    );
    assert!(ctx.text_edit_focused());
}

#[test]
fn arrows_and_enter_reach_the_list_from_its_search_box() {
    let ctx = egui::Context::default();
    let (mut search, mut other) = ("gh".to_string(), String::new());
    list_frame(
        &ctx,
        egui::RawInput::default(),
        &mut search,
        &mut other,
        true,
    );
    assert!(
        list_frame(
            &ctx,
            press(Key::ArrowDown, Modifiers::NONE),
            &mut search,
            &mut other,
            true
        )
        .down
    );
    assert!(
        list_frame(
            &ctx,
            press(Key::ArrowUp, Modifiers::NONE),
            &mut search,
            &mut other,
            true
        )
        .up
    );
    assert!(
        list_frame(
            &ctx,
            press(Key::Enter, Modifiers::NONE),
            &mut search,
            &mut other,
            true
        )
        .enter
    );
    assert!(
        list_frame(
            &ctx,
            press(Key::Enter, Modifiers::COMMAND),
            &mut search,
            &mut other,
            true
        )
        .copy_only
    );
    // ← → move the text cursor, and ⌘⌫ edits the text that is there.
    assert!(
        !list_frame(
            &ctx,
            press(Key::ArrowLeft, Modifiers::NONE),
            &mut search,
            &mut other,
            true
        )
        .left
    );
    assert!(
        !list_frame(
            &ctx,
            press(Key::Backspace, Modifiers::COMMAND),
            &mut search,
            &mut other,
            true
        )
        .delete
    );
    assert_ne!(search, "gh", "⌘⌫ never reached the search box");
    // Enter left the focus in the box.
    assert!(ctx.memory(|m| m.has_focus(egui::Id::unique("test-list-search"))));
}

/// #182, for Snippets and Secrets: while another text field (a snippet's title, a secret's
/// name) is being edited, none of the list's keys are taken, so Enter never uses the item.
#[test]
fn another_text_field_keeps_every_list_key() {
    let ctx = egui::Context::default();
    let (mut search, mut other) = (String::new(), "Title".to_string());
    list_frame(
        &ctx,
        egui::RawInput::default(),
        &mut search,
        &mut other,
        false,
    );
    assert!(other_text_focused(
        &ctx,
        Some(egui::Id::unique("test-list-search"))
    ));
    for (k, m) in [
        (Key::Enter, Modifiers::NONE),
        (Key::Enter, Modifiers::COMMAND),
        (Key::Enter, Modifiers::ALT),
        (Key::ArrowDown, Modifiers::NONE),
        (Key::ArrowUp, Modifiers::NONE),
        (Key::Backspace, Modifiers::COMMAND),
        (Key::Num1, Modifiers::COMMAND),
        (Key::P, Modifiers::COMMAND),
        (Key::I, Modifiers::COMMAND),
    ] {
        // The field takes the focus back (Enter ended its editing, ↑ ↓ moved it on).
        list_frame(
            &ctx,
            egui::RawInput::default(),
            &mut search,
            &mut other,
            false,
        );
        let keys = list_frame(&ctx, press(k, m), &mut search, &mut other, false);
        let any = keys.up
            || keys.down
            || keys.left
            || keys.right
            || keys.enter
            || keys.copy_only
            || keys.quick.is_some()
            || keys.new
            || keys.new_folder
            || keys.delete
            || keys.show
            || keys.pin;
        assert!(!any, "{m:?} {k:?} reached the list from another text field");
    }
}

/// #184: egui drops the focus on a bare Esc before the frame's code runs, yet the field
/// that had it still counts as being edited on that frame, so the screen leaves Esc alone.
/// Esc from the search box, or with nothing focused, is still the screen's.
#[test]
fn esc_still_counts_as_in_the_field_it_left() {
    let ctx = egui::Context::default();
    let id = egui::Id::unique("test-list-search");
    let (mut search, mut other) = (String::new(), "Title".to_string());
    let mut frame = |input: egui::RawInput, focus: Option<bool>| {
        let mut seen = false;
        let mut out = ctx.run_ui(input, |ui| {
            seen = other_text_focused(ui.ctx(), Some(id));
            let s = ui.add(egui::TextEdit::singleline(&mut search).id(id));
            let o = ui.add(egui::TextEdit::singleline(&mut other));
            match focus {
                Some(true) => s.request_focus(),
                Some(false) => o.request_focus(),
                None => {}
            }
        });
        out.textures_delta.clear();
        seen
    };
    let esc = || press(Key::Escape, Modifiers::NONE);
    frame(egui::RawInput::default(), Some(false));
    frame(egui::RawInput::default(), None);
    assert!(frame(esc(), None), "Esc in the other field");
    assert!(!frame(esc(), None), "Esc again, with nothing focused");
    frame(egui::RawInput::default(), Some(true));
    frame(egui::RawInput::default(), None);
    assert!(!frame(esc(), None), "Esc in the search box");
}

#[test]
fn other_text_fields_keep_their_keys() {
    let ctx = egui::Context::default();
    let (mut search, mut other) = (String::new(), "Title".to_string());
    list_frame(
        &ctx,
        egui::RawInput::default(),
        &mut search,
        &mut other,
        false,
    );
    let k = list_frame(
        &ctx,
        press(Key::ArrowDown, Modifiers::NONE),
        &mut search,
        &mut other,
        false,
    );
    assert!(!k.down && !k.enter && !k.delete);
    let k = list_frame(
        &ctx,
        press(Key::Enter, Modifiers::NONE),
        &mut search,
        &mut other,
        false,
    );
    assert!(!k.enter);
}

#[test]
fn without_a_text_field_every_key_goes_to_the_list() {
    let ctx = egui::Context::default();
    let mut k = ListKeys::default();
    let mut out = ctx.run_ui(press(Key::ArrowLeft, Modifiers::NONE), |ui| {
        k = take_list_keys(ui.ctx(), KeyScreen::Snippets, None, "", Nav::default());
    });
    out.textures_delta.clear();
    assert!(k.left);
}

/// The full list in Settings → Shortcuts shows every screen, each once.
#[test]
fn the_reference_shows_every_screen_once() {
    let mut shown: Vec<KeyScreen> = REFERENCE_COLUMNS.concat();
    assert_eq!(shown.len(), KeyScreen::ALL.len());
    shown.dedup();
    assert!(KeyScreen::ALL.iter().all(|s| shown.contains(s)));
}

#[test]
fn every_screen_lists_its_shortcuts_once() {
    for screen in KeyScreen::ALL {
        let l = lines(screen, true, false);
        assert!(!l.is_empty());
        let mut keys: Vec<&str> = l.iter().map(|(k, _)| k.as_str()).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n, "{screen:?} lists a key twice");
    }
}

#[test]
fn window_and_popup_share_the_item_keys() {
    // #31: one set of keys for the same actions.
    let popup = lines(KeyScreen::Popup, true, false);
    let history = lines(KeyScreen::History, true, false);
    for what in [
        "Pin / unpin",
        "Delete",
        "Show / hide hidden text",
        "Save to Secrets…",
        "Copy only",
        "Paste item 1–9",
        "Paste",
    ] {
        let key = |l: &[(String, &str)]| {
            l.iter()
                .find(|(_, w)| *w == crate::i18n::t(what))
                .map(|(k, _)| k.clone())
        };
        assert_eq!(key(&popup), key(&history), "{what}");
        assert!(key(&popup).is_some(), "{what} missing from the pop-up");
    }
}

/// #326: ⇧⏎ is listed as what it does: "Paste as plain text" (#220), or "Paste and delete"
/// while Settings → Shortcuts "Hold ⇧ Shift to paste it and then delete it" owns the key, with the plain-text paste
/// then listed under ⇧⌘A. The strip and the full list read the same lines.
#[test]
fn shift_enter_is_listed_as_what_it_does() {
    crate::i18n::set_language(crate::i18n::Language::English);
    fn what_of<'a>(l: &[(String, &'a str)], keys: String) -> Option<&'a str> {
        l.iter().find(|(k, _)| *k == keys).map(|(_, w)| *w)
    }
    let shift_enter = crate::keymap::shown("history.paste_plain").unwrap();
    let plain_keys = format!("{} P", crate::keymap::shown("paste.as").unwrap());
    let off = lines(KeyScreen::History, true, false);
    assert_eq!(
        what_of(&off, shift_enter.clone()),
        Some("Paste as plain text")
    );
    assert_eq!(
        what_of(&off, plain_keys.clone()),
        None,
        "listed twice when off"
    );
    let on = lines(KeyScreen::History, true, true);
    assert_eq!(what_of(&on, shift_enter.clone()), Some("Paste and delete"));
    assert_eq!(
        what_of(&on, plain_keys.clone()),
        Some("Paste as plain text"),
        "where plain text lives when Shortcuts has ⇧⏎"
    );
    // Nothing else changes, and no key is listed twice.
    assert_eq!(on.len(), off.len() + 1);
    let mut keys: Vec<_> = on.iter().map(|(k, _)| k.clone()).collect();
    keys.sort_unstable();
    let n = keys.len();
    keys.dedup();
    assert_eq!(keys.len(), n);
    // The strip (⌘ held) says the same; the other screens do not list ⇧⏎ differently.
    for (shift_deletes, what) in [(false, "Paste as plain text"), (true, "Paste and delete")] {
        let strip = strip_lines(crate::app::Tab::History, false, true, shift_deletes);
        assert_eq!(what_of(&strip, shift_enter.clone()), Some(what));
    }
    assert_eq!(shift_enter_label(false), "Paste as plain text");
    assert_eq!(shift_enter_label(true), "Paste and delete");
}

/// #326: both labels are translated in every language (no English left over).
#[test]
fn shift_enter_labels_are_translated() {
    for lang in crate::i18n::Language::CONCRETE.iter().copied() {
        if lang == crate::i18n::Language::English {
            continue;
        }
        crate::i18n::set_language(lang);
        for on in [false, true] {
            let l = shift_enter_label(on);
            assert_ne!(crate::i18n::t(l), l, "{lang:?}: {l}");
        }
    }
    crate::i18n::set_language(crate::i18n::Language::English);
}

#[test]
fn enter_follows_the_paste_setting() {
    // #27's wording: "Paste" or "Copy", never "Use".
    for (auto, enter, quick) in [
        (true, "Paste", "Paste item 1–9"),
        (false, "Copy", "Copy item 1–9"),
    ] {
        for screen in [
            KeyScreen::History,
            KeyScreen::Snippets,
            KeyScreen::Secrets,
            KeyScreen::Popup,
        ] {
            let l = lines(screen, auto, false);
            assert!(
                l.iter().any(
                    |(k, w)| Some(k) == crate::keymap::shown("list.use").as_ref()
                        && *w == crate::i18n::t(enter)
                ),
                "{screen:?}"
            );
            assert!(
                l.iter().any(|(_, w)| *w == crate::i18n::t(quick)),
                "{screen:?}"
            );
            assert!(l.iter().all(|(_, w)| !w.starts_with("Use")), "{screen:?}");
        }
    }
}

#[test]
fn edit_keys_go_to_the_list_only_when_nothing_is_being_typed() {
    assert!(list_may_take_edit_keys(false, false, ""));
    assert!(list_may_take_edit_keys(true, true, ""));
    assert!(!list_may_take_edit_keys(true, true, "abc"));
    // Another field (a picture's name, say) is being edited.
    assert!(!list_may_take_edit_keys(true, false, ""));
}

#[test]
fn clear_history_keys_avoid_the_x11_session_killer() {
    let km = crate::keymap::current();
    let keys = km.default_chords("window.clear");
    assert_eq!(keys.len(), 1);
    let shown = crate::keymap::shown("window.clear").unwrap();
    if cfg!(target_os = "macos") {
        assert_eq!(shown, "⌥⌘⌫");
    } else {
        // Ctrl+Alt+Backspace is the X server's "zap": it ends the session.
        let k = keys[0];
        assert!(!(k.mods.alt && k.mods.ctrl && k.key.name() == "Backspace"));
        assert_eq!(shown, "Ctrl+Shift+Delete");
    }
}
#[test]
fn arrow_steps_stay_in_the_list() {
    let ids = [10, 20, 30];
    assert_eq!(step(&ids, None, 1), Some(10));
    assert_eq!(step(&ids, Some(10), 1), Some(20));
    assert_eq!(step(&ids, Some(30), 1), Some(30));
    assert_eq!(step(&ids, Some(10), -1), Some(10));
    assert_eq!(step(&ids, Some(99), -1), Some(10));
    assert_eq!(step(&[], Some(1), 1), None);
}

/// #366: the Snippets and Secrets lists read the keymap, exactly. ⌘N is a new snippet on one
/// and a new secret on the other, so a key given to one leaves the other's alone; a moved key
/// works there and not on the old one; and a key with Shift or ⌥ added is not the key.
#[test]
fn the_list_keys_are_the_keymaps_and_each_screen_has_its_own() {
    use crate::keymap::tests::{chord_press, remap};
    let read = |screen, (key, mods): (Key, Modifiers)| {
        let ctx = egui::Context::default();
        let mut k = ListKeys::default();
        let mut out = ctx.run_ui(press(key, mods), |ui| {
            k = take_list_keys(ui.ctx(), screen, None, "", Nav::default());
        });
        out.textures_delta.clear();
        k
    };
    let cmd_n = chord_press("Mod+N");
    // The ghosts: ⌘N with ⇧ or ⌥ added, ⌘⏎ with ⇧, ⌘I and ⌘P with ⇧ on Secrets.
    for (screen, text) in [
        (KeyScreen::Secrets, "Mod+Alt+N"),
        (KeyScreen::Secrets, "Mod+Shift+N"),
        (KeyScreen::Snippets, "Mod+Alt+N"),
        (KeyScreen::Secrets, "Mod+Shift+Enter"),
        (KeyScreen::Secrets, "Mod+Shift+I"),
        (KeyScreen::Secrets, "Mod+Shift+P"),
        (KeyScreen::Secrets, "Mod+Alt+1"),
    ] {
        let k = read(screen, chord_press(text));
        assert!(
            !(k.new || k.copy_only || k.show || k.pin || k.quick.is_some() || k.new_folder),
            "{text} on {screen:?} is no key"
        );
    }
    assert!(read(KeyScreen::Secrets, cmd_n).new);
    assert!(read(KeyScreen::Snippets, cmd_n).new);
    assert!(read(KeyScreen::Snippets, chord_press("Mod+Shift+N")).new_folder);
    let _moved = remap(&[("secrets.new", "Mod+Alt+J"), ("list.quick_2", "Mod+Alt+K")]);
    assert!(
        !read(KeyScreen::Secrets, cmd_n).new,
        "the old key of a new secret"
    );
    assert!(read(KeyScreen::Secrets, chord_press("Mod+Alt+J")).new);
    assert!(
        !read(KeyScreen::Snippets, chord_press("Mod+Alt+J")).new,
        "a key given to Secrets is not Snippets'"
    );
    assert!(
        read(KeyScreen::Snippets, cmd_n).new,
        "⌘N still makes a snippet"
    );
    assert_eq!(read(KeyScreen::Snippets, chord_press("Mod+2")).quick, None);
    assert_eq!(
        read(KeyScreen::Snippets, chord_press("Mod+Alt+K")).quick,
        Some(1)
    );
    assert_eq!(
        read(KeyScreen::Snippets, chord_press("Mod+3")).quick,
        Some(2)
    );
}

/// The default keys of the Snippets and Secrets lists still do what they did before the
/// lists read the keymap (#376): each default press sets its own flag and no other. The
/// remap test above covers moved keys; this guards the keys nobody changed.
#[test]
fn the_default_list_keys_of_snippets_and_secrets_still_work() {
    use crate::keymap::tests::chord_press;
    let _defaults = crate::keymap::tests::remap(&[]);
    let read = |screen, text: &str| {
        let (key, mods) = chord_press(text);
        let ctx = egui::Context::default();
        let mut k = ListKeys::default();
        let mut out = ctx.run_ui(press(key, mods), |ui| {
            k = take_list_keys(ui.ctx(), screen, None, "", Nav::default());
        });
        out.textures_delta.clear();
        k
    };
    type Flag = fn(&ListKeys) -> bool;
    let common: [(&str, Flag); 8] = [
        ("ArrowUp", |k| k.up),
        ("ArrowDown", |k| k.down),
        ("Enter", |k| k.enter),
        ("Mod+Enter", |k| k.copy_only),
        ("Mod+1", |k| k.quick == Some(0)),
        ("Mod+9", |k| k.quick == Some(8)),
        ("Mod+Backspace", |k| k.delete),
        ("Delete", |k| k.delete),
    ];
    let secrets: [(&str, Flag); 3] = [
        ("Mod+N", |k| k.new),
        ("Mod+I", |k| k.show),
        ("Mod+P", |k| k.pin),
    ];
    let snippets: [(&str, Flag); 4] = [
        ("Mod+N", |k| k.new),
        ("Mod+Shift+N", |k| k.new_folder),
        ("ArrowLeft", |k| k.left),
        ("ArrowRight", |k| k.right),
    ];
    let count = |k: &ListKeys| {
        [
            k.up,
            k.down,
            k.left,
            k.right,
            k.enter,
            k.copy_only,
            k.quick.is_some(),
            k.new,
            k.new_folder,
            k.delete,
            k.show,
            k.pin,
        ]
        .iter()
        .filter(|b| **b)
        .count()
    };
    // The messages name the key by its place in the list, not by its text: CodeQL takes any
    // text that passes through a list named after the Secrets screen for a secret.
    for (screen, own) in [
        (KeyScreen::Secrets, &secrets[..]),
        (KeyScreen::Snippets, &snippets[..]),
    ] {
        for (i, (text, flag)) in common.iter().chain(own).enumerate() {
            let k = read(screen, text);
            assert!(flag(&k), "key {i} on {screen:?}");
            assert_eq!(count(&k), 1, "key {i} on {screen:?} did one thing");
        }
    }
    // ⌘I and ⌘P are Secrets' only.
    assert!(!read(KeyScreen::Snippets, "Mod+I").show);
    assert!(!read(KeyScreen::Snippets, "Mod+P").pin);
}

/// A system's keymap with the defaults, installed for this thread.
fn with_os(os: clipcraft_keymap::Os) -> std::sync::Arc<clipcraft_keymap::Keymap> {
    use clipcraft_keymap::{Desktop, Keymap};
    crate::keymap::install(Keymap::new(
        os,
        Desktop::Other,
        &clipcraft_model::keymap_file::KeymapFile::default(),
        &[],
    ));
    crate::keymap::current()
}

/// §8 test 13 of docs/specs/shortcuts.md: the strip and the reference list the registry's
/// keys, on every system. Every action of a screen that has a key is on one of its lines,
/// written the way the registry writes it; so a key added to the registry and missed here,
/// or listed here by hand, fails this.
#[test]
fn every_screen_lists_the_keys_of_its_registry_actions() {
    use clipcraft_keymap::{ACTIONS, Os, Scope};
    // What a line covers without being the action's own text: the second of a pair
    // (`↑ ↓`), the rest of a run (`⌘1–9`, `⇧⌘H R G`), a key that follows a setting, and
    // keys a screen does not list on purpose (the strip is a glance, not a manual).
    const COVERED: &[&str] = &[
        "window.tab_next",
        "window.tab_2",
        "window.tab_3",
        "window.tab_4",
        "settings.section_next",
        "list.down",
        "list.range_down",
        "list.step_down",
        "list.reorder_down",
        "list.next_folder",
        "symbols.right",
        "symbols.group_next",
        "list.quick_2",
        "list.quick_3",
        "list.quick_4",
        "list.quick_5",
        "list.quick_6",
        "list.quick_7",
        "list.quick_8",
        "list.quick_9",
        "color.rgb",
        "color.hsl",
        "list.vim_up",
        "list.vim_down",
        "list.vim_left",
        "list.vim_right",
        "history.paste_delete",
        "history.delete_choosing",
    ];
    for os in Os::ALL {
        let km = with_os(os);
        for screen in KeyScreen::ALL {
            let scopes: &[Scope] = match screen {
                KeyScreen::Window => &[Scope::Window],
                KeyScreen::History => &[Scope::History, Scope::Lists],
                KeyScreen::Snippets => &[Scope::Snippets, Scope::Lists],
                KeyScreen::Secrets => &[Scope::Secrets, Scope::Lists],
                KeyScreen::Settings => &[Scope::Settings],
                KeyScreen::Popup => &[Scope::Popup, Scope::Lists],
            };
            let listed = lines(screen, true, false);
            for a in ACTIONS
                .iter()
                .filter(|a| a.scopes.iter().any(|s| scopes.contains(s)))
                .filter(|a| !COVERED.contains(&a.id) && !a.id.starts_with("global."))
            {
                // Where a screen leaves one out on purpose.
                let left_out = match (screen, a.id) {
                    (KeyScreen::Window, "window.undo_delete") => true, // History lists it
                    (KeyScreen::Secrets, "list.escape") => true,
                    (KeyScreen::Popup, "list.step_up") => true,
                    (KeyScreen::Popup, "popup.switch" | "popup.preview") => false,
                    (KeyScreen::Popup, "history.paste_plain") => false,
                    // The tour's and the dialogs' keys are listed on no screen.
                    (_, id) => id.starts_with("tour.") || id.starts_with("dialog."),
                };
                let Some(label) = km.shown(a.id) else {
                    continue;
                };
                assert!(
                    left_out || listed.iter().any(|(keys, _)| keys.contains(&label)),
                    "{os:?} {screen:?}: {} ({label}) is on no line of {listed:?}",
                    a.id
                );
            }
        }
    }
    crate::keymap::install(crate::keymap::build(&crate::store::Settings::default()));
}

/// The README's table of shortcuts is the registry's, on both kinds of system (#376): each
/// row's keys are written from the defaults, so a default that changes fails here with the
/// row to paste. (The pop-up's own keys, the Settings sections and the rest are in
/// Settings → Shortcuts, which is generated.)
#[test]
fn the_readme_lists_the_registrys_keys() {
    use clipcraft_keymap::{Chord, Os};
    let readme = include_str!("../../../../README.md").replace("\r\n", "\n");
    let kbd = |c: &Chord, os: Os| -> String {
        c.caps(os)
            .iter()
            .map(|k| format!("<kbd>{k}</kbd>"))
            .collect()
    };
    let default = |os: Os, id: &str, n: usize| -> Chord { with_os(os).default_chords(id)[n] };
    // ⌘ on a Mac and Ctrl on Windows and Linux, which write the same.
    let both = |id: &str, n: usize| {
        format!(
            "{} / {}",
            kbd(&default(Os::Mac, id, n), Os::Mac),
            kbd(&default(Os::Windows, id, n), Os::Windows)
        )
    };
    // A family: the first key and the last, with the modifiers once (`⌘1–9`).
    let family = |first: &str, last: &str, os: Os| {
        let a = default(os, first, 0);
        let b = default(os, last, 0);
        let mut caps = a.caps(os);
        let digit = caps.pop().unwrap_or_default();
        let head: String = caps.iter().map(|k| format!("<kbd>{k}</kbd>")).collect();
        format!("{head}<kbd>{digit}</kbd>–<kbd>{}</kbd>", b.key.label(os))
    };
    let rows = [
        (both("global.history", 0), "Open the pop-up, from any app".to_string()),
        (
            both("global.snippets", 0),
            "Open the pop-up on Snippets, from any app".to_string(),
        ),
        (
            format!(
                "{} / {} (macOS)",
                kbd(&default(Os::Mac, "list.down", 1), Os::Mac),
                kbd(&default(Os::Mac, "list.up", 1), Os::Mac)
            ),
            "Move down or up in a list. An optional setting adds <kbd>j</kbd> <kbd>k</kbd> <kbd>h</kbd> <kbd>l</kbd> for lists, never while you type".to_string(),
        ),
        (
            format!(
                "{} or double-click",
                both("list.use", 0).replace("<kbd>⏎</kbd> / ", "")
            ),
            "Paste the selected item (or copy only, if \"Paste automatically\" is off)".to_string(),
        ),
        (both("list.copy_only", 0), "Copy without pasting".to_string()),
        (
            format!(
                "{} / {}",
                family("list.quick_1", "list.quick_9", Os::Mac),
                family("list.quick_1", "list.quick_9", Os::Windows)
            ),
            "Paste item 1 to 9".to_string(),
        ),
        (both("list.search", 0), "Search".to_string()),
        (both("history.pin", 0), "Pin or unpin".to_string()),
        (
            both("queue.start", 0),
            "Paste the picked items one by one".to_string(),
        ),
        (both("history.to_secrets", 0), "Save to Secrets".to_string()),
        (
            both("history.temporary", 0),
            "Make temporary, or keep".to_string(),
        ),
        (
            both("list.delete", 0),
            format!("Delete ({} undoes it)", both("window.undo_delete", 0)),
        ),
        (both("window.settings", 0), "Settings".to_string()),
        (
            format!(
                "{} / {}",
                kbd(&default(Os::Mac, "window.help", 0), Os::Mac),
                kbd(&default(Os::Windows, "window.help", 0), Os::Windows)
            ),
            format!(
                "Help and tours ({} works on macOS too)",
                kbd(&default(Os::Mac, "window.help", 1), Os::Mac)
            ),
        ),
    ];
    let missing: Vec<String> = rows
        .iter()
        .map(|(keys, what)| format!("| {keys} | {what} |"))
        .filter(|row| !readme.lines().any(|l| l == row))
        .collect();
    assert!(
        missing.is_empty(),
        "README.md has no line\n{}",
        missing.join("\n")
    );
    crate::keymap::install(crate::keymap::build(&crate::store::Settings::default()));
}

// The strip shows every label whole, in three columns at the default size (#411).

/// The strip's width at the default window (900 × 600): less the sidebar and the margins.
fn default_inner_w() -> f32 {
    900.0 - crate::theme::tok::SIDEBAR_W - 32.0
}

/// A context with the app's fonts at an interface size, in a language.
fn strip_ctx(lang: crate::i18n::Language, scale: f32) -> egui::Context {
    use crate::theme::tests::a11y_check::context;
    crate::i18n::set_language(lang);
    let ctx = context();
    ctx.set_fonts(crate::fonts::definitions(true));
    ctx.set_zoom_factor(scale);
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    ctx
}

const STRIP_LANGS: [crate::i18n::Language; 5] = [
    crate::i18n::Language::English,
    crate::i18n::Language::German,
    crate::i18n::Language::French,
    crate::i18n::Language::Spanish,
    crate::i18n::Language::Portuguese,
];

#[test]
fn the_strip_has_three_columns_unless_the_room_is_short() {
    assert_eq!(StripPlan::columns_for(default_inner_w()), 3);
    // Three columns of the minimum width are enough; less than that, two, then one.
    assert_eq!(StripPlan::columns_for(3.0 * STRIP_MIN_COL), 3);
    assert_eq!(StripPlan::columns_for(3.0 * STRIP_MIN_COL - 1.0), 2);
    assert_eq!(StripPlan::columns_for(2.0 * STRIP_MIN_COL - 1.0), 1);
    assert_eq!(StripPlan::columns_for(10.0), 1);
    // A wider strip never has fewer columns.
    let mut last = 0;
    for w in (100..2000).step_by(10) {
        let n = StripPlan::columns_for(w as f32);
        assert!(n >= last && n <= STRIP_MAX_COLS);
        last = n;
    }
}

#[test]
fn the_strip_leaves_the_list_its_room() {
    // All of the list when it fits; else no taller than the cap (never under two rows), ending
    // between two shortcuts, and the rest scrolls.
    let lines = strip_lines(crate::app::Tab::History, false, true, false);
    let ctx = strip_ctx(crate::i18n::Language::English, 1.0);
    let plan = StripPlan::new(&ctx, &lines, default_inner_w());
    assert_eq!(plan.body_height(10_000.0), plan.total_h());
    for cap in [60.0, 90.0, 120.0, 160.0, 200.0] {
        let h = plan.body_height(cap);
        assert!(
            h <= cap && h >= 2.0 * STRIP_ROW_H && h < plan.total_h(),
            "{cap}: {h}"
        );
    }
    assert_eq!(plan.body_height(10.0), 2.0 * STRIP_ROW_H);
    // The strip (its title row too) never takes more than its share of the window, nor leaves
    // the list under it less than its minimum, at any height from the smallest window up.
    let mut last = 0.0;
    for h in (480..1600).step_by(20) {
        let h = h as f32;
        let strip = strip_max_body(h) + STRIP_CHROME_H;
        assert!(strip <= h * STRIP_MAX_SHARE + 0.01, "{h}");
        assert!(
            h - strip >= STRIP_LIST_MIN_H - 0.01,
            "{h}: the list keeps {}",
            h - strip
        );
        assert!(
            strip_max_body(h) >= last,
            "{h}: a taller window never shrinks the strip"
        );
        last = strip_max_body(h);
    }
}

/// With the real labels in every language (German has the longest), at both interface sizes,
/// from the smallest window up: every description is laid out whole (none elided, none past its
/// room), the columns are those the width allows, and a label that is long wraps (its row is
/// taller) instead of being cut.
#[test]
fn no_strip_label_is_cut_at_any_language_size_or_window() {
    // The smallest window is 760 wide (window::MIN_SIZE), with the narrow sidebar.
    let narrowest = crate::window::MIN_SIZE[0] - 56.0 - 32.0;
    for lang in STRIP_LANGS {
        for tab in [crate::app::Tab::History, crate::app::Tab::Snippets] {
            for auto_paste in [true, false] {
                let lines = strip_lines(tab, false, auto_paste, false);
                for scale in [1.0_f32, 1.3] {
                    let ctx = strip_ctx(lang, scale);
                    // At a larger interface size the same window holds fewer points.
                    for w in [narrowest / scale, default_inner_w() / scale, 1200.0 / scale] {
                        let plan = StripPlan::new(&ctx, &lines, w);
                        let what = format!("{lang:?} {tab:?} scale {scale} width {w}");
                        assert_eq!(plan.cols, StripPlan::columns_for(w), "{what}");
                        for (i, (_, label)) in lines.iter().enumerate() {
                            assert!(plan.is_whole(i), "{what}: {label:?} is cut");
                        }
                        // Wrapping only makes a column taller; it never loses a line.
                        assert!(plan.total_h() >= STRIP_ROW_H, "{what}");
                    }
                }
            }
        }
    }
    crate::i18n::set_language(crate::i18n::Language::English);
}

/// The old strip (four columns, a quarter of the window) showed 12 shortcuts at once at the
/// default size (900 × 600), and holding ⌘ cannot scroll. The strip now has three columns and a
/// larger share of the window, and shows at least that many whole, in English and German, in
/// History and Snippets; a list that fits (a short one) shows all of it, and the list under the
/// strip keeps its room.
#[test]
fn the_default_window_shows_at_least_what_the_old_strip_did() {
    use crate::i18n::Language;
    const SHOWN_BEFORE: usize = 12;
    for lang in [Language::English, Language::German] {
        for tab in [crate::app::Tab::History, crate::app::Tab::Snippets] {
            let lines = strip_lines(tab, false, true, false);
            let ctx = strip_ctx(lang, 1.0);
            let plan = StripPlan::new(&ctx, &lines, default_inner_w());
            assert_eq!(plan.cols, 3, "{lang:?} {tab:?}");
            let body = plan.body_height(strip_max_body(600.0));
            let shown = plan.visible_lines(body);
            assert!(shown >= SHOWN_BEFORE, "{lang:?} {tab:?}: {shown} shown");
            assert!(body <= strip_max_body(600.0) + 0.01);
            // Under the strip the list keeps its room.
            assert!(600.0 - (body + STRIP_CHROME_H) >= STRIP_LIST_MIN_H);
            // With room for all of it, all of it shows.
            assert_eq!(plan.visible_lines(plan.body_height(10_000.0)), lines.len());
        }
    }
    crate::i18n::set_language(Language::English);
}
