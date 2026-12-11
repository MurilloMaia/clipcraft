//! The Slate components (docs/specs/slate.md §4): one function per component, named by role.
//!
//! Every component takes its text in English and translates it (or shows it as given, where the
//! text can be a name: badges, status lines, empty states, sidebar items), reports its name, role
//! and state through `theme::accessible`, draws the keyboard focus ring, allocates at least
//! `CONTROL_H` (32) of height for anything clickable, draws a 1 pt `border_control` edge in High
//! contrast where other themes have none, and uses only the §2 tokens: no raw colour appears in
//! this file (a test checks it).
//!
//! States (`00-03-components`): Default, Hover (`hover` fill, faded over `MOTION_FAST`), Pressed
//! (the whole control at 0.8 opacity), Focus (the ring) and Disabled (0.45 opacity through egui's
//! `disabled_alpha`, no hover, reported as disabled).

use crate::icons::{self, Icon};
use crate::theme::{self as th, Pal, Step, Weight, tok};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};

// ------------------------------------------------------------------ shared

fn radius() -> u8 {
    th::control_radius()
}

fn cr(r: u8) -> CornerRadius {
    CornerRadius::same(r)
}

fn font(ui: &Ui, step: Step, weight: Weight) -> FontId {
    th::font_at(ui.ctx(), step, weight)
}

/// High contrast draws an edge where the other themes have none, and no shadows.
fn hc(pal: &Pal) -> bool {
    pal.theme == th::ColorTheme::HighContrast
}

/// A state the components gallery shows on purpose (`with_forced`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Forced {
    Hover,
    Pressed,
    Focus,
}

fn forced_key() -> Id {
    Id::unique("widgets-forced-state")
}

fn forced(ctx: &egui::Context) -> Option<Forced> {
    ctx.data(|d| d.get_temp::<Option<Forced>>(forced_key()))
        .flatten()
}

/// Draw the components in `add` as if they were hovered, pressed or focused (the gallery only).
pub fn with_forced<R>(ui: &mut Ui, state: Forced, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.ctx()
        .data_mut(|d| d.insert_temp(forced_key(), Some(state)));
    let r = add(ui);
    ui.ctx()
        .data_mut(|d| d.insert_temp(forced_key(), None::<Forced>));
    r
}

/// How a control is being touched this frame.
#[derive(Clone, Copy, Debug)]
struct Touch {
    /// 0..1, faded over `MOTION_FAST`.
    hover: f32,
    pressed: bool,
    focus: bool,
}

fn touch(ui: &Ui, resp: &Response) -> Touch {
    let f = forced(ui.ctx());
    let enabled = ui.is_enabled();
    let hovered = enabled && (resp.hovered() || f == Some(Forced::Hover));
    let hover = th::fade(ui.ctx(), resp.id.with("hover"), hovered, tok::MOTION_FAST);
    let pressed = enabled && (resp.is_pointer_button_down_on() || f == Some(Forced::Pressed));
    let focus = th::shows_focus(resp) || f == Some(Forced::Focus);
    Touch {
        hover,
        pressed,
        focus,
    }
}

/// The painter for a control: the whole control at 0.8 opacity while pressed.
fn painter(ui: &Ui, t: Touch) -> egui::Painter {
    let mut p = ui.painter().clone();
    if t.pressed {
        p.multiply_opacity(0.8);
    }
    p
}

/// Name, role and state for a screen reader, and the focus ring (also when the gallery forces
/// it).
fn finish(
    ui: &Ui,
    resp: &Response,
    rect: Rect,
    r: u8,
    role: egui::Role,
    label: &str,
    selected: Option<bool>,
) {
    th::accessible(ui, resp, rect, r, role, label, selected);
    if forced(ui.ctx()) == Some(Forced::Focus) && !th::shows_focus(resp) {
        th::paint_focus_ring(ui.painter(), rect, r);
    }
}

fn galley(ui: &Ui, text: &str, font: FontId) -> std::sync::Arc<egui::Galley> {
    ui.painter()
        .layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER)
}

fn text_at(p: &egui::Painter, pos: Pos2, g: std::sync::Arc<egui::Galley>, color: Color32) {
    p.galley_with_override_text_color(pos, g, color);
}

// ------------------------------------------------------------------ buttons (§4.1)

/// The five kinds of button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The one filled button of a window or dialog.
    Primary,
    /// Copy only, New snippet, Cancel, …
    Secondary,
    /// Menu-like buttons in bars.
    Ghost,
    /// "Clear everything" beside a danger-fill confirm.
    Danger,
    /// Every destructive confirm.
    DangerFill,
}

/// (fill, hovered fill, stroke, text) of a button kind.
fn button_colors(pal: &Pal, kind: Kind) -> (Color32, Color32, Option<Color32>, Color32) {
    let edge = hc(pal).then_some(pal.border_control);
    match kind {
        Kind::Primary => (
            pal.accent_fill,
            th::over(th::alpha(pal.accent_on_fill, 26), pal.accent_fill),
            edge,
            pal.accent_on_fill,
        ),
        Kind::Secondary => (
            pal.surface,
            pal.hover,
            Some(pal.border_control),
            pal.text_primary,
        ),
        Kind::Ghost => (Color32::TRANSPARENT, pal.hover, None, pal.text_primary),
        Kind::Danger => (pal.surface, pal.danger_bg, Some(pal.danger), pal.danger),
        Kind::DangerFill => (
            pal.danger_fill,
            th::over(th::alpha(pal.on_danger, 26), pal.danger_fill),
            edge,
            pal.on_danger,
        ),
    }
}

/// A button: height 32, padding 12, `Body` Medium, radius `control_radius()`. The text is
/// translated.
pub fn button(ui: &mut Ui, kind: Kind, text: &str) -> Response {
    button_icon(ui, kind, None, text)
}

/// A button with an optional 16-point line icon before the label (8 apart).
pub fn button_icon(ui: &mut Ui, kind: Kind, icon: Option<Icon>, text: &str) -> Response {
    button_with_chevron(ui, kind, icon, text, None)
}

/// A button that opens a menu or a pop-over: a button with a chevron after the label (down while
/// the pop-over is closed, up while `open`), 8 points from the text.
pub fn button_menu(ui: &mut Ui, kind: Kind, text: &str, open: bool) -> Response {
    button_with_chevron(ui, kind, None, text, Some(open))
}

fn button_with_chevron(
    ui: &mut Ui,
    kind: Kind,
    icon: Option<Icon>,
    text: &str,
    chevron: Option<bool>,
) -> Response {
    let text = crate::i18n::t(text);
    let pal = th::pal(ui.ctx());
    let g = galley(ui, text, font(ui, Step::Body, Weight::Medium));
    let icon_w = match (icon.is_some(), text.is_empty()) {
        (false, _) => 0.0,
        (true, true) => 16.0,
        (true, false) => 24.0,
    };
    let chevron_w = if chevron.is_some() { 24.0 } else { 0.0 };
    let w = (12.0 + icon_w + g.size().x + chevron_w + 12.0).max(tok::CONTROL_H);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, tok::CONTROL_H), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let (fill, hover_fill, stroke, fg) = button_colors(&pal, kind);
    if kind == Kind::Primary {
        // The glow sits outside the button (drawn first, so the fill covers its inside).
        th::glow(&p, rect, radius(), th::glow_color(&pal), 16, 0, [0, 0]);
    }
    p.rect_filled(rect, cr(radius()), th::lerp(fill, hover_fill, t.hover));
    if let Some(s) = stroke {
        p.rect_stroke(
            rect,
            cr(radius()),
            Stroke::new(tok::STROKE_CONTROL, s),
            StrokeKind::Inside,
        );
    }
    let left = rect.center().x - (icon_w + g.size().x + chevron_w) / 2.0;
    if let Some(ic) = icon {
        icons::paint_at(&p, ic, pos2(left + 8.0, rect.center().y), 16.0, fg);
    }
    let text_w = g.size().x;
    text_at(
        &p,
        pos2(left + icon_w, rect.center().y - g.size().y / 2.0),
        g,
        fg,
    );
    if let Some(open) = chevron {
        let ic = if open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        };
        icons::paint_at(
            &p,
            ic,
            pos2(left + icon_w + text_w + 16.0, rect.center().y),
            16.0,
            fg,
        );
    }
    finish(ui, &resp, rect, radius(), egui::Role::Button, text, None);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A 32 × 32 icon-only button (Secondary look, the icon in `text_secondary`). `name` (translated)
/// is what a screen reader says and the tooltip shows.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    icon_button_with(ui, icon, name, false, false)
}

/// `icon_button`, `on` (a toggle that is on: `selected` fill, `accent_text` icon) or `danger`
/// (Delete: neutral at rest, `danger` on hover and focus).
pub fn icon_button_with(ui: &mut Ui, icon: Icon, name: &str, on: bool, danger: bool) -> Response {
    let name = if name.is_empty() {
        ""
    } else {
        crate::i18n::t(name)
    };
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tok::CONTROL_H), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let alarm = danger && (t.hover > 0.5 || t.focus);
    let fill = if on {
        pal.selected
    } else {
        th::lerp(
            pal.surface,
            if alarm { pal.surface } else { pal.hover },
            t.hover,
        )
    };
    p.rect_filled(rect, cr(radius()), fill);
    let edge = if alarm {
        pal.danger
    } else {
        pal.border_control
    };
    p.rect_stroke(
        rect,
        cr(radius()),
        Stroke::new(tok::STROKE_CONTROL, edge),
        StrokeKind::Inside,
    );
    let fg = if alarm {
        pal.danger
    } else if on {
        pal.accent_text
    } else {
        th::lerp(pal.text_secondary, pal.text_primary, t.hover)
    };
    icons::paint_at(&p, icon, rect.center(), 16.0, fg);
    finish(
        ui,
        &resp,
        rect,
        radius(),
        egui::Role::Button,
        name,
        if on { Some(true) } else { None },
    );
    let resp = if name.is_empty() {
        resp
    } else {
        resp.on_hover_text(name)
    };
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A text-only button: no fill, `accent_text` Medium, height 32, `hover` on hover, and an
/// optional quiet key after it ("⌘Z", `Caption` `text_tertiary`). The text is translated.
pub fn text_button(ui: &mut Ui, text: &str, quiet_key: Option<&str>) -> Response {
    let text = crate::i18n::t(text);
    let pal = th::pal(ui.ctx());
    let g = galley(ui, text, font(ui, Step::Body, Weight::Medium));
    let k = quiet_key.map(|k| galley(ui, k, font(ui, Step::Caption, Weight::Regular)));
    let kw = k.as_ref().map_or(0.0, |k| k.size().x + 6.0);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(8.0 + g.size().x + kw + 8.0, tok::CONTROL_H),
        Sense::click(),
    );
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    p.rect_filled(
        rect,
        cr(radius()),
        th::alpha(pal.hover, (255.0 * t.hover) as u8),
    );
    let x = rect.left() + 8.0;
    let gw = g.size().x;
    text_at(
        &p,
        pos2(x, rect.center().y - g.size().y / 2.0),
        g,
        pal.accent_text,
    );
    if let Some(k) = k {
        text_at(
            &p,
            pos2(x + gw + 6.0, rect.center().y - k.size().y / 2.0),
            k,
            pal.text_tertiary,
        );
    }
    finish(ui, &resp, rect, radius(), egui::Role::Button, text, None);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ chips (§4.2)

/// The one quiet chip: `hover` fill (on: `selected`, `accent_text`), 28 high in a 32 target,
/// `Label` Medium. The text is translated.
pub fn chip(ui: &mut Ui, text: &str, on: bool) -> Response {
    chip_with(ui, None, text, None, on)
}

/// `chip` with an optional icon and count ("Text  14"; the count in `text_tertiary`).
pub fn chip_with(
    ui: &mut Ui,
    icon: Option<Icon>,
    text: &str,
    count: Option<usize>,
    on: bool,
) -> Response {
    chip_impl(ui, None, icon, text, count, on)
}

/// A chip of a row of toggles that is one Tab stop (roving focus): it has a fixed `id`, and only
/// the chip with `tab_stop` takes the focus from Tab (the arrow keys move it between the
/// others; the caller does that). Chosen chips show a check mark. The text is translated.
pub fn chip_toggle(ui: &mut Ui, id: Id, tab_stop: bool, text: &str, on: bool) -> Response {
    let sense = if tab_stop {
        Sense::click()
    } else {
        Sense::CLICK
    };
    chip_impl(
        ui,
        Some((id, sense)),
        on.then_some(Icon::Check),
        text,
        None,
        on,
    )
}

fn chip_impl(
    ui: &mut Ui,
    fixed: Option<(Id, Sense)>,
    icon: Option<Icon>,
    text: &str,
    count: Option<usize>,
    on: bool,
) -> Response {
    let text = crate::i18n::t(text);
    let pal = th::pal(ui.ctx());
    let label = match count {
        Some(n) => format!("{text}  {n}"),
        None => text.to_string(),
    };
    let g = galley(ui, text, font(ui, Step::Label, Weight::Medium));
    let c = count.map(|n| galley(ui, &n.to_string(), font(ui, Step::Caption, Weight::Regular)));
    let icon_w = if icon.is_some() { 20.0 } else { 0.0 };
    let cw = c.as_ref().map_or(0.0, |c| c.size().x + 6.0);
    let size = vec2(8.0 + icon_w + g.size().x + cw + 8.0, tok::CONTROL_H);
    let (target, resp) = match fixed {
        None => ui.allocate_exact_size(size, Sense::click()),
        Some((id, sense)) => {
            let (target, _) = ui.allocate_exact_size(size, Sense::hover());
            (target, ui.interact(target, id, sense))
        }
    };
    let rect = Rect::from_center_size(target.center(), vec2(target.width(), tok::CHIP_H));
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let s = th::fade(ui.ctx(), resp.id.with("on"), on, tok::MOTION_FAST);
    let fill = th::lerp(
        th::lerp(
            pal.hover,
            th::over(th::alpha(pal.text_primary, 14), pal.hover),
            t.hover,
        ),
        pal.selected,
        s,
    );
    p.rect_filled(rect, cr(radius()), fill);
    if hc(&pal) && on {
        p.rect_stroke(
            rect,
            cr(radius()),
            Stroke::new(1.0, pal.border_control),
            StrokeKind::Inside,
        );
    }
    let fg = th::lerp(pal.text_primary, pal.accent_text, s);
    let mut x = rect.left() + 8.0;
    if let Some(ic) = icon {
        icons::paint_at(&p, ic, pos2(x + 7.0, rect.center().y), 14.0, fg);
        x += icon_w;
    }
    let gw = g.size().x;
    text_at(&p, pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    if let Some(c) = c {
        text_at(
            &p,
            pos2(x + gw + 6.0, rect.center().y - c.size().y / 2.0),
            c,
            pal.text_tertiary,
        );
    }
    finish(
        ui,
        &resp,
        rect,
        radius(),
        egui::Role::Button,
        &label,
        Some(on),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ section headers (§4.4, §4.16)

/// "Pinned", "Recent": `Caption` Medium in `text_tertiary`, sentence case, 24 high, 12 from the
/// left, no rule. The text is translated.
pub fn section_header(ui: &mut Ui, text: &str) -> Response {
    section_heading(ui, crate::i18n::t(text))
}

/// `section_header` with its text shown as given.
pub fn section_heading(ui: &mut Ui, text: &str) -> Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), tok::SECTION_HEADER_H),
        Sense::hover(),
    );
    let g = galley(ui, text, font(ui, Step::Caption, Weight::Medium));
    text_at(
        ui.painter(),
        pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0),
        g,
        pal.text_tertiary,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, text));
    resp
}

/// A heading over a group of sidebar children (the Settings groups, docs/specs/settings-ia.md
/// §2): `Caption` Medium in `text_tertiary`, 24 high, level with the children's icons. A label
/// only: it takes no click and no focus. Shows `text` as given (callers translate).
pub fn sidebar_heading(ui: &mut Ui, text: &str) -> Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), tok::SECTION_HEADER_H),
        Sense::hover(),
    );
    let g = galley(ui, text, font(ui, Step::Caption, Weight::Medium));
    text_at(
        ui.painter(),
        pos2(rect.left() + 12.0 + 16.0, rect.bottom() - 4.0 - g.size().y),
        g,
        pal.text_tertiary,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, text));
    resp
}

