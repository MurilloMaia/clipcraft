//! The Real tours of the person's data (T9, §7.4): import and export, updates, health, reset
//! and start fresh. All but `health` are Look only.

use super::shared::*;
use crate::app::Tab;
use crate::i18n::t;
use crate::settings_ui::Section;
use crate::tour_ui::{Anchor, Side};
use crate::tours::{SandboxKind, SettingKey, Step, StepCopy, Tour, TourId, Trigger};

// ------------------------------------------------------------------ import-export

/// `import-export`: Import, export and backups (real, Look only, 4 steps). It points at
/// Import…, Export…, Export history… and Restore factory settings…, and never presses them
/// (§4.1): every step is Look, none has a Show me.
pub static IMPORT_EXPORT: Tour = Tour {
    id: TourId::ImportExport,
    title: || t("Bring things in, take them out"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &IMPORT_EXPORT_STEPS,
};

static IMPORT_EXPORT_STEPS: [Step; 4] = [
    Step {
        key: "bring-in",
        anchor: &[Anchor::FolderMenu, Anchor::SidebarTab(Tab::Snippets)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Bring snippets in"),
                t("Import a ClipCraft or Clipy snippets file from a folder's ··· menu."),
            )
        },
        setup: |app, ctx| app.snippets_folder_base(ctx),
        ..Step::BLANK
    },
    Step {
        key: "take-out",
        anchor: &[Anchor::FolderMenu, Anchor::SidebarTab(Tab::Snippets)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Take them with you"),
                t("Export, in the same menu, saves your snippets to a file."),
            )
        },
        setup: |app, ctx| app.snippets_folder_base(ctx),
        ..Step::BLANK
    },
    Step {
        key: "history-file",
        anchor: &[Anchor::SettingsRow(SettingKey::ExportHistory)],
        place: Side::Above,
        copy: |_| {
            StepCopy::new(
                t("Your history, as a file"),
                t("Settings → Privacy & secrets → Export history saves it as a file."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Privacy),
        ..Step::BLANK
    },
    Step {
        key: "before-reset",
        anchor: &[Anchor::SettingsRow(SettingKey::FactoryReset)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("A copy before a reset"),
                t("Restore factory settings offers Save a backup first."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Advanced),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ updates

/// `updates`: Updates (real, 2 steps, Look). It never checks for updates itself: the check is
/// asked only by the person (About, the menu) or the daily schedule. Nothing is downloaded or
/// installed by ClipCraft at all (#75).
pub static UPDATES: Tour = Tour {
    id: TourId::Updates,
    title: || t("New versions"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &UPDATES_STEPS,
};

static UPDATES_STEPS: [Step; 2] = [
    Step {
        key: "new-versions",
        anchor: &[
            Anchor::SidebarSection(Section::About),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("New versions"),
                t("ClipCraft checks once a day and shows a dot here when there's one."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::About),
        ..Step::BLANK
    },
    Step {
        key: "your-choice",
        anchor: &[Anchor::SettingsRow(SettingKey::CheckUpdates)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Your choice"),
                t("Turn the check off in Settings → Privacy & secrets."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Privacy),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ health

/// `health`: Is everything working? (real, 3 steps, Look).
pub static HEALTH: Tour = Tour {
    id: TourId::Health,
    title: || t("When something doesn't work"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &HEALTH_STEPS,
};

static HEALTH_STEPS: [Step; 3] = [
    Step {
        key: "is-it-working",
        anchor: &[Anchor::SettingsRow(SettingKey::Health)],
        place: Side::Below,
        copy: |c| {
            StepCopy::new(
                t("Is everything working?"),
                per_os(
                    c,
                    t(
                        "This list checks saving, pasting, the menu-bar icon, shortcuts and the vault.",
                    ),
                    t("This list checks saving, pasting, the tray icon, shortcuts and the vault."),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::About),
        ..Step::BLANK
    },
    Step {
        key: "fix-it",
        anchor: &[Anchor::SettingsRow(SettingKey::Health)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Fix it"),
                t("Each problem has a button that takes you to the fix."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::About),
        ..Step::BLANK
    },
    Step {
        key: "support-details",
        anchor: &[Anchor::SettingsRow(SettingKey::SupportDetails)],
        place: Side::Above,
        copy: |_| {
            StepCopy::new(
                t("Copy support details"),
                t("Paste these in a bug report. They have no personal data."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::About),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ reset

/// `reset`: Restore factory settings (real, Look only, 3 steps). It points at Restore factory
/// settings… and never opens it (§7.4): nothing in it can reset anything.
pub static RESET: Tour = Tour {
    id: TourId::Reset,
    title: || t("Start over"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &RESET_STEPS,
};

static RESET_STEPS: [Step; 3] = [
    Step {
        key: "a-little-or-a-lot",
        anchor: &[Anchor::SettingsRow(SettingKey::FactoryReset)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Start over, a little or a lot"),
                t("Choose to reset settings only, or more."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Advanced),
        ..Step::BLANK
    },
    Step {
        key: "keep-a-copy",
        anchor: &[Anchor::SettingsRow(SettingKey::FactoryReset)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Keep a copy first"),
                t("Save a backup first lets you bring things back later."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Advanced),
        ..Step::BLANK
    },
    Step {
        key: "everything",
        anchor: &[Anchor::SettingsRow(SettingKey::FactoryReset)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Everything means everything"),
                t("To erase everything, you type RESET. It can't be undone."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Advanced),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ start-fresh

/// `start-fresh`: "Start fresh" for an unreadable history (real, Look only, 4 steps). There
/// only while the history can't be read (`ShelfApp::tour_shown_now`), where the banner's
/// "What happened?" starts it (§3.6). It points at Start fresh… and never presses it.
pub static START_FRESH: Tour = Tour {
    id: TourId::StartFresh,
    title: || t("When the history can't be read"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: Some(Trigger::Unreadable),
    steps: &START_FRESH_STEPS,
};

static START_FRESH_STEPS: [Step; 4] = [
    Step {
        key: "couldnt-read",
        anchor: &[Anchor::Banner],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Your history couldn't be read"),
                t(
                    "The file is damaged, locked, or from a newer ClipCraft. ClipCraft didn't change it.",
                ),
            )
        },
        setup: |app, ctx| app.real_base(ctx, Tab::History),
        ..Step::BLANK
    },
    Step {
        key: "what-still-works",
        anchor: &[Anchor::Banner],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("What still works"),
                t("Everything works, but new copies are kept only until you quit."),
            )
        },
        setup: |app, ctx| app.real_base(ctx, Tab::History),
        ..Step::BLANK
    },
    Step {
        key: "start-fresh",
        anchor: &[Anchor::BannerAction, Anchor::Banner],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Start fresh"),
                t(
                    "Start fresh renames the old file and starts a new history with what you copied today. Nothing is deleted.",
                ),
            )
        },
        setup: |app, ctx| app.real_base(ctx, Tab::History),
        ..Step::BLANK
    },
    Step {
        key: "getting-it-back",
        anchor: &[Anchor::Banner],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Getting it back"),
                t("To go back, rename the old file. The README explains how."),
            )
        },
        setup: |app, ctx| app.real_base(ctx, Tab::History),
        ..Step::BLANK
    },
];
