use super::*;
use crate::store::{ClipData, Sensitive};

fn three() -> Store {
    let mut s = Store::empty(None);
    s.add_text("one".into());
    s.add_text("two".into());
    s.add_text("three".into());
    s
}

fn texts(s: &Store) -> Vec<&str> {
    s.clips.iter().filter_map(|c| c.text()).collect()
}

#[test]
fn a_deleted_item_comes_back_in_its_place_with_its_pin() {
    let mut s = three();
    assert_eq!(texts(&s), ["three", "two", "one"]);
    let id = s.clips[1].id;
    s.clips[1].pinned = true;
    s.clips[1].uses = 4;
    let d = s.take_clip(id).unwrap();
    assert_eq!(texts(&s), ["three", "one"]);
    assert!(s.restore_clip(d));
    assert_eq!(texts(&s), ["three", "two", "one"]);
    let c = &s.clips[1];
    assert_eq!(c.id, id);
    assert!(c.pinned);
    assert_eq!(c.uses, 4);
    assert!(s.dirty);
}

#[test]
fn the_last_item_comes_back_at_the_end_even_if_the_list_shrank() {
    let mut s = three();
    let last = s.clips[2].id;
    let d = s.take_clip(last).unwrap();
    let first = s.clips[0].id;
    s.remove(first);
    assert!(s.restore_clip(d));
    assert_eq!(texts(&s), ["two", "one"]);
}

#[test]
fn a_temporary_item_keeps_its_timer() {
    let mut s = three();
    s.clips[0].sensitive = Some(Sensitive::Manual);
    s.clips[0].expires_at = Some(12345);
    let id = s.clips[0].id;
    let d = s.take_clip(id).unwrap();
    assert!(s.restore_clip(d));
    assert_eq!(s.clips[0].sensitive, Some(Sensitive::Manual));
    assert_eq!(s.clips[0].expires_at, Some(12345));
}

#[test]
fn copied_again_meanwhile_does_not_leave_two() {
    let mut s = three();
    let id = s.clips[2].id; // "one"
    s.clips[2].pinned = true;
    let d = s.take_clip(id).unwrap();
    s.add_text("one".into()); // copied again: a new item at the top
    assert_eq!(texts(&s), ["one", "three", "two"]);
    assert!(s.restore_clip(d));
    assert_eq!(texts(&s), ["three", "two", "one"]);
    assert_eq!(s.clips[2].id, id);
    assert!(s.clips[2].pinned);
}

#[test]
fn duplicates_the_person_keeps_stay_when_one_copy_comes_back() {
    let mut s = Store::empty(None);
    s.settings.save_duplicates = true;
    s.settings.replace_duplicate = false;
    s.add_text("same".into());
    s.add_text("same".into());
    s.add_text("same".into());
    assert_eq!(s.clips.len(), 3);
    s.clips[2].pinned = true;
    let pinned = s.clips[2].id;
    let id = s.clips[0].id;
    let d = s.take_clip(id).unwrap();
    assert!(s.restore_clip(d));
    assert_eq!(s.clips.len(), 3);
    assert_eq!(s.clips[0].id, id);
    assert!(s.clips.iter().any(|c| c.id == pinned && c.pinned));
}

