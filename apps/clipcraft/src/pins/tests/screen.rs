use crate::app::ShelfApp;
use crate::history_pick::tests::screen::{five, frame_mods, key_with, press, row_center};
use crate::snippets_ui::tests::screen::{self as st, Nodes, has};
use crate::sync::LockExt;
use eframe::egui::{self, Modifiers as M};

/// The five texts alpha … echo with alpha, bravo and charlie pinned; returns the ids.
fn pinned(ctx: &egui::Context) -> (ShelfApp, Vec<u64>) {
    let (app, ids) = five(ctx);
    {
        let mut s = app.store.lock_or_recover();
        for id in &ids[..3] {
            s.clips
                .iter_mut()
                .find(|c| c.id == *id)
                .unwrap()
                .set_pinned(true);
        }
    }
    (app, ids)
}

/// The texts of the pinned items, in the order they are shown.
fn order(app: &ShelfApp) -> Vec<String> {
    let s = app.store.lock_or_recover();
    s.ordered()
        .iter()
        .filter(|c| c.pinned)
        .map(|c| c.text().unwrap().to_string())
        .collect()
}

fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: M::NONE,
    }
}

/// Press on the row `from`, hold a moment, move through the heights `moves`, and let go there
/// when `release`.
fn drag_row(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    t: &mut f64,
    from: &str,
    moves: &[f32],
    release: bool,
) {
    *t += 0.1;
    let nodes = frame_mods(ctx, app, *t, M::NONE, vec![]);
    let a = row_center(&nodes, from);
    let mut go = |app: &mut ShelfApp, events: Vec<egui::Event>| {
        *t += 0.1;
        frame_mods(ctx, app, *t, M::NONE, events);
    };
    go(app, vec![egui::Event::PointerMoved(a), button(a, true)]);
    go(app, vec![]);
    let mut at = a;
    for y in moves {
        at = egui::pos2(a.x, *y);
        go(app, vec![egui::Event::PointerMoved(at)]);
        go(app, vec![]);
    }
    if release {
        go(app, vec![button(at, false)]);
        go(app, vec![]);
    }
}

fn top_of(nodes: &Nodes, label: &str) -> f32 {
    row_center(nodes, label).y - 15.0
}

/// ⌥↓ ⌥↑ move the selected pin one place; one Undo puts it back; a screen reader hears the
/// place; the order is saved.
#[test]
fn option_arrows_move_the_selected_pin_and_undo_puts_it_back() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = pinned(&ctx);
    let mut t = 1.0;
    frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
    app.history.selected = Some(ids[1]);
    app.store.lock_or_recover().dirty = false;
    press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::ALT);
    assert_eq!(order(&app), ["alpha", "charlie", "bravo"]);
    assert!(app.store.lock_or_recover().dirty, "the order is saved");
    assert_eq!(
        app.toasts.undo.as_ref().unwrap().deleted.label(),
        "Moved “bravo”"
    );
    assert_eq!(
        app.history.selected,
        Some(ids[1]),
        "the same item stays selected"
    );
    let nodes = frame_mods(&ctx, &mut app, t + 0.1, M::NONE, vec![]);
    assert!(
        has(&nodes, "Moved to position 3 of 3"),
        "{}",
        st::spoken(&nodes)
    );
    // At the end already: nothing more happens.
    t += 0.2;
    app.toasts.undo = None;
    press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::ALT);
    assert_eq!(order(&app), ["alpha", "charlie", "bravo"]);
    assert!(app.toasts.undo.is_none());
    press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::ALT);
    press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::ALT);
    assert_eq!(order(&app), ["bravo", "alpha", "charlie"]);
    app.undo_delete(&ctx);
    assert_eq!(
        order(&app),
        ["alpha", "bravo", "charlie"].map(String::from),
        "one Undo, one move"
    );
}

/// The moves say why they can't happen (an item that isn't pinned, a search) and change
/// nothing; the pop-up and the tray use the same order.
#[test]
fn moves_are_refused_with_a_reason_outside_the_pins_and_while_searching() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = pinned(&ctx);
    let mut t = 1.0;
    frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
    // An item that is not pinned.
    app.history.selected = Some(ids[3]);
    press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::ALT);
    let said = |app: &ShelfApp| app.toasts.current.as_ref().map(|t| t.msg.clone());
    assert_eq!(
        said(&app).as_deref(),
        Some("Only pinned items can be moved. Pin it first.")
    );
    // With something in the search box, or on the Text filter.
    app.history.selected = Some(ids[1]);
    app.history.search = "a".into();
    frame_mods(&ctx, &mut app, 3.0, M::NONE, vec![]);
    // The search box has the focus; ⌥↑ is its caret's while there is text in it. From a
    // row, the move says why it isn't done.
    ctx.memory_mut(|m| m.surrender_focus(crate::history_ui::history_search_id()));
    frame_mods(&ctx, &mut app, 3.1, M::NONE, vec![]);
    app.history.selected = Some(ids[1]);
    t = 4.0;
    press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::ALT);
    assert_eq!(
        said(&app).as_deref(),
        Some("Clear the search and show All or Pinned to reorder pins")
    );
    assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
    app.history.search.clear();
    app.history.filter = crate::history_ui::Filter::Text;
    assert!(!app.can_reorder_pins());
    app.history.filter = crate::history_ui::Filter::Pinned;
    assert!(
        app.can_reorder_pins(),
        "the Pinned filter shows every pin in order"
    );
    assert!(app.toasts.undo.is_none());
}

