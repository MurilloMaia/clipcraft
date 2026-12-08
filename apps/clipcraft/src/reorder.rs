//! Moving snippets: up, down, to the top or bottom, to a place a drag chose, or to another
//! folder (#249). Plain functions on the folders' lists, so the rules are tested without
//! drawing anything. A snippet is in exactly one place before and after every move: the
//! lists are rebuilt from a partition of the old one, never edited in place.

use crate::i18n::t;
use crate::store::{Folder, Snippet, Store};
use crate::theme::{self as th, Step, Weight, tok};
use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2, pos2, vec2};

/// Where a block of snippets goes inside its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveTo {
    /// One place up (the block as a whole).
    Up,
    Down,
    Top,
    Bottom,
    /// Before the `n`th of the snippets that are not moving (0: first; past the end: last).
    Index(usize),
}

/// Something with an id that can be moved in a list: a snippet, or a bare id.
pub trait Movable {
    fn move_id(&self) -> u64;
}

impl Movable for Snippet {
    fn move_id(&self) -> u64 {
        self.id
    }
}

impl Movable for u64 {
    fn move_id(&self) -> u64 {
        *self
    }
}

/// Move the items `ids` (kept in their current order, as one block) inside `list`: snippets of a
/// folder, or the ids of the pinned History items (#228). Returns whether the order changed. Ids
/// that aren't in the list are ignored.
pub fn move_block<T: Movable>(list: &mut Vec<T>, ids: &[u64], to: MoveTo) -> bool {
    let moving = |s: &T| ids.contains(&s.move_id());
    if !list.iter().any(moving) {
        return false;
    }
    let before: Vec<u64> = list.iter().map(Movable::move_id).collect();
    let first = list.iter().position(moving).unwrap_or(0);
    let last = list.iter().rposition(moving).unwrap_or(0);
    let rest_before = |end: usize| list[..end].iter().filter(|s| !moving(s)).count();
    let (rest_first, rest_last) = (rest_before(first), rest_before(last));
    let (block, rest): (Vec<T>, Vec<T>) = std::mem::take(list)
        .into_iter()
        .partition(|s| ids.contains(&s.move_id()));
    let at = match to {
        MoveTo::Up => rest_first.saturating_sub(1),
        MoveTo::Down => (rest_last + 1).min(rest.len()),
        MoveTo::Top => 0,
        MoveTo::Bottom => rest.len(),
        MoveTo::Index(n) => n.min(rest.len()),
    };
    let mut rest = rest;
    let tail = rest.split_off(at);
    list.extend(rest);
    list.extend(block);
    list.extend(tail);
    list.iter().map(Movable::move_id).ne(before)
}

/// The order of the folders a move touched, as it was before it: what Undo puts back.
#[derive(Clone, Debug)]
pub struct MovedSnippets {
    before: Vec<(u64, Vec<u64>)>,
    /// The title of the first snippet that moved, and how many moved ("Moved “Greeting”").
    pub title: String,
    pub count: usize,
}

impl MovedSnippets {
    /// The first of the snippets that moved (to select again after an Undo).
    pub fn first_id(&self) -> Option<u64> {
        self.before
            .first()
            .and_then(|(_, ids)| ids.first().copied())
    }
}

fn order_of(f: &Folder) -> (u64, Vec<u64>) {
    (f.id, f.snippets.iter().map(|s| s.id).collect())
}

impl Store {
    fn title_of(&self, ids: &[u64]) -> String {
        ids.iter()
            .find_map(|id| self.snippet(*id).map(|(_, s)| s.title.clone()))
            .unwrap_or_default()
    }

    /// Move `ids` inside `folder`. `None` when nothing changed (already there, or unknown ids).
    pub fn reorder_snippets(
        &mut self,
        folder: u64,
        ids: &[u64],
        to: MoveTo,
    ) -> Option<MovedSnippets> {
        let title = self.title_of(ids);
        let f = self.folders.iter_mut().find(|f| f.id == folder)?;
        let before = order_of(f);
        if !move_block(&mut f.snippets, ids, to) {
            return None;
        }
        let count = ids.iter().filter(|id| before.1.contains(id)).count();
        self.touch();
        Some(MovedSnippets {
            before: vec![before],
            title,
            count,
        })
    }

