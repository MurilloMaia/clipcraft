//! The snippet list of the Snippets screen: a row, the right-click move menu, a drag
//! (#249), making a new snippet and the search match.

use super::SnippetsState;
use super::controls::paint_pick_badge;
use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::store::{Folder, Snippet};
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, RowSpec, TileKind};
use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Stroke, pos2, vec2};

/// What a move asks for: the snippets to move and where.
#[derive(Clone, Debug)]
pub(super) enum MoveCmd {
    Within(Vec<u64>, crate::reorder::MoveTo),
    ToFolder(Vec<u64>, u64),
}

impl ShelfApp {
    /// Dragging a snippet row (or the picked ones as a block) with `reorder::DragState`: the
    /// folder under the pointer in the sidebar takes it at the end (but not the folder it is
    /// in); inside the list it goes where the pointer is, if reordering works here (#249).
    /// Returns what to move, if a drag was dropped.
    pub(super) fn drag_step(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[(u64, Rect)],
        can_reorder: bool,
    ) -> Option<MoveCmd> {
        use crate::reorder::{DragView, Dropped};
        let targets = crate::shell::folder_drop_rects(ui.ctx());
        let store = self.store.clone();
        let title = move |id: u64| {
            store
                .lock_or_recover()
                .snippet(id)
                .map(|(_, sn)| sn.title.clone())
                .unwrap_or_default()
        };
        let view = DragView {
            rows,
            skipped_above: 0,
            can_reorder,
            reason: "Open a folder and clear the search to reorder",
            targets: &targets,
            title: &title,
            count_badge: true,
        };
        let order: Vec<u64> = rows.iter().map(|r| r.0).collect();
        let (picks, sel) = (&mut self.snippets.picks, &mut self.snippets.sel_snippet);
        let mut ids_for = |id: u64| {
            if picks.is_multi() && picks.contains(id) {
                picks.in_list_order(&order)
            } else {
                picks.collapse(id);
                *sel = Some(id);
                vec![id]
            }
        };
        let dropped = self.snippets.dnd.step(ui, &view, &mut ids_for)?;
        match dropped {
            Dropped::Within(ids, index) => {
                Some(MoveCmd::Within(ids, crate::reorder::MoveTo::Index(index)))
            }
            Dropped::OnTarget(ids, fid) => {
                let inside = !self.snippets.all && self.snippets.sel_folder == Some(fid);
                (!inside).then_some(MoveCmd::ToFolder(ids, fid))
            }
        }
    }

    /// Make a text snippet in the folder in view (the first one under All snippets) and select
    /// it (⌘N, "New snippet").
    pub(crate) fn new_snippet(&mut self) {
        let folder = if self.snippets.all {
            None
        } else {
            self.snippets.sel_folder
        };
        let mut s = self.store.lock_or_recover();
        let id = s.add_text_snippet(folder, t("New snippet"), "");
        let fid = s.snippet(id).map(|(f, _)| f.id);
        drop(s);
        self.snippets.search.clear();
        self.snippets.sel_snippet = Some(id);
        if !self.snippets.all {
            self.snippets.sel_folder = fid;
        }
        self.tours.observe(crate::tours::TourEvent::SnippetCreated);
    }

