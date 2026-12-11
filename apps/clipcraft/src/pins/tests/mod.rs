/// Headless checks of pinned items on the History screen: titles, order by keys, menu and drag,
/// "Edit text…", and the folded line (#228).
mod screen;

use super::*;

fn store(n: usize) -> Store {
    let mut s = Store::empty(None);
    s.settings.save_duplicates = false;
    for i in 0..n {
        s.add_text(format!("item {i}"));
    }
    s
}

fn pin(s: &mut Store, text: &str) -> u64 {
    let c = s
        .clips
        .iter_mut()
        .find(|c| c.text() == Some(text))
        .expect(text);
    c.set_pinned(true);
    c.id
}

fn texts(s: &Store) -> Vec<String> {
    s.ordered()
        .iter()
        .filter(|c| c.pinned)
        .map(|c| c.text().unwrap().to_string())
        .collect()
}

fn same(got: Vec<String>, want: &[&str]) {
    assert_eq!(
        got,
        want.iter().map(ToString::to_string).collect::<Vec<_>>()
    );
}

#[test]
fn a_title_belongs_to_a_pinned_text_and_stays_when_unpinned() {
    let mut s = store(2);
    let a = pin(&mut s, "item 0");
    s.rename_clip(a, "  Wi-Fi  ");
    let c = s.clips.iter().find(|c| c.id == a).unwrap();
    assert_eq!(c.pin_title(), Some("Wi-Fi"));
    assert_eq!(c.pin_label(), "Wi-Fi");
    let c = s.clips.iter_mut().find(|c| c.id == a).unwrap();
    c.set_pinned(false);
    assert_eq!(c.pin_title(), None, "not pinned: no title shown");
    c.set_pinned(true);
    assert_eq!(c.pin_title(), Some("Wi-Fi"), "pinned again: it is back");
    // A blank title is no title; the label falls back to the text.
    s.rename_clip(a, "   ");
    let c = s.clips.iter().find(|c| c.id == a).unwrap();
    assert_eq!((c.pin_title(), c.pin_label().as_str()), (None, "item 0"));
    // A picture's name is its own: no pin title.
    s.add_image(2, 2, vec![0; 16], 9);
    let pic = s.clips.iter_mut().find(|c| c.is_image()).unwrap();
    pic.pinned = true;
    pic.name = Some("Logo".into());
    assert_eq!(pic.pin_title(), None);
    assert_eq!(pic.pin_label(), "Logo");
}

#[test]
fn pins_keep_the_sort_order_until_put_in_order_by_hand() {
    let mut s = store(5);
    // Newest first: item 4, 3, 2, 1, 0.
    for t in ["item 1", "item 3", "item 0"] {
        pin(&mut s, t);
    }
    same(texts(&s), &["item 3", "item 1", "item 0"]);
    let ids = s.pin_ids();
    let m = s.move_pins(&[ids[2]], MoveTo::Top).unwrap();
    assert_eq!((m.title.as_str(), m.count), ("item 0", 1));
    same(texts(&s), &["item 0", "item 3", "item 1"]);
    // Every pin has its place now, so a new use of an item doesn't reorder them.
    s.mark_used(
        s.clips
            .iter()
            .find(|c| c.text() == Some("item 1"))
            .unwrap()
            .id,
    );
    same(texts(&s), &["item 0", "item 3", "item 1"]);
    // Another sort order doesn't either.
    s.settings.sort_by = crate::store::SortBy::MostUsed;
    same(texts(&s), &["item 0", "item 3", "item 1"]);
    // The unpinned items are not touched.
    assert_eq!(s.ordered().len(), 5);
}

#[test]
fn a_pin_made_later_goes_after_the_ordered_ones_and_unpinning_forgets_the_place() {
    let mut s = store(4);
    for t in ["item 0", "item 1"] {
        pin(&mut s, t);
    }
    let ids = s.pin_ids();
    s.move_pins(&[ids[0]], MoveTo::Down).unwrap();
    let order = texts(&s);
    pin(&mut s, "item 3");
    assert_eq!(texts(&s)[..2], order[..], "the new pin is after them");
    assert_eq!(texts(&s)[2], "item 3");
    let c = s
        .clips
        .iter_mut()
        .find(|c| c.text() == Some("item 3"))
        .unwrap();
    c.set_pinned(false);
    assert_eq!(c.pin_order, 0);
}

#[test]
fn moving_pins_one_place_a_block_and_past_the_ends() {
    let mut s = store(6);
    for t in ["item 0", "item 1", "item 2", "item 3"] {
        pin(&mut s, t);
    }
    // Sort order: item 3, 2, 1, 0.
    let ids = s.pin_ids();
    assert!(
        s.move_pins(&[ids[0]], MoveTo::Up).is_none(),
        "already first"
    );
    assert!(
        s.move_pins(&[ids[3]], MoveTo::Bottom).is_none(),
        "already last"
    );
    assert!(s.move_pins(&[999], MoveTo::Top).is_none(), "not a pin");
    assert!(s.move_pins(&[], MoveTo::Top).is_none());
    // An unpinned item is never moved in.
    let loose = s.clips.iter().find(|c| !c.pinned).unwrap().id;
    assert!(s.move_pins(&[loose], MoveTo::Top).is_none());
    s.move_pins(&[ids[1], ids[2]], MoveTo::Bottom).unwrap();
    same(texts(&s), &["item 3", "item 0", "item 2", "item 1"]);
}

