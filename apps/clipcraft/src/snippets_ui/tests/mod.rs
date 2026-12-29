pub(crate) mod screen;

use self::screen::*;
use crate::app::{ShelfApp, Tab};
use crate::shortcuts::RecKey;
use crate::sync::LockExt;
use eframe::egui;

fn draw(app: &mut ShelfApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    app.snippets_tab(ui, ctx);
}

/// #247: ⌘F puts the focus in the search box and selects its text, from a row too.
#[test]
fn find_focuses_and_selects_the_search_box() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    app.snippets.search = "greet".into();
    let id = super::snippet_search_id();
    frame(&ctx, &mut app, 1.0, vec![], draw);
    ctx.memory_mut(|m| m.surrender_focus(id));
    frame(&ctx, &mut app, 1.1, vec![], draw);
    assert!(!ctx.memory(|m| m.has_focus(id)), "the focus is off the box");
    frame(
        &ctx,
        &mut app,
        1.2,
        vec![find_press(egui::Modifiers::NONE)],
        draw,
    );
    assert!(all_selected(&ctx, id, "greet"));
    assert_eq!(app.snippets.search, "greet", "the query stays as it was");
    // The folder in view does not change.
    assert!(!app.snippets.all);
}

// ---------------------------------------------------------------- several snippets (#248)

/// A folder "Mine" with snippets A, B, C, D (text "alpha", …), selected on the Snippets
/// screen; returns their ids.
fn four(ctx: &egui::Context) -> (ShelfApp, Vec<u64>) {
    let mut app = app(ctx, Tab::Snippets);
    let ids = {
        let mut s = app.store.lock_or_recover();
        s.folders.clear();
        let f = s.new_id();
        s.folders.push(crate::store::Folder {
            id: f,
            name: "Mine".into(),
            enabled: true,
            ..Default::default()
        });
        let ids: Vec<u64> = [
            ("A", "alpha"),
            ("B", "bravo"),
            ("C", "charlie"),
            ("D", "delta"),
        ]
        .iter()
        .map(|(t, c)| s.add_text_snippet(Some(f), t, c))
        .collect();
        app.snippets.sel_folder = Some(f);
        app.snippets.all = false;
        app.snippets.sel_snippet = Some(ids[0]);
        ids
    };
    (app, ids)
}

/// One frame with `mods` held down (the pointer reads them from the raw input).
fn frame_mods(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    t: f64,
    mods: egui::Modifiers,
    events: Vec<egui::Event>,
) -> Nodes {
    // The held keys come first, as the window system reports them.
    let mut all = vec![egui::Event::ModifiersChanged(mods)];
    all.extend(events);
    let mut input = crate::theme::tests::a11y_check::input(all);
    input.time = Some(t);
    let c = ctx.clone();
    let mut out = ctx.run_ui(input, |ui| {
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

/// The middle of the row read as `label`.
fn row_center(nodes: &Nodes, label: &str) -> egui::Pos2 {
    // A picked row is read as "C, 2 of 3 selected".
    let b = nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::accesskit::Role::ListItem)
        .find(|(_, n)| {
            n.label()
                .is_some_and(|l| l == label || l.starts_with(&format!("{label},")))
        })
        .and_then(|(_, n)| n.bounds())
        .unwrap();
    egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
}

/// Click the row named `label` with `mods` held; the next frame shows the result.
fn click_row(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    t: &mut f64,
    label: &str,
    mods: egui::Modifiers,
) -> Nodes {
    let nodes = frame_mods(ctx, app, *t, mods, vec![]);
    let at = row_center(&nodes, label);
    *t += 0.1;
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: mods,
    };
    frame_mods(
        ctx,
        app,
        *t,
        mods,
        vec![egui::Event::PointerMoved(at), button(true), button(false)],
    );
    *t += 0.1;
    frame_mods(ctx, app, *t, egui::Modifiers::NONE, vec![])
}

fn key_with(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// #374: pasting a snippet with a field, through the whole window with the snippet open in
/// the editor, asks for the field, pastes the filled text, and leaves the snippet as it was:
/// it still has its field, and asks again next time.
#[test]
fn pasting_a_snippet_with_a_field_keeps_the_field() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    app.store
        .lock_or_recover()
        .snippet_mut(ids[0])
        .unwrap()
        .content = "Hi {ask:Name}".into();
    let mut f = eframe::Frame::_new_kittest();
    let mut t = 1.0;
    let mut whole = |app: &mut ShelfApp, events: Vec<egui::Event>| {
        let mut input = crate::theme::tests::a11y_check::input(events);
        t += 0.1;
        input.time = Some(t);
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut f));
        out.textures_delta.clear();
        out.platform_output
            .accesskit_update
            .take()
            .map(|u| u.nodes)
            .unwrap_or_default()
    };
    for round in 0..2 {
        let mut nodes = Vec::new();
        for _ in 0..3 {
            nodes = whole(&mut app, vec![]);
        }
        // Into the snippet's text, as a person reading it before pasting would.
        let text = named(&nodes, "Text");
        whole(&mut app, vec![click(text)]);
        whole(&mut app, vec![]);
        // Paste it: the window's paste key for the selected snippet.
        whole(&mut app, vec![key_with(egui::Key::Enter, M::COMMAND)]);
        for _ in 0..3 {
            whole(&mut app, vec![]);
        }
        if !app.ask_open() {
            // ⌘Enter is not the paste key here: use the row.
            let nodes = whole(&mut app, vec![]);
            let at = row_center(&nodes, "A");
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: M::NONE,
            };
            whole(
                &mut app,
                vec![egui::Event::PointerMoved(at), button(true), button(false)],
            );
            whole(&mut app, vec![button(true), button(false)]);
            for _ in 0..3 {
                whole(&mut app, vec![]);
            }
        }
        assert!(app.ask_open(), "round {round}: the field is asked for");
        whole(&mut app, vec![egui::Event::Text("Zoë".into())]);
        whole(&mut app, vec![key_with(egui::Key::Enter, M::NONE)]);
        for _ in 0..3 {
            whole(&mut app, vec![]);
        }
        assert!(!app.ask_open(), "round {round}");
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("Hi Zoë"),
            "round {round}"
        );
        let content = app
            .store
            .lock_or_recover()
            .snippet(ids[0])
            .unwrap()
            .1
            .content
            .clone();
        assert_eq!(
            content, "Hi {ask:Name}",
            "round {round}: the snippet keeps its field"
        );
    }
}

/// Shift-click picks a range, ⌘-click (Ctrl-click) adds one, and clicking it again takes it
/// out; picking it again puts it at the end. A plain click is only that row.
#[test]
fn shift_click_picks_a_range_and_command_click_toggles() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "B", M::NONE);
    assert!(
        app.snippets.picks.ids().is_empty(),
        "a plain click picks nothing extra"
    );
    assert_eq!(app.snippets.sel_snippet, Some(ids[1]));
    click_row(&ctx, &mut app, &mut t, "D", M::SHIFT);
    assert_eq!(app.snippets.picks.ids(), [ids[1], ids[2], ids[3]]);
    let nodes = click_row(&ctx, &mut app, &mut t, "C", M::COMMAND);
    assert_eq!(app.snippets.picks.ids(), [ids[1], ids[3]]);
    // The rows say their place, and the count is announced.
    assert!(has(&nodes, "B, 1 of 2 selected"), "{}", spoken(&nodes));
    assert!(has(&nodes, "D, 2 of 2 selected"));
    assert!(has(&nodes, "2 selected"));
    click_row(&ctx, &mut app, &mut t, "C", M::COMMAND);
    assert_eq!(
        app.snippets.picks.ids(),
        [ids[1], ids[3], ids[2]],
        "again: at the end"
    );
    click_row(&ctx, &mut app, &mut t, "A", M::NONE);
    assert!(
        app.snippets.picks.ids().is_empty(),
        "a plain click clears the picks"
    );
    assert_eq!(app.snippets.sel_snippet, Some(ids[0]));
}