#[test]
fn a_picture_copied_again_meanwhile_leaves_no_file_behind() {
    let dir = std::env::temp_dir().join(format!("clipcraft-undo-dup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("images")).unwrap(); // as Store::load does
    let mut s = Store::empty(Some(dir.clone()));
    let rgba = vec![9u8; 2 * 2 * 4];
    assert!(s.add_image(2, 2, rgba.clone(), 42));
    let id = s.clips[0].id;
    let d = s.take_clip(id).unwrap();
    assert!(s.add_image(2, 2, rgba.clone(), 42)); // the same picture, copied again
    let again = s.clips[0].id;
    let again_file = s.image_path(again).unwrap();
    s.save().unwrap(); // pictures are written (and deleted) by a save
    assert!(again_file.exists());
    assert!(s.restore_clip(d));
    s.save().unwrap();
    assert_eq!(s.clips.len(), 1);
    assert_eq!(s.clips[0].id, id);
    assert!(
        !again_file.exists(),
        "the re-copy's picture file was left on disk"
    );
    assert!(s.image_path(id).unwrap().exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn restoring_keeps_the_history_within_its_limit() {
    let mut s = three();
    s.settings.max_history = 3;
    let last = s.clips[2].id;
    let d = s.take_clip(last).unwrap();
    s.add_text("four".into());
    s.restore_clip(d);
    assert_eq!(s.clips.len(), 3);
}

/// Re-check of the 0.14.0 fixes: Undo of a deleted item never removes another item with the
/// same text that was there before the deletion (the person's pinned and named twin of an AI
/// tool's copy), with the default settings.
#[test]
fn undo_never_removes_an_older_twin() {
    let mut s = Store::empty(None);
    assert!(s.add_text("gate code 4521".into()));
    let mine = s.clips[0].id;
    s.clips[0].pinned = true;
    s.clips[0].name = Some("Gate".into());
    // A twin (as an AI tool's copy makes one), then the person deletes the twin.
    let twin = s.add_text_among("gate code 4521".into(), false, None, &|_| false);
    assert!(twin);
    let twin = s.clips[0].id;
    assert_ne!(twin, mine);
    let d = s.take_clip(twin).unwrap();
    assert!(s.restore_clip(d));
    assert!(
        s.clips.iter().any(|c| c.id == mine),
        "the person's item was removed"
    );
    assert!(s.clips.iter().any(|c| c.id == twin));
    // A copy made after the deletion is still replaced, as before.
    let d = s.take_clip(twin).unwrap();
    s.add_text_among("gate code 4521".into(), false, None, &|_| false);
    let since = s.clips[0].id;
    assert!(s.restore_clip(d));
    assert!(!s.clips.iter().any(|c| c.id == since));
    assert!(s.clips.iter().any(|c| c.id == mine));
}

#[test]
fn restoring_twice_does_nothing() {
    let mut s = three();
    let id = s.clips[0].id;
    let d = s.take_clip(id).unwrap();
    let again = DeletedClip {
        clip: d.clip.clone(),
        index: d.index,
        picture: None,
        after: d.after,
    };
    assert!(s.restore_clip(d));
    assert!(!s.restore_clip(again));
    assert_eq!(s.clips.len(), 3);
    assert!(s.take_clip(999).is_none());
}

#[test]
fn a_secret_entry_does_not_come_back_once_the_secret_is_gone() {
    let mut s = Store::empty(None);
    let sid = s.add_secret("Wi-Fi", "hunter2").unwrap();
    s.add_secret_ref(sid);
    let id = s
        .clips
        .iter()
        .find(|c| c.secret_id() == Some(sid))
        .unwrap()
        .id;
    let d = s.take_clip(id).unwrap();
    s.delete_secret(sid).unwrap();
    assert!(!s.restore_clip(d));
    assert!(s.clips.iter().all(|c| c.secret_id().is_none()));
}

#[test]
fn a_picture_comes_back_with_its_pixels() {
    let dir = std::env::temp_dir().join(format!("clipcraft-undo-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Store::empty(Some(dir.clone()));
    let rgba = vec![255u8; 2 * 2 * 4];
    assert!(s.add_image(2, 2, rgba.clone(), 77));
    let id = s.clips[0].id;
    assert!(matches!(s.clips[0].data, ClipData::Image { .. }));
    let d = s.take_clip(id).unwrap();
    assert!(!s.images.contains_key(&id));
    assert!(s.restore_clip(d));
    assert_eq!(s.image(id).unwrap().2, rgba);
    // It is on disk again too, so it survives a restart.
    s.images.clear();
    assert_eq!(s.image(id).unwrap().2, rgba);
    let _ = std::fs::remove_dir_all(&dir);
}

fn with_snippets() -> (Store, u64, u64) {
    let mut s = Store::empty(None);
    let a = s.new_id();
    let b = s.new_id();
    s.folders.push(Folder {
        id: a,
        name: "A".into(),
        enabled: true,
        ..Default::default()
    });
    s.folders.push(Folder {
        id: b,
        name: "B".into(),
        enabled: false,
        hotkey: "CmdOrCtrl+Alt+B".into(),
        ..Default::default()
    });
    for title in ["x", "y", "z"] {
        s.add_text_snippet(Some(b), title, title);
    }
    (s, a, b)
}

fn titles(s: &Store, folder: u64) -> Vec<String> {
    s.folders
        .iter()
        .find(|f| f.id == folder)
        .unwrap()
        .snippets
        .iter()
        .map(|x| x.title.clone())
        .collect()
}

#[test]
fn a_deleted_snippet_comes_back_in_its_folder_with_its_shortcut() {
    let (mut s, _, b) = with_snippets();
    let id = s.folders[1].snippets[1].id;
    s.snippet_mut(id).unwrap().hotkey = "CmdOrCtrl+Alt+Y".into();
    let d = s.take_snippet(id).unwrap();
    assert_eq!(titles(&s, b), ["x", "z"]);
    assert!(s.restore_snippet(d));
    assert_eq!(titles(&s, b), ["x", "y", "z"]);
    let (f, sn) = s.snippet(id).unwrap();
    assert_eq!(f.id, b);
    assert_eq!(sn.hotkey, "CmdOrCtrl+Alt+Y");
    assert!(!s.restore_snippet(DeletedSnippet {
        snippet: sn.clone(),
        folder: Folder::default(),
        folder_index: 0,
        index: 0,
        picture: None
    }));
}

/// #248: several snippets deleted together come back with one Undo, each in its folder at
/// the place it had, whatever order they were picked in.
#[test]
fn snippets_deleted_together_come_back_in_their_places() {
    let (mut s, _, b) = with_snippets();
    let (x, y, z) = (
        s.folders[1].snippets[0].id,
        s.folders[1].snippets[1].id,
        s.folders[1].snippets[2].id,
    );
    s.snippet_mut(z).unwrap().hotkey = "CmdOrCtrl+Alt+Z".into();
    let all = s.take_snippets(&[z, x, 12345]);
    assert_eq!(all.len(), 2, "an id that is no snippet is skipped");
    assert_eq!(titles(&s, b), ["y"]);
    assert_eq!(s.restore_snippets(all), 2);
    assert_eq!(titles(&s, b), ["x", "y", "z"]);
    assert_eq!(s.snippet(z).unwrap().1.hotkey, "CmdOrCtrl+Alt+Z");
    let _ = y;
    // All of them, across folders.
    let a = s.folders[0].id;
    s.add_text_snippet(Some(a), "p", "p");
    let ids: Vec<u64> = s
        .folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(|x| x.id))
        .collect();
    let all = s.take_snippets(&ids);
    assert!(s.folders.iter().all(|f| f.snippets.is_empty()));
    assert_eq!(s.restore_snippets(all), 4);
    assert_eq!(titles(&s, a), ["p"]);
    assert_eq!(titles(&s, b), ["x", "y", "z"]);
}

#[test]
fn a_snippet_whose_folder_went_away_brings_the_folder_back() {
    let (mut s, a, b) = with_snippets();
    let id = s.folders[1].snippets[0].id;
    let d = s.take_snippet(id).unwrap();
    s.folders.retain(|f| f.id != b);
    assert!(s.restore_snippet(d));
    let ids: Vec<u64> = s.folders.iter().map(|f| f.id).collect();
    assert_eq!(ids, [a, b]);
    let f = &s.folders[1];
    assert_eq!(
        (f.name.as_str(), f.enabled, f.hotkey.as_str()),
        ("B", false, "CmdOrCtrl+Alt+B")
    );
    assert_eq!(titles(&s, b), ["x"]);
}

#[test]
fn the_offer_ends_after_five_seconds() {
    let mut s = three();
    let id = s.clips[0].id;
    let d = Deleted::Clip(s.take_clip(id).unwrap());
    let u = Undo::new(d, 100.0, &s);
    assert!(u.open(100.0, &s));
    assert!(u.open(104.9, &s));
    assert!(!u.open(105.0, &s));
}

#[test]
fn nothing_comes_back_after_the_history_is_cleared() {
    // By hand ("Clear everything" / "Keep pinned"), on quit and in a factory reset.
    for keep_pinned in [false, true] {
        let mut s = three();
        let id = s.clips[0].id;
        let d = Deleted::Clip(s.take_clip(id).unwrap());
        let u = Undo::new(d, 0.0, &s);
        s.clear(keep_pinned);
        assert!(!u.open(1.0, &s));
    }
    // "Clear history periodically".
    let mut s = three();
    s.settings.clear_every = crate::store::ClearEvery::Hour;
    s.settings.last_auto_clear = 1_000;
    let id = s.clips[0].id;
    let d = Deleted::Clip(s.take_clip(id).unwrap());
    let u = Undo::new(d, 0.0, &s);
    assert!(u.open(1.0, &s));
    assert!(s.auto_clear_due(1_000 + 3_600));
    assert!(!u.open(1.0, &s));
}
