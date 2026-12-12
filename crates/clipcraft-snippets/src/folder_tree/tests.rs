use super::*;
use clipcraft_model::Snippet;

fn sn(id: u64) -> Snippet {
    Snippet {
        id,
        title: format!("S{id}"),
        ..Default::default()
    }
}

fn folder(id: u64, name: &str, parent: Option<u64>, snippets: &[u64]) -> Folder {
    Folder {
        id,
        name: name.into(),
        enabled: true,
        snippets: snippets.iter().map(|i| sn(*i)).collect(),
        parent,
        ..Default::default()
    }
}

fn ids(folders: &[Folder]) -> Vec<u64> {
    folders.iter().map(|f| f.id).collect()
}

fn all_snippets(folders: &[Folder]) -> Vec<u64> {
    let mut v: Vec<u64> = folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(|s| s.id))
        .collect();
    v.sort_unstable();
    v
}

/// What 0.9.0 writes: a list of folders with no tree fields.
const OLD_FILE: &str = r#"[
  {"id": 1, "name": "Replies", "enabled": true, "snippets": [
    {"id": 2, "title": "Thanks", "content": "Thank you", "image": null, "hotkey": "", "created": 5, "uses": 3, "lang": null, "description": ""}
  ], "hotkey": "Ctrl+Alt+R"},
  {"id": 3, "name": "Code", "enabled": false, "snippets": []}
]"#;

#[test]
fn an_old_file_loads_unchanged_and_is_written_back_the_same_way() {
    let mut folders: Vec<Folder> = serde_json::from_str(OLD_FILE).unwrap();
    repair(&mut folders);
    assert_eq!(ids(&folders), [1, 3]);
    assert!(
        folders
            .iter()
            .all(|f| f.parent.is_none() && !f.loose && !f.collapsed)
    );
    assert_eq!(all_snippets(&folders), [2]);
    // Written back: the same keys as before, none of the new ones.
    let written = serde_json::to_value(for_disk(&folders)).unwrap();
    let text = written.to_string();
    for key in ["parent", "loose", "collapsed"] {
        assert!(!text.contains(key), "{key} must not appear in {text}");
    }
    let old: serde_json::Value = serde_json::from_str(OLD_FILE).unwrap();
    let strip = |mut v: serde_json::Value| {
        // Fields 0.9.0 always wrote and the old fixture omitted for brevity.
        for f in v.as_array_mut().unwrap() {
            f.as_object_mut().unwrap().remove("hotkey");
            for s in f["snippets"].as_array_mut().unwrap() {
                s.as_object_mut().unwrap().remove("image");
            }
        }
        v
    };
    let (a, b) = (strip(old), strip(written));
    assert_eq!(a, b);
}

#[test]
fn a_tree_round_trips_through_the_file() {
    let mut folders = vec![
        folder(1, "Work", None, &[10]),
        folder(2, "Replies", Some(1), &[11, 12]),
        folder(3, "Home", None, &[]),
    ];
    let root = ensure_loose(&mut folders, || 9);
    folders[0].snippets.push(sn(13));
    assert_eq!(root, 9);
    assert_eq!(ids(&folders), [9, 1, 2, 3]);
    let text = serde_json::to_string_pretty(&for_disk(&folders)).unwrap();
    let mut back: Vec<Folder> = serde_json::from_str(&text).unwrap();
    repair(&mut back);
    assert_eq!(ids(&back), ids(&folders));
    assert!(back[0].loose);
    assert_eq!(back[2].parent, Some(1));
    assert_eq!(all_snippets(&back), all_snippets(&folders));
}