    /// Move `ids` (wherever they are) to the end of folder `to`, in the order they are listed
    /// now. Snippets already in `to` stay where they are. `None` when nothing moved.
    pub fn move_snippets_to_folder(&mut self, ids: &[u64], to: u64) -> Option<MovedSnippets> {
        if !self.folders.iter().any(|f| f.id == to) {
            return None;
        }
        let title = self.title_of(ids);
        let before: Vec<(u64, Vec<u64>)> = self
            .folders
            .iter()
            .filter(|f| f.id == to || f.snippets.iter().any(|s| ids.contains(&s.id)))
            .map(order_of)
            .collect();
        let mut moved = Vec::new();
        for f in self.folders.iter_mut().filter(|f| f.id != to) {
            let (take, keep): (Vec<Snippet>, Vec<Snippet>) = std::mem::take(&mut f.snippets)
                .into_iter()
                .partition(|s| ids.contains(&s.id));
            f.snippets = keep;
            moved.extend(take);
        }
        if moved.is_empty() {
            return None;
        }
        let count = moved.len();
        if let Some(dest) = self.folders.iter_mut().find(|f| f.id == to) {
            dest.snippets.extend(moved);
        }
        self.touch();
        Some(MovedSnippets {
            before,
            title,
            count,
        })
    }

    /// Put the folders' orders back as they were before `m`. Snippets added since stay at the
    /// end of their folder; snippets deleted since are skipped. Nothing is changed when one of
    /// the folders is gone (the snippets would have nowhere to go back to).
    pub fn undo_move(&mut self, m: MovedSnippets) -> bool {
        if m.before
            .iter()
            .any(|(fid, _)| !self.folders.iter().any(|f| f.id == *fid))
        {
            return false;
        }
        let wanted: Vec<u64> = m.before.iter().flat_map(|(_, ids)| ids.clone()).collect();
        let mut pool: Vec<Snippet> = Vec::new();
        for f in &mut self.folders {
            let (take, keep): (Vec<Snippet>, Vec<Snippet>) = std::mem::take(&mut f.snippets)
                .into_iter()
                .partition(|s| wanted.contains(&s.id));
            f.snippets = keep;
            pool.extend(take);
        }
        for (fid, ids) in &m.before {
            let Some(f) = self.folders.iter_mut().find(|f| f.id == *fid) else {
                continue;
            };
            let mut back: Vec<Snippet> = Vec::new();
            for id in ids {
                if let Some(at) = pool.iter().position(|s| s.id == *id) {
                    back.push(pool.remove(at));
                }
            }
            back.append(&mut f.snippets);
            f.snippets = back;
        }
        // Whatever is left in the pool was in two lists (never happens); keep it anyway.
        if let Some(f) = self.folders.first_mut() {
            f.snippets.append(&mut pool);
        }
        self.touch();
        true
    }
}

/// The place a drop at pointer height `y` means: the number of rows that are not moving whose
/// middle is above `y`. `rows` are the rows as drawn, top to bottom: (id, top, bottom).
pub fn drop_index(rows: &[(u64, f32, f32)], moving: &[u64], y: f32) -> usize {
    rows.iter()
        .filter(|(id, _, _)| !moving.contains(id))
        .filter(|(_, top, bottom)| (top + bottom) / 2.0 < y)
        .count()
}

/// Where the drop line is drawn for `index` (as `drop_index` gives it): the gap above the
/// `index`th row that is not moving, or below the last one.
pub fn drop_line_y(rows: &[(u64, f32, f32)], moving: &[u64], index: usize) -> Option<f32> {
    let fixed: Vec<&(u64, f32, f32)> = rows
        .iter()
        .filter(|(id, _, _)| !moving.contains(id))
        .collect();
    match fixed.get(index) {
        Some((_, top, _)) => Some(*top),
        None => fixed.last().map(|(_, _, bottom)| *bottom),
    }
}