    /// One snippet row (spec §4.3): `widgets::list_row` with the number, a tile (the picture
    /// itself for a picture snippet), the title ("Folder › Title" in All snippets), the first
    /// line of its text in `text_tertiary` where there is room, its language badge, and its own
    /// shortcut in the time slot. Read by its title.
    pub(super) fn snippet_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        sn: &Snippet,
        num: usize,
        look: RowLook,
        folder: Option<&str>,
    ) -> egui::Response {
        let RowLook {
            selected,
            outlined,
            rank,
            can_move,
            dragged,
        } = look;
        let pal = th::pal(ctx);
        let title = if sn.title.trim().is_empty() {
            t("Untitled")
        } else {
            sn.title.as_str()
        };
        let title = match folder {
            Some(f) => format!("{f} › {title}"),
            None => title.to_string(),
        };
        let icon = if sn.image.is_some() {
            Icon::Image
        } else if sn.lang.is_some() {
            Icon::Code
        } else {
            Icon::Snippet
        };
        let hotkey = (!sn.hotkey.is_empty()).then(|| crate::platform::pretty_hotkey(&sn.hotkey));
        let tag = sn.lang.map(crate::code::Lang::tag);
        // Practice mode's sample snippets say so (docs/specs/tours.md §5.6).
        let sample = self.is_sample(sn.id);
        // A snippet an AI tool made says so in words (not by colour): "AI", before its language.
        let made_by_ai = sn.made_by_ai();
        let ai_tag = made_by_ai.then(|| match tag {
            Some(lang) => format!("{} · {lang}", t("AI")),
            None => t("AI").to_string(),
        });
        let tag = if sample {
            Some(t("Sample"))
        } else {
            ai_tag.as_deref().or(tag)
        };
        let spoken = if sample {
            tf("{}, sample", &[&title])
        } else if made_by_ai {
            tf("{}, made by AI", &[&title])
        } else {
            title.clone()
        };
        let spoken = match rank {
            Some((n, of)) => tf("{}, {} of {} selected", &[&spoken, &n, &of]),
            None => spoken,
        };
        let resp = w::list_row_named_dragging(
            ui,
            &RowSpec {
                index: Some(num),
                icon,
                tile: TileKind::Neutral,
                title: &title,
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge: tag,
                pinned: false,
                time: hotkey.as_deref(),
                temporary: false,
                selected,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            },
            &spoken,
        );
        let rect = resp.rect;
        let cy = rect.center().y;
        let tile = Rect::from_min_size(
            pos2(
                rect.left() + 4.0 + tok::ROW_BAR.0 + 4.0 + tok::ROW_INDEX_W + 8.0,
                cy - tok::TILE / 2.0,
            ),
            vec2(tok::TILE, tok::TILE),
        );
        let p = ui.painter_at(rect);
        if dragged {
            // The row that is being dragged stays behind, faded.
            p.rect_filled(
                rect,
                CornerRadius::same(th::control_radius()),
                th::alpha(pal.window, 150),
            );
        }
        if outlined {
            // The focus row while others are picked: outlined, not filled.
            p.rect_stroke(
                rect,
                CornerRadius::same(th::control_radius()),
                Stroke::new(1.0, pal.accent_fill),
                egui::StrokeKind::Inside,
            );
        }
        // A picture snippet shows the picture in its tile.
        if sn.image.is_some()
            && let Some(tex) = self.media.texture(ctx, &self.store, sn.id)
        {
            let sz = tex.resolution_vec2();
            let s = (tile.width() / sz.x).max(tile.height() / sz.y);
            let full = Rect::from_center_size(tile.center(), sz * s);
            ui.painter_at(tile).image(
                tex.id(),
                full,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            p.rect_stroke(
                tile,
                CornerRadius::same(th::control_radius()),
                Stroke::new(1.0, pal.border_subtle),
                egui::StrokeKind::Inside,
            );
        }
        // Then the first line of the text after the title, where there is room.
        let line = sn
            .content
            .trim()
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        if sn.image.is_none() && !line.is_empty() && line != title {
            let body = th::font_at(ctx, Step::Body, Weight::Regular);
            let title_x = tile.right() + 8.0;
            let mut right = rect.right() - 8.0 - tok::ROW_TIME_W - 8.0 - tok::ROW_PIN_W - 8.0;
            if let Some(tag) = tag {
                right -=
                    p.layout_no_wrap(
                        tag.to_string(),
                        th::font_at(ctx, Step::Caption, Weight::Medium),
                        Color32::PLACEHOLDER,
                    )
                    .size()
                    .x + 16.0
                        + 8.0;
            }
            let title_w = p
                .layout_no_wrap(title.clone(), body, Color32::PLACEHOLDER)
                .size()
                .x;
            let x = title_x + title_w + 8.0;
            if right - x > 24.0 {
                th::text_elided(
                    &p,
                    pos2(x, cy),
                    Align2::LEFT_CENTER,
                    line,
                    th::font_at(ctx, Step::Label, Weight::Regular),
                    pal.text_tertiary,
                    right - x,
                );
            }
        }
        if let Some((n, _)) = rank {
            // The pick order over the tile: 1, 2, 3…
            paint_pick_badge(&p, tile.center(), n, &pal);
        }
        if let Some(keys) = crate::keymap::quick(num) {
            th::paint_hint_in(ui, rect.shrink2(vec2(4.0, 6.0)), &keys);
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        // The drag handle (⋮⋮) shows while the pointer is on the row; dimmer, with its reason on
        // hover, where reordering is off. It doesn't change the row's layout.
        let hand = Rect::from_min_size(rect.left_top(), vec2(18.0, rect.height()));
        let over_handle = ui.rect_contains_pointer(hand) && resp.hovered();
        if resp.hovered() || resp.has_focus() {
            let color = if can_move {
                pal.text_secondary
            } else {
                th::alpha(pal.text_tertiary, 110)
            };
            for dy in [-4.0, 0.0, 4.0] {
                for dx in [-1.8, 1.8] {
                    p.circle_filled(pos2(rect.left() + 12.0 + dx, cy + dy), 1.1, color);
                }
            }
        }
        if over_handle {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let resp = if over_handle && !can_move {
            resp.on_hover_text_at_pointer(t("Open a folder and clear the search to reorder"))
        } else {
            resp
        };
        if can_move {
            // A screen reader hears that the row can be moved, and how.
            resp.ctx.accesskit_node_builder(resp.id, |n| {
                n.set_description(crate::i18n::tf(
                    "Can be moved: drag it, or press {} or {}",
                    &[
                        &crate::keymap::key_or_none("list.reorder_up"),
                        &crate::keymap::key_or_none("list.reorder_down"),
                    ],
                ));
            });
        }
        // Resting the pointer on a row shows its description here too.
        if sn.description.trim().is_empty() {
            resp
        } else {
            resp.on_hover_text(sn.description.trim())
        }
    }
}

/// How a snippet row is drawn besides its snippet.
#[derive(Clone, Copy)]
pub(super) struct RowLook {
    /// Filled: picked, or the focus row when nothing is picked.
    pub(super) selected: bool,
    /// The focus row while others are picked: only outlined.
    pub(super) outlined: bool,
    /// The place in the pick order, and how many are picked.
    pub(super) rank: Option<(usize, usize)>,
    /// Reordering works here (it doesn't in All, or while searching).
    pub(super) can_move: bool,
    /// The row is being dragged.
    pub(super) dragged: bool,
}

/// The right-click menu's moves: up, down, top, bottom (only where `can_reorder`) and "Move to
/// folder ▸" (anywhere). `block` is the snippet, or the picked ones; `current` its folder.
pub(super) fn move_menu(
    ui: &mut egui::Ui,
    block: &[u64],
    folders: &[Folder],
    current: u64,
    can_reorder: bool,
) -> Option<MoveCmd> {
    let mut cmd = crate::reorder::order_menu(
        ui,
        can_reorder,
        "Open a folder and clear the search to reorder",
    )
    .map(|to| MoveCmd::Within(block.to_vec(), to));
    if let Some(to) = folder_submenu(ui, folders, current) {
        cmd = Some(MoveCmd::ToFolder(block.to_vec(), to));
    }
    cmd
}

/// "Move to folder ▸": a sub-menu of every folder but `current`. Returns the one chosen.
pub(super) fn folder_submenu(ui: &mut egui::Ui, folders: &[Folder], current: u64) -> Option<u64> {
    let mut chosen = None;
    let sub = w::menu_item(
        ui,
        Some(Icon::Folder),
        "Move to folder",
        None,
        w::MenuFlags {
            submenu: true,
            ..Default::default()
        },
    );
    crate::detail::open_submenu_for_picture(ui, &sub, crate::detail::MoreHook::Folder);
    egui::containers::menu::SubMenu::new().show(ui, &sub, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_width(200.0);
        w::menu_header(ui, "Choose a folder");
        for f in folders.iter().filter(|f| f.id != current) {
            if w::menu_item(
                ui,
                Some(Icon::Folder),
                &crate::folder_tree::pick_label(folders, f.id),
                None,
                w::MenuFlags::default(),
            )
            .clicked()
            {
                chosen = Some(f.id);
                ui.close();
            }
        }
    });
    chosen
}

/// Is `id` one of several picked snippets?
pub(super) fn picked_multi(st: &SnippetsState, id: u64) -> bool {
    st.picks.is_multi() && st.picks.contains(id)
}

/// Does a snippet match the search? Its title, its text, its description, or its language.
pub(crate) fn snippet_matches(sn: &Snippet, query: &crate::search::Query) -> bool {
    let q = query.raw();
    q.is_empty()
        || query.matches(&sn.title)
        || query.matches(&sn.content)
        || (!sn.description.is_empty() && query.matches(&sn.description))
        || sn.lang.is_some_and(|l| {
            let ql = q.to_lowercase();
            l.name().to_lowercase() == ql || l.tag() == ql || ql == "code"
        })
}

/// The width of the "New snippet" button.
pub(super) fn new_snippet_width(ui: &egui::Ui) -> f32 {
    let g = ui.painter().layout_no_wrap(
        t("New snippet").to_string(),
        th::font_at(ui.ctx(), Step::Body, Weight::Medium),
        Color32::PLACEHOLDER,
    );
    12.0 + 24.0 + g.size().x + 12.0
}
