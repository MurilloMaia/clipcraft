//! The Snippets screen: a collection of items like the history (search, rows, preview),
//! grouped in folders. Each folder — and "All snippets" — can have its own global shortcut
//! that opens the quick pop-up with just those snippets; a single snippet can have one too.

use crate::theme::Named as _;
use crate::app::{How, Pick, RecKey, ShelfApp};
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::store::{Folder, Snippet};
use crate::theme::{self as th, Hint, alpha, anim, lerp};
use crate::toast::ToastKind;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Panel, RichText, Sense, Stroke, pos2, vec2,
};

/// The Snippets search box.
pub(crate) fn snippet_search_id() -> egui::Id {
    egui::Id::unique("snippet-search")
}

impl ShelfApp {
    pub(crate) fn snippets_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Code: ⇧⌘F formats the selected snippet, ⌘E switches code colors on / off.
        let (k_format, k_code) = if self.dialog_open() || self.recording.is_some() {
            (false, false)
        } else {
            ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::SHIFT | egui::Modifiers::COMMAND, egui::Key::F),
                    i.consume_key(egui::Modifiers::COMMAND, egui::Key::E),
                )
            })
        };
        let keys = self.list_keys(ctx);
        let pal = th::pal(ctx);
        let (folders, general_hotkey, auto_paste) = {
            let s = self.store.lock().unwrap();
            (s.folders.clone(), s.settings.hotkey_snippets.clone(), s.settings.auto_paste)
        };
        if !self.snip_all && self.sel_folder.is_none_or(|f| !folders.iter().any(|x| x.id == f)) {
            self.sel_folder = folders.first().map(|f| f.id);
            self.snip_all = folders.is_empty();
        }

        // The snippets in view: one folder, or all of them; filtered by the search.
        let q = self.snip_search.trim().to_string();
        let shown: Vec<(&Folder, &Snippet)> = folders
            .iter()
            .filter(|f| self.snip_all || Some(f.id) == self.sel_folder)
            .flat_map(|f| f.snippets.iter().map(move |sn| (f, sn)))
            .filter(|(_, sn)| {
                q.is_empty()
                    || crate::search::matches(&sn.title, &q, self.search_mode)
                    || crate::search::matches(&sn.content, &q, self.search_mode)
                    || (!sn.description.is_empty() && crate::search::matches(&sn.description, &q, self.search_mode))
                    || sn.lang.is_some_and(|l| {
                        let ql = q.to_lowercase();
                        l.name().to_lowercase() == ql || l.tag() == ql || ql == "code"
                    })
            })
            .collect();
        let ids: Vec<u64> = shown.iter().map(|(_, sn)| sn.id).collect();
        if self.sel_snippet.is_none_or(|id| !ids.contains(&id)) {
            self.sel_snippet = ids.first().copied();
        }
        // A pending "Delete snippet?" belongs to the snippet it was asked for.
        if self.confirm_delete_snippet.is_some() && self.confirm_delete_snippet != self.sel_snippet {
            self.confirm_delete_snippet = None;
        }

        // ---------------------------------------------------------------- keys
        // ← → folders (All first), ↑ ↓ snippets, Enter uses, ⌘Enter copies, ⌘1–9 quick pick,
        // ⌘N new snippet, ⇧⌘N new folder, ⌘⌫ delete snippet (press twice: it asks first).
        if keys.left || keys.right {
            let mut order: Vec<Option<u64>> = vec![None];
            order.extend(folders.iter().map(|f| Some(f.id)));
            let cur = if self.snip_all { None } else { self.sel_folder };
            let pos = order.iter().position(|x| *x == cur).unwrap_or(0) as i32;
            let next = (pos + if keys.left { -1 } else { 1 }).clamp(0, order.len() as i32 - 1) as usize;
            self.snip_all = order[next].is_none();
            if let Some(id) = order[next] {
                self.sel_folder = Some(id);
            }
            self.sel_snippet = None;
            self.scroll_to_sel = true;
        }
        if keys.up || keys.down {
            self.sel_snippet = crate::app::step(&ids, self.sel_snippet, if keys.up { -1 } else { 1 });
            self.scroll_to_sel = true;
        }
        let mut use_now: Option<(u64, How)> = None;
        if let Some(n) = keys.quick {
            if let Some(id) = ids.get(n) {
                self.sel_snippet = Some(*id);
                use_now = Some((*id, How::Use));
            }
        }
        if keys.enter || keys.copy_only {
            if let Some(id) = self.sel_snippet {
                use_now = Some((id, if keys.enter { How::Use } else { How::CopyOnly }));
            }
        }
        let mut new_snippet = keys.new;
        let mut new_folder = keys.new_folder;
        // Deleting asks first, like folders and secrets: the first ⌘⌫ (or Delete) asks, the
        // second one deletes. "Undo" is offered afterwards too.
        let mut delete_snippet: Option<u64> = None;
        if keys.delete {
            match self.sel_snippet {
                Some(id) if self.confirm_delete_snippet == Some(id) => delete_snippet = Some(id),
                Some(id) => self.confirm_delete_snippet = Some(id),
                None => {}
            }
        }
        let mut hotkeys_changed = false;
        // What to tell the person at the end of the frame: (kind, message, the system's words).
        let mut toast: Option<(ToastKind, String, Option<String>)> = None;
        // Code actions on the selected snippet (from the keys, or the buttons further down).
        let mut set_lang: Option<(u64, Option<crate::code::Lang>)> = None;
        let mut detect_lang: Option<u64> = None;
        let mut format_now: Option<u64> = if k_format { self.sel_snippet } else { None };
        if k_code {
            if let Some((_, sn)) = shown.iter().find(|(_, sn)| Some(sn.id) == self.sel_snippet) {
                if sn.image.is_none() {
                    match sn.lang {
                        Some(_) => set_lang = Some((sn.id, None)),
                        None => detect_lang = Some(sn.id),
                    }
                }
            }
        }

        // ---------------------------------------------------------------- folders (left)
        // Column widths: the folders keep a fixed width (they never collapse), the editor
        // gives way so the list keeps at least ~300 points (#16, #17).
        let full_w = ui.available_width();
        let folders_w = 210.0;
        let details_max = (full_w - folders_w - 300.0).max(250.0);
        Panel::left("folders")
            .resizable(false)
            .exact_size(folders_w)
            .frame(egui::Frame::new().fill(th::panel_fill_ctx(ctx)).inner_margin(Margin::same(12)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if th::ghost_icon(ui, Some(Icon::Plus), "", false).hint("⇧⌘", "N").on_hover_text(t("New folder")).named(t("New folder")).clicked() {
                            new_folder = true;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            crate::views::section_header(ui, "FOLDERS", pal.weak, Some(folders.len()));
                        });
                    });
                });
                ui.add_space(4.0);
                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        if th::ghost_button(ui, "Import…", false).on_hover_text(t("ClipCraft .json or Clipy's exported .xml")).clicked() {
                            if let Some(path) = rfd::FileDialog::new().add_filter("Snippets", &["json", "xml"]).pick_file() {
                                // ClipCraft's own export, or Clipy's (Edit Snippets → Export).
                                match crate::importer::read_snippets_file(&path) {
                                    Ok(found) => {
                                        let (f, n) = crate::importer::add_folders(&mut self.store.lock().unwrap(), found);
                                        toast = Some((ToastKind::Success, crate::importer::added_message(f, n), None));
                                    }
                                    Err(e) => toast = Some((ToastKind::Error, t("Couldn't import that file.").to_string(), Some(e))),
                                }
                            }
                        }
                        if th::ghost_button(ui, "Export…", false).clicked() {
                            if let Some(path) = rfd::FileDialog::new().set_file_name("snippets.json").save_file() {
                                let written = serde_json::to_vec_pretty(&folders).map_err(|e| e.to_string()).and_then(|b| std::fs::write(path, b).map_err(|e| e.to_string()));
                                toast = Some(match written {
                                    Ok(()) => (ToastKind::Success, t("Snippets exported").to_string(), None),
                                    Err(e) => (ToastKind::Error, t("Couldn't export the snippets. Try another folder.").to_string(), Some(e)),
                                });
                            }
                        }
                    });
                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                        egui::ScrollArea::vertical().id_salt("folders").show(ui, |ui| {
                            let total: usize = folders.iter().map(|f| f.snippets.len()).sum();
                            let r = folder_item(ui, self.snip_all, Icon::Stack, t("All snippets"), total, &general_hotkey, true);
                            if r.clicked() {
                                self.snip_all = true;
                                self.sel_snippet = None;
                            }
                            ui.add_space(4.0);
                            for f in &folders {
                                let on = !self.snip_all && self.sel_folder == Some(f.id);
                                let r = folder_item(ui, on, Icon::Folder, &f.name, f.snippets.len(), &f.hotkey, f.enabled);
                                if on && self.scroll_to_sel {
                                    r.scroll_to_me(None);
                                }
                                if r.clicked() {
                                    self.snip_all = false;
                                    self.sel_folder = Some(f.id);
                                    self.sel_snippet = None;
                                }
                            }
                        });
                    });
                });
            });

        // ---------------------------------------------------------------- details (right)
        let selected: Option<(Folder, Snippet)> = self
            .sel_snippet
            .and_then(|id| shown.iter().find(|(_, sn)| sn.id == id).map(|(f, sn)| ((*f).clone(), (*sn).clone())));
        Panel::right("snippet-details")
            .resizable(true)
            .default_size(300.0f32.min(details_max))
            .min_size(250.0)
            .max_size(details_max)
            .frame(egui::Frame::new().fill(th::panel_fill_ctx(ctx)).inner_margin(Margin::same(14)))
            .show(ui, |ui| match &selected {
                // With no snippets in view, the list itself says what to do.
                None if shown.is_empty() => {}
                None => {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new(t("Pick a snippet to see and edit it here.")).color(pal.weak));
                    });
                }
                Some((folder, sn)) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if sn.image.is_some() { t("Picture") } else { t("Snippet") }).strong().size(15.0));
                        crate::views::badge(ui, &folder.name, pal.primary);
                        if let Some(l) = sn.lang {
                            crate::views::badge(ui, l.name(), pal.success);
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if let Some(how) = crate::app::use_buttons(ui, auto_paste) {
                            use_now = Some((sn.id, how));
                        }
                        if self.confirm_delete_snippet == Some(sn.id) {
                            if th::ghost_icon(ui, Some(Icon::Trash), "Delete snippet", true).hint("⌘", "⌫").clicked() {
                                delete_snippet = Some(sn.id);
                            }
                            if th::ghost_button(ui, "Cancel", false).clicked() {
                                self.confirm_delete_snippet = None;
                            }
                        } else if th::ghost_icon(ui, Some(Icon::Trash), "Delete", true).hint("⌘", "⌫").clicked() {
                            self.confirm_delete_snippet = Some(sn.id);
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    egui::ScrollArea::vertical().id_salt("snippet-edit").auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width(ui.available_width() - th::SCROLL_HANDLE_ROOM);
                        ui.label(RichText::new(t("Title")).color(pal.weak));
                        let mut title = sn.title.clone();
                        if ui.add(th::field(egui::TextEdit::singleline(&mut title).desired_width(f32::INFINITY))).changed() {
                            self.edit_snippet(sn.id, |x| x.title = title.clone());
                        }
                        ui.add_space(6.0);
                        // Its own shortcut: pastes this snippet straight away, from any app.
                        // (Near the top, so it is never below the fold at the default size.)
                        ui.label(RichText::new(t("Shortcut to paste this snippet")).color(pal.weak));
                        let mut hk = sn.hotkey.clone();
                        let rec_w = (ui.available_width() - 70.0).clamp(120.0, 190.0);
                        if self.record_field(ui, RecKey::Snippet(sn.id), &mut hk, rec_w) {
                            self.edit_snippet(sn.id, |x| x.hotkey = hk.clone());
                            hotkeys_changed = true;
                        }
                        ui.add_space(6.0);
                        // Optional: what this snippet is for. Empty unless the person writes one.
                        ui.label(RichText::new(t("Description")).color(pal.weak));
                        let mut description = sn.description.clone();
                        if ui
                            .add(
                                egui::TextEdit::multiline(&mut description)
                                    .hint_text(t("Optional — what this snippet is for"))
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(2),
                            )
                            .changed()
                        {
                            self.edit_snippet(sn.id, |x| x.description = description.clone());
                        }
                        ui.label(RichText::new(t("In the quick pop-up it opens beside the list after you rest on the snippet for a moment.")).size(12.0).color(pal.weak));
                        ui.add_space(6.0);
                        match sn.image {
                            Some((w, h)) => {
                                if let Some(tex) = self.texture_for(ctx, sn.id) {
                                    let sz = tex.size_vec2();
                                    let s = (ui.available_width() / sz.x).min(1.0);
                                    ui.image((tex.id(), sz * s));
                                }
                                ui.label(RichText::new(tf("{} × {} pixels", &[&w, &h])).size(12.0).color(pal.weak));
                            }
                            None => {
                                // Plain text, or code in a language (colors + formatter).
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(t("Show as")).color(pal.weak));
                                    let current = match sn.lang {
                                        Some(l) => l.name().to_string(),
                                        None => t("Plain text").to_string(),
                                    };
                                    let combo = egui::ComboBox::from_id_salt("snippet-lang").selected_text(current).height(260.0).show_ui(ui, |ui| {
                                        if ui.selectable_label(sn.lang.is_none(), t("Plain text")).clicked() {
                                            set_lang = Some((sn.id, None));
                                        }
                                        if ui.selectable_label(false, t("Detect automatically")).clicked() {
                                            detect_lang = Some(sn.id);
                                        }
                                        ui.separator();
                                        for l in crate::code::Lang::ALL {
                                            if ui.selectable_label(sn.lang == Some(l), l.name()).clicked() {
                                                set_lang = Some((sn.id, Some(l)));
                                            }
                                        }
                                    });
                                    combo.response.hint("⌘", "E").on_hover_text(t("Show this text with code colors in the language you choose. The text itself doesn't change."));
                                    if let Some(l) = sn.lang {
                                        if th::ghost_icon(ui, Some(Icon::Code), "Format", false).hint("⇧⌘", "F").on_hover_text(t(l.formatter_note())).clicked() {
                                            format_now = Some(sn.id);
                                        }
                                    }
                                });
                                ui.add_space(2.0);
                                let mut content = sn.content.clone();
                                let edit_id = egui::Id::unique(("snippet-content", sn.id));
                                let mut edit = egui::TextEdit::multiline(&mut content)
                                    .id(edit_id)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(8)
                                    .font(egui::TextStyle::Monospace);
                                // Code is colored as you type.
                                let lang = sn.lang;
                                let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                                    let job = crate::code::highlight(buf.as_str(), lang.unwrap_or(crate::code::Lang::Markdown), &pal, 13.0, wrap);
                                    ui.fonts_mut(|f| f.layout_job(job))
                                };
                                if lang.is_some() {
                                    edit = edit.layouter(&mut layouter);
                                }
                                if ui.add(edit).changed() {
                                    self.edit_snippet(sn.id, |x| x.content = content.clone());
                                }
                                if let Some(l) = sn.lang {
                                    ui.label(RichText::new(format!("{}: {}", t("Format"), t(l.formatter_note()))).size(12.0).color(pal.weak));
                                }
                                // Placeholders: each button puts its placeholder where the cursor
                                // was (at the end if the text was never clicked), #48.
                                // Rows as tall as the small buttons, so a placeholder that wraps
                                // in a narrow panel sits right under the others.
                                // (Set before the row starts: it takes its height from them.)
                                let spacing = ui.spacing().clone();
                                ui.spacing_mut().interact_size.y = 18.0;
                                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(t("Insert:")).size(12.0).color(pal.weak));
                                    for (ph, tip) in [
                                        ("{date}", t("Today's date when the snippet is pasted, like 2026-11-25")),
                                        ("{time}", t("The time when the snippet is pasted, like 14:05")),
                                        ("{clipboard}", t("What is on the clipboard when the snippet is pasted")),
                                    ] {
                                        let b = egui::Button::new(RichText::new(ph).monospace().size(11.0).color(pal.primary)).small();
                                        if ui.add(b).on_hover_text(tip).clicked() {
                                            let mut state = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                                            let at = state.cursor.char_range().map(|r| r.primary.index.0).unwrap_or(usize::MAX);
                                            let end = insert_placeholder(&mut content, at, ph);
                                            self.edit_snippet(sn.id, |x| x.content = content.clone());
                                            let c = egui::text::CCursor::new(end);
                                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(c)));
                                            state.store(ui.ctx(), edit_id);
                                            ui.ctx().memory_mut(|m| m.request_focus(edit_id));
                                        }
                                    }
                                });
                                *ui.spacing_mut() = spacing;
                            }
                        }
                        ui.add_space(8.0);
                        // Move to another folder.
                        if folders.len() > 1 {
                            ui.label(RichText::new(t("Folder")).color(pal.weak));
                            let mut target = folder.id;
                            egui::ComboBox::from_id_salt("snippet-folder").selected_text(folder.name.clone()).show_ui(ui, |ui| {
                                for f in &folders {
                                    ui.selectable_value(&mut target, f.id, f.name.clone());
                                }
                            });
                            if target != folder.id {
                                self.move_snippet(sn.id, target);
                                if !self.snip_all {
                                    self.sel_folder = Some(target);
                                }
                            }
                        }
                        if sn.uses > 0 {
                            ui.add_space(6.0);
                            ui.label(RichText::new(format!("{}: {}", t("Used"), tf("{} times", &[&sn.uses]))).size(12.0).color(pal.weak));
                        }
                    });
                }
            });

        // ---------------------------------------------------------------- list (middle)
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::symmetric(14, 10)))
            .show(ui, |ui| {
                // One wide widget must not widen the column under the editor (#16).
                let col_w = ui.available_width();
                ui.set_max_width(col_w);
                // Room for a shortcut box next to its ▾ and ✕ buttons.
                let rec_w = (col_w - 80.0).clamp(100.0, 160.0);
                // What this view is, and its shortcut.
                let cur_folder = if self.snip_all { None } else { folders.iter().find(|f| Some(f.id) == self.sel_folder) };
                match cur_folder {
                    None => {
                        ui.horizontal(|ui| {
                            crate::icons::show(ui, Icon::Stack, 16.0, pal.primary);
                            ui.label(RichText::new(t("All snippets")).size(16.0).strong().color(pal.strong));
                        });
                        // The label sits on its own line above the shortcut box.
                        ui.label(RichText::new(t("Shortcut to open them")).color(pal.weak));
                        {
                            let mut hk = general_hotkey.clone();
                            if self.record_field(ui, RecKey::Action(crate::app::HotAction::Snippets), &mut hk, rec_w) {
                                let mut s = self.store.lock().unwrap();
                                s.settings.hotkey_snippets = hk;
                                s.touch();
                                hotkeys_changed = true;
                            }
                        }
                    }
                    Some(f) => {
                        ui.horizontal(|ui| {
                            crate::icons::show(ui, Icon::Folder, 16.0, pal.primary);
                            let mut name = f.name.clone();
                            // Room for the delete button (or "Delete folder" + "Cancel" while asking).
                            let buttons_w = if self.confirm_delete_folder == Some(f.id) { 200.0 } else { 48.0 };
                            let name_w = (ui.available_width() - buttons_w).max(60.0);
                            if ui
                                .add(egui::TextEdit::singleline(&mut name).desired_width(name_w).font(FontId::proportional(15.0)))
                                .on_hover_text(t("Folder name"))
                                .changed()
                            {
                                self.edit_folder(f.id, |x| x.name = name.clone());
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if self.confirm_delete_folder == Some(f.id) {
                                    if th::ghost_button(ui, "Cancel", false).clicked() {
                                        self.confirm_delete_folder = None;
                                    }
                                    if th::ghost_icon(ui, Some(Icon::Trash), "Delete folder", true).clicked() {
                                        let mut s = self.store.lock().unwrap();
                                        let ids: Vec<u64> = f.snippets.iter().map(|x| x.id).collect();
                                        for id in ids {
                                            s.remove_snippet(id);
                                        }
                                        s.folders.retain(|x| x.id != f.id);
                                        s.touch();
                                        drop(s);
                                        self.confirm_delete_folder = None;
                                        self.sel_folder = None;
                                        hotkeys_changed = true;
                                    }
                                } else if th::ghost_icon(ui, Some(Icon::Trash), "", true).on_hover_text(t("Delete folder")).named(t("Delete folder")).clicked() {
                                    if f.snippets.is_empty() {
                                        let mut s = self.store.lock().unwrap();
                                        s.folders.retain(|x| x.id != f.id);
                                        s.touch();
                                        drop(s);
                                        self.sel_folder = None;
                                        hotkeys_changed = true;
                                    } else {
                                        self.confirm_delete_folder = Some(f.id);
                                    }
                                }
                            });
                        });
                        // The label sits on its own line above the shortcut box (#16).
                        ui.label(RichText::new(t("Shortcut to open this folder")).color(pal.weak));
                        {
                            let mut hk = f.hotkey.clone();
                            if self.record_field(ui, RecKey::Folder(f.id), &mut hk, rec_w) {
                                self.edit_folder(f.id, |x| x.hotkey = hk.clone());
                                hotkeys_changed = true;
                            }
                        }
                        let mut on = f.enabled;
                        if ui.checkbox(&mut on, t("In the menu and pop-up")).on_hover_text(t("Show this folder in the menu-bar menu and in the general snippets pop-up")).changed() {
                            self.edit_folder(f.id, |x| x.enabled = on);
                        }
                    }
                }
                if let Some(e) = &self.hotkey_error {
                    ui.label(RichText::new(e).size(12.0).color(pal.danger));
                }
                ui.add_space(6.0);
                // Search + new.
                ui.horizontal(|ui| {
                    if th::ghost_icon(ui, Some(Icon::Plus), "New snippet", false).hint("⌘", "N").clicked() {
                        new_snippet = true;
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.snip_search)
                            .id(snippet_search_id())
                            .hint_text(t("Search snippets"))
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(8, 6))
                            .min_size(egui::vec2(0.0, 32.0))
                            .align(egui::Align2::LEFT_CENTER),
                    );
                });
                ui.add_space(6.0);
                if shown.is_empty() {
                    ui.add_space(30.0);
                    if q.is_empty() {
                        crate::views::empty_state(
                            ui,
                            Icon::Snippet,
                            pal.primary,
                            t("No snippets here yet"),
                            t("Make one, or use “Add to snippets” on a history item."),
                            |ui| {
                                if th::primary_button(ui, "New snippet").clicked() {
                                    new_snippet = true;
                                }
                            },
                        );
                    } else {
                        let title = match cur_folder {
                            Some(f) => tf("Nothing matches “{}” in {}", &[&q, &f.name]),
                            None => tf("Nothing matches “{}”", &[&q]),
                        };
                        crate::views::empty_state(ui, Icon::Search, pal.weak, &title, "", |ui| {
                            if th::primary_button(ui, "Clear search").clicked() {
                                self.snip_search.clear();
                            }
                            if cur_folder.is_some() && th::ghost_button(ui, "Search all folders", false).clicked() {
                                self.snip_all = true;
                                self.sel_snippet = None;
                            }
                        });
                    }
                }
                egui::ScrollArea::vertical().id_salt("snips").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(col_w);
                    for (n, (f, sn)) in shown.iter().enumerate() {
                        let on = self.sel_snippet == Some(sn.id);
                        let resp = self.snippet_row(ui, ctx, sn, n + 1, on, if self.snip_all { Some(f.name.as_str()) } else { None });
                        if on && self.scroll_to_sel {
                            resp.scroll_to_me(None);
                        }
                        crate::keys::note_row_focus(ctx, &resp);
                        if resp.clicked() || resp.gained_focus() {
                            self.sel_snippet = Some(sn.id);
                        }
                        if resp.double_clicked() {
                            use_now = Some((sn.id, How::Use));
                        }
                        // Right-click: "Paste" and "Copy only", as in History (#27).
                        resp.context_menu(|ui| {
                            if let Some(how) = crate::app::use_menu(ui) {
                                self.sel_snippet = Some(sn.id);
                                use_now = Some((sn.id, how));
                            }
                        });
                    }
                });
            });

        // ---------------------------------------------------------------- apply
        self.scroll_to_sel = false;
        if new_folder {
            let mut s = self.store.lock().unwrap();
            let id = s.new_id();
            s.folders.push(Folder { id, name: t("New folder").into(), enabled: true, ..Default::default() });
            s.touch();
            drop(s);
            self.snip_all = false;
            self.sel_folder = Some(id);
            self.sel_snippet = None;
        }
        if new_snippet {
            let folder = if self.snip_all { None } else { self.sel_folder };
            let mut s = self.store.lock().unwrap();
            let id = s.add_text_snippet(folder, t("New snippet"), "");
            let fid = s.snippet(id).map(|(f, _)| f.id);
            drop(s);
            self.snip_search.clear();
            self.sel_snippet = Some(id);
            if !self.snip_all {
                self.sel_folder = fid;
            }
        }
        if let Some(id) = delete_snippet {
            let next = crate::app::step(&ids, Some(id), 1).filter(|x| *x != id).or_else(|| crate::app::step(&ids, Some(id), -1).filter(|x| *x != id));
            self.delete_snippet(ctx, id);
            self.sel_snippet = next;
        }
        if hotkeys_changed {
            self.apply_hotkeys();
        }
        if let Some(id) = detect_lang {
            let guess = self.store.lock().unwrap().snippet(id).and_then(|(_, sn)| crate::code::detect(&sn.content));
            match guess {
                Some(l) => set_lang = Some((id, Some(l))),
                None => toast = Some((ToastKind::Info, t("Couldn't tell the language — choose one in “Show as”").to_string(), None)),
            }
        }
        if let Some((id, lang)) = set_lang {
            self.store.lock().unwrap().set_snippet_lang(id, lang);
            toast = Some(match lang {
                Some(l) => (ToastKind::Success, tf("Shown as {} code", &[&l.name()]), None),
                None => (ToastKind::Info, t("Shown as plain text").to_string(), None),
            });
        }
        if let Some(id) = format_now {
            let (is_code, result) = {
                let mut s = self.store.lock().unwrap();
                let is_code = s.snippet(id).is_some_and(|(_, sn)| sn.lang.is_some());
                (is_code, s.format_snippet(id))
            };
            toast = Some(match (is_code, result) {
                (false, _) => (ToastKind::Info, t("Turn it into code first (Show as code)").to_string(), None),
                (_, Ok(true)) => (ToastKind::Success, t("Formatted").to_string(), None),
                (_, Ok(false)) => (ToastKind::Info, t("Already tidy").to_string(), None),
                (_, Err(e)) => (ToastKind::Error, t("Couldn't format it: the code may have a mistake.").to_string(), Some(e)),
            });
        }
        if let Some((kind, msg, detail)) = toast {
            self.toast_kind(ctx, kind, msg, detail);
        }
        if let Some((id, how)) = use_now {
            self.pick(ctx, Pick::Snippet(id), how);
        }
    }

    fn edit_snippet(&mut self, id: u64, f: impl FnOnce(&mut Snippet)) {
        let mut s = self.store.lock().unwrap();
        if let Some(sn) = s.folders.iter_mut().flat_map(|x| x.snippets.iter_mut()).find(|x| x.id == id) {
            f(sn);
        }
        s.touch();
    }

    fn edit_folder(&mut self, id: u64, f: impl FnOnce(&mut Folder)) {
        let mut s = self.store.lock().unwrap();
        if let Some(x) = s.folders.iter_mut().find(|x| x.id == id) {
            f(x);
        }
        s.touch();
    }

    fn move_snippet(&mut self, id: u64, to_folder: u64) {
        let mut s = self.store.lock().unwrap();
        let mut taken = None;
        for f in s.folders.iter_mut() {
            if let Some(pos) = f.snippets.iter().position(|x| x.id == id) {
                taken = Some(f.snippets.remove(pos));
            }
        }
        if let (Some(sn), Some(f)) = (taken, s.folders.iter_mut().find(|f| f.id == to_folder)) {
            f.snippets.push(sn);
        }
        s.touch();
    }

    /// One snippet row, drawn like a history row: number, badge or thumbnail, title, a line of
    /// its text, and on the right its shortcut and (in "All snippets") its folder.
    fn snippet_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, sn: &Snippet, num: usize, selected: bool, folder: Option<&str>) -> egui::Response {
        let pal = th::pal(ctx);
        let h = if sn.image.is_some() { 52.0 } else { 40.0 } * th::density(ctx);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        ui.add_space(2.0);
        let id = egui::Id::unique(("snippet-row", sn.id));
        let hv = anim(ctx, id.with("hover"), resp.hovered(), 0.12);
        let sel = anim(ctx, id.with("sel"), selected, 0.12);
        let painter = ui.painter_at(rect.expand(8.0));
        let r = rect.shrink2(vec2(4.0, 0.0)).translate(vec2(0.0, -hv));
        if hv > 0.0 && sel < 1.0 {
            th::glow(&painter, r, 10, alpha(pal.primary, (40.0 * hv * pal.glow) as u8), 12, 0, [0, 0]);
            painter.rect_filled(r, CornerRadius::same(10), alpha(pal.bg2, (255.0 * hv) as u8));
        }
        if sel > 0.0 {
            for fill in th::selected_row_fills(&pal, sel, false) {
                painter.rect_filled(r, CornerRadius::same(10), fill);
            }
            painter.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, alpha(pal.primary, (70.0 * sel) as u8)), egui::StrokeKind::Inside);
            let bar = egui::Rect::from_center_size(pos2(r.left() + 1.5, r.center().y), vec2(3.0, 20.0 * sel));
            th::glow(&painter, bar, 2, alpha(pal.primary, (70.0 * sel * pal.glow) as u8), 18, 1, [0, 0]);
            painter.rect_filled(bar, CornerRadius::same(2), pal.primary);
        }
        if num <= 9 {
            th::paint_hint_in(ui, rect.shrink2(vec2(4.0, 6.0)), &th::sc("⌘", &num.to_string()));
        }
        let cy = r.center().y;
        let mut x = r.left() + 10.0;
        painter.text(pos2(x + 9.0, cy), Align2::CENTER_CENTER, format!("{num}"), FontId::monospace(11.0), pal.weak);
        x += 22.0;
        if sn.image.is_some() {
            let thumb = egui::Rect::from_min_size(pos2(x, r.top() + 6.0), vec2(56.0, h - 12.0));
            if let Some(tex) = self.texture_for(ctx, sn.id) {
                let sz = tex.size_vec2();
                let s = (thumb.width() / sz.x).min(thumb.height() / sz.y);
                let ir = egui::Rect::from_center_size(thumb.center(), sz * s);
                painter.image(tex.id(), ir, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            } else {
                painter.rect_filled(thumb, CornerRadius::same(6), pal.bg0);
            }
            x += 66.0;
        } else {
            th::kind_badge(&painter, pos2(x + 12.0, cy), if sn.lang.is_some() { Icon::Code } else { Icon::Snippet }, pal.primary);
            x += 34.0;
        }
        // Right side: shortcut keycap, folder name.
        let mut rx = r.right() - 10.0;
        if !sn.hotkey.is_empty() {
            let g = painter.layout_no_wrap(crate::platform::pretty_hotkey(&sn.hotkey), FontId::monospace(11.0), pal.primary);
            let kr = egui::Rect::from_min_size(pos2(rx - g.size().x - 10.0, cy - 9.0), vec2(g.size().x + 10.0, 18.0));
            painter.rect_stroke(kr, CornerRadius::same(5), Stroke::new(1.0, alpha(pal.primary, 110)), egui::StrokeKind::Inside);
            painter.galley(kr.center() - g.size() / 2.0, g, pal.primary);
            rx = kr.left() - 8.0;
        }
        if let Some(name) = folder {
            // The folder name gets at most a third of the row.
            let tr = th::text_elided(&painter, pos2(rx, cy), Align2::RIGHT_CENTER, name, FontId::proportional(11.5), pal.weak, (rx - x) / 3.0);
            rx = tr.left() - 10.0;
        }
        if let Some(lang) = sn.lang {
            rx = crate::code::paint_tag(&painter, pos2(rx, cy), lang, &pal) - 8.0;
        }
        // Title and first line are cut with "…" by measured width (#16).
        let title_col = lerp(pal.text, pal.strong, hv.max(sel));
        let title = if sn.title.trim().is_empty() { t("Untitled") } else { sn.title.as_str() };
        let line = sn.content.trim().lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        let tr = th::text_elided(&painter, pos2(x, cy), Align2::LEFT_CENTER, title, FontId::proportional(13.5), title_col, rx - x);
        if sn.image.is_none() && !line.is_empty() && line != title {
            // Then the first line of the text, like a history item with a name.
            th::text_elided(&painter, pos2(tr.right() + 10.0, cy), Align2::LEFT_CENTER, line, FontId::proportional(12.5), pal.weak, rx - tr.right() - 10.0);
        }
        th::accessible(ui, &resp, r, 10, egui::Role::ListBoxOption, title, Some(selected));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        // Resting the pointer on a row shows its description here too.
        if sn.description.trim().is_empty() { resp } else { resp.on_hover_text(sn.description.trim()) }
    }
}

