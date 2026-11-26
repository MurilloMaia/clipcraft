//! "Cryo Console" look (design spec in design/fable-design.md): deep indigo layers, thin
//! hairlines, one cyan signal color, glass panels, glows that mean state, and small animations.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Mesh, Pos2, Rect, Response, RichText, Sense, Shape, Stroke,
    StrokeKind, Vec2, epaint::Shadow, pos2, vec2,
};

/// Color tokens for the current theme.
#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    pub bg0: Color32,
    pub bg1: Color32,
    pub bg2: Color32,
    /// Faint hairline: dividers and container edges only (not a control's only edge).
    pub hair: Color32,
    /// Edge of anything you can click or type in (checkbox and radio rings, fields,
    /// dropdowns, ghost buttons, chips): at least 3:1 against bg0, bg1 and bg2.
    pub hair_strong: Color32,
    pub strong: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub primary: Color32,
    pub primary_deep: Color32,
    pub on_primary: Color32,
    pub secret: Color32,
    pub secret_text: Color32,
    pub pinned: Color32,
    pub temp: Color32,
    pub danger: Color32,
    pub success: Color32,
    /// Glows are softer in the light theme.
    pub glow: f32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const DARK: Pal = Pal {
    dark: true,
    bg0: hex(0x070A12),
    bg1: hex(0x0B1020),
    bg2: hex(0x121A30),
    hair: hex(0x223052),
    hair_strong: hex(0x5068A6),
    strong: hex(0xEAF2FF),
    text: hex(0xA9B6D3),
    weak: hex(0x828FAF),
    primary: hex(0x22E4FF),
    primary_deep: hex(0x0AA3FF),
    on_primary: hex(0x04121C),
    secret: hex(0x9B7BFF),
    secret_text: hex(0xC9BBFF),
    pinned: hex(0xFFC24A),
    temp: hex(0xFF8A3D),
    danger: hex(0xFF4D6A),
    success: hex(0x3DF5A0),
    glow: 1.0,
};

pub const LIGHT: Pal = Pal {
    dark: false,
    bg0: hex(0xEEF2F9),
    bg1: hex(0xF7F9FD),
    bg2: hex(0xFFFFFF),
    hair: hex(0xD5DCEA),
    hair_strong: hex(0x7B88A4),
    strong: hex(0x0D1426),
    text: hex(0x3A4660),
    weak: hex(0x5B667C),
    primary: hex(0x006BA1),
    primary_deep: hex(0x004EAB),
    on_primary: hex(0xFFFFFF),
    secret: hex(0x6A4DFF),
    secret_text: hex(0x5236E0),
    pinned: hex(0x8B5B00),
    temp: hex(0xA74B0C),
    danger: hex(0xC12846),
    success: hex(0x0B7449),
    glow: 0.4,
};

// ------------------------------------------------------------------ appearance preferences

/// Accent colors offered in Settings → Appearance.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Accent {
    Cyan,
    Blue,
    Violet,
    Emerald,
    Amber,
    Rose,
}

impl Accent {
    pub const ALL: [Accent; 6] = [Accent::Cyan, Accent::Blue, Accent::Violet, Accent::Emerald, Accent::Amber, Accent::Rose];

    pub fn name(self) -> &'static str {
        match self {
            Accent::Cyan => crate::i18n::t("Cyan"),
            Accent::Blue => crate::i18n::t("Blue"),
            Accent::Violet => crate::i18n::t("Violet"),
            Accent::Emerald => crate::i18n::t("Emerald"),
            Accent::Amber => crate::i18n::t("Amber"),
            Accent::Rose => crate::i18n::t("Rose"),
        }
    }

    /// (bright, deep) for the dark theme, then for the light theme.
    pub fn colors(self, dark: bool) -> (Color32, Color32) {
        match (self, dark) {
            (Accent::Cyan, true) => (hex(0x22E4FF), hex(0x0AA3FF)),
            (Accent::Cyan, false) => (hex(0x006BA1), hex(0x004EAB)),
            (Accent::Blue, true) => (hex(0x6E9BFF), hex(0x5073FF)),
            (Accent::Blue, false) => (hex(0x2E59E5), hex(0x1E3FC0)),
            (Accent::Violet, true) => (hex(0xB59CFF), hex(0x8264FF)),
            (Accent::Violet, false) => (hex(0x6247EB), hex(0x4F35D9)),
            (Accent::Emerald, true) => (hex(0x3DF5A0), hex(0x10C77E)),
            (Accent::Emerald, false) => (hex(0x0B7449), hex(0x085A38)),
            (Accent::Amber, true) => (hex(0xFFC24A), hex(0xFF9A1F)),
            (Accent::Amber, false) => (hex(0x8B5B00), hex(0x744700)),
            (Accent::Rose, true) => (hex(0xFF7AA8), hex(0xFF3D6E)),
            (Accent::Rose, false) => (hex(0xBF285D), hex(0xB21E52)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Backdrop {
    /// Gradient, drifting glows and a slowly moving grid.
    Animated,
    /// The same, standing still.
    Still,
    /// Just the gradient.
    Plain,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Density {
    Compact,
    Comfortable,
    Spacious,
}

/// Appearance choices, handed to the drawing code once per frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prefs {
    pub accent: Accent,
    /// 0 = no glow, 1 = as designed, up to 1.5.
    pub glow: f32,
    /// 0 = solid panels, 1 = most see-through.
    pub glass: f32,
    pub backdrop: Backdrop,
    pub density: Density,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { accent: Accent::Cyan, glow: 1.0, glass: 0.5, backdrop: Backdrop::Animated, density: Density::Comfortable }
    }
}

pub fn prefs(ctx: &egui::Context) -> Prefs {
    ctx.data(|d| d.get_temp::<Prefs>(Id::unique("appearance-prefs"))).unwrap_or_default()
}

pub fn set_prefs(ctx: &egui::Context, p: Prefs) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("appearance-prefs"), p));
}

/// Row-height factor for the chosen density.
pub fn density(ctx: &egui::Context) -> f32 {
    density_factor(prefs(ctx).density)
}

/// Compact makes a 40-point History row 32 points (#37).
pub fn density_factor(d: Density) -> f32 {
    match d {
        Density::Compact => 0.8,
        Density::Comfortable => 1.0,
        Density::Spacious => 1.2,
    }
}

/// The palette for a theme with the chosen accent and glow.
pub fn palette_for(dark: bool, p: &Prefs) -> Pal {
    let mut pal = if dark { DARK } else { LIGHT };
    let (a, b) = p.accent.colors(dark);
    pal.primary = a;
    pal.primary_deep = b;
    pal.glow *= p.glow;
    pal
}

pub fn pal(ctx: &egui::Context) -> Pal {
    palette_for(ctx.theme() == egui::Theme::Dark, &prefs(ctx))
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// WCAG relative luminance of an sRGB color.
fn luminance(c: Color32) -> f64 {
    let ch = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// WCAG contrast ratio between two opaque colors (1 to 21).
pub(crate) fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// A (premultiplied, possibly translucent) color painted over an opaque one.
pub(crate) fn over(top: Color32, bg: Color32) -> Color32 {
    let k = 1.0 - top.a() as f32 / 255.0;
    let m = |t: u8, b: u8| (t as f32 + b as f32 * k).round().min(255.0) as u8;
    Color32::from_rgb(m(top.r(), bg.r()), m(top.g(), bg.g()), m(top.b(), bg.b()))
}

/// Text in `col` made readable on `bg`: moved toward the theme's strongest text just far
/// enough to reach 4.5:1 (WCAG AA for small text), so it keeps its hue.
pub(crate) fn readable_on(col: Color32, bg: Color32, pal: &Pal) -> Color32 {
    let mut out = col;
    for i in 1..=20 {
        if contrast(out, bg) >= 4.5 {
            break;
        }
        out = lerp(col, pal.strong, i as f32 / 20.0);
    }
    out
}

/// Alpha of the background grid's lines (`major`: every 4th line). Fainter in the light
/// theme, where dark lines on a pale page show more and sat behind the list's text (#52).
pub(crate) fn grid_alpha(dark: bool, major: bool) -> u8 {
    match (dark, major) {
        (true, true) => 9,
        (true, false) => 5,
        (false, true) => 6,
        (false, false) => 3,
    }
}

/// A background grid line's color: white on the dark backdrop, black on the light one.
pub(crate) fn grid_line(dark: bool, major: bool) -> Color32 {
    let a = grid_alpha(dark, major);
    if dark { Color32::from_white_alpha(a) } else { Color32::from_black_alpha(a) }
}

/// Tint of a selected list row: the accent at this alpha.
pub const SELECTED_TINT: u8 = 22;
/// Fill of a hovered list item (`nav_item`, the Settings sections, the Snippets folders),
/// `h` being how far the hover has faded in (0 to 1).
pub fn list_hover_fill(pal: &Pal, h: f32) -> Color32 {
    let h = h.clamp(0.0, 1.0);
    if pal.dark { Color32::from_white_alpha((10.0 * h) as u8) } else { alpha(pal.primary, (14.0 * h) as u8) }
}

/// Fill of a hovered egui widget: menu items, drop-down entries.
pub fn egui_hover_fill(pal: &Pal) -> Color32 {
    if pal.dark { Color32::from_white_alpha(10) } else { alpha(pal.primary, 18) }
}

/// How much deeper a selected History row's tint gets while the mouse button is held on it.
/// More than this and its text drops below 4.5:1 (it was 18 before #90).
pub const PRESSED_TINT: u8 = 8;

/// Fills of a selected History or Snippets row, bottom first: an opaque bg1 base (faded in
/// with `sel`), so the row's text does not depend on the backdrop, grid and glows that show
/// through the see-through list (#90), then the accent tint, deeper while `pressed`.
pub fn selected_row_fills(pal: &Pal, sel: f32, pressed: bool) -> [Color32; 2] {
    let sel = sel.clamp(0.0, 1.0);
    let tint = (SELECTED_TINT as f32 * sel) as u8 + if pressed { PRESSED_TINT } else { 0 };
    [alpha(pal.bg1, (255.0 * sel) as u8), alpha(pal.primary, tint)]
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

// ------------------------------------------------------------------ motion

/// "Reduce motion" (Settings → General) turns every animation into an instant change.
pub fn reduce_motion(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::unique("reduce-motion"))).unwrap_or(false)
}

pub fn set_reduce_motion(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("reduce-motion"), on));
}

