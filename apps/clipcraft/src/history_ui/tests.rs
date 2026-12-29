use super::*;
use crate::app::tests::{app_frame, tab_key, test_app};
use crate::keys::step;
use eframe::egui::{Key, Modifiers};

const WINDOW: egui::Vec2 = vec2(1100.0, 680.0);

fn key_event(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn settle(ctx: &egui::Context, app: &mut ShelfApp) {
    for _ in 0..2 {
        app_frame(ctx, app, WINDOW, vec![]);
    }
}

fn clip_by_id(app: &ShelfApp, id: u64) -> Option<Clip> {
    app.store
        .lock_or_recover()
        .clips
        .iter()
        .find(|c| c.id == id)
        .cloned()
}

/// History on the sample data with ⌥⏎ deleting and ⇧⏎ pasting and deleting (Settings →
/// Shortcuts), the sample picture selected, and "Sunset" typed in its Name field.
fn naming_the_picture() -> (egui::Context, ShelfApp, u64) {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    {
        let mut s = app.store.lock_or_recover();
        s.settings.alt_deletes = true;
        s.settings.shift_paste_deletes = true;
    }
    let pic = app
        .store
        .lock_or_recover()
        .clips
        .iter()
        .find(|c| matches!(c.data, ClipData::Image { .. }))
        .expect("the sample data has a picture")
        .id;
    settle(&ctx, &mut app);
    app.select_clip(pic);
    settle(&ctx, &mut app);
    let name = crate::detail::picture_name_id(pic);
    ctx.memory_mut(|m| m.request_focus(name));
    settle(&ctx, &mut app);
    assert!(
        ctx.memory(|m| m.has_focus(name)),
        "the Name field has the focus"
    );
    app_frame(
        &ctx,
        &mut app,
        WINDOW,
        vec![egui::Event::Text("Sunset".into())],
    );
    settle(&ctx, &mut app);
    assert_eq!(
        clip_by_id(&app, pic).and_then(|c| c.name).as_deref(),
        Some("Sunset"),
        "the name is saved as it is typed"
    );
    (ctx, app, pic)
}

/// #247: ⌘F selects the text of the search box, also from another text field (the
/// picture's Name), whose text stays as typed. ⇧⌘F is not a search.
#[test]
fn find_selects_the_search_text() {
    use crate::snippets_ui::tests::screen::{all_selected, find_press};
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    settle(&ctx, &mut app);
    app_frame(&ctx, &mut app, WINDOW, vec![egui::Event::Text("zz".into())]);
    settle(&ctx, &mut app);
    ctx.memory_mut(|m| m.surrender_focus(history_search_id()));
    app_frame(&ctx, &mut app, WINDOW, vec![]);
    assert!(!ctx.memory(|m| m.has_focus(history_search_id())));
    app_frame(&ctx, &mut app, WINDOW, vec![find_press(Modifiers::NONE)]);
    settle(&ctx, &mut app);
    assert!(all_selected(&ctx, history_search_id(), "zz"));
    // From the picture's Name field.
    let (ctx, mut app, pic) = naming_the_picture();
    app_frame(&ctx, &mut app, WINDOW, vec![find_press(Modifiers::NONE)]);
    settle(&ctx, &mut app);
    assert!(ctx.memory(|m| m.has_focus(history_search_id())));
    assert_eq!(
        clip_by_id(&app, pic).and_then(|c| c.name).as_deref(),
        Some("Sunset"),
        "the name stays as typed"
    );
    // ⇧⌘F formats and does not search.
    let (ctx, mut app, _) = naming_the_picture();
    app_frame(&ctx, &mut app, WINDOW, vec![find_press(Modifiers::SHIFT)]);
    settle(&ctx, &mut app);
    assert!(!ctx.memory(|m| m.has_focus(history_search_id())));
}

/// #249: dropping a dragged snippet on a folder of the sidebar moves it there, at the end,
/// with one Undo. A press that only moves a little is still a click.
#[test]
fn a_snippet_dropped_on_a_folder_of_the_sidebar_moves_there() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.tab = crate::app::Tab::Snippets;
    settle(&ctx, &mut app);
    let rects = crate::shell::folder_drop_rects(&ctx);
    assert!(rects.len() >= 2, "the sidebar shows the folders: {rects:?}");
    let (first, second) = (rects[0].0, rects[1].0);
    assert_eq!(app.snippets.sel_folder, Some(first));
    let count = |app: &ShelfApp, f: u64| {
        app.store
            .lock_or_recover()
            .folders
            .iter()
            .find(|x| x.id == f)
            .map_or(0, |x| x.snippets.len())
    };
    let (n1, n2) = (count(&app, first), count(&app, second));
    let moving = app.store.lock_or_recover().folders[0].snippets[0].id;
    let title = app.store.lock_or_recover().folders[0].snippets[0]
        .title
        .clone();
    // The first row is where the pointer presses.
    let row = crate::app::tests::app_frame_bounds(&ctx, &mut app, WINDOW)
        .into_iter()
        .find(|(role, name, _, _)| {
            *role == egui::accesskit::Role::ListItem && name.starts_with(&title)
        })
        .map(|(_, _, _, r)| r.center())
        .expect("the row is drawn");
    let target = rects[1].1.center();
    let p = egui::PointerButton::Primary;
    let ev = |pos: egui::Pos2, pressed: Option<bool>| {
        let mut v = vec![egui::Event::PointerMoved(pos)];
        if let Some(d) = pressed {
            v.push(egui::Event::PointerButton {
                pos,
                button: p,
                pressed: d,
                modifiers: Modifiers::NONE,
            });
        }
        v
    };
    app_frame(&ctx, &mut app, WINDOW, ev(row, Some(true)));
    app_frame(&ctx, &mut app, WINDOW, vec![]);
    app_frame(&ctx, &mut app, WINDOW, ev(target, None));
    app_frame(&ctx, &mut app, WINDOW, ev(target, None));
    assert!(app.snippets.dnd.drag.is_some(), "the row is lifted");
    app_frame(&ctx, &mut app, WINDOW, ev(target, Some(false)));
    app_frame(&ctx, &mut app, WINDOW, vec![]);
    assert_eq!((count(&app, first), count(&app, second)), (n1 - 1, n2 + 1));
    let last = app.store.lock_or_recover().folders[1]
        .snippets
        .last()
        .map(|s| s.id);
    assert_eq!(
        last,
        Some(moving),
        "at the end of the folder it was dropped on"
    );
    app.undo_delete(&ctx);
    assert_eq!((count(&app, first), count(&app, second)), (n1, n2));
}

