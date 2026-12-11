//! Batch B (T8, §7.3, §7.4): the practice tours of what ClipCraft keeps: secrets, snippets,
//! delete, detail and pictures.

use super::shared::*;
use crate::app::{How, Pick, ShelfApp, Tab};
use crate::history_ui::Filter;
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::popup::PopupTab;
use crate::settings_ui::Section;
use crate::shell::NavTarget;
use crate::sync::LockExt;
use crate::tour_ui::{Anchor, Side, TARGET};
use crate::tours::{
    Ctx, EventMatch, IdMatch, Run, SandboxKind, Step, StepCopy, StepKind, Tour, TourId, Trigger,
    Wait,
};
use eframe::egui;

// ------------------------------------------------------------------ secrets

/// `secrets`: Keep secrets in your system's vault (practice, 5 steps). Offered the first time
/// the Secrets screen opens (§3.6). Practice mode's vault is in memory: the tour never reaches
/// the person's Keychain, Credential Manager or Secret Service (§4.2).
pub static SECRETS: Tour = Tour {
    id: TourId::Secrets,
    title: || t("Keep secrets in your system's vault"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: Some(Trigger::TabOpened(Tab::Secrets)),
    steps: &SECRETS_STEPS,
};

static SECRETS_STEPS: [Step; 5] = [
    // K1
    Step {
        key: "save-secret",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::SecretSaved),
        // The temporary item's own Save to Secrets…, or the More menu that has it.
        anchor: &[Anchor::DetailSaveToSecrets, Anchor::DetailMore],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(
                t("Save it under a name"),
                &tf(
                    "Save to Secrets moves an item into {}. Give it a name you'll recognise.",
                    &[&t(c.vault)],
                ),
            )
            .try_it(
                t("Try it: click Save to Secrets…, or press"),
                &caps_for("history.to_secrets"),
            )
            .success(t("Saved. History now shows only its name."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            app.secrets.dialog = None;
            let id = app.secret_sample();
            app.tour_select(id);
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.save_clip_as_secret(ctx, id);
            }
        }),
        ..Step::BLANK
    },
    // K2
    Step {
        key: "your-secrets",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::TabOpened(Tab::Secrets)),
        anchor: &[Anchor::SidebarTab(Tab::Secrets)],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Your secrets"),
                t("All your secrets are listed here, by name."),
            )
            .try_it(
                try_text(
                    "window.tab_3",
                    t("Try it: click Secrets, or press"),
                    t("Try it: click Secrets."),
                ),
                &caps_for("window.tab_3"),
            )
            .success(t("Here they are."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.secrets.dialog = None;
        },
        show_me: Some(|app, _| app.choose(NavTarget::Tab(Tab::Secrets))),
        ..Step::BLANK
    },
    // K3
    Step {
        key: "show-secret",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Revealed(IdMatch::Any)),
        anchor: &[Anchor::SecretShow],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(
                t("See it only when you ask"),
                t("The value stays hidden until you press Show. It hides again by itself."),
            )
            .try_it(
                t("Try it: click Show, or press"),
                &[c.cmd.to_string(), "I".into()],
            )
            .success(t("Shown for a moment."))
        },
        setup: |app, ctx| app.secrets_base(ctx),
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.secrets.revealed = None;
                app.toggle_secret_shown(ctx, id);
            }
        }),
        ..Step::BLANK
    },
    // K4
    Step {
        key: "paste-secret",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Picked {
            how: None,
            kind: Some(crate::tours::ItemKind::Secret),
        }),
        // The Secrets detail's own Paste (Copy when pasting isn't automatic).
        anchor: &[Anchor::DetailPaste],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(
                t("Paste it safely"),
                t("A pasted secret never enters your history."),
            )
            .try_it(t("Try it: press"), &["⏎".to_string()])
            .success(match c.picked {
                Some(How::CopyOnly) => t("Copied only (practice: nothing was copied)."),
                _ => t("Done (practice: nothing was pasted)."),
            })
        },
        setup: |app, ctx| app.secrets_base(ctx),
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.pick(ctx, Pick::Secret(id), How::Use);
            }
        }),
        ..Step::BLANK
    },
    // K5
    Step {
        key: "stored-in",
        anchor: &[Anchor::SecretStoredIn],
        place: Side::Left,
        copy: |c| StepCopy::new(t("One more thing"), &last_body(c, os_prompt(c))),
        setup: |app, ctx| app.secrets_base(ctx),
        ..Step::BLANK
    },
];

