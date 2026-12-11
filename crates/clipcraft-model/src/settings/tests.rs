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