#[test]
fn an_undo_puts_the_places_back_even_from_never_ordered() {
    let mut s = store(4);
    for t in ["item 0", "item 1", "item 2"] {
        pin(&mut s, t);
    }
    let before = texts(&s);
    let ids = s.pin_ids();
    let m = s.move_pins(&[ids[0]], MoveTo::Bottom).unwrap();
    assert_ne!(texts(&s), before);
    assert!(s.undo_move_pins(m));
    assert_eq!(texts(&s), before);
    assert!(
        s.clips.iter().all(|c| c.pin_order == 0),
        "never ordered: back to the sort order"
    );
    // A pin unpinned after the move is not given a place back.
    let ids = s.pin_ids();
    let m = s.move_pins(&[ids[2]], MoveTo::Top).unwrap();
    let gone = ids[1];
    s.clips
        .iter_mut()
        .find(|c| c.id == gone)
        .unwrap()
        .set_pinned(false);
    assert!(s.undo_move_pins(m));
    assert_eq!(s.clips.iter().find(|c| c.id == gone).unwrap().pin_order, 0);
}

#[test]
fn the_order_and_titles_survive_a_save_and_a_load() {
    let mut s = store(3);
    let a = pin(&mut s, "item 0");
    pin(&mut s, "item 1");
    s.rename_clip(a, "First");
    let ids = s.pin_ids();
    s.move_pins(&[ids[1]], MoveTo::Top).unwrap();
    let json = serde_json::to_string(&s.clips).unwrap();
    let back: Vec<Clip> = serde_json::from_str(&json).unwrap();
    let mut t = Store::empty(None);
    t.clips = back;
    assert_eq!(texts(&t), texts(&s));
    assert_eq!(
        t.clips.iter().find(|c| c.id == a).unwrap().pin_title(),
        Some("First")
    );
    // An item nobody ordered writes no new field: older readers and the saved bytes are as
    // they were.
    let plain = serde_json::to_string(&store(1).clips[0]).unwrap();
    assert!(!plain.contains("pin_order"), "{plain}");
}

/// Title, order and edits are in the export and the backup; an item without a title is
/// written as it always was.
#[test]
fn titles_and_order_are_in_the_export_and_the_backup() {
    let mut s = store(3);
    let a = pin(&mut s, "item 0");
    pin(&mut s, "item 1");
    s.rename_clip(a, "First");
    let one = s
        .clips
        .iter()
        .find(|c| c.text() == Some("item 1"))
        .unwrap()
        .id;
    s.move_pins(&[a], MoveTo::Top).unwrap();
    s.edit_clip_text(one, "item 1, edited").unwrap();
    let export: serde_json::Value = serde_json::from_slice(&s.history_export().unwrap()).unwrap();
    let rows = export.as_array().unwrap();
    let text = |r: &serde_json::Value| r[1].as_str().unwrap().to_string();
    let pins: Vec<&serde_json::Value> = rows.iter().filter(|r| r[2] == true).collect();
    assert_eq!(text(pins[0]), "item 0", "the order given");
    assert_eq!(pins[0][3], "First", "a title is a fourth element");
    assert_eq!(text(pins[1]), "item 1, edited");
    assert_eq!(
        pins[1].as_array().unwrap().len(),
        3,
        "no title: as it always was"
    );
    let backup: serde_json::Value =
        serde_json::from_str(&crate::importer::backup_json(&s)).unwrap();
    let h = backup["history"].as_array().unwrap();
    let first = h.iter().find(|x| x["text"] == "item 0").unwrap();
    assert_eq!(first["title"], "First");
    assert_eq!(first["pin_order"], 1);
    let other = h.iter().find(|x| x["text"] == "item 2").unwrap();
    assert!(other.get("title").is_none() && other.get("pin_order").is_none());
    let idx = |t: &str| h.iter().position(|x| x["text"] == t).unwrap();
    assert!(idx("item 0") < idx("item 1, edited"), "pins in their order");
}

