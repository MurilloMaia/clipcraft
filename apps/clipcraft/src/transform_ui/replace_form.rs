//! The form of "Paste as ▸ Search and replace…" (#425): what to find, what to put instead, a
//! "Regular expression" switch and a preview of the first lines of the result.
//!
//! Enter (in a field) or ⌘Enter pastes, Esc cancels. The pair is kept as the last one used and
//! comes back the next time. The items are never changed: only the text that is pasted is.

use eframe::egui::{self, Id};

use super::{Target, error_text};
use crate::app::ShelfApp;
use crate::sync::LockExt as _;
use clipcraft_text::transform::{Replace, Transform, TransformError};

/// How much of the text the preview works on, and how many lines of the result it shows.
const PREVIEW_CHARS: usize = 4_000;
const PREVIEW_LINES: usize = 5;
const PREVIEW_CHARS_SHOWN: usize = 360;

/// The form while it is open.
pub(crate) struct ReplaceForm {
    target: Target,
    spec: Replace,
    /// The beginning of what would be pasted, before the replacement: the items joined as they
    /// are (placeholders of a snippet are not filled in here).
    source: String,
    /// The preview of `spec`, kept until `spec` changes (compiling a pattern on every frame
    /// would be wasteful).
    preview: Option<(Replace, Result<String, TransformError>)>,
    focus_first: bool,
}

impl ReplaceForm {
    /// The result for the current pair: the first lines of it.
    fn result(&mut self) -> &Result<String, TransformError> {
        let fresh = matches!(&self.preview, Some((spec, _)) if *spec == self.spec);
        if !fresh {
            self.preview = None;
        }
        let (_, out) = self
            .preview
            .get_or_insert_with(|| (self.spec.clone(), self.spec.apply(&self.source)));
        out
    }
}

fn find_id() -> Id {
    Id::unique("replace-find")
}

fn with_id() -> Id {
    Id::unique("replace-with")
}

impl ShelfApp {
    /// Open the form for `target`, with the pair used last.
    pub(crate) fn open_replace_form(&mut self, target: Target) {
        let (spec, texts, sep) = {
            let s = self.store.lock_or_recover();
            let spec = s.settings.last_replace.clone().unwrap_or_default();
            let texts: Vec<String> = match &target {
                Target::Clips(ids) => ids
                    .iter()
                    .filter_map(|id| s.clips.iter().find(|c| c.id == *id))
                    .filter(|c| c.sensitive.is_none())
                    .filter_map(|c| c.text())
                    .map(|t| t.chars().take(PREVIEW_CHARS).collect())
                    .collect(),
                Target::Snippets(ids) => ids
                    .iter()
                    .filter_map(|id| s.snippet(*id))
                    .filter(|(_, sn)| sn.image.is_none())
                    .map(|(_, sn)| sn.content.chars().take(PREVIEW_CHARS).collect())
                    .collect(),
            };
            (spec, texts, s.settings.join_separator)
        };
        let source: String = clipcraft_selection::join(&texts, sep)
            .chars()
            .take(PREVIEW_CHARS)
            .collect();
        self.dialogs.transform = None;
        self.dialogs.replace = Some(ReplaceForm {
            target,
            spec,
            source,
            preview: None,
            focus_first: true,
        });
    }

    /// The keys of the form, taken before anything else reads them: Esc cancels, ⌘Enter pastes
    /// and so does Enter in a field.
    pub(crate) fn replace_keys(&mut self, ctx: &egui::Context) {
        if self.dialogs.replace.is_none() {
            return;
        }
        let in_field = ctx.memory(|m| m.has_focus(find_id()) || m.has_focus(with_id()));
        let (esc, confirm) = ctx.input_mut(|i| {
            (
                crate::keymap::take_in(i, "dialog.cancel", false),
                crate::keymap::take_in(i, "sheet.save", false)
                    || (in_field && crate::keymap::take_in(i, "sheet.next_field", false)),
            )
        });
        if esc {
            self.dialogs.replace = None;
        } else if confirm {
            self.replace_finish(ctx);
        }
    }

    /// Paste with the pair, if it is valid; if not the form stays and says why.
    fn replace_finish(&mut self, ctx: &egui::Context) {
        let Some(form) = self.dialogs.replace.as_mut() else {
            return;
        };
        if form.spec.apply("").is_err() {
            // The message is on screen under the fields: put the caret back where it is fixed.
            ctx.memory_mut(|m| m.request_focus(find_id()));
            return;
        }
        let Some(form) = self.dialogs.replace.take() else {
            return;
        };
        {
            let mut s = self.store.lock_or_recover();
            s.settings.last_replace = Some(form.spec);
            s.touch();
        }
        self.use_transformed_now(ctx, &form.target, Transform::SearchReplace);
    }

