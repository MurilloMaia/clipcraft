//! "May this tool change your snippet?" (#316): the question an AI tool's `snippet_update` puts
//! to the person when the snippet is not one the tool made (docs/dev/mcp.md decision 8). The same
//! dialog asks about the other two things a tool cannot do on its own (#319): adding the snippets
//! of a file (`AskKind::Import`) and deleting history items (`AskKind::Delete`); each has its own
//! words and button, and the same rules.
//!
//! A dialog over the whole window, drawn from `ShelfApp::update` while a question waits
//! (`Store::ai_confirm`, `ai_bridge/writes.rs`). It is made to be answered from the keyboard and
//! to say no by default:
//!
//! * **Deny has the focus** when it opens, so Enter and Space deny; Esc denies. Tab reaches
//!   "Allow change" next. Nothing the tool sends can answer for the person.
//! * **Not by accident.** The window comes forward on its own, maybe while the person is typing
//!   elsewhere: for [`ARM_SECS`] after a question shows, the focus is kept on Deny and "Allow
//!   change" does nothing, so a Tab and an Enter typed for another app cannot allow it.
//! * It says who asks, which snippet, and what would change, field by field: the text as it is
//!   now and as it would become, cleaned of hidden characters.
//! * No answer within the time shown counts as Deny; the tool is told so.
//! * A screen reader hears the question as soon as it opens (an announcement), and the window
//!   comes forward on its own (`handle_control`).
//!
//! Allowing is undoable for a few seconds like any change a tool makes (the toast's Undo).

use crate::ai_bridge::{AskKind, Draft};
use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::snippets_ui::{field_label, help_line};
use crate::sync::LockExt;
use crate::theme::{self as th, Hint as _, Step, Weight, tok};
use crate::widgets::{self as w, Kind};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};
use std::time::{Duration, Instant};

/// How long after a question shows "Allow change" starts to work (seconds).
pub(crate) const ARM_SECS: f64 = 1.0;

/// A block of text in a quiet box: what a field is now, or would become.
fn text_box(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    egui::Frame::new()
        .fill(pal.hover)
        .stroke(Stroke::new(1.0, pal.border_subtle))
        .corner_radius(CornerRadius::same(th::control_radius()))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(
                    RichText::new(if text.is_empty() { t("(empty)") } else { text })
                        .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                        .color(pal.text_primary),
                )
                .wrap(),
            );
        });
}

/// One changed field: its name, and now → would become (each in a box when it has lines).
fn change(ui: &mut egui::Ui, line: &crate::ai_bridge::ChangeLine) {
    field_label(ui, t(line.what));
    ui.spacing_mut().item_spacing.y = 4.0;
    if line.block {
        help_line(ui, t("Now"));
        text_box(ui, &line.before);
        help_line(ui, t("Would become"));
        text_box(ui, &line.after);
    } else {
        text_box(ui, &tf("{} → {}", &[&line.before, &line.after]));
    }
    ui.add_space(4.0);
}

/// One thing the question states: a count, a file's name or an item to delete.
fn fact(ui: &mut egui::Ui, f: &crate::ai_bridge::Fact) {
    field_label(ui, t(f.what));
    ui.spacing_mut().item_spacing.y = 4.0;
    text_box(ui, &f.text);
    ui.add_space(4.0);
}

/// How the question reads, for the dialog and for a screen reader.
pub(crate) fn heading(draft: &Draft) -> String {
    match draft.kind {
        AskKind::Change => tf("{} wants to change a snippet", &[&draft.client]),
        AskKind::Import => tf("{} wants to add snippets from a file", &[&draft.client]),
        AskKind::Delete => tf("{} wants to delete history items", &[&draft.client]),
    }
}

/// What the dialog says under its title.
fn lead(draft: &Draft) -> String {
    match draft.kind {
        AskKind::Change => {
            let place = if draft.folder.is_empty() {
                draft.title.clone()
            } else {
                format!("{} › {}", draft.folder, draft.title)
            };
            tf(
                "“{}” was not made by this tool, or you have edited it since. Allow the change below?",
                &[&place],
            )
        }
        AskKind::Import => t(
            "These snippets would be added to yours, marked as made by AI. Nothing you have is replaced or removed. Allow it?",
        )
        .to_string(),
        AskKind::Delete => t("These items would be deleted from your history. Allow it?").to_string(),
    }
}

/// The note about time and Undo at the foot of the dialog.
fn foot(kind: AskKind, secs: u64) -> String {
    match kind {
        AskKind::Change => tf(
            "No answer in {} s counts as Deny. After you allow it, Undo brings the old text back for a few seconds.",
            &[&secs],
        ),
        AskKind::Import => tf(
            "No answer in {} s counts as Deny. After you allow it, Undo takes the new snippets out again for a few seconds.",
            &[&secs],
        ),
        AskKind::Delete => tf(
            "No answer in {} s counts as Deny. After you allow it, Undo brings the items back for a few seconds.",
            &[&secs],
        ),
    }
}