/// 0..1 eased animation towards `on`, keyed by a stable id.
pub fn anim(ctx: &egui::Context, id: Id, on: bool, secs: f32) -> f32 {
    let secs = if reduce_motion(ctx) { 0.0 } else { secs };
    ease_out(ctx.animate_bool_with_time(id, on, secs))
}

/// Smoothly follow a value (for sliding indicators).
pub fn follow(ctx: &egui::Context, id: Id, value: f32, secs: f32) -> f32 {
    let secs = if reduce_motion(ctx) { 0.0 } else { secs };
    ctx.animate_value_with_time(id, value, secs)
}

/// Seconds since start, frozen at 0 when motion is reduced.
pub fn time(ctx: &egui::Context) -> f64 {
    if reduce_motion(ctx) { 0.0 } else { ctx.input(|i| i.time) }
}

// ------------------------------------------------------------------ drawing helpers

pub fn glow(p: &egui::Painter, rect: Rect, radius: u8, color: Color32, blur: u8, spread: u8, offset: [i8; 2]) {
    if color.a() == 0 {
        return;
    }
    let s = Shadow { offset, blur, spread, color };
    p.add(s.as_shape(rect, CornerRadius::same(radius)));
}

/// Rounded rectangle filled with a left-to-right gradient (triangle fan).
pub fn gradient_rrect(p: &egui::Painter, rect: Rect, radius: f32, c0: Color32, c1: Color32) {
    let r = radius.min(rect.height() / 2.0).min(rect.width() / 2.0);
    let mut outline: Vec<Pos2> = Vec::new();
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -90.0f32),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    for (c, start) in corners {
        for k in 0..=8 {
            let a = (start + 90.0 * k as f32 / 8.0).to_radians();
            outline.push(c + vec2(a.cos(), a.sin()) * r);
        }
    }
    let color_at = |x: f32| lerp(c0, c1, (x - rect.left()) / rect.width().max(1.0));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(rect.center().x));
    for pt in &outline {
        mesh.colored_vertex(*pt, color_at(pt.x));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

/// A horizontal hairline that fades out to the right.
pub fn fade_line(p: &egui::Painter, a: Pos2, b: Pos2, color: Color32) {
    let mut mesh = Mesh::default();
    let h = 0.5;
    mesh.colored_vertex(pos2(a.x, a.y - h), color);
    mesh.colored_vertex(pos2(b.x, b.y - h), Color32::TRANSPARENT);
    mesh.colored_vertex(pos2(b.x, b.y + h), Color32::TRANSPARENT);
    mesh.colored_vertex(pos2(a.x, a.y + h), color);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

/// Circular progress ring, clockwise from 12 o'clock.
pub fn ring(p: &egui::Painter, center: Pos2, radius: f32, frac: f32, track: Color32, color: Color32, width: f32) {
    p.circle_stroke(center, radius, Stroke::new(width, track));
    let frac = frac.clamp(0.0, 1.0);
    if frac <= 0.0 {
        return;
    }
    let steps = ((radius * std::f32::consts::TAU * frac) / 1.5).ceil().max(4.0) as usize;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac * i as f32 / steps as f32;
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(width, color)));
}

/// Top and bottom colors of the window background gradient.
fn backdrop_colors(dark: bool) -> (Color32, Color32) {
    if dark { (hex(0x070A12), hex(0x0A0F1E)) } else { (hex(0xEEF2F9), hex(0xE6ECF7)) }
}

/// The bottom of a vertical scroll area fades into the window background while there is more
/// below, so a page that scrolls says so even when its scroll handle is faint (#30).
pub fn bottom_fade<R>(ui: &egui::Ui, out: &egui::scroll_area::ScrollAreaOutput<R>) {
    let ctx = ui.ctx();
    let (top, bottom) = backdrop_colors(pal(ctx).dark);
    let screen = ctx.content_rect();
    let bg = lerp(top, bottom, ((out.inner_rect.bottom() - screen.top()) / screen.height().max(1.0)).clamp(0.0, 1.0));
    bottom_fade_to(ui, out, bg);
}

/// `bottom_fade` into a given background (a list on a plain panel, like the pop-up's).
pub fn bottom_fade_to<R>(ui: &egui::Ui, out: &egui::scroll_area::ScrollAreaOutput<R>, bg: Color32) {
    let view = out.inner_rect;
    let below = out.content_size.y - out.state.clamped_offset().y - view.height();
    if below <= 1.0 {
        return;
    }
    // Shorter as the end comes near, so the last lines are never hidden under it.
    let h = below.min(36.0);
    // Leave the scroll handle uncovered.
    let (x0, x1) = (view.left() - 2.0, view.right() - SCROLL_HANDLE_ROOM - 2.0);
    let mut mesh = Mesh::default();
    for (y, col) in [(view.bottom() - h, alpha(bg, 0)), (view.bottom(), alpha(bg, 235))] {
        mesh.colored_vertex(pos2(x0, y), col);
        mesh.colored_vertex(pos2(x1, y), col);
    }
    mesh.add_triangle(0, 1, 3);
    mesh.add_triangle(0, 3, 2);
    ui.painter().with_clip_rect(view.expand2(vec2(4.0, 0.0))).add(Shape::mesh(mesh));
}

/// A row that scrolls sideways when it doesn't fit (the History filter chips, #17), with a
/// clear sign that it does: on each side with more to see, the row fades out under a round
/// ‹ or › button that scrolls it by most of its width.
pub fn hscroll_row<R>(ui: &mut egui::Ui, id_salt: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let goto_id = ui.scope_id().with((id_salt, "goto"));
    let mut area = egui::ScrollArea::horizontal().id_salt(id_salt).auto_shrink([false, true]);
    if let Some(x) = ui.ctx().data_mut(|d| d.remove_temp::<f32>(goto_id)) {
        area = area.horizontal_scroll_offset(x);
    }
    let out = area.show(ui, add);
    // (`inner_rect` can be taller than the row: it is the room the area was given.)
    let view = Rect::from_min_size(out.inner_rect.min, vec2(out.inner_rect.width(), out.content_size.y.min(out.inner_rect.height())));
    let max = out.content_size.x - view.width();
    let offset = out.state.clamped_offset().x;
    if max <= 1.0 {
        return out.inner;
    }
    let ctx = ui.ctx().clone();
    let mut goto = None;
    // Tab onto a chip that is partly or wholly hidden scrolls it clear of the fades and the
    // ‹ › buttons (#67 added them; the row did not follow the keyboard focus before).
    let content = Rect::from_min_size(view.min - vec2(offset, 0.0), vec2(out.content_size.x, view.height()));
    let focused = ctx.memory(|m| m.focused()).filter(|id| *id != goto_id.with(false) && *id != goto_id.with(true));
    if let Some(r) = focused.and_then(|id| ctx.read_response(id)) {
        if r.gained_focus() && r.layer_id == ui.layer_id() && content.expand(1.0).contains_rect(r.rect) {
            goto = reveal_offset(offset, max, (view.left(), view.right()), (r.rect.left(), r.rect.right()));
        }
    }
    let pal = pal(&ctx);
    let (top, bottom) = backdrop_colors(pal.dark);
    let screen = ctx.content_rect();
    let bg = lerp(top, bottom, ((view.center().y - screen.top()) / screen.height().max(1.0)).clamp(0.0, 1.0));
    let p = ui.painter().with_clip_rect(view.expand2(vec2(0.0, 2.0)));
    let step = (view.width() * 0.7).max(80.0);
    for (right, more) in [(false, offset > 1.0), (true, offset < max - 1.0)] {
        if !more {
            continue;
        }
        // Fade: clear to the background over about 45 points, then solid under the button.
        let d = if right { -1.0 } else { 1.0 };
        let edge = if right { view.right() } else { view.left() };
        let (y0, y1) = (view.top() - 2.0, view.bottom() + 2.0);
        let mut mesh = Mesh::default();
        for (x, col) in [(edge + 72.0 * d, alpha(bg, 0)), (edge + 48.0 * d, alpha(bg, 170)), (edge + 26.0 * d, bg), (edge, bg)] {
            mesh.colored_vertex(pos2(x, y0), col);
            mesh.colored_vertex(pos2(x, y1), col);
        }
        for k in [0, 2, 4] {
            mesh.add_triangle(k, k + 1, k + 3);
            mesh.add_triangle(k, k + 3, k + 2);
        }
        p.add(Shape::mesh(mesh));
        let c = pos2(edge + 12.0 * d, view.center().y);
        let rect = Rect::from_center_size(c, Vec2::splat(22.0));
        let resp = ui.interact(rect, goto_id.with(right), Sense::click());
        let h = anim(&ctx, resp.id.with("h"), resp.hovered(), 0.10);
        p.circle(c, 11.0, lerp(pal.bg2, pal.bg0, 0.3 * (1.0 - h)), Stroke::new(1.0, lerp(pal.hair_strong, pal.primary, h)));
        let col = lerp(pal.text, pal.strong, h);
        p.line(vec![c + vec2(2.0 * d, -4.0), c + vec2(-2.0 * d, 0.0), c + vec2(2.0 * d, 4.0)], Stroke::new(1.6, col));
        let name = if right { crate::i18n::t("Scroll right") } else { crate::i18n::t("Scroll left") };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if shows_focus(&resp) {
            p.circle_stroke(c, 11.0, Stroke::new(FOCUS_RING_W, pal.primary));
        }
        if resp.clicked() {
            goto = Some(if right { (offset + step).min(max) } else { (offset - step).max(0.0) });
        }
    }
    if let Some(x) = goto {
        ctx.data_mut(|d| d.insert_temp(goto_id, x));
        ctx.request_repaint();
    }
    out.inner
}