/// ⇧↑ ⇧↓ grow and shrink a range; ⌘↓ (Ctrl) moves without changing it and the toggle key
/// adds the row the focus reached; a plain arrow picks only that row.
#[test]
fn keys_pick_a_range_move_and_toggle() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let mut t = 1.0;
    let mut press = |app: &mut ShelfApp, key, mods| {
        t += 0.1;
        frame_mods(&ctx, app, t, M::NONE, vec![key_with(key, mods)]);
    };
    frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
    press(&mut app, egui::Key::ArrowDown, M::SHIFT);
    press(&mut app, egui::Key::ArrowDown, M::SHIFT);
    assert_eq!(app.snippets.picks.ids(), [ids[0], ids[1], ids[2]]);
    press(&mut app, egui::Key::ArrowUp, M::SHIFT);
    assert_eq!(app.snippets.picks.ids(), [ids[0], ids[1]]);
    press(&mut app, egui::Key::ArrowUp, M::SHIFT);
    assert!(
        app.snippets.picks.ids().is_empty(),
        "back to one row: nothing extra"
    );
    assert_eq!(app.snippets.sel_snippet, Some(ids[0]));
    // A plain arrow moves and picks only that row.
    press(&mut app, egui::Key::ArrowDown, M::NONE);
    assert_eq!(app.snippets.sel_snippet, Some(ids[1]));
    // ⌘↓ twice, then the toggle key: B stays picked and D joins it.
    press(&mut app, egui::Key::ArrowDown, M::COMMAND);
    press(&mut app, egui::Key::ArrowDown, M::COMMAND);
    assert_eq!(app.snippets.sel_snippet, Some(ids[3]));
    assert_eq!(
        app.snippets.picks.ids(),
        [ids[1]],
        "the row it left stays picked"
    );
    let (mods, key) = crate::keys::toggle_keys();
    press(&mut app, key, mods);
    assert_eq!(app.snippets.picks.ids(), [ids[1], ids[3]]);
    press(&mut app, key, mods);
    assert_eq!(app.snippets.picks.ids(), [ids[1]], "toggled off again");
}

/// The toggle key doesn't toggle while the search box has the focus, on every system (⇧Space
/// types a space there; it was Ctrl+Space outside the Mac before Q3 of docs/specs/shortcuts.md);
/// Space itself never does anything to the picks.
#[test]
fn the_toggle_key_leaves_the_search_box_alone() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = four(&ctx);
    frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
    ctx.memory_mut(|m| m.request_focus(super::snippet_search_id()));
    frame_mods(&ctx, &mut app, 1.1, M::NONE, vec![]);
    let (mods, key) = crate::keys::toggle_keys();
    frame_mods(&ctx, &mut app, 1.2, M::NONE, vec![key_with(key, mods)]);
    assert!(app.snippets.picks.ids().is_empty());
    frame_mods(
        &ctx,
        &mut app,
        1.3,
        M::NONE,
        vec![key_with(egui::Key::Space, M::NONE)],
    );
    assert!(app.snippets.picks.len() <= 1, "Space alone never picks");
}

/// Enter pastes the picks joined in pick order with Settings' separator; ⌘Enter only copies;
/// each snippet fills its own placeholders; the joined text is not a History item, each
/// snippet is one (#373).
#[test]
fn enter_pastes_the_picks_joined_in_pick_order() {
    use clipcraft_selection::JoinSeparator as J;
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "C", M::NONE);
    click_row(&ctx, &mut app, &mut t, "A", M::COMMAND);
    click_row(&ctx, &mut app, &mut t, "D", M::COMMAND);
    assert_eq!(app.snippets.picks.ids(), [ids[2], ids[0], ids[3]]);
    let clips = app.store.lock_or_recover().clips.len();
    for (sep, want) in [
        (J::NewLine, "charlie\nalpha\ndelta"),
        (J::BlankLine, "charlie\n\nalpha\n\ndelta"),
        (J::Space, "charlie alpha delta"),
        (J::Nothing, "charliealphadelta"),
    ] {
        app.store.lock_or_recover().settings.join_separator = sep;
        t += 0.1;
        frame_mods(
            &ctx,
            &mut app,
            t,
            M::NONE,
            vec![key_with(egui::Key::Enter, M::COMMAND)],
        );
        assert_eq!(app.clipboard.last_text.as_deref(), Some(want), "{sep:?}");
        assert_eq!(app.snippets.picks.len(), 3, "the picks stay after a copy");
    }
    let s = app.store.lock_or_recover();
    assert_eq!(
        s.clips.len(),
        clips + 3,
        "the joined text is not a History item: each snippet is one, once however often it is pasted"
    );
    assert!(
        s.clips
            .iter()
            .all(|c| c.text() != Some("charlie\nalpha\ndelta")),
        "no joined item"
    );
    drop(s);
    // Enter pastes (here: copies, as in a check picture); each use counts for each snippet
    // (four copies above and this one).
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![key_with(egui::Key::Enter, M::NONE)],
    );
    let uses = app.store.lock_or_recover().snippet(ids[0]).unwrap().1.uses;
    assert_eq!(uses, 5);
}

#[test]
fn each_snippet_fills_its_own_placeholders_in_a_joined_paste() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    {
        let mut s = app.store.lock_or_recover();
        s.snippet_mut(ids[0]).unwrap().content = "Day {date}".into();
        s.snippet_mut(ids[1]).unwrap().content = "At {time}".into();
    }
    app.use_snippets_joined(&ctx, &[ids[1], ids[0]], crate::app::How::CopyOnly);
    let text = app.clipboard.last_text.clone().unwrap();
    let (first, second) = text.split_once('\n').unwrap();
    assert!(
        first.starts_with("At ") && !first.contains('{'),
        "the first snippet's {{time}} is filled in"
    );
    assert!(
        second.starts_with("Day ") && !second.contains('{'),
        "the second snippet's {{date}} is filled in"
    );
}

/// A picture can't be joined into text: it is left out and the toast says so.
#[test]
fn pictures_are_left_out_of_a_joined_paste() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    app.store
        .lock_or_recover()
        .snippet_mut(ids[1])
        .unwrap()
        .image = Some((2, 2));
    app.use_snippets_joined(&ctx, &[ids[0], ids[1], ids[2]], crate::app::How::CopyOnly);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("alpha\ncharlie"));
    let msg = app
        .toasts
        .current
        .as_ref()
        .map(|t| t.msg.clone())
        .unwrap_or_default();
    assert!(msg.contains("picture"), "{msg}");
    // Only pictures: nothing is written.
    let writes = app.clipboard.writes;
    app.use_snippets_joined(&ctx, &[ids[1]], crate::app::How::CopyOnly);
    assert_eq!(app.clipboard.writes, writes);
}

/// ⌘⌫ asks once for all of them; the second one deletes them all; one Undo brings every one
/// back in its place.
#[test]
fn deleting_several_asks_once_and_one_undo_restores_them() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "B", M::NONE);
    click_row(&ctx, &mut app, &mut t, "D", M::COMMAND);
    let del = || key_with(egui::Key::Backspace, M::COMMAND);
    t += 0.1;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![del()]);
    assert!(app.snippets.confirm_delete_multi, "the first press asks");
    assert!(has(
        &nodes,
        "Delete these 2 snippets? You can undo it for a few seconds."
    ));
    assert_eq!(folder(&app).snippets.len(), 4);
    t += 0.1;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![del()]);
    let left: Vec<u64> = folder(&app).snippets.iter().map(|s| s.id).collect();
    assert_eq!(left, [ids[0], ids[2]]);
    assert!(app.snippets.picks.ids().is_empty());
    assert!(app.toasts.undo.is_some(), "Undo is offered");
    assert_eq!(
        app.toasts.undo.as_ref().unwrap().deleted.label(),
        "2 snippets deleted"
    );
    app.undo_delete(&ctx);
    let back: Vec<u64> = folder(&app).snippets.iter().map(|s| s.id).collect();
    assert_eq!(back, ids, "every one is back, in its place");
}

/// Cancelling the question keeps everything; Esc cancels it without clearing the picks.
#[test]
fn esc_clears_the_picks_before_anything_else() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = four(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "A", M::NONE);
    click_row(&ctx, &mut app, &mut t, "C", M::SHIFT);
    assert!(app.snippets.picks.is_multi());
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![key_with(egui::Key::Backspace, M::COMMAND)],
    );
    assert!(app.snippets.confirm_delete_multi);
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![key_with(egui::Key::Escape, M::NONE)],
    );
    assert!(
        !app.snippets.confirm_delete_multi,
        "Esc answers the question"
    );
    assert!(app.snippets.picks.is_multi(), "and leaves the picks");
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![key_with(egui::Key::Escape, M::NONE)],
    );
    assert!(
        app.snippets.picks.ids().is_empty(),
        "the next Esc clears them"
    );
}

/// The picks follow the list: a search that hides a picked snippet drops it.
#[test]
fn a_snippet_the_search_hides_is_no_longer_picked() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "A", M::NONE);
    click_row(&ctx, &mut app, &mut t, "C", M::SHIFT);
    assert_eq!(app.snippets.picks.len(), 3);
    app.snippets.search = "charlie".into();
    frame_mods(&ctx, &mut app, 9.0, M::NONE, vec![]);
    assert!(!app.snippets.picks.contains(ids[0]));
}

// ---------------------------------------------------------------- moving snippets (#249)

/// The titles of the first folder's snippets, in their stored order.
fn order(app: &ShelfApp) -> Vec<String> {
    let s = app.store.lock_or_recover();
    s.folders[0]
        .snippets
        .iter()
        .map(|x| x.title.clone())
        .collect()
}

