//! The panel for several picked snippets (#248): paste them joined, move, delete.

use super::controls::{Answer, confirm_in_place, delete_button, paint_pick_badge};
use crate::app::{How, ShelfApp};
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::store::Folder;
use crate::sync::LockExt;
use crate::theme::{self as th, Hint, Step, Weight};
use crate::widgets::{self as w, Kind, field_label};
use eframe::egui::{self, Align, Layout, RichText, Sense, vec2};

impl ShelfApp {
    /// The panel on the right while several snippets are picked: how many, in the order they
    /// will be pasted, Paste / Copy only, Clear selection and Delete (one question for all).
    pub(super) fn multi_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rows: &[(u64, String)],
        folders: &[Folder],
        auto_paste: bool,
    ) -> MultiOut {
        let pal = th::pal(ctx);
        let mut out = MultiOut::default();
        let count = tf("{} snippets selected", &[&rows.len()]);
        let head = ui.label(
            RichText::new(&count)
                .font(th::font_at(ctx, Step::Heading, Weight::SemiBold))
                .color(pal.text_primary),
        );
        head.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, &count));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some(how) = crate::app::use_buttons(ui, auto_paste) {
                out.use_how = Some(how);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let asking = self.snippets.confirm_delete_multi;
                if delete_button(ui, "Delete snippets", asking)
                    .hint_action("list.delete")
                    .clicked()
                {
                    self.snippets.confirm_delete_multi = !asking;
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if w::button_icon(ui, Kind::Secondary, Some(Icon::Paste), "Paste as…")
                .hint_action("paste.as")
                .on_hover_text(t(
                    "Paste them together, changed: trimmed, one line, case, quoted…",
                ))
                .clicked()
            {
                out.paste_as = true;
            }
        });
        if self.snippets.confirm_delete_multi {
            ui.add_space(8.0);
            let question = tf(
                "Delete these {} snippets? You can undo it for a few seconds.",
                &[&rows.len()],
            );
            match confirm_in_place(
                ui,
                egui::Id::unique("delete-snippets"),
                &question,
                t("Delete snippets"),
            ) {
                Answer::Confirm => out.delete = true,
                Answer::Cancel => self.snippets.confirm_delete_multi = false,
                Answer::Waiting => {}
            }
        }
        ui.add_space(8.0);
        if w::button(ui, Kind::Secondary, "Clear selection")
            .hint_action("dialog.cancel")
            .clicked()
        {
            out.clear = true;
        }
        ui.add_space(8.0);
        field_label(ui, t("Move to folder"));
        th::field_scope(ui, |ui| {
            let combo = egui::ComboBox::from_id_salt("picks-folder")
                .selected_text(t("Choose a folder"))
                .width(220.0)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .icon(w::select_chevron)
                .show_ui(ui, |ui| {
                    for f in folders {
                        if ui
                            .selectable_label(false, crate::folder_tree::pick_label(folders, f.id))
                            .clicked()
                        {
                            out.move_to = Some(f.id);
                        }
                    }
                });
            w::name_control(combo.response, Some(t("Move to folder")));
        });
        ui.add_space(8.0);
        let sep = self.store.lock_or_recover().settings.join_separator;
        crate::detail::note(
            ui,
            &tf(
                "Pasted in this order, one after another. Between them: {}. Change it in Settings.",
                &[&t(sep.label())],
            ),
        );
        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .id_salt("snippet-picks")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for (n, (_, title)) in rows.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        paint_pick_badge(ui.painter(), r.center(), n + 1, &pal);
                        let title = if title.trim().is_empty() {
                            t("Untitled")
                        } else {
                            title.as_str()
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(title)
                                    .font(th::font_at(ctx, Step::Body, Weight::Regular))
                                    .color(pal.text_primary),
                            )
                            .truncate(),
                        );
                    });
                }
            });
        out
    }
}

/// What the panel for several snippets asked for this frame.
#[derive(Default)]
pub(super) struct MultiOut {
    pub(super) use_how: Option<How>,
    pub(super) clear: bool,
    pub(super) delete: bool,
    pub(super) move_to: Option<u64>,
    /// "Paste as…": open the chooser for the picked snippets (#224).
    pub(super) paste_as: bool,
}
