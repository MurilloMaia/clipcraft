//! First-launch welcome (language, and bringing settings / snippets over from Clipy),
//! and "Restore factory settings" with three levels and an optional backup first.

use crate::app::{HotAction, RecKey, ShelfApp};
use crate::i18n::{self, Language, t, tf};
use crate::importer::{self, ClipyPrefs};
use crate::store::{self, SensitiveAction, Settings};
use crate::theme as th;
use eframe::egui::{self, RichText};

pub struct Welcome {
    /// Clipy's settings, when its settings file was found (macOS only).
    clipy: Option<ClipyPrefs>,
    /// The shortcut box is showing (after "Change", or when there is no shortcut yet).
    changing_shortcut: bool,
    /// Off until the person ticks it: Enter starts ClipCraft, and must not quietly bring
    /// over Clipy's settings (such as a 20-character title length).
    import_settings: bool,
    /// The result of the last snippets import: Ok(summary) or Err(what went wrong).
    message: Option<Result<String, String>>,
}

impl Welcome {
    fn new(clipy: Option<ClipyPrefs>) -> Self {
        Welcome { clipy, changing_shortcut: false, import_settings: false, message: None }
    }

    /// Clipy's settings to offer: only on a Mac, and only when its settings file was found.
    fn clipy_to_offer(&self, mac: bool) -> Option<&ClipyPrefs> {
        self.clipy.as_ref().filter(|_| mac)
    }

