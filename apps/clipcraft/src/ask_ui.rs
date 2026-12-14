//! The small sheet that asks for a snippet's `{ask:Label}` fields before it is pasted (#225).
//!
//! It opens in the window that was in front when the snippet was chosen (the full window or
//! the pop-up) and takes nothing from the other app: nothing is copied or pasted until
//! "Paste" (Enter in the last field, or ⌘Enter), and Esc closes it with nothing done.

use crate::app::{How, ShelfApp};
use crate::i18n::t;
use crate::theme::{self as th, tok};
use crate::widgets::{self as w, Kind};
use crate::widgets::{field_label, name_field};
use eframe::egui::{self, Id};

/// What the sheet does once it is filled in.
pub(crate) enum AskJob {
    /// One snippet's text, pasted or copied as `paste` says; `keep`: kept in the history
    /// afterwards (#373), not for "Paste and delete" on the snippet's own item.
    One {
        id: u64,
        content: String,
        keep: bool,
    },
    /// Several snippets joined (#248): one sheet for all their fields.
    Joined {
        ids: Vec<u64>,
        how: How,
        /// A "Paste as" transform (#224) the joined text goes through.
        transform: Option<clipcraft_text::transform::Transform>,
    },
    /// Several History items pasted together, some of them linked to snippets (#386): one
    /// sheet for the fields of all of them.
    ClipsJoined {
        ids: Vec<u64>,
        how: How,
        transform: Option<clipcraft_text::transform::Transform>,
    },
    /// The linked item of the paste queue whose turn it is (#386).
    Queue { id: u64, content: String },
}

/// The sheet while it is open.
pub(crate) struct AskSheet {
    pub(crate) labels: Vec<String>,
    pub(crate) values: Vec<String>,
    job: AskJob,
    /// Pasting (the button says "Paste") rather than only copying.
    paste: bool,
    /// The first field takes the focus when the sheet opens.
    focus_first: bool,
}

impl AskSheet {
    /// A sheet for these labels (each once), every field empty.
    pub(crate) fn new(labels: Vec<String>, job: AskJob, paste: bool) -> Self {
        let values = vec![String::new(); labels.len()];
        Self {
            labels,
            values,
            job,
            paste,
            focus_first: true,
        }
    }

    /// (label, what was typed) for each field.
    fn answers(&self) -> Vec<(String, String)> {
        self.labels
            .iter()
            .cloned()
            .zip(self.values.iter().cloned())
            .collect()
    }
}

fn field_id(i: usize) -> Id {
    Id::unique(("ask-field", i))
}

impl ShelfApp {
    /// The sheet's keys, taken before anything else reads them: Esc cancels, ⌘Enter fills in,
    /// Enter in a field goes on to the next one and, in the last, fills in.
    pub(crate) fn ask_keys(&mut self, ctx: &egui::Context) {
        let Some(sheet) = &self.dialogs.ask else {
            return;
        };
        let n = sheet.labels.len();
        let focused = (0..n).find(|k| ctx.memory(|m| m.has_focus(field_id(*k))));
        let (esc, confirm, enter) = ctx.input_mut(|i| {
            (
                crate::keymap::take_in(i, "dialog.cancel", false),
                crate::keymap::take_in(i, "sheet.save", false),
                focused.filter(|_| crate::keymap::take_in(i, "sheet.next_field", false)),
            )
        });
        if esc {
            self.dialogs.ask = None;
        } else if confirm {
            self.ask_finish(ctx);
        } else if let Some(k) = enter {
            if k + 1 < n {
                ctx.memory_mut(|m| m.request_focus(field_id(k + 1)));
            } else {
                self.ask_finish(ctx);
            }
        }
    }

