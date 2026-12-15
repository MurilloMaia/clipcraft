use crate::app::{ShelfApp, Tab};
use crate::snippets_ui::tests::screen::{self as st, Nodes, app, has};
use crate::sync::LockExt;
use eframe::egui::{self, Modifiers as M};

/// History with five texts in the order alpha, bravo, charlie, delta, echo (the first one
/// selected); returns the app and the ids in that order.
pub(crate) fn five(ctx: &egui::Context) -> (ShelfApp, Vec<u64>) {
    let mut app = app(ctx, Tab::History);
    let ids = {
        let mut s = app.store.lock_or_recover();
        s.clips.clear();
        s.secrets.clear();
        s.settings.save_duplicates = false;
        for t in ["echo", "delta", "charlie", "bravo", "alpha"] {
            s.add_text(t.into());
        }
        s.clips.iter().map(|c| c.id).collect::<Vec<u64>>()
    };
    app.history.selected = Some(ids[0]);
    app.history.search.clear();
    app.history.filter = crate::history_ui::Filter::All;
    (app, ids)
}

pub(crate) fn draw(app: &mut ShelfApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    app.history_tab(ui, ctx);
    // The dialogs are drawn after the screen, as `update` does.
    app.edit_text_dialog(ctx);
}

pub(crate) fn frame_mods(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    t: f64,
    mods: M,
    events: Vec<egui::Event>,
) -> Nodes {
    let mut all = vec![egui::Event::ModifiersChanged(mods)];
    all.extend(events);
    st::frame(ctx, app, t, all, draw)
}

pub(crate) fn key_with(key: egui::Key, modifiers: M) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

pub(crate) fn row_center(nodes: &Nodes, label: &str) -> egui::Pos2 {
    let b = nodes
        .iter()
        .filter(|(_, n)| n.role() == egui::accesskit::Role::ListItem)
        .find(|(_, n)| {
            n.label()
                .is_some_and(|l| l == label || l.starts_with(&format!("{label},")))
        })
        .and_then(|(_, n)| n.bounds())
        .unwrap_or_else(|| panic!("no row {label:?}: {}", st::spoken(nodes)));
    egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
}

/// Click the row named `label` with `mods` held; returns the frame after.
pub(crate) fn click_row(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    t: &mut f64,
    label: &str,
    mods: M,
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
    frame_mods(ctx, app, *t, M::NONE, vec![])
}

pub(crate) fn press(ctx: &egui::Context, app: &mut ShelfApp, t: &mut f64, key: egui::Key, mods: M) {
    *t += 0.1;
    frame_mods(ctx, app, *t, M::NONE, vec![key_with(key, mods)]);
}

/// Shift-click picks a range, ⌘-click (Ctrl-click) adds or takes out one, a plain click is
/// only that row, and ⌘-click no longer copies (that is ⌘Enter now).
#[test]
fn shift_click_picks_a_range_and_command_click_toggles() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = five(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "bravo", M::NONE);
    assert!(
        app.history.picks.ids().is_empty(),
        "a plain click: nothing extra"
    );
    assert_eq!(app.history.selected, Some(ids[1]));
    click_row(&ctx, &mut app, &mut t, "delta", M::SHIFT);
    assert_eq!(app.history.picks.ids(), [ids[1], ids[2], ids[3]]);
    let nodes = click_row(&ctx, &mut app, &mut t, "charlie", M::COMMAND);
    assert_eq!(app.history.picks.ids(), [ids[1], ids[3]]);
    assert!(
        has(&nodes, "bravo, 1 of 2 selected"),
        "{}",
        st::spoken(&nodes)
    );
    assert!(has(&nodes, "delta, 2 of 2 selected"));
    assert!(has(&nodes, "2 items selected"), "the panel says how many");
    click_row(&ctx, &mut app, &mut t, "charlie", M::COMMAND);
    assert_eq!(
        app.history.picks.ids(),
        [ids[1], ids[3], ids[2]],
        "again: at the end"
    );
    assert_eq!(app.clipboard.writes, 0, "⌘-click never copies");
    let nodes = click_row(&ctx, &mut app, &mut t, "echo", M::NONE);
    assert!(
        app.history.picks.ids().is_empty(),
        "a plain click clears the picks"
    );
    assert_eq!(app.history.selected, Some(ids[4]));
    assert!(!has(&nodes, "2 items selected"));
}