/// #229: a snippet dropped on a sub-folder of the sidebar, or on "No folder", moves there; a
/// sub-folder is drawn under its folder, indented, and folding the folder hides it.
#[test]
fn a_snippet_dropped_on_a_sub_folder_or_on_no_folder_moves_there() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.tab = crate::app::Tab::Snippets;
    let (parent, sub, loose) = {
        let mut s = app.store.lock_or_recover();
        let parent = s.folders[1].id;
        let sub = s.new_id();
        crate::folder_tree::add_folder(
            &mut s.folders,
            crate::store::Folder {
                id: sub,
                name: "Inside".into(),
                enabled: true,
                ..Default::default()
            },
            Some(parent),
        );
        let loose = s.ensure_loose();
        (parent, sub, loose)
    };
    settle(&ctx, &mut app);
    let rects = crate::shell::folder_drop_rects(&ctx);
    let order: Vec<u64> = rects.iter().map(|r| r.0).collect();
    assert_eq!(order[0], loose, "No folder is first: {order:?}");
    let at = |id: u64| rects.iter().find(|r| r.0 == id).map(|r| r.1).unwrap();
    assert_eq!(
        order.iter().position(|x| *x == sub),
        order.iter().position(|x| *x == parent).map(|i| i + 1),
        "the sub-folder is right under its folder"
    );
    assert!(
        at(sub).top() > at(parent).top() && at(sub).height() > 0.0,
        "and drawn below it"
    );
    let find_in =
        |app: &ShelfApp, id: u64| app.store.lock_or_recover().snippet(id).map(|(f, _)| f.id);
    for target in [sub, loose] {
        let moving = {
            let s = app.store.lock_or_recover();
            s.folders
                .iter()
                .find(|f| Some(f.id) == app.snippets.sel_folder)
                .and_then(|f| f.snippets.first().map(|sn| (sn.id, sn.title.clone())))
                .expect("the folder in view has a snippet")
        };
        let row = crate::app::tests::app_frame_bounds(&ctx, &mut app, WINDOW)
            .into_iter()
            .find(|(role, name, _, _)| {
                *role == egui::accesskit::Role::ListItem && name.starts_with(&moving.1)
            })
            .map(|(_, _, _, r)| r.center())
            .expect("the row is drawn");
        let to = at(target).center();
        let p = egui::PointerButton::Primary;
        let ev = |pos: egui::Pos2, pressed: Option<bool>| {
            let mut v = vec![egui::Event::PointerMoved(pos)];
            if let Some(d) = pressed {
                v.push(egui::Event::PointerButton {
                    pos,
                    button: p,
                    pressed: d,
                    modifiers: Modifiers::NONE,
                });
            }
            v
        };
        app_frame(&ctx, &mut app, WINDOW, ev(row, Some(true)));
        app_frame(&ctx, &mut app, WINDOW, vec![]);
        app_frame(&ctx, &mut app, WINDOW, ev(to, None));
        app_frame(&ctx, &mut app, WINDOW, ev(to, None));
        app_frame(&ctx, &mut app, WINDOW, ev(to, Some(false)));
        app_frame(&ctx, &mut app, WINDOW, vec![]);
        assert_eq!(find_in(&app, moving.0), Some(target), "dropped on {target}");
        settle(&ctx, &mut app);
    }
    // Folding the folder hides its sub-folder from the sidebar, and its count takes the
    // sub-folder's snippets in.
    app.toggle_fold(parent);
    settle(&ctx, &mut app);
    let order: Vec<u64> = crate::shell::folder_drop_rects(&ctx)
        .iter()
        .map(|r| r.0)
        .collect();
    assert!(
        order.contains(&parent) && !order.contains(&sub),
        "{order:?}"
    );
}