fn button(at: egui::Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Press on the row `from`, hold a moment, move to height `y` (and on to `then`, if given),
/// and let go there when `release`. Returns the frames' time after it.
fn drag_row(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    t: &mut f64,
    from: &str,
    moves: &[f32],
    release: bool,
) {
    let nodes = frame_mods(ctx, app, *t, egui::Modifiers::NONE, vec![]);
    let a = row_center(&nodes, from);
    let p = egui::PointerButton::Primary;
    let mut go = |app: &mut ShelfApp, events: Vec<egui::Event>| {
        *t += 0.1;
        frame_mods(ctx, app, *t, egui::Modifiers::NONE, events);
    };
    go(app, vec![egui::Event::PointerMoved(a), button(a, p, true)]);
    go(app, vec![]);
    let mut at = a;
    for y in moves {
        at = egui::pos2(a.x, *y);
        go(app, vec![egui::Event::PointerMoved(at)]);
        go(app, vec![]);
    }
    if release {
        go(app, vec![button(at, p, false)]);
        go(app, vec![]);
    }
}

/// The height of the lower edge of the row `label`.
fn row_bottom(nodes: &Nodes, label: &str) -> f32 {
    let at = row_center(nodes, label);
    at.y + 15.0
}

/// Dragging a row below another puts it there, in the folder's order, saved; one Undo puts
/// it back; a screen reader hears the place.
#[test]
fn dragging_a_row_down_moves_it_and_one_undo_puts_it_back() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = four(&ctx);
    let mut t = 1.0;
    let nodes = frame_mods(&ctx, &mut app, t, egui::Modifiers::NONE, vec![]);
    let y = row_bottom(&nodes, "C") + 2.0;
    app.store.lock_or_recover().dirty = false;
    drag_row(&ctx, &mut app, &mut t, "A", &[y], true);
    assert_eq!(order(&app), ["B", "C", "A", "D"]);
    assert!(app.store.lock_or_recover().dirty, "the order is saved");
    assert_eq!(
        app.toasts.undo.as_ref().unwrap().deleted.label(),
        "Moved “A”"
    );
    let nodes = frame_mods(&ctx, &mut app, t + 0.1, egui::Modifiers::NONE, vec![]);
    assert!(
        has(&nodes, "Moved to position 3 of 4"),
        "{}",
        spoken(&nodes)
    );
    app.undo_delete(&ctx);
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    assert!(app.toasts.undo.is_none());
}

#[test]
fn dragging_a_row_up_to_the_top() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = four(&ctx);
    let mut t = 1.0;
    let nodes = frame_mods(&ctx, &mut app, t, egui::Modifiers::NONE, vec![]);
    let y = row_center(&nodes, "A").y - 10.0;
    drag_row(
        &ctx,
        &mut app,
        &mut t,
        "D",
        &[row_center(&nodes, "B").y, y],
        true,
    );
    assert_eq!(order(&app), ["D", "A", "B", "C"]);
}

/// Esc while dragging cancels: the row stays where it was, even after the pointer is let go
/// somewhere else.
#[test]
fn esc_cancels_a_drag() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = four(&ctx);
    let mut t = 1.0;
    let nodes = frame_mods(&ctx, &mut app, t, egui::Modifiers::NONE, vec![]);
    let y = row_bottom(&nodes, "D") + 2.0;
    drag_row(&ctx, &mut app, &mut t, "A", &[y], false);
    assert!(app.snippets.dnd.drag.is_some(), "the row is lifted");
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        egui::Modifiers::NONE,
        vec![key_with(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    t += 0.1;
    let at = egui::pos2(100.0, y);
    frame_mods(
        &ctx,
        &mut app,
        t,
        egui::Modifiers::NONE,
        vec![button(at, egui::PointerButton::Primary, false)],
    );
    t += 0.1;
    frame_mods(&ctx, &mut app, t, egui::Modifiers::NONE, vec![]);
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    assert!(app.snippets.dnd.drag.is_none() && app.toasts.undo.is_none());
}

/// With several picked, dragging one of them moves the whole block, in list order.
#[test]
fn dragging_one_of_several_picked_moves_the_block() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "A", M::NONE);
    click_row(&ctx, &mut app, &mut t, "B", M::SHIFT);
    assert_eq!(app.snippets.picks.ids(), [ids[0], ids[1]]);
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    let y = row_bottom(&nodes, "D") + 2.0;
    drag_row(&ctx, &mut app, &mut t, "A", &[y], true);
    assert_eq!(order(&app), ["C", "D", "A", "B"]);
    assert_eq!(
        app.toasts.undo.as_ref().unwrap().deleted.label(),
        "Moved 2 snippets"
    );
    app.undo_delete(&ctx);
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
}

/// Click, double-click and right-click do what they did before the rows could be dragged.
#[test]
fn click_double_click_and_right_click_are_unchanged() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let mut t = 1.0;
    // A click selects.
    click_row(&ctx, &mut app, &mut t, "C", M::NONE);
    assert_eq!(app.snippets.sel_snippet, Some(ids[2]));
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    // A press with a wobble of a few points is still a click.
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    let a = row_center(&nodes, "B");
    let p = egui::PointerButton::Primary;
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![egui::Event::PointerMoved(a), button(a, p, true)],
    );
    t += 0.1;
    let b = a + egui::vec2(0.0, 3.0);
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![egui::Event::PointerMoved(b), button(b, p, false)],
    );
    t += 0.1;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    assert_eq!(
        app.snippets.sel_snippet,
        Some(ids[1]),
        "selected by the click"
    );
    assert!(app.snippets.dnd.drag.is_none() && app.toasts.undo.is_none());
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    // A double click pastes (copies, here) that snippet.
    // (A pause first: clicks within a third of a second of two others count as a triple.)
    t += 1.0;
    let nodes = frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    let d = row_center(&nodes, "D");
    let writes = app.clipboard.writes;
    t += 0.1;
    frame_mods(
        &ctx,
        &mut app,
        t,
        M::NONE,
        vec![
            egui::Event::PointerMoved(d),
            button(d, p, true),
            button(d, p, false),
        ],
    );
    t += 0.02;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![button(d, p, true)]);
    t += 0.02;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![button(d, p, false)]);
    t += 0.1;
    frame_mods(&ctx, &mut app, t, M::NONE, vec![]);
    assert_eq!(app.clipboard.writes, writes + 1, "one paste");
    assert_eq!(app.clipboard.last_text.as_deref(), Some("delta"));
    // A right click opens the menu: Paste, Copy only, then the moves.
    let nodes = frame_mods(&ctx, &mut app, t + 0.5, M::NONE, vec![]);
    let a = row_center(&nodes, "A");
    let s = egui::PointerButton::Secondary;
    frame_mods(
        &ctx,
        &mut app,
        t + 0.6,
        M::NONE,
        vec![
            egui::Event::PointerMoved(a),
            button(a, s, true),
            button(a, s, false),
        ],
    );
    let nodes = frame_mods(&ctx, &mut app, t + 0.7, M::NONE, vec![]);
    let uses: &[&str] = if crate::platform::PASTES {
        &["Paste", "Copy only"]
    } else {
        &["Copy"]
    };
    for item in uses.iter().copied().chain([
        "Move up",
        "Move down",
        "Move to top",
        "Move to bottom",
        "Move to folder",
    ]) {
        assert!(
            has(&nodes, crate::i18n::t(item)),
            "the menu lacks {item}: {}",
            spoken(&nodes)
        );
    }
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
}

/// ⌥↑ ⌥↓ move the selected snippet from the list, never from a text field.
#[test]
fn option_arrows_move_the_snippet_from_the_list_not_a_text_field() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    app.snippets.sel_snippet = Some(ids[1]);
    frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
    frame_mods(
        &ctx,
        &mut app,
        1.1,
        M::NONE,
        vec![key_with(egui::Key::ArrowDown, M::ALT)],
    );
    assert_eq!(order(&app), ["A", "C", "B", "D"]);
    assert_eq!(
        app.snippets.sel_snippet,
        Some(ids[1]),
        "the snippet stays selected"
    );
    let nodes = frame_mods(&ctx, &mut app, 1.2, M::NONE, vec![]);
    assert!(has(&nodes, "Moved to position 3 of 4"));
    frame_mods(
        &ctx,
        &mut app,
        1.3,
        M::NONE,
        vec![key_with(egui::Key::ArrowUp, M::ALT)],
    );
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    // At the top ⌥↑ does nothing more.
    frame_mods(
        &ctx,
        &mut app,
        1.4,
        M::NONE,
        vec![key_with(egui::Key::ArrowUp, M::ALT)],
    );
    frame_mods(
        &ctx,
        &mut app,
        1.5,
        M::NONE,
        vec![key_with(egui::Key::ArrowUp, M::ALT)],
    );
    assert_eq!(
        order(&app),
        ["B", "A", "C", "D"],
        "one more place up, then it stops"
    );
    frame_mods(
        &ctx,
        &mut app,
        1.6,
        M::NONE,
        vec![key_with(egui::Key::ArrowUp, M::ALT)],
    );
    assert_eq!(order(&app), ["B", "A", "C", "D"]);
    // From a text field (the search box, here) the keys edit text: nothing moves.
    ctx.memory_mut(|m| m.request_focus(super::snippet_search_id()));
    frame_mods(&ctx, &mut app, 1.7, M::NONE, vec![]);
    frame_mods(
        &ctx,
        &mut app,
        1.8,
        M::NONE,
        vec![key_with(egui::Key::ArrowDown, M::ALT)],
    );
    assert_eq!(order(&app), ["B", "A", "C", "D"]);
}

