//! A key press with its modifiers, and how it is written: parsed from the stored text, shown
//! as symbols or words for each system, and split into parts a screen reader can say.

use std::fmt;

/// The systems a default can differ on. The registry holds all three as data, never `cfg!`, so
/// a test on a Mac checks the Windows and Linux defaults too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    /// The system this build runs on.
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else {
            Os::Linux
        }
    }

    /// The name of this system's map in `settings.json`.
    pub fn storage_name(self) -> &'static str {
        match self {
            Os::Mac => "macos",
            Os::Windows => "windows",
            Os::Linux => "linux",
        }
    }

    pub const ALL: [Os; 3] = [Os::Mac, Os::Windows, Os::Linux];
}

/// The modifiers of a chord. `meta` is ⌘ on a Mac, the Windows key on Windows and Super on
/// Linux. The "command key" of Windows and Linux is `ctrl`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl Mods {
    pub const NONE: Mods = Mods {
        ctrl: false,
        alt: false,
        shift: false,
        meta: false,
    };

    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }
}

/// The keys a chord can have, by their stable names (also the names in `settings.json`).
const NAMES: &[&str] = &[
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "F13",
    "F14",
    "F15",
    "F16",
    "F17",
    "F18",
    "F19",
    "F20",
    "F21",
    "F22",
    "F23",
    "F24",
    "Enter",
    "Escape",
    "Tab",
    "Space",
    "Backspace",
    "Delete",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Comma",
    "Period",
    "Slash",
    "Semicolon",
    "Minus",
    "Equal",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "Quote",
    "Backquote",
    "Question",
];

/// A key of the keyboard, by its meaning (the letter it types), not its place.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(u8);

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Key {
    /// Every key, in the order of [`Key::name`]'s table.
    pub fn all() -> impl Iterator<Item = Key> {
        (0..NAMES.len() as u8).map(Key)
    }

    /// The stable name: `A`, `7`, `F5`, `Enter`, `ArrowUp`, `Comma`.
    pub fn name(self) -> &'static str {
        NAMES.get(usize::from(self.0)).copied().unwrap_or("")
    }

    /// Read a key's name. Letters in either case, and the names other tools use (`Esc`,
    /// `Return`, `Left`, `KeyP`, `Digit1`, `,`).
    pub fn parse(text: &str) -> Option<Key> {
        let t = text.trim();
        let alias = match t.to_ascii_lowercase().as_str() {
            "esc" => "Escape",
            "return" => "Enter",
            "del" => "Delete",
            "left" => "ArrowLeft",
            "right" => "ArrowRight",
            "up" => "ArrowUp",
            "down" => "ArrowDown",
            "pgup" | "pageup" => "PageUp",
            "pgdn" | "pagedown" => "PageDown",
            "," => "Comma",
            "." => "Period",
            "/" => "Slash",
            ";" => "Semicolon",
            "-" => "Minus",
            "=" => "Equal",
            "[" => "BracketLeft",
            "]" => "BracketRight",
            "\\" => "Backslash",
            "'" => "Quote",
            "`" => "Backquote",
            "?" => "Question",
            _ => "",
        };
        let t = if alias.is_empty() { t } else { alias };
        let t = t
            .strip_prefix("Key")
            .or_else(|| t.strip_prefix("Digit"))
            .filter(|rest| rest.len() == 1)
            .unwrap_or(t);
        NAMES
            .iter()
            .position(|n| n.eq_ignore_ascii_case(t))
            .map(|p| Key(p as u8))
    }

    /// A function key: nothing types it, so it may stand alone.
    pub fn is_function(self) -> bool {
        let n = self.name();
        n.len() >= 2 && n.starts_with('F') && n[1..].bytes().all(|b| b.is_ascii_digit())
    }

    /// A key that types a character (a letter, a digit, a punctuation mark or Space).
    pub fn types_text(self) -> bool {
        let n = self.name();
        n.len() == 1
            || matches!(
                n,
                "Space"
                    | "Comma"
                    | "Period"
                    | "Slash"
                    | "Semicolon"
                    | "Minus"
                    | "Equal"
                    | "BracketLeft"
                    | "BracketRight"
                    | "Backslash"
                    | "Quote"
                    | "Backquote"
                    | "Question"
            )
    }

    /// The key as shown, for `os`: `⏎` on a Mac, `Enter` elsewhere.
    pub fn label(self, os: Os) -> String {
        let mac = os == Os::Mac;
        match self.name() {
            "Enter" if mac => "⏎",
            "Enter" => "Enter",
            "Escape" if mac => "esc",
            "Escape" => "Esc",
            "Tab" if mac => "⇥",
            "Backspace" if mac => "⌫",
            "Delete" if mac => "⌦",
            "ArrowUp" => "↑",
            "ArrowDown" => "↓",
            "ArrowLeft" => "←",
            "ArrowRight" => "→",
            "PageUp" => "Page Up",
            "PageDown" => "Page Down",
            "Comma" => ",",
            "Period" => ".",
            "Slash" => "/",
            "Semicolon" => ";",
            "Minus" => "-",
            "Equal" => "=",
            "BracketLeft" => "[",
            "BracketRight" => "]",
            "Backslash" => "\\",
            "Quote" => "'",
            "Backquote" => "`",
            "Question" => "?",
            other => other,
        }
        .to_string()
    }
}