/// #182 reproduced: Enter in a picture's Name field used the picture (History's list took
/// it, since the field counted as the search box). It now only ends the editing.
#[test]
fn enter_in_the_picture_name_only_ends_editing() {
    let (ctx, mut app, pic) = naming_the_picture();
    let writes = app.clipboard.writes;
    app_frame(
        &ctx,
        &mut app,
        WINDOW,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    settle(&ctx, &mut app);
    assert_eq!(app.clipboard.writes, writes, "Enter wrote the clipboard");
    let clip = clip_by_id(&app, pic).expect("Enter deleted the picture");
    assert_eq!(clip.name.as_deref(), Some("Sunset"));
    assert_eq!(clip.uses, 0, "Enter used the picture");
    assert!(
        !ctx.memory(|m| m.has_focus(crate::detail::picture_name_id(pic))),
        "Enter ends the editing"
    );
    assert_eq!(app.history.selected, Some(pic));
}

/// One frame with a bare Esc, run as the real app would (not a --screenshot one, which
/// never hides): did it ask to hide the window? The test store has no data folder, so
/// nothing is saved anywhere.
fn esc_hides(ctx: &egui::Context, app: &mut ShelfApp) -> bool {
    let shot = app.screenshot.take();
    let mut frame = eframe::Frame::_new_kittest();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), WINDOW)),
        events: vec![key_event(Key::Escape, Modifiers::NONE)],
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
    out.textures_delta.clear();
    app.screenshot = shot;
    out.viewport_output.values().any(|v| {
        v.commands.iter().any(|c| {
            matches!(
                c,
                egui::ViewportCommand::Visible(false) | egui::ViewportCommand::Minimized(true)
            )
        })
    })
}

/// #184 reproduced: egui drops the focus on a bare Esc before History reads its keys, so Esc
/// in a picture's Name field cleared the search, or with none hid the window. It now only
/// ends the editing.
#[test]
fn esc_in_the_picture_name_only_ends_editing() {
    for search in ["", "picture"] {
        let (ctx, mut app, pic) = naming_the_picture();
        app.history.search = search.to_string();
        settle(&ctx, &mut app);
        let name = crate::detail::picture_name_id(pic);
        assert!(
            ctx.memory(|m| m.has_focus(name)),
            "the Name field has the focus"
        );
        assert!(
            !esc_hides(&ctx, &mut app),
            "Esc in the Name field hid the window"
        );
        settle(&ctx, &mut app);
        assert_eq!(
            app.history.search, search,
            "Esc in the Name field changed the search"
        );
        assert!(!ctx.memory(|m| m.has_focus(name)), "Esc ends the editing");
        assert_eq!(
            clip_by_id(&app, pic).and_then(|c| c.name).as_deref(),
            Some("Sunset")
        );
    }
}

/// Esc from History's search box still clears what is typed there, and nothing more.
#[test]
fn esc_in_the_search_box_still_clears_it() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    settle(&ctx, &mut app);
    app_frame(&ctx, &mut app, WINDOW, vec![egui::Event::Text("zz".into())]);
    settle(&ctx, &mut app);
    assert_eq!(app.history.search, "zz");
    assert!(
        !esc_hides(&ctx, &mut app),
        "Esc with a query hid the window"
    );
    assert_eq!(app.history.search, "", "Esc clears the search");
}

/// Esc with no field focused still hides the window, as before #184.
#[test]
fn esc_with_nothing_focused_still_hides_the_window() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    settle(&ctx, &mut app);
    ctx.memory_mut(|m| m.surrender_focus(history_search_id()));
    app_frame(&ctx, &mut app, WINDOW, vec![]);
    assert_eq!(
        ctx.memory(egui::Memory::focused),
        None,
        "nothing has the focus"
    );
    assert!(esc_hides(&ctx, &mut app), "Esc hides the window");
}

/// #182: no other list key acts on the picture while its name is being typed: ⌥⏎ and ⇧⏎
/// (which delete with Settings → Shortcuts on), ⌘⏎, ⌘1, Delete, ⌘⌫, ↑ ↓, ⌘P.
#[test]
fn list_keys_leave_the_picture_alone_while_naming_it() {
    for (k, m) in [
        (Key::Enter, Modifiers::ALT),
        (Key::Enter, Modifiers::SHIFT),
        (Key::Enter, Modifiers::COMMAND),
        (Key::Num1, Modifiers::COMMAND),
        (Key::Delete, Modifiers::NONE),
        (Key::Backspace, Modifiers::COMMAND),
        (Key::ArrowDown, Modifiers::NONE),
        (Key::ArrowUp, Modifiers::NONE),
        (Key::P, Modifiers::COMMAND),
    ] {
        let (ctx, mut app, pic) = naming_the_picture();
        let writes = app.clipboard.writes;
        let pinned = clip_by_id(&app, pic).unwrap().pinned;
        app_frame(&ctx, &mut app, WINDOW, vec![key_event(k, m)]);
        settle(&ctx, &mut app);
        let clip = clip_by_id(&app, pic).unwrap_or_else(|| panic!("{m:?} {k:?} deleted it"));
        assert_eq!(
            app.clipboard.writes, writes,
            "{m:?} {k:?} wrote the clipboard"
        );
        assert_eq!(clip.pinned, pinned, "{m:?} {k:?} pinned it");
        assert_eq!(app.history.selected, Some(pic), "{m:?} {k:?} moved away");
    }
}

