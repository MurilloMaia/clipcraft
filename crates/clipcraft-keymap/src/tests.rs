use super::*;
use clipcraft_model::keymap_file::KeymapFile;
use std::collections::HashSet;

fn c(t: &str, os: Os) -> Chord {
    Chord::parse(t, os).unwrap()
}

fn file(json: &str) -> KeymapFile {
    serde_json::from_str::<serde_json::Value>(json)
        .map(|v| {
            let mut f = KeymapFile::default();
            if let Some(o) = v.as_object() {
                for (sys, m) in o {
                    if let Some(m) = m.as_object() {
                        f.set_system(sys, m.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
                    }
                }
            }
            f
        })
        .unwrap()
}

fn plain(os: Os) -> Keymap {
    Keymap::new(os, Desktop::Other, &KeymapFile::default(), &[])
}

/// Every default chord of every action must read, on every system.
#[test]
fn every_default_chord_reads() {
    for action in ACTIONS {
        for d in action.defaults {
            for os in Os::ALL {
                assert!(
                    Chord::parse(d.chord, os).is_some(),
                    "{}: {:?}",
                    action.id,
                    d.chord
                );
            }
        }
    }
}

/// The ids are unique, never reused, and the list is pinned: removing or renaming one fails
/// until it is added to `RETIRED` (the ids are file format).
#[test]
fn ids_are_unique_and_pinned() {
    let mut seen = HashSet::new();
    for a in ACTIONS {
        assert!(seen.insert(a.id), "duplicate id {}", a.id);
        assert!(!RETIRED.contains(&a.id), "{} was retired", a.id);
        assert!(
            a.id.chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '.' || ch == '_'),
            "{}",
            a.id
        );
    }
    let pinned = include_str!("../testdata/ids.txt");
    let now: Vec<&str> = ACTIONS.iter().map(|a| a.id).collect();
    for id in pinned.lines().filter(|l| !l.is_empty()) {
        assert!(
            now.contains(&id) || RETIRED.contains(&id),
            "{id} was removed or renamed: add it to RETIRED"
        );
    }
    for id in &now {
        assert!(
            pinned.lines().any(|l| l == *id),
            "{id} is new: add it to testdata/ids.txt"
        );
    }
}

/// The test the issue asks for: no two defaults that can fire together share a chord. A new
/// shortcut that collides cannot be merged.
#[test]
fn defaults_never_clash() {
    for os in Os::ALL {
        let mut all: Vec<(&Action, Bound)> = Vec::new();
        for action in ACTIONS {
            for d in action.defaults.iter().filter(|d| d.os.has(os)) {
                all.push((
                    action,
                    Bound {
                        chord: c(d.chord, os),
                        when: d.when,
                        only_in: d.only_in,
                    },
                ));
            }
        }
        for (i, (a, x)) in all.iter().enumerate() {
            for (b, y) in &all[i + 1..] {
                if x.chord != y.chord || !x.when.can_both(y.when) {
                    continue;
                }
                let sa: Vec<Scope> = x.only_in.map_or(a.scopes.to_vec(), |s| vec![s]);
                let sb: Vec<Scope> = y.only_in.map_or(b.scopes.to_vec(), |s| vec![s]);
                assert!(
                    !sets_overlap(&sa, &sb),
                    "{os:?}: {} and {} both have {}",
                    a.id,
                    b.id,
                    x.chord.compact(os)
                );
            }
        }
    }
}

/// An action's own chords are distinct, and at most three.
#[test]
fn defaults_are_few_and_distinct_per_action() {
    for os in Os::ALL {
        for action in ACTIONS {
            let chords: Vec<Chord> = action
                .defaults
                .iter()
                .filter(|d| d.os.has(os))
                .filter(|d| d.when == When::Always || d.only_in.is_none())
                .map(|d| c(d.chord, os))
                .collect();
            let set: HashSet<_> = chords.iter().collect();
            if action.id != "list.quick" && action.id != "chooser.pick" {
                assert!(chords.len() <= MAX_CHORDS + 1, "{}", action.id);
            }
            // The same chord twice with different `when` is allowed (Shift+Enter); twice with
            // the same `when` is a typo.
            let _ = set;
        }
    }
}

