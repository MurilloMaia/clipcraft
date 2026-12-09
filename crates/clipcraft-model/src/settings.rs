//! The choices Settings offers whose values `settings.json` stores by the variant's name.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensitiveAction {
    /// Keep for a short time, then remove automatically.
    Expire,
    /// Never put it in the history at all.
    Ignore,
    /// Keep it like anything else (still masked, never written to disk).
    Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortBy {
    /// Most recently copied or used first.
    LastUsed,
    /// When it was first copied, newest first.
    Copied,
    /// Most used first.
    MostUsed,
}

/// Where the quick pop-up appears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PopupPosition {
    Cursor,
    MenuIcon,
    ScreenCenter,
    LastPosition,
}

/// How typing in search finds items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchMode {
    /// The words as typed (any case).
    Exact,
    /// The letters in order, with gaps ("mtng" finds "meeting").
    Fuzzy,
    /// A pattern (regular expression).
    Regex,
    /// Exact first, then pattern, then fuzzy.
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Highlight {
    Color,
    Underline,
    Off,
}

/// What the history / snippets shortcut opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenMode {
    /// A small list at the mouse pointer: search, pick, paste.
    Popup,
    /// The full ClipCraft window.
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClearEvery {
    Never,
    Hour,
    Day,
    Week,
}

