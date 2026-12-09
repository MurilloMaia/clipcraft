//! One consistent set of line icons, drawn with the painter (crisp at any size, tinted in any
//! color). Settings → Appearance can switch to emoji glyphs instead.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, vec2};

/// Declares `Icon` and `Icon::ALL` from one list, so a new icon can't be left out of the checks
/// that go through every icon.
macro_rules! icon_set {
    ($($name:ident),* $(,)?) => {
        #[allow(dead_code, reason = "the full set, so new screens can use any of them")]
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Icon {
            $($name),*
        }

        impl Icon {
            /// Every icon (for checks), in the order declared.
            #[cfg(test)]
            pub const ALL: &'static [Icon] = &[$(Icon::$name),*];
        }
    };
}

icon_set! {
    Lock, Timer, Eye, Pin, Text, Image, Pencil, Trash, Expand, Sidebar, Gear, Popup, Menu,
    File, Ban, Keyboard, Shield, Sliders, Info, Sun, Moon, Auto, Search, Check, Close,
    Clipboard, Folder, Palette, Plus, Minus, Copy, History, Snippet, Key, Stack, Bookmark,
    Code, Warning,
    // The rest of the Slate set (docs/wireframes/png/00-design-system/00-04-icons.png).
    EyeOff, ChevronRight, ChevronLeft, ChevronDown, ChevronUp, Paste, More, Pause, Play,
    External, Window, Panel, Undo, Import, Export, Link, Funnel, Contrast, Rows, Menubar, Help,
    Wifi, Wrench, Indent, Dot, Square, App,
    // The neutral glyphs of the AI apps gallery (#370): a terminal, a code editor, a chat.
    Terminal, Editor, Chat,
}

impl Icon {
    /// The emoji used when Appearance → Icons is set to emoji.
    pub fn glyph(self) -> &'static str {
        match self {
            Icon::Lock => "🔒",
            Icon::Timer => "⏱",
            Icon::Eye => "👁",
            Icon::Pin => "📌",
            Icon::Text => "¶",
            Icon::Code => "{}",
            Icon::Image => "🖼",
            Icon::Pencil | Icon::Snippet => "✎",
            Icon::Trash => "🗑",
            Icon::Expand => "⤢",
            Icon::Sidebar => "◧",
            Icon::Gear => "⚙",
            Icon::Popup => "◳",
            Icon::Menu | Icon::Stack => "☰",
            Icon::File => "📄",
            Icon::Ban => "⊘",
            Icon::Keyboard => "⌨",
            Icon::Shield => "🛡",
            Icon::Sliders => "🔧",
            Icon::Info => "ℹ",
            Icon::Sun => "☀",
            Icon::Moon => "🌙",
            Icon::Auto => "◐",
            Icon::Search => "🔍",
            Icon::Check => "✔",
            Icon::Close => "✕",
            Icon::Clipboard => "📋",
            Icon::Folder => "📁",
            Icon::Palette => "🎨",
            Icon::Plus => "+",
            Icon::Minus => "−",
            Icon::Copy => "⧉",
            Icon::History => "🕘",
            Icon::Key => "🔑",
            Icon::Bookmark => "🔖",
            Icon::Warning => "⚠",
            Icon::EyeOff => "🙈",
            Icon::ChevronRight => "›",
            Icon::ChevronLeft => "‹",
            Icon::ChevronDown => "▾",
            Icon::ChevronUp => "▴",
            Icon::Paste => "📋",
            Icon::More => "⋯",
            Icon::Pause => "⏸",
            Icon::Play => "▶",
            Icon::External => "↗",
            Icon::Window => "🗔",
            Icon::Panel => "◨",
            Icon::Undo => "↩",
            Icon::Import => "📥",
            Icon::Export => "📤",
            Icon::Link => "🔗",
            Icon::Funnel => "🔻",
            Icon::Contrast => "◑",
            Icon::Rows => "▤",
            Icon::Menubar => "▔",
            Icon::Help => "❓",
            Icon::Wifi => "📶",
            Icon::Wrench => "🔧",
            Icon::Indent => "⇥",
            Icon::Dot => "•",
            Icon::Square => "□",
            Icon::App => "🖥",
            Icon::Terminal => ">_",
            Icon::Editor => "▤",
            Icon::Chat => "◧",
        }
    }
}

