//! The window's half of the clipboard tools of an AI tool (#318): `clipboard_copy`, `queue_load`,
//! `history_pin` and `secret_open`. The checks and the store's part are in
//! `ai_bridge/clipboard.rs`; this is what needs the window, the clipboard and the paste queue.
//!
//! **No tool here presses the paste key.** A copy loads the clipboard (`set_clipboard_text`), the
//! queue loads its first item (`start_queue`), a pin changes a flag and `secret_open` changes
//! the tab; none calls `after_use`, `paste_into_front_app` or the queue's `queue_next` (the
//! person's shortcut). `the_clipboard_tools_cannot_reach_a_key_press` follows the calls to prove
//! it. Each shows the person a toast that names the tool.

#![cfg_attr(
    feature = "app-store",
    allow(
        dead_code,
        reason = "the store edition serves no control channel and shows no AI tools (#475)"
    )
)]

use crate::ai_bridge::{
    ClipboardPlan, Who, clipboard_limits, clipboard_note, clipboard_plan, keep_all, keep_text,
    pin_item,
};
use crate::app::ShelfApp;
use crate::i18n::tf;
use crate::store::now_secs;
use crate::sync::LockExt;
use clipcraft_bridge::protocol::{Command, ErrorBody, ErrorCode, Reply};
use eframe::egui;
use std::time::{Duration, Instant};

/// A tool may bring the Secrets screen forward at most this often, so one that asks again and
/// again cannot keep the window out of the person's hands.
const OPEN_EVERY: Duration = Duration::from_secs(5);

fn busy(message: &str) -> ErrorBody {
    ErrorBody::new(ErrorCode::Busy, message)
}

fn practice_busy() -> ErrorBody {
    busy(
        "The person is taking a practice tour in ClipCraft, so nothing is copied or changed for AI tools until it ends. Try again in a few minutes.",
    )
}

impl ShelfApp {
    /// Run a clipboard tool's command on the window's thread (`control.rs`).
    pub(crate) fn run_ai_clipboard(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        match command {
            Command::ClipboardCopy(_) => self.ai_copy(ctx, who, command),
            Command::QueueLoad(_) => self.ai_queue(ctx, who, command),
            Command::HistoryPin(_) => self.ai_pin(ctx, who, command),
            Command::SecretOpen(_) => self.ai_open_secret(ctx, who, command),
            _ => Err(ErrorBody::new(
                ErrorCode::Unsupported,
                "not a clipboard tool",
            )),
        }
    }

    /// While the person's paste queue runs the clipboard is its: a tool must not swap the item
    /// the person is about to paste.
    fn ai_queue_running(&self) -> Result<(), ErrorBody> {
        if self.queue.active() {
            return Err(busy(
                "The person is pasting a queue in ClipCraft right now, so the clipboard is not changed. Try again when it ends.",
            ));
        }
        Ok(())
    }