/// In All and while searching the order shown is not the stored one: no reordering, and the
/// key says why.
#[test]
fn reordering_is_off_in_all_and_while_searching() {
    use egui::Modifiers as M;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    app.snippets.sel_snippet = Some(ids[1]);
    app.snippets.search = "a".into(); // matches alpha, bravo, charlie, delta
    frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
    frame_mods(
        &ctx,
        &mut app,
        1.1,
        M::NONE,
        vec![key_with(egui::Key::ArrowDown, M::ALT)],
    );
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    let msg = app
        .toasts
        .current
        .as_ref()
        .map(|t| t.msg.clone())
        .unwrap_or_default();
    assert_eq!(msg, "Open a folder and clear the search to reorder");
    app.snippets.search.clear();
    app.snippets.all = true;
    frame_mods(&ctx, &mut app, 1.2, M::NONE, vec![]);
    frame_mods(
        &ctx,
        &mut app,
        1.3,
        M::NONE,
        vec![key_with(egui::Key::ArrowDown, M::ALT)],
    );
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    // The right-click menu's moves are disabled and say why; Move to folder stays.
    let nodes = frame_mods(&ctx, &mut app, 1.4, M::NONE, vec![]);
    let a = row_center(&nodes, "Mine › A");
    let s = egui::PointerButton::Secondary;
    frame_mods(
        &ctx,
        &mut app,
        1.5,
        M::NONE,
        vec![
            egui::Event::PointerMoved(a),
            button(a, s, true),
            button(a, s, false),
        ],
    );
    let nodes = frame_mods(&ctx, &mut app, 1.6, M::NONE, vec![]);
    let up = named(&nodes, "Move up");
    let disabled = |id| {
        nodes
            .iter()
            .find(|(i, _)| *i == id)
            .is_some_and(|(_, n)| n.is_disabled())
    };
    assert!(disabled(up), "Move up is disabled in All");
    assert!(
        !disabled(named(&nodes, "Move to folder")),
        "Move to folder still works"
    );
}

/// The menu's "Move to top" and a move to another folder, each with one Undo.
#[test]
fn moving_through_the_commands_can_be_undone() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let fid = app.snippets.sel_folder.unwrap();
    assert!(app.reorder_snippets(&ctx, fid, &[ids[3]], crate::reorder::MoveTo::Top));
    assert_eq!(order(&app), ["D", "A", "B", "C"]);
    app.undo_delete(&ctx);
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    let other = {
        let mut s = app.store.lock_or_recover();
        let o = s.new_id();
        s.folders.push(crate::store::Folder {
            id: o,
            name: "Other".into(),
            enabled: true,
            ..Default::default()
        });
        o
    };
    assert!(app.move_snippets_to_folder(&ctx, &[ids[0], ids[2]], other));
    assert_eq!(order(&app), ["B", "D"]);
    assert_eq!(
        app.store
            .lock_or_recover()
            .folders
            .last()
            .unwrap()
            .snippets
            .len(),
        2
    );
    assert_eq!(
        app.toasts.undo.as_ref().unwrap().deleted.label(),
        "Moved 2 snippets"
    );
    app.undo_delete(&ctx);
    assert_eq!(order(&app), ["A", "B", "C", "D"]);
    // Nothing moves when it can't: the same folder, no such folder.
    assert!(!app.move_snippets_to_folder(&ctx, &[ids[0]], fid));
    assert!(!app.reorder_snippets(&ctx, fid, &[ids[0]], crate::reorder::MoveTo::Top));
}

/// The selected folder (the sample data starts on "Replies", which has a shortcut).
fn folder(app: &ShelfApp) -> crate::store::Folder {
    let id = app.snippets.sel_folder.unwrap();
    app.store
        .lock_or_recover()
        .folders
        .iter()
        .find(|f| f.id == id)
        .cloned()
        .unwrap()
}

fn folder_named(app: &ShelfApp, id: u64) -> String {
    app.store
        .lock_or_recover()
        .folders
        .iter()
        .find(|f| f.id == id)
        .map(|f| f.name.clone())
        .unwrap()
}

/// Open the Folder pop-over with its "···" button, and let it lay itself out.
fn open_popover(ctx: &egui::Context, app: &mut ShelfApp, t: &mut f64) -> Nodes {
    let nodes = frame(ctx, app, *t, vec![], draw);
    let more = named(&nodes, crate::i18n::t("Folder options"));
    *t += 0.1;
    frame(ctx, app, *t, vec![click(more)], draw);
    *t += 0.1;
    let nodes = frame(ctx, app, *t, vec![], draw);
    assert!(
        super::popover_open(ctx),
        "the ··· button opens the Folder pop-over"
    );
    nodes
}

/// #360: renaming a folder an AI tool made clears its mark (and so the notice about its name);
/// saving the same name does not.
#[test]
fn renaming_a_tool_folder_clears_its_mark() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let id = folder(&app).id;
    app.edit_folder(id, |f| {
        f.origin = Some(clipcraft_model::Origin::ai("Tool", "c1", 5));
    });
    let same = folder(&app).name.clone();
    app.rename_folder(id, &same);
    assert!(folder(&app).made_by_ai());
    app.rename_folder(id, "A new name");
    assert!(!folder(&app).made_by_ai());
    assert_eq!(folder(&app).name, "A new name");
}

/// The Folder pop-over: its switch shows or hides the folder; a typed name is committed on
/// Enter and on a click outside, and dropped on Esc; All snippets keeps Import… / Export…
/// (and no Delete folder).
#[test]
fn folder_popover_actions() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let mut t = 1.0;
    let nodes = open_popover(&ctx, &mut app, &mut t);
    let before = folder(&app);
    assert!(before.enabled);
    for name in ["Import…", "Export…", "Delete folder", "Folder name"] {
        assert!(has(&nodes, crate::i18n::t(name)), "the pop-over has {name}");
    }
    let switch = if cfg!(target_os = "macos") {
        "Show in the menu-bar menu and the snippets pop-up"
    } else {
        "Show in the tray menu and the snippets pop-up"
    };
    t += 0.1;
    frame(
        &ctx,
        &mut app,
        t,
        vec![click(named(&nodes, crate::i18n::t(switch)))],
        draw,
    );
    assert!(
        !folder(&app).enabled,
        "the checkbox hides the folder from the menus"
    );
    assert!(super::popover_open(&ctx), "and the pop-over stays open");

    // Type a new name into the field (select all, then type).
    let type_name = |app: &mut ShelfApp, t: &mut f64, nodes: &Nodes, text: &str| {
        let field = named(nodes, crate::i18n::t("Folder name"));
        let focus = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: field,
            data: None,
        });
        *t += 0.1;
        frame(&ctx, app, *t, vec![focus], draw);
        let select_all = egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        *t += 0.1;
        frame(
            &ctx,
            app,
            *t,
            vec![select_all, egui::Event::Text(text.to_string())],
            draw,
        );
    };
    // Esc cancels a rename: the typed name is dropped and the pop-over closes.
    let nodes = frame(&ctx, &mut app, t, vec![], draw);
    type_name(&mut app, &mut t, &nodes, "Typo");
    assert_eq!(
        folder(&app).name,
        before.name,
        "nothing is saved while typing"
    );
    t += 0.1;
    frame(&ctx, &mut app, t, vec![key(egui::Key::Escape)], draw);
    assert!(!super::popover_open(&ctx), "Esc closes it");
    assert_eq!(
        folder(&app).name,
        before.name,
        "Esc doesn't save the typed name"
    );
    // Enter commits it, and the pop-over stays open.
    let nodes = open_popover(&ctx, &mut app, &mut t);
    assert!(
        has(&nodes, &before.name),
        "the field shows the saved name again, not the cancelled one"
    );
    type_name(&mut app, &mut t, &nodes, "Answers");
    t += 0.1;
    frame(&ctx, &mut app, t, vec![key(egui::Key::Enter)], draw);
    assert_eq!(folder(&app).name, "Answers", "Enter commits the name");
    assert!(super::popover_open(&ctx));
    // A click outside commits it too.
    t += 0.1;
    let nodes = frame(&ctx, &mut app, t, vec![], draw);
    type_name(&mut app, &mut t, &nodes, "Replies 2");
    t += 0.1;
    frame(
        &ctx,
        &mut app,
        t,
        pointer_click(egui::pos2(300.0, 560.0)),
        draw,
    );
    assert!(!super::popover_open(&ctx), "a click outside closes it");
    assert_eq!(folder(&app).name, "Replies 2", "and keeps the typed name");
    // An empty name keeps the old one.
    ctx.data_mut(|d| d.insert_temp(super::folders::rename_key(), (before.id, "   ".to_string())));
    app.commit_folder_name(&ctx, false);
    assert_eq!(folder(&app).name, "Replies 2");
    // A name typed for one folder goes to that folder, even if another is in view by the
    // time the pop-over closes.
    let other = app
        .store
        .lock_or_recover()
        .folders
        .iter()
        .find(|f| f.id != before.id)
        .map(|f| f.id)
        .unwrap();
    open_popover(&ctx, &mut app, &mut t);
    ctx.data_mut(|d| {
        d.insert_temp(
            super::folders::rename_key(),
            (before.id, "Kept".to_string()),
        )
    });
    app.snippets.sel_folder = Some(other);
    t += 0.1;
    frame(
        &ctx,
        &mut app,
        t,
        pointer_click(egui::pos2(300.0, 560.0)),
        draw,
    );
    assert_eq!(folder_named(&app, before.id), "Kept");
    assert_ne!(folder_named(&app, other), "Kept");
    app.snippets.sel_folder = Some(before.id);

    // All snippets: Import… and Export…, no folder name and no Delete folder.
    app.snippets.all = true;
    let nodes = open_popover(&ctx, &mut app, &mut t);
    assert!(has(&nodes, crate::i18n::t("Import…")) && has(&nodes, crate::i18n::t("Export…")));
    assert!(
        !has(&nodes, crate::i18n::t("Delete folder"))
            && !has(&nodes, crate::i18n::t("Folder name"))
    );
}