/// ⇧↑ ⇧↓ grow and shrink a range; ⌘↓ (Ctrl) moves without changing it and the toggle key
/// adds the row the focus reached; a plain arrow picks only that row.
#[test]
fn keys_pick_a_range_move_and_toggle() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = five(&ctx);
    let mut t = 1.0;
    frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
    press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::SHIFT);
    press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::SHIFT);
    assert_eq!(app.history.picks.ids(), [ids[0], ids[1], ids[2]]);
    press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::SHIFT);
    assert_eq!(app.history.picks.ids(), [ids[0], ids[1]]);
    press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::SHIFT);
    assert!(app.history.picks.ids().is_empty(), "one row: nothing extra");
    assert_eq!(app.history.selected, Some(ids[0]));
    press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::NONE);
    assert_eq!(app.history.selected, Some(ids[1]));
    press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::COMMAND);
    press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::COMMAND);
    assert_eq!(app.history.selected, Some(ids[3]));
    assert_eq!(
        app.history.picks.ids(),
        [ids[1]],
        "the row it left stays picked"
    );
    let (mods, key) = crate::keys::toggle_keys();
    press(&ctx, &mut app, &mut t, key, mods);
    assert_eq!(app.history.picks.ids(), [ids[1], ids[3]]);
    press(&ctx, &mut app, &mut t, key, mods);
    assert_eq!(app.history.picks.ids(), [ids[1]], "toggled off again");
}

/// With text in the search box the toggle key (⇧Space) is left to the text; an empty
/// search box counts as the list.
#[test]
fn the_toggle_key_waits_while_the_search_has_text() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = five(&ctx);
    frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
    ctx.memory_mut(|m| m.request_focus(crate::history_ui::history_search_id()));
    frame_mods(&ctx, &mut app, 1.1, M::NONE, vec![]);
    let (mods, key) = crate::keys::toggle_keys();
    let mut t = 1.2;
    press(&ctx, &mut app, &mut t, key, mods);
    assert_eq!(app.history.picks.ids(), [ids[0]], "empty search: it picks");
    app.history.picks.clear();
    app.history.search = "a".into();
    ctx.memory_mut(|m| m.request_focus(crate::history_ui::history_search_id()));
    frame_mods(&ctx, &mut app, 2.0, M::NONE, vec![]);
    app.history.selected = Some(ids[0]);
    // Time only moves forward: egui fades the scroll bar by the time between frames.
    t = 2.0;
    press(&ctx, &mut app, &mut t, key, mods);
    assert!(
        app.history.picks.ids().is_empty(),
        "text in the box: a typed space"
    );
    let mut t2 = 3.0;
    press(&ctx, &mut app, &mut t2, egui::Key::Space, M::NONE);
    assert!(app.history.picks.len() <= 1, "Space alone never picks");
}

/// Enter pastes the picks joined in pick order with Settings' separator; ⌘Enter only copies;
/// nothing joined becomes a History item.
#[test]
fn enter_pastes_the_picks_joined_in_pick_order() {
    use clipcraft_selection::JoinSeparator as J;
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = five(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "charlie", M::NONE);
    click_row(&ctx, &mut app, &mut t, "alpha", M::COMMAND);
    click_row(&ctx, &mut app, &mut t, "delta", M::COMMAND);
    assert_eq!(app.history.picks.ids(), [ids[2], ids[0], ids[3]]);
    let before = app.store.lock_or_recover().clips.len();
    for (sep, want) in [
        (J::NewLine, "charlie\nalpha\ndelta"),
        (J::BlankLine, "charlie\n\nalpha\n\ndelta"),
        (J::Space, "charlie alpha delta"),
        (J::Nothing, "charliealphadelta"),
    ] {
        app.store.lock_or_recover().settings.join_separator = sep;
        press(&ctx, &mut app, &mut t, egui::Key::Enter, M::COMMAND);
        assert_eq!(app.clipboard.last_text.as_deref(), Some(want), "{sep:?}");
        assert_eq!(app.history.picks.len(), 3, "the picks stay after a copy");
    }
    assert_eq!(
        app.store.lock_or_recover().clips.len(),
        before,
        "the joined text is not a History item"
    );
    // Enter does the same (here: copies, as in a check picture), and each item counts as used.
    app.store.lock_or_recover().settings.join_separator = J::NewLine;
    press(&ctx, &mut app, &mut t, egui::Key::Enter, M::NONE);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("charlie\nalpha\ndelta")
    );
    let s = app.store.lock_or_recover();
    for id in [ids[2], ids[3], ids[0]] {
        assert_eq!(s.clips.iter().find(|c| c.id == id).unwrap().uses, 5);
    }
    assert_eq!(s.clips.iter().find(|c| c.id == ids[1]).unwrap().uses, 0);
}

/// Pictures and secrets in a mixed selection are left out of the joined text, and the toast
/// says what.
#[test]
fn a_mixed_selection_leaves_out_pictures_and_secrets_and_says_so() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = five(&ctx);
    let (pic, secret) = {
        let mut s = app.store.lock_or_recover();
        s.add_image(2, 2, vec![0; 16], 4242);
        s.add_secret_ref(77);
        let pic = s.clips.iter().find(|c| c.is_image()).unwrap().id;
        let secret = s.clips.iter().find(|c| c.secret_id().is_some()).unwrap().id;
        (pic, secret)
    };
    app.history.picks.toggle(ids[0], None);
    app.history.picks.toggle(pic, None);
    app.history.picks.toggle(secret, None);
    app.history.picks.toggle(ids[2], None);
    let order = app.history.picks.ids().to_vec();
    app.use_clips_joined(&ctx, &order, crate::app::How::CopyOnly);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("alpha\ncharlie"));
    let toast = app
        .toasts
        .current
        .as_ref()
        .map(|t| t.msg.clone())
        .unwrap_or_default();
    assert!(toast.contains("1 picture, 1 secret"), "{toast}");
    // Nothing but a picture and a secret: nothing is written.
    app.clipboard.last_text = None;
    app.use_clips_joined(&ctx, &[pic, secret], crate::app::How::Use);
    assert_eq!(app.clipboard.last_text, None);
    let toast = app
        .toasts
        .current
        .as_ref()
        .map(|t| t.msg.clone())
        .unwrap_or_default();
    assert!(toast.contains("Nothing to paste together"), "{toast}");
}

