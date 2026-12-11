use super::*;

fn snip(id: u64) -> Snippet {
    Snippet {
        id,
        title: format!("s{id}"),
        content: format!("text {id}"),
        image: None,
        hotkey: if id == 2 {
            "Cmd+Shift+2".into()
        } else {
            String::new()
        },
        created: id,
        uses: id as u32,
        lang: None,
        description: format!("d{id}"),
        origin: None,
    }
}

fn list(n: u64) -> Vec<Snippet> {
    (1..=n).map(snip).collect()
}

fn ids(l: &[Snippet]) -> Vec<u64> {
    l.iter().map(|s| s.id).collect()
}

#[test]
fn one_place_up_down_top_bottom() {
    let mut l = list(5);
    assert!(move_block(&mut l, &[3], MoveTo::Up));
    assert_eq!(ids(&l), [1, 3, 2, 4, 5]);
    assert!(move_block(&mut l, &[3], MoveTo::Down));
    assert_eq!(ids(&l), [1, 2, 3, 4, 5]);
    assert!(move_block(&mut l, &[4], MoveTo::Top));
    assert_eq!(ids(&l), [4, 1, 2, 3, 5]);
    assert!(move_block(&mut l, &[4], MoveTo::Bottom));
    assert_eq!(ids(&l), [1, 2, 3, 5, 4]);
}

#[test]
fn moving_past_the_ends_changes_nothing() {
    let mut l = list(3);
    assert!(!move_block(&mut l, &[1], MoveTo::Up));
    assert!(!move_block(&mut l, &[1], MoveTo::Top));
    assert!(!move_block(&mut l, &[3], MoveTo::Down));
    assert!(!move_block(&mut l, &[3], MoveTo::Bottom));
    assert!(!move_block(&mut l, &[99], MoveTo::Top), "unknown id");
    assert!(!move_block(&mut l, &[], MoveTo::Top));
    assert_eq!(ids(&l), [1, 2, 3]);
    // An index past the end means the end; an empty list is fine.
    assert!(move_block(&mut l, &[1], MoveTo::Index(99)));
    assert_eq!(ids(&l), [2, 3, 1]);
    let mut none: Vec<Snippet> = Vec::new();
    assert!(!move_block(&mut none, &[1], MoveTo::Top));
}

#[test]
fn a_drop_index_counts_the_rows_that_stay() {
    let mut l = list(5);
    // Take 2 and drop it before the 4th of the others (1, 3, 4, 5): between 4 and 5? No:
    // index 3 is before 5.
    assert!(move_block(&mut l, &[2], MoveTo::Index(3)));
    assert_eq!(ids(&l), [1, 3, 4, 2, 5]);
    // The same place again changes nothing.
    let mut l = list(5);
    assert!(!move_block(&mut l, &[2], MoveTo::Index(1)));
}

#[test]
fn a_selection_moves_as_a_block_in_list_order() {
    let mut l = list(6);
    // Picked 5, 2, 3: they keep their list order (2, 3, 5) as they go to the top.
    assert!(move_block(&mut l, &[5, 2, 3], MoveTo::Top));
    assert_eq!(ids(&l), [2, 3, 5, 1, 4, 6]);
    assert!(move_block(&mut l, &[2, 3, 5], MoveTo::Down));
    assert_eq!(ids(&l), [1, 2, 3, 5, 4, 6]);
    assert!(move_block(&mut l, &[2, 3, 5], MoveTo::Up));
    assert_eq!(ids(&l), [2, 3, 5, 1, 4, 6]);
    // A block that isn't together comes together where its first row was, one place up.
    let mut l = list(6);
    assert!(move_block(&mut l, &[2, 5], MoveTo::Up));
    assert_eq!(ids(&l), [2, 5, 1, 3, 4, 6]);
    let mut l = list(6);
    assert!(move_block(&mut l, &[2, 5], MoveTo::Down));
    assert_eq!(ids(&l), [1, 3, 4, 6, 2, 5]);
}

/// Whatever the move, every snippet is in the list exactly once, and its fields went along.
#[test]
fn a_move_never_loses_or_duplicates_a_snippet() {
    let all: Vec<u64> = (1..=5).collect();
    let targets = [
        MoveTo::Up,
        MoveTo::Down,
        MoveTo::Top,
        MoveTo::Bottom,
        MoveTo::Index(0),
        MoveTo::Index(2),
        MoveTo::Index(9),
    ];
    for mask in 0u32..32 {
        let pick: Vec<u64> = all
            .iter()
            .copied()
            .filter(|i| mask >> (i - 1) & 1 == 1)
            .collect();
        for to in targets {
            let mut l = list(5);
            move_block(&mut l, &pick, to);
            let mut sorted = ids(&l);
            sorted.sort_unstable();
            assert_eq!(sorted, all, "{pick:?} {to:?}");
            let two = l.iter().find(|s| s.id == 2).unwrap();
            assert_eq!(two.hotkey, "Cmd+Shift+2");
            assert_eq!(two.description, "d2");
            assert_eq!(two.uses, 2);
        }
    }
}

fn store() -> Store {
    let mut s = Store::empty(None);
    s.folders = vec![
        Folder {
            id: 100,
            name: "A".into(),
            enabled: true,
            snippets: vec![snip(1), snip(2), snip(3)],
            hotkey: String::new(),
            ..Default::default()
        },
        Folder {
            id: 200,
            name: "B".into(),
            enabled: true,
            snippets: vec![snip(4), snip(5)],
            hotkey: String::new(),
            ..Default::default()
        },
    ];
    s
}

fn folder_ids(s: &Store, f: u64) -> Vec<u64> {
    ids(&s.folders.iter().find(|x| x.id == f).unwrap().snippets)
}

