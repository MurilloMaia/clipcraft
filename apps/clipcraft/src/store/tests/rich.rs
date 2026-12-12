use super::super::*;

fn rich(html: &str) -> Option<Rich> {
    Rich::new(Some(html.into()), None)
}

fn html_of(c: &Clip) -> Option<&str> {
    c.rich.as_ref().and_then(|r| r.html.as_deref())
}

/// An ordinary copy keeps its formatting beside its text; the text decides the hash, so the
/// same words copied plain are the same item.
#[test]
fn an_ordinary_copy_keeps_its_formatting() {
    let mut s = Store::empty(None);
    assert!(s.add_text_rich("hello world".into(), false, rich("<b>hello</b> world")));
    let c = &s.clips[0];
    assert_eq!(c.text(), Some("hello world"));
    assert_eq!(c.hash, hash_text("hello world"));
    assert!(c.is_formatted());
    assert_eq!(html_of(c), Some("<b>hello</b> world"));
    // The same words copied plain are the same item, not a second one.
    s.add_text("hello world".into());
    assert_eq!(s.clips.len(), 1);
}

/// The switch and the size cap fall back to the plain item, saved without an error.
#[test]
fn it_falls_back_to_plain_text() {
    let mut s = Store::empty(None);
    s.settings.keep_formatting = false;
    assert!(s.add_text_rich("off".into(), false, rich("<i>off</i>")));
    assert!(s.clips[0].rich.is_none(), "Keep formatting is off");
    s.settings.keep_formatting = true;
    let big = "x".repeat(clipcraft_model::rich::MAX_FORM_BYTES + 1);
    let built = Rich {
        html: Some(big.into()),
        rtf: None,
    };
    assert!(s.add_text_rich("big".into(), false, Some(built)));
    let c = &s.clips[0];
    assert_eq!(c.text(), Some("big"));
    assert!(c.rich.is_none(), "over the size cap: the text alone");
}

/// Hidden and confidential items never keep formatting: a card number, a copy the source
/// marked confidential (kept as temporary or saved like any other), and an item made
/// temporary later.
#[test]
fn hidden_and_confidential_items_never_keep_it() {
    let mut s = Store::empty(None);
    s.settings.detect_sensitive = true;
    s.settings.sensitive_action = SensitiveAction::Expire;
    s.add_text_rich(
        "4111 1111 1111 1111".into(),
        false,
        rich("<b>4111 1111 1111 1111</b>"),
    );
    assert!(s.clips[0].sensitive.is_some(), "a card number is hidden");
    assert!(s.clips[0].rich.is_none());
    s.settings.confidential = ConfidentialAction::Temporary;
    s.add_text_rich("from a manager".into(), true, rich("<b>x</b>"));
    assert!(s.clips[0].sensitive.is_some() && s.clips[0].rich.is_none());
    s.settings.confidential = ConfidentialAction::Record;
    s.add_text_rich("saved anyway".into(), true, rich("<b>x</b>"));
    assert!(s.clips[0].sensitive.is_none());
    assert!(s.clips[0].rich.is_none(), "marked confidential");
    // Made temporary later: the formatting goes with the next save, and never reaches a row.
    s.add_text_rich("ordinary".into(), false, rich("<b>ordinary</b>"));
    let id = s.clips[0].id;
    assert!(s.clips[0].rich.is_some());
    assert!(s.set_clip_temporary(id, true));
    let _ = s.begin_save();
    assert!(
        s.clips
            .iter()
            .all(|c| c.sensitive.is_none() || c.rich.is_none())
    );
}

/// Copying an item again takes the latest copy's formatting (a plain copy clears it); where
/// duplicates are left alone, an item without any gains it.
#[test]
fn a_copy_again_follows_the_latest_copy() {
    let mut s = Store::empty(None);
    s.settings.save_duplicates = true;
    s.settings.replace_duplicate = true;
    s.add_text_rich("same".into(), false, rich("<b>same</b>"));
    s.add_text_rich("same".into(), false, rich("<i>same</i>"));
    assert_eq!(s.clips.len(), 1);
    assert_eq!(html_of(&s.clips[0]), Some("<i>same</i>"));
    s.add_text("same".into());
    assert!(s.clips[0].rich.is_none(), "the latest copy was plain");
    s.settings.save_duplicates = false;
    assert!(!s.add_text_rich("same".into(), false, rich("<u>same</u>")));
    assert_eq!(
        html_of(&s.clips[0]),
        Some("<u>same</u>"),
        "left in place, it gains the formatting"
    );
    assert!(!s.add_text_rich("same".into(), false, rich("<s>same</s>")));
    assert_eq!(
        html_of(&s.clips[0]),
        Some("<u>same</u>"),
        "one that has formatting keeps it"
    );
}

/// Over the budget, the oldest items lose their formatting first and keep their text; the
/// pinned ones last.
#[test]
fn the_total_is_kept_within_the_budget() {
    let mut s = Store::empty(None);
    s.settings.max_history = 100;
    for name in ["old", "mid", "new"] {
        s.add_text_rich(
            name.into(),
            false,
            rich(&format!("<p>{name}{}</p>", "x".repeat(100))),
        );
    }
    let old = s
        .clips
        .iter()
        .position(|c| c.text() == Some("old"))
        .unwrap();
    s.clips[old].pinned = true;
    let one = s.clips[0].rich.as_ref().unwrap().bytes();
    s.enforce_rich_limit(one * 2 + 10);
    let has = |s: &Store, t: &str| {
        s.clips
            .iter()
            .find(|c| c.text() == Some(t))
            .unwrap()
            .rich
            .is_some()
    };
    assert!(!has(&s, "mid"), "the oldest unpinned item loses it first");
    assert!(has(&s, "old") && has(&s, "new"));
    assert_eq!(s.clips.len(), 3, "no item is removed");
    s.enforce_rich_limit(0);
    assert!(
        s.clips
            .iter()
            .all(|c| c.rich.is_none() && c.text().is_some())
    );
}

#[test]
fn remove_formatting_keeps_the_text() {
    let mut s = Store::empty(None);
    s.add_text_rich("keep me".into(), false, rich("<b>keep me</b>"));
    let id = s.clips[0].id;
    assert!(s.strip_rich(id));
    assert_eq!(s.clips[0].text(), Some("keep me"));
    assert!(s.clips[0].rich.is_none());
    assert!(!s.strip_rich(id), "nothing left to remove");
    assert!(!s.strip_rich(9999));
    assert_eq!(s.pending_scrub(), crate::db::Scrub::Checkpoint);
}

/// Settings files without the new switches read as "on".
#[test]
fn the_switches_default_on_in_older_settings() {
    let st: Settings = serde_json::from_str("{}").unwrap();
    assert!(st.keep_formatting && st.paste_formatting);
    let st: Settings = serde_json::from_str(r#"{"keep_formatting": false}"#).unwrap();
    assert!(!st.keep_formatting && st.paste_formatting);
}