/// K5's words (§7.3, `{os_prompt}`): what this system asks the first time a real secret is
/// saved or used. The tour's own secrets are in memory, so it never asks during the tour.
fn os_prompt(c: &Ctx) -> &'static str {
    if c.mac {
        t(
            "The first time you save or use a real secret, macOS asks if ClipCraft may use your keychain. Choose Always Allow.",
        )
    } else if c.windows {
        t("Your secrets are kept in Windows Credential Manager. Nothing else is needed.")
    } else {
        t(
            "The first time you save or use a real secret, your system may ask you to unlock your keyring.",
        )
    }
}

// ------------------------------------------------------------------ snippets

/// `snippets`: Snippets for text you type again and again (practice, 5 steps). Offered the
/// first time the Snippets screen opens (§3.6). Its folders, snippets and shortcuts are the
/// practice store's: shortcuts are always registered from the real store (§4.2).
pub static SNIPPETS: Tour = Tour {
    id: TourId::Snippets,
    title: || t("Snippets for text you type again and again"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: Some(Trigger::TabOpened(Tab::Snippets)),
    steps: &SNIPPETS_STEPS,
};

/// G5 waits for the Snippets shortcut, or for the pop-up on Snippets however it opened.
const SNIPPETS_OPENED: &[EventMatch] = &[
    EventMatch::HotkeyPressed(Some(HotAction::Snippets)),
    EventMatch::PopupOpened(Some(PopupTab::Snippets)),
];

static SNIPPETS_STEPS: [Step; 5] = [
    // G1
    Step {
        key: "make-folder",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::FolderCreated),
        // The sidebar's New folder; in the narrow layout, the folder pop-up button that has it.
        anchor: &[Anchor::SnippetsNewFolder],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Make a folder"),
                t("Folders keep snippets in order, and can hold sub-folders. Each folder can have its own shortcut, and its options can keep it away from AI tools."),
            )
            .try_it(t("Try it: press"), &caps_for("snippets.new_folder"))
            .success(t("New folder made."))
        },
        setup: |app, ctx| app.snippets_base(ctx),
        show_me: Some(|app, _| app.new_folder()),
        ..Step::BLANK
    },
    // G2
    Step {
        key: "add-snippet",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::SnippetCreated),
        anchor: &[Anchor::SnippetsNew],
        place: Side::Below,
        copy: |c| {
            StepCopy::new(
                t("Add a snippet"),
                t("Give it a title and type the text you reuse. Drag a row to put it where you want it."),
            )
            .try_it(
                t("Try it: click New snippet, or press"),
                &[c.cmd.to_string(), "N".into()],
            )
            .success(t("Saved. Snippets save as you type."))
        },
        setup: |app, ctx| app.snippets_base(ctx),
        show_me: Some(|app, _| app.new_snippet()),
        ..Step::BLANK
    },
    // G3
    Step {
        key: "insert-date",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::PlaceholderInserted),
        anchor: &[Anchor::SnippetInsert],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                t("Fill in the date for you"),
                t("Insert {date}, {time} or {clipboard}. They're filled in each time you paste."),
            )
            .try_it(t("Try it: click Insert, then Date."), &[])
            .success(t("It's filled in when you paste."))
        },
        setup: |app, ctx| {
            app.snippets_base(ctx);
            app.tour_snippet();
        },
        show_me: Some(|app, _| app.insert_sample_date()),
        ..Step::BLANK
    },
    // G4
    Step {
        key: "paste-by-shortcut",
        anchor: &[Anchor::SnippetShortcut],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                t("Paste it by shortcut"),
                &tf(
                    "Record a shortcut here to paste this snippet from any app. To paste several at once, Shift-click or ⌘-click (Ctrl-click) their rows and press {}.",
                    &[&crate::keymap::key_or_none("list.use")],
                ),
            )
        },
        setup: |app, ctx| {
            app.snippets_base(ctx);
            app.tour_snippet();
        },
        ..Step::BLANK
    },
    // G5
    Step {
        key: "snippets-anywhere",
        kind: StepKind::Do,
        wait: Wait::Any(SNIPPETS_OPENED),
        // The Snippets tab: the status bar's shortcut (§7.3's anchor) is the History one, so
        // a ring there would point at the wrong keys.
        anchor: &[Anchor::SidebarTab(Tab::Snippets)],
        place: Side::Right,
        copy: snippets_anywhere,
        setup: |app, ctx| {
            app.snippets_base(ctx);
            // No Snippets shortcut: nothing to press, so the step only says where to set one
            // (as W3).
            let none = app
                .store
                .lock_or_recover()
                .settings
                .hotkey_snippets
                .is_empty();
            if none && let Some(run) = &mut app.tours.run {
                run.show_done();
            }
        },
        show_me: Some(|app, ctx| {
            let c = crate::tour_ui::copy_ctx(app);
            if c.opens_window && !c.shortcuts_off {
                // What the shortcut does in full-window mode.
                app.tab = Tab::Snippets;
            } else {
                app.open_popup(ctx, PopupTab::Snippets);
            }
        }),
        ..Step::BLANK
    },
];

