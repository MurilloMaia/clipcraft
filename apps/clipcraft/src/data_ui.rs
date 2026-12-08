//! Settings → Backup & import (#217): back up now, restore from a backup, and import from other
//! clipboard managers, each with a dialog that says what will happen before anything does.
//!
//! The logic is in `backup.rs` (files, safety backups, restore), `sources.rs` (the formats) and
//! `transfer.rs` (what goes into the store); this file is the screens.

use crate::app::ShelfApp;
use crate::backup::{self, Backup, RestorePlan};
use crate::i18n::{t, tf, tn};
use crate::settings_ui::{group, note};
use crate::sources::{self, ImportSource, Parsed};
use crate::store::{self, Settings, now_secs};
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight};
use crate::transfer::{self, HistoryPlan, Plan};
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui::{self, RichText};

/// A dialog showing what a file will bring, open until the person decides.
pub(crate) enum DataDialog {
    Restore(Box<RestoreState>),
    Import(Box<ImportState>),
}

pub(crate) struct RestoreState {
    name: String,
    backup: Backup,
    plan: RestorePlan,
    with_settings: bool,
    turn_on_shortcuts: bool,
    folder: String,
}

pub(crate) struct ImportState {
    source: &'static dyn ImportSource,
    name: String,
    parsed: Parsed,
    plan: Plan,
    turn_on_shortcuts: bool,
    folder: String,
}

/// "3 items to add (1 pinned)": the history part of a preview, in the future tense.
fn history_lines(h: &HistoryPlan) -> Vec<String> {
    let mut v = Vec::new();
    if h.total == 0 {
        return v;
    }
    v.push(if h.add == 0 {
        t("History: nothing new to add.").to_string()
    } else if h.pinned > 0 {
        tf(
            "History: {} to add, {} of them pinned.",
            &[&tn(h.add, "{} item", "{} items"), &h.pinned],
        )
    } else {
        tf("History: {} to add.", &[&tn(h.add, "{} item", "{} items")])
    });
    if h.already > 0 {
        v.push(tf(
            "{} already in your history: left as they are.",
            &[&h.already],
        ));
    }
    if h.hidden > 0 {
        v.push(tn(
            h.hidden,
            "{} looks like a password or key: it will be kept hidden and temporary.",
            "{} look like passwords or keys: they will be kept hidden and temporary.",
        ));
    }
    if h.looks_secret > 0 {
        v.push(tn(
            h.looks_secret,
            "{} looks like a password or key and your settings say never to keep those: it will be left out.",
            "{} look like passwords or keys and your settings say never to keep those: they will be left out.",
        ));
    }
    if h.ignored > 0 {
        v.push(tf(
            "{} will be left out by your “Don't save” rules, saved secrets or blanks.",
            &[&h.ignored],
        ));
    }
    if h.full > 0 {
        v.push(tf(
            "{} will be left out because the history is full. Nothing is removed to make room.",
            &[&h.full],
        ));
    }
    v
}

/// "Snippets: 3 to add in 1 new folder." and what is skipped.
fn snippet_lines(p: &Plan) -> Vec<String> {
    let s = &p.snippets;
    let mut v = Vec::new();
    if p.snippets_in_file == 0 {
        return v;
    }
    v.push(if s.snippets == 0 {
        t("Snippets: nothing new to add.").to_string()
    } else if s.new_folders > 0 {
        tf(
            "Snippets: {} to add, with {}.",
            &[
                &tn(s.snippets, "{} snippet", "{} snippets"),
                &tn(s.new_folders, "{} new folder", "{} new folders"),
            ],
        )
    } else {
        tf(
            "Snippets: {} to add to folders you already have.",
            &[&tn(s.snippets, "{} snippet", "{} snippets")],
        )
    });
    if s.skipped > 0 {
        v.push(tf("{} already here: left as they are.", &[&s.skipped]));
    }
    if s.file_shortcuts() > 0 {
        v.push(tn(
            s.file_shortcuts(),
            "{} shortcut came with the snippets. It stays off unless you turn it on below.",
            "{} shortcuts came with the snippets. They stay off unless you turn them on below.",
        ));
    }
    v
}