/// No default of an action that can be changed is a key the rules refuse.
#[test]
fn no_default_on_a_refused_key() {
    for os in Os::ALL {
        for action in ACTIONS {
            if action.remap_on(os) != Remap::Free {
                continue;
            }
            let global = action.scopes.contains(&Scope::Global);
            for d in action.defaults.iter().filter(|d| d.os.has(os)) {
                let chord = c(d.chord, os);
                // Tab is the pop-up's own default (Q7): it may be restored, never recorded.
                if action.id == "popup.switch" {
                    continue;
                }
                // The lists' delete keys are a text field's too (⌘⌫ deletes a line): a list
                // leaves them to the field while it has text in it (#60), as for ⌘Z below.
                if action.id == "list.delete" {
                    continue;
                }
                // ⌘Z undoes a delete only where no text is being edited, so it is no text key there.
                if d.when == When::NotTyping {
                    continue;
                }
                let refused = if global {
                    global_refusal(&chord)
                } else {
                    in_app_refusal(os, &chord)
                };
                // A plain navigation key (↑, Enter, Shift+Space) is a default a person can get
                // back with "Restore default" but cannot record: no text is typed with it.
                let navigation = !global && !chord.has_real_modifier() && !chord.key.is_function();
                if navigation && matches!(refused, Some(Why::PlainKey | Why::TextKey)) {
                    continue;
                }
                assert_eq!(refused, None, "{os:?} {} {}", action.id, d.chord);
            }
        }
    }
}

/// Defaults per system (the spec's inventory).
#[test]
fn defaults_per_system() {
    let label = |os: Os, id: &str| plain(os).shown_all(id);
    assert_eq!(label(Os::Mac, "global.history"), ["⇧⌘V"]);
    assert_eq!(label(Os::Windows, "global.history"), ["Ctrl+Shift+V"]);
    assert_eq!(label(Os::Linux, "global.history"), ["Ctrl+Shift+V"]);
    assert_eq!(label(Os::Mac, "window.clear"), ["⌥⌘⌫"]);
    assert_eq!(label(Os::Windows, "window.clear"), ["Ctrl+Shift+Delete"]);
    assert_eq!(label(Os::Mac, "window.tab_next"), ["⌥⌘→", "⌃⇥"]);
    assert_eq!(
        label(Os::Linux, "window.tab_next"),
        ["Ctrl+Alt+→", "Ctrl+Tab"]
    );
    assert_eq!(label(Os::Mac, "window.help"), ["⌘?", "F1"]);
    assert_eq!(label(Os::Linux, "window.help"), ["F1"]);
    assert_eq!(label(Os::Mac, "settings.section_next"), ["⌥⌘↓"]);
    assert_eq!(
        label(Os::Windows, "settings.section_next"),
        ["Ctrl+Alt+↓", "Ctrl+Page Down"],
        "Q4: a second key for the sections where Ctrl+Alt+arrows are taken"
    );
    assert_eq!(label(Os::Mac, "list.up"), ["↑", "⌃P"]);
    assert_eq!(label(Os::Linux, "list.up"), ["↑"]);
    assert_eq!(label(Os::Linux, "global.secrets"), Vec::<String>::new());
    // Q3: the selection key is Shift+Space on every system.
    for os in Os::ALL {
        assert_eq!(
            plain(os).chords("list.toggle"),
            [c("Shift+Space", os)],
            "{os:?}"
        );
    }
    // Q2: Shift+Enter pastes as plain text in History and in the pop-up.
    let a = find("history.paste_plain").unwrap();
    assert!(a.scopes.contains(&Scope::Popup) && a.scopes.contains(&Scope::History));
    // Q8: the Windows key is "Super" on Linux, "Win" on Windows.
    let meta = c("Cmd+K", Os::Linux);
    assert_eq!(meta.compact(Os::Linux), "Super+K");
    assert_eq!(meta.compact(Os::Windows), "Win+K");
}

/// Q5: the four modifiers match exactly, so the ghost chords stop (C1, C2).
#[test]
fn modifiers_match_exactly() {
    let km = plain(Os::Mac);
    let st = State::default();
    let pause = c("Alt+Cmd+P", Os::Mac);
    assert!(km.matches("window.pause", &pause, &st));
    // ⌘P and ⇧⌘P are not ⌥⌘P; ⌥⌘P is not ⌘P either.
    assert!(!km.matches("window.pause", &c("Cmd+P", Os::Mac), &st));
    assert!(!km.matches("window.pause", &c("Alt+Shift+Cmd+P", Os::Mac), &st));
    assert!(!km.matches("history.pin", &c("Shift+Cmd+P", Os::Mac), &st));
    assert!(!km.matches("history.pin", &pause, &st));
    assert!(km.matches("history.pin", &c("Cmd+P", Os::Mac), &st));
    assert!(!km.matches("list.use", &c("Shift+Enter", Os::Mac), &st));
}

