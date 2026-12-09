//! What may not be a shortcut, and what is allowed with a warning. Data and small functions of
//! a chord and a system, so all three systems are tested on any machine.

use crate::chord::{Chord, Mods, Os};
use crate::scope::Scope;

/// Why keys cannot be given to an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// A global shortcut needs ⌘, Ctrl or Alt (or a function key), or it would fire while
    /// typing anywhere.
    NeedsModifier,
    /// A key that types a letter or edits text needs a modifier (or a function key).
    PlainKey,
    /// The system and other apps rely on it (copy, paste, undo, switching apps…).
    SystemKey,
    /// A text-editing key: the system's text fields use it.
    TextKey,
    /// Esc and Tab are never given to an action: Esc always gets you out, Tab moves the focus.
    EscOrTab,
    /// The Windows or Super key is not seen by a window.
    Unseen,
    /// The action's keys cannot be changed (the reason is [`crate::Fixed`]).
    NotChangeable,
    /// Another action that cannot be changed has the keys, in a place where both work.
    TakenByFixed { name: &'static str },
}

/// A fact about a chord that does not block it. `text` is English with `{}` for the keys: the
/// app translates it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub id: &'static str,
    pub text: &'static str,
}

/// The Linux desktop, when it matters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Desktop {
    #[default]
    Other,
    Gnome,
    Kde,
}

impl Desktop {
    /// Read `XDG_CURRENT_DESKTOP` (a colon-separated list: `ubuntu:GNOME`).
    pub fn from_env_value(value: &str) -> Desktop {
        let v = value.to_ascii_lowercase();
        let any = |name: &str| v.split(':').any(|p| p.trim() == name);
        if any("gnome") || any("unity") || any("budgie") || any("pantheon") {
            Desktop::Gnome
        } else if any("kde") {
            Desktop::Kde
        } else {
            Desktop::Other
        }
    }
}

/// Is this chord one the global-shortcut rule refuses? It needs ⌘, Ctrl or Alt (a function key
/// may be alone), and must not be a combination the system relies on. This is the rule of
/// `hotkeys::check_shortcut`, moved here unchanged: nothing is added to it, because it also
/// checks shortcuts already stored, so a new entry would switch off one somebody uses.
pub fn global_refusal(chord: &Chord) -> Option<Why> {
    if !chord.has_real_modifier() && !chord.key.is_function() {
        return Some(Why::NeedsModifier);
    }
    if system_reserved(chord) {
        return Some(Why::SystemKey);
    }
    None
}

fn system_reserved(chord: &Chord) -> bool {
    let m = chord.mods;
    let name = chord.key.name();
    let only_ctrl_or_meta = !m.alt && !m.shift && (m.ctrl != m.meta);
    let ctrl_or_meta_with_shift_only = m.shift && !m.alt && (m.ctrl != m.meta);
    (only_ctrl_or_meta && matches!(name, "C" | "V" | "X" | "Z" | "A" | "Q" | "W" | "Tab"))
        || (m.meta && !m.ctrl && !m.alt && !m.shift && name == "Space")
        || (ctrl_or_meta_with_shift_only && matches!(name, "Z" | "Tab"))
        || (m.alt && !m.ctrl && !m.shift && !m.meta && matches!(name, "Tab" | "F4"))
}

/// Why `chord` cannot be given to an action that works inside the window. None: it can.
pub fn in_app_refusal(os: Os, chord: &Chord) -> Option<Why> {
    let m = chord.mods;
    let name = chord.key.name();
    if matches!(name, "Escape" | "Tab") && !m.ctrl && !m.alt && !m.meta {
        return Some(Why::EscOrTab);
    }
    if m.meta && os != Os::Mac {
        return Some(Why::Unseen);
    }
    if !m.ctrl && !m.alt && !m.meta && !chord.key.is_function() {
        return Some(Why::PlainKey);
    }
    if text_key(os, chord) {
        return Some(Why::TextKey);
    }
    None
}