/// Room kept free at each end of a scrolling row for its fade and ‹ › button.
const HSCROLL_EDGE: f32 = 48.0;

/// The offset that shows all of `item` (left, right, on screen) in a row whose `view` (left,
/// right) is scrolled by `offset` of at most `max`, clear of the edge buttons; None when it
/// already is. Where the row stops (offset 0 or `max`) there is no button, so no room is kept.
fn reveal_offset(offset: f32, max: f32, view: (f32, f32), item: (f32, f32)) -> Option<f32> {
    let (lo, hi) = (view.0 + HSCROLL_EDGE, view.1 - HSCROLL_EDGE);
    let to = if item.0 < lo {
        (offset - (lo - item.0)).max(0.0)
    } else if item.1 > hi {
        (offset + (item.1 - hi)).min(max)
    } else {
        return None;
    };
    ((to - offset).abs() > 0.5).then_some(to)
}

/// Window background: indigo gradient, two slowly drifting aurora glows and a faint moving grid.
pub fn background(ui: &egui::Ui, rect: Rect) {
    let ctx = ui.ctx();
    let pal = pal(ctx);
    let p = ui.painter().clone();
    let (top, bottom) = backdrop_colors(pal.dark);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));

    let backdrop = prefs(ctx).backdrop;
    if backdrop == Backdrop::Plain {
        return;
    }
    let t = if backdrop == Backdrop::Still { 0.0 } else { time(ctx) as f32 };
    let tau = std::f32::consts::TAU;
    let (w, h) = (rect.width(), rect.height());
    let drift = |px: f32, py: f32| vec2((t * tau / px).sin(), (t * tau / py).cos()) * 40.0;
    let a1 = rect.min + vec2(0.2 * w, 0.15 * h) + drift(60.0, 47.0);
    let a2 = rect.min + vec2(0.85 * w, 0.9 * h) + drift(71.0, 53.0);
    let k = pal.glow;
    glow(&p, Rect::from_center_size(a1, Vec2::splat(2.0)), 0, alpha(pal.primary, (14.0 * k * 1.6) as u8), 220, 60, [0, 0]);
    glow(&p, Rect::from_center_size(a2, Vec2::splat(2.0)), 0, alpha(pal.secret, (12.0 * k * 1.6) as u8), 220, 60, [0, 0]);

    // Grid: 1px lines every 32px, every 4th a little brighter, drifting 4px/s.
    let step = 32.0;
    let off = (t * 4.0) % step;
    let line_col = |i: i32| grid_line(pal.dark, i % 4 == 0);
    let ppp = ctx.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp + 0.5 / ppp;
    let mut i = 0;
    let mut x = rect.left() - step + off;
    while x < rect.right() {
        let xs = snap(x);
        p.line_segment([pos2(xs, rect.top()), pos2(xs, rect.bottom())], Stroke::new(1.0 / ppp, line_col(i)));
        x += step;
        i += 1;
    }
    let mut j = 0;
    let mut y = rect.top() - step + off;
    while y < rect.bottom() {
        let ys = snap(y);
        p.line_segment([pos2(rect.left(), ys), pos2(rect.right(), ys)], Stroke::new(1.0 / ppp, line_col(j)));
        y += step;
        j += 1;
    }
    // Pixel-snapped motion at 4px/s only needs a few frames a second, and none when unfocused.
    if backdrop == Backdrop::Animated && !reduce_motion(ctx) && ctx.input(|i| i.focused) {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

/// Panel fill with the chosen glass amount (Settings → Appearance).
pub fn panel_fill_ctx(ctx: &egui::Context) -> Color32 {
    let p = pal(ctx);
    let glass = prefs(ctx).glass.clamp(0.0, 1.0);
    let a = (255.0 - glass * if p.dark { 60.0 } else { 40.0 }) as u8;
    alpha(p.bg1, a)
}

/// A glass card: translucent fill, hairline border, top highlight, soft elevation.
pub fn glass_card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let pal = pal(ui.ctx());
    let shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if pal.dark { 110 } else { 26 }) };
    let fill = if pal.dark { Color32::from_white_alpha(10) } else { Color32::from_white_alpha(200) };
    let r = egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, if pal.dark { Color32::from_white_alpha(20) } else { pal.hair }))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(16))
        .shadow(shadow)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    let top = r.response.rect;
    ui.painter().line_segment(
        [pos2(top.left() + 14.0, top.top() + 0.5), pos2(top.right() - 14.0, top.top() + 0.5)],
        Stroke::new(1.0, if pal.dark { Color32::from_white_alpha(28) } else { Color32::WHITE }),
    );
}

/// Every dialog of the app (#36): egui's `Modal` in the app's look, a raised card with a
/// strong hairline, the card radius, the panel padding and the card shadow over a dimmed
/// window.
pub fn dialog(ctx: &egui::Context, id: Id) -> egui::Modal {
    let pal = pal(ctx);
    let frame = egui::Frame::new()
        .fill(if pal.dark { pal.bg1 } else { pal.bg2 })
        .stroke(Stroke::new(1.0, pal.hair_strong))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(20))
        .shadow(Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if pal.dark { 110 } else { 26 }) });
    egui::Modal::new(id).frame(frame).backdrop_color(Color32::from_black_alpha(if pal.dark { 150 } else { 70 }))
}

/// A dialog's title: 18 points, strong.
pub fn dialog_title(ui: &mut egui::Ui, text: &str) {
    let pal = pal(ui.ctx());
    ui.label(RichText::new(text).size(18.0).strong().color(pal.strong));
}

// ------------------------------------------------------------------ accessibility

/// Width of the keyboard focus ring (#41).
pub const FOCUS_RING_W: f32 = 1.5;

/// A hand-drawn control's name, role and state for a screen reader, and a visible ring while
/// it has the keyboard focus (#41). Call it after painting the control, so the ring sits on
/// top. `selected` is the on / off state of a tab, chip or list row (None: it has none).
pub fn accessible(ui: &egui::Ui, resp: &Response, rect: Rect, radius: u8, role: egui::Role, label: &str, selected: Option<bool>) {
    let enabled = ui.is_enabled();
    // A tab or list row is "selected", a chip or switch is "on" (egui writes both as on / off).
    let picks = matches!(role, egui::Role::Tab | egui::Role::ListItem | egui::Role::ListBoxOption);
    resp.widget_info(|| match selected {
        Some(on) if !picks => egui::WidgetInfo::selected(role, enabled, on, label),
        _ => egui::WidgetInfo::labeled(role, enabled, label),
    });
    if let (true, Some(on)) = (picks, selected) {
        resp.ctx.accesskit_node_builder(resp.id, |n| n.set_selected(on));
    }
    focus_ring(ui.painter(), resp, rect, radius);
}

/// The 1.5-point primary ring of a control that has the keyboard focus (#41), drawn just
/// inside `rect` so no clip rect cuts it off.
pub fn focus_ring(p: &egui::Painter, resp: &Response, rect: Rect, radius: u8) {
    if shows_focus(resp) {
        let pal = pal(&resp.ctx);
        p.rect_stroke(rect, CornerRadius::same(radius), Stroke::new(FOCUS_RING_W, pal.primary), StrokeKind::Inside);
    }
}

/// Set once at start: check pictures (`--screenshot` with CLIPCRAFT_TAB) draw the ring of the
/// control that holds the focus although their window, never active, has no keyboard focus.
static FORCE_FOCUS_RING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Should the focus ring be drawn in a window that is not active? Only for a check picture
/// that pressed Tab: a normal run must not show a ring while the window is in the background.
pub fn forces_focus_ring(screenshot: bool, tab_var: Option<&std::ffi::OsStr>) -> bool {
    screenshot && tab_var.is_some()
}

