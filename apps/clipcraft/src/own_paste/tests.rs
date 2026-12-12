use super::*;
use crate::sync::LockExt;

fn field(a: usize, b: usize) -> Field {
    Field {
        id: egui::Id::unique("f"),
        range: CCursorRange::two(CCursor::new(a), CCursor::new(b)),
    }
}

#[test]
fn the_target_is_the_own_field_only_from_the_front_window() {
    let f = field(2, 2);
    // The window in front with a field focused: into the field.
    assert_eq!(
        choose_target(true, Some(f.clone())),
        Target::OwnField(f.clone())
    );
    // No field focused, or another app in front (a stale focus): the previous app.
    assert_eq!(choose_target(true, None), Target::PreviousApp);
    assert_eq!(choose_target(false, Some(f)), Target::PreviousApp);
    assert_eq!(choose_target(false, None), Target::PreviousApp);
}

#[test]
fn only_plain_text_goes_into_a_field() {
    let text = |t: &str| Placed::Text(t.into());
    assert_eq!(
        landing(Some(&text("hi")), false),
        Landing::Insert("hi".into())
    );
    // Pictures, files, secrets and hidden items copy only; so does nothing known.
    for p in [
        Some(Placed::Picture),
        Some(Placed::Files),
        Some(Placed::Concealed),
        Some(text("")),
        None,
    ] {
        assert_eq!(landing(p.as_ref(), false), Landing::Copy(CopyOnly::NotText));
    }
    // A set that is not all text copies only, whatever was placed.
    assert_eq!(
        landing(Some(&text("hi")), true),
        Landing::Copy(CopyOnly::Declined)
    );
}

#[test]
fn the_cursor_ends_after_the_text_in_characters() {
    // A selection from 3 to 1 (dragged backwards) is replaced from 1.
    let r = CCursorRange::two(CCursor::new(3), CCursor::new(1));
    assert_eq!(cursor_after(&r, "héllo→✓"), 1 + 7);
    assert_eq!(cursor_after(&CCursorRange::one(CCursor::new(4)), "ab"), 6);
    // `{cursor}` steps back, never before where the text started.
    assert_eq!(cursor_back(8, 3, 1), 5);
    assert_eq!(cursor_back(8, 99, 1), 1);
}

#[test]
fn the_window_is_restored_by_size_or_by_waiting() {
    let want = Some(egui::vec2(900.0, 600.0));
    assert!(window_restored(Some(egui::vec2(902.0, 598.0)), want, 0));
    assert!(!window_restored(Some(egui::vec2(380.0, 480.0)), want, 3));
    // It never waits forever for a window the system did not resize.
    assert!(window_restored(
        Some(egui::vec2(380.0, 480.0)),
        want,
        RESTORE_FRAMES
    ));
    // No size to compare (no window): one frame is enough.
    assert!(!window_restored(None, None, 0));
    assert!(window_restored(None, None, 1));
}

/// One frame with a single-line field `text`, the pending paste stepped before it is drawn.
fn run(
    id: egui::Id,
    ctx: &egui::Context,
    text: &mut String,
    pending: &mut Option<Pending>,
    editable: bool,
    time: f64,
) -> Option<Step> {
    let mut input = crate::theme::tests::a11y_check::input(vec![]);
    input.time = Some(time);
    let mut out = None;
    let mut frame = ctx.run_ui(input, |ui| {
        if let Some(mut p) = pending.take() {
            let s = step(&mut p, ui.ctx(), None);
            if s == Step::Wait {
                *pending = Some(p);
            }
            out = Some(s);
        }
        ui.add_enabled_ui(true, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .id(id)
                    .interactive(editable),
            );
        });
    });
    frame.textures_delta.clear();
    out
}

