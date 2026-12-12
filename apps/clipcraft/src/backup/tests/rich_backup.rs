use super::super::*;
use crate::store::Store;
use clipcraft_model::Rich;

/// A backup carries the formatting as `html` and `rtf`, reads it back, and an older backup
/// (and an older build reading a new one) is unaffected: the keys are optional.
#[test]
fn a_backup_keeps_and_restores_formatting() {
    let mut s = Store::empty(None);
    s.add_text_rich(
        "formatted words".into(),
        false,
        Rich::new(
            Some("<b>formatted</b> words".into()),
            Some("{\\rtf1 {\\b formatted} words}".into()),
        ),
    );
    s.add_text("plain words".into());
    let json = crate::importer::backup_json(&s);
    let b = parse_backup(&json).unwrap();
    let by_text = |t: &str| b.parsed.history.iter().find(|h| h.text == t).unwrap();
    let r = by_text("formatted words").rich.clone().unwrap();
    assert_eq!(r.html.as_deref(), Some("<b>formatted</b> words"));
    assert!(r.rtf.is_some());
    assert!(by_text("plain words").rich.is_none());
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let plain = v["history"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["text"] == "plain words")
        .unwrap();
    assert!(
        plain.get("html").is_none(),
        "a plain item writes nothing new"
    );

    // Restored into another history: the formatting is on the item.
    let mut t = Store::empty(None);
    let mut room = t.import_room();
    for item in &b.parsed.history {
        t.import_text(item, &mut room, true);
    }
    let got = t
        .clips
        .iter()
        .find(|c| c.text() == Some("formatted words"))
        .unwrap();
    assert!(got.is_formatted());
}

/// What a backup says is checked like a copy: a form over the size cap is dropped (the text
/// is still imported), a hidden item has no formatting however the file says, and a backup
/// from before has none.
#[test]
fn a_backup_is_checked_like_a_copy() {
    let big = "x".repeat(clipcraft_model::rich::MAX_FORM_BYTES + 1);
    let text = format!(
        r#"{{"app":"ClipCraft","history":[
                {{"text":"big one","copied":"","pinned":false,"html":"{big}"}},
                {{"text":"4111 1111 1111 1111","copied":"","pinned":false,"html":"<b>4111</b>"}},
                {{"text":"old one","copied":"","pinned":false}},
                {{"text":"typed","copied":"","pinned":false,"html":5,"rtf":"not rtf"}}]}}"#
    );
    let b = parse_backup(&text).unwrap();
    assert_eq!(b.parsed.history.len(), 4);
    assert!(
        b.parsed
            .history
            .iter()
            .all(|h| h.rich.as_ref().is_none_or(|r| {
                r.html
                    .as_deref()
                    .is_none_or(|h| h.len() <= clipcraft_model::rich::MAX_FORM_BYTES)
            }))
    );
    assert!(
        b.parsed.history[0].rich.is_none(),
        "over the cap: the text alone"
    );
    let mut s = Store::empty(None);
    let mut room = s.import_room();
    for item in &b.parsed.history {
        s.import_text(item, &mut room, true);
    }
    let card = s
        .clips
        .iter()
        .find(|c| c.text() == Some("4111 1111 1111 1111"));
    assert!(card.is_some_and(|c| c.sensitive.is_some() && c.rich.is_none()));
    assert!(s.clips.iter().any(|c| c.text() == Some("big one")));
    assert!(s.clips.iter().filter(|c| c.rich.is_some()).count() == 0);
}

/// #366: the keymap travels with a backup, per system: a backup made on another system
/// brings that system's map along without touching this system's keys, and a restore on the
/// same system brings the keys back.
#[test]
fn a_backup_carries_the_keymap_per_system() {
    let os = crate::keymap::os();
    let other = if os == clipcraft_keymap::Os::Mac {
        clipcraft_keymap::Os::Windows
    } else {
        clipcraft_keymap::Os::Mac
    };
    let mut s = Store::empty(None);
    let mut km = crate::keymap::build(&s.settings);
    let key = clipcraft_keymap::Chord::parse("Ctrl+Alt+J", os).unwrap();
    let change = km.set("window.pause", vec![key]);
    crate::settings_ui::keymap_page::write_back(&mut s.settings, &km, &change);
    let b = parse_backup(&crate::importer::backup_json(&s)).unwrap();
    let raw = b.settings.as_ref().unwrap();
    assert!(raw["keymap"][os.storage_name()]["window.pause"].is_array());
    // Restored on a fresh install of the same system: the key comes with it.
    let (new, _) = restored_settings(&Settings::default(), raw, 0, |_| 0).unwrap();
    assert_eq!(crate::keymap::build(&new).chords("window.pause"), [key]);
    // A backup from another system: this system's keys are what they were, the other
    // system's map is kept for the day it is restored there.
    let mut foreign = serde_json::to_value(&s.settings).unwrap();
    foreign["keymap"] = serde_json::json!({
        other.storage_name(): { "window.pause": ["Ctrl+Alt+K"] }
    });
    let (new, _) = restored_settings(&Settings::default(), &foreign, 0, |_| 0).unwrap();
    assert_eq!(
        crate::keymap::build(&new).chords("window.pause"),
        crate::keymap::build(&Settings::default()).chords("window.pause"),
        "the other system's keys do not apply here"
    );
    assert!(
        serde_json::to_string(&new.keymap)
            .unwrap()
            .contains(other.storage_name()),
        "and are kept"
    );
    // Restored over a computer whose own keys were changed: they stay, and the backup's map
    // for the other system is added beside them.
    let (new, _) = restored_settings(&s.settings, &foreign, 0, |_| 0).unwrap();
    assert_eq!(crate::keymap::build(&new).chords("window.pause"), [key]);
    assert!(
        serde_json::to_string(&new.keymap)
            .unwrap()
            .contains(other.storage_name())
    );
}

/// #367: a "Don't save" rule removed in Settings after the file was read is not written to a
/// backup's old `ignore_patterns` key (an older build restoring it would block it again, and
/// this build would bring the rule back), and a stale key in memory brings nothing back on a
/// restore either.
#[test]
fn a_backup_writes_the_old_key_from_the_dont_save_rules_as_they_are_now() {
    let mut s = Store::empty(None);
    s.settings =
        Settings::from_file(br#"{"ignore_patterns":["(?i)drop me","^keep$"]}"#).expect("reads");
    // Settings removes the first rule; the in-memory key is only synced on write.
    s.settings.sensitive_rules.0.remove(0);
    let added = s.settings.sensitive_rules.add_dont_save("^new$");
    assert!(added);
    let b = parse_backup(&crate::importer::backup_json(&s)).unwrap();
    let raw = b.settings.as_ref().unwrap();
    assert_eq!(
        raw["ignore_patterns"],
        serde_json::json!(["^keep$", "^new$"]),
        "what an older build restoring it would block"
    );
    let (new, _) = restored_settings(&s.settings, raw, 0, |_| 0).unwrap();
    assert_eq!(new.sensitive_rules, s.settings.sensitive_rules);
    // A backup with no settings key for the patterns: the stale copy in memory adds nothing.
    let (new, _) = restored_settings(
        &s.settings,
        &serde_json::json!({"max_history": 9}),
        0,
        |_| 0,
    )
    .unwrap();
    assert_eq!(new.sensitive_rules, s.settings.sensitive_rules);
    assert!(settings_changes(&s.settings, &new) == ["max history"]);
}
