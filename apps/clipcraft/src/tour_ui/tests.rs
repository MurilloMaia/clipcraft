use super::*;
use crate::app::tests::test_app;
use egui::accesskit::{Live, Role};

/// Where `a` was drawn in the last frame (`hit` answers for the frame being drawn).
pub(crate) fn last_hit(ctx: &egui::Context, a: Anchor) -> Option<Hit> {
    hits(ctx)
        .into_iter()
        .find(|(x, _)| *x == a)
        .map(|(_, h)| h)
        .filter(|h| h.visible.is_positive())
}

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// The window sizes the card must work in, as the overlay's bounds (inset 8).
fn windows() -> Vec<Rect> {
    [
        (1100.0, 680.0),
        (760.0, 480.0),
        (380.0, 480.0),
        (720.0, 480.0),
    ]
    .into_iter()
    .map(|(w, h)| r(0.0, 0.0, w, h).shrink(8.0))
    .collect()
}

/// A grid of anchors across `bounds`: small buttons, rows, a tall list.
fn anchors(bounds: Rect) -> Vec<Rect> {
    let mut out = Vec::new();
    for (w, h) in [(32.0, 32.0), (240.0, 40.0), (120.0, 20.0), (300.0, 400.0)] {
        for fx in [0.0, 0.25, 0.5, 0.75, 1.0] {
            for fy in [0.0, 0.3, 0.5, 0.7, 1.0] {
                let x = bounds.left() + (bounds.width() - w).max(0.0) * fx;
                let y = bounds.top() + (bounds.height() - h).max(0.0) * fy;
                out.push(r(x, y, w.min(bounds.width()), h.min(bounds.height())));
            }
        }
    }
    out
}

fn cards(bounds: Rect) -> Vec<Vec2> {
    let w = card_width(bounds);
    [120.0, 180.0, 260.0, 420.0]
        .into_iter()
        .map(|h| vec2(w, h))
        .collect()
}

const SIDES: [Side; 4] = [Side::Above, Side::Below, Side::Left, Side::Right];