/// A section header with a 12-point chevron that turns as it opens (`openness` 0 shut to 1 open);
/// clickable, 32 high. Shows `text` as given (callers translate). The disclosure of §4.16.
pub fn disclosure_header(ui: &mut Ui, text: &str, openness: f32) -> Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), tok::CONTROL_H), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    p.rect_filled(
        rect,
        cr(radius()),
        th::alpha(pal.hover, (255.0 * t.hover) as u8),
    );
    let color = th::lerp(pal.text_tertiary, pal.text_secondary, t.hover);
    let c = pos2(rect.left() + 12.0 + 6.0, rect.center().y);
    // ▸ turning to ▾.
    let a = openness * std::f32::consts::FRAC_PI_2;
    let rot = |x: f32, y: f32| c + vec2(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos());
    p.line(
        vec![rot(-1.5, -3.5), rot(2.0, 0.0), rot(-1.5, 3.5)],
        Stroke::new(1.5, color),
    );
    let g = galley(ui, text, font(ui, Step::Caption, Weight::Medium));
    text_at(
        &p,
        pos2(rect.left() + 32.0, rect.center().y - g.size().y / 2.0),
        g,
        color,
    );
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::DisclosureTriangle,
            ui.is_enabled(),
            openness > 0.5,
            text,
        )
    });
    th::focus_ring(ui.painter(), &resp, rect, radius());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A part that opens under a disclosure header; closed by default unless `default_open`. The
/// text is translated.
pub fn disclosure<R>(
    ui: &mut Ui,
    id_salt: &str,
    text: &str,
    default_open: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let id = ui.make_persistent_id(id_salt);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        id,
        default_open,
    );
    let openness = state.openness(ui.ctx());
    if disclosure_header(ui, crate::i18n::t(text), openness).clicked() {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, add).map(|r| r.inner)
}

// ------------------------------------------------------------------ inputs (§4.5)

/// The box every field draws: `surface`, a 1 pt `border_control` edge (`danger` when `error`),
/// radius `control_radius()`, 32 high.
pub fn field_frame(pal: &Pal, error: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(
            tok::STROKE_CONTROL,
            if error {
                pal.danger
            } else {
                pal.border_control
            },
        ))
        .corner_radius(cr(radius()))
        .inner_margin(egui::Margin::symmetric(8, 0))
}

/// A search field: a leading 16-point search icon in `text_tertiary`, the text, and a quiet key
/// ("⌘F") while it is empty. `hint` is translated.
pub fn search_field(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    quiet_key: Option<&str>,
    width: f32,
) -> Response {
    search_field_with_id(ui, text, hint, quiet_key, width, None)
}

/// `search_field` with the text box's own id (for a screen whose keys look at its focus).
pub fn search_field_with_id(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    quiet_key: Option<&str>,
    width: f32,
    id: Option<Id>,
) -> Response {
    let pal = th::pal(ui.ctx());
    let hint = crate::i18n::t(hint);
    let inner = field_frame(&pal, false).show(ui, |ui| {
        ui.set_width(width - 16.0);
        ui.set_height(tok::CONTROL_H);
        ui.horizontal_centered(|ui| {
            icons::show(ui, Icon::Search, 16.0, pal.text_tertiary);
            let key_w = if text.is_empty() {
                quiet_key.map_or(0.0, |k| {
                    galley(ui, k, font(ui, Step::Caption, Weight::Regular))
                        .size()
                        .x
                        + 8.0
                })
            } else {
                0.0
            };
            let edit = egui::TextEdit::singleline(text)
                .frame(egui::Frame::NONE)
                .min_size(vec2(0.0, tok::CONTROL_H))
                .align(Align2::LEFT_CENTER)
                .hint_text(hint)
                .desired_width(ui.available_width() - key_w)
                .font(font(ui, Step::Body, Weight::Regular));
            let edit = match id {
                Some(id) => edit.id(id),
                None => edit,
            };
            let r = ui.add(edit);
            if let (true, Some(k)) = (text.is_empty(), quiet_key) {
                ui.label(
                    egui::RichText::new(k)
                        .font(font(ui, Step::Caption, Weight::Regular))
                        .color(pal.text_tertiary),
                );
            }
            r
        })
        .inner
    });
    let r = inner.inner;
    if th::shows_focus(&r) || forced(ui.ctx()) == Some(Forced::Focus) {
        th::paint_focus_ring(ui.painter(), inner.response.rect, radius());
    }
    r
}

/// Give a text field its label's words, so a screen reader names it (its label is drawn
/// above it as a separate line).
pub(crate) fn name_field(r: &Response, name: &str) {
    r.ctx.accesskit_node_builder(r.id, |n| n.set_label(name));
}

/// A field's label above it: `Label` in `text_secondary`. Shown as given.
pub(crate) fn field_label(ui: &mut Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
            .color(pal.text_secondary),
    );
}

/// A boxed field drawn around any content (the number field, an error field in the gallery):
/// `add` gets the inside of the box.
pub fn boxed<R>(
    ui: &mut Ui,
    width: f32,
    error: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let pal = th::pal(ui.ctx());
    field_frame(&pal, error).show(ui, |ui| {
        ui.set_width(width - 16.0);
        ui.set_height(tok::CONTROL_H);
        ui.horizontal_centered(add).inner
    })
}

/// A drop-down: egui's combo box in a 32-point field (its menu is styled by `apply_style`), with
/// the spec's chevron (§4.7) in place of egui's triangle. A screen reader names it by the form
/// line it sits on (`form_label`), and reads the current choice as its value.
pub fn select<R>(
    ui: &mut Ui,
    id_salt: &str,
    current_text: &str,
    width: f32,
    add_menu: impl FnOnce(&mut Ui) -> R,
) -> Response {
    let name = form_label(ui.ctx());
    select_named(ui, id_salt, name.as_deref(), current_text, width, add_menu)
}

/// `select` with its name given (a drop-down whose label is not a form line's).
pub fn select_named<R>(
    ui: &mut Ui,
    id_salt: &str,
    name: Option<&str>,
    current_text: &str,
    width: f32,
    add_menu: impl FnOnce(&mut Ui) -> R,
) -> Response {
    let resp = th::field_scope(ui, |ui| {
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(current_text)
            .width(width)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .icon(select_chevron)
            .show_ui(ui, add_menu)
            .response
    });
    name_control(resp, name)
}

/// `select_named` with more control, for a menu with a text field in it (the language
/// drop-down's search, #278): it stays open on a click inside (`close`) and closes itself with
/// `ui.close()` when something is picked; it may grow to `max_height` before it scrolls (the
/// menu draws its own scroll area, so the field stays put); `before` runs first with the
/// drop-down's id and whether its menu is open, and `add_menu` gets the same id.
#[allow(
    clippy::too_many_arguments,
    reason = "one drop-down, every knob it has"
)]
pub fn select_with<R>(
    ui: &mut Ui,
    id_salt: &str,
    name: Option<&str>,
    current_text: &str,
    width: f32,
    (close, max_height): (egui::PopupCloseBehavior, f32),
    before: impl FnOnce(&egui::Context, Id, bool),
    add_menu: impl FnOnce(&mut Ui, Id) -> R,
) -> Response {
    let resp = th::field_scope(ui, |ui| {
        // The salt the combo box itself hashes, so the id is the one it uses.
        let id = ui.make_persistent_id(egui::IdSalt::new(id_salt));
        before(ui.ctx(), id, egui::ComboBox::is_open(ui.ctx(), id));
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(current_text)
            .width(width)
            .height(max_height)
            .icon(select_chevron)
            .close_behavior(close)
            .show_ui(ui, |ui| add_menu(ui, id))
            .response
    });
    name_control(resp, name)
}

/// The chevron of a drop-down (§4.7): `ChevronDown` (up while its menu is open), 16 points, in
/// `text_secondary`. For `egui::ComboBox::icon`.
pub fn select_chevron(ui: &Ui, rect: Rect, _visuals: &egui::style::WidgetVisuals, open: bool) {
    let pal = th::pal(ui.ctx());
    let icon = if open {
        Icon::ChevronUp
    } else {
        Icon::ChevronDown
    };
    let color = if ui.is_enabled() {
        pal.text_secondary
    } else {
        pal.text_tertiary
    };
    icons::paint_at(ui.painter(), icon, rect.center(), 16.0, color);
}

fn form_label_key() -> egui::Id {
    egui::Id::unique("form-line-label")
}

/// The label of the form line being drawn (`settings_ui::row`), so the drop-downs and number
/// fields on it get it as their accessible name. `None` outside a form line.
pub fn set_form_label(ctx: &egui::Context, label: Option<&str>) {
    ctx.data_mut(|d| match label {
        Some(l) if !l.is_empty() => {
            d.insert_temp(form_label_key(), l.to_string());
        }
        _ => d.remove::<String>(form_label_key()),
    });
}

pub fn form_label(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(form_label_key()))
}

/// Give a drop-down or number field its accessible name (#41 follow-up): `name`, else the form
/// line's label. egui names neither (a drop-down reads only its value, a number field its
/// suffix).
pub fn name_control(resp: Response, name: Option<&str>) -> Response {
    match name.map(str::to_string).or_else(|| form_label(&resp.ctx)) {
        Some(n) => resp.accessible_name(n),
        None => resp,
    }
}

/// egui's sliders drawn in `add` in the Slate look (spec §4.5): the rail in `hover`, the filled
/// part in `accent_fill` (egui fills it with the selection colour, a pale tint in Slate, hence
/// the scoped override), the knob `surface` with a `border_control` edge. Use
/// `.trailing_fill(true)` on the slider.
pub fn slider_scope<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pal = th::pal(ui.ctx());
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.selection.bg_fill = pal.accent_fill;
        v.slider_trailing_fill = true;
        v.widgets.inactive.bg_fill = pal.hover;
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.fg_stroke = Stroke::new(1.0, pal.border_control);
        }
        for w in [&mut v.widgets.hovered, &mut v.widgets.active] {
            w.bg_fill = pal.surface;
        }
        add(ui)
    })
    .inner
}

// ------------------------------------------------------------------ switches, checkboxes, radios (§4.6)

