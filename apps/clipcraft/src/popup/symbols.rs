//! The Symbols tab of the quick pop-up (#428): emoji and symbols in a grid, to search, browse
//! by group and paste. What there is, how it is searched and ordered is `crate::symbols`; this
//! is the drawing, the keys and the paste.
//!
//! The search box keeps the keyboard focus, as on the other tabs, and the grid has a cursor:
//! ← → ↑ ↓ move it (taken from the box before it sees them), ⏎ pastes the character under it,
//! the copy-only key copies it, ⌘[ ⌘] change group, Tab goes on to the next tab. The cursor cell
//! has the focus ring, so the place is visible without the mouse.

use super::*;
use crate::symbols::{self, Category, Move, Shelf};

/// Cells to a row before the first frame has measured the real number.
pub(super) const DEFAULT_COLUMNS: usize = 9;
/// A cell is as wide and tall as a control, with a little room between cells.
const CELL: f32 = tok::CONTROL_H;
const CELL_GAP: f32 = 4.0;
/// The line under the grid that names the cell under the cursor (when there is no side panel).
const CAPTION_H: f32 = 24.0;
/// The glyph of a cell, and of a group's button.
const CELL_GLYPH: f32 = 20.0;
const SHELF_GLYPH: f32 = 14.0;

/// The grid's own keys in one frame (the keymap's `symbols.*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct GridKeys {
    pub left: bool,
    pub right: bool,
    pub group_prev: bool,
    pub group_next: bool,
}

/// Take the grid's keys. They run before the search box is drawn, so the box does not move its
/// caret on the same press.
pub(super) fn take_grid_keys(ctx: &egui::Context) -> GridKeys {
    ctx.input_mut(|i| {
        use crate::keymap::take_in;
        GridKeys {
            left: take_in(i, "symbols.left", false),
            right: take_in(i, "symbols.right", false),
            group_prev: take_in(i, "symbols.group_prev", false),
            group_next: take_in(i, "symbols.group_next", false),
        }
    })
}

/// The move the keys of this frame ask for.
pub(super) fn move_of(grid: GridKeys, keys: &PopupKeys) -> Option<Move> {
    if grid.left {
        Some(Move::Left)
    } else if grid.right {
        Some(Move::Right)
    } else if keys.up {
        Some(Move::Up)
    } else if keys.down {
        Some(Move::Down)
    } else {
        None
    }
}

/// The font of a glyph: the grid's own fonts once they are installed (a test's bare context has
/// only egui's).
fn glyph_font(ctx: &egui::Context, size: f32, emoji: bool) -> egui::FontId {
    if th::fonts_installed(ctx) {
        crate::fonts::grid_font(size, emoji)
    } else {
        egui::FontId::proportional(size)
    }
}

/// The code points of a text, "U+2764 U+FE0F".
pub(super) fn code_points(text: &str) -> String {
    text.chars()
        .map(|c| format!("U+{:04X}", u32::from(c)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The keys of the strip over the pop-up while ⌘ is held, on this tab.
pub(super) fn strip_lines(auto_paste: bool) -> Vec<(String, &'static str)> {
    let t = crate::i18n::t;
    let mut out = Vec::new();
    out.extend(
        crate::keymap::shown("list.use").map(|k| (k, t(crate::app::enter_label(auto_paste)))),
    );
    out.extend(crate::keymap::shown("list.copy_only").map(|k| (k, t("Copy only"))));
    out.extend(
        crate::keymap::pair_label("symbols.left", "symbols.right")
            .map(|k| (k, t("Move over the Symbols grid"))),
    );
    out.extend(
        crate::keymap::pair_label("symbols.group_prev", "symbols.group_next")
            .map(|k| (k, t("Previous / next group of symbols"))),
    );
    out.extend(
        crate::keymap::shown("popup.switch").map(|k| (k, t("History / Snippets / Symbols"))),
    );
    out.extend(crate::keymap::shown("list.escape").map(|k| (k, t("Close"))));
    out
}

/// The group buttons, side by side: the recent characters and the 14 groups, each a glyph with
/// its name as the tooltip and for a screen reader. Returns the one chosen.
fn shelf_row(ui: &mut egui::Ui, current: Shelf) -> Option<Shelf> {
    let ctx = ui.ctx().clone();
    let pal = th::pal(&ctx);
    let shelves: Vec<Shelf> = Shelf::all().collect();
    let gap = 2.0;
    let width = ((ui.available_width() - gap * (shelves.len() as f32 - 1.0))
        / shelves.len() as f32)
        .floor()
        .clamp(20.0, CELL);
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for shelf in shelves {
            let (rect, resp) = ui.allocate_exact_size(vec2(width, tok::CHIP_H), Sense::click());
            let on = shelf == current;
            let fill = if on {
                Some(pal.selected)
            } else if resp.hovered() {
                Some(pal.hover)
            } else {
                None
            };
            if let Some(fill) = fill {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(tok::R_BADGE), fill);
            }
            let colour = if on {
                pal.text_primary
            } else {
                pal.text_secondary
            };
            let name = match shelf {
                Shelf::Recent => {
                    crate::icons::paint_at(
                        ui.painter(),
                        Icon::History,
                        rect.center(),
                        SHELF_GLYPH,
                        colour,
                    );
                    crate::i18n::t("Recent")
                }
                Shelf::Group(c) => {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        c.glyph(),
                        glyph_font(&ctx, SHELF_GLYPH, c.is_emoji()),
                        colour,
                    );
                    c.label()
                }
            };
            if on {
                // The chosen group is also marked by a bar, never by colour alone.
                let bar = Rect::from_min_size(
                    pos2(rect.left() + 4.0, rect.bottom() - 2.0),
                    vec2((rect.width() - 8.0).max(4.0), 2.0),
                );
                ui.painter()
                    .rect_filled(bar, CornerRadius::same(tok::R_BAR), pal.accent_fill);
            }
            th::accessible(
                ui,
                &resp,
                rect,
                tok::R_BADGE,
                egui::Role::Tab,
                name,
                Some(on),
            );
            let resp = resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(name);
            if resp.clicked() {
                chosen = Some(shelf);
            }
        }
    });
    chosen
}

