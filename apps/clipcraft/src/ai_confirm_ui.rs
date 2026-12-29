//! "May this tool change your snippet?" (#316): the question an AI tool's `snippet_update` puts
//! to the person when the snippet is not one the tool made (docs/dev/mcp.md decision 8). The same
//! dialog asks about the other two things a tool cannot do on its own (#319): adding the snippets
//! of a file (`AskKind::Import`) and deleting history items (`AskKind::Delete`), and, since #362,
//! deleting snippets or a folder (`AskKind::DeleteSnippets`, always asked); each has its own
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
//!
//! **Several questions from one tool (#359)** show as one list: a row per change (the snippet and
//! what changes in a line, "Details" for the field-by-field view), "Deny" and "Allow" on each
//! row, and "Deny all" (focused, Esc) and "Allow all (N)" below, with the same wait before
//! anything can be allowed. Only one tool's questions are in a list, and only kinds that
//! `AskKind::joins_batch`. Allow all answers the questions the person saw (the list as drawn),
//! and a change that joins the list starts the wait again. "Also allow this tool's snippet
//! changes for 10 minutes" (unticked) trusts the tool for a while
//! (`ConfirmQueue::trust`), for what it asks from then on: the rows already on screen stay to be
//! answered. It is shown in Settings → AI tools with its end and can be ended there.

#![cfg_attr(
    feature = "app-store",
    allow(
        dead_code,
        reason = "the store edition serves no control channel and shows no AI tools (#475)"
    )
)]

use crate::ai_bridge::{AskKind, Draft};
use crate::app::ShelfApp;
use crate::i18n::{t, tf, tn};
use crate::sync::LockExt;
use crate::theme::{self as th, Hint as _, Step, Weight, tok};
use crate::widgets::field_label;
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
        crate::detail::note(ui, t("Now"));
        text_box(ui, &line.before);
        crate::detail::note(ui, t("Would become"));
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
        AskKind::CreateSnippets => tf("{} wants to add snippets", &[&draft.client]),
        AskKind::DeleteSnippets if deletes_folder(draft) => {
            tf("{} wants to delete a folder", &[&draft.client])
        }
        AskKind::DeleteSnippets => tf("{} wants to delete snippets", &[&draft.client]),
    }
}

/// Does the deletion take a folder with it?
fn deletes_folder(draft: &Draft) -> bool {
    draft.deletes.is_some_and(|(_, folders)| folders > 0)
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
        AskKind::CreateSnippets => t(
            "These snippets would be added to yours, marked as made by AI. Nothing you have is replaced or removed. Allow it?",
        )
        .to_string(),
        AskKind::Delete => t("These items would be deleted from your history. Allow it?").to_string(),
        AskKind::DeleteSnippets if deletes_folder(draft) => {
            t("This folder and its snippets would be deleted from yours. Allow it?").to_string()
        }
        AskKind::DeleteSnippets => {
            t("These snippets would be deleted from yours. Allow it?").to_string()
        }
    }
}

/// The note about time and Undo at the foot of the dialog.
fn foot(kind: AskKind, secs: u64) -> String {
    match kind {
        AskKind::Change => tf(
            "No answer in {} s counts as Deny. After you allow it, Undo brings the old text back for a few seconds.",
            &[&secs],
        ),
        AskKind::Import | AskKind::CreateSnippets => tf(
            "No answer in {} s counts as Deny. After you allow it, Undo takes the new snippets out again for a few seconds.",
            &[&secs],
        ),
        AskKind::Delete => tf(
            "No answer in {} s counts as Deny. After you allow it, Undo brings the items back for a few seconds.",
            &[&secs],
        ),
        AskKind::DeleteSnippets => tf(
            "No answer in {} s counts as Deny. After you allow it, Undo brings everything back for a few seconds.",
            &[&secs],
        ),
    }
}

/// What a row of the list says in a line (#359): the change, in a few words. Each kind of
/// question says its own.
pub(crate) fn row_summary(draft: &Draft) -> String {
    let mut parts: Vec<String> = Vec::new();
    for line in &draft.lines {
        parts.push(match line.what {
            "Folder" => tf("folder → {}", &[&line.after]),
            "Title" => tf("title → {}", &[&line.after]),
            "Text" => tf(
                "text: {} → {} lines",
                &[&line.before.lines().count(), &line.after.lines().count()],
            ),
            "Description" => t("description changed").to_string(),
            _ => t("language changed").to_string(),
        });
    }
    if let (AskKind::DeleteSnippets, Some((snippets, folders))) = (draft.kind, draft.deletes) {
        let mut what = vec![tn(snippets, "{} snippet", "{} snippets")];
        if folders > 0 {
            what.push(tn(folders, "{} folder", "{} folders"));
        }
        parts.push(tf("deletes {}", &[&what.join(", ")]));
    }
    if matches!(draft.kind, AskKind::Import | AskKind::CreateSnippets) {
        let n = draft
            .facts
            .iter()
            .find(|f| f.what == "Snippets to add")
            .map_or("?", |f| f.text.as_str());
        parts.push(tf("adds {} snippets", &[&n]));
    }
    parts.join(", ")
}