/// §9.2: whatever the anchor, card and window, the card never covers the anchor, unless no
/// placement could avoid it: then it is docked, and compact. Beside an anchor it keeps the
/// 12-point gap.
#[test]
fn card_never_covers_its_anchor() {
    let mut checked = 0;
    for bounds in windows() {
        for a in anchors(bounds) {
            for card in cards(bounds) {
                for prefer in SIDES {
                    let p = place(Some(a), card, bounds, prefer);
                    if p.rect.intersects(a) {
                        assert!(
                            p.docked && p.compact,
                            "{a:?} {card:?} in {bounds:?}: covered, as {p:?}"
                        );
                    }
                    if let Some(side) = p.side {
                        let gap = match side {
                            Side::Right => p.rect.left() - a.right(),
                            Side::Left => a.left() - p.rect.right(),
                            Side::Below => p.rect.top() - a.bottom(),
                            Side::Above => a.top() - p.rect.bottom(),
                        };
                        assert!(gap >= GAP - 0.01, "{a:?}: {gap} from the anchor");
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 1000, "{checked}");
}

#[test]
fn card_stays_inside_bounds() {
    for bounds in windows() {
        for a in anchors(bounds) {
            for card in cards(bounds) {
                for prefer in SIDES {
                    let p = place(Some(a), card, bounds, prefer);
                    assert!(
                        bounds.expand(0.01).contains_rect(p.rect),
                        "{a:?} {card:?}: {p:?} leaves {bounds:?}"
                    );
                    if let Some(c) = p.caret {
                        assert!(p.rect.expand(0.01).contains(c), "the caret is on the card");
                    }
                }
            }
        }
        let centred = place(None, vec2(320.0, 200.0), bounds, Side::Right);
        assert!(bounds.expand(0.01).contains_rect(centred.rect));
        assert_eq!((centred.caret, centred.docked), (None, false));
    }
    // Width: POPOVER_W, or the whole of a narrower window.
    assert_eq!(card_width(r(0.0, 0.0, 1084.0, 664.0)), tok::POPOVER_W);
    assert_eq!(card_width(r(0.0, 0.0, 300.0, 400.0)), 300.0);
}

#[test]
fn preferred_side_wins_when_it_fits() {
    let bounds = r(8.0, 8.0, 1084.0, 664.0);
    let a = r(500.0, 300.0, 40.0, 32.0);
    let card = vec2(320.0, 180.0);
    for prefer in SIDES {
        let p = place(Some(a), card, bounds, prefer);
        assert_eq!(p.side, Some(prefer));
        assert!(!p.docked && !p.compact);
    }
    // Centred across the anchor, the caret under the anchor's centre.
    let p = place(Some(a), card, bounds, Side::Right);
    assert!((p.rect.center().y - a.center().y).abs() < 0.01);
    assert_eq!(p.caret, Some(pos2(p.rect.left(), a.center().y)));
    // Near an edge: clamped in, the caret still under the anchor (16 from the corners).
    let low = r(500.0, 640.0, 40.0, 24.0);
    let p = place(Some(low), card, bounds, Side::Right);
    assert_eq!(p.rect.bottom(), bounds.bottom());
    assert_eq!(
        p.caret.unwrap().y,
        low.center().y.min(p.rect.bottom() - 16.0)
    );
    // No room on the right (a detail-panel anchor): the opposite side.
    let right = r(1000.0, 300.0, 40.0, 32.0);
    assert_eq!(
        place(Some(right), card, bounds, Side::Right).side,
        Some(Side::Left)
    );
    // Nor left or right: below, then above.
    let wide = r(8.0, 100.0, 1084.0, 40.0);
    assert_eq!(
        place(Some(wide), card, bounds, Side::Right).side,
        Some(Side::Below)
    );
    let wide_low = r(8.0, 500.0, 1084.0, 40.0);
    assert_eq!(
        place(Some(wide_low), card, bounds, Side::Right).side,
        Some(Side::Above)
    );
}

#[test]
fn docks_opposite_the_anchor_when_no_side_fits() {
    // The 380-wide pop-up: no side has room for the card beside a row near the top.
    let bounds = r(8.0, 8.0, 364.0, 464.0);
    let card = vec2(card_width(bounds), 405.0);
    let top_row = r(10.0, 20.0, 360.0, 40.0);
    let p = place(Some(top_row), card, bounds, Side::Right);
    assert_eq!((p.side, p.docked, p.caret), (None, true, None));
    assert_eq!(p.rect.bottom(), bounds.bottom(), "to the bottom");
    assert!(p.rect.width() <= DOCK_MAX_W);
    assert!(
        (p.rect.center().x - bounds.center().x).abs() < 0.01,
        "centred"
    );
    assert!(!p.compact && !p.rect.intersects(top_row));
    let low_row = r(10.0, 420.0, 360.0, 40.0);
    let p = place(Some(low_row), card, bounds, Side::Right);
    assert!(p.docked);
    assert_eq!(
        p.rect.top(),
        bounds.top(),
        "to the top, as the anchor is low"
    );
    assert!(!p.compact && !p.rect.intersects(low_row));
    // `dock` is what the pop-up without its preview always uses.
    assert_eq!(dock(top_row, card, bounds), p_dock(top_row, card, bounds));
}

fn p_dock(a: Rect, card: Vec2, bounds: Rect) -> Placement {
    place(Some(a), card, bounds, Side::Below)
}

#[test]
fn compact_when_docked_would_cover() {
    // A very short window, and an anchor across the middle of it.
    let bounds = r(8.0, 8.0, 744.0, 200.0);
    let a = r(8.0, 60.0, 744.0, 80.0);
    let p = place(Some(a), vec2(320.0, 180.0), bounds, Side::Right);
    assert!(p.docked && p.compact);
    assert!(bounds.expand(0.01).contains_rect(p.rect));
    // With room above or below, a docked card isn't compact.
    let p = place(
        Some(r(8.0, 8.0, 744.0, 40.0)),
        vec2(320.0, 420.0),
        r(8.0, 8.0, 744.0, 464.0),
        Side::Right,
    );
    assert!(p.docked && !p.compact);
}

/// The dim leaves the hole clear, rounded corners and all, and covers the rest.
#[test]
fn dim_leaves_the_hole_clear() {
    let screen = r(0.0, 0.0, 400.0, 300.0);
    let hole = r(100.0, 100.0, 120.0, 40.0);
    let mesh = dim_mesh(screen, Some((hole, 10.0)), Color32::BLACK);
    let covered = |p: Pos2| {
        mesh.indices.chunks(3).any(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].pos);
            let s = |p1: Pos2, p2: Pos2, p3: Pos2| {
                (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
            };
            let (d1, d2, d3) = (s(p, a, b), s(p, b, c), s(p, c, a));
            let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
            let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
            !(neg && pos)
        })
    };
    assert!(!covered(hole.center()), "the anchor stays clear");
    assert!(!covered(pos2(hole.left() + 10.0, hole.top() + 2.0)));
    assert!(
        covered(pos2(hole.left() + 0.5, hole.top() + 0.5)),
        "a rounded corner"
    );
    for p in [
        pos2(5.0, 5.0),
        pos2(395.0, 295.0),
        pos2(99.0, 120.0),
        pos2(160.0, 141.0),
    ] {
        assert!(covered(p), "{p:?} is dimmed");
    }
    assert_eq!(dim_mesh(screen, None, Color32::BLACK).indices.len(), 6);
}

pub(crate) type Node = (Role, String, Rect, Option<Live>);

/// One frame at `size`; returns the AccessKit nodes as (role, name, bounds, live) and the
/// focused node's name.
pub(crate) fn frame(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    size: Vec2,
    events: Vec<egui::Event>,
) -> (Vec<Node>, Option<String>) {
    let mut f = eframe::Frame::_new_kittest();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut f));
    out.textures_delta.clear();
    let Some(u) = out.platform_output.accesskit_update.take() else {
        return (Vec::new(), None);
    };
    let focus = u.focus;
    let mut focused = None;
    let nodes = u
        .nodes
        .into_iter()
        .map(|(id, n)| {
            let name = n.label().or(n.value()).unwrap_or_default().to_string();
            if id == focus {
                focused = Some(name.clone());
            }
            let b = n.bounds().map_or(Rect::NOTHING, |b| {
                Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                )
            });
            (n.role(), name, b, n.live())
        })
        .collect();
    (nodes, focused)
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> Vec<egui::Event> {
    vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }]
}

