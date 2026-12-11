//! The detail panel of History (spec §6.1), built to be shared with the pop-up (phase 7): a
//! header (kind tile, kind title, one badge), one fixed row of actions (Paste · Copy only · Pin ·
//! More actions · · · Delete), the content in a box, then the details as a definition list
//! (Copied, Last used, Times used, Size, From).
//!
//! The panel is laid out in two steps so that Tab reaches it after the list (spec §7.1, `12-02`):
//! `reserve` takes its place on the right before the list is drawn, and its content is drawn
//! into that place once the list is done. Its width can be dragged as before (Q9), with a handle
//! that the mouse finds but Tab skips.

use crate::app::{How, LangChoice, Pick, ShelfApp, enter_label, second_use};
use crate::icons::Icon;
use crate::store::{self, Clip, ClipData, Folder, now_secs};
use crate::sync::LockExt;
use crate::theme::{self as th, Hint, Step, Weight, tok};
use crate::tour_ui::{Anchor, TourAnchor};
use crate::widgets::{self, BadgeKind, Kind, MenuFlags, TileKind};
use clipcraft_color::{self as color, Rgba};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, pos2, vec2,
};

/// Space between the action row's buttons and between the panel's blocks.
pub const GAP: f32 = 8.0;
/// The panel's padding (spec §6.1).
pub const PAD: f32 = 16.0;
/// The details' label column (`META_LABEL`, spec §2.3) and the gap after it.
pub const META_LABEL: f32 = 104.0;
pub const META_GAP: f32 = 12.0;
/// Space between the blocks of a panel (the header, the action row, the content, the details).
pub const BLOCK_GAP: f32 = 12.0;
/// Space between a field's label and its control.
pub const FIELD_GAP: f32 = 4.0;
/// Space between the lines of the details.
pub const META_ROW_GAP: f32 = 6.0;

// ------------------------------------------------------------------ where the panel goes

fn width_id() -> egui::Id {
    egui::Id::unique("detail-panel-width")
}

/// The panel's width in a content area `width` points wide: what was dragged to, or 340 (300 in
/// a narrow window), kept between `shell::detail_size`'s bounds.
pub fn panel_width(ctx: &egui::Context, width: f32) -> f32 {
    let (default, min, max) = crate::shell::detail_size(width);
    ctx.data_mut(|d| d.get_persisted::<f32>(width_id()))
        .unwrap_or(default)
        .clamp(min, max.max(min))
}

/// Take the detail panel's place at the right of `ui` (its fill and the hairline on its left),
/// before the list is drawn. Returns the panel's rect; draw its content later with `contents`.
pub fn reserve(ui: &mut Ui, id: &str) -> Rect {
    let w = panel_width(ui.ctx(), ui.ctx().content_rect().width());
    egui::Panel::right(id.to_owned())
        .resizable(false)
        .exact_size(w)
        .frame(egui::Frame::new().fill(th::surface_fill(ui.ctx())))
        .show(ui, |ui| ui.max_rect())
        .inner
}

/// The panel's content, drawn into `rect` (from `reserve`) after the list, padded by 16 and
/// scrolling when it is taller than the room above the shortcut strip. Then the drag handle on
/// its left edge.
pub fn contents<R>(ui: &mut Ui, rect: Rect, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min))
            .id_salt(id),
    );
    child.shrink_clip_rect(rect);
    let r = egui::ScrollArea::vertical()
        .id_salt((id, "scroll"))
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(PAD as i8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let r = add(ui);
                    // Room at the end while the shortcut strip covers the bottom (spec §5.3).
                    crate::shell::pad_for_strip(ui);
                    r
                })
                .inner
        })
        .inner;
    resize_handle(ui, rect);
    r
}

/// The drag handle on the panel's left edge: hover and drag only (not a Tab stop, so Tab goes
/// from the list straight to the panel's buttons).
fn resize_handle(ui: &mut Ui, panel: Rect) {
    let ctx = ui.ctx().clone();
    let handle = Rect::from_center_size(
        pos2(panel.left(), panel.center().y),
        vec2(6.0, panel.height()),
    );
    let resp = ui.interact(
        handle,
        egui::Id::unique("detail-panel-resize"),
        Sense::DRAG | Sense::HOVER,
    );
    if resp.hovered() || resp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        let pal = th::pal(&ctx);
        ui.painter().with_clip_rect(handle.expand(1.0)).vline(
            panel.left(),
            panel.y_range(),
            Stroke::new(2.0, pal.accent_fill),
        );
    }
    if let (true, Some(p)) = (resp.dragged(), resp.interact_pointer_pos()) {
        let (_, min, max) = crate::shell::detail_size(ctx.content_rect().width());
        let w = (panel.right() - p.x).clamp(min, max.max(min));
        ctx.data_mut(|d| d.insert_persisted(width_id(), w));
        ctx.request_repaint();
    }
}

// ------------------------------------------------------------------ the action row

/// What fits in the action row (#28), from least to most.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum RowFit {
    /// The main button, Pin and More actions (which holds the second use button and Delete).
    Tight,
    /// Both use buttons, Pin and More actions (which holds Delete).
    NoDelete,
    /// Everything, with Delete at the end of the row.
    All,
}

impl RowFit {
    /// Which of the row fits in `room` points, given the width of Pin (`None`: the row has no
    /// Pin, so neither it nor its gap is counted), the main button, the second one and More
    /// actions. Pin and Delete are 32-point icon buttons, 8 apart.
    pub fn for_room(room: f32, pin: Option<f32>, main: f32, second: f32, more: f32) -> RowFit {
        let icon = tok::CONTROL_H;
        let tight = main + more + GAP + pin.map_or(0.0, |w| w + GAP);
        let no_delete = tight + second + GAP;
        if room >= no_delete + icon + GAP {
            RowFit::All
        } else if room >= no_delete {
            RowFit::NoDelete
        } else {
            RowFit::Tight
        }
    }
}

/// What fits in `room` points of the action row, measured with the fonts the buttons use.
pub fn row_fit_in(ui: &Ui, room: f32, auto_paste: bool, pin: bool) -> RowFit {
    let main = widgets::button_width(ui, enter_label(auto_paste));
    let second = widgets::button_width(ui, second_use(auto_paste).0);
    RowFit::for_room(
        room,
        pin.then_some(tok::CONTROL_H),
        main,
        second,
        tok::CONTROL_H,
    )
}

/// What was pressed in the action row.
#[derive(Default)]
pub(crate) struct RowPress {
    pub how: Option<How>,
    pub pin: bool,
    pub delete: bool,
    /// More actions opened this frame (it wasn't open the frame before).
    pub more_opened: bool,
}

/// What the action row shows besides the use buttons and More actions (spec §5.2).
pub(crate) struct RowOptions<'a> {
    /// `Some(pinned)`: a Pin button, on when `pinned`. `None`: no Pin button.
    pub pin: Option<bool>,
    /// What Delete is called ("Delete", "Remove from history"); the button translates it.
    pub delete: &'a str,
    /// Delete is waiting for its answer: its button shows it.
    pub asking: bool,
}