/// G5's words: press the Snippets shortcut; or, with shortcuts unavailable, Show me opens the
/// pop-up; or, with no Snippets shortcut, where to set one (§7.3: "G5 falls back like W3").
pub(super) fn snippets_anywhere(c: &Ctx) -> StepCopy {
    let title = t("Snippets from anywhere");
    if c.snippets_hotkey.is_empty() {
        return StepCopy::new(
            title,
            &last_body(
                c,
                t("You haven't set a Snippets shortcut yet. Set one in Settings → Shortcuts."),
            ),
        );
    }
    let done = t("Your snippets, ready to paste.");
    if c.shortcuts_off {
        return StepCopy::new(
            title,
            &last_body(
                c,
                t("Shortcuts can't be set up in this session, so use the window instead."),
            ),
        )
        .try_it(t("Try it: click Show me to open the pop-up."), &[])
        .success(done);
    }
    let body = if c.opens_window {
        t("Your Snippets shortcut opens them from any app.")
    } else {
        t("Your Snippets shortcut opens the pop-up on them, from any app.")
    };
    StepCopy::new(title, &last_body(c, body))
        .try_it(t("Try it: press"), &c.snippets_hotkey)
        .success(done)
}

// ------------------------------------------------------------------ delete

/// `delete`: Deleting, undo and clearing history (practice, 4 steps). It deletes and clears
/// sample items only, and its Undo never crosses into or out of practice mode (§4.2).
pub static DELETE: Tour = Tour {
    id: TourId::Delete,
    title: || t("Delete, undo and clear"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: None,
    steps: &DELETE_STEPS,
};

static DELETE_STEPS: [Step; 4] = [
    // D1
    Step {
        key: "delete-one",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Deleted(None)),
        // The detail's bin; the row's own bin (on hover); in a narrow panel the bin is in More.
        anchor: &[
            Anchor::DetailBin,
            Anchor::RowBin(TARGET),
            Anchor::DetailMore,
        ],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                t("Delete one"),
                t("Something in your history that shouldn't be there? Delete it. To delete several, Shift-click or ⌘-click (Ctrl-click) them first: one Undo brings them all back."),
            )
            .try_it(t("Try it: click the bin, or press"), &caps_for("list.delete"))
            .success(t("Deleted. It's gone from the list."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            let id = app.welcome_plain_item(|c| !c.pinned);
            app.tour_select(id);
            // The Undo the next step asks for stays up meanwhile (§6.5).
            app.toasts.hold = true;
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.delete_from_list(ctx, id);
            }
        }),
        ..Step::BLANK
    },
    // D2
    Step {
        key: "undo",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Undone),
        anchor: &[Anchor::UndoToast, Anchor::HistoryList],
        place: Side::Above,
        copy: |c| {
            StepCopy::new(
                t("Changed your mind?"),
                t("Undo brings it back. While this step shows, it waits for you."),
            )
            .try_it(
                t("Try it: click Undo, or press"),
                &[c.cmd.to_string(), "Z".into()],
            )
            .success(t("Restored. It's back where it was."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            // Something to undo: a sample deleted now, unless the Undo of step 1 still shows
            // (and on its own, as a check picture opens it).
            if !app.undo_open(ctx)
                && let Some(id) = app.welcome_plain_item(|c| !c.pinned)
            {
                app.delete_from_list(ctx, id);
            }
            // "Deleted · Undo" stays up while this step waits: no racing its 5 s (§6.5).
            app.toasts.hold = true;
        },
        show_me: Some(ShelfApp::undo_delete),
        ..Step::BLANK
    },
    // D3
    Step {
        key: "clear-all",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Cleared),
        // Inside "Clear history?" once it is open; the list until then.
        anchor: &[Anchor::ClearDialogKeepPinned, Anchor::HistoryList],
        place: Side::Below,
        copy: |c| {
            StepCopy::new(
                t("Clear everything"),
                t("Clear history removes many items at once. You can keep pinned ones."),
            )
            .try_it(
                try_text(
                    "window.clear",
                    t("Try it: press"),
                    t("Try it: use the Clear history button."),
                ),
                &caps_for("window.clear"),
            )
            .success(match c.cleared {
                Some(true) => t("Cleared. Your pinned items stayed."),
                Some(false) => t("Cleared. Here only the sample items went."),
                // Show me opened the dialog: what it offers.
                None => t("This is Clear history. Choose what to clear, or Cancel."),
            })
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
        },
        // The spec's Show me opens the dialog (§7.4); clearing is the person's choice.
        show_me: Some(|app, _| app.dialogs.confirm_clear = true),
        ..Step::BLANK
    },
    // D4
    Step {
        key: "on-a-schedule",
        anchor: &[
            Anchor::SidebarSection(Section::History),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Right,
        copy: |c| {
            StepCopy::new(
                t("Clear on a schedule"),
                &last_body(
                    c,
                    t(
                        "Settings → History & clearing can clear history when you quit, or every day or week.",
                    ),
                ),
            )
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.tab = Tab::Settings;
            app.settings.section = Section::History;
        },
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ detail

/// `detail`: The detail view (practice, 5 steps). Revision 3 added E2b, the other ways to paste.
pub static DETAIL: Tour = Tour {
    id: TourId::Detail,
    title: || t("Everything about an item"),
    rev: 3,
    sandbox: SandboxKind::Practice,
    offer_on: None,
    steps: &DETAIL_STEPS,
};

static DETAIL_STEPS: [Step; 5] = [
    // E1
    Step {
        key: "everything-about-it",
        anchor: &[Anchor::DetailMeta],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                t("Everything about it"),
                t(
                    "See when you copied it, how often you used it, and where it came from. A link, a color, a date or a number also shows its parts, each with its own Copy.",
                ),
            )
        },
        setup: |app, ctx| {
            let id = app.reused_sample();
            app.history_target(ctx, id);
        },
        ..Step::BLANK
    },
    // E2
    Step {
        key: "more-actions",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::MoreMenuOpened),
        // The More button; once its menu is open, the first item in it.
        anchor: &[Anchor::DetailSaveToSecrets, Anchor::DetailMore],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                t("More actions"),
                t("More has Save to Secrets, Make temporary, Add to snippets, Show as code and more."),
            )
            .try_it(
                t("Try it: click ···, or move to it with Tab and press Space."),
                &[],
            )
            .success(t("Everything else you can do with it. Esc closes the menu."))
        },
        setup: |app, ctx| {
            let id = app.reused_sample();
            app.history_target(ctx, id);
        },
        show_me: Some(|app, _| app.tours.open_menu = Some(Anchor::DetailMore)),
        ..Step::BLANK
    },
    // E2b (revision 3): Paste as (#224) and the kept formatting (#220), both in More.
    Step {
        key: "paste-another-way",
        anchor: &[Anchor::DetailMore],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                t("Paste it another way"),
                t(
                    "More also has Paste as, which changes a text on its way out. An item that kept its formatting can be pasted with it or as plain text.",
                ),
            )
        },
        setup: |app, ctx| {
            let id = app.reused_sample();
            app.history_target(ctx, id);
        },
        ..Step::BLANK
    },
    // E3
    Step {
        key: "code-as-code",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::ShownAsCode(IdMatch::Any)),
        // More, where Show as code is; once it is code, its Show as menu.
        anchor: &[Anchor::DetailLangMenu, Anchor::DetailMore],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                t("Show code as code"),
                t("Code gets colours and a Format button."),
            )
            .try_it(
                &tf(
                    "Try it: press {}, or choose More actions → Show as code.",
                    &[&crate::keymap::key_or_none("history.code")],
                ),
                &[],
            )
            .success(t("Coloured. The Show as menu changes how it is read."))
        },
        setup: |app, ctx| {
            let id = app.code_sample();
            app.history_target(ctx, id);
            // Plain text to start from, in the practice store (a sample already shown as
            // code, or Back from step 4).
            if let Some(id) = id
                && let Some(c) = app
                    .store
                    .lock_or_recover()
                    .clips
                    .iter_mut()
                    .find(|c| c.id == id)
            {
                c.lang = None;
            }
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                let lang = app.sample_lang(id);
                app.set_clip_lang(ctx, id, Some(lang));
            }
        }),
        ..Step::BLANK
    },
    // E4
    Step {
        key: "tidy-it-up",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Formatted(IdMatch::Any)),
        anchor: &[Anchor::DetailFormat],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(
                t("Tidy it up"),
                &last_body(c, t("Format lines it up neatly.")),
            )
            .try_it(t("Try it: press"), &caps_for("history.format"))
            .success(t("Done. Format tidies it whenever the lines get messy."))
        },
        setup: |app, ctx| {
            let id = app.code_sample();
            app.history_target(ctx, id);
            // Shown as code, so Format is there (step 3 may have been skipped).
            if let Some(id) = id {
                let lang = app.sample_lang(id);
                let mut s = app.store.lock_or_recover();
                if s.clips.iter().any(|c| c.id == id && c.lang.is_none()) {
                    s.set_clip_lang(id, Some(lang));
                }
            }
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.format_clip(ctx, id);
            }
        }),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ pictures

