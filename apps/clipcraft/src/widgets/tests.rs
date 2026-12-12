use super::*;
use crate::theme::tests::a11y_check::{context, frame, input, named, tab};
use eframe::egui::accesskit::{Role as AkRole, Toggled};

/// No raw colour in this file: every colour comes from the palette (spec §4).
#[test]
fn no_raw_colours_in_widgets() {
    let src = include_str!("../widgets.rs");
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
/// pairs `theme::tests::contrast` does not already check, built from the same constants).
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

/// A segmented control that does not fit is cut into rows that each do (#410): every chip is in
/// exactly one row, in order, and a row is no wider than the room unless it is one chip.
#[test]
fn a_long_segmented_control_wraps_into_rows_that_fit() {
    let track =
        |widths: &[f32]| widths.iter().sum::<f32>() + 2.0 * (widths.len() as f32 - 1.0) + 4.0;
    // What fits stays in one row.
    assert_eq!(segment_rows(&[80.0, 90.0, 100.0], 400.0), vec![0..3]);
    assert!(track(&[80.0, 90.0, 100.0]) <= 400.0);
    // Otherwise as many as fit go in each row.
    let widths = [150.0, 140.0, 170.0, 60.0];
    let rows = segment_rows(&widths, 400.0);
    assert!(rows.len() > 1);
    let mut next = 0;
    for r in &rows {
        assert_eq!(r.start, next, "in order, none left out or twice");
        assert!(!r.is_empty());
        assert!(
            r.len() == 1 || track(&widths[r.clone()]) <= 400.0,
            "{r:?} does not fit"
        );
        next = r.end;
    }
    assert_eq!(next, widths.len());
    // A chip wider than the room has a row of its own; nothing at all is no row.
    assert_eq!(segment_rows(&[500.0, 40.0], 400.0), vec![0..1, 1..2]);
    assert!(segment_rows(&[], 400.0).is_empty());
}
