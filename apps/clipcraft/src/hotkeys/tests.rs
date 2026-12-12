use super::*;

/// Security review: the one rule every source of a shortcut goes through.
#[test]
fn plain_keys_and_system_combinations_are_refused() {
    for bare in [
        "Enter",
        "Escape",
        "Tab",
        "Space",
        "KeyA",
        "A",
        "Shift+KeyA",
        "Shift+Tab",
    ] {
        assert_eq!(
            check_shortcut(bare).err(),
            Some(Refused::NeedsModifier),
            "{bare}"
        );
    }
    for system in [
        "CmdOrCtrl+V",
        "CmdOrCtrl+C",
        "Cmd+X",
        "Ctrl+Z",
        "Cmd+Shift+Z",
        "Ctrl+A",
        "Cmd+Q",
        "Ctrl+W",
        "Cmd+Tab",
        "Ctrl+Shift+Tab",
        "Cmd+Space",
        "Alt+Tab",
        "Alt+F4",
    ] {
        assert_eq!(
            check_shortcut(system).err(),
            Some(Refused::Reserved),
            "{system}"
        );
    }
    assert!(matches!(
        check_shortcut("Cmd+Nope"),
        Err(Refused::Unreadable(_))
    ));
    // The defaults, the samples, function keys alone and other mixes are fine.
    for fine in [
        "CmdOrCtrl+Shift+V",
        "CmdOrCtrl+Shift+B",
        "CmdOrCtrl+Alt+R",
        "Ctrl+Alt+V",
        "Cmd+Ctrl+Shift+P",
        "F5",
        "Shift+F12",
        " CmdOrCtrl+Alt+K ",
        // Common launcher keys people set on purpose before the rule: still allowed.
        "Alt+Space",
        "Ctrl+Space",
        "Ctrl+Alt+Space",
    ] {
        assert!(check_shortcut(fine).is_ok(), "{fine}");
    }
}

/// Security review: a stored settings or snippets file that already holds a refused
/// shortcut (edited by hand, or imported before the rule) never registers it at start.
#[test]
fn stored_shortcuts_the_rule_refuses_are_never_registered() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let mut s = Store::empty(None);
    s.folders.push(store::Folder {
        id: 1,
        name: "Pack".into(),
        enabled: true,
        hotkey: "Enter".into(),
        snippets: vec![
            store::Snippet {
                id: 2,
                title: "paste".into(),
                hotkey: "CmdOrCtrl+V".into(),
                ..Default::default()
            },
            store::Snippet {
                id: 3,
                title: "fine".into(),
                hotkey: "CmdOrCtrl+Alt+K".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    let (keep, errors) = plan(wanted(&s));
    let targets: Vec<HotTarget> = keep.iter().map(|p| p.target).collect();
    assert!(targets.contains(&HotTarget::Snippet(3)));
    assert!(targets.contains(&HotTarget::Action(HotAction::History)));
    assert!(!targets.contains(&HotTarget::Folder(1)));
    assert!(!targets.contains(&HotTarget::Snippet(2)));
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors[0].starts_with("Pack: ") && errors[0].contains("fire while typing"));
    assert!(errors[1].starts_with("paste: ") && errors[1].contains("kept for the system"));
}

/// #231: the key that steps back is the open shortcut with ⇧ added, or ⌥ when it has ⇧.
#[test]
fn the_reverse_combo_adds_shift_or_alt() {
    let mac = cfg!(target_os = "macos");
    let (key, m) = reverse_combo("CmdOrCtrl+Alt+V").unwrap();
    assert_eq!(key, egui::Key::V);
    assert!(m.shift && m.alt);
    // The default has ⇧ already: ⌥ is added instead.
    let (key, m) = reverse_combo("CmdOrCtrl+Shift+V").unwrap();
    assert_eq!(key, egui::Key::V);
    assert!(m.shift && m.alt);
    assert_eq!(m.mac_cmd, mac);
    assert_eq!(m.ctrl, !mac);
    // Digits and function keys.
    assert_eq!(reverse_combo("Ctrl+Alt+Digit1").unwrap().0, egui::Key::Num1);
    assert_eq!(reverse_combo("F5").unwrap().0, egui::Key::F5);
    // Both already there, unreadable, or refused: no way back by shortcut.
    assert!(reverse_combo("Ctrl+Alt+Shift+V").is_none());
    assert!(reverse_combo("Cmd+Nope").is_none());
    assert!(reverse_combo("CmdOrCtrl+V").is_none());
    // The Super key is not seen by the window outside the Mac.
    assert_eq!(reverse_combo("Super+Alt+V").is_some(), mac);
}

/// #231: letting go pastes only after a step, only when none of the shortcut's modifiers is
/// down, and never where the system doesn't say which keys are down.
#[test]
fn letting_go_of_the_keys_pastes_after_a_step() {
    use crate::shortcuts::Mods;
    let w = ReleaseWatch::for_shortcut("CmdOrCtrl+Shift+V", true).unwrap();
    let held = |ctrl, shift, cmd| {
        Some(Mods {
            ctrl,
            alt: false,
            shift,
            cmd,
        })
    };
    let (c, m) = if cfg!(target_os = "macos") {
        (false, true)
    } else {
        (true, false)
    };
    assert_eq!(w.update(held(c, true, m)), ReleaseStep::Wait);
    // One of two let go: still waiting; both: paste.
    assert_eq!(w.update(held(c, false, m)), ReleaseStep::Wait);
    assert_eq!(w.update(held(false, false, false)), ReleaseStep::Paste);
    assert_eq!(w.update(None), ReleaseStep::Off);
    // Never stepped: letting go only ends the watch.
    let tap = ReleaseWatch::for_shortcut("CmdOrCtrl+Shift+V", false).unwrap();
    assert_eq!(tap.update(held(false, false, false)), ReleaseStep::Off);
    assert_eq!(tap.update(held(c, true, m)), ReleaseStep::Wait);
    // A function key alone has nothing to let go of; a refused shortcut neither.
    assert!(ReleaseWatch::for_shortcut("F5", true).is_none());
    assert!(ReleaseWatch::for_shortcut("CmdOrCtrl+V", true).is_none());
}
/// The keymap crate holds the same rule for what may be a global shortcut as `check_shortcut`
/// (it moved there for the page to use); the two must answer alike for every chord, so a key
/// the recorder refuses is a key the page refuses.
#[test]
fn the_keymap_and_check_shortcut_refuse_the_same_chords() {
    use clipcraft_keymap::{Chord, Key, Mods, Os, Why, global_refusal};
    let mut checked = 0;
    for key in Key::all() {
        for bits in 0..16u8 {
            let chord = Chord::new(
                Mods {
                    ctrl: bits & 1 != 0,
                    alt: bits & 2 != 0,
                    shift: bits & 4 != 0,
                    meta: bits & 8 != 0,
                },
                key,
            );
            // Keys the shortcut library has no name for are not shortcuts at all.
            let Ok(_) = HotKey::from_str(&chord.stored()) else {
                continue;
            };
            checked += 1;
            let app = match check_shortcut(&chord.stored()) {
                Ok(_) => None,
                Err(Refused::NeedsModifier) => Some(Why::NeedsModifier),
                Err(Refused::Reserved) => Some(Why::SystemKey),
                Err(Refused::Unreadable(e)) => panic!("{chord:?}: {e}"),
            };
            assert_eq!(
                app,
                global_refusal(&chord),
                "{} on {:?}",
                chord.stored(),
                Os::current()
            );
        }
    }
    assert!(checked > 1000);
}