/// The action row (#28, spec §6.1), the same for every item: Paste (Primary; "Copy" when pasting
/// isn't automatic), Copy only (Secondary), Pin (when `opts.pin` says so), More actions, and
/// Delete at the far right (a neutral icon that turns danger on hover). In a narrow panel Delete,
/// then the second use button, move into More actions. `more` adds the item's own actions to that
/// menu.
pub(crate) fn action_row(
    ui: &mut Ui,
    auto_paste: bool,
    opts: &RowOptions,
    more: impl FnOnce(&mut Ui),
) -> RowPress {
    let t = crate::i18n::t;
    let delete = opts.delete;
    let mut press = RowPress::default();
    let fit = row_fit_in(ui, ui.available_width(), auto_paste, opts.pin.is_some());
    let pal = th::pal(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if widgets::button(ui, Kind::Primary, enter_label(auto_paste))
            .hint_action("list.use")
            .tour_anchor(Anchor::DetailPaste)
            .clicked()
        {
            press.how = Some(How::Use);
        }
        if fit >= RowFit::NoDelete {
            let (label, how) = second_use(auto_paste);
            let r = widgets::button(ui, Kind::Secondary, label);
            let r = if auto_paste {
                r.hint_action("list.copy_only")
                    .on_hover_text(t("Copy it without pasting"))
            } else {
                r.on_hover_text(t("Copy, step aside and paste into the app you were using"))
            };
            if r.clicked() {
                press.how = Some(how);
            }
        }
        if let Some(pinned) = opts.pin {
            let pin = if pinned { "Unpin" } else { "Pin" };
            if widgets::icon_button_with(ui, Icon::Pin, pin, pinned, false)
                .hint_action("history.pin")
                .tour_anchor(Anchor::DetailPin)
                .clicked()
            {
                press.pin = true;
            }
        }
        let button =
            widgets::icon_button(ui, Icon::More, "More actions").tour_anchor(Anchor::DetailMore);
        let menu = egui::Popup::menu(&button)
            .frame(widgets::menu_frame(&pal))
            .info(egui::UiStackInfo::new(egui::UiKind::Menu))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(232.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                if fit == RowFit::Tight {
                    let (label, second) = second_use(auto_paste);
                    let keys = auto_paste
                        .then(|| crate::keymap::shown("list.copy_only"))
                        .flatten();
                    let icon = if auto_paste { Icon::Copy } else { Icon::Paste };
                    if widgets::menu_item(
                        ui,
                        Some(icon),
                        label,
                        keys.as_deref(),
                        MenuFlags::default(),
                    )
                    .clicked()
                    {
                        press.how = Some(second);
                        ui.close();
                    }
                    widgets::menu_separator(ui);
                }
                more(ui);
                if fit < RowFit::All {
                    widgets::menu_separator(ui);
                    if widgets::menu_item(
                        ui,
                        Some(Icon::Trash),
                        delete,
                        crate::keymap::shown("list.delete").as_deref(),
                        MenuFlags {
                            danger: true,
                            ..Default::default()
                        },
                    )
                    .clicked()
                    {
                        press.delete = true;
                        ui.close();
                    }
                }
            });
        // The first frame the menu is open (the `detail` tour waits for it).
        let open_key = button.id.with("tour-more-open");
        let open = menu.is_some();
        let was = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(open_key).unwrap_or(false));
        ui.ctx().data_mut(|d| d.insert_temp(open_key, open));
        press.more_opened = open && !was;
        if fit == RowFit::All {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if crate::snippets_ui::delete_button(ui, delete, opts.asking)
                    .hint_action("list.delete")
                    .tour_anchor(Anchor::DetailBin)
                    .clicked()
                {
                    press.delete = true;
                }
            });
        }
    });
    press
}

// ------------------------------------------------------------------ the parts of the panel

/// What the header's tile shows.
pub enum Tile<'a> {
    Icon(Icon, TileKind),
    Picture(&'a egui::TextureHandle),
    Swatch(Rgba),
}

/// Paint a 24-point tile: a kind tile, a picture clipped to the tile, or a colour swatch (the last
/// two with a `border_subtle` edge).
pub fn paint_tile(p: &egui::Painter, rect: Rect, tile: &Tile) {
    let pal = th::pal(p.ctx());
    let r = CornerRadius::same(th::control_radius());
    match tile {
        Tile::Icon(icon, kind) => widgets::kind_tile(p, rect, *icon, *kind),
        Tile::Picture(tex) => {
            // The middle square of the picture, so it fills the tile without stretching.
            let sz = tex.size_vec2();
            let side = sz.x.min(sz.y).max(1.0);
            let uv = Rect::from_center_size(
                pos2(0.5, 0.5),
                vec2(side / sz.x.max(1.0), side / sz.y.max(1.0)),
            );
            p.add(
                egui::epaint::RectShape::filled(rect, r, Color32::WHITE).with_texture(tex.id(), uv),
            );
            p.rect_stroke(
                rect,
                r,
                Stroke::new(1.0, pal.border_subtle),
                StrokeKind::Inside,
            );
        }
        Tile::Swatch(c) => {
            if !c.is_opaque() {
                checkerboard(p, rect, r);
            }
            // egui keeps colours premultiplied; this does that.
            p.rect_filled(rect, r, Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a));
            p.rect_stroke(
                rect,
                r,
                Stroke::new(1.0, pal.border_subtle),
                StrokeKind::Inside,
            );
        }
    }
}

/// The light and grey squares behind a see-through colour (#219), cut to the rounded corners of
/// the swatch they are in.
fn checkerboard(p: &egui::Painter, rect: Rect, radius: CornerRadius) {
    let cell = clipcraft_color::checker_cell(rect.width().min(rect.height()));
    let (cols, rows) = (
        (rect.width() / cell).ceil() as u32,
        (rect.height() / cell).ceil() as u32,
    );
    for row in 0..rows {
        for col in 0..cols {
            let min = rect.min + vec2(col as f32 * cell, row as f32 * cell);
            let cell_rect = Rect::from_min_max(min, (min + Vec2::splat(cell)).min(rect.max));
            let grey = clipcraft_color::CHECKER[((col + row) % 2) as usize];
            // Only the squares in a corner of the swatch share its rounding.
            let (left, top) = (col == 0, row == 0);
            let (right, bottom) = (col + 1 == cols, row + 1 == rows);
            let part = |on: bool, r: u8| if on { r } else { 0 };
            let r = CornerRadius {
                nw: part(left && top, radius.nw),
                ne: part(right && top, radius.ne),
                sw: part(left && bottom, radius.sw),
                se: part(right && bottom, radius.se),
            };
            p.rect_filled(cell_rect, r, Color32::from_gray(grey));
        }
    }
}

/// The most a badge may take of the header's width (spec §5.1): a folder's name is the
/// person's own text, so a long one is cut with "…" and shown whole in a tooltip.
pub const BADGE_MAX_W: f32 = 120.0;
/// The least the title keeps, whatever the badges say.
pub const TITLE_MIN_W: f32 = 40.0;
/// A badge too narrow for this (its padding and one letter) is not shortened any further.
const BADGE_MIN_W: f32 = 32.0;
/// The room a badge's text leaves around it (8 on each side).
const BADGE_PAD: f32 = 16.0;

/// The widths of the header's badges, given the width each one wants (`natural`, padding
/// included) and the room they share (`room`, the gaps included, after the title's minimum):
/// each is capped at [`BADGE_MAX_W`], and when they still do not fit the widest gives way first.
pub fn badge_widths(natural: &[f32], room: f32) -> Vec<f32> {
    let mut w: Vec<f32> = natural.iter().map(|n| n.min(BADGE_MAX_W)).collect();
    let budget = (room - GAP * w.len() as f32).max(0.0);
    let mut over = w.iter().sum::<f32>() - budget;
    while over > 0.01 {
        let widest = w.iter().copied().fold(0.0_f32, f32::max);
        let next = w
            .iter()
            .copied()
            .filter(|x| *x < widest - 0.01)
            .fold(BADGE_MIN_W, f32::max);
        if widest <= BADGE_MIN_W + 0.01 {
            break;
        }
        let at_widest = w.iter().filter(|x| **x >= widest - 0.01).count() as f32;
        // Bring every widest one down to the next, or by what is left over.
        let step = (widest - next).min(over / at_widest);
        for x in w.iter_mut().filter(|x| **x >= widest - 0.01) {
            *x -= step;
        }
        over -= step * at_widest;
    }
    w
}

/// `text` cut with "…" so that it is no wider than `max` points in `font`; the text itself when
/// it fits.
fn cut_to_width(p: &egui::Painter, text: &str, font: &egui::FontId, max: f32) -> String {
    let width = |s: &str| {
        p.layout_no_wrap(s.to_string(), font.clone(), Color32::PLACEHOLDER)
            .size()
            .x
    };
    if width(text) <= max {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cut: String = chars[..mid].iter().collect::<String>() + "…";
        if width(&cut) <= max {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let kept: String = chars[..lo].iter().collect();
    format!("{}…", kept.trim_end())
}

/// The header: the tile, the title (`Heading`, cut with "…") and up to two badges at the right,
/// `badges[0]` at the right edge and the next one to its left (spec §5.1). A badge is at most
/// [`BADGE_MAX_W`] wide (a longer text is cut, with the whole text in its tooltip) and the title
/// keeps at least [`TITLE_MIN_W`]. Returns the rectangle the title may use.
pub fn header(ui: &mut Ui, tile: &Tile, title: &str, badges: &[(&str, BadgeKind)]) -> Rect {
    let pal = th::pal(ui.ctx());
    let (row, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), tok::CONTROL_H), Sense::hover());
    let t = Rect::from_min_size(
        pos2(row.left(), row.center().y - tok::TILE / 2.0),
        Vec2::splat(tok::TILE),
    );
    paint_tile(ui.painter(), t, tile);
    let badge_font = th::font_at(ui.ctx(), Step::Caption, Weight::Medium);
    let badges = &badges[..badges.len().min(2)];
    let natural: Vec<f32> = badges
        .iter()
        .map(|(text, _)| {
            ui.painter()
                .layout_no_wrap(text.to_string(), badge_font.clone(), pal.text_primary)
                .size()
                .x
                + BADGE_PAD
        })
        .collect();
    let room = (row.right() - (t.right() + 12.0) - TITLE_MIN_W).max(0.0);
    let widths = badge_widths(&natural, room);
    let mut right = row.right();
    for (&(text, kind), (&w, &nat)) in badges.iter().zip(widths.iter().zip(&natural)) {
        let cut = nat > w + 0.01;
        let shown = if cut {
            cut_to_width(ui.painter(), text, &badge_font, w - BADGE_PAD)
        } else {
            text.to_string()
        };
        let b = Rect::from_min_size(
            pos2(right - w, row.center().y - tok::BADGE_H / 2.0),
            vec2(w, tok::BADGE_H),
        );
        ui.scope_builder(UiBuilder::new().max_rect(b), |ui| {
            let r = widgets::badge(ui, &shown, kind);
            if cut {
                r.on_hover_text(text);
            }
        });
        right = b.left() - GAP;
    }
    let title_rect =
        Rect::from_min_max(pos2(t.right() + 12.0, row.top()), pos2(right, row.bottom()));
    let label = egui::Label::new(
        RichText::new(title)
            .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    )
    .truncate();
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(title_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| ui.add(label),
    );
    title_rect
}