/// A switch: track 36 × 20 (on: `accent_fill` with a 14-point `accent_on_fill` knob at the right;
/// off: `surface` with a `border_control` edge and a 12-point `border_control` knob at the left),
/// the knob sliding over `MOTION_FAST`, in a 32-point target. `name` (translated) is read out;
/// nothing is drawn beside it.
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let name = crate::i18n::t(name);
    let (target, mut resp) =
        ui.allocate_exact_size(vec2(tok::SWITCH.0, tok::CONTROL_H), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let rect = Rect::from_center_size(target.center(), vec2(tok::SWITCH.0, tok::SWITCH.1));
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    paint_switch(ui, &p, &resp, rect, *on, t.hover);
    finish(
        ui,
        &resp,
        rect,
        tok::R_FULL,
        egui::Role::CheckBox,
        name,
        Some(*on),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The track and knob of a switch in `rect` (36 × 20), the knob sliding over `MOTION_FAST`.
fn paint_switch(ui: &Ui, p: &egui::Painter, resp: &Response, rect: Rect, on: bool, hover: f32) {
    let pal = th::pal(ui.ctx());
    let k = th::anim(ui.ctx(), resp.id.with("knob"), on, tok::MOTION_FAST);
    if on {
        p.rect_filled(rect, cr(tok::R_FULL), pal.accent_fill);
        if hc(&pal) {
            p.rect_stroke(
                rect,
                cr(tok::R_FULL),
                Stroke::new(1.0, pal.border_control),
                StrokeKind::Inside,
            );
        }
    } else {
        p.rect_filled(
            rect,
            cr(tok::R_FULL),
            th::lerp(pal.surface, pal.hover, hover),
        );
        p.rect_stroke(
            rect,
            cr(tok::R_FULL),
            Stroke::new(tok::STROKE_CONTROL, pal.border_control),
            StrokeKind::Inside,
        );
    }
    let d = th::lerp_f(tok::SWITCH_KNOB.1, tok::SWITCH_KNOB.0, k);
    let x = th::lerp_f(rect.left() + 4.0 + d / 2.0, rect.right() - 3.0 - d / 2.0, k);
    p.circle_filled(
        pos2(x, rect.center().y),
        d / 2.0,
        if on {
            pal.accent_on_fill
        } else {
            pal.border_control
        },
    );
}

/// The 18-point box of a checkbox or the circle of a radio, at `center`.
fn paint_check(p: &egui::Painter, pal: &Pal, center: Pos2, on: bool, round: bool, hover: f32) {
    let rect = Rect::from_center_size(center, Vec2::splat(tok::CHECK));
    let r = if round { tok::R_FULL } else { tok::R_BADGE };
    if on {
        p.rect_filled(rect, cr(r), pal.accent_fill);
        if hc(pal) {
            p.rect_stroke(
                rect,
                cr(r),
                Stroke::new(1.0, pal.border_control),
                StrokeKind::Inside,
            );
        }
        if round {
            p.circle_filled(center, 4.0, pal.accent_on_fill);
        } else {
            let at = |x: f32, y: f32| center + vec2(x, y);
            p.line(
                vec![at(-4.5, 0.2), at(-1.4, 3.3), at(4.6, -3.3)],
                Stroke::new(tok::STROKE_CHECK, pal.accent_on_fill),
            );
        }
    } else {
        p.rect_filled(rect, cr(r), th::lerp(pal.surface, pal.hover, hover));
        p.rect_stroke(
            rect,
            cr(r),
            Stroke::new(tok::STROKE_CHECK_OFF, pal.border_control),
            StrokeKind::Inside,
        );
    }
}

fn check_row(ui: &mut Ui, on: bool, round: bool, text: &str, help: Option<&str>) -> Response {
    let pal = th::pal(ui.ctx());
    let g = galley(ui, text, font(ui, Step::Body, Weight::Regular));
    let h = help.map(|h| {
        let w = ui.available_width().max(120.0) - 26.0;
        ui.painter().layout(
            h.to_string(),
            font(ui, Step::Label, Weight::Regular),
            Color32::PLACEHOLDER,
            w,
        )
    });
    let height = match &h {
        Some(h) => (8.0 + g.size().y + 2.0 + h.size().y + 8.0).max(tok::CONTROL_H),
        None => tok::CONTROL_H,
    };
    let width = 26.0 + g.size().x.max(h.as_ref().map_or(0.0, |h| h.size().x));
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let top = if h.is_some() {
        rect.top() + 8.0
    } else {
        rect.center().y - g.size().y / 2.0
    };
    paint_check(
        &p,
        &pal,
        pos2(rect.left() + 9.0, top + g.size().y / 2.0),
        on,
        round,
        t.hover,
    );
    let gy = g.size().y;
    text_at(&p, pos2(rect.left() + 26.0, top), g, pal.text_primary);
    if let Some(h) = h {
        text_at(
            &p,
            pos2(rect.left() + 26.0, top + gy + 2.0),
            h,
            pal.text_secondary,
        );
    }
    let role = if round {
        egui::Role::RadioButton
    } else {
        egui::Role::CheckBox
    };
    let ring = Rect::from_center_size(
        pos2(rect.left() + 9.0, top + gy / 2.0),
        Vec2::splat(tok::CHECK),
    );
    th::accessible(
        ui,
        &resp,
        ring,
        if round { tok::R_FULL } else { tok::R_BADGE },
        role,
        text,
        Some(on),
    );
    if forced(ui.ctx()) == Some(Forced::Focus) && !th::shows_focus(&resp) {
        th::paint_focus_ring(ui.painter(), ring, tok::R_BADGE);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A checkbox (18 × 18, radius 4) with its label (`Body`) and optional help under it (`Label`
/// `text_secondary`), in a row at least 32 high. Both texts are translated.
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: &str, help: Option<&str>) -> Response {
    let mut resp = check_row(
        ui,
        *on,
        false,
        crate::i18n::t(text),
        help.map(crate::i18n::t),
    );
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

/// A radio (18, round, an 8-point dot when on) with its label and optional help. Returns the
/// response; the caller picks the value on `clicked()`. Both texts are translated.
pub fn radio(ui: &mut Ui, on: bool, text: &str, help: Option<&str>) -> Response {
    check_row(ui, on, true, crate::i18n::t(text), help.map(crate::i18n::t))
}

// ------------------------------------------------------------------ menus (§4.7)

/// Options of a menu item.
#[derive(Clone, Copy, Default, Debug)]
pub struct MenuFlags {
    /// The menu has a check column: Some(on) for every item of such a menu.
    pub checked: Option<bool>,
    pub danger: bool,
    pub submenu: bool,
}

/// A menu's container: `raised`, padding 4, radius `R_CARD`, 1 pt `border_subtle`, the popover
/// elevation (none in High contrast).
pub fn menu_frame(pal: &Pal) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.raised)
        .stroke(Stroke::new(
            1.0,
            if hc(pal) {
                pal.border_control
            } else {
                pal.border_subtle
            },
        ))
        .corner_radius(cr(tok::R_CARD))
        .inner_margin(egui::Margin::same(4))
        .shadow(th::shadow(pal, tok::ELEV_POPOVER))
}

/// One menu item: 32 high, padding 8, radius 4, an optional check slot and leading icon, the
/// label (`Body`), a trailing shortcut (`Label` `text_tertiary`) or a submenu chevron. The text is
/// translated; `shortcut` is shown as given.
pub fn menu_item(
    ui: &mut Ui,
    icon: Option<Icon>,
    text: &str,
    shortcut: Option<&str>,
    flags: MenuFlags,
) -> Response {
    menu_item_lead(ui, icon.map(MenuLead::Icon), text, shortcut, flags)
}

/// `menu_item` led by a 16-point picture (a texture, tinted with `tint`) in place of an icon:
/// the menu-bar mark choices (#344).
pub fn menu_item_image(
    ui: &mut Ui,
    texture: egui::TextureId,
    tint: Color32,
    text: &str,
    flags: MenuFlags,
) -> Response {
    menu_item_lead(ui, Some(MenuLead::Image(texture, tint)), text, None, flags)
}

/// What leads a menu item's label, after its check slot.
enum MenuLead {
    Icon(Icon),
    Image(egui::TextureId, Color32),
}

fn menu_item_lead(
    ui: &mut Ui,
    icon: Option<MenuLead>,
    text: &str,
    shortcut: Option<&str>,
    flags: MenuFlags,
) -> Response {
    let text = crate::i18n::t(text);
    let pal = th::pal(ui.ctx());
    let enabled = ui.is_enabled();
    let g = galley(ui, text, font(ui, Step::Body, Weight::Regular));
    let s = shortcut.map(|s| galley(ui, s, font(ui, Step::Label, Weight::Regular)));
    let lead =
        if flags.checked.is_some() { 24.0 } else { 0.0 } + if icon.is_some() { 24.0 } else { 0.0 };
    let trail =
        s.as_ref().map_or(0.0, |s| s.size().x + 16.0) + if flags.submenu { 24.0 } else { 0.0 };
    // Full width of the menu once it has its size, so the hover highlight spans it. In the
    // popup's sizing pass the item asks for its content only: the available width there is the
    // popup's maximum, and asking for it made every menu as wide as that.
    let content = 8.0 + lead + g.size().x + trail + 8.0;
    let w = if ui.is_sizing_pass() {
        content
    } else {
        content.max(ui.available_width())
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, tok::CONTROL_H), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    p.rect_filled(
        rect,
        cr(tok::R_BADGE),
        th::alpha(pal.hover, (255.0 * t.hover) as u8),
    );
    let fg = if !enabled {
        pal.text_tertiary
    } else if flags.danger {
        pal.danger
    } else {
        pal.text_primary
    };
    let icon_fg = if flags.danger {
        pal.danger
    } else {
        pal.text_secondary
    };
    let mut x = rect.left() + 8.0;
    if let Some(on) = flags.checked {
        if on {
            icons::paint_at(
                &p,
                Icon::Check,
                pos2(x + 8.0, rect.center().y),
                16.0,
                pal.accent_text,
            );
        }
        x += 24.0;
    }
    match icon {
        Some(MenuLead::Icon(ic)) => {
            icons::paint_at(&p, ic, pos2(x + 8.0, rect.center().y), 16.0, icon_fg);
            x += 24.0;
        }
        Some(MenuLead::Image(texture, tint)) => {
            let at = Rect::from_center_size(pos2(x + 8.0, rect.center().y), vec2(16.0, 16.0));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.image(
                texture,
                at,
                uv,
                if enabled { tint } else { pal.text_tertiary },
            );
            x += 24.0;
        }
        None => {}
    }
    text_at(&p, pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    let mut right = rect.right() - 8.0;
    if flags.submenu {
        icons::paint_at(
            &p,
            Icon::ChevronRight,
            pos2(right - 8.0, rect.center().y),
            16.0,
            pal.text_tertiary,
        );
        right -= 24.0;
    }
    if let Some(s) = s {
        text_at(
            &p,
            pos2(right - s.size().x, rect.center().y - s.size().y / 2.0),
            s,
            pal.text_tertiary,
        );
    }
    let role = if flags.checked.is_some() {
        egui::Role::MenuItemCheckBox
    } else {
        egui::Role::MenuItem
    };
    finish(ui, &resp, rect, tok::R_BADGE, role, text, flags.checked);
    resp
}

/// A menu's group header: `Caption` Medium `text_tertiary`, 24 high. Translated.
pub fn menu_header(ui: &mut Ui, text: &str) {
    menu_heading(ui, crate::i18n::t(text));
}

/// `menu_header` with its text shown as given.
pub fn menu_heading(ui: &mut Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    let g = galley(ui, text, font(ui, Step::Caption, Weight::Medium));
    let w = if ui.is_sizing_pass() {
        g.size().x + 16.0
    } else {
        ui.available_width()
    };
    let (rect, _) = ui.allocate_exact_size(vec2(w, tok::SECTION_HEADER_H), Sense::hover());
    text_at(
        ui.painter(),
        pos2(rect.left() + 8.0, rect.center().y - g.size().y / 2.0),
        g,
        pal.text_tertiary,
    );
}

/// A hairline between menu groups, 4 above and below.
pub fn menu_separator(ui: &mut Ui) {
    let pal = th::pal(ui.ctx());
    // Nothing to ask for while the popup is measured: the items give it its width.
    let w = if ui.is_sizing_pass() {
        0.0
    } else {
        ui.available_width()
    };
    let (rect, _) = ui.allocate_exact_size(vec2(w, 9.0), Sense::hover());
    let ppp = ui.ctx().pixels_per_point();
    ui.painter().hline(
        rect.x_range().shrink(8.0),
        rect.center().y,
        Stroke::new(1.0 / ppp, pal.border_subtle),
    );
}

/// What a [`choice_row`] says: words first, then one sentence, with the code in quiet text.
pub struct ChoiceRow<'a> {
    /// What it is, in the language of the app (already translated).
    pub title: &'a str,
    /// The code it puts in, as written (`{date:long}`), in `text_secondary`.
    pub code: &'a str,
    /// What it comes to today, after the title (`→ 11 December 2026`); None for no example.
    pub example: Option<&'a str>,
    /// One sentence on what it does (already translated), wrapped under the title.
    pub what: &'a str,
}

/// A row of a pop-over that offers choices which need a sentence each (the Insert picker): the
/// title (`Body` Medium) with its example, the code on the right (`Mono`, `text_secondary`), and
/// under them the sentence (`Label`, `text_secondary`, wrapped). Padding 8, radius 4, the
/// `hover` fill on hover and on the keyboard focus, which also draws the ring; the arrow keys
/// move between rows and Enter chooses (a clickable control, so the focus order is egui's). When
/// the title, example and code do not fit on one line, the example moves under the title. Named
/// for a screen reader by the title, then the sentence.
pub fn choice_row(ui: &mut Ui, row: &ChoiceRow<'_>) -> Response {
    let pal = th::pal(ui.ctx());
    let pad = 8.0;
    let width = if ui.is_sizing_pass() {
        ui.available_width().min(tok::POPOVER_W_WIDE)
    } else {
        ui.available_width()
    };
    let inner = (width - 2.0 * pad).max(40.0);
    let title = galley(ui, row.title, font(ui, Step::Body, Weight::Medium));
    let code = galley(ui, row.code, font(ui, Step::Mono, Weight::Regular));
    let example = row
        .example
        .map(|e| galley(ui, e, font(ui, Step::Body, Weight::Regular)));
    let gap = 12.0;
    let one_line = example.as_ref().map_or(0.0, |e| e.size().x + 8.0);
    let fits = title.size().x + one_line + gap + code.size().x <= inner;
    let what = ui.painter().layout(
        row.what.to_string(),
        font(ui, Step::Label, Weight::Regular),
        Color32::PLACEHOLDER,
        inner,
    );
    let mut height = pad + title.size().y.max(code.size().y) + 2.0 + what.size().y + pad;
    if let (false, Some(e)) = (fits, example.as_ref()) {
        height += e.size().y + 2.0;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let lit = t.hover.max(if t.focus { 1.0 } else { 0.0 });
    p.rect_filled(
        rect,
        cr(tok::R_BADGE),
        th::alpha(pal.hover, (255.0 * lit) as u8),
    );
    let left = rect.left() + pad;
    let mut y = rect.top() + pad;
    let line_h = title.size().y.max(code.size().y);
    let title_w = title.size().x;
    text_at(
        &p,
        pos2(left, y + (line_h - title.size().y) / 2.0),
        title,
        pal.text_primary,
    );
    if let Some(e) = example.as_ref().filter(|_| fits) {
        text_at(
            &p,
            pos2(left + title_w + 8.0, y + (line_h - e.size().y) / 2.0),
            e.clone(),
            pal.text_secondary,
        );
    }
    text_at(
        &p,
        pos2(
            rect.right() - pad - code.size().x,
            y + (line_h - code.size().y) / 2.0,
        ),
        code,
        pal.text_secondary,
    );
    y += line_h + 2.0;
    if let Some(e) = example.filter(|_| !fits) {
        let h = e.size().y;
        text_at(&p, pos2(left, y), e, pal.text_secondary);
        y += h + 2.0;
    }
    text_at(&p, pos2(left, y), what, pal.text_secondary);
    let name = if row.what.is_empty() {
        row.title.to_string()
    } else {
        format!("{}. {}", row.title, row.what)
    };
    finish(
        ui,
        &resp,
        rect,
        tok::R_BADGE,
        egui::Role::MenuItem,
        &name,
        None,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ segmented control (§4.8)

/// One choice of several: a `hover` track (radius `R_CARD`, `border_control` edge, padding 2)
/// with a 28-point chip per option in a 32 target; the chosen one `surface` with the card
/// elevation, `Body` Medium and a 12-point check. ← → move the choice while it has the focus.
/// Option texts are translated. Returns true when the value changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let items: Vec<(T, Option<Icon>, &str)> = options.iter().map(|(v, s)| (*v, None, *s)).collect();
    segmented_any(ui, value, &items)
}

/// `segmented` with icons only; each option's name (translated) is read out and shown as its
/// tooltip.
pub fn segmented_icons<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, Icon, &str)],
) -> bool {
    let items: Vec<(T, Option<Icon>, &str)> =
        options.iter().map(|(v, i, s)| (*v, Some(*i), *s)).collect();
    segmented_any(ui, value, &items)
}

fn segmented_any<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, Option<Icon>, &str)],
) -> bool {
    let pal = th::pal(ui.ctx());
    let body = font(ui, Step::Body, Weight::Regular);
    let medium = font(ui, Step::Body, Weight::Medium);
    let widths: Vec<f32> = options
        .iter()
        .map(|(v, icon, s)| match icon {
            Some(_) => 32.0,
            None => {
                let chosen = *v == *value;
                let f = if chosen { medium.clone() } else { body.clone() };
                galley(ui, crate::i18n::t(s), f).size().x + 20.0 + if chosen { 16.0 } else { 0.0 }
            }
        })
        .collect();
    let total = widths.iter().sum::<f32>() + 2.0 * (options.len() as f32 - 1.0) + 4.0;
    let (track, _) = ui.allocate_exact_size(vec2(total, tok::CONTROL_H), Sense::hover());
    ui.painter().rect_filled(track, cr(tok::R_CARD), pal.hover);
    ui.painter().rect_stroke(
        track,
        cr(tok::R_CARD),
        Stroke::new(tok::STROKE_CONTROL, pal.border_control),
        StrokeKind::Inside,
    );
    let mut x = track.left() + 2.0;
    let mut changed = false;
    let mut moved: Option<isize> = None;
    let n = options.len();
    for (i, ((v, icon, s), w)) in options.iter().zip(&widths).enumerate() {
        let name = crate::i18n::t(s);
        let target = Rect::from_min_size(pos2(x, track.top()), vec2(*w, tok::CONTROL_H));
        let id = ui
            .scope_id()
            .with(("segment", i, track.min.x as i32, track.min.y as i32));
        let resp = ui.interact(target, id, Sense::click());
        let chip = target.shrink2(vec2(0.0, 2.0));
        let chosen = *v == *value;
        let t = touch(ui, &resp);
        let p = painter(ui, t);
        if chosen {
            if !hc(&pal) {
                p.add(th::shadow(&pal, tok::ELEV_CARD).as_shape(chip, cr(radius())));
            }
            p.rect_filled(chip, cr(radius()), pal.surface);
            if hc(&pal) {
                p.rect_stroke(
                    chip,
                    cr(radius()),
                    Stroke::new(1.0, pal.border_control),
                    StrokeKind::Inside,
                );
            }
        } else if t.hover > 0.0 {
            p.rect_filled(
                chip,
                cr(radius()),
                th::alpha(pal.surface, (120.0 * t.hover) as u8),
            );
        }
        match icon {
            Some(ic) => icons::paint_at(
                &p,
                *ic,
                chip.center(),
                16.0,
                if chosen {
                    pal.text_primary
                } else {
                    pal.text_tertiary
                },
            ),
            None => {
                let g = galley(ui, name, if chosen { medium.clone() } else { body.clone() });
                let check_w = if chosen { 16.0 } else { 0.0 };
                let left = chip.center().x - (check_w + g.size().x) / 2.0;
                if chosen {
                    icons::paint_at(
                        &p,
                        Icon::Check,
                        pos2(left + 6.0, chip.center().y),
                        12.0,
                        pal.text_primary,
                    );
                }
                text_at(
                    &p,
                    pos2(left + check_w, chip.center().y - g.size().y / 2.0),
                    g,
                    if chosen {
                        pal.text_primary
                    } else {
                        pal.text_secondary
                    },
                );
            }
        }
        finish(
            ui,
            &resp,
            chip,
            radius(),
            egui::Role::RadioButton,
            name,
            Some(chosen),
        );
        if icon.is_some() {
            resp.clone().on_hover_text(name);
        }
        if resp.clicked() && !chosen {
            *value = *v;
            changed = true;
        }
        if resp.has_focus() {
            // The arrows are this control's (egui would otherwise move the focus with them).
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    resp.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        ..Default::default()
                    },
                );
            });
            let (l, r) = ui.input(|inp| {
                (
                    // ast-grep-ignore: no-raw-key (a segmented control's own arrows)
                    inp.key_pressed(egui::Key::ArrowLeft),
                    // ast-grep-ignore: no-raw-key (a segmented control's own arrows)
                    inp.key_pressed(egui::Key::ArrowRight),
                )
            });
            if l && i > 0 {
                moved = Some(i as isize - 1);
            } else if r && i + 1 < n {
                moved = Some(i as isize + 1);
            }
        }
        x += w + 2.0;
    }
    if let Some(j) = moved {
        let j = j as usize;
        *value = options[j].0;
        changed = true;
        ui.memory_mut(|m| {
            m.request_focus(ui.scope_id().with((
                "segment",
                j,
                track.min.x as i32,
                track.min.y as i32,
            )));
        });
    }
    changed
}

// ------------------------------------------------------------------ dialogs and pop-overs (§4.9, §4.10)

/// A dialog's card: `raised`, padding 20, radius `R_DIALOG`, 1 pt `border_subtle`, the popover
/// elevation (none in High contrast).
pub fn dialog_frame(pal: &Pal) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.raised)
        .stroke(Stroke::new(
            1.0,
            if hc(pal) {
                pal.border_control
            } else {
                pal.border_subtle
            },
        ))
        .corner_radius(cr(tok::R_DIALOG))
        .inner_margin(egui::Margin::same(20))
        .shadow(th::shadow(pal, tok::ELEV_POPOVER))
}

/// What `dialog_buttons` drew.
pub struct DialogButtons {
    pub cancel: Response,
    pub confirm: Response,
    pub extra: Option<Response>,
}

/// The order of a dialog's two main buttons: (cancel first?) — [Cancel] [Confirm] on macOS and
/// GNOME, [Confirm] [Cancel] on Windows and KDE (spec §5.2).
pub fn cancel_first(os: th::Os) -> bool {
    matches!(os, th::Os::Mac | th::Os::Gnome)
}

/// The width `button` takes for `text` (translated here), with no icon.
pub fn button_width(ui: &Ui, text: &str) -> f32 {
    let g = galley(
        ui,
        crate::i18n::t(text),
        font(ui, Step::Body, Weight::Medium),
    );
    (12.0 + g.size().x + 12.0).max(tok::CONTROL_H)
}

/// The width `dialog_buttons` needs for its row, gaps included.
pub fn dialog_buttons_width(ui: &Ui, cancel: &str, confirm: &str, extra_left: Option<&str>) -> f32 {
    let main = button_width(ui, cancel) + 8.0 + button_width(ui, confirm);
    match extra_left {
        Some(e) => button_width(ui, e) + 16.0 + main,
        None => main,
    }
}

/// A dialog's button row: right-aligned, 8 apart, Cancel (Secondary) and the confirm (`confirm_kind`:
/// Primary, or DangerFill when destructive) in this system's order, and an optional third action
/// at the far left. Texts are translated. Cancel is the safe default: the caller gives it the
/// focus (`views::focus_once`).
///
/// Tab walks them safest first, whatever their places: Cancel, then the confirm, then the third
/// action. Tab from the focused Cancel never jumps to the far-left action (before, the row was
/// laid out left to right, so the third action came right after Cancel when Tab wrapped round).
pub fn dialog_buttons(
    ui: &mut Ui,
    cancel: &str,
    confirm: &str,
    confirm_kind: Kind,
    extra_left: Option<(&str, Kind)>,
) -> DialogButtons {
    dialog_buttons_for(ui, th::os(), cancel, confirm, confirm_kind, extra_left)
}

