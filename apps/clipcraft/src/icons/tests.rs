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
            let rect = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(size, size));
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