/// Called once by the app at start, with what `forces_focus_ring` says.
pub fn set_force_focus_ring(on: bool) {
    FORCE_FOCUS_RING.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Does this control have the keyboard focus? (`has_focus` is false while the window is in
/// the background; check pictures, which never take the focus, show it with
/// `--screenshot` and CLIPCRAFT_TAB.)
pub fn shows_focus(resp: &Response) -> bool {
    let forced = FORCE_FOCUS_RING.load(std::sync::atomic::Ordering::Relaxed);
    resp.has_focus() || (forced && resp.ctx.memory(|m| m.has_focus(resp.id)))
}

/// `.named("Delete")` on a response: the name a screen reader says for a button that shows
/// only an icon (its tooltip says the same to the eye).
pub trait Named {
    fn named(self, label: &str) -> Self;
}

impl Named for Response {
    fn named(self, label: &str) -> Self {
        let enabled = self.enabled();
        self.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
        self
    }
}

// ------------------------------------------------------------------ fields

/// Height of every control you type in or pick from: the buttons and search fields are 32
/// points, and text fields, number fields and drop-downs match them (#41, from the #72 review).
pub const FIELD_H: f32 = 32.0;

/// A one-line text field 32 points high, its text centered, like the search fields.
pub fn field(edit: egui::TextEdit<'_>) -> egui::TextEdit<'_> {
    edit.margin(egui::Margin::symmetric(8, 6)).min_size(vec2(0.0, FIELD_H)).align(Align2::LEFT_CENTER)
}

/// egui's number fields and drop-downs drawn in `add` are 32 points high (they take their
/// height from `interact_size`, which stays 26 for checkboxes and the rest).
pub fn field_scope<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = FIELD_H;
        add(ui)
    })
    .inner
}

// ------------------------------------------------------------------ widgets

/// Primary call-to-action: cyan gradient, glow, a sheen sweep on hover and a press dip.
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> Response {
    let pal = pal(ui.ctx());
    tinted_button(ui, text, pal.primary, pal.primary_deep, pal.on_primary)
}

/// Gradient button in any color pair (violet for "Save to Secrets").
pub fn tinted_button(ui: &mut egui::Ui, text: &str, c0: Color32, c1: Color32, on: Color32) -> Response {
    tinted_icon(ui, None, text, c0, c1, on)
}

/// Gradient button with an optional line icon.
pub fn tinted_icon(ui: &mut egui::Ui, icon: Option<crate::icons::Icon>, text: &str, c0: Color32, c1: Color32, on: Color32) -> Response {
    let text = crate::i18n::t(text);
    let pal = pal(ui.ctx());
    let font = FontId::proportional(13.5);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), on);
    let icon_w = if icon.is_some() { 20.0 } else { 0.0 };
    let size = vec2(galley.size().x + 28.0 + icon_w, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let id = resp.id;
    let ctx = ui.ctx().clone();
    let hover = anim(&ctx, id.with("h"), resp.hovered(), 0.12);
    let press = resp.is_pointer_button_down_on();
    let dy = if press { 1.0 } else { -hover };
    let r = rect.translate(vec2(0.0, dy));
    let p = ui.painter();
    let glow_a = if press { 50.0 } else { 90.0 + 50.0 * hover };
    glow(p, r, 9, alpha(c0, (glow_a * pal.glow) as u8), 20, 0, [0, 4]);
    gradient_rrect(p, r, 9.0, c0, c1);
    // One sheen sweep each time the pointer arrives.
    let sweep = anim(&ctx, id.with("sheen"), resp.hovered(), 0.45);
    if sweep > 0.0 && sweep < 1.0 && resp.hovered() {
        let x = r.left() - 20.0 + (r.width() + 40.0) * sweep;
        let band = Rect::from_min_max(pos2(x - 10.0, r.top()), pos2(x + 10.0, r.bottom())).intersect(r);
        p.rect_filled(band, CornerRadius::same(4), Color32::from_white_alpha(40));
    }
    let left = r.center().x - (galley.size().x + icon_w) / 2.0;
    if let Some(ic) = icon {
        crate::icons::paint_at(p, ic, pos2(left + 7.0, r.center().y), 14.0, on);
    }
    p.galley(pos2(left + icon_w, r.center().y - galley.size().y / 2.0), galley, on);
    // The ring sits just outside the gradient, which is already the primary color.
    accessible(ui, &resp, rect.expand(2.0), 11, egui::Role::Button, text, None);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Transparent button with a hairline; `danger` paints it red.
pub fn ghost_button(ui: &mut egui::Ui, text: &str, danger: bool) -> Response {
    ghost_icon(ui, None, text, danger)
}

/// Transparent button with an optional line icon before the text (icon only when text is empty).
pub fn ghost_icon(ui: &mut egui::Ui, icon: Option<crate::icons::Icon>, text: &str, danger: bool) -> Response {
    let text = crate::i18n::t(text);
    let pal = pal(ui.ctx());
    let color = if danger { pal.danger } else { pal.text };
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let icon_w = if icon.is_some() { if text.is_empty() { 14.0 } else { 20.0 } } else { 0.0 };
    let size = vec2((galley.size().x + icon_w + 24.0).max(32.0), 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.10);
    let p = ui.painter();
    let fill = if danger { alpha(pal.danger, (28.0 * h) as u8) } else { lerp(Color32::TRANSPARENT, Color32::from_white_alpha(if pal.dark { 10 } else { 0 }), h) };
    let fill = if !pal.dark && !danger { lerp(Color32::TRANSPARENT, alpha(pal.primary, 18), h) } else { fill };
    p.rect_filled(rect, CornerRadius::same(9), fill);
    let border = if danger { pal.danger } else { lerp(pal.hair_strong, pal.weak, h) };
    // A keyboard-focused button (Enter or Space presses it) gets a clear ring.
    let border = if resp.has_focus() { pal.primary } else { border };
    p.rect_stroke(rect, CornerRadius::same(9), Stroke::new(if resp.has_focus() { 1.5 } else { 1.0 }, border), StrokeKind::Inside);
    let tc = if danger { pal.danger } else { lerp(pal.text, pal.strong, h) };
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(13.0), tc);
    let total = icon_w + galley.size().x;
    let left = rect.center().x - total / 2.0;
    if let Some(ic) = icon {
        crate::icons::paint_at(ui.painter(), ic, pos2(left + 7.0, rect.center().y), 14.0, tc);
    }
    ui.painter().galley(pos2(left + icon_w, rect.center().y - galley.size().y / 2.0), galley, tc);
    // (Its focus ring is the border above; an icon-only one is named with `.named`.)
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// How strongly a chosen chip is tinted in its color.
const CHIP_TINT: u8 = 36;

/// A chosen chip's text: its color, moved toward the strongest text just far enough to reach
/// 4.5:1 on its tint over any surface the chip can sit on (#41).
pub(crate) fn chip_text(color: Color32, pal: &Pal) -> Color32 {
    let (top, bottom) = backdrop_colors(pal.dark);
    let worst = |c: Color32| [pal.bg0, pal.bg1, pal.bg2, top, bottom].iter().map(|bg| contrast(c, over(alpha(color, CHIP_TINT), *bg))).fold(f64::MAX, f64::min);
    (0..=20).map(|i| lerp(color, pal.strong, i as f32 / 20.0)).find(|c| worst(*c) >= 4.5).unwrap_or(pal.strong)
}

/// Filter chip in its own color.
pub fn chip(ui: &mut egui::Ui, on: bool, text: &str, count: Option<usize>, color: Color32) -> Response {
    chip_icon(ui, on, None, text, count, color)
}

/// Filter chip with an optional line icon.
pub fn chip_icon(ui: &mut egui::Ui, on: bool, icon: Option<crate::icons::Icon>, text: &str, count: Option<usize>, color: Color32) -> Response {
    let text = crate::i18n::t(text);
    let pal = pal(ui.ctx());
    let label = match count {
        Some(n) => format!("{text}  {n}"),
        None => text.to_string(),
    };
    let galley = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.5), pal.text);
    let icon_w = if icon.is_some() { 17.0 } else { 0.0 };
    let size = vec2(galley.size().x + 18.0 + icon_w, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.10);
    let s = anim(ui.ctx(), resp.id.with("s"), on, 0.14);
    let press = resp.is_pointer_button_down_on();
    let r = if press { rect.shrink2(rect.size() * 0.02) } else { rect };
    let p = ui.painter();
    let hover_fill = if pal.dark { Color32::from_white_alpha(10) } else { Color32::from_black_alpha(8) };
    p.rect_filled(r, CornerRadius::same(13), lerp(lerp(Color32::TRANSPARENT, hover_fill, h), alpha(color, CHIP_TINT), s));
    p.rect_stroke(r, CornerRadius::same(13), Stroke::new(1.0, lerp(lerp(pal.hair_strong, pal.weak, h), alpha(color, 160), s)), StrokeKind::Inside);
    let tc = lerp(lerp(pal.text, pal.strong, h), chip_text(color, &pal), s);
    // Text, with the count a little weaker.
    let mut job = egui::text::LayoutJob::default();
    job.append(text, 0.0, egui::TextFormat { font_id: FontId::proportional(12.5), color: tc, ..Default::default() });
    if let Some(n) = count {
        job.append(&format!("  {n}"), 0.0, egui::TextFormat { font_id: FontId::proportional(12.0), color: lerp(pal.weak, tc, 0.4), ..Default::default() });
    }
    let g = ui.painter().layout_job(job);
    let left = r.center().x - (g.size().x + icon_w) / 2.0;
    if let Some(ic) = icon {
        crate::icons::paint_at(ui.painter(), ic, pos2(left + 6.5, r.center().y), 13.0, tc);
    }
    ui.painter().galley(pos2(left + icon_w, r.center().y - g.size().y / 2.0), g, tc);
    accessible(ui, &resp, rect, 13, egui::Role::Button, &label, Some(on));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Room left at the right of a scrolling form, so the (always faintly visible) scroll handle