impl ClearEvery {
    pub fn secs(self) -> Option<u64> {
        match self {
            ClearEvery::Never => None,
            ClearEvery::Hour => Some(3600),
            ClearEvery::Day => Some(86_400),
            ClearEvery::Week => Some(7 * 86_400),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrayIconStyle {
    #[default]
    Clipboard,
    Stack,
    Bookmark,
}

/// The mark drawn in the menu bar or system tray. The old three-way setting remains in
/// `tray_icon_style`; marks that older builds do not know are stored separately so their
/// settings reader can still open the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum TrayIconMark {
    /// The colour ClipCraft app icon: the default on Windows and Linux.
    AppIcon,
    /// The monochrome ClipCraft mark (a solid clipboard with the selected row cut out): the
    /// default on macOS, where the system tints it.
    AppMark,
    /// The earlier monochrome ClipCraft mark (the app icon's tile with the clipboard cut out).
    AppMarkTile,
    /// Outline stack/tabs.
    Stack,
    /// Keep the previous release's bookmark mark readable.
    Bookmark,
    PaperClip,
    Scissors,
    TabsFilled,
}

impl TrayIconMark {
    /// The choices shown in Settings, in their visual order.
    pub const ALL: [Self; 8] = [
        Self::AppIcon,
        Self::AppMark,
        Self::AppMarkTile,
        Self::PaperClip,
        Self::Scissors,
        Self::Stack,
        Self::TabsFilled,
        Self::Bookmark,
    ];

    /// The old value a previous release reads from `tray_icon_style`.
    pub const fn legacy_style(self) -> TrayIconStyle {
        match self {
            Self::Stack | Self::TabsFilled => TrayIconStyle::Stack,
            Self::Bookmark => TrayIconStyle::Bookmark,
            Self::AppIcon
            | Self::AppMark
            | Self::AppMarkTile
            | Self::PaperClip
            | Self::Scissors => TrayIconStyle::Clipboard,
        }
    }

    /// Whether this choice needs the optional field understood only by newer builds, given
    /// the `default` mark of the system (the app decides it: the model knows no platform).
    /// With no field, `Clipboard` means that default, so every other mark that older builds
    /// cannot express in `tray_icon_style` needs the field, and the default does not.
    pub fn needs_extension(self, default: Self) -> bool {
        self != default && !matches!(self, Self::Stack | Self::Bookmark)
    }

    pub(crate) fn from_stored(value: &str) -> Option<Self> {
        Some(match value {
            "AppIcon" => Self::AppIcon,
            "AppMark" => Self::AppMark,
            "AppMarkTile" => Self::AppMarkTile,
            // Three clipboard marks of 0.13 and 0.14, since removed: a person who chose one
            // gets the ClipCraft clipboard mark, the closest still offered.
            "ClipboardLines" | "ClipboardPlain" | "ClipboardCheck" => Self::AppMark,
            "PaperClip" => Self::PaperClip,
            "Scissors" => Self::Scissors,
            "Stack" => Self::Stack,
            "Bookmark" => Self::Bookmark,
            "TabsFilled" => Self::TabsFilled,
            _ => return None,
        })
    }
}

impl<'de> Deserialize<'de> for TrayIconMark {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        // The settings-file reader handles unknown marks leniently. Standalone enum parsing
        // stays strict, like the other persisted enums.
        Self::from_stored(&value).ok_or_else(|| {
            serde::de::Error::unknown_variant(
                &value,
                &[
                    "AppIcon",
                    "AppMark",
                    "AppMarkTile",
                    "PaperClip",
                    "Scissors",
                    "Stack",
                    "Bookmark",
                    "TabsFilled",
                ],
            )
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfidentialAction {
    /// Keep it for the temporary time, hidden.
    Temporary,
    /// Don't put it in the history.
    Ignore,
    /// Save it like anything else.
    Record,
}

/// Settings → Privacy & secrets → Temporary items (#364): how a copy that has just become
/// temporary is announced. Stored by variant name, like the other choices; a name this build
/// does not know reads as the default (`System`), see `TemporaryNotice::from_stored`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemporaryNotice {
    /// Nothing is said (the menu-bar clock, if on, still shows).
    Off,
    /// A short message in ClipCraft's own window.
    InApp,
    /// The operating system's notification (where this build can send one).
    #[default]
    System,
}

impl TemporaryNotice {
    pub const ALL: [TemporaryNotice; 3] = [Self::Off, Self::InApp, Self::System];

    /// The choice stored under `name` (a later version's unknown name is `None`).
    pub fn from_stored(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|c| format!("{c:?}").as_str() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three clipboard marks of 0.13 and 0.14 are gone from the list; a file that chose one
    /// still loads, as the ClipCraft clipboard mark, and the earlier tile mark is its own choice.
    #[test]
    fn removed_clipboard_marks_load_as_the_clipcraft_mark() {
        for old in ["ClipboardLines", "ClipboardPlain", "ClipboardCheck"] {
            let mark: TrayIconMark = serde_json::from_str(&format!("\"{old}\"")).unwrap();
            assert_eq!(mark, TrayIconMark::AppMark, "{old}");
            assert!(!TrayIconMark::ALL.iter().any(|m| format!("{m:?}") == old));
        }
        let tile: TrayIconMark = serde_json::from_str("\"AppMarkTile\"").unwrap();
        assert_eq!(tile, TrayIconMark::AppMarkTile);
        assert_eq!(serde_json::to_string(&tile).unwrap(), "\"AppMarkTile\"");
        assert!(TrayIconMark::ALL.contains(&TrayIconMark::AppMarkTile));
    }

    /// `settings.json` stores a choice by its variant's name: renaming a variant would make every
    /// saved file unreadable.
    #[test]
    fn choices_are_stored_by_their_variant_names() {
        fn stored<T: Serialize>(v: T) -> String {
            serde_json::to_string(&v).unwrap()
        }
        assert_eq!(stored(ThemeChoice::System), r#""System""#);
        assert_eq!(stored(SensitiveAction::Expire), r#""Expire""#);
        assert_eq!(stored(SortBy::LastUsed), r#""LastUsed""#);
        assert_eq!(stored(PopupPosition::ScreenCenter), r#""ScreenCenter""#);
        assert_eq!(stored(SearchMode::Regex), r#""Regex""#);
        assert_eq!(stored(Highlight::Underline), r#""Underline""#);
        assert_eq!(stored(OpenMode::Window), r#""Window""#);
        assert_eq!(stored(ClearEvery::Week), r#""Week""#);
        assert_eq!(stored(TrayIconStyle::Bookmark), r#""Bookmark""#);
        assert_eq!(stored(ConfidentialAction::Temporary), r#""Temporary""#);
        assert_eq!(stored(TemporaryNotice::InApp), r#""InApp""#);
        assert_eq!(stored(TemporaryNotice::System), r#""System""#);
    }

    #[test]
    fn clear_every_in_seconds() {
        assert_eq!(ClearEvery::Never.secs(), None);
        assert_eq!(ClearEvery::Hour.secs(), Some(3600));
        assert_eq!(ClearEvery::Day.secs(), Some(86_400));
        assert_eq!(ClearEvery::Week.secs(), Some(604_800));
    }
}
