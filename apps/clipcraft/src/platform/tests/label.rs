/// A stored shortcut reads in the system's order (`10-05`), whatever order the text has:
/// Apple's ⌃ ⌥ ⇧ ⌘ on a Mac, Ctrl+Alt+Shift+Win elsewhere; Return is ⏎ / Enter.
#[test]
fn hotkeys_read_in_the_system_order() {
    use super::super::pretty_hotkey_for as p;
    assert_eq!(p("CmdOrCtrl+Shift+V", true), "⇧⌘V");
    assert_eq!(p("Shift+CmdOrCtrl+V", true), "⇧⌘V");
    assert_eq!(p("CmdOrCtrl+Alt+R", true), "⌥⌘R");
    assert_eq!(p("Cmd+Ctrl+Shift+Alt+P", true), "⌃⌥⇧⌘P");
    assert_eq!(p("CmdOrCtrl+Enter", true), "⌘⏎");
    assert_eq!(p("CmdOrCtrl+Shift+V", false), "Ctrl+Shift+V");
    assert_eq!(p("Shift+Alt+CmdOrCtrl+V", false), "Ctrl+Alt+Shift+V");
    assert_eq!(p("Cmd+Shift+ArrowLeft", false), "Shift+Win+←");
    // Linux calls the key Super (Q8 of docs/specs/shortcuts.md; the keymap says the same).
    assert_eq!(
        super::super::pretty_hotkey_on("Cmd+Shift+ArrowLeft", clipcraft_keymap::Os::Linux),
        "Shift+Super+←"
    );
    assert_eq!(
        super::super::pretty_hotkey_on("Super+K", clipcraft_keymap::Os::Windows),
        "Win+K"
    );
    assert_eq!(p("CmdOrCtrl+Enter", false), "Ctrl+Enter");
    assert_eq!(p("F5", false), "F5");
}