pub(crate) fn line(ui: &mut egui::Ui, text: &str, strong: bool) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(
                    ui.ctx(),
                    Step::Body,
                    if strong {
                        Weight::Medium
                    } else {
                        Weight::Regular
                    },
                ))
                .color(if strong {
                    pal.text_primary
                } else {
                    pal.text_secondary
                }),
        )
        .wrap(),
    );
}

impl ShelfApp {
    /// The section: the three jobs, each with a plain sentence about what it does.
    pub(crate) fn data_section(&mut self, ui: &mut egui::Ui, st: &mut Settings) {
        use crate::icons::Icon;
        let ctx = ui.ctx().clone();
        let pal = th::pal(&ctx);

        group(ui, "Back up");
        note(
            ui,
            "A backup holds your settings, snippets (with their pictures), the text in your history and the names of your secrets. The secrets' values stay in the system keychain and are not in the backup.",
        );
        let dir = {
            let s = self.store.lock_or_recover();
            backup::dir_for(&s, &st.backup_folder)
        };
        let shown = dir
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or_else(|| t("memory only (sample data)").to_string());
        ui.add_space(4.0);
        note(ui, "Backups are saved in:");
        ui.add(
            egui::Label::new(
                RichText::new(shown)
                    .font(th::font_at(&ctx, Step::Mono, Weight::Regular))
                    .color(pal.text_secondary),
            )
            .wrap(),
        );
        let last = if st.last_backup == 0 {
            t("No backup yet.").to_string()
        } else {
            tf("Last backup: {}", &[&store::shown_date(st.last_backup)])
        };
        ui.add_space(2.0);
        line(ui, &last, true);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if w::button_icon(ui, Kind::Primary, Some(Icon::Export), "Back up now").clicked() {
                self.back_up_now(&ctx, st);
            }
            if w::button_icon(ui, Kind::Secondary, Some(Icon::Folder), "Choose folder…").clicked()
                && !crate::snippets_ui::no_file_dialog_in_tests()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                st.backup_folder = p.to_string_lossy().into_owned();
            }
            if !st.backup_folder.is_empty()
                && w::button(ui, Kind::Secondary, "Use the default folder").clicked()
            {
                st.backup_folder.clear();
            }
            if let Some(d) = &dir
                && w::button(ui, Kind::Secondary, "Show folder").clicked()
                && !crate::platform::open_folder(d)
            {
                self.toasts.info(
                    &ctx,
                    t("There is no backup folder yet: make a backup first."),
                );
            }
        });
        note(
            ui,
            "ClipCraft never deletes your backups. A folder that iCloud Drive, Dropbox or Syncthing already syncs works well.",
        );

        group(ui, "Restore");
        note(
            ui,
            "Restoring adds what a backup holds to what you have and removes nothing. Before it changes anything, ClipCraft saves a backup of how things are now, and you see what will happen first.",
        );
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Import),
            "Restore from a backup…",
        )
        .clicked()
        {
            self.pick_restore(&ctx);
        }

        group(ui, "Import from another app");
        note(
            ui,
            "Pick where your things are now. ClipCraft only reads the file, shows what it will add, and adds it without replacing or removing anything. Text that looks like a password or key follows your sensitive-text settings.",
        );
        for src in sources::SOURCES {
            ui.add_space(8.0);
            ui.push_id(src.id(), |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width() - 150.0);
                        line(ui, t(src.name()), true);
                        line(ui, t(src.brings()), false);
                        note(ui, src.how());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if w::button(ui, Kind::Secondary, "Choose file…").clicked() {
                            self.pick_import(&ctx, *src);
                        }
                    });
                })
            });
        }

        group(ui, "Export");
        note(
            ui,
            "Export history… is in Privacy & secrets, and each folder of snippets exports from the Snippets screen.",
        );
        self.storage_section(ui);
    }

    /// "Back up now": save to the folder, and say where.
    fn back_up_now(&mut self, ctx: &egui::Context, st: &mut Settings) {
        let now = now_secs();
        let (dir, text) = {
            let s = self.store.lock_or_recover();
            (
                backup::dir_for(&s, &st.backup_folder),
                crate::importer::backup_json(&s),
            )
        };
        let Some(dir) = dir else {
            self.toasts.error(
                ctx,
                t("Couldn't save the backup."),
                Some(backup::BackupError::NoFolder.to_string()),
            );
            return;
        };
        match backup::save_backup_text(&text, &dir, "clipcraft-backup", now) {
            Ok(path) => {
                st.last_backup = now;
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.toasts.success(ctx, tf("Backup saved: {}", &[&name]));
            }
            Err(e) => self.toasts.error(
                ctx,
                t("Couldn't save the backup. Try another folder."),
                Some(e.to_string()),
            ),
        }
    }

    /// "Restore from a backup…": pick the file, read it, and open the dialog that previews it.
    fn pick_restore(&mut self, ctx: &egui::Context) {
        if self.practising() || self.tours.acting {
            return;
        }
        if crate::snippets_ui::no_file_dialog_in_tests() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter("ClipCraft backup", &["json"])
            .pick_file()
        else {
            return;
        };
        self.open_restore(ctx, &path);
    }

    /// Read the backup at `path` and open its preview (or say why it can't be used).
    pub(crate) fn open_restore(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        match backup::read_backup(path) {
            Ok(b) => {
                let (plan, folder) = {
                    let mut s = self.store.lock_or_recover();
                    let plan = backup::plan_restore(&mut s, &b);
                    let folder = backup::backup_dir(&s)
                        .map(|d| d.display().to_string())
                        .unwrap_or_default();
                    (plan, folder)
                };
                self.dialogs.data = Some(DataDialog::Restore(Box::new(RestoreState {
                    name: file_name(path),
                    // Opt-in: a restore only adds unless the person ticks this.
                    with_settings: false,
                    turn_on_shortcuts: false,
                    folder,
                    backup: b,
                    plan,
                })));
            }
            Err(e) => self.toasts.error(
                ctx,
                t("That doesn't look like a ClipCraft backup. To bring in another app's file, use “Import from another app”."),
                Some(e.to_string()),
            ),
        }
    }

    /// "Choose file…" of a source: read it and open the dialog that previews it.
    fn pick_import(&mut self, ctx: &egui::Context, src: &'static dyn ImportSource) {
        if self.practising() || self.tours.acting {
            return;
        }
        if crate::snippets_ui::no_file_dialog_in_tests() {
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .add_filter(src.name(), src.extensions())
            .pick_file()
        else {
            return;
        };
        self.open_import(ctx, src, &path);
    }

    pub(crate) fn open_import(
        &mut self,
        ctx: &egui::Context,
        src: &'static dyn ImportSource,
        path: &std::path::Path,
    ) {
        match src.parse_file(path, &crate::sources::AppHost) {
            Ok(parsed) => {
                let (plan, folder) = {
                    let mut s = self.store.lock_or_recover();
                    let plan = transfer::preview(&mut s, &parsed);
                    let folder = backup::backup_dir(&s)
                        .map(|d| d.display().to_string())
                        .unwrap_or_default();
                    (plan, folder)
                };
                self.dialogs.data = Some(DataDialog::Import(Box::new(ImportState {
                    source: src,
                    name: file_name(path),
                    turn_on_shortcuts: false,
                    folder,
                    parsed,
                    plan,
                })));
            }
            Err(e) => {
                // A file that is another source's: say which.
                let mut head = vec![0u8; 512];
                let n = std::fs::File::open(path)
                    .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
                    .unwrap_or(0);
                let mut why = e.to_string();
                if let Some(other) = sources::detect(&file_name(path), &head[..n])
                    && other.id() != src.id()
                {
                    why = tf(
                        "{} It looks like a {} file: choose it under {}.",
                        &[&why, &t(other.name()), &t(other.name())],
                    );
                }
                self.toasts
                    .error(ctx, t("Couldn't import that file."), Some(why));
            }
        }
    }

    /// The preview dialog, while one is open. Cancel has the focus; Esc and a click outside
    /// cancel too. Nothing has changed until the confirm button is pressed.
    pub(crate) fn data_dialog(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("data-dialog");
        let Some(mut d) = self.dialogs.data.take() else {
            crate::views::forget_focus(ctx, modal_id);
            return;
        };
        if self.practising() {
            return;
        }
        let (mut cancel, mut confirm) = (false, false);
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(th::tok::DIALOG_W_FORM + 120.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let (ok_text, can_confirm) = match &mut d {
                DataDialog::Restore(r) => {
                    restore_body(ui, r);
                    ("Restore", true)
                }
                DataDialog::Import(i) => {
                    import_body(ui, i);
                    if i.plan.adds_anything() {
                        ("Import", true)
                    } else {
                        ("OK", false)
                    }
                }
            };
            let b = w::dialog_buttons(ui, "Cancel", ok_text, Kind::Primary, None);
            let c = th::Hint::hint(b.cancel, "", "esc");
            crate::views::focus_once(ui, modal_id, &c);
            cancel = c.clicked();
            if b.confirm.clicked() {
                // With nothing to add, the confirm button only closes.
                confirm = can_confirm;
                cancel |= !can_confirm;
            }
        });
        if resp.should_close() {
            cancel = true;
        }
        if cancel {
            crate::views::forget_focus(ctx, modal_id);
            return;
        }
        if !confirm {
            self.dialogs.data = Some(d);
            return;
        }
        crate::views::forget_focus(ctx, modal_id);
        match d {
            DataDialog::Restore(r) => self.do_restore(ctx, *r),
            DataDialog::Import(i) => self.do_import(ctx, *i),
        }
    }

    fn do_restore(&mut self, ctx: &egui::Context, r: RestoreState) {
        let RestoreState {
            backup,
            with_settings,
            turn_on_shortcuts,
            ..
        } = r;
        let result = {
            let mut s = self.store.lock_or_recover();
            backup::restore(&mut s, backup, with_settings, now_secs())
        };
        match result {
            Ok(done) => {
                let mut done = done;
                if turn_on_shortcuts && !done.snippets.offered.is_empty() {
                    done.snippets.turned_on = crate::importer::turn_on_shortcuts(
                        &mut self.store.lock_or_recover(),
                        &done.snippets.offered,
                    );
                }
                self.after_data_change(ctx, done.settings_changed > 0);
                let mut parts = vec![t("Restored.").to_string()];
                parts.push(crate::importer::imported_message(&done.snippets, None));
                let h = transfer::history_message(&done.history);
                if !h.is_empty() {
                    parts.push(h);
                }
                if done.settings_changed > 0 {
                    parts.push(tf("{} settings were replaced.", &[&done.settings_changed]));
                }
                parts.push(tf(
                    "How things were before is saved as {}.",
                    &[&file_name(&done.safety)],
                ));
                self.toasts.success(ctx, parts.join(" "));
            }
            Err(e) => self.toasts.error(
                ctx,
                t("Nothing was restored: a backup of how things are now couldn't be saved first."),
                Some(e.to_string()),
            ),
        }
    }

    fn do_import(&mut self, ctx: &egui::Context, i: ImportState) {
        let ImportState {
            parsed,
            turn_on_shortcuts,
            ..
        } = i;
        let result = {
            let mut s = self.store.lock_or_recover();
            backup::import(&mut s, parsed, now_secs())
        };
        match result {
            Ok((mut done, safety)) => {
                if turn_on_shortcuts && !done.snippets.offered.is_empty() {
                    done.snippets.turned_on = crate::importer::turn_on_shortcuts(
                        &mut self.store.lock_or_recover(),
                        &done.snippets.offered,
                    );
                }
                self.after_data_change(ctx, false);
                let mut parts = vec![crate::importer::imported_message(&done.snippets, None)];
                let h = transfer::history_message(&done.history);
                if !h.is_empty() {
                    parts.push(h);
                }
                parts.push(tf(
                    "How things were before is saved as {}.",
                    &[&file_name(&safety)],
                ));
                self.toasts.success(ctx, parts.join(" "));
            }
            Err(e) => self.toasts.error(
                ctx,
                t("Nothing was imported: a backup of how things are now couldn't be saved first."),
                Some(e.to_string()),
            ),
        }
    }

    /// What follows a restore or an import: save, and apply what the new settings change.
    fn after_data_change(&mut self, ctx: &egui::Context, settings: bool) {
        let _ = crate::save::save_now(&self.store);
        if settings {
            crate::i18n::set_language(self.store.lock_or_recover().settings.language);
            self.window.applied_theme = None;
            self.window.applied_look = None;
        }
        self.apply_hotkeys();
        ctx.request_repaint();
    }
}