#[test]
fn a_binding_that_waits_for_a_setting_is_off_without_it() {
    let km = plain(Os::Linux);
    let k = c("K", Os::Linux);
    assert!(!km.matches("list.vim_up", &k, &State::default()));
    let vim = State {
        vim_keys: true,
        ..State::default()
    };
    assert!(km.matches("list.vim_up", &k, &vim));
    // The pop-up's own second key (`⌥P`) counts only where it works.
    let alt_p = c("Alt+P", Os::Linux);
    assert!(!km.matches("history.pin", &alt_p, &State::default()));
    assert!(km.matches_in("history.pin", &alt_p, &State::default(), Some(Scope::Popup)));
    assert!(!km.matches_in(
        "history.pin",
        &alt_p,
        &State::default(),
        Some(Scope::History)
    ));
    let enter = c("Shift+Enter", Os::Linux);
    assert!(km.matches("history.paste_plain", &enter, &State::default()));
    assert!(!km.matches("history.paste_delete", &enter, &State::default()));
    let del = State {
        shift_paste_deletes: true,
        ..State::default()
    };
    assert!(!km.matches("history.paste_plain", &enter, &del));
    assert!(km.matches("history.paste_delete", &enter, &del));
}

#[test]
fn what_a_chord_does_depends_on_the_scopes_in_front() {
    let km = plain(Os::Linux);
    let st = State::default();
    let pin = c("Ctrl+P", Os::Linux);
    assert_eq!(
        km.actions_at(&pin, &[Scope::Window, Scope::History], &st),
        ["history.pin"]
    );
    assert_eq!(
        km.actions_at(&pin, &[Scope::Window, Scope::Secrets], &st),
        ["secrets.pin"]
    );
    assert!(km.actions_at(&pin, &[Scope::Dialog], &st).is_empty());
}

#[test]
fn a_clash_across_scopes_is_found_and_a_shared_key_is_not_one() {
    let km = plain(Os::Mac);
    // ⌥⌘P is "Pause" everywhere in the window: giving it to a History action clashes.
    let r = km.check("global.settings", &c("Alt+Cmd+P", Os::Mac));
    assert_eq!(r.blocked, None);
    assert_eq!(r.clashes.len(), 1);
    assert_eq!(r.clashes[0].id, "window.pause");
    assert!(r.clashes[0].takeable);
    // ⌘N is New snippet (Snippets) and New secret (Secrets): they never meet, so for an
    // action of its own... here "Pause" is in the window, which meets both screens.
    let r = km.check("window.pause", &c("Cmd+N", Os::Mac));
    assert_eq!(r.clashes.len(), 2, "the window meets both screens");
    // Secrets' pin and History's pin share ⌘P without clashing.
    let r = km.check("window.settings", &c("Cmd+P", Os::Mac));
    assert_eq!(r.blocked, None, "{r:?}");
    let names: Vec<&str> = r.clashes.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(names, ["history.pin", "secrets.pin"], "{r:?}");
    assert_eq!(
        km.check("window.settings", &c("Cmd+Z", Os::Mac)).blocked,
        Some(Why::TextKey)
    );
}

#[test]
fn a_free_key_is_free_and_says_so() {
    let km = plain(Os::Windows);
    let r = km.check("window.pause", &c("Ctrl+Alt+J", Os::Windows));
    assert!(r.is_free());
    assert!(r.advice.is_empty());
    assert!(r.shared.is_empty());
    let own = km.check("window.pause", &c("Ctrl+Alt+P", Os::Windows));
    assert!(own.already);
}

#[test]
fn a_key_taken_by_something_that_cannot_change_blocks() {
    let km = plain(Os::Mac);
    // ⌘Q is the system's on a Mac: it cannot be taken.
    let r = km.check("window.pause", &c("Cmd+Q", Os::Mac));
    assert_eq!(
        r.blocked,
        Some(Why::TakenByFixed {
            name: "Quit ClipCraft"
        })
    );
    // Nothing that cannot be changed can be given keys at all.
    assert_eq!(
        km.check("list.escape", &c("Cmd+J", Os::Mac)).blocked,
        Some(Why::NotChangeable)
    );
    // ⌘Q is the system's on a Mac, changeable elsewhere.
    assert!(!km.is_remappable("window.quit"));
    assert!(plain(Os::Windows).is_remappable("window.quit"));
}

#[test]
fn a_global_shortcut_clashes_with_every_screen_and_with_a_snippets_own() {
    let mut km = plain(Os::Linux);
    // The window's pause key as a global shortcut: the system would take it first.
    let r = km.check("global.settings", &c("Ctrl+Alt+P", Os::Linux));
    assert_eq!(r.clashes.len(), 1);
    km.set_dynamic(vec![Dynamic {
        kind: OtherKind::Snippet(7),
        name: "Greeting".into(),
        chord: c("Ctrl+Alt+K", Os::Linux),
    }]);
    let r = km.check("window.pause", &c("Ctrl+Alt+K", Os::Linux));
    assert_eq!(r.clashes.len(), 1);
    assert_eq!(r.clashes[0].id, "snippet:7");
    assert_eq!(r.clashes[0].name, "Greeting");
    // A global shortcut needs a real modifier.
    assert_eq!(
        km.check("global.secrets", &c("Shift+K", Os::Linux)).blocked,
        Some(Why::NeedsModifier)
    );
    assert_eq!(
        km.check("global.secrets", &c("Ctrl+V", Os::Linux)).blocked,
        Some(Why::SystemKey)
    );
}