/// A waiting question as the dialog draws it.
struct Row {
    id: u64,
    draft: Draft,
    until: Instant,
}

/// One row of the list: the snippet, what changes in a line, "Deny", "Allow" and "Details" (the
/// field-by-field view of the single dialog). Safest first in the Tab order. `armed`: "Allow"
/// works only then.
fn batch_row(ui: &mut egui::Ui, row: &Row, armed: bool) -> Option<bool> {
    let pal = th::pal(ui.ctx());
    let mut answer = None;
    let open_id = egui::Id::unique("ai-row-open").with(row.id);
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let name = if row.draft.folder.is_empty() {
        row.draft.title.clone()
    } else {
        format!("{} › {}", row.draft.folder, row.draft.title)
    };
    ui.push_id(egui::Id::unique("ai-row").with(row.id), |ui| {
        egui::Frame::new()
            .stroke(Stroke::new(1.0, pal.border_subtle))
            .corner_radius(CornerRadius::same(th::control_radius()))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(&name)
                            .font(th::font_at(ui.ctx(), Step::Body, Weight::SemiBold))
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
                crate::detail::note(ui, &row_summary(&row.draft));
                ui.horizontal(|ui| {
                    let deny = w::name_control(
                        w::button(ui, Kind::Secondary, "Deny"),
                        Some(&tf("Deny “{}”", &[&name])),
                    );
                    let allow = w::name_control(
                        w::button(ui, Kind::Secondary, "Allow"),
                        Some(&tf("Allow “{}”", &[&name])),
                    );
                    let more = w::name_control(
                        w::button(
                            ui,
                            Kind::Ghost,
                            if open { "Hide details" } else { "Details" },
                        ),
                        Some(&tf("Details of “{}”", &[&name])),
                    );
                    if deny.clicked() {
                        answer = Some(false);
                    }
                    if allow.clicked() && armed {
                        answer = Some(true);
                    }
                    if more.clicked() {
                        open = !open;
                        ui.data_mut(|d| d.insert_temp(open_id, open));
                    }
                });
                if open {
                    for line in &row.draft.lines {
                        change(ui, line);
                    }
                    for f in &row.draft.facts {
                        fact(ui, f);
                    }
                }
            });
    });
    answer
}

impl ShelfApp {
    /// Is the question open? (Lists and the window's shortcuts leave their keys to it.)
    pub(crate) fn ai_confirm_open(&self) -> bool {
        self.dialogs.ai_confirm.is_some()
    }