/// The content box: `window` fill, radius `R_CARD`, padding 12, no edge.
pub fn content_box<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pal = th::pal(ui.ctx());
    egui::Frame::new()
        .fill(pal.window)
        .corner_radius(CornerRadius::same(tok::R_CARD))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A picture's Name field in the detail panel.
pub(crate) fn picture_name_id(clip: u64) -> egui::Id {
    egui::Id::unique(("picture-name", clip))
}

/// The Title field of a pinned text item (F2 goes there, #228).
pub(crate) fn pin_title_id(clip: u64) -> egui::Id {
    egui::Id::unique(("pin-title", clip))
}

/// One line of the details: the label (104 wide, `text_secondary`), 12, then what `add` draws.
pub fn meta_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pal = th::pal(ui.ctx());
    let body = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = META_GAP;
        ui.allocate_ui_with_layout(
            vec2(META_LABEL, Step::Body.line_height()),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(META_LABEL);
                ui.add(
                    egui::Label::new(
                        RichText::new(label)
                            .font(body.clone())
                            .color(pal.text_secondary),
                    )
                    .truncate(),
                );
            },
        );
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
    })
    .inner
}

/// A detail whose value is text (it wraps, so the narrow panel never grows past its edge).
pub fn meta_text(ui: &mut Ui, label: &str, value: &str) {
    let pal = th::pal(ui.ctx());
    let body = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
    meta_row(ui, label, |ui| {
        ui.add(egui::Label::new(RichText::new(value).font(body).color(pal.text_primary)).wrap())
    });
}

/// A note under the details (`Label`, `text_secondary`).
pub fn note(ui: &mut Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

/// The countdown of a temporary item (spec §6.1): "Removes itself in 40 s" with a timer icon, then
/// a linear bar in `temporary`, `danger` in the last 10 seconds. No pulse.
pub fn countdown(ui: &mut Ui, left: u64, total: u64) {
    let pal = th::pal(ui.ctx());
    let color = countdown_color(&pal, left);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        crate::icons::show(ui, Icon::Timer, 16.0, color);
        let text = crate::i18n::tf("Removes itself in {}", &[&crate::views::time_left(left)]);
        ui.label(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Body, Weight::Medium))
                .color(color),
        );
    });
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    let r = CornerRadius::same(tok::R_BAR);
    ui.painter().rect_filled(bar, r, pal.temporary_bg);
    let frac = (left as f32 / total.max(1) as f32).clamp(0.0, 1.0);
    ui.painter().rect_filled(
        Rect::from_min_size(bar.min, vec2(bar.width() * frac, bar.height())),
        r,
        color,
    );
}

/// The countdown's colour: `temporary`, then `danger` once 10 seconds or less are left.
pub fn countdown_color(pal: &th::Pal, left: u64) -> Color32 {
    if left <= 10 {
        pal.danger
    } else {
        pal.temporary
    }
}

/// Is the text one web address and nothing else? (The chain-link tile, FEATURES §14; it is still
/// stored as plain text.)
pub fn is_link(text: &str) -> bool {
    let t = text.trim();
    (t.starts_with("https://") || t.starts_with("http://"))
        && t.len() > 8
        && !t.chars().any(char::is_whitespace)
}

/// The tile of a text item's row and header: secrets, temporary and hidden items, code, links,
/// colour codes, plain text. What counts as a colour code is up to Settings → Content types (#219).
pub fn text_tile(c: &Clip, st: &store::Settings) -> Tile<'static> {
    match (c.sensitive, c.text()) {
        (Some(_), _) if c.expires_at.is_some() => Tile::Icon(Icon::Timer, TileKind::Temporary),
        (Some(_), _) => Tile::Icon(Icon::EyeOff, TileKind::Temporary),
        (None, _) if c.lang.is_some() => Tile::Icon(Icon::Code, TileKind::Neutral),
        (None, Some(t)) => match clipcraft_color::parse(t, st.color_options()) {
            Some(col) => Tile::Swatch(col),
            None if is_link(t) => Tile::Icon(Icon::Link, TileKind::Neutral),
            None => Tile::Icon(Icon::Text, TileKind::Neutral),
        },
        (None, None) => Tile::Icon(Icon::Text, TileKind::Neutral),
    }
}

// ------------------------------------------------------------------ History's detail panel

/// What a text item's content box shows (so the drawing helper takes one thing, not seven).
struct TextShown<'a> {
    text: &'a str,
    masked: bool,
    revealed: bool,
    mono: bool,
    /// Draw ␣ ⇥ ↵ for the blanks at the ends (Settings → Appearance).
    marks: bool,
    /// The text is one colour (#219): shown as a swatch beside its value.
    colour: Option<Rgba>,
}

/// The height of a colour's large swatch in the detail panel.
const SWATCH_H: f32 = 64.0;

/// A colour's value in each spelling, one row each: the name, the value, Copy (#219). Copy as
/// HEX is ⇧⌘H, as RGB ⇧⌘R, as HSL ⇧⌘G; none of them is the default action. Returns the
/// spelling whose Copy was pressed.
fn color_actions(ui: &mut Ui, col: Rgba) -> Option<color::Format> {
    let pal = th::pal(ui.ctx());
    let mut act = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        for fmt in color::Format::ALL {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                let (label, _) = ui.allocate_exact_size(vec2(40.0, tok::CONTROL_H), Sense::hover());
                ui.painter().text(
                    pos2(label.left(), label.center().y),
                    egui::Align2::LEFT_CENTER,
                    fmt.label(),
                    th::font_at(ui.ctx(), Step::Body, Weight::Medium),
                    pal.text_secondary,
                );
                let id = color_action(fmt);
                let room = (ui.available_width() - tok::CONTROL_H - GAP).max(40.0);
                ui.allocate_ui_with_layout(
                    vec2(room, tok::CONTROL_H),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(fmt.write(col))
                                    .font(th::font_at(ui.ctx(), Step::Mono, Weight::Regular))
                                    .color(pal.text_primary),
                            )
                            .truncate()
                            .selectable(true),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let name = crate::i18n::tf("Copy as {}", &[&fmt.label()]);
                    if widgets::icon_button(ui, Icon::Copy, &name)
                        .hint_action(id)
                        .on_hover_text(&name)
                        .clicked()
                    {
                        act = Some(fmt);
                    }
                });
            });
        }
    });
    act
}

/// The action of Copy as HEX, RGB and HSL: its key is the keymap's.
pub fn color_action(fmt: color::Format) -> &'static str {
    match fmt {
        color::Format::Hex => "color.hex",
        color::Format::Rgb => "color.rgb",
        color::Format::Hsl => "color.hsl",
    }
}

/// The three actions of a link (#222), in one wrapping row under the action row: Open in
/// browser (⌘L), Copy without tracking (⇧⌘L), Copy as Markdown link (⇧⌘M). Nothing here is
/// the default action, and nothing is fetched to draw them.
fn link_actions(ui: &mut Ui) -> Option<crate::app::LinkAction> {
    use crate::app::LinkAction;
    let mut act = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        if widgets::button_icon(ui, Kind::Secondary, Some(Icon::External), "Open in browser")
            .hint_action("link.open")
            .on_hover_text(crate::i18n::t("Open this link in your browser"))
            .clicked()
        {
            act = Some(LinkAction::Open);
        }
        if widgets::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Copy),
            "Copy without tracking",
        )
        .hint_action("link.clean")
        .on_hover_text(crate::i18n::t(
            "Copy the link without utm_ and click-id parameters",
        ))
        .clicked()
        {
            act = Some(LinkAction::CopyClean);
        }
        if widgets::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Link),
            "Copy as Markdown link",
        )
        .hint_action("link.markdown")
        .clicked()
        {
            act = Some(LinkAction::CopyMarkdown);
        }
    });
    act
}