/// The field takes the text at the cursor, replacing a selection, with multi-byte text, and
/// a field that refuses it (not interactive) is told apart from one that took it.
#[test]
fn the_text_goes_in_at_the_cursor_and_a_refusing_field_is_noticed() {
    let ctx = egui::Context::default();
    let mut text = "añb→cd".to_string();
    let mut pending = None;
    // A first frame so the field exists, focused with a selection of "b→".
    let id = egui::Id::unique("f");
    ctx.memory_mut(|m| m.request_focus(id));
    run(id, &ctx, &mut text, &mut pending, true, 0.0);
    let sel = Field {
        id,
        range: CCursorRange::two(CCursor::new(2), CCursor::new(4)),
    };
    pending = Some(Pending::new(sel.clone(), Some(("é✓".into(), 0)), None));
    let mut steps = Vec::new();
    for n in 1..6 {
        if let Some(s) = run(id, &ctx, &mut text, &mut pending, true, f64::from(n)) {
            steps.push(s);
        }
    }
    assert_eq!(steps.last(), Some(&Step::Done), "{steps:?}");
    assert_eq!(text, "añé✓cd");

    // The same into a field that does not take input: refused, text unchanged.
    let mut text = "añb→cd".to_string();
    pending = Some(Pending::new(sel, Some(("é✓".into(), 0)), None));
    let mut steps = Vec::new();
    for n in 10..16 {
        if let Some(s) = run(id, &ctx, &mut text, &mut pending, false, f64::from(n)) {
            steps.push(s);
        }
    }
    assert_eq!(steps.last(), Some(&Step::Refused), "{steps:?}");
    assert_eq!(text, "añb→cd");
}

/// The window as the app draws it: `own_paste_step` runs before the screens, as in `logic`.
fn frame(ctx: &egui::Context, app: &mut ShelfApp, events: Vec<egui::Event>) {
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1100.0, 680.0),
        )),
        events,
        ..Default::default()
    };
    if let Some(v) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
        v.focused = Some(true);
    }
    let mut host = eframe::Frame::_new_kittest();
    let mut out = ctx.run_ui(input, |ui| {
        app.own_paste_step(ui.ctx());
        eframe::App::ui(app, ui, &mut host);
    });
    out.textures_delta.clear();
}

/// History with "zz" typed in its search box, the window in front.
fn typing_in_search() -> (egui::Context, ShelfApp) {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::test_app(&ctx);
    for _ in 0..2 {
        frame(&ctx, &mut app, vec![]);
    }
    frame(&ctx, &mut app, vec![egui::Event::Text("zz".into())]);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(app.history.search, "zz");
    (ctx, app)
}

fn first_clip(app: &ShelfApp, want: impl Fn(&crate::store::Clip) -> bool) -> u64 {
    let s = app.store.lock_or_recover();
    s.clips
        .iter()
        .find(|c| want(c))
        .map(|c| c.id)
        .expect("the sample data has one")
}

fn toast(app: &ShelfApp) -> String {
    app.toasts
        .current
        .as_ref()
        .map(|t| t.msg.clone())
        .unwrap_or_default()
}

/// #382: the pop-up opened with a field of the window focused puts a text item into that
/// field at its cursor, without hiding the window or pressing a key in another app.
#[test]
fn a_text_pick_goes_into_the_field_the_pop_up_came_from() {
    let (ctx, mut app) = typing_in_search();
    let id = first_clip(&app, |c| c.text().is_some() && c.sensitive.is_none());
    let text = app
        .store
        .lock_or_recover()
        .clips
        .iter()
        .find(|c| c.id == id)
        .and_then(|c| c.text().map(str::to_string))
        .unwrap_or_default();
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    assert!(app.own_field_active(), "the search box was the target");
    frame(&ctx, &mut app, vec![]);
    app.pick(&ctx, crate::app::Pick::Clip(id), crate::app::How::Paste);
    // The pop-up is gone and the window was not hidden: the field is waiting for its text.
    assert!(app.popup.open.is_none());
    assert!(app.popup.own_pending.is_some());
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(app.history.search, format!("zz{text}"));
    assert!(app.popup.own_pending.is_none());
    assert_eq!(toast(&app), "Pasted");
    assert!(ctx.text_edit_focused(), "the field has the focus again");
}

