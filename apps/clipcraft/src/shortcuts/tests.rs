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
    let ctx = crate::theme::tests::a11y_check::context();
    let mut m = Manual::default();
    let run = |m: &mut Manual, events: Vec<egui::Event>| {
        let mut got = None;
        let mut out = ctx.run_ui(crate::theme::tests::a11y_check::input(events), |ui| {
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
    let ctx = crate::theme::tests::a11y_check::context();
    let mut m = Manual::default();
    let popup_id = egui::Id::unique("test-type-the-shortcut");
    let frame = |m: &mut Manual, events: Vec<egui::Event>| -> (Option<String>, Vec<Node>) {
        let mut got = None;
        let mut out = ctx.run_ui(crate::theme::tests::a11y_check::input(events), |ui| {
            ui.add_space(20.0);
            let button =
                crate::widgets::icon_button(ui, crate::icons::Icon::Keyboard, "Type the shortcut");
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
    let (key, physical) =
        window_event(code, typed.as_deref().unwrap_or_default(), m).expect("a key of the layout");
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
        let (recorded, pressed) = recorded_and_pressed(&Layout::US, code, m, Some(typed.into()));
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
