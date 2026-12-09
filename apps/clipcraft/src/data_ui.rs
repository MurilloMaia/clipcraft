//! Settings → Backup & data (#217): back up now, restore from a backup, and import from other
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
use crate::tour_ui::TourAnchor as _;
use crate::transfer::{self, HistoryPlan, Plan};
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui::{self, RichText};

/// A dialog showing what a file will bring, open until the person decides.
pub(crate) enum DataDialog {
    Restore(Box<RestoreState>),
    Import(Box<ImportState>),
    /// Clipy's settings, to tick and bring over (#342).
    ClipySettings(Box<ClipySettingsState>),
    /// A file nothing here reads: its name.
    NotRecognized(String),
}

pub(crate) struct ClipySettingsState {
    prefs: crate::importer::ClipyPrefs,
    /// Off until the person ticks it.
    tick: bool,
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
    /// Other sources that could read the same file ("Read it as…").
    also: Vec<&'static dyn ImportSource>,
    path: std::path::PathBuf,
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
    if s.kept_now > 0 {
        v.push(tn(
            s.kept_now,
            "{} folder you already have will be kept away from AI tools, as it is in the file.",
            "{} folders you already have will be kept away from AI tools, as they are in the file.",
        ));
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
            if w::button_icon(ui, Kind::Primary, Some(Icon::Export), "Back up now")
                .tour_anchor(crate::tour_ui::Anchor::SettingsRow(
                    crate::tours::SettingKey::BackUpNow,
                ))
                .clicked()
            {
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
            "ClipCraft never deletes the backups you make yourself, or the ones it makes before a restore. Only the automatic backups below are removed, oldest first, when there are more than you chose to keep. A folder that iCloud Drive, Dropbox or Syncthing already syncs works well.",
        );

        self.auto_backup_section(ui, st, &ctx);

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
        .tour_anchor(crate::tour_ui::Anchor::SettingsRow(
            crate::tours::SettingKey::RestoreBackup,
        ))
        .clicked()
        {
            self.pick_restore(&ctx);
        }

        group(ui, "Import from another app");
        note(
            ui,
            "Pick a file from another clipboard manager, or a plain file. ClipCraft sees what kind it is, only reads it, shows what it will add, and adds it without replacing or removing anything. Text that looks like a password or key follows your sensitive-text settings.",
        );
        let names = sources::SOURCES
            .iter()
            .map(|s| t(s.name()))
            .collect::<Vec<_>>()
            .join(", ");
        note(ui, &tf("Reads files from: {}.", &[&names]));
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Import),
            "Import from another app…",
        )
        .tour_anchor(crate::tour_ui::Anchor::SettingsRow(
            crate::tours::SettingKey::ImportFromApp,
        ))
        .clicked()
        {
            self.pick_import(&ctx);
        }
        // Clipy keeps its settings in a file of its own, found on a Mac only: nothing to pick.
        if crate::importer::clipy_prefs_path().is_some() {
            ui.add_space(8.0);
            line(ui, t("Clipy's settings"), true);
            note(
                ui,
                "Clipy is on this Mac. You choose which of its settings come over.",
            );
            if w::button(ui, Kind::Secondary, "Bring Clipy's settings over…").clicked() {
                self.open_clipy_settings(&ctx);
            }
        }

        group(ui, "Export");
        self.export_history_button(ui);
        note(
            ui,
            "Each folder of snippets exports from the Snippets screen.",
        );
        self.storage_section(ui);

        group(ui, "Start over");
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Undo),
            "Restore factory settings…",
        )
        .tour_anchor(crate::tour_ui::Anchor::SettingsRow(
            crate::tours::SettingKey::FactoryReset,
        ))
        .clicked()
        {
            self.dialogs.reset = Some(crate::onboarding::ResetDialog {
                level: crate::onboarding::ResetLevel::Settings,
                confirm: String::new(),
            });
        }
        note(ui, "Choose how much to reset; you can save a backup first.");
        // Only while history.db couldn't be read or is from a newer ClipCraft (#137).
        if self.store.lock_or_recover().history_can_be_set_aside() {
            group(ui, "History file");
            note(
                ui,
                "The saved history can't be used, so new copies aren't saved. Set it aside to start a new one: the old file is kept and renamed, and nothing is deleted.",
            );
            if w::button_icon(
                ui,
                Kind::Secondary,
                Some(Icon::History),
                "Set the old history aside and start fresh…",
            )
            .clicked()
            {
                self.ask_set_history_aside();
            }
        }
    }

    /// "Export history…": pick a file and write the history to it as JSON. Never while
    /// practising (the page is read-only then, too).
    fn export_history_button(&mut self, ui: &mut egui::Ui) {
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(crate::icons::Icon::Export),
            "Export history…",
        )
        .tour_anchor(crate::tour_ui::Anchor::SettingsRow(
            crate::tours::SettingKey::ExportHistory,
        ))
        .clicked()
            && !self.practising()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("history.json")
                .save_file()
        {
            let done = crate::settings_ui::export_history(&self.store, &path);
            self.history_exported(ui.ctx(), done);
        }
    }

    /// Automatic backups (#328): the switch, how often, how many to keep, what goes in, and when
    /// the last one was made. The work itself is `auto_backup.rs`.
    fn auto_backup_section(&mut self, ui: &mut egui::Ui, st: &mut Settings, ctx: &egui::Context) {
        use crate::settings_ui::{pick_named, row};
        use clipcraft_model::auto_backup::{BackupEvery, MAX_KEEP};
        let top = ui.cursor().top();
        group(ui, "Automatic backups");
        note(
            ui,
            "ClipCraft can save a backup for you from time to time, in the folder “auto” inside your backup folder, in the same form as “Back up now”. It never includes the secrets' values or their names. Restore reads these backups like any other.",
        );
        let a = &mut st.auto_backup;
        let mut on = a.enabled;
        // Nothing ticked: there is nothing to save, so it can't be turned on.
        let can_turn_on = a.has_content();
        row(ui, "Back up automatically", |ui| {
            ui.add_enabled_ui(on || can_turn_on, |ui| {
                w::switch(ui, &mut on, "Back up automatically");
            });
        });
        crate::settings_ui::anchor_since(ui, crate::tours::SettingKey::AutoBackups, top);
        if on != a.enabled && (!on || can_turn_on) {
            a.enabled = on;
        }
        if !can_turn_on {
            w::status(
                ui,
                StatusKind::Info,
                t("Choose at least one thing to include to turn this on."),
            );
        }
        {
            row(ui, "How often", |ui| {
                pick_named(
                    ui,
                    Some(t("How often")),
                    &mut a.every,
                    &[
                        (BackupEvery::Daily, "Every day"),
                        (BackupEvery::Weekly, "Every week"),
                        (BackupEvery::Monthly, "Every month"),
                    ],
                    160.0,
                );
            });
            row(ui, "Backups to keep", |ui| {
                let mut counts = vec![1, 2, 3, 5, 7, 10, 14, 20, 30, MAX_KEEP];
                if !counts.contains(&a.keep) {
                    counts.push(a.keep);
                    counts.sort_unstable();
                }
                let labels: Vec<String> = counts.iter().map(u32::to_string).collect();
                let options: Vec<(u32, &str)> = counts
                    .iter()
                    .copied()
                    .zip(labels.iter().map(String::as_str))
                    .collect();
                pick_named(ui, Some(t("Backups to keep")), &mut a.keep, &options, 160.0);
            });
        }
        note(
            ui,
            "When there are more automatic backups than this, the oldest are removed.",
        );
        ui.add_space(4.0);
        line(ui, t("Include"), true);
        // While it is on, the last thing ticked stays ticked: a backup of nothing is no backup.
        let ticked = usize::from(a.snippets) + usize::from(a.settings) + usize::from(a.history);
        let only = |on: bool| a.enabled && ticked == 1 && on;
        let (lock_s, lock_t, lock_h) = (only(a.snippets), only(a.settings), only(a.history));
        ui.add_enabled_ui(!lock_s, |ui| {
            w::checkbox(ui, &mut a.snippets, "Snippets", None);
        });
        ui.add_enabled_ui(!lock_t, |ui| {
            w::checkbox(ui, &mut a.settings, "Settings", None);
        });
        ui.add_enabled_ui(!lock_h, |ui| {
            w::checkbox(ui, &mut a.history, "History", None);
        });
        if a.enabled && ticked == 1 {
            note(ui, "Turn automatic backups off to untick the last one.");
        }
        let last = a.last;
        let (error, dir) = {
            let s = self.store.lock_or_recover();
            (
                s.auto_run.error,
                crate::auto_backup::auto_dir(&s, &st.backup_folder),
            )
        };
        ui.add_space(4.0);
        let line_text = if last == 0 {
            t("No automatic backup yet.").to_string()
        } else {
            tf("Last automatic backup: {}", &[&store::shown_date(last)])
        };
        line(ui, &line_text, true);
        if let Some(e) = error {
            w::status(ui, StatusKind::Danger, e.message());
        }
        if let Some(d) = &dir
            && w::button_icon(
                ui,
                Kind::Secondary,
                Some(crate::icons::Icon::Folder),
                "Show automatic backups",
            )
            .clicked()
            && !crate::platform::open_folder(d)
        {
            self.toasts.info(
                ctx,
                t("There is no automatic backup yet: the folder is made with the first one."),
            );
        }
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

    /// "Bring settings over…" of the Clipy row: open the picker of Clipy's settings (the same one
    /// the welcome has). Nothing is ticked, and nothing changes until it is and "Bring over" is
    /// pressed.
    pub(crate) fn open_clipy_settings(&mut self, ctx: &egui::Context) {
        if self.practising() || self.tours.acting {
            return;
        }
        match crate::importer::clipy_prefs_path()
            .and_then(|p| crate::importer::read_clipy_prefs(&p))
        {
            Some(prefs) => {
                self.dialogs.data = Some(DataDialog::ClipySettings(Box::new(ClipySettingsState {
                    prefs,
                    tick: false,
                })));
            }
            None => self
                .toasts
                .error(ctx, t("Couldn't read Clipy's settings file."), None),
        }
    }

    /// Check pictures only (`CLIPCRAFT_OPEN_DIALOG=clipy-settings`): the picker of Clipy's
    /// settings with made-up ones, so a screenshot never reads Clipy's real preferences file.
    pub(crate) fn open_clipy_settings_demo(&mut self) {
        let prefs = crate::importer::ClipyPrefs {
            max_history: Some(50),
            title_length: Some(30),
            paste: Some(true),
            images_in_menu: Some(false),
            ..Default::default()
        };
        self.dialogs.data = Some(DataDialog::ClipySettings(Box::new(ClipySettingsState {
            prefs,
            tick: false,
        })));
    }

    /// "Import from another app…": pick a file, then see what it is.
    fn pick_import(&mut self, ctx: &egui::Context) {
        if self.practising() || self.tours.acting {
            return;
        }
        if crate::snippets_ui::no_file_dialog_in_tests() {
            return;
        }
        let Some(path) = rfd::FileDialog::new().pick_file() else {
            return;
        };
        self.open_picked(ctx, &path);
    }

    /// A file the person picked: decide from its content what it is (`sources::detect`), then
    /// open its preview, hand a ClipCraft backup to Restore, or say it isn't recognised.
    pub(crate) fn open_picked(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        let name = file_name(path);
        let bytes = match read_for_detection(path) {
            Ok(b) => b,
            Err(e) => {
                self.toasts
                    .error(ctx, t("Couldn't import that file."), Some(e.to_string()));
                return;
            }
        };
        let found = sources::detect(&name, &bytes);
        match found.found {
            sources::Detected::Backup => self.open_restore(ctx, path),
            sources::Detected::Source(src) => self.open_import(ctx, src, path, found.also),
            sources::Detected::Unrecognized => {
                self.dialogs.data = Some(DataDialog::NotRecognized(name));
            }
        }
    }

    pub(crate) fn open_import(
        &mut self,
        ctx: &egui::Context,
        src: &'static dyn ImportSource,
        path: &std::path::Path,
        also: Vec<&'static dyn ImportSource>,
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
                    also,
                    path: path.to_path_buf(),
                    name: file_name(path),
                    turn_on_shortcuts: false,
                    folder,
                    parsed,
                    plan,
                })));
            }
            Err(e) => {
                self.toasts
                    .error(ctx, t("Couldn't import that file."), Some(e.to_string()));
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
        let mut reread = None;
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(th::tok::DIALOG_W_FORM + 120.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let (ok_text, can_confirm) = match &mut d {
                DataDialog::Restore(r) => {
                    restore_body(ui, r);
                    ("Restore", true)
                }
                DataDialog::NotRecognized(name) => {
                    not_recognized_body(ui, name);
                    ("OK", false)
                }
                DataDialog::Import(i) => {
                    reread = import_body(ui, i);
                    if i.plan.adds_anything() {
                        ("Import", true)
                    } else {
                        ("OK", false)
                    }
                }
                DataDialog::ClipySettings(c) => {
                    th::dialog_title(ui, t("Bring Clipy's settings over"));
                    crate::onboarding::clipy_settings_picker(ui, &c.prefs, &mut c.tick);
                    // Unticked, there is nothing to bring: the button only closes.
                    if c.tick {
                        ("Bring over", true)
                    } else {
                        ("OK", false)
                    }
                }
            };
            let b = w::dialog_buttons(ui, "Cancel", ok_text, Kind::Primary, None);
            let c = th::Hint::hint_action(b.cancel, "dialog.cancel");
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
        // "Read it as…": the same file, read by the other source.
        if let (Some(src), DataDialog::Import(i)) = (reread, &d) {
            let mut also: Vec<_> = i
                .also
                .iter()
                .copied()
                .filter(|s| s.id() != src.id())
                .collect();
            also.push(i.source);
            let path = i.path.clone();
            self.dialogs.data = Some(d);
            self.open_import(ctx, src, &path, also);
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
            DataDialog::NotRecognized(_) => {}
            DataDialog::ClipySettings(c) => {
                {
                    let mut s = self.store.lock_or_recover();
                    crate::onboarding::apply_clipy_settings(&c.prefs, &mut s);
                }
                self.after_data_change(ctx, true);
                self.toasts
                    .success(ctx, t("Settings brought over from Clipy"));
            }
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
                also: Vec::new(),
                path: std::path::PathBuf::new(),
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
    // An automatic backup can leave parts out (#328): say which, so nobody expects them back.
    let mut left_out: Vec<&str> = Vec::new();
    if !r.backup.has_snippets {
        left_out.push(t("Snippets"));
    }
    if !r.backup.has_history {
        left_out.push(t("History"));
    }
    if !r.plan.has_settings {
        left_out.push(t("Settings"));
    }
    if !left_out.is_empty() {
        note(ui, &tf("Not in this backup: {}.", &[&left_out.join(", ")]));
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

/// The preview of an import. Returns the source the person chose under "Read it as…".
fn import_body(ui: &mut egui::Ui, i: &mut ImportState) -> Option<&'static dyn ImportSource> {
    let mut reread = None;
    th::dialog_title(ui, &tf("Import from {}", &[&t(i.source.name())]));
    line(ui, &i.name, true);
    note(ui, &tf("Reading this as {}.", &[&t(i.source.name())]));
    if !i.also.is_empty() {
        ui.horizontal_wrapped(|ui| {
            line(ui, t("Read it as…"), false);
            for src in &i.also {
                if w::text_button(ui, src.name(), None).clicked() {
                    reread = Some(*src);
                }
            }
        });
    }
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
    reread
}

/// "ClipCraft couldn't recognise this file", and what it can read and how to get each.
fn not_recognized_body(ui: &mut egui::Ui, name: &str) {
    th::dialog_title(ui, t("ClipCraft couldn't recognise this file"));
    line(ui, name, true);
    line(ui, t("It can read these:"), false);
    for src in sources::SOURCES {
        line(ui, t(src.name()), true);
        note(ui, src.how());
    }
    line(
        ui,
        t("A ClipCraft backup is restored with “Restore from a backup…”."),
        false,
    );
}

/// What `sources::detect` looks at: the whole file, or for a database only its first 64 KB.
/// A file over the import limit is refused, as everywhere else.
fn read_for_detection(path: &std::path::Path) -> Result<Vec<u8>, crate::importer::ImportError> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let size = f.metadata()?.len();
    let mut head = Vec::new();
    f.by_ref().take(64 * 1024).read_to_end(&mut head)?;
    if head.starts_with(b"SQLite format 3\0") {
        return Ok(head);
    }
    if size > crate::importer::MAX_IMPORT_BYTES {
        return Err(crate::importer::ImportError::TooLarge(size));
    }
    // Never past the limit, even if the file grew since its size was read.
    f.take(crate::importer::MAX_IMPORT_BYTES)
        .read_to_end(&mut head)?;
    Ok(head)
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

    /// #342: the one "Import from another app…" button opens the right dialog for a file, by its
    /// content: a preview for a source (naming it, and offering the other reader of the same
    /// file), Restore for a ClipCraft backup, and "not recognised" for anything else.
    #[test]
    fn a_picked_file_opens_the_dialog_its_content_calls_for() {
        let dir = std::env::temp_dir().join(format!("clipcraft-test-pick-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let p = dir.join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        let ctx = crate::theme::a11y_check::context();
        let mut app = crate::app::tests::test_app(&ctx);

        let csv = write("a.csv", b"title,text\nHi,Hello there\n");
        app.open_picked(&ctx, &csv);
        match &app.dialogs.data {
            Some(DataDialog::Import(i)) => {
                assert_eq!(i.source.id(), "csv");
                assert_eq!(i.also.iter().map(|s| s.id()).collect::<Vec<_>>(), ["text"]);
            }
            _ => panic!("a CSV file opens an import preview"),
        }
        // "Read it as…" reads the same file with the other source, and offers the first back.
        app.dialogs.data = None;
        app.open_import(&ctx, &sources::TextLines, &csv, vec![&sources::Csv]);
        assert!(
            matches!(&app.dialogs.data, Some(DataDialog::Import(i)) if i.source.id() == "text")
        );

        let backup = write(
            "b.txt",
            br#"{"app":"ClipCraft","settings":{"max_history":9}}"#,
        );
        app.dialogs.data = None;
        app.open_picked(&ctx, &backup);
        assert!(matches!(&app.dialogs.data, Some(DataDialog::Restore(_))));

        let junk = write("c.bin", b"\x00\x01\x02\xff");
        app.dialogs.data = None;
        app.open_picked(&ctx, &junk);
        assert!(matches!(&app.dialogs.data, Some(DataDialog::NotRecognized(n)) if n == "c.bin"));
        let _ = std::fs::remove_dir_all(&dir);
    }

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