/// A folder in the left list: icon, name, how many snippets, and its shortcut if it has one.
fn folder_item(ui: &mut egui::Ui, on: bool, icon: Icon, name: &str, count: usize, hotkey: &str, enabled: bool) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0 * th::density(ui.ctx())), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.10);
    let p = ui.painter();
    if on {
        p.rect_filled(rect, CornerRadius::same(9), alpha(pal.primary, th::SELECTED_TINT));
        let bar = egui::Rect::from_center_size(pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, 18.0));
        th::glow(p, bar, 2, alpha(pal.primary, (70.0 * pal.glow) as u8), 18, 1, [0, 0]);
        p.rect_filled(bar, CornerRadius::same(2), pal.primary);
    } else if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(9), if pal.dark { Color32::from_white_alpha((10.0 * h) as u8) } else { alpha(pal.primary, (14.0 * h) as u8) });
    }
    let dim = if enabled { 1.0 } else { 0.5 };
    crate::icons::paint_at(p, icon, pos2(rect.left() + 18.0, rect.center().y), 14.0, if on { pal.primary } else { pal.weak.gamma_multiply(dim) });
    // Right: shortcut (if any), else the count.
    let mut rx = rect.right() - 8.0;
    let right_text = if hotkey.is_empty() { count.to_string() } else { crate::platform::pretty_hotkey(hotkey) };
    let rc = if hotkey.is_empty() { pal.weak } else { pal.primary };
    let tr = p.text(pos2(rx, rect.center().y), Align2::RIGHT_CENTER, right_text, FontId::monospace(11.0), rc);
    rx = tr.left() - 6.0;
    let col = if on { pal.strong } else { lerp(pal.text, pal.strong, h).gamma_multiply(dim) };
    th::text_elided(p, pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.5), col, rx - rect.left() - 34.0);
    th::accessible(ui, &resp, rect, 9, egui::Role::ListItem, name, Some(on));
    ui.add_space(2.0);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Put `placeholder` into `text` at character `at` (the end when `at` is past it). Returns the
/// character index just after it, where the cursor goes.
fn insert_placeholder(text: &mut String, at: usize, placeholder: &str) -> usize {
    let at = at.min(text.chars().count());
    let byte = text.char_indices().nth(at).map(|(b, _)| b).unwrap_or(text.len());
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
