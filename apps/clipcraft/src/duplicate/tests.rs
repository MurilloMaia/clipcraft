use super::*;
use crate::store::Folder;

fn store_with(titles: &[&str]) -> (Store, u64) {
    let mut s = Store::empty(None);
    let folder = s.new_id();
    s.folders.push(Folder {
        id: folder,
        name: "Replies".into(),
        enabled: true,
        ..Default::default()
    });
    for t in titles {
        s.add_text_snippet(Some(folder), t, &format!("text of {t}"));
    }
    (s, folder)
}

fn titles(s: &Store, folder: u64) -> Vec<String> {
    let f = s.folders.iter().find(|f| f.id == folder);
    f.map(|f| f.snippets.iter().map(|x| x.title.clone()).collect())
        .unwrap_or_default()
}

#[test]
fn the_title_counts_up_until_it_is_free() {
    let none = |_: &str| false;
    assert_eq!(copy_title("Greeting", none), "Greeting (copy)");
    let taken = |t: &str| t == "Greeting (copy)";
    assert_eq!(copy_title("Greeting", taken), "Greeting (copy 2)");
    let taken = |t: &str| ["Greeting (copy)", "Greeting (copy 2)"].contains(&t);
    assert_eq!(copy_title("Greeting", taken), "Greeting (copy 3)");
    // A copy of a copy is a copy of that title, and the spaces around the title go.
    assert_eq!(copy_title("  A (copy) ", none), "A (copy) (copy)");
    assert_eq!(copy_title("   ", none), "");
}

#[test]
fn the_copy_follows_the_original_and_is_taken_by_its_title() {
    let (mut s, folder) = store_with(&["a", "b", "c"]);
    let b = s.folders[0].snippets[1].id;
    let first = s.duplicate_snippet(b).unwrap();
    assert_eq!(titles(&s, folder), ["a", "b", "b (copy)", "c"]);
    assert_eq!(first.title, "b (copy)");
    // Again: the name is taken, so the next number.
    let second = s.duplicate_snippet(b).unwrap();
    assert_eq!(
        titles(&s, folder),
        ["a", "b", "b (copy 2)", "b (copy)", "c"]
    );
    assert_ne!(first.id(), second.id());
    let (f, copy) = s.snippet(first.id()).unwrap();
    assert_eq!(f.id, folder);
    assert_eq!(copy.content, "text of b");
}

#[test]
fn what_belongs_to_one_snippet_is_not_copied() {
    let (mut s, _) = store_with(&["a"]);
    let id = s.folders[0].snippets[0].id;
    let sn = s.snippet_mut(id).unwrap();
    sn.hotkey = "CmdOrCtrl+Alt+A".into();
    sn.uses = 7;
    sn.created = 1;
    sn.description = "what it is for".into();
    sn.lang = Some(crate::code::Lang::Rust);
    sn.origin = Some(clipcraft_model::Origin::ai("Tool", "c1", 5));
    let d = s.duplicate_snippet(id).unwrap();
    let (_, copy) = s.snippet(d.id()).unwrap();
    assert!(
        copy.hotkey.is_empty(),
        "two snippets cannot share a shortcut"
    );
    assert_eq!(copy.uses, 0);
    assert!(copy.created > 1);
    assert!(!copy.made_by_ai() && copy.origin.is_none());
    assert_eq!(copy.description, "what it is for");
    assert_eq!(copy.lang, Some(crate::code::Lang::Rust));
    // The original keeps its own.
    let (_, original) = s.snippet(id).unwrap();
    assert_eq!(original.hotkey, "CmdOrCtrl+Alt+A");
    assert_eq!(original.uses, 7);
}

#[test]
fn a_picture_snippet_gets_its_own_picture() {
    let mut s = Store::empty(None);
    s.add_image(2, 1, vec![9; 8], 77);
    let clip = s.clips[0].id;
    let id = s.add_snippet_from_clip(clip, None).unwrap();
    let d = s.duplicate_snippet(id).unwrap();
    assert_eq!(s.snippet(d.id()).unwrap().1.image, Some((2, 1)));
    assert_eq!(s.image(d.id()).unwrap().2, s.image(id).unwrap().2);
    // Undo takes the copy and its picture away, and leaves the original's.
    assert!(s.undo_duplicate(&d));
    assert!(s.image(d.id()).is_none());
    assert!(s.image(id).is_some());
}

#[test]
fn undo_removes_only_the_copy_and_only_once() {
    let (mut s, folder) = store_with(&["a", "b"]);
    let a = s.folders[0].snippets[0].id;
    let d = s.duplicate_snippet(a).unwrap();
    assert!(s.undo_duplicate(&d));
    assert_eq!(titles(&s, folder), ["a", "b"]);
    assert!(!s.undo_duplicate(&d));
    assert!(s.duplicate_snippet(99_999).is_none());
}

#[test]
fn the_copy_is_saved_as_its_own_snippet_and_survives_a_restart() {
    let dir = crate::store::tests::test_dir("duplicate");
    let mut s = Store::load_from(Some(dir.clone()));
    let folder = s.new_id();
    s.folders.push(Folder {
        id: folder,
        name: "Replies".into(),
        enabled: true,
        ..Default::default()
    });
    let a = s.add_text_snippet(Some(folder), "Thanks", "Thank you");
    let d = s.duplicate_snippet(a).unwrap();
    s.save().unwrap();
    let back = Store::load_from(Some(dir.clone()));
    let (f, copy) = back.snippet(d.id()).unwrap();
    assert_eq!((f.id, copy.title.as_str()), (folder, "Thanks (copy)"));
    assert_eq!(copy.content, "Thank you");
    let order: Vec<u64> = f.snippets.iter().map(|x| x.id).collect();
    assert_eq!(order, [a, d.id()]);
    let _ = std::fs::remove_dir_all(&dir);
}
