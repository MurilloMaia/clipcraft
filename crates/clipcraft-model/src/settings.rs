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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrayIconStyle {
    Clipboard,
    Stack,
    Bookmark,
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

#[cfg(test)]
mod tests {
    use super::*;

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
    }

    #[test]
    fn clear_every_in_seconds() {
        assert_eq!(ClearEvery::Never.secs(), None);
        assert_eq!(ClearEvery::Hour.secs(), Some(3600));
        assert_eq!(ClearEvery::Day.secs(), Some(86_400));
        assert_eq!(ClearEvery::Week.secs(), Some(604_800));
    }
}