impl ShelfApp {
    /// Is the question open? (Lists and the window's shortcuts leave their keys to it.)
    pub(crate) fn ai_confirm_open(&self) -> bool {
        self.dialogs.ai_confirm.is_some()
    }

    /// Draw the first waiting question, and send the person's answer to the tool that waits for
    /// it. Called every frame.
    pub(crate) fn ai_confirm_dialog(&mut self, ctx: &egui::Context) {
        let first = {
            let mut s = self.real_store().lock_or_recover();
            s.ai_confirm.expire(Instant::now());
            s.ai_confirm
                .first()
                .map(|(c, n)| (c.id, c.draft.clone(), c.until, n))
        };
        let Some((id, draft, until, waiting)) = first else {
            if self.dialogs.ai_confirm.take().is_some() {
                crate::views::forget_focus(ctx, egui::Id::unique("ai-confirm"));
            }
            return;
        };
        let modal_id = egui::Id::unique("ai-confirm");
        if self.dialogs.ai_confirm != Some(id) {
            // Another question: Deny gets the focus again.
            crate::views::forget_focus(ctx, modal_id);
            self.dialogs.ai_confirm = Some(id);
            self.dialogs.ai_confirm_since = ctx.input(|i| i.time);
            crate::widgets::announce(ctx, heading(&draft));
        }
        let armed = ctx.input(|i| i.time) - self.dialogs.ai_confirm_since >= ARM_SECS;
        let left = until.saturating_duration_since(Instant::now());
        ctx.request_repaint_after(Duration::from_millis(250));
        let mut answer: Option<bool> = None;
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_FORM - 40.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            th::dialog_title(ui, &heading(&draft));
            crate::settings_ui::dialog_body(ui, &lead(&draft));
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for line in &draft.lines {
                        change(ui, line);
                    }
                    for f in &draft.facts {
                        fact(ui, f);
                    }
                });
            if waiting > 1 {
                help_line(ui, &tf("{} more questions are waiting.", &[&(waiting - 1)]));
            }
            help_line(ui, &foot(draft.kind, left.as_secs().saturating_add(1)));
            // The buttons keep their ids whatever is above them (a line that says more questions
            // wait comes and goes), so the focus stays on Deny.
            let b = ui
                .push_id("ai-confirm-buttons", |ui| {
                    let (allow, kind) = match draft.kind {
                        AskKind::Change => ("Allow change", Kind::Primary),
                        AskKind::Import => ("Allow import", Kind::Primary),
                        AskKind::Delete => ("Delete items", Kind::DangerFill),
                    };
                    w::dialog_buttons(ui, "Deny", allow, kind, None)
                })
                .inner;
            let deny = b.cancel.hint("", "esc");
            crate::views::focus_once(ui, modal_id, &deny);
            // A change of the dialog's size can drop the focus (a line that says more questions
            // wait comes in): with nothing focused, Deny is, so Enter never means yes.
            // Until it is armed, Deny keeps the focus whatever was typed.
            if !armed || ui.memory(|m| m.focused().is_none()) {
                deny.request_focus();
            }
            if deny.clicked() {
                answer = Some(false);
            }
            if b.confirm.clicked() && armed {
                answer = Some(true);
            }
        });
        if resp.should_close() && answer.is_none() {
            answer = Some(false);
        }
        if let Some(allow) = answer {
            self.real_store()
                .lock_or_recover()
                .ai_confirm
                .answer(id, allow);
            crate::views::forget_focus(ctx, modal_id);
            self.dialogs.ai_confirm = None;
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_bridge::{ChangeLine, ask_person};
    use crate::app::Tab;
    use crate::snippets_ui::screen_tests::{app, click, frame, has, key, named, spoken};
    use clipcraft_bridge::protocol::{ErrorBody, ErrorCode};
    use std::sync::{Arc, Mutex};

    fn draft() -> Draft {
        Draft {
            client: "Claude Desktop".into(),
            title: "Refund approved".into(),
            folder: "Support".into(),
            lines: vec![ChangeLine {
                what: "Text",
                before: "old words".into(),
                after: "new words".into(),
                block: true,
            }],
            ..Draft::default()
        }
    }

    /// The app with a tool waiting for its answer on another thread.
    fn asked(
        wait: Duration,
    ) -> (
        egui::Context,
        ShelfApp,
        std::thread::JoinHandle<Result<(), ErrorBody>>,
    ) {
        let ctx = crate::theme::a11y_check::context();
        let app = app(&ctx, Tab::Snippets);
        let store: Arc<Mutex<crate::store::Store>> = Arc::clone(app.real_store());
        store.lock_or_recover().ai_confirm.wait = wait;
        let waiter = std::thread::spawn(move || ask_person(&store, draft(), || {}));
        for _ in 0..400 {
            if app
                .real_store()
                .lock_or_recover()
                .ai_confirm
                .first()
                .is_some()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        (ctx, app, waiter)
    }

    fn draw(app: &mut ShelfApp, _ui: &mut egui::Ui, ctx: &egui::Context) {
        app.ai_confirm_dialog(ctx);
    }

    /// Frames until the dialog is up (its buttons are there).
    fn open(
        ctx: &egui::Context,
        app: &mut ShelfApp,
    ) -> (f64, crate::snippets_ui::screen_tests::Nodes) {
        let mut t = 0.0;
        let mut nodes = Vec::new();
        for _ in 0..4 {
            t += 0.1;
            nodes = frame(ctx, app, t, vec![], draw);
        }
        (t, nodes)
    }

    #[test]
    fn it_says_who_asks_and_what_changes_and_a_screen_reader_hears_it() {
        let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
        let (_, nodes) = open(&ctx, &mut app);
        assert!(app.dialog_open() && app.ai_confirm_open());
        let said = spoken(&nodes);
        for text in [
            "Claude Desktop wants to change a snippet",
            "old words",
            "new words",
            "Deny",
            "Allow change",
        ] {
            assert!(said.contains(text), "{text} in {said}");
        }
        assert!(has(&nodes, "Would become"));
        app.real_store()
            .lock_or_recover()
            .ai_confirm
            .answer_all(false);
        assert!(waiter.join().unwrap().is_err());
    }

    #[test]
    fn enter_denies_because_deny_has_the_focus() {
        let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
        let (t, _) = open(&ctx, &mut app);
        frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Enter)], draw);
        frame(&ctx, &mut app, t + 0.2, vec![], draw);
        let e = waiter.join().unwrap().unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        assert!(e.message.contains("said no"), "{}", e.message);
        assert!(!app.ai_confirm_open());
    }

    #[test]
    fn escape_denies() {
        let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
        let (t, _) = open(&ctx, &mut app);
        frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Escape)], draw);
        frame(&ctx, &mut app, t + 0.2, vec![], draw);
        let e = waiter.join().unwrap().unwrap_err();
        assert!(e.message.contains("said no"), "{}", e.message);
        assert!(
            app.real_store()
                .lock_or_recover()
                .ai_confirm
                .first()
                .is_none()
        );
    }

    #[test]
    fn only_the_allow_button_allows() {
        let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
        let (t, nodes) = open(&ctx, &mut app);
        let allow = named(&nodes, "Allow change");
        let t = t + ARM_SECS;
        frame(&ctx, &mut app, t + 0.1, vec![click(allow)], draw);
        frame(&ctx, &mut app, t + 0.2, vec![], draw);
        assert!(waiter.join().unwrap().is_ok());
        assert!(!app.ai_confirm_open());
    }

    /// The window comes forward on its own: keys typed for another app right then (a Tab, an
    /// Enter) and a click on Allow in the first moment never allow the change.
    #[test]
    fn keys_and_clicks_in_the_first_moment_cannot_allow() {
        let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
        let (t, nodes) = open(&ctx, &mut app);
        let allow = named(&nodes, "Allow change");
        frame(&ctx, &mut app, t + 0.05, vec![click(allow)], draw);
        frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Tab)], draw);
        frame(&ctx, &mut app, t + 0.15, vec![], draw);
        assert!(app.ai_confirm_open(), "nothing was answered yet");
        frame(&ctx, &mut app, t + 0.2, vec![key(egui::Key::Enter)], draw);
        frame(&ctx, &mut app, t + 0.25, vec![], draw);
        let e = waiter.join().unwrap().unwrap_err();
        assert!(e.message.contains("said no"), "{}", e.message);
    }

    #[test]
    fn no_answer_in_time_is_a_no_and_the_dialog_goes() {
        let (ctx, mut app, waiter) = asked(Duration::from_millis(150));
        let (mut t, _) = open(&ctx, &mut app);
        let e = waiter.join().unwrap().unwrap_err();
        assert!(e.message.contains("did not answer"), "{}", e.message);
        for _ in 0..3 {
            t += 0.1;
            frame(&ctx, &mut app, t, vec![], draw);
        }
        assert!(!app.ai_confirm_open(), "the dialog went with the question");
    }

    #[test]
    fn a_second_question_arriving_does_not_move_the_focus_off_deny() {
        let (ctx, mut app, first) = asked(Duration::from_secs(20));
        let (t, _) = open(&ctx, &mut app);
        // A second tool asks while the first is shown.
        let store = Arc::clone(app.real_store());
        let second = std::thread::spawn(move || ask_person(&store, draft(), || {}));
        std::thread::sleep(Duration::from_millis(50));
        frame(&ctx, &mut app, t + 0.1, vec![], draw);
        frame(&ctx, &mut app, t + 0.12, vec![], draw);
        frame(&ctx, &mut app, t + 0.15, vec![key(egui::Key::Enter)], draw);
        assert!(first.join().unwrap().is_err());
        let (t, _) = {
            let mut t = t + 0.2;
            for _ in 0..4 {
                t += 0.1;
                frame(&ctx, &mut app, t, vec![], draw);
            }
            (t, ())
        };
        // Enter denies the second one too: the focus was given again, not left on Allow.
        frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Enter)], draw);
        frame(&ctx, &mut app, t + 0.2, vec![], draw);
        assert!(second.join().unwrap().is_err());
    }
}