/// `dialog_buttons` laid out for a given system (the per-system tests draw all four).
pub fn dialog_buttons_for(
    ui: &mut Ui,
    os: th::Os,
    cancel: &str,
    confirm: &str,
    confirm_kind: Kind,
    extra_left: Option<(&str, Kind)>,
) -> DialogButtons {
    ui.add_space(4.0);
    let (row, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), tok::CONTROL_H), Sense::hover());
    let (cw, fw) = (button_width(ui, cancel), button_width(ui, confirm));
    let ew = extra_left.map_or(0.0, |(text, _)| button_width(ui, text));
    // Places, right to left: the system's order for the two main buttons, the third at the far
    // left.
    let right = row.right();
    let (cancel_x, confirm_x) = if cancel_first(os) {
        (right - fw - 8.0 - cw, right - fw)
    } else {
        (right - cw, right - cw - 8.0 - fw)
    };
    let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, row.top()), vec2(w, tok::CONTROL_H));
    let mut put = |rect: Rect, kind: Kind, text: &str| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            button(ui, kind, text)
        })
        .inner
    };
    // Made (so reached by Tab) safest first.
    let cancel = put(at(cancel_x, cw), Kind::Secondary, cancel);
    let confirm = put(at(confirm_x, fw), confirm_kind, confirm);
    let extra = extra_left.map(|(text, kind)| put(at(row.left(), ew), kind, text));
    DialogButtons {
        cancel,
        confirm,
        extra,
    }
}

/// A pop-over's card: as a dialog's, padding 16.
pub fn popover_frame(pal: &Pal) -> egui::Frame {
    dialog_frame(pal).inner_margin(egui::Margin::same(16))
}

/// The room inside a [`popover_frame`] that is `outer` wide: less its 16-point margins and its
/// 1-point border on each side.
pub fn popover_inner_width(outer: f32) -> f32 {
    outer - 2.0 * (16.0 + 1.0)
}

/// A pop-over anchored under `anchor` (toggled by clicking it), `width` wide (`POPOVER_W` or
/// `POPOVER_W_WIDE`). It closes on Esc and on a click outside, except while `keep_open` (a
/// shortcut is being recorded inside it).
pub fn popover<R>(
    anchor: &Response,
    width: f32,
    keep_open: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let pal = th::pal(&anchor.ctx);
    let close = if keep_open {
        egui::PopupCloseBehavior::IgnoreClicks
    } else {
        egui::PopupCloseBehavior::CloseOnClickOutside
    };
    egui::Popup::from_toggle_button_response(anchor)
        .width(width)
        .frame(popover_frame(&pal))
        .close_behavior(close)
        .show(add)
        .map(|r| r.inner)
}

// ------------------------------------------------------------------ badges, tiles, keycaps (§4.11, §4.12)

/// The kinds of badge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BadgeKind {
    Neutral,
    Accent,
    New,
    Pinned,
    Temporary,
    Secret,
    Danger,
    Success,
}

/// (fill, text) of a badge kind.
pub fn badge_colors(pal: &Pal, kind: BadgeKind) -> (Color32, Color32) {
    match kind {
        BadgeKind::Neutral => (pal.hover, pal.text_secondary),
        BadgeKind::Accent => (pal.selected, pal.accent_text),
        BadgeKind::New => (pal.accent_fill, pal.accent_on_fill),
        BadgeKind::Pinned => (pal.pinned_bg, pal.pinned),
        BadgeKind::Temporary => (pal.temporary_bg, pal.temporary),
        BadgeKind::Secret => (pal.secret_bg, pal.secret),
        BadgeKind::Danger => (pal.danger_bg, pal.danger),
        BadgeKind::Success => (pal.success_bg, pal.success),
    }
}

/// A badge: 20 high, padding 8, radius 4, `Caption` Medium. Shows `text` as given (it can be a
/// language or folder name): pass interface words through `t`.
pub fn badge(ui: &mut Ui, text: &str, kind: BadgeKind) -> Response {
    let pal = th::pal(ui.ctx());
    let (fill, fg) = badge_colors(&pal, kind);
    let g = galley(ui, text, font(ui, Step::Caption, Weight::Medium));
    let (rect, resp) =
        ui.allocate_exact_size(vec2(g.size().x + 16.0, tok::BADGE_H), Sense::hover());
    ui.painter().rect_filled(rect, cr(tok::R_BADGE), fill);
    if hc(&pal) {
        ui.painter().rect_stroke(
            rect,
            cr(tok::R_BADGE),
            Stroke::new(1.0, pal.border_control),
            StrokeKind::Inside,
        );
    }
    text_at(ui.painter(), rect.center() - g.size() / 2.0, g, fg);
    resp
}

/// The kinds of a kind tile: the only place a kind colour appears in a row (spec §4.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TileKind {
    /// Text, code, link, picture: `hover` fill, the icon in `text_secondary`.
    Neutral,
    // No row shows a pinned or danger tile since the pop-up's rows became list rows (P7); the
    // tests still draw every kind.
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests only"))]
    Pinned,
    Temporary,
    Secret,
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests only"))]
    Danger,
    Success,
}

/// (fill, icon) of a tile kind.
pub fn tile_colors(pal: &Pal, kind: TileKind) -> (Color32, Color32) {
    match kind {
        TileKind::Neutral => (pal.hover, pal.text_secondary),
        TileKind::Pinned => (pal.pinned_bg, pal.pinned),
        TileKind::Temporary => (pal.temporary_bg, pal.temporary),
        TileKind::Secret => (pal.secret_bg, pal.secret),
        TileKind::Danger => (pal.danger_bg, pal.danger),
        TileKind::Success => (pal.success_bg, pal.success),
    }
}

/// A 24 × 24 kind tile with its 16-point icon.
pub fn kind_tile(p: &egui::Painter, rect: Rect, icon: Icon, kind: TileKind) {
    let pal = th::pal(p.ctx());
    let (fill, fg) = tile_colors(&pal, kind);
    p.rect_filled(rect, cr(radius()), fill);
    icons::paint_at(p, icon, rect.center(), 16.0, fg);
}

/// What an app card of the AI apps gallery (#370) shows.
pub struct AppCard<'a> {
    /// Fixed, so the arrow keys can move the focus to a card that is drawn later.
    pub id: Id,
    /// The app's name, and its old name as shown after it ("(formerly Cursor)").
    pub name: &'a str,
    pub former: Option<&'a str>,
    /// Its kind, already translated ("Terminal app").
    pub kind: &'a str,
    pub icon: Icon,
    pub found: bool,
    pub paired: bool,
    /// Only one card of the grid is reached by Tab; the arrows move between them.
    pub tab_stop: bool,
    pub width: f32,
}

/// An app card: one control, 52 high. A 24-point kind tile, the name (cut with "…" when it is
/// long, the whole name in the tooltip), the kind under it and, when it applies, a check and
/// "Paired" (the word carries it; the colour is extra), and a chevron. Its accessible name is
/// "Set up {name}", described by the kind and by "Found on this computer" and "Paired".
pub fn app_card(ui: &mut Ui, c: &AppCard<'_>) -> Response {
    let pal = th::pal(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(c.width, 52.0), Sense::hover());
    let sense = if c.tab_stop {
        Sense::click()
    } else {
        Sense::CLICK
    };
    let resp = ui.interact(rect, c.id, sense);
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let r = tok::R_CARD;
    p.rect_filled(rect, cr(r), th::lerp(pal.surface, pal.hover, t.hover));
    p.rect_stroke(
        rect,
        cr(r),
        Stroke::new(tok::STROKE_CONTROL, pal.border_control),
        StrokeKind::Inside,
    );
    let tile = Rect::from_center_size(
        pos2(rect.left() + 12.0 + 12.0, rect.center().y),
        vec2(24.0, 24.0),
    );
    kind_tile(&p, tile, c.icon, TileKind::Neutral);
    let chevron_x = rect.right() - 12.0 - 8.0;
    icons::paint_at(
        &p,
        Icon::ChevronRight,
        pos2(chevron_x, rect.center().y),
        16.0,
        pal.text_tertiary,
    );
    let text_x = tile.right() + 8.0;
    let text_w = (chevron_x - 8.0 - 8.0 - text_x).max(40.0);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = text_w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('\u{2026}');
    job.append(
        c.name,
        0.0,
        egui::TextFormat::simple(font(ui, Step::Body, Weight::SemiBold), pal.text_primary),
    );
    if let Some(former) = c.former {
        job.append(
            &format!(" {former}"),
            0.0,
            egui::TextFormat::simple(font(ui, Step::Body, Weight::Regular), pal.text_secondary),
        );
    }
    let name_g = ui.painter().layout_job(job);
    let kind_g = galley(ui, c.kind, font(ui, Step::Label, Weight::Regular));
    let paired_g = c.paired.then(|| {
        galley(
            ui,
            crate::i18n::t("Paired"),
            font(ui, Step::Label, Weight::Medium),
        )
    });
    let total = name_g.size().y + 2.0 + kind_g.size().y;
    let top = rect.center().y - total / 2.0;
    p.galley(pos2(text_x, top), name_g.clone(), pal.text_primary);
    let line2 = top + name_g.size().y + 2.0;
    let kind_w = kind_g.size().x;
    text_at(&p, pos2(text_x, line2), kind_g, pal.text_secondary);
    if let Some(g) = paired_g {
        let x = text_x + kind_w + 8.0;
        icons::paint_at(
            &p,
            Icon::Check,
            pos2(x + 6.0, line2 + g.size().y / 2.0),
            12.0,
            pal.success,
        );
        text_at(&p, pos2(x + 16.0, line2), g, pal.success);
    }
    let name = crate::i18n::tf("Set up {}", &[&c.full_name()]);
    finish(ui, &resp, rect, r, egui::Role::Button, &name, None);
    let mut about = vec![c.kind.to_string()];
    if c.found {
        about.push(crate::i18n::t("Found on this computer").to_string());
    }
    if c.paired {
        about.push(crate::i18n::t("Paired").to_string());
    }
    let about = about.join(", ");
    resp.ctx
        .accesskit_node_builder(resp.id, |n| n.set_description(about));
    resp.on_hover_text(c.full_name())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl AppCard<'_> {
    fn full_name(&self) -> String {
        match self.former {
            Some(f) => format!("{} {f}", self.name),
            None => self.name.to_string(),
        }
    }
}

/// The 6-point "a new version is out" dot.
pub fn update_dot(p: &egui::Painter, center: Pos2) {
    let pal = th::pal(p.ctx());
    p.circle_filled(center, 3.0, pal.accent_fill);
}

/// A keyboard key: 20 high, at least 20 wide, padding 4, radius 4, `hover` fill, `Caption`
/// Medium `text_secondary` in Inter (not mono). Shown as given.
pub fn keycap(ui: &mut Ui, text: &str) -> Response {
    let pal = th::pal(ui.ctx());
    let g = galley(ui, text, font(ui, Step::Caption, Weight::Medium));
    let (rect, resp) = ui.allocate_exact_size(
        vec2((g.size().x + 8.0).max(tok::KEYCAP_H), tok::KEYCAP_H),
        Sense::hover(),
    );
    ui.painter().rect_filled(rect, cr(tok::R_BADGE), pal.hover);
    if hc(&pal) {
        ui.painter().rect_stroke(
            rect,
            cr(tok::R_BADGE),
            Stroke::new(1.0, pal.border_control),
            StrokeKind::Inside,
        );
    }
    text_at(
        ui.painter(),
        rect.center() - g.size() / 2.0,
        g,
        pal.text_secondary,
    );
    resp
}

/// A chord as keycaps 2 apart ("⇧ ⌘ V" on a Mac, "Ctrl Shift V" elsewhere).
pub fn chord(ui: &mut Ui, keys: &[&str]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for k in keys {
            keycap(ui, k);
        }
    });
}

/// How wide [`chord`] draws `keys`.
pub fn chord_width(ui: &Ui, keys: &[&str]) -> f32 {
    let caps: f32 = keys
        .iter()
        .map(|k| {
            let g = galley(ui, k, font(ui, Step::Caption, Weight::Medium));
            (g.size().x + 8.0).max(tok::KEYCAP_H)
        })
        .sum();
    caps + 2.0 * keys.len().saturating_sub(1) as f32
}

/// The height of the page dots' row.
pub const DOTS_H: f32 = 12.0;

/// Progress dots (the welcome's pages, a tour's steps): the current one a 16 × 6 accent pill,
/// the others 6-point dots in `text_tertiary`. One node for a screen reader, named `spoken`
/// ("Page 2 of 3", "Step 2 of 6").
pub fn page_dots(ui: &mut Ui, n: usize, current: usize, spoken: &str) -> Response {
    let pal = th::pal(ui.ctx());
    let width = (n as f32 - 1.0) * 10.0 + 16.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, DOTS_H), Sense::hover());
    let mut x = rect.left();
    for i in 0..n {
        if i == current {
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(x, rect.center().y - 3.0), vec2(16.0, 6.0)),
                egui::CornerRadius::same(3),
                pal.accent_fill,
            );
            x += 20.0;
        } else {
            ui.painter()
                .circle_filled(pos2(x + 3.0, rect.center().y), 3.0, pal.text_tertiary);
            x += 10.0;
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, spoken));
    resp
}

/// The shortcut badge shown while ⌘ / Ctrl is held: `surface` text on `text_primary`, 16 high,
/// radius 4, centred on `center` (as a widget, for the gallery; the window's own badges are
/// placed by `theme::paint_hint`).
pub fn shortcut_badge(ui: &mut Ui, text: &str) -> Response {
    let pal = th::pal(ui.ctx());
    let g = galley(ui, text, font(ui, Step::Caption, Weight::Medium));
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 8.0, tok::HINT_H), Sense::hover());
    ui.painter()
        .rect_filled(rect, cr(tok::R_BADGE), pal.text_primary);
    text_at(ui.painter(), rect.center() - g.size() / 2.0, g, pal.surface);
    resp
}

// ------------------------------------------------------------------ toasts (§4.13)

/// The kinds of toast, by their leading icon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastLook {
    Success,
    Info,
    Error,
    Deleted,
}

/// A toast's card: `raised`, padding 12, radius `R_CARD`, 1 pt `border_subtle` (`border_control`
/// in High contrast), the popover elevation in the theme's shadow colour (none in High
/// contrast). Its content is 32 high, so the toast is `TOAST_H` (36) on one line.
pub fn toast_frame(pal: &Pal) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.raised)
        .stroke(Stroke::new(
            1.0,
            if hc(pal) {
                pal.border_control
            } else {
                pal.border_subtle
            },
        ))
        .corner_radius(cr(tok::R_CARD))
        .inner_margin(egui::Margin::symmetric(12, 2))
        .shadow(th::shadow(pal, tok::ELEV_POPOVER))
}

/// A toast's leading icon and its colour: check (`success`), info (`text_secondary`), warning
/// (`danger`), trash (`text_secondary`).
pub fn toast_icon(pal: &Pal, look: ToastLook) -> (Icon, Color32) {
    match look {
        ToastLook::Success => (Icon::Check, pal.success),
        ToastLook::Info => (Icon::Info, pal.text_secondary),
        ToastLook::Error => (Icon::Warning, pal.danger),
        ToastLook::Deleted => (Icon::Trash, pal.text_secondary),
    }
}

/// A toast's message: `Body` `text_primary`, and the error's detail as `Label` `text_secondary`
/// on a second line. Shown as given (callers translate).
pub fn toast_text(ui: &mut Ui, msg: &str, detail: Option<&str>) {
    let pal = th::pal(ui.ctx());
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let one_line = detail.is_none();
        if one_line {
            ui.add_space((tok::CONTROL_H - Step::Body.line_height()) / 2.0);
        } else {
            ui.add_space(6.0);
        }
        ui.add(
            egui::Label::new(
                egui::RichText::new(msg)
                    .font(font(ui, Step::Body, Weight::Regular))
                    .color(pal.text_primary),
            )
            .wrap(),
        );
        if let Some(d) = detail {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(d)
                        .font(font(ui, Step::Label, Weight::Regular))
                        .color(pal.text_secondary),
                )
                .wrap(),
            );
            ui.add_space(6.0);
        }
    });
}

// ------------------------------------------------------------------ banners (§4.14)

/// The state of a banner (its bar and icon colour).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BannerKind {
    /// Paused, paste blocked: `temporary`.
    Warning,
    /// `accent_fill`.
    Info,
    Danger,
}

/// What a banner reported.
pub struct BannerResponse {
    pub response: Response,
    /// Its text button was pressed.
    pub action: bool,
    /// Its second text button ([`banner_with`]) was pressed.
    pub link: bool,
    /// It is open (when it has more to show).
    pub open: bool,
    /// Its text button (`action`), as drawn: a tour can point at it (the Start fresh banner's
    /// "Start fresh…", docs/specs/tours.md §7.4).
    pub action_button: Option<Response>,
}

