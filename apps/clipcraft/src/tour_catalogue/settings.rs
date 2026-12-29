//! The Real tours of Settings (T9, §7.4): privacy, appearance, shortcuts, popup options, tray,
//! types, order and menu. Their put-back lists are in `put_back.rs`.

use super::shared::*;
use crate::app::Tab;
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::settings_ui::Section;
use crate::tour_ui::{Anchor, Side};
use crate::tours::{
    EventMatch, SandboxKind, SettingKey, Step, StepCopy, StepKind, Tour, TourId, Trigger, Wait,
};

// ------------------------------------------------------------------ privacy

/// `privacy`: Privacy controls (real, 5 steps). Its only setting-like change is Pause, which
/// its first step shows and the others offer to undo; nothing to put back (§7.4).
pub static PRIVACY: Tour = Tour {
    id: TourId::Privacy,
    title: || t("Decide what is saved"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &PRIVACY_STEPS,
};

static PRIVACY_STEPS: [Step; 5] = [
    Step {
        key: "pause-saving",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::SavingToggled),
        anchor: &[Anchor::SavingSwitch],
        place: Side::Right,
        copy: |c| {
            StepCopy::new(
                t("Pause saving"),
                t("Turn this off and ClipCraft stops saving copies until you turn it on again."),
            )
            .try_it(
                try_text(
                    "window.pause",
                    t("Try it: click Saving copies, or press"),
                    t("Try it: click Saving copies."),
                ),
                &caps_for("window.pause"),
            )
            .success(if c.shown {
                t("That's the switch. Nothing was changed.")
            } else if c.paused {
                t("Paused. New copies aren't saved.")
            } else {
                t("Saving again. New copies are saved.")
            })
        },
        setup: |app, ctx| app.real_base(ctx, Tab::History),
        ..Step::BLANK
    },
    Step {
        key: "skip-one",
        anchor: &[Anchor::SettingsRow(SettingKey::SkipOneCopy)],
        place: Side::Below,
        copy: |c| {
            offer_resume(
                c,
                StepCopy::new(
                    t("Skip just one"),
                    per_os(
                        c,
                        t("The menu-bar menu has Ignore next copy, for one private copy."),
                        t("The tray menu has Ignore next copy, for one private copy."),
                    ),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Exclude),
        ..Step::BLANK
    },
    Step {
        key: "never-these-apps",
        anchor: &[Anchor::SettingsRow(SettingKey::ExcludedApps)],
        place: Side::Below,
        copy: |c| {
            offer_resume(
                c,
                StepCopy::new(
                    t("Never from these apps"),
                    t("List apps whose copies ClipCraft should ignore."),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Exclude),
        ..Step::BLANK
    },
    Step {
        key: "text-never-saved",
        anchor: &[Anchor::SettingsRow(SettingKey::TextRules)],
        place: Side::Below,
        copy: |c| {
            offer_resume(
                c,
                StepCopy::new(
                    t("Rules for text"),
                    t(
                        "A text rule says what happens to a text that matches it: never saved, hidden like a password, or kept from AI tools. Pick rules from the list or write your own.",
                    ),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Privacy),
        ..Step::BLANK
    },
    Step {
        key: "hide-from-sharing",
        anchor: &[Anchor::SettingsRow(SettingKey::HideFromCapture)],
        place: Side::Below,
        copy: |c| {
            StepCopy::new(
                t("Sharing your screen?"),
                if c.mac {
                    t(
                        "Hide ClipCraft from screen sharing and recordings in Settings → Privacy & secrets.",
                    )
                } else {
                    t(
                        "Hide ClipCraft from screen sharing and recordings in Settings → Privacy & secrets. Not available on Linux.",
                    )
                },
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Privacy),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ ai-tools

/// `ai-tools`: AI tools (real, Look only, 5 steps; revision 3). Offered the first time
/// Settings → AI tools opens (§3.6). It points at the switch, the apps, the paired tools and the
/// activity log, and changes nothing: no step has a Show me, so the tour never turns AI tools
/// on, pairs a tool or changes a grant.
#[cfg(any(not(feature = "app-store"), test))]
pub static AI_TOOLS: Tour = Tour {
    id: TourId::AiTools,
    title: || t("AI tools, on your terms"),
    rev: 3,
    sandbox: SandboxKind::Real,
    offer_on: Some(Trigger::SectionOpened(Section::AiTools)),
    steps: &AI_TOOLS_STEPS,
};

#[cfg(any(not(feature = "app-store"), test))]
static AI_TOOLS_STEPS: [Step; 5] = [
    Step {
        key: "off-until-you-say",
        anchor: &[
            Anchor::SettingsRow(SettingKey::AllowAiTools),
            Anchor::SidebarSection(Section::AiTools),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Off until you turn it on"),
                t(
                    "An AI tool, such as a chat assistant or a code editor, gets nothing from ClipCraft until you turn this on, pair the tool and choose what it may do.",
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::AiTools),
        ..Step::BLANK
    },
    Step {
        key: "connect-a-tool",
        anchor: &[
            Anchor::SettingsRow(SettingKey::AiConnect),
            Anchor::SidebarSection(Section::AiTools),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Connect a tool"),
                t(
                    "Pick your AI app to see how to add ClipCraft to it. The first time it connects, it waits here for your answer.",
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::AiTools),
        ..Step::BLANK
    },
    Step {
        key: "stays-private",
        anchor: &[
            Anchor::SettingsRow(SettingKey::AiPrivate),
            Anchor::SidebarSection(Section::AiTools),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("What no tool gets"),
                t(
                    "Secrets, hidden and temporary items, and text that looks like a password are never handed out. Text rules and a snippet folder's options can keep more away.",
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::AiTools),
        ..Step::BLANK
    },
    Step {
        key: "what-it-may-do",
        anchor: &[
            Anchor::SettingsRow(SettingKey::AiPaired),
            Anchor::SidebarSection(Section::AiTools),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("You choose what each one may do"),
                t(
                    "Each paired tool has its own list: read snippets, save them, read your history, and more. Each one is Always, Never or for a while, and Remove ends its access at once.",
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::AiTools),
        ..Step::BLANK
    },
    Step {
        key: "activity",
        anchor: &[
            Anchor::SettingsRow(SettingKey::AiActivity),
            Anchor::SidebarSection(Section::AiTools),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Above,
        copy: |_| {
            StepCopy::new(
                t("See what they asked for"),
                t(
                    "Every request is listed here: which tool, when, and how many items. Never the text of an item.",
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::AiTools),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ appearance

/// `appearance`: Appearance and language (real, 4 steps). Offered the first time Settings →
/// Appearance opens (§3.6).
pub static APPEARANCE: Tour = Tour {
    id: TourId::Appearance,
    title: || t("Make it look right"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: Some(Trigger::SectionOpened(Section::Appearance)),
    steps: &APPEARANCE_STEPS,
};

static APPEARANCE_STEPS: [Step; 4] = [
    Step {
        key: "pick-theme",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::ThemeChosen),
        anchor: &[Anchor::ThemeGrid],
        place: Side::Below,
        copy: |c| {
            StepCopy::new(
                t("Pick a theme"),
                t("Seven looks, including High contrast. The preview changes as you choose."),
            )
            .try_it(t("Try it: click a theme."), &[])
            .success(real_success(c, t("That's your new look.")))
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Appearance),
        ..Step::BLANK
    },
    Step {
        key: "pick-accent",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::AccentChosen),
        anchor: &[Anchor::AccentRow],
        place: Side::Below,
        copy: |c| {
            StepCopy::new(
                t("Pick an accent"),
                t("The accent colors buttons and selection. Some themes bring their own."),
            )
            .try_it(t("Try it: click a color."), &[])
            .success(real_success(
                c,
                t("Done. Buttons and selection use it now."),
            ))
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Appearance),
        // A theme with its own accent has none to pick (§7.4).
        when: |c| !c.own_accent,
        ..Step::BLANK
    },
    Step {
        key: "language",
        anchor: &[Anchor::LanguageSegment],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("Your language"),
                t("Pick a language, or match your system."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Appearance),
        ..Step::BLANK
    },
    Step {
        key: "bigger-or-calmer",
        anchor: &[Anchor::SettingsRow(SettingKey::UiScale)],
        place: Side::Above,
        copy: |c| {
            with_put_back(
                c,
                StepCopy::new(
                    t("Bigger or calmer"),
                    t("Interface size makes everything larger. Reduce motion keeps things still."),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Appearance),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ shortcuts

/// `shortcuts`: Shortcuts and key hints (real, 3 steps).
pub static SHORTCUTS: Tour = Tour {
    id: TourId::Shortcuts,
    title: || t("Keys and shortcuts"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &SHORTCUTS_STEPS,
};

static SHORTCUTS_STEPS: [Step; 3] = [
    Step {
        key: "hold-to-see",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::HintsShown),
        // Held anywhere: no one place to point at.
        anchor: &[],
        copy: |c| {
            StepCopy::new(
                t("Hold to see keys"),
                &tf(
                    "Hold {} on any screen. Every button shows its key.",
                    &[&c.cmd],
                ),
            )
            .try_it(t("Try it: hold"), &[c.cmd.to_string()])
            .success(if c.shown {
                t("Hold it any time, and the keys show on the buttons.")
            } else {
                t("Those are the keys. Let go to hide them.")
            })
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Shortcuts),
        ..Step::BLANK
    },
    Step {
        key: "keep-on-screen",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::StripOpened),
        anchor: &[Anchor::StatusKeysButton],
        place: Side::Above,
        copy: |_| {
            StepCopy::new(
                t("Keep them on screen"),
                t("This button keeps the list of keys open."),
            )
            .try_it(t("Try it: click the keyboard button."), &[])
            .success(t("The list stays open until you click it again."))
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Shortcuts),
        // Opening the list of keys changes no setting: Show me opens it.
        show_me: Some(|app, _| app.shell.strip_on = true),
        ..Step::BLANK
    },
    Step {
        key: "change-any",
        anchor: &[Anchor::ShortcutField(HotAction::History)],
        place: Side::Below,
        copy: |c| {
            with_put_back(
                c,
                StepCopy::new(
                    t("Change any shortcut"),
                    t("Click a shortcut, then press the keys you want."),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Shortcuts),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ popup-options

/// `popup-options`: Pop-up options (real, 3 steps, all Look).
pub static POPUP_OPTIONS: Tour = Tour {
    id: TourId::PopupOptions,
    title: || t("Make the pop-up yours"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &POPUP_OPTIONS_STEPS,
};

static POPUP_OPTIONS_STEPS: [Step; 3] = [
    Step {
        key: "where-it-opens",
        anchor: &[Anchor::SettingsRow(SettingKey::PopupPosition)],
        // Above the row: its drop-down opens below, where the card would cover it.
        place: Side::Above,
        copy: |c| {
            StepCopy::new(
                t("Where it opens"),
                per_os(
                    c,
                    t(
                        "At the pointer, under the menu-bar icon, in the middle, or where you left it.",
                    ),
                    t("At the pointer, under the tray icon, in the middle, or where you left it."),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Popup),
        ..Step::BLANK
    },
    Step {
        key: "what-it-shows",
        anchor: &[Anchor::SettingsRow(SettingKey::PopupShow)],
        place: Side::Above,
        copy: |_| {
            StepCopy::new(
                t("What it shows"),
                t("Turn the preview, search field, icons and footer on or off."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Popup),
        ..Step::BLANK
    },
    Step {
        key: "popup-or-window",
        anchor: &[Anchor::SettingsRow(SettingKey::OpenMode)],
        place: Side::Below,
        copy: |c| {
            with_put_back(
                c,
                StepCopy::new(
                    t("Pop-up or window"),
                    t("Your shortcut can open the full window instead, in Settings → General."),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::General),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ tray

/// `tray`: Tray, closing and quitting (real, 3 steps). "ClipCraft is still running" offers it
/// with "Show me how it works" (§3.6). Closing and bringing back the window are things only
/// the person can do: Show me marks them shown.
pub static TRAY: Tour = Tour {
    id: TourId::Tray,
    title: || t("Closing, the icon and quitting"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: Some(Trigger::FirstClose),
    steps: &TRAY_STEPS,
};

static TRAY_STEPS: [Step; 3] = [
    Step {
        key: "close-it",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::WindowHidden),
        anchor: &[Anchor::SettingsRow(SettingKey::KeepRunning)],
        place: Side::Above,
        copy: |c| {
            StepCopy::new(
                t("Close it, it keeps going"),
                per_os(
                    c,
                    t("Close this window. ClipCraft keeps saving in the menu bar."),
                    t("Close this window. ClipCraft keeps saving in the tray."),
                ),
            )
            .try_it(t("Try it: close this window."), &[])
            .success(if c.shown {
                t("Close it any time: ClipCraft keeps running.")
            } else {
                t("Closed, and ClipCraft kept running.")
            })
        },
        setup: |app, ctx| app.settings_at(ctx, Section::General),
        // With "keep running" off, closing the window quits: not a step to try.
        when: |c| c.keeps_running,
        ..Step::BLANK
    },
    Step {
        key: "bring-it-back",
        kind: StepKind::Do,
        wait: Wait::Any(&[EventMatch::WindowShown, EventMatch::PopupOpened(None)]),
        anchor: &[Anchor::StatusHotkey],
        place: Side::Above,
        copy: |c| {
            let body = match (c.has_tray, c.hotkey.is_empty()) {
                (true, false) => per_os(
                    c,
                    t("Click the ClipCraft icon in the menu bar, or press your shortcut."),
                    t("Click the ClipCraft icon in the tray, or press your shortcut."),
                ),
                (true, true) => per_os(
                    c,
                    t("Click the ClipCraft icon in the menu bar."),
                    t("Click the ClipCraft icon in the tray."),
                ),
                (false, _) => t("Press your shortcut to bring it back."),
            };
            let copy = StepCopy::new(t("Bring it back"), body).success(if c.shown {
                t("Any of these brings the window back.")
            } else {
                t("Welcome back.")
            });
            if c.hotkey.is_empty() {
                copy
            } else {
                copy.try_it(t("Try it: press"), &c.hotkey)
            }
        },
        setup: |app, ctx| app.real_base(ctx, Tab::History),
        when: |c| c.keeps_running,
        ..Step::BLANK
    },
    Step {
        key: "quit-for-real",
        // The menu is the system's: nothing in the window to point at (§1, non-goals).
        anchor: &[],
        copy: |c| {
            let quit = if c.mac {
                tf(
                    "Choose Quit ClipCraft in the menu-bar menu, or press {} Q in this window.",
                    &[&c.cmd],
                )
            } else {
                tf(
                    "Choose Quit ClipCraft in the tray menu, or press {} Q in this window.",
                    &[&c.cmd],
                )
            };
            let body = if c.keeps_running {
                quit
            } else {
                format!(
                    "{} {quit}",
                    t(
                        "Closing this window quits ClipCraft now: keep running is off in Settings → General."
                    )
                )
            };
            StepCopy::new(t("Quit for real"), &body)
        },
        setup: |app, ctx| app.real_base(ctx, Tab::History),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ types

/// `types`: What gets saved, Settings → Content types and Privacy & secrets (real, 3 steps).
pub static TYPES: Tour = Tour {
    id: TourId::Types,
    title: || t("What gets saved"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &TYPES_STEPS,
};

static TYPES_STEPS: [Step; 3] = [
    Step {
        key: "whats-saved",
        anchor: &[Anchor::SettingsRow(SettingKey::SaveText)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("What's saved"),
                t("Choose whether text, pictures and copied files are saved."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Types),
        ..Step::BLANK
    },
    Step {
        key: "marked-private",
        anchor: &[Anchor::SettingsRow(SettingKey::Confidential)],
        // Above the row: its drop-down opens below, where the card would cover it.
        place: Side::Above,
        copy: |_| {
            StepCopy::new(
                t("Copies marked private"),
                t(
                    "Password managers mark some copies as confidential. Choose what ClipCraft does with them.",
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Privacy),
        // Only macOS tells apps about the mark (F22).
        when: |c| c.mac,
        ..Step::BLANK
    },
    Step {
        key: "spot-code",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::SettingChanged(SettingKey::CodeAutoDetect)),
        // Optional (§7.4): Next also goes on.
        optional: true,
        anchor: &[Anchor::SettingsRow(SettingKey::CodeAutoDetect)],
        place: Side::Above,
        copy: |c| {
            with_put_back(
                c,
                StepCopy::new(
                    t("Spot code"),
                    t("Turn this on, and text that looks like code gets colors and a Format button."),
                )
                .try_it(t("Try it: tick the box."), &[])
                .success(t("Changed. It applies to what you copy from now on.")),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Types),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ order

/// `order`: Order and duplicates (real, 2 steps). The history limit is pointed at nowhere,
/// and never changed: lowering it deletes items (§7.4).
pub static ORDER: Tour = Tour {
    id: TourId::Order,
    title: || t("Order and duplicates"),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &ORDER_STEPS,
};

static ORDER_STEPS: [Step; 2] = [
    Step {
        key: "what-comes-first",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::SettingChanged(SettingKey::SortBy)),
        // Optional (§7.4): Next also goes on.
        optional: true,
        anchor: &[Anchor::SettingsRow(SettingKey::SortBy)],
        // Above the row: its drop-down opens below, where the card would cover it.
        place: Side::Above,
        copy: |_| {
            StepCopy::new(
                t("What comes first"),
                t("Sort by last used, time copied, or most used."),
            )
            .try_it(t("Try it: pick another order."), &[])
            .success(t("Changed. The list follows it now."))
        },
        setup: |app, ctx| app.settings_at(ctx, Section::History),
        ..Step::BLANK
    },
    Step {
        key: "copying-the-same",
        anchor: &[Anchor::SettingsRow(SettingKey::Duplicates)],
        place: Side::Below,
        copy: |c| {
            with_put_back(
                c,
                StepCopy::new(
                    t("Copying the same thing"),
                    t(
                        "Copy something twice, and ClipCraft moves it to the top instead of saving it twice.",
                    ),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::History),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ menu

/// `menu`: The menu-bar / tray menu's options (real, 3 steps, Look). Turning the icon off is
/// not a step: without it, a closed window comes back only by the shortcut (§7.4).
pub static MENU: Tour = Tour {
    id: TourId::Menu,
    title: || crate::theme::per_os(t("The menu-bar menu"), t("The tray menu")),
    rev: 2,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &MENU_STEPS,
};

static MENU_STEPS: [Step; 3] = [
    Step {
        key: "the-icon",
        anchor: &[Anchor::SettingsRow(SettingKey::TrayIcon)],
        place: Side::Below,
        copy: |c| {
            StepCopy::new(
                t("The icon"),
                per_os(
                    c,
                    t("Show or hide the menu-bar icon, and pick its look."),
                    t("Show or hide the tray icon, and pick its look."),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Menu),
        ..Step::BLANK
    },
    Step {
        key: "how-much",
        anchor: &[Anchor::SettingsRow(SettingKey::TrayItems)],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                t("How much it shows"),
                t("Choose how many items show at the top, and how many per folder."),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Menu),
        ..Step::BLANK
    },
    Step {
        key: "snippets-in-menu",
        anchor: &[Anchor::SettingsRow(SettingKey::TraySnippets)],
        place: Side::Above,
        copy: |c| {
            with_put_back(
                c,
                StepCopy::new(
                    t("Snippets in the menu"),
                    t("Show your snippet folders, above or below the history."),
                ),
            )
        },
        setup: |app, ctx| app.settings_at(ctx, Section::Menu),
        ..Step::BLANK
    },
];
