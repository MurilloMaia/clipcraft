//! The History screen: the filter chips' model, the list (laid out only where it is in view),
//! its rows, search box, banners and empty states, its keys, and what its rows and detail panel
//! do to an item.

use crate::app::{How, Pick, ShelfApp, Tab, use_menu};
use crate::keys::list_may_take_edit_keys;
use crate::platform;
use crate::store::{self, Clip, ClipData, Sensitive, now_secs};
use crate::sync::LockExt;
use crate::theme::Named as _;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, pos2, vec2,
};

/// The History screen's state.
pub(crate) struct HistoryState {
    /// The search box's text.
    pub(crate) search: String,
    /// The filter chosen in the sidebar.
    pub(crate) filter: Filter,
    /// The selected item, shown in the detail panel.
    pub(crate) selected: Option<u64>,
    /// The items the list shows this frame, in its order (what the arrow keys walk through).
    pub(crate) visible: Vec<u64>,
    /// The items picked together (#223), in pick order. With none or one, `selected` is all
    /// there is, as before.
    pub(crate) picks: clipcraft_selection::Selection,
    /// The picks as a screen reader was last told ("3 selected").
    pub(crate) announced: Vec<u64>,
    /// Hidden items shown for now, and when each was shown (masked again after `REVEAL_SECS`).
    pub(crate) reveal: std::collections::HashMap<u64, f64>,
    /// The pinned items are open although Settings collapses them to one line (#228).
    pub(crate) pins_open: bool,
    /// A press on a pinned row that may become a drag, and the drag (#228).
    pub(crate) dnd: crate::reorder::DragState,
    /// The pinned rows drawn this frame, top to bottom (what the drag measures).
    pub(crate) row_rects: Vec<(u64, egui::Rect)>,
    /// "Edit text…" is open for an item (#228).
    pub(crate) edit: Option<crate::pins::EditSheet>,
    /// Give the search box the keyboard focus on the next frame.
    pub(crate) focus_search: bool,
    /// Row that was just copied, and when (for the copy flash).
    pub(crate) flash: Option<(u64, f64)>,
    /// The next `pick` is "Paste and delete" (#326): an item that acts as its snippet (#373)
    /// pastes it without keeping a new item for it, or the item would come straight back.
    pub(crate) then_delete: bool,
    /// "Copy text" on a picture, while it is being read (#227).
    pub(crate) ocr: crate::ocr::OnDemand,
    /// What "Check files" found for a Files item (#221), by item and in the order of its paths.
    /// Kept only while the app runs: a check is a look at that moment, never saved.
    pub(crate) files_checked: std::collections::HashMap<u64, Vec<crate::files_ui::Found>>,
    /// Which texts matched the search, kept while it and the history stay as they are (#234).
    pub(crate) hits: std::cell::RefCell<crate::text_index::HitsCache>,
    /// The history as the list shows it, kept while the history and its order stay as they are,
    /// so a frame doesn't copy every item (#234): (store version, sort order, items).
    pub(crate) snapshot: Option<(u64, crate::store::SortBy, std::sync::Arc<Vec<Clip>>)>,
}

impl Default for HistoryState {
    fn default() -> Self {
        Self {
            search: String::new(),
            filter: Filter::All,
            selected: None,
            visible: Vec::new(),
            picks: clipcraft_selection::Selection::default(),
            announced: Vec::new(),
            reveal: std::collections::HashMap::new(),
            pins_open: false,
            dnd: crate::reorder::DragState::default(),
            row_rects: Vec::new(),
            edit: None,
            focus_search: true,
            flash: None,
            then_delete: false,
            ocr: crate::ocr::OnDemand::default(),
            files_checked: std::collections::HashMap::new(),
            hits: std::cell::RefCell::default(),
            snapshot: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Filter {
    All,
    Text,
    Images,
    /// Copied files (#221).
    Files,
    Pinned,
    Temporary,
    Secrets,
}

/// Is this filter shown under History in the sidebar? "All" always; the others only when they
/// have items, or when they are the one chosen (so it can be seen, and left).
pub fn chip_shown(f: Filter, count: usize, chosen: Filter) -> bool {
    f == Filter::All || count > 0 || f == chosen
}

impl Filter {
    pub const ALL: [Filter; 7] = [
        Filter::All,
        Filter::Text,
        Filter::Images,
        Filter::Files,
        Filter::Pinned,
        Filter::Temporary,
        Filter::Secrets,
    ];

    /// Is `c` one of this filter's items?
    pub fn matches(self, c: &Clip) -> bool {
        match self {
            Filter::All => true,
            Filter::Text => c.text().is_some(),
            Filter::Secrets => c.secret_id().is_some(),
            Filter::Images => c.is_image(),
            Filter::Files => c.files().is_some(),
            Filter::Pinned => c.pinned,
            Filter::Temporary => c.sensitive.is_some() && c.text().is_some(),
        }
    }

    /// Its kind icon in the sidebar (spec §5.1).
    pub fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Filter::All => Icon::Rows,
            Filter::Text => Icon::Text,
            Filter::Images => Icon::Image,
            Filter::Files => Icon::File,
            Filter::Pinned => Icon::Pin,
            Filter::Temporary => Icon::Timer,
            Filter::Secrets => Icon::Lock,
        }
    }

    /// For check pictures (CLIPCRAFT_FILTER): "all", "text", "images", "files", "pinned",
    /// "temporary" or "secrets".
    pub fn from_name(n: &str) -> Option<Filter> {
        Filter::ALL
            .into_iter()
            .find(|f| format!("{f:?}").eq_ignore_ascii_case(n))
    }

    /// The chip's name (in English; pass it through `t`).
    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Text => "Text",
            Filter::Images => "Images",
            Filter::Files => "Files",
            Filter::Pinned => "Pinned",
            Filter::Temporary => "Temporary",
            Filter::Secrets => "Secrets",
        }
    }
}

/// One line of the History list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListRow {
    /// "PINNED" header with its count.
    Pinned(usize),
    /// The one line that opens or closes the pinned items when Settings folds them: how many
    /// there are, and whether they are open (#228).
    PinsToggle(usize, bool),
    /// "RECENT" header (only under pinned items) with its count.
    Recent(usize),
    /// An item and the number shown beside it (⌘1–9 use the first nine).
    Item { id: u64, num: usize },
}

/// How the pinned items are listed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PinsView {
    /// At the top, under a "Pinned" header.
    Top,
    /// Under one line, "Pinned (7) ▸" (Settings → History & clearing → Pinned items): `total` pins, shown
    /// (`open`) or not. When not open, `order` has no pinned items.
    Line { open: bool, total: usize },
}

/// The History list drawn from `order` (pinned items first, as in `visible`): one continuous
/// list, so every item the arrow keys reach is on screen and numbers match positions.
#[cfg(test)]
pub fn history_rows(order: &[u64], pinned: usize) -> Vec<ListRow> {
    history_rows_with(order, pinned, PinsView::Top)
}

/// [`history_rows`] with the pinned items as `view` says (#228).
pub fn history_rows_with(order: &[u64], pinned: usize, view: PinsView) -> Vec<ListRow> {
    let pinned = pinned.min(order.len());
    let mut rows = Vec::with_capacity(order.len() + 2);
    match view {
        PinsView::Line { open, total } if total > 0 => {
            rows.push(ListRow::PinsToggle(total, open));
            if !open && !order.is_empty() {
                rows.push(ListRow::Recent(order.len()));
            }
        }
        _ if pinned > 0 => rows.push(ListRow::Pinned(pinned)),
        _ => {}
    }
    for (i, id) in order.iter().enumerate() {
        if i == pinned && pinned > 0 {
            rows.push(ListRow::Recent(order.len() - pinned));
        }
        rows.push(ListRow::Item {
            id: *id,
            num: i + 1,
        });
    }
    rows
}

/// The gap between History rows (the spec's "row gap 2", #37). `virtual_list` places every
/// row itself, so egui's item spacing never adds to it.
pub const ROW_GAP: f32 = 2.0;

/// Height of one History row at this density (`ROW_H` × density, spec §2.3): 40 points when
/// comfortable, 32 when compact, 48 when spacious. A picture's row is as high as the others (its
/// thumbnail is the 24-point tile); `image` is kept for the callers.
pub fn item_height(_image: bool, density: f32) -> f32 {
    (crate::theme::tok::ROW_H * density).max(crate::theme::tok::CONTROL_H)
}

/// The space above the "Recent" header.
pub const RECENT_SPACE: f32 = 8.0;

/// Height of one History line with the space under it, in points: what `section_header` and
/// `ShelfApp::row` take, and the gap.
pub fn list_row_height(row: ListRow, image: bool, density: f32) -> f32 {
    match row {
        ListRow::Pinned(_) => crate::theme::tok::SECTION_HEADER_H + ROW_GAP,
        ListRow::PinsToggle(..) => crate::theme::tok::CONTROL_H + ROW_GAP,
        ListRow::Recent(_) => RECENT_SPACE + crate::theme::tok::SECTION_HEADER_H + ROW_GAP,
        ListRow::Item { .. } => item_height(image, density) + ROW_GAP,
    }
}

/// The rows of a list with these `tops` (each row's top, then the bottom of the last one) that
/// touch the band from `top` to `bottom`.
pub fn visible_rows(tops: &[f32], top: f32, bottom: f32) -> std::ops::Range<usize> {
    let n = tops.len().saturating_sub(1);
    // The first row whose bottom is below `top`, then the first whose top is at or past `bottom`.
    let first = tops[1..].partition_point(|&b| b <= top).min(n);
    let end = tops[..n].partition_point(|&t| t < bottom).max(first);
    first..end
}

/// The inset inside a list's scroll area: as wide as the focus ring (spec §7.1).
pub const LIST_INSET: f32 = crate::theme::FOCUS_RING_W;

/// A vertical list that lays out only the rows in view (#65), so a 10,000-item History costs
/// about one screen of rows per frame. `heights` are the rows' heights (with spacing),
/// `reveal` a row to scroll into view; `draw` draws row `i` into a box of its height.
/// Returns the rows drawn.
#[cfg(test)]
pub fn virtual_list(
    ui: &mut egui::Ui,
    id_salt: &str,
    heights: &[f32],
    reveal: Option<usize>,
    mut draw: impl FnMut(&mut egui::Ui, usize),
) -> std::ops::Range<usize> {
    virtual_list_then(ui, id_salt, heights, reveal, |ui, i| {
        if let Some(i) = i {
            draw(ui, i);
        }
    })
}

/// [`virtual_list`] whose `draw` is also called with `None` once, after the last row, inside the
/// scroll area (a drag that scrolls the list and draws over it, #228).
pub fn virtual_list_then(
    ui: &mut egui::Ui,
    id_salt: &str,
    heights: &[f32],
    reveal: Option<usize>,
    mut draw: impl FnMut(&mut egui::Ui, Option<usize>),
) -> std::ops::Range<usize> {
    let mut tops = Vec::with_capacity(heights.len() + 1);
    let mut y = 0.0;
    tops.push(0.0);
    for h in heights {
        y += h;
        tops.push(y);
    }
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            // Room at the end while the shortcut strip covers the bottom (spec §5.3), and a
            // 2-point inset all round, so the clip never cuts a row's focus ring (critique C1).
            ui.set_height(y + 2.0 * LIST_INSET + crate::shell::strip_reserve(ui.ctx()));
            let origin = ui.max_rect().min + vec2(LIST_INSET, LIST_INSET);
            let w = ui.available_width() - 2.0 * LIST_INSET;
            let rows = visible_rows(
                &tops,
                viewport.top() - LIST_INSET,
                viewport.bottom() - LIST_INSET,
            );
            let rect_of = |i: usize| {
                egui::Rect::from_min_size(origin + vec2(0.0, tops[i]), vec2(w, heights[i]))
            };
            for i in rows.clone() {
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(rect_of(i))
                        .id_salt(("row", i)),
                    |ui| {
                        // Rows are placed by `heights` alone, with no item spacing inside (#37).
                        ui.spacing_mut().item_spacing.y = 0.0;
                        draw(ui, Some(i));
                    },
                );
            }
            draw(ui, None);
            if let Some(i) = reveal.filter(|&i| i < heights.len()) {
                crate::shell::reveal_above_strip(ui, rect_of(i));
            }
            rows
        })
        .inner
}

/// The History search box.
pub(crate) fn history_search_id() -> egui::Id {
    egui::Id::unique("history-search")
}

/// Delete or ⌘⌫ (Ctrl+Backspace) pressed to delete the selected history item. Runs before the
/// search box is drawn, so taking the keys here would keep them from the text being edited.
pub(crate) fn take_delete_keys(ctx: &egui::Context, search_id: egui::Id, search: &str) -> bool {
    take_list_keys(ctx, search_id, search, &["list.delete"], None)
}

/// Take the keys of any of the actions `ids` for the list, unless they belong to the text being
/// edited (see `list_may_take_edit_keys`). `scope` is the pop-up where its own keys count (`⌥⌫`).
/// Must run before the search box is drawn in the frame.
pub(crate) fn take_list_keys(
    ctx: &egui::Context,
    search_id: egui::Id,
    search: &str,
    ids: &[&str],
    scope: Option<clipcraft_keymap::Scope>,
) -> bool {
    let text_focused = ctx.text_edit_focused();
    let search_focused = ctx.memory(|m| m.has_focus(search_id));
    if !list_may_take_edit_keys(text_focused, search_focused, search) {
        return false;
    }
    let st = crate::keymap::state(false);
    ctx.input_mut(|i| {
        ids.iter()
            .any(|id| crate::keymap::take_with(i, id, &st, scope))
    })
}