/// A one-line banner: 40 high, padding 12, radius 4, `surface`, a 3-point left bar in the state
/// colour, an icon, the text (`Label` `text_primary`, cut with "…"), then a text button
/// (`action`, translated). With `more`, a chevron opens it in place to show `more`'s content,
/// indented 32. `text` is shown as given. Read as an alert.
pub fn banner(
    ui: &mut Ui,
    kind: BannerKind,
    icon: Icon,
    text: &str,
    action: Option<&str>,
    more: Option<&mut dyn FnMut(&mut Ui)>,
) -> BannerResponse {
    banner_with(ui, kind, icon, text, action, None, more)
}

/// [`banner`] with a second text button, `link` (translated), left of `action`: the Start
/// fresh banner's "What happened?" (docs/specs/tours.md §3.6). `BannerResponse::link` says
/// it was pressed.
pub fn banner_with(
    ui: &mut Ui,
    kind: BannerKind,
    icon: Icon,
    text: &str,
    action: Option<&str>,
    link: Option<&str>,
    more: Option<&mut dyn FnMut(&mut Ui)>,
) -> BannerResponse {
    let pal = th::pal(ui.ctx());
    let state = match kind {
        BannerKind::Warning => pal.temporary,
        BannerKind::Info => pal.accent_fill,
        BannerKind::Danger => pal.danger,
    };
    let icon_color = match kind {
        BannerKind::Warning => pal.temporary,
        BannerKind::Info => pal.text_secondary,
        BannerKind::Danger => pal.danger,
    };
    let id = ui.scope_id().with(("banner", text));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let width = ui.available_width();
    let mut action_clicked = false;
    let mut link_clicked = false;
    let mut action_button = None;
    let inner = egui::Frame::new()
        .fill(pal.surface)
        .corner_radius(cr(tok::R_BADGE))
        .show(ui, |ui| {
            ui.set_width(width);
            let (row, resp) = ui.allocate_exact_size(vec2(width, tok::BANNER_H), Sense::hover());
            let mut right = row.right() - 12.0;
            let mut row_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(row.shrink2(vec2(12.0, 4.0)))
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            if more.is_some() {
                let name = crate::i18n::t(if open { "Show less" } else { "Show more" });
                let r = icon_button_chevron(&mut row_ui, open, name);
                if r.clicked() {
                    open = !open;
                }
                right = r.rect.left() - 4.0;
            }
            if let Some(a) = action {
                let r = text_button(&mut row_ui, a, None);
                if r.clicked() {
                    action_clicked = true;
                    if more.is_some() {
                        open = !open;
                    }
                }
                right = r.rect.left() - 4.0;
                action_button = Some(r);
            }
            if let Some(l) = link {
                let r = text_button(&mut row_ui, l, None);
                link_clicked = r.clicked();
                right = r.rect.left() - 4.0;
            }
            icons::paint_at(
                ui.painter(),
                icon,
                pos2(row.left() + 12.0 + 8.0, row.center().y),
                16.0,
                icon_color,
            );
            let x = row.left() + 12.0 + 24.0;
            th::text_elided(
                ui.painter(),
                pos2(x, row.center().y),
                Align2::LEFT_CENTER,
                text,
                font(ui, Step::Label, Weight::Regular),
                pal.text_primary,
                right - x - 8.0,
            );
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Alert, true, text));
            if let Some(more) = more {
                let t = th::anim(ui.ctx(), id.with("open"), open, tok::MOTION_BASE);
                if t > 0.0 {
                    ui.scope(|ui| {
                        ui.set_opacity(t);
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                left: 32,
                                right: 12,
                                top: 0,
                                bottom: 12,
                            })
                            .show(ui, |ui| more(ui));
                    });
                }
            }
        });
    let bar = Rect::from_min_size(
        inner.response.rect.min,
        vec2(tok::BANNER_BAR, inner.response.rect.height()),
    );
    ui.painter().rect_filled(
        bar,
        CornerRadius {
            nw: tok::R_BADGE,
            sw: tok::R_BADGE,
            ne: 0,
            se: 0,
        },
        state,
    );
    ui.data_mut(|d| d.insert_temp(id, open));
    BannerResponse {
        response: inner.response,
        action: action_clicked,
        link: link_clicked,
        open,
        action_button,
    }
}

/// The chevron that opens a banner.
fn icon_button_chevron(ui: &mut Ui, open: bool, name: &str) -> Response {
    ghost_icon_button(
        ui,
        if open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        },
        name,
    )
}

/// A 32-point icon button with no fill or edge at rest (`hover` on hover), for bars, toasts and
/// banners. `name` is translated, read out and shown as the tooltip.
pub fn ghost_icon_button(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    let name = crate::i18n::t(name);
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tok::CONTROL_H), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    p.rect_filled(
        rect,
        cr(radius()),
        th::alpha(pal.hover, (255.0 * t.hover) as u8),
    );
    icons::paint_at(
        &p,
        icon,
        rect.center(),
        16.0,
        th::lerp(pal.text_secondary, pal.text_primary, t.hover),
    );
    finish(ui, &resp, rect, radius(), egui::Role::Button, name, None);
    resp.on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A toast's 16-point leading icon, centred on its first 32-point line.
pub fn toast_leading_icon(ui: &mut Ui, icon: Icon, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, tok::CONTROL_H), Sense::hover());
    icons::paint_at(ui.painter(), icon, rect.center(), 16.0, color);
}

// ------------------------------------------------------------------ status lines, empty states, skeletons (§4.15)

/// The kinds of status line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StatusKind {
    /// A problem that blocks: warning triangle in `danger`.
    Danger,
    /// A problem to know about: warning triangle in `temporary`.
    Warning,
    /// It worked: check in `success`.
    Success,
    /// Information: info in `text_secondary`.
    Info,
}

/// A status line: its icon first (state is never colour alone), 8 apart, then the text (`Label`)
/// in `danger` / `temporary` for problems and `text_primary` otherwise. Shown as given.
pub fn status(ui: &mut Ui, kind: StatusKind, text: &str) -> Response {
    let pal = th::pal(ui.ctx());
    let (icon, icon_color, fg) = match kind {
        StatusKind::Danger => (Icon::Warning, pal.danger, pal.danger),
        StatusKind::Warning => (Icon::Warning, pal.temporary, pal.temporary),
        StatusKind::Success => (Icon::Check, pal.success, pal.text_primary),
        StatusKind::Info => (Icon::Info, pal.text_secondary, pal.text_primary),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        icons::show(ui, icon, 16.0, icon_color);
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(font(ui, Step::Label, Weight::Regular))
                    .color(fg),
            )
            .wrap(),
        )
    })
    .inner
}

/// An empty state, centred in its column: a 24-point line icon in `text_tertiary`, a `Heading`
/// title, one `Body` `text_secondary` line (at most 320 wide), 12 apart, then the actions. Shown
/// as given.
pub fn empty_state(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    text: &str,
    actions: impl FnOnce(&mut Ui),
) {
    let pal = th::pal(ui.ctx());
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 12.0;
        icons::show(ui, icon, 24.0, pal.text_tertiary);
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .font(font(ui, Step::Heading, Weight::SemiBold))
                    .color(pal.text_primary),
            )
            .wrap(),
        );
        if !text.is_empty() {
            ui.allocate_ui(vec2(ui.available_width().min(320.0), 0.0), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(font(ui, Step::Body, Weight::Regular))
                                .color(pal.text_secondary),
                        )
                        .wrap(),
                    );
                });
            });
        }
        crate::views::centered_row(ui, Id::unique(("empty-actions", title)), actions);
    });
}

/// A loading row: a 24-point `hover` tile and an 8-point `hover` bar, no text.
pub fn skeleton_row(ui: &mut Ui) {
    let pal = th::pal(ui.ctx());
    let h = tok::ROW_H * th::density(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let tile = Rect::from_center_size(
        pos2(rect.left() + 8.0 + tok::TILE / 2.0, rect.center().y),
        Vec2::splat(tok::TILE),
    );
    ui.painter().rect_filled(tile, cr(radius()), pal.hover);
    let bar = Rect::from_min_max(
        pos2(tile.right() + 8.0, rect.center().y - 4.0),
        pos2(rect.left() + rect.width() * 0.65, rect.center().y + 4.0),
    );
    ui.painter().rect_filled(bar, cr(tok::R_BADGE), pal.hover);
}

// ------------------------------------------------------------------ list rows (§4.3)

/// Text a row draws in `text_tertiary` around its title: `before` ahead of it, `after` behind it.
/// Display only: a screen reader reads the row's name, never these.
#[derive(Clone, Copy, Default, Debug)]
pub struct Quiet<'a> {
    pub before: &'a str,
    pub after: &'a str,
}

/// What a list row shows.
#[derive(Clone, Copy, Debug)]
pub struct RowSpec<'a> {
    /// 1 to 9 (or more): `Caption` `text_tertiary`, right-aligned in its 20 slot.
    pub index: Option<usize>,
    pub icon: Icon,
    pub tile: TileKind,
    /// Always `text_primary` `Body` Regular, cut with "…".
    pub title: &'a str,
    /// A masked value: "••••••" in `text_tertiary` after the title.
    pub masked: bool,
    /// Quiet text before and after the title (marks for spaces and line breaks at the ends of a
    /// text, a link's path).
    pub quiet: Quiet<'a>,
    /// A language badge ("py").
    pub badge: Option<&'a str>,
    pub pinned: bool,
    /// The time slot ("32 s"); with `temporary`, a timer icon and the countdown in `temporary`.
    pub time: Option<&'a str>,
    pub temporary: bool,
    pub selected: bool,
    /// The picked-rows order (1, 2, 3…), a badge over the tile.
    pub pick: Option<usize>,
    /// The icon of the app the item came from, over the tile's corner (None: no source, no icon,
    /// a secret, or the setting is off).
    pub source_icon: Option<egui::TextureId>,
    /// The caller paints a fill over the tile after the row (a thumbnail, a colour swatch), so it
    /// calls `paint_row_marks` then; otherwise the row draws the marks itself.
    pub marks_after_fill: bool,
}

/// What a row draws over its tile: the source app's icon in the corner (12 points, with a
/// 1-point edge in the window colour), then the pick order in the middle. The row calls this
/// itself unless `marks_after_fill`; then the caller does, after its fill, with the tile's rect.
pub fn paint_row_marks(p: &egui::Painter, tile_rect: Rect, row: &RowSpec) {
    let pal = th::pal(p.ctx());
    if let Some(n) = row.pick {
        crate::snippets_ui::paint_pick_badge(p, tile_rect.center(), n, &pal);
    }
    if let Some(tex) = row.source_icon {
        let r = Rect::from_center_size(tile_rect.right_bottom() - vec2(3.0, 3.0), vec2(12.0, 12.0));
        p.rect_filled(r.expand(1.0), cr(3), pal.window);
        p.image(
            tex,
            r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            th::NO_TINT,
        );
    }
}

/// One list row (History, the pop-up, Snippets, Secrets): `[bar 3] [index 20] [tile 24] [title]
/// [badge] [pin 12] [time 44]`, `ROW_H` × density high, `selected` (opaque) when selected, `hover`
/// on hover, a 3 × 16 `accent_fill` bar at x = 4 when selected. Read by its title.
pub fn list_row(ui: &mut Ui, row: &RowSpec) -> Response {
    list_row_named(ui, row, row.title)
}

/// Where `list_row` draws the 24-point kind tile of a row drawn in `rect` (for a thumbnail or a
/// colour swatch drawn over it).
pub fn row_tile_rect(rect: Rect) -> Rect {
    let x = rect.left() + 4.0 + tok::ROW_BAR.0 + 4.0 + tok::ROW_INDEX_W + 8.0;
    Rect::from_min_size(
        pos2(x, rect.center().y - tok::TILE / 2.0),
        Vec2::splat(tok::TILE),
    )
}

/// Where the title of a row drawn in `rect` may go (left and right x): after the tile, up to the
/// badge (`badge_w` wide with its padding, when there is one), the pin slot and the time slot.
pub fn row_title_span(rect: Rect, badge_w: Option<f32>) -> (f32, f32) {
    let left = row_tile_rect(rect).right() + 8.0;
    let pin_left = rect.right() - 8.0 - tok::ROW_TIME_W - 8.0 - tok::ROW_PIN_W;
    let right = pin_left - 8.0 - badge_w.map_or(0.0, |w| w + 8.0);
    (left, right)
}

/// What a screen reader should say when something changes that it can't see (a selection of
/// "3 snippets", "Moved to position 3 of 12"): the text of the live region `live_region`
/// draws.
pub fn announce(ctx: &egui::Context, text: String) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("clipcraft-announcement"), text));
}

/// The live region the announcements go through: a node with no size and no look, read out
/// politely whenever its text changes. Draw it once per screen.
pub fn live_region(ui: &mut Ui) {
    let text: String = ui
        .ctx()
        .data(|d| d.get_temp(egui::Id::unique("clipcraft-announcement")))
        .unwrap_or_default();
    if text.is_empty() {
        return;
    }
    live_text(ui.ctx(), "clipcraft-live-region", text);
}

/// A live region of its own (`key` names it) that a screen reader reads out politely whenever
/// `text` changes: for a menu that says its filtered count while it is open (#278).
pub fn live_text(ctx: &egui::Context, key: &str, text: String) {
    ctx.accesskit_node_builder(egui::Id::unique(key), |n| {
        n.set_role(egui::accesskit::Role::Status);
        n.set_label(text);
        n.set_live(egui::accesskit::Live::Polite);
    });
}

/// `list_row`, read by `name` instead of its title: "Hidden item" for a masked item, whose title
/// (even masked) is never read out (spec §7.1).
pub fn list_row_named(ui: &mut Ui, row: &RowSpec, name: &str) -> Response {
    let h = (tok::ROW_H * th::density(ui.ctx())).max(tok::CONTROL_H);
    list_row_sized(ui, row, name, h, true)
}

/// `list_row_named` for a row that can also be dragged (#249): the Snippets screen's.
pub fn list_row_named_dragging(ui: &mut Ui, row: &RowSpec, name: &str) -> Response {
    let h = (tok::ROW_H * th::density(ui.ctx())).max(tok::CONTROL_H);
    list_row_sensing(ui, row, name, h, true, Sense::click_and_drag())
}

/// `list_row_named` `height` points high (a taller picture row in the pop-up), everything
/// vertically centred; `tile` false leaves the tile's place empty for a thumbnail drawn there.
pub fn list_row_sized(ui: &mut Ui, row: &RowSpec, name: &str, height: f32, tile: bool) -> Response {
    list_row_sensing(ui, row, name, height, tile, Sense::click())
}