#[test]
fn an_older_build_reads_the_new_file_as_a_flat_list_without_losing_anything() {
    // What 0.9.0's `Folder` knows: no parent, loose or collapsed.
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Old {
        id: u64,
        name: String,
        enabled: bool,
        snippets: Vec<Snippet>,
        #[serde(default)]
        hotkey: String,
    }
    let mut folders = vec![
        folder(1, "Work", None, &[10]),
        folder(2, "Replies", Some(1), &[11]),
    ];
    ensure_loose(&mut folders, || 9);
    folders[0].snippets.push(sn(13));
    let text = serde_json::to_string(&for_disk(&folders)).unwrap();
    let old: Vec<Old> = serde_json::from_str(&text).unwrap();
    assert_eq!(old.len(), 3, "every folder is still a folder");
    let mut count: Vec<u64> = old
        .iter()
        .flat_map(|f| f.snippets.iter().map(|s| s.id))
        .collect();
    count.sort_unstable();
    assert_eq!(count, [10, 11, 13], "every snippet is still there");
    // And what it would save back reads fine here: a flat list.
    let flat = serde_json::to_string(&old).unwrap();
    let mut again: Vec<Folder> = serde_json::from_str(&flat).unwrap();
    repair(&mut again);
    assert_eq!(all_snippets(&again), [10, 11, 13]);
    assert!(again.iter().all(|f| f.parent.is_none() && !f.loose));
}

#[test]
fn repair_puts_the_list_in_tree_order() {
    let mut v = vec![
        folder(2, "Sub of A", Some(1), &[]),
        folder(1, "A", None, &[]),
        folder(4, "Sub of B", Some(3), &[]),
        folder(3, "B", None, &[]),
        folder(5, "Another of A", Some(1), &[]),
    ];
    repair(&mut v);
    assert_eq!(ids(&v), [1, 2, 5, 3, 4]);
}

#[test]
fn repair_never_drops_a_folder_or_a_snippet() {
    // Missing parent, itself, a loop, three levels, and a parent that is "No folder".
    let mut v = vec![
        folder(1, "Orphan", Some(99), &[1]),
        folder(2, "Self", Some(2), &[2]),
        folder(3, "Loop a", Some(4), &[3]),
        folder(4, "Loop b", Some(3), &[4]),
        folder(5, "Top", None, &[5]),
        folder(6, "Mid", Some(5), &[6]),
        folder(7, "Deep", Some(6), &[7]),
        Folder {
            loose: true,
            ..folder(8, "No folder", Some(5), &[8])
        },
        folder(9, "Under loose", Some(8), &[9]),
    ];
    repair(&mut v);
    assert_eq!(all_snippets(&v), (1..=9).collect::<Vec<_>>());
    assert_eq!(v.len(), 9);
    assert_eq!(v[0].id, 8, "No folder first");
    assert_eq!(v[0].parent, None);
    // Orphans and loops are top-level; the deep one is a sibling of its old parent.
    let parent = |id| find(&v, id).unwrap().parent;
    assert_eq!(parent(1), None);
    assert_eq!(parent(2), None);
    assert_eq!(parent(3), None);
    assert_eq!(parent(4), None);
    assert_eq!(parent(6), Some(5));
    assert_eq!(parent(7), Some(5));
    assert_eq!(parent(9), None);
    // No folder is deeper than a sub-folder.
    assert!(v.iter().all(|f| depth(&v, f.id) < MAX_DEPTH));
    // Running it again changes nothing.
    let before = ids(&v);
    repair(&mut v);
    assert_eq!(ids(&v), before);
}

#[test]
fn a_second_holder_of_loose_snippets_is_an_ordinary_folder() {
    let mut v = vec![
        Folder {
            loose: true,
            ..folder(1, "No folder", None, &[1])
        },
        Folder {
            loose: true,
            ..folder(2, "No folder", None, &[2])
        },
    ];
    repair(&mut v);
    assert_eq!(v.iter().filter(|f| f.loose).count(), 1);
    assert_eq!(all_snippets(&v), [1, 2]);
}

#[test]
fn moving_folders_in_and_out_respects_the_depth_limit() {
    let mut v = vec![
        folder(1, "A", None, &[1]),
        folder(2, "B", None, &[2]),
        folder(3, "C", None, &[3]),
    ];
    assert_eq!(move_folder(&mut v, 2, Some(1)), Ok(true));
    assert_eq!(ids(&v), [1, 2, 3]);
    assert_eq!(find(&v, 2).unwrap().parent, Some(1));
    // C can't go under B (B is a sub-folder) nor A under B.
    assert_eq!(move_folder(&mut v, 3, Some(2)), Err(MoveError::TooDeep));
    assert_eq!(
        move_folder(&mut v, 1, Some(3)),
        Err(MoveError::HasSubFolders)
    );
    assert_eq!(move_folder(&mut v, 1, Some(1)), Err(MoveError::IntoSelf));
    assert_eq!(move_folder(&mut v, 9, None), Err(MoveError::Missing));
    // Moving it back to the top level puts it last.
    assert_eq!(move_folder(&mut v, 2, None), Ok(true));
    assert_eq!(ids(&v), [1, 3, 2]);
    assert_eq!(move_folder(&mut v, 2, None), Ok(false));
    assert_eq!(all_snippets(&v), [1, 2, 3]);
}

