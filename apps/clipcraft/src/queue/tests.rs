use super::*;

fn q(ids: &[u64]) -> PasteQueue {
    PasteQueue::new(ids).unwrap()
}

#[test]
fn a_queue_needs_two_items_and_keeps_pick_order() {
    assert!(PasteQueue::new(&[]).is_none());
    assert!(PasteQueue::new(&[7]).is_none());
    assert!(
        PasteQueue::new(&[7, 7]).is_none(),
        "the same item twice is one"
    );
    let queue = q(&[9, 3, 5, 3]);
    assert_eq!(queue.current(), Some(9));
    assert_eq!(queue.place(), (1, 3));
}

#[test]
fn it_steps_through_the_items_and_stops_at_the_end() {
    let mut queue = q(&[1, 2, 3]);
    assert!(!queue.on_last());
    assert_eq!(queue.advance(), Advance::Next);
    assert_eq!((queue.current(), queue.place()), (Some(2), (2, 3)));
    assert_eq!(queue.advance(), Advance::Next);
    assert_eq!((queue.current(), queue.place()), (Some(3), (3, 3)));
    assert!(queue.on_last());
    assert_eq!(queue.advance(), Advance::Done, "it does not wrap round");
    assert_eq!(queue.current(), Some(3), "and stays where it was");
}

#[test]
fn a_deleted_item_is_skipped() {
    // Gone before the current one: the current one stays.
    let mut queue = q(&[1, 2, 3, 4]);
    queue.advance();
    queue.advance();
    assert!(!queue.drop_missing(|id| id != 1));
    assert_eq!((queue.current(), queue.place()), (Some(3), (2, 3)));
    // The current one gone: the one after it takes its place.
    assert!(queue.drop_missing(|id| id != 3));
    assert_eq!((queue.current(), queue.place()), (Some(4), (2, 2)));
    // The current one is the last and gone: nothing current is left of it.
    assert!(queue.drop_missing(|id| id != 4));
    assert_eq!(queue.current(), None);
    assert_eq!(queue.place().1, 1);
}

#[test]
fn every_item_gone_leaves_an_empty_queue() {
    let mut queue = q(&[1, 2]);
    assert!(queue.drop_missing(|_| false));
    assert_eq!(queue.current(), None);
    assert_eq!(queue.advance(), Advance::Done);
}

/// An app on the sample data with five plain texts, newest first: alpha, bravo, charlie, delta,
/// echo (the ids in that order).
fn app_with_texts(ctx: &egui::Context) -> (ShelfApp, Vec<u64>) {
    crate::i18n::set_language(crate::i18n::Language::English);
    let app = crate::app::tests::test_app(ctx);
    let ids = {
        let mut s = app.store.lock_or_recover();
        s.clips.clear();
        s.settings.save_duplicates = false;
        for t in ["echo", "delta", "charlie", "bravo", "alpha"] {
            s.add_text(t.into());
        }
        s.clips.iter().map(|c| c.id).collect::<Vec<u64>>()
    };
    (app, ids)
}