/// Is a press that has lasted `held` seconds and moved `dist` points a drag? A few points of
/// movement starts one; holding still for a moment lifts the row, and then any movement does.
pub fn drag_phase(dist: f32, held: f32) -> DragPhase {
    const MOVE: f32 = 5.0;
    const HOLD: f32 = 0.25;
    if dist >= MOVE || (held >= HOLD && dist >= 1.0) {
        DragPhase::Dragging
    } else if held >= HOLD {
        DragPhase::Lifted
    } else {
        DragPhase::Pressed
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    /// Just pressed: still a click.
    Pressed,
    /// Held for a moment: the row is lifted and follows the pointer once it moves.
    Lifted,
    Dragging,
}

/// How fast (points per second, negative up) the list scrolls while a drag is at height `y`
/// inside the list `top..bottom`: nothing in the middle, faster the closer to an edge.
pub fn auto_scroll(y: f32, top: f32, bottom: f32) -> f32 {
    const EDGE: f32 = 32.0;
    const MAX: f32 = 600.0;
    if y < top + EDGE {
        -MAX * ((top + EDGE - y) / EDGE).clamp(0.0, 1.0)
    } else if y > bottom - EDGE {
        MAX * ((y - (bottom - EDGE)) / EDGE).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

// ------------------------------------------------------------------ the right-click menu

/// The right-click menu's moves: Move up, Move down, Move to top, Move to bottom (a separator
/// first). Where `can_reorder` is false they are off and `reason` is said instead.
pub fn order_menu(ui: &mut egui::Ui, can_reorder: bool, reason: &str) -> Option<MoveTo> {
    use crate::widgets as w;
    let mut chosen = None;
    w::menu_separator(ui);
    ui.add_enabled_ui(can_reorder, |ui| {
        for (label, to) in [
            ("Move up", MoveTo::Up),
            ("Move down", MoveTo::Down),
            ("Move to top", MoveTo::Top),
            ("Move to bottom", MoveTo::Bottom),
        ] {
            if w::menu_item(ui, None, label, None, w::MenuFlags::default()).clicked() {
                chosen = Some(to);
                ui.close();
            }
        }
    });
    if !can_reorder {
        w::menu_header(ui, reason);
    }
    chosen
}

// ------------------------------------------------------------------ dragging a row

/// A press on a row that may become a drag.
#[derive(Clone, Copy, Debug)]
pub struct Pending {
    pub id: u64,
    pub origin: Pos2,
    pub start: f64,
}

/// A drag of one row, or of the picked ones as a block.
#[derive(Clone, Debug)]
pub struct Drag {
    /// The rows that move, in list order.
    pub ids: Vec<u64>,
    /// Where on the row the pointer took hold.
    pub grab: Vec2,
    /// Esc was pressed: the drop does nothing.
    pub cancelled: bool,
    /// Check pictures: the drag is shown held before this row (counted from 0).
    pub hook_gap: Option<usize>,
}

/// The press and the drag of one list (the Snippets screen's, and History's pinned items).
#[derive(Clone, Debug, Default)]
pub struct DragState {
    pub pending: Option<Pending>,
    pub drag: Option<Drag>,
}

/// What a list tells the drag each frame.
pub struct DragView<'a> {
    /// The rows as drawn, top to bottom: (id, rect). A list that draws only the rows in view
    /// gives those, and `skipped_above` says how many rows that stay are above them.
    pub rows: &'a [(u64, Rect)],
    pub skipped_above: usize,
    /// Reordering works here (it doesn't in All, or while searching).
    pub can_reorder: bool,
    /// Why it doesn't, shown beside the pointer.
    pub reason: &'a str,
    /// Places a row can be dropped on besides the list (a folder in the sidebar), with their
    /// rects, and their id when it is dropped there.
    pub targets: &'a [(u64, Rect)],
    /// The name shown on the lifted row.
    pub title: &'a dyn Fn(u64) -> String,
    /// Draw how many rows move on the lifted row of a block.
    pub count_badge: bool,
}

/// Where a released drag asks for the rows to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// Inside the list, before the `index`th of the rows that don't move (`MoveTo::Index`).
    Within(Vec<u64>, usize),
    /// On one of the view's `targets`.
    OnTarget(Vec<u64>, u64),
}

impl DragState {
    /// Is a row being dragged?
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Does this row's press start something that may become a drag? Call for each row drawn,
    /// with the row's response. Not with Shift or ⌘ (Ctrl) held: those clicks pick rows.
    pub fn note_press(&mut self, ctx: &egui::Context, resp: &egui::Response, id: u64) {
        if resp.is_pointer_button_down_on()
            && self.pending.is_none()
            && self.drag.is_none()
            && let Some((origin, start)) = ctx.input(|i| {
                (i.pointer.primary_down() && !i.modifiers.shift && !i.modifiers.command)
                    .then(|| i.pointer.press_origin().zip(i.pointer.press_start_time()))
                    .flatten()
            })
        {
            self.pending = Some(Pending { id, origin, start });
        }
    }

    /// A press on a row becomes a drag after a few points of movement, or after a short hold and
    /// then any movement (`drag_phase`). While it lasts, the dragged row (or the picked ones, as a
    /// block) is drawn lifted under the pointer, a 2-point line shows where it would land, a
    /// target under the pointer is outlined, and the list scrolls near its edges. Releasing
    /// returns where it was dropped; Esc cancels. `ids_for` gives the rows that move when a
    /// drag of row `id` starts (the picked ones, if it is one of them).
    pub fn step(
        &mut self,
        ui: &mut egui::Ui,
        view: &DragView,
        ids_for: &mut dyn FnMut(u64) -> Vec<u64>,
    ) -> Option<Dropped> {
        let ctx = ui.ctx().clone();
        let pal = th::pal(&ctx);
        let clip = ui.clip_rect();
        let (down, pointer, now, dt) = ctx.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.latest_pos(),
                i.time,
                i.stable_dt.min(0.05),
            )
        });
        let rows = view.rows;
        let mut dropped = None;
        if self.drag.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            && let Some(d) = &mut self.drag
        {
            d.cancelled = true;
        }
        // The hook for check pictures holds the drag where it says, with no pointer.
        let held_by_hook = self.drag.as_ref().is_some_and(|d| d.hook_gap.is_some());
        let mut at = pointer;
        if let Some(d) = &self.drag
            && let Some(gap) = d.hook_gap
        {
            let y = rows.get(gap).map_or_else(
                || rows.last().map_or(clip.top(), |r| r.1.bottom()),
                |r| r.1.top(),
            );
            at = Some(pos2(clip.center().x, y + 1.0));
        }
        if let Some(p) = self.pending {
            if !down {
                // Let go: drop it where it is, or nowhere after Esc.
                if let Some(d) = self.drag.take()
                    && !d.cancelled
                    && let Some(pos) = pointer
                {
                    dropped = Self::drop_target(view, d, pos, clip);
                }
                self.pending = None;
            } else if let Some(pos) = pointer {
                let phase = drag_phase((pos - p.origin).length(), (now - p.start) as f32);
                if phase != DragPhase::Pressed {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if phase == DragPhase::Dragging && self.drag.is_none() {
                    let ids = ids_for(p.id);
                    let from = rows
                        .iter()
                        .find(|r| r.0 == p.id)
                        .map_or(p.origin, |r| r.1.left_top());
                    self.drag = Some(Drag {
                        ids,
                        grab: p.origin - from,
                        cancelled: false,
                        hook_gap: None,
                    });
                }
            }
        }
        let Some(d) = self.drag.clone() else {
            return dropped;
        };
        if d.cancelled {
            return dropped;
        }
        let Some(pos) = at else {
            return dropped;
        };
        if !held_by_hook {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            ctx.request_repaint();
        }
        let moving = &d.ids;
        let spans: Vec<(u64, f32, f32)> = rows
            .iter()
            .map(|(id, r)| (*id, r.top(), r.bottom()))
            .collect();
        let over_target = view.targets.iter().find(|(_, r)| r.contains(pos));
        let over_list = clip.contains(pos);
        let painter = ui.painter();
        // The drop line between the rows where it would land.
        if over_list && view.can_reorder && over_target.is_none() {
            let index = drop_index(&spans, moving, pos.y);
            if let Some(y) = drop_line_y(&spans, moving, index) {
                let fixed = spans.iter().filter(|s| !moving.contains(&s.0)).count();
                let gap = if index == 0 {
                    y
                } else if index >= fixed {
                    y + 1.0
                } else {
                    y - 1.0
                };
                let line = Rect::from_min_max(
                    pos2(clip.left() + 2.0, gap - 1.0),
                    pos2(clip.right() - 2.0, gap + 1.0),
                );
                painter.rect_filled(line, CornerRadius::same(1), pal.accent_fill);
                for x in [line.left(), line.right()] {
                    painter.circle_filled(pos2(x, gap), 3.0, pal.accent_fill);
                }
            }
        }
        // Where reordering is off, say why next to the pointer.
        if over_list && !view.can_reorder && over_target.is_none() {
            let tip = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::unique("reorder-drag-tip"),
            ));
            let g = tip.layout_no_wrap(
                t(view.reason).to_string(),
                th::font_at(&ctx, Step::Label, Weight::Regular),
                pal.text_primary,
            );
            let r = Rect::from_min_size(pos + vec2(14.0, 18.0), g.size() + vec2(16.0, 10.0));
            tip.rect_filled(r, CornerRadius::same(tok::R_BADGE), pal.raised);
            tip.rect_stroke(
                r,
                CornerRadius::same(tok::R_BADGE),
                Stroke::new(1.0, pal.border_subtle),
                egui::StrokeKind::Inside,
            );
            tip.galley(r.min + vec2(8.0, 5.0), g, pal.text_primary);
        }
        // The target under the pointer takes the rows.
        if let Some((_, r)) = over_target {
            let tip = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("reorder-drop-target"),
            ));
            let rad = CornerRadius::same(th::control_radius());
            tip.rect_filled(*r, rad, th::alpha(pal.accent_fill, 40));
            tip.rect_stroke(
                *r,
                rad,
                Stroke::new(2.0, pal.accent_fill),
                egui::StrokeKind::Inside,
            );
        }
        // The lifted row (or the first of the block with how many), under the pointer.
        if let Some((_, first)) = rows.iter().find(|r| moving.contains(&r.0)) {
            let ghost = Rect::from_min_size(
                pos2(first.left(), pos.y - d.grab.y),
                vec2(first.width(), first.height()),
            );
            let title = (view.title)(moving[0]);
            let layer = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::unique("reorder-ghost"),
            ));
            let rad = CornerRadius::same(th::control_radius());
            layer.add(
                egui::Shadow {
                    offset: [0, 3],
                    blur: 12,
                    spread: 0,
                    color: Color32::from_black_alpha(70),
                }
                .as_shape(ghost, rad),
            );
            layer.rect_filled(ghost, rad, pal.raised);
            layer.rect_stroke(
                ghost,
                rad,
                Stroke::new(1.0, pal.accent_fill),
                egui::StrokeKind::Inside,
            );
            let title = if title.trim().is_empty() {
                t("Untitled").to_string()
            } else {
                title
            };
            th::text_elided(
                &layer,
                pos2(ghost.left() + 16.0, ghost.center().y),
                Align2::LEFT_CENTER,
                &title,
                th::font_at(&ctx, Step::Body, Weight::Regular),
                pal.text_primary,
                ghost.width() - 56.0,
            );
            if moving.len() > 1 && view.count_badge {
                crate::snippets_ui::paint_pick_badge(
                    &layer,
                    pos2(ghost.right() - 20.0, ghost.center().y),
                    moving.len(),
                    &pal,
                );
            }
        }
        // Near the top or bottom edge the list scrolls.
        if over_list && !held_by_hook {
            let v = auto_scroll(pos.y, clip.top(), clip.bottom());
            if v != 0.0 {
                ui.scroll_with_delta(vec2(0.0, -v * dt));
            }
        }
        dropped
    }

    /// What dropping `d` at `pos` asks for: a target under the pointer takes it; inside the list
    /// it goes where the pointer is, if reordering works here; anywhere else nothing.
    fn drop_target(view: &DragView, d: Drag, pos: Pos2, clip: Rect) -> Option<Dropped> {
        if let Some((tid, _)) = view.targets.iter().find(|(_, r)| r.contains(pos)) {
            return Some(Dropped::OnTarget(d.ids, *tid));
        }
        if !(view.can_reorder && clip.contains(pos)) {
            return None;
        }
        let spans: Vec<(u64, f32, f32)> = view
            .rows
            .iter()
            .map(|(id, r)| (*id, r.top(), r.bottom()))
            .collect();
        let index = drop_index(&spans, &d.ids, pos.y) + view.skipped_above;
        Some(Dropped::Within(d.ids, index))
    }
}

#[cfg(test)]
mod tests {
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
}