impl ShelfApp {
    /// Check pictures only (`CLIPCRAFT_OPEN_DIALOG=restore|import`): the preview of a made-up backup
    /// (from an older version, with a pin and a secret this computer lacks) or of a made-up
    /// Maccy history, as if its file had just been picked.
    pub(crate) fn open_data_demo(&mut self, import: bool) {
        let mut s = self.store.lock_or_recover();
        let folder = backup::backup_dir(&s)
            .map(|d| d.display().to_string())
            .unwrap_or_else(|| "~/Library/Application Support/ClipCraft/backups".into());
        let now = now_secs();
        if import {
            let item = |text: &str, ago: u64, pinned: bool| store::ImportText {
                text: text.into(),
                copied: Some(now - ago),
                copies: 1,
                pinned,
                ..Default::default()
            };
            let parsed = Parsed {
                history: vec![
                    item("git rebase --onto main feature~3 feature", 3_600, false),
                    item("https://example.com/docs/getting-started", 90_000, false),
                    item("ssh deploy@staging.example.com", 400_000, true),
                    item("sk-live-4eC39HqLyjWDarjtT1zdp7dc", 500_000, false),
                    item("meeting notes", 900_000, false),
                ],
                unusable: 2,
                ..Default::default()
            };
            let plan = transfer::preview(&mut s, &parsed);
            self.dialogs.data = Some(DataDialog::Import(Box::new(ImportState {
                source: &sources::Maccy,
                name: "Storage.sqlite".into(),
                parsed,
                plan,
                turn_on_shortcuts: false,
                folder,
            })));
        } else {
            let text = r#"{"app":"ClipCraft","version":"0.8.2",
                "settings":{"max_history":200,"title_length":30,"popup_hover_ms":400},
                "snippets":[{"id":1,"name":"Replies","enabled":true,"snippets":[
                    {"id":1,"title":"Thanks","content":"Thank you!","hotkey":"CmdOrCtrl+Alt+T"},
                    {"id":2,"title":"On my way","content":"On my way, back soon."}]}],
                "history":[{"text":"npm run build","copied":"2026-11-20 09:12","pinned":true},
                    {"text":"order #48213 shipped","copied":"2026-11-21 18:40","pinned":false}],
                "secret_names":["GitHub token"]}"#;
            if let Ok(b) = backup::parse_backup(text) {
                let plan = backup::plan_restore(&mut s, &b);
                self.dialogs.data = Some(DataDialog::Restore(Box::new(RestoreState {
                    name: "clipcraft-backup-2026-11-20-0912.json".into(),
                    with_settings: !plan.settings_changed.is_empty(),
                    turn_on_shortcuts: false,
                    folder,
                    backup: b,
                    plan,
                })));
            }
        }
    }
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn restore_body(ui: &mut egui::Ui, r: &mut RestoreState) {
    th::dialog_title(ui, t("Restore from a backup"));
    line(ui, &r.name, true);
    if let Some(v) = &r.backup.app_version {
        note(ui, &tf("Made by ClipCraft {}.", &[v]));
    }
    ui.add_space(4.0);
    line(ui, t("This is what will happen:"), true);
    for l in snippet_lines(&r.plan.plan) {
        line(ui, &l, false);
    }
    for l in history_lines(&r.plan.plan.history) {
        line(ui, &l, false);
    }
    if r.plan.plan.snippets_in_file == 0 && r.plan.plan.history.total == 0 {
        line(
            ui,
            t("There are no snippets or history in this backup."),
            false,
        );
    }
    if r.plan.has_settings {
        ui.add_space(4.0);
        let n = r.plan.settings_changed.len();
        if n == 0 {
            line(ui, t("Settings: the same as yours."), false);
        } else {
            w::checkbox(
                ui,
                &mut r.with_settings,
                &tf(
                    "Also use the settings from the backup ({} differ from yours)",
                    &[&n],
                ),
                None,
            );
            if r.with_settings {
                egui::ScrollArea::vertical()
                    .id_salt("restore-settings")
                    .max_height(64.0)
                    .show(ui, |ui| {
                        note(ui, &r.plan.settings_changed.join(", "));
                    });
                note(
                    ui,
                    "Your folder for backups, the start-at-login choice, the window's last place and tour progress are never replaced.",
                );
                if r.plan.kept_limit {
                    note(
                        ui,
                        "The history limit and the age limit from the backup would remove items you have, so yours are kept.",
                    );
                }
            }
        }
    }
    if r.plan.plan.snippets.file_shortcuts() > 0 {
        w::checkbox(
            ui,
            &mut r.turn_on_shortcuts,
            "Turn on the snippet shortcuts that can be used",
            None,
        );
    }
    if !r.plan.secrets_missing.is_empty() {
        w::status(
            ui,
            StatusKind::Info,
            &tf(
                "The backup lists secrets this computer doesn't have: {}. Their values are never in a backup, so add them again in Secrets.",
                &[&r.plan.secrets_missing.join(", ")],
            ),
        );
    }
    safety_note(ui, &r.folder);
}