/// #382: a picture only copies, with a notice, and the field is left as it was.
#[test]
fn a_picture_pick_only_copies_and_says_so() {
    let (ctx, mut app) = typing_in_search();
    let id = first_clip(&app, crate::store::Clip::is_image);
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    frame(&ctx, &mut app, vec![]);
    app.pick(&ctx, crate::app::Pick::Clip(id), crate::app::How::Paste);
    assert_eq!(toast(&app), NOT_TEXT);
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(app.history.search, "zz");
    assert!(app.popup.own_pending.is_none());
    assert_eq!(app.clipboard.placed, Some(Placed::Picture));
}

/// #382: with no field of the window focused, the pick goes to the previous app as before.
#[test]
fn without_a_focused_field_the_previous_app_is_the_target() {
    let (ctx, mut app) = typing_in_search();
    ctx.memory_mut(|m| m.surrender_focus(crate::history_ui::history_search_id()));
    frame(&ctx, &mut app, vec![]);
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    assert!(!app.own_field_active());
    let id = first_clip(&app, |c| c.text().is_some() && c.sensitive.is_none());
    app.pick(&ctx, crate::app::Pick::Clip(id), crate::app::How::Paste);
    assert!(app.popup.own_pending.is_none() && app.popup.own_insert.is_none());
    assert_eq!(app.history.search, "zz");
}

/// #382: Esc in that pop-up goes back to the field and pastes nothing.
#[test]
fn closing_the_pop_up_gives_the_field_its_focus_back() {
    let (ctx, mut app) = typing_in_search();
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    frame(&ctx, &mut app, vec![]);
    app.restore_full_layout(&ctx);
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(app.history.search, "zz");
    assert!(ctx.memory(|m| m.has_focus(crate::history_ui::history_search_id())));
}

/// #382: "Paste together" and "Paste one by one" agree: text and a picture in one set is only
/// copied, with the notice, in both; all text goes in together in both.
#[test]
fn paste_together_and_one_by_one_do_the_same_for_a_mixed_set() {
    use crate::app::How;
    let texts = |app: &ShelfApp| -> Vec<u64> {
        app.store
            .lock_or_recover()
            .clips
            .iter()
            .filter(|c| c.sensitive.is_none() && c.secret_id().is_none())
            .filter(|c| c.text().is_some())
            .map(|c| c.id)
            .take(2)
            .collect()
    };
    for together in [true, false] {
        let run = |app: &mut ShelfApp, ctx: &egui::Context, ids: &[u64]| {
            if together {
                app.use_clips_joined(ctx, ids, How::Paste);
            } else {
                app.queue_into_field(ctx, ids);
            }
        };
        // Mixed: nothing goes in, and the notice says why.
        let (ctx, mut app) = typing_in_search();
        let ids = texts(&app);
        let pic = first_clip(&app, crate::store::Clip::is_image);
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        run(&mut app, &ctx, &[ids[0], pic]);
        assert!(
            app.popup
                .own_pending
                .as_ref()
                .is_some_and(|p| p.insert.is_none()),
            "together={together}: nothing is inserted"
        );
        assert_eq!(toast(&app), NOT_TEXT, "together={together}");
        assert!(!app.popup.own_declined, "taken");
        // All text: inserted, and the notice is not shown.
        let (ctx, mut app) = typing_in_search();
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        run(&mut app, &ctx, &ids);
        assert!(
            app.popup
                .own_pending
                .as_ref()
                .is_some_and(|p| p.insert.is_some()),
            "together={together}: the text goes in"
        );
    }
}