    fn ai_copy(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            return Err(practice_busy());
        }
        self.ai_queue_running()?;
        let plan = {
            let s = self.store.lock_or_recover();
            crate::ai_bridge::check_held(&s)?;
            let plan = clipboard_plan(&s, command)?;
            clipboard_limits(&s, &who.id, &plan, now_secs())?;
            plan
        };
        let ClipboardPlan::Copy { text, keep, item } = &plan else {
            return Err(ErrorBody::new(ErrorCode::Unsupported, "not a copy"));
        };
        let (keep, item) = (*keep, *item);
        // A temporary copy is marked private, so other clipboard managers leave it alone.
        let conceal = keep == clipcraft_bridge::clipboard::KeepCopy::Temporary;
        if !self.set_clipboard_text(text, conceal) {
            self.toasts.clipboard_error(ctx);
            return Err(ErrorBody::new(
                ErrorCode::Failed,
                "the clipboard did not take the text",
            ));
        }
        let saved = {
            let mut s = self.store.lock_or_recover();
            let saved = match item {
                Some(id) => {
                    s.mark_used(id);
                    true
                }
                None => keep_text(&mut s, text, keep),
            };
            clipboard_note(&mut s, &who.id, &plan, false, now_secs());
            saved
        };
        self.toasts.info(
            ctx,
            tf(
                "{} put text on your clipboard (nothing was pasted)",
                &[&who.name],
            ),
        );
        Ok(Reply::Copied {
            clipboard: true,
            saved,
        })
    }

    fn ai_queue(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            return Err(practice_busy());
        }
        self.ai_queue_running()?;
        let ids = {
            let mut s = self.store.lock_or_recover();
            crate::ai_bridge::check_held(&s)?;
            let plan = clipboard_plan(&s, command)?;
            let now = now_secs();
            clipboard_limits(&s, &who.id, &plan, now)?;
            let ids = match &plan {
                ClipboardPlan::Queue { ids } => ids.clone(),
                ClipboardPlan::QueueTexts { texts } => keep_all(&mut s, texts)?,
                _ => return Err(ErrorBody::new(ErrorCode::Unsupported, "not a queue")),
            };
            clipboard_note(&mut s, &who.id, &plan, false, now);
            ids
        };
        // The first item goes on the clipboard; the person pastes and moves on themselves.
        self.start_queue_stored(ctx, &ids);
        let Some(items) = self.queue.queue.as_ref().map(|q| q.place().1) else {
            return Err(ErrorBody::new(
                ErrorCode::Failed,
                "ClipCraft could not load the paste queue",
            ));
        };
        self.toasts.info(
            ctx,
            tf(
                "{} loaded the paste queue (nothing was pasted)",
                &[&who.name],
            ),
        );
        Ok(Reply::Queued {
            items: items as u64,
        })
    }

    fn ai_pin(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            return Err(practice_busy());
        }
        let (id, pinned, changed) = {
            let mut s = self.store.lock_or_recover();
            crate::ai_bridge::check_held(&s)?;
            let plan = clipboard_plan(&s, command)?;
            let now = now_secs();
            clipboard_limits(&s, &who.id, &plan, now)?;
            let ClipboardPlan::Pin { id, pinned, title } = &plan else {
                return Err(ErrorBody::new(ErrorCode::Unsupported, "not a pin"));
            };
            let (id, pinned) = (*id, *pinned);
            let changed = pin_item(&mut s, id, pinned, title.as_deref());
            clipboard_note(&mut s, &who.id, &plan, changed, now);
            (id, pinned, changed)
        };
        if changed {
            let said = if pinned {
                "{} pinned an item"
            } else {
                "{} unpinned an item"
            };
            self.toasts.info(ctx, tf(said, &[&who.name]));
        }
        Ok(Reply::Pinned { id, pinned })
    }

    /// Show the Secrets screen with this secret selected. Its value stays masked: the person
    /// shows or copies it themselves, here.
    fn ai_open_secret(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            return Err(practice_busy());
        }
        if self
            .control
            .last_open
            .is_some_and(|at| at.elapsed() < OPEN_EVERY)
        {
            return Err(busy(
                "ClipCraft just opened a secret for the person. Wait a few seconds before asking again.",
            ));
        }
        let secret = {
            let s = self.store.lock_or_recover();
            crate::ai_bridge::check_held(&s)?;
            let ClipboardPlan::Open { secret } = clipboard_plan(&s, command)? else {
                return Err(ErrorBody::new(ErrorCode::Unsupported, "not a secret"));
            };
            secret
        };
        self.control.last_open = Some(Instant::now());
        self.tab = crate::app::Tab::Secrets;
        self.secrets.selected = Some(secret);
        self.secrets.search.clear();
        // Whatever was shown is masked again.
        self.secrets.revealed = None;
        self.show_full(ctx);
        self.toasts.info(
            ctx,
            tf("{} asks you to open a secret in ClipCraft", &[&who.name]),
        );
        Ok(Reply::Done)
    }
}

#[cfg(test)]
mod tests;