/// Delete takes every picked item, one Undo brings them all back in place; the next row is
/// selected.
#[test]
fn delete_removes_all_picked_and_one_undo_restores_them() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = five(&ctx);
    let mut t = 1.0;
    click_row(&ctx, &mut app, &mut t, "bravo", M::NONE);
    click_row(&ctx, &mut app, &mut t, "delta", M::COMMAND);
    click_row(&ctx, &mut app, &mut t, "echo", M::COMMAND);
    assert_eq!(app.history.picks.ids(), [ids[1], ids[3], ids[4]]);
    press(&ctx, &mut app, &mut t, egui::Key::Backspace, M::COMMAND);
    let left: Vec<u64> = app
        .store
        .lock_or_recover()
        .clips
        .iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(left, [ids[0], ids[2]], "the three are gone");
    assert!(app.history.picks.ids().is_empty());
    assert_eq!(
        app.history.selected,
        Some(ids[0]),
        "the row before is selected"
    );
    assert!(app.undo_open(&ctx), "one Undo for all");
    app.undo_delete(&ctx);
    let back: Vec<u64> = app
        .store
        .lock_or_recover()
        .clips
        .iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(back, ids, "all of them, in their places");
}

/// Esc puts the picks away first; the next Esc clears the search, as before.
#[test]
fn esc_clears_the_picks_before_the_search() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = five(&ctx);
    let mut t = 1.0;
    app.history.search = "a".into();
    app.history.picks.toggle(ids[1], Some(ids[0]));
    assert!(app.history.picks.is_multi());
    press(&ctx, &mut app, &mut t, egui::Key::Escape, M::NONE);
    assert!(app.history.picks.ids().is_empty());
    assert_eq!(app.history.search, "a", "the search is still there");
    press(&ctx, &mut app, &mut t, egui::Key::Escape, M::NONE);
    assert_eq!(app.history.search, "", "the second Esc does what it did");
}

/// ⌘P pins all picked items (or unpins when all are), ⌘T makes the texts temporary,
/// ⇧⌘S adds them to snippets in list order.
#[test]
fn pin_temporary_and_add_to_snippets_act_on_the_whole_selection() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = five(&ctx);
    let mut t = 1.0;
    frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
    app.history.picks.toggle(ids[3], None);
    app.history.picks.toggle(ids[1], None);
    press(&ctx, &mut app, &mut t, egui::Key::P, M::COMMAND);
    {
        let s = app.store.lock_or_recover();
        let pinned: Vec<u64> = s.clips.iter().filter(|c| c.pinned).map(|c| c.id).collect();
        assert_eq!(pinned.len(), 2);
        assert!(pinned.contains(&ids[1]) && pinned.contains(&ids[3]));
    }
    press(&ctx, &mut app, &mut t, egui::Key::P, M::COMMAND);
    assert!(
        app.store.lock_or_recover().clips.iter().all(|c| !c.pinned),
        "all pinned: unpinned"
    );
    press(&ctx, &mut app, &mut t, egui::Key::T, M::COMMAND);
    let temporary = |app: &ShelfApp| {
        app.store
            .lock_or_recover()
            .clips
            .iter()
            .filter(|c| c.sensitive.is_some())
            .count()
    };
    assert_eq!(temporary(&app), 2);
    press(&ctx, &mut app, &mut t, egui::Key::T, M::COMMAND);
    assert_eq!(temporary(&app), 0, "all temporary: kept");
    let folder = app.store.lock_or_recover().folders.first().map(|f| f.id);
    app.snippets.sel_folder = folder;
    let count = |app: &ShelfApp| {
        app.store
            .lock_or_recover()
            .folders
            .iter()
            .map(|f| f.snippets.len())
            .sum::<usize>()
    };
    let before = count(&app);
    press(&ctx, &mut app, &mut t, egui::Key::S, M::COMMAND | M::SHIFT);
    assert_eq!(count(&app), before + 2);
    let s = app.store.lock_or_recover();
    let f = s
        .folders
        .iter()
        .find(|f| Some(f.id) == app.snippets.sel_folder)
        .unwrap();
    let last: Vec<&str> = f
        .snippets
        .iter()
        .rev()
        .take(2)
        .rev()
        .map(|sn| sn.content.as_str())
        .collect();
    assert_eq!(last, ["bravo", "delta"], "in list order");
}