/// #382: something else asking to hide the window while the pop-up is open (a close request
/// in "keep running when closed", a hotkey) dismisses the pop-up and forgets the field,
/// instead of being ignored; a pick into the field still never hides the window.
#[test]
fn a_hide_request_while_the_pop_up_is_open_dismisses_it_and_forgets_the_field() {
    let (ctx, mut app) = typing_in_search();
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    assert!(app.own_field_active());
    app.hide_window(&ctx);
    assert!(!app.own_field_active(), "the field is forgotten");
    assert!(app.popup.own.is_none() && app.popup.own_insert.is_none());
    // Closing the pop-up now hands nothing back to the field.
    app.restore_full_layout(&ctx);
    assert!(app.popup.own_pending.is_none());
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(app.history.search, "zz");

    // A pick into the field is not a hide request: the field still gets the text.
    let (ctx, mut app) = typing_in_search();
    let id = first_clip(&app, |c| c.text().is_some() && c.sensitive.is_none());
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    frame(&ctx, &mut app, vec![]);
    app.pick(&ctx, crate::app::Pick::Clip(id), crate::app::How::Paste);
    assert!(
        app.popup
            .own_pending
            .as_ref()
            .is_some_and(|p| p.insert.is_some())
    );
}

/// #382 and the queue: "Paste next" while the pop-up from a field is open closes the pop-up
/// and forgets the field, so closing it later (Esc) inserts nothing into the field.
#[test]
fn paste_next_closes_the_own_field_pop_up_and_nothing_is_inserted_later() {
    let (ctx, mut app) = typing_in_search();
    let ids: Vec<u64> = app
        .store
        .lock_or_recover()
        .clips
        .iter()
        .filter(|c| c.sensitive.is_none() && c.secret_id().is_none() && c.text().is_some())
        .map(|c| c.id)
        .take(2)
        .collect();
    app.start_queue(&ctx, &ids);
    assert!(app.queue.active());
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    assert!(app.own_field_active());
    app.queue_next(&ctx, true);
    assert!(!app.own_field_active());
    assert!(app.popup.own_insert.is_none() && app.popup.own_pending.is_none());
    app.restore_full_layout(&ctx);
    for _ in 0..4 {
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(app.history.search, "zz", "nothing went into the field");
}

/// #382: a secret's text is not kept in what ClipCraft remembers it put on the clipboard.
#[test]
fn a_concealed_copy_keeps_no_text() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::test_app(&ctx);
    assert!(app.set_clipboard_text("top-secret-value", true));
    assert_eq!(app.clipboard.placed, Some(Placed::Concealed));
    assert!(app.set_clipboard_text("plain", false));
    assert_eq!(app.clipboard.placed, Some(Placed::Text("plain".into())));
}

/// #382: "Paste one by one" from there goes in together when all are text, and only copies
/// (with the notice) when one is not.
#[test]
fn paste_one_by_one_joins_text_and_copies_the_rest() {
    let (ctx, mut app) = typing_in_search();
    let texts: Vec<(u64, String)> = app
        .store
        .lock_or_recover()
        .clips
        .iter()
        .filter(|c| c.sensitive.is_none() && c.secret_id().is_none())
        .filter_map(|c| c.text().map(|t| (c.id, t.to_string())))
        .take(2)
        .collect();
    let ids: Vec<u64> = texts.iter().map(|(id, _)| *id).collect();
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    app.queue_into_field(&ctx, &ids);
    let joined = app
        .popup
        .own_pending
        .as_ref()
        .and_then(|p| p.insert.clone());
    let joined = joined.map(|(t, _)| t).unwrap_or_default();
    let at = |t: &str| joined.find(t);
    assert!(at(&texts[0].1) < at(&texts[1].1) && at(&texts[0].1).is_some());
    assert!(
        !app.queue.active(),
        "no queue: there is no other app to step through"
    );

    let (ctx, mut app) = typing_in_search();
    let pic = first_clip(&app, crate::store::Clip::is_image);
    app.open_popup(&ctx, crate::popup::PopupTab::History);
    app.queue_into_field(&ctx, &[ids[0], pic]);
    assert!(
        app.popup
            .own_pending
            .as_ref()
            .is_some_and(|p| p.insert.is_none())
    );
    assert_eq!(toast(&app), NOT_TEXT);
}