impl ShelfApp {
    /// The detail panel of a History item: header, countdown (temporary items), the action row,
    /// the language row (code), the content, Keep / Save to Secrets (temporary items) and the
    /// details. Secrets have their own (`secret_preview`).
    pub(crate) fn history_detail(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        c: &Clip,
        st: &store::Settings,
    ) {
        if let Some(sid) = c.secret_id() {
            self.secret_preview(ui, ctx, c, sid);
            return;
        }
        let t = crate::i18n::t;
        let pal = th::pal(ctx);
        ui.spacing_mut().item_spacing.y = BLOCK_GAP;
        let revealed = self.history.reveal.contains_key(&c.id);
        let masked = c.sensitive.is_some() && !revealed && st.mask_sensitive;
        let texture = if c.is_image() {
            self.media.texture(ctx, &self.store, c.id)
        } else {
            None
        };
        let tile = match &texture {
            Some(tex) => Tile::Picture(tex),
            None if c.is_image() => Tile::Icon(Icon::Image, TileKind::Neutral),
            None if c.files().is_some() => Tile::Icon(Icon::File, TileKind::Neutral),
            None => text_tile(c, st),
        };
        // A date, number, email address or file path (#226): its parts under the actions. The
        // row in the list stays as it was; the header says what it is.
        let smart = crate::smart_ui::read(c, st)
            .filter(|_| !matches!(tile, Tile::Swatch(_) | Tile::Icon(Icon::Link, _)));
        let title = match (&c.data, c.sensitive, &tile) {
            (ClipData::Image { .. }, _, _) => t("Picture"),
            (ClipData::Files { paths }, _, _) if paths.len() == 1 => t("File"),
            (ClipData::Files { .. }, _, _) => t("Files"),
            (_, Some(k), _) => t(k.label()),
            _ if c.lang.is_some() => t("Code"),
            (_, _, Tile::Swatch(_)) => t("Color"),
            (_, _, Tile::Icon(Icon::Link, _)) => t("Link"),
            _ => match &smart {
                Some(s) => s.title.as_str(),
                None => t("Text"),
            },
        };
        // Pasted from a snippet (#373): while it exists the item says so, with its name; once
        // it is gone the item is plain text and says that instead.
        let snip = crate::views::snippet_title(c, &self.secrets.names)
            .filter(|_| c.text().is_some())
            .map(str::to_string);
        let snippet_gone = c.snippet.is_some()
            && snip.is_none()
            && c.sensitive.is_none()
            && c.text().is_some()
            && !self
                .secrets
                .names
                .contains_key(&c.snippet.map_or(0, clipcraft_model::SnippetRef::id));
        let title = if snip.is_some() { t("Snippet") } else { title };
        let snippet_tile = Tile::Icon(Icon::Snippet, TileKind::Neutral);
        let badge = if c.expires_at.is_some() {
            Some((crate::i18n::tc("item", "Temporary"), BadgeKind::Temporary))
        } else if c.sensitive.is_some() {
            Some((crate::i18n::tc("item", "Hidden"), BadgeKind::Temporary))
        } else if c.pinned {
            Some((crate::i18n::tc("item", "Pinned"), BadgeKind::Pinned))
        } else {
            None
        };
        let badges: &[(&str, BadgeKind)] = match &badge {
            Some(b) => std::slice::from_ref(b),
            None => &[],
        };
        header(
            ui,
            if snip.is_some() { &snippet_tile } else { &tile },
            title,
            badges,
        );
        if let Some(name) = &snip {
            let line = if name.trim().is_empty() {
                t("Using it pastes the snippet as it is now.").to_string()
            } else {
                crate::i18n::tf(
                    "From the snippet “{}”. Using it pastes the snippet as it is now.",
                    &[&name.trim()],
                )
            };
            note(ui, &line);
        } else if snippet_gone {
            note(
                ui,
                t(
                    "The snippet no longer exists. Using it pastes the text it had when it was pasted.",
                ),
            );
        }

        if let Some(exp) = c.expires_at {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = GAP;
                countdown(
                    ui,
                    exp.saturating_sub(now_secs()),
                    st.sensitive_ttl_secs.max(1) as u64,
                );
            });
        }

        // One row, the same for every item: the buttons never move.
        let press = self.history_actions(ui, ctx, c, st.auto_paste);
        if press.more_opened {
            self.tours.observe(crate::tours::TourEvent::MoreMenuOpened);
        }
        if let Some(how) = press.how {
            self.pick(ctx, Pick::Clip(c.id), how);
        }
        if press.pin {
            self.toggle_pin(c.id);
        }
        if press.delete {
            self.delete_from_list(ctx, c.id);
            return;
        }

        // A link: three actions of its own, none of them the default (#222). Not for hidden
        // items, nor for an address with a user name or password in it.
        let is_link = c
            .text()
            .is_some_and(|t| clipcraft_text::link::offers_actions(t, c.sensitive.is_some()));
        if is_link && let Some(act) = link_actions(ui) {
            self.use_link(ctx, c.id, act);
        }

        // Copied files: Reveal, Copy path and Check, none of them the default (#221).
        if c.files().is_some()
            && let Some(act) = crate::files_ui::file_actions(ui)
        {
            self.use_files(ctx, c.id, act);
        }

        // A colour: its value in each spelling, each with Copy (#219). Not for hidden items.
        let colour = match (&c.data, c.sensitive) {
            (ClipData::Text(t), None) => color::parse(t, st.color_options()),
            _ => None,
        };
        if let Some(col) = colour
            && let Some(fmt) = color_actions(ui, col)
        {
            self.use_color(ctx, c.id, fmt, false);
        }

        // Smart details (#226): one line per part with its Copy, and Reveal for a path.
        if let Some(sm) = &smart {
            match crate::smart_ui::show(ui, sm) {
                Some(crate::smart_ui::Press::Copy(text)) => self.copy_smart(ctx, &text),
                Some(crate::smart_ui::Press::Reveal) => self.reveal_path(ctx, c.id),
                None => {}
            }
        }

        // Code: its language and Format, only for an item already shown as code.
        if let (Some(lang), None) = (c.lang, c.sensitive) {
            // Format sits at the right end of the row, or on the next line when the narrow panel
            // has no room for it beside the select (it must never cover the select).
            let format_w = widgets::button_width(ui, "Format") + 24.0;
            let mut format = false;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = GAP;
                let room = ui
                    .allocate_ui_with_layout(
                        vec2(ui.available_width(), tok::CONTROL_H),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = GAP;
                            ui.label(
                                RichText::new(crate::i18n::tc("code", "Language"))
                                    .font(th::font_at(ctx, Step::Body, Weight::Regular))
                                    .color(pal.text_secondary),
                            );
                            let mut choice = None;
                            let r = widgets::select_named(
                                ui,
                                "detail-language",
                                Some(crate::i18n::tc("code", "Language")),
                                lang.name(),
                                120.0,
                                |ui| choice = lang_menu(ui, Some(lang)),
                            );
                            r.hint_action("history.code")
                                .tour_anchor(Anchor::DetailLangMenu);
                            if let Some(how) = choice {
                                self.apply_lang_choice(ctx, c.id, how);
                            }
                            let room = ui.available_width() >= format_w;
                            if room {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    format = widgets::button_icon(
                                        ui,
                                        Kind::Secondary,
                                        Some(Icon::Menu),
                                        "Format",
                                    )
                                    .hint_action("history.format")
                                    .tour_anchor(Anchor::DetailFormat)
                                    .on_hover_text(t(lang.formatter_note()))
                                    .clicked();
                                });
                            }
                            room
                        },
                    )
                    .inner;
                if !room {
                    ui.horizontal(|ui| {
                        format =
                            widgets::button_icon(ui, Kind::Secondary, Some(Icon::Menu), "Format")
                                .hint_action("history.format")
                                .tour_anchor(Anchor::DetailFormat)
                                .on_hover_text(t(lang.formatter_note()))
                                .clicked();
                    });
                }
            });
            if format {
                self.format_clip(ctx, c.id);
            }
            // JSON also copies without the blanks between its tokens (#226).
            if lang == crate::code::Lang::Json
                && c.text()
                    .and_then(clipcraft_text::smart::json::minify)
                    .is_some()
                && widgets::button_icon(ui, Kind::Secondary, Some(Icon::Copy), "Copy minified")
                    .on_hover_text(t(
                        "Copy it without the spaces and line breaks between its parts",
                    ))
                    .clicked()
            {
                self.copy_minified(ctx, c.id);
            }
        }

        // The content; it scrolls, and leaves room for the details.
        let line_break_badge = st.show_marks
            && !masked
            && c.sensitive.is_none()
            && c.text().is_some_and(crate::marks::ends_with_line_break);
        let detail_rows = 3
            + usize::from(!masked)
            + usize::from(c.source.is_some())
            + usize::from(line_break_badge)
            + 2 * usize::from(c.is_image());
        let reserve = detail_rows as f32 * (Step::Body.line_height() + 12.0)
            + 48.0
            + if is_link {
                2.0 * (tok::CONTROL_H + GAP)
            } else {
                0.0
            }
            + if colour.is_some() {
                3.0 * (tok::CONTROL_H + GAP)
            } else {
                0.0
            }
            + if c.files().is_some() {
                tok::CONTROL_H + GAP
            } else {
                0.0
            }
            + smart.as_ref().map_or(0.0, crate::smart_ui::height);
        // A picture also has the "Copy text" row, and a line for the text found in it (#227).
        let reserve = reserve
            + if c.is_image() {
                (tok::CONTROL_H + GAP) + Step::Body.line_height() + 12.0
            } else {
                0.0
            };
        let max_h = (ui.available_height() - reserve).max(96.0);
        let mut copy_text = false;
        match &c.data {
            ClipData::Text(text) => {
                let marks = st.show_marks && c.sensitive.is_none();
                self.text_content(
                    ui,
                    ctx,
                    c,
                    TextShown {
                        text,
                        masked,
                        revealed,
                        mono: st.mono_previews,
                        marks,
                        colour,
                    },
                    max_h,
                );
            }
            ClipData::Image { .. } => {
                if let Some(tex) = &texture {
                    content_box(ui, |ui| {
                        let sz = tex.size_vec2();
                        let s = (ui.available_width() / sz.x).min(max_h / sz.y).min(1.0);
                        ui.vertical_centered(|ui| ui.image((tex.id(), sz * s)));
                    });
                }
                // The text in the picture, read on this computer (#227). Not offered where this
                // computer has no recogniser (Linux without tesseract), nor for a hidden item.
                if c.sensitive.is_none() && crate::ocr::system().is_some() {
                    let busy = self.history.ocr.busy(c.id);
                    ui.add_enabled_ui(!busy, |ui| {
                        if widgets::button_icon(ui, Kind::Secondary, Some(Icon::Text), "Copy text")
                            .hint_action("files.copy_path")
                            .on_hover_text(t(
                                "Read the text in this picture and copy it. It is read on this computer; the picture goes nowhere.",
                            ))
                            .clicked()
                        {
                            copy_text = true;
                        }
                    });
                }
            }
            ClipData::Files { paths } => {
                let checked = self.history.files_checked.get(&c.id).map(Vec::as_slice);
                crate::files_ui::files_list(ui, paths, checked, max_h);
            }
            ClipData::Secret { .. } => {} // secret_preview
        }

        if copy_text {
            self.copy_picture_text(ctx, c.id);
        }

        // Temporary text: keep it, or put it in the vault (spec §6.1). Not for an item that is
        // only hidden: "Keep" would un-hide it (More actions still offers both).
        if c.expires_at.is_some() && c.text().is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                if widgets::button(ui, Kind::Secondary, "Keep")
                    .hint_action("history.temporary")
                    .tour_anchor(Anchor::DetailKeep)
                    .on_hover_text(t("Keep it (not temporary)"))
                    .clicked()
                {
                    self.toggle_temporary(c.id);
                }
                if widgets::button_icon(ui, Kind::Secondary, Some(Icon::Lock), "Save to Secrets…")
                    .hint_action("history.to_secrets")
                    .tour_anchor(Anchor::DetailSaveToSecrets)
                    .on_hover_text(t("Keep it in your system's secure vault under a name"))
                    .clicked()
                {
                    self.save_clip_to_secrets(c.id);
                }
            });
        }

        let meta = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = META_ROW_GAP;
            if let ClipData::Image { width, height } = &c.data {
                // Pictures can be renamed; the default name is "Picture W × H".
                meta_row(ui, t("Name"), |ui| {
                    let mut name = c.name.clone().unwrap_or_default();
                    let r = widgets::boxed(ui, ui.available_width(), false, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut name)
                                .id(picture_name_id(c.id))
                                .frame(egui::Frame::NONE)
                                .hint_text(store::default_picture_name(*width, *height))
                                .desired_width(ui.available_width()),
                        )
                    });
                    let field = r.inner.tour_anchor(Anchor::PictureName);
                    if field.changed() {
                        self.store.lock_or_recover().rename_clip(c.id, &name);
                        // Saved as it is typed, so a name typed is a name given.
                        if !name.trim().is_empty() {
                            self.tours
                                .observe(crate::tours::TourEvent::PictureRenamed(c.id));
                        }
                    }
                });
            }
            if c.pinned && c.text().is_some() {
                // A pin can have a title, shown in the list, the pop-up and the menu, and found
                // by the search (#228). Saved as it is typed, like a picture's name.
                meta_row(ui, t("Title"), |ui| {
                    let mut title = c.name.clone().unwrap_or_default();
                    let r = widgets::boxed(ui, ui.available_width(), false, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut title)
                                .id(pin_title_id(c.id))
                                .frame(egui::Frame::NONE)
                                .hint_text(t("A name for this pin"))
                                .desired_width(ui.available_width()),
                        )
                    });
                    widgets::name_field(&r.inner, t("Title"));
                    if r.inner.changed() {
                        self.store.lock_or_recover().rename_clip(c.id, &title);
                    }
                });
                note(
                    ui,
                    t("A pin is light: a title, a place in the list, and its text. For a shortcut or placeholders, use Snippets."),
                );
            }
            if line_break_badge {
                meta_row(ui, t("Ends with"), |ui| {
                    widgets::badge(ui, t("A line break"), BadgeKind::Neutral)
                });
            }
            meta_text(ui, t("Copied"), &store::shown_date(c.created));
            let last = if c.last_used == 0 {
                t("never").to_string()
            } else {
                store::shown_date(c.last_used)
            };
            meta_text(ui, t("Last used"), &last);
            meta_text(ui, t("Times used"), &c.uses.to_string());
            match &c.data {
                // While the text is hidden its size would describe it (#39).
                ClipData::Text(_) if masked => {}
                ClipData::Text(text) => meta_text(
                    ui,
                    t("Size"),
                    &crate::views::text_size(text, c.lang.is_some() || text.lines().count() > 1),
                ),
                ClipData::Image { width, height } => meta_text(
                    ui,
                    t("Dimensions"),
                    &crate::i18n::tf("{} × {} pixels", &[width, height]),
                ),
                ClipData::Files { paths } => meta_text(
                    ui,
                    t("Files"),
                    &crate::i18n::tn(paths.len(), "{} file", "{} files"),
                ),
                ClipData::Secret { .. } => {}
            }
            // Kept formatting (#220): which forms, never their content.
            if let (Some(r), true) = (&c.rich, c.sensitive.is_none() && !masked) {
                let kinds = match (r.html.is_some(), r.rtf.is_some()) {
                    (true, true) => "HTML, RTF",
                    (false, true) => "RTF",
                    _ => "HTML",
                };
                meta_text(ui, t("Formatting"), kinds);
            }
            if let Some(text) = c.picture_text() {
                // What the search matches (#227): the first line, the rest is one click away.
                let first = text.lines().next().unwrap_or("");
                let mut shown: String = first.chars().take(60).collect();
                if first.chars().count() > 60 || text.lines().nth(1).is_some() {
                    shown.push('…');
                }
                meta_text(ui, t("Text in it"), &shown);
            }
            if let Some(app) = &c.source {
                meta_text(ui, t("From"), &app.name);
            }
        });
        meta.response.tour_anchor(Anchor::DetailMeta);
        if c.sensitive.is_some() {
            note(
                ui,
                t("These temporary items stay in memory only: they are never saved to disk."),
            );
        }
    }

    /// A text item's content box: coloured code, a colour's swatch, hidden text with Show / Hide
    /// (masked again after 10 s), or the text.
    fn text_content(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        c: &Clip,
        shown: TextShown<'_>,
        max_h: f32,
    ) {
        let TextShown {
            text,
            masked,
            revealed,
            mono,
            marks,
            colour,
        } = shown;
        let t = crate::i18n::t;
        let pal = th::pal(ctx);
        let body = th::font_at(ctx, Step::Body, Weight::Regular);
        let code_font = th::font_at(ctx, Step::Mono, Weight::Regular);
        content_box(ui, |ui| {
            if c.sensitive.is_some() {
                // Hidden text: Show / Hide sits on the text it shows, like a password field's eye.
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    let label = if revealed { "Hide" } else { "Show" };
                    let w =
                        widgets::button_width(ui, label) + 24.0 + if revealed { 30.0 } else { 0.0 };
                    let room = (ui.available_width() - w).max(40.0);
                    ui.allocate_ui_with_layout(
                        vec2(room, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(room);
                            if masked {
                                // The masked form is painted, never read out: a screen reader hears
                                // "Hidden item" (spec §7.1).
                                let k = c.sensitive.unwrap_or(store::Sensitive::Manual);
                                let g = ui.painter().layout(
                                    store::mask(text, k),
                                    code_font.clone(),
                                    pal.text_primary,
                                    room,
                                );
                                let (r, resp) = ui.allocate_exact_size(
                                    vec2(room, g.size().y.max(tok::CONTROL_H)),
                                    Sense::hover(),
                                );
                                ui.painter().galley(
                                    pos2(r.left(), r.center().y - g.size().y / 2.0),
                                    g,
                                    pal.text_primary,
                                );
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::Label,
                                        true,
                                        crate::i18n::t("Hidden item"),
                                    )
                                });
                            } else {
                                egui::ScrollArea::vertical()
                                    .id_salt("detail-content")
                                    .max_height(max_h)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(text)
                                                    .font(code_font.clone())
                                                    .color(pal.text_primary),
                                            )
                                            .wrap()
                                            .selectable(true),
                                        );
                                    });
                            }
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        let icon = if revealed { Icon::EyeOff } else { Icon::Eye };
                        if widgets::button_icon(ui, Kind::Secondary, Some(icon), label)
                            .hint_action("history.show")
                            .tour_anchor(Anchor::DetailReveal)
                            .on_hover_text(t(label))
                            .clicked()
                        {
                            self.toggle_reveal(ctx, c.id);
                        }
                        if let Some(&shown_at) = self.history.reveal.get(&c.id) {
                            crate::views::reveal_ring(ui, shown_at);
                        }
                    });
                });
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt("detail-content")
                .max_height(max_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // The marks for the spaces, tabs and line breaks at the ends (#232): the text
                    // between them is laid out as always. The marks are not text, so a text
                    // that has them can't be selected (a copy would carry them along).
                    let ends = crate::marks::split(text);
                    let marked = marks && ends.any() && colour.is_none();
                    if let Some(lang) = c.lang {
                        let body = if marked { ends.body } else { text };
                        let mut job = crate::code::highlight(
                            body,
                            lang,
                            &pal,
                            Step::Mono.size(),
                            ui.available_width(),
                        );
                        if marked {
                            job = crate::marks::wrap_job(
                                job,
                                &crate::marks::glyphs(ends.lead, true),
                                &crate::marks::glyphs(ends.trail, true),
                                &code_font,
                                pal.text_tertiary,
                            );
                        }
                        ui.add(egui::Label::new(job).wrap().selectable(!marked));
                    } else if marked && colour.is_none() {
                        let font = if mono {
                            code_font.clone()
                        } else {
                            body.clone()
                        };
                        let mut job = egui::text::LayoutJob::simple(
                            ends.body.to_string(),
                            font.clone(),
                            pal.text_primary,
                            ui.available_width(),
                        );
                        job = crate::marks::wrap_job(
                            job,
                            &crate::marks::glyphs(ends.lead, true),
                            &crate::marks::glyphs(ends.trail, true),
                            &font,
                            pal.text_tertiary,
                        );
                        ui.add(egui::Label::new(job).wrap().selectable(false));
                    } else if let Some(col) = colour {
                        // A large swatch, then the text as it was copied (#219).
                        ui.spacing_mut().item_spacing.y = BLOCK_GAP;
                        let (r, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), SWATCH_H),
                            Sense::hover(),
                        );
                        paint_tile(ui.painter(), r, &Tile::Swatch(col));
                        ui.add(
                            egui::Label::new(
                                RichText::new(text.trim())
                                    .font(code_font.clone())
                                    .color(pal.text_primary),
                            )
                            .wrap()
                            .selectable(true),
                        );
                    } else {
                        let font = if mono {
                            code_font.clone()
                        } else {
                            body.clone()
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(text).font(font).color(pal.text_primary),
                            )
                            .wrap()
                            .selectable(true),
                        );
                    }
                });
        });
    }

    /// The action row of a History item, with More actions holding what is used less often:
    /// Save to Secrets…, Make temporary / Keep, Add to snippets ▸, Show as code ▸.
    fn history_actions(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        c: &Clip,
        auto_paste: bool,
    ) -> RowPress {
        let t = crate::i18n::t;
        let text = c.text().is_some();
        let (folders, colour, last_transform): (
            Vec<(u64, String)>,
            Option<Rgba>,
            Option<clipcraft_text::transform::Transform>,
        ) = {
            let s = self.store.lock_or_recover();
            let folders = s
                .folders
                .iter()
                .map(|f| (f.id, crate::folder_tree::pick_label(&s.folders, f.id)))
                .collect();
            let colour = match (c.text(), c.sensitive) {
                (Some(t), None) => color::parse(t, s.settings.color_options()),
                _ => None,
            };
            (folders, colour, s.settings.last_transform)
        };
        // ⇧⏎ is "Paste and delete" while that Shortcuts setting is on (#326): the plain-text item
        // then carries no key hint, and ⇧⌘A, P is its key.
        let shift_deletes = self.store.lock_or_recover().settings.shift_paste_deletes;
        // Text that is not hidden can be pasted changed (#224); a colour also in its spellings.
        let transforms = text && c.sensitive.is_none();
        let mut paste_as = None;
        let mut transform = None;
        // Plain text / with formatting, and "Remove formatting" (#220), on an item that kept some.
        let formatted = c.is_formatted() && c.sensitive.is_none();
        let mut form = None;
        let mut strip_rich = false;
        let mut secrets = false;
        let mut temporary = false;
        let mut edit = false;
        let in_popup = self.popup.open.is_some();
        let mut lang = None;
        let mut target: Option<Option<u64>> = None;
        let store = self.store.clone();
        let opts = RowOptions {
            pin: Some(c.pinned),
            delete: "Delete",
            asking: false,
        };
        let press = action_row(ui, auto_paste, &opts, |ui| {
            // A colour can be pasted in another spelling and a text changed: the item itself
            // stays as it is (#219, #224).
            if colour.is_some() || transforms {
                let (fmt, tr) =
                    crate::transform_ui::paste_as_menu(ui, colour.is_some(), last_transform);
                paste_as = paste_as.or(fmt);
                transform = transform.or(tr);
            }
            if formatted {
                if widgets::menu_item(
                    ui,
                    Some(Icon::Paste),
                    "Paste as plain text",
                    (!shift_deletes)
                        .then(|| crate::keymap::shown("history.paste_plain"))
                        .flatten()
                        .as_deref(),
                    MenuFlags::default(),
                )
                .on_hover_text(if shift_deletes {
                    crate::i18n::tf(
                        "Paste the text only, without its bold, links and other formatting. Its keys are {} then P, because {} pastes and deletes (Settings → Shortcuts).",
                        &[
                            &crate::keymap::key_or_none("paste.as"),
                            &crate::keymap::key_or_none("history.paste_delete"),
                        ],
                    )
                } else {
                    t("Paste the text only, without its bold, links and other formatting").to_string()
                })
                .clicked()
                {
                    form = Some(crate::app::Format::Plain);
                    ui.close();
                }
                if widgets::menu_item(
                    ui,
                    Some(Icon::Paste),
                    "Paste with formatting",
                    None,
                    MenuFlags::default(),
                )
                .clicked()
                {
                    form = Some(crate::app::Format::Formatted);
                    ui.close();
                }
                if widgets::menu_item(
                    ui,
                    Some(Icon::Trash),
                    "Remove formatting",
                    None,
                    MenuFlags::default(),
                )
                .on_hover_text(t(
                    "Forget the formatting this item was copied with. The text stays.",
                ))
                .clicked()
                {
                    strip_rich = true;
                    ui.close();
                }
            }
            if text {
                if widgets::menu_item(
                    ui,
                    Some(Icon::Lock),
                    "Save to Secrets…",
                    crate::keymap::shown("history.to_secrets").as_deref(),
                    MenuFlags::default(),
                )
                .tour_anchor(Anchor::DetailSaveToSecrets)
                .on_hover_text(t("Keep it in your system's secure vault under a name"))
                .clicked()
                {
                    secrets = true;
                    ui.close();
                }
                let mark = if c.sensitive.is_some() {
                    "Keep it (not temporary)"
                } else {
                    "Make temporary"
                };
                if widgets::menu_item(
                    ui,
                    Some(Icon::Timer),
                    mark,
                    crate::keymap::shown("history.temporary").as_deref(),
                    MenuFlags::default(),
                )
                .on_hover_text(t(
                    "Temporary items delete themselves after the time set in Settings",
                ))
                .clicked()
                {
                    temporary = true;
                    ui.close();
                }
                // The text of an item can be changed (the pop-up has no sheet: use the window).
                if !in_popup
                    && widgets::menu_item(
                        ui,
                        Some(Icon::Pencil),
                        "Edit text…",
                        crate::keymap::shown("history.edit").as_deref(),
                        MenuFlags::default(),
                    )
                    .on_hover_text(t("Change the text. Undo brings the old text back."))
                    .clicked()
                {
                    edit = true;
                    ui.close();
                }
            }
            // Files are where they are: a snippet of them would be a list of paths that go stale.
            if c.sensitive.is_none() && c.files().is_none() {
                // Add this item (text or picture) to a snippet folder of your choice.
                let sub = widgets::menu_item(
                    ui,
                    Some(Icon::Snippet),
                    "Add to snippets",
                    crate::keymap::shown("history.to_snippets").as_deref(),
                    MenuFlags {
                        submenu: true,
                        ..Default::default()
                    },
                );
                egui::containers::menu::SubMenu::new().show(ui, &sub, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_min_width(200.0);
                    widgets::menu_header(ui, "Choose a folder");
                    for (id, name) in &folders {
                        // A folder's name is shown as the person wrote it.
                        if widgets::menu_item(
                            ui,
                            Some(Icon::Folder),
                            name,
                            None,
                            MenuFlags::default(),
                        )
                        .clicked()
                        {
                            target = Some(Some(*id));
                            ui.close();
                        }
                    }
                    widgets::menu_separator(ui);
                    if widgets::menu_item(
                        ui,
                        Some(Icon::Plus),
                        "New folder…",
                        None,
                        MenuFlags::default(),
                    )
                    .clicked()
                    {
                        let mut s = store.lock_or_recover();
                        let id = s.new_id();
                        s.folders.push(Folder {
                            id,
                            name: t("New folder").into(),
                            enabled: true,
                            ..Default::default()
                        });
                        s.touch();
                        target = Some(Some(id));
                        ui.close();
                    }
                });
                // Plain text can be shown as code; code has its own Language control.
                if text && c.lang.is_none() {
                    let sub = widgets::menu_item(ui, Some(Icon::Code), "Show as code", crate::keymap::shown("history.code").as_deref(), MenuFlags { submenu: true, ..Default::default() })
                        .on_hover_text(t("Show this text with code colors in the language you choose. The text itself doesn't change."));
                    egui::containers::menu::SubMenu::new()
                        .show(ui, &sub, |ui| lang = lang_menu(ui, None));
                }
            }
        });
        if let Some(fmt) = paste_as {
            self.use_color(ctx, c.id, fmt, true);
        }
        if let Some(tr) = transform {
            self.use_transformed(ctx, &crate::transform_ui::Target::Clips(vec![c.id]), tr);
        }
        if let Some(f) = form {
            self.pick_as(ctx, Pick::Clip(c.id), How::Paste, f);
        }
        if strip_rich && self.store.lock_or_recover().strip_rich(c.id) {
            self.toasts
                .success(ctx, crate::i18n::t("Formatting removed"));
        }
        if secrets {
            self.save_clip_to_secrets(c.id);
        }
        if temporary {
            self.toggle_temporary(c.id);
        }
        if edit {
            self.open_edit_text(ctx, c.id);
        }
        if let Some(folder) = target {
            self.add_clip_to_folder(ctx, c.id, folder);
        }
        if let Some(choice) = lang {
            self.apply_lang_choice(ctx, c.id, choice);
        }
        press
    }

    pub(crate) fn apply_lang_choice(&mut self, ctx: &egui::Context, id: u64, choice: LangChoice) {
        match choice {
            LangChoice::Set(lang) => self.set_clip_lang(ctx, id, lang),
            LangChoice::Detect => self.detect_clip_lang(ctx, id),
        }
    }
}