/// Spec §8.1, phase 5: the pop-over stays open while its shortcut is recorded (a click
/// outside or Esc only stops the recording), and the global shortcuts come back once it
/// closes.
#[test]
fn folder_popover_stays_open_while_recording() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let mut t = 1.0;
    let id = folder(&app).id;
    open_popover(&ctx, &mut app, &mut t);
    // Start recording (as a click on the shortcut box does).
    app.recorder.key = Some(RecKey::Folder(id));
    app.recorder.alive = true;
    t += 0.1;
    frame(&ctx, &mut app, t, vec![], draw);
    assert!(
        app.recorder.suspended,
        "global shortcuts are off while recording"
    );
    // A click far outside stops the recording but leaves the pop-over open.
    t += 0.1;
    frame(
        &ctx,
        &mut app,
        t,
        pointer_click(egui::pos2(300.0, 560.0)),
        draw,
    );
    assert!(
        super::popover_open(&ctx),
        "the click that stops recording doesn't close the pop-over"
    );
    assert_eq!(app.recorder.key, None);
    // Esc while recording (the recorder takes it) leaves it open too.
    app.recorder.key = Some(RecKey::Folder(id));
    app.recorder.alive = true;
    t += 0.1;
    frame(&ctx, &mut app, t, vec![key(egui::Key::Escape)], draw);
    assert!(super::popover_open(&ctx));
    // Not recording any more: the next click outside closes it, and the shortcuts resume.
    app.recorder.key = None;
    t += 0.1;
    frame(&ctx, &mut app, t, vec![], draw);
    t += 0.1;
    frame(
        &ctx,
        &mut app,
        t,
        pointer_click(egui::pos2(300.0, 560.0)),
        draw,
    );
    assert!(!super::popover_open(&ctx), "a click outside closes it");
    t += 0.1;
    frame(&ctx, &mut app, t, vec![], draw);
    assert!(
        !app.recorder.suspended,
        "global shortcuts are back once the recorder is gone"
    );
}

/// The recorder in a closed pop-over isn't drawn: the recording stops, so keys are never
/// swallowed with nothing to receive them.
#[test]
fn closing_the_popover_ends_a_recording() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let mut t = 1.0;
    let id = folder(&app).id;
    open_popover(&ctx, &mut app, &mut t);
    app.recorder.key = Some(RecKey::Folder(id));
    app.recorder.alive = true;
    t += 0.1;
    frame(&ctx, &mut app, t, vec![], draw);
    super::set_popover_open(&ctx, false);
    for _ in 0..3 {
        t += 0.1;
        frame(&ctx, &mut app, t, vec![], draw);
    }
    assert_eq!(app.recorder.key, None);
    assert!(!app.recorder.suspended);
}

/// Deleting a folder asks in place first (`02-07`): the first click only asks, Cancel keeps
/// everything, and "Delete folder" in the question deletes it with its snippets.
#[test]
fn delete_folder_asks_in_place_first() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let mut t = 1.0;
    let f = folder(&app);
    assert!(!f.snippets.is_empty());
    let label = crate::i18n::t("Delete folder");
    let nodes = open_popover(&ctx, &mut app, &mut t);
    t += 0.1;
    frame(&ctx, &mut app, t, vec![click(named(&nodes, label))], draw);
    t += 0.1;
    let nodes = frame(&ctx, &mut app, t, vec![], draw);
    assert_eq!(
        app.snippets.confirm_delete_folder,
        Some(f.id),
        "the first click asks"
    );
    assert!(
        app.store
            .lock_or_recover()
            .folders
            .iter()
            .any(|x| x.id == f.id),
        "and deletes nothing"
    );
    assert!(has(
        &nodes,
        crate::i18n::t("Delete this folder and its snippets? You can't undo this.")
    ));
    // Cancel.
    t += 0.1;
    frame(
        &ctx,
        &mut app,
        t,
        vec![click(named(&nodes, crate::i18n::t("Cancel")))],
        draw,
    );
    assert_eq!(app.snippets.confirm_delete_folder, None);
    assert!(super::popover_open(&ctx), "Cancel keeps the pop-over open");
    assert!(
        app.store
            .lock_or_recover()
            .folders
            .iter()
            .any(|x| x.id == f.id)
    );
    // Ask again, then confirm with the question's own button (the lower "Delete folder").
    t += 0.1;
    let nodes = frame(&ctx, &mut app, t, vec![], draw);
    t += 0.1;
    frame(&ctx, &mut app, t, vec![click(named(&nodes, label))], draw);
    t += 0.1;
    let nodes = frame(&ctx, &mut app, t, vec![], draw);
    let buttons = all_named(&nodes, label);
    assert_eq!(
        buttons.len(),
        2,
        "the icon button and the question's confirm"
    );
    t += 0.1;
    frame(&ctx, &mut app, t, vec![click(buttons[1].0)], draw);
    let s = app.store.lock_or_recover();
    assert!(
        !s.folders.iter().any(|x| x.id == f.id),
        "the folder is gone"
    );
    assert!(
        f.snippets.iter().all(|sn| s.snippet(sn.id).is_none()),
        "with its snippets"
    );
    drop(s);
    assert!(!super::popover_open(&ctx), "and its pop-over closed");
}

/// Deleting a snippet asks in place (`02-10`), then offers Undo, which brings it back in its
/// folder with its own shortcut.
#[test]
fn delete_snippet_asks_then_undo_restores_folder_and_shortcut() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let mut t = 1.0;
    let f = folder(&app);
    // The sample snippet with its own shortcut.
    let sn = f
        .snippets
        .iter()
        .find(|s| !s.hotkey.is_empty())
        .cloned()
        .unwrap();
    app.snippets.sel_snippet = Some(sn.id);
    let label = crate::i18n::t("Delete snippet");
    let nodes = frame(&ctx, &mut app, t, vec![], draw);
    t += 0.1;
    frame(&ctx, &mut app, t, vec![click(named(&nodes, label))], draw);
    t += 0.1;
    let nodes = frame(&ctx, &mut app, t, vec![], draw);
    assert_eq!(
        app.snippets.confirm_delete_snippet,
        Some(sn.id),
        "the first click asks"
    );
    assert!(app.store.lock_or_recover().snippet(sn.id).is_some());
    let buttons = all_named(&nodes, label);
    assert_eq!(buttons.len(), 2);
    t += 0.1;
    frame(&ctx, &mut app, t, vec![click(buttons[1].0)], draw);
    assert!(
        app.store.lock_or_recover().snippet(sn.id).is_none(),
        "the question's button deletes it"
    );
    assert!(app.toasts.undo.is_some(), "and Undo is offered");
    app.undo_delete(&ctx);
    let s = app.store.lock_or_recover();
    let (back_folder, back) = s.snippet(sn.id).expect("Undo brings it back");
    assert_eq!(back_folder.id, f.id);
    assert_eq!(back.hotkey, sn.hotkey);
}