/// `pictures`: Pictures (practice, 3 steps). Offered the first time History shows a picture
/// (§3.6). A practice pick of a picture writes nothing to the clipboard (§4.3).
pub static PICTURES: Tour = Tour {
    id: TourId::Pictures,
    title: || t("Pictures"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: Some(Trigger::FirstPicture),
    steps: &PICTURES_STEPS,
};

/// F3: the sidebar's Images filter, or in the narrow layout the filter button.
const IMAGES_FILTER: &[Anchor] = &[
    Anchor::SidebarFilter(Filter::Images),
    Anchor::NarrowFilterButton,
];

static PICTURES_STEPS: [Step; 3] = [
    // F1
    Step {
        key: "pictures-too",
        anchor: &[Anchor::HistoryRow(TARGET)],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Pictures too"),
                t(
                    "Copied pictures show up with a preview. Where your system can read text, Copy text copies the words in a picture.",
                ),
            )
        },
        setup: |app, ctx| app.picture_base(ctx),
        ..Step::BLANK
    },
    // F2
    Step {
        key: "name-it",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::PictureRenamed(IdMatch::Any)),
        anchor: &[Anchor::PictureName],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(t("Name it"), t("Give a picture a name to find it later."))
                .try_it(t("Try it: click Name and type a name."), &[])
                .success(t("Named. It shows under that name now."))
        },
        setup: |app, ctx| app.picture_base(ctx),
        show_me: Some(|app, _| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.store
                    .lock_or_recover()
                    .rename_clip(id, t("Sample picture"));
            }
        }),
        ..Step::BLANK
    },
    // F3
    Step {
        key: "only-pictures",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::FilterChosen(Some(Filter::Images))),
        anchor: IMAGES_FILTER,
        place: Side::Right,
        copy: |c| {
            StepCopy::new(
                t("Only pictures"),
                &last_body(c, t("Choose Images to see just pictures.")),
            )
            .success(t("These are your pictures."))
        },
        setup: |app, ctx| app.picture_base(ctx),
        show_me: Some(|app, _| app.choose(NavTarget::Filter(Filter::Images))),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ files

