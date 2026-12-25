//! The welcome tour (T4, §7.3): the first six steps, started only by the welcome sheet.

use crate::app::{How, Pick, ShelfApp, Tab};
use crate::hotkeys::HotAction;
use crate::i18n::{t, tf};
use crate::popup::PopupTab;
use crate::sync::LockExt;
use crate::tour_ui::{Anchor, Side, TARGET};
use crate::tours::{
    CardAction, Ctx, EventMatch, IdMatch, NotSaved, PickResult, Run, SandboxKind, Step, StepCopy,
    StepKind, Tour, TourId, Wait,
};
use eframe::egui;

// ------------------------------------------------------------------ welcome (§7.3)

/// `welcome`: Welcome to ClipCraft (practice, 6 steps, about 1 minute). The welcome sheet's
/// "Show me around" starts it, and only that (Q1).
pub static WELCOME: Tour = Tour {
    id: TourId::Welcome,
    title: || t("Welcome to ClipCraft"),
    rev: 1,
    sandbox: SandboxKind::Practice,
    offer_on: None,
    steps: &WELCOME_STEPS,
};

/// W3 waits for the shortcut, or for the pop-up however it opened.
const OPENED: &[EventMatch] = &[
    EventMatch::HotkeyPressed(Some(HotAction::History)),
    EventMatch::PopupOpened(None),
];

static WELCOME_STEPS: [Step; 6] = [
    // W1
    Step {
        key: "history",
        anchor: &[Anchor::HistoryList],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("This is your history"),
                t(
                    "Everything you copy shows up here, newest first. For this tour you'll practise with sample items.",
                ),
            )
        },
        setup: |app, ctx| app.welcome_base(ctx, false),
        ..Step::BLANK
    },
    // W2
    Step {
        key: "copy-something",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::CopySaved),
        anchor: &[Anchor::HistoryList],
        place: Side::Right,
        copy: copy_something,
        setup: |app, ctx| app.welcome_base(ctx, false),
        show_me: Some(|app, _| app.welcome_sample_copy()),
        ..Step::BLANK
    },
    // W3
    Step {
        key: "open-anywhere",
        kind: StepKind::Do,
        wait: Wait::Any(OPENED),
        anchor: &[Anchor::StatusHotkey],
        place: Side::Above,
        copy: open_anywhere,
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            // With no shortcut set there is nothing to press: the step only says where to set
            // one, as a Look step would.
            let no_shortcut = app
                .store
                .lock_or_recover()
                .settings
                .hotkey_history
                .is_empty();
            if no_shortcut && let Some(run) = &mut app.tours.run {
                run.show_done();
            }
        },
        show_me: Some(|app, ctx| {
            let c = crate::tour_ui::copy_ctx(app);
            if c.opens_window && !c.shortcuts_off {
                // What the shortcut does in full-window mode.
                app.tab = Tab::History;
                app.history.focus_search = true;
            } else {
                app.open_popup(ctx, PopupTab::History);
            }
        }),
        ..Step::BLANK
    },
    // W4
    Step {
        key: "pick-one",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Picked {
            how: None,
            kind: None,
        }),
        // The pop-up's list, or History's in full-window mode (and once the pick put the
        // full window back).
        anchor: &[Anchor::PopupList, Anchor::HistoryList],
        place: Side::Right,
        copy: pick_one,
        setup: |app, ctx| {
            let popup = !crate::tour_ui::copy_ctx(app).opens_window;
            app.welcome_base(ctx, popup);
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.welcome_plain_item(|_| true) {
                app.pick(ctx, Pick::Clip(id), How::Use);
            }
        }),
        ..Step::BLANK
    },
    // W5
    Step {
        key: "pin",
        kind: StepKind::Do,
        // Any pin of any item counts (§3.3); the target is what the ring points at.
        wait: Wait::Event(EventMatch::Pinned(IdMatch::Any)),
        // The detail panel's pin first: the row's own pin shows only on hover or focus, and a
        // ring that jumps to it as the pointer passes would move the card too.
        anchor: &[Anchor::DetailPin, Anchor::RowPin(TARGET)],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(
                t("Keep what you reuse"),
                t("Pin an item to keep it at the top."),
            )
            .try_it(
                t("Try it: click the pin, or press"),
                &[c.cmd.to_string(), "P".into()],
            )
            .success(t("Pinned. It stays at the top."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            let id = app.welcome_plain_item(|c| !c.pinned);
            if let Some(id) = id {
                app.history.selected = Some(id);
                app.shell.scroll_to_sel = true;
            }
            if let Some(run) = &mut app.tours.run {
                run.set_target(id);
            }
        },
        show_me: Some(|app, _| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.toggle_pin(id);
            }
        }),
        ..Step::BLANK
    },
    // W6
    Step {
        key: "help",
        // The status bar's Help button, which opens the hub (Settings → Help).
        anchor: &[Anchor::StatusHelpButton],
        place: Side::Above,
        copy: |c| {
            let find = match crate::keymap::shown("window.help") {
                Some(keys) => crate::i18n::tf(
                    "Every part of ClipCraft has a short tour like this one. Find them here, or press {}.",
                    &[&keys],
                ),
                None => {
                    t("Every part of ClipCraft has a short tour like this one. Find them here.")
                        .to_string()
                }
            };
            // The last card of a practice tour says this once (§4.4).
            let body = if c.copied_during_tour {
                format!(
                    "{find} {}",
                    t("Things you copied during the tour are in your history as usual.")
                )
            } else {
                find.clone()
            };
            StepCopy::new(t("Help is always here"), &body)
                .finish(t("See all tours"), CardAction::OpenHub)
        },
        setup: |app, ctx| app.welcome_base(ctx, false),
        ..Step::BLANK
    },
];