/// Snippet rows are read by their title (never their text), and the search still matches
/// the text.
#[test]
fn rows_are_named_by_title_and_search_matches_the_text() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let f = folder(&app);
    let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
    for sn in &f.snippets {
        let id = named(&nodes, &sn.title);
        let n = &nodes.iter().find(|(i, _)| *i == id).unwrap().1;
        assert_eq!(n.role(), egui::accesskit::Role::ListItem);
    }
    let with_text = f
        .snippets
        .iter()
        .find(|s| s.image.is_none() && s.content.len() > 8)
        .unwrap();
    let word = with_text
        .content
        .split_whitespace()
        .find(|w| w.len() > 4 && !with_text.title.contains(*w))
        .unwrap();
    assert!(super::list::snippet_matches(
        with_text,
        &crate::search::Query::new(word, crate::store::SearchMode::Mixed)
    ));
}

/// Export writes ClipCraft's JSON, which Import reads back; a folder's file name is safe.
#[test]
fn export_reads_back_and_names_are_safe() {
    let dir = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/target/test-tmp/snippet-export"
    ));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("one.json");
    let folders = crate::views::demo_store().folders;
    let store = std::sync::Mutex::new(crate::views::demo_store());
    super::transfer::export_to(&path, &store, &folders[..1]).unwrap();
    let back = crate::importer::read_snippets_file(&path).unwrap().folders;
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].name, folders[0].name);
    assert_eq!(back[0].snippets.len(), folders[0].snippets.len());
    assert_eq!(super::transfer::export_file_name("Replies"), "Replies.json");
    assert_eq!(super::transfer::export_file_name("a/b:c"), "a-b-c.json");
    assert_eq!(super::transfer::export_file_name("  "), "snippets.json");
}

/// Export a folder, import the file back from that folder's pop-over or from All
/// snippets: no second folder, no second copy of a snippet, no shortcut used twice.
#[test]
fn export_then_import_never_duplicates() {
    use crate::importer::{Imported, merge_folders};
    let dir = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/target/test-tmp/snippet-reimport"
    ));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("replies.json");
    let store = crate::views::demo_store();
    let first = store.folders[0].clone();
    assert!(
        !first.hotkey.is_empty(),
        "the sample folder has a shortcut to collide with"
    );
    let locked = std::sync::Mutex::new(store);
    super::transfer::export_to(&path, &locked, std::slice::from_ref(&first)).unwrap();
    let mut store = locked.into_inner().unwrap();
    let folders_before = store.folders.len();
    let snippets_before = store.folders[0].snippets.len();
    let shortcuts = |s: &crate::store::Store| {
        let mut all: Vec<String> = s
            .folders
            .iter()
            .flat_map(|f| {
                std::iter::once(f.hotkey.clone())
                    .chain(f.snippets.iter().map(|sn| sn.hotkey.clone()))
            })
            .filter(|h| !h.is_empty())
            .collect();
        let n = all.len();
        all.sort();
        all.dedup();
        (n, all.len())
    };

    // From the folder's own pop-over: merged into it, nothing new.
    let back = crate::importer::read_snippets_file(&path).unwrap();
    let r = merge_folders(&mut store, back, Some(first.id));
    assert_eq!(
        r,
        Imported {
            skipped: snippets_before,
            ..Default::default()
        }
    );
    assert_eq!(store.folders.len(), folders_before);
    assert_eq!(store.folders[0].snippets.len(), snippets_before);

    // From All snippets: the folder of the same name takes it, again nothing new.
    let back = crate::importer::read_snippets_file(&path).unwrap();
    let r = merge_folders(&mut store, back, None);
    assert_eq!((r.new_folders, r.snippets), (0, 0));
    assert_eq!(store.folders.len(), folders_before);
    let (n, distinct) = shortcuts(&store);
    assert_eq!(n, distinct, "no shortcut is assigned twice");

    // Into another folder: the snippets are copied, but their shortcuts are not.
    let other = store.folders[1].id;
    let back = crate::importer::read_snippets_file(&path).unwrap();
    let had_keys = back.folders[0]
        .snippets
        .iter()
        .filter(|sn| !sn.hotkey.is_empty())
        .count();
    let r = merge_folders(&mut store, back, Some(other));
    assert_eq!(r.snippets, snippets_before);
    assert_eq!(r.cleared_shortcuts, had_keys);
    assert_eq!(store.folders.len(), folders_before);
    let (n, distinct) = shortcuts(&store);
    assert_eq!(n, distinct);

    // A renamed copy is a new folder, still without the taken shortcuts.
    let mut renamed = crate::importer::read_snippets_file(&path).unwrap();
    renamed.folders[0].name = "Replies (copy)".into();
    let r = merge_folders(&mut store, renamed, None);
    assert_eq!(r.new_folders, 1);
    assert_eq!(r.cleared_shortcuts, had_keys + 1);
    let (n, distinct) = shortcuts(&store);
    assert_eq!(n, distinct);
    let ids: std::collections::HashSet<u64> = store
        .folders
        .iter()
        .flat_map(|f| std::iter::once(f.id).chain(f.snippets.iter().map(|s| s.id)))
        .collect();
    assert_eq!(
        ids.len(),
        store.folders.len()
            + store
                .folders
                .iter()
                .map(|f| f.snippets.len())
                .sum::<usize>(),
        "fresh ids"
    );
}