    /// Draw the form, while it is open.
    pub(crate) fn replace_form_ui(&mut self, ctx: &egui::Context) {
        use crate::i18n::t;
        use crate::theme::{self as th, tok};
        use crate::widgets::{self as w, Kind, field_label, name_field};
        let Some(form) = self.dialogs.replace.as_mut() else {
            return;
        };
        let mut done = None;
        let narrow = ctx.content_rect().width() - 2.0 * (20.0 + 1.0) - 16.0;
        let room = (ctx.content_rect().height() - 190.0).clamp(120.0, 420.0);
        let resp = th::dialog(ctx, Id::unique("replace-form")).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_FORM.min(narrow));
            ui.spacing_mut().item_spacing.y = 8.0;
            th::dialog_title(ui, t("Search and replace"));
            egui::ScrollArea::vertical()
                .max_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let focus_first = std::mem::take(&mut form.focus_first);
                    field_label(ui, t("Find"));
                    let find = egui::TextEdit::singleline(&mut form.spec.find)
                        .id(find_id())
                        .desired_width(f32::INFINITY);
                    let r = ui.add(th::field(find));
                    name_field(&r, t("Find"));
                    if focus_first {
                        r.request_focus();
                    }
                    ui.add_space(4.0);
                    field_label(ui, t("Replace with"));
                    let with = egui::TextEdit::singleline(&mut form.spec.with)
                        .id(with_id())
                        .desired_width(f32::INFINITY);
                    let r = ui.add(th::field(with));
                    name_field(&r, t("Replace with"));
                    ui.add_space(4.0);
                    w::checkbox(
                        ui,
                        &mut form.spec.regex,
                        "Regular expression",
                        Some("In the replacement, $1 is the first group and \\n a line break."),
                    );
                    ui.add_space(4.0);
                    field_label(ui, t("Preview"));
                    preview(ui, form);
                });
            crate::detail::note(
                ui,
                t("⏎ pastes it, Esc cancels. The item itself stays as it is."),
            );
            let buttons = w::dialog_buttons(ui, "Cancel", "Paste", Kind::Primary, None);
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
            Some(true) => self.replace_finish(ctx),
            Some(false) => self.dialogs.replace = None,
            None => {}
        }
    }
}

/// The first lines of the result, or why there is none.
fn preview(ui: &mut egui::Ui, form: &mut ReplaceForm) {
    use crate::i18n::t;
    use crate::theme::{self as th, Step, Weight};
    use crate::widgets::{self as w};
    let pal = th::pal(ui.ctx());
    let empty = form.spec.is_empty();
    let source = form.source.clone();
    match form.result() {
        Err(e) => {
            let (msg, detail) = error_text(e);
            w::status(ui, w::StatusKind::Danger, &msg);
            if let Some(d) = detail {
                crate::detail::note(ui, &d);
            }
        }
        Ok(out) => {
            let unchanged = *out == source;
            crate::detail::content_box(ui, |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(preview_text(out))
                            .font(th::font_at(ui.ctx(), Step::Mono, Weight::Regular))
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
            });
            if empty {
                crate::detail::note(ui, t("Type what to find to see the result."));
            } else if unchanged {
                crate::detail::note(ui, t("Nothing matches: the text stays as it is."));
            }
        }
    }
}

#[cfg(test)]
mod tests;

/// The first lines of `text`, at most `PREVIEW_LINES` of them and `PREVIEW_CHARS_SHOWN` letters,
/// with "…" when there is more. A blank result is one blank line, so the box keeps its height.
fn preview_text(text: &str) -> String {
    let mut out = String::new();
    let mut left = PREVIEW_CHARS_SHOWN;
    let mut lines = text.lines();
    for (i, line) in lines.by_ref().take(PREVIEW_LINES).enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let n = line.chars().count();
        if n > left {
            out.extend(line.chars().take(left));
            out.push('…');
            return out;
        }
        out.push_str(line);
        left -= n;
    }
    if lines.next().is_some() {
        out.push('…');
    }
    if out.is_empty() {
        out.push(' ');
    }
    out
}
