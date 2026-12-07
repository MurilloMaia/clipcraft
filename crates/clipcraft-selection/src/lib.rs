//! Picking several rows of a list and pasting them together (#248).
//!
//! One selection model for every list that can pick more than one row: the ordered ids in
//! the order they were picked, and where a Shift range started. The Snippets screen and the
//! pop-up use it now; History can use the same type later (#223), so the keys and the result
//! are the same everywhere. Plain functions with no screen in them, so the rules are tested
//! without drawing anything.

use serde::{Deserialize, Serialize};

/// What goes between the snippets of a joined paste (Settings → General).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum JoinSeparator {
    /// One line break.
    #[default]
    NewLine,
    /// An empty line between them.
    BlankLine,
    Space,
    Nothing,
}

impl JoinSeparator {
    pub const ALL: [JoinSeparator; 4] = [
        JoinSeparator::NewLine,
        JoinSeparator::BlankLine,
        JoinSeparator::Space,
        JoinSeparator::Nothing,
    ];

    /// The characters put between two pieces.
    pub fn text(self) -> &'static str {
        match self {
            JoinSeparator::NewLine => "\n",
            JoinSeparator::BlankLine => "\n\n",
            JoinSeparator::Space => " ",
            JoinSeparator::Nothing => "",
        }
    }

    /// The setting's label (English; shown through `t`).
    pub fn label(self) -> &'static str {
        match self {
            JoinSeparator::NewLine => "New line",
            JoinSeparator::BlankLine => "Blank line",
            JoinSeparator::Space => "Space",
            JoinSeparator::Nothing => "Nothing",
        }
    }
}

/// The pieces joined with the separator. No separator before the first or after the last.
pub fn join(parts: &[String], sep: JoinSeparator) -> String {
    parts.join(sep.text())
}

/// The rows picked, in the order they were picked, and the row a Shift range grows from.
///
/// With zero or one row picked nothing extra is selected: the screen's own single selection
/// (the focus row) is all there is, and every key and click does what it always did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    picked: Vec<u64>,
    /// Where the current range started: the last row clicked, toggled or moved to.
    anchor: Option<u64>,
    /// How many of `picked` are not part of the current Shift range.
    base: usize,
}

impl Selection {
    /// The ids in pick order.
    pub fn ids(&self) -> &[u64] {
        &self.picked
    }

    #[allow(
        clippy::len_without_is_empty,
        reason = "the app asks how many rows are picked and whether it is more than one, never whether there are none"
    )]
    pub fn len(&self) -> usize {
        self.picked.len()
    }

    /// Two or more rows picked: the selection is what Enter pastes.
    pub fn is_multi(&self) -> bool {
        self.picked.len() >= 2
    }

    pub fn contains(&self, id: u64) -> bool {
        self.picked.contains(&id)
    }

    /// The row's place in the pick order, from 1 (the number badge).
    pub fn rank(&self, id: u64) -> Option<usize> {
        self.picked.iter().position(|x| *x == id).map(|p| p + 1)
    }

    /// Nothing picked, and no range to grow.
    pub fn clear(&mut self) {
        *self = Selection::default();
    }

    /// Before the focus moves away without changing what is selected (⌘↓): the row it leaves
    /// is picked, so it stays selected. Does nothing when something is picked already.
    pub fn seed(&mut self, id: u64) {
        if self.picked.is_empty() {
            self.picked.push(id);
            self.anchor = Some(id);
            self.base = 1;
        }
    }

    /// A plain click or a plain arrow: only `id` is selected, and a range grows from it.
    pub fn collapse(&mut self, id: u64) {
        self.picked.clear();
        self.anchor = Some(id);
        self.base = 0;
    }

    /// ⌘-click, Ctrl-click, the toggle key: add `id`, or take it out. Picking a row again
    /// puts it at the end of the order. The focus row (`cursor`) counts as picked when this
    /// starts a selection, as it does in a file manager. The last row can't be toggled off.
    pub fn toggle(&mut self, id: u64, cursor: Option<u64>) {
        if self.picked.is_empty()
            && let Some(c) = cursor
        {
            self.picked.push(c);
        }
        if let Some(at) = self.picked.iter().position(|x| *x == id) {
            if self.picked.len() > 1 {
                self.picked.remove(at);
            }
        } else {
            self.picked.push(id);
        }
        self.anchor = Some(id);
        self.base = self.picked.len();
    }

    /// Shift-click, Shift+↑/↓: every row from where the range started to `target`, top to
    /// bottom (`visible` is the list as shown), added after the rows picked before the range.
    /// Growing, shrinking or turning the range around only changes the range's own rows.
    pub fn extend_to(&mut self, target: u64, visible: &[u64], cursor: Option<u64>) {
        let Some(to) = visible.iter().position(|x| *x == target) else {
            return;
        };
        let from = self
            .anchor
            .filter(|a| visible.contains(a))
            .or_else(|| cursor.filter(|c| visible.contains(c)))
            .and_then(|a| visible.iter().position(|x| *x == a))
            .unwrap_or(to);
        if self.anchor.is_none_or(|a| !visible.contains(&a)) {
            self.anchor = Some(visible[from]);
            self.base = self.picked.len();
        }
        self.picked.truncate(self.base.min(self.picked.len()));
        let (lo, hi) = (from.min(to), from.max(to));
        for id in &visible[lo..=hi] {
            if !self.picked.contains(id) {
                self.picked.push(*id);
            }
        }
    }

    /// Forget the rows that are not in `visible` (deleted, filtered out, in another folder).
    pub fn prune(&mut self, visible: &[u64]) {
        let kept_base = self.picked[..self.base.min(self.picked.len())]
            .iter()
            .filter(|x| visible.contains(x))
            .count();
        self.picked.retain(|x| visible.contains(x));
        self.base = kept_base;
        if self.anchor.is_some_and(|a| !visible.contains(&a)) {
            self.anchor = None;
        }
    }

    /// When only one row is left, it is the screen's single selection: hand it over and
    /// forget the picks.
    pub fn settle(&mut self) -> Option<u64> {
        if self.picked.len() == 1 {
            let only = self.picked[0];
            self.picked.clear();
            self.anchor = Some(only);
            self.base = 0;
            return Some(only);
        }
        None
    }

    /// The picked rows in the order the list shows them (for moving them as a block).
    pub fn in_list_order(&self, visible: &[u64]) -> Vec<u64> {
        visible
            .iter()
            .copied()
            .filter(|x| self.picked.contains(x))
            .collect()
    }
}

#[cfg(test)]
mod tests {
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
}