fn f6() -> Vec<egui::Event> {
    key(egui::Key::F6, egui::Modifiers::NONE)
}

fn click_at(p: Pos2) -> [Vec<egui::Event>; 2] {
    let button = |pressed| egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    [
        vec![egui::Event::PointerMoved(p), button(true)],
        vec![button(false)],
    ]
}

fn demo_step(key: &str) -> usize {
    DEMO.steps.iter().position(|s| s.key == key).unwrap()
}

const WIDE: Vec2 = vec2(1100.0, 680.0);

/// The window size to draw at: the pop-up's own while it is open.
pub(crate) fn size_for(app: &ShelfApp, window: Vec2) -> Vec2 {
    match &app.popup.open {
        Some(p) => crate::popup::popup_size(p.preview || p.auto_side),
        None => window,
    }
}

/// The demo at `step`, after a few frames.
fn demo_at(step: &str) -> (egui::Context, ShelfApp) {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.open_tour_at(&ctx, &DEMO, demo_step(step), None);
    for _ in 0..4 {
        frame(&ctx, &mut app, WIDE, Vec::new());
    }
    (ctx, app)
}

/// No cost when no tour runs: nothing is noted, and nothing is drawn.
#[test]
fn anchors_are_noted_only_while_a_tour_runs() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    for _ in 0..3 {
        frame(&ctx, &mut app, WIDE, Vec::new());
    }
    assert!(hits(&ctx).is_empty(), "register returned at once");
    assert!(ctx.memory(|m| m.area_rect(card_id())).is_none(), "no card");
    app.open_tour_at(&ctx, &DEMO, 0, None);
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(last_hit(&ctx, Anchor::HistoryList).is_some());
    app.leave_tour(&ctx);
    assert!(app.tours.run.is_none());
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(hits(&ctx).is_empty(), "none once the tour is left");
}