/// W2's words: the plain step, or why the copy it saw wasn't saved (paused: with Resume, and
/// pointing at the saving switch), and the success line for a copy that was already there.
pub(super) fn copy_something(c: &Ctx) -> StepCopy {
    let title = t("Copy something");
    let note = c.copy.filter(|n| !n.saved);
    match note.and_then(|n| n.reason) {
        // Paused, and still: once saving is back on, the step reads as before.
        Some(NotSaved::Paused) if c.paused => {
            return StepCopy::new(title, t("Saving is paused, so that copy wasn't saved."))
                .try_it(t("Resume saving, then copy some text again."), &[])
                .action(t("Resume"), CardAction::ResumeSaving)
                .anchor(&[Anchor::SavingSwitch]);
        }
        Some(NotSaved::Paused) | None => {}
        Some(why) => {
            let because = match why {
                NotSaved::ExcludedApp => t("it came from an app you excluded"),
                NotSaved::ShortLived => t("the app marked it as short-lived"),
                NotSaved::OtherDevice => t("it came from another device"),
                NotSaved::IgnoreNext => t("Ignore next copy was on"),
                NotSaved::Rules | NotSaved::Paused => t("it matched one of your rules"),
            };
            return StepCopy::new(
                title,
                &tf(
                    "ClipCraft saw that copy but didn't save it, because {}.",
                    &[&because],
                ),
            )
            .try_it(t("Try it: copy something else."), &[]);
        }
    }
    let recopy = c.copy.is_some_and(|n| n.saved && n.recopy);
    StepCopy::new(
        title,
        t("Switch to any app and copy a few words, as you always do. Then come back."),
    )
    .try_it(t("Try it: copy some text in another app."), &[])
    .success(if recopy {
        t("Got it. It was already in your history, so it moved to the top.")
    } else {
        t("Got it. Your copy is at the top.")
    })
}

/// W3's words: press the shortcut; or, with shortcuts unavailable, Show me opens the pop-up;
/// or, with no shortcut set, where to set one (the step is then done as it starts).
pub(super) fn open_anywhere(c: &Ctx) -> StepCopy {
    let title = t("Open it from anywhere");
    if c.hotkey.is_empty() {
        return StepCopy::new(
            title,
            t("You haven't set a shortcut yet. Set one in Settings → Shortcuts."),
        );
    }
    if c.shortcuts_off {
        return StepCopy::new(
            title,
            t("Shortcuts can't be set up in this session, so use the window instead."),
        )
        .try_it(t("Try it: click Show me to open the pop-up."), &[])
        .success(t("That's the pop-up. It opens wherever you are."));
    }
    StepCopy::new(
        title,
        t("This shortcut opens ClipCraft from any app. It works here too."),
    )
    .try_it(t("Try it: press"), &c.hotkey)
    .success(if c.opens_window {
        t("That's it. It brings ClipCraft up wherever you are.")
    } else {
        t("That's the pop-up. It opens wherever you are.")
    })
}

/// W4's words: the success line says what choosing does outside the tour.
pub(super) fn pick_one(c: &Ctx) -> StepCopy {
    StepCopy::new(
        t("Pick one"),
        &tf(
            "Use {} and press {}, or click an item. Nothing is pasted while you practise.",
            &[
                &crate::keymap::pair_or_none("list.up", "list.down"),
                &crate::keymap::key_or_none("list.use"),
            ],
        ),
    )
    .success(match c.pick {
        PickResult::Pastes => {
            t("Done. Outside the tour, ClipCraft pastes it into the app you were in.")
        }
        PickResult::Blocked => t(
            "Done. Outside the tour it's copied, and you press ⌘V. To let ClipCraft paste, allow it in System Settings → Privacy & Security.",
        ),
        PickResult::Copies => t("Done. Outside the tour it's copied, so you can paste it yourself."),
    })
}

impl ShelfApp {
    /// Where every welcome step starts: History in the full window, or the pop-up (W4), with
    /// no dialog open.
    pub(super) fn welcome_base(&mut self, ctx: &egui::Context, popup: bool) {
        if popup {
            if self.popup.open.is_none() {
                self.open_popup(ctx, PopupTab::History);
            }
        } else if self.popup.open.is_some() {
            self.restore_full_layout(ctx);
        }
        self.tab = Tab::History;
        self.dialogs.confirm_clear = false;
    }

    /// The first plain text item (not hidden, not a secret) that `want` accepts.
    pub(super) fn welcome_plain_item(
        &self,
        want: impl Fn(&crate::store::Clip) -> bool,
    ) -> Option<u64> {
        self.store
            .lock_or_recover()
            .ordered()
            .into_iter()
            .find(|c| c.text().is_some() && c.sensitive.is_none() && want(c))
            .map(|c| c.id)
    }

    /// W2's Show me: a copy "from another app", put at the top of the practice list (never
    /// the real one: only practice mode runs this step) and selected.
    pub(super) fn welcome_sample_copy(&mut self) {
        if !self.practising() {
            return;
        }
        let id = {
            let mut s = self.store.lock_or_recover();
            s.add_text(t("A few words you copied in another app").to_string());
            s.clips.first().map(|c| c.id)
        };
        if let Some(id) = id {
            if let Some(p) = &mut self.practice {
                p.samples.insert(id);
            }
            self.history.selected = Some(id);
            self.shell.scroll_to_sel = true;
        }
    }
}
