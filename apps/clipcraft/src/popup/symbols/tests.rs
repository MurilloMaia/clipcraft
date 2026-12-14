use super::*;
use crate::app::tests::test_app;

/// One frame of the pop-up as `update` draws it, with `events` (and `mods` held).
fn frame(ctx: &egui::Context, app: &mut ShelfApp, time: f64, events: Vec<egui::Event>) {
    let mut input = crate::theme::tests::a11y_check::input(events);
    input.time = Some(time);
    let c = ctx.clone();
    let mut out = ctx.run_ui(input, |ui| {
        crate::theme::track_hold(&c);
        if app.popup.open.is_some() {
            app.popup_ui(ui, &c);
        }
    });
    out.textures_delta.clear();
}

fn press(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// The app with the Symbols tab open, settled after a few frames.
fn opened() -> (egui::Context, ShelfApp) {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.recent_symbols.clear();
    app.open_popup(&ctx, PopupTab::Symbols);
    for n in 0..3 {
        frame(&ctx, &mut app, 1.0 + f64::from(n), vec![]);
    }
    (ctx, app)
}

fn state(app: &ShelfApp) -> (usize, Shelf, String) {
    let p = app.popup.open.as_ref().expect("the pop-up is open");
    (p.sel, p.shelf, p.search.clone())
}

fn pasted(app: &ShelfApp) -> Option<String> {
    app.clipboard.last_text.clone()
}

/// Arrow keys move the cursor over the grid, one cell or one row, and Enter pastes the character
/// under it: the keyboard alone does everything.
#[test]
fn arrows_move_the_cursor_and_enter_pastes_that_character() {
    let (ctx, mut app) = opened();
    let cols = app.popup.open.as_ref().map_or(0, |p| p.grid_cols);
    assert!(cols >= 5, "the grid measured its width: {cols}");
    let none = Modifiers::NONE;
    let mut t = 10.0;
    let mut go = |app: &mut ShelfApp, key: Key| {
        t += 1.0;
        frame(&ctx, app, t, vec![press(key, none)]);
        state(app).0
    };
    assert_eq!(state(&app).0, 0);
    assert_eq!(go(&mut app, Key::ArrowRight), 1);
    assert_eq!(go(&mut app, Key::ArrowRight), 2);
    assert_eq!(go(&mut app, Key::ArrowDown), 2 + cols);
    assert_eq!(go(&mut app, Key::ArrowLeft), 1 + cols);
    assert_eq!(go(&mut app, Key::ArrowUp), 1);
    assert_eq!(go(&mut app, Key::ArrowUp), 1, "stays in the top row");
    // The cursor is on the second smiley: Enter pastes it, wherever the focus is.
    let (at, shelf, _) = state(&app);
    let want = symbols::shown("", shelf, "en", &[])[at];
    frame(&ctx, &mut app, 40.0, vec![press(Key::Enter, none)]);
    assert_eq!(pasted(&app).as_deref(), Some(symbols::entries()[want].text));
    assert!(app.popup.open.is_none(), "the pop-up stepped aside");
    // The pick is the first of the recent list.
    let recent = app.store.lock_or_recover().settings.recent_symbols.clone();
    assert_eq!(recent, [symbols::entries()[want].text]);
}

/// Typing searches by name (in English here, as the app is), and Enter pastes the best match.
#[test]
fn typing_a_name_finds_it_and_enter_pastes_it_whole() {
    let (ctx, mut app) = opened();
    frame(
        &ctx,
        &mut app,
        10.0,
        vec![egui::Event::Text("red heart".into())],
    );
    assert_eq!(state(&app).2, "red heart");
    frame(
        &ctx,
        &mut app,
        11.0,
        vec![press(Key::Enter, Modifiers::NONE)],
    );
    // An emoji with U+FE0F is pasted with it, both characters.
    assert_eq!(pasted(&app).as_deref(), Some("❤\u{fe0f}"));
    assert_eq!(pasted(&app).map(|t| t.chars().count()), Some(2));
}

/// The copy-only key copies the character and does not paste; both keep it as recently used.
#[test]
fn copy_only_copies_and_the_pick_is_remembered_but_not_saved_in_the_history() {
    let (ctx, mut app) = opened();
    let before = app.store.lock_or_recover().clips.len();
    frame(&ctx, &mut app, 10.0, vec![egui::Event::Text("euro".into())]);
    let (key, mods) = crate::keymap::tests::first_press("list.copy_only");
    frame(&ctx, &mut app, 11.0, vec![press(key, mods)]);
    assert_eq!(pasted(&app).as_deref(), Some("€"));
    let s = app.store.lock_or_recover();
    assert_eq!(s.settings.recent_symbols, ["€"]);
    assert_eq!(
        s.clips.len(),
        before,
        "a symbol is not a copy for the history"
    );
}

/// Using a character moves it to the front of the recent list without a second copy.
#[test]
fn using_a_character_again_moves_it_to_the_front() {
    let (ctx, mut app) = opened();
    for text in ["→", "😀", "→"] {
        let i = symbols::index_of(text).expect("in the picker");
        app.open_popup(&ctx, PopupTab::Symbols);
        app.use_symbol(&ctx, i, How::CopyOnly);
        assert_eq!(pasted(&app).as_deref(), Some(text));
    }
    assert_eq!(
        app.store.lock_or_recover().settings.recent_symbols,
        ["→", "😀"]
    );
}

/// The pop-up opens on the recent characters once there are some, else on the smileys.
#[test]
fn the_tab_starts_on_the_recent_characters_when_there_are_some() {
    let (ctx, mut app) = opened();
    assert_eq!(state(&app).1, Shelf::Group(Category::Smileys));
    app.dismiss_popup(&ctx);
    app.store.lock_or_recover().settings.recent_symbols = vec!["→".into()];
    app.open_popup(&ctx, PopupTab::Symbols);
    assert_eq!(state(&app).1, Shelf::Recent);
}

/// ⌘[ and ⌘] (the keymap's group keys) change the group, and a search leaves them alone.
#[test]
fn the_group_keys_change_the_group() {
    let (ctx, mut app) = opened();
    let (key, mods) = crate::keymap::tests::first_press("symbols.group_next");
    frame(&ctx, &mut app, 10.0, vec![press(key, mods)]);
    assert_eq!(state(&app).1, Shelf::Group(Category::Animals));
    let (key, mods) = crate::keymap::tests::first_press("symbols.group_prev");
    frame(&ctx, &mut app, 11.0, vec![press(key, mods)]);
    frame(&ctx, &mut app, 12.0, vec![press(key, mods)]);
    assert_eq!(state(&app).1, Shelf::Recent);
    frame(&ctx, &mut app, 13.0, vec![press(key, mods)]);
    assert_eq!(state(&app).1, Shelf::Recent, "stops at the first");
    // While something is searched the group is not changed.
    frame(
        &ctx,
        &mut app,
        14.0,
        vec![egui::Event::Text("arrow".into())],
    );
    let (key, mods) = crate::keymap::tests::first_press("symbols.group_next");
    frame(&ctx, &mut app, 15.0, vec![press(key, mods)]);
    assert_eq!(state(&app).1, Shelf::Recent);
}

/// The grid's keys are the keymap's: moved to another key they work there and not on the old one.
#[test]
fn a_remapped_grid_key_works_and_the_old_one_does_not() {
    use crate::keymap::tests::{chord_press, remap};
    let _moved = remap(&[("symbols.right", "Mod+Alt+L")]);
    let (ctx, mut app) = opened();
    frame(
        &ctx,
        &mut app,
        10.0,
        vec![press(Key::ArrowRight, Modifiers::NONE)],
    );
    assert_eq!(state(&app).0, 0, "the old key");
    let (key, mods) = chord_press("Mod+Alt+L");
    frame(&ctx, &mut app, 11.0, vec![press(key, mods)]);
    assert_eq!(state(&app).0, 1);
}

/// The Tab key goes round History, Snippets and Symbols, in the pop-up's keymap key.
#[test]
fn the_tab_key_goes_round_the_three_tabs() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.open_popup(&ctx, PopupTab::History);
    frame(&ctx, &mut app, 1.0, vec![]);
    let (key, mods) = crate::keymap::tests::first_press("popup.switch");
    let mut seen = Vec::new();
    for n in 0..5 {
        frame(&ctx, &mut app, 2.0 + f64::from(n), vec![press(key, mods)]);
        seen.push(app.popup.open.as_ref().map(|p| p.tab));
    }
    use PopupTab::*;
    assert_eq!(
        seen,
        [Snippets, Symbols, History, Snippets, Symbols].map(Some)
    );
}