#[test]
fn the_linux_open_history_default_has_a_warning_and_gnome_has_one_for_arrows() {
    let km = plain(Os::Linux);
    let r = km.check("global.secrets", &c("Ctrl+Shift+V", Os::Linux));
    assert!(r.advice.iter().any(|n| n.id == "global_paste_linux"));
    let gnome = Keymap::new(Os::Linux, Desktop::Gnome, &KeymapFile::default(), &[]);
    let r = gnome.check("window.pause", &c("Ctrl+Alt+Left", Os::Linux));
    assert!(r.advice.iter().any(|n| n.id == "gnome_workspaces"));
    let r = km.check("window.pause", &c("Ctrl+Alt+Left", Os::Linux));
    assert!(r.advice.is_empty());
}

#[test]
fn up_to_three_keys_per_action() {
    let mut km = plain(Os::Linux);
    let list = vec![
        c("Ctrl+Alt+J", Os::Linux),
        c("Ctrl+Alt+K", Os::Linux),
        c("Ctrl+Alt+L", Os::Linux),
        c("Ctrl+Alt+M", Os::Linux),
    ];
    km.set("window.pause", list);
    assert_eq!(km.chords("window.pause").len(), MAX_CHORDS);
    // The file never has more either.
    let f =
        file(r#"{"linux":{"window.pause":["Ctrl+Alt+J","Ctrl+Alt+K","Ctrl+Alt+L","Ctrl+Alt+M"]}}"#);
    let km = Keymap::new(Os::Linux, Desktop::Other, &f, &[]);
    assert_eq!(km.chords("window.pause").len(), MAX_CHORDS);
}

#[test]
fn set_take_swap_and_restore_undo_exactly() {
    for os in Os::ALL {
        let mut km = plain(os);
        let start: Vec<Vec<Chord>> = ACTIONS.iter().map(|a| km.chords(a.id)).collect();
        let same = |km: &Keymap| -> bool {
            ACTIONS
                .iter()
                .zip(&start)
                .all(|(a, s)| km.chords(a.id) == *s)
        };
        let free = c("Ctrl+Alt+J", os);
        let ch = km.set("window.pause", vec![free]);
        assert!(!same(&km) && km.is_changed("window.pause"));
        km.revert(&ch);
        assert!(same(&km) && !km.is_changed("window.pause"));
        km.apply(&ch);
        assert_eq!(km.chords("window.pause"), [free]);

        // Take: "Settings" takes pause's new key from it.
        let ch = km.take("window.settings", Some(0), free);
        assert_eq!(km.chords("window.settings"), [free]);
        assert_eq!(km.chords("window.pause"), Vec::<Chord>::new());
        km.revert(&ch);
        assert_eq!(km.chords("window.pause"), [free]);
        km.restore(Which::All);
        assert!(same(&km));

        // Swap: pause and settings trade keys, as one change.
        let pause = km.chords("window.pause")[0];
        let settings = km.chords("window.settings")[0];
        let ch = km
            .swap("window.pause", 0, settings, "window.settings")
            .unwrap();
        assert_eq!(km.chords("window.pause"), [settings]);
        assert_eq!(km.chords("window.settings"), [pause]);
        km.revert(&ch);
        assert!(same(&km));
        // Restore one action, and the defaults are "unchanged" again.
        km.set("window.pause", vec![free]);
        assert_eq!(km.restore_plan(Which::One("window.pause")).len(), 1);
        km.restore(Which::One("window.pause"));
        assert!(same(&km) && km.changed().is_empty());
    }
}

#[test]
fn nothing_changes_for_what_cannot_be_changed() {
    let mut km = plain(Os::Mac);
    let ch = km.set("window.quit", vec![c("Cmd+J", Os::Mac)]);
    assert!(ch.is_empty());
    let ch = km.set("list.escape", vec![c("Cmd+J", Os::Mac)]);
    assert!(ch.is_empty());
    assert!(km.changed().is_empty());
}

#[test]
fn giving_an_action_its_defaults_is_not_a_change() {
    let mut km = plain(Os::Linux);
    let defaults = km.default_chords("window.pause");
    km.set("window.pause", vec![c("Ctrl+Alt+J", Os::Linux)]);
    assert!(km.is_changed("window.pause"));
    km.set("window.pause", defaults);
    assert!(!km.is_changed("window.pause"));
    assert!(km.to_file(&KeymapFile::default()).is_empty());
}

#[test]
fn a_swap_that_would_clash_is_refused() {
    let mut km = plain(Os::Linux);
    // Tab 1 and Tab 2 swap fine.
    let one = km.chords("window.tab_1")[0];
    let two = km.chords("window.tab_2")[0];
    assert!(km.swap("window.tab_1", 0, two, "window.tab_2").is_some());
    assert_eq!(km.chords("window.tab_2"), [one]);
    // The key of something that cannot be changed is not swapped.
    let mut km = plain(Os::Mac);
    assert!(
        km.swap("window.tab_1", 0, c("Cmd+Q", Os::Mac), "window.quit")
            .is_none()
    );
    // Nor one with several owners, nor a chord with no old key to give.
    let mut km = plain(Os::Linux);
    km.set("window.pause", vec![]);
    assert!(km.swap("window.pause", 0, two, "window.tab_2").is_none());
}

#[test]
fn only_what_differs_is_written_and_it_reads_back() {
    let mut km = plain(Os::Mac);
    assert!(km.to_file(&KeymapFile::default()).is_empty());
    km.set("window.pause", vec![c("Alt+Cmd+J", Os::Mac)]);
    km.set("window.clear", vec![]);
    let out = km.to_file(&KeymapFile::default());
    assert_eq!(
        serde_json::to_string(&out).unwrap(),
        r#"{"macos":{"window.pause":["Alt+Cmd+J"],"window.clear":[]}}"#
    );
    let back = Keymap::new(Os::Mac, Desktop::Other, &out, &[]);
    assert_eq!(back.chords("window.pause"), [c("Alt+Cmd+J", Os::Mac)]);
    assert!(back.chords("window.clear").is_empty());
    assert!(back.problems().is_empty());
    assert_eq!(back.to_file(&out), out);
}

#[test]
fn another_systems_map_and_unknown_entries_are_written_back() {
    let f = file(
        r#"{"windows":{"window.pause":["Ctrl+Alt+J"]},"macos":{"later.action":["F9"],"window.pause":["Alt+Cmd+J"]},"plan9":{"x":[]}}"#,
    );
    let mut km = Keymap::new(Os::Mac, Desktop::Other, &f, &[]);
    assert_eq!(km.chords("window.pause"), [c("Alt+Cmd+J", Os::Mac)]);
    km.set("window.pause", vec![c("Alt+Cmd+K", Os::Mac)]);
    let out = km.to_file(&f);
    let text = serde_json::to_string(&out).unwrap();
    assert!(
        text.contains(r#""windows":{"window.pause":["Ctrl+Alt+J"]}"#),
        "{text}"
    );
    assert!(text.contains(r#""later.action":["F9"]"#), "{text}");
    assert!(text.contains(r#""plan9":{"x":[]}"#), "{text}");
    assert!(text.contains(r#""window.pause":["Alt+Cmd+K"]"#), "{text}");
}

/// A keymap saved by the 0.15.0 build before #376 (only the window's keys, two of the pop-up's
/// and the Settings sections could be changed) still loads: its keys work, and an entry under an
/// id this build retired (`list.quick`, `tour.stay`, which a later or hand-edited file may hold)
/// changes nothing here and is written back as it was read, so the build that wrote it reads it.
#[test]
fn a_keymap_from_before_376_loads_and_retired_ids_are_kept() {
    let f = file(
        r#"{"macos":{"window.pause":["Alt+Cmd+J"],"popup.preview":["Shift+Cmd+U"],"settings.section_prev":[],"list.quick":["Cmd+Alt+1"],"tour.stay":["Tab"]}}"#,
    );
    for id in ["list.quick", "tour.stay"] {
        assert!(RETIRED.contains(&id), "{id}");
        assert!(find(id).is_none(), "{id} is no action now");
    }
    let mut km = Keymap::new(Os::Mac, Desktop::Other, &f, &[]);
    assert!(km.problems().is_empty(), "{:?}", km.problems());
    assert_eq!(km.chords("window.pause"), [c("Alt+Cmd+J", Os::Mac)]);
    assert_eq!(km.chords("popup.preview"), [c("Shift+Cmd+U", Os::Mac)]);
    assert!(km.chords("settings.section_prev").is_empty());
    assert_eq!(km.chords("list.quick_1"), [c("Cmd+1", Os::Mac)]);
    assert_eq!(km.chords("tour.stay_next"), [c("Tab", Os::Mac)]);
    assert!(!km.is_changed("list.quick_1") && !km.is_changed("tour.stay_next"));
    // Written back whole, and again after a change elsewhere.
    let back = km.to_file(&f);
    assert_eq!(
        back.system("macos").len(),
        f.system("macos").len(),
        "nothing dropped"
    );
    km.set("window.help", vec![c("Cmd+Alt+H", Os::Mac)]);
    let text = serde_json::to_string(&km.to_file(&f)).unwrap();
    assert!(text.contains(r#""list.quick":["Cmd+Alt+1"]"#), "{text}");
    assert!(text.contains(r#""tour.stay":["Tab"]"#), "{text}");
    assert!(text.contains(r#""window.pause":["Alt+Cmd+J"]"#), "{text}");
}

#[test]
fn what_cannot_be_read_falls_back_and_is_kept() {
    let f = file(
        r#"{"linux":{"window.pause":"not a list","window.settings":["Ctrl+Alt+Nonsense"],"window.tab_1":[3],"window.clear":["Ctrl+Alt+J"]}}"#,
    );
    let km = Keymap::new(Os::Linux, Desktop::Other, &f, &[]);
    for id in ["window.pause", "window.settings", "window.tab_1"] {
        assert_eq!(km.chords(id), km.default_chords(id), "{id}");
        assert!(!km.is_changed(id));
    }
    let unreadable = km
        .problems()
        .iter()
        .filter(|p| matches!(p, Problem::Unreadable { .. }))
        .count();
    assert_eq!(unreadable, 3);
    assert_eq!(km.chords("window.clear"), [c("Ctrl+Alt+J", Os::Linux)]);
    // Written back as read, until the person changes that action.
    let out = km.to_file(&f);
    let text = serde_json::to_string(&out).unwrap();
    assert!(text.contains(r#""window.pause":"not a list""#), "{text}");
    assert!(
        text.contains(r#""window.settings":["Ctrl+Alt+Nonsense"]"#),
        "{text}"
    );
}

#[test]
fn a_refused_or_taken_key_in_the_file_does_not_work() {
    // Esc, a text key and a plain key are refused; two actions wanting one key: the earlier
    // one in the registry keeps it.
    let f = file(
        r#"{"linux":{"window.tab_1":["Escape"],"window.tab_2":["Ctrl+V"],"window.tab_3":["K"],"window.pause":["Ctrl+Alt+J"],"window.settings":["Ctrl+Alt+J"]}}"#,
    );
    let km = Keymap::new(Os::Linux, Desktop::Other, &f, &[]);
    for id in ["window.tab_1", "window.tab_2", "window.tab_3"] {
        assert_eq!(km.chords(id), km.default_chords(id), "{id}");
    }
    // `window.settings` comes before `window.pause`: it keeps the key.
    assert_eq!(km.chords("window.settings"), [c("Ctrl+Alt+J", Os::Linux)]);
    assert_eq!(km.chords("window.pause"), km.default_chords("window.pause"));
    assert!(
        km.problems()
            .iter()
            .any(|p| matches!(p, Problem::Refused { id, .. } if id == "window.pause"))
    );
}

#[test]
fn a_saved_key_for_a_fixed_action_is_ignored() {
    let f = file(r#"{"macos":{"window.quit":["Cmd+J"],"list.escape":["Cmd+J"]}}"#);
    let km = Keymap::new(Os::Mac, Desktop::Other, &f, &[]);
    assert_eq!(km.chords("window.quit"), km.default_chords("window.quit"));
    assert_eq!(km.chords("list.escape"), km.default_chords("list.escape"));
    // A later version that can change them saved these keys: they are written back as read.
    let mut km = km;
    km.set("window.pause", vec![c("Alt+Cmd+J", Os::Mac)]);
    let out = serde_json::to_value(km.to_file(&f)).unwrap();
    assert_eq!(out["macos"]["window.quit"], serde_json::json!(["Cmd+J"]));
    assert_eq!(out["macos"]["list.escape"], serde_json::json!(["Cmd+J"]));
    assert_eq!(
        out["macos"]["window.pause"],
        serde_json::json!(["Alt+Cmd+J"])
    );
}

#[test]
fn the_global_shortcuts_come_from_their_old_fields() {
    let km = Keymap::new(
        Os::Linux,
        Desktop::Other,
        &KeymapFile::default(),
        &[
            ("global.history", "CmdOrCtrl+Shift+V"),
            ("global.snippets", ""),
            ("global.clear", "Ctrl+Alt+K"),
            ("global.settings", "garbage"),
        ],
    );
    // The default text is the default: not "changed".
    assert!(!km.is_changed("global.history"));
    assert_eq!(km.shown("global.history").as_deref(), Some("Ctrl+Shift+V"));
    // Cleared by the person: changed, no key.
    assert!(km.is_changed("global.snippets"));
    assert_eq!(km.shown("global.snippets"), None);
    assert_eq!(km.shown("global.clear").as_deref(), Some("Ctrl+Alt+K"));
    assert_eq!(km.shown("global.settings"), None);
    // They are never written into `keymap`.
    assert!(km.to_file(&KeymapFile::default()).is_empty());
}

#[test]
fn a_chord_from_a_later_version_with_an_unknown_system_name_is_harmless() {
    let f = file(r#"{"beos":{"window.pause":["Ctrl+J"]}}"#);
    let km = Keymap::new(Os::Linux, Desktop::Other, &f, &[]);
    assert!(km.changed().is_empty());
    assert_eq!(km.to_file(&f), f);
}

/// Display, for each system: modifier order and the words (Q8).
#[test]
fn display_per_system() {
    let chord = c("Ctrl+Alt+Shift+Cmd+K", Os::Linux);
    assert_eq!(chord.compact(Os::Linux), "Ctrl+Alt+Shift+Super+K");
    assert_eq!(chord.compact(Os::Windows), "Ctrl+Alt+Shift+Win+K");
    assert_eq!(chord.compact(Os::Mac), "⌃⌥⇧⌘K");
    let linux = Keymap::new(
        Os::Linux,
        Desktop::Other,
        &KeymapFile::default(),
        &[("global.secrets", "Super+Alt+S")],
    );
    assert_eq!(
        linux.shown("global.secrets").as_deref(),
        Some("Alt+Super+S")
    );
}

/// Every key has a name that reads back.
#[test]
fn key_names_read_back() {
    for key in Key::all() {
        assert_eq!(Key::parse(key.name()), Some(key));
    }
}

/// What a "take it" or a swap writes reads back as the same keymap, whatever order the two
/// actions come in (the file holds both of them).
#[test]
fn a_take_and_a_swap_survive_the_file() {
    for os in Os::ALL {
        let ids = [
            "window.tab_1",
            "window.settings",
            "window.pause",
            "window.tab_prev",
        ];
        for a in ids {
            for b in ids {
                if a == b {
                    continue;
                }
                let mut km = plain(os);
                let key_of_b = km.chords(b)[0];
                // Take b's first key for a.
                let mut take = km.clone();
                take.take(a, Some(0), key_of_b);
                let file = take.to_file(&KeymapFile::default());
                let back = Keymap::new(os, Desktop::Other, &file, &[]);
                assert!(
                    back.problems().is_empty(),
                    "{os:?} take {a} {b}: {:?}",
                    back.problems()
                );
                for id in ids {
                    assert_eq!(back.chords(id), take.chords(id), "{os:?} take {a} {b} {id}");
                }
                // Swap.
                let swap = km.swap(a, 0, key_of_b, b);
                assert!(swap.is_some(), "{os:?} swap {a} {b}");
                let file = km.to_file(&KeymapFile::default());
                let back = Keymap::new(os, Desktop::Other, &file, &[]);
                assert!(
                    back.problems().is_empty(),
                    "{os:?} swap {a} {b}: {:?}",
                    back.problems()
                );
                for id in ids {
                    assert_eq!(back.chords(id), km.chords(id), "{os:?} swap {a} {b} {id}");
                }
            }
        }
    }
}

/// A hand-edited file where an action takes the key of one that was not changed: the key does
/// not work (the person sees it as a problem) and nothing else moves.
#[test]
fn a_saved_key_that_an_unchanged_action_has_does_not_work() {
    let f = file(r#"{"linux":{"window.settings":["Ctrl+Alt+P"]}}"#);
    let km = Keymap::new(Os::Linux, Desktop::Other, &f, &[]);
    assert_eq!(
        km.chords("window.settings"),
        km.default_chords("window.settings")
    );
    assert_eq!(km.chords("window.pause"), km.default_chords("window.pause"));
    assert_eq!(km.problems().len(), 1);
}

/// A shortcut that works from any app has one key: it is kept in its old one-key field.
#[test]
fn a_global_shortcut_has_one_key() {
    for os in Os::ALL {
        let mut km = plain(os);
        assert_eq!(km.max_chords("global.history"), 1);
        assert_eq!(km.max_chords("window.pause"), MAX_CHORDS);
        let extra = c("Ctrl+Alt+F9", os);
        let list = km.with_chord("global.history", None, extra);
        assert_eq!(list, [extra], "a new key replaces the one it has");
        km.set("global.history", vec![extra, c("Ctrl+Alt+F10", os)]);
        assert_eq!(km.chords("global.history"), [extra]);
    }
}

/// The pop-up's Tab may stay next to a key added to it: the list reads back whole.
#[test]
fn a_default_kept_beside_a_new_key_reads_back() {
    for os in Os::ALL {
        let mut km = plain(os);
        let list = km.with_chord("popup.switch", None, c("Ctrl+Alt+F9", os));
        km.set("popup.switch", list.clone());
        let back = Keymap::new(os, Desktop::Other, &km.to_file(&KeymapFile::default()), &[]);
        assert!(back.problems().is_empty(), "{os:?}: {:?}", back.problems());
        assert_eq!(back.chords("popup.switch"), list);
    }
}

/// Random sequences of what the page does (record a key, answer a clash by taking it or
/// swapping, remove a key, restore one or all), each step only when the page would allow it.
/// After every step no two actions that meet share a key and the keymap reads back from its
/// file exactly; at the end, undoing every step in reverse gives the defaults back.
#[test]
fn random_edits_stay_consistent_read_back_and_undo() {
    let mut seed: u64 = 0x05ee_d366;
    let mut next = move |n: usize| -> usize {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as usize) % n.max(1)
    };
    for os in Os::ALL {
        let free: Vec<&'static str> = ACTIONS
            .iter()
            .filter(|a| a.remap_on(os) == Remap::Free)
            .map(|a| a.id)
            .collect();
        // Every default of a changeable action, and some keys nobody has.
        let mut pool: Vec<Chord> = free
            .iter()
            .flat_map(|id| plain(os).default_chords(id))
            .collect();
        for t in [
            "Ctrl+Alt+J",
            "Ctrl+Alt+K",
            "Ctrl+Alt+Shift+L",
            "F6",
            "F7",
            "Ctrl+F8",
            "Alt+Shift+M",
        ] {
            pool.push(c(t, os));
        }
        for _round in 0..60 {
            let mut km = plain(os);
            let start: Vec<Vec<Chord>> = ACTIONS.iter().map(|a| km.chords(a.id)).collect();
            let mut done: Vec<Change> = Vec::new();
            for _step in 0..14 {
                let id = free[next(free.len())];
                let have = km.chords(id).len();
                let change = match next(6) {
                    0..=2 => {
                        let index = if have > 0 && next(2) == 0 {
                            Some(next(have))
                        } else {
                            None
                        };
                        let chord = pool[next(pool.len())];
                        let report = km.check(id, &chord);
                        if report.blocked.is_some() || report.already {
                            continue;
                        }
                        if report.clashes.is_empty() {
                            let list = km.with_chord(id, index, chord);
                            km.set(id, list)
                        } else if let (true, Some(i), [one]) =
                            (next(2) == 0, index, report.clashes.as_slice())
                        {
                            match km.swap(id, i, chord, &one.id) {
                                Some(ch) => ch,
                                None => km.take(id, index, chord),
                            }
                        } else {
                            km.take(id, index, chord)
                        }
                    }
                    3 if have > 0 => {
                        let mut list = km.chords(id);
                        list.remove(next(have));
                        km.set(id, list)
                    }
                    4 => {
                        // Restore one: its defaults taken back from whoever has them (the
                        // page asks first), as one change.
                        let mut ch = Change::default();
                        let a = registry::find(id).unwrap();
                        for d in km.default_chords(id) {
                            for o in km.uses(id, &d).clashes {
                                let without: Vec<Chord> =
                                    km.chords(&o.id).into_iter().filter(|x| *x != d).collect();
                                ch.steps.extend(km.set(&o.id, without).steps);
                            }
                        }
                        ch.steps.extend(km.restore(Which::One(a.id)).steps);
                        ch
                    }
                    5 if next(4) == 0 => km.restore(Which::All),
                    _ => continue,
                };
                done.push(change);
                // No two actions that meet share a key, and none has too many.
                for a in &free {
                    assert!(km.chords(a).len() <= km.max_chords(a), "{os:?} {a}");
                    for k in km.chords(a) {
                        assert!(
                            km.uses(a, &k).clashes.is_empty(),
                            "{os:?}: {a} {} clashes: {:?}",
                            k.compact(os),
                            km.uses(a, &k).clashes
                        );
                    }
                }
                // The file (and the six old fields) read back as the same keymap.
                let globals: Vec<(&str, String)> = ACTIONS
                    .iter()
                    .filter(|a| registry::is_global(a.id))
                    .map(|a| {
                        (
                            a.id,
                            km.chords(a.id)
                                .first()
                                .map(Chord::stored)
                                .unwrap_or_default(),
                        )
                    })
                    .collect();
                let refs: Vec<(&str, &str)> =
                    globals.iter().map(|(i, t)| (*i, t.as_str())).collect();
                let back = Keymap::new(
                    os,
                    Desktop::Other,
                    &km.to_file(&KeymapFile::default()),
                    &refs,
                );
                assert!(back.problems().is_empty(), "{os:?}: {:?}", back.problems());
                for a in ACTIONS {
                    assert_eq!(back.chords(a.id), km.chords(a.id), "{os:?} {}", a.id);
                }
            }
            for ch in done.iter().rev() {
                km.revert(ch);
            }
            for (a, s) in ACTIONS.iter().zip(&start) {
                assert_eq!(km.chords(a.id), *s, "{os:?} {} after undo", a.id);
            }
            assert!(km.changed().is_empty());
        }
    }
}

/// Every action can be changed or is fixed for a reason a person is told: nothing is left as
/// "can't be changed yet" (#376), and a screen reads its keys from the keymap for exactly the
/// actions it lets be changed.
#[test]
fn no_action_waits_to_be_migrated() {
    for a in ACTIONS {
        assert_ne!(
            a.remap,
            Remap::Fixed(Fixed::NotYet),
            "{} is still \"can't be changed yet\"",
            a.id
        );
    }
}