/// never sits on the edges of its fields or card.
pub const SCROLL_HANDLE_ROOM: f32 = 8.0;

/// Paint one line of text no wider than `max_w`, cut with "…" by measured width.
/// Returns the rect it took (empty when there is no room at all).
pub fn text_elided(p: &egui::Painter, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, max_w: f32) -> Rect {
    if max_w < 8.0 {
        return Rect::from_min_size(pos, Vec2::ZERO);
    }
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w);
    let g = p.layout_job(job);
    let rect = anchor.anchor_size(pos, g.size());
    p.galley(rect.min, g, color);
    rect
}

/// A small keyboard key, like ⌘ or V.
pub fn keycap(ui: &mut egui::Ui, text: &str) {
    let pal = pal(ui.ctx());
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::monospace(11.0), pal.text);
    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 10.0, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(5), if pal.dark { Color32::from_white_alpha(6) } else { Color32::WHITE });
    ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, pal.hair), StrokeKind::Inside);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, pal.text);
}

/// Small colored dot followed by text (status bar counts).
pub fn dot_label(ui: &mut egui::Ui, color: Color32, number: usize, text: &str) {
    let pal = pal(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 3.0, color);
    ui.label(RichText::new(number.to_string()).size(11.5).color(pal.text));
    ui.label(RichText::new(crate::i18n::t(text)).size(11.5).color(pal.weak));
}

/// Kind badge: 24×24 rounded square tinted in the kind color with its glyph.
pub fn kind_badge(p: &egui::Painter, center: Pos2, icon: crate::icons::Icon, color: Color32) {
    let r = Rect::from_center_size(center, vec2(24.0, 24.0));
    p.rect_filled(r, CornerRadius::same(7), alpha(color, 28 + 10));
    crate::icons::paint_at(p, icon, center, 14.0, color);
}

/// A list item like the settings navigation: icon, text, tinted when active.
pub fn nav_item(ui: &mut egui::Ui, on: bool, icon: crate::icons::Icon, text: &str, icon_color: Color32) -> Response {
    let pal = pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0 * density(ui.ctx())), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.10);
    let p = ui.painter();
    if on {
        p.rect_filled(rect, CornerRadius::same(9), alpha(pal.primary, SELECTED_TINT));
        let bar = Rect::from_center_size(pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, 18.0));
        glow(p, bar, 2, alpha(pal.primary, (70.0 * pal.glow) as u8), 18, 1, [0, 0]);
        p.rect_filled(bar, CornerRadius::same(2), pal.primary);
    } else if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(9), list_hover_fill(&pal, h));
    }
    crate::icons::paint_at(p, icon, pos2(rect.left() + 18.0, rect.center().y), 14.0, icon_color);
    let col = if on { pal.strong } else { lerp(pal.text, pal.strong, h) };
    let clip = Rect::from_min_max(pos2(rect.left() + 32.0, rect.top()), pos2(rect.right() - 6.0, rect.bottom()));
    p.with_clip_rect(clip).text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(13.5), col);
    accessible(ui, &resp, rect, 9, egui::Role::ListItem, text, Some(on));
    ui.add_space(2.0);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ shortcut hints

/// A shortcut as shown on this computer: `sc("⌥⌘", "1")` → "⌥⌘1" on a Mac, "Ctrl+Alt+1" elsewhere.
/// Modifiers are given with the Mac symbols ⌃ ⌥ ⇧ ⌘.
pub fn sc(mods: &str, key: &str) -> String {
    if cfg!(target_os = "macos") {
        return format!("{mods}{key}");
    }
    let mut parts: Vec<&str> = Vec::new();
    if mods.contains('⌘') || mods.contains('⌃') {
        parts.push("Ctrl");
    }
    if mods.contains('⌥') {
        parts.push("Alt");
    }
    if mods.contains('⇧') {
        parts.push("Shift");
    }
    let key = match key {
        "⌫" => "Backspace",
        "⏎" => "Enter",
        other => other,
    };
    parts.push(key);
    parts.join("+")
}

/// Shortcut helpers chosen in Settings → Shortcuts: (badges on buttons, the shortcuts card).
pub fn hint_prefs(ctx: &egui::Context) -> (bool, bool) {
    ctx.data(|d| d.get_temp::<(bool, bool)>(Id::unique("hint-prefs"))).unwrap_or((true, true))
}

pub fn set_hint_prefs(ctx: &egui::Context, badges: bool, card: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("hint-prefs"), (badges, card)));
}

/// Is ⌘ (Ctrl elsewhere) held right now? Shortcut badges show while it is. Outside the Mac it
/// has to be held on its own: Ctrl is also half of Ctrl+C, Ctrl+V and every other shortcut there,
/// so pressing another key with it hides the badges until Ctrl is let go (#32).
pub fn command_held(ctx: &egui::Context) -> bool {
    hints_forced() || (ctx.input(|i| i.modifiers.command && !i.pointer.any_down()) && hold(ctx).active())
}

/// How long ⌘ (Ctrl) is held before the shortcuts strip shows.
pub const STRIP_DELAY: f64 = 0.6;

/// Holding ⌘ (Ctrl) to see the shortcuts: since when it is held, and whether another key or a
/// click came with it (then it was a shortcut such as Ctrl+C, not a request for help).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldToShow {
    since: Option<f64>,
    spoiled: bool,
}

impl HoldToShow {
    /// One frame: is the key `held`, did `other` input come with it this frame, and does that
    /// other input cancel the hold (`alone`, outside the Mac)?
    pub fn update(&mut self, held: bool, other: bool, alone: bool, now: f64) {
        if !held {
            *self = HoldToShow::default();
            return;
        }
        self.since.get_or_insert(now);
        if other && alone {
            self.spoiled = true;
        }
    }

    /// Held, and not as part of another shortcut.
    pub fn active(&self) -> bool {
        self.since.is_some() && !self.spoiled
    }

    /// Seconds left before the strip shows (zero: show it now), or `None` when it shouldn't.
    pub fn strip_in(&self, now: f64) -> Option<f64> {
        let since = self.since.filter(|_| !self.spoiled)?;
        Some((STRIP_DELAY - (now - since)).max(0.0))
    }
}

/// Did this frame bring a key, typed text, a copy / cut / paste or a click (anything
/// that makes a held ⌘ / Ctrl part of a shortcut)?
pub fn other_input(i: &egui::InputState) -> bool {
    i.pointer.any_pressed()
        || i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key { pressed: true, .. }
                    | egui::Event::Text(_)
                    | egui::Event::Copy
                    | egui::Event::Cut
                    | egui::Event::Paste(_)
            )
        })
}

/// Follow the ⌘ (Ctrl) key for this frame. Call once per frame, before anything takes the keys.
pub fn track_hold(ctx: &egui::Context) {
    let (held, other, now) = ctx.input(|i| (i.modifiers.command, other_input(i), i.time));
    let mut h = hold(ctx);
    h.update(held, other, !cfg!(target_os = "macos"), now);
    ctx.data_mut(|d| d.insert_temp(Id::unique("cmd-hold"), h));
}

/// The ⌘ (Ctrl) hold as followed by `track_hold`.
pub fn hold(ctx: &egui::Context) -> HoldToShow {
    ctx.data(|d| d.get_temp::<HoldToShow>(Id::unique("cmd-hold"))).unwrap_or_default()
}

/// CLIPCRAFT_SHOW_HINTS=1 shows the badges and strip without holding the key (for check pictures).
pub fn hints_forced() -> bool {
    static FORCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FORCE.get_or_init(|| std::env::var_os("CLIPCRAFT_SHOW_HINTS").is_some())
}

/// Is a dialog open over the window? Then the window's own badges stay hidden.
pub fn set_dialog_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("dialog-open"), open));
}

fn dialog_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::unique("dialog-open"))).unwrap_or(false)
}

/// Paint a small shortcut badge on the top-right corner of `rect` while ⌘ is held
/// (for things drawn in the window itself, like rows and tabs).
pub fn paint_hint(ctx: &egui::Context, rect: Rect, text: &str) {
    paint_hint_on(ctx, egui::Order::Background, rect, text);
}

/// The same, for a widget on a given layer: badges of the window sit just above its panels
/// (so a dialog covers them), badges inside a dialog or menu sit above that dialog.
pub fn paint_hint_on(ctx: &egui::Context, widget_order: egui::Order, rect: Rect, text: &str) {
    paint_badge(ctx, widget_order, rect, text, BadgeAt::TopRight);
}