/// `list_row_sized` with the row's `Sense` chosen: the Snippets screen's rows can also be
/// dragged (#249). A press that doesn't move is still a click, a double click and a
/// right-click, exactly as with `Sense::click()`.
pub fn list_row_sensing(
    ui: &mut Ui,
    row: &RowSpec,
    name: &str,
    height: f32,
    tile: bool,
    sense: Sense,
) -> Response {
    let pal = th::pal(ui.ctx());
    let h = height.max(tok::CONTROL_H);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), sense);
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let r = radius();
    if row.selected {
        p.rect_filled(rect, cr(r), pal.selected);
        if hc(&pal) {
            p.rect_stroke(
                rect,
                cr(r),
                Stroke::new(1.0, pal.border_control),
                StrokeKind::Inside,
            );
        }
        let bar = Rect::from_center_size(
            pos2(rect.left() + 4.0 + tok::ROW_BAR.0 / 2.0, rect.center().y),
            vec2(tok::ROW_BAR.0, tok::ROW_BAR.1),
        );
        th::glow(&p, bar, tok::R_BAR, th::glow_color(&pal), 12, 0, [0, 0]);
        p.rect_filled(bar, cr(tok::R_BAR), pal.accent_fill);
    } else if t.hover > 0.0 {
        p.rect_filled(rect, cr(r), th::alpha(pal.hover, (255.0 * t.hover) as u8));
    }
    let cy = rect.center().y;
    let caption = font(ui, Step::Caption, Weight::Regular);
    let mut x = rect.left() + 4.0 + tok::ROW_BAR.0 + 4.0;
    if let Some(i) = row.index {
        // While ⌘ / Ctrl is held, rows 1–9 show a keycap in this slot instead (spec §4.3,
        // `theme::paint_hint_in`): the digit fades out as the keycap fades in.
        let a = if i <= 9 {
            th::row_index_alpha(ui.ctx())
        } else {
            1.0
        };
        if a > 0.02 {
            p.text(
                pos2(x + tok::ROW_INDEX_W, cy),
                Align2::RIGHT_CENTER,
                i.to_string(),
                caption.clone(),
                th::alpha(pal.text_tertiary, (255.0 * a) as u8),
            );
        }
    }
    x += tok::ROW_INDEX_W + 8.0;
    if tile {
        kind_tile(&p, row_tile_rect(rect), row.icon, row.tile);
    }
    if tile && !row.marks_after_fill {
        paint_row_marks(&p, row_tile_rect(rect), row);
    }
    x += tok::TILE + 8.0;
    // From the right: time 44, pin 12, badge.
    let time_left = rect.right() - 8.0 - tok::ROW_TIME_W;
    if let Some(time) = row.time {
        if row.temporary {
            let g = galley(ui, time, font(ui, Step::Caption, Weight::Medium));
            let gx = rect.right() - 8.0 - g.size().x;
            icons::paint_at(&p, Icon::Timer, pos2(gx - 9.0, cy), 12.0, pal.temporary);
            text_at(&p, pos2(gx, cy - g.size().y / 2.0), g, pal.temporary);
        } else {
            p.text(
                pos2(rect.right() - 8.0, cy),
                Align2::RIGHT_CENTER,
                time,
                caption.clone(),
                pal.text_tertiary,
            );
        }
    }
    let pin_left = time_left - 8.0 - tok::ROW_PIN_W;
    if row.pinned {
        icons::paint_at(
            &p,
            Icon::Pin,
            pos2(pin_left + tok::ROW_PIN_W / 2.0, cy),
            12.0,
            pal.text_tertiary,
        );
    }
    let mut title_right = pin_left - 8.0;
    if let Some(b) = row.badge {
        let (fill, fg) = badge_colors(&pal, BadgeKind::Neutral);
        let g = galley(ui, b, font(ui, Step::Caption, Weight::Medium));
        let br = Rect::from_min_size(
            pos2(title_right - g.size().x - 16.0, cy - tok::BADGE_H / 2.0),
            vec2(g.size().x + 16.0, tok::BADGE_H),
        );
        p.rect_filled(br, cr(tok::R_BADGE), fill);
        text_at(&p, br.center() - g.size() / 2.0, g, fg);
        title_right = br.left() - 8.0;
    }
    let body = font(ui, Step::Body, Weight::Regular);
    if !row.quiet.before.is_empty() {
        let r = th::text_elided(
            &p,
            pos2(x, cy),
            Align2::LEFT_CENTER,
            row.quiet.before,
            body.clone(),
            pal.text_tertiary,
            title_right - x,
        );
        x = r.right();
    }
    let tr = th::text_elided(
        &p,
        pos2(x, cy),
        Align2::LEFT_CENTER,
        row.title,
        body.clone(),
        pal.text_primary,
        title_right - x,
    );
    if !row.quiet.after.is_empty() {
        th::text_elided(
            &p,
            pos2(tr.right(), cy),
            Align2::LEFT_CENTER,
            row.quiet.after,
            body.clone(),
            pal.text_tertiary,
            title_right - tr.right(),
        );
    }
    if row.masked {
        th::text_elided(
            &p,
            pos2(tr.right() + 8.0, cy),
            Align2::LEFT_CENTER,
            "••••••",
            body,
            pal.text_tertiary,
            title_right - tr.right() - 8.0,
        );
    }
    finish(
        ui,
        &resp,
        rect,
        r,
        egui::Role::ListItem,
        name,
        Some(row.selected),
    );
    resp
}

// ------------------------------------------------------------------ sidebar items (§4.17)

/// What a sidebar item shows.
#[derive(Clone, Copy, Default, Debug)]
pub struct SidebarItem<'a> {
    pub icon: Option<Icon>,
    /// Shown as given (a folder's or secret's name can be the label): pass interface words
    /// through `t`.
    pub label: &'a str,
    /// The one selected thing: `selected` fill, the accent bar, Medium label, `accent_text` icon.
    pub current: bool,
    /// The parent of the current child: Medium label, `accent_text` icon, no fill.
    pub open: bool,
    /// Indented 16.
    pub child: bool,
    /// `Caption` `text_tertiary`, right-aligned; zero is hidden.
    pub count: Option<usize>,
    /// A second line in `Caption` `text_tertiary` (a snippet folder's shortcut); 44 high.
    pub second: Option<&'a str>,
    /// The 6-point update dot after the label.
    pub dot: bool,
    /// The icon is hidden (Appearance → "Icons in the sidebar" off).
    pub hide_icon: bool,
    /// Its role: None is a top-level item (`Tab`), or `ListItem` for a child.
    pub role: Option<egui::Role>,
    /// What a screen reader says, when it is more than the label ("History, 18 items").
    pub name: Option<&'a str>,
    /// Dimmed: label and icon in `text_tertiary` (a folder left out of the menu and pop-up).
    pub muted: bool,
    /// Indented one more step (a sub-folder).
    pub depth: u8,
    /// Some for a folder with sub-folders: an arrow in the indent says whether they are folded
    /// away (the caller makes the arrow a button).
    pub fold: Option<bool>,
}

/// A sidebar item (or any list item drawn like one): full width, 32 high (44 with a second line),
/// padding 12 / 8, radius `control_radius()`.
pub fn sidebar_item(ui: &mut Ui, item: &SidebarItem) -> Response {
    sidebar_item_inner(ui, item)
}

/// The room a sidebar item's count takes at its trailing end: the number and the 8-point gap
/// before it (0 when no count shows: none, zero, or an open group). Its shortcut badge sits
/// left of it, so the badge never covers the count.
pub fn sidebar_count_room(ui: &Ui, count: Option<usize>, open: bool) -> f32 {
    count.filter(|n| *n > 0 && !open).map_or(0.0, |n| {
        galley(ui, &n.to_string(), font(ui, Step::Caption, Weight::Regular))
            .size()
            .x
            + 8.0
    })
}

fn sidebar_item_inner(ui: &mut Ui, item: &SidebarItem) -> Response {
    let pal = th::pal(ui.ctx());
    let h = if item.second.is_some() {
        tok::SIDEBAR_ITEM_TWO_LINES_H
    } else {
        tok::SIDEBAR_ITEM_H
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let r = radius();
    let strong = item.current || item.open;
    if item.current {
        p.rect_filled(rect, cr(r), pal.selected);
        if hc(&pal) {
            p.rect_stroke(
                rect,
                cr(r),
                Stroke::new(1.0, pal.border_control),
                StrokeKind::Inside,
            );
        }
        let bar = Rect::from_center_size(
            pos2(rect.left() + 4.0 + tok::ROW_BAR.0 / 2.0, rect.center().y),
            vec2(tok::ROW_BAR.0, tok::ROW_BAR.1),
        );
        th::glow(&p, bar, tok::R_BAR, th::glow_color(&pal), 12, 0, [0, 0]);
        p.rect_filled(bar, cr(tok::R_BAR), pal.accent_fill);
    } else if t.hover > 0.0 {
        p.rect_filled(rect, cr(r), th::alpha(pal.hover, (255.0 * t.hover) as u8));
    }
    let indent = if item.child { 16.0 } else { 0.0 } + 16.0 * f32::from(item.depth);
    let mut x = rect.left() + 12.0 + indent;
    let first_y = if item.second.is_some() {
        rect.top() + 14.0
    } else {
        rect.center().y
    };
    if let Some(collapsed) = item.fold {
        icons::paint_at(
            &p,
            if collapsed {
                Icon::ChevronRight
            } else {
                Icon::ChevronDown
            },
            pos2(x - 8.0, first_y),
            12.0,
            pal.text_tertiary,
        );
    }
    if let (Some(ic), false) = (item.icon, item.hide_icon) {
        let icon_fg = if strong {
            pal.accent_text
        } else if item.muted {
            pal.text_tertiary
        } else {
            pal.text_secondary
        };
        icons::paint_at(&p, ic, pos2(x + 8.0, first_y), 16.0, icon_fg);
        x += 24.0;
    }
    let mut right = rect.right() - 8.0;
    if let Some(n) = item.count.filter(|n| *n > 0 && !item.open) {
        right = p
            .text(
                pos2(right, first_y),
                Align2::RIGHT_CENTER,
                n.to_string(),
                font(ui, Step::Caption, Weight::Regular),
                pal.text_tertiary,
            )
            .left()
            - 8.0;
    }
    let label_font = font(
        ui,
        Step::Body,
        if strong {
            Weight::Medium
        } else {
            Weight::Regular
        },
    );
    let fg = if strong {
        pal.text_primary
    } else if item.muted {
        pal.text_tertiary
    } else {
        th::lerp(pal.text_secondary, pal.text_primary, t.hover)
    };
    let lr = th::text_elided(
        &p,
        pos2(x, first_y),
        Align2::LEFT_CENTER,
        item.label,
        label_font,
        fg,
        right - x - if item.dot { 12.0 } else { 0.0 },
    );
    if item.dot {
        update_dot(&p, pos2(lr.right() + 8.0, first_y));
    }
    if let Some(s) = item.second {
        th::text_elided(
            &p,
            pos2(x, rect.bottom() - 12.0),
            Align2::LEFT_CENTER,
            s,
            font(ui, Step::Caption, Weight::Regular),
            pal.text_tertiary,
            right - x,
        );
    }
    let role = item.role.unwrap_or(if item.child {
        egui::Role::ListItem
    } else {
        egui::Role::Tab
    });
    finish(
        ui,
        &resp,
        rect,
        r,
        role,
        item.name.unwrap_or(item.label),
        Some(item.current || item.open),
    );
    if item.open {
        resp.ctx
            .accesskit_node_builder(resp.id, |n| n.set_expanded(true));
    }
    if let Some(collapsed) = item.fold {
        resp.ctx
            .accesskit_node_builder(resp.id, |n| n.set_expanded(!collapsed));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A sidebar item in the rail (spec §4.17, rail variant): 36 × 36, the icon alone, centred;
/// current = `selected` fill and an `accent_text` icon; the update dot at the icon's top right.
/// `label` is the tooltip; `name` what a screen reader says (a `Tab`, selected when current).
pub fn rail_item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    name: &str,
    current: bool,
    dot: bool,
) -> Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tok::RAIL_ITEM), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let r = radius();
    if current {
        p.rect_filled(rect, cr(r), pal.selected);
        if hc(&pal) {
            p.rect_stroke(
                rect,
                cr(r),
                Stroke::new(1.0, pal.border_control),
                StrokeKind::Inside,
            );
        }
    } else if t.hover > 0.0 {
        p.rect_filled(rect, cr(r), th::alpha(pal.hover, (255.0 * t.hover) as u8));
    }
    let fg = if current {
        pal.accent_text
    } else {
        th::lerp(pal.text_secondary, pal.text_primary, t.hover)
    };
    icons::paint_at(&p, icon, rect.center(), 16.0, fg);
    if dot {
        update_dot(&p, rect.center() + vec2(7.0, -7.0));
    }
    finish(ui, &resp, rect, r, egui::Role::Tab, name, Some(current));
    resp.on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The Saving row at the foot of the sidebar (spec §5.1): 32 high, "Saving copies" in
/// `text_secondary` and a switch; paused, a pause icon, "Paused" in `text_primary` Medium and the
/// switch off. The whole row is one switch named "Save new copies" (a click anywhere toggles).
pub fn saving_row(ui: &mut Ui, on: bool) -> Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), tok::CONTROL_H), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let r = radius();
    if t.hover > 0.0 {
        p.rect_filled(rect, cr(r), th::alpha(pal.hover, (255.0 * t.hover) as u8));
    }
    let track = Rect::from_center_size(
        pos2(rect.right() - 8.0 - tok::SWITCH.0 / 2.0, rect.center().y),
        vec2(tok::SWITCH.0, tok::SWITCH.1),
    );
    paint_switch(ui, &p, &resp, track, on, t.hover);
    let mut x = rect.left() + 12.0;
    let room = track.left() - 8.0;
    if on {
        th::text_elided(
            &p,
            pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            crate::i18n::t("Saving copies"),
            font(ui, Step::Body, Weight::Regular),
            pal.text_secondary,
            room - x,
        );
    } else {
        icons::paint_at(
            &p,
            Icon::Pause,
            pos2(x + 8.0, rect.center().y),
            16.0,
            pal.text_primary,
        );
        x += 24.0;
        th::text_elided(
            &p,
            pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            crate::i18n::t("Paused"),
            font(ui, Step::Body, Weight::Medium),
            pal.text_primary,
            room - x,
        );
    }
    finish(
        ui,
        &resp,
        rect,
        r,
        egui::Role::Switch,
        crate::i18n::t("Save new copies"),
        Some(on),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The Saving row in the rail (spec §5.3): a 36 × 36 button, a `success` dot while saving, a
/// pause glyph in `temporary` while paused; the same switch and name as `saving_row`, and the
/// state as its tooltip.
pub fn saving_rail(ui: &mut Ui, on: bool) -> Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tok::RAIL_ITEM), Sense::click());
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    let r = radius();
    if t.hover > 0.0 {
        p.rect_filled(rect, cr(r), th::alpha(pal.hover, (255.0 * t.hover) as u8));
    }
    if on {
        p.circle_filled(rect.center(), 4.0, pal.success);
    } else {
        icons::paint_at(&p, Icon::Pause, rect.center(), 16.0, pal.temporary);
    }
    finish(
        ui,
        &resp,
        rect,
        r,
        egui::Role::Switch,
        crate::i18n::t("Save new copies"),
        Some(on),
    );
    let tip = if on {
        crate::i18n::t("Saving copies")
    } else {
        crate::i18n::t("Paused")
    };
    resp.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ the components gallery

/// CLIPCRAFT_GALLERY=1 (screenshot runs): every component in every state, laid out like
/// `docs/wireframes/png/00-design-system/00-03-components.png`, in the current theme.
pub fn gallery(ui: &mut Ui) {
    let pal = th::pal(ui.ctx());
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            // A picture of the components, not a page to copy from: labels are not selectable (so the
            // only clickable things are the controls, which the 32-point test walks).
            ui.style_mut().interaction.selectable_labels = false;
            egui::Frame::new()
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.columns(3, |cols| {
                        gallery_controls(&mut cols[0], &pal);
                        gallery_choices_and_rows(&mut cols[1], &pal);
                        gallery_overlays(&mut cols[2], &pal);
                    });
                });
        });
}

/// A titled card of the gallery.
fn card(ui: &mut Ui, pal: &Pal, title: &str, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border_subtle))
        .corner_radius(cr(tok::R_CARD))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(crate::i18n::t(title))
                    .font(font(ui, Step::Heading, Weight::SemiBold))
                    .color(pal.text_primary),
            );
            ui.add_space(4.0);
            add(ui);
        });
    ui.add_space(8.0);
}

fn caption(ui: &mut Ui, pal: &Pal, text: &str) {
    ui.label(
        egui::RichText::new(crate::i18n::t(text))
            .font(font(ui, Step::Caption, Weight::Regular))
            .color(pal.text_secondary),
    );
}

/// One state of the states grid: Paste, Copy only, Delete, a field, a row, a sidebar item.
fn state_column(ui: &mut Ui, pal: &Pal, name: &str, n: usize) {
    ui.vertical(|ui| {
        ui.set_width(124.0);
        caption(ui, pal, name);
        button(ui, Kind::Primary, "Paste");
        button(ui, Kind::Secondary, "Copy only");
        icon_button_with(ui, Icon::Trash, "Delete", false, true);
        let mut wifi = String::from("Wi-Fi");
        boxed(ui, 120.0, false, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut wifi)
                    .frame(egui::Frame::NONE)
                    .min_size(vec2(0.0, tok::CONTROL_H))
                    .align(Align2::LEFT_CENTER)
                    .font(font(ui, Step::Body, Weight::Regular)),
            )
        });
        let pressed = name == "Pressed";
        list_row(
            ui,
            &RowSpec {
                index: Some(1),
                icon: Icon::Text,
                tile: TileKind::Neutral,
                title: crate::i18n::t("Notes"),
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge: None,
                pinned: false,
                time: None,
                temporary: false,
                selected: pressed,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            },
        );
        sidebar_item(
            ui,
            &SidebarItem {
                icon: Some(Icon::History),
                label: crate::i18n::t("History"),
                current: pressed,
                ..Default::default()
            },
        );
        let _ = n;
    });
}