/// #220: ⇧⏎ on a formatted item uses it as plain text; with Settings → Shortcuts "⇧⏎ pastes
/// and deletes" on, that setting keeps the key (the item is used as Enter would and goes);
/// plain Enter follows "Paste with the formatting".
#[test]
fn shift_enter_pastes_plain_unless_advanced_has_the_key() {
    for shift_deletes in [false, true] {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let id = {
            let mut s = app.store.lock_or_recover();
            s.settings.shift_paste_deletes = shift_deletes;
            s.settings.hide_after_use = false;
            s.add_text_rich(
                "formatted words".into(),
                false,
                clipcraft_model::Rich::new(Some("<b>formatted</b> words".into()), None),
            );
            s.clips[0].id
        };
        settle(&ctx, &mut app);
        app.select_clip(id);
        settle(&ctx, &mut app);
        app.clipboard.last_text = None;
        app.clipboard.last_rich = None;
        app_frame(
            &ctx,
            &mut app,
            WINDOW,
            vec![key_event(Key::Enter, Modifiers::SHIFT)],
        );
        settle(&ctx, &mut app);
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("formatted words"),
            "shift_deletes {shift_deletes}"
        );
        // Off: ⇧⏎ is "plain text". On: it is the Shortcuts "paste and delete", which uses the
        // item as Enter does (here with its formatting).
        assert_eq!(
            app.clipboard.last_rich.is_some(),
            shift_deletes,
            "the form ⇧⏎ pastes (shift_deletes {shift_deletes})"
        );
        assert_eq!(
            clip_by_id(&app, id).is_none(),
            shift_deletes,
            "the Shortcuts setting keeps ⇧⏎: it deletes the item after pasting"
        );
    }
    // Plain Enter follows the setting.
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = {
        let mut s = app.store.lock_or_recover();
        s.settings.hide_after_use = false;
        s.add_text_rich(
            "formatted words".into(),
            false,
            clipcraft_model::Rich::new(Some("<b>formatted</b> words".into()), None),
        );
        s.clips[0].id
    };
    settle(&ctx, &mut app);
    app.select_clip(id);
    settle(&ctx, &mut app);
    app_frame(
        &ctx,
        &mut app,
        WINDOW,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    settle(&ctx, &mut app);
    assert!(
        app.clipboard.last_rich.is_some(),
        "Enter keeps the formatting"
    );
}

/// Enter in History's search box still uses the selected item, and with a query typed, the
/// top match: the reason the search box shares the list's keys.
#[test]
fn enter_in_the_search_box_still_uses_an_item() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    settle(&ctx, &mut app);
    assert!(ctx.memory(|m| m.has_focus(history_search_id())));
    let writes = app.clipboard.writes;
    app_frame(
        &ctx,
        &mut app,
        WINDOW,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    settle(&ctx, &mut app);
    assert_eq!(app.clipboard.writes, writes + 1, "Enter with nothing typed");

    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    settle(&ctx, &mut app);
    app_frame(
        &ctx,
        &mut app,
        WINDOW,
        vec![egui::Event::Text("picture".into())],
    );
    settle(&ctx, &mut app);
    let top = *app.history.visible.first().expect("the query matches");
    let writes = app.clipboard.writes;
    app_frame(
        &ctx,
        &mut app,
        WINDOW,
        vec![key_event(Key::Enter, Modifiers::NONE)],
    );
    settle(&ctx, &mut app);
    assert_eq!(app.clipboard.writes, writes + 1, "Enter after a query");
    assert!(
        clip_by_id(&app, top).is_some_and(|c| c.uses > 0),
        "the top match was used"
    );
}

/// Settings → Shortcuts' ⌥⏎ from the list: it deletes the selected item while the setting
/// is on. Before, the plain Enter took it first (egui ignores the extra ⌥) and used the item.
/// With the setting off, ⌥⏎ is not Enter any more: the keys match exactly (Q5 of
/// docs/specs/shortcuts.md), so it does nothing.
#[test]
fn option_enter_deletes_only_with_the_setting_on() {
    for on in [true, false] {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.alt_deletes = on;
        settle(&ctx, &mut app);
        let id = app.history.selected.expect("History opens on an item");
        let writes = app.clipboard.writes;
        app_frame(
            &ctx,
            &mut app,
            WINDOW,
            vec![key_event(Key::Enter, Modifiers::ALT)],
        );
        settle(&ctx, &mut app);
        if on {
            assert!(
                clip_by_id(&app, id).is_none(),
                "⌥⏎ deletes with the setting on"
            );
            assert_eq!(app.clipboard.writes, writes, "and doesn't use it");
        } else {
            assert!(
                clip_by_id(&app, id).is_some(),
                "⌥⏎ never deletes with it off"
            );
            assert_eq!(
                app.clipboard.writes, writes,
                "⌥⏎ is not Enter: it does not use the item either"
            );
        }
    }
}

#[test]
fn visible_rows_finds_the_rows_in_a_band() {
    // Rows 10 high: 0..10, 10..20, 20..30, 30..40.
    let tops = [0.0, 10.0, 20.0, 30.0, 40.0];
    assert_eq!(visible_rows(&tops, 0.0, 15.0), 0..2);
    assert_eq!(
        visible_rows(&tops, 10.0, 20.0),
        1..2,
        "touching edges are not in view"
    );
    assert_eq!(visible_rows(&tops, 12.0, 35.0), 1..4);
    assert_eq!(
        visible_rows(&tops, 50.0, 60.0),
        4..4,
        "past the end: nothing"
    );
    assert_eq!(visible_rows(&tops, -5.0, 100.0), 0..4);
    assert_eq!(visible_rows(&[0.0], 0.0, 100.0), 0..0, "an empty list");
}

/// The heights of a History list like the real one: a pinned section, then the rest, with
/// a picture every so often.
fn long_history(n: usize) -> (Vec<ListRow>, Vec<f32>) {
    let order: Vec<u64> = (1..=n as u64).collect();
    let rows = history_rows(&order, 3);
    let heights = rows
        .iter()
        .map(|r| {
            list_row_height(
                *r,
                matches!(r, ListRow::Item { num, .. } if num % 7 == 0),
                1.0,
            )
        })
        .collect();
    (rows, heights)
}