/// "Vim keys in lists": l goes to the next tab and h to the one before, and neither wraps.
#[test]
fn h_and_l_go_to_the_tab_before_and_after() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.vim_keys = true;
    app.open_popup(&ctx, PopupTab::History);
    // The search box has the focus, so a letter is typed: take it away first.
    frame(&ctx, &mut app, 1.0, vec![]);
    ctx.memory_mut(|m| m.surrender_focus(crate::popup::popup_search_id()));
    let tab = |app: &ShelfApp| app.popup.open.as_ref().map(|p| p.tab);
    let mut t = 2.0;
    let mut key = |app: &mut ShelfApp, text: &str| {
        t += 1.0;
        let k = if text == "h" { Key::H } else { Key::L };
        frame(
            &ctx,
            app,
            t,
            vec![press(k, Modifiers::NONE), egui::Event::Text(text.into())],
        );
        ctx.memory_mut(|m| m.surrender_focus(crate::popup::popup_search_id()));
        tab(app)
    };
    assert_eq!(key(&mut app, "l"), Some(PopupTab::Snippets));
    assert_eq!(key(&mut app, "l"), Some(PopupTab::Symbols));
    assert_eq!(key(&mut app, "l"), Some(PopupTab::Symbols), "no wrap");
    assert_eq!(key(&mut app, "h"), Some(PopupTab::Snippets));
}