/// Emoji instead of drawn icons (Settings → Appearance).
pub fn use_emoji(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("icons-emoji")))
        .unwrap_or(false)
}

pub fn set_use_emoji(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("icons-emoji"), on));
}

/// Draw `icon` filling `rect` (square works best) in `color`.
pub fn paint(p: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
    if use_emoji(p.ctx()) {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon.glyph(),
            FontId::proportional(rect.height() * 0.9),
            color,
        );
        return;
    }
    // Icons are designed on a 16×16 grid.
    let s = rect.width().min(rect.height()) / 16.0;
    let o = rect.center() - vec2(8.0, 8.0) * s;
    let at = |x: f32, y: f32| -> Pos2 { o + vec2(x, y) * s };
    // STROKE_ICON (spec §2.1).
    let w = (1.5 * s).max(1.0);
    let st = Stroke::new(w, color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|(x, y)| at(*x, *y)).collect(),
            st,
        ));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(Shape::closed_line(
            pts.iter().map(|(x, y)| at(*x, *y)).collect(),
            st,
        ));
    };
    let circle = |x: f32, y: f32, r: f32| {
        p.circle_stroke(at(x, y), r * s, st);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(at(x, y), r * s, color);
    };
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32| {
        let n = 18;
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                at(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        p.add(Shape::line(pts, st));
    };
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        p.rect_stroke(
            Rect::from_min_max(at(x0, y0), at(x1, y1)),
            egui::CornerRadius::same((r * s).round() as u8),
            st,
            egui::StrokeKind::Middle,
        );
    };
    match icon {
        Icon::Lock => {
            rrect(3.5, 7.0, 12.5, 14.0, 1.5);
            arc(8.0, 7.0, 2.8, 180.0, 360.0);
            dot(8.0, 10.5, 0.9);
        }
        Icon::Timer => {
            circle(8.0, 9.0, 5.3);
            line(&[(8.0, 9.0), (8.0, 5.8)]);
            line(&[(8.0, 9.0), (10.2, 10.3)]);
            line(&[(6.3, 2.2), (9.7, 2.2)]);
        }
        Icon::Eye => {
            let top: Vec<(f32, f32)> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    (1.8 + 12.4 * t, 8.0 - 4.2 * (std::f32::consts::PI * t).sin())
                })
                .collect();
            let bottom: Vec<(f32, f32)> = top.iter().rev().map(|(x, y)| (*x, 16.0 - *y)).collect();
            let mut all = top;
            all.extend(bottom);
            closed(&all);
            circle(8.0, 8.0, 2.0);
        }
        Icon::Pin => {
            line(&[(5.0, 2.5), (11.0, 2.5)]);
            closed(&[
                (6.3, 2.5),
                (9.7, 2.5),
                (10.3, 7.0),
                (12.0, 9.0),
                (4.0, 9.0),
                (5.7, 7.0),
            ]);
            line(&[(8.0, 9.0), (8.0, 14.5)]);
        }
        Icon::Text => {
            line(&[(3.0, 4.0), (13.0, 4.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
            line(&[(3.0, 12.0), (9.5, 12.0)]);
        }
        Icon::Code => {
            // Curly braces (the Snippets tab already uses the </> shape).
            line(&[
                (6.5, 3.0),
                (5.2, 3.6),
                (5.2, 6.8),
                (3.6, 8.0),
                (5.2, 9.2),
                (5.2, 12.4),
                (6.5, 13.0),
            ]);
            line(&[
                (9.5, 3.0),
                (10.8, 3.6),
                (10.8, 6.8),
                (12.4, 8.0),
                (10.8, 9.2),
                (10.8, 12.4),
                (9.5, 13.0),
            ]);
        }
        Icon::Image => {
            rrect(2.0, 3.0, 14.0, 13.0, 1.5);
            line(&[
                (3.0, 12.0),
                (6.5, 8.0),
                (9.0, 10.5),
                (10.8, 8.8),
                (13.0, 11.5),
            ]);
            dot(10.8, 5.8, 1.1);
        }
        Icon::Pencil => {
            closed(&[
                (3.0, 13.0),
                (3.6, 10.2),
                (10.8, 3.0),
                (13.0, 5.2),
                (5.8, 12.4),
            ]);
            line(&[(9.4, 4.4), (11.6, 6.6)]);
        }
        Icon::Trash => {
            line(&[(2.8, 4.2), (13.2, 4.2)]);
            line(&[(6.2, 4.2), (6.5, 2.4), (9.5, 2.4), (9.8, 4.2)]);
            closed(&[(4.2, 4.2), (5.0, 14.0), (11.0, 14.0), (11.8, 4.2)]);
            line(&[(6.8, 6.8), (7.0, 11.6)]);
            line(&[(9.2, 6.8), (9.0, 11.6)]);
        }
        Icon::Expand => {
            line(&[(9.5, 2.5), (13.5, 2.5), (13.5, 6.5)]);
            line(&[(13.5, 2.5), (9.0, 7.0)]);
            line(&[(6.5, 13.5), (2.5, 13.5), (2.5, 9.5)]);
            line(&[(2.5, 13.5), (7.0, 9.0)]);
        }
        Icon::Sidebar => {
            rrect(2.0, 3.0, 14.0, 13.0, 1.5);
            line(&[(6.5, 3.0), (6.5, 13.0)]);
            line(&[(3.6, 5.6), (5.0, 5.6)]);
            line(&[(3.6, 7.6), (5.0, 7.6)]);
        }
        Icon::Gear => {
            circle(8.0, 8.0, 2.2);
            circle(8.0, 8.0, 4.6);
            for k in 0..8 {
                let a = (k as f32 * 45.0).to_radians();
                line(&[
                    (8.0 + 4.6 * a.cos(), 8.0 + 4.6 * a.sin()),
                    (8.0 + 6.6 * a.cos(), 8.0 + 6.6 * a.sin()),
                ]);
            }
        }
        Icon::Popup => {
            rrect(2.0, 2.5, 14.0, 13.5, 1.5);
            line(&[(4.5, 5.5), (11.5, 5.5)]);
            line(&[(4.5, 8.0), (11.5, 8.0)]);
            line(&[(4.5, 10.5), (9.0, 10.5)]);
        }
        Icon::Menu => {
            line(&[(2.5, 4.0), (13.5, 4.0)]);
            line(&[(2.5, 8.0), (13.5, 8.0)]);
            line(&[(2.5, 12.0), (13.5, 12.0)]);
        }
        Icon::File => {
            closed(&[
                (3.5, 1.8),
                (9.8, 1.8),
                (12.5, 4.5),
                (12.5, 14.2),
                (3.5, 14.2),
            ]);
            line(&[(9.8, 1.8), (9.8, 4.5), (12.5, 4.5)]);
            line(&[(5.6, 8.0), (10.4, 8.0)]);
            line(&[(5.6, 10.8), (10.4, 10.8)]);
        }
        Icon::Ban => {
            circle(8.0, 8.0, 5.8);
            line(&[(3.9, 12.1), (12.1, 3.9)]);
        }
        Icon::Keyboard => {
            rrect(1.5, 4.0, 14.5, 12.5, 1.5);
            for x in [4.0, 6.7, 9.3, 12.0] {
                dot(x, 6.7, 0.75);
            }
            for x in [5.3, 8.0, 10.7] {
                dot(x, 8.6, 0.75);
            }
            line(&[(5.0, 10.6), (11.0, 10.6)]);
        }
        Icon::Shield => {
            closed(&[
                (8.0, 1.8),
                (13.2, 3.8),
                (12.6, 9.0),
                (8.0, 14.4),
                (3.4, 9.0),
                (2.8, 3.8),
            ]);
            line(&[(5.6, 8.0), (7.4, 9.8), (10.6, 6.2)]);
        }
        Icon::Sliders => {
            line(&[(2.5, 4.0), (13.5, 4.0)]);
            line(&[(2.5, 8.0), (13.5, 8.0)]);
            line(&[(2.5, 12.0), (13.5, 12.0)]);
            dot(5.5, 4.0, 1.6);
            dot(10.5, 8.0, 1.6);
            dot(7.0, 12.0, 1.6);
        }
        Icon::Info => {
            circle(8.0, 8.0, 6.0);
            dot(8.0, 5.0, 0.9);
            line(&[(8.0, 7.3), (8.0, 11.4)]);
        }
        Icon::Sun => {
            circle(8.0, 8.0, 2.8);
            for k in 0..8 {
                let a = (k as f32 * 45.0).to_radians();
                line(&[
                    (8.0 + 4.6 * a.cos(), 8.0 + 4.6 * a.sin()),
                    (8.0 + 6.2 * a.cos(), 8.0 + 6.2 * a.sin()),
                ]);
            }
        }
        Icon::Moon => {
            arc(8.0, 8.0, 5.6, 60.0, 330.0);
            arc(10.4, 6.2, 4.2, 95.0, 300.0);
        }
        Icon::Auto => {
            circle(8.0, 8.0, 5.6);
            // Left half filled.
            let mut pts = vec![at(8.0, 2.4)];
            for i in 0..=16 {
                let a = (90.0 + 180.0 * i as f32 / 16.0).to_radians();
                pts.push(at(8.0 + 5.6 * a.cos(), 8.0 - 5.6 * a.sin()));
            }
            let pts: Vec<Pos2> = pts.into_iter().rev().collect();
            p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Search => {
            circle(7.0, 7.0, 4.3);
            line(&[(10.2, 10.2), (13.8, 13.8)]);
        }
        Icon::Check => line(&[(3.0, 8.4), (6.6, 12.0), (13.2, 4.2)]),
        Icon::Close => {
            line(&[(3.8, 3.8), (12.2, 12.2)]);
            line(&[(12.2, 3.8), (3.8, 12.2)]);
        }
        Icon::Clipboard | Icon::App => {
            rrect(3.0, 3.0, 13.0, 14.5, 1.5);
            rrect(5.8, 1.5, 10.2, 4.3, 1.0);
            line(&[(5.5, 8.0), (10.5, 8.0)]);
            line(&[(5.5, 10.8), (9.0, 10.8)]);
        }
        Icon::Folder => closed(&[
            (1.8, 4.0),
            (6.2, 4.0),
            (7.6, 5.6),
            (14.2, 5.6),
            (14.2, 13.2),
            (1.8, 13.2),
        ]),
        Icon::Palette => {
            circle(8.0, 8.0, 6.0);
            dot(5.3, 6.2, 1.1);
            dot(8.3, 4.6, 1.1);
            dot(10.9, 6.6, 1.1);
            dot(9.6, 10.6, 1.4);
        }
        Icon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        Icon::Minus => line(&[(3.0, 8.0), (13.0, 8.0)]),
        Icon::Copy => {
            rrect(5.5, 5.5, 14.0, 14.0, 1.5);
            line(&[
                (10.5, 5.5),
                (10.5, 2.0),
                (2.0, 2.0),
                (2.0, 10.5),
                (5.5, 10.5),
            ]);
        }
        Icon::History => {
            arc(8.0, 8.0, 5.8, 200.0, 520.0);
            line(&[(1.6, 6.0), (2.6, 8.4), (4.8, 7.2)]);
            line(&[(8.0, 4.8), (8.0, 8.2), (10.4, 9.6)]);
        }
        Icon::Snippet => {
            line(&[(5.5, 3.0), (2.0, 8.0), (5.5, 13.0)]);
            line(&[(10.5, 3.0), (14.0, 8.0), (10.5, 13.0)]);
            line(&[(9.2, 3.5), (6.8, 12.5)]);
        }
        Icon::Key => {
            circle(4.8, 8.0, 2.8);
            line(&[(7.6, 8.0), (14.0, 8.0)]);
            line(&[(11.4, 8.0), (11.4, 10.6)]);
            line(&[(13.4, 8.0), (13.4, 10.0)]);
        }
        Icon::Bookmark => closed(&[
            (4.0, 2.0),
            (12.0, 2.0),
            (12.0, 14.0),
            (8.0, 10.6),
            (4.0, 14.0),
        ]),
        Icon::Warning => {
            closed(&[(8.0, 1.8), (14.6, 13.6), (1.4, 13.6)]);
            line(&[(8.0, 6.0), (8.0, 9.6)]);
            dot(8.0, 11.7, 0.9);
        }
        Icon::Stack => {
            closed(&[(8.0, 2.2), (14.0, 5.2), (8.0, 8.2), (2.0, 5.2)]);
            line(&[(2.0, 8.2), (8.0, 11.2), (14.0, 8.2)]);
            line(&[(2.0, 11.2), (8.0, 14.2), (14.0, 11.2)]);
        }
        Icon::EyeOff => {
            let top: Vec<(f32, f32)> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    (1.8 + 12.4 * t, 8.0 - 4.2 * (std::f32::consts::PI * t).sin())
                })
                .collect();
            let bottom: Vec<(f32, f32)> = top.iter().rev().map(|(x, y)| (*x, 16.0 - *y)).collect();
            let mut all = top;
            all.extend(bottom);
            closed(&all);
            circle(8.0, 8.0, 2.0);
            line(&[(2.5, 2.5), (13.5, 13.5)]);
        }
        Icon::ChevronRight => line(&[(6.0, 3.5), (10.5, 8.0), (6.0, 12.5)]),
        Icon::ChevronLeft => line(&[(10.0, 3.5), (5.5, 8.0), (10.0, 12.5)]),
        Icon::ChevronDown => line(&[(3.5, 6.0), (8.0, 10.5), (12.5, 6.0)]),
        Icon::ChevronUp => line(&[(3.5, 10.0), (8.0, 5.5), (12.5, 10.0)]),
        Icon::Paste => {
            rrect(3.0, 3.0, 13.0, 14.5, 1.5);
            rrect(5.8, 1.5, 10.2, 4.3, 1.0);
        }
        Icon::More => {
            for x in [3.8, 8.0, 12.2] {
                dot(x, 8.0, 1.15);
            }
        }
        Icon::Pause => {
            line(&[(5.8, 3.5), (5.8, 12.5)]);
            line(&[(10.2, 3.5), (10.2, 12.5)]);
        }
        Icon::Play => closed(&[(5.0, 3.2), (12.8, 8.0), (5.0, 12.8)]),
        Icon::External => {
            line(&[
                (7.0, 3.0),
                (3.0, 3.0),
                (3.0, 13.0),
                (13.0, 13.0),
                (13.0, 9.0),
            ]);
            line(&[(9.0, 3.0), (13.0, 3.0), (13.0, 7.0)]);
            line(&[(13.0, 3.0), (7.5, 8.5)]);
        }
        Icon::Window => {
            rrect(2.0, 3.0, 14.0, 13.0, 1.5);
            line(&[(2.0, 6.0), (14.0, 6.0)]);
        }
        // The AI apps' neutral glyphs (#370), on the same 16 x 16 grid.
        Icon::Terminal => {
            rrect(2.0, 3.0, 14.0, 13.0, 1.5);
            line(&[(4.5, 6.2), (7.0, 8.0), (4.5, 9.8)]);
            line(&[(8.5, 10.0), (11.5, 10.0)]);
        }
        Icon::Editor => {
            rrect(2.0, 3.0, 14.0, 13.0, 1.5);
            line(&[(5.8, 3.0), (5.8, 13.0)]);
            line(&[(7.8, 6.0), (12.0, 6.0)]);
            line(&[(7.8, 8.2), (10.5, 8.2)]);
            line(&[(7.8, 10.4), (11.5, 10.4)]);
        }
        Icon::Chat => {
            rrect(2.0, 2.5, 14.0, 11.0, 2.5);
            line(&[(5.0, 11.0), (5.0, 13.8), (8.0, 11.0)]);
            line(&[(5.0, 5.6), (11.0, 5.6)]);
            line(&[(5.0, 8.0), (9.0, 8.0)]);
        }
        Icon::Panel => {
            rrect(2.0, 3.0, 14.0, 13.0, 1.5);
            line(&[(9.5, 3.0), (9.5, 13.0)]);
        }
        Icon::Undo => {
            line(&[(5.6, 3.4), (3.0, 6.0), (5.6, 8.6)]);
            line(&[(3.0, 6.0), (9.5, 6.0)]);
            arc(9.5, 9.5, 3.5, -90.0, 90.0);
            line(&[(9.5, 13.0), (6.0, 13.0)]);
        }
        Icon::Import => {
            line(&[(8.0, 2.5), (8.0, 10.5)]);
            line(&[(4.5, 7.0), (8.0, 10.5), (11.5, 7.0)]);
            line(&[(3.0, 13.5), (13.0, 13.5)]);
        }
        Icon::Export => {
            line(&[(8.0, 11.0), (8.0, 3.0)]);
            line(&[(4.5, 6.5), (8.0, 3.0), (11.5, 6.5)]);
            line(&[(3.0, 13.5), (13.0, 13.5)]);
        }
        Icon::Link => {
            // Two links of a chain at 45 degrees, overlapping in the middle.
            let d = std::f32::consts::FRAC_1_SQRT_2;
            for (cx, cy) in [(5.9, 10.1), (10.1, 5.9)] {
                let (h, r) = (1.9, 2.3);
                let mut pts = Vec::new();
                for (end, a0) in [(1.0_f32, -90.0_f32), (-1.0, 90.0)] {
                    let (ex, ey) = (cx + d * h * end, cy - d * h * end);
                    for k in 0..=9 {
                        let a = (a0 + 180.0 * k as f32 / 9.0 - 45.0).to_radians();
                        pts.push((ex + r * a.cos(), ey + r * a.sin()));
                    }
                }
                closed(&pts);
            }
        }
        Icon::Funnel => closed(&[
            (2.5, 3.0),
            (13.5, 3.0),
            (9.3, 8.4),
            (9.3, 13.2),
            (6.7, 11.9),
            (6.7, 8.4),
        ]),
        Icon::Contrast => {
            circle(8.0, 8.0, 5.8);
            // Right half filled.
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = (-90.0 + 180.0 * i as f32 / 16.0).to_radians();
                    at(8.0 + 5.8 * a.cos(), 8.0 + 5.8 * a.sin())
                })
                .collect();
            p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Rows => {
            rrect(2.5, 3.0, 13.5, 7.2, 1.0);
            rrect(2.5, 8.8, 13.5, 13.0, 1.0);
        }
        Icon::Menubar => {
            rrect(2.0, 3.0, 14.0, 13.0, 1.5);
            p.rect_filled(
                Rect::from_min_max(at(2.0, 3.0), at(14.0, 6.0)),
                egui::CornerRadius::same((1.5 * s).round() as u8),
                color,
            );
        }
        Icon::Help => {
            circle(8.0, 8.0, 6.0);
            arc(8.0, 6.4, 2.1, 180.0, 400.0);
            line(&[(9.6, 7.75), (8.0, 8.9), (8.0, 9.8)]);
            dot(8.0, 11.8, 0.9);
        }
        Icon::Wifi => {
            for r in [3.0, 6.0, 9.0] {
                arc(8.0, 13.0, r, 225.0, 315.0);
            }
            dot(8.0, 12.6, 1.1);
        }
        Icon::Wrench => {
            arc(10.6, 5.4, 3.3, 95.0, 345.0);
            line(&[(2.6, 12.0), (7.7, 6.9)]);
            line(&[(4.0, 13.4), (9.1, 8.3)]);
            line(&[(2.6, 12.0), (4.0, 13.4)]);
        }
        Icon::Indent => {
            line(&[(2.5, 3.5), (13.5, 3.5)]);
            line(&[(7.5, 8.0), (13.5, 8.0)]);
            line(&[(2.5, 12.5), (13.5, 12.5)]);
            line(&[(2.5, 6.0), (5.0, 8.0), (2.5, 10.0)]);
        }
        Icon::Dot => circle(8.0, 8.0, 2.4),
        Icon::Square => rrect(3.5, 3.5, 12.5, 12.5, 1.0),
    }
}