    /// Apply Clipy's settings if the person asked for them. Returns whether it did.
    fn apply_choice(&self, st: &mut Settings) -> bool {
        match &self.clipy {
            Some(c) if self.import_settings => {
                c.apply(st);
                true
            }
            _ => false,
        }
    }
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
        self.welcome = Some(Welcome::new(clipy));
    }

    pub(crate) fn welcome_ui(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.welcome.take() else { return };
        let pal = th::pal(ctx);
        let mut done = false;
        let (lang, hotkey, privacy, updates) = {
            let s = self.store.lock().unwrap();
            (s.settings.language, s.settings.hotkey_history.clone(), privacy_line(&s.settings), updates_line(&s.settings))
        };
        let mac = cfg!(target_os = "macos");
        crate::theme::dialog(ctx, egui::Id::unique("welcome")).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                th::gradient_rrect(ui.painter(), r, 8.0, pal.primary, pal.secret);
                ui.label(RichText::new(t("Welcome to ClipCraft")).size(20.0).strong().color(pal.strong));
            });
            ui.label(RichText::new(t("Your clipboard history, snippets and secrets — on Mac, Windows and Linux.")).color(pal.weak));
            ui.add_space(8.0);

            // Language.
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(t("Language")).strong());
                for l in Language::CHOICES {
                    if th::chip(ui, lang == l, l.label(), None, pal.primary).clicked() {
                        let mut s = self.store.lock().unwrap();
                        s.settings.language = l;
                        s.touch();
                        i18n::set_language(l);
                    }
                }
            });
            ui.add_space(4.0);
            ui.separator();

            // The steps scroll if the window is short (or Clipy's list is open).
            let room = (ctx.content_rect().height() - 190.0).max(160.0);
            egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).show(ui, |ui| {
                let mut n = 0;
                // 1. The shortcut, with a way to change it.
                n += 1;
                step(ui, n, t("Copy as you always do"), |ui| {
                    if hotkey.is_empty() {
                        ui.add(
                            egui::Label::new(RichText::new(t("Then open ClipCraft to get it back. Set a shortcut to open it from any app:")).color(pal.weak))
                                .wrap(),
                        );
                        w.changing_shortcut = true;
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(t("Then press")).color(pal.weak));
                            crate::views::shortcut_keycaps(ui, &hotkey);
                            ui.label(RichText::new(t("in any app to get it back.")).color(pal.weak));
                            if !w.changing_shortcut && ui.link(t("Change")).clicked() {
                                w.changing_shortcut = true;
                            }
                        });
                    }
                    if w.changing_shortcut {
                        let mut value = hotkey.clone();
                        if self.record_field(ui, RecKey::Action(HotAction::History), &mut value, 200.0) {
                            {
                                let mut s = self.store.lock().unwrap();
                                s.settings.hotkey_history = value;
                                s.touch();
                            }
                            self.apply_hotkeys();
                        }
                    }
                    // Same as Settings → Shortcuts: a shortcut that is taken or that the system
                    // refused is said here, not only later in Settings.
                    if let Some(e) = &self.hotkey_error {
                        ui.add(egui::Label::new(RichText::new(e).size(12.0).color(pal.danger)).wrap());
                    }
                });
                // 2. The paste permission (macOS only).
                if mac {
                    n += 1;
                    step(ui, n, t("Let ClipCraft paste for you"), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(t("macOS asks for this once. Without it, choosing an item only copies it, and you press ⌘V yourself.")).color(pal.weak),
                            )
                            .wrap(),
                        );
                        crate::views::paste_permission_row(ui);
                    });
                }
                // 3. Privacy.
                n += 1;
                step(ui, n, t("Private by default"), |ui| {
                    ui.add(egui::Label::new(RichText::new(&privacy).color(pal.weak)).wrap());
                    ui.add(egui::Label::new(RichText::new(updates).color(pal.weak)).wrap());
                });

                // Clipy: only on a Mac, and only when Clipy's settings file was found.
                if let Some(c) = w.clipy_to_offer(mac).cloned() {
                    ui.add_space(8.0);
                    crate::views::fold_section(ui, "welcome-clipy", "Bring my Clipy settings over", None, false, |ui| self.clipy_block(ui, &mut w, &c));
                }
            });
            ui.add_space(10.0);
            // Enter and Esc belong to the shortcut box while it is recording.
            let keys_free = self.recording.is_none();
            ui.horizontal(|ui| {
                if crate::theme::Hint::hint(th::primary_button(ui, t("Start using ClipCraft")), "", "⏎").clicked()
                    || (keys_free && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.any()))
                {
                    done = true;
                }
                if crate::theme::Hint::hint(th::ghost_button(ui, t("Skip"), false), "", "esc").clicked()
                    || (keys_free && ui.input(|i| i.key_pressed(egui::Key::Escape)))
                {
                    w.import_settings = false;
                    done = true;
                }
            });
        });
        if done {
            self.recording = None;
            let imported = {
                let mut s = self.store.lock().unwrap();
                let imported = w.apply_choice(&mut s.settings);
                if imported {
                    s.trim();
                    s.touch();
                }
                imported
            };
            if imported {
                self.toast(ctx, t("Settings brought over from Clipy"));
            }
            let mut s = self.store.lock().unwrap();
            s.first_run = false;
            s.touch();
        } else {
            self.welcome = Some(w);
        }
    }

    /// Inside "Bring my Clipy settings over": its settings (unticked until the person ticks
    /// them), importing its exported snippets, and why its history can't come along.
    fn clipy_block(&mut self, ui: &mut egui::Ui, w: &mut Welcome, c: &ClipyPrefs) {
        let pal = th::pal(ui.ctx());
        let found = c.describe();
        if found.is_empty() {
            ui.label(RichText::new(t("Clipy's settings file was found, but none of its settings matched ours.")).color(pal.weak));
        } else {
            ui.checkbox(&mut w.import_settings, tf("Use these {} settings from Clipy", &[&found.len()]));
            egui::ScrollArea::vertical().id_salt("clipy-found-scroll").max_height(120.0).show(ui, |ui| {
                egui::Grid::new("clipy-found").num_columns(2).spacing([16.0, 2.0]).show(ui, |ui| {
                    for (what, value) in &found {
                        ui.label(RichText::new(t(what)).size(12.0).color(pal.weak));
                        ui.label(RichText::new(value).size(12.0));
                        ui.end_row();
                    }
                });
            });
        }
        ui.add_space(6.0);
        ui.label(RichText::new(t("Snippets: in Clipy, open Edit Snippets and use Export, then pick that file here.")).size(12.0).color(pal.weak));
        if th::ghost_icon(ui, Some(crate::icons::Icon::Snippet), t("Import snippets file…"), false).clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("Snippets", &["xml", "json"]).pick_file() {
                match importer::read_snippets_file(&path) {
                    Ok(folders) => {
                        let (f, n) = importer::add_folders(&mut self.store.lock().unwrap(), folders);
                        w.message = Some(Ok(importer::added_message(f, n)));
                    }
                    Err(e) => w.message = Some(Err(e)),
                }
            }
        }
        match &w.message {
            Some(Ok(m)) => {
                ui.horizontal(|ui| {
                    crate::icons::show(ui, crate::icons::Icon::Check, 14.0, pal.success);
                    ui.label(RichText::new(m).color(pal.success));
                });
            }
            Some(Err(e)) => {
                // A plain sentence first, then the reason as it was given.
                ui.horizontal_top(|ui| {
                    crate::icons::show(ui, crate::icons::Icon::Warning, 14.0, pal.danger);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(t("Couldn't import that file.")).color(pal.danger));
                        ui.add(egui::Label::new(RichText::new(e).size(12.0).color(pal.danger)).wrap());
                    });
                });
            }
            None => {}
        }
        ui.label(RichText::new(t("Clipy's history can't be brought over: it keeps it in its own database.")).size(12.0).color(pal.weak));
    }

    /// "ClipCraft is still running": shown once, the first time the window is closed while
    /// "keep running" is on. "Got it" hides the window.
    pub(crate) fn close_hint_ui(&mut self, ctx: &egui::Context) {
        if !self.close_hint {
            return;
        }
        let pal = th::pal(ctx);
        let hotkey = self.store.lock().unwrap().settings.hotkey_history.clone();
        let text = close_hint_text(cfg!(target_os = "macos"), self.tray.is_some(), &hotkey);
        let modal_id = egui::Id::unique("close-hint");
        let mut hide = false;
        let mut quit = false;
        let resp = crate::theme::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new(t("ClipCraft is still running")).size(18.0).strong().color(pal.strong));
            ui.add_space(4.0);
            ui.add(egui::Label::new(text).wrap());
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(RichText::new(t("It keeps saving what you copy. To change this, see Settings → General → Window.")).size(12.0).color(pal.weak))
                    .wrap(),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let ok = crate::theme::Hint::hint(th::primary_button(ui, t("Got it")), "", "⏎");
                crate::views::focus_once(ui, modal_id, &ok);
                if ok.clicked() {
                    hide = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if th::ghost_button(ui, t("Quit ClipCraft"), false).clicked() {
                        quit = true;
                    }
                });
            });
        });
        if resp.should_close() {
            hide = true;
        }
        if quit {
            self.close_hint = false;
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if hide {
            self.close_hint = false;
            self.hide_window(ctx);
        }
        if !self.close_hint {
            crate::views::forget_focus(ctx, modal_id);
        }
    }

    pub(crate) fn reset_ui(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.reset_dialog.take() else { return };
        let pal = th::pal(ctx);
        let mut close = false;
        let mut go = false;
        let modal_id = egui::Id::unique("factory-reset");
        let resp = crate::theme::dialog(ctx, modal_id).show(ctx, |ui| {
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
            } else {
                ui.label(RichText::new(t("This can't be undone.")).size(12.0).color(pal.danger));
            }
            ui.add_space(8.0);
            if th::ghost_icon(ui, Some(crate::icons::Icon::File), t("Save a backup first…"), false).clicked() {
                if let Some(path) = rfd::FileDialog::new().set_file_name("clipcraft-backup.json").save_file() {
                    let json = importer::backup_json(&self.store.lock().unwrap());
                    match std::fs::write(&path, json) {
                        Ok(()) => self.toast(ctx, t("Backup saved")),
                        Err(e) => self.toast_error(ctx, t("Couldn't save the backup. Try another folder."), Some(e.to_string())),
                    }
                }
            }
            ui.add_space(8.0);
            // Typing the word is asked only for the level that deletes your own things.
            let word = t("RESET");
            let ok = d.level != ResetLevel::Everything || d.confirm.trim().eq_ignore_ascii_case(word);
            if d.level == ResetLevel::Everything {
                ui.label(tf("Type {} to confirm:", &[&word]));
                ui.add(crate::theme::field(egui::TextEdit::singleline(&mut d.confirm).desired_width(160.0)));
                ui.add_space(8.0);
            }
            // Cancel is the safe default (it has the focus: Enter or Space presses it).
            ui.horizontal(|ui| {
                let cancel = crate::theme::Hint::hint(th::ghost_button(ui, t("Cancel"), false), "", "esc");
                crate::views::focus_once(ui, modal_id, &cancel);
                if cancel.clicked() {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled_ui(ok, |ui| th::ghost_icon(ui, Some(crate::icons::Icon::Trash), t("Restore"), true)).inner.clicked() && ok {
                        go = true;
                    }
                });
            });
        });
        if resp.should_close() {
            close = true;
        }
        if go {
            self.factory_reset(ctx, d.level);
        } else if !close {
            self.reset_dialog = Some(d);
            return;
        }
        crate::views::forget_focus(ctx, modal_id);
    }

    /// Put things back as they were on first install, at the chosen level.
    pub(crate) fn factory_reset(&mut self, ctx: &egui::Context, level: ResetLevel) {
        // Nothing deleted before the reset comes back after it.
        self.undo = None;
        let was_login;
        // Asks the system (Reduce motion), so it is done before taking the store's lock.
        let fresh = Settings::first_install();
        {
            let mut s = self.store.lock().unwrap();
            was_login = s.settings.launch_at_login;
            s.settings = fresh;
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

/// One step of the welcome: a number in a circle, a bold title, then its content.
fn step(ui: &mut egui::Ui, n: usize, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    let pal = th::pal(ui.ctx());
    ui.add_space(6.0);
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
        ui.painter().circle_filled(r.center(), 11.0, th::alpha(pal.primary, 40));
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(12.0), pal.primary);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).strong().color(pal.strong));
            body(ui);
        });
    });
}