/// Every cell is a button named for a screen reader, and pressing it (a click, or the screen
/// reader's own press) pastes that character.
#[test]
fn a_cell_is_named_and_pressing_it_pastes_it() {
    use crate::snippets_ui::tests::screen::{all_named, click};
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.recent_symbols.clear();
    app.open_popup(&ctx, PopupTab::Symbols);
    // The first frame that draws the tab hands over the whole tree.
    let mut nodes = Vec::new();
    for n in 0..3 {
        let mut input = crate::theme::tests::a11y_check::input(vec![]);
        input.time = Some(1.0 + f64::from(n));
        let c = ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            crate::theme::track_hold(&c);
            app.popup_ui(ui, &c);
        });
        out.textures_delta.clear(); // nothing is painted in a test
        if let Some(update) = out.platform_output.accesskit_update.take() {
            nodes.extend(update.nodes);
        }
    }
    // The second smiley (a cell the cursor is not on).
    let second = symbols::in_category(Category::Smileys)[1];
    let found = all_named(&nodes, symbols::name(second, "en"));
    assert!(
        !found.is_empty(),
        "the cell is in the tree, named for a screen reader: {} nodes, {:?}",
        nodes.len(),
        nodes
            .iter()
            .filter_map(|(_, n)| n.label())
            .take(30)
            .collect::<Vec<_>>()
    );
    frame(&ctx, &mut app, 20.0, vec![click(found[0].0)]);
    assert_eq!(
        pasted(&app).as_deref(),
        Some(symbols::entries()[second].text)
    );
    // The group buttons are named too, as tabs.
    assert!(!all_named(&nodes, "Animals & nature").is_empty());
    assert!(!all_named(&nodes, "Recent").is_empty());
}

/// A search that matches nothing says so, and Esc clears the search before it closes the pop-up.
#[test]
fn no_match_says_so_and_escape_clears_the_search_first() {
    let (ctx, mut app) = opened();
    frame(
        &ctx,
        &mut app,
        10.0,
        vec![egui::Event::Text("zzzqqq".into())],
    );
    assert!(symbols::search("zzzqqq", "en", &[]).is_empty());
    frame(
        &ctx,
        &mut app,
        11.0,
        vec![press(Key::Escape, Modifiers::NONE)],
    );
    assert_eq!(state(&app).2, "");
    assert!(app.popup.open.is_some());
    frame(
        &ctx,
        &mut app,
        12.0,
        vec![press(Key::Escape, Modifiers::NONE)],
    );
    assert!(app.popup.open.is_none());
}

/// Practice mode only pretends: nothing is copied.
#[test]
fn practice_mode_pastes_nothing() {
    let (ctx, mut app) = opened();
    let i = symbols::index_of("→").expect("in the picker");
    app.enter_practice(&ctx, None);
    assert!(app.practising());
    app.use_symbol(&ctx, i, How::Use);
    assert_eq!(pasted(&app), None);
    assert!(
        app.store
            .lock_or_recover()
            .settings
            .recent_symbols
            .is_empty()
    );
}

#[test]
fn code_points_are_written_out() {
    assert_eq!(code_points("→"), "U+2192");
    assert_eq!(code_points("❤\u{fe0f}"), "U+2764 U+FE0F");
}

/// Every key the strip names is a real key of the keymap.
#[test]
fn the_strip_lists_the_grid_keys() {
    let lines = strip_lines(true);
    let names: Vec<&str> = lines.iter().map(|(_, n)| *n).collect();
    assert!(names.contains(&"Move over the Symbols grid"), "{names:?}");
    assert!(names.contains(&"History / Snippets / Symbols"), "{names:?}");
    assert!(lines.len() >= 5);
}

/// With the names unreadable the tab says so and does not panic, whatever is typed or pressed.
#[test]
fn the_tab_says_so_when_the_symbols_cannot_be_loaded() {
    use crate::snippets_ui::tests::screen::has;
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    crate::symbols::set_broken_for_tests(true);
    app.open_popup(&ctx, PopupTab::Symbols);
    let mut said = false;
    for n in 0..4 {
        let events = match n {
            2 => vec![egui::Event::Text("heart".into())],
            3 => vec![
                press(Key::Enter, Modifiers::NONE),
                press(Key::ArrowRight, Modifiers::NONE),
            ],
            _ => vec![],
        };
        let mut input = crate::theme::tests::a11y_check::input(events);
        input.time = Some(1.0 + f64::from(n));
        let c = ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            crate::theme::track_hold(&c);
            if app.popup.open.is_some() {
                app.popup_ui(ui, &c);
            }
        });
        out.textures_delta.clear();
        if let Some(update) = out.platform_output.accesskit_update.take() {
            said |= has(&update.nodes, "Symbols could not be loaded");
        }
    }
    crate::symbols::set_broken_for_tests(false);
    assert!(said, "the message is on screen");
    assert_eq!(pasted(&app), None, "Enter pasted nothing");
}