/// The languages to show a text item as: "Plain text", "Detect automatically", then each
/// language (the current one checked). Returns the choice.
pub(crate) fn lang_menu(ui: &mut Ui, current: Option<crate::code::Lang>) -> Option<LangChoice> {
    let mut choice = None;
    ui.set_min_width(200.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    let check = |on: bool| MenuFlags {
        checked: Some(on),
        ..Default::default()
    };
    if widgets::menu_item(ui, None, "Plain text", None, check(current.is_none())).clicked() {
        choice = Some(LangChoice::Set(None));
        ui.close();
    }
    if widgets::menu_item(ui, None, "Detect automatically", None, check(false)).clicked() {
        choice = Some(LangChoice::Detect);
        ui.close();
    }
    widgets::menu_separator(ui);
    egui::ScrollArea::vertical()
        .max_height(256.0)
        .show(ui, |ui| {
            for l in crate::code::Lang::ALL {
                if widgets::menu_item(ui, None, l.name(), None, check(current == Some(l))).clicked()
                {
                    choice = Some(LangChoice::Set(Some(l)));
                    ui.close();
                }
            }
        });
    choice
}

/// What the language row asked for this frame.
#[derive(Default)]
pub(crate) struct LangRow {
    /// A choice in the "Show as" select.
    pub choice: Option<LangChoice>,
    /// Format was pressed.
    pub format: bool,
}

/// The select of the language row is never narrower or wider than this.
const LANG_SELECT_MIN_W: f32 = 120.0;
const LANG_SELECT_MAX_W: f32 = 160.0;

/// The language row (spec §5.4), the same on every panel: `label`, a select with the languages
/// (`lang_menu`: ticks, "Plain text", "Detect automatically"), and Format at the end of the row,
/// or on the next line when the panel is too narrow to hold both. With `current = None` (plain
/// text) Format is disabled and says why. The select takes the room that is left, at most 160
/// points, and cuts a long name instead of wrapping it. `label` is shown as given.
pub(crate) fn lang_row(
    ui: &mut Ui,
    id_salt: &str,
    current: Option<crate::code::Lang>,
    label: &str,
) -> LangRow {
    let t = crate::i18n::t;
    let pal = th::pal(ui.ctx());
    let font = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
    let label_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), pal.text_secondary)
        .size()
        .x;
    let format_w = widgets::button_width(ui, "Format") + 24.0;
    let tip = current.map_or("Turn it into code first (Show as code)", |l| {
        l.formatter_note()
    });
    let mut out = LangRow::default();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        let avail = ui.available_width();
        let inline = avail - label_w - 2.0 * GAP - format_w >= LANG_SELECT_MIN_W;
        let beside = if inline { GAP + format_w } else { 0.0 };
        let width = (avail - label_w - GAP - beside).clamp(LANG_SELECT_MIN_W, LANG_SELECT_MAX_W);
        let format = |ui: &mut Ui| {
            ui.add_enabled_ui(current.is_some(), |ui| {
                widgets::button_icon(ui, Kind::Secondary, Some(Icon::Menu), "Format")
            })
            .inner
            .hint_action("history.format")
            .tour_anchor(Anchor::DetailFormat)
            .on_hover_text(t(tip))
            .on_disabled_hover_text(t(tip))
            .clicked()
        };
        ui.allocate_ui_with_layout(
            vec2(avail, tok::CONTROL_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.label(RichText::new(label).font(font).color(pal.text_secondary));
                let name = current.map_or(t("Plain text"), |l| l.name());
                let r = widgets::select_named(ui, id_salt, Some(label), name, width, |ui| {
                    out.choice = lang_menu(ui, current);
                });
                r.hint_action("history.code")
                    .tour_anchor(Anchor::DetailLangMenu);
                if inline {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        out.format = format(ui);
                    });
                }
            },
        );
        if !inline {
            ui.horizontal(|ui| out.format = format(ui));
        }
    });
    out
}