/// §9.4, for the demo: every step's anchor is drawn at the wide and the narrow window (the
/// pop-up's steps in the pop-up), and the card is inside the window and off the anchor
/// (unless docked and compact), in English and Portuguese.
#[test]
fn every_demo_step_is_drawn_beside_its_anchor() {
    let mut bad = Vec::new();
    for lang in crate::i18n::Language::CONCRETE.iter().copied() {
        for window in [WIDE, vec2(760.0, 480.0)] {
            for (i, step) in DEMO.steps.iter().enumerate() {
                let ctx = crate::theme::tests::a11y_check::context();
                let mut app = test_app(&ctx);
                app.store.lock_or_recover().settings.language = lang;
                app.open_tour_at(&ctx, &DEMO, i, None);
                let size = size_for(&app, window);
                for _ in 0..5 {
                    frame(&ctx, &mut app, size, Vec::new());
                }
                let tag = format!("{lang:?} {size:?} {}", step.key);
                let bounds = Rect::from_min_size(Pos2::ZERO, size);
                let Some(card) = ctx.memory(|m| m.area_rect(card_id())) else {
                    bad.push(format!("{tag}: no card"));
                    continue;
                };
                if !bounds.expand(0.5).contains_rect(card) {
                    bad.push(format!("{tag}: card {card:?} leaves the window"));
                }
                if step.anchor.is_empty() {
                    continue;
                }
                let target = app.tours.run.as_ref().and_then(Run::target);
                let Some(h) = step
                    .anchor
                    .iter()
                    .find_map(|a| last_hit(&ctx, a.resolve(target)))
                else {
                    bad.push(format!("{tag}: none of {:?} drawn", step.anchor));
                    continue;
                };
                if !bounds.expand(0.5).contains_rect(h.visible) {
                    bad.push(format!("{tag}: anchor {:?} outside", h.visible));
                }
                if app.tours.full_h <= 0.0 {
                    bad.push(format!(
                        "{tag}: the card was never measured, so never shown"
                    ));
                }
                let compact = app.tours.placement.is_some_and(|p| p.compact);
                if card.intersects(h.visible) && !compact {
                    bad.push(format!("{tag}: card {card:?} covers {:?}", h.visible));
                }
            }
        }
    }
    crate::i18n::set_language(crate::i18n::Language::English);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// §5.3: in the 380-wide pop-up (no preview) the card docks, never beside a row; with the
/// preview it sits beside the list.
#[test]
fn the_narrow_popup_always_docks() {
    for preview in [false, true] {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.popup_preview = preview;
        app.open_tour_at(&ctx, &DEMO, demo_step("popup"), None);
        let size = size_for(&app, WIDE);
        assert_eq!(size.x, if preview { 720.0 } else { 380.0 });
        for _ in 0..5 {
            frame(&ctx, &mut app, size, Vec::new());
        }
        let p = app.tours.placement.expect("placed");
        assert_eq!(p.docked, !preview, "preview {preview}: {p:?}");
        let card = ctx.memory(|m| m.area_rect(card_id())).unwrap();
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(card));
    }
}

