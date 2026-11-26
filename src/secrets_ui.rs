//! The Secrets tab and the "Save to Secrets" dialog.

use crate::theme::Named as _;
use crate::app::{How, Pick, SECRET, ShelfApp};
use crate::store;
use crate::theme::Hint;
use crate::views::{section_header, short_dur};
use eframe::egui::{self, Align, CornerRadius, Layout, Margin, Panel, RichText};

pub struct SecretDraft {
    pub name: String,
    pub value: String,
    /// History item the value came from (removed from the history once saved).
    pub from_clip: Option<u64>,
    pub show: bool,
    /// Saving failed: a plain sentence in the reader's language, and the system's own words
    /// as the detail (#54).
    pub error: Option<(String, String)>,
    pub focus: bool,
    /// "Change value…" (#61): the secret whose value is replaced. The name is fixed and the
    /// value field starts empty.
    pub change: Option<u64>,
    /// "Change value…" asked "Replace the saved value?" and waits for the answer.
    pub confirm: bool,
}

/// The Secrets search box ("Find by name").
pub(crate) fn secret_search_id() -> egui::Id {
    egui::Id::unique("secret-search")
}

impl ShelfApp {
    pub(crate) fn open_secret_dialog(&mut self, from_clip: Option<u64>, name: &str, value: &str) {
        self.secret_dialog = Some(SecretDraft {
            name: name.to_string(),
            value: value.to_string(),
            from_clip,
            show: false,
            error: None,
            focus: true,
            change: None,
            confirm: false,
        });
    }

    /// "Change value…" on a secret: the same kind of dialog as "Save to Secrets", with the name
    /// fixed and an empty, hidden value field.
    pub(crate) fn open_change_value(&mut self, id: u64, name: &str) {
        self.revealed_secret = None;
        self.secret_dialog = Some(SecretDraft {
            name: name.to_string(),
            value: String::new(),
            from_clip: None,
            show: false,
            error: None,
            focus: true,
            change: Some(id),
            confirm: false,
        });
    }