/// Security review: every import (Snippets screen and welcome) asks once before the file's
/// shortcuts are turned on, lists them in the question, and registers them only after a yes.
#[test]
fn an_imports_shortcuts_wait_for_one_yes() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("import-ask-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("pack.json");
    let pack = |name: &str| {
        format!(
            r#"[{{"id": 1, "name": "{name}", "enabled": true, "snippets": [
                    {{"id": 1, "title": "paste", "content": "x", "hotkey": "CmdOrCtrl+V"}},
                    {{"id": 2, "title": "Sign-off", "content": "y", "hotkey": "CmdOrCtrl+Alt+Shift+K"}}
                ]}}]"#
        )
    };
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::test_app(&ctx);
    let has = |app: &crate::app::ShelfApp, key: &str| {
        app.store
            .lock_or_recover()
            .folders
            .iter()
            .flat_map(|f| f.snippets.iter())
            .any(|sn| sn.hotkey == key)
    };

    // No: nothing is set, nothing registered.
    std::fs::write(&path, pack("Pack one")).unwrap();
    let applied = app.hotkeys.applied.len();
    let mut asked = Vec::new();
    let r = app
        .import_from(&path, None, |o| {
            asked = o.to_vec();
            false
        })
        .unwrap();
    assert_eq!(asked.len(), 1, "only the usable one is offered");
    let question = super::transfer::turn_on_question(&asked);
    assert!(question.contains("Sign-off"), "{question}");
    assert!(question.contains("trust where the file came from"));
    assert_eq!((r.turned_on, r.refused_shortcuts), (0, 1));
    assert!(!has(&app, "CmdOrCtrl+Alt+Shift+K") && !has(&app, "CmdOrCtrl+V"));
    assert_eq!(app.hotkeys.applied.len(), applied, "nothing registered");

    // Yes: the usable one is set and registered; the refused one never.
    std::fs::write(&path, pack("Pack two")).unwrap();
    let r = app.import_from(&path, None, |_| true).unwrap();
    assert_eq!(r.turned_on, 1);
    assert!(has(&app, "CmdOrCtrl+Alt+Shift+K") && !has(&app, "CmdOrCtrl+V"));
    assert_eq!(app.hotkeys.applied.len(), applied + 1);
    let last = app.hotkeys.applied.last().unwrap();
    assert!(last.iter().any(|(t, _)| t == "CmdOrCtrl+Alt+Shift+K"));
    assert!(!last.iter().any(|(t, _)| t == "CmdOrCtrl+V"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The message after an import, in both languages.
#[test]
fn import_messages_say_what_was_skipped() {
    use crate::i18n::{Language, set_language};
    use crate::importer::{Imported, imported_message};
    set_language(Language::English);
    assert_eq!(
        imported_message(
            &Imported {
                skipped: 3,
                ..Default::default()
            },
            Some("Replies")
        ),
        "Nothing new: those snippets are already here."
    );
    assert_eq!(
        imported_message(
            &Imported {
                snippets: 2,
                skipped: 1,
                ..Default::default()
            },
            Some("Replies")
        ),
        "Added to “Replies”: 2 snippets. 1 was already there and was skipped."
    );
    assert_eq!(
        imported_message(
            &Imported {
                new_folders: 1,
                snippets: 1,
                cleared_shortcuts: 2,
                ..Default::default()
            },
            None
        ),
        "Added 1 folder with 1 snippet. The file came with 2 shortcuts. 2 shortcuts were \
             already in use and were left empty."
    );
    assert_eq!(
        imported_message(
            &Imported {
                snippets: 4,
                ..Default::default()
            },
            None
        ),
        "Added 4 snippets."
    );
    set_language(Language::Portuguese);
    assert_eq!(
        imported_message(
            &Imported {
                snippets: 1,
                ..Default::default()
            },
            Some("Respostas")
        ),
        "Adicionado a “Respostas”: 1 snippet."
    );
    set_language(Language::English);
}

/// The check-picture hooks open the right screen.
#[test]
fn hooks_open_their_screen() {
    let var = |pairs: &'static [(&'static str, &'static str)]| {
        move |k: &str| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    };
    assert_eq!(
        super::hook_tab(var(&[("CLIPCRAFT_OPEN_POPOVER", "folder")])),
        Some(Tab::Snippets)
    );
    // The placeholder list under a typed `{`, with or without a word typed (#408).
    assert_eq!(
        super::hook_tab(var(&[("CLIPCRAFT_OPEN_POPOVER", "autocomplete")])),
        Some(Tab::Snippets)
    );
    assert_eq!(
        super::hook_tab(var(&[("CLIPCRAFT_OPEN_POPOVER", "autocomplete:da")])),
        Some(Tab::Snippets)
    );
    assert_eq!(
        super::hook_tab(var(&[("CLIPCRAFT_CONFIRM", "delete-snippet")])),
        Some(Tab::Snippets)
    );
    assert_eq!(
        super::hook_tab(var(&[("CLIPCRAFT_CONFIRM", "delete-secret")])),
        Some(Tab::Secrets)
    );
    assert_eq!(
        super::hook_tab(var(&[("CLIPCRAFT_OPEN_DIALOG", "replace-value")])),
        Some(Tab::Secrets)
    );
    assert_eq!(
        super::hook_tab(var(&[("CLIPCRAFT_OPEN_DIALOG", "clear")])),
        None
    );
    assert_eq!(super::hook_tab(var(&[])), None);
}

/// #366: the Snippets list reads its keys from the keymap, exactly: ⌘N moved to another key
/// makes a snippet there and no longer on ⌘N, and the key does nothing with ⇧ or ⌥ added.
#[test]
fn a_remapped_snippets_key_works_and_the_old_one_and_its_ghosts_do_not() {
    use crate::keymap::tests::{chord_press, remap};
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = four(&ctx);
    let count = |app: &ShelfApp| -> usize {
        app.store
            .lock_or_recover()
            .folders
            .iter()
            .map(|f| f.snippets.len())
            .sum()
    };
    let mut t = 1.0;
    let mut press = |app: &mut ShelfApp, text: &str| {
        let (key, mods) = chord_press(text);
        t += 0.1;
        frame_mods(
            &ctx,
            app,
            t,
            egui::Modifiers::NONE,
            vec![key_with(key, mods)],
        );
    };
    let _moved = remap(&[("snippets.new", "Mod+Alt+J")]);
    let four = count(&app);
    press(&mut app, "Mod+N");
    assert_eq!(count(&app), four, "the old key makes nothing");
    press(&mut app, "Mod+Shift+Alt+J");
    assert_eq!(
        count(&app),
        four,
        "the new key with Shift added is another key"
    );
    press(&mut app, "Mod+Alt+J");
    assert_eq!(count(&app), four + 1, "the new key makes a snippet");
}

/// One frame of the Snippets screen; returns the AccessKit nodes and every text the frame
/// painted (menus included).
fn frame_texts(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    t: f64,
    events: Vec<egui::Event>,
) -> (Nodes, Vec<String>) {
    let mut input = crate::theme::tests::a11y_check::input(events);
    input.time = Some(t);
    let c = ctx.clone();
    let mut out = ctx.run_ui(input, |ui| {
        app.capture_recording(&c);
        draw(app, ui, &c);
    });
    out.textures_delta.clear();
    let texts = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    let nodes = out
        .platform_output
        .accesskit_update
        .take()
        .map(|u| u.nodes)
        .unwrap_or_default();
    (nodes, texts)
}

/// Spec §4, §7: the snippet panel has the shared anatomy, top to bottom, which is also its tab
/// order: the action row, Show as, Description, the text, Title, Folder, Details. "Paste as…"
/// and "Move to folder" are in More actions, not on the row.
#[test]
fn the_snippet_panel_follows_the_shared_anatomy() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let f = folder(&app);
    let sn = f.snippets.iter().find(|s| s.image.is_none()).unwrap();
    app.snippets.sel_snippet = Some(sn.id);
    frame(&ctx, &mut app, 1.0, vec![], draw);
    let nodes = frame(&ctx, &mut app, 1.1, vec![], draw);
    let y = |label: &str| {
        all_named(&nodes, label)
            .last()
            .and_then(|(_, n)| n.bounds())
            .unwrap_or_else(|| panic!("{label} has no place"))
            .y0
    };
    let main = if crate::platform::PASTES {
        "Paste"
    } else {
        "Copy"
    };
    let order = [main, "Show as", "Description", "Text", "Title", "Folder"];
    for pair in order.windows(2) {
        assert!(y(pair[0]) < y(pair[1]), "{} before {}", pair[0], pair[1]);
    }
    assert!(has(&nodes, "Details") && has(&nodes, "Times used"));
    assert!(
        all_named(&nodes, "Paste as…").is_empty(),
        "Paste as… is not on the row"
    );
    // More actions holds Paste as (a submenu, as in History) and Move to folder.
    frame_texts(
        &ctx,
        &mut app,
        1.2,
        vec![click(named(&nodes, "More actions"))],
    );
    let (_, texts) = frame_texts(&ctx, &mut app, 1.3, vec![]);
    for want in ["Paste as", "Move to folder"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
}

/// "Paste as" in the Snippets More actions is the submenu History has (the transforms beside
/// it), not the modal chooser, which only the key opens.
#[test]
fn paste_as_in_more_actions_is_a_submenu() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let f = folder(&app);
    let sn = f.snippets.iter().find(|s| s.image.is_none()).unwrap();
    app.snippets.sel_snippet = Some(sn.id);
    frame(&ctx, &mut app, 1.0, vec![], draw);
    let nodes = frame(&ctx, &mut app, 1.1, vec![], draw);
    frame_texts(
        &ctx,
        &mut app,
        1.2,
        vec![click(named(&nodes, "More actions"))],
    );
    let (nodes, texts) = frame_texts(&ctx, &mut app, 1.3, vec![]);
    assert!(!texts.iter().any(|t| t == "Trimmed"), "closed at first");
    let b = all_named(&nodes, "Paste as")
        .last()
        .and_then(|(_, n)| n.bounds())
        .expect("a Paste as row");
    let at = egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
    let mut texts = Vec::new();
    for i in 0..4 {
        let ev = vec![egui::Event::PointerMoved(at)];
        texts = frame_texts(&ctx, &mut app, 1.4 + f64::from(i) * 0.1, ev).1;
    }
    assert!(texts.iter().any(|t| t == "Trimmed"), "submenu in {texts:?}");
    assert!(app.dialogs.transform.is_none(), "the chooser stays closed");
}

/// #366, spec §7: a key moved in Settings is the key the snippet panel's menu shows and the
/// one its Delete obeys; the old key does nothing.
#[test]
fn the_snippet_row_shows_and_obeys_a_moved_key() {
    use crate::keymap::tests::{chord_press, remap};
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Snippets);
    let f = folder(&app);
    let sn = f.snippets.iter().find(|s| s.image.is_none()).unwrap();
    app.snippets.sel_snippet = Some(sn.id);
    let _moved = remap(&[("paste.as", "Mod+Alt+L"), ("list.delete", "Mod+Alt+K")]);
    frame(&ctx, &mut app, 1.0, vec![], draw);
    let nodes = frame(&ctx, &mut app, 1.1, vec![], draw);
    // The menu shows the new key for Paste as.
    frame_texts(
        &ctx,
        &mut app,
        1.2,
        vec![click(named(&nodes, "More actions"))],
    );
    let (_, texts) = frame_texts(&ctx, &mut app, 1.3, vec![]);
    let moved = crate::keymap::shown("paste.as").expect("a key");
    assert_ne!(moved, "⇧⌘A", "the key was moved");
    assert!(texts.contains(&moved), "{moved} in {texts:?}");
    assert_eq!(app.snippets.confirm_delete_snippet, None, "before any key");
    // Delete obeys the new key and not ⌘⌫.
    let (key, mods) = chord_press("Mod+Backspace");
    frame_mods(
        &ctx,
        &mut app,
        1.4,
        egui::Modifiers::NONE,
        vec![key_with(key, mods)],
    );
    assert_eq!(app.snippets.confirm_delete_snippet, None, "the old key");
    let (key, mods) = chord_press("Mod+Alt+K");
    frame_mods(
        &ctx,
        &mut app,
        1.5,
        egui::Modifiers::NONE,
        vec![key_with(key, mods)],
    );
    assert_eq!(
        app.snippets.confirm_delete_snippet,
        Some(sn.id),
        "the new key asks"
    );
}