/// The welcome's line on privacy, true to the current settings.
fn privacy_line(st: &Settings) -> String {
    if !st.detect_sensitive {
        return t("Spotting passwords and card numbers is off. Switch it on in Settings → Privacy & secrets.").to_string();
    }
    match st.sensitive_action {
        SensitiveAction::Expire => tf("Passwords and card numbers you copy are spotted, hidden, and removed after {} s.", &[&st.sensitive_ttl_secs]),
        SensitiveAction::Ignore => t("Passwords and card numbers you copy are spotted and never saved.").to_string(),
        SensitiveAction::Keep => t("Passwords and card numbers you copy are spotted, hidden, and never written to disk.").to_string(),
    }
}

/// The welcome's line on the update check (#74), true to the setting.
fn updates_line(st: &Settings) -> &'static str {
    if st.check_updates {
        t("ClipCraft checks for updates once a day, sending only its version and your system's name. You can turn this off in Settings → Privacy & secrets.")
    } else {
        t("Automatic update checks are off. You can turn them on in Settings → Privacy & secrets.")
    }
}

/// Where ClipCraft went when its window closed: the menu bar (macOS) or the tray, and the
/// shortcut that opens it from any app.
fn close_hint_text(mac: bool, tray: bool, hotkey: &str) -> String {
    let keys = crate::platform::pretty_hotkey(hotkey);
    match (tray, hotkey.is_empty()) {
        (true, false) if mac => tf("Find it in the menu bar, or press {} in any app.", &[&keys]),
        (true, false) => tf("Find it in the tray, or press {} in any app.", &[&keys]),
        (true, true) if mac => t("Find it in the menu bar.").to_string(),
        (true, true) => t("Find it in the tray.").to_string(),
        (false, false) => tf("Press {} in any app to open it again.", &[&keys]),
        (false, true) => t("Open ClipCraft again to bring the window back.").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #9: Clipy's settings were pre-ticked, so Enter ("Start using ClipCraft") applied them.
    #[test]
    fn clipy_settings_are_not_applied_unless_ticked() {
        let clipy = ClipyPrefs { title_length: Some(20), max_history: Some(3000), ..Default::default() };
        assert!(!clipy.describe().is_empty());
        let mut w = Welcome::new(Some(clipy));
        assert!(!w.import_settings, "the box starts unticked");
        let mut st = Settings::default();
        assert!(!w.apply_choice(&mut st));
        assert_eq!((st.title_length, st.max_history), (Settings::default().title_length, Settings::default().max_history));
        // Ticked on purpose: applied.
        w.import_settings = true;
        assert!(w.apply_choice(&mut st));
        assert_eq!((st.title_length, st.max_history), (20, 3000));
        // No Clipy found: nothing to apply.
        assert!(!Welcome::new(None).apply_choice(&mut st));
    }

    /// #13: the Clipy block shows only on a Mac, and only when Clipy's settings were found.
    #[test]
    fn clipy_is_offered_only_on_a_mac_where_it_was_found() {
        let w = Welcome::new(Some(ClipyPrefs { max_history: Some(3000), ..Default::default() }));
        assert!(w.clipy_to_offer(true).is_some());
        assert!(w.clipy_to_offer(false).is_none(), "never on Windows or Linux");
        assert!(Welcome::new(None).clipy_to_offer(true).is_none(), "not when Clipy wasn't found");
        if !cfg!(target_os = "macos") {
            assert!(importer::clipy_prefs_path().is_none());
        }
    }

    /// #14: the first-close message names the menu bar or the tray, and the real shortcut.
    #[test]
    fn close_message_says_where_clipcraft_is() {
        let hk = "CmdOrCtrl+Shift+V";
        let keys = crate::platform::pretty_hotkey(hk);
        let mac = close_hint_text(true, true, hk);
        let other = close_hint_text(false, true, hk);
        assert!(mac.contains(&keys) && other.contains(&keys));
        assert_ne!(mac, other, "menu bar on macOS, tray elsewhere");
        assert!(close_hint_text(false, false, hk).contains(&keys));
        assert!(!close_hint_text(false, true, "").contains('{'));
        assert_ne!(close_hint_text(false, false, ""), close_hint_text(false, true, ""));
    }

    /// #13: the privacy line follows the settings (the removal time, or that spotting is off).
    #[test]
    fn privacy_line_follows_the_settings() {
        let mut st = Settings { sensitive_ttl_secs: 45, ..Default::default() };
        st.sensitive_action = SensitiveAction::Expire;
        assert!(privacy_line(&st).contains("45"));
        st.sensitive_action = SensitiveAction::Ignore;
        assert!(!privacy_line(&st).contains("45"));
        st.detect_sensitive = false;
        let off = privacy_line(&st);
        st.sensitive_action = SensitiveAction::Expire;
        assert_eq!(privacy_line(&st), off, "spotting off says so, whatever the action");
    }
}