fn gallery_controls(ui: &mut Ui, pal: &Pal) {
    card(
        ui,
        pal,
        "Buttons: one filled accent button per window; delete is a neutral icon at rest",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                button(ui, Kind::Primary, "Paste");
                button(ui, Kind::Secondary, "Copy only");
                button_icon(ui, Kind::Secondary, Some(Icon::Plus), "New snippet");
                more_actions(ui);
                icon_button(ui, Icon::Pin, "Pin");
                icon_button(ui, Icon::More, "More actions");
                icon_button_with(ui, Icon::Trash, "Delete", false, true);
            });
            ui.horizontal_wrapped(|ui| {
                button(ui, Kind::DangerFill, "Clear everything");
                button(ui, Kind::Danger, "Clear everything");
                button(ui, Kind::Ghost, "Show all");
                text_button(ui, "Undo", Some(&th::sc("⌘", "Z")));
            });
        },
    );
    card(
        ui,
        pal,
        "States (Default, Hover, Pressed / selected, Focus, Disabled)",
        |ui| {
            ui.horizontal(|ui| {
                state_column(ui, pal, "Default", 0);
                with_forced(ui, Forced::Hover, |ui| state_column(ui, pal, "Hover", 1));
                with_forced(ui, Forced::Pressed, |ui| {
                    state_column(ui, pal, "Pressed", 2);
                });
            });
            ui.horizontal(|ui| {
                with_forced(ui, Forced::Focus, |ui| state_column(ui, pal, "Focus", 3));
                ui.add_enabled_ui(false, |ui| state_column(ui, pal, "Disabled", 4));
            });
        },
    );
    card(ui, pal, "Fields", |ui| {
        ui.horizontal(|ui| {
            let mut search = String::new();
            search_field(
                ui,
                &mut search,
                "Search history",
                Some(&th::sc("⌘", "F")),
                180.0,
            );
            let mut pos = 0;
            select(
                ui,
                "gallery-select",
                crate::i18n::t("At the pointer"),
                140.0,
                |ui| {
                    ui.selectable_value(&mut pos, 0, crate::i18n::t("At the pointer"));
                    ui.selectable_value(&mut pos, 1, crate::i18n::t("In the middle of the screen"));
                },
            );
            let mut n = String::from("50");
            boxed(ui, 56.0, false, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut n)
                        .frame(egui::Frame::NONE)
                        .min_size(vec2(0.0, tok::CONTROL_H))
                        .align(Align2::LEFT_CENTER)
                        .align(Align2::RIGHT_CENTER)
                        .font(font(ui, Step::Body, Weight::Regular)),
                )
            });
        });
        ui.horizontal(|ui| {
            let mut pattern = String::from("^\\d{6");
            boxed(ui, 140.0, true, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut pattern)
                        .frame(egui::Frame::NONE)
                        .min_size(vec2(0.0, tok::CONTROL_H))
                        .align(Align2::LEFT_CENTER)
                        .font(font(ui, Step::Mono, Weight::Regular)),
                )
            });
            let mut glass = 0.35_f32;
            slider_scope(ui, |ui| {
                ui.add(
                    egui::Slider::new(&mut glass, 0.0..=1.0)
                        .show_value(false)
                        .trailing_fill(true),
                )
            });
        });
        status(
            ui,
            StatusKind::Danger,
            crate::i18n::t("Not a valid pattern: missing }"),
        );
    });
}

fn gallery_choices_and_rows(ui: &mut Ui, pal: &Pal) {
    card(ui, pal, "Choices", |ui| {
        ui.horizontal_wrapped(|ui| {
            let (mut a, mut b) = (true, false);
            switch(ui, &mut a, "Save new copies");
            switch(ui, &mut b, "Save new copies");
            let (mut c, mut d) = (true, false);
            checkbox(ui, &mut c, "Number the items", None);
            checkbox(ui, &mut d, "Start numbering at 0", None);
            radio(ui, true, "Exact", None);
            radio(ui, false, "Fuzzy", None);
        });
        ui.horizontal(|ui| {
            let mut theme = 0;
            segmented(ui, &mut theme, &[(0, "Light"), (1, "Dark")]);
            let mut what = 0;
            segmented_icons(
                ui,
                &mut what,
                &[
                    (0, Icon::History, "History"),
                    (1, Icon::Snippet, "Snippets"),
                ],
            );
        });
        let mut on = true;
        checkbox(
            ui,
            &mut on,
            "Mask passwords and card numbers",
            Some("History shows them as dots until you reveal them."),
        );
        ui.horizontal(|ui| {
            chip(ui, "{date}", false);
            chip(ui, "{time}", false);
            chip(ui, "{clipboard}", true);
        });
        disclosure(ui, "gallery-disclosure", "How it works", false, |ui| {
            caption(ui, pal, "Nothing");
        });
        let anchor = button_icon(ui, Kind::Secondary, Some(Icon::Folder), "Folder options");
        popover(&anchor, tok::POPOVER_W, false, |ui| {
            menu_header(ui, "Folder");
            let mut shown = true;
            checkbox(ui, &mut shown, "In the menu and pop-up", None);
        });
    });
    gallery_rows(ui, pal);
}

fn more_actions(ui: &mut Ui) {
    let pal = th::pal(ui.ctx());
    let text = crate::i18n::t("More actions");
    let g = galley(ui, text, font(ui, Step::Body, Weight::Medium));
    let (rect, resp) = ui.allocate_exact_size(
        vec2(12.0 + g.size().x + 8.0 + 16.0 + 12.0, tok::CONTROL_H),
        Sense::click(),
    );
    let t = touch(ui, &resp);
    let p = painter(ui, t);
    p.rect_filled(
        rect,
        cr(radius()),
        th::lerp(pal.surface, pal.hover, t.hover),
    );
    p.rect_stroke(
        rect,
        cr(radius()),
        Stroke::new(1.0, pal.border_control),
        StrokeKind::Inside,
    );
    let gw = g.size().x;
    text_at(
        &p,
        pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0),
        g,
        pal.text_primary,
    );
    icons::paint_at(
        &p,
        Icon::ChevronDown,
        pos2(rect.left() + 12.0 + gw + 8.0 + 8.0, rect.center().y),
        16.0,
        pal.text_secondary,
    );
    finish(ui, &resp, rect, radius(), egui::Role::Button, text, None);
}

fn gallery_rows(ui: &mut Ui, pal: &Pal) {
    card(
        ui,
        pal,
        "Badges, keycaps, shortcut badge, status lines",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                badge(ui, crate::i18n::t("Pinned"), BadgeKind::Pinned);
                badge(ui, crate::i18n::t("Temporary"), BadgeKind::Temporary);
                badge(ui, "Secret", BadgeKind::Secret);
                badge(ui, "py", BadgeKind::Neutral);
                badge(ui, crate::i18n::t("NEW"), BadgeKind::New);
                badge(ui, crate::i18n::t("On"), BadgeKind::Success);
                badge(ui, crate::i18n::t("Off"), BadgeKind::Danger);
                badge(ui, crate::i18n::t("Folder"), BadgeKind::Accent);
            });
            ui.horizontal(|ui| {
                let keys = crate::views::hotkey_keys("shift+cmd+v");
                let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
                chord(ui, &keys);
                shortcut_badge(ui, &th::sc("⌘", "P"));
            });
            status(
                ui,
                StatusKind::Danger,
                crate::i18n::t("This can't be undone."),
            );
            status(
                ui,
                StatusKind::Warning,
                crate::i18n::t("Not allowed to paste yet"),
            );
            status(
                ui,
                StatusKind::Success,
                crate::i18n::t("Allowed to paste into other apps"),
            );
            status(
                ui,
                StatusKind::Info,
                crate::i18n::t("Automatic update checks are off."),
            );
        },
    );
    card(ui, pal, "Sidebar and rows", |ui| {
        ui.allocate_ui(vec2(224.0, 0.0), |ui| {
            sidebar_item(
                ui,
                &SidebarItem {
                    icon: Some(Icon::History),
                    label: crate::i18n::t("History"),
                    open: true,
                    count: Some(18),
                    ..Default::default()
                },
            );
            sidebar_item(
                ui,
                &SidebarItem {
                    icon: Some(Icon::Rows),
                    label: crate::i18n::t("All"),
                    current: true,
                    child: true,
                    count: Some(18),
                    ..Default::default()
                },
            );
            sidebar_item(
                ui,
                &SidebarItem {
                    icon: Some(Icon::Text),
                    label: crate::i18n::t("Text"),
                    child: true,
                    count: Some(14),
                    ..Default::default()
                },
            );
            sidebar_item(
                ui,
                &SidebarItem {
                    icon: Some(Icon::Folder),
                    label: "Replies",
                    child: true,
                    count: Some(4),
                    second: Some(&th::sc("⌥⌘", "R")),
                    ..Default::default()
                },
            );
            sidebar_item(
                ui,
                &SidebarItem {
                    icon: Some(Icon::Lock),
                    label: "Secrets",
                    count: Some(3),
                    ..Default::default()
                },
            );
            sidebar_item(
                ui,
                &SidebarItem {
                    icon: Some(Icon::Sliders),
                    label: crate::i18n::t("Settings"),
                    dot: true,
                    ..Default::default()
                },
            );
        });
        section_header(ui, "Pinned");
        list_row(
            ui,
            &RowSpec {
                index: Some(1),
                icon: Icon::Lock,
                tile: TileKind::Secret,
                title: "GitHub token",
                masked: true,
                quiet: crate::widgets::Quiet::default(),
                badge: None,
                pinned: true,
                time: Some(&crate::i18n::tf("{} min", &[&10])),
                temporary: false,
                selected: false,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            },
        );
        section_header(ui, "Recent");
        list_row(
            ui,
            &RowSpec {
                index: Some(2),
                icon: Icon::Text,
                tile: TileKind::Neutral,
                title: "Meeting notes: move the launch review",
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge: None,
                pinned: false,
                time: Some(&crate::i18n::tf("{} s", &[&32])),
                temporary: false,
                selected: true,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            },
        );
        list_row(
            ui,
            &RowSpec {
                index: Some(3),
                icon: Icon::Code,
                tile: TileKind::Neutral,
                title: "import json…",
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge: Some("py"),
                pinned: false,
                time: Some(&crate::i18n::tf("{} min", &[&2])),
                temporary: false,
                selected: false,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            },
        );
        let focus = list_row(
            ui,
            &RowSpec {
                index: Some(4),
                icon: Icon::Image,
                tile: TileKind::Neutral,
                title: "Picture 320 × 200",
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge: None,
                pinned: false,
                time: Some(&crate::i18n::tf("{} min", &[&4])),
                temporary: false,
                selected: false,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            },
        );
        th::paint_focus_ring(ui.painter(), focus.rect, radius());
        list_row(
            ui,
            &RowSpec {
                index: Some(5),
                icon: Icon::Timer,
                tile: TileKind::Temporary,
                title: "Card number •••• 1111",
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge: None,
                pinned: false,
                time: Some(&crate::i18n::tf("{} s", &[&40])),
                temporary: true,
                selected: false,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            },
        );
        list_row(
            ui,
            &RowSpec {
                index: Some(6),
                icon: Icon::Check,
                tile: TileKind::Success,
                title: "OK",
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
            },
        );
        skeleton_row(ui);
    });
}

