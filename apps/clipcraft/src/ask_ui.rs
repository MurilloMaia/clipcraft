//! The small sheet that asks for a snippet's `{ask:Label}` fields before it is pasted (#225).
//!
//! It opens in the window that was in front when the snippet was chosen (the full window or
//! the pop-up) and takes nothing from the other app: nothing is copied or pasted until
//! "Paste" (Enter in the last field, or ⌘Enter), and Esc closes it with nothing done.

use crate::app::{How, ShelfApp};
use crate::i18n::t;
use crate::snippets_ui::{field_label, name_field};
use crate::theme::{self as th, tok};
use crate::widgets::{self as w, Kind};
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
        self.dialogs.ask.is_some()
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
mod tests {
    use super::*;
    use crate::app::How;
    use crate::app::tests::test_app;
    use crate::sync::LockExt;
    use eframe::egui::{Key, Modifiers};

    fn setup(contents: &[&str]) -> (egui::Context, ShelfApp, Vec<u64>) {
        let ctx = crate::theme::a11y_check::context();
        let app = test_app(&ctx);
        let ids = {
            let mut s = app.store.lock_or_recover();
            contents
                .iter()
                .map(|c| s.add_text_snippet(None, "Snippet", c))
                .collect()
        };
        (ctx, app, ids)
    }

    /// One frame with `key` pressed, the sheet reading its keys in it.
    fn press(ctx: &egui::Context, app: &mut ShelfApp, key: Key, mods: Modifiers) {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: mods,
        });
        let mut out = ctx.run_ui(input, |ui| app.ask_keys(ui.ctx()));
        out.textures_delta.clear();
    }

    fn type_in(app: &mut ShelfApp, field: usize, text: &str) {
        app.dialogs.ask.as_mut().unwrap().values[field] = text.to_string();
    }

    #[test]
    fn a_snippet_without_fields_does_not_ask() {
        let (ctx, mut app, ids) = setup(&["Hi {date} {cursor}"]);
        app.use_snippet_id(&ctx, ids[0], false);
        assert!(!app.ask_open());
        let text = app.clipboard.last_text.clone().unwrap();
        assert!(text.starts_with("Hi 20") && !text.contains('{'), "{text}");
    }

    #[test]
    fn a_snippet_with_fields_asks_first_and_copies_nothing() {
        let (ctx, mut app, ids) = setup(&["Hi {ask:Name}, {ask:Name} from {ask:City}"]);
        let writes = app.clipboard.writes;
        app.use_snippet_id(&ctx, ids[0], false);
        assert!(app.ask_open());
        assert_eq!(
            app.dialogs.ask.as_ref().unwrap().labels,
            vec!["Name".to_string(), "City".to_string()],
            "a label is one field"
        );
        assert_eq!(app.clipboard.writes, writes, "nothing is copied yet");
    }

    #[test]
    fn filling_in_copies_the_snippet_with_the_answers() {
        let (ctx, mut app, ids) = setup(&["Hi {ask:Name}, {ask:Name} from {ask:City}"]);
        app.use_snippet_id(&ctx, ids[0], false);
        type_in(&mut app, 0, "Zoë");
        type_in(&mut app, 1, "São Paulo");
        app.ask_finish(&ctx);
        assert!(!app.ask_open());
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("Hi Zoë, Zoë from São Paulo")
        );
    }

    #[test]
    fn esc_cancels_with_nothing_pasted() {
        let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
        let writes = app.clipboard.writes;
        app.use_snippet_id(&ctx, ids[0], true);
        type_in(&mut app, 0, "typed");
        press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
        assert!(!app.ask_open());
        assert_eq!(app.clipboard.writes, writes);
    }

    #[test]
    fn enter_in_the_last_field_fills_in_and_in_another_goes_on() {
        let (ctx, mut app, ids) = setup(&["{ask:A}+{ask:B}"]);
        app.use_snippet_id(&ctx, ids[0], false);
        type_in(&mut app, 0, "1");
        type_in(&mut app, 1, "2");
        ctx.memory_mut(|m| m.request_focus(field_id(0)));
        press(&ctx, &mut app, Key::Enter, Modifiers::NONE);
        assert!(app.ask_open(), "the first field only moves on");
        assert!(ctx.memory(|m| m.has_focus(field_id(1))));
        press(&ctx, &mut app, Key::Enter, Modifiers::NONE);
        assert!(!app.ask_open());
        assert_eq!(app.clipboard.last_text.as_deref(), Some("1+2"));
    }

    #[test]
    fn command_enter_fills_in_from_any_field() {
        let (ctx, mut app, ids) = setup(&["{ask:A}+{ask:B}"]);
        app.use_snippet_id(&ctx, ids[0], false);
        type_in(&mut app, 0, "1");
        ctx.memory_mut(|m| m.request_focus(field_id(0)));
        press(&ctx, &mut app, Key::Enter, Modifiers::COMMAND);
        assert!(!app.ask_open());
        assert_eq!(app.clipboard.last_text.as_deref(), Some("1+"));
    }

    #[test]
    fn several_snippets_ask_once_for_the_same_label() {
        let (ctx, mut app, ids) = setup(&[
            "Dear {ask:Name},",
            "{ask:Name} {cursor}{ask:Topic}",
            "plain",
        ]);
        app.use_snippets_joined(&ctx, &ids, How::CopyOnly);
        assert_eq!(
            app.dialogs.ask.as_ref().unwrap().labels,
            vec!["Name".to_string(), "Topic".to_string()]
        );
        type_in(&mut app, 0, "Ana");
        type_in(&mut app, 1, "rent");
        app.ask_finish(&ctx);
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("Dear Ana,\nAna rent\nplain")
        );
    }

    /// The sheet draws, in every theme, and nothing in it is a small target.
    #[test]
    fn the_sheet_draws() {
        let (ctx, mut app, ids) = setup(&["{ask:Client} {ask:Project}"]);
        app.use_snippet_id(&ctx, ids[0], true);
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.ask_ui(ui.ctx()));
            out.textures_delta.clear();
        }
        assert!(app.ask_open());
    }

    /// #366: the sheet's fill-in key is the keymap's: given another key it fills in there, and
    /// ⌘⏎ no longer does.
    #[test]
    fn a_remapped_fill_in_key_works_and_command_enter_does_not() {
        use crate::keymap::tests::{chord_press, remap};
        let _moved = remap(&[("sheet.save", "Mod+Alt+J")]);
        let (ctx, mut app, ids) = setup(&["{ask:A}+{ask:B}"]);
        app.use_snippet_id(&ctx, ids[0], false);
        type_in(&mut app, 0, "1");
        ctx.memory_mut(|m| m.request_focus(field_id(0)));
        press(&ctx, &mut app, Key::Enter, Modifiers::COMMAND);
        assert!(app.ask_open(), "the old key does nothing");
        let (key, mods) = chord_press("Mod+Alt+J");
        press(&ctx, &mut app, key, mods);
        assert!(!app.ask_open());
        assert_eq!(app.clipboard.last_text.as_deref(), Some("1+"));
    }
}
