use super::*;

#[test]
fn the_clock_asks_for_frames_only_while_an_item_waits() {
    assert_eq!(clock_repaint(None), None);
    assert_eq!(clock_repaint(Some(1)), Some(CLOCK_EVERY));
    assert_eq!(
        clock_repaint(Some(crate::tray_clock::STEPS)),
        Some(CLOCK_EVERY)
    );
    assert!(
        CLOCK_EVERY >= Duration::from_secs(1),
        "at most about once a second"
    );
}

/// A button on an old notification whose item was kept meanwhile (or whose id now names an
/// ordinary item) changes nothing: only an item still waiting to be removed is acted on.
#[test]
fn a_stale_notification_button_never_touches_another_item() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::test_app(&ctx);
    let ordinary = {
        let mut s = app.store.lock_or_recover();
        s.add_text("an ordinary item".into());
        s.clips[0].id
    };
    app.notice_action(&ctx, Action::Delete, ordinary);
    app.notice_action(&ctx, Action::Keep, ordinary);
    let s = app.store.lock_or_recover();
    let c = s.clips.iter().find(|c| c.id == ordinary);
    assert!(c.is_some_and(|c| c.sensitive.is_none() && c.expires_at.is_none()));
}

/// #368: a system notification that could not be shown (no notification service, the
/// permission refused) is said in the window instead, once, and only for a notice sent.
#[test]
fn a_notification_the_system_could_not_show_is_said_in_the_window() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::test_app(&ctx);
    app.notice_action(&ctx, Action::NotShown, 9);
    assert!(app.toasts.current.is_none(), "nothing was sent for item 9");
    app.window.temp.delivered.push(9);
    app.window.temp.messages.insert(
        9,
        "Card number is temporary. It will be removed in 1 min.".into(),
    );
    app.notice_action(&ctx, Action::NotShown, 9);
    assert!(app.toasts.current.is_some());
    assert!(app.window.temp.delivered.is_empty() && app.window.temp.messages.is_empty());
}