#[test]
fn no_folder_stays_put_and_holds_no_folders() {
    let mut v = vec![folder(1, "A", None, &[])];
    ensure_loose(&mut v, || 5);
    assert_eq!(move_folder(&mut v, 5, Some(1)), Err(MoveError::Loose));
    assert_eq!(move_folder(&mut v, 1, Some(5)), Err(MoveError::Loose));
    assert!(remove_tree(&mut v, 5).is_empty());
    assert_eq!(ids(&v), [5, 1]);
    // Asked twice, there is still one.
    assert_eq!(ensure_loose(&mut v, || 6), 5);
}

#[test]
fn the_parent_choices_are_top_level_folders_only() {
    let mut v = vec![
        folder(1, "A", None, &[]),
        folder(2, "B", Some(1), &[]),
        folder(3, "C", None, &[]),
        folder(4, "D", None, &[]),
    ];
    ensure_loose(&mut v, || 9);
    assert_eq!(parent_choices(&v, 3), [1, 4]);
    assert_eq!(parent_choices(&v, 2), [1, 3, 4]);
    // A has a sub-folder: it can't become one.
    assert!(parent_choices(&v, 1).is_empty());
    assert!(parent_choices(&v, 9).is_empty());
}

#[test]
fn removing_a_folder_takes_its_sub_folders_and_gives_them_back() {
    let mut v = vec![
        folder(1, "A", None, &[1]),
        folder(2, "A1", Some(1), &[2]),
        folder(3, "A2", Some(1), &[3]),
        folder(4, "B", None, &[4]),
    ];
    let gone = remove_tree(&mut v, 1);
    assert_eq!(ids(&gone), [1, 2, 3]);
    assert_eq!(ids(&v), [4]);
    // Removing a sub-folder takes only it.
    let mut w = vec![folder(1, "A", None, &[]), folder(2, "A1", Some(1), &[7])];
    assert_eq!(ids(&remove_tree(&mut w, 2)), [2]);
    assert_eq!(ids(&w), [1]);
}

#[test]
fn folded_folders_hide_their_sub_folders() {
    let mut v = vec![
        folder(1, "A", None, &[]),
        folder(2, "A1", Some(1), &[]),
        folder(3, "B", None, &[]),
        folder(4, "B1", Some(3), &[]),
    ];
    v[0].collapsed = true;
    let shown: Vec<u64> = visible(&v).iter().map(|f| f.id).collect();
    assert_eq!(shown, [1, 3, 4]);
}

#[test]
fn labels_name_the_path() {
    let mut v = vec![
        folder(1, "Work", None, &[]),
        folder(2, "Replies", Some(1), &[]),
    ];
    ensure_loose(&mut v, || 9);
    assert_eq!(path_label(&v, 2), "Work › Replies");
    assert_eq!(path_label(&v, 1), "Work");
    assert_eq!(path_label(&v, 9), "");
    assert_eq!(pick_label(&v, 9), "No folder");
    assert_eq!(path_label(&v, 77), "");
}

#[test]
fn an_unused_holder_is_not_written() {
    let mut v = vec![folder(1, "A", None, &[1])];
    ensure_loose(&mut v, || 5);
    assert_eq!(for_disk(&v).len(), 1);
    v[0].snippets.push(sn(2));
    assert_eq!(for_disk(&v).len(), 2);
    v[0].snippets.clear();
    v[0].hotkey = "Ctrl+Alt+N".into();
    assert_eq!(for_disk(&v).len(), 2, "its shortcut is kept");
}

