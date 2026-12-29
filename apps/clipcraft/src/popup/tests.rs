use super::*;

fn press(key: Key, modifiers: Modifiers) -> egui::RawInput {
    egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    }
}

/// One pop-up frame: its keys are read first, then the search box is drawn.
fn popup_frame(ctx: &egui::Context, input: egui::RawInput, text: &mut String) -> PopupKeys {
    let mut keys = PopupKeys::default();
    let mut out = ctx.run_ui(input, |ui| {
        keys = take_popup_keys(ui.ctx(), text);
        ui.add(egui::TextEdit::singleline(text).id(popup_search_id()))
            .request_focus();
    });
    out.textures_delta.clear(); // nothing is painted in a test
    keys
}

/// The keys one press gives, with `text` in the (focused) search box.
fn keys_for(text: &str, key: Key, modifiers: Modifiers) -> (PopupKeys, String) {
    let ctx = egui::Context::default();
    let mut text = text.to_string();
    popup_frame(&ctx, egui::RawInput::default(), &mut text); // the box takes the focus
    let k = popup_frame(&ctx, press(key, modifiers), &mut text);
    (k, text)
}

/// #366: the pop-up reads its keys from the keymap, exactly. Pin moved to another key pins
/// there; ⌘P, the pop-up's own ⌥P and ⇧⌘P no longer do; "Clear history…" moved off ⌥⌘⌫ leaves
/// ⌥⌘⌫ to nothing (it is not the delete key ⌘⌫); a key given to the preview is not also pin.
#[test]
fn a_remapped_popup_key_works_and_the_old_one_and_its_ghosts_do_not() {
    use crate::keymap::tests::{chord_press, remap};
    let keys = |text: &str| {
        let (key, mods) = chord_press(text);
        keys_for("", key, mods).0
    };
    // The defaults first: ⌘P and ⌥P pin, ⇧⌘P and ⌥⌘P are not keys.
    assert!(keys("Mod+P").pin && keys("Alt+P").pin);
    assert!(!keys("Mod+Shift+P").pin && !keys("Mod+Alt+P").pin);
    assert!(!keys("Mod+Shift+S").secret && !keys("Mod+Shift+I").show);
    assert!(!keys("Shift+Enter").enter, "⇧⏎ is plain text, not Enter");
    assert!(keys("Shift+Enter").plain_enter);
    let _moved = remap(&[
        ("history.pin", "Mod+Alt+J"),
        ("popup.preview", "Mod+Shift+P"),
        ("window.clear", ""),
        ("list.delete", "Mod+Alt+K"),
    ]);
    assert!(keys("Mod+Alt+J").pin);
    assert!(!keys("Mod+P").pin, "the old key");
    assert!(!keys("Alt+P").pin, "the pop-up's second key went with it");
    let k = keys("Mod+Shift+P");
    assert!(k.preview && !k.pin, "{k:?}");
    let clear = if crate::keymap::os() == clipcraft_keymap::Os::Mac {
        "Alt+Mod+Backspace"
    } else {
        "Ctrl+Shift+Delete"
    };
    let k = keys(clear);
    assert!(!k.delete && !k.clear, "a freed key does nothing: {k:?}");
    assert!(keys("Mod+Alt+K").delete);
    assert!(!keys("Mod+Backspace").delete && !keys("Delete").delete);
}

#[test]
fn option_backspace_edits_the_search_text_instead_of_deleting_an_item() {
    let (k, text) = keys_for("github token", Key::Backspace, Modifiers::ALT);
    assert!(
        !k.delete,
        "⌥⌫ deleted an item while typing in the pop-up search"
    );
    assert_ne!(text, "github token", "⌥⌫ never reached the search box");
}

#[test]
fn option_backspace_still_deletes_from_an_empty_search_box() {
    assert!(keys_for("", Key::Backspace, Modifiers::ALT).0.delete);
}

#[test]
fn the_window_keys_work_in_the_popup() {
    // #31: ⌘P, ⌘⌫ / Delete, ⌘I and ⌘S (Ctrl elsewhere), as in the window; one key, one action.
    let only = |k: PopupKeys, f: fn(&PopupKeys) -> bool| f(&k) && k.count() == 1;
    assert!(only(keys_for("", Key::P, Modifiers::COMMAND).0, |k| k.pin));
    assert!(only(
        keys_for("", Key::Backspace, Modifiers::COMMAND).0,
        |k| k.delete
    ));
    assert!(only(keys_for("", Key::Delete, Modifiers::NONE).0, |k| k.delete));
    assert!(only(keys_for("", Key::I, Modifiers::COMMAND).0, |k| k.show));
    assert!(only(keys_for("", Key::S, Modifiers::COMMAND).0, |k| k.secret));
    // The old Maccy-style key still works.
    assert!(only(keys_for("", Key::P, Modifiers::ALT).0, |k| k.pin));
    // While typing a query, ⌘P, ⌘I and ⌘S still act on the selected item (they edit nothing).
    assert!(keys_for("tok", Key::P, Modifiers::COMMAND).0.pin);
    assert!(keys_for("tok", Key::I, Modifiers::COMMAND).0.show);
    assert!(keys_for("tok", Key::S, Modifiers::COMMAND).0.secret);
}

#[test]
fn delete_keys_edit_the_search_text_while_there_is_some() {
    // #60's rule, for the window's keys too.
    for (key, mods) in [
        (Key::Backspace, Modifiers::COMMAND),
        (Key::Delete, Modifiers::NONE),
    ] {
        let ctx = egui::Context::default();
        let mut text = "token".to_string();
        popup_frame(&ctx, egui::RawInput::default(), &mut text);
        if key == Key::Delete {
            // The cursor to the start, so that Delete has something to remove.
            popup_frame(&ctx, press(Key::Home, Modifiers::NONE), &mut text);
        }
        let k = popup_frame(&ctx, press(key, mods), &mut text);
        assert!(!k.delete, "{key:?} deleted an item while typing");
        assert_ne!(text, "token", "{key:?} never reached the search box");
    }
}

#[test]
fn arrows_leave_the_focus_in_the_search_box() {
    // egui would move the focus to the row below; typing must go on in the search box.
    let ctx = egui::Context::default();
    let mut text = "to".to_string();
    let frame = |input: egui::RawInput, text: &mut String, focus: bool| {
        let mut keys = PopupKeys::default();
        let mut out = ctx.run_ui(input, |ui| {
            keys = take_popup_keys(ui.ctx(), text);
            let r = ui.add(egui::TextEdit::singleline(text).id(popup_search_id()));
            if focus {
                r.request_focus();
            }
            let _ = ui.add(egui::Button::new("row below"));
        });
        out.textures_delta.clear();
        keys
    };
    frame(egui::RawInput::default(), &mut text, true);
    assert!(frame(press(Key::ArrowDown, Modifiers::NONE), &mut text, false).down);
    assert!(ctx.memory(|m| m.has_focus(popup_search_id())));
}