// ---------------------------------------------------------------- the Insert picker (#403)

/// The text of snippet `id`.
fn content_of(app: &ShelfApp, id: u64) -> String {
    app.store
        .lock_or_recover()
        .snippet(id)
        .map(|(_, sn)| sn.content.clone())
        .unwrap_or_default()
}

/// The control whose name starts with `start` (the picker's rows are named "Title. sentence").
fn named_like(nodes: &Nodes, start: &str) -> egui::accesskit::NodeId {
    nodes
        .iter()
        .find(|(_, n)| n.label().is_some_and(|l| l.starts_with(start)))
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("nothing is named {start:?}"))
}

/// A few frames, so a pop-over has been measured and drawn; returns the last one's nodes.
fn settle(ctx: &egui::Context, app: &mut ShelfApp, from: f64) -> Nodes {
    let mut nodes = Vec::new();
    for n in 0..4 {
        nodes = frame(ctx, app, from + 0.1 * f64::from(n), vec![], draw);
    }
    nodes
}

/// The caret of the text of snippet `id` is left after `at` characters.
fn put_caret(ctx: &egui::Context, id: u64, at: usize) -> egui::Id {
    let edit_id = egui::Id::unique(("snippet-content", id));
    let mut state = egui::TextEdit::load_state(ctx, edit_id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(at),
        )));
    state.store(ctx, edit_id);
    edit_id
}

/// #403: the key opens the Insert picker; a row puts its code where the caret was (not at the
/// end), closes the picker and gives the keys back to the text; the arrow keys belong to the
/// picker, so the list keeps its selection. The chips are gone.
#[test]
fn the_insert_picker_puts_a_choice_at_the_caret() {
    use crate::keymap::tests::chord_press;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
    named(&nodes, "Insert");
    named(&nodes, "About placeholders");
    assert!(!has(&nodes, "{date}"), "no chips under the text any more");
    assert!(!super::insert::is_open(&ctx));
    let edit_id = put_caret(&ctx, ids[0], 2);
    // The key opens it.
    let (k, mods) = chord_press("Mod+I");
    frame_mods(
        &ctx,
        &mut app,
        1.1,
        egui::Modifiers::NONE,
        vec![key_with(k, mods)],
    );
    assert!(super::insert::is_open(&ctx), "the key opens the picker");
    let nodes = settle(&ctx, &mut app, 1.2);
    named_like(&nodes, "Date. ");
    named_like(&nodes, "Time with seconds. ");
    named_like(&nodes, "Clipboard. ");
    named_like(&nodes, "Put the cursor here. ");
    // The arrows move inside it: the list under it keeps the snippet.
    frame(&ctx, &mut app, 1.7, vec![key(egui::Key::ArrowDown)], draw);
    assert_eq!(
        app.snippets.sel_snippet,
        Some(ids[0]),
        "the arrows are the picker's"
    );
    let nodes = settle(&ctx, &mut app, 1.8);
    // A row puts its code at the caret.
    let row = named_like(&nodes, "Date, long. ");
    frame(&ctx, &mut app, 2.3, vec![click(row)], draw);
    settle(&ctx, &mut app, 2.4);
    assert_eq!(content_of(&app, ids[0]), "al{date:long}pha");
    assert!(!super::insert::is_open(&ctx), "a choice closes it");
    assert!(
        ctx.memory(|m| m.has_focus(edit_id)),
        "the text has the keys again"
    );
}

/// #403: the button opens it too, and a text that was never clicked gets the code at its end.
/// Esc closes it and the text has the keys again, to go on typing.
#[test]
fn the_insert_button_opens_the_picker_and_escape_closes_it() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = four(&ctx);
    let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
    let edit_id = egui::Id::unique(("snippet-content", ids[0]));
    frame(
        &ctx,
        &mut app,
        1.1,
        vec![click(named(&nodes, "Insert"))],
        draw,
    );
    let nodes = settle(&ctx, &mut app, 1.2);
    assert!(super::insert::is_open(&ctx), "the button opens the picker");
    frame(
        &ctx,
        &mut app,
        1.7,
        vec![click(named_like(&nodes, "Clipboard. "))],
        draw,
    );
    settle(&ctx, &mut app, 1.8);
    assert_eq!(content_of(&app, ids[0]), "alpha{clipboard}", "at the end");
    // Open it again and leave with Esc.
    let nodes = frame(&ctx, &mut app, 2.3, vec![], draw);
    frame(
        &ctx,
        &mut app,
        2.4,
        vec![click(named(&nodes, "Insert"))],
        draw,
    );
    settle(&ctx, &mut app, 2.5);
    assert!(super::insert::is_open(&ctx));
    frame(&ctx, &mut app, 3.0, vec![key(egui::Key::Escape)], draw);
    settle(&ctx, &mut app, 3.1);
    assert!(!super::insert::is_open(&ctx), "Esc closes it");
    assert_eq!(
        content_of(&app, ids[0]),
        "alpha{clipboard}",
        "and inserts nothing"
    );
    assert!(
        ctx.memory(|m| m.has_focus(edit_id)),
        "the text has the keys again"
    );
}

/// #403: the "?" opens the reference, which holds what the picker has no row for.
#[test]
fn the_question_mark_opens_the_reference() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = four(&ctx);
    let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
    assert!(!has(&nodes, "Placeholders"));
    frame(
        &ctx,
        &mut app,
        1.1,
        vec![click(named(&nodes, "About placeholders"))],
        draw,
    );
    let nodes = settle(&ctx, &mut app, 1.2);
    assert!(super::insert::is_open(&ctx));
    assert!(has(&nodes, "Placeholders"), "its heading");
    assert!(has(&nodes, "{{"), "the literal brace");
    assert!(has(&nodes, "{date+7d}  {time-30m}"), "the offsets");
}

/// #403: the key of the picker is the keymap's: remapped, the old key does nothing.
#[test]
fn the_insert_key_can_be_changed() {
    use crate::keymap::tests::{chord_press, remap};
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, _) = four(&ctx);
    frame(&ctx, &mut app, 1.0, vec![], draw);
    let _moved = remap(&[("snippets.insert", "Mod+Alt+J")]);
    let press = |ctx: &egui::Context, app: &mut ShelfApp, t: f64, text: &str| {
        let (k, mods) = chord_press(text);
        frame_mods(ctx, app, t, egui::Modifiers::NONE, vec![key_with(k, mods)]);
    };
    press(&ctx, &mut app, 1.1, "Mod+I");
    assert!(!super::insert::is_open(&ctx), "the old key makes nothing");
    press(&ctx, &mut app, 1.2, "Mod+Alt+J");
    assert!(super::insert::is_open(&ctx), "the new key opens the picker");
}

/// #417: `CLIPCRAFT_OPEN_POPOVER=snippet-more` opens a snippet's More actions menu, and
/// `snippet-more:paste-as` or `:folder` has that submenu open too.
#[test]
fn the_more_actions_hook_opens_the_menu_and_its_submenu() {
    use crate::detail::MoreHook;
    let var =
        |v: &'static str| move |k: &str| (k == "CLIPCRAFT_OPEN_POPOVER").then(|| v.to_string());
    assert_eq!(super::hook_tab(var("snippet-more")), Some(Tab::Snippets));
    assert_eq!(
        super::hook_tab(var("snippet-more:paste-as")),
        Some(Tab::Snippets)
    );
    let shown = |hook: Option<MoreHook>| {
        let ctx = crate::theme::tests::a11y_check::context();
        let (mut app, _) = four(&ctx);
        {
            // A second folder, so "Move to folder" has somewhere to go.
            let mut s = app.store.lock_or_recover();
            let id = s.new_id();
            s.folders.push(crate::store::Folder {
                id,
                name: "Elsewhere".into(),
                enabled: true,
                ..Default::default()
            });
        }
        if let Some(h) = hook {
            h.request(&ctx);
        }
        let mut nodes = Vec::new();
        for i in 0..6 {
            nodes = frame(&ctx, &mut app, 1.0 + f64::from(i) * 0.1, vec![], draw);
        }
        nodes
    };
    let duplicate = crate::i18n::t("Duplicate");
    let trimmed = crate::i18n::t("Trimmed");
    let choose = "Elsewhere";
    let none = shown(None);
    assert!(!has(&none, duplicate), "closed without the hook");
    let menu = shown(Some(MoreHook::Menu));
    assert!(has(&menu, duplicate), "the menu is open");
    assert!(
        !has(&menu, trimmed) && !has(&menu, choose),
        "submenus closed"
    );
    assert!(has(&shown(Some(MoreHook::PasteAs)), trimmed));
    assert!(has(&shown(Some(MoreHook::Folder)), choose));
}