/// §5.1: the More menu and "Clear history?" are above the dim (`Order::Middle`), so they
/// show undimmed; the card keeps clear of the whole menu or dialog an anchor is in.
#[test]
fn menus_and_dialogs_stay_above_the_dim() {
    for (step, anchor) in [
        ("more-menu", Anchor::DetailSaveToSecrets),
        ("clear-dialog", Anchor::ClearDialogKeepPinned),
    ] {
        // At 760 × 480 the card docks, compact, and keeps to the bottom edge.
        for size in [WIDE, vec2(760.0, 480.0)] {
            let ctx = crate::theme::tests::a11y_check::context();
            let mut app = test_app(&ctx);
            app.open_tour_at(&ctx, &DEMO, demo_step(step), None);
            for _ in 0..5 {
                frame(&ctx, &mut app, size, Vec::new());
            }
            let h = last_hit(&ctx, anchor)
                .unwrap_or_else(|| panic!("{step} {size:?}: {anchor:?} drawn"));
            assert!(h.layer.order > Order::Middle, "{step}: {:?}", h.layer.order);
            let container = ctx.memory(|m| m.area_rect(h.layer.id)).unwrap();
            let card = ctx.memory(|m| m.area_rect(card_id())).unwrap();
            assert!(
                !card.intersects(container),
                "{step} {size:?}: {card:?} over {container:?}"
            );
        }
    }
    // An anchor in the panels is below the dim: the hole keeps it clear.
    let (ctx, _app) = demo_at("pin");
    assert_eq!(
        last_hit(&ctx, Anchor::DetailPin).unwrap().layer.order,
        Order::Background
    );
}

/// §9.3: the card is above "Clear history?" (a modal), and its buttons still take clicks.
#[test]
fn card_buttons_work_over_a_modal() {
    let (ctx, mut app) = demo_at("clear-dialog");
    assert!(app.dialogs.confirm_clear, "the dialog is open");
    assert!(
        ctx.memory(egui::Memory::top_modal_layer).is_some(),
        "as a modal"
    );
    let (nodes, _) = frame(&ctx, &mut app, WIDE, Vec::new());
    let next = nodes
        .iter()
        .find(|n| n.0 == Role::Button && n.1 == "Next")
        .expect("the card's Next")
        .2;
    let [down, up] = click_at(next.center());
    frame(&ctx, &mut app, WIDE, down);
    frame(&ctx, &mut app, WIDE, up);
    let run = app.tours.run.as_ref().expect("still running");
    assert_eq!(run.step(), demo_step("clear-dialog") + 1, "Next went on");
    assert!(
        !app.dialogs.confirm_clear,
        "the next step closed the dialog"
    );
}

/// §6.1: Esc with the focus in the app and the search empty leaves the tour (instead of
/// hiding the window); with the focus in the card it leaves too, on any screen, and gives
/// the focus back.
#[test]
fn esc_leaves_the_tour_instead_of_hiding() {
    let (ctx, mut app) = demo_at("list");
    // Focus out of the card first (F6), so Esc reaches History.
    frame(&ctx, &mut app, WIDE, f6());
    assert!(!app.card_has_focus(&ctx));
    assert!(app.history.search.is_empty());
    frame(
        &ctx,
        &mut app,
        WIDE,
        key(egui::Key::Escape, egui::Modifiers::NONE),
    );
    assert!(app.tours.run.is_none(), "Esc left the tour");
    // Esc from the card leaves the tour, whatever the screen behind would do with it
    // (egui drops the focus on Esc before app code runs, so the card goes by the last
    // frame's focus): History with text in its search, Settings, the pop-up.
    let esc = || key(egui::Key::Escape, egui::Modifiers::NONE);
    let (ctx, mut app) = demo_at("list");
    assert!(
        app.card_has_focus(&ctx),
        "a tour starts with the card's primary focused"
    );
    app.history.search = "or".into();
    frame(&ctx, &mut app, WIDE, Vec::new());
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(app.card_has_focus(&ctx));
    frame(&ctx, &mut app, WIDE, esc());
    assert!(app.tours.run.is_none(), "Esc from the card left the tour");
    assert_eq!(app.history.search, "or", "and left the search alone");
    let (ctx, mut app) = demo_at("list");
    app.tab = Tab::Settings;
    // The list isn't on Settings: the card waits half a second for it, then shows centred.
    for _ in 0..34 {
        frame(&ctx, &mut app, WIDE, Vec::new());
    }
    if !app.card_has_focus(&ctx) {
        frame(&ctx, &mut app, WIDE, f6());
        frame(&ctx, &mut app, WIDE, Vec::new());
    }
    assert!(
        app.card_has_focus(&ctx),
        "the card, on Settings, has the focus"
    );
    frame(&ctx, &mut app, WIDE, esc());
    assert!(app.tours.run.is_none(), "Esc from the card on Settings");
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.open_tour_at(&ctx, &DEMO, demo_step("popup"), None);
    let size = size_for(&app, WIDE);
    for _ in 0..4 {
        frame(&ctx, &mut app, size, Vec::new());
    }
    assert!(
        !app.card_has_focus(&ctx),
        "the card never takes focus in the pop-up"
    );
    frame(&ctx, &mut app, size, f6());
    frame(&ctx, &mut app, size, Vec::new());
    assert!(app.card_has_focus(&ctx), "F6 moved into the card");
    frame(&ctx, &mut app, size, esc());
    assert!(app.tours.run.is_none(), "Esc from the card in the pop-up");
    assert!(app.popup.open.is_some(), "and the pop-up stays open");
    // The focus goes back to where it was before F6.
    let (ctx, mut app) = demo_at("pin");
    frame(&ctx, &mut app, WIDE, f6());
    let search = crate::history_ui::history_search_id();
    ctx.memory_mut(|m| m.request_focus(search));
    frame(&ctx, &mut app, WIDE, Vec::new());
    frame(&ctx, &mut app, WIDE, f6());
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(app.card_has_focus(&ctx));
    frame(&ctx, &mut app, WIDE, esc());
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(app.tours.run.is_none());
    assert!(
        ctx.memory(|m| m.has_focus(search)),
        "back to the search field"
    );
    // Esc that clears a search keeps its job.
    let (ctx, mut app) = demo_at("list");
    frame(&ctx, &mut app, WIDE, f6());
    app.history.search = "or".into();
    frame(
        &ctx,
        &mut app,
        WIDE,
        key(egui::Key::Escape, egui::Modifiers::NONE),
    );
    assert!(app.history.search.is_empty() && app.tours.run.is_some());
}