/// The content box's padding (`content_box`).
const CONTENT_PAD: f32 = 12.0;

/// The editor's padding: the same inset as a text field's (8), so its text lines up with the
/// Description's. Its resting edge is the text fields' stroke, so it reads as editable.
const EDITOR_PAD: f32 = 8.0;

/// The tallest the content editor grows before it scrolls inside (spec §5.5): half of the panel,
/// and at least six lines, so a short window still shows some text.
pub(crate) fn content_editor_max_h(panel_h: f32) -> f32 {
    (panel_h / 2.0).max(6.0 * Step::Body.line_height() + 2.0 * CONTENT_PAD)
}

/// The content of a snippet, editable (spec §5.5): the look of `content_box` (`window` fill,
/// `R_CARD`, with a text field's edge and padding) around a text box without a frame of its own, colored by
/// `code::highlight` as you type when `lang` says it is code, with the focus ring on the box. It
/// grows with the text up to `max_h` and then scrolls inside, so what is under it stays in
/// reach. `id` is the text box's id (the placeholder chips find the cursor with it). The
/// response is the text box's: `changed()` says the text was edited.
pub(crate) fn content_editor(
    ui: &mut Ui,
    id: egui::Id,
    text: &mut String,
    lang: Option<crate::code::Lang>,
    max_h: f32,
) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let shown = egui::Frame::new()
        .fill(pal.window)
        .stroke(Stroke::new(tok::STROKE_CONTROL, pal.border_control))
        .corner_radius(CornerRadius::same(tok::R_CARD))
        .inner_margin(egui::Margin::same(EDITOR_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt(id.with("scroll"))
                .max_height((max_h - 2.0 * EDITOR_PAD).max(Step::Body.line_height()))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut edit = egui::TextEdit::multiline(text)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .text_color(pal.text_primary)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4)
                        .font(if lang.is_some() {
                            egui::TextStyle::Monospace
                        } else {
                            egui::TextStyle::Body
                        });
                    // Code is colored as you type.
                    let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                        let job = crate::code::highlight(
                            buf.as_str(),
                            lang.unwrap_or(crate::code::Lang::Markdown),
                            &pal,
                            13.0,
                            wrap,
                        );
                        ui.fonts_mut(|f| f.layout_job(job))
                    };
                    if lang.is_some() {
                        edit = edit.layouter(&mut layouter);
                    }
                    ui.add(edit)
                })
                .inner
        });
    if th::shows_focus(&shown.inner) {
        th::paint_focus_ring(ui.painter(), shown.response.rect, tok::R_CARD);
    }
    shown.inner
}