    /// The "Change value…" dialog. Saving asks once more before the old value is overwritten,
    /// with Cancel as the safe default; a vault error shows as an error toast and the dialog
    /// stays open so nothing typed is lost.
    fn change_value_ui(&mut self, ctx: &egui::Context, mut d: SecretDraft, id: u64) {
        let mut keep_open = true;
        let mut write = false;
        let place = self.store.lock().unwrap().vault.place();
        let modal_id = egui::Id::unique("secret-change-dialog");
        let resp = crate::theme::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.horizontal(|ui| {
                crate::icons::show(ui, crate::icons::Icon::Lock, 20.0, SECRET);
                ui.heading(crate::i18n::tf("Change the value of “{}”", &[&d.name]));
            });
            ui.add_space(4.0);
            if d.confirm {
                ui.label(crate::i18n::tf("Replace the value saved in {}?", &[&crate::i18n::t(place)]));
                ui.label(
                    RichText::new(crate::i18n::t("The old value can't be brought back. The name, the pin and the history entry stay as they are."))
                        .size(12.0)
                        .color(ui.visuals().weak_text_color()),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    // Cancel is the safe default (it has the focus: Enter or Space presses it).
                    let cancel = crate::theme::ghost_button(ui, "Cancel", false).hint("", "esc");
                    crate::views::focus_once(ui, modal_id, &cancel);
                    if cancel.clicked() {
                        d.confirm = false;
                        crate::views::forget_focus(ui.ctx(), modal_id);
                    }
                    if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Pencil), "Replace value", true).clicked() {
                        write = true;
                    }
                });
                return;
            }
            ui.label(
                RichText::new(crate::i18n::tf("The new value replaces the old one in {}. The name and everything else stay.", &[&crate::i18n::t(place)]))
                    .size(12.0)
                    .color(ui.visuals().weak_text_color()),
            );
            ui.add_space(8.0);
            ui.label(crate::i18n::t("New value"));
            let value_r = ui
                .horizontal(|ui| {
                    let r = ui.add(crate::theme::field(egui::TextEdit::singleline(&mut d.value).password(!d.show).desired_width(ui.available_width() - 70.0)));
                    if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Eye), if d.show { crate::i18n::t("Hide") } else { crate::i18n::t("Show") }, false).clicked() {
                        d.show = !d.show;
                    }
                    r
                })
                .inner;
            if d.focus {
                value_r.request_focus();
                d.focus = false;
            }
            let enter_in_field = value_r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if crate::theme::ghost_button(ui, "Cancel", false).hint("", "esc").clicked() {
                    keep_open = false;
                }
                let can = !d.value.is_empty();
                if ui.add_enabled_ui(can, |ui| crate::theme::primary_button(ui, "Save new value")).inner.hint("", "⏎").clicked() && can
                    || (can && enter_in_field)
                {
                    d.confirm = true;
                    d.show = false;
                }
            });
        });
        if resp.should_close() {
            // Esc on the question goes back to the field; otherwise it closes the dialog.
            if d.confirm && !write {
                d.confirm = false;
            } else {
                keep_open = false;
            }
            crate::views::forget_focus(ctx, modal_id);
        }
        if write {
            crate::views::forget_focus(ctx, modal_id);
            let res = self.store.lock().unwrap().change_secret_value(id, &d.value);
            match res {
                Ok(()) => {
                    self.revealed_secret = None;
                    self.toast(ctx, crate::i18n::tf("Changed the value of “{}”", &[&d.name]));
                    keep_open = false;
                }
                Err(e) => {
                    self.toast_error(ctx, crate::i18n::t("Couldn't save the new value in the system vault."), Some(e));
                    d.confirm = false;
                }
            }
        }
        if keep_open {
            self.secret_dialog = Some(d);
        }
    }

    pub(crate) fn secret_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.secret_dialog.take() else { return };
        if let Some(id) = d.change {
            return self.change_value_ui(ctx, d, id);
        }
        let mut keep_open = true;
        let mut saved: Option<u64> = None;
        let place = self.store.lock().unwrap().vault.place();
        let resp = crate::theme::dialog(ctx, egui::Id::unique("secret-dialog")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.horizontal(|ui| {
                crate::icons::show(ui, crate::icons::Icon::Lock, 20.0, SECRET);
                ui.heading(crate::i18n::t("Save to Secrets"));
            });
            ui.label(
                RichText::new(crate::i18n::tf("Kept in {} under a name you choose. It stays until you delete it.", &[&place]))
                    .size(12.0)
                    .color(ui.visuals().weak_text_color()),
            );
            ui.add_space(8.0);
            ui.label(crate::i18n::t("Name"));
            let r = ui.add(
                crate::theme::field(egui::TextEdit::singleline(&mut d.name))
                    .hint_text(crate::i18n::t("e.g. Bank card, Wi-Fi at home, GitHub token"))
                    .desired_width(f32::INFINITY),
            );
            if d.focus {
                r.request_focus();
                d.focus = false;
            }
            ui.add_space(4.0);
            ui.label(crate::i18n::t("Secret"));
            let value_r = ui.horizontal(|ui| {
                let value_r = ui.add(
                    crate::theme::field(egui::TextEdit::singleline(&mut d.value))
                        .password(!d.show)
                        .desired_width(ui.available_width() - 70.0),
                );
                if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Eye), if d.show { crate::i18n::t("Hide") } else { crate::i18n::t("Show") }, false).clicked() {
                    d.show = !d.show;
                }
                value_r
            })
            .inner;
            // Enter saves only from the two fields (a single-line field gives up the focus on
            // Enter). On a button, Enter presses that button, so it never saves by surprise.
            let enter_in_field = (r.lost_focus() || value_r.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if let Some((plain, detail)) = &d.error {
                ui.colored_label(crate::theme::pal(ui.ctx()).temp, plain);
                ui.label(RichText::new(detail).size(11.5).color(ui.visuals().weak_text_color()));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if crate::theme::ghost_button(ui, "Cancel", false).hint("", "esc").clicked() {
                    keep_open = false;
                }
                let can = !d.value.is_empty() && !d.name.trim().is_empty();
                if ui
                    .add_enabled_ui(can, |ui| crate::theme::primary_button(ui, "Save"))
                    .inner
                    .hint("", "⏎")
                    .clicked()
                    && can
                    || (can && enter_in_field)
                {
                    let res = self.store.lock().unwrap().add_secret(&d.name, &d.value);
                    match res {
                        Ok(id) => saved = Some(id),
                        Err(e) => d.error = Some((crate::i18n::t("Couldn't save the secret in the system vault.").to_string(), e)),
                    }
                }
            });
        });
        if resp.should_close() {
            keep_open = false;
        }
        if let Some(id) = saved {
            {
                // The value now lives in the vault; the history keeps only the name, with a padlock.
                let mut st = self.store.lock().unwrap();
                // add_secret already replaced matching plain copies; if the value was edited,
                // the item it came from still becomes the secret's entry.
                if let Some(cid) = d.from_clip {
                    if st.clips.iter().any(|c| c.id == cid && c.text().is_some()) {
                        let others: Vec<u64> = st.clips.iter().filter(|c| c.secret_id() == Some(id)).map(|c| c.id).collect();
                        for o in others {
                            st.remove(o);
                        }
                        st.convert_to_secret_ref(cid, id);
                    }
                }
            }
            self.sel_secret = Some(id);
            self.revealed_secret = None;
            self.toast(ctx, crate::i18n::tf("Saved “{}” to Secrets", &[&d.name.trim()]));
            keep_open = false;
        }
        if keep_open {
            self.secret_dialog = Some(d);
        }
    }

    pub(crate) fn secrets_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let keys = self.list_keys(ctx);
        let (secrets, place, ttl, wipe, auto_paste) = {
            let s = self.store.lock().unwrap();
            (s.secrets.clone(), s.vault.place(), s.settings.sensitive_ttl_secs as u64, s.settings.clear_clipboard_on_expire, s.settings.auto_paste)
        };
        if self.sel_secret.is_none_or(|id| !secrets.iter().any(|x| x.id == id)) {
            self.sel_secret = secrets.first().map(|x| x.id);
        }
        // Check pictures only: CLIPCRAFT_CHANGE_SECRET=1 opens "Change value…" on the selected
        // secret, =confirm opens it at the "Replace the saved value?" question.
        if self.screenshot.is_some() && !ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("change-secret-hook")).unwrap_or(false)) {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("change-secret-hook"), true));
            if let (Ok(v), Some(x)) = (std::env::var("CLIPCRAFT_CHANGE_SECRET"), self.sel_secret.and_then(|id| secrets.iter().find(|x| x.id == id))) {
                self.open_change_value(x.id, &x.name);
                if let Some(d) = self.secret_dialog.as_mut() {
                    d.value = "new value".into();
                    d.confirm = v == "confirm";
                }
            }
        }
        // Keyboard: ↑ ↓ move, Enter uses it (pastes if that's on), ⌘/Ctrl+Enter copies.
        let q = self.secret_search.trim().to_lowercase();
        let ids: Vec<u64> = secrets.iter().filter(|x| q.is_empty() || x.name.to_lowercase().contains(&q)).map(|x| x.id).collect();
        if keys.up || keys.down {
            self.sel_secret = crate::app::step(&ids, self.sel_secret, if keys.up { -1 } else { 1 });
            self.revealed_secret = None;
            self.scroll_to_sel = true;
        }
        if let Some(n) = keys.quick {
            if let Some(id) = ids.get(n) {
                self.sel_secret = Some(*id);
                self.pick(ctx, Pick::Secret(*id), How::Use);
            }
        }
        if keys.enter || keys.copy_only {
            if let Some(id) = self.sel_secret {
                self.pick(ctx, Pick::Secret(id), if keys.enter { How::Use } else { How::CopyOnly });
            }
        }
        // ⌘N new, ⌘I show / hide, ⌘P pin in history, ⌘⌫ delete (press twice to confirm).
        if keys.new {
            self.open_secret_dialog(None, "", "");
        }
        if let Some(id) = self.sel_secret {
            if keys.show {
                self.toggle_secret_shown(ctx, id);
            }
            if keys.pin {
                let mut s = self.store.lock().unwrap();
                let pinned = s.secret_pinned(id);
                s.set_secret_pinned(id, !pinned);
            }
            if keys.delete {
                if self.confirm_delete_secret == Some(id) {
                    let res = self.store.lock().unwrap().delete_secret(id);
                    match res {
                        Ok(()) => self.toast(ctx, crate::i18n::t("Secret deleted")),
                        Err(e) => self.toast_error(ctx, crate::i18n::t("Couldn't delete the secret from the system vault."), Some(e)),
                    }
                    self.confirm_delete_secret = None;
                    self.revealed_secret = None;
                } else {
                    self.confirm_delete_secret = Some(id);
                }
            }
        }

        Panel::left("secret-list")
            .resizable(false)
            .exact_size(260.0)
            .frame(egui::Frame::new().fill(crate::theme::panel_fill_ctx(ui.ctx())).inner_margin(Margin::same(12)))
            .show(ui, |ui| {
                section_header(ui, "SECRETS", crate::theme::pal(ui.ctx()).weak, Some(secrets.len()));
                ui.add_space(2.0);
                // "+ New …" then the search, as above the Snippets list (#36).
                ui.horizontal(|ui| {
                    if crate::theme::Hint::hint(crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Plus), "New secret", false), "⌘", "N").clicked() {
                        self.open_secret_dialog(None, "", "");
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.secret_search)
                            .id(secret_search_id())
                            .hint_text(crate::i18n::t("Find by name"))
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(8, 6))
                            .min_size(egui::vec2(0.0, 32.0))
                            .align(egui::Align2::LEFT_CENTER),
                    );
                });
                ui.add_space(6.0);
                let q = self.secret_search.trim().to_lowercase();
                egui::ScrollArea::vertical().id_salt("secrets").show(ui, |ui| {
                    if secrets.is_empty() {
                        ui.label(
                            RichText::new(crate::i18n::t("No secrets yet. Press New secret, or use “Save to Secrets” on a copied password or card."))
                                .color(ui.visuals().weak_text_color()),
                        );
                    }
                    for x in secrets.iter().filter(|x| q.is_empty() || x.name.to_lowercase().contains(&q)) {
                        let r = crate::theme::nav_item(ui, self.sel_secret == Some(x.id), crate::icons::Icon::Lock, &x.name, SECRET);
                        if self.sel_secret == Some(x.id) && self.scroll_to_sel {
                            crate::shell::reveal_above_strip(ui, r.rect);
                            self.scroll_to_sel = false;
                        }
                        crate::keys::note_row_focus(ctx, &r);
                        if r.clicked() || (r.gained_focus() && self.sel_secret != Some(x.id)) {
                            self.sel_secret = Some(x.id);
                            self.revealed_secret = None;
                        }
                        if r.double_clicked() {
                            self.pick(ctx, Pick::Secret(x.id), How::Use);
                        }
                        // Right-click: "Paste" and "Copy only", as in History (#27).
                        let mut how = None;
                        r.context_menu(|ui| how = crate::app::use_menu(ui));
                        if let Some(how) = how {
                            self.sel_secret = Some(x.id);
                            self.pick(ctx, Pick::Secret(x.id), how);
                        }
                    }
                    // Room at the end while the shortcut strip covers the bottom (spec §5.3).
                    crate::shell::pad_for_strip(ui);
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT).inner_margin(Margin::same(18)))
            .show(ui, |ui| {
                let weak = ui.visuals().weak_text_color();
                let Some(meta) = self.sel_secret.and_then(|id| secrets.iter().find(|x| x.id == id).cloned()) else {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        crate::icons::show(ui, crate::icons::Icon::Lock, 40.0, SECRET);
                        ui.label(RichText::new(crate::i18n::t("Keep passwords, card numbers and keys safe with a name.")).strong());
                        ui.label(RichText::new(crate::i18n::tf("They are stored in {}, not in ClipCraft's files.", &[&place])).color(weak));
                    });
                    return;
                };

                ui.label(RichText::new(crate::i18n::t("Name")).color(weak));
                let mut name = meta.name.clone();
                if ui.add(crate::theme::field(egui::TextEdit::singleline(&mut name)).desired_width(f32::INFINITY)).changed() {
                    let mut s = self.store.lock().unwrap();
                    if let Some(m) = s.secrets.iter_mut().find(|x| x.id == meta.id) {
                        m.name = name;
                    }
                    s.touch();
                }
                ui.add_space(8.0);
                ui.label(RichText::new(crate::i18n::t("Secret")).color(weak));
                let shown = self.revealed_secret.as_ref().filter(|(id, _)| *id == meta.id).map(|(_, v)| v.clone());
                egui::Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let text = shown.clone().unwrap_or_else(|| "••••••••••••".into());
                        ui.add(egui::Label::new(RichText::new(text).monospace().size(14.0)).wrap().selectable(shown.is_some()));
                    });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if let Some(how) = crate::app::use_buttons(ui, auto_paste) {
                        self.pick(ctx, Pick::Secret(meta.id), how);
                    }
                    if crate::theme::Hint::hint(crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Eye), if shown.is_some() { crate::i18n::t("Hide") } else { crate::i18n::t("Show") }, false), "⌘", "I").clicked() {
                        self.toggle_secret_shown(ctx, meta.id);
                    }
                    if shown.is_some() {
                        crate::views::reveal_ring(ui, self.secret_shown_at);
                    }
                    let pinned = self.store.lock().unwrap().secret_pinned(meta.id);
                    if crate::theme::Hint::hint(crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Pin), if pinned { crate::i18n::t("Unpin from history") } else { crate::i18n::t("Pin in history") }, false), "⌘", "P")
                        .on_hover_text(crate::i18n::t("Pinned secrets stay at the top of the history and the menu, by name only"))
                        .clicked()
                    {
                        self.store.lock().unwrap().set_secret_pinned(meta.id, !pinned);
                    }
                    if self.confirm_delete_secret == Some(meta.id) {
                        if crate::theme::Hint::hint(crate::theme::ghost_button(ui, "Delete for good", true), "⌘", "⌫").clicked() {
                            let res = self.store.lock().unwrap().delete_secret(meta.id);
                            match res {
                                Ok(()) => self.toast(ctx, crate::i18n::t("Secret deleted")),
                                Err(e) => self.toast_error(ctx, crate::i18n::t("Couldn't delete the secret from the system vault."), Some(e)),
                            }
                            self.confirm_delete_secret = None;
                            self.revealed_secret = None;
                        }
                        if crate::theme::ghost_button(ui, "Cancel", false).clicked() {
                            self.confirm_delete_secret = None;
                        }
                    } else if crate::theme::Hint::hint(crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Trash), "Delete", true), "⌘", "⌫").clicked() {
                        self.confirm_delete_secret = Some(meta.id);
                    }
                });
                // Change value… (#61): a new value under the same name, pin and history entry.
                if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Pencil), "Change value…", false)
                    .on_hover_text(crate::i18n::t("Save a new value under the same name"))
                    .clicked()
                {
                    self.open_change_value(meta.id, &meta.name);
                }
                ui.add_space(10.0);
                ui.separator();
                egui::Grid::new("secret-info").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.label(RichText::new(crate::i18n::t("Saved on")).color(weak));
                    ui.label(store::shown_date(meta.created));
                    ui.end_row();
                    ui.label(RichText::new(crate::i18n::t("Used")).color(weak));
                    ui.label(if meta.uses == 0 { crate::i18n::t("not yet").to_string() } else { crate::i18n::tf("{} times", &[&meta.uses]) });
                    ui.end_row();
                    ui.label(RichText::new(crate::i18n::t("Stored in")).color(weak));
                    ui.label(place);
                    ui.end_row();
                });
                ui.add_space(6.0);
                let note = if wipe {
                    crate::i18n::tf("When you copy a secret it never enters the history, and it is wiped from the clipboard after {} (set in Settings).", &[&short_dur(ttl)])
                } else {
                    crate::i18n::t("When you copy a secret it never enters the history.").to_string()
                };
                ui.label(RichText::new(note).size(12.0).color(weak));
            });
    }

    /// Detail pane for a secret shown in the history: name only, value on request. It has the
    /// same fixed row as every other History item (#28): the use buttons, Pin, "More ▾" (with
    /// "Open in Secrets") and Delete at the right end, which removes it from the history only.
    /// Show / Hide sits on the value box, like a password field's eye.
    pub(crate) fn secret_preview(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &crate::store::Clip, sid: u64) {
        use crate::theme::Hint;
        let weak = ui.visuals().weak_text_color();
        let (name, place, meta) = {
            let s = self.store.lock().unwrap();
            (
                s.secret_name(sid).unwrap_or("Secret").to_string(),
                s.vault.place(),
                s.secrets.iter().find(|x| x.id == sid).cloned(),
            )
        };
        ui.horizontal(|ui| {
            crate::icons::show(ui, crate::icons::Icon::Lock, 18.0, SECRET);
            ui.label(RichText::new(&name).strong().size(15.0));
            crate::views::badge(ui, "Secret", SECRET);
            if c.pinned {
                crate::views::badge(ui, crate::i18n::tc("item", "Pinned"), crate::app::PIN);
            }
        });
        ui.add_space(6.0);
        let shown = self.revealed_secret.as_ref().filter(|(id, _)| *id == sid).map(|(_, v)| v.clone());
        let auto_paste = self.store.lock().unwrap().settings.auto_paste;
        let mut open = false;
        let press = crate::app::preview_row(ui, auto_paste, c.pinned, "Remove from history", |ui| {
            if ui.add(egui::Button::new(crate::i18n::t("Open in Secrets")).shortcut_text(crate::theme::sc("⌘", "O"))).clicked() {
                open = true;
                ui.close();
            }
        });
        if let Some(how) = press.how {
            self.pick(ctx, Pick::Secret(sid), how);
        }
        if press.pin {
            self.toggle_pin(c.id);
        }
        if open {
            self.tab = crate::app::Tab::Secrets;
            self.sel_secret = Some(sid);
        }
        if press.delete {
            // The secret itself stays saved in Secrets.
            self.delete_from_list(ctx, c.id);
            return;
        }
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    let tip = if shown.is_some() { crate::i18n::t("Hide") } else { crate::i18n::t("Show") };
                    if crate::theme::ghost_icon(ui, Some(crate::icons::Icon::Eye), "", false).hint("⌘", "I").on_hover_text(tip).named(tip).clicked() {
                        self.toggle_secret_shown(ctx, sid);
                    }
                    if shown.is_some() {
                        crate::views::reveal_ring(ui, self.secret_shown_at);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                        let text = shown.clone().unwrap_or_else(|| "••••••••••••".into());
                        ui.add(egui::Label::new(RichText::new(text).monospace().size(13.0)).wrap().selectable(shown.is_some()));
                    });
                });
            });
        ui.add_space(8.0);
        ui.separator();
        egui::Grid::new("secret-details").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            if let Some(m) = &meta {
                crate::app::detail_label(ui, crate::i18n::t("Saved on"), weak);
                ui.add(egui::Label::new(store::shown_date(m.created)).wrap());
                ui.end_row();
                crate::app::detail_label(ui, crate::i18n::t("Used"), weak);
                ui.add(egui::Label::new(if m.uses == 0 { crate::i18n::t("not yet").to_string() } else { crate::i18n::tf("{} times", &[&m.uses]) }).wrap());
                ui.end_row();
            }
            crate::app::detail_label(ui, crate::i18n::t("Stored in"), weak);
            // Wrapped, so a long vault name never widens the 300-point narrow panel.
            ui.add(egui::Label::new(place).wrap());
            ui.end_row();
        });
    }
}
