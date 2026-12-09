//! The window's side of "tell me when something becomes temporary" and of the tray clock
//! (#364): the store's events become one notice (`temp_notice`), said the way Settings →
//! Privacy & secrets → Temporary items chose, and the clock on the tray icon follows the time
//! left. Nothing here runs while no temporary item exists, apart from looking at the store's
//! version, so idle CPU stays where #346 put it.

use crate::app::{ShelfApp, Tab};
use crate::platform;
use crate::store::now_secs;
use crate::sync::LockExt;
use crate::temp_notice::{self as tn, Action};
use clipcraft_model::TemporaryNotice;
use eframe::egui;
use std::sync::Arc;
use std::time::Duration;

/// The clock is looked at, and the icon sent, at most this often while an item waits.
pub const CLOCK_EVERY: Duration = Duration::from_secs(1);

/// When the window must draw again for the clock: each `CLOCK_EVERY` while a temporary item
/// waits, never otherwise, so an idle ClipCraft asks for no frames (#346).
pub fn clock_repaint(steps: Option<u8>) -> Option<Duration> {
    steps.map(|_| CLOCK_EVERY)
}

impl ShelfApp {
    /// Once per frame (from `handle_tray`): say what became temporary, act on a notification's
    /// buttons, and keep the tray clock right.
    pub(crate) fn temporary_signals(&mut self, ctx: &egui::Context) {
        tn::set_waker(ctx);
        let real = Arc::clone(self.real_store());
        let time = ctx.input(|i| i.time);
        let now = now_secs();

        // What became temporary since the last frame.
        let (events, mode, version) = {
            let mut s = real.lock_or_recover();
            (tn::drain(&mut s), s.settings.temporary_notice, s.version)
        };
        // The system is asked nothing at all unless its notifications are the choice.
        if mode == TemporaryNotice::System
            && !std::mem::replace(&mut self.window.temp.support_read, true)
        {
            platform::refresh_notice_support();
        }
        if mode != TemporaryNotice::Off {
            self.window.temp.batch.push(time, events);
        }
        if let Some(burst) = self.window.temp.batch.take_due(time) {
            let waiting = {
                let s = real.lock_or_recover();
                tn::still_waiting(&s, burst)
            };
            if let Some(notice) = tn::compose(&waiting, now) {
                self.announce_temporary(ctx, mode, &notice);
            }
        }
        if let Some(after) = self.window.temp.batch.due_in(time) {
            ctx.request_repaint_after(Duration::from_secs_f64(after.max(0.05)));
        }

        // The buttons of a system notification.
        for (action, id) in tn::take_actions() {
            self.notice_action(ctx, action, id);
        }

        // The clock: worked out when the history changed, and each second while it shows.
        let st = &self.window.temp;
        let due =
            st.clock_version != Some(version) || time - st.clock_at >= CLOCK_EVERY.as_secs_f64();
        if !due {
            return;
        }
        let delivered = std::mem::take(&mut self.window.temp.delivered);
        self.window
            .temp
            .messages
            .retain(|id, _| delivered.contains(id));
        let (steps, still, gone) = {
            let s = real.lock_or_recover();
            let (still, gone): (Vec<u64>, Vec<u64>) = delivered
                .into_iter()
                .partition(|id| tn::is_waiting(&s, *id));
            (crate::tray_clock::steps_left(&s, now), still, gone)
        };
        for id in gone {
            platform::withdraw_notice(id);
        }
        self.window.temp.delivered = still;
        self.window.temp.clock_version = Some(version);
        self.window.temp.clock_at = time;
        if let Some(t) = &mut self.window.tray {
            t.set_clock(steps);
        }
        if let Some(after) = clock_repaint(steps) {
            ctx.request_repaint_after(after);
        }
    }

    /// Say it: a message in the window, or the system's notification, which falls back to the
    /// message when this build or the system can't show one (never silently).
    fn announce_temporary(
        &mut self,
        ctx: &egui::Context,
        mode: TemporaryNotice,
        notice: &tn::Notice,
    ) {
        let focused = ctx.input(|i| i.viewport().focused) == Some(true);
        let in_app = |app: &mut Self| {
            app.toasts.info(ctx, notice.message());
        };
        match mode {
            TemporaryNotice::Off => {}
            TemporaryNotice::InApp => in_app(self),
            // The person is looking at ClipCraft: the message is where they are looking.
            TemporaryNotice::System if focused => in_app(self),
            TemporaryNotice::System => {
                let first = notice.items.first().copied().unwrap_or(0);
                if platform::notify_temporary(
                    &notice.title,
                    &notice.body,
                    first,
                    notice.left,
                    notice.buttons(),
                ) {
                    self.window.temp.delivered.push(first);
                    self.window.temp.messages.insert(first, notice.message());
                } else {
                    in_app(self);
                }
            }
        }
    }

    /// A button of the notification (or a click on it) for item `id`, if it is still there.
    pub(crate) fn notice_action(&mut self, ctx: &egui::Context, action: Action, id: u64) {
        // The system could not show it after all: the message goes in the window, once (#368).
        if action == Action::NotShown {
            self.window.temp.delivered.retain(|d| *d != id);
            if let Some(message) = self.window.temp.messages.remove(&id) {
                self.toasts.info(ctx, message);
            }
            return;
        }
        // The notification is about a real item: practice mode's sample store has ids of its
        // own, so acting there could reach another item. Leave it first.
        if self.practising() {
            self.leave_practice_keeping_place();
        }
        let (there, waiting) = {
            let s = self.real_store().lock_or_recover();
            (s.clips.iter().any(|c| c.id == id), tn::is_waiting(&s, id))
        };
        match action {
            Action::NotShown => {}
            Action::Open => {
                self.tab = Tab::History;
                self.show_full_from(ctx, crate::tours::ShownFrom::Other);
                if there {
                    self.select_clip(id);
                }
            }
            _ if !waiting => {}
            Action::Keep => self.toggle_temporary(id),
            Action::Delete => self.delete_clip(ctx, id),
            Action::SaveToSecrets => {
                self.tab = Tab::History;
                self.show_full_from(ctx, crate::tours::ShownFrom::Other);
                self.save_clip_to_secrets(id);
            }
        }
    }
}

impl ShelfApp {
    /// On quit: take back the system notifications still showing, since their items go with
    /// ClipCraft (temporary items are never saved).
    pub(crate) fn withdraw_temporary_notices(&mut self) {
        for id in std::mem::take(&mut self.window.temp.delivered) {
            platform::withdraw_notice(id);
        }
    }
}

#[cfg(test)]
mod tests {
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
}