/// The small heading over the details (spec §5.6): `Label`, `text_secondary`, read as a heading.
pub(crate) fn details_heading(ui: &mut Ui) {
    let pal = th::pal(ui.ctx());
    let text = crate::i18n::t("Details");
    let r = ui.label(
        RichText::new(text)
            .font(th::font_at(ui.ctx(), Step::Label, Weight::SemiBold))
            .color(pal.text_secondary),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, text));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #28: the action row keeps its buttons in place; when the panel is too narrow, Delete and
    /// then the second use button go into More actions instead of overlapping.
    #[test]
    fn action_row_gives_way_from_the_end() {
        // Main 64, second 84, More 32, icon buttons 32, gaps 8: 144 / 236 / 276 points.
        let fit = |room| RowFit::for_room(room, Some(32.0), 64.0, 84.0, 32.0);
        assert_eq!(fit(400.0), RowFit::All);
        assert_eq!(fit(276.0), RowFit::All);
        assert_eq!(fit(275.0), RowFit::NoDelete);
        assert_eq!(fit(236.0), RowFit::NoDelete);
        assert_eq!(fit(235.0), RowFit::Tight);
        assert_eq!(fit(100.0), RowFit::Tight);
    }

    /// A row without Pin (a snippet's) drops the icon and its gap, so it keeps more of the row
    /// at the same width (spec §5.2).
    #[test]
    fn action_row_without_pin_drops_its_icon_and_gap() {
        // Main 64, second 84, More 32, gaps 8, no Pin: 104 / 196 / 236 points.
        let fit = |room| RowFit::for_room(room, None, 64.0, 84.0, 32.0);
        assert_eq!(fit(236.0), RowFit::All);
        assert_eq!(fit(235.0), RowFit::NoDelete);
        assert_eq!(fit(196.0), RowFit::NoDelete);
        assert_eq!(fit(195.0), RowFit::Tight);
        // The same room that only fits the tight row with Pin shows more without it.
        let with_pin = RowFit::for_room(235.0, Some(32.0), 64.0, 84.0, 32.0);
        assert!(fit(235.0) > with_pin);
    }

    /// Spec §5.1: a badge is capped at 120 points, and two long ones still leave the title at
    /// least 40 points in the narrowest panel (the badges give way, not the title).
    #[test]
    fn two_long_badges_leave_the_title_its_room() {
        let w = badge_widths(&[300.0], 1000.0);
        assert_eq!(w, vec![BADGE_MAX_W]);
        let w = badge_widths(&[300.0, 90.0], 1000.0);
        assert_eq!(w, vec![BADGE_MAX_W, 90.0]);

        let ctx = egui::Context::default();
        th::install_fonts(&ctx);
        th::apply_style(&ctx);
        let narrow = tok::DETAIL_W_NARROW - 2.0 * PAD;
        let long = "A folder with a very long name indeed, longer than any badge";
        let mut title_w = 0.0;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let area = Rect::from_min_size(pos2(10.0, 10.0), vec2(narrow, 80.0));
            ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                let r = header(
                    ui,
                    &Tile::Icon(Icon::Snippet, TileKind::Neutral),
                    "A title",
                    &[(long, BadgeKind::Neutral), (long, BadgeKind::Accent)],
                );
                title_w = r.width();
                assert!(r.right() <= area.right() + 0.5);
            });
        });
        out.textures_delta.clear();
        assert!(title_w >= TITLE_MIN_W - 0.5, "the title got {title_w}");
    }

    /// Spec §7.4: the whole action row fits the 340-point panel, and at least both use buttons
    /// fit the 300-point narrow one, in English and in Portuguese ("Apenas copiar"), measured with
    /// the fonts the app draws with.
    #[test]
    fn detail_actions_fit_in_both_languages() {
        use crate::i18n::{Language, set_language};
        let ctx = egui::Context::default();
        th::install_fonts(&ctx);
        th::apply_style(&ctx);
        for lang in Language::CONCRETE.iter().copied() {
            set_language(lang);
            for auto_paste in [true, false] {
                let mut got = Vec::new();
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    got.push(row_fit_in(ui, tok::DETAIL_W - 2.0 * PAD, auto_paste, true));
                    got.push(row_fit_in(
                        ui,
                        tok::DETAIL_W_NARROW - 2.0 * PAD,
                        auto_paste,
                        true,
                    ));
                });
                out.textures_delta.clear();
                assert_eq!(
                    got[0],
                    RowFit::All,
                    "{lang:?} at 340 (auto paste {auto_paste})"
                );
                assert!(
                    got[1] >= RowFit::NoDelete,
                    "{lang:?} at 300 (auto paste {auto_paste}): {:?}",
                    got[1]
                );
            }
        }
        set_language(Language::English);
    }

    /// FEATURES §14: text that is one web address gets the chain-link tile; a colour code its
    /// swatch; code, hidden and temporary items their own tiles.
    #[test]
    fn a_single_url_text_gets_the_link_tile() {
        let mut s = crate::store::Store::empty(None);
        for t in [
            "https://example.com/docs/getting-started",
            "see https://example.com",
            "#4078FF",
            "plain words",
        ] {
            s.add_text(t.into());
        }
        let tile = |text: &str| {
            let c = s.clips.iter().find(|c| c.text() == Some(text)).unwrap();
            match text_tile(c, &s.settings) {
                Tile::Icon(i, _) => format!("{i:?}"),
                Tile::Swatch(_) => "swatch".into(),
                Tile::Picture(_) => "picture".into(),
            }
        };
        assert_eq!(tile("https://example.com/docs/getting-started"), "Link");
        assert_eq!(tile("see https://example.com"), "Text");
        assert_eq!(tile("#4078FF"), "swatch");
        assert_eq!(tile("plain words"), "Text");
        assert!(is_link("http://a.b/c") && !is_link("https://") && !is_link("ftp://x"));
    }

    /// #219: each spelling of a colour gets the swatch tile; a text that only has one in it, and
    /// the two spellings that are off by default, do not (until Settings turns them on).
    #[test]
    fn every_colour_spelling_gets_a_swatch_and_other_text_does_not() {
        let mut s = crate::store::Store::empty(None);
        let colours = [
            "#fff",
            "#4078FF",
            "#4078FF80",
            "rgb(64, 120, 255)",
            "rgba(64 120 255 / 50%)",
            "hsl(222, 100%, 63%)",
            "hsla(222, 100%, 63%, 0.5)",
        ];
        let words = [
            "background: #4078FF;",
            "4078FF",
            "tan",
            "see rgb(1, 2, 3)",
            "plain words",
        ];
        for t in colours.iter().chain(&words) {
            s.add_text((*t).into());
        }
        let tile = |s: &crate::store::Store, text: &str| {
            let c = s.clips.iter().find(|c| c.text() == Some(text)).unwrap();
            matches!(text_tile(c, &s.settings), Tile::Swatch(_))
        };
        for t in colours {
            assert!(tile(&s, t), "{t}");
        }
        for t in words {
            assert!(!tile(&s, t), "{t}");
        }
        // See-through colours keep their opacity in the swatch.
        let c = s
            .clips
            .iter()
            .find(|c| c.text() == Some("#4078FF80"))
            .unwrap();
        match text_tile(c, &s.settings) {
            Tile::Swatch(col) => {
                assert_eq!((col.r, col.g, col.b, col.a), (0x40, 0x78, 0xff, 0x80));
            }
            _ => panic!("a swatch"),
        }
        s.settings.color_bare_hex = true;
        s.settings.color_names = true;
        assert!(tile(&s, "4078FF") && tile(&s, "tan"));
        assert!(!tile(&s, "background: #4078FF;") && !tile(&s, "plain words"));
        // A hidden item never gets one, even when it is a colour.
        let i = s
            .clips
            .iter()
            .position(|c| c.text() == Some("#fff"))
            .unwrap();
        s.clips[i].sensitive = Some(store::Sensitive::Manual);
        assert!(!tile(&s, "#fff"));
    }

    #[test]
    fn the_countdown_turns_danger_in_its_last_ten_seconds() {
        let pal = th::palette_for(false, &th::Prefs::default());
        assert_eq!(countdown_color(&pal, 11), pal.temporary);
        assert_eq!(countdown_color(&pal, 10), pal.danger);
        assert_eq!(countdown_color(&pal, 0), pal.danger);
    }
}
