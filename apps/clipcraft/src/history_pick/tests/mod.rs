/// Headless checks of picking several items on the History screen: the real `ShelfApp` driven
/// with pointer and key events, as the Snippets screen's are (#248).
pub(crate) mod screen;

use super::*;
use crate::store::Sensitive;

fn store() -> Store {
    let mut s = Store::empty(None);
    s.add_text("one".into());
    s.add_text("two".into());
    s.add_text("three".into());
    s
}

fn id_of(s: &Store, text: &str) -> u64 {
    s.clips.iter().find(|c| c.text() == Some(text)).unwrap().id
}

#[test]
fn texts_are_joined_in_pick_order_with_each_separator() {
    let s = store();
    let ids = [id_of(&s, "three"), id_of(&s, "one"), id_of(&s, "two")];
    let plan = join_plan(&s.clips, &ids);
    assert_eq!(plan.left_out(), None);
    for (sep, want) in [
        (JoinSeparator::NewLine, "three\none\ntwo"),
        (JoinSeparator::BlankLine, "three\n\none\n\ntwo"),
        (JoinSeparator::Space, "three one two"),
        (JoinSeparator::Nothing, "threeonetwo"),
    ] {
        assert_eq!(plan.joined(sep), want, "{sep:?}");
    }
    // Unknown ids are skipped, and one item is just itself.
    let one = join_plan(&s.clips, &[999, ids[1]]);
    assert_eq!(one.joined(JoinSeparator::BlankLine), "one");
}

#[test]
fn secrets_and_pictures_are_never_joined_and_are_counted() {
    let mut s = store();
    s.add_image(2, 2, vec![0; 16], 77);
    s.add_secret_ref(5);
    s.add_secret_ref(6);
    let pic = s.clips.iter().find(|c| c.is_image()).unwrap().id;
    let secrets: Vec<u64> = s
        .clips
        .iter()
        .filter(|c| c.secret_id().is_some())
        .map(|c| c.id)
        .collect();
    let mut ids = vec![id_of(&s, "one"), pic];
    ids.extend(&secrets);
    ids.push(id_of(&s, "two"));
    let plan = join_plan(&s.clips, &ids);
    assert_eq!(plan.joined(JoinSeparator::NewLine), "one\ntwo");
    assert_eq!((plan.pictures, plan.secrets), (1, 2));
    crate::i18n::set_language(crate::i18n::Language::English);
    assert_eq!(plan.left_out().as_deref(), Some("1 picture, 2 secrets"));
    assert!(plan.left_out_message().unwrap().contains("Left out"));
    // Only secrets and pictures: nothing to join.
    let none = join_plan(&s.clips, &secrets);
    assert!(none.texts.is_empty());
    assert_eq!(none.left_out().as_deref(), Some("2 secrets"));
}

#[test]
fn a_temporary_item_makes_the_joined_text_private() {
    let mut s = store();
    let two = id_of(&s, "two");
    s.set_clip_temporary(two, true);
    let plan = join_plan(&s.clips, &[id_of(&s, "one"), two]);
    assert!(plan.concealed);
    assert_eq!(plan.texts.len(), 2);
    let plain = join_plan(&s.clips, &[id_of(&s, "one"), id_of(&s, "three")]);
    assert!(!plain.concealed);
}

#[test]
fn pinning_many_pins_or_unpins_all_and_keeps_temporary_ones() {
    let mut s = store();
    let ids: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
    s.clips[1].sensitive = Some(Sensitive::Manual);
    s.clips[1].expires_at = Some(123);
    s.dirty = false;
    assert_eq!(s.set_pinned_many(&ids, true).len(), 3);
    assert!(s.dirty);
    assert!(s.clips.iter().all(|c| c.pinned));
    assert_eq!(s.clips[1].expires_at, None, "pinned: it stays");
    // Again: nothing changes.
    s.dirty = false;
    assert!(s.set_pinned_many(&ids, true).is_empty());
    assert!(!s.dirty);
    assert_eq!(s.set_pinned_many(&ids[..2], false).len(), 2);
    assert!(!s.clips[0].pinned && s.clips[2].pinned);
}

#[test]
fn making_temporary_skips_pictures_and_secrets() {
    let mut s = store();
    s.add_image(2, 2, vec![0; 16], 77);
    s.add_secret_ref(5);
    let pic = s.clips.iter().find(|c| c.is_image()).unwrap().id;
    let secret = s.clips.iter().find(|c| c.secret_id().is_some()).unwrap().id;
    let one = id_of(&s, "one");
    s.clips.iter_mut().find(|c| c.id == one).unwrap().pinned = true;
    assert!(!s.set_clip_temporary(pic, true));
    assert!(!s.set_clip_temporary(secret, true));
    assert!(s.set_clip_temporary(one, true));
    let c = s.clips.iter().find(|c| c.id == one).unwrap();
    assert!(c.sensitive.is_some() && c.expires_at.is_some() && !c.pinned);
    assert!(!s.set_clip_temporary(one, true), "already temporary");
    assert!(s.set_clip_temporary(one, false));
    let c = s.clips.iter().find(|c| c.id == one).unwrap();
    assert!(c.sensitive.is_none() && c.expires_at.is_none());
    assert!(!s.set_clip_temporary(999, true));
}

#[test]
fn several_deleted_items_come_back_with_one_undo() {
    let mut s = store();
    s.add_text("four".into());
    s.add_text("five".into());
    // Newest first: five, four, three, two, one.
    let order: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
    s.clips[1].pinned = true; // four
    let picks = [order[3], order[1], order[4]]; // two, four, one: not in list order
    let taken = s.take_clips(&picks);
    assert_eq!(taken.len(), 3);
    assert_eq!(s.clips.len(), 2);
    assert_eq!(s.restore_clips(taken), 3);
    let back: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
    assert_eq!(back, order, "every item is back in its place");
    assert!(s.clips[1].pinned, "with its pin");
    // Unknown ids are skipped.
    assert!(s.take_clips(&[999]).is_empty());
}

#[test]
fn after_a_delete_the_next_row_is_selected_else_the_one_before() {
    let v = [1, 2, 3, 4, 5];
    assert_eq!(
        next_after_delete(&v, &[2, 4]),
        Some(5),
        "after the last deleted"
    );
    assert_eq!(
        next_after_delete(&v, &[4, 5]),
        Some(3),
        "none after: the one before"
    );
    assert_eq!(next_after_delete(&v, &[1, 2]), Some(3));
    assert_eq!(next_after_delete(&v, &[1, 2, 3, 4, 5]), None);
    assert_eq!(next_after_delete(&v, &[9]), None, "nothing deleted here");
}

#[test]
fn acting_ids_are_the_picks_in_list_order_or_the_focus_row() {
    let mut p = clipcraft_selection::Selection::default();
    let visible = [1, 2, 3, 4];
    assert_eq!(acting_ids(&p, &visible, Some(2)), [2]);
    assert!(acting_ids(&p, &visible, None).is_empty());
    p.toggle(3, Some(1));
    p.toggle(4, None);
    assert_eq!(p.ids(), [1, 3, 4]);
    assert_eq!(acting_ids(&p, &visible, Some(2)), [1, 3, 4]);
}