/// Any run of moves, adds and removes of folders keeps every snippet, once.
#[test]
fn no_sequence_of_moves_loses_or_duplicates_a_snippet() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut v: Vec<Folder> = (1..=6)
        .map(|i| folder(i, &format!("F{i}"), None, &[i * 10, i * 10 + 1]))
        .collect();
    ensure_loose(&mut v, || 100);
    v[0].snippets.push(sn(1000));
    let expected = all_snippets(&v);
    for _ in 0..500 {
        let id = (next() % 7) + 1;
        let id = if id == 7 { 100 } else { id };
        let to = match next() % 3 {
            0 => None,
            _ => Some((next() % 6) + 1),
        };
        let before = ids(&v).len();
        let _ = move_folder(&mut v, id, to);
        assert_eq!(ids(&v).len(), before);
        assert_eq!(all_snippets(&v), expected);
        assert!(v.iter().all(|f| depth(&v, f.id) < MAX_DEPTH));
        // Always in tree order: repairing again changes nothing.
        let order = ids(&v);
        let mut again = v.clone();
        repair(&mut again);
        assert_eq!(ids(&again), order);
    }
}

/// #360: a folder is kept away from AI tools by its own mark or its parent's, never the
/// "No folder" folder, and an unknown id is not kept.
#[test]
fn a_folder_is_kept_from_ai_tools_by_its_mark_or_its_parents() {
    let mut v: Vec<Folder> = (1..=3)
        .map(|i| folder(i, &format!("F{i}"), None, &[i * 10]))
        .collect();
    add_folder(&mut v, folder(4, "Sub", None, &[40]), Some(1));
    add_folder(&mut v, folder(5, "Other sub", None, &[50]), Some(2));
    ensure_loose(&mut v, || 100);
    let kept = |v: &[Folder]| -> Vec<u64> {
        let mut ids: Vec<u64> = v
            .iter()
            .filter(|f| kept_from_ai(v, f.id))
            .map(|f| f.id)
            .collect();
        ids.sort_unstable();
        ids
    };
    assert!(kept(&v).is_empty());
    v.iter_mut().find(|f| f.id == 1).unwrap().share_with_ai = false;
    assert_eq!(kept(&v), [1, 4]);
    // A sub-folder on its own leaves its parent shared.
    v.iter_mut().find(|f| f.id == 5).unwrap().share_with_ai = false;
    assert_eq!(kept(&v), [1, 4, 5]);
    // The loose folder is never kept, whatever its flag says.
    v.iter_mut().find(|f| f.id == 100).unwrap().share_with_ai = false;
    assert!(!kept_from_ai(&v, 100));
    assert!(!kept_from_ai(&v, 999));
    assert_eq!(shared_with_ai(&v).count(), v.len() - 3);
}

/// A file with a loop in its parents cannot hang the check.
#[test]
fn the_kept_check_ends_on_a_loop() {
    let mut a = folder(1, "A", Some(2), &[]);
    let b = folder(2, "B", Some(1), &[]);
    a.share_with_ai = true;
    assert!(!kept_from_ai(&[a, b], 1));
}

/// #360: only a folder an AI tool made, beside a kept folder of the same name, is named.
#[test]
fn a_tool_folder_beside_a_kept_one_of_the_same_name_is_found() {
    let mut v: Vec<Folder> = vec![
        folder(1, "Personal", None, &[]),
        folder(2, "personal ", None, &[]),
        folder(3, "Other", None, &[]),
        folder(4, "Personal", Some(3), &[]),
    ];
    v[0].share_with_ai = false;
    let ai = |v: &mut Vec<Folder>, id: u64| {
        v.iter_mut().find(|f| f.id == id).unwrap().origin =
            Some(clipcraft_model::Origin::ai("Tool", "c1", 5));
    };
    assert!(
        tool_folders_named_like_kept(&v).is_empty(),
        "made by the person"
    );
    ai(&mut v, 2);
    assert_eq!(tool_folders_named_like_kept(&v), [2]);
    // A name that differs only in its runs of blanks looks the same, so it counts too.
    v[0].name = "My  Personal".into();
    v[1].name = " my personal".into();
    assert_eq!(tool_folders_named_like_kept(&v), [2]);
    v[0].name = "Personal".into();
    v[1].name = "personal ".into();
    // Another level, another name, or the person's own rename (no origin) do not count.
    ai(&mut v, 4);
    ai(&mut v, 3);
    assert_eq!(tool_folders_named_like_kept(&v), [2]);
    v[1].origin = None;
    assert!(tool_folders_named_like_kept(&v).is_empty());
}