/// One frame at time `t`: `act` runs inside it (so `ctx.input` has the time), then the
/// queue's own per-frame work, with `keys` pressed.
fn frame(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    t: f64,
    keys: &[egui::Key],
    act: impl FnOnce(&mut ShelfApp, &egui::Context),
) {
    let mut input = egui::RawInput {
        time: Some(t),
        ..Default::default()
    };
    for key in keys {
        input.events.push(egui::Event::Key {
            key: *key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    let mut act = Some(act);
    let mut out = ctx.run_ui(input, |ui| {
        if let Some(act) = act.take() {
            act(app, ui.ctx());
        }
        app.queue_frame(ui.ctx());
    });
    out.textures_delta.clear();
}

fn on_clipboard(app: &ShelfApp) -> Option<&str> {
    app.clipboard.last_text.as_deref()
}

/// Four picked items: the first goes on the clipboard at once, each Next gives the following
/// one in pick order, the queue ends after the last, and nothing becomes a History item.
#[test]
fn next_gives_the_picked_items_one_at_a_time_and_the_end_stops_it() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = app_with_texts(&ctx);
    let before = app.store.lock_or_recover().clips.len();
    // Pick order is not list order: charlie, alpha, delta, bravo.
    let picked = [ids[2], ids[0], ids[3], ids[1]];
    frame(&ctx, &mut app, 1.0, &[], |app, ctx| {
        app.start_queue(ctx, &picked);
    });
    assert_eq!(on_clipboard(&app), Some("charlie"));
    assert_eq!(
        app.queue.queue.as_ref().map(PasteQueue::place),
        Some((1, 4))
    );
    assert!(app.hotkeys.queue_active, "the shortcut is on while it runs");
    let mut t = 1.0;
    for (n, want) in ["alpha", "delta", "bravo"].into_iter().enumerate() {
        t += 0.1;
        frame(&ctx, &mut app, t, &[], |app, ctx| {
            app.queue_next(ctx, false);
        });
        assert_eq!(on_clipboard(&app), Some(want));
        assert_eq!(
            app.queue.queue.as_ref().map(PasteQueue::place),
            Some((n + 2, 4))
        );
    }
    t += 0.1;
    frame(&ctx, &mut app, t, &[], |app, ctx| {
        app.queue_next(ctx, false);
    });
    assert!(!app.queue.active(), "after the last one it is over");
    assert!(!app.hotkeys.queue_active, "and the shortcut is free again");
    assert_eq!(
        app.store.lock_or_recover().clips.len(),
        before,
        "no queue item became a History item"
    );
}

/// With "Paste automatically" the shortcut pastes the current item, and the next one is
/// loaded only a moment later (the paste key must land first); a second press in between
/// does nothing; the last paste ends the queue after that moment.
#[test]
fn pasting_waits_for_the_key_to_land_before_loading_the_next_item() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = app_with_texts(&ctx);
    frame(&ctx, &mut app, 1.0, &[], |app, ctx| {
        app.start_queue(ctx, &[ids[0], ids[1]]);
    });
    assert_eq!(on_clipboard(&app), Some("alpha"));
    frame(&ctx, &mut app, 2.0, &[], |app, ctx| {
        app.queue_next(ctx, true);
    });
    assert_eq!(
        on_clipboard(&app),
        Some("alpha"),
        "alpha is what gets pasted"
    );
    let writes = app.clipboard.writes;
    frame(&ctx, &mut app, 2.2, &[], |app, ctx| {
        app.queue_next(ctx, true);
    });
    assert_eq!(
        app.clipboard.writes, writes,
        "a press while it settles waits"
    );
    frame(&ctx, &mut app, 3.2, &[], |_, _| {});
    assert_eq!(
        on_clipboard(&app),
        Some("bravo"),
        "then the next one is loaded"
    );
    assert_eq!(
        app.queue.queue.as_ref().map(PasteQueue::place),
        Some((2, 2))
    );
    frame(&ctx, &mut app, 4.0, &[], |app, ctx| {
        app.queue_next(ctx, true);
    });
    assert!(app.queue.active(), "the last paste is still landing");
    frame(&ctx, &mut app, 5.1, &[], |_, _| {});
    assert!(!app.queue.active(), "then the queue is over");
}

/// Esc ends it from the window; a deleted item is skipped; one item is no queue.
#[test]
fn esc_ends_it_a_deleted_item_is_skipped_and_one_item_is_no_queue() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = app_with_texts(&ctx);
    frame(&ctx, &mut app, 1.0, &[], |app, ctx| {
        app.start_queue(ctx, &[ids[0]]);
    });
    assert!(!app.queue.active(), "one item is just a paste");
    assert!(
        app.toasts.current.is_some(),
        "and the toast says to pick more"
    );
    frame(&ctx, &mut app, 2.0, &[], |app, ctx| {
        app.start_queue(ctx, &[ids[0], ids[1], ids[2]]);
    });
    assert_eq!(on_clipboard(&app), Some("alpha"));
    app.store.lock_or_recover().take_clip(ids[1]);
    frame(&ctx, &mut app, 3.0, &[], |app, ctx| {
        app.queue_next(ctx, false);
    });
    assert_eq!(on_clipboard(&app), Some("charlie"), "bravo was deleted");
    frame(&ctx, &mut app, 4.0, &[egui::Key::Escape], |_, _| {});
    assert!(!app.queue.active());
    assert!(!app.hotkeys.queue_active);
}

/// A picture is an item like any other: it goes on the clipboard alone.
#[test]
fn a_picture_goes_on_the_clipboard_alone() {
    let ctx = crate::theme::tests::a11y_check::context();
    let (mut app, ids) = app_with_texts(&ctx);
    let pic = {
        let mut s = app.store.lock_or_recover();
        s.add_image(2, 2, vec![0; 16], 4242);
        s.clips.iter().find(|c| c.is_image()).unwrap().id
    };
    frame(&ctx, &mut app, 1.0, &[], |app, ctx| {
        app.start_queue(ctx, &[ids[0], pic, ids[1]]);
    });
    assert_eq!(on_clipboard(&app), Some("alpha"));
    let writes = app.clipboard.writes;
    frame(&ctx, &mut app, 2.0, &[], |app, ctx| {
        app.queue_next(ctx, false);
    });
    assert_eq!(app.clipboard.writes, writes + 1, "the picture alone");
    assert_eq!(on_clipboard(&app), Some("alpha"), "no text written with it");
    frame(&ctx, &mut app, 3.0, &[], |app, ctx| {
        app.queue_next(ctx, false);
    });
    assert_eq!(on_clipboard(&app), Some("bravo"));
}

#[test]
fn the_hint_says_what_the_shortcut_does() {
    assert!(hint_text("", true).contains("Next"));
    assert!(hint_text("⌥⌘J", true).contains("⌥⌘J"));
    assert!(hint_text("⌥⌘J", true).contains("moves on"));
    assert!(hint_text("⌥⌘J", false).starts_with("Paste it"));
}

/// #366: the key that starts pasting one by one is the keymap's.
#[test]
fn a_remapped_queue_key_starts_it_and_the_old_one_does_not() {
    use crate::keymap::tests::{chord_press, frame, press, remap};
    let read = |text: &str| {
        let (key, mods) = chord_press(text);
        frame(vec![press(key, mods)], take_queue_key)
    };
    assert!(read("Mod+Shift+O"));
    assert!(!read("Mod+Alt+Shift+O"), "Alt added is another key");
    let _moved = remap(&[("queue.start", "Mod+Alt+J")]);
    assert!(!read("Mod+Shift+O"));
    assert!(read("Mod+Alt+J"));
}
