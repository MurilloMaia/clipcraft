use super::super::note_text_copy;
use crate::platform::marks_from_types;
use crate::store::Store;

fn copy(types: &[&str], data: &[(&str, &[u8])]) -> Store {
    let mut s = Store::empty(None);
    let marks = marks_from_types(types.iter().map(|t| (*t).to_string()).collect(), |t| {
        data.iter().find(|(n, _)| *n == t).map(|(_, d)| d.to_vec())
    });
    note_text_copy(
        &mut s,
        "an ordinary phrase".into(),
        &marks,
        None,
        None,
        false,
        false,
    );
    s
}

/// Password managers' marks on Windows and Linux go through the same steps as macOS's.
#[test]
fn windows_and_linux_marks_reach_the_history_rules() {
    let s = copy(&["CF_UNICODETEXT"], &[]);
    assert_eq!(s.clips.len(), 1);
    assert!(
        s.clips[0].sensitive.is_none(),
        "an unmarked copy is saved as is"
    );

    let s = copy(&["ExcludeClipboardContentFromMonitorProcessing"], &[]);
    assert!(s.clips.is_empty(), "excluded from monitoring: never saved");
    assert!(!s.last_copy.saved);

    let zero = 0u32.to_le_bytes();
    let s = copy(
        &["CanIncludeInClipboardHistory"],
        &[("CanIncludeInClipboardHistory", &zero)],
    );
    assert_eq!(s.clips.len(), 1);
    assert!(
        s.clips[0].sensitive.is_some(),
        "kept out of Win+V history: temporary here"
    );

    let s = copy(
        &["x-kde-passwordManagerHint"],
        &[("x-kde-passwordManagerHint", b"secret")],
    );
    assert_eq!(s.clips.len(), 1);
    assert!(
        s.clips[0].sensitive.is_some(),
        "KDE password hint: temporary"
    );
}