impl ShelfApp {
    /// The Symbols tab for one frame: keys, then layout.
    pub(super) fn popup_symbols_ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        st: &store::Settings,
    ) {
        let pal = th::pal(ctx);
        let code = crate::i18n::current_language().code();
        // ---------------------------------------------------------------- keys
        let ask_open = self.ask_open();
        let Some((search_text, find_shown)) = self
            .popup
            .open
            .as_ref()
            .map(|p| (p.search.clone(), p.find_shown))
        else {
            return;
        };
        let (keys, grid) = if ask_open {
            (PopupKeys::default(), GridKeys::default())
        } else {
            (
                take_popup_keys_with(
                    ctx,
                    &search_text,
                    PopupNav {
                        nav: crate::keys::Nav {
                            vim: st.vim_keys,
                            field_hidden: !(st.popup_show_search || find_shown),
                        },
                        back: None,
                    },
                ),
                take_grid_keys(ctx),
            )
        };
        // Anything but moving ends "paste when I let go" (#231), and so does a click.
        if keys.is_more_than_moving() || ctx.input(|i| i.pointer.any_pressed()) {
            self.popup_release_off();
        }
        if keys.find
            && let Some(pp) = &mut self.popup.open
        {
            pp.find_shown = true;
            pp.focus_search = true;
        }
        let field_on =
            st.popup_show_search || self.popup.open.as_ref().is_some_and(|p| p.find_shown);
        self.popup_hidden_search(ctx, field_on);

        // The group the grid shows while nothing is searched.
        let searching = self
            .popup
            .open
            .as_ref()
            .is_some_and(|p| !p.search.trim().is_empty());
        if !searching && let Some(pp) = &mut self.popup.open {
            let delta = i32::from(grid.group_next) - i32::from(grid.group_prev);
            if delta != 0 {
                pp.shelf = pp.shelf.step(delta);
                pp.sel = 0;
            }
        }
        let Some((query, shelf, columns)) = self
            .popup
            .open
            .as_ref()
            .map(|p| (p.search.clone(), p.shelf, p.grid_cols))
        else {
            return;
        };
        let shown = symbols::shown(&query, shelf, code, &st.recent_symbols);
        let n = shown.len();

        let mut scroll_sel = false;
        let mut esc = keys.esc;
        let mut want_tab: Option<PopupTab> = None;
        if let Some(pp) = &mut self.popup.open {
            scroll_sel = std::mem::take(&mut pp.reveal_sel);
            if let Some(m) = move_of(grid, &keys)
                && n > 0
            {
                pp.sel = symbols::step(pp.sel, n, columns, m);
                scroll_sel = true;
            }
            pp.sel = pp.sel.min(n.saturating_sub(1));
            if keys.tab {
                want_tab = Some(pp.tab.step(1, true));
            } else if let Some(d) = keys.go_tab {
                want_tab = Some(pp.tab.step(d, false)).filter(|t| *t != pp.tab);
            }
            if want_tab.is_some() {
                esc = false;
            }
        }
        if let Some(tab) = want_tab {
            if let Some(pp) = &mut self.popup.open {
                pp.tab = tab;
                pp.sel = 0;
                pp.focus_search = true;
            }
            // The other tab draws from the next frame on.
            let whole = ui.max_rect();
            ui.painter()
                .rect_filled(whole, CornerRadius::ZERO, pal.window);
            popup_edge(ui, whole);
            ctx.request_repaint();
            return;
        }
        if esc {
            if searching {
                if let Some(pp) = &mut self.popup.open {
                    pp.search.clear();
                    pp.sel = 0;
                }
            } else if self.own_field_active() {
                // Esc from the pop-up that came from a field: back to that field, as it was.
                self.restore_full_layout(ctx);
                return;
            } else {
                self.dismiss_popup(ctx);
                return;
            }
        }
        let sel = self
            .popup
            .open
            .as_ref()
            .map_or(0, |p| p.sel)
            .min(n.saturating_sub(1));
        if keys.preview {
            let on = !self.popup.open.as_ref().is_some_and(|p| p.preview);
            self.set_popup_preview(ctx, on);
        }
        if keys.clear {
            self.request_clear(ctx);
            return;
        }
        if keys.settings {
            self.tab = crate::app::Tab::Settings;
            self.show_full(ctx);
            return;
        }
        if keys.help {
            self.open_help();
            self.show_full(ctx);
            return;
        }
        let mut pick: Option<(usize, How)> = None;
        if let Some(k) = keys.quick
            && k < n
        {
            pick = Some((k, How::Use));
        }
        if (keys.enter || keys.plain_enter || keys.copy_only) && n > 0 {
            let how = if keys.copy_only {
                How::CopyOnly
            } else {
                How::Use
            };
            pick = Some((sel, how));
        }

        // ---------------------------------------------------------------- layout
        let preview_on = self.popup.open.as_ref().is_some_and(|p| p.preview);
        let whole = ui.max_rect();
        ui.painter()
            .rect_filled(whole, CornerRadius::ZERO, pal.window);
        let mut ask: Option<Ask> = None;
        let side = (preview_on && n > 0).then(|| {
            egui::Panel::right("popup-preview")
                .exact_size(PREVIEW_W)
                .resizable(false)
                .frame(egui::Frame::new().fill(th::surface_fill(ctx)))
                .show(ui, |ui| ui.max_rect())
                .inner
        });
        let footer = st.popup_show_footer.then(|| {
            egui::Panel::bottom("popup-footer")
                .exact_size(tok::CONTROL_H + 9.0)
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show(ui, |ui| ui.max_rect())
                .inner
        });
        let mut new_columns = columns;
        let mut chosen_shelf: Option<Shelf> = None;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin {
                        left: EDGE as i8,
                        right: EDGE as i8,
                        top: EDGE as i8,
                        bottom: 4,
                    }),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = GAP;
                widgets::live_region(ui);
                if field_on {
                    self.popup.header(
                        ui,
                        PopupTab::Symbols,
                        None,
                        preview_on,
                        &st.recent_symbols,
                        &mut ask,
                    );
                } else if !query.is_empty() {
                    self.popup.filter_chip(ui, &query);
                }
                if !searching {
                    chosen_shelf = shelf_row(ui, shelf);
                }
                let caption_h = if side.is_none() && n > 0 {
                    CAPTION_H + GAP
                } else {
                    0.0
                };
                let height = (ui.available_height() - caption_h).max(CELL);
                let mut sel_rect: Option<Rect> = None;
                let list = egui::ScrollArea::vertical()
                    .id_salt(("symbols-grid", searching, shelf_key(shelf)))
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // A 2-point inset inside the clip, so focus rings are whole (spec §7.1).
                        egui::Frame::new()
                            .inner_margin(egui::Margin::same(2))
                            .show(ui, |ui| {
                                if n == 0 {
                                    self.symbols_empty(ui, searching, shelf);
                                    return;
                                }
                                let avail = ui.available_width();
                                let per_row = (((avail + CELL_GAP) / (CELL + CELL_GAP)).floor()
                                    as usize)
                                    .max(1);
                                new_columns = per_row;
                                ui.spacing_mut().item_spacing = vec2(CELL_GAP, CELL_GAP);
                                for (row, cells) in shown.chunks(per_row).enumerate() {
                                    ui.horizontal(|ui| {
                                        for (col, entry) in cells.iter().enumerate() {
                                            let at = row * per_row + col;
                                            let resp =
                                                self.symbol_cell(ui, *entry, at == sel, code);
                                            if at == sel {
                                                sel_rect = Some(resp.rect);
                                                if scroll_sel {
                                                    crate::shell::reveal_above_strip(ui, resp.rect);
                                                }
                                            }
                                            let moved = resp.hovered()
                                                && ctx.input(|i| {
                                                    i.pointer.delta() != egui::Vec2::ZERO
                                                });
                                            if (moved || resp.gained_focus())
                                                && let Some(pp) = &mut self.popup.open
                                            {
                                                pp.sel = at;
                                            }
                                            if resp.clicked() {
                                                pick = Some((at, How::Use));
                                            }
                                        }
                                    });
                                }
                                crate::shell::pad_for_strip(ui);
                            });
                    });
                crate::tour_ui::register_rect(
                    ui,
                    crate::tour_ui::Anchor::PopupList,
                    list.inner_rect,
                );
                th::bottom_fade_keeping(ui, &list, pal.window, sel_rect);
                if caption_h > 0.0
                    && let Some(entry) = shown.get(sel)
                {
                    caption(ui, *entry, code);
                }
            });
        if let Some(pp) = &mut self.popup.open {
            pp.grid_cols = new_columns;
            if let Some(s) = chosen_shelf {
                pp.shelf = s;
                pp.sel = 0;
                pp.focus_search = true;
            }
        }
        if let Some(rect) = side {
            self.symbols_side_panel(ui, ctx, rect, shown.get(sel).copied(), st, code);
            if self.popup.open.is_none() {
                return; // used, or handed over to the full window
            }
        }
        if let Some(rect) = footer {
            self.popup_footer(ui, rect, st.confirm_clear, &mut ask);
        }
        self.popup_strip(
            ctx,
            whole,
            strip_lines(crate::app::pastes_on_choosing(st.auto_paste)),
            crate::app::pastes_on_choosing(st.auto_paste),
            footer,
            &mut ask,
        );
        popup_edge(ui, whole);
        if self.popup_answer(ctx, ask, preview_on) {
            return;
        }
        if let Some((i, how)) = pick
            && let Some(entry) = shown.get(i)
        {
            self.use_symbol(ctx, *entry, how);
        }
    }

    /// One cell of the grid: the character, with the cursor's fill and ring when it is the one
    /// under the cursor. Named for a screen reader by its name in the app's language.
    fn symbol_cell(
        &mut self,
        ui: &mut egui::Ui,
        entry: usize,
        cursor: bool,
        code: &str,
    ) -> egui::Response {
        let pal = th::pal(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
        let item = symbols::entries()[entry];
        let label = symbols::name(entry, code);
        if ui.is_rect_visible(rect) {
            let fill = if cursor {
                Some(pal.selected)
            } else if resp.hovered() {
                Some(pal.hover)
            } else {
                None
            };
            if let Some(fill) = fill {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(tok::R_BADGE), fill);
            }
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                item.shown(),
                glyph_font(ui.ctx(), CELL_GLYPH, item.category.is_emoji()),
                pal.text_primary,
            );
            if cursor {
                th::paint_focus_ring(ui.painter(), rect, tok::R_BADGE);
            }
        }
        th::accessible(
            ui,
            &resp,
            rect,
            tok::R_BADGE,
            egui::Role::Button,
            label,
            Some(cursor),
        );
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label)
    }

    /// Nothing to show: no match for the search, or nothing used yet.
    fn symbols_empty(&mut self, ui: &mut egui::Ui, searching: bool, shelf: Shelf) {
        let t = crate::i18n::t;
        let (icon, title, text) = match (searching, shelf) {
            _ if !symbols::available() => (Icon::Warning, t("Symbols could not be loaded"), ""),
            (true, _) => (Icon::Search, t("No matches"), ""),
            (false, _) => (
                Icon::History,
                t("Nothing used yet"),
                t("Emoji and symbols you paste from here show up first."),
            ),
        };
        ui.add_space(((ui.available_height() - 120.0) / 2.0).max(16.0));
        let mut clear = false;
        widgets::empty_state(ui, icon, title, text, |ui| {
            if searching {
                clear = widgets::button(ui, Kind::Secondary, "Clear search").clicked();
            }
        });
        if clear && let Some(pp) = &mut self.popup.open {
            pp.search.clear();
            pp.sel = 0;
            pp.focus_search = true;
        }
    }

    /// The detail panel on the right: the character large, its name, group and code points, and
    /// the two buttons that use it.
    fn symbols_side_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: Rect,
        entry: Option<usize>,
        st: &store::Settings,
        code: &str,
    ) {
        let pal = th::pal(ctx);
        ui.painter().vline(
            rect.left(),
            rect.y_range(),
            Stroke::new(
                1.0,
                if pal.theme == th::ColorTheme::HighContrast {
                    pal.border_control
                } else {
                    pal.border_subtle
                },
            ),
        );
        let Some(entry) = entry else { return };
        let item = symbols::entries()[entry];
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min))
                .id_salt("popup-detail"),
        );
        child.shrink_clip_rect(rect);
        let mut how = None;
        egui::Frame::new()
            .inner_margin(egui::Margin::same(PAD as i8))
            .show(&mut child, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 12.0;
                let (glyph_rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
                ui.painter()
                    .rect_filled(glyph_rect, CornerRadius::same(tok::R_CARD), pal.surface);
                ui.painter().text(
                    glyph_rect.center(),
                    Align2::CENTER_CENTER,
                    item.shown(),
                    glyph_font(ctx, 56.0, item.category.is_emoji()),
                    pal.text_primary,
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(symbols::name(entry, code))
                            .font(th::font_at(ctx, Step::Heading, Weight::Medium))
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    widgets::badge(ui, item.category.label(), BadgeKind::Neutral);
                    ui.label(
                        RichText::new(code_points(item.text))
                            .font(th::font_at(ctx, Step::Mono, Weight::Regular))
                            .color(pal.text_secondary),
                    );
                });
                how = ui
                    .horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        crate::app::use_buttons(ui, crate::app::pastes_on_choosing(st.auto_paste))
                    })
                    .inner;
            });
        if let Some(how) = how {
            self.use_symbol(ctx, entry, how);
        }
    }

    /// Use a character: put it on the clipboard (marked as seen, so the watcher never saves it
    /// in the history), paste it into the app in front when that is wanted, and remember it as
    /// recently used. The same rules as a snippet (`How`): the pop-up steps aside first.
    fn use_symbol(&mut self, ctx: &egui::Context, entry: usize, how: How) {
        let Some(item) = symbols::entries().get(entry).copied() else {
            return;
        };
        // Practice mode only pretends: no clipboard, no key press (docs/specs/tours.md §4.3).
        if self.practising() {
            self.toasts
                .info(ctx, crate::i18n::t("Practice: nothing was pasted"));
            self.restore_full_layout(ctx);
            return;
        }
        let paste = match how {
            How::Use => {
                crate::app::pastes_on_choosing(self.store.lock_or_recover().settings.auto_paste)
            }
            How::CopyOnly => false,
            How::Paste => true,
        };
        if self.set_clipboard_text(item.text, false) {
            {
                let mut s = self.store.lock_or_recover();
                symbols::remember(&mut s.settings.recent_symbols, item.text);
                s.touch();
            }
            self.after_use(ctx, paste, 0);
        } else {
            self.toasts.clipboard_error(ctx);
        }
        if self.popup.open.is_some() {
            if !paste {
                self.hide_window(ctx);
            }
            self.restore_full_layout(ctx);
        }
    }
}

/// The line under the grid: the name of the cell under the cursor, and its code points.
fn caption(ui: &mut egui::Ui, entry: usize, code: &str) {
    let pal = th::pal(ui.ctx());
    let item = symbols::entries()[entry];
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), CAPTION_H), Sense::hover());
    let points = code_points(item.text);
    let mono = th::font_at(ui.ctx(), Step::Mono, Weight::Regular);
    let width = ui
        .painter()
        .layout_no_wrap(points.clone(), mono.clone(), pal.text_secondary)
        .size()
        .x;
    ui.painter().text(
        pos2(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        points,
        mono,
        pal.text_secondary,
    );
    th::text_elided(
        ui.painter(),
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        symbols::name(entry, code),
        th::font_at(ui.ctx(), Step::Label, Weight::Regular),
        pal.text_primary,
        (rect.width() - width - GAP).max(0.0),
    );
}

/// A number that tells shelves apart in an id.
fn shelf_key(shelf: Shelf) -> u8 {
    match shelf {
        Shelf::Recent => 0,
        Shelf::Group(c) => 1 + Category::ALL.iter().position(|x| *x == c).unwrap_or(0) as u8,
    }
}

#[cfg(test)]
mod tests;
