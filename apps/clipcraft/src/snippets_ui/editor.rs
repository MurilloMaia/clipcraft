//! The snippet editor panel on the right of the Snippets screen: header, action row and
//! fields, and the edits it makes to the snippet and its folder.

use super::controls::{Answer, confirm_in_place, delete_button};
use super::folders::popover_open;
use crate::app::{How, ShelfApp};
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::shortcuts::RecKey;
use crate::store::{Folder, Snippet, shown_date};
use crate::sync::LockExt;
use crate::theme::{self as th, Hint, Step, Weight, tok};
use crate::tour_ui::{Anchor, TourAnchor};
use crate::widgets::{self as w, Kind, TileKind, field_label, name_field};
use eframe::egui::{self, Align, Align2, Color32, Layout, Margin, RichText, Sense, pos2, vec2};

impl ShelfApp {
    /// The editor panel (`02-01`, `02-02`, `02-10`): header, the action row (Paste · Copy only ·
    /// Delete, which asks in place), then the fields.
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
        // Header: tile, title (Heading), the folder as a badge at the end.
        ui.horizontal(|ui| {
            ui.set_height(tok::CONTROL_H);
            ui.spacing_mut().item_spacing.x = 8.0;
            let (tile, _) = ui.allocate_exact_size(vec2(tok::TILE, tok::TILE), Sense::hover());
            let icon = if sn.image.is_some() {
                Icon::Image
            } else if sn.lang.is_some() {
                Icon::Code
            } else {
                Icon::Snippet
            };
            w::kind_tile(ui.painter(), tile, icon, TileKind::Neutral);
            // "Made by AI" (a snippet an AI tool made) goes beside the folder's badge, in words.
            let ai_text = sn.made_by_ai().then(|| t("Made by AI"));
            let caption = |text: &str| {
                ui.painter()
                    .layout_no_wrap(
                        text.to_string(),
                        th::font_at(ctx, Step::Caption, Weight::Medium),
                        Color32::PLACEHOLDER,
                    )
                    .size()
                    .x
                    + 16.0
            };
            let badge_w = caption(&folder.name) + ai_text.map_or(0.0, |a| caption(a) + 8.0);
            let title = if sn.title.trim().is_empty() {
                t("Untitled")
            } else {
                sn.title.as_str()
            };
            let room = (ui.available_width() - badge_w.min(120.0) - 8.0).max(40.0);
            let (r, _) = ui.allocate_exact_size(vec2(room, tok::CONTROL_H), Sense::hover());
            th::text_elided(
                ui.painter(),
                pos2(r.left(), r.center().y),
                Align2::LEFT_CENTER,
                title,
                th::font_at(ctx, Step::Heading, Weight::SemiBold),
                pal.text_primary,
                room,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                w::badge(ui, &folder.name, w::BadgeKind::Neutral);
                if let Some(text) = ai_text {
                    w::badge(ui, text, w::BadgeKind::Accent);
                }
            });
        });
        if let Some(o) = sn.origin.as_ref().filter(|o| o.is_ai()) {
            let who = if o.client.trim().is_empty() {
                t("an AI tool").to_string()
            } else {
                o.client.clone()
            };
            let mut text = tf("Made by {} (an AI tool), {}.", &[&who, &shown_date(o.at)]);
            if o.edited {
                text = format!("{text} {}", t("You have edited it since."));
            }
            crate::detail::note(ui, &text);
        }
        ui.add_space(8.0);
        // Paste · Copy only · flexible space · Delete.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some(how) = crate::app::use_buttons(ui, auto_paste) {
                out.use_now = Some((sn.id, how));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let asking = self.snippets.confirm_delete_snippet == Some(sn.id);
                if delete_button(ui, "Delete snippet", asking)
                    .hint_action("list.delete")
                    .clicked()
                {
                    self.snippets.confirm_delete_snippet = if asking { None } else { Some(sn.id) };
                }
                // Next to Delete: the text changed on its way out (#224).
                if sn.image.is_none()
                    && w::icon_button(ui, Icon::Paste, "Paste as…")
                        .on_hover_text(t("Paste it changed: trimmed, one line, case, quoted…"))
                        .clicked()
                {
                    out.paste_as = true;
                }
            });
        });
        if self.snippets.confirm_delete_snippet == Some(sn.id) {
            ui.add_space(8.0);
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
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt("snippet-edit").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 2, right: 2 + th::SCROLL_HANDLE_ROOM as i8, top: 2, bottom: 2 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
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
                ui.add_space(4.0);
                // Its own shortcut: pastes this snippet straight away, from any app.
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
                ui.add_space(4.0);
                // Optional: what this snippet is for. Empty unless the person writes one.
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
                crate::detail::note(ui, t("In the quick pop-up it opens beside the list after you rest on the snippet for a moment."));
                ui.add_space(4.0);
                // Folder · Show as · Format (Format goes under them when the panel is narrow).
                let mut target = folder.id;
                let text = sn.image.is_none();
                let avail = ui.available_width();
                let fmt_w = ui.painter().layout_no_wrap(t("Format").to_string(), th::font_at(ctx, Step::Body, Weight::Medium), Color32::PLACEHOLDER).size().x + 24.0;
                // Each drop-down needs its text plus its chevron and padding (as egui lays it out).
                let lang_text = sn.lang.map_or(t("Plain text").to_string(), |l| l.name().to_string());
                let text_w = |s: &str| ui.painter().layout_no_wrap(s.to_string(), th::font_at(ctx, Step::Body, Weight::Regular), Color32::PLACEHOLDER).size().x;
                let sp = ui.spacing();
                let need = text_w(&folder.name).min(140.0).max(text_w(&lang_text)) + 2.0 * sp.button_padding.x + sp.icon_spacing + sp.icon_width + 6.0;
                let inline_fmt = text && (avail - fmt_w - 16.0) / 2.0 >= need;
                let sel_w = match (text, inline_fmt) {
                    (false, _) => avail,
                    (true, true) => (avail - fmt_w - 16.0) / 2.0,
                    (true, false) => (avail - 8.0) / 2.0,
                };
                // The combo boxes' outer width; a longer text is cut with "…", never wrapped.
                let combo_w = (sel_w - 4.0).max(40.0);
                let mut format_button = |ui: &mut egui::Ui| {
                    let tip = sn.lang.map_or("Turn it into code first (Show as code)", |l| l.formatter_note());
                    let r = ui.add_enabled_ui(sn.lang.is_some(), |ui| w::button(ui, Kind::Secondary, "Format")).inner;
                    let r = r.hint_action("history.format").on_hover_text(t(tip)).on_disabled_hover_text(t(tip));
                    if r.clicked() {
                        *format_now = Some(sn.id);
                    }
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.allocate_ui_with_layout(vec2(sel_w, 60.0), Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        field_label(ui, t("Folder"));
                        th::field_scope(ui, |ui| {
                            let r = egui::ComboBox::from_id_salt("snippet-folder").selected_text(folder.name.clone()).width(combo_w).wrap_mode(egui::TextWrapMode::Truncate).icon(w::select_chevron).show_ui(ui, |ui| {
                                for f in folders {
                                    ui.selectable_value(&mut target, f.id, crate::folder_tree::pick_label(folders, f.id));
                                }
                            });
                            w::name_control(r.response, Some(t("Folder")));
                        });
                    });
                    if text {
                        ui.allocate_ui_with_layout(vec2(sel_w, 60.0), Layout::top_down(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            field_label(ui, t("Show as"));
                            let current = match sn.lang {
                                Some(l) => l.name().to_string(),
                                None => t("Plain text").to_string(),
                            };
                            let combo = th::field_scope(ui, |ui| {
                                egui::ComboBox::from_id_salt("snippet-lang").selected_text(current).width(combo_w).wrap_mode(egui::TextWrapMode::Truncate).height(260.0).icon(w::select_chevron).show_ui(ui, |ui| {
                                    if ui.selectable_label(sn.lang.is_none(), t("Plain text")).clicked() {
                                        *set_lang = Some((sn.id, None));
                                    }
                                    if ui.selectable_label(false, t("Detect automatically")).clicked() {
                                        *detect_lang = Some(sn.id);
                                    }
                                    ui.separator();
                                    for l in crate::code::Lang::ALL {
                                        if ui.selectable_label(sn.lang == Some(l), l.name()).clicked() {
                                            *set_lang = Some((sn.id, Some(l)));
                                        }
                                    }
                                })
                            });
                            w::name_control(combo.response, Some(t("Show as"))).hint_action("history.code").on_hover_text(t("Show this text with code colors in the language you choose. The text itself doesn't change."));
                        });
                    }
                    if inline_fmt {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            field_label(ui, " ");
                            format_button(ui);
                        });
                    }
                });
                if text && !inline_fmt {
                    format_button(ui);
                }
                if target != folder.id {
                    self.move_snippet(sn.id, target);
                    if !self.snippets.all {
                        self.snippets.sel_folder = Some(target);
                    }
                }
                match sn.image {
                    Some((pw, ph)) => {
                        if let Some(tex) = self.media.texture(ctx, &self.store, sn.id) {
                            let sz = tex.size_vec2();
                            let s = (ui.available_width() / sz.x).min(1.0);
                            ui.image((tex.id(), sz * s));
                        }
                        crate::detail::note(ui, &tf("{} × {} pixels", &[&pw, &ph]));
                    }
                    None => {
                        let mut content = sn.content.clone();
                        let edit_id = egui::Id::unique(("snippet-content", sn.id));
                        let mut edit = egui::TextEdit::multiline(&mut content)
                            .id(edit_id)
                            .desired_width(f32::INFINITY)
                            .desired_rows(6)
                            .margin(Margin::same(8))
                            .font(if sn.lang.is_some() { egui::TextStyle::Monospace } else { egui::TextStyle::Body });
                        // Code is colored as you type.
                        let lang = sn.lang;
                        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                            let job = crate::code::highlight(buf.as_str(), lang.unwrap_or(crate::code::Lang::Markdown), &pal, 13.0, wrap);
                            ui.fonts_mut(|f| f.layout_job(job))
                        };
                        if lang.is_some() {
                            edit = edit.layouter(&mut layouter);
                        }
                        let r = ui.add(edit);
                        name_field(&r, t("Text"));
                        if r.changed() {
                            self.edit_snippet(sn.id, |x| {
                                x.content = content.clone();
                                x.mark_edited();
                            });
                        }
                        // Placeholders: each chip puts its placeholder where the cursor was (at
                        // the end if the text was never clicked), #48.
                        let chips = ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                            ui.allocate_exact_size(vec2(0.0, tok::CONTROL_H), Sense::hover());
                            ui.label(RichText::new(t("Insert")).font(th::font_at(ctx, Step::Label, Weight::Regular)).color(pal.text_secondary));
                            for (ph, tip) in [
                                ("{date}", t("Today's date when the snippet is pasted, like 2026-11-25")),
                                ("{time}", t("The time when the snippet is pasted, like 14:05")),
                                ("{clipboard}", t("What is on the clipboard when the snippet is pasted")),
                                ("{selection}", t("The text selected in the app you were in, read when the snippet is pasted. Empty when nothing is selected.")),
                                ("{date:long}", t("The date written out, like 25 November 2026. Also {date:short} and {date:iso}. Move it with an offset: {date+7d} is a week from now, {time+2h} is two hours from now.")),
                                ("{ask:Name}", t("Asks for a value before pasting. Replace Name with the label you want; a label used twice is asked once.")),
                                ("{cursor}", t("After pasting, the cursor goes back to this point. Needs permission to paste for you; a few apps ignore it.")),
                            ] {
                                if w::chip(ui, ph, false).on_hover_text(tip).clicked() {
                                    let mut state = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                                    let at = state.cursor.char_range().map(|r| r.primary.index.0).unwrap_or(usize::MAX);
                                    let end = insert_placeholder(&mut content, at, ph);
                                    self.edit_snippet(sn.id, |x| {
                                x.content = content.clone();
                                x.mark_edited();
                            });
                                    self.tours.observe(crate::tours::TourEvent::PlaceholderInserted);
                                    // `{ask:Name}`: "Name" is selected, ready to be typed over.
                                    let range = if ph.starts_with("{ask:") {
                                        let (from, to) = (end - (ph.chars().count() - "{ask:".chars().count()), end - 1);
                                        egui::text::CCursorRange::two(egui::text::CCursor::new(from), egui::text::CCursor::new(to))
                                    } else {
                                        egui::text::CCursorRange::one(egui::text::CCursor::new(end))
                                    };
                                    state.cursor.set_char_range(Some(range));
                                    state.store(ui.ctx(), edit_id);
                                    ui.ctx().memory_mut(|m| m.request_focus(edit_id));
                                }
                            }
                        });
                        chips.response.tour_anchor(Anchor::SnippetInsert);
                    }
                }
                if sn.uses > 0 {
                    crate::detail::note(ui, &format!("{}: {}", t("Used"), tf("{} times", &[&sn.uses])));
                }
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
    /// "Paste as…" for this snippet (#224).
    pub(super) paste_as: bool,
    pub(super) delete: Option<u64>,
    pub(super) hotkeys_changed: bool,
}

/// Put `placeholder` into `text` at character `at` (the end when `at` is past it). Returns the
/// character index just after it, where the cursor goes.
fn insert_placeholder(text: &mut String, at: usize, placeholder: &str) -> usize {
    let at = at.min(text.chars().count());
    let byte = text
        .char_indices()
        .nth(at)
        .map(|(b, _)| b)
        .unwrap_or(text.len());
    text.insert_str(byte, placeholder);
    at + placeholder.chars().count()
}

#[cfg(test)]
mod placeholder_tests {
    /// #48: a placeholder button inserts at the cursor, counting characters, not bytes.
    #[test]
    fn placeholders_go_in_at_the_cursor() {
        let mut s = String::from("Olá, até logo");
        assert_eq!(super::insert_placeholder(&mut s, 4, " {date}"), 11);
        assert_eq!(s, "Olá, {date} até logo");
        let mut s = String::from("Hi");
        assert_eq!(super::insert_placeholder(&mut s, usize::MAX, "{time}"), 8);
        assert_eq!(s, "Hi{time}");
        let mut s = String::new();
        assert_eq!(super::insert_placeholder(&mut s, 0, "{clipboard}"), 11);
        assert_eq!(s, "{clipboard}");
    }
}