/// #182: while a text field other than the pop-up's search box has the focus, the pop-up
/// takes none of the list's keys (Enter would use the item, ⌥⌫ delete it). Esc only ends the
/// editing and leaves the pop-up open (#184).
#[test]
fn another_text_field_keeps_the_list_keys() {
    let ctx = egui::Context::default();
    let (mut search, mut other) = (String::new(), "name".to_string());
    let mut frame = |input: egui::RawInput| {
        let mut keys = PopupKeys::default();
        let mut out = ctx.run_ui(input, |ui| {
            keys = take_popup_keys(ui.ctx(), &search);
            ui.add(egui::TextEdit::singleline(&mut search).id(popup_search_id()));
            ui.add(egui::TextEdit::singleline(&mut other))
                .request_focus();
        });
        out.textures_delta.clear();
        keys
    };
    frame(egui::RawInput::default());
    for (k, m) in [
        (Key::Enter, Modifiers::NONE),
        (Key::Enter, Modifiers::COMMAND),
        (Key::ArrowDown, Modifiers::NONE),
        (Key::Delete, Modifiers::NONE),
        (Key::Backspace, Modifiers::ALT),
        (Key::Num1, Modifiers::COMMAND),
        (Key::P, Modifiers::COMMAND),
    ] {
        frame(egui::RawInput::default()); // the field takes the focus back
        let keys = frame(press(k, m));
        assert_eq!(keys.count(), 0, "{m:?} {k:?} reached the list: {keys:?}");
    }
    frame(egui::RawInput::default());
    let keys = frame(press(Key::Escape, Modifiers::NONE));
    assert!(!keys.esc, "Esc in the field closed the pop-up");
    assert_eq!(keys.count(), 0, "Esc reached the list: {keys:?}");
    // From the search box itself Enter still uses the item.
    assert!(keys_for("tok", Key::Enter, Modifiers::NONE).0.enter);
}

#[test]
fn clear_history_keys_are_not_taken_for_delete() {
    let (key, mods) = crate::keymap::tests::first_press("window.clear");
    let (k, _) = keys_for("", key, mods);
    assert!(k.clear && !k.delete);
}

#[test]
fn description_opens_after_resting_and_restarts_on_a_new_item() {
    let mut pp = Popup {
        tab: PopupTab::Snippets,
        shelf: crate::symbols::Shelf::Recent,
        grid_cols: symbols::DEFAULT_COLUMNS,
        search: String::new(),
        chips: Vec::new(),
        sel: 0,
        focus_seen: false,
        focus_search: false,
        find_shown: false,
        picks: clipcraft_selection::Selection::default(),
        preview: false,
        folder: None,
        rest_key: None,
        rest_since: 0.0,
        auto_side: false,
        side_shift: 0.0,
        reveal_sel: false,
        release: None,
    };
    // Landing on a snippet starts the wait.
    assert_eq!(pp.rest(Some(7), 10.0), 0.0);
    assert!(!description_due(true, 2, pp.rest(Some(7), 11.5)));
    assert!(description_due(true, 2, pp.rest(Some(7), 12.0)));
    // Moving to another one starts again.
    assert!(!description_due(true, 2, pp.rest(Some(8), 12.1)));
    assert!(description_due(true, 2, pp.rest(Some(8), 14.2)));
    // No description, or switched off in Settings: never.
    assert!(!description_due(false, 2, 60.0));
    assert!(!description_due(true, 0, 60.0));
}

#[test]
fn side_panel_grows_right_unless_the_screen_ends() {
    let screen = Some(egui::Rect::from_min_size(
        pos2(0.0, 0.0),
        vec2(1440.0, 900.0),
    ));
    let at = |x: f32| egui::Rect::from_min_size(pos2(x, 100.0), popup_size(false));
    assert_eq!(side_shift(at(200.0), screen), 0.0);
    assert_eq!(side_shift(at(200.0), None), 0.0);
    // Near the right edge it moves left just enough, never off the left edge.
    let s = side_shift(at(900.0), screen);
    assert!(s < 0.0 && at(900.0).right() + PREVIEW_W + s <= 1440.0 - 8.0);
    let narrow = Some(egui::Rect::from_min_size(
        pos2(0.0, 0.0),
        vec2(500.0, 900.0),
    ));
    assert_eq!(side_shift(at(40.0), narrow), -40.0);
    // The pointer on a screen to the left: the pop-up stays on its own screen.
    let left_screen = Some(egui::Rect::from_min_size(
        pos2(-1440.0, 500.0),
        vec2(1440.0, 900.0),
    ));
    assert_eq!(side_shift(at(900.0), left_screen), 0.0);
}

#[test]
fn snippets_start_without_a_description_and_old_ones_still_load() {
    let mut s = store::Store::empty(None);
    let id = s.add_text_snippet(None, "Hi", "Hello");
    assert_eq!(s.snippet(id).unwrap().1.description, "");
    let old: store::Snippet =
        serde_json::from_str(r#"{"id":1,"title":"a","content":"b"}"#).unwrap();
    assert_eq!(old.description, "");
}

/// Settings → Pop-up → Pictures in the list (FEATURES §5, §6): Small, Medium and Large give
/// picture rows of different heights (Small keeps the 40-point row); other rows stay at
/// `ROW_H` × density whatever the setting; the thumbnail fits its row.
#[test]
fn picture_rows_follow_the_picture_size_setting() {
    let heights: Vec<f32> = [28, 40, 72]
        .iter()
        .map(|h| popup_row_height(true, *h, 1.0))
        .collect();
    assert_eq!(heights, vec![40.0, 48.0, 80.0]);
    assert_eq!(
        popup_row_height(true, 300, 1.0),
        128.0,
        "a custom size is kept under 120"
    );
    for density in [0.8, 1.0, 1.2] {
        for h in [28, 40, 72, 55] {
            assert_eq!(
                popup_row_height(false, h, density),
                (tok::ROW_H * density).max(tok::CONTROL_H)
            );
            assert!(popup_row_height(true, h, density) >= popup_row_height(false, h, density));
        }
    }
    for h in [28, 40, 72] {
        let row = egui::Rect::from_min_size(
            pos2(0.0, 100.0),
            vec2(360.0, popup_row_height(true, h, 1.0)),
        );
        let tile = crate::widgets::row_tile_rect(row);
        let r = thumbnail_rect(tile, row, vec2(320.0, 200.0), h);
        assert!(row.contains_rect(r), "{h}: {r:?} leaves its row");
        assert_eq!(r.center().y, row.center().y);
        assert!(
            (r.height() - (h as f32).max(tok::TILE)).abs() < 0.01,
            "{h}: {r:?}"
        );
        assert!((r.width() / r.height() - 1.6).abs() < 0.01, "aspect kept");
    }
}

#[test]
fn popup_size_is_the_list_plus_the_detail_panel() {
    // Spec §2.3: POPUP_LIST_W 380, plus the window's 340-point detail panel.
    assert_eq!(popup_size(false), vec2(380.0, POPUP_H));
    assert_eq!(popup_size(true), vec2(380.0 + tok::DETAIL_W, POPUP_H));
}

/// #69: the wider panel grows the pop-up rightward; at a screen's right edge it moves left
/// only within that screen, and never onto the screen beside it.
#[test]
fn the_preview_moves_the_popup_only_within_its_own_screen() {
    let left = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0));
    let right = egui::Rect::from_min_size(pos2(1440.0, 0.0), vec2(1920.0, 1080.0));
    let at = |x: f32| egui::Rect::from_min_size(pos2(x, 100.0), popup_size(false));
    for x in [0.0, 400.0, 900.0, 1000.0, 1440.0 - LIST_W - 8.0] {
        let s = side_shift(at(x), Some(left));
        let moved = at(x).translate(vec2(s, 0.0));
        assert!(s <= 0.0, "{x}: it only ever moves left");
        assert!(
            moved.left() >= left.left(),
            "{x}: off the left edge of its screen"
        );
        assert!(
            moved.right() + PREVIEW_W <= left.right() - 8.0 + 0.01,
            "{x}: the panel runs onto the next screen"
        );
    }
    // Room enough: it stays where it was.
    assert_eq!(side_shift(at(300.0), Some(left)), 0.0);
    // The pointer on the other screen: the pop-up never jumps.
    assert_eq!(side_shift(at(1000.0), Some(right)), 0.0);
    // On the right-hand screen the same rule holds there.
    let far = egui::Rect::from_min_size(
        pos2(1440.0 + 1920.0 - LIST_W - 10.0, 100.0),
        popup_size(false),
    );
    let s = side_shift(far, Some(right));
    assert!(
        s < 0.0
            && far.left() + s >= right.left()
            && far.right() + s + PREVIEW_W <= right.right() - 8.0 + 0.01
    );
}