fn paint_badge(ctx: &egui::Context, widget_order: egui::Order, rect: Rect, text: &str, place: BadgeAt) {
    if !hint_prefs(ctx).0 {
        return;
    }
    // Badges of the window don't show through a dialog that is open over it.
    if widget_order == egui::Order::Background && dialog_open(ctx) {
        return;
    }
    let a = anim(ctx, Id::unique("shortcut-hints"), command_held(ctx), 0.12);
    if a <= 0.02 || text.is_empty() {
        return;
    }
    let pal = pal(ctx);
    let layer = if widget_order == egui::Order::Background {
        egui::LayerId::new(egui::Order::Middle, Id::unique("shortcut-hint-layer"))
    } else {
        egui::LayerId::new(egui::Order::Tooltip, Id::unique("shortcut-hint-layer-top"))
    };
    let painter = ctx.layer_painter(layer);
    // Proportional letters: in the mono font "⌘O" reads as "⌘0" (#32).
    let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(11.0), pal.on_primary);
    let size = galley.size() + vec2(8.0, 4.0);
    let center = match place {
        BadgeAt::TopRight => pos2(rect.right() - size.x / 2.0 + 4.0, rect.top() - 2.0),
        BadgeAt::Left => pos2(rect.left() + size.x / 2.0, rect.center().y),
    };
    let r = place_badge(ctx, layer, Rect::from_center_size(center, size));
    painter.rect_filled(r.expand(1.0), CornerRadius::same(6), alpha(pal.bg0, (200.0 * a) as u8));
    painter.rect_filled(r, CornerRadius::same(5), alpha(pal.primary, (255.0 * a) as u8));
    painter.galley(r.center() - galley.size() / 2.0, galley, alpha(pal.on_primary, (255.0 * a) as u8));
}

/// Where a badge sits on the thing it labels.
#[derive(Clone, Copy)]
enum BadgeAt {
    /// Hanging off the top-right corner (buttons, fields, tabs).
    TopRight,
    /// Over the left edge, on the row number (list rows, whose right side holds text).
    Left,
}

/// Move a badge so it stays inside the window and clear of the badges already placed on its
/// layer this frame (#32: two badges used to sit on top of each other).
fn place_badge(ctx: &egui::Context, layer: egui::LayerId, r: Rect) -> Rect {
    let key = Id::unique("badges-placed").with(layer.order);
    let frame = ctx.cumulative_pass_nr();
    let mut placed = ctx
        .data(|d| d.get_temp::<(u64, Vec<Rect>)>(key))
        .filter(|(f, _)| *f == frame)
        .map(|(_, v)| v)
        .unwrap_or_default();
    let r = badge_spot(r, &placed, ctx.content_rect());
    placed.push(r);
    ctx.data_mut(|d| d.insert_temp(key, (frame, placed)));
    r
}

/// The first spot for badge `r` that is inside `screen` and overlaps none of `placed`: it moves
/// left past a badge in the way (or right, when there is no room on the left).
pub fn badge_spot(r: Rect, placed: &[Rect], screen: Rect) -> Rect {
    let keep_in = |r: Rect| {
        let dx = (screen.left() + 1.0 - r.left()).max(0.0) + (screen.right() - 1.0 - r.right()).min(0.0);
        let dy = (screen.top() + 1.0 - r.top()).max(0.0) + (screen.bottom() - 1.0 - r.bottom()).min(0.0);
        r.translate(vec2(dx, dy))
    };
    let free = |r: Rect| !placed.iter().any(|p| p.expand(1.0).intersects(r));
    let start = keep_in(r);
    // Step left past each badge in the way; if that runs out of window, step right instead.
    for dir in [-1.0_f32, 1.0] {
        let mut c = start;
        for _ in 0..=placed.len() {
            let Some(hit) = placed.iter().find(|p| p.expand(1.0).intersects(c)) else { break };
            let dx = if dir < 0.0 { hit.left() - 3.0 - c.right() } else { hit.right() + 3.0 - c.left() };
            c = c.translate(vec2(dx, 0.0));
        }
        if free(c) && screen.contains_rect(c) {
            return c;
        }
    }
    start
}

/// `.hint("⌘", "P")` on any widget response: shows its shortcut while ⌘ is held.
pub trait Hint {
    fn hint(self, mods: &str, key: &str) -> Self;
}

impl Hint for Response {
    fn hint(self, mods: &str, key: &str) -> Self {
        // Not for a widget scrolled or pushed out of view (its badge would float over other things).
        if self.interact_rect.is_positive() {
            paint_hint_on(&self.ctx, self.layer_id.order, self.rect, &sc(mods, key));
        }
        self
    }
}