/// §6.1: F6 moves the focus into the card's primary button and back to where it was; Tab
/// stays inside the card.
#[test]
fn f6_moves_focus_into_the_card_and_back() {
    let (ctx, mut app) = demo_at("pin");
    let (_, focused) = frame(&ctx, &mut app, WIDE, f6());
    assert_ne!(focused.as_deref(), Some("Show me"), "out of the card");
    let search = crate::history_ui::history_search_id();
    ctx.memory_mut(|m| m.request_focus(search));
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(ctx.memory(|m| m.has_focus(search)));
    frame(&ctx, &mut app, WIDE, f6());
    let (_, focused) = frame(&ctx, &mut app, WIDE, Vec::new());
    assert_eq!(
        focused.as_deref(),
        Some("Show me"),
        "into the card's primary"
    );
    assert!(app.tours.card_focus);
    // Tab from the last button wraps to the first (···), Shift+Tab back to the last.
    frame(
        &ctx,
        &mut app,
        WIDE,
        key(egui::Key::Tab, egui::Modifiers::NONE),
    );
    let (_, focused) = frame(&ctx, &mut app, WIDE, Vec::new());
    assert_eq!(
        focused.as_deref(),
        Some("Tour options"),
        "Tab wraps inside the card"
    );
    frame(
        &ctx,
        &mut app,
        WIDE,
        key(egui::Key::Tab, egui::Modifiers::SHIFT),
    );
    let (_, focused) = frame(&ctx, &mut app, WIDE, Vec::new());
    assert_eq!(focused.as_deref(), Some("Show me"));
    frame(&ctx, &mut app, WIDE, f6());
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(
        ctx.memory(|m| m.has_focus(search)),
        "back to the search field"
    );
    assert!(!app.tours.card_focus);
}

