use eframe::egui::{self, Color32, accesskit};

/// One node of the tree, as a screen reader would read it.
#[derive(Debug, Clone)]
pub struct Node {
    pub role: accesskit::Role,
    pub label: Option<String>,
    pub selected: Option<bool>,
    pub toggled: Option<accesskit::Toggled>,
    pub expanded: Option<bool>,
}

pub fn input(events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 600.0),
        )),
        events,
        ..Default::default()
    }
}

pub fn tab() -> egui::RawInput {
    input(vec![egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }])
}

/// A context with AccessKit on, as eframe makes it when a screen reader asks.
pub fn context() -> egui::Context {
    let ctx = egui::Context::default();
    super::super::apply_style(&ctx);
    ctx.enable_accesskit();
    ctx
}

/// Run one frame; returns the tree's nodes and whether a focus ring was painted.
pub fn frame(
    ctx: &egui::Context,
    input: egui::RawInput,
    ui_fn: impl FnMut(&mut egui::Ui),
) -> (Vec<Node>, bool) {
    let mut out = ctx.run_ui(input, ui_fn);
    out.textures_delta.clear(); // nothing is painted in a test
    let nodes = out
        .platform_output
        .accesskit_update
        .take()
        .map(|u| {
            u.nodes
                .into_iter()
                .map(|(_, n)| Node {
                    role: n.role(),
                    label: n.label().map(str::to_string),
                    selected: n.is_selected(),
                    toggled: n.toggled(),
                    expanded: n.is_expanded(),
                })
                .collect()
        })
        .unwrap_or_default();
    let ring = super::super::pal(ctx).focus_ring;
    let rings = out.shapes.iter().any(|s| is_ring(&s.shape, ring));
    (nodes, rings)
}

fn is_ring(s: &egui::Shape, color: Color32) -> bool {
    match s {
        egui::Shape::Rect(r) => {
            r.stroke.width == super::super::FOCUS_RING_W && r.stroke.color == color
        }
        egui::Shape::Circle(c) => {
            c.stroke.width == super::super::FOCUS_RING_W && c.stroke.color == color
        }
        egui::Shape::Vec(v) => v.iter().any(|s| is_ring(s, color)),
        _ => false,
    }
}

/// The node named `label`; fails with the whole tree when there is none.
pub fn named<'a>(nodes: &'a [Node], label: &str) -> &'a Node {
    nodes
        .iter()
        .find(|n| n.label.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("nothing is named {label:?} in {nodes:#?}"))
}