/// The keys a text field uses itself. Taking one for an action would break typing.
fn text_key(os: Os, chord: &Chord) -> bool {
    let m = chord.mods;
    let name = chord.key.name();
    let command = if os == Os::Mac {
        m.meta && !m.ctrl && !m.alt
    } else {
        m.ctrl && !m.alt && !m.meta
    };
    // Select all, copy, cut, paste, undo, redo.
    if command && !m.shift && matches!(name, "A" | "C" | "X" | "V" | "Z") {
        return true;
    }
    if command && m.shift && name == "Z" {
        return true;
    }
    if os != Os::Mac && command && !m.shift && name == "Y" {
        return true;
    }
    // Delete a character, to the end or the start of the line, a word (every system).
    if m.ctrl && !m.alt && !m.meta && !m.shift && matches!(name, "H" | "K" | "U" | "W") {
        return true;
    }
    // Move and delete the way a Mac does everywhere.
    if os == Os::Mac && m.ctrl && !m.alt && !m.meta && matches!(name, "A" | "E" | "B" | "F" | "D") {
        return true;
    }
    // Move by word and delete a word.
    let word_mod = if os == Os::Mac {
        m.alt && !m.ctrl && !m.meta
    } else {
        m.ctrl && !m.alt && !m.meta
    };
    if word_mod
        && (matches!(name, "ArrowLeft" | "ArrowRight")
            || (!m.shift && matches!(name, "Backspace" | "Delete")))
    {
        return true;
    }
    // To the ends of the line, and by a whole line (Mac).
    if os == Os::Mac && command && matches!(name, "ArrowLeft" | "ArrowRight" | "Backspace") {
        return true;
    }
    // Home, End and the arrows alone, with or without Shift.
    !m.ctrl
        && !m.alt
        && !m.meta
        && matches!(
            name,
            "Home" | "End" | "ArrowLeft" | "ArrowRight" | "Backspace" | "Delete"
        )
}

/// What a person should know about `chord` as a shortcut for something that works in `scopes`,
/// when it is allowed. Each is a checked fact of that system; the test only checks the shape.
pub fn advice(os: Os, desktop: Desktop, chord: &Chord, scopes: &[Scope]) -> Vec<Note> {
    let global = scopes.contains(&Scope::Global);
    let m = chord.mods;
    let name = chord.key.name();
    let only = |ctrl: bool, alt: bool, shift: bool, meta: bool| {
        m == Mods {
            ctrl,
            alt,
            shift,
            meta,
        }
    };
    let command = |shift: bool| {
        if os == Os::Mac {
            only(false, false, shift, true)
        } else {
            only(true, false, shift, false)
        }
    };
    let mut out = Vec::new();
    if global && command(true) && name == "V" {
        out.push(match os {
            Os::Linux => Note {
                id: "global_paste_linux",
                text: "{} pastes in most Linux terminals. As a shortcut that works from any app, it would take that key from them.",
            },
            Os::Windows => Note {
                id: "global_paste_windows",
                text: "{} pastes as plain text in browsers and chat apps. As a shortcut that works from any app, it would take that key from them.",
            },
            Os::Mac => Note {
                id: "global_paste_mac",
                text: "{} pastes without formatting in several browsers and chat apps. As a shortcut that works from any app, it would take that key from them.",
            },
        });
    }
    if global && command(true) && name == "B" {
        out.push(Note {
            id: "global_bookmarks",
            text: "{} shows or hides the bookmarks bar in the common browsers. As a shortcut that works from any app, it would take that key from them.",
        });
    }
    if global && command(true) && name == "Space" {
        out.push(Note {
            id: "global_quick_access",
            text: "{} is the quick-access key of some password managers and shows hints in some code editors.",
        });
    }
    if os == Os::Mac && only(true, false, false, false) && name == "Space" {
        out.push(Note {
            id: "mac_input_source",
            text: "{} changes the input source on a Mac with more than one keyboard or input method set up, and the system takes the key first.",
        });
    }
    if os != Os::Mac && only(true, false, false, false) && name == "Space" {
        out.push(Note {
            id: "input_method",
            text: "{} switches the input method for people who type Chinese, Japanese or Korean, and the system takes the key first.",
        });
    }
    if os == Os::Linux
        && desktop == Desktop::Gnome
        && only(true, true, false, false)
        && matches!(name, "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown")
    {
        out.push(Note {
            id: "gnome_workspaces",
            text: "{} moves between workspaces in GNOME, and the desktop takes the key first.",
        });
    }
    if os == Os::Mac && only(false, true, false, false) && chord.key.types_text() && name != "Space"
    {
        out.push(Note {
            id: "mac_option_types",
            text: "{} types a character on many Mac keyboards, so it may reach the text instead.",
        });
    }
    if global {
        if os == Os::Mac
            && only(false, false, false, true)
            && matches!(name, "H" | "M" | "Backquote")
        {
            out.push(Note {
                id: "mac_system_key",
                text: "{} is used by macOS (hide, minimize or switch windows), and it takes the key first.",
            });
        }
        if os == Os::Windows
            && ((only(false, true, false, false) && name == "Space")
                || (only(true, false, false, false) && name == "Escape"))
        {
            out.push(Note {
                id: "windows_system_key",
                text: "{} is used by Windows (the window menu or the Start menu), and it takes the key first.",
            });
        }
        if os == Os::Linux
            && ((only(false, true, false, false) && name == "F2")
                || (only(true, true, false, false) && matches!(name, "T" | "Delete")))
        {
            out.push(Note {
                id: "linux_system_key",
                text: "{} is used by the desktop (run a command, open a terminal or end the session), and it takes the key first.",
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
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
}