/// Draw an icon at `center` with side `size`.
pub fn paint_at(p: &egui::Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    paint(
        p,
        icon,
        Rect::from_center_size(center, vec2(size, size)),
        color,
    );
}

/// An icon as a widget (for horizontal layouts).
pub fn show(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    paint(ui.painter(), icon, rect, color);
    resp
}

#[cfg(test)]
mod tests {
    use super::Icon;

    /// `ALL` comes from the same list as the enum: every icon, once, in order.
    #[test]
    fn all_lists_every_icon_once() {
        for (i, icon) in Icon::ALL.iter().enumerate() {
            assert_eq!(*icon as usize, i, "{icon:?}");
        }
        assert_eq!(
            Icon::ALL.last().map(|i| *i as usize + 1),
            Some(Icon::ALL.len())
        );
        assert!(Icon::ALL.iter().all(|i| !i.glyph().is_empty()));
    }

    /// The Slate set of `00-04-icons.png` is all here (by its names in the frame).
    #[test]
    fn the_slate_icon_set_is_complete() {
        use Icon::*;
        let frame = [
            History,
            Snippet,
            Lock,
            Sliders,
            Search,
            Pin,
            Trash,
            Eye,
            EyeOff,
            Plus,
            Minus,
            Close,
            Check,
            ChevronRight,
            ChevronLeft,
            ChevronDown,
            ChevronUp,
            Folder,
            Image,
            Text,
            Code,
            Timer,
            Copy,
            Paste,
            More,
            Info,
            Warning,
            Pause,
            Play,
            External,
            Keyboard,
            Window,
            Panel,
            Undo,
            Palette,
            Shield,
            Ban,
            Menu,
            File,
            Popup,
            Import,
            Export,
            Pencil,
            Sun,
            Moon,
            Square,
            Gear,
            Bookmark,
            Stack,
            Wifi,
            App,
            Help,
            Link,
            Wrench,
            Menubar,
            Funnel,
            Contrast,
            Indent,
            Rows,
            Dot,
        ];
        assert_eq!(frame.len(), 60, "the frame's six rows of ten");
        for icon in frame {
            assert!(Icon::ALL.contains(&icon));
        }
    }