/// `files`: Copied files (practice, 3 steps; revision 3). Offered the first time History shows
/// files copied in a file manager (§3.6). In practice mode Reveal, Copy path and Check files
/// open and copy nothing (`use_files`), and a practice pick writes nothing to the clipboard
/// (§4.3).
pub static FILES: Tour = Tour {
    id: TourId::Files,
    title: || t("Copied files"),
    rev: 3,
    sandbox: SandboxKind::Practice,
    offer_on: Some(Trigger::FirstFiles),
    steps: &FILES_STEPS,
};

/// The sidebar's Files filter, or in the narrow layout the filter button.
const FILES_FILTER: &[Anchor] = &[
    Anchor::SidebarFilter(Filter::Files),
    Anchor::NarrowFilterButton,
];

static FILES_STEPS: [Step; 3] = [
    Step {
        key: "files-too",
        anchor: &[Anchor::HistoryRow(TARGET)],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Files too"),
                t(
                    "Files you copy in your file manager show up as one item. ClipCraft keeps where they are, never what is in them.",
                ),
            )
        },
        setup: |app, ctx| app.files_base(ctx),
        ..Step::BLANK
    },
    Step {
        key: "find-them",
        anchor: &[Anchor::DetailFiles],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                t("Find them again"),
                t(
                    "Reveal shows them in your file manager, Copy path copies where they are, and Check files says which are still there.",
                ),
            )
        },
        setup: |app, ctx| app.files_base(ctx),
        ..Step::BLANK
    },
    Step {
        key: "only-files",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::FilterChosen(Some(Filter::Files))),
        anchor: FILES_FILTER,
        place: Side::Right,
        copy: |c| {
            StepCopy::new(
                t("Only files"),
                &last_body(c, t("Choose Files to see just the files you copied.")),
            )
            .success(t("These are the files you copied."))
        },
        setup: |app, ctx| app.files_base(ctx),
        show_me: Some(|app, _| app.choose(NavTarget::Filter(Filter::Files))),
        ..Step::BLANK
    },
];

