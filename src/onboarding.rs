//! First-launch welcome (language, and bringing settings / snippets over from Clipy),
//! and "Restore factory settings" with three levels and an optional backup first.

use crate::app::ShelfApp;
use crate::i18n::{self, Language, t, tf};
use crate::importer::{self, ClipyPrefs};
use crate::store::{self, Settings};
use crate::theme as th;
use eframe::egui::{self, RichText};

pub struct Welcome {
    clipy: Option<ClipyPrefs>,
    import_settings: bool,
    message: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResetLevel {
    /// Only the settings; history, snippets and secrets stay.
    Settings,
    /// Settings and the history.
    SettingsAndHistory,
    /// Everything, like a fresh install.
    Everything,
}

pub struct ResetDialog {
    pub level: ResetLevel,
    pub confirm: String,
}

impl ShelfApp {
    pub(crate) fn open_welcome(&mut self) {
        let clipy = importer::clipy_prefs_path().and_then(|p| importer::read_clipy_prefs(&p));
        let import_settings = clipy.as_ref().is_some_and(|c| !c.describe().is_empty());
        self.welcome = Some(Welcome { clipy, import_settings, message: None });
    }

    pub(crate) fn welcome_ui(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.welcome.take() else { return };
        let pal = th::pal(ctx);
        let mut done = false;
        let lang = self.store.lock().unwrap().settings.language;
        egui::Modal::new(egui::Id::unique("welcome")).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                th::gradient_rrect(ui.painter(), r, 8.0, pal.primary, pal.secret);
                ui.label(RichText::new(t("Welcome to ClipCraft")).size(20.0).strong().color(pal.strong));
            });
            ui.label(RichText::new(t("Your clipboard history, snippets and secrets — on Mac, Windows and Linux.")).color(pal.weak));
            ui.add_space(10.0);

            // Language.
            ui.label(RichText::new(t("Language")).strong());
            ui.horizontal(|ui| {
                for l in Language::CHOICES {
                    if th::chip(ui, lang == l, l.label(), None, pal.primary).clicked() {
                        let mut s = self.store.lock().unwrap();
                        s.settings.language = l;
                        s.touch();
                        i18n::set_language(l);
                    }
                }
            });
            ui.add_space(10.0);
            ui.separator();