    /// Every icon draws as lines (shapes, never a text glyph that could fall back to an emoji or
    /// a box), inside its square, at 16 and 24 points; and in Icons → Emoji mode its glyph is in
    /// a font the app installs, so it never shows as an empty box.
    #[test]
    fn every_icon_renders_as_lines_and_its_emoji_is_covered() {
        use eframe::egui::{
            self, Shape,
            epaint::text::{Fonts, TextOptions},
        };
        fn flatten(s: &Shape, out: &mut Vec<Shape>) {
            match s {
                Shape::Vec(v) => v.iter().for_each(|s| flatten(s, out)),
                other => out.push(other.clone()),
            }
        }
        let ctx = egui::Context::default();
        for size in [16.0, 24.0] {
            for icon in Icon::ALL {
                let rect =
                    egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(size, size));
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    super::paint(ui.painter(), *icon, rect, egui::Color32::WHITE);
                });
                out.textures_delta.clear();
                let mut shapes = Vec::new();
                out.shapes
                    .iter()
                    .for_each(|c| flatten(&c.shape, &mut shapes));
                assert!(!shapes.is_empty(), "{icon:?} draws nothing");
                assert!(
                    !shapes.iter().any(|s| matches!(s, Shape::Text(_))),
                    "{icon:?} draws text"
                );
                let bounds = shapes
                    .iter()
                    .map(eframe::egui::Shape::visual_bounding_rect)
                    .fold(egui::Rect::NOTHING, eframe::egui::Rect::union);
                assert!(
                    rect.expand(1.5).contains_rect(bounds),
                    "{icon:?} at {size} leaves its square: {bounds:?}"
                );
            }
        }
        let mut fonts = Fonts::new(TextOptions::default(), crate::fonts::definitions(true));
        for icon in Icon::ALL {
            for c in icon.glyph().chars() {
                assert!(
                    fonts.has_glyph(&egui::FontId::proportional(13.0), c),
                    "{icon:?}: no font has U+{:04X} {c}",
                    c as u32
                );
            }
        }
        // Emoji mode draws the glyph as text instead.
        super::set_use_emoji(&ctx, true);
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(16.0, 16.0));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            super::paint(ui.painter(), Icon::Pause, rect, egui::Color32::WHITE);
        });
        out.textures_delta.clear();
        assert!(out.shapes.iter().any(|c| matches!(c.shape, Shape::Text(_))));
    }
}