    /// Draw the waiting question, or the list of one tool's (#359), and send the person's
    /// answer to the tool that waits for it. Called every frame.
    pub(crate) fn ai_confirm_dialog(&mut self, ctx: &egui::Context) {
        let (rows, others) = {
            let mut s = self.real_store().lock_or_recover();
            s.ai_confirm.expire(Instant::now());
            // A trust the person gave covers only what the tool asks after it: what of it still
            // waits stays here for them to answer.
            let rows: Vec<Row> = s
                .ai_confirm
                .group()
                .into_iter()
                .map(|c| Row {
                    id: c.id,
                    draft: c.draft.clone(),
                    until: c.until,
                })
                .collect();
            let total = s.ai_confirm.first().map_or(0, |(_, n)| n);
            (rows, total.saturating_sub(s.ai_confirm.group().len()))
        };
        let Some(first) = rows.first() else {
            if self.dialogs.ai_confirm.take().is_some() {
                crate::views::forget_focus(ctx, egui::Id::unique("ai-confirm"));
                self.dialogs.ai_confirm_shape = None;
                self.dialogs.ai_confirm_seen.clear();
            }
            return;
        };
        let batch = rows.len() > 1;
        let draft = first.draft.clone();
        let modal_id = egui::Id::unique("ai-confirm");
        let now = ctx.input(|i| i.time);
        let shape = if batch {
            (true, draft.client_id.clone())
        } else {
            (false, first.id.to_string())
        };
        let heading_text = if batch && draft.kind == AskKind::DeleteSnippets {
            tf(
                "{} wants to make {} deletions",
                &[&draft.client, &rows.len()],
            )
        } else if batch {
            tf("{} wants to make {} changes", &[&draft.client, &rows.len()])
        } else {
            heading(&draft)
        };
        if self.dialogs.ai_confirm_shape.as_ref() != Some(&shape) {
            // Another question, or the list of another tool: Deny gets the focus again.
            crate::views::forget_focus(ctx, modal_id);
            self.dialogs.ai_confirm_shape = Some(shape);
            self.dialogs.ai_confirm_since = now;
            self.dialogs.ai_confirm_trust = false;
            crate::widgets::announce(ctx, heading_text.clone());
        } else if rows
            .iter()
            .any(|r| !self.dialogs.ai_confirm_seen.contains(&r.id))
        {
            // A change joined the list (even in place of one that left, so the count is the
            // same): what Allow all would allow is not what was read a moment ago, so it works
            // again only after the first moment.
            self.dialogs.ai_confirm_since = now;
            crate::widgets::announce(ctx, heading_text.clone());
        }
        self.dialogs.ai_confirm = Some(first.id);
        self.dialogs.ai_confirm_seen = rows.iter().map(|r| r.id).collect();
        let armed = now - self.dialogs.ai_confirm_since >= ARM_SECS;
        let left = rows
            .iter()
            .map(|r| r.until)
            .min()
            .unwrap_or_else(Instant::now)
            .saturating_duration_since(Instant::now());
        ctx.request_repaint_after(Duration::from_millis(250));
        let mut answer: Option<(Vec<u64>, bool)> = None;
        let ids: Vec<u64> = rows.iter().map(|r| r.id).collect();
        let mut trust = self.dialogs.ai_confirm_trust;
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_FORM - 40.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            th::dialog_title(ui, &heading_text);
            if batch {
                crate::settings_ui::dialog_body(
                    ui,
                    t("Allow them all, deny them all, or answer one at a time. Open a change to see exactly what it would do."),
                );
            } else {
                crate::settings_ui::dialog_body(ui, &lead(&draft));
            }
            egui::ScrollArea::vertical()
                .max_height(if batch { 340.0 } else { 300.0 })
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if batch {
                        for row in &rows {
                            if let Some(allow) = batch_row(ui, row, armed) {
                                answer = Some((vec![row.id], allow));
                            }
                        }
                    } else {
                        for line in &draft.lines {
                            change(ui, line);
                        }
                        for f in &draft.facts {
                            fact(ui, f);
                        }
                    }
                });
            if others > 0 {
                crate::detail::note(ui, &tf("{} more questions are waiting.", &[&others]));
            }
            if draft.kind.trustable() {
                w::checkbox(
                    ui,
                    &mut trust,
                    "Also allow this tool's changes for 10 minutes",
                    Some("Snippet changes only, never imports or deletions. Every change is still logged and can be undone. It ends when ClipCraft quits or you remove the tool, and you can end it in Settings."),
                );
            }
            let secs = left.as_secs().saturating_add(1);
            crate::detail::note(
                ui,
                &if batch {
                    tf(
                        "No answer in {} s counts as Deny for each change. After you allow them all, one Undo takes them all back for a few seconds.",
                        &[&secs],
                    )
                } else {
                    foot(draft.kind, secs)
                },
            );
            // The buttons keep their ids whatever is above them (a line that says more questions
            // wait comes and goes), so the focus stays on Deny.
            let b = ui
                .push_id("ai-confirm-buttons", |ui| {
                    if batch {
                        let allow_all = tf("Allow all ({})", &[&rows.len()]);
                        let kind = if draft.kind == AskKind::DeleteSnippets {
                            Kind::DangerFill
                        } else {
                            Kind::Primary
                        };
                        w::dialog_buttons(ui, "Deny all", &allow_all, kind, None)
                    } else {
                        let (allow, kind) = match draft.kind {
                            AskKind::Change => ("Allow change", Kind::Primary),
                            AskKind::Import => ("Allow import", Kind::Primary),
                            AskKind::CreateSnippets => ("Add snippets", Kind::Primary),
                            AskKind::Delete => ("Delete items", Kind::DangerFill),
                            AskKind::DeleteSnippets if deletes_folder(&draft) => {
                                ("Delete folder", Kind::DangerFill)
                            }
                            AskKind::DeleteSnippets => ("Delete snippets", Kind::DangerFill),
                        };
                        w::dialog_buttons(ui, "Deny", allow, kind, None)
                    }
                })
                .inner;
            let deny = b.cancel.hint_action("dialog.cancel");
            crate::views::focus_once(ui, modal_id, &deny);
            // A change of the dialog's size can drop the focus (a line that says more questions
            // wait comes in): with nothing focused, Deny is, so Enter never means yes.
            // Until it is armed, Deny keeps the focus whatever was typed.
            if !armed || ui.memory(|m| m.focused().is_none()) {
                deny.request_focus();
            }
            if deny.clicked() {
                answer = Some((ids.clone(), false));
            }
            if b.confirm.clicked() && armed {
                answer = Some((ids.clone(), true));
            }
        });
        self.dialogs.ai_confirm_trust = trust;
        if resp.should_close() && answer.is_none() {
            answer = Some((ids.clone(), false));
        }
        if let Some((answered, allow)) = answer {
            {
                let mut s = self.real_store().lock_or_recover();
                if allow && trust && draft.kind.trustable() {
                    s.ai_confirm
                        .trust(&draft.client_id, crate::store::now_secs());
                }
                if batch {
                    s.ai_confirm.answer_group(&answered, allow);
                } else {
                    s.ai_confirm.answer(first.id, allow);
                }
            }
            crate::views::forget_focus(ctx, modal_id);
            self.dialogs.ai_confirm = None;
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests;