#[test]
fn stepping_wraps_round_both_ways() {
    assert_eq!(wrap_step(0, 3, 1), 1);
    assert_eq!(wrap_step(2, 3, 1), 0);
    assert_eq!(wrap_step(0, 3, -1), 2);
    assert_eq!(wrap_step(1, 3, -1), 0);
    // A selection past the end (the list shrank) is brought in first; no items: row 0.
    assert_eq!(wrap_step(9, 3, 1), 0);
    assert_eq!(wrap_step(4, 0, 1), 0);
    assert_eq!(wrap_step(0, 1, 1), 0);
}

#[test]
fn the_search_placeholder_names_the_scope() {
    assert_eq!(
        search_hint(PopupTab::History, None),
        crate::i18n::t("Search history")
    );
    assert_eq!(
        search_hint(PopupTab::Snippets, None),
        crate::i18n::t("Search snippets")
    );
    assert_eq!(
        search_hint(PopupTab::Snippets, Some("Replies")),
        crate::i18n::tf("Search {}", &[&"Replies"])
    );
}

#[test]
fn the_strip_lists_six_keys() {
    // Spec §6.9: six keys in two columns; the rest are behind "All shortcuts…".
    for auto_paste in [true, false] {
        let lines = strip_lines(auto_paste);
        assert_eq!(lines.len(), 6);
        assert_eq!(
            lines[0].1,
            crate::i18n::t(crate::app::enter_label(auto_paste))
        );
        let esc = crate::keymap::shown("list.escape").unwrap();
        assert!(lines.iter().any(|(k, _)| *k == esc));
    }
}

// ---------------------------------------------------------------- the pop-up in the app

mod in_app {
    use super::super::*;
    use crate::app::Tab;
    use crate::snippets_ui::tests::screen::{Nodes, all_named, app, has, spoken};
    use eframe::egui::accesskit;