/// A row's hover button (pin or bin, #35): a 24-point square with a 16-point icon, in a 32-point
/// high target that ends at `right`. Shown while the pointer is on the row or Tab is on it, so
/// Tab still reaches it. Returns its response and where the next one to its left ends.
#[allow(
    clippy::too_many_arguments,
    reason = "a drawing helper: each part comes from a different place in the caller"
)]
fn row_icon_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    id: egui::Id,
    right: f32,
    cy: f32,
    icon: crate::icons::Icon,
    color: Color32,
    hover_color: Color32,
    label: &str,
) -> (egui::Response, f32) {
    let target = egui::Rect::from_center_size(
        pos2(right - 14.0, cy),
        vec2(28.0, crate::theme::tok::CONTROL_H),
    );
    let r = ui
        .interact(target, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let face = egui::Rect::from_center_size(target.center(), vec2(24.0, 24.0));
    let lit = r.hovered() || crate::theme::shows_focus(&r);
    let pal = crate::theme::pal(ui.ctx());
    if lit {
        painter.rect_filled(
            face,
            CornerRadius::same(crate::theme::tok::R_BADGE),
            pal.hover,
        );
    }
    crate::icons::paint_at(
        painter,
        icon,
        face.center(),
        16.0,
        if lit { hover_color } else { color },
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    crate::theme::focus_ring(painter, &r, face, crate::theme::tok::R_BADGE);
    (r, target.left())
}

impl ShelfApp {
    fn matching(&self, c: &Clip, query: &str) -> bool {
        self.history.filter.matches(c) && self.query_match_in(c, query, true)
    }

    /// Does the item match the search text? (Private items match only by kind, secrets by name.)
    pub(crate) fn query_match(&self, c: &Clip, query: &str) -> bool {
        self.query_match_in(c, query, false)
    }

    /// [`Self::query_match`]; `kept_hits`: the History list's kept hits (see
    /// [`crate::text_index::HitsCache`]) may answer for the text, which only the list's own
    /// frame, that made them for this history, may ask.
    fn query_match_in(&self, c: &Clip, query: &str, kept_hits: bool) -> bool {
        if query.is_empty() {
            return true;
        }
        let q = self.queries.get(query);
        let m = |hay: &str| q.matches(hay);
        let ql = query.to_lowercase();
        // A pin is also found by the title the person gave it (#228).
        if c.pin_title().is_some_and(m) {
            return true;
        }
        match (&c.data, c.sensitive) {
            // Private items can only be found by their kind, never by their content.
            (ClipData::Text(_), Some(k)) => m(k.label()),
            (ClipData::Text(t), None) => {
                // Worked out once for a long history (`HitsCache`), else tested here.
                let found = match kept_hits
                    .then(|| self.history.hits.borrow())
                    .as_ref()
                    .and_then(|h| h.for_query(query, self.queries.mode))
                {
                    Some(hits) => hits.contains(&c.id),
                    None => m(t),
                };
                found
                    || c.lang.is_some_and(|l| {
                        l.name().to_lowercase() == ql || l.tag() == ql || ql == "code"
                    })
            }
            (ClipData::Image { .. }, _) => {
                c.display_name().is_some_and(|n| m(&n))
                    || "image picture screenshot".contains(ql.as_str())
                    // The text read from the picture, line by line (#227).
                    || c.picture_text()
                        .is_some_and(|t| crate::ocr::matching_line(t, &q).is_some())
            }
            // Copied files are found by any part of a path (a name, a folder, an extension),
            // and by their kind (#221). Only the stored text is searched: no file is opened.
            (ClipData::Files { paths }, _) => {
                paths.iter().any(|p| m(p)) || "file files copied".contains(ql.as_str())
            }
            // Secrets are found by their name, never by their value.
            (ClipData::Secret { secret_id }, _) => {
                self.secrets.names.get(secret_id).is_some_and(|n| m(n))
                    || "secret".contains(ql.as_str())
            }
        }
    }

    /// Choosing an item while holding a modifier key (Settings → Shortcuts). Returns true if handled.
    pub(crate) fn modified_use(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        alt: bool,
        shift: bool,
    ) -> bool {
        let (alt_on, shift_on) = {
            let s = self.store.lock_or_recover();
            (s.settings.alt_deletes, s.settings.shift_paste_deletes)
        };
        if alt && alt_on {
            self.delete_clip(ctx, id);
            self.history.selected = None;
            return true;
        }
        if shift && shift_on {
            // Through `pick`, like every other use (it only pretends in practice mode).
            self.history.then_delete = true;
            self.pick(ctx, crate::app::Pick::Clip(id), How::Paste);
            self.delete_clip(ctx, id);
            self.history.selected = None;
            return true;
        }
        false
    }

    fn history_keys(&mut self, ctx: &egui::Context) {
        // Another text field (a picture's Name) keeps the keys: Enter there only ends the
        // editing, never uses the item, and ⌥⏎ never deletes it (#182). Esc only ends the
        // editing too, never clears the search or hides the window (#184). ⌘F still goes to
        // search.
        if crate::keys::other_text_focused(ctx, Some(history_search_id())) {
            crate::keys::take_find(ctx, history_search_id(), &self.history.search);
            crate::keymap::take(ctx, "list.escape");
            return;
        }
        let mut use_sel = None;
        // Code: ⇧⌘F formats (taken before ⌘F, which would also match), ⌘E code on / off; ⇧⌘E
        // (taken before ⌘E) edits the text (#228), F2 goes to the title of a pin.
        let (k_edit, k_format, k_code, k_title) = {
            use crate::keymap::take;
            (
                take(ctx, "history.edit"),
                take(ctx, "history.format"),
                take(ctx, "history.code"),
                take(ctx, "history.title"),
            )
        };
        if let Some(id) = self.history.selected {
            if k_format {
                self.format_clip(ctx, id);
            }
            if k_code {
                self.toggle_code(ctx, id);
            }
            if k_edit && !self.history.picks.is_multi() {
                self.open_edit_text(ctx, id);
            }
            if k_title && !self.history.picks.is_multi() {
                self.focus_title(ctx, id);
            }
        }
        // Delete and ⌘⌫ are left to the search box while there is text in it (or to any other
        // text field being edited), so fixing a typo never deletes an item.
        let del = take_delete_keys(ctx, history_search_id(), &self.history.search);
        let enter_ok = crate::keys::enter_for_list(ctx);
        // Shortcuts (while choosing): hold Alt/Option to delete, Shift to paste and delete. Taken before the plain
        // Enter, which egui would match too (it ignores extra ⌥ and ⇧), and only while the
        // setting is on, so that otherwise ⌥⏎ and ⇧⏎ still use the item as before.
        let (alt_on, shift_on) = {
            let s = self.store.lock_or_recover();
            (s.settings.alt_deletes, s.settings.shift_paste_deletes)
        };
        let flags = clipcraft_keymap::State {
            alt_deletes: alt_on,
            shift_paste_deletes: shift_on,
            ..crate::keymap::state(false)
        };
        let (alt_enter, shift_enter, plain_enter) = ctx.input_mut(|i| {
            use crate::keymap::take_with;
            (
                enter_ok && take_with(i, "history.delete_choosing", &flags, None),
                enter_ok && take_with(i, "history.paste_delete", &flags, None),
                // ⇧⏎: use the item as plain text (#220), unless the setting gave the key to
                // "Paste and delete".
                enter_ok && take_with(i, "history.paste_plain", &flags, None),
            )
        });
        crate::keys::take_find(ctx, history_search_id(), &self.history.search);
        // The pick keys (⇧↑↓ range, ⌘↑↓ move, ⇧Space toggle), before the plain arrows: egui
        // would match ↑ with ⇧ held too (#223).
        let pk = crate::keys::take_pick_keys(
            ctx,
            Some((history_search_id(), self.history.search.as_str())),
        );
        // A pinned row being dragged keeps Esc: it cancels the drag (#228).
        let dragging = self.history.dnd.dragging();
        // ⌃N ⌃P on a Mac and j k with "Vim keys in lists" move like ↑ ↓ (#231).
        let nav = crate::keys::take_nav_keys(
            ctx,
            crate::keys::Nav {
                vim: self.store.lock_or_recover().settings.vim_keys,
                field_hidden: false,
            },
            &self.history.search,
        );
        let (up, down) = (nav.up, nav.down);
        let (enter, pin, esc) = ctx.input_mut(|i| {
            use crate::keymap::take_in;
            (
                enter_ok && take_in(i, "list.use", false),
                take_in(i, "history.pin", false),
                !dragging && take_in(i, "list.escape", false),
            )
        });
        // More actions on the selected item: ⇧⌘S snippet, ⌘S secrets, ⌘T temporary, ⌘I show,
        // ⌘O open a secret, ⌘⏎ copy only.
        // ⇧⌘O, before ⌘O below: paste the picked items one by one (#257).
        let k_queue = crate::queue::take_queue_key(ctx);
        let k_link = crate::keys::take_link_key(ctx);
        let k_color = crate::keys::take_color_key(ctx);
        let k_files = crate::files_ui::take_files_key(ctx);
        let (k_snip, k_secret, k_temp, k_show, k_open, k_copy) = ctx.input_mut(|i| {
            use crate::keymap::take_in;
            (
                take_in(i, "history.to_snippets", false),
                take_in(i, "history.to_secrets", false),
                take_in(i, "history.temporary", false),
                take_in(i, "history.show", false),
                take_in(i, "history.open_secrets", false),
                take_in(i, "list.copy_only", false),
            )
        });
        let multi = self.history.picks.is_multi();
        let acting = crate::history_pick::acting_ids(
            &self.history.picks,
            &self.history.visible,
            self.history.selected,
        );
        if k_queue {
            let ids = if multi {
                self.history.picks.ids().to_vec()
            } else {
                Vec::new()
            };
            self.start_queue(ctx, &ids);
        }
        // ⌥↑ ⌥↓ move the selected pin, or the picked ones, one place (#228).
        if pk.reorder_up || pk.reorder_down {
            let to = if pk.reorder_up {
                crate::reorder::MoveTo::Up
            } else {
                crate::reorder::MoveTo::Down
            };
            self.move_pins_by_key(ctx, &acting, to);
        }
        if multi {
            // Several items picked: the keys that make sense for all of them act on all of them;
            // the ones about a single item's content (Secrets, show, open, code, links) wait.
            if k_snip {
                let folder = self.snippets.sel_folder;
                self.add_clips_to_folder(ctx, &acting, folder);
            }
            if k_temp {
                let done = self.temporary_clips(&acting);
                self.say_temporary(ctx, done);
            }
        } else if let Some(id) = self.history.selected {
            let secret = self
                .store
                .lock_or_recover()
                .clips
                .iter()
                .find(|c| c.id == id)
                .and_then(super::store::Clip::secret_id);
            if k_snip {
                self.save_clip_as_snippet(ctx, id);
            }
            if k_secret && secret.is_none() {
                self.save_clip_to_secrets(id);
            }
            if k_temp {
                self.toggle_temporary(id);
            }
            if k_show {
                match secret {
                    Some(sid) => self.toggle_secret_shown(ctx, sid),
                    None => self.toggle_reveal(ctx, id),
                }
            }
            if k_open && let Some(sid) = secret {
                self.tab = Tab::Secrets;
                self.secrets.selected = Some(sid);
            }
            if k_copy {
                self.pick(ctx, Pick::Clip(id), How::CopyOnly);
            }
            if let Some(act) = k_link {
                self.use_link(ctx, id, act);
            }
            if let Some(fmt) = k_color {
                self.use_color(ctx, id, fmt, false);
            }
            if let Some(act) = k_files {
                // ⇧⌘C is one key for two kinds: "Copy text" on a picture (#227), "Copy path" on
                // a Files item (#221). It is taken once (above) and goes by the item's kind.
                let is_picture = self
                    .store
                    .lock_or_recover()
                    .clips
                    .iter()
                    .any(|c| c.id == id && c.is_image());
                if is_picture && matches!(act, crate::files_ui::FileAction::CopyPath) {
                    self.copy_picture_text(ctx, id);
                } else {
                    self.use_files(ctx, id, act);
                }
            }
        }
        // ⌘Enter on several: copy them joined.
        let mut use_many = if k_copy && multi {
            Some(How::CopyOnly)
        } else {
            None
        };
        if let Some(id) = self.history.selected
            && (alt_enter || shift_enter)
            && self.modified_use(ctx, id, alt_enter, shift_enter)
        {
            return;
        }
        let moved = up || down || pk.range_up || pk.range_down || pk.step_up || pk.step_down;
        if moved {
            self.shell.scroll_to_sel = true;
            if ctx.memory(|m| m.has_focus(history_search_id())) {
                crate::keys::keep_focus(ctx); // typing goes on in the search box
            }
        }
        let cursor = self.history.selected;
        let pos = cursor.and_then(|s| self.history.visible.iter().position(|v| *v == s));
        if pk.range_up || pk.range_down {
            // ⇧↑ ⇧↓ grow or shrink the range from where it started.
            let delta = if pk.range_up { -1 } else { 1 };
            if let Some(to) = crate::keys::step(&self.history.visible, cursor, delta) {
                let visible = std::mem::take(&mut self.history.visible);
                self.history.picks.extend_to(to, &visible, cursor);
                self.history.visible = visible;
                self.select_clip(to);
                if let Some(only) = self.history.picks.settle() {
                    self.select_clip(only);
                }
            }
        } else if pk.step_up || pk.step_down {
            // ⌘↑ ⌘↓ move the focus and leave the picks (the row left is picked first).
            if let Some(c) = cursor {
                self.history.picks.seed(c);
            }
            let delta = if pk.step_up { -1 } else { 1 };
            if let Some(to) = crate::keys::step(&self.history.visible, cursor, delta) {
                self.select_clip(to);
            }
        } else {
            // A plain arrow moves and picks only that row.
            if down && !self.history.visible.is_empty() {
                let p = pos
                    .map(|p| (p + 1).min(self.history.visible.len() - 1))
                    .unwrap_or(0);
                self.select_clip(self.history.visible[p]);
            }
            if up && !self.history.visible.is_empty() {
                let p = pos.map(|p| p.saturating_sub(1)).unwrap_or(0);
                self.select_clip(self.history.visible[p]);
            }
            if (up || down)
                && let Some(c) = self.history.selected
            {
                self.history.picks.collapse(c);
            }
        }
        if pk.toggle
            && let Some(c) = self.history.selected
        {
            self.history.picks.toggle(c, Some(c));
        }
        if enter || plain_enter {
            if multi {
                // Several items are joined as text: there is no formatting to choose.
                use_many = Some(How::Use);
            } else {
                use_sel = self.history.selected;
            }
        }
        for (n, id) in crate::keys::QUICK.iter().enumerate() {
            if crate::keymap::take(ctx, id) {
                use_sel = self.history.visible.get(n).copied();
                use_many = None;
                if let Some(id) = use_sel {
                    self.history.picks.collapse(id);
                }
            }
        }
        if let Some(how) = use_many {
            let order = self.history.picks.ids().to_vec();
            self.use_clips_joined(ctx, &order, how);
        } else if let Some(id) = use_sel {
            let fmt = if plain_enter && !enter {
                crate::app::Format::Plain
            } else {
                crate::app::Format::Default
            };
            self.pick_as(ctx, Pick::Clip(id), How::Use, fmt);
        }
        if del && multi {
            // Delete takes every picked item, with one Undo; the next row after them is selected.
            let gone = acting.clone();
            let next = crate::history_pick::next_after_delete(&self.history.visible, &gone);
            self.delete_clips(ctx, &gone);
            self.history.selected = next;
        } else if del && let Some(id) = self.history.selected {
            let next = pos.and_then(|p| {
                self.history
                    .visible
                    .get(p + 1)
                    .or_else(|| p.checked_sub(1).and_then(|q| self.history.visible.get(q)))
                    .copied()
            });
            self.delete_clip(ctx, id);
            self.history.selected = next;
        }
        if pin && multi {
            self.pin_clips(&acting);
        } else if pin && let Some(id) = self.history.selected {
            self.toggle_pin(id);
        }
        if esc {
            if self.history.picks.is_multi() {
                // Esc puts the picks away first; the next one does what it did before (#223).
                self.history.picks.clear();
            } else if !self.history.search.is_empty() {
                self.history.search.clear();
            } else if self.tours.active() {
                // Esc leaves a tour instead of hiding the window (tours spec §6.1).
                self.leave_tour(ctx);
            } else if self.screenshot.is_none() {
                self.hide_window(ctx);
            }
        }
    }

    pub(crate) fn history_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let search_before = self.history.search.clone();
        self.history_tab_inner(ui, ctx);
        // However the search changed this frame (typing, ✕, Esc), a tour step sees it (§3.5).
        if self.history.search != search_before {
            self.tours.observe(crate::tours::TourEvent::SearchTyped {
                len: self.history.search.chars().count(),
            });
        }
    }

    fn history_tab_inner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.poll_picture_text(ctx);
        // A dialog over History keeps its keys: Enter on the welcome sheet is its primary
        // ("Show me around" or "Start using ClipCraft"), never the selected item behind it.
        // What the picks look like to a screen reader: "3 selected" when they change. Told before
        // this frame's keys, so what an action says (a delete) comes after and is the last word.
        if self.history.picks.ids() != self.history.announced.as_slice() {
            let now = self.history.picks.ids().to_vec();
            crate::widgets::announce(
                ctx,
                if now.len() >= 2 {
                    crate::i18n::tf("{} selected", &[&now.len()])
                } else if self.history.announced.len() >= 2 {
                    crate::i18n::t("Selection cleared").to_string()
                } else {
                    String::new()
                },
            );
            self.history.announced = now;
        }
        if !self.dialog_open() {
            self.history_keys(ctx);
        }
        let (clips, settings, paused, version, index) = {
            let s = self.store.lock_or_recover();
            self.secrets.names = s.secrets.iter().map(|x| (x.id, x.name.clone())).collect();
            self.secrets.names.extend(s.linked_snippet_titles());
            let sort = s.settings.sort_by;
            let kept = self
                .history
                .snapshot
                .as_ref()
                .filter(|(v, o, _)| *v == s.version && *o == sort)
                .map(|(_, _, c)| c.clone());
            let clips = kept.unwrap_or_else(|| {
                let all =
                    std::sync::Arc::new(s.ordered().into_iter().cloned().collect::<Vec<Clip>>());
                self.history.snapshot = Some((s.version, sort, all.clone()));
                all
            });
            (
                clips,
                s.settings.clone(),
                s.paused,
                s.version,
                s.text_index.clone(),
            )
        };
        if let Some(sel) = self.history.selected
            && !clips.iter().any(|c| c.id == sel)
        {
            self.history.selected = None;
        }
        // What the list shows, pinned items first (as `visible`, which the keys walk).
        let query = self.history.search.trim().to_string();
        self.history.hits.borrow_mut().refresh(
            index.as_deref(),
            &clips,
            version,
            &query,
            self.queries.mode,
        );
        let shown: Vec<&Clip> = clips.iter().filter(|c| self.matching(c, &query)).collect();
        let pinned: Vec<&Clip> = shown.iter().copied().filter(|c| c.pinned).collect();
        let rest: Vec<&Clip> = shown.iter().copied().filter(|c| !c.pinned).collect();
        // Settings can fold the pinned items into one line, "Pinned (7) ▸" (#228). Not while
        // searching or on a filter: then what matches is what is shown.
        let fold_pins = settings.collapse_pins
            && query.is_empty()
            && self.history.filter == Filter::All
            && !pinned.is_empty();
        let pins_hidden = fold_pins && !self.history.pins_open;
        let mut order: Vec<u64> = if pins_hidden {
            Vec::new()
        } else {
            pinned.iter().map(|c| c.id).collect()
        };
        order.extend(rest.iter().map(|c| c.id));
        self.history.visible = order;
        // The picks are what is shown: an item that left the list (deleted, filtered out by the
        // search or a filter) is no longer picked.
        let visible = std::mem::take(&mut self.history.visible);
        self.history.picks.prune(&visible);
        self.history.visible = visible;
        if self.history.selected.is_none() {
            self.history.selected = rest
                .first()
                .or(pinned.first().filter(|_| !pins_hidden))
                .map(|c| c.id);
        }

        // The detail panel's place first (panels go before the list), its content after the
        // list, so Tab goes sidebar → search → rows → detail actions (spec §7.1, `12-02`). It is
        // hidden while the list is empty (spec §4.15).
        let detail = (!shown.is_empty()).then(|| crate::detail::reserve(ui, "preview"));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 16,
                        right: 16,
                        top: 16,
                        bottom: 0,
                    }),
            )
            .show(ui, |ui| {
                // Toasts sit at the bottom centre of this column (spec §4.13).
                self.shell.toast_column = Some(ui.max_rect());
                // What a screen reader is told: "3 selected", "Moved to position 3 of 12".
                crate::widgets::live_region(ui);
                // Search (and in the narrow layout the filter button beside it: the sidebar's
                // filters are in the rail's way). The row is split by hand, the field first, so
                // Tab reaches it before the button, and the field can never widen the column.
                // With nothing copied yet there is nothing to search: one centred message only
                // (`01-09`).
                if clips.is_empty() {
                    self.history_banner(ui, ctx, paused);
                    self.history
                        .empty_state(ui, true, "", &settings.hotkey_history);
                    return;
                }
                let filter_w = if self.shell.rail {
                    self.filter_button_width(ui)
                } else {
                    0.0
                };
                let row = egui::Rect::from_min_size(
                    ui.cursor().min,
                    vec2(ui.available_width(), crate::theme::tok::CONTROL_H),
                );
                let field_w = row.width() - if filter_w > 0.0 { filter_w + 8.0 } else { 0.0 };
                let field_rect = egui::Rect::from_min_size(row.min, vec2(field_w, row.height()));
                let changed = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(field_rect), |ui| {
                        self.history.search_box(ui, field_w)
                    })
                    .inner;
                if changed {
                    self.history.selected = None;
                    // The list above was filtered with the text from before this key.
                    ctx.request_repaint();
                }
                if filter_w > 0.0 {
                    let r = egui::Rect::from_min_size(
                        egui::pos2(row.right() - filter_w, row.top()),
                        vec2(filter_w, row.height()),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(r)
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| self.filter_button(ui, filter_w),
                    );
                }
                ui.advance_cursor_after_rect(row);
                ui.add_space(8.0);
                self.history_banner(ui, ctx, paused);

                if shown.is_empty() {
                    self.history.empty_state(
                        ui,
                        clips.is_empty(),
                        &query,
                        &settings.hotkey_history,
                    );
                    return;
                }

                let mut clicked: Option<(u64, Option<How>)> = None;
                let shown_pins = if pins_hidden { 0 } else { pinned.len() };
                let view = if fold_pins {
                    PinsView::Line {
                        open: !pins_hidden,
                        total: pinned.len(),
                    }
                } else {
                    PinsView::Top
                };
                let rows = history_rows_with(&self.history.visible, shown_pins, view);
                // Same order as `visible` (pinned, then the rest), so row number n is
                // `ordered[n - 1]`: no search per row, even with a 10,000-item history.
                let ordered: Vec<&Clip> = pinned
                    .iter()
                    .take(shown_pins)
                    .chain(rest.iter())
                    .copied()
                    .collect();
                let pin_ids: Vec<u64> = pinned.iter().take(shown_pins).map(|c| c.id).collect();
                let mut pin_move: Option<(Vec<u64>, crate::reorder::MoveTo)> = None;
                let mut toggle_pins = false;
                self.history.row_rects.clear();
                // One continuous list: every item the arrow keys can reach is in it, but only
                // the rows in view are laid out (#65). (Folders of "Items per folder" are for the
                // menu-bar/tray menu only.)
                let density = crate::theme::density(ctx);
                let heights: Vec<f32> = rows
                    .iter()
                    .map(|r| list_row_height(*r, false, density))
                    .collect();
                let reveal = if std::mem::take(&mut self.shell.scroll_to_sel) {
                    self.history.selected.and_then(|sel| {
                        rows.iter()
                            .position(|r| matches!(r, ListRow::Item { id, .. } if *id == sel))
                    })
                } else {
                    None
                };
                crate::tour_ui::register_rect(
                    ui,
                    crate::tour_ui::Anchor::HistoryList,
                    ui.available_rect_before_wrap(),
                );
                virtual_list_then(ui, "history-list", &heights, reveal, |ui, i| {
                    let Some(i) = i else {
                        // After the last row: a pinned row being dragged (#228).
                        if let Some(cmd) = self.pin_drag_step(ui, &pin_ids) {
                            pin_move = Some(cmd);
                        }
                        return;
                    };
                    match rows[i] {
                        // One section: no header (spec §4.4).
                        ListRow::Pinned(_) => {
                            crate::widgets::section_header(ui, "Pinned");
                        }
                        ListRow::PinsToggle(n, open) => {
                            let label = crate::i18n::tf("Pinned ({})", &[&n]);
                            let openness = if open { 1.0 } else { 0.0 };
                            if crate::widgets::disclosure_header(ui, &label, openness).clicked() {
                                toggle_pins = true;
                            }
                        }
                        ListRow::Recent(_) => {
                            ui.add_space(RECENT_SPACE);
                            crate::widgets::section_header(ui, "Recent");
                        }
                        ListRow::Item { id, num } => {
                            let Some(c) = ordered.get(num - 1).copied().filter(|c| c.id == id)
                            else {
                                return;
                            };
                            if let Some(a) = self.row(ui, ctx, c, num, &settings) {
                                clicked = Some(a);
                            }
                        }
                    }
                });
                if toggle_pins {
                    self.history.pins_open = !self.history.pins_open;
                }
                if let Some((ids, to)) = pin_move
                    && self.reorder_pins(ctx, &ids, to)
                {
                    self.shell.scroll_to_sel = true;
                }
                if let Some((id, how)) = clicked {
                    let m = ctx.input(|i| i.modifiers);
                    let before = self.history.selected;
                    let in_multi = self.history.picks.is_multi() && self.history.picks.contains(id);
                    self.select_clip(id);
                    let click = how.is_none();
                    let use_it = how == Some(How::Use);
                    // Alt-click deletes and Shift-double-click pastes and deletes (when on);
                    // the right-click menu does just what it says.
                    if ((m.alt && click) || (m.shift && use_it))
                        && self.modified_use(ctx, id, m.alt && click, m.shift && use_it)
                    {
                        return;
                    }
                    if click || (use_it && (m.shift || m.command)) {
                        // Shift-click a range, ⌘-click (Ctrl-click) one more or one less, a plain
                        // click only this one (#223); as on the Snippets screen. A double-click
                        // with one of them held is the second click of that, not a use.
                        let visible = std::mem::take(&mut self.history.visible);
                        if m.shift {
                            self.history.picks.extend_to(id, &visible, before);
                        } else if m.command {
                            self.history.picks.toggle(id, before);
                        } else {
                            self.history.picks.collapse(id);
                        }
                        self.history.visible = visible;
                        if let Some(only) = self.history.picks.settle() {
                            self.select_clip(only);
                        }
                    } else if let Some(how) = how {
                        if in_multi {
                            let order = self.history.picks.ids().to_vec();
                            self.use_clips_joined(ctx, &order, how);
                        } else {
                            self.history.picks.collapse(id);
                            self.pick(ctx, Pick::Clip(id), how);
                        }
                    }
                }
            });

        if let Some(rect) = detail {
            let sel = self
                .history
                .selected
                .and_then(|id| clips.iter().find(|c| c.id == id).cloned());
            crate::detail::contents(ui, rect, "preview", |ui| {
                if self.history.picks.is_multi() {
                    // Several items picked: the panel is about all of them (#223).
                    self.history_multi_panel(ui, ctx, &clips, &settings);
                    return;
                }
                match sel {
                    Some(c) => self.history_detail(ui, ctx, &c, &settings),
                    None => {
                        let pal = crate::theme::pal(ctx);
                        ui.add_space(24.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(crate::i18n::t("Pick an item to see it here."))
                                    .color(pal.text_tertiary),
                            )
                        });
                    }
                }
            });
        }
    }

    /// At most one banner under the search field (spec §4.14), the most pressing first: the
    /// history can't be saved (history.db unreadable or from a newer ClipCraft, with "Start
    /// fresh…"), pasting blocked by macOS (with "Fix…", which opens the steps and both buttons
    /// in place), saving paused (Resume), global shortcuts unavailable, the tray icon couldn't
    /// be created.
    fn history_banner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, paused: bool) {
        use crate::icons::Icon;
        use crate::widgets::{BannerKind, banner};
        let t = crate::i18n::t;
        // About the real files, also in practice mode (where Start fresh… is not offered).
        let stuck = {
            let s = self.real_store().lock_or_recover();
            s.history_can_be_set_aside()
                .then_some(s.newer_history.is_some())
        };
        let start_fresh = (!self.practising()).then_some("Start fresh…");
        let shown = if let Some(newer) = stuck {
            let text = if newer {
                t("From a newer ClipCraft.")
            } else {
                t("Couldn't read the history.")
            };
            // "What happened?": the tour about it, whenever the banner shows (tours spec §3.6).
            let tour = self.unreadable_offer();
            let b = crate::widgets::banner_with(
                ui,
                BannerKind::Danger,
                Icon::Warning,
                text,
                start_fresh,
                tour.map(|_| t("What happened?")),
                None,
            );
            // The `start-fresh` tour points at the banner, and at Start fresh… (never pressing it).
            let _ = crate::tour_ui::TourAnchor::tour_anchor(
                b.response.clone(),
                crate::tour_ui::Anchor::Banner,
            );
            if let Some(r) = b.action_button.clone() {
                let _ = crate::tour_ui::TourAnchor::tour_anchor(
                    r,
                    crate::tour_ui::Anchor::BannerAction,
                );
            }
            if b.action {
                self.ask_set_history_aside();
            }
            if let Some(tour) = tour.filter(|_| b.link) {
                self.start_tour(ctx, tour, None);
            }
            true
        } else if self.clipboard.paste_blocked && !platform::can_paste() {
            let text = t("macOS is blocking paste. Items are copied; press ⌘V yourself.");
            // Check pictures only: CLIPCRAFT_PASTE_BLOCKED=open shows the banner opened by "Fix…".
            if self.screenshot.is_some()
                && self.shot.frames < 2
                && crate::hooks::var("CLIPCRAFT_PASTE_BLOCKED").as_deref() == Some("open")
            {
                ui.data_mut(|d| d.insert_temp(ui.scope_id().with(("banner", text)), true));
            }
            let mut steps = |ui: &mut egui::Ui| crate::views::paste_permission_row(ui);
            banner(
                ui,
                BannerKind::Warning,
                Icon::Warning,
                text,
                Some("Fix…"),
                Some(&mut steps),
            );
            true
        } else if paused {
            if banner(
                ui,
                BannerKind::Warning,
                Icon::Pause,
                t("Paused. New copies aren't saved."),
                Some("Resume"),
                None,
            )
            .action
            {
                self.toggle_saving(ctx, true);
            }
            true
        } else if let Some(e) = self.hotkeys.error.clone() {
            // No shortcut works at all, or some could not be set: the first problem, and where
            // to fix it.
            let text = if self.hotkeys.global.is_none() {
                t("Global shortcuts are unavailable").to_string()
            } else {
                e.lines().next().unwrap_or_default().to_string()
            };
            if banner(
                ui,
                BannerKind::Warning,
                Icon::Keyboard,
                &text,
                Some("Fix…"),
                None,
            )
            .action
            {
                self.tab = Tab::Settings;
                self.settings.section = crate::settings_ui::Section::Shortcuts;
            }
            true
        } else if let Some(e) = self.window.tray_error.clone() {
            if banner(
                ui,
                BannerKind::Warning,
                Icon::Menubar,
                &e,
                Some("Fix…"),
                None,
            )
            .action
            {
                self.tab = Tab::Settings;
                self.settings.section = crate::settings_ui::Section::Menu;
            }
            true
        } else {
            false
        };
        if shown {
            ui.add_space(8.0);
        }
    }

    /// One History row (`widgets::list_row`, spec §4.3), with a picture's thumbnail or a colour's
    /// swatch in its tile, the copy flash, and the pin and bin buttons while the pointer or Tab is
    /// on it. Returns the id and how to use it when clicked (None: just select it).
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        c: &Clip,
        num: usize,
        st: &store::Settings,
    ) -> Option<(u64, Option<How>)> {
        use crate::detail::Tile;
        use crate::icons::Icon;
        use crate::theme::{self as th, alpha};
        use crate::widgets::{RowSpec, TileKind};
        let pal = th::pal(ctx);
        let id = egui::Id::unique(("row", c.id));
        // (`virtual_list` scrolls the selected row into view, drawn or not.)
        // With picks, the picked rows are the selected ones and the focus row is only outlined;
        // without, the focus row is the selected one (#223).
        let cursor = self.history.selected == Some(c.id);
        let any_picked = !self.history.picks.ids().is_empty();
        let selected = if any_picked {
            self.history.picks.contains(c.id)
        } else {
            cursor
        };
        let outlined = cursor && !selected;
        let rank = self
            .history
            .picks
            .is_multi()
            .then(|| self.history.picks.rank(c.id))
            .flatten()
            .map(|r| (r, self.history.picks.len()));
        let h = item_height(c.is_image(), th::density(ctx));
        let rect = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
        // The whole row counts, also while the pointer is on its pin or bin button; from the
        // keyboard (Tab) they show while the row or one of them has the focus (#41).
        let row_id = ui.next_auto_id();
        let over = ui.rect_contains_pointer(rect) && ctx.dragged_id().is_none();
        let keyboard = ctx.memory(|m| {
            [row_id, id.with("pin"), id.with("bin")]
                .iter()
                .any(|i| m.has_focus(*i))
        });
        let buttons = over || keyboard;

        let revealed = self.history.reveal.contains_key(&c.id);
        let shown = crate::views::row_text(c, st, revealed, &self.secrets.names);
        // A picture found by the text in it shows the line that matched (#227).
        let found = self.picture_match_line(c);
        let after = format!("{}{}{}", shown.tail, found, shown.after);
        let spoken = crate::views::spoken_title(c, st, revealed, &self.secrets.names);
        let tile = match &c.data {
            ClipData::Image { .. } => Tile::Icon(Icon::Image, TileKind::Neutral),
            ClipData::Secret { .. } => Tile::Icon(Icon::Lock, TileKind::Secret),
            ClipData::Files { .. } => Tile::Icon(Icon::File, TileKind::Neutral),
            ClipData::Text(_) => crate::detail::text_tile(c, st),
        };
        let (icon, tile_kind) = match tile {
            Tile::Icon(i, k) => (i, k),
            _ => (Icon::Palette, TileKind::Neutral),
        };
        // Pasted from a snippet that still exists (#373): its icon and the word, then its name
        // as the title; never colour alone.
        let from_snippet = crate::views::snippet_title(c, &self.secrets.names).is_some();
        let (icon, tile_kind) = if from_snippet && c.text().is_some() {
            (Icon::Snippet, TileKind::Neutral)
        } else {
            (icon, tile_kind)
        };
        let time = match c.expires_at {
            Some(exp) => crate::views::time_left(exp.saturating_sub(now_secs())),
            None => crate::views::short_ago(c.created),
        };
        let badge = match (c.lang, c.sensitive) {
            _ if from_snippet => Some(crate::i18n::t("Snippet")),
            (Some(lang), None) => Some(lang.tag()),
            // Kept formatting (#220); a code language's tag has the place before it.
            (None, None) if c.is_formatted() => Some(crate::i18n::t("Formatted")),
            _ => None,
        };
        // Practice mode's sample items say so (docs/specs/tours.md §5.6).
        let sample = self.is_sample(c.id);
        let badge = if sample {
            Some(crate::i18n::t("Sample"))
        } else {
            badge
        };
        let spoken = if sample {
            crate::i18n::tf("{}, sample", &[&spoken])
        } else {
            spoken
        };
        let spoken = if from_snippet {
            crate::i18n::tf("{}, snippet", &[&spoken])
        } else {
            spoken
        };
        let spoken = if c.is_formatted() && c.sensitive.is_none() {
            crate::i18n::tf("{}, formatted", &[&spoken])
        } else {
            spoken
        };
        let spec = RowSpec {
            index: st.show_numbers.then_some(num),
            icon,
            tile: tile_kind,
            title: &shown.title,
            // Secrets: the name, then dots. The value is never shown in the list.
            masked: c.secret_id().is_some(),
            quiet: crate::widgets::Quiet {
                before: &shown.before,
                after: &after,
            },
            badge,
            // The pin and time slots make room for the row's buttons.
            pinned: c.pinned && !buttons,
            time: (!buttons).then_some(time.as_str()),
            temporary: c.expires_at.is_some(),
            selected,
            pick: rank.map(|(n, _)| n),
            source_icon: self.media.source_icon(ctx, st.popup_app_icons, c),
            // A picture or a swatch is painted over the tile below, then the marks.
            marks_after_fill: c.is_image() || matches!(tile, Tile::Swatch(_)),
        };
        let spoken = match rank {
            Some((n, of)) => crate::i18n::tf("{}, {} of {} selected", &[&spoken, &n, &of]),
            None => spoken,
        };
        // A pinned row can also be dragged to another place among the pins (#228).
        let row_resp = if c.pinned {
            crate::widgets::list_row_named_dragging(ui, &spec, &spoken)
        } else {
            crate::widgets::list_row_named(ui, &spec, &spoken)
        };
        let resp = crate::tour_ui::TourAnchor::tour_anchor(
            row_resp,
            crate::tour_ui::Anchor::HistoryRow(c.id),
        );
        ui.add_space(ROW_GAP);
        let rect = resp.rect;
        let can_move = c.pinned && self.can_reorder_pins();
        if c.pinned {
            self.history.row_rects.push((c.id, rect));
            // A press that may turn into a drag (not with Shift or ⌘ held: those pick rows).
            self.history.dnd.note_press(ctx, &resp, c.id);
        }
        let dragging = self.history.dnd.dragging();
        let painter = ui.painter_at(rect);
        if dragging
            && self
                .history
                .dnd
                .drag
                .as_ref()
                .is_some_and(|d| d.ids.contains(&c.id))
        {
            // The row that is being dragged stays behind, faded.
            painter.rect_filled(
                rect,
                CornerRadius::same(th::control_radius()),
                alpha(pal.window, 150),
            );
        }
        let tile_rect = crate::widgets::row_tile_rect(rect);
        if c.is_image() {
            if let Some(tex) = self.media.texture(ctx, &self.store, c.id) {
                crate::detail::paint_tile(&painter, tile_rect, &Tile::Picture(&tex));
            }
        } else if let Tile::Swatch(col) = tile {
            crate::detail::paint_tile(&painter, tile_rect, &Tile::Swatch(col));
        }
        if outlined {
            // The focus row while others are picked: outlined, not filled.
            painter.rect_stroke(
                rect,
                CornerRadius::same(th::control_radius()),
                egui::Stroke::new(1.0, pal.accent_fill),
                egui::StrokeKind::Inside,
            );
        }
        if spec.marks_after_fill {
            crate::widgets::paint_row_marks(&painter, tile_rect, &spec);
        }
        if let Some(keys) = crate::keymap::quick(num) {
            th::paint_hint_in(ui, rect.shrink2(vec2(4.0, 6.0)), &keys);
        }
        // Copy flash: the row lights up and settles.
        if let Some((fid, t0)) = self.history.flash {
            let k = (ctx.input(|i| i.time) - t0) as f32 / 0.35;
            if fid == c.id && k < 1.0 {
                painter.rect_filled(
                    rect,
                    CornerRadius::same(th::control_radius()),
                    alpha(pal.accent_fill, (60.0 * (1.0 - k)) as u8),
                );
                ctx.request_repaint();
            }
        }

        // Pin and bin: real buttons (#35) at the trailing end, over the pin and time slots.
        let mut delete = false;
        if buttons {
            let cy = rect.center().y;
            let rx = rect.right() - 4.0;
            let tip = if c.secret_id().is_some() {
                crate::i18n::t("Remove from history")
            } else {
                crate::i18n::t("Delete")
            };
            let pin_tip = if c.pinned {
                crate::i18n::t("Unpin")
            } else {
                crate::i18n::t("Pin")
            };
            let pin_color = if c.pinned {
                pal.accent_text
            } else {
                pal.text_tertiary
            };
            // Made in reading order (the pin, then the bin) so Tab goes row → pin → bin.
            let pin_right = rx - 28.0;
            let (pr, _) = row_icon_button(
                ui,
                &painter,
                id.with("pin"),
                pin_right,
                cy,
                Icon::Pin,
                pin_color,
                pal.text_primary,
                pin_tip,
            );
            let pr =
                crate::tour_ui::TourAnchor::tour_anchor(pr, crate::tour_ui::Anchor::RowPin(c.id));
            if pr.on_hover_text(pin_tip).clicked() {
                self.toggle_pin(c.id);
            }
            let (dr, _) = row_icon_button(
                ui,
                &painter,
                id.with("bin"),
                rx,
                cy,
                Icon::Trash,
                pal.text_tertiary,
                pal.danger,
                tip,
            );
            let dr =
                crate::tour_ui::TourAnchor::tour_anchor(dr, crate::tour_ui::Anchor::RowBin(c.id));
            if dr.on_hover_text(tip).clicked() {
                delete = true;
            }
        }

        crate::keys::note_row_focus(ctx, &resp);
        if resp.gained_focus() {
            self.select_clip(c.id);
        }

        // A pinned row shows its drag handle (⋮⋮) while the pointer is on it; dimmer, with its
        // reason on hover, where reordering is off. It doesn't change the row's layout.
        if c.pinned && (resp.hovered() || resp.has_focus()) && !dragging {
            let color = if can_move {
                pal.text_secondary
            } else {
                alpha(pal.text_tertiary, 110)
            };
            let cy = rect.center().y;
            for dy in [-4.0, 0.0, 4.0] {
                for dx in [-1.8, 1.8] {
                    painter.circle_filled(pos2(rect.left() + 12.0 + dx, cy + dy), 1.1, color);
                }
            }
            let hand = egui::Rect::from_min_size(rect.left_top(), vec2(18.0, rect.height()));
            if ui.rect_contains_pointer(hand) {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        if can_move {
            // A screen reader hears that the row can be moved, and how.
            ctx.accesskit_node_builder(resp.id, |n| {
                n.set_description(crate::i18n::tf(
                    "Can be moved: drag it, or press {} or {}",
                    &[
                        &crate::keymap::key_or_none("list.reorder_up"),
                        &crate::keymap::key_or_none("list.reorder_down"),
                    ],
                ));
            });
        }
        let mut out = None;
        // The click that ends a drag is not a click.
        if resp.clicked() && !dragging {
            out = Some((c.id, None));
        }
        if resp.double_clicked() && !dragging {
            out = Some((c.id, Some(How::Use)));
        }
        // Right-clicking a row that is not among the picks leaves them (the menu is about this
        // row); on one of several picked rows, the menu is about all of them.
        let in_multi = self.history.picks.is_multi() && self.history.picks.contains(c.id);
        if resp.secondary_clicked() && self.history.picks.is_multi() && !in_multi {
            self.history.picks.collapse(c.id);
            self.select_clip(c.id);
        }
        let acting = if in_multi {
            self.history.picks.in_list_order(&self.history.visible)
        } else {
            vec![c.id]
        };
        let all_pinned = in_multi && {
            let s = self.store.lock_or_recover();
            acting
                .iter()
                .filter_map(|id| s.clips.iter().find(|x| x.id == *id))
                .all(|x| x.pinned)
        };
        let pin_label = if (in_multi && all_pinned) || (!in_multi && c.pinned) {
            "Unpin"
        } else {
            "Pin"
        };
        let mut delete_many = false;
        let mut row_move = None;
        let mut edit_text = false;
        resp.context_menu(|ui| {
            if let Some(how) = use_menu(ui) {
                out = Some((c.id, Some(how)));
            }
            crate::widgets::menu_separator(ui);
            if crate::widgets::menu_item(
                ui,
                Some(Icon::Pin),
                pin_label,
                None,
                crate::widgets::MenuFlags::default(),
            )
            .clicked()
            {
                if in_multi {
                    self.pin_clips(&acting);
                } else {
                    self.toggle_pin(c.id);
                }
                ui.close();
            }
            if crate::widgets::menu_item(
                ui,
                Some(Icon::Trash),
                "Delete",
                None,
                crate::widgets::MenuFlags {
                    danger: true,
                    ..Default::default()
                },
            )
            .clicked()
            {
                if in_multi {
                    delete_many = true;
                } else {
                    delete = true;
                }
                ui.close();
            }
            // Edit the text of a text item; for pins also move them (#228).
            if !in_multi && c.text().is_some() && self.popup.open.is_none() {
                crate::widgets::menu_separator(ui);
                if crate::widgets::menu_item(
                    ui,
                    Some(Icon::Pencil),
                    "Edit text…",
                    crate::keymap::shown("history.edit").as_deref(),
                    crate::widgets::MenuFlags::default(),
                )
                .clicked()
                {
                    edit_text = true;
                    ui.close();
                }
            }
            if c.pinned {
                row_move = crate::reorder::order_menu(ui, can_move, crate::pins::REORDER_REASON);
            }
        });
        if edit_text {
            self.select_clip(c.id);
            self.open_edit_text(ctx, c.id);
        }
        if let Some(to) = row_move {
            let ids = if in_multi { acting.clone() } else { vec![c.id] };
            self.move_pins_by_key(ctx, &ids, to);
        }
        if delete_many {
            self.delete_clips(ctx, &acting);
            self.history.selected = None;
            out = None;
        } else if delete {
            self.delete_from_list(ctx, c.id);
            out = None;
        }
        out
    }

    /// Delete a History item (undo is offered); when it was selected, the next one is.
    /// (Same as ⌘⌫ on the selected item.)
    pub(crate) fn delete_from_list(&mut self, ctx: &egui::Context, id: u64) {
        if self.history.selected == Some(id) {
            let pos = self.history.visible.iter().position(|v| *v == id);
            self.history.selected = pos.and_then(|p| {
                self.history
                    .visible
                    .get(p + 1)
                    .or_else(|| p.checked_sub(1).and_then(|q| self.history.visible.get(q)))
                    .copied()
            });
        }
        self.delete_clip(ctx, id);
    }

    /// Make an item temporary (it deletes itself after the time in Settings), or keep it.
    pub(crate) fn toggle_temporary(&mut self, id: u64) {
        let mut s = self.store.lock_or_recover();
        let ttl = s.settings.sensitive_ttl_secs as u64;
        let mut event = None;
        if let Some(x) = s.clips.iter_mut().find(|x| x.id == id) {
            if x.secret_id().is_some() || x.is_image() || x.files().is_some() {
                return;
            }
            if x.sensitive.is_some() {
                x.sensitive = None;
                x.expires_at = None;
                event = Some(crate::tours::TourEvent::Kept(id));
            } else {
                x.sensitive = Some(Sensitive::Manual);
                x.set_pinned(false);
                x.expires_at = Some(now_secs() + ttl);
                event = Some(crate::tours::TourEvent::MadeTemporary(id));
            }
        }
        if matches!(event, Some(crate::tours::TourEvent::MadeTemporary(_))) {
            // Its row is deleted by the next save: its text mustn't stay in the log either.
            s.request_scrub(crate::db::Scrub::Checkpoint);
        }
        s.touch();
        drop(s);
        if let Some(e) = event {
            self.tours.observe(e);
        }
    }

    /// Open "Save to Secrets" for a text item, with a suggested name.
    pub(crate) fn save_clip_to_secrets(&mut self, id: u64) {
        if let Some((name, text)) = self.secret_draft(id) {
            self.secrets.open_dialog(Some(id), &name, &text);
        }
    }

    /// What "Save to Secrets" suggests for the text item `id`: a name (its kind for hidden
    /// text, else the start of its first line) and the value.
    pub(crate) fn secret_draft(&self, id: u64) -> Option<(String, String)> {
        let s = self.store.lock_or_recover();
        s.clips.iter().find(|c| c.id == id).and_then(|c| {
            c.text().map(|t| {
                let name = match c.sensitive {
                    Some(k) => crate::i18n::t(k.label()).to_string(),
                    None => t
                        .trim()
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(24)
                        .collect(),
                };
                (name, t.to_string())
            })
        })
    }

    /// Add a history item to the snippet folder that is selected (or the first one).
    pub(crate) fn save_clip_as_snippet(&mut self, ctx: &egui::Context, id: u64) {
        let folder = self.snippets.sel_folder;
        self.add_clip_to_folder(ctx, id, folder);
    }

    /// Add a history item (text or picture) to a snippet folder.
    pub(crate) fn add_clip_to_folder(
        &mut self,
        ctx: &egui::Context,
        clip_id: u64,
        folder: Option<u64>,
    ) {
        let added = {
            let mut s = self.store.lock_or_recover();
            s.add_snippet_from_clip(clip_id, folder)
                .and_then(|sid| s.snippet(sid).map(|(f, _)| (sid, f.id, f.name.clone())))
        };
        match added {
            Some((sid, fid, name)) => {
                self.tours.observe(crate::tours::TourEvent::SnippetCreated);
                self.snippets.sel_folder = Some(fid);
                self.snippets.all = false;
                self.snippets.sel_snippet = Some(sid);
                self.toasts
                    .success(ctx, crate::i18n::tf("Added to “{}”", &[&name]));
            }
            None => self.toasts.error(
                ctx,
                crate::i18n::t("This item can't be a snippet: only text and pictures can."),
                None,
            ),
        }
    }

    /// Show a text item as code (in the default or guessed language), or back as plain text.
    pub(crate) fn toggle_code(&mut self, ctx: &egui::Context, id: u64) {
        let found = {
            let s = self.store.lock_or_recover();
            s.clips
                .iter()
                .find(|c| c.id == id && c.sensitive.is_none())
                .and_then(|c| c.text().map(|t| (c.lang, s.code_lang_for(t))))
        };
        match found {
            Some((Some(_), _)) => self.set_clip_lang(ctx, id, None),
            Some((None, Some(lang))) => self.set_clip_lang(ctx, id, Some(lang)),
            Some((None, None)) => self.toasts.info(
                ctx,
                crate::i18n::t("Couldn't tell the language — choose one in “Show as code”"),
            ),
            None => {}
        }
    }

    /// Show a text item as code in `lang` (None: plain text again).
    pub(crate) fn set_clip_lang(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        lang: Option<crate::code::Lang>,
    ) {
        self.store.lock_or_recover().set_clip_lang(id, lang);
        if lang.is_some() {
            self.tours.observe(crate::tours::TourEvent::ShownAsCode(id));
        }
        match lang {
            Some(l) => self
                .toasts
                .success(ctx, crate::i18n::tf("Shown as {} code", &[&l.name()])),
            None => self.toasts.info(ctx, crate::i18n::t("Shown as plain text")),
        }
    }

    /// Guess the language of a text item and show it as code.
    pub(crate) fn detect_clip_lang(&mut self, ctx: &egui::Context, id: u64) {
        let guess = self
            .store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.text().and_then(crate::code::detect));
        match guess {
            Some(l) => self.set_clip_lang(ctx, id, Some(l)),
            None => self.toasts.info(
                ctx,
                crate::i18n::t("Couldn't tell the language — choose one in “Show as code”"),
            ),
        }
    }

    /// Run the standard formatter on a code item.
    pub(crate) fn format_clip(&mut self, ctx: &egui::Context, id: u64) {
        let (is_code, result) = {
            let mut s = self.store.lock_or_recover();
            let is_code = s.clips.iter().any(|c| c.id == id && c.lang.is_some());
            (is_code, s.format_clip(id))
        };
        // Formatted or already tidy: either way Format ran (the `detail` tour, step 4).
        if is_code && result.is_ok() {
            self.tours.observe(crate::tours::TourEvent::Formatted(id));
        }
        match (is_code, result) {
            (false, _) => self.toasts.info(
                ctx,
                crate::i18n::t("Turn it into code first (Show as code)"),
            ),
            (_, Ok(true)) => self.toasts.success(ctx, crate::i18n::t("Formatted")),
            (_, Ok(false)) => self.toasts.info(ctx, crate::i18n::t("Already tidy")),
            (_, Err(e)) => self.toasts.error(
                ctx,
                crate::i18n::t("Couldn't format it: the code may have a mistake."),
                Some(e.to_string()),
            ),
        }
    }

    pub(crate) fn toggle_pin(&mut self, id: u64) {
        let mut s = self.store.lock_or_recover();
        let mut pinned = None;
        if let Some(c) = s.clips.iter_mut().find(|c| c.id == id) {
            // Pinned items stay (private ones still never go to disk); a new pin has no place
            // yet, and an unpinned item forgets its place (#228).
            c.set_pinned(!c.pinned);
            pinned = Some(c.pinned);
        }
        s.touch();
        drop(s);
        match pinned {
            Some(true) => self.tours.observe(crate::tours::TourEvent::Pinned(id)),
            Some(false) => self.tours.observe(crate::tours::TourEvent::Unpinned(id)),
            None => {}
        }
    }

    /// The person chose `id` in the list (a click, the arrows, Tab): it is selected, and a tour
    /// step waiting for a selection sees it (§3.5). A tour's own setup selects directly.
    pub(crate) fn select_clip(&mut self, id: u64) {
        self.history.selected = Some(id);
        self.tours.observe(crate::tours::TourEvent::Selected(id));
    }

    /// Show or hide a hidden item's text (⌘I, Show / Hide); showing it is what a tour step
    /// waits for.
    pub(crate) fn toggle_reveal(&mut self, ctx: &egui::Context, id: u64) {
        if self.history.toggle_reveal(ctx, id) {
            self.tours.observe(crate::tours::TourEvent::Revealed(id));
        }
    }
}