impl ShelfApp {
    /// History, the whole list, with `id` selected as the step's target.
    pub(super) fn history_target(&mut self, ctx: &egui::Context, id: Option<u64>) {
        self.welcome_base(ctx, false);
        self.whole_list();
        self.tour_select(id);
    }

    /// K1's item: a temporary password-like sample (not the card number the `temporary` tour
    /// uses), else any temporary text, else the first plain text.
    pub(super) fn secret_sample(&self) -> Option<u64> {
        let s = self.store.lock_or_recover();
        let all = s.ordered();
        let temporary = |c: &&&crate::store::Clip| c.expires_at.is_some() && c.text().is_some();
        all.iter()
            .filter(temporary)
            .find(|c| {
                c.sensitive
                    .is_some_and(|k| k != crate::store::Sensitive::Card)
            })
            .or_else(|| all.iter().find(temporary))
            .or_else(|| {
                all.iter()
                    .find(|c| c.text().is_some() && c.sensitive.is_none())
            })
            .map(|c| c.id)
    }

    /// Where K3–K5 start: Secrets, with the newest secret (the one saved in K1, else a
    /// sample) selected as the step's target and hidden.
    pub(super) fn secrets_base(&mut self, ctx: &egui::Context) {
        self.welcome_base(ctx, false);
        self.tab = Tab::Secrets;
        self.secrets.dialog = None;
        self.secrets.revealed = None;
        self.secrets.search.clear();
        let id = self
            .store
            .lock_or_recover()
            .secrets
            .iter()
            .map(|x| x.id)
            .max();
        self.secrets.selected = id;
        self.shell.scroll_to_sel = true;
        if let Some(run) = &mut self.tours.run {
            run.set_target(id);
        }
    }

