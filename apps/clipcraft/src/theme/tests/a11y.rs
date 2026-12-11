use super::a11y_check::{context, frame, input, named, tab};
use crate::widgets as w;
use eframe::egui::{self, accesskit::Role, accesskit::Toggled};

/// A sidebar item read as a list item, as the Secrets and settings lists once drew theirs.
fn list_item(
    ui: &mut egui::Ui,
    current: bool,
    icon: crate::icons::Icon,
    label: &str,
) -> egui::Response {
    w::sidebar_item(
        ui,
        &w::SidebarItem {
            icon: Some(icon),
            label,
            current,
            role: Some(Role::ListItem),
            ..Default::default()
        },
    )
}

/// #41 reproduced: before, a chip, a settings item or a ‹ › button painted on its own
/// rectangle reached the tree as a nameless, roleless node (or not at all). Now each has
/// its role, its name and its on / off or selected state.
#[test]
fn hand_drawn_controls_have_names_and_states() {
    let ctx = context();
    let draw = |ui: &mut egui::Ui| {
        ui.horizontal(|ui| {
            w::chip_with(ui, None, "All", Some(12), true);
            w::chip_with(ui, None, "Pinned", Some(2), false);
        });
        list_item(ui, true, crate::icons::Icon::Lock, "Bank card");
        list_item(ui, false, crate::icons::Icon::Lock, "Wi-Fi");
        w::button(ui, w::Kind::Primary, "Copy");
        w::button(ui, w::Kind::Secondary, "Cancel");
        use super::super::Named as _;
        w::icon_button_with(ui, crate::icons::Icon::Trash, "", false, true).named("Delete");
    };
    frame(&ctx, input(vec![]), draw);
    let (nodes, _) = frame(&ctx, input(vec![]), draw);
    let all = named(&nodes, &format!("{}  12", crate::i18n::t("All")));
    assert_eq!((all.role, all.toggled), (Role::Button, Some(Toggled::True)));
    assert_eq!(
        named(&nodes, &format!("{}  2", crate::i18n::t("Pinned"))).toggled,
        Some(Toggled::False)
    );
    let card = named(&nodes, "Bank card");
    assert_eq!((card.role, card.selected), (Role::ListItem, Some(true)));
    assert_eq!(named(&nodes, "Wi-Fi").selected, Some(false));
    assert_eq!(named(&nodes, crate::i18n::t("Copy")).role, Role::Button);
    assert_eq!(named(&nodes, crate::i18n::t("Cancel")).role, Role::Button);
    assert_eq!(named(&nodes, "Delete").role, Role::Button);
    // No clickable thing in the tree is left without a name.
    let nameless: Vec<_> = nodes
        .iter()
        .filter(|n| {
            matches!(n.role, Role::Button | Role::ListItem | Role::Tab) && n.label.is_none()
        })
        .collect();
    assert!(nameless.is_empty(), "nameless controls: {nameless:#?}");
}

/// #41: Tab moves the focus through the controls in the order they are laid out, and the
/// focused one shows the 1.5-point ring (nothing did before, so the focus was invisible).
#[test]
fn tab_focus_shows_a_ring_in_layout_order() {
    let ctx = context();
    let mut ids = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        ids = vec![
            w::chip_with(ui, None, "Text", None, false).id,
            list_item(ui, false, crate::icons::Icon::Gear, "General").id,
            w::button(ui, w::Kind::Primary, "Copy").id,
        ];
    };
    let (_, ring) = frame(&ctx, input(vec![]), &mut draw);
    assert!(!ring, "no ring before anything has the focus");
    let mut order = Vec::new();
    for _ in 0..3 {
        frame(&ctx, tab(), &mut draw);
        let (_, ring) = frame(&ctx, input(vec![]), &mut draw);
        assert!(ring, "the focused control shows its ring");
        order.push(
            ctx.memory(eframe::egui::Memory::focused)
                .expect("Tab gave the focus to something"),
        );
    }
    assert_eq!(order, ids, "Tab follows the layout");
}