/// One frame of `virtual_list` in a 900x600 window; returns the rows drawn.
fn list_frame(
    ctx: &egui::Context,
    heights: &[f32],
    reveal: Option<usize>,
    drawn: &mut Vec<usize>,
) -> std::ops::Range<usize> {
    // Time moves on a second a frame, so scrolling (animated) has settled by the next one.
    let time = ctx.input(|i| i.time) + 1.0;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(900.0, 600.0),
        )),
        time: Some(time),
        ..Default::default()
    };
    let mut range = 0..0;
    let mut out = ctx.run_ui(input, |ui| {
        range = virtual_list(ui, "test-list", heights, reveal, |ui, i| {
            drawn.push(i);
            ui.allocate_exact_size(
                vec2(ui.available_width(), heights[i] - ROW_GAP),
                Sense::click(),
            );
        });
    });
    out.textures_delta.clear(); // nothing is painted in a test
    range
}

/// #65: with a 10,000-item history only about one screen of rows is laid out, wherever
/// the list is scrolled to, and a selected row far down is scrolled into view.
#[test]
fn history_lays_out_only_the_rows_in_view() {
    let (rows, heights) = long_history(10_000);
    assert_eq!(rows.len(), 10_002);
    let ctx = egui::Context::default();
    let mut drawn = Vec::new();
    list_frame(&ctx, &heights, None, &mut drawn);
    // 600 points of 42-point rows: about 15 rows; never hundreds.
    assert!(
        !drawn.is_empty() && drawn.len() <= 18,
        "drew {} rows",
        drawn.len()
    );
    assert_eq!(drawn[0], 0, "starts at the PINNED header");

    // Keyboard selection of item 9,000: the list scrolls there and draws only around it.
    let target = rows
        .iter()
        .position(|r| matches!(r, ListRow::Item { num: 9_000, .. }))
        .unwrap();
    list_frame(&ctx, &heights, Some(target), &mut Vec::new());
    let mut drawn = Vec::new();
    let mut range = 0..0;
    for _ in 0..3 {
        drawn.clear();
        range = list_frame(&ctx, &heights, None, &mut drawn);
    }
    assert!(
        range.contains(&target),
        "row {target} not in view: {range:?}"
    );
    assert!(drawn.len() <= 18, "drew {} rows", drawn.len());
    assert_eq!(drawn, range.collect::<Vec<_>>());
}

#[test]
fn list_row_heights_match_the_drawn_rows() {
    // Comfortable: every row 40 (a picture too: its thumbnail is the tile), then the 2-point
    // gap of the spec (#37); headers 24, "Recent" with 8 above it.
    assert_eq!(
        list_row_height(ListRow::Item { id: 1, num: 1 }, false, 1.0),
        42.0
    );
    assert_eq!(
        list_row_height(ListRow::Item { id: 1, num: 1 }, true, 1.0),
        42.0
    );
    assert_eq!(list_row_height(ListRow::Pinned(2), false, 1.0), 26.0);
    assert_eq!(list_row_height(ListRow::Recent(2), false, 1.0), 34.0);
    // Compact 32, spacious 48.
    assert_eq!(
        item_height(
            false,
            crate::theme::density_factor(crate::theme::Density::Compact)
        ),
        32.0
    );
    assert_eq!(
        list_row_height(ListRow::Item { id: 1, num: 1 }, false, 0.8),
        34.0
    );
    assert_eq!(item_height(true, 1.2), 48.0);
    // What `widgets::list_row` draws is exactly that high.
    for d in [
        crate::theme::Density::Compact,
        crate::theme::Density::Comfortable,
        crate::theme::Density::Spacious,
    ] {
        let density = crate::theme::density_factor(d);
        let ctx = egui::Context::default();
        let mut h = 0.0;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            crate::theme::set_prefs(
                ui.ctx(),
                crate::theme::Prefs {
                    density: d,
                    ..Default::default()
                },
            );
            let spec = crate::widgets::RowSpec {
                index: Some(1),
                icon: crate::icons::Icon::Text,
                tile: crate::widgets::TileKind::Neutral,
                title: "x",
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge: None,
                pinned: false,
                time: None,
                temporary: false,
                selected: false,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            };
            h = crate::widgets::list_row(ui, &spec).rect.height();
        });
        out.textures_delta.clear();
        assert_eq!(h, item_height(false, density), "density {density}");
    }
}

/// #37: inside the list each row sits right under the one before, 2 points apart, whatever
/// egui's item spacing is; a row with a space before it (the RECENT header) still fits.
#[test]
fn list_rows_are_two_points_apart() {
    let heights = [
        list_row_height(ListRow::Item { id: 1, num: 1 }, false, 1.0),
        list_row_height(ListRow::Recent(1), false, 1.0),
        42.0,
    ];
    let ctx = egui::Context::default();
    let mut rects = Vec::new();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            pos2(0.0, 0.0),
            vec2(900.0, 600.0),
        )),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        virtual_list(ui, "gap-list", &heights, None, |ui, i| {
            if i == 1 {
                ui.add_space(RECENT_SPACE);
                rects.push(crate::widgets::section_header(ui, "Recent").rect);
            } else {
                rects.push(ui.allocate_exact_size(vec2(100.0, 40.0), Sense::click()).0);
            }
            ui.add_space(ROW_GAP);
        });
    });
    out.textures_delta.clear(); // nothing is painted in a test
    assert_eq!(rects.len(), 3);
    assert_eq!(
        rects[1].top() - rects[0].bottom(),
        ROW_GAP + RECENT_SPACE,
        "the header's own space only"
    );
    assert_eq!(rects[2].top() - rects[1].bottom(), ROW_GAP);
}