fn gallery_overlays(ui: &mut Ui, pal: &Pal) {
    card(ui, pal, "Banner, menu, toasts, dialog", |ui| {
        let paused = banner(
            ui,
            BannerKind::Warning,
            Icon::Pause,
            crate::i18n::t("Paused. New copies aren't saved."),
            Some("Resume"),
            None,
        );
        if paused.action || paused.open {
            paused.response.request_focus();
        }
        ui.add_space(4.0);
        let mut steps = |ui: &mut Ui| {
            status(
                ui,
                StatusKind::Info,
                crate::i18n::t("After switching it on, quit ClipCraft and open it again."),
            );
        };
        banner(
            ui,
            BannerKind::Warning,
            Icon::Warning,
            crate::i18n::t("Not allowed to paste yet"),
            Some("Fix…"),
            Some(&mut steps),
        );
        ui.add_space(4.0);
        banner(
            ui,
            BannerKind::Info,
            Icon::Info,
            crate::i18n::t("A new version of ClipCraft is available"),
            Some("Open the release page"),
            None,
        );
        ui.add_space(4.0);
        banner(
            ui,
            BannerKind::Danger,
            Icon::Keyboard,
            crate::i18n::t("Global shortcuts are unavailable"),
            None,
            None,
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            menu_frame(pal).show(ui, |ui| {
                ui.set_width(240.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    menu_item(
                        ui,
                        Some(Icon::Lock),
                        "Save to Secrets…",
                        Some(&th::sc("⌘", "S")),
                        MenuFlags::default(),
                    );
                    menu_item(
                        ui,
                        Some(Icon::Timer),
                        "Make temporary",
                        Some(&th::sc("⌘", "T")),
                        MenuFlags::default(),
                    );
                    with_forced(ui, Forced::Hover, |ui| {
                        menu_item(
                            ui,
                            Some(Icon::Snippet),
                            "Add to snippets",
                            None,
                            MenuFlags {
                                submenu: true,
                                ..Default::default()
                            },
                        )
                    });
                    menu_separator(ui);
                    menu_item(
                        ui,
                        Some(Icon::Trash),
                        "Delete",
                        Some(&th::sc("⌘", "⌫")),
                        MenuFlags {
                            danger: true,
                            ..Default::default()
                        },
                    );
                });
            });
            ui.vertical(|ui| {
                for (look, msg) in [
                    (ToastLook::Success, crate::i18n::t("Copied")),
                    (
                        ToastLook::Error,
                        crate::i18n::t("Couldn't reach the clipboard"),
                    ),
                ] {
                    toast_frame(pal).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon, color) = toast_icon(pal, look);
                            toast_leading_icon(ui, icon, color);
                            toast_text(ui, msg, None);
                        });
                    });
                }
                toast_frame(pal).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon, color) = toast_icon(pal, ToastLook::Deleted);
                        toast_leading_icon(ui, icon, color);
                        toast_text(ui, crate::i18n::t("Deleted"), None);
                        text_button(ui, "Undo", Some(&th::sc("⌘", "Z")));
                    });
                });
            });
        });
        ui.add_space(4.0);
        dialog_frame(pal).show(ui, |ui| {
            ui.set_width(tok::DIALOG_W_CONFIRM - 40.0);
            th::dialog_title(ui, crate::i18n::t("Clear history?"));
            ui.label(
                egui::RichText::new(crate::i18n::t(
                    "This removes what you copied. Pinned items can stay.",
                ))
                .color(pal.text_secondary),
            );
            dialog_buttons(ui, "Cancel", "Clear history", Kind::DangerFill, None);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::a11y_check::{context, frame, input, named, tab};
    use eframe::egui::accesskit::{Role as AkRole, Toggled};

    /// No raw colour in this file: every colour comes from the palette (spec §4).
    #[test]
    fn no_raw_colours_in_widgets() {
        let src = include_str!("widgets.rs");
        let code: String = src.split("#[cfg(test)]").next().unwrap().to_string();
        for bad in [
            "Color32::from_rgb",
            "Color32::from_rgba",
            "Color32::from_gray",
            "Color32::from_black_alpha",
            "Color32::from_white_alpha",
            "hex(",
            "hexa(",
            "Color32::WHITE",
            "Color32::BLACK",
            "Color32::RED",
        ] {
            assert!(!code.contains(bad), "widgets.rs uses {bad}");
        }
    }

    /// Every clickable thing the gallery draws is at least 32 points high (spec §7.2), and the
    /// gallery itself draws in every theme without a panic.
    #[test]
    fn gallery_targets_are_32_points_or_more() {
        for color in [
            th::ColorTheme::Default,
            th::ColorTheme::Midnight,
            th::ColorTheme::Sepia,
            th::ColorTheme::Forest,
            th::ColorTheme::HighContrast,
        ] {
            let ctx = context();
            th::set_prefs(
                &ctx,
                th::Prefs {
                    color,
                    ..th::Prefs::default()
                },
            );
            th::apply_style(&ctx);
            let draw = |ui: &mut Ui| gallery(ui);
            let mut input = input(vec![]);
            input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 2400.0)));
            frame(&ctx, input.clone(), draw);
            let mut out = ctx.run_ui(input, draw);
            out.textures_delta.clear();
            let small: Vec<String> = last_widgets(&ctx)
                .into_iter()
                .filter(|w| {
                    w.sense.senses_click() && w.enabled && w.rect.height() < tok::CONTROL_H - 0.01
                })
                .map(|w| format!("{:?} {:?}", w.id, w.rect))
                .collect();
            assert!(
                last_widgets(&ctx).len() > 40,
                "the gallery drew its controls"
            );
            assert!(
                small.is_empty(),
                "{color:?}: clickable things under 32 points: {small:#?}"
            );
        }
    }

    /// Successor of `hand_drawn_controls_have_names_and_states` for the Slate components: each has
    /// its role, name and on / off or selected state, and nothing clickable is nameless.
    #[test]
    fn components_have_names_roles_and_states() {
        let ctx = context();
        let draw = |ui: &mut Ui| {
            button(ui, Kind::Primary, "Paste");
            button(ui, Kind::DangerFill, "Clear everything");
            icon_button_with(ui, Icon::Trash, "Delete", false, true);
            text_button(ui, "Undo", Some("⌘Z"));
            chip(ui, "{date}", true);
            let (mut a, mut b) = (true, false);
            switch(ui, &mut a, "Save new copies");
            checkbox(ui, &mut b, "Number the items", None);
            radio(ui, true, "Exact", None);
            let mut v = 1;
            segmented(ui, &mut v, &[(0, "Light"), (1, "Dark")]);
            sidebar_item(
                ui,
                &SidebarItem {
                    icon: Some(Icon::History),
                    label: "History",
                    current: true,
                    ..Default::default()
                },
            );
            sidebar_item(
                ui,
                &SidebarItem {
                    icon: Some(Icon::Text),
                    label: "Text",
                    child: true,
                    ..Default::default()
                },
            );
            list_row(
                ui,
                &RowSpec {
                    index: Some(1),
                    icon: Icon::Text,
                    tile: TileKind::Neutral,
                    title: "Notes",
                    masked: false,
                    quiet: crate::widgets::Quiet::default(),
                    badge: None,
                    pinned: false,
                    time: None,
                    temporary: false,
                    selected: true,
                    pick: None,
                    source_icon: None,
                    marks_after_fill: false,
                },
            );
            menu_item(
                ui,
                Some(Icon::Trash),
                "Delete for good",
                None,
                MenuFlags {
                    danger: true,
                    ..Default::default()
                },
            );
            let dialog = dialog_buttons(
                ui,
                "Cancel",
                "Clear history",
                Kind::DangerFill,
                Some(("Clear everything", Kind::Danger)),
            );
            assert!(dialog.extra.is_some());
            banner(
                ui,
                BannerKind::Warning,
                Icon::Pause,
                "Paused. New copies aren't saved.",
                Some("Resume"),
                None,
            );
        };
        frame(&ctx, input(vec![]), draw);
        let (nodes, _) = frame(&ctx, input(vec![]), draw);
        assert_eq!(named(&nodes, "Paste").role, AkRole::Button);
        assert_eq!(named(&nodes, "Delete").role, AkRole::Button);
        assert_eq!(named(&nodes, "Undo").role, AkRole::Button);
        assert_eq!(named(&nodes, "{date}").toggled, Some(Toggled::True));
        let sw = named(&nodes, "Save new copies");
        assert_eq!(
            (sw.role, sw.toggled),
            (AkRole::CheckBox, Some(Toggled::True))
        );
        assert_eq!(
            named(&nodes, "Number the items").toggled,
            Some(Toggled::False)
        );
        assert_eq!(named(&nodes, "Exact").role, AkRole::RadioButton);
        let dark = named(&nodes, "Dark");
        assert_eq!(
            (dark.role, dark.toggled),
            (AkRole::RadioButton, Some(Toggled::True))
        );
        assert_eq!(named(&nodes, "Light").toggled, Some(Toggled::False));
        let h = named(&nodes, "History");
        assert_eq!((h.role, h.selected), (AkRole::Tab, Some(true)));
        assert_eq!(named(&nodes, "Text").role, AkRole::ListItem);
        assert_eq!(named(&nodes, "Notes").selected, Some(true));
        assert_eq!(named(&nodes, "Delete for good").role, AkRole::MenuItem);
        assert_eq!(named(&nodes, "Clear history").role, AkRole::Button);
        assert_eq!(named(&nodes, "Clear everything").role, AkRole::Button);
        assert_eq!(
            named(&nodes, "Paused. New copies aren't saved.").role,
            AkRole::Alert
        );
        let nameless: Vec<_> = nodes
            .iter()
            .filter(|n| {
                matches!(
                    n.role,
                    AkRole::Button
                        | AkRole::ListItem
                        | AkRole::Tab
                        | AkRole::CheckBox
                        | AkRole::RadioButton
                        | AkRole::MenuItem
                ) && n.label.as_deref().is_none_or(str::is_empty)
            })
            .collect();
        assert!(nameless.is_empty(), "nameless controls: {nameless:#?}");
    }

    /// Successor of `tab_focus_shows_a_ring_in_layout_order`: Tab walks the components in layout
    /// order, and the focused one shows the 2-point ring in `focus_ring`, outside it.
    #[test]
    fn tab_walks_the_components_with_an_outside_ring() {
        let ctx = context();
        let ids = std::cell::RefCell::new(Vec::new());
        let rects = std::cell::RefCell::new(Vec::new());
        let mut draw = |ui: &mut Ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let r = [
                    chip(ui, "{date}", false),
                    button(ui, Kind::Secondary, "Copy only"),
                    icon_button(ui, Icon::Pin, "Pin"),
                    text_button(ui, "Undo", None),
                ];
                *ids.borrow_mut() = r.iter().map(|r| r.id).collect::<Vec<_>>();
                *rects.borrow_mut() = r.iter().map(|r| r.rect).collect::<Vec<_>>();
            });
        };
        let (_, ring) = frame(&ctx, input(vec![]), &mut draw);
        assert!(!ring, "no ring before anything has the focus");
        let mut order = Vec::new();
        for _ in 0..4 {
            frame(&ctx, tab(), &mut draw);
            let mut out = ctx.run_ui(input(vec![]), &mut draw);
            out.textures_delta.clear();
            let ring_color = th::pal(&ctx).focus_ring;
            let focused = ctx
                .memory(eframe::egui::Memory::focused)
                .expect("Tab gave the focus to something");
            let at = ids
                .borrow()
                .iter()
                .position(|i| *i == focused)
                .expect("one of the components has the focus");
            // The ring: a 2-point stroke in focus_ring, outside the control's rect.
            let found = out
                .shapes
                .iter()
                .any(|s| ring_outside(&s.shape, ring_color, rects.borrow()[at]));
            assert!(found, "the focused control shows its outside ring");
            order.push(focused);
        }
        assert_eq!(order, *ids.borrow(), "Tab follows the layout");
    }

    fn ring_outside(s: &egui::Shape, color: Color32, control: Rect) -> bool {
        match s {
            egui::Shape::Rect(r) => {
                r.stroke.width == th::FOCUS_RING_W
                    && r.stroke.color == color
                    && r.stroke_kind == StrokeKind::Outside
                    && (r.rect.contains_rect(control.shrink(4.0)) || r.rect == control)
            }
            egui::Shape::Vec(v) => v.iter().any(|s| ring_outside(s, color, control)),
            _ => false,
        }
    }

    /// Enter presses the focused component (its click), as egui's own buttons do.
    #[test]
    fn enter_presses_the_focused_component() {
        let ctx = context();
        let mut clicked = false;
        let mut draw = |ui: &mut Ui| {
            if button(ui, Kind::Primary, "Paste").clicked() {
                clicked = true;
            }
        };
        frame(&ctx, input(vec![]), &mut draw);
        frame(&ctx, tab(), &mut draw);
        let enter = input(vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        frame(&ctx, enter, &mut draw);
        assert!(clicked);
    }

    /// ← → move a segmented control's choice while it has the focus.
    #[test]
    fn arrows_move_the_segmented_choice() {
        let ctx = context();
        let v = std::cell::Cell::new(0);
        let key = |k| {
            input(vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }])
        };
        let mut draw = |ui: &mut Ui| {
            let mut x = v.get();
            segmented(ui, &mut x, &[(0, "Light"), (1, "Dark"), (2, "System")]);
            v.set(x);
        };
        frame(&ctx, input(vec![]), &mut draw);
        frame(&ctx, tab(), &mut draw);
        frame(&ctx, input(vec![]), &mut draw);
        frame(&ctx, key(egui::Key::ArrowRight), &mut draw);
        frame(&ctx, input(vec![]), &mut draw);
        frame(&ctx, key(egui::Key::ArrowRight), &mut draw);
        frame(&ctx, input(vec![]), &mut draw);
        assert_eq!(v.get(), 2);
        frame(&ctx, key(egui::Key::ArrowLeft), &mut draw);
        assert_eq!(v.get(), 1);
    }

    /// The dialog buttons keep the system's order: Cancel first on macOS and GNOME, last on
    /// Windows and KDE.
    #[test]
    fn dialog_button_order_per_system() {
        assert!(cancel_first(th::Os::Mac) && cancel_first(th::Os::Gnome));
        assert!(!cancel_first(th::Os::Windows) && !cancel_first(th::Os::Kde));
        // Drawn for every system (`07-13`): right-aligned, 8 apart, the third action at the far
        // left on all of them.
        for os in [th::Os::Mac, th::Os::Windows, th::Os::Gnome, th::Os::Kde] {
            let ctx = context();
            let mut got = None;
            frame(&ctx, input(vec![]), |ui| {
                let row_right = ui.max_rect().right();
                let b = dialog_buttons_for(
                    ui,
                    os,
                    "Cancel",
                    "Delete",
                    Kind::DangerFill,
                    Some(("Browse…", Kind::Secondary)),
                );
                got = Some((
                    b.cancel.rect,
                    b.confirm.rect,
                    b.extra.unwrap().rect,
                    row_right,
                ));
            });
            let (cancel, confirm, extra, right) = got.unwrap();
            assert!(
                extra.right() < cancel.left().min(confirm.left()),
                "{os:?}: the third action is at the far left"
            );
            assert_eq!(
                cancel.left() < confirm.left(),
                cancel_first(os),
                "{os:?}: order"
            );
            let (first, last) = if cancel_first(os) {
                (cancel, confirm)
            } else {
                (confirm, cancel)
            };
            assert!((last.right() - right).abs() < 0.5, "{os:?}: right-aligned");
            assert!(
                (last.left() - first.right() - 8.0).abs() < 0.5,
                "{os:?}: 8 apart"
            );
        }
        // And the app uses this system's order.
        assert_eq!(
            cancel_first(th::os()),
            matches!(th::os(), th::Os::Mac | th::Os::Gnome)
        );
    }

    /// The component colours this file adds reach their contrast in every theme and accent (the
    /// pairs `contrast_tests` does not already check, built from the same constants).
    #[test]
    fn component_colours_reach_contrast() {
        let mut bad = Vec::new();
        for (label, p) in th::contrast_palettes() {
            let mut pairs: Vec<(String, Color32, Color32, f64)> = Vec::new();
            for kind in [
                BadgeKind::Neutral,
                BadgeKind::Accent,
                BadgeKind::New,
                BadgeKind::Pinned,
                BadgeKind::Temporary,
                BadgeKind::Secret,
                BadgeKind::Danger,
                BadgeKind::Success,
            ] {
                let (fill, fg) = badge_colors(&p, kind);
                pairs.push((format!("{kind:?} badge text"), fg, fill, 4.5));
            }
            for kind in [
                TileKind::Neutral,
                TileKind::Pinned,
                TileKind::Temporary,
                TileKind::Secret,
                TileKind::Danger,
                TileKind::Success,
            ] {
                let (fill, fg) = tile_colors(&p, kind);
                pairs.push((format!("{kind:?} tile icon"), fg, fill, 3.0));
            }
            for kind in [
                Kind::Primary,
                Kind::Secondary,
                Kind::Danger,
                Kind::DangerFill,
            ] {
                let (fill, hover, _, fg) = button_colors(&p, kind);
                pairs.push((format!("{kind:?} button text"), fg, fill, 4.5));
                pairs.push((format!("{kind:?} button text on hover"), fg, hover, 4.5));
            }
            let (_, hover, _, fg) = button_colors(&p, Kind::Ghost);
            pairs.push(("Ghost button text on hover".into(), fg, hover, 4.5));
            pairs.push((
                "Danger outline edge on surface".into(),
                p.danger,
                p.surface,
                3.0,
            ));
            pairs.push((
                "Danger outline text on its hover".into(),
                p.danger,
                p.danger_bg,
                4.5,
            ));
            pairs.push(("keycap text".into(), p.text_secondary, p.hover, 4.5));
            pairs.push(("chip text on".into(), p.accent_text, p.selected, 4.5));
            pairs.push(("chip text".into(), p.text_primary, p.hover, 4.5));
            pairs.push((
                "switch knob on".into(),
                p.accent_on_fill,
                p.accent_fill,
                3.0,
            ));
            pairs.push(("switch knob off".into(), p.border_control, p.surface, 3.0));
            pairs.push((
                "checkbox check".into(),
                p.accent_on_fill,
                p.accent_fill,
                3.0,
            ));
            pairs.push(("segment text".into(), p.text_secondary, p.hover, 4.5));
            pairs.push(("chosen segment text".into(), p.text_primary, p.surface, 4.5));
            pairs.push(("segment icon".into(), p.text_tertiary, p.hover, 3.0));
            pairs.push(("menu shortcut".into(), p.text_tertiary, p.raised, 4.5));
            pairs.push(("menu item on hover".into(), p.text_primary, p.hover, 4.5));
            pairs.push(("danger menu item on hover".into(), p.danger, p.hover, 4.5));
            pairs.push(("toast text".into(), p.text_primary, p.raised, 4.5));
            pairs.push(("toast detail".into(), p.text_secondary, p.raised, 4.5));
            pairs.push(("toast undo".into(), p.accent_text, p.raised, 4.5));
            pairs.push(("text button on hover".into(), p.accent_text, p.hover, 4.5));
            pairs.push(("banner bar (warning)".into(), p.temporary, p.surface, 3.0));
            pairs.push(("banner text".into(), p.text_primary, p.surface, 4.5));
            pairs.push(("status (warning)".into(), p.temporary, p.raised, 4.5));
            pairs.push(("status (danger)".into(), p.danger, p.raised, 4.5));
            pairs.push(("update dot".into(), p.accent_fill, p.sidebar, 3.0));
            for (name, fg, bg, need) in pairs {
                let r = th::contrast(fg, bg);
                if r < need {
                    bad.push(format!("{label}: {name} is {r:.2}:1 (needs {need})"));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// The disabled state is 0.45 opacity, reported as disabled.
    #[test]
    fn disabled_components_are_faded_and_reported() {
        let ctx = context();
        assert_eq!(ctx.style_of(egui::Theme::Dark).visuals.disabled_alpha, 0.45);
        let draw = |ui: &mut Ui| {
            ui.add_enabled_ui(false, |ui| button(ui, Kind::Primary, "Paste"));
        };
        frame(&ctx, input(vec![]), draw);
        let mut out = ctx.run_ui(input(vec![]), draw);
        out.textures_delta.clear();
        let enabled = last_widgets(&ctx)
            .into_iter()
            .filter(|w| w.sense.senses_click())
            .map(|w| w.enabled)
            .collect::<Vec<_>>();
        assert_eq!(enabled, vec![false]);
    }

    /// Draws a More-style menu (one plain item and one with a submenu) from a button at `at`
    /// in a 1100 by 700 window, hovers the submenu row, and returns the menu's and the
    /// submenu's rects.
    fn menu_and_submenu(at: egui::Pos2) -> (egui::Rect, egui::Rect) {
        let ctx = context();
        let (mut menu, mut sub, mut row_at) = (egui::Rect::NOTHING, egui::Rect::NOTHING, None);
        for pass in 0..8 {
            let mut inp = input(match row_at {
                Some(p) if pass > 2 => vec![egui::Event::PointerMoved(p)],
                _ => vec![],
            });
            inp.screen_rect = Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100.0, 700.0),
            ));
            let mut out = ctx.run_ui(inp, |ui| {
                let pal = th::pal(ui.ctx());
                let button = ui.put(
                    egui::Rect::from_min_size(at, vec2(32.0, 32.0)),
                    egui::Button::new("..."),
                );
                if pass == 0 {
                    egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&button));
                }
                let m = egui::Popup::menu(&button)
                    .frame(menu_frame(&pal))
                    .info(egui::UiStackInfo::new(egui::UiKind::Menu))
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        ui.set_min_width(232.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        menu_header(ui, "Actions");
                        menu_item(ui, None, "Copy", None, MenuFlags::default());
                        menu_separator(ui);
                        let row = menu_item(
                            ui,
                            None,
                            "Paste as",
                            Some("Shift+Cmd+A"),
                            MenuFlags {
                                submenu: true,
                                ..Default::default()
                            },
                        );
                        row_at = Some(row.rect.center());
                        egui::containers::menu::SubMenu::new()
                            .show(ui, &row, |ui| {
                                ui.set_min_width(200.0);
                                menu_item(ui, None, "Trimmed", Some("T"), MenuFlags::default());
                            })
                            .map(|s| s.response.rect)
                    });
                if let Some(m) = m {
                    menu = m.response.rect;
                    sub = m.inner.unwrap_or(egui::Rect::NOTHING);
                }
            });
            out.textures_delta.clear();
        }
        (menu, sub)
    }

    /// A menu is as wide as its content, and its submenu opens beside its row (to the right
    /// when there is room, to the left otherwise), never over the menu.
    #[test]
    fn submenu_opens_beside_its_menu() {
        for x in [100.0, 600.0, 1050.0] {
            let (menu, sub) = menu_and_submenu(egui::pos2(x, 100.0));
            assert!(menu.is_positive(), "no menu at x={x}");
            assert!(sub.is_positive(), "no submenu at x={x}");
            assert!(
                menu.width() < 300.0,
                "the menu grew to {} at x={x}",
                menu.width()
            );
            let overlap = menu.intersect(sub);
            assert!(
                overlap.width() <= 1.0 || overlap.height() <= 1.0,
                "submenu {sub:?} covers menu {menu:?} at x={x}"
            );
        }
    }

    /// The widgets of the last frame run (each once).
    fn last_widgets(ctx: &egui::Context) -> Vec<egui::WidgetRect> {
        ctx.viewport(|v| {
            let mut seen = std::collections::HashSet::new();
            let mut out = Vec::new();
            for pass in [&v.prev_pass, &v.this_pass] {
                for layer in pass.widgets.layer_ids() {
                    for w in pass.widgets.get_layer(layer) {
                        if seen.insert(w.id) {
                            out.push(*w);
                        }
                    }
                }
            }
            out
        })
    }
}
