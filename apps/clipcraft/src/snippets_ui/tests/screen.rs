//! Headless checks of the Snippets and Secrets screens: the real `ShelfApp` (built as for a
//! check picture: sample data, an in-memory vault, no global shortcuts, no clipboard), driven by
//! AccessKit clicks, as a screen reader would press the controls.

use crate::app::{ShelfApp, Tab};
use crate::sync::LockExt;
use eframe::egui::{self, accesskit};

/// The app as a check picture builds it: `Store` sample data with `Vault::Memory`, never the
/// person's Keychain or files (screenshot mode skips the clipboard, monitor and shortcuts).
pub fn app(ctx: &egui::Context, tab: Tab) -> ShelfApp {
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = ShelfApp::new(
        &cc,
        Some(std::path::PathBuf::from("unused-test-picture.png")),
        false,
    );
    assert!(
        matches!(
            app.store.lock_or_recover().vault,
            crate::secrets::Vault::Memory(_)
        ),
        "tests never use the system vault"
    );
    app.tab = tab;
    app
}

pub type Nodes = Vec<(accesskit::NodeId, accesskit::Node)>;

/// Run one frame of `draw` at `time` seconds with `events`; returns the AccessKit nodes.
pub fn frame(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    time: f64,
    events: Vec<egui::Event>,
    mut draw: impl FnMut(&mut ShelfApp, &mut egui::Ui, &egui::Context),
) -> Nodes {
    let mut input = crate::theme::tests::a11y_check::input(events);
    input.time = Some(time);
    let c = ctx.clone();
    let mut out = ctx.run_ui(input, |ui| {
        // As at the start of `update`: the recorder's key capture and shortcut suspension.
        app.capture_recording(&c);
        draw(app, ui, &c);
    });
    out.textures_delta.clear();
    out.platform_output
        .accesskit_update
        .take()
        .map(|u| u.nodes)
        .unwrap_or_default()
}

/// The nodes named `label`, top to bottom.
pub fn all_named(nodes: &Nodes, label: &str) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let mut v: Vec<_> = nodes
        .iter()
        .filter(|(_, n)| n.label() == Some(label))
        .cloned()
        .collect();
    v.sort_by(|a, b| {
        a.1.bounds()
            .map_or(0.0, |r| r.y0)
            .total_cmp(&b.1.bounds().map_or(0.0, |r| r.y0))
    });
    v
}

/// The node named `label` (the top one); fails with every name when there is none.
pub fn named(nodes: &Nodes, label: &str) -> accesskit::NodeId {
    all_named(nodes, label)
        .first()
        .map(|(id, _)| *id)
        .unwrap_or_else(|| {
            let names: Vec<_> = nodes
                .iter()
                .filter_map(|(_, n)| n.label().map(str::to_string))
                .collect();
            panic!("nothing is named {label:?} in {names:#?}")
        })
}

/// Is `text` in the tree, as a control's name or a label's text (egui gives a label its
/// text as the value)?
pub fn has(nodes: &Nodes, text: &str) -> bool {
    nodes
        .iter()
        .any(|(_, n)| n.label() == Some(text) || n.value() == Some(text))
}

/// A screen reader pressing the control `id`.
pub fn click(id: accesskit::NodeId) -> egui::Event {
    egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: id,
        data: None,
    })
}

/// A pointer click at `pos` (pressed and released).
pub fn pointer_click(pos: egui::Pos2) -> Vec<egui::Event> {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    vec![egui::Event::PointerMoved(pos), button(true), button(false)]
}

/// ⌘F (Ctrl+F) with `extra` held besides.
pub fn find_press(extra: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key: egui::Key::F,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND | extra,
    }
}

/// Is the text field `id` focused with all of `text` selected?
pub fn all_selected(ctx: &egui::Context, id: egui::Id, text: &str) -> bool {
    let range = egui::text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range());
    ctx.memory(|m| m.has_focus(id))
        && range.is_some_and(|r| r.sorted_cursors().map(|c| c.index.0) == [0, text.chars().count()])
}

pub fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Every text a screen reader can get from the tree: names, values, descriptions.
pub fn spoken(nodes: &Nodes) -> String {
    nodes
        .iter()
        .flat_map(|(_, n)| [n.label(), n.value(), n.description()])
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}