/// #35: the pin (and bin) drawn on a row take the click; the row under them doesn't.
/// Before, the pin was only painted, so a click on it selected the row like anywhere else.
#[test]
fn row_buttons_take_their_click() {
    let ctx = egui::Context::default();
    let frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(400.0, 200.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = (false, false);
        let mut full = ctx.run_ui(input, |ui| {
            let (rect, row) = ui.allocate_exact_size(vec2(300.0, 40.0), Sense::click());
            let painter = ui.painter().clone();
            let (pin, _) = row_icon_button(
                ui,
                &painter,
                egui::Id::unique("pin"),
                rect.right() - 10.0,
                rect.center().y,
                crate::icons::Icon::Pin,
                Color32::GRAY,
                Color32::YELLOW,
                "Pin",
            );
            out = (row.clicked(), pin.clicked());
        });
        full.textures_delta.clear(); // nothing is painted in a test
        out
    };
    let click = |p: egui::Pos2| {
        vec![
            egui::Event::PointerMoved(p),
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    frame(&ctx, vec![]);
    // The pin's center: 12 points left of where it ends.
    let on_pin = pos2(300.0 - 10.0 - 12.0, 20.0);
    let mut got = frame(&ctx, click(on_pin));
    if got == (false, false) {
        got = frame(&ctx, vec![]);
    }
    assert_eq!(got, (false, true), "a click on the pin is the pin's");
    frame(&ctx, vec![]);
    let mut got = frame(&ctx, click(pos2(50.0, 20.0)));
    if got == (false, false) {
        got = frame(&ctx, vec![]);
    }
    assert_eq!(got, (true, false), "elsewhere it is the row's");
}

fn key(k: Key, modifiers: Modifiers) -> egui::RawInput {
    egui::RawInput {
        events: vec![egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    }
}

/// One frame drawn the way History does it: its keys are read first, then the search box.
/// Returns whether the keys deleted the item.
fn history_frame(ctx: &egui::Context, input: egui::RawInput, text: &mut String) -> bool {
    let id = history_search_id();
    let mut deleted = false;
    let mut out = ctx.run_ui(input, |ui| {
        deleted = take_delete_keys(ui.ctx(), id, text);
        let r = ui.add(egui::TextEdit::singleline(text).id(id));
        r.request_focus();
    });
    out.textures_delta.clear(); // nothing is painted in a test
    deleted
}

#[test]
fn delete_keys_edit_the_search_text_instead_of_deleting_an_item() {
    for (k, m) in [
        (Key::Delete, Modifiers::NONE),
        (Key::Backspace, Modifiers::COMMAND),
    ] {
        let ctx = egui::Context::default();
        let mut text = "pasword".to_string();
        history_frame(&ctx, egui::RawInput::default(), &mut text); // the box takes the focus
        history_frame(&ctx, key(Key::ArrowLeft, Modifiers::NONE), &mut text); // cursor before "d"
        let deleted = history_frame(&ctx, key(k, m), &mut text);
        assert!(
            !deleted,
            "{k:?} deleted an item while typing in the search box"
        );
        assert_ne!(text, "pasword", "{k:?} never reached the search box");
    }
}

#[test]
fn delete_keys_still_delete_from_an_empty_search_box() {
    for (k, m) in [
        (Key::Delete, Modifiers::NONE),
        (Key::Backspace, Modifiers::COMMAND),
    ] {
        let ctx = egui::Context::default();
        let mut text = String::new();
        history_frame(&ctx, egui::RawInput::default(), &mut text);
        assert!(history_frame(&ctx, key(k, m), &mut text), "{k:?}");
    }
}

/// #18: with more items than "Items per folder", ↓ used to walk into a folded group whose
/// rows were not drawn. Every step now lands on a drawn row, numbered by its position.
#[test]
fn every_item_the_arrows_reach_is_drawn() {
    let order: Vec<u64> = (1..=18).collect(); // 2 pinned, 16 recent (default folder size 10)
    let rows = history_rows(&order, 2);
    let drawn: Vec<(u64, usize)> = rows
        .iter()
        .filter_map(|r| {
            if let ListRow::Item { id, num } = r {
                Some((*id, *num))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(drawn.len(), order.len());
    let mut sel = None;
    for i in 0..order.len() {
        sel = step(&order, sel, 1);
        let (_, num) = drawn
            .iter()
            .find(|(id, _)| Some(*id) == sel)
            .expect("selection is on a drawn row");
        assert_eq!(*num, i + 1);
    }
    assert_eq!(rows[0], ListRow::Pinned(2));
    assert_eq!(rows[3], ListRow::Recent(16));
    assert_eq!(rows.len(), 20, "no folder headers in the window's list");
    // No pinned items: no headers at all.
    assert!(
        history_rows(&order, 0)
            .iter()
            .all(|r| matches!(r, ListRow::Item { .. }))
    );
}

/// Spec §7.1 and `12-02`: Tab walks History in reading order, sidebar → search → rows (each
/// with its pin and bin) → the detail panel's actions → the status bar's button, then round
/// to the sidebar. Before, the detail panel was drawn first, so its buttons came between the
/// sidebar and the search field.
#[test]
fn history_tab_order_is_reading_order() {
    use egui::accesskit::Role;
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    let size = vec2(900.0, 600.0);
    for _ in 0..3 {
        app_frame(&ctx, &mut app, size, vec![]);
    }
    let (_, focused) = app_frame(&ctx, &mut app, size, vec![]);
    assert_eq!(
        focused.as_ref().map(|f| f.0),
        Some(Role::TextInput),
        "History opens with the search field focused: {focused:?}"
    );
    let mut order: Vec<(Role, String)> = Vec::new();
    for _ in 0..200 {
        app_frame(&ctx, &mut app, size, vec![tab_key(false)]);
        let (_, f) = app_frame(&ctx, &mut app, size, vec![]);
        let f = f.expect("Tab gives the focus to something");
        if f.0 == Role::TextInput {
            break;
        }
        order.push(f);
    }
    let at = |name: &str| {
        order
            .iter()
            .position(|(_, n)| n == name)
            .unwrap_or_else(|| panic!("Tab never reached {name:?}: {order:#?}"))
    };
    let history = order
        .iter()
        .position(|(r, n)| *r == Role::Tab && n.starts_with("History"))
        .expect("Tab reaches the sidebar");
    let rows: Vec<usize> = order[..history]
        .iter()
        .enumerate()
        .filter(|(_, (r, _))| *r == Role::ListItem)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        rows.first(),
        Some(&0),
        "right after the search field comes the first row: {order:#?}"
    );
    assert_eq!(
        order[1].1, "Unpin",
        "then the first row's pin (it is pinned)"
    );
    // The copy-only edition's main button is "Copy".
    let paste = at(if crate::platform::PASTES {
        "Paste"
    } else {
        "Copy"
    });
    let keyboard = at("Show keyboard shortcuts");
    assert!(
        rows.iter().all(|&r| r < paste),
        "every row before the detail panel's Paste: {order:#?}"
    );
    // That edition has no second button: nothing sits between the main one and More actions.
    if crate::platform::PASTES {
        assert!(paste < at("Copy only") && at("Copy only") < at("More actions"));
    } else {
        assert!(paste < at("More actions"), "the action row in its order");
    }
    assert!(
        paste < keyboard,
        "the status bar's button after the detail panel"
    );
    assert!(keyboard < history, "then round to the sidebar: {order:#?}");
    let row_names: Vec<&String> = rows.iter().map(|&i| &order[i].1).collect();
    assert!(
        order[history..]
            .iter()
            .all(|(_, n)| !row_names.contains(&n)),
        "after the sidebar comes the search field again, not the list"
    );
}

/// Spec §4.3, §7.1: History's rows are read by their title, a secret by its name only and a
/// masked item as "Hidden item" (never its value, nor its masked form), in every theme of the
/// row; and the pin and the time line up across rows (they keep their slots).
#[test]
fn history_rows_are_named_and_never_read_a_value() {
    use egui::accesskit::Role;
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    let size = vec2(900.0, 600.0);
    app_frame(&ctx, &mut app, size, vec![]);
    let (nodes, _) = app_frame(&ctx, &mut app, size, vec![]);
    let rows: Vec<&str> = nodes
        .iter()
        .filter(|(r, _)| *r == Role::ListItem)
        .map(|(_, n)| n.as_str())
        .collect();
    assert!(
        rows.contains(&"GitHub token") && rows.contains(&"Bank card"),
        "secrets by their name: {rows:?}"
    );
    assert!(
        rows.contains(&"Hidden item"),
        "a masked item says so: {rows:?}"
    );
    assert!(
        rows.iter().any(|n| n.starts_with("Meeting notes")),
        "{rows:?}"
    );
    let secrets = app
        .store
        .lock_or_recover()
        .secrets
        .iter()
        .map(|x| x.id)
        .collect::<Vec<_>>();
    for sid in secrets {
        let value = app.store.lock_or_recover().read_secret(sid).unwrap();
        assert!(
            nodes.iter().all(|(_, n)| !n.contains(&value)),
            "a secret's value is never in the tree"
        );
    }
    for (_, n) in &nodes {
        assert!(
            !n.contains("4111") && !n.contains("1111") && !n.contains("Tr0ub4dor"),
            "a hidden item's text, even masked, is never read: {n:?}"
        );
    }
}

/// Spec §4.3: every row keeps its pin slot and time slot, so the times line up whether the
/// row is pinned, temporary, code with a badge or plain.
#[test]
fn row_slots_line_up() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut shapes_at = Vec::new();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        ui.set_width(336.0);
        for (pinned, badge, time) in [
            (true, None, "10\u{a0}min"),
            (false, Some("py"), "2\u{a0}min"),
            (false, None, "now"),
        ] {
            let spec = crate::widgets::RowSpec {
                index: Some(1),
                icon: crate::icons::Icon::Text,
                tile: crate::widgets::TileKind::Neutral,
                title: "A rather long title that will be cut",
                masked: false,
                quiet: crate::widgets::Quiet::default(),
                badge,
                pinned,
                time: Some(time),
                temporary: false,
                selected: false,
                pick: None,
                source_icon: None,
                marks_after_fill: false,
            };
            let r = crate::widgets::list_row(ui, &spec);
            shapes_at.push((r.rect, pinned));
        }
    });
    // The time is right-aligned 8 from the row's end in every row; the title is cut before
    // the pin slot in every row (pinned or not).
    let texts: Vec<(egui::Rect, String)> = out
        .shapes
        .iter()
        .filter_map(|s| {
            if let egui::Shape::Text(t) = &s.shape {
                Some((t.visual_bounding_rect(), t.galley.text().to_string()))
            } else {
                None
            }
        })
        .collect();
    out.textures_delta.clear();
    let times: Vec<f32> = texts
        .iter()
        .filter(|(_, t)| t.contains("min") || t == "now")
        .map(|(r, _)| r.right())
        .collect();
    assert_eq!(times.len(), 3);
    assert!(
        times.iter().all(|x| (x - times[0]).abs() < 1.5),
        "times end at the same x: {times:?}"
    );
    let titles: Vec<f32> = texts
        .iter()
        .filter(|(_, t)| t.starts_with("A rather"))
        .map(|(r, _)| r.right())
        .collect();
    let pin_left = shapes_at[0].0.right()
        - 8.0
        - crate::theme::tok::ROW_TIME_W
        - 8.0
        - crate::theme::tok::ROW_PIN_W;
    assert!(
        titles.iter().all(|x| *x <= pin_left),
        "titles stop before the pin slot: {titles:?} vs {pin_left}"
    );
}

/// #19: chips with no items are hidden, except "All" and the one that is chosen.
#[test]
fn empty_filter_chips_are_hidden() {
    assert!(chip_shown(Filter::All, 0, Filter::All));
    assert!(!chip_shown(Filter::Images, 0, Filter::All));
    assert!(chip_shown(Filter::Images, 2, Filter::All));
    assert!(
        chip_shown(Filter::Pinned, 0, Filter::Pinned),
        "the chosen one stays, so it can be left"
    );
}

/// A picture is found by the text read from it (#227), line by line, and its row shows the
/// line that matched; a hidden picture and a picture nobody read are not found this way.
#[test]
fn a_picture_is_found_by_the_text_read_from_it() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let pic = {
        let mut s = app.store.lock_or_recover();
        let c = s
            .clips
            .iter_mut()
            .find(|c| c.is_image())
            .expect("the sample data has a picture");
        c.ocr_text = Some("Quarterly report\nInvoice 42 is due".into());
        c.id
    };
    let clip = |app: &ShelfApp| {
        app.store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == pic)
            .cloned()
            .expect("the picture")
    };
    assert!(app.query_match(&clip(&app), "invoice"));
    assert!(
        app.query_match(&clip(&app), "inv due"),
        "fuzzy, inside one line"
    );
    assert!(!app.query_match(&clip(&app), "zebra"));
    app.history.search = "invoice".into();
    assert_eq!(app.picture_match_line(&clip(&app)), " · Invoice 42 is due");
    // Typing the picture's own name shows no line: the name is what matched.
    app.history.search = "picture".into();
    assert_eq!(app.picture_match_line(&clip(&app)), "");
    // A picture nobody read, or whose text was refused, is not found by it.
    app.store
        .lock_or_recover()
        .clips
        .iter_mut()
        .find(|c| c.id == pic)
        .expect("the picture")
        .ocr_text = Some(String::new());
    assert!(!app.query_match(&clip(&app), "invoice"));
    // A hidden picture is never found by its text.
    let mut hidden = clip(&app);
    hidden.ocr_text = Some("Invoice 42".into());
    hidden.sensitive = Some(store::Sensitive::Manual);
    assert!(!app.query_match(&hidden, "invoice"));
}

