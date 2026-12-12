use super::super::*;
use clipcraft_model::Rich;

fn rich() -> Option<Rich> {
    Rich::new(Some("<b>styled</b> words".into()), None)
}

/// #374: a snippet the window pastes while a watcher pass is under way is marked as seen
/// before it lands; the pass, which took `last_seen` before that, must not save it as a new
/// copy. A copy from another app in the same moment is still saved.
#[test]
fn our_own_paste_during_a_pass_is_not_saved() {
    let mut s = Store::empty(None);
    let none = crate::platform::Marks::default();
    // The pass starts: it takes `last_seen` (nothing yet) and lets the store go.
    let seen_at_start = s.last_seen;
    // The window pastes a filled-in snippet in the meantime (`set_clipboard_text_rich`).
    s.last_seen = hash_text("Hi Zoë");
    // The pass reads the clipboard: new to it, so it goes on with the store locked.
    assert_ne!(hash_text("Hi Zoë"), seen_at_start);
    assert!(!record_text(
        &mut s,
        "Hi Zoë".into(),
        None,
        &none,
        None,
        None,
        false,
        false
    ));
    assert!(s.clips.is_empty(), "ClipCraft's own paste is not a copy");
    // A real copy from another app is saved as before.
    assert!(record_text(
        &mut s,
        "copied elsewhere".into(),
        None,
        &none,
        None,
        None,
        false,
        false
    ));
    assert_eq!(s.clips[0].text(), Some("copied elsewhere"));
}

/// The watcher's path (#220): a copy with formatting is kept beside its text; one its app
/// marked confidential or short-lived keeps none (and a short-lived one is not saved).
#[test]
fn a_copy_keeps_its_formatting_unless_it_is_marked() {
    let mut s = Store::empty(None);
    let none = crate::platform::Marks::default();
    assert!(note_text_copy_rich(
        &mut s,
        "styled words".into(),
        rich(),
        &none,
        None,
        None,
        false,
        false
    ));
    assert!(s.clips[0].is_formatted());
    assert_eq!(s.clips[0].text(), Some("styled words"));

    let confidential = crate::platform::Marks {
        confidential: true,
        ..Default::default()
    };
    note_text_copy_rich(
        &mut s,
        "from a manager".into(),
        rich(),
        &confidential,
        None,
        None,
        false,
        false,
    );
    let c = s.clips.iter().find(|c| c.text() == Some("from a manager"));
    assert!(
        c.is_some_and(|c| c.rich.is_none()),
        "confidential: no formatting"
    );

    let transient = crate::platform::Marks {
        transient: true,
        ..Default::default()
    };
    assert!(!note_text_copy_rich(
        &mut s,
        "one time code".into(),
        rich(),
        &transient,
        None,
        None,
        false,
        false
    ));
    assert!(s.clips.iter().all(|c| c.text() != Some("one time code")));
}

/// Paused, or the first thing seen at start-up: nothing is kept, formatting included.
#[test]
fn a_paused_copy_keeps_nothing() {
    let mut s = Store::empty(None);
    let none = crate::platform::Marks::default();
    assert!(!note_text_copy_rich(
        &mut s,
        "paused".into(),
        rich(),
        &none,
        None,
        None,
        true,
        false
    ));
    assert!(s.clips.is_empty());
}