/// Dragging a pinned row to another place among the pins moves it, with one Undo; dragging a
/// row that is not pinned, or dragging while searching, moves nothing.
#[test]
fn dragging_a_pin_moves_it_and_one_undo_puts_it_back() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = pinned(&ctx);
    let mut t = 1.0;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    // charlie to just above alpha.
    let y = top_of(&nodes, "alpha") + 2.0;
    drag_row(
        &ctx,
        &mut app,
        &mut t,
        "charlie",
        &[row_center(&nodes, "bravo").y, y],
        true,
    );
    assert_eq!(order(&app), ["charlie", "alpha", "bravo"]);
    assert_eq!(
        app.toasts.undo.as_ref().unwrap().deleted.label(),
        "Moved “charlie”"
    );
    app.undo_delete(&ctx);
    assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
    // alpha to below charlie (the end of the pins).
    t += 0.1;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    let y = row_center(&nodes, "charlie").y + 12.0;
    drag_row(&ctx, &mut app, &mut t, "alpha", &[y], true);
    assert_eq!(order(&app), ["bravo", "charlie", "alpha"]);
    app.undo_delete(&ctx);
    // A row that is not pinned doesn't move, and the click that ends no drag is a click.
    t += 0.1;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    let y = top_of(&nodes, "alpha");
    app.toasts.undo = None;
    drag_row(&ctx, &mut app, &mut t, "delta", &[y], true);
    assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
    assert!(app.toasts.undo.is_none());
    // While searching, the order shown is not the saved one: nothing moves.
    app.history.search = "a".into();
    t += 0.1;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    let y = top_of(&nodes, "alpha");
    drag_row(&ctx, &mut app, &mut t, "charlie", &[y], true);
    assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
    assert!(app.toasts.undo.is_none());
}

/// Esc while dragging cancels it; the row stays where it was.
#[test]
fn esc_cancels_the_drag_of_a_pin() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = pinned(&ctx);
    let mut t = 1.0;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    let y = top_of(&nodes, "alpha") + 2.0;
    drag_row(&ctx, &mut app, &mut t, "charlie", &[y], false);
    assert!(app.history.dnd.dragging(), "the row is lifted");
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![key_with(egui::Key::Escape, M::NONE)],
    );
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![button(egui::pos2(100.0, y), false)],
    );
    t += 0.1;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    assert_eq!(order(&app), ["alpha", "bravo", "charlie"]);
    assert!(!app.history.dnd.dragging() && app.toasts.undo.is_none());
    assert!(!app.history.search.is_empty() || app.history.picks.ids().is_empty());
}

/// F2 puts the focus in the Title of a pinned item; typing there names the pin, which shows
/// in the list, is found by the search, and is what a screen reader hears.
#[test]
fn a_title_is_typed_with_f2_shown_in_the_row_and_found_by_search() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = pinned(&ctx);
    let mut t = 1.0;
    frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
    app.history.selected = Some(ids[1]);
    press(&ctx, &mut app, &mut t, egui::Key::F2, M::NONE);
    t += 0.1;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    assert!(
        ctx.memory(|m| m.has_focus(crate::detail::pin_title_id(ids[1]))),
        "the Title has the focus"
    );
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![egui::Event::Text("Wi-Fi password".into())],
    );
    let title = |app: &ShelfApp| {
        app.store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == ids[1])
            .and_then(|c| c.pin_title().map(str::to_string))
    };
    assert_eq!(title(&app).as_deref(), Some("Wi-Fi password"));
    // Leave the field, as Esc does; the row says the title and the start of the text.
    ctx.memory_mut(|m| m.surrender_focus(crate::detail::pin_title_id(ids[1])));
    t += 0.1;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    assert!(has(&nodes, "Wi-Fi password"), "{}", st::spoken(&nodes));
    // Found by the title; not found by a word it doesn't have.
    app.history.search = "wi-fi".into();
    t += 0.1;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    assert!(has(&nodes, "Wi-Fi password"));
    assert!(!has(&nodes, "alpha") && !has(&nodes, "charlie"));
    // An item that is not pinned gets no title from F2, and says why.
    app.history.search.clear();
    app.history.selected = Some(ids[3]);
    press(&ctx, &mut app, &mut t, egui::Key::F2, M::NONE);
    assert_eq!(
        app.toasts.current.as_ref().map(|t| t.msg.as_str()),
        Some("Pin it first to give it a title.")
    );
}