/// #366: History reads its keys from the keymap, exactly. A key moved to another one works
/// there and not on the old one, and the "ghost" chords nobody listed (⇧⌘P also pinned,
/// ⇧⌘T made an item temporary, ⌥⌘S saved to Secrets: egui matched the key with Shift or ⌥
/// added) do nothing (Q5 of docs/specs/shortcuts.md).
#[test]
fn a_remapped_history_key_works_the_old_one_does_not_and_ghosts_do_nothing() {
    use crate::keymap::tests::{chord_press, remap_settings};
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    settle(&ctx, &mut app);
    let id = app.history.selected.expect("History opens on an item");
    let pinned = |app: &ShelfApp| clip_by_id(app, id).unwrap().pinned;
    let before = pinned(&app);
    let expires = clip_by_id(&app, id).unwrap().expires_at;
    let press = |app: &mut ShelfApp, key: Key, mods: Modifiers| {
        app_frame(&ctx, app, WINDOW, vec![key_event(key, mods)]);
        settle(&ctx, app);
    };
    // The ghosts of ⌘P, ⌘T and ⌘S, and the keys nothing has.
    let ghost = |m: Modifiers| m | Modifiers::SHIFT;
    let secrets = app.store.lock_or_recover().secrets.len();
    for (key, mods) in [
        (Key::P, ghost(Modifiers::COMMAND)),
        (Key::T, ghost(Modifiers::COMMAND)),
        (Key::S, Modifiers::ALT | Modifiers::COMMAND),
        (Key::I, ghost(Modifiers::COMMAND)),
        (Key::Enter, Modifiers::ALT | Modifiers::COMMAND),
    ] {
        let writes = app.clipboard.writes;
        press(&mut app, key, mods);
        assert_eq!(pinned(&app), before, "{mods:?} {key:?} pinned it");
        assert_eq!(app.clipboard.writes, writes, "{mods:?} {key:?} used it");
        assert_eq!(app.store.lock_or_recover().secrets.len(), secrets);
        assert_eq!(
            clip_by_id(&app, id).unwrap().expires_at,
            expires,
            "{mods:?} {key:?} made it temporary"
        );
    }
    // ⌘P pins, as it always did.
    let (key, mods) = chord_press("Mod+P");
    press(&mut app, key, mods);
    assert_ne!(pinned(&app), before, "the default key pins");
    press(&mut app, key, mods);
    assert_eq!(pinned(&app), before, "and unpins");
    // Given another key, that key pins and ⌘P does not.
    {
        let mut s = app.store.lock_or_recover();
        remap_settings(&mut s.settings, &[("history.pin", "Mod+Alt+J")]);
    }
    settle(&ctx, &mut app);
    press(&mut app, key, mods);
    assert_eq!(pinned(&app), before, "the old key does nothing");
    let (new_key, new_mods) = chord_press("Mod+Alt+J");
    press(&mut app, new_key, new_mods);
    assert_ne!(pinned(&app), before, "the new key pins");
}