/// §6.2: the card is a dialog named after the tour and step, its buttons are named, and
/// its body (then the success line, with the F6 hint) is a polite live region.
#[test]
fn card_is_named_and_live() {
    let (ctx, mut app) = demo_at("pin");
    let (nodes, _) = frame(&ctx, &mut app, WIDE, Vec::new());
    let n = DEMO.steps.len();
    let name = format!("Tour: A look around, step 2 of {n}");
    assert!(
        nodes.iter().any(|x| x.0 == Role::Dialog && x.1 == name),
        "the dialog node {name:?}"
    );
    for b in ["Show me", "Skip this step", "Leave tour", "Tour options"] {
        assert!(
            nodes.iter().any(|x| x.0 == Role::Button && x.1 == b),
            "button {b:?}"
        );
    }
    assert!(
        nodes.iter().any(|x| x.1 == format!("Step 2 of {n}")),
        "the dots"
    );
    assert!(
        nodes
            .iter()
            .any(|x| x.3 == Some(Live::Polite) && x.1.contains("Pin an item")),
        "the body is live"
    );
    // The person pins it: the success line is read, with the way to the card.
    let id = app
        .tours
        .run
        .as_ref()
        .and_then(Run::target)
        .expect("a target");
    app.toggle_pin(id);
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert_eq!(app.tours.run.as_ref().unwrap().phase(), Phase::Done);
    let (nodes, _) = frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(
        nodes.iter().any(|x| x.3 == Some(Live::Polite)
            && x.1 == "Done. Pinned. It stays at the top. Press F6 to go to the tour."),
        "the success line is live"
    );
    assert!(nodes.iter().any(|x| x.0 == Role::Button && x.1 == "Next"));
    assert!(nodes.iter().any(|x| x.0 == Role::Button && x.1 == "Back"));
}

/// The demo goes from start to end with its buttons, and saves no progress.
#[test]
fn the_demo_runs_to_the_end_and_saves_nothing() {
    let (ctx, mut app) = demo_at("list");
    let before = app.store.lock_or_recover().settings.tours.clone();
    for _ in 0..40 {
        let Some(run) = &app.tours.run else {
            break;
        };
        let input = if run.phase() == Phase::Waiting {
            Input::ShowMe
        } else {
            Input::Next
        };
        app.tour_input(&ctx, input, true);
        for _ in 0..3 {
            let size = size_for(&app, WIDE);
            frame(&ctx, &mut app, size, Vec::new());
        }
    }
    assert!(app.tours.run.is_none(), "finished");
    assert!(app.popup.open.is_none() && !app.dialogs.confirm_clear);
    assert_eq!(app.store.lock_or_recover().settings.tours, before);
}

static PRACTICE_STEPS: [tours::Step; 2] = [
    tours::Step {
        key: "first",
        anchor: &[Anchor::HistoryList],
        setup: |app, _| {
            app.demo_select(|c| c.text().is_some() && c.sensitive.is_none());
        },
        ..tours::Step::BLANK
    },
    tours::Step {
        key: "second",
        ..tours::Step::BLANK
    },
];

/// A practice tour for the overlay's tests. Every id now has a catalogue tour, so the
/// tests that run it plug it in for themselves (`add_test_tour`), standing in for the menu
/// tour in that test only.
pub(super) static PRACTICE: Tour = Tour {
    id: TourId::Menu,
    title: || "The menu",
    rev: 1,
    sandbox: SandboxKind::Practice,
    offer_on: None,
    steps: &PRACTICE_STEPS,
};