/// One part of a chord, for showing it as keycaps or saying it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Ctrl,
    Alt,
    Shift,
    Meta,
    Key(String),
}

/// A key press with its modifiers: `⇧⌘V`, `Ctrl+Shift+V`, `F2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Chord {
    pub mods: Mods,
    pub key: Key,
}

impl Chord {
    pub fn new(mods: Mods, key: Key) -> Chord {
        Chord { mods, key }
    }

    /// Read a chord from text: `Ctrl+Alt+K`, `Cmd+Shift+V`, `CmdOrCtrl+Shift+Space`, `F5`.
    /// `CmdOrCtrl` is ⌘ on a Mac and Ctrl elsewhere. None for anything that is not one key with
    /// known modifiers.
    pub fn parse(text: &str, os: Os) -> Option<Chord> {
        let mut mods = Mods::NONE;
        let mut parts: Vec<&str> = text.trim().split('+').map(str::trim).collect();
        // "Ctrl++" (a plus key) is not a chord here: Key has no Plus.
        let key = Key::parse(parts.pop()?)?;
        for p in parts {
            match p.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "option" | "opt" => mods.alt = true,
                "shift" => mods.shift = true,
                "cmd" | "command" | "super" | "win" | "meta" => mods.meta = true,
                "cmdorctrl" | "commandorcontrol" | "cmdorcontrol" | "commandorctrl" | "mod" => {
                    if os == Os::Mac {
                        mods.meta = true;
                    } else {
                        mods.ctrl = true;
                    }
                }
                _ => return None,
            }
        }
        Some(Chord { mods, key })
    }

    /// The text `settings.json` holds: `Ctrl+Alt+Shift+Cmd+K`, modifiers in a fixed order, `Cmd`
    /// for ⌘, Win or Super. Reads back with [`Chord::parse`].
    pub fn stored(&self) -> String {
        let mut s = String::new();
        for (on, name) in [
            (self.mods.ctrl, "Ctrl"),
            (self.mods.alt, "Alt"),
            (self.mods.shift, "Shift"),
            (self.mods.meta, "Cmd"),
        ] {
            if on {
                s.push_str(name);
                s.push('+');
            }
        }
        s.push_str(self.key.name());
        s
    }

    /// The parts in the order of the system: `⌃ ⌥ ⇧ ⌘` on a Mac, `Ctrl Alt Shift Win|Super`
    /// elsewhere, then the key.
    pub fn parts(&self, os: Os) -> Vec<Part> {
        let mut out = Vec::new();
        for (on, p) in [
            (self.mods.ctrl, Part::Ctrl),
            (self.mods.alt, Part::Alt),
            (self.mods.shift, Part::Shift),
            (self.mods.meta, Part::Meta),
        ] {
            if on {
                out.push(p);
            }
        }
        out.push(Part::Key(self.key.label(os)));
        out
    }

    /// One part as keycap text: the symbol on a Mac, the word elsewhere ("Super" on Linux).
    pub fn part_label(part: &Part, os: Os) -> String {
        match (part, os) {
            (Part::Ctrl, Os::Mac) => "⌃".into(),
            (Part::Alt, Os::Mac) => "⌥".into(),
            (Part::Shift, Os::Mac) => "⇧".into(),
            (Part::Meta, Os::Mac) => "⌘".into(),
            (Part::Ctrl, _) => "Ctrl".into(),
            (Part::Alt, _) => "Alt".into(),
            (Part::Shift, _) => "Shift".into(),
            (Part::Meta, Os::Windows) => "Win".into(),
            (Part::Meta, Os::Linux) => "Super".into(),
            (Part::Key(k), _) => k.clone(),
        }
    }

    /// The compact form, for badges, menus, the strip and sentences: `⇧⌘V`, `Ctrl+Shift+V`.
    pub fn compact(&self, os: Os) -> String {
        let parts: Vec<String> = self
            .parts(os)
            .iter()
            .map(|p| Self::part_label(p, os))
            .collect();
        if os == Os::Mac {
            parts.concat()
        } else {
            parts.join("+")
        }
    }

    /// The keycap form: one text per cap (`⇧`, `⌘`, `V`).
    pub fn caps(&self, os: Os) -> Vec<String> {
        self.parts(os)
            .iter()
            .map(|p| Self::part_label(p, os))
            .collect()
    }

    /// Does this chord use a modifier other than Shift (the ones a global shortcut needs)?
    pub fn has_real_modifier(&self) -> bool {
        self.mods.ctrl || self.mods.alt || self.mods.meta
    }
}

#[cfg(test)]
mod tests {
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
        assert_eq!(c("alt+option+k", Os::Linux).mods.alt, true);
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
}