fn import_body(ui: &mut egui::Ui, i: &mut ImportState) {
    th::dialog_title(ui, &tf("Import from {}", &[&t(i.source.name())]));
    line(ui, &i.name, true);
    ui.add_space(4.0);
    if !i.plan.adds_anything() {
        line(
            ui,
            t("Nothing new to add: everything in this file is already here or left out."),
            true,
        );
    } else {
        line(ui, t("This is what will happen:"), true);
    }
    for l in snippet_lines(&i.plan) {
        line(ui, &l, false);
    }
    for l in history_lines(&i.plan.history) {
        line(ui, &l, false);
    }
    if i.plan.unusable > 0 {
        line(
            ui,
            &tf(
                "{} entries in the file can't be used (pictures, files, or too long) and are skipped.",
                &[&i.plan.unusable],
            ),
            false,
        );
    }
    if i.plan.snippets_look_secret > 0 {
        w::status(
            ui,
            StatusKind::Warning,
            &tn(
                i.plan.snippets_look_secret,
                "{} snippet looks like a password or key. Snippets are saved as plain text: keep it in Secrets instead.",
                "{} snippets look like passwords or keys. Snippets are saved as plain text: keep them in Secrets instead.",
            ),
        );
    }
    if i.plan.snippets.file_shortcuts() > 0 {
        w::checkbox(
            ui,
            &mut i.turn_on_shortcuts,
            "Turn on the snippet shortcuts that can be used",
            None,
        );
    }
    safety_note(ui, &i.folder);
}

fn safety_note(ui: &mut egui::Ui, folder: &str) {
    ui.add_space(4.0);
    line(
        ui,
        t("Nothing you have now is removed or replaced by what is added."),
        false,
    );
    if !folder.is_empty() {
        note(
            ui,
            &tf(
                "First, ClipCraft saves a backup of how things are now in {}.",
                &[&folder],
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The history lines say what `transfer::preview` found, in the future tense.
    #[test]
    fn previews_are_in_plain_words() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let h = HistoryPlan {
            total: 6,
            add: 3,
            pinned: 1,
            already: 1,
            hidden: 1,
            ignored: 1,
            ..Default::default()
        };
        let l = history_lines(&h);
        assert_eq!(l[0], "History: 3 items to add, 1 of them pinned.");
        assert_eq!(l[1], "1 already in your history: left as they are.");
        assert!(l[2].contains("kept hidden and temporary"));
        assert!(history_lines(&HistoryPlan::default()).is_empty());
        assert_eq!(
            history_lines(&HistoryPlan {
                total: 2,
                already: 2,
                ..Default::default()
            })[0],
            "History: nothing new to add."
        );
    }
}