/// A practice tour runs in practice mode (T3): progress goes to the real store, the
/// sandbox follows the step and its target, and every way out ends practice mode, the
/// overlay's own buttons and practice mode's (its banner, the tray, quitting) alike.
#[test]
fn practice_tours_run_in_practice_mode() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    let real = std::sync::Arc::clone(&app.store);
    crate::tour_catalogue::tests::add_test_tour(&PRACTICE);
    app.start_tour(&ctx, &PRACTICE, None);
    assert!(app.practising(), "practice mode is on");
    assert!(
        !std::sync::Arc::ptr_eq(&app.store, &real),
        "the practice store is swapped in"
    );
    let progress = |_: &ShelfApp| real.lock_or_recover().settings.tours.progress(PRACTICE.id);
    assert_eq!(
        progress(&app),
        tours::Progress::InProgress {
            step: "first".into()
        },
        "recorded in the real store"
    );
    let sandbox = app.practice.as_ref().unwrap();
    assert!(
        sandbox.target.is_some(),
        "the step's target never expires under it"
    );
    assert_eq!(sandbox.target, app.tours.run.as_ref().unwrap().target());
    frame(&ctx, &mut app, WIDE, Vec::new());
    app.tour_input(&ctx, Input::Next, true);
    assert_eq!(
        app.practice.as_ref().unwrap().progress,
        tours::Progress::InProgress {
            step: "second".into()
        }
    );
    app.tour_input(&ctx, Input::Next, true);
    assert!(
        app.tours.run.is_none() && !app.practising(),
        "Done ends practice mode"
    );
    assert!(std::sync::Arc::ptr_eq(&app.store, &real));
    assert_eq!(progress(&app), tours::Progress::Done);
    // Left from outside (the practice banner's Leave tour): the run ends with it.
    crate::tour_catalogue::tests::add_test_tour(&PRACTICE);
    app.start_tour(&ctx, &PRACTICE, None);
    frame(&ctx, &mut app, WIDE, Vec::new());
    app.leave_practice_keeping_place();
    frame(&ctx, &mut app, WIDE, Vec::new());
    assert!(app.tours.run.is_none(), "the run ended with practice mode");
    assert_eq!(
        progress(&app),
        tours::Progress::InProgress {
            step: "first".into()
        }
    );
    // × on the card: left, resumable, and out of practice mode.
    crate::tour_catalogue::tests::add_test_tour(&PRACTICE);
    app.start_tour(&ctx, &PRACTICE, None);
    app.leave_tour(&ctx);
    assert!(!app.practising() && std::sync::Arc::ptr_eq(&app.store, &real));
}

#[test]
fn the_hook_names_a_step_by_number_or_key() {
    use crate::screenshot::tour_step_index;
    assert_eq!(tour_step_index(&DEMO, "1"), Some(0));
    assert_eq!(tour_step_index(&DEMO, "4"), Some(3));
    assert_eq!(tour_step_index(&DEMO, "clear-dialog"), Some(3));
    assert_eq!(tour_step_index(&DEMO, "0"), None);
    assert_eq!(tour_step_index(&DEMO, "99"), None);
    assert_eq!(tour_step_index(&DEMO, "nope"), None);
    assert!(catalogue("demo").is_some() && catalogue("no-such-tour").is_none());
}

#[test]
fn the_ring_pulses_twice_then_stays() {
    assert_eq!(pulse(0.0), 1.0);
    assert!((pulse(0.3) - 0.55).abs() < 0.01);
    assert!((pulse(0.9) - 0.55).abs() < 0.01);
    assert_eq!(pulse(1.2), 1.0);
    assert_eq!(pulse(5.0), 1.0);
    assert_eq!(
        spoken_keys(&["⇧".into(), "⌘".into(), "V".into()]),
        "Shift Command V"
    );
}

/// While a step waits for an anchor that isn't drawn, the overlay asks for a frame by the
/// end of the wait, so the card shows (centred) without the mouse moving: a Look step asks
/// for no other frame (no pulse), and neither does any step with Reduce motion.
#[test]
fn waiting_for_a_missing_anchor_asks_for_a_frame() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.open_tour_at(&ctx, &DEMO, demo_step("list"), None);
    frame(&ctx, &mut app, WIDE, Vec::new());
    // The step starts again on Settings, where its list isn't drawn.
    app.tab = Tab::Settings;
    app.tours.step_at = None;
    app.tours.missing = 0;
    app.tours.placement = None;
    let soonest = std::sync::Arc::new(std::sync::Mutex::new(None::<std::time::Duration>));
    let s = soonest.clone();
    ctx.set_repaint_observer(move |i| {
        let mut s = s.lock().unwrap();
        *s = Some(s.map_or(i.delay, |d| d.min(i.delay)));
    });
    for _ in 0..60 {
        *soonest.lock().unwrap() = None;
        frame(&ctx, &mut app, WIDE, Vec::new());
        if app.tours.placement.is_some() {
            return;
        }
        let next = soonest.lock().unwrap().map(|d| d.as_secs_f32());
        assert!(
            next.is_some_and(|d| d <= REVEAL_SECS),
            "the card waits for an anchor with the next frame at {next:?}"
        );
    }
    panic!("the card never showed");
}