    /// Fill the snippet in with the answers and paste or copy it, as it would have been
    /// without the sheet.
    pub(crate) fn ask_finish(&mut self, ctx: &egui::Context) {
        let Some(sheet) = self.dialogs.ask.take() else {
            return;
        };
        // The sheet is only ever opened by a pick, which practice mode never lets through.
        if self.practising() {
            return;
        }
        let answers = sheet.answers();
        match &sheet.job {
            AskJob::One { id, content, keep } => {
                self.use_snippet(ctx, *id, content, sheet.paste, Some(&answers), *keep);
                // As after any pick from the pop-up: out of the way, the full layout back.
                if self.popup.open.is_some() {
                    // Also while `{selection}` is still being read (see `ShelfApp::pick_as`).
                    if !sheet.paste || self.clipboard.selection.busy() {
                        self.hide_window(ctx);
                    }
                    self.restore_full_layout(ctx);
                }
            }
            AskJob::Joined {
                ids,
                how,
                transform,
            } => {
                self.use_snippets_joined_as(ctx, ids, *how, *transform, Some(&answers));
            }
            AskJob::ClipsJoined {
                ids,
                how,
                transform,
            } => {
                self.use_clips_joined_with(ctx, ids, *how, *transform, Some(&answers));
            }
            AskJob::Queue { id, content } => {
                self.queue_filled(ctx, *id, content, Some(&answers));
            }
        }
    }

    /// Draw the sheet, while one is open.
    pub(crate) fn ask_ui(&mut self, ctx: &egui::Context) {
        let Some(sheet) = &mut self.dialogs.ask else {
            return;
        };
        let modal_id = Id::unique("ask-sheet");
        let confirm_text = if sheet.paste { "Paste" } else { "Copy" };
        let mut done = None;
        let narrow = ctx.content_rect().width() - 2.0 * (20.0 + 1.0) - 16.0;
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width((tok::DIALOG_W_CONFIRM - 40.0).min(narrow));
            ui.spacing_mut().item_spacing.y = 12.0;
            th::dialog_title(
                ui,
                if sheet.paste {
                    t("Fill in before pasting")
                } else {
                    t("Fill in before copying")
                },
            );
            let focus_first = std::mem::take(&mut sheet.focus_first);
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .auto_shrink([true, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (i, label) in sheet.labels.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(8.0);
                        }
                        field_label(ui, label);
                        let edit = egui::TextEdit::singleline(&mut sheet.values[i])
                            .id(field_id(i))
                            .desired_width(f32::INFINITY);
                        let r = ui.add(th::field(edit));
                        name_field(&r, label);
                        if i == 0 && focus_first {
                            r.request_focus();
                        }
                    }
                });
            let buttons = w::dialog_buttons(ui, "Cancel", confirm_text, Kind::Primary, None);
            if buttons.cancel.clicked() {
                done = Some(false);
            }
            if buttons.confirm.clicked() {
                done = Some(true);
            }
        });
        if resp.should_close() && done.is_none() {
            done = Some(false);
        }
        match done {
            Some(true) => self.ask_finish(ctx),
            Some(false) => self.dialogs.ask = None,
            None => {}
        }
    }

    /// Is the sheet open? (Lists, the pop-up's keys and the window's shortcuts leave their keys
    /// to it.)
    pub(crate) fn ask_open(&self) -> bool {
        // The form of "Search and replace…" (#425) is such a sheet: it has text fields and keys.
        self.dialogs.ask.is_some() || self.dialogs.replace.is_some()
    }

    /// For check pictures (`CLIPCRAFT_OPEN_DIALOG=ask`): the sheet for a snippet with two fields.
    pub(crate) fn open_ask_demo(&mut self) {
        self.dialogs.ask = Some(AskSheet::new(
            vec![t("Client").to_string(), t("Project").to_string()],
            AskJob::One {
                id: 0,
                content: "{ask:Client} {ask:Project}".to_string(),
                keep: false,
            },
            true,
        ));
        if let Some(s) = &mut self.dialogs.ask {
            s.values[0] = "Maria".into();
        }
    }
}

#[cfg(test)]
mod tests;