#[test]
fn editing_a_text_changes_it_and_undo_brings_the_old_one_back() {
    let mut s = store(2);
    let id = pin(&mut s, "item 0");
    s.rename_clip(id, "Mine");
    s.clips.iter_mut().find(|c| c.id == id).unwrap().uses = 3;
    let old_hash = s.clips.iter().find(|c| c.id == id).unwrap().hash;
    let e = s.edit_clip_text(id, "a better text").unwrap().unwrap();
    assert!(!e.made_temporary);
    let c = s.clips.iter().find(|c| c.id == id).unwrap();
    assert_eq!(c.text(), Some("a better text"));
    assert_eq!(c.hash, hash_text("a better text"));
    assert_ne!(c.hash, old_hash);
    assert!(c.pinned && c.uses == 3 && c.pin_title() == Some("Mine"));
    assert!(s.undo_edit(e));
    let c = s.clips.iter().find(|c| c.id == id).unwrap();
    assert_eq!(c.text(), Some("item 0"));
    assert_eq!(c.hash, old_hash);
    assert_eq!(s.pending_scrub(), crate::db::Scrub::Checkpoint);
    // The same text: nothing to do.
    assert!(matches!(s.edit_clip_text(id, "item 0"), Ok(None)));
}

#[test]
fn an_edit_that_is_blank_or_not_text_is_refused() {
    let mut s = store(1);
    let id = s.clips[0].id;
    assert_eq!(s.edit_clip_text(id, "  \n ").err(), Some(EditError::Empty));
    assert_eq!(s.edit_clip_text(999, "x").err(), Some(EditError::NotText));
    s.add_image(2, 2, vec![0; 16], 5);
    let pic = s.clips.iter().find(|c| c.is_image()).unwrap().id;
    assert_eq!(s.edit_clip_text(pic, "x").err(), Some(EditError::NotText));
    s.add_secret_ref(7);
    let sec = s.clips.iter().find(|c| c.secret_id().is_some()).unwrap().id;
    assert_eq!(s.edit_clip_text(sec, "x").err(), Some(EditError::NotText));
    assert_eq!(
        s.clips.iter().find(|c| c.id == id).unwrap().text(),
        Some("item 0")
    );
}

#[test]
fn an_edit_passes_the_sensitive_text_rules_again() {
    let key = "AKIAIOSFODNN7EXAMPLE";
    assert!(
        crate::store::detect_sensitive(key).is_some(),
        "the test text must look private"
    );
    // Expire (the default): the item is temporary, unpinned items get their timer.
    let mut s = store(1);
    s.settings.detect_sensitive = true;
    s.settings.sensitive_action = SensitiveAction::Expire;
    let id = s.clips[0].id;
    let e = s.edit_clip_text(id, key).unwrap().unwrap();
    assert!(e.made_temporary);
    let c = s.clips.iter().find(|c| c.id == id).unwrap();
    assert!(c.sensitive.is_some() && c.expires_at.is_some());
    assert_eq!(s.pending_scrub(), crate::db::Scrub::Checkpoint);
    // It does not go to disk: the row is dropped by the next save.
    assert!(s.clips.iter().filter(|c| c.sensitive.is_none()).count() == 0);
    assert!(s.undo_edit(e));
    let c = s.clips.iter().find(|c| c.id == id).unwrap();
    assert!(c.sensitive.is_none() && c.expires_at.is_none());
    // A pinned item stays pinned and never expires.
    let mut s = store(1);
    let id = pin(&mut s, "item 0");
    s.edit_clip_text(id, key).unwrap();
    let c = s.clips.iter().find(|c| c.id == id).unwrap();
    assert!(c.pinned && c.sensitive.is_some() && c.expires_at.is_none());
    // Never keep such text: the edit is refused and nothing changes.
    let mut s = store(1);
    s.settings.sensitive_action = SensitiveAction::Ignore;
    let id = s.clips[0].id;
    assert_eq!(s.edit_clip_text(id, key).err(), Some(EditError::NotKept));
    assert_eq!(s.clips[0].text(), Some("item 0"));
    // Detection off: ordinary text.
    let mut s = store(1);
    s.settings.detect_sensitive = false;
    let id = s.clips[0].id;
    assert!(!s.edit_clip_text(id, key).unwrap().unwrap().made_temporary);
}

#[test]
fn an_item_that_was_temporary_stays_so_and_a_secrets_value_is_refused() {
    let mut s = store(1);
    let id = s.clips[0].id;
    s.set_clip_temporary(id, true);
    let e = s.edit_clip_text(id, "plain words").unwrap().unwrap();
    assert!(!e.made_temporary);
    assert!(s.clips[0].sensitive.is_some(), "an edit never un-hides");
    // A saved secret's own value would be plain text in the history.
    let dir = crate::store::tests::test_dir("pins-secret");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(std::collections::HashMap::new());
    s.settings.detect_sensitive = false;
    s.add_text("item 0".into());
    s.add_secret("Bank", "correct horse battery 42").unwrap();
    let id = s.clips.iter().find(|c| c.text().is_some()).unwrap().id;
    assert_eq!(
        s.edit_clip_text(id, "correct horse battery 42").err(),
        Some(EditError::SavedSecret)
    );
    assert_eq!(
        s.clips.iter().find(|c| c.id == id).unwrap().text(),
        Some("item 0")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