    /// One frame of the pop-up as `update` draws it, at `time`, with `events` and `mods` held.
    fn frame_with(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        time: f64,
        mods: Modifiers,
        events: Vec<egui::Event>,
    ) -> Nodes {
        // The held keys come first, as the window system reports them.
        let mut all = vec![egui::Event::ModifiersChanged(mods)];
        all.extend(events);
        let mut input = crate::theme::tests::a11y_check::input(all);
        input.time = Some(time);
        let c = ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            crate::theme::track_hold(&c);
            app.undo_keys(&c);
            if app.popup.open.is_some() {
                app.popup_ui(ui, &c);
            }
        });
        out.textures_delta.clear();
        out.platform_output
            .accesskit_update
            .take()
            .map(|u| u.nodes)
            .unwrap_or_default()
    }

    fn frame(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Nodes {
        frame_with(ctx, app, time, Modifiers::NONE, events)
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

    fn opened(ctx: &egui::Context, tab: PopupTab) -> ShelfApp {
        let mut app = app(ctx, Tab::History);
        app.open_popup(ctx, tab);
        frame(ctx, &mut app, 1.0, vec![]);
        app
    }

    fn sel(app: &ShelfApp) -> usize {
        app.popup.open.as_ref().unwrap().sel
    }

    /// Where the first unpinned plain-text item is in the pop-up's list.
    fn first_text(app: &ShelfApp) -> (usize, u64) {
        app.popup_entries()
            .iter()
            .enumerate()
            .find_map(|(i, e)| match e {
                Entry::Clip(c)
                    if !c.pinned
                        && c.text().is_some()
                        && c.sensitive.is_none()
                        && c.lang.is_none() =>
                {
                    Some((i, c.id))
                }
                _ => None,
            })
            .unwrap()
    }

    fn has_clip(app: &ShelfApp, id: u64) -> bool {
        app.store.lock_or_recover().clips.iter().any(|c| c.id == id)
    }

    /// #231: the open shortcut pressed again with the pop-up showing steps down, wraps at
    /// the end, keeps what was typed, and a shortcut for the other list still switches it.
    #[test]
    fn the_open_shortcut_again_steps_to_the_next_item() {
        use crate::hotkeys::{HotAction, HotTarget};
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        let n = app.popup_entries().len();
        assert!(n >= 3, "the test store has items");
        app.popup.open.as_mut().unwrap().search = String::new();
        let history = Some(HotTarget::Action(HotAction::History));
        app.on_global_hotkey(&ctx, history);
        assert_eq!(sel(&app), 1);
        app.on_global_hotkey(&ctx, history);
        assert_eq!(sel(&app), 2);
        for _ in 2..n {
            app.on_global_hotkey(&ctx, history);
        }
        assert_eq!(sel(&app), 0, "wraps round after the last item");
        // Not armed while the setting is off: nothing to paste on release.
        assert!(app.popup.open.as_ref().unwrap().release.is_none());
        // The other list's shortcut opens that list afresh, as before.
        app.on_global_hotkey(&ctx, Some(HotTarget::Action(HotAction::Snippets)));
        let pp = app.popup.open.as_ref().unwrap();
        assert_eq!((pp.tab, pp.sel), (PopupTab::Snippets, 0));
    }

    /// #231: with ⇧ (⌥ when the shortcut has ⇧) added, the shortcut reaches the window as a
    /// key press and steps one item back, wrapping at the top.
    #[test]
    fn the_open_shortcut_with_shift_steps_back() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        let n = app.popup_entries().len();
        let text = app.store.lock_or_recover().settings.hotkey_history.clone();
        let (key, mods) = crate::hotkeys::reverse_combo(&text).expect("the default has one");
        frame_with(&ctx, &mut app, 1.1, mods, vec![press(key, mods)]);
        assert_eq!(sel(&app), n - 1);
        frame_with(&ctx, &mut app, 1.2, mods, vec![press(key, mods)]);
        assert_eq!(sel(&app), n - 2);
        // The plain key without the extra modifier is not a step.
        frame(&ctx, &mut app, 1.3, vec![press(key, Modifiers::NONE)]);
        assert_eq!(sel(&app), n - 2);
    }

    /// #231: letting go of the keys pastes only after the shortcut stepped, and only with
    /// the setting on; opening with a quick tap never pastes the top item.
    #[test]
    fn the_release_watch_needs_the_setting_and_a_step() {
        use crate::hotkeys::{HotAction, HotTarget};
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        app.arm_release(PopupTab::History, false);
        assert!(app.popup.open.as_ref().unwrap().release.is_none());
        app.store.lock_or_recover().settings.paste_on_release = true;
        app.arm_release(PopupTab::History, false);
        let w = app.popup.open.as_ref().unwrap().release.expect("armed");
        assert!(!w.stepped, "a tap that only opens never pastes");
        app.on_global_hotkey(&ctx, Some(HotTarget::Action(HotAction::History)));
        assert!(app.popup.open.as_ref().unwrap().release.unwrap().stepped);
        // Typing a search ends the watch.
        app.popup.open.as_mut().unwrap().search = "x".into();
        assert!(!app.popup_release_due(&ctx));
        assert!(app.popup.open.as_ref().unwrap().release.is_none());
    }

    /// #231 conflicts: j k h l with the setting on move only while no text field has the
    /// keys. With the search field hidden the pop-up filters as you type, so the letters move
    /// only while nothing is typed; with it shown they type.
    #[test]
    fn vim_keys_never_steal_letters_from_the_search() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        {
            let mut s = app.store.lock_or_recover();
            s.settings.vim_keys = true;
            s.settings.popup_show_search = false;
        }
        app.open_popup(&ctx, PopupTab::History);
        frame(&ctx, &mut app, 1.0, vec![]);
        let typed = |k: Key, t: &str| vec![press(k, Modifiers::NONE), egui::Event::Text(t.into())];
        frame(&ctx, &mut app, 1.1, typed(Key::J, "j"));
        assert_eq!(sel(&app), 1);
        assert_eq!(app.popup.open.as_ref().unwrap().search, "");
        frame(&ctx, &mut app, 1.2, typed(Key::K, "k"));
        assert_eq!(sel(&app), 0);
        // l / h switch the list.
        frame(&ctx, &mut app, 1.3, typed(Key::L, "l"));
        assert_eq!(app.popup.open.as_ref().unwrap().tab, PopupTab::Snippets);
        frame(&ctx, &mut app, 1.4, typed(Key::H, "h"));
        assert_eq!(app.popup.open.as_ref().unwrap().tab, PopupTab::History);
        // A letter that is not a key starts the filter; after that j types.
        frame(&ctx, &mut app, 1.5, typed(Key::A, "a"));
        assert_eq!(app.popup.open.as_ref().unwrap().search, "a");
        frame(&ctx, &mut app, 1.6, typed(Key::J, "j"));
        assert_eq!(app.popup.open.as_ref().unwrap().search, "aj");
        // With the field shown and focused, j types and never moves.
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        {
            let mut s = app.store.lock_or_recover();
            s.settings.vim_keys = true;
            s.settings.popup_show_search = true;
        }
        frame(&ctx, &mut app, 1.1, vec![]);
        frame(&ctx, &mut app, 1.2, typed(Key::J, "j"));
        assert_eq!(sel(&app), 0);
        assert_eq!(app.popup.open.as_ref().unwrap().search, "j");
        // Off: j is a plain letter either way.
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = crate::snippets_ui::tests::screen::app(&ctx, Tab::History);
        app.store.lock_or_recover().settings.popup_show_search = false;
        app.open_popup(&ctx, PopupTab::History);
        frame(&ctx, &mut app, 1.0, vec![]);
        frame(&ctx, &mut app, 1.2, typed(Key::J, "j"));
        assert_eq!(sel(&app), 0);
        assert_eq!(app.popup.open.as_ref().unwrap().search, "j");
    }

    /// #231: ⌃N / ⌃P move on a Mac, also from the search box (a one-line field has no line to
    /// go down to), and ⌃N / ⌃P with ⌘ or ⇧ are not them. Elsewhere Ctrl+P is still Pin.
    #[test]
    fn ctrl_n_and_p_move_only_on_a_mac() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        frame(&ctx, &mut app, 1.1, vec![]);
        let ctrl = Modifiers::CTRL;
        frame_with(&ctx, &mut app, 1.2, ctrl, vec![press(Key::N, ctrl)]);
        assert_eq!(sel(&app), usize::from(cfg!(target_os = "macos")));
        if cfg!(target_os = "macos") {
            frame_with(&ctx, &mut app, 1.3, ctrl, vec![press(Key::P, ctrl)]);
            assert_eq!(sel(&app), 0);
            // ⌘P still pins, ⌃⌘N is not ⌃N.
            let both = Modifiers {
                ctrl: true,
                mac_cmd: true,
                command: true,
                ..Modifiers::NONE
            };
            frame_with(&ctx, &mut app, 1.4, both, vec![press(Key::N, both)]);
            assert_eq!(sel(&app), 0);
        }
    }

    /// Tours §6.1: F1 opens Settings → Help "anywhere in the window", the pop-up included.
    /// Help is a screen of the full window, so the pop-up turns back into it there.
    #[test]
    fn f1_in_the_popup_opens_help_in_the_full_window() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        frame(&ctx, &mut app, 1.1, vec![press(Key::F1, Modifiers::NONE)]);
        assert!(
            app.popup.open.is_none(),
            "the pop-up is the full window again"
        );
        assert_eq!(
            (app.tab, app.settings.section),
            (Tab::Settings, crate::settings_ui::Section::Help)
        );
    }

    /// #247: ⌘F puts the focus in the search field and selects its text, also with the
    /// field switched off in Settings (then it appears, once).
    #[test]
    fn find_focuses_and_selects_the_popup_search() {
        use crate::snippets_ui::tests::screen::{all_selected, find_press};
        for field_on in [true, false] {
            let ctx = crate::theme::tests::a11y_check::context();
            let mut app = app(&ctx, Tab::History);
            app.store.lock_or_recover().settings.popup_show_search = field_on;
            app.open_popup(&ctx, PopupTab::History);
            app.popup.open.as_mut().unwrap().search = "tok".into();
            frame(&ctx, &mut app, 1.0, vec![]);
            ctx.memory_mut(|m| m.surrender_focus(popup_search_id()));
            frame(&ctx, &mut app, 1.1, vec![]);
            frame(&ctx, &mut app, 1.2, vec![find_press(Modifiers::NONE)]);
            frame(&ctx, &mut app, 1.3, vec![]);
            assert!(
                all_selected(&ctx, popup_search_id(), "tok"),
                "field_on={field_on}"
            );
            assert_eq!(app.popup.open.as_ref().unwrap().search, "tok");
        }
    }

    /// #248: ⇧↓ picks a range, ⇧Space adds the row under the cursor, Esc puts the picks away
    /// before it closes the pop-up, and Enter pastes them joined in pick order.
    #[test]
    fn snippets_are_picked_and_pasted_together_in_the_popup() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        let ids: Vec<u64> = {
            let mut s = app.store.lock_or_recover();
            s.folders.clear();
            let f = s.new_id();
            s.folders.push(crate::store::Folder {
                id: f,
                name: "Mine".into(),
                enabled: true,
                ..Default::default()
            });
            [
                ("A", "alpha"),
                ("B", "bravo"),
                ("C", "charlie"),
                ("D", "delta"),
            ]
            .iter()
            .map(|(t, c)| s.add_text_snippet(Some(f), t, c))
            .collect()
        };
        app.open_popup(&ctx, PopupTab::Snippets);
        let mut t = 1.0;
        let mut go = |app: &mut ShelfApp, key: Key, m: Modifiers| {
            t += 0.1;
            frame(&ctx, app, t, vec![press(key, m)]);
        };
        go(&mut app, Key::Num0, Modifiers::NONE); // a frame to settle
        let picks = |app: &ShelfApp| app.popup.open.as_ref().unwrap().picks.ids().to_vec();
        go(&mut app, Key::ArrowDown, Modifiers::SHIFT);
        go(&mut app, Key::ArrowDown, Modifiers::SHIFT);
        assert_eq!(picks(&app), [ids[0], ids[1], ids[2]]);
        go(&mut app, Key::ArrowUp, Modifiers::SHIFT);
        assert_eq!(picks(&app), [ids[0], ids[1]]);
        // Esc: the picks first; the pop-up stays.
        go(&mut app, Key::Escape, Modifiers::NONE);
        assert!(picks(&app).is_empty());
        assert!(
            app.popup.open.is_some(),
            "the first Esc only cleared the picks"
        );
        // Pick again: the row the cursor is on (B), ⌘↓ ⌘↓ (the cursor moves, the pick
        // stays), ⇧Space adds D.
        go(&mut app, Key::Space, Modifiers::SHIFT);
        assert_eq!(picks(&app), [ids[1]]);
        go(&mut app, Key::ArrowDown, Modifiers::COMMAND);
        go(&mut app, Key::ArrowDown, Modifiers::COMMAND);
        assert_eq!(picks(&app), [ids[1]]);
        go(&mut app, Key::Space, Modifiers::SHIFT);
        assert_eq!(picks(&app), [ids[1], ids[3]]);
        go(&mut app, Key::Enter, Modifiers::NONE);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("bravo\ndelta"));
        assert!(
            app.popup.open.is_none(),
            "the pop-up is gone after the paste"
        );
        assert!(
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .all(|c| c.text() != Some("bravo\ndelta")),
            "the joined text is no History item"
        );
    }

    /// #223: the History tab picks several items the same way: ⇧↓ a range, ⇧Space one more,
    /// ⌘-click toggles (it no longer copies), Enter pastes them joined and the joined text is
    /// no History item; ⌘P pins and ⌘⌫ deletes all of them, with one Undo.
    #[test]
    fn history_items_are_picked_and_pasted_together_in_the_popup() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        let ids: Vec<u64> = {
            let mut s = app.store.lock_or_recover();
            s.clips.clear();
            s.settings.save_duplicates = false;
            for t in ["delta", "charlie", "bravo", "alpha"] {
                s.add_text(t.into());
            }
            s.clips.iter().map(|c| c.id).collect()
        };
        app.open_popup(&ctx, PopupTab::History);
        let mut t = 1.0;
        let mut go = |app: &mut ShelfApp, key: Key, m: Modifiers| {
            t += 0.1;
            frame(&ctx, app, t, vec![press(key, m)]);
        };
        go(&mut app, Key::Num0, Modifiers::NONE); // a frame to settle
        let picks = |app: &ShelfApp| app.popup.open.as_ref().unwrap().picks.ids().to_vec();
        go(&mut app, Key::ArrowDown, Modifiers::SHIFT);
        go(&mut app, Key::ArrowDown, Modifiers::SHIFT);
        assert_eq!(picks(&app), [ids[0], ids[1], ids[2]]);
        // Esc: the picks first; the pop-up stays.
        go(&mut app, Key::Escape, Modifiers::NONE);
        assert!(picks(&app).is_empty() && app.popup.open.is_some());
        // ⌘P pins the three that are picked again; ⌘P again unpins them.
        go(&mut app, Key::ArrowUp, Modifiers::NONE);
        go(&mut app, Key::ArrowUp, Modifiers::NONE);
        go(&mut app, Key::ArrowDown, Modifiers::SHIFT);
        go(&mut app, Key::ArrowDown, Modifiers::SHIFT);
        assert_eq!(picks(&app), [ids[0], ids[1], ids[2]]);
        go(&mut app, Key::P, Modifiers::COMMAND);
        let pinned = |app: &ShelfApp| {
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .filter(|c| c.pinned)
                .count()
        };
        assert_eq!(pinned(&app), 3);
        go(&mut app, Key::P, Modifiers::COMMAND);
        assert_eq!(pinned(&app), 0);
        // One Undo for a multi-delete.
        go(&mut app, Key::Backspace, Modifiers::COMMAND);
        assert_eq!(app.store.lock_or_recover().clips.len(), 1);
        assert!(app.undo_open(&ctx));
        app.undo_delete(&ctx);
        assert_eq!(app.store.lock_or_recover().clips.len(), 4);
        // Pick alpha and charlie (⇧Space on the first, ⌘↓ ⌘↓, ⇧Space), Enter pastes them.
        app.popup.open.as_mut().unwrap().picks.clear();
        app.popup.open.as_mut().unwrap().sel = 0;
        go(&mut app, Key::Space, Modifiers::SHIFT);
        go(&mut app, Key::ArrowDown, Modifiers::COMMAND);
        go(&mut app, Key::ArrowDown, Modifiers::COMMAND);
        go(&mut app, Key::Space, Modifiers::SHIFT);
        assert_eq!(picks(&app), [ids[0], ids[2]]);
        go(&mut app, Key::Enter, Modifiers::NONE);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("alpha\ncharlie"));
        assert!(
            app.popup.open.is_none(),
            "the pop-up is gone after the paste"
        );
        assert!(
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .all(|c| c.text() != Some("alpha\ncharlie")),
            "the joined text is no History item"
        );
    }

    /// The pop-up's keys, through the whole frame (keys, list, detail panel): ↓ moves, Tab
    /// switches History / Snippets, ⌘P pins, ⌘⌫ deletes (only from an empty search box,
    /// #60), ⌘Z brings it back, Escape clears the search and then closes.
    #[test]
    fn popup_keys_route_to_the_list() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        assert!(
            ctx.memory(|m| m.has_focus(popup_search_id())),
            "the search field has the focus"
        );
        frame(
            &ctx,
            &mut app,
            1.1,
            vec![press(Key::ArrowDown, Modifiers::NONE)],
        );
        assert_eq!(sel(&app), 1);
        assert!(
            ctx.memory(|m| m.has_focus(popup_search_id())),
            "↓ leaves the focus in the search field"
        );
        frame(&ctx, &mut app, 1.2, vec![press(Key::Tab, Modifiers::NONE)]);
        assert_eq!(app.popup.open.as_ref().unwrap().tab, PopupTab::Snippets);
        frame(&ctx, &mut app, 1.3, vec![press(Key::Tab, Modifiers::NONE)]);
        assert_eq!(app.popup.open.as_ref().unwrap().tab, PopupTab::Symbols);
        frame(&ctx, &mut app, 1.35, vec![press(Key::Tab, Modifiers::NONE)]);
        assert_eq!(app.popup.open.as_ref().unwrap().tab, PopupTab::History);

        let (at, id) = first_text(&app);
        app.popup.open.as_mut().unwrap().sel = at;
        frame(&ctx, &mut app, 1.4, vec![press(Key::P, Modifiers::COMMAND)]);
        assert!(
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .any(|c| c.id == id && c.pinned),
            "⌘P pins"
        );
        frame(&ctx, &mut app, 1.5, vec![press(Key::P, Modifiers::COMMAND)]);
        let at = app
            .popup_entries()
            .iter()
            .position(|e| matches!(e, Entry::Clip(c) if c.id == id))
            .unwrap();
        app.popup.open.as_mut().unwrap().sel = at;

        // With text in the search box ⌘⌫ edits the text (#60).
        frame(&ctx, &mut app, 1.55, vec![egui::Event::Text("e".into())]);
        assert_eq!(
            app.popup.open.as_ref().unwrap().search,
            "e",
            "typing goes into the search field"
        );
        let at = app
            .popup_entries()
            .iter()
            .position(|e| matches!(e, Entry::Clip(c) if c.id == id))
            .unwrap();
        app.popup.open.as_mut().unwrap().sel = at;
        frame(
            &ctx,
            &mut app,
            1.6,
            vec![press(Key::Backspace, Modifiers::COMMAND)],
        );
        assert!(has_clip(&app, id), "⌘⌫ deleted an item while typing");
        assert_ne!(
            app.popup.open.as_ref().unwrap().search,
            "e",
            "⌘⌫ never reached the search box"
        );

        // From the empty box it deletes, and ⌘Z brings it back (undo from the pop-up).
        app.popup.open.as_mut().unwrap().search.clear();
        let at = app
            .popup_entries()
            .iter()
            .position(|e| matches!(e, Entry::Clip(c) if c.id == id))
            .unwrap();
        app.popup.open.as_mut().unwrap().sel = at;
        frame(
            &ctx,
            &mut app,
            1.7,
            vec![press(Key::Backspace, Modifiers::COMMAND)],
        );
        assert!(!has_clip(&app, id), "⌘⌫ deletes the selected item");
        frame(&ctx, &mut app, 1.8, vec![press(Key::Z, Modifiers::COMMAND)]);
        assert!(has_clip(&app, id), "⌘Z brings it back");

        // Escape: first the search, then the pop-up.
        app.popup.open.as_mut().unwrap().search = "zz".into();
        frame(
            &ctx,
            &mut app,
            1.9,
            vec![press(Key::Escape, Modifiers::NONE)],
        );
        assert_eq!(app.popup.open.as_ref().map(|p| p.search.as_str()), Some(""));
        frame(
            &ctx,
            &mut app,
            2.0,
            vec![press(Key::Escape, Modifiers::NONE)],
        );
        assert!(
            app.popup.open.is_none(),
            "Escape on an empty search closes the pop-up"
        );
    }

    /// ⌘S opens the Save to Secrets dialog in the full window and saves nothing by itself;
    /// Enter uses the item and closes the pop-up.
    #[test]
    fn save_opens_the_dialog_and_enter_closes_the_popup() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        let secrets = app.store.lock_or_recover().secrets.len();
        let (at, _) = first_text(&app);
        app.popup.open.as_mut().unwrap().sel = at;
        frame(&ctx, &mut app, 1.1, vec![press(Key::S, Modifiers::COMMAND)]);
        assert!(
            app.popup.open.is_none(),
            "the dialog belongs to the full window"
        );
        assert!(app.secrets.dialog.is_some(), "⌘S opens the Save dialog");
        assert_eq!(
            app.store.lock_or_recover().secrets.len(),
            secrets,
            "never saved without the dialog"
        );

        let mut app = opened(&ctx, PopupTab::History);
        frame(
            &ctx,
            &mut app,
            1.1,
            vec![press(Key::Enter, Modifiers::NONE)],
        );
        assert!(
            app.popup.open.is_none(),
            "Enter uses the item and closes the pop-up"
        );
    }

    /// Snippet search matches the text too (#33), and a folder's own shortcut opens the pop-up
    /// on that folder alone, named in the search placeholder.
    #[test]
    fn snippet_search_and_the_folder_popup() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::Snippets);
        let (word, id) = {
            let s = app.store.lock_or_recover();
            s.folders
                .iter()
                .flat_map(|f| f.snippets.iter().map(move |sn| (f, sn)))
                .find_map(|(f, sn)| {
                    let word = sn.content.split(|c: char| !c.is_alphanumeric()).find(|w| {
                        w.len() >= 5
                            && !sn.title.to_lowercase().contains(&w.to_lowercase())
                            && !f.name.to_lowercase().contains(&w.to_lowercase())
                    })?;
                    Some((word.to_string(), sn.id))
                })
                .expect("a snippet with a word only in its text")
        };
        app.popup.open.as_mut().unwrap().search = word.clone();
        assert!(
            app.popup_entries()
                .iter()
                .any(|e| matches!(e, Entry::Snippet { id: i, .. } if *i == id)),
            "“{word}” is in the snippet's text"
        );

        let folder = app
            .store
            .lock_or_recover()
            .folders
            .iter()
            .find(|f| f.snippets.len() > 1)
            .map(|f| (f.id, f.name.clone(), f.snippets.len()))
            .unwrap();
        let mut app = app_on_folder(&ctx, folder.0);
        let pp = app.popup.open.as_ref().unwrap();
        assert_eq!((pp.tab, pp.folder), (PopupTab::Snippets, Some(folder.0)));
        assert_eq!(
            app.popup_entries().len(),
            folder.2,
            "only that folder's snippets"
        );
        assert_eq!(
            search_hint(PopupTab::Snippets, app.popup_folder_name().as_deref()),
            crate::i18n::tf("Search {}", &[&folder.1])
        );
        // Tab goes on to Symbols and History, and round to that folder again.
        frame(&ctx, &mut app, 1.2, vec![press(Key::Tab, Modifiers::NONE)]);
        assert_eq!(app.popup.open.as_ref().unwrap().tab, PopupTab::Symbols);
        frame(&ctx, &mut app, 1.25, vec![press(Key::Tab, Modifiers::NONE)]);
        assert_eq!(app.popup.open.as_ref().unwrap().tab, PopupTab::History);
        frame(&ctx, &mut app, 1.3, vec![press(Key::Tab, Modifiers::NONE)]);
        assert_eq!(app.popup_entries().len(), folder.2, "back on the folder");
    }

    fn app_on_folder(ctx: &egui::Context, folder: u64) -> ShelfApp {
        let mut app = app(ctx, Tab::History);
        app.open_popup_folder(ctx, folder);
        frame(ctx, &mut app, 1.0, vec![]);
        app
    }

    /// Rows are read by their title (secrets by their name, hidden items as "Hidden item"),
    /// and no secret value ever reaches AccessKit, also with a secret shown in the panel.
    #[test]
    fn popup_rows_are_named_and_secrets_never_spoken() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        app.popup.open.as_mut().unwrap().preview = true;
        let secret_at = app
            .popup_entries()
            .iter()
            .position(|e| matches!(e, Entry::Clip(c) if c.secret_id().is_some()))
            .unwrap();
        app.popup.open.as_mut().unwrap().sel = secret_at;
        let nodes = frame(&ctx, &mut app, 1.1, vec![]);
        let st = app.store.lock_or_recover().settings.clone();
        let names: std::collections::HashMap<u64, String> = app
            .store
            .lock_or_recover()
            .secrets
            .iter()
            .map(|x| (x.id, x.name.clone()))
            .collect();
        let rows: Vec<_> = nodes
            .iter()
            .filter(|(_, n)| n.role() == accesskit::Role::ListItem)
            .collect();
        assert!(rows.len() >= 6, "the rows are in the tree");
        for e in app.popup_entries().iter().take(6) {
            let Entry::Clip(c) = e else { continue };
            let name = crate::views::spoken_title(c, &st, false, &names);
            assert!(
                !all_named(&nodes, &name).is_empty(),
                "no row is named {name:?}"
            );
            if let Some(sid) = c.secret_id() {
                assert_eq!(name, names[&sid], "a secret's row is read by its name only");
            }
        }
        let selected = rows
            .iter()
            .filter(|(_, n)| n.is_selected() == Some(true))
            .count();
        assert_eq!(selected, 1, "one row is selected");
        let text = spoken(&nodes);
        let values: Vec<String> = {
            let s = app.store.lock_or_recover();
            s.secrets
                .iter()
                .map(|m| s.vault.get(m.id).unwrap())
                .collect()
        };
        for v in &values {
            assert!(
                !text.contains(v.as_str()),
                "a secret value reached AccessKit"
            );
        }
        // The panel is the window's: Paste, the second use button and Show.
        assert!(has(
            &nodes,
            crate::i18n::t(crate::app::enter_label(crate::app::pastes_on_choosing(
                st.auto_paste
            )))
        ));
        assert!(has(&nodes, crate::i18n::t("Show")));
        assert!(
            has(&nodes, crate::i18n::t("Open ClipCraft"))
                && has(&nodes, crate::i18n::t("Settings…"))
        );
    }

    /// Rows of different heights (a Large picture row among 40-point rows): ↓ through the
    /// whole list keeps the selected row in view, rows never overlap, and while the strip
    /// shows the selected row ends above it.
    #[test]
    fn keyboard_scrolling_lands_on_rows_of_any_height() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        app.store.lock_or_recover().settings.popup_image_height = 72;
        app.store.lock_or_recover().settings.popup_preview = false;
        app.open_popup(&ctx, PopupTab::History);
        frame(&ctx, &mut app, 1.0, vec![]);
        let n = app.popup_entries().len();
        assert!(n > 12, "the list is longer than the pop-up");
        let footer_top = 600.0 - (tok::CONTROL_H as f64 + 9.0);
        let rows_of = |nodes: &Nodes| {
            let mut v: Vec<(accesskit::Rect, bool)> = nodes
                .iter()
                .filter(|(_, n)| n.role() == accesskit::Role::ListItem)
                .filter_map(|(_, n)| n.bounds().map(|b| (b, n.is_selected() == Some(true))))
                .collect();
            v.sort_by(|a, b| a.0.y0.total_cmp(&b.0.y0));
            v
        };
        let mut t = 1.1;
        let mut heights = std::collections::BTreeSet::new();
        for step in 1..n {
            frame(
                &ctx,
                &mut app,
                t,
                vec![press(Key::ArrowDown, Modifiers::NONE)],
            );
            // The scroll is animated: let it settle.
            frame(&ctx, &mut app, t + 0.3, vec![]);
            let nodes = frame(&ctx, &mut app, t + 0.6, vec![]);
            t += 0.7;
            assert_eq!(sel(&app), step);
            let rows = rows_of(&nodes);
            for w in rows.windows(2) {
                assert!(
                    w[0].0.y1 <= w[1].0.y0 + 0.5,
                    "rows overlap: {:?} {:?}",
                    w[0].0,
                    w[1].0
                );
            }
            for (b, _) in &rows {
                heights.insert((b.y1 - b.y0).round() as i32);
            }
            let (b, _) = rows.iter().find(|(_, s)| *s).expect("a selected row");
            assert!(
                b.y0 >= 40.0 && b.y1 <= footer_top + 0.5,
                "row {step} at {b:?} is out of view"
            );
        }
        assert!(
            heights.len() >= 2,
            "a taller picture row among the others: {heights:?}"
        );
        // Hold ⌘ past the delay: the strip shows and the selected row moves above it.
        app.popup.open.as_mut().unwrap().sel = n - 1;
        app.popup.open.as_mut().unwrap().reveal_sel = true;
        let mut nodes = Vec::new();
        let until = t + 1.5;
        while t < until {
            nodes = frame_with(&ctx, &mut app, t, Modifiers::COMMAND, vec![]);
            t += 0.1;
        }
        let strip = ctx
            .memory(|m| m.area_rect(egui::Id::unique("shortcut-strip")))
            .expect("the strip shows");
        let (b, _) = rows_of(&nodes).into_iter().find(|(_, s)| *s).unwrap();
        assert!(
            b.y1 <= strip.top() as f64 + 0.5,
            "the selected row {b:?} is under the strip at {}",
            strip.top()
        );
    }

    /// Phase 8 (P7 review): walking down through a list with tall picture rows, the "list
    /// continues" fade at the bottom never covers the selected row.
    #[test]
    fn bottom_fade_leaves_the_selected_row_readable() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        app.store.lock_or_recover().settings.popup_image_height = 72;
        app.store.lock_or_recover().settings.popup_preview = false;
        app.open_popup(&ctx, PopupTab::History);
        frame(&ctx, &mut app, 1.0, vec![]);
        let n = app.popup_entries().len();
        let mut t = 1.1;
        let mut faded_under_a_row = 0;
        for step in 1..n {
            frame(
                &ctx,
                &mut app,
                t,
                vec![press(Key::ArrowDown, Modifiers::NONE)],
            );
            frame(&ctx, &mut app, t + 0.3, vec![]);
            let nodes = frame(&ctx, &mut app, t + 0.6, vec![]);
            t += 0.7;
            let row = nodes
                .iter()
                .filter(|(_, n)| {
                    n.role() == accesskit::Role::ListItem && n.is_selected() == Some(true)
                })
                .find_map(|(_, n)| n.bounds())
                .expect("a selected row");
            if let Some((top, _)) = crate::theme::last_list_fade(&ctx) {
                assert!(
                    top as f64 >= row.y1 - 0.5,
                    "step {step}: the fade from {top} covers the selected row {row:?}"
                );
                faded_under_a_row += 1;
            }
        }
        assert!(faded_under_a_row > 0, "the list is long enough to fade");
    }

    /// Spec §4.3, §6.9: while ⌘ is held the row numbers become keycaps in place (the digit
    /// fades out), none overlapping another; once the strip shows, no keycap is on it. Without
    /// the key, nothing.
    #[test]
    fn row_keycaps_while_command_is_held() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = opened(&ctx, PopupTab::History);
        assert!(
            crate::theme::placed_badges(&ctx).is_empty(),
            "nothing while ⌘ is up"
        );
        assert_eq!(crate::theme::row_index_alpha(&ctx), 1.0);
        let mut t = 1.1;
        while t < 1.45 {
            frame_with(&ctx, &mut app, t, Modifiers::COMMAND, vec![]);
            t += 0.05;
        }
        let caps: Vec<egui::Rect> = crate::theme::placed_badges(&ctx)
            .into_iter()
            .filter(|r| r.height() == tok::KEYCAP_H)
            .collect();
        assert!(caps.len() >= 6, "a keycap for each row in view: {caps:?}");
        for (i, a) in caps.iter().enumerate() {
            assert!(
                caps.iter().skip(i + 1).all(|b| !a.intersects(*b)),
                "{a:?} overlaps"
            );
            // In the index slot: right of the selection bar, left of the tile.
            assert!(
                a.left() >= EDGE
                    && a.right()
                        <= EDGE + 4.0 + 4.0 + tok::ROW_BAR.0 + 4.0 + tok::ROW_INDEX_W + 2.0,
                "{a:?}"
            );
        }
        assert!(
            crate::theme::row_index_alpha(&ctx) < 0.05,
            "the digits give way to the keycaps"
        );
        // Held past the delay: the strip shows (with "All shortcuts…"), and no keycap is on it.
        let mut nodes = Vec::new();
        while t < 2.2 {
            nodes = frame_with(&ctx, &mut app, t, Modifiers::COMMAND, vec![]);
            t += 0.1;
        }
        assert!(
            has(&nodes, crate::i18n::t("All shortcuts…")),
            "the strip shows"
        );
        let strip = ctx
            .memory(|m| m.area_rect(egui::Id::unique("shortcut-strip")))
            .unwrap();
        assert!(
            crate::theme::placed_badges(&ctx)
                .iter()
                .all(|r| !r.intersects(strip)),
            "a badge on the strip"
        );
    }

    /// A window as the system keeps it: the frame's top-left, the content's size, and a
    /// title bar above the content while it has decorations (#174).
    struct FakeWindow {
        pos: egui::Pos2,
        inner: egui::Vec2,
        decorated: bool,
        min: egui::Vec2,
        visible: bool,
        /// What was `Visible(true)` sent after: the size and the frame the window had then.
        shown_as: Option<(egui::Vec2, bool)>,
    }

    impl FakeWindow {
        const TITLE_BAR: f32 = 32.0;

        fn info(&self) -> egui::ViewportInfo {
            let bar = if self.decorated { Self::TITLE_BAR } else { 0.0 };
            egui::ViewportInfo {
                outer_rect: Some(egui::Rect::from_min_size(
                    self.pos,
                    self.inner + vec2(0.0, bar),
                )),
                inner_rect: Some(egui::Rect::from_min_size(
                    self.pos + vec2(0.0, bar),
                    self.inner,
                )),
                ..Default::default()
            }
        }

        /// Run `f` for one frame with this window's info, then apply what it sent the
        /// way winit does: `InnerSize` sizes the content, `OuterPosition` places the frame.
        fn run(&mut self, ctx: &egui::Context, mut f: impl FnMut(&egui::Context)) {
            let mut input = egui::RawInput::default();
            input.viewports.insert(egui::ViewportId::ROOT, self.info());
            let mut out = ctx.run_ui(input, |ui| f(ui.ctx()));
            out.textures_delta.clear();
            let cmds = out
                .viewport_output
                .remove(&egui::ViewportId::ROOT)
                .map(|v| v.commands)
                .unwrap_or_default();
            for cmd in cmds {
                match cmd {
                    ViewportCommand::Decorations(on) => self.decorated = on,
                    // A larger minimum grows the window at once, as on macOS.
                    ViewportCommand::MinInnerSize(m) => {
                        self.min = m;
                        self.inner = self.inner.max(m);
                    }
                    ViewportCommand::InnerSize(s) => self.inner = s.max(self.min),
                    ViewportCommand::OuterPosition(p) => self.pos = p,
                    ViewportCommand::Visible(v) => {
                        self.visible = v;
                        if v {
                            self.shown_as = Some((self.inner, self.decorated));
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// #174: opening and closing the pop-up again and again puts the full window back at
    /// the same size and place every time; the title bar is never counted into the size.
    #[test]
    fn popup_open_close_cycles_keep_the_window_size_and_place() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        let start = (pos2(200.0, 150.0), vec2(1100.0, 680.0));
        let mut win = FakeWindow {
            pos: start.0,
            inner: start.1,
            decorated: true,
            min: FULL_MIN,
            visible: true,
            shown_as: None,
        };
        for cycle in 0..5 {
            win.run(&ctx, |c| app.open_popup(c, PopupTab::History));
            assert!(!win.decorated, "cycle {cycle}: the pop-up has no frame");
            // The pop-up is moved somewhere else before it closes.
            win.pos = pos2(600.0, 300.0);
            win.run(&ctx, |c| app.restore_full_layout(c));
            assert!(win.decorated, "cycle {cycle}: the frame is back");
            assert_eq!(
                (win.pos, win.inner),
                start,
                "cycle {cycle}: the window came back changed"
            );
        }
    }

    /// #348: dismissing the pop-up out of sight does not resize the hidden window; the full
    /// layout is sent by the next show, ahead of `Visible(true)`, and it is not the pop-up's size
    /// that the window remembers.
    #[test]
    fn hidden_popup_keeps_its_size_and_the_next_show_restores_the_full_layout() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        let start = (pos2(200.0, 150.0), vec2(1100.0, 680.0));
        let mut win = FakeWindow {
            pos: start.0,
            inner: start.1,
            decorated: true,
            min: FULL_MIN,
            visible: true,
            shown_as: None,
        };
        win.run(&ctx, |c| app.open_popup(c, PopupTab::History));
        let popup = win.inner;
        assert_ne!(popup, start.1);
        // Hide: the size stays, a restore is waiting, the pop-up is closed.
        win.run(&ctx, |c| app.leave_popup(c, true));
        win.visible = false;
        assert!(app.popup.open.is_none());
        assert!(full_layout_pending(&ctx));
        assert_eq!(win.inner, popup, "a hidden window is not resized");
        assert!(!win.decorated);
        // The frames while it is hidden do not send the full window's minimum either: it would
        // grow the hidden window (720 to 760 points on macOS).
        win.run(&ctx, |c| app.window.send_min_size(c, 1.0));
        assert_eq!(win.inner, popup, "no minimum grows the hidden window");
        // Show: the layout is back before the window is visible.
        win.run(&ctx, platform::show);
        assert!(!full_layout_pending(&ctx));
        assert_eq!(win.shown_as, Some((start.1, true)), "restored before shown");
        assert_eq!((win.pos, win.inner), start);
    }

    /// #348: opening the pop-up again from the hidden state keeps the full window's geometry
    /// (the hidden window reports the pop-up's size), and the next full window gets it.
    #[test]
    fn popup_again_after_a_hidden_dismiss_does_not_save_the_popup_size() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        let start = (pos2(200.0, 150.0), vec2(1100.0, 680.0));
        let mut win = FakeWindow {
            pos: start.0,
            inner: start.1,
            decorated: true,
            min: FULL_MIN,
            visible: true,
            shown_as: None,
        };
        win.run(&ctx, |c| app.open_popup(c, PopupTab::History));
        win.run(&ctx, |c| app.leave_popup(c, true));
        win.run(&ctx, |c| app.open_popup(c, PopupTab::Snippets));
        assert!(!full_layout_pending(&ctx), "the new pop-up took it over");
        let saved = app.popup.saved_geom.map(|r| r.size());
        assert_eq!(
            saved,
            Some(start.1),
            "the pop-up size was not kept as the window's"
        );
        // Closing it in view, and showing the full window, gives the full size at once.
        win.run(&ctx, |c| app.restore_full_layout(c));
        assert_eq!((win.pos, win.inner), start);
        assert!(win.decorated);
    }

    /// #348: the full window is shown after a hidden pop-up (tray, hotkey in window mode): the
    /// layout is there when it appears, and a plain hide of the full window leaves nothing waiting.
    #[test]
    fn full_window_after_a_hidden_popup_appears_at_full_size() {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = app(&ctx, Tab::History);
        let start = (pos2(200.0, 150.0), vec2(1100.0, 680.0));
        let mut win = FakeWindow {
            pos: start.0,
            inner: start.1,
            decorated: true,
            min: FULL_MIN,
            visible: true,
            shown_as: None,
        };
        win.run(&ctx, |c| app.leave_popup(c, true));
        assert!(!full_layout_pending(&ctx), "no pop-up, nothing to keep");
        win.run(&ctx, |c| app.open_popup(c, PopupTab::History));
        win.run(&ctx, |c| app.leave_popup(c, true));
        win.run(&ctx, |c| app.show_full(c));
        assert_eq!(win.shown_as, Some((start.1, true)));
    }
}

/// #417: a check picture of the pop-up is the size the real window has, `popup_size` times the
/// interface size, and `CLIPCRAFT_SIZE` still wins when given.
#[test]
fn the_picture_of_the_popup_follows_its_size_and_the_scale() {
    for preview in [false, true] {
        for scale in [0.9, 1.0, 1.15, 1.3] {
            let got = popup_shot_size(preview, scale, None);
            assert_eq!(got, popup_size(preview) * scale);
        }
    }
    // Bigger interface, bigger window, in proportion.
    assert!(popup_shot_size(true, 1.3, None).x > popup_shot_size(true, 1.15, None).x);
    // The scale is kept to the range Settings offers.
    assert_eq!(popup_shot_size(false, 3.0, None), popup_size(false) * 1.4);
    // An explicit size wins over the scale.
    let asked = vec2(500.0, 400.0);
    assert_eq!(popup_shot_size(true, 1.3, Some(asked)), asked);
}