/// A badge for a row of a scrolling list: over the row's left edge (where its number is), so it
/// never covers the title or the time on the right; only while the row is in view.
pub fn paint_hint_in(ui: &egui::Ui, rect: Rect, text: &str) {
    if ui.clip_rect().contains(rect.left_center()) {
        paint_badge(ui.ctx(), egui::Order::Background, rect, text, BadgeAt::Left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ctrl+C typed slowly: Ctrl down at 0.0, C at 0.1, Ctrl still held at 0.7 and 1.0.
    fn slow_copy(alone: bool) -> Vec<Option<f64>> {
        let mut h = HoldToShow::default();
        [(0.0, false), (0.1, true), (0.7, false), (1.0, false)]
            .into_iter()
            .map(|(now, other)| {
                h.update(true, other, alone, now);
                h.strip_in(now)
            })
            .collect()
    }

    #[test]
    fn holding_ctrl_through_a_copy_popped_the_strip_up() {
        // #32 reproduced with the rule the Mac keeps: the strip shows at 0.7 s, mid-Ctrl+C.
        assert_eq!(slow_copy(false).last(), Some(&Some(0.0)));
    }

    #[test]
    fn ctrl_must_be_held_alone_outside_the_mac() {
        assert!(slow_copy(true).iter().skip(1).all(|s| s.is_none()));
        // Let go and hold it alone: the strip comes after the usual wait.
        let mut h = HoldToShow::default();
        h.update(true, true, true, 0.0);
        assert!(!h.active());
        h.update(false, false, true, 0.2);
        h.update(true, false, true, 0.3);
        assert!(h.active());
        assert!(h.strip_in(0.5).is_some_and(|s| s > 0.0));
        assert_eq!(h.strip_in(0.9), Some(0.0));
    }

    #[test]
    fn copy_and_paste_count_as_other_keys() {
        let ctx = egui::Context::default();
        for e in [egui::Event::Copy, egui::Event::Paste("x".into()), egui::Event::Text("c".into())] {
            let mut other = false;
            let input = egui::RawInput { events: vec![e], ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| other = ui.input(other_input));
            out.textures_delta.clear();
            assert!(other);
        }
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| assert!(!ui.input(other_input)));
        out.textures_delta.clear();
    }

    #[test]
    fn badges_never_overlap_and_stay_in_the_window() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
        let badge = |x: f32| Rect::from_min_size(pos2(x, 10.0), vec2(30.0, 16.0));
        let mut placed = Vec::new();
        for x in [100.0, 105.0, 110.0, 2.0, 380.0, -5.0] {
            let r = badge_spot(badge(x), &placed, screen);
            assert!(screen.contains_rect(r), "{r:?} leaves the window");
            assert!(placed.iter().all(|p: &Rect| !p.intersects(r)), "{r:?} overlaps");
            placed.push(r);
        }
        // A badge with nothing in the way stays where it was.
        assert_eq!(badge_spot(badge(200.0), &[], screen), badge(200.0));
    }


    /// #53: the item badges (Secret, Pinned, Temporary, Hidden) reach 4.5:1 for their text in
    /// both themes, on every surface the preview can sit on.
    #[test]
    fn badge_text_reaches_four_and_a_half_to_one() {
        use crate::app::{PIN, PRIVATE, SECRET};
        for pal in [DARK, LIGHT] {
            let theme = if pal.dark { "dark" } else { "light" };
            for (name, col) in [("Secret", SECRET), ("Pinned", PIN), ("Temporary", PRIVATE)] {
                for bg in [pal.bg0, pal.bg1, pal.bg2] {
                    let fill = over(crate::views::badge_fill(col), bg);
                    let text = crate::views::badge_text(col, fill, &pal);
                    let r = contrast(text, fill);
                    assert!(r >= 4.5, "{theme}: {name} badge text is {r:.2}:1");
                }
            }
        }
        // As the review measured it: the plain violet on its own tint in light was below 4.5:1.
        let fill = over(crate::views::badge_fill(SECRET), LIGHT.bg1);
        assert!(contrast(SECRET, fill) < 4.5);
    }

    /// #52: the light grid is fainter than it was, and no louder than the dark one.
    #[test]
    fn light_grid_is_fainter() {
        assert!(grid_alpha(false, true) < 10 && grid_alpha(false, false) < 6);
        assert!(grid_alpha(false, true) <= grid_alpha(true, true));
        assert!(grid_alpha(false, false) <= grid_alpha(true, false));
    }

    #[test]
    fn reveal_offset_keeps_the_item_clear_of_the_edges() {
        let view = (0.0, 300.0);
        // Already clear: nothing to do.
        assert_eq!(reveal_offset(100.0, 500.0, view, (60.0, 120.0)), None);
        // Cut off on the right: scroll just far enough to clear the › button.
        assert_eq!(reveal_offset(0.0, 500.0, view, (230.0, 290.0)), Some(38.0));
        // Under the ‹ button: scroll back.
        assert_eq!(reveal_offset(200.0, 500.0, view, (10.0, 70.0)), Some(162.0));
        // Never past the ends of the row.
        assert_eq!(reveal_offset(20.0, 500.0, view, (-20.0, 40.0)), Some(0.0));
        assert_eq!(reveal_offset(480.0, 500.0, view, (290.0, 340.0)), Some(500.0));
        assert_eq!(reveal_offset(0.0, 500.0, view, (0.0, 40.0)), None);
    }

    /// From the #79 review: the ring is drawn without the window's focus only in a check
    /// picture that pressed Tab, never in a normal run that has CLIPCRAFT_TAB set.
    #[test]
    fn focus_ring_is_forced_only_for_check_pictures() {
        let three = std::ffi::OsStr::new("3");
        assert!(forces_focus_ring(true, Some(three)));
        assert!(!forces_focus_ring(false, Some(three)));
        assert!(!forces_focus_ring(true, None));
        assert!(!forces_focus_ring(false, None));
    }

    #[test]
    fn contrast_matches_known_values() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(hex(0x223052), hex(0x0B1020)) - 1.45).abs() < 0.01); // the old edge, from #24
    }

    /// #24: the edge of a control must reach 3:1 against every surface it sits on.
    #[test]
    fn control_edges_reach_three_to_one_in_both_themes() {
        for pal in [DARK, LIGHT] {
            let theme = if pal.dark { "dark" } else { "light" };
            for (bg_name, bg) in [("bg0", pal.bg0), ("bg1", pal.bg1), ("bg2", pal.bg2)] {
                for (edge_name, edge) in [("hair_strong", pal.hair_strong), ("weak (hover)", pal.weak)] {
                    let r = contrast(edge, bg);
                    assert!(r >= 3.0, "{theme}: {edge_name} on {bg_name} is {r:.2}:1");
                }
            }
            // The faint hairline is for dividers and stays quieter than control edges.
            assert!(contrast(pal.hair, pal.bg1) < contrast(pal.hair_strong, pal.bg1));
        }
    }

    /// #41: every text color reaches 4.5:1 on every surface text sits on, in both themes and
    /// with every accent: the panels, the window backdrop (top and bottom), a selected row and
    /// each kind of hovered row (History and Snippets rows, the lists in the side panels, the
    /// pop-up's menu, egui's own menus and drop-downs) on what it sits on. The review measured
    /// the light secondary text at 3.96 to 4.21:1 and the light amber, orange and green at 3.2
    /// to 3.8:1.
    #[test]
    fn text_colors_reach_four_and_a_half_to_one_in_both_themes() {
        let mut low = Vec::new();
        for dark in [true, false] {
            for accent in Accent::ALL {
                let pal = palette_for(dark, &Prefs { accent, ..Prefs::default() });
                let theme = if dark { "dark" } else { "light" };
                let (top, bottom) = backdrop_colors(dark);
                // A side panel (Settings, Secrets, Snippets folders): bg1, see-through by up to
                // the most glass Settings → Appearance allows (`panel_fill_ctx`).
                let glass_panel = alpha(pal.bg1, if dark { 255 - 60 } else { 255 - 40 });
                let panels = [("panel", pal.bg1), ("glass panel at top", over(glass_panel, top)), ("glass panel at bottom", over(glass_panel, bottom))];
                // The hover fills, from the same functions the drawing code uses.
                let list_hover = list_hover_fill(&pal, 1.0);
                let egui_hover = egui_hover_fill(&pal);
                let mut surfaces = vec![
                    ("bg0".to_string(), pal.bg0),
                    ("bg1".to_string(), pal.bg1),
                    ("bg2".to_string(), pal.bg2),
                    ("backdrop top".to_string(), top),
                    ("backdrop bottom".to_string(), bottom),
                    ("selected pop-up row".to_string(), over(alpha(pal.primary, 30), pal.bg1)),
                    // A hovered History or Snippets row is filled with bg2 (its glow is outside).
                    ("hovered History or Snippets row".to_string(), pal.bg2),
                    // The pop-up's "Open ClipCraft" and "Settings…" menu, on the pop-up's bg1.
                    ("hovered pop-up menu item".to_string(), over(alpha(pal.primary, 26), pal.bg1)),
                    // egui's own menus (window fill bg2) and drop-downs in a panel (bg1).
                    ("hovered egui item on bg1".to_string(), over(egui_hover, pal.bg1)),
                    ("hovered egui item on bg2".to_string(), over(egui_hover, pal.bg2)),
                ];
                // `nav_item` (Settings sections, Secrets) and the Snippets folders.
                for (panel_name, panel) in panels {
                    surfaces.push((format!("hovered list item on {panel_name}"), over(list_hover, panel)));
                    surfaces.push((format!("chosen list item on {panel_name}"), over(alpha(pal.primary, SELECTED_TINT), panel)));
                }
                // A selected History or Snippets row (#90): the list is see-through, so the row
                // can sit on any point of the backdrop, the gradient's top or bottom with or
                // without a grid line across it, or (while it fades from hovered to selected)
                // on the hovered row's bg2. Its fills as `selected_row_fills` gives them.
                let mut backdrop = Vec::new();
                for (end, c) in [("top", top), ("bottom", bottom)] {
                    backdrop.push((format!("backdrop {end}"), c));
                    for major in [false, true] {
                        let line = if major { "major grid line" } else { "grid line" };
                        backdrop.push((format!("{line} at backdrop {end}"), over(grid_line(dark, major), c)));
                    }
                    backdrop.push((format!("hovered row at backdrop {end}"), pal.bg2));
                }
                for (state, pressed) in [("selected", false), ("pressed selected", true)] {
                    let [base, tint] = selected_row_fills(&pal, 1.0, pressed);
                    for (under, c) in &backdrop {
                        surfaces.push((format!("{state} row on {under}"), over(tint, over(base, *c))));
                    }
                }
                let texts = [
                    ("strong", pal.strong),
                    ("text", pal.text),
                    ("weak", pal.weak),
                    ("primary", pal.primary),
                    ("secret text", pal.secret_text),
                    ("pinned", pal.pinned),
                    ("temporary", pal.temp),
                    ("danger", pal.danger),
                    ("success", pal.success),
                ];
                for (bg_name, bg) in &surfaces {
                    let bg = *bg;
                    for (name, col) in texts {
                        let r = contrast(col, bg);
                        if r < 4.5 {
                            low.push(format!("{theme} ({accent:?}): {name} text on {bg_name} is {r:.2}:1"));
                        }
                    }
                }
                // A chosen chip's text, in its own color on its own tint.
                for (name, col) in [("primary", pal.primary), ("pinned", pal.pinned), ("temporary", pal.temp), ("secret", pal.secret)] {
                    let text = chip_text(col, &pal);
                    for (bg_name, bg) in [("bg0", pal.bg0), ("bg1", pal.bg1), ("bg2", pal.bg2), ("backdrop top", top), ("backdrop bottom", bottom)] {
                        let r = contrast(text, over(alpha(col, CHIP_TINT), bg));
                        if r < 4.5 {
                            low.push(format!("{theme} ({accent:?}): chosen {name} chip text on {bg_name} is {r:.2}:1"));
                        }
                    }
                }
                // Text on a primary button.
                for c in [pal.primary, pal.primary_deep] {
                    let r = contrast(pal.on_primary, c);
                    if r < 4.5 {
                        low.push(format!("{theme} ({accent:?}): button text is {r:.2}:1"));
                    }
                }
            }
        }
        assert!(low.is_empty(), "{}", low.join("\n"));
        // As #90 measured a selected row before its opaque base: the light Rose accent's tint
        // straight over the backdrop's bottom, and deeper while pressed (alpha 22 + 18).
        let rose = palette_for(false, &Prefs { accent: Accent::Rose, ..Prefs::default() });
        let (_, light_bottom) = backdrop_colors(false);
        assert!(contrast(rose.weak, over(alpha(rose.primary, 22), light_bottom)) < 4.3);
        assert!(contrast(rose.weak, over(alpha(rose.primary, 40), rose.bg1)) < 4.5);
        // As the review measured it, before this change.
        assert!(contrast(hex(0x6B7892), LIGHT.bg0) < 4.0);
        assert!(contrast(hex(0xB97A00), LIGHT.bg2) < 3.6);
    }

    /// egui's own secondary text (notes under settings) uses the weak color.
    #[test]
    fn egui_weak_text_is_the_weak_color() {
        let ctx = egui::Context::default();
        crate::views::setup_style(&ctx);
        for (theme, pal) in [(egui::Theme::Dark, DARK), (egui::Theme::Light, LIGHT)] {
            assert_eq!(ctx.style_of(theme).visuals.weak_text_color(), pal.weak, "{theme:?}");
        }
    }

    /// egui's own checkboxes, radios, text fields and dropdowns take their edge from the style.
    #[test]
    fn egui_widgets_use_the_strong_edge() {
        let ctx = egui::Context::default();
        crate::views::setup_style(&ctx);
        for (theme, pal) in [(egui::Theme::Dark, DARK), (egui::Theme::Light, LIGHT)] {
            let w = ctx.style_of(theme).visuals.widgets.clone();
            for (state, stroke) in [("inactive", w.inactive.bg_stroke), ("hovered", w.hovered.bg_stroke), ("open", w.open.bg_stroke)] {
                for bg in [pal.bg0, pal.bg1, pal.bg2] {
                    let r = contrast(stroke.color, bg);
                    assert!(r >= 3.0 && stroke.width >= 1.0, "{theme:?} {state}: {r:.2}:1");
                }
            }
        }
    }
}