/// ⇧⌘E opens the sheet with the text; Save (⌘Enter) changes it with one Undo; the text passes
/// the sensitive rules again; an empty text is refused in the sheet.
#[test]
fn edit_text_saves_with_one_undo_and_applies_the_sensitive_rules() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = pinned(&ctx);
    let mut t = 1.0;
    frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
    app.history.selected = Some(ids[1]);
    press(&ctx, &mut app, &mut t, egui::Key::E, M::COMMAND | M::SHIFT);
    assert_eq!(
        app.history.edit.as_ref().map(|e| e.text.as_str()),
        Some("bravo"),
        "the sheet has the text"
    );
    assert!(app.dialog_open(), "the keys of the list wait");
    let text = |app: &ShelfApp, id: u64| {
        app.store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.text().map(str::to_string))
    };
    // Empty: refused, the sheet stays with what was typed.
    app.history.edit.as_mut().unwrap().text = "   ".into();
    press(&ctx, &mut app, &mut t, egui::Key::Enter, M::COMMAND);
    assert!(app.history.edit.is_some());
    assert_eq!(text(&app, ids[1]).as_deref(), Some("bravo"));
    // A new text.
    app.history.edit.as_mut().unwrap().text = "bravo, but better".into();
    press(&ctx, &mut app, &mut t, egui::Key::Enter, M::COMMAND);
    assert!(app.history.edit.is_none(), "saved");
    assert_eq!(text(&app, ids[1]).as_deref(), Some("bravo, but better"));
    assert_eq!(
        app.toasts.undo.as_ref().unwrap().deleted.label(),
        "Text changed"
    );
    app.undo_delete(&ctx);
    assert_eq!(text(&app, ids[1]).as_deref(), Some("bravo"));
    // Text that looks like a key: the item becomes temporary, and the Undo says so.
    app.history.selected = Some(ids[3]);
    t += 0.1;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    press(&ctx, &mut app, &mut t, egui::Key::E, M::COMMAND | M::SHIFT);
    app.history.edit.as_mut().unwrap().text = "AKIAIOSFODNN7EXAMPLE".into();
    press(&ctx, &mut app, &mut t, egui::Key::Enter, M::COMMAND);
    let temporary = app
        .store
        .lock_or_recover()
        .clips
        .iter()
        .find(|c| c.id == ids[3])
        .is_some_and(|c| c.sensitive.is_some());
    assert!(temporary);
    assert!(
        app.toasts
            .undo
            .as_ref()
            .unwrap()
            .deleted
            .label()
            .contains("temporary")
    );
    app.undo_delete(&ctx);
    assert_eq!(text(&app, ids[3]).as_deref(), Some("delta"));
    // Esc closes the sheet and changes nothing.
    t += 0.1;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    press(&ctx, &mut app, &mut t, egui::Key::E, M::COMMAND | M::SHIFT);
    assert!(app.history.edit.is_some());
    press(&ctx, &mut app, &mut t, egui::Key::Escape, M::NONE);
    press(&ctx, &mut app, &mut t, egui::Key::Escape, M::NONE);
    assert!(app.history.edit.is_none());
    assert_eq!(text(&app, ids[3]).as_deref(), Some("delta"));
}

/// With Settings folding the pins, History shows one line, "Pinned (3)", that opens them; a
/// search and the Pinned filter show them anyway; the keys walk only what is shown.
#[test]
fn folded_pins_are_one_line_that_opens_them() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = pinned(&ctx);
    app.store.lock_or_recover().settings.collapse_pins = true;
    app.history.selected = Some(ids[3]);
    let nodes = frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
    assert!(has(&nodes, "Pinned (3)"), "{}", st::spoken(&nodes));
    assert!(!has(&nodes, "alpha") && has(&nodes, "delta"));
    assert_eq!(app.history.visible, [ids[3], ids[4]]);
    // A click on the line opens them.
    let at = nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Pinned (3)"))
        .and_then(|(_, n)| n.bounds())
        .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
        .unwrap();
    frame_mods(
        &ctx,
        &mut app,
        1.1,
        M::NONE,
        vec![
            egui::Event::PointerMoved(at),
            button(at, true),
            button(at, false),
        ],
    );
    let nodes = frame_mods(&ctx, &mut app, 1.2, M::NONE, vec![]);
    assert!(app.history.pins_open);
    assert!(has(&nodes, "alpha") && has(&nodes, "charlie"));
    assert_eq!(
        app.history.visible,
        [ids[0], ids[1], ids[2], ids[3], ids[4]]
    );
    // Folded again, a search shows the pins that match.
    app.history.pins_open = false;
    app.history.search = "alp".into();
    let nodes = frame_mods(&ctx, &mut app, 1.3, M::NONE, vec![]);
    assert!(has(&nodes, "alpha"));
    app.history.search.clear();
    app.history.filter = crate::history_ui::Filter::Pinned;
    let nodes = frame_mods(&ctx, &mut app, 1.4, M::NONE, vec![]);
    assert!(has(&nodes, "alpha") && has(&nodes, "bravo") && has(&nodes, "charlie"));
    // The setting off: the pins are listed at the top, as before.
    app.history.filter = crate::history_ui::Filter::All;
    app.store.lock_or_recover().settings.collapse_pins = false;
    let nodes = frame_mods(&ctx, &mut app, 1.5, M::NONE, vec![]);
    assert!(has(&nodes, "alpha") && !has(&nodes, "Pinned (3)"));
}
