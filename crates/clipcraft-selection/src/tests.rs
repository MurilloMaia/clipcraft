use super::*;

const LIST: [u64; 6] = [10, 20, 30, 40, 50, 60];

fn sel(ids: &[u64]) -> Selection {
    let mut s = Selection::default();
    for id in ids {
        s.toggle(*id, None);
    }
    s
}

#[test]
fn a_range_is_every_row_between_top_to_bottom() {
    let mut s = Selection::default();
    s.collapse(20);
    s.extend_to(50, &LIST, Some(20));
    assert_eq!(s.ids(), [20, 30, 40, 50]);
    // Backwards from the anchor: still listed top to bottom.
    let mut s = Selection::default();
    s.collapse(50);
    s.extend_to(20, &LIST, Some(50));
    assert_eq!(s.ids(), [20, 30, 40, 50]);
}

#[test]
fn shift_arrows_grow_and_shrink_from_where_the_range_started() {
    let mut s = Selection::default();
    // No anchor yet: the focus row starts it.
    s.extend_to(30, &LIST, Some(20));
    assert_eq!(s.ids(), [20, 30]);
    s.extend_to(40, &LIST, Some(30));
    assert_eq!(s.ids(), [20, 30, 40]);
    s.extend_to(30, &LIST, Some(40));
    assert_eq!(s.ids(), [20, 30], "going back shrinks it");
    s.extend_to(20, &LIST, Some(30));
    assert_eq!(
        s.settle(),
        Some(20),
        "back to the start: one row, nothing extra"
    );
    assert!(s.ids().is_empty());
    // Past the start, the range turns around.
    s.extend_to(10, &LIST, Some(20));
    assert_eq!(s.ids(), [10, 20]);
}

#[test]
fn toggle_adds_and_removes_and_the_focus_row_counts() {
    let mut s = Selection::default();
    s.toggle(40, Some(20));
    assert_eq!(s.ids(), [20, 40], "the focus row was picked first");
    s.toggle(10, Some(40));
    assert_eq!(s.ids(), [20, 40, 10], "in the order picked, not the list's");
    s.toggle(40, Some(10));
    assert_eq!(s.ids(), [20, 10]);
    s.toggle(20, Some(40));
    assert_eq!(s.settle(), Some(10), "one left: it is the single selection");
}

#[test]
fn the_focus_can_move_away_from_the_one_selected_row_and_toggle_others() {
    let mut s = Selection::default();
    s.seed(20);
    s.seed(99); // already something picked: ignored
    assert_eq!(s.ids(), [20]);
    assert!(!s.is_multi());
    s.toggle(40, Some(40)); // the focus moved to 40 (⌘↓ twice), then the toggle key
    assert_eq!(s.ids(), [20, 40]);
    assert!(s.is_multi());
}

#[test]
fn the_last_row_cannot_be_toggled_away() {
    let mut s = Selection::default();
    s.toggle(20, Some(20));
    assert_eq!(s.ids(), [20]);
}

#[test]
fn picking_a_row_off_and_on_again_moves_it_to_the_end() {
    let mut s = sel(&[30, 10, 20]);
    assert_eq!(s.ids(), [30, 10, 20]);
    s.toggle(30, None);
    s.toggle(30, None);
    assert_eq!(s.ids(), [10, 20, 30]);
    assert_eq!(s.rank(10), Some(1));
    assert_eq!(s.rank(30), Some(3));
    assert_eq!(s.rank(60), None);
}

#[test]
fn a_range_after_a_toggle_keeps_what_was_picked_before_it() {
    let mut s = Selection::default();
    s.toggle(60, Some(10));
    assert_eq!(s.ids(), [10, 60]);
    s.toggle(30, Some(60));
    s.extend_to(50, &LIST, Some(30));
    assert_eq!(s.ids(), [10, 60, 30, 40, 50]);
    // Shrinking the range leaves the earlier picks alone.
    s.extend_to(30, &LIST, Some(50));
    assert_eq!(s.ids(), [10, 60, 30]);
}

#[test]
fn a_plain_click_clears_the_picks() {
    let mut s = sel(&[10, 20, 30]);
    s.collapse(40);
    assert!(s.ids().is_empty() && !s.is_multi());
    s.extend_to(60, &LIST, Some(40));
    assert_eq!(
        s.ids(),
        [40, 50, 60],
        "the range grows from the clicked row"
    );
}

#[test]
fn pruning_forgets_rows_that_left_the_list() {
    let mut s = sel(&[10, 20, 30, 40]);
    s.prune(&[10, 30, 40, 50]);
    assert_eq!(s.ids(), [10, 30, 40]);
    s.prune(&[]);
    assert!(s.ids().is_empty());
    // The range base follows the rows that stayed.
    let mut s = Selection::default();
    s.toggle(10, None);
    s.toggle(20, None);
    s.extend_to(40, &LIST, Some(20));
    assert_eq!(s.ids(), [10, 20, 30, 40]);
    s.prune(&[10, 20, 30, 40, 50, 60]);
    s.extend_to(30, &LIST, Some(40));
    assert_eq!(s.ids(), [10, 20, 30]);
}

#[test]
fn rows_in_list_order_for_a_block_move() {
    let s = sel(&[50, 20, 40]);
    assert_eq!(s.in_list_order(&LIST), [20, 40, 50]);
}

#[test]
fn each_separator_joins_in_order() {
    let parts: Vec<String> = ["Hi", "Body", "Bye"]
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    assert_eq!(join(&parts, JoinSeparator::NewLine), "Hi\nBody\nBye");
    assert_eq!(join(&parts, JoinSeparator::BlankLine), "Hi\n\nBody\n\nBye");
    assert_eq!(join(&parts, JoinSeparator::Space), "Hi Body Bye");
    assert_eq!(join(&parts, JoinSeparator::Nothing), "HiBodyBye");
    assert_eq!(join(&parts[..1], JoinSeparator::BlankLine), "Hi");
    assert_eq!(join(&[], JoinSeparator::Space), "");
}

#[test]
fn the_separator_setting_reads_old_files_and_round_trips() {
    assert_eq!(JoinSeparator::default(), JoinSeparator::NewLine);
    for s in JoinSeparator::ALL {
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<JoinSeparator>(&j).unwrap(), s);
    }
}
