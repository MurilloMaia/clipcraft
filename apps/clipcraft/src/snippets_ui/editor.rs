//! The snippet editor panel on the right of the Snippets screen: header, action row and
//! fields, and the edits it makes to the snippet and its folder.

use super::controls::{Answer, confirm_in_place};
use super::folders::popover_open;
use super::list::folder_submenu;
use crate::app::{How, LangChoice, ShelfApp};
use crate::detail;
use crate::folder_tree::pick_label;
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::shortcuts::RecKey;
use crate::store::{Folder, Snippet, shown_date};
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::tour_ui::{Anchor, TourAnchor};
use crate::widgets::{self as w, TileKind, field_label, name_field};
use eframe::egui::{self, Margin, RichText};

impl ShelfApp {
    /// The editor panel (`02-01`, `02-02`, `02-10`), built from the shared parts of a detail
    /// panel (docs/specs/detail-panels.md §4): the header and the action row (Paste · Copy only ·
    /// More actions · · · Delete, which asks in place under the row) stay put, and the rest
    /// scrolls: Show as, Description, the text with its Insert button, Title, Shortcut, Folder and
    /// the details.
    #[allow(
        clippy::too_many_arguments,
        reason = "a drawing helper: each part comes from a different place in the caller"
    )]
    pub(super) fn snippet_editor(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        folder: &Folder,
        sn: &Snippet,
        folders: &[Folder],
        auto_paste: bool,
        set_lang: &mut Option<(u64, Option<crate::code::Lang>)>,
        detect_lang: &mut Option<u64>,
        format_now: &mut Option<u64>,
    ) -> EditorOut {
        let pal = th::pal(ctx);
        let mut out = EditorOut::default();
        ui.spacing_mut().item_spacing.y = detail::BLOCK_GAP;
        // The text box grows to half of the panel, then scrolls inside.
        let max_h = detail::content_editor_max_h(ui.available_height());
        // Header: tile, title, the folder and, for an AI-made snippet, "Made by AI" as badges.
        let icon = if sn.image.is_some() {
            Icon::Image
        } else if sn.lang.is_some() {
            Icon::Code
        } else {
            Icon::Snippet
        };
        let title = if sn.title.trim().is_empty() {
            t("Untitled")
        } else {
            sn.title.as_str()
        };
        let ai = sn.made_by_ai();
        let mut badges = vec![(folder.name.as_str(), w::BadgeKind::Neutral)];
        if ai {
            badges.push((t("Made by AI"), w::BadgeKind::Accent));
        }
        detail::header(
            ui,
            &detail::Tile::Icon(icon, TileKind::Neutral),
            title,
            &badges,
        );
        // Paste · Copy only · More actions · · · Delete. Delete asks in place, whichever way it
        // was pressed (the row, More actions or the key).
        let asking = self.snippets.confirm_delete_snippet == Some(sn.id);
        let opts = detail::RowOptions {
            pin: None,
            delete: "Delete snippet",
            asking,
            more: true,
        };
        let mut target = folder.id;
        let last_transform = self.store.lock_or_recover().settings.last_transform;
        let press = detail::action_row(ui, auto_paste, &opts, |ui| {
            // The text changed on its way out (#224): the same submenu History has.
            if sn.image.is_none() {
                let (_, tr) = crate::transform_ui::paste_as_menu(ui, false, last_transform);
                out.transform = out.transform.or(tr);
            }
            if w::menu_item(
                ui,
                Some(Icon::Copy),
                "Duplicate",
                None,
                w::MenuFlags::default(),
            )
            .clicked()
            {
                out.duplicate = Some(sn.id);
                ui.close();
            }
            if let Some(to) = folder_submenu(ui, folders, folder.id) {
                target = to;
                ui.close();
            }
        });
        if let Some(how) = press.how {
            out.use_now = Some((sn.id, how));
        }
        if press.delete {
            self.snippets.confirm_delete_snippet = if asking { None } else { Some(sn.id) };
        }
        if self.snippets.confirm_delete_snippet == Some(sn.id) {
            // Deleting a snippet can be undone for a few seconds (the toast's Undo).
            match confirm_in_place(
                ui,
                egui::Id::unique(("delete-snippet", sn.id)),
                t("Delete this snippet? You can undo it for a few seconds."),
                t("Delete snippet"),
            ) {
                Answer::Confirm => out.delete = Some(sn.id),
                Answer::Cancel => self.snippets.confirm_delete_snippet = None,
                Answer::Waiting => {}
            }
        }
        egui::ScrollArea::vertical().id_salt("snippet-edit").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 2, right: 2 + th::SCROLL_HANDLE_ROOM as i8, top: 2, bottom: 2 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = detail::BLOCK_GAP;
                // Show as · Format, for a text snippet (a picture has no text to color).
                let text = sn.image.is_none();
                if text {
                    let row = detail::lang_row(ui, "snippet-lang", sn.lang, t("Show as"));
                    match row.choice {
                        Some(LangChoice::Set(lang)) => *set_lang = Some((sn.id, lang)),
                        Some(LangChoice::Detect) => *detect_lang = Some(sn.id),
                        None => {}
                    }
                    if row.format {
                        *format_now = Some(sn.id);
                    }
                }
                // Optional: what this snippet is for. Empty unless the person writes one.
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = detail::FIELD_GAP;
                    field_label(ui, t("Description"));
                    let mut description = sn.description.clone();
                    let r = ui.add(
                        egui::TextEdit::multiline(&mut description)
                            .hint_text(t("Optional — what this snippet is for"))
                            .desired_width(f32::INFINITY)
                            .margin(Margin::same(8))
                            .desired_rows(2),
                    );
                    name_field(&r, t("Description"));
                    if r.changed() {
                        self.edit_snippet(sn.id, |x| {
                            x.description = description.clone();
                            x.mark_edited();
                        });
                    }
                    detail::note(ui, t("In the quick pop-up it opens beside the list after you rest on the snippet for a moment."));
                });
                match sn.image {
                    Some(_) => {
                        if let Some(tex) = self.media.texture(ctx, &self.store, sn.id) {
                            detail::content_box(ui, |ui| {
                                let sz = tex.resolution_vec2();
                                let s = (ui.available_width() / sz.x).min((max_h - 24.0).max(48.0) / sz.y).min(1.0);
                                ui.image((tex.id(), sz * s));
                            });
                        }
                    }
                    None => {
                        let mut content = sn.content.clone();
                        let edit_id = egui::Id::unique(("snippet-content", sn.id));
                        // Typing `{` offers the placeholders under the caret (#408).
                        let typed = super::autocomplete::editor(ui, edit_id, &mut content, sn.lang, max_h);
                        name_field(&typed.response, t("Text"));
                        if typed.changed {
                            self.edit_snippet(sn.id, |x| {
                                x.content = content.clone();
                                x.mark_edited();
                            });
                        }
                        if typed.inserted {
                            self.tours.observe(crate::tours::TourEvent::PlaceholderInserted);
                        }
                        // Insert ▾ and ?: what the person chose goes where the caret was (at the
                        // end if the text was never clicked), #48, #403.
                        if let Some(code) = super::insert::insert_bar(ui, edit_id) {
                            let state = egui::TextEdit::load_state(ctx, edit_id).unwrap_or_default();
                            let at = state.cursor.char_range().map_or(usize::MAX, |r| r.primary.index.0);
                            let done = super::insert::insert_at(&mut content, at, &code);
                            self.edit_snippet(sn.id, |x| {
                                x.content = content.clone();
                                x.mark_edited();
                            });
                            self.tours.observe(crate::tours::TourEvent::PlaceholderInserted);
                            // `{ask:Name}`: "Name" is selected, ready to be typed over.
                            super::insert::select_inserted(ctx, edit_id, done);
                        }
                    }
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = detail::FIELD_GAP;
                    field_label(ui, t("Title"));
                    let mut title = sn.title.clone();
                    let r = ui.add(th::field(egui::TextEdit::singleline(&mut title).desired_width(f32::INFINITY)));
                    name_field(&r, t("Title"));
                    if r.changed() {
                        self.edit_snippet(sn.id, |x| {
                            x.title = title.clone();
                            x.mark_edited();
                        });
                    }
                });
                // Its own shortcut: pastes this snippet straight away, from any app.
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = detail::FIELD_GAP;
                    field_label(ui, t("Shortcut to paste this snippet"));
                    let mut hk = sn.hotkey.clone();
                    let rec_w = (ui.available_width() - 2.0 * tok::CONTROL_H - 16.0).clamp(120.0, 260.0);
                    let recorded = ui.scope(|ui| self.recorder.record_field(ui, RecKey::Snippet(sn.id), &mut hk, rec_w));
                    recorded.response.tour_anchor(Anchor::SnippetShortcut);
                    if recorded.inner {
                        self.edit_snippet(sn.id, |x| x.hotkey = hk.clone());
                        out.hotkeys_changed = true;
                    }
                    // "… is already used by another shortcut" (the Folder pop-over shows it while open).
                    if let (Some(e), false) = (&self.hotkeys.error, popover_open(ctx)) {
                        w::status(ui, w::StatusKind::Danger, e);
                    }
                });
                // Folder: its own full-width select.
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = detail::FIELD_GAP;
                    field_label(ui, t("Folder"));
                    let width = ui.available_width().max(40.0);
                    w::select_named(ui, "snippet-folder", Some(t("Folder")), &pick_label(folders, folder.id), width, |ui| {
                        for f in folders {
                            ui.selectable_value(&mut target, f.id, pick_label(folders, f.id));
                        }
                    });
                });
                if target != folder.id {
                    self.move_snippet(sn.id, target);
                    if !self.snippets.all {
                        self.snippets.sel_folder = Some(target);
                    }
                }
                // Details: what the file holds about it.
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = detail::META_ROW_GAP;
                    detail::details_heading(ui);
                    if sn.created > 0 {
                        detail::meta_text(ui, t("Created"), &shown_date(sn.created));
                    }
                    detail::meta_text(ui, t("Times used"), &sn.uses.to_string());
                    if let Some((pw, ph)) = sn.image {
                        detail::meta_text(ui, t("Dimensions"), &tf("{} × {} pixels", &[&pw, &ph]));
                    }
                    if let Some(o) = sn.origin.as_ref().filter(|o| o.is_ai()) {
                        let who = if o.client.trim().is_empty() {
                            t("an AI tool").to_string()
                        } else {
                            o.client.clone()
                        };
                        detail::meta_row(ui, t("Made by"), |ui| {
                            ui.spacing_mut().item_spacing.y = detail::META_ROW_GAP;
                            let text = tf("{} (an AI tool), {}", &[&who, &shown_date(o.at)]);
                            ui.add(egui::Label::new(RichText::new(text).font(th::font_at(ctx, Step::Body, Weight::Regular)).color(pal.text_primary)).wrap());
                            if o.edited {
                                detail::note(ui, t("Edited by you since"));
                            }
                        });
                    }
                });
                // Room at the end while the shortcut strip covers the bottom (spec §5.3).
                crate::shell::pad_for_strip(ui);
            });
        });
        out
    }

    fn edit_snippet(&mut self, id: u64, f: impl FnOnce(&mut Snippet)) {
        let mut s = self.store.lock_or_recover();
        if let Some(sn) = s
            .folders
            .iter_mut()
            .flat_map(|x| x.snippets.iter_mut())
            .find(|x| x.id == id)
        {
            f(sn);
        }
        s.touch();
    }

    fn move_snippet(&mut self, id: u64, to_folder: u64) {
        let mut s = self.store.lock_or_recover();
        let mut taken = None;
        for f in &mut s.folders {
            if let Some(pos) = f.snippets.iter().position(|x| x.id == id) {
                taken = Some(f.snippets.remove(pos));
            }
        }
        if let (Some(sn), Some(f)) = (taken, s.folders.iter_mut().find(|f| f.id == to_folder)) {
            f.snippets.push(sn);
        }
        s.touch();
    }
}

/// What the editor asked for this frame.
#[derive(Default)]
pub(super) struct EditorOut {
    pub(super) use_now: Option<(u64, How)>,
    /// The "Paste as" transform chosen in More actions for this snippet (#224).
    pub(super) transform: Option<clipcraft_text::transform::Transform>,
    pub(super) delete: Option<u64>,
    /// Duplicate this snippet (More actions, #402).
    pub(super) duplicate: Option<u64>,
    pub(super) hotkeys_changed: bool,
}