            // Clipy.
            ui.label(RichText::new(t("Coming from Clipy?")).strong());
            match &w.clipy {
                Some(c) => {
                    let found = c.describe();
                    if found.is_empty() {
                        ui.label(RichText::new(t("Clipy's settings file was found, but none of its settings matched ours.")).color(pal.weak));
                    } else {
                        ui.checkbox(&mut w.import_settings, tf("Use these {} settings from Clipy", &[&found.len()]));
                        egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                            egui::Grid::new("clipy-found").num_columns(2).spacing([16.0, 2.0]).show(ui, |ui| {
                                for (what, value) in &found {
                                    ui.label(RichText::new(t(what)).size(12.0).color(pal.weak));
                                    ui.label(RichText::new(value).size(12.0));
                                    ui.end_row();
                                }
                            });
                        });
                    }
                }
                None => {
                    ui.label(RichText::new(t("Clipy's settings weren't found on this computer.")).color(pal.weak));
                }
            }
            ui.add_space(6.0);
            ui.label(RichText::new(t("Snippets: in Clipy, open Edit Snippets and use Export, then pick that file here.")).size(12.0).color(pal.weak));
            if th::ghost_icon(ui, Some(crate::icons::Icon::Snippet), t("Import snippets file…"), false).clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("Snippets", &["xml", "json"]).pick_file() {
                    match importer::read_snippets_file(&path) {
                        Ok(folders) => {
                            let (f, n) = importer::add_folders(&mut self.store.lock().unwrap(), folders);
                            w.message = Some(tf("Added {} folders with {} snippets.", &[&f, &n]));
                        }
                        Err(e) => w.message = Some(e),
                    }
                }
            }
            if let Some(m) = &w.message {
                ui.label(RichText::new(m).color(pal.success));
            }
            ui.label(RichText::new(t("Clipy's history can't be brought over: it keeps it in its own database.")).size(12.0).color(pal.weak));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if crate::theme::Hint::hint(th::primary_button(ui, t("Start using ClipCraft")), "", "⏎").clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.any())
                {
                    done = true;
                }
                if crate::theme::Hint::hint(th::ghost_button(ui, t("Skip"), false), "", "esc").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    w.import_settings = false;
                    done = true;
                }
            });
        });
        if done {
            if w.import_settings {
                if let Some(c) = &w.clipy {
                    let mut s = self.store.lock().unwrap();
                    c.apply(&mut s.settings);
                    s.trim();
                    s.touch();
                }
                self.toast(ctx, t("Settings brought over from Clipy"));
            }
            let mut s = self.store.lock().unwrap();
            s.first_run = false;
            s.touch();
        } else {
            self.welcome = Some(w);
        }
    }

    pub(crate) fn reset_ui(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.reset_dialog.take() else { return };
        let pal = th::pal(ctx);
        let mut close = false;
        let mut go = false;
        let resp = egui::Modal::new(egui::Id::unique("factory-reset")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(t("Restore factory settings")).size(18.0).strong().color(pal.strong));
            ui.add_space(6.0);
            ui.radio_value(&mut d.level, ResetLevel::Settings, t("Only the settings (keep history, snippets and secrets)"));
            ui.radio_value(&mut d.level, ResetLevel::SettingsAndHistory, t("Settings and the history"));
            ui.radio_value(&mut d.level, ResetLevel::Everything, t("Everything, like a fresh install"));
            if d.level == ResetLevel::Everything {
                ui.label(
                    RichText::new(t("Also deletes your snippets, saved pictures, and every secret in the system vault. This can't be undone."))
                        .size(12.0)
                        .color(pal.danger),
                );
            }
            ui.add_space(8.0);
            if th::ghost_icon(ui, Some(crate::icons::Icon::File), t("Save a backup first…"), false).clicked() {
                if let Some(path) = rfd::FileDialog::new().set_file_name("clipcraft-backup.json").save_file() {
                    let json = importer::backup_json(&self.store.lock().unwrap());
                    match std::fs::write(&path, json) {
                        Ok(()) => self.toast(ctx, t("Backup saved")),
                        Err(e) => self.toast(ctx, e.to_string()),
                    }
                }
            }
            ui.add_space(8.0);
            let word = t("RESET");
            ui.label(tf("Type {} to confirm:", &[&word]));
            ui.add(egui::TextEdit::singleline(&mut d.confirm).desired_width(160.0));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ok = d.confirm.trim().eq_ignore_ascii_case(word);
                if ui.add_enabled_ui(ok, |ui| th::ghost_icon(ui, Some(crate::icons::Icon::Trash), t("Restore"), true)).inner.clicked() && ok {
                    go = true;
                }
                if crate::theme::Hint::hint(th::ghost_button(ui, t("Cancel"), false), "", "esc").clicked() {
                    close = true;
                }
            });
        });
        if resp.should_close() {
            close = true;
        }
        if go {
            self.factory_reset(ctx, d.level);
        } else if !close {
            self.reset_dialog = Some(d);
        }
    }

    /// Put things back as they were on first install, at the chosen level.
    pub(crate) fn factory_reset(&mut self, ctx: &egui::Context, level: ResetLevel) {
        let was_login;
        {
            let mut s = self.store.lock().unwrap();
            was_login = s.settings.launch_at_login;
            s.settings = Settings::default();
            if level != ResetLevel::Settings {
                s.clear(false);
            }
            if level == ResetLevel::Everything {
                let ids: Vec<u64> = s.secrets.iter().map(|x| x.id).collect();
                for id in ids {
                    let _ = s.delete_secret(id);
                }
                s.folders = store::starter_folders(&mut s.next_id);
                if let Some(dir) = s.data_dir.clone() {
                    let _ = std::fs::remove_file(dir.join("fingerprint.key"));
                }
                s.fp_key = None;
                s.init_fingerprints();
                s.recent_apps.clear();
                s.first_run = true;
            }
            s.paused = false;
            s.touch();
            s.save();
        }
        if was_login {
            let _ = crate::platform::set_launch_at_login(false);
        }
        i18n::set_language(Language::System);
        self.applied_theme = None;
        self.applied_accent = None;
        self.apply_hotkeys();
        self.settings_section = crate::settings_ui::Section::General;
        self.toast(ctx, t("Factory settings restored"));
        if level == ResetLevel::Everything {
            self.open_welcome();
        }
    }
}
