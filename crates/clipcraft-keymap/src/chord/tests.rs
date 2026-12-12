use super::*;

fn c(t: &str, os: Os) -> Chord {
    Chord::parse(t, os).unwrap()
}

#[test]
fn cmd_or_ctrl_follows_the_system() {
    let mac = c("CmdOrCtrl+Shift+V", Os::Mac);
    assert!(mac.mods.meta && !mac.mods.ctrl);
    for os in [Os::Windows, Os::Linux] {
        let other = c("CmdOrCtrl+Shift+V", os);
        assert!(other.mods.ctrl && !other.mods.meta);
    }
}

#[test]
fn stored_text_reads_back_the_same() {
    for os in Os::ALL {
        for key in Key::all() {
            for bits in 0..16u8 {
                let mods = Mods {
                    ctrl: bits & 1 != 0,
                    alt: bits & 2 != 0,
                    shift: bits & 4 != 0,
                    meta: bits & 8 != 0,
                };
                let chord = Chord::new(mods, key);
                assert_eq!(Chord::parse(&chord.stored(), os), Some(chord), "{chord:?}");
            }
        }
    }
}

#[test]
fn what_cannot_be_read_is_none() {
    for bad in [
        "",
        "+",
        "Ctrl+",
        "Ctrl+Hyper+K",
        "Ctrl+KK",
        "K+Ctrl",
        "Ctrl+Alt",
    ] {
        assert_eq!(Chord::parse(bad, Os::Linux), None, "{bad:?}");
    }
    assert!(c("alt+option+k", Os::Linux).mods.alt);
    assert_eq!(c("Ctrl+KeyP", Os::Linux).key.name(), "P");
    assert_eq!(c("Ctrl+Digit1", Os::Linux).key.name(), "1");
    assert_eq!(c("Esc", Os::Linux).key.name(), "Escape");
}

/// Display (Q8 and the spec's §5.8): the system's own order and words, "Super" on Linux.
#[test]
fn compact_form_per_system() {
    let chord = c("Ctrl+Alt+Shift+Cmd+V", Os::Mac);
    assert_eq!(chord.compact(Os::Mac), "⌃⌥⇧⌘V");
    assert_eq!(chord.compact(Os::Windows), "Ctrl+Alt+Shift+Win+V");
    assert_eq!(chord.compact(Os::Linux), "Ctrl+Alt+Shift+Super+V");
    let enter = c("CmdOrCtrl+Enter", Os::Mac);
    assert_eq!(enter.compact(Os::Mac), "⌘⏎");
    let enter = c("CmdOrCtrl+Enter", Os::Linux);
    assert_eq!(enter.compact(Os::Linux), "Ctrl+Enter");
    assert_eq!(
        c("CmdOrCtrl+Alt+ArrowLeft", Os::Mac).compact(Os::Mac),
        "⌥⌘←"
    );
    assert_eq!(
        c("CmdOrCtrl+Shift+Delete", Os::Windows).compact(Os::Windows),
        "Ctrl+Shift+Delete"
    );
    assert_eq!(c("F2", Os::Mac).compact(Os::Mac), "F2");
    assert_eq!(c("Escape", Os::Mac).compact(Os::Mac), "esc");
    assert_eq!(c("Escape", Os::Linux).compact(Os::Linux), "Esc");
}

#[test]
fn keycaps_are_one_text_per_cap() {
    assert_eq!(
        c("CmdOrCtrl+Shift+V", Os::Mac).caps(Os::Mac),
        ["⇧", "⌘", "V"]
    );
    assert_eq!(
        c("CmdOrCtrl+Shift+V", Os::Linux).caps(Os::Linux),
        ["Ctrl", "Shift", "V"]
    );
    assert_eq!(c("Cmd+K", Os::Linux).caps(Os::Linux), ["Super", "K"]);
}

#[test]
fn function_keys_and_typing_keys() {
    assert!(Key::parse("F12").unwrap().is_function());
    assert!(!Key::parse("F").unwrap().is_function());
    assert!(Key::parse("Space").unwrap().types_text());
    assert!(!Key::parse("Enter").unwrap().types_text());
}