impl HistoryState {
    /// Show or hide a hidden item's text in the preview.
    /// (Masked again after `REVEAL_SECS`.)
    /// Returns whether it is shown now.
    pub(crate) fn toggle_reveal(&mut self, ctx: &egui::Context, id: u64) -> bool {
        if self.reveal.remove(&id).is_none() {
            self.reveal.insert(id, ctx.input(|i| i.time));
            return true;
        }
        false
    }

    /// The History search field (spec §4.5): a search icon, "Search history", the quiet "⌘F" while
    /// it is empty and a ✕ that empties it while it has text. Returns whether the text changed.
    fn search_box(&mut self, ui: &mut egui::Ui, width: f32) -> bool {
        use crate::theme::{self as th, Step, Weight, tok};
        let pal = th::pal(ui.ctx());
        let id = history_search_id();
        let key = crate::keymap::shown("list.search").unwrap_or_default();
        let caption = th::font_at(ui.ctx(), Step::Caption, Weight::Regular);
        let mut cleared = false;
        let inner = crate::widgets::field_frame(&pal, false).show(ui, |ui| {
            ui.set_width(width - 16.0);
            ui.set_height(tok::CONTROL_H);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                crate::icons::show(ui, crate::icons::Icon::Search, 16.0, pal.text_tertiary);
                let trail = if self.search.is_empty() {
                    ui.painter()
                        .layout_no_wrap(key.clone(), caption.clone(), pal.text_tertiary)
                        .size()
                        .x
                        + 8.0
                } else {
                    24.0 + 8.0
                };
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .min_size(vec2(0.0, tok::CONTROL_H))
                        .align(egui::Align2::LEFT_CENTER)
                        .hint_text(crate::i18n::t("Search history"))
                        .desired_width((ui.available_width() - trail).max(40.0))
                        .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular)),
                );
                if self.search.is_empty() {
                    ui.label(
                        RichText::new(&key)
                            .font(caption.clone())
                            .color(pal.text_tertiary),
                    );
                } else {
                    // The end of the field is for the field itself: ✕ empties it.
                    let (rect, x) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                    let x = x
                        .on_hover_text(crate::i18n::t("Clear search"))
                        .named(crate::i18n::t("Clear search"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if x.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(tok::R_BADGE), pal.hover);
                    }
                    crate::icons::paint_at(
                        ui.painter(),
                        crate::icons::Icon::Close,
                        rect.center(),
                        14.0,
                        pal.text_secondary,
                    );
                    th::focus_ring(ui.painter(), &x, rect, tok::R_BADGE);
                    cleared = x.clicked();
                }
                r
            })
            .inner
        });
        let r = inner.inner;
        crate::tour_ui::register_rect(
            ui,
            crate::tour_ui::Anchor::HistorySearch,
            inner.response.rect,
        );
        th::paint_hint(ui.ctx(), inner.response.rect, &key);
        if th::shows_focus(&r) {
            th::paint_focus_ring(ui.painter(), inner.response.rect, th::control_radius());
        }
        if self.focus_search {
            r.request_focus();
            self.focus_search = false;
        }
        if cleared {
            self.search.clear();
            r.request_focus();
        }
        r.changed() || cleared
    }

    /// The History list with nothing to show (spec §4.15, `01-08`, `01-09`): one centred
    /// message with one action, and no detail panel.
    fn empty_state(&mut self, ui: &mut egui::Ui, nothing_copied: bool, query: &str, hotkey: &str) {
        use crate::i18n::{t, tf};
        use crate::icons::Icon;
        use crate::widgets::{Kind, button, empty_state};
        ui.add_space(((ui.available_height() - 180.0) / 2.0).max(24.0));
        if nothing_copied {
            let helper = if hotkey.is_empty() {
                t("Copy anything. Then open ClipCraft to get it back.")
            } else {
                // The shortcut itself is drawn as keycaps just below.
                t("Copy anything. Then press this shortcut in any app to get it back:")
            };
            empty_state(ui, Icon::History, t("Nothing copied yet"), helper, |ui| {
                if !hotkey.is_empty() {
                    let keys = crate::views::hotkey_keys(hotkey);
                    crate::widgets::chord(ui, &keys.iter().map(String::as_str).collect::<Vec<_>>());
                }
            });
            return;
        }
        let kind = (self.filter != Filter::All).then(|| t(self.filter.label()));
        let text = match (query.is_empty(), kind) {
            (false, Some(k)) => tf("Nothing matches “{}” in {}", &[&query, &k]),
            (false, None) => tf("Nothing matches “{}”", &[&query]),
            (true, Some(k)) => tf("Nothing in {}", &[&k]),
            (true, None) => t("Nothing here").to_string(),
        };
        let (mut clear, mut all) = (false, false);
        empty_state(ui, Icon::Search, t("No matches"), &text, |ui| {
            // One action: leave the filter, or else empty the search.
            if self.filter != Filter::All {
                all = button(ui, Kind::Secondary, "Show all").clicked();
            } else if !query.is_empty() {
                clear = button(ui, Kind::Secondary, "Clear search").clicked();
            }
        });
        if clear {
            self.search.clear();
            self.focus_search = true;
        }
        if all {
            self.filter = Filter::All;
        }
        if clear || all {
            self.selected = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{app_frame, tab_key, test_app};
    use crate::keys::step;
    use eframe::egui::{Key, Modifiers};

    const WINDOW: egui::Vec2 = vec2(1100.0, 680.0);

    fn key_event(key: Key, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn settle(ctx: &egui::Context, app: &mut ShelfApp) {
        for _ in 0..2 {
            app_frame(ctx, app, WINDOW, vec![]);
        }
    }

    fn clip_by_id(app: &ShelfApp, id: u64) -> Option<Clip> {
        app.store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == id)
            .cloned()
    }

    /// History on the sample data with ⌥⏎ deleting and ⇧⏎ pasting and deleting (Settings →
    /// Shortcuts), the sample picture selected, and "Sunset" typed in its Name field.
    fn naming_the_picture() -> (egui::Context, ShelfApp, u64) {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        {
            let mut s = app.store.lock_or_recover();
            s.settings.alt_deletes = true;
            s.settings.shift_paste_deletes = true;
        }
        let pic = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| matches!(c.data, ClipData::Image { .. }))
            .expect("the sample data has a picture")
            .id;
        settle(&ctx, &mut app);
        app.select_clip(pic);
        settle(&ctx, &mut app);
        let name = crate::detail::picture_name_id(pic);
        ctx.memory_mut(|m| m.request_focus(name));
        settle(&ctx, &mut app);
        assert!(
            ctx.memory(|m| m.has_focus(name)),
            "the Name field has the focus"
        );
        app_frame(
            &ctx,
            &mut app,
            WINDOW,
            vec![egui::Event::Text("Sunset".into())],
        );
        settle(&ctx, &mut app);
        assert_eq!(
            clip_by_id(&app, pic).and_then(|c| c.name).as_deref(),
            Some("Sunset"),
            "the name is saved as it is typed"
        );
        (ctx, app, pic)
    }

    /// #247: ⌘F selects the text of the search box, also from another text field (the
    /// picture's Name), whose text stays as typed. ⇧⌘F is not a search.
    #[test]
    fn find_selects_the_search_text() {
        use crate::snippets_ui::screen_tests::{all_selected, find_press};
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        settle(&ctx, &mut app);
        app_frame(&ctx, &mut app, WINDOW, vec![egui::Event::Text("zz".into())]);
        settle(&ctx, &mut app);
        ctx.memory_mut(|m| m.surrender_focus(history_search_id()));
        app_frame(&ctx, &mut app, WINDOW, vec![]);
        assert!(!ctx.memory(|m| m.has_focus(history_search_id())));
        app_frame(&ctx, &mut app, WINDOW, vec![find_press(Modifiers::NONE)]);
        settle(&ctx, &mut app);
        assert!(all_selected(&ctx, history_search_id(), "zz"));
        // From the picture's Name field.
        let (ctx, mut app, pic) = naming_the_picture();
        app_frame(&ctx, &mut app, WINDOW, vec![find_press(Modifiers::NONE)]);
        settle(&ctx, &mut app);
        assert!(ctx.memory(|m| m.has_focus(history_search_id())));
        assert_eq!(
            clip_by_id(&app, pic).and_then(|c| c.name).as_deref(),
            Some("Sunset"),
            "the name stays as typed"
        );
        // ⇧⌘F formats and does not search.
        let (ctx, mut app, _) = naming_the_picture();
        app_frame(&ctx, &mut app, WINDOW, vec![find_press(Modifiers::SHIFT)]);
        settle(&ctx, &mut app);
        assert!(!ctx.memory(|m| m.has_focus(history_search_id())));
    }

    /// #249: dropping a dragged snippet on a folder of the sidebar moves it there, at the end,
    /// with one Undo. A press that only moves a little is still a click.
    #[test]
    fn a_snippet_dropped_on_a_folder_of_the_sidebar_moves_there() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.tab = crate::app::Tab::Snippets;
        settle(&ctx, &mut app);
        let rects = crate::shell::folder_drop_rects(&ctx);
        assert!(rects.len() >= 2, "the sidebar shows the folders: {rects:?}");
        let (first, second) = (rects[0].0, rects[1].0);
        assert_eq!(app.snippets.sel_folder, Some(first));
        let count = |app: &ShelfApp, f: u64| {
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .find(|x| x.id == f)
                .map_or(0, |x| x.snippets.len())
        };
        let (n1, n2) = (count(&app, first), count(&app, second));
        let moving = app.store.lock_or_recover().folders[0].snippets[0].id;
        let title = app.store.lock_or_recover().folders[0].snippets[0]
            .title
            .clone();
        // The first row is where the pointer presses.
        let row = crate::app::tests::app_frame_bounds(&ctx, &mut app, WINDOW)
            .into_iter()
            .find(|(role, name, _, _)| {
                *role == egui::accesskit::Role::ListItem && name.starts_with(&title)
            })
            .map(|(_, _, _, r)| r.center())
            .expect("the row is drawn");
        let target = rects[1].1.center();
        let p = egui::PointerButton::Primary;
        let ev = |pos: egui::Pos2, pressed: Option<bool>| {
            let mut v = vec![egui::Event::PointerMoved(pos)];
            if let Some(d) = pressed {
                v.push(egui::Event::PointerButton {
                    pos,
                    button: p,
                    pressed: d,
                    modifiers: Modifiers::NONE,
                });
            }
            v
        };
        app_frame(&ctx, &mut app, WINDOW, ev(row, Some(true)));
        app_frame(&ctx, &mut app, WINDOW, vec![]);
        app_frame(&ctx, &mut app, WINDOW, ev(target, None));
        app_frame(&ctx, &mut app, WINDOW, ev(target, None));
        assert!(app.snippets.dnd.drag.is_some(), "the row is lifted");
        app_frame(&ctx, &mut app, WINDOW, ev(target, Some(false)));
        app_frame(&ctx, &mut app, WINDOW, vec![]);
        assert_eq!((count(&app, first), count(&app, second)), (n1 - 1, n2 + 1));
        let last = app.store.lock_or_recover().folders[1]
            .snippets
            .last()
            .map(|s| s.id);
        assert_eq!(
            last,
            Some(moving),
            "at the end of the folder it was dropped on"
        );
        app.undo_delete(&ctx);
        assert_eq!((count(&app, first), count(&app, second)), (n1, n2));
    }

    /// #229: a snippet dropped on a sub-folder of the sidebar, or on "No folder", moves there; a
    /// sub-folder is drawn under its folder, indented, and folding the folder hides it.
    #[test]
    fn a_snippet_dropped_on_a_sub_folder_or_on_no_folder_moves_there() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.tab = crate::app::Tab::Snippets;
        let (parent, sub, loose) = {
            let mut s = app.store.lock_or_recover();
            let parent = s.folders[1].id;
            let sub = s.new_id();
            crate::folder_tree::add_folder(
                &mut s.folders,
                crate::store::Folder {
                    id: sub,
                    name: "Inside".into(),
                    enabled: true,
                    ..Default::default()
                },
                Some(parent),
            );
            let loose = s.ensure_loose();
            (parent, sub, loose)
        };
        settle(&ctx, &mut app);
        let rects = crate::shell::folder_drop_rects(&ctx);
        let order: Vec<u64> = rects.iter().map(|r| r.0).collect();
        assert_eq!(order[0], loose, "No folder is first: {order:?}");
        let at = |id: u64| rects.iter().find(|r| r.0 == id).map(|r| r.1).unwrap();
        assert_eq!(
            order.iter().position(|x| *x == sub),
            order.iter().position(|x| *x == parent).map(|i| i + 1),
            "the sub-folder is right under its folder"
        );
        assert!(
            at(sub).top() > at(parent).top() && at(sub).height() > 0.0,
            "and drawn below it"
        );
        let find_in =
            |app: &ShelfApp, id: u64| app.store.lock_or_recover().snippet(id).map(|(f, _)| f.id);
        for target in [sub, loose] {
            let moving = {
                let s = app.store.lock_or_recover();
                s.folders
                    .iter()
                    .find(|f| Some(f.id) == app.snippets.sel_folder)
                    .and_then(|f| f.snippets.first().map(|sn| (sn.id, sn.title.clone())))
                    .expect("the folder in view has a snippet")
            };
            let row = crate::app::tests::app_frame_bounds(&ctx, &mut app, WINDOW)
                .into_iter()
                .find(|(role, name, _, _)| {
                    *role == egui::accesskit::Role::ListItem && name.starts_with(&moving.1)
                })
                .map(|(_, _, _, r)| r.center())
                .expect("the row is drawn");
            let to = at(target).center();
            let p = egui::PointerButton::Primary;
            let ev = |pos: egui::Pos2, pressed: Option<bool>| {
                let mut v = vec![egui::Event::PointerMoved(pos)];
                if let Some(d) = pressed {
                    v.push(egui::Event::PointerButton {
                        pos,
                        button: p,
                        pressed: d,
                        modifiers: Modifiers::NONE,
                    });
                }
                v
            };
            app_frame(&ctx, &mut app, WINDOW, ev(row, Some(true)));
            app_frame(&ctx, &mut app, WINDOW, vec![]);
            app_frame(&ctx, &mut app, WINDOW, ev(to, None));
            app_frame(&ctx, &mut app, WINDOW, ev(to, None));
            app_frame(&ctx, &mut app, WINDOW, ev(to, Some(false)));
            app_frame(&ctx, &mut app, WINDOW, vec![]);
            assert_eq!(find_in(&app, moving.0), Some(target), "dropped on {target}");
            settle(&ctx, &mut app);
        }
        // Folding the folder hides its sub-folder from the sidebar, and its count takes the
        // sub-folder's snippets in.
        app.toggle_fold(parent);
        settle(&ctx, &mut app);
        let order: Vec<u64> = crate::shell::folder_drop_rects(&ctx)
            .iter()
            .map(|r| r.0)
            .collect();
        assert!(
            order.contains(&parent) && !order.contains(&sub),
            "{order:?}"
        );
    }

    /// #182 reproduced: Enter in a picture's Name field used the picture (History's list took
    /// it, since the field counted as the search box). It now only ends the editing.
    #[test]
    fn enter_in_the_picture_name_only_ends_editing() {
        let (ctx, mut app, pic) = naming_the_picture();
        let writes = app.clipboard.writes;
        app_frame(
            &ctx,
            &mut app,
            WINDOW,
            vec![key_event(Key::Enter, Modifiers::NONE)],
        );
        settle(&ctx, &mut app);
        assert_eq!(app.clipboard.writes, writes, "Enter wrote the clipboard");
        let clip = clip_by_id(&app, pic).expect("Enter deleted the picture");
        assert_eq!(clip.name.as_deref(), Some("Sunset"));
        assert_eq!(clip.uses, 0, "Enter used the picture");
        assert!(
            !ctx.memory(|m| m.has_focus(crate::detail::picture_name_id(pic))),
            "Enter ends the editing"
        );
        assert_eq!(app.history.selected, Some(pic));
    }

    /// One frame with a bare Esc, run as the real app would (not a --screenshot one, which
    /// never hides): did it ask to hide the window? The test store has no data folder, so
    /// nothing is saved anywhere.
    fn esc_hides(ctx: &egui::Context, app: &mut ShelfApp) -> bool {
        let shot = app.screenshot.take();
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), WINDOW)),
            events: vec![key_event(Key::Escape, Modifiers::NONE)],
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        out.textures_delta.clear();
        app.screenshot = shot;
        out.viewport_output.values().any(|v| {
            v.commands.iter().any(|c| {
                matches!(
                    c,
                    egui::ViewportCommand::Visible(false) | egui::ViewportCommand::Minimized(true)
                )
            })
        })
    }

    /// #184 reproduced: egui drops the focus on a bare Esc before History reads its keys, so Esc
    /// in a picture's Name field cleared the search, or with none hid the window. It now only
    /// ends the editing.
    #[test]
    fn esc_in_the_picture_name_only_ends_editing() {
        for search in ["", "picture"] {
            let (ctx, mut app, pic) = naming_the_picture();
            app.history.search = search.to_string();
            settle(&ctx, &mut app);
            let name = crate::detail::picture_name_id(pic);
            assert!(
                ctx.memory(|m| m.has_focus(name)),
                "the Name field has the focus"
            );
            assert!(
                !esc_hides(&ctx, &mut app),
                "Esc in the Name field hid the window"
            );
            settle(&ctx, &mut app);
            assert_eq!(
                app.history.search, search,
                "Esc in the Name field changed the search"
            );
            assert!(!ctx.memory(|m| m.has_focus(name)), "Esc ends the editing");
            assert_eq!(
                clip_by_id(&app, pic).and_then(|c| c.name).as_deref(),
                Some("Sunset")
            );
        }
    }

    /// Esc from History's search box still clears what is typed there, and nothing more.
    #[test]
    fn esc_in_the_search_box_still_clears_it() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        settle(&ctx, &mut app);
        app_frame(&ctx, &mut app, WINDOW, vec![egui::Event::Text("zz".into())]);
        settle(&ctx, &mut app);
        assert_eq!(app.history.search, "zz");
        assert!(
            !esc_hides(&ctx, &mut app),
            "Esc with a query hid the window"
        );
        assert_eq!(app.history.search, "", "Esc clears the search");
    }

    /// Esc with no field focused still hides the window, as before #184.
    #[test]
    fn esc_with_nothing_focused_still_hides_the_window() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        settle(&ctx, &mut app);
        ctx.memory_mut(|m| m.surrender_focus(history_search_id()));
        app_frame(&ctx, &mut app, WINDOW, vec![]);
        assert_eq!(
            ctx.memory(egui::Memory::focused),
            None,
            "nothing has the focus"
        );
        assert!(esc_hides(&ctx, &mut app), "Esc hides the window");
    }

    /// #182: no other list key acts on the picture while its name is being typed: ⌥⏎ and ⇧⏎
    /// (which delete with Settings → Shortcuts on), ⌘⏎, ⌘1, Delete, ⌘⌫, ↑ ↓, ⌘P.
    #[test]
    fn list_keys_leave_the_picture_alone_while_naming_it() {
        for (k, m) in [
            (Key::Enter, Modifiers::ALT),
            (Key::Enter, Modifiers::SHIFT),
            (Key::Enter, Modifiers::COMMAND),
            (Key::Num1, Modifiers::COMMAND),
            (Key::Delete, Modifiers::NONE),
            (Key::Backspace, Modifiers::COMMAND),
            (Key::ArrowDown, Modifiers::NONE),
            (Key::ArrowUp, Modifiers::NONE),
            (Key::P, Modifiers::COMMAND),
        ] {
            let (ctx, mut app, pic) = naming_the_picture();
            let writes = app.clipboard.writes;
            let pinned = clip_by_id(&app, pic).unwrap().pinned;
            app_frame(&ctx, &mut app, WINDOW, vec![key_event(k, m)]);
            settle(&ctx, &mut app);
            let clip = clip_by_id(&app, pic).unwrap_or_else(|| panic!("{m:?} {k:?} deleted it"));
            assert_eq!(
                app.clipboard.writes, writes,
                "{m:?} {k:?} wrote the clipboard"
            );
            assert_eq!(clip.pinned, pinned, "{m:?} {k:?} pinned it");
            assert_eq!(app.history.selected, Some(pic), "{m:?} {k:?} moved away");
        }
    }

    /// #220: ⇧⏎ on a formatted item uses it as plain text; with Settings → Shortcuts "⇧⏎ pastes
    /// and deletes" on, that setting keeps the key (the item is used as Enter would and goes);
    /// plain Enter follows "Paste with the formatting".
    #[test]
    fn shift_enter_pastes_plain_unless_advanced_has_the_key() {
        for shift_deletes in [false, true] {
            let ctx = egui::Context::default();
            let mut app = test_app(&ctx);
            let id = {
                let mut s = app.store.lock_or_recover();
                s.settings.shift_paste_deletes = shift_deletes;
                s.settings.hide_after_use = false;
                s.add_text_rich(
                    "formatted words".into(),
                    false,
                    clipcraft_model::Rich::new(Some("<b>formatted</b> words".into()), None),
                );
                s.clips[0].id
            };
            settle(&ctx, &mut app);
            app.select_clip(id);
            settle(&ctx, &mut app);
            app.clipboard.last_text = None;
            app.clipboard.last_rich = None;
            app_frame(
                &ctx,
                &mut app,
                WINDOW,
                vec![key_event(Key::Enter, Modifiers::SHIFT)],
            );
            settle(&ctx, &mut app);
            assert_eq!(
                app.clipboard.last_text.as_deref(),
                Some("formatted words"),
                "shift_deletes {shift_deletes}"
            );
            // Off: ⇧⏎ is "plain text". On: it is the Shortcuts "paste and delete", which uses the
            // item as Enter does (here with its formatting).
            assert_eq!(
                app.clipboard.last_rich.is_some(),
                shift_deletes,
                "the form ⇧⏎ pastes (shift_deletes {shift_deletes})"
            );
            assert_eq!(
                clip_by_id(&app, id).is_none(),
                shift_deletes,
                "the Shortcuts setting keeps ⇧⏎: it deletes the item after pasting"
            );
        }
        // Plain Enter follows the setting.
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let id = {
            let mut s = app.store.lock_or_recover();
            s.settings.hide_after_use = false;
            s.add_text_rich(
                "formatted words".into(),
                false,
                clipcraft_model::Rich::new(Some("<b>formatted</b> words".into()), None),
            );
            s.clips[0].id
        };
        settle(&ctx, &mut app);
        app.select_clip(id);
        settle(&ctx, &mut app);
        app_frame(
            &ctx,
            &mut app,
            WINDOW,
            vec![key_event(Key::Enter, Modifiers::NONE)],
        );
        settle(&ctx, &mut app);
        assert!(
            app.clipboard.last_rich.is_some(),
            "Enter keeps the formatting"
        );
    }

    /// Enter in History's search box still uses the selected item, and with a query typed, the
    /// top match: the reason the search box shares the list's keys.
    #[test]
    fn enter_in_the_search_box_still_uses_an_item() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        settle(&ctx, &mut app);
        assert!(ctx.memory(|m| m.has_focus(history_search_id())));
        let writes = app.clipboard.writes;
        app_frame(
            &ctx,
            &mut app,
            WINDOW,
            vec![key_event(Key::Enter, Modifiers::NONE)],
        );
        settle(&ctx, &mut app);
        assert_eq!(app.clipboard.writes, writes + 1, "Enter with nothing typed");

        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        settle(&ctx, &mut app);
        app_frame(
            &ctx,
            &mut app,
            WINDOW,
            vec![egui::Event::Text("picture".into())],
        );
        settle(&ctx, &mut app);
        let top = *app.history.visible.first().expect("the query matches");
        let writes = app.clipboard.writes;
        app_frame(
            &ctx,
            &mut app,
            WINDOW,
            vec![key_event(Key::Enter, Modifiers::NONE)],
        );
        settle(&ctx, &mut app);
        assert_eq!(app.clipboard.writes, writes + 1, "Enter after a query");
        assert!(
            clip_by_id(&app, top).is_some_and(|c| c.uses > 0),
            "the top match was used"
        );
    }

    /// Settings → Shortcuts' ⌥⏎ from the list: it deletes the selected item while the setting
    /// is on. Before, the plain Enter took it first (egui ignores the extra ⌥) and used the item.
    /// With the setting off, ⌥⏎ is not Enter any more: the keys match exactly (Q5 of
    /// docs/specs/shortcuts.md), so it does nothing.
    #[test]
    fn option_enter_deletes_only_with_the_setting_on() {
        for on in [true, false] {
            let ctx = egui::Context::default();
            let mut app = test_app(&ctx);
            app.store.lock_or_recover().settings.alt_deletes = on;
            settle(&ctx, &mut app);
            let id = app.history.selected.expect("History opens on an item");
            let writes = app.clipboard.writes;
            app_frame(
                &ctx,
                &mut app,
                WINDOW,
                vec![key_event(Key::Enter, Modifiers::ALT)],
            );
            settle(&ctx, &mut app);
            if on {
                assert!(
                    clip_by_id(&app, id).is_none(),
                    "⌥⏎ deletes with the setting on"
                );
                assert_eq!(app.clipboard.writes, writes, "and doesn't use it");
            } else {
                assert!(
                    clip_by_id(&app, id).is_some(),
                    "⌥⏎ never deletes with it off"
                );
                assert_eq!(
                    app.clipboard.writes, writes,
                    "⌥⏎ is not Enter: it does not use the item either"
                );
            }
        }
    }

    #[test]
    fn visible_rows_finds_the_rows_in_a_band() {
        // Rows 10 high: 0..10, 10..20, 20..30, 30..40.
        let tops = [0.0, 10.0, 20.0, 30.0, 40.0];
        assert_eq!(visible_rows(&tops, 0.0, 15.0), 0..2);
        assert_eq!(
            visible_rows(&tops, 10.0, 20.0),
            1..2,
            "touching edges are not in view"
        );
        assert_eq!(visible_rows(&tops, 12.0, 35.0), 1..4);
        assert_eq!(
            visible_rows(&tops, 50.0, 60.0),
            4..4,
            "past the end: nothing"
        );
        assert_eq!(visible_rows(&tops, -5.0, 100.0), 0..4);
        assert_eq!(visible_rows(&[0.0], 0.0, 100.0), 0..0, "an empty list");
    }

    /// The heights of a History list like the real one: a pinned section, then the rest, with
    /// a picture every so often.
    fn long_history(n: usize) -> (Vec<ListRow>, Vec<f32>) {
        let order: Vec<u64> = (1..=n as u64).collect();
        let rows = history_rows(&order, 3);
        let heights = rows
            .iter()
            .map(|r| {
                list_row_height(
                    *r,
                    matches!(r, ListRow::Item { num, .. } if num % 7 == 0),
                    1.0,
                )
            })
            .collect();
        (rows, heights)
    }

    /// One frame of `virtual_list` in a 900x600 window; returns the rows drawn.
    fn list_frame(
        ctx: &egui::Context,
        heights: &[f32],
        reveal: Option<usize>,
        drawn: &mut Vec<usize>,
    ) -> std::ops::Range<usize> {
        // Time moves on a second a frame, so scrolling (animated) has settled by the next one.
        let time = ctx.input(|i| i.time) + 1.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(900.0, 600.0),
            )),
            time: Some(time),
            ..Default::default()
        };
        let mut range = 0..0;
        let mut out = ctx.run_ui(input, |ui| {
            range = virtual_list(ui, "test-list", heights, reveal, |ui, i| {
                drawn.push(i);
                ui.allocate_exact_size(
                    vec2(ui.available_width(), heights[i] - ROW_GAP),
                    Sense::click(),
                );
            });
        });
        out.textures_delta.clear(); // nothing is painted in a test
        range
    }

    /// #65: with a 10,000-item history only about one screen of rows is laid out, wherever
    /// the list is scrolled to, and a selected row far down is scrolled into view.
    #[test]
    fn history_lays_out_only_the_rows_in_view() {
        let (rows, heights) = long_history(10_000);
        assert_eq!(rows.len(), 10_002);
        let ctx = egui::Context::default();
        let mut drawn = Vec::new();
        list_frame(&ctx, &heights, None, &mut drawn);
        // 600 points of 42-point rows: about 15 rows; never hundreds.
        assert!(
            !drawn.is_empty() && drawn.len() <= 18,
            "drew {} rows",
            drawn.len()
        );
        assert_eq!(drawn[0], 0, "starts at the PINNED header");

        // Keyboard selection of item 9,000: the list scrolls there and draws only around it.
        let target = rows
            .iter()
            .position(|r| matches!(r, ListRow::Item { num: 9_000, .. }))
            .unwrap();
        list_frame(&ctx, &heights, Some(target), &mut Vec::new());
        let mut drawn = Vec::new();
        let mut range = 0..0;
        for _ in 0..3 {
            drawn.clear();
            range = list_frame(&ctx, &heights, None, &mut drawn);
        }
        assert!(
            range.contains(&target),
            "row {target} not in view: {range:?}"
        );
        assert!(drawn.len() <= 18, "drew {} rows", drawn.len());
        assert_eq!(drawn, range.collect::<Vec<_>>());
    }

    #[test]
    fn list_row_heights_match_the_drawn_rows() {
        // Comfortable: every row 40 (a picture too: its thumbnail is the tile), then the 2-point
        // gap of the spec (#37); headers 24, "Recent" with 8 above it.
        assert_eq!(
            list_row_height(ListRow::Item { id: 1, num: 1 }, false, 1.0),
            42.0
        );
        assert_eq!(
            list_row_height(ListRow::Item { id: 1, num: 1 }, true, 1.0),
            42.0
        );
        assert_eq!(list_row_height(ListRow::Pinned(2), false, 1.0), 26.0);
        assert_eq!(list_row_height(ListRow::Recent(2), false, 1.0), 34.0);
        // Compact 32, spacious 48.
        assert_eq!(
            item_height(
                false,
                crate::theme::density_factor(crate::theme::Density::Compact)
            ),
            32.0
        );
        assert_eq!(
            list_row_height(ListRow::Item { id: 1, num: 1 }, false, 0.8),
            34.0
        );
        assert_eq!(item_height(true, 1.2), 48.0);
        // What `widgets::list_row` draws is exactly that high.
        for d in [
            crate::theme::Density::Compact,
            crate::theme::Density::Comfortable,
            crate::theme::Density::Spacious,
        ] {
            let density = crate::theme::density_factor(d);
            let ctx = egui::Context::default();
            let mut h = 0.0;
            let mut out = ctx.run_ui(Default::default(), |ui| {
                crate::theme::set_prefs(
                    ui.ctx(),
                    crate::theme::Prefs {
                        density: d,
                        ..Default::default()
                    },
                );
                let spec = crate::widgets::RowSpec {
                    index: Some(1),
                    icon: crate::icons::Icon::Text,
                    tile: crate::widgets::TileKind::Neutral,
                    title: "x",
                    masked: false,
                    quiet: crate::widgets::Quiet::default(),
                    badge: None,
                    pinned: false,
                    time: None,
                    temporary: false,
                    selected: false,
                    pick: None,
                    source_icon: None,
                    marks_after_fill: false,
                };
                h = crate::widgets::list_row(ui, &spec).rect.height();
            });
            out.textures_delta.clear();
            assert_eq!(h, item_height(false, density), "density {density}");
        }
    }

    /// #37: inside the list each row sits right under the one before, 2 points apart, whatever
    /// egui's item spacing is; a row with a space before it (the RECENT header) still fits.
    #[test]
    fn list_rows_are_two_points_apart() {
        let heights = [
            list_row_height(ListRow::Item { id: 1, num: 1 }, false, 1.0),
            list_row_height(ListRow::Recent(1), false, 1.0),
            42.0,
        ];
        let ctx = egui::Context::default();
        let mut rects = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            virtual_list(ui, "gap-list", &heights, None, |ui, i| {
                if i == 1 {
                    ui.add_space(RECENT_SPACE);
                    rects.push(crate::widgets::section_header(ui, "Recent").rect);
                } else {
                    rects.push(ui.allocate_exact_size(vec2(100.0, 40.0), Sense::click()).0);
                }
                ui.add_space(ROW_GAP);
            });
        });
        out.textures_delta.clear(); // nothing is painted in a test
        assert_eq!(rects.len(), 3);
        assert_eq!(
            rects[1].top() - rects[0].bottom(),
            ROW_GAP + RECENT_SPACE,
            "the header's own space only"
        );
        assert_eq!(rects[2].top() - rects[1].bottom(), ROW_GAP);
    }

    /// #35: the pin (and bin) drawn on a row take the click; the row under them doesn't.
    /// Before, the pin was only painted, so a click on it selected the row like anywhere else.
    #[test]
    fn row_buttons_take_their_click() {
        let ctx = egui::Context::default();
        let frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    pos2(0.0, 0.0),
                    vec2(400.0, 200.0),
                )),
                events,
                ..Default::default()
            };
            let mut out = (false, false);
            let mut full = ctx.run_ui(input, |ui| {
                let (rect, row) = ui.allocate_exact_size(vec2(300.0, 40.0), Sense::click());
                let painter = ui.painter().clone();
                let (pin, _) = row_icon_button(
                    ui,
                    &painter,
                    egui::Id::unique("pin"),
                    rect.right() - 10.0,
                    rect.center().y,
                    crate::icons::Icon::Pin,
                    Color32::GRAY,
                    Color32::YELLOW,
                    "Pin",
                );
                out = (row.clicked(), pin.clicked());
            });
            full.textures_delta.clear(); // nothing is painted in a test
            out
        };
        let click = |p: egui::Pos2| {
            vec![
                egui::Event::PointerMoved(p),
                egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ]
        };
        frame(&ctx, vec![]);
        // The pin's center: 12 points left of where it ends.
        let on_pin = pos2(300.0 - 10.0 - 12.0, 20.0);
        let mut got = frame(&ctx, click(on_pin));
        if got == (false, false) {
            got = frame(&ctx, vec![]);
        }
        assert_eq!(got, (false, true), "a click on the pin is the pin's");
        frame(&ctx, vec![]);
        let mut got = frame(&ctx, click(pos2(50.0, 20.0)));
        if got == (false, false) {
            got = frame(&ctx, vec![]);
        }
        assert_eq!(got, (true, false), "elsewhere it is the row's");
    }

    fn key(k: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    /// One frame drawn the way History does it: its keys are read first, then the search box.
    /// Returns whether the keys deleted the item.
    fn history_frame(ctx: &egui::Context, input: egui::RawInput, text: &mut String) -> bool {
        let id = history_search_id();
        let mut deleted = false;
        let mut out = ctx.run_ui(input, |ui| {
            deleted = take_delete_keys(ui.ctx(), id, text);
            let r = ui.add(egui::TextEdit::singleline(text).id(id));
            r.request_focus();
        });
        out.textures_delta.clear(); // nothing is painted in a test
        deleted
    }

    #[test]
    fn delete_keys_edit_the_search_text_instead_of_deleting_an_item() {
        for (k, m) in [
            (Key::Delete, Modifiers::NONE),
            (Key::Backspace, Modifiers::COMMAND),
        ] {
            let ctx = egui::Context::default();
            let mut text = "pasword".to_string();
            history_frame(&ctx, egui::RawInput::default(), &mut text); // the box takes the focus
            history_frame(&ctx, key(Key::ArrowLeft, Modifiers::NONE), &mut text); // cursor before "d"
            let deleted = history_frame(&ctx, key(k, m), &mut text);
            assert!(
                !deleted,
                "{k:?} deleted an item while typing in the search box"
            );
            assert_ne!(text, "pasword", "{k:?} never reached the search box");
        }
    }

    #[test]
    fn delete_keys_still_delete_from_an_empty_search_box() {
        for (k, m) in [
            (Key::Delete, Modifiers::NONE),
            (Key::Backspace, Modifiers::COMMAND),
        ] {
            let ctx = egui::Context::default();
            let mut text = String::new();
            history_frame(&ctx, egui::RawInput::default(), &mut text);
            assert!(history_frame(&ctx, key(k, m), &mut text), "{k:?}");
        }
    }

    /// #18: with more items than "Items per folder", ↓ used to walk into a folded group whose
    /// rows were not drawn. Every step now lands on a drawn row, numbered by its position.
    #[test]
    fn every_item_the_arrows_reach_is_drawn() {
        let order: Vec<u64> = (1..=18).collect(); // 2 pinned, 16 recent (default folder size 10)
        let rows = history_rows(&order, 2);
        let drawn: Vec<(u64, usize)> = rows
            .iter()
            .filter_map(|r| {
                if let ListRow::Item { id, num } = r {
                    Some((*id, *num))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(drawn.len(), order.len());
        let mut sel = None;
        for i in 0..order.len() {
            sel = step(&order, sel, 1);
            let (_, num) = drawn
                .iter()
                .find(|(id, _)| Some(*id) == sel)
                .expect("selection is on a drawn row");
            assert_eq!(*num, i + 1);
        }
        assert_eq!(rows[0], ListRow::Pinned(2));
        assert_eq!(rows[3], ListRow::Recent(16));
        assert_eq!(rows.len(), 20, "no folder headers in the window's list");
        // No pinned items: no headers at all.
        assert!(
            history_rows(&order, 0)
                .iter()
                .all(|r| matches!(r, ListRow::Item { .. }))
        );
    }

    /// Spec §7.1 and `12-02`: Tab walks History in reading order, sidebar → search → rows (each
    /// with its pin and bin) → the detail panel's actions → the status bar's button, then round
    /// to the sidebar. Before, the detail panel was drawn first, so its buttons came between the
    /// sidebar and the search field.
    #[test]
    fn history_tab_order_is_reading_order() {
        use egui::accesskit::Role;
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        let size = vec2(900.0, 600.0);
        for _ in 0..3 {
            app_frame(&ctx, &mut app, size, vec![]);
        }
        let (_, focused) = app_frame(&ctx, &mut app, size, vec![]);
        assert_eq!(
            focused.as_ref().map(|f| f.0),
            Some(Role::TextInput),
            "History opens with the search field focused: {focused:?}"
        );
        let mut order: Vec<(Role, String)> = Vec::new();
        for _ in 0..200 {
            app_frame(&ctx, &mut app, size, vec![tab_key(false)]);
            let (_, f) = app_frame(&ctx, &mut app, size, vec![]);
            let f = f.expect("Tab gives the focus to something");
            if f.0 == Role::TextInput {
                break;
            }
            order.push(f);
        }
        let at = |name: &str| {
            order
                .iter()
                .position(|(_, n)| n == name)
                .unwrap_or_else(|| panic!("Tab never reached {name:?}: {order:#?}"))
        };
        let history = order
            .iter()
            .position(|(r, n)| *r == Role::Tab && n.starts_with("History"))
            .expect("Tab reaches the sidebar");
        let rows: Vec<usize> = order[..history]
            .iter()
            .enumerate()
            .filter(|(_, (r, _))| *r == Role::ListItem)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(
            rows.first(),
            Some(&0),
            "right after the search field comes the first row: {order:#?}"
        );
        assert_eq!(
            order[1].1, "Unpin",
            "then the first row's pin (it is pinned)"
        );
        let paste = at("Paste");
        let keyboard = at("Show keyboard shortcuts");
        assert!(
            rows.iter().all(|&r| r < paste),
            "every row before the detail panel's Paste: {order:#?}"
        );
        assert!(
            paste < at("Copy only") && at("Copy only") < at("More actions"),
            "the action row in its order"
        );
        assert!(
            paste < keyboard,
            "the status bar's button after the detail panel"
        );
        assert!(keyboard < history, "then round to the sidebar: {order:#?}");
        let row_names: Vec<&String> = rows.iter().map(|&i| &order[i].1).collect();
        assert!(
            order[history..]
                .iter()
                .all(|(_, n)| !row_names.contains(&n)),
            "after the sidebar comes the search field again, not the list"
        );
    }

    /// Spec §4.3, §7.1: History's rows are read by their title, a secret by its name only and a
    /// masked item as "Hidden item" (never its value, nor its masked form), in every theme of the
    /// row; and the pin and the time line up across rows (they keep their slots).
    #[test]
    fn history_rows_are_named_and_never_read_a_value() {
        use egui::accesskit::Role;
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        let size = vec2(900.0, 600.0);
        app_frame(&ctx, &mut app, size, vec![]);
        let (nodes, _) = app_frame(&ctx, &mut app, size, vec![]);
        let rows: Vec<&str> = nodes
            .iter()
            .filter(|(r, _)| *r == Role::ListItem)
            .map(|(_, n)| n.as_str())
            .collect();
        assert!(
            rows.contains(&"GitHub token") && rows.contains(&"Bank card"),
            "secrets by their name: {rows:?}"
        );
        assert!(
            rows.contains(&"Hidden item"),
            "a masked item says so: {rows:?}"
        );
        assert!(
            rows.iter().any(|n| n.starts_with("Meeting notes")),
            "{rows:?}"
        );
        let secrets = app
            .store
            .lock_or_recover()
            .secrets
            .iter()
            .map(|x| x.id)
            .collect::<Vec<_>>();
        for sid in secrets {
            let value = app.store.lock_or_recover().read_secret(sid).unwrap();
            assert!(
                nodes.iter().all(|(_, n)| !n.contains(&value)),
                "a secret's value is never in the tree"
            );
        }
        for (_, n) in &nodes {
            assert!(
                !n.contains("4111") && !n.contains("1111") && !n.contains("Tr0ub4dor"),
                "a hidden item's text, even masked, is never read: {n:?}"
            );
        }
    }

    /// Spec §4.3: every row keeps its pin slot and time slot, so the times line up whether the
    /// row is pinned, temporary, code with a badge or plain.
    #[test]
    fn row_slots_line_up() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut shapes_at = Vec::new();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            ui.set_width(336.0);
            for (pinned, badge, time) in [
                (true, None, "10\u{a0}min"),
                (false, Some("py"), "2\u{a0}min"),
                (false, None, "now"),
            ] {
                let spec = crate::widgets::RowSpec {
                    index: Some(1),
                    icon: crate::icons::Icon::Text,
                    tile: crate::widgets::TileKind::Neutral,
                    title: "A rather long title that will be cut",
                    masked: false,
                    quiet: crate::widgets::Quiet::default(),
                    badge,
                    pinned,
                    time: Some(time),
                    temporary: false,
                    selected: false,
                    pick: None,
                    source_icon: None,
                    marks_after_fill: false,
                };
                let r = crate::widgets::list_row(ui, &spec);
                shapes_at.push((r.rect, pinned));
            }
        });
        // The time is right-aligned 8 from the row's end in every row; the title is cut before
        // the pin slot in every row (pinned or not).
        let texts: Vec<(egui::Rect, String)> = out
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    Some((t.visual_bounding_rect(), t.galley.text().to_string()))
                } else {
                    None
                }
            })
            .collect();
        out.textures_delta.clear();
        let times: Vec<f32> = texts
            .iter()
            .filter(|(_, t)| t.contains("min") || t == "now")
            .map(|(r, _)| r.right())
            .collect();
        assert_eq!(times.len(), 3);
        assert!(
            times.iter().all(|x| (x - times[0]).abs() < 1.5),
            "times end at the same x: {times:?}"
        );
        let titles: Vec<f32> = texts
            .iter()
            .filter(|(_, t)| t.starts_with("A rather"))
            .map(|(r, _)| r.right())
            .collect();
        let pin_left = shapes_at[0].0.right()
            - 8.0
            - crate::theme::tok::ROW_TIME_W
            - 8.0
            - crate::theme::tok::ROW_PIN_W;
        assert!(
            titles.iter().all(|x| *x <= pin_left),
            "titles stop before the pin slot: {titles:?} vs {pin_left}"
        );
    }

    /// #19: chips with no items are hidden, except "All" and the one that is chosen.
    #[test]
    fn empty_filter_chips_are_hidden() {
        assert!(chip_shown(Filter::All, 0, Filter::All));
        assert!(!chip_shown(Filter::Images, 0, Filter::All));
        assert!(chip_shown(Filter::Images, 2, Filter::All));
        assert!(
            chip_shown(Filter::Pinned, 0, Filter::Pinned),
            "the chosen one stays, so it can be left"
        );
    }

    /// A picture is found by the text read from it (#227), line by line, and its row shows the
    /// line that matched; a hidden picture and a picture nobody read are not found this way.
    #[test]
    fn a_picture_is_found_by_the_text_read_from_it() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let pic = {
            let mut s = app.store.lock_or_recover();
            let c = s
                .clips
                .iter_mut()
                .find(|c| c.is_image())
                .expect("the sample data has a picture");
            c.ocr_text = Some("Quarterly report\nInvoice 42 is due".into());
            c.id
        };
        let clip = |app: &ShelfApp| {
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .find(|c| c.id == pic)
                .cloned()
                .expect("the picture")
        };
        assert!(app.query_match(&clip(&app), "invoice"));
        assert!(
            app.query_match(&clip(&app), "inv due"),
            "fuzzy, inside one line"
        );
        assert!(!app.query_match(&clip(&app), "zebra"));
        app.history.search = "invoice".into();
        assert_eq!(app.picture_match_line(&clip(&app)), " · Invoice 42 is due");
        // Typing the picture's own name shows no line: the name is what matched.
        app.history.search = "picture".into();
        assert_eq!(app.picture_match_line(&clip(&app)), "");
        // A picture nobody read, or whose text was refused, is not found by it.
        app.store
            .lock_or_recover()
            .clips
            .iter_mut()
            .find(|c| c.id == pic)
            .expect("the picture")
            .ocr_text = Some(String::new());
        assert!(!app.query_match(&clip(&app), "invoice"));
        // A hidden picture is never found by its text.
        let mut hidden = clip(&app);
        hidden.ocr_text = Some("Invoice 42".into());
        hidden.sensitive = Some(store::Sensitive::Manual);
        assert!(!app.query_match(&hidden, "invoice"));
    }

    /// #366: History reads its keys from the keymap, exactly. A key moved to another one works
    /// there and not on the old one, and the "ghost" chords nobody listed (⇧⌘P also pinned,
    /// ⇧⌘T made an item temporary, ⌥⌘S saved to Secrets: egui matched the key with Shift or ⌥
    /// added) do nothing (Q5 of docs/specs/shortcuts.md).
    #[test]
    fn a_remapped_history_key_works_the_old_one_does_not_and_ghosts_do_nothing() {
        use crate::keymap::tests::{chord_press, remap_settings};
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        settle(&ctx, &mut app);
        let id = app.history.selected.expect("History opens on an item");
        let pinned = |app: &ShelfApp| clip_by_id(app, id).unwrap().pinned;
        let before = pinned(&app);
        let expires = clip_by_id(&app, id).unwrap().expires_at;
        let press = |app: &mut ShelfApp, key: Key, mods: Modifiers| {
            app_frame(&ctx, app, WINDOW, vec![key_event(key, mods)]);
            settle(&ctx, app);
        };
        // The ghosts of ⌘P, ⌘T and ⌘S, and the keys nothing has.
        let ghost = |m: Modifiers| m | Modifiers::SHIFT;
        let secrets = app.store.lock_or_recover().secrets.len();
        for (key, mods) in [
            (Key::P, ghost(Modifiers::COMMAND)),
            (Key::T, ghost(Modifiers::COMMAND)),
            (Key::S, Modifiers::ALT | Modifiers::COMMAND),
            (Key::I, ghost(Modifiers::COMMAND)),
            (Key::Enter, Modifiers::ALT | Modifiers::COMMAND),
        ] {
            let writes = app.clipboard.writes;
            press(&mut app, key, mods);
            assert_eq!(pinned(&app), before, "{mods:?} {key:?} pinned it");
            assert_eq!(app.clipboard.writes, writes, "{mods:?} {key:?} used it");
            assert_eq!(app.store.lock_or_recover().secrets.len(), secrets);
            assert_eq!(
                clip_by_id(&app, id).unwrap().expires_at,
                expires,
                "{mods:?} {key:?} made it temporary"
            );
        }
        // ⌘P pins, as it always did.
        let (key, mods) = chord_press("Mod+P");
        press(&mut app, key, mods);
        assert_ne!(pinned(&app), before, "the default key pins");
        press(&mut app, key, mods);
        assert_eq!(pinned(&app), before, "and unpins");
        // Given another key, that key pins and ⌘P does not.
        {
            let mut s = app.store.lock_or_recover();
            remap_settings(&mut s.settings, &[("history.pin", "Mod+Alt+J")]);
        }
        settle(&ctx, &mut app);
        press(&mut app, key, mods);
        assert_eq!(pinned(&app), before, "the old key does nothing");
        let (new_key, new_mods) = chord_press("Mod+Alt+J");
        press(&mut app, new_key, new_mods);
        assert_ne!(pinned(&app), before, "the new key pins");
    }
}