/// Headless checks of what a screen reader gets from the hand-drawn controls (#41): egui
/// builds the AccessKit tree eframe hands to VoiceOver (and the Windows and Linux readers)
/// once `enable_accesskit` is on.
#[cfg(test)]
pub(crate) mod a11y_check {
    use eframe::egui::{self, Color32, accesskit};

    /// One node of the tree, as a screen reader would read it.
    #[derive(Debug, Clone)]
    pub struct Node {
        pub role: accesskit::Role,
        pub label: Option<String>,
        pub selected: Option<bool>,
        pub toggled: Option<accesskit::Toggled>,
    }

    pub fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0))), events, ..Default::default() }
    }

    pub fn tab() -> egui::RawInput {
        input(vec![egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }])
    }

    /// A context with AccessKit on, as eframe makes it when a screen reader asks.
    pub fn context() -> egui::Context {
        let ctx = egui::Context::default();
        crate::views::setup_style(&ctx);
        ctx.enable_accesskit();
        ctx
    }

    /// Run one frame; returns the tree's nodes and whether a focus ring was painted.
    pub fn frame(ctx: &egui::Context, input: egui::RawInput, ui_fn: impl FnMut(&mut egui::Ui)) -> (Vec<Node>, bool) {
        let mut out = ctx.run_ui(input, ui_fn);
        out.textures_delta.clear(); // nothing is painted in a test
        let nodes = out
            .platform_output
            .accesskit_update
            .take()
            .map(|u| {
                u.nodes
                    .into_iter()
                    .map(|(_, n)| Node { role: n.role(), label: n.label().map(str::to_string), selected: n.is_selected(), toggled: n.toggled() })
                    .collect()
            })
            .unwrap_or_default();
        let ring = super::pal(ctx).primary;
        let rings = out.shapes.iter().any(|s| is_ring(&s.shape, ring));
        (nodes, rings)
    }

    fn is_ring(s: &egui::Shape, color: Color32) -> bool {
        match s {
            egui::Shape::Rect(r) => r.stroke.width == super::FOCUS_RING_W && r.stroke.color == color,
            egui::Shape::Circle(c) => c.stroke.width == super::FOCUS_RING_W && c.stroke.color == color,
            egui::Shape::Vec(v) => v.iter().any(|s| is_ring(s, color)),
            _ => false,
        }
    }

    /// The node named `label`; fails with the whole tree when there is none.
    pub fn named<'a>(nodes: &'a [Node], label: &str) -> &'a Node {
        nodes.iter().find(|n| n.label.as_deref() == Some(label)).unwrap_or_else(|| panic!("nothing is named {label:?} in {nodes:#?}"))
    }
}

#[cfg(test)]
mod a11y_tests {
    use super::a11y_check::{context, frame, input, named, tab};
    use eframe::egui::{self, accesskit::Role, accesskit::Toggled};

    /// #41 reproduced: before, a chip, a settings item or a ‹ › button painted on its own
    /// rectangle reached the tree as a nameless, roleless node (or not at all). Now each has
    /// its role, its name and its on / off or selected state.
    #[test]
    fn hand_drawn_controls_have_names_and_states() {
        let ctx = context();
        let draw = |ui: &mut egui::Ui| {
            let pal = super::pal(ui.ctx());
            ui.horizontal(|ui| {
                super::chip_icon(ui, true, None, "All", Some(12), pal.primary);
                super::chip_icon(ui, false, None, "Pinned", Some(2), pal.pinned);
            });
            super::nav_item(ui, true, crate::icons::Icon::Lock, "Bank card", pal.secret);
            super::nav_item(ui, false, crate::icons::Icon::Lock, "Wi-Fi", pal.secret);
            super::primary_button(ui, "Copy");
            super::ghost_button(ui, "Cancel", false);
            use super::Named as _;
            super::ghost_icon(ui, Some(crate::icons::Icon::Trash), "", true).named("Delete");
            // A row too long for its width gets the ‹ › buttons.
            ui.allocate_ui(egui::vec2(200.0, 40.0), |ui| {
                super::hscroll_row(ui, "test-chips", |ui| {
                    ui.horizontal(|ui| {
                        for i in 0..12 {
                            super::chip(ui, false, &format!("Chip {i}"), None, pal.primary);
                        }
                    })
                });
            });
        };
        frame(&ctx, input(vec![]), draw);
        let (nodes, _) = frame(&ctx, input(vec![]), draw);
        let all = named(&nodes, &format!("{}  12", crate::i18n::t("All")));
        assert_eq!((all.role, all.toggled), (Role::Button, Some(Toggled::True)));
        assert_eq!(named(&nodes, &format!("{}  2", crate::i18n::t("Pinned"))).toggled, Some(Toggled::False));
        let card = named(&nodes, "Bank card");
        assert_eq!((card.role, card.selected), (Role::ListItem, Some(true)));
        assert_eq!(named(&nodes, "Wi-Fi").selected, Some(false));
        assert_eq!(named(&nodes, crate::i18n::t("Copy")).role, Role::Button);
        assert_eq!(named(&nodes, crate::i18n::t("Cancel")).role, Role::Button);
        assert_eq!(named(&nodes, "Delete").role, Role::Button);
        assert_eq!(named(&nodes, crate::i18n::t("Scroll right")).role, Role::Button);
        // No clickable thing in the tree is left without a name.
        let nameless: Vec<_> = nodes.iter().filter(|n| matches!(n.role, Role::Button | Role::ListItem | Role::Tab) && n.label.is_none()).collect();
        assert!(nameless.is_empty(), "nameless controls: {nameless:#?}");
    }

    /// #41: Tab moves the focus through the controls in the order they are laid out, and the
    /// focused one shows the 1.5-point ring (nothing did before, so the focus was invisible).
    #[test]
    fn tab_focus_shows_a_ring_in_layout_order() {
        let ctx = context();
        let mut ids = Vec::new();
        let mut draw = |ui: &mut egui::Ui| {
            let pal = super::pal(ui.ctx());
            ids = vec![
                super::chip(ui, false, "Text", None, pal.primary).id,
                super::nav_item(ui, false, crate::icons::Icon::Gear, "General", pal.primary).id,
                super::primary_button(ui, "Copy").id,
            ];
        };
        let (_, ring) = frame(&ctx, input(vec![]), &mut draw);
        assert!(!ring, "no ring before anything has the focus");
        let mut order = Vec::new();
        for _ in 0..3 {
            frame(&ctx, tab(), &mut draw);
            let (_, ring) = frame(&ctx, input(vec![]), &mut draw);
            assert!(ring, "the focused control shows its ring");
            order.push(ctx.memory(|m| m.focused()).expect("Tab gave the focus to something"));
        }
        assert_eq!(order, ids, "Tab follows the layout");
    }

    /// From the #79 review: at 760 points wide, Tab onto a filter chip that the row cut off
    /// left it hidden. Now the row scrolls until the focused chip is whole and clear of the
    /// fade and the ‹ › buttons, and back again for Shift+Tab.
    #[test]
    fn tab_onto_a_hidden_chip_scrolls_it_into_view() {
        let ctx = context();
        // The chips' rects and the row's, as the last frame laid them out.
        let laid = std::cell::RefCell::new((Vec::<egui::Rect>::new(), egui::Rect::NOTHING));
        let draw = |ui: &mut egui::Ui| {
            let pal = super::pal(ui.ctx());
            let mut chips = Vec::new();
            let view = ui
                .allocate_ui(egui::vec2(300.0, 40.0), |ui| {
                    super::hscroll_row(ui, "test-reveal", |ui| {
                        ui.horizontal(|ui| {
                            for i in 0..10 {
                                chips.push(super::chip(ui, false, &format!("Chip {i}"), None, pal.primary).rect);
                            }
                        })
                    });
                    ui.min_rect()
                })
                .inner;
            *laid.borrow_mut() = (chips, view);
        };
        frame(&ctx, input(vec![]), &draw);
        let shift_tab = || {
            input(vec![egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::SHIFT }])
        };
        let check = |press: egui::RawInput, want: usize| {
            frame(&ctx, press, &draw);
            for _ in 0..3 {
                frame(&ctx, input(vec![]), &draw);
            }
            let (chips, view) = laid.borrow().clone();
            let r = chips[want];
            let edge = super::HSCROLL_EDGE;
            let at_start = chips[0].left() >= view.left() - 0.5;
            let at_end = chips[chips.len() - 1].right() <= view.right() + 0.5;
            let lo = if at_start { view.left() } else { view.left() + edge };
            let hi = if at_end { view.right() } else { view.right() - edge };
            assert!(r.left() >= lo - 0.5 && r.right() <= hi + 0.5, "chip {want} at {r:?} is not clear inside {lo}..{hi}");
        };
        for i in 0..10 {
            check(tab(), i);
        }
        // The › button comes after the chips, then the ‹ one; Shift+Tab walks back.
        frame(&ctx, shift_tab(), &draw);
        for i in (0..9).rev() {
            check(shift_tab(), i);
        }
    }
}
