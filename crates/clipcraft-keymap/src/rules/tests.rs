use super::*;
use crate::chord::Key;

fn c(t: &str, os: Os) -> Chord {
    Chord::parse(t, os).unwrap()
}

/// The rule the global shortcuts have always had.
#[test]
fn global_refusals_are_todays_rule() {
    let refused = |t: &str| global_refusal(&c(t, Os::Linux));
    assert_eq!(refused("Shift+V"), Some(Why::NeedsModifier));
    assert_eq!(refused("V"), Some(Why::NeedsModifier));
    assert_eq!(refused("F5"), None);
    for t in [
        "Ctrl+V",
        "Ctrl+C",
        "Cmd+X",
        "Ctrl+Z",
        "Ctrl+A",
        "Ctrl+Q",
        "Ctrl+W",
        "Ctrl+Tab",
        "Cmd+Space",
        "Ctrl+Shift+Z",
        "Cmd+Shift+Tab",
        "Alt+Tab",
        "Alt+F4",
    ] {
        assert_eq!(refused(t), Some(Why::SystemKey), "{t}");
    }
    for t in [
        "Ctrl+Shift+V",
        "Ctrl+Alt+V",
        "Ctrl+Space",
        "Alt+Space",
        "Cmd+H",
        "Ctrl+Alt+C",
        "Ctrl+Shift+Space",
    ] {
        assert_eq!(refused(t), None, "{t}");
    }
}

#[test]
fn in_app_refusals() {
    let r = |t: &str, os: Os| in_app_refusal(os, &c(t, os));
    assert_eq!(r("Escape", Os::Mac), Some(Why::EscOrTab));
    assert_eq!(r("Tab", Os::Linux), Some(Why::EscOrTab));
    assert_eq!(r("Shift+Tab", Os::Linux), Some(Why::EscOrTab));
    assert_eq!(
        r("Ctrl+Tab", Os::Linux),
        None,
        "Ctrl+Tab is the second tab key"
    );
    assert_eq!(r("K", Os::Mac), Some(Why::PlainKey));
    assert_eq!(r("Shift+K", Os::Mac), Some(Why::PlainKey));
    assert_eq!(r("F2", Os::Mac), None);
    assert_eq!(r("Cmd+K", Os::Linux), Some(Why::Unseen));
    assert_eq!(r("Cmd+K", Os::Mac), None);
    assert_eq!(r("Ctrl+V", Os::Linux), Some(Why::TextKey));
    assert_eq!(r("Cmd+V", Os::Mac), Some(Why::TextKey));
    assert_eq!(r("Ctrl+V", Os::Mac), None, "⌃V is not paste on a Mac");
    assert_eq!(r("Ctrl+H", Os::Windows), Some(Why::TextKey));
    assert_eq!(r("Ctrl+Y", Os::Windows), Some(Why::TextKey));
    assert_eq!(r("Cmd+Y", Os::Mac), None);
    assert_eq!(r("Ctrl+A", Os::Mac), Some(Why::TextKey));
    assert_eq!(r("Alt+ArrowLeft", Os::Mac), Some(Why::TextKey));
    assert_eq!(r("Alt+ArrowLeft", Os::Linux), None);
    assert_eq!(r("Ctrl+ArrowLeft", Os::Linux), Some(Why::TextKey));
    assert_eq!(r("Home", Os::Linux), Some(Why::PlainKey));
}

#[test]
fn advice_per_system() {
    let g = [Scope::Global];
    let ids = |os: Os, d: Desktop, t: &str, scopes: &[Scope]| -> Vec<&'static str> {
        advice(os, d, &c(t, os), scopes)
            .iter()
            .map(|n| n.id)
            .collect()
    };
    assert_eq!(
        ids(Os::Linux, Desktop::Other, "Ctrl+Shift+V", &g),
        ["global_paste_linux"]
    );
    assert_eq!(
        ids(Os::Windows, Desktop::Other, "Ctrl+Shift+V", &g),
        ["global_paste_windows"]
    );
    assert_eq!(
        ids(Os::Mac, Desktop::Other, "Cmd+Shift+V", &g),
        ["global_paste_mac"]
    );
    // The same keys inside the window take nothing from other apps.
    assert!(ids(Os::Linux, Desktop::Other, "Ctrl+Shift+V", &[Scope::History]).is_empty());
    assert_eq!(
        ids(
            Os::Linux,
            Desktop::Gnome,
            "Ctrl+Alt+ArrowLeft",
            &[Scope::Window]
        ),
        ["gnome_workspaces"]
    );
    assert!(
        ids(
            Os::Linux,
            Desktop::Kde,
            "Ctrl+Alt+ArrowLeft",
            &[Scope::Window]
        )
        .is_empty()
    );
    assert!(
        ids(
            Os::Windows,
            Desktop::Other,
            "Ctrl+Alt+ArrowLeft",
            &[Scope::Window]
        )
        .is_empty()
    );
    assert_eq!(
        ids(Os::Mac, Desktop::Other, "Ctrl+Space", &[Scope::Popup]),
        ["mac_input_source"]
    );
    assert_eq!(
        ids(Os::Windows, Desktop::Other, "Ctrl+Space", &[Scope::Popup]),
        ["input_method"]
    );
    assert!(ids(Os::Linux, Desktop::Other, "Ctrl+Alt+P", &[Scope::Window]).is_empty());
    assert_eq!(
        ids(Os::Mac, Desktop::Other, "Alt+P", &[Scope::Popup]),
        ["mac_option_types"]
    );
}

#[test]
fn every_note_text_has_a_place_for_the_keys() {
    for os in Os::ALL {
        for desktop in [Desktop::Other, Desktop::Gnome, Desktop::Kde] {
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
                    for scopes in [&[Scope::Global][..], &[Scope::Window][..]] {
                        for n in advice(os, desktop, &chord, scopes) {
                            assert_eq!(n.text.matches("{}").count(), 1, "{}", n.id);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_desktop_is_read_from_the_environment_value() {
    assert_eq!(Desktop::from_env_value("ubuntu:GNOME"), Desktop::Gnome);
    assert_eq!(Desktop::from_env_value("GNOME"), Desktop::Gnome);
    assert_eq!(Desktop::from_env_value("KDE"), Desktop::Kde);
    assert_eq!(Desktop::from_env_value("XFCE"), Desktop::Other);
    assert_eq!(Desktop::from_env_value(""), Desktop::Other);
}