#[test]
fn a_move_inside_a_folder_is_undone() {
    let mut s = store();
    s.dirty = false;
    let m = s.reorder_snippets(100, &[3], MoveTo::Top).unwrap();
    assert_eq!((m.title.as_str(), m.count), ("s3", 1));
    assert!(s.dirty, "the new order is saved");
    assert_eq!(folder_ids(&s, 100), [3, 1, 2]);
    assert!(s.undo_move(m));
    assert_eq!(folder_ids(&s, 100), [1, 2, 3]);
    assert!(
        s.reorder_snippets(100, &[1], MoveTo::Top).is_none(),
        "nothing to move"
    );
    assert!(
        s.reorder_snippets(999, &[1], MoveTo::Top).is_none(),
        "no such folder"
    );
}

#[test]
fn moving_to_another_folder_puts_them_at_the_end_and_undo_brings_them_back() {
    let mut s = store();
    let m = s.move_snippets_to_folder(&[3, 1], 200).unwrap();
    assert_eq!(m.count, 2);
    assert_eq!(folder_ids(&s, 100), [2]);
    assert_eq!(
        folder_ids(&s, 200),
        [4, 5, 1, 3],
        "in the order they were listed"
    );
    assert!(s.undo_move(m));
    assert_eq!(folder_ids(&s, 100), [1, 2, 3]);
    assert_eq!(folder_ids(&s, 200), [4, 5]);
    // Already there, or no such folder: nothing moves.
    assert!(s.move_snippets_to_folder(&[4], 200).is_none());
    assert!(s.move_snippets_to_folder(&[1], 999).is_none());
    assert_eq!(folder_ids(&s, 100), [1, 2, 3]);
}

#[test]
fn an_undo_keeps_what_was_added_or_deleted_since() {
    let mut s = store();
    let m = s.move_snippets_to_folder(&[1, 2], 200).unwrap();
    s.folders[0].snippets.push(snip(9)); // added after the move
    s.folders[1].snippets.retain(|x| x.id != 2); // deleted after the move
    assert!(s.undo_move(m));
    assert_eq!(folder_ids(&s, 100), [1, 3, 9]);
    assert_eq!(folder_ids(&s, 200), [4, 5]);
    // A folder deleted since: nothing is touched.
    let mut s = store();
    let m = s.move_snippets_to_folder(&[1], 200).unwrap();
    s.folders.retain(|f| f.id != 100);
    assert!(!s.undo_move(m));
    assert_eq!(folder_ids(&s, 200), [4, 5, 1]);
}

#[test]
fn the_order_is_what_is_saved_and_older_files_load_unchanged() {
    let mut s = store();
    s.reorder_snippets(100, &[3], MoveTo::Top);
    let json = serde_json::to_string(&s.folders).unwrap();
    let back: Vec<Folder> = serde_json::from_str(&json).unwrap();
    assert_eq!(ids(&back[0].snippets), [3, 1, 2]);
    // No new field: a file from before this change reads as it always did.
    let old = r#"[{"id":1,"name":"A","enabled":true,"snippets":[{"id":7,"title":"x","content":"y"},{"id":8,"title":"z","content":"w"}]}]"#;
    let old: Vec<Folder> = serde_json::from_str(old).unwrap();
    assert_eq!(ids(&old[0].snippets), [7, 8]);
}

#[test]
fn the_drop_place_follows_the_pointer() {
    // Rows 30 high with 2 between: tops 0, 32, 64, 96.
    let rows: Vec<(u64, f32, f32)> = (0..4)
        .map(|i| (i as u64 + 1, i as f32 * 32.0, i as f32 * 32.0 + 30.0))
        .collect();
    assert_eq!(drop_index(&rows, &[], -10.0), 0);
    assert_eq!(drop_index(&rows, &[], 20.0), 1);
    assert_eq!(drop_index(&rows, &[], 500.0), 4);
    // The rows being moved don't count: with 2 moving, a pointer below row 3's middle is
    // after the two that stay (1 and 3), before 4.
    assert_eq!(drop_index(&rows, &[2], 90.0), 2);
    assert_eq!(drop_index(&rows, &[2], 20.0), 1);
    assert_eq!(drop_line_y(&rows, &[], 0), Some(0.0));
    assert_eq!(drop_line_y(&rows, &[], 2), Some(64.0));
    assert_eq!(
        drop_line_y(&rows, &[], 4),
        Some(126.0),
        "below the last row"
    );
    assert_eq!(
        drop_line_y(&rows, &[2], 1),
        Some(64.0),
        "row 3 is the 2nd that stays"
    );
    assert_eq!(drop_line_y(&[], &[], 0), None);
}

#[test]
fn a_press_becomes_a_drag_by_moving_or_by_holding() {
    assert_eq!(drag_phase(0.0, 0.05), DragPhase::Pressed, "a plain click");
    assert_eq!(
        drag_phase(2.0, 0.1),
        DragPhase::Pressed,
        "a few points: still a click"
    );
    assert_eq!(drag_phase(6.0, 0.05), DragPhase::Dragging, "press and move");
    assert_eq!(drag_phase(0.0, 0.3), DragPhase::Lifted, "held: lifted");
    assert_eq!(
        drag_phase(2.0, 0.3),
        DragPhase::Dragging,
        "held, then it moves"
    );
}

#[test]
fn the_list_scrolls_near_its_edges() {
    assert_eq!(auto_scroll(200.0, 100.0, 400.0), 0.0);
    assert!(auto_scroll(110.0, 100.0, 400.0) < 0.0);
    assert!(auto_scroll(395.0, 100.0, 400.0) > 0.0);
    assert!(auto_scroll(90.0, 100.0, 400.0) <= auto_scroll(120.0, 100.0, 400.0));
}