    /// Where the `snippets` steps start: the Snippets screen, with no pop-up, dialog or
    /// folder pop-over open.
    pub(super) fn snippets_base(&mut self, ctx: &egui::Context) {
        self.welcome_base(ctx, false);
        self.tab = Tab::Snippets;
        self.snippets.search.clear();
        crate::snippets_ui::set_popover_open(ctx, false);
    }

    /// G3–G4's snippet, selected in its folder: the newest one made during the tour, else
    /// the first sample text snippet.
    pub(super) fn tour_snippet(&mut self) {
        let found = {
            let s = self.store.lock_or_recover();
            let text: Vec<(u64, u64)> = s
                .folders
                .iter()
                .flat_map(|f| {
                    f.snippets
                        .iter()
                        .filter(|sn| sn.image.is_none())
                        .map(move |sn| (f.id, sn.id))
                })
                .collect();
            text.iter()
                .filter(|(_, id)| !self.is_sample(*id))
                .max_by_key(|(_, id)| *id)
                .or(text.first())
                .copied()
        };
        if let Some((folder, id)) = found {
            self.snippets.all = false;
            self.snippets.sel_folder = Some(folder);
            self.snippets.sel_snippet = Some(id);
            self.shell.scroll_to_sel = true;
        }
    }

    /// G3's Show me: {date} at the end of the step's snippet, as the Insert picker puts it there
    /// when the text was never clicked.
    pub(super) fn insert_sample_date(&mut self) {
        let Some(id) = self.snippets.sel_snippet else {
            return;
        };
        let mut s = self.store.lock_or_recover();
        if let Some(sn) = s
            .folders
            .iter_mut()
            .flat_map(|f| f.snippets.iter_mut())
            .find(|sn| sn.id == id)
        {
            let sep = if sn.content.is_empty() || sn.content.ends_with(' ') {
                ""
            } else {
                " "
            };
            sn.content = format!("{}{sep}{{date}}", sn.content);
        }
        s.touch();
    }

    /// The `detail` tour's code: the sample SQL query, else the first plain text that reads
    /// as code, else the first plain text.
    pub(super) fn code_sample(&self) -> Option<u64> {
        self.welcome_plain_item(|c| c.text().is_some_and(|t| t.starts_with("SELECT")))
            .or_else(|| {
                self.welcome_plain_item(|c| c.text().and_then(crate::code::detect).is_some())
            })
            .or_else(|| self.welcome_plain_item(|_| true))
    }

    /// The language to show item `id` as: the one it reads as, else SQL (the sample is a
    /// query).
    pub(super) fn sample_lang(&self, id: u64) -> crate::code::Lang {
        self.store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.text().and_then(crate::code::detect))
            .unwrap_or(crate::code::Lang::Sql)
    }

    /// Where the `pictures` steps start: History with the sample picture selected as the
    /// step's target.
    pub(super) fn picture_base(&mut self, ctx: &egui::Context) {
        let id = self
            .store
            .lock_or_recover()
            .ordered()
            .into_iter()
            .find(|c| c.is_image())
            .map(|c| c.id);
        self.history_target(ctx, id);
    }
    /// Where the `files` steps start: History with the sample of copied files selected as the
    /// step's target.
    pub(super) fn files_base(&mut self, ctx: &egui::Context) {
        let id = self
            .store
            .lock_or_recover()
            .ordered()
            .into_iter()
            .find(|c| c.files().is_some())
            .map(|c| c.id);
        self.history_target(ctx, id);
    }
}
