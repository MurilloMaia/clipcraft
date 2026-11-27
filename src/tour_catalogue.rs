//! The tours themselves (docs/specs/tours.md §7.3, §7.4): each tour's steps, what they point
//! at, what they wait for, their setup and Show me, and their words for each system and state.
//!
//! The types are `tours.rs`, the overlay that shows a step is `tour_ui.rs`, and a practice tour
//! runs in practice mode (`practice.rs`), so every setup and Show me here acts on the practice
//! store. The welcome tour (T4), batch A (T7: popup, history, search, pins, temporary) and
//! batch B (T8: secrets, snippets, delete, detail, pictures) exist so far; T9 adds the others.
//!
//! Every visible word goes through `t` or `tf` at the call, so `i18n_check` sees it (§7.1).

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
    CardAction, Ctx, EventMatch, IdMatch, NotSaved, PickResult, Run, SandboxKind, Step, StepCopy,
    StepKind, Tour, TourId, Trigger, Wait,
};
use eframe::egui;

/// Every tour of the catalogue, in the §2.1 rank.
pub static TOURS: [&Tour; 11] = [
    &WELCOME, &POPUP, &HISTORY, &SEARCH, &PINS, &TEMPORARY, &SECRETS, &SNIPPETS, &DELETE, &DETAIL,
    &PICTURES,
];

/// Every tour the app can offer or open, in the §2.1 rank: the catalogue's and, in tests, the
/// ones a test added (`tests::add_test_tour`), which stand in for a catalogue tour of the
/// same key.
pub fn tours() -> Vec<&'static Tour> {
    #[allow(unused_mut, reason = "tests add their own tours")]
    let mut all: Vec<&'static Tour> = Vec::new();
    #[cfg(test)]
    tests::EXTRA.with(|e| all.extend(e.borrow().iter().copied()));
    for t in TOURS {
        if !all.iter().any(|a| a.id == t.id) {
            all.push(t);
        }
    }
    let rank = |t: &&Tour| TourId::ALL.iter().position(|id| *id == t.id);
    all.sort_by_key(rank);
    all
}

/// The tour `id`, if the catalogue has it (yet: T7–T9 add most of them).
pub fn find(id: TourId) -> Option<&'static Tour> {
    tours().into_iter().find(|t| t.id == id)
}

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
            let find = if c.mac {
                t(
                    "Every part of ClipCraft has a short tour like this one. Find them here, or press ⌘?.",
                )
            } else {
                t(
                    "Every part of ClipCraft has a short tour like this one. Find them here, or press F1.",
                )
            };
            // The last card of a practice tour says this once (§4.4).
            let body = if c.copied_during_tour {
                format!(
                    "{find} {}",
                    t("Things you copied during the tour are in your history as usual.")
                )
            } else {
                find.to_string()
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
fn copy_something(c: &Ctx) -> StepCopy {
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
fn open_anywhere(c: &Ctx) -> StepCopy {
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
fn pick_one(c: &Ctx) -> StepCopy {
    StepCopy::new(
        t("Pick one"),
        t("Use ↑ ↓ and press ⏎, or click an item. Nothing is pasted while you practise."),
    )
    .success(match c.pick {
        PickResult::Pastes => {
            t("Done. Outside the tour, ClipCraft pastes it into the app you were in.")
        }
        PickResult::Blocked => t(
            "Done. Outside the tour it's copied, and you press ⌘V. To let ClipCraft paste, allow it in Accessibility.",
        ),
        PickResult::Copies => t("Done. Outside the tour it's copied, so you can paste it yourself."),
    })
}

impl ShelfApp {
    /// Where every welcome step starts: History in the full window, or the pop-up (W4), with
    /// no dialog open.
    fn welcome_base(&mut self, ctx: &egui::Context, popup: bool) {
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
    fn welcome_plain_item(&self, want: impl Fn(&crate::store::Clip) -> bool) -> Option<u64> {
        self.store
            .lock_or_recover()
            .ordered()
            .into_iter()
            .find(|c| c.text().is_some() && c.sensitive.is_none() && want(c))
            .map(|c| c.id)
    }

    /// W2's Show me: a copy "from another app", put at the top of the practice list (never
    /// the real one: only practice mode runs this step) and selected.
    fn welcome_sample_copy(&mut self) {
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

// ------------------------------------------------------------------ batch A (§7.3, T7)

/// The final card of a practice tour says once that real copies are kept (§4.4).
fn last_body(c: &Ctx, body: &str) -> String {
    if c.copied_during_tour {
        format!(
            "{body} {}",
            t("Things you copied during the tour are in your history as usual.")
        )
    } else {
        body.to_string()
    }
}

/// The pop-up steps are shown only when the shortcut opens the pop-up (§7.3: in full-window
/// mode `popup` skips P2 and P3).
fn opens_popup(c: &Ctx) -> bool {
    !c.opens_window
}

// ------------------------------------------------------------------ popup

/// `popup`: Open from any app (practice, 4 steps). Offered the first time the pop-up opens
/// while the welcome tour isn't done (§3.6).
pub static POPUP: Tour = Tour {
    id: TourId::Popup,
    title: || t("Open from any app"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: Some(Trigger::FirstPopup),
    steps: &POPUP_STEPS,
};

/// P1 waits for the shortcut, or for the pop-up on History however it opened.
const POPUP_OPENED: &[EventMatch] = &[
    EventMatch::HotkeyPressed(Some(HotAction::History)),
    EventMatch::PopupOpened(Some(PopupTab::History)),
];

static POPUP_STEPS: [Step; 4] = [
    // P1
    Step {
        key: "open-popup",
        kind: StepKind::Do,
        wait: Wait::Any(POPUP_OPENED),
        anchor: &[Anchor::StatusHotkey],
        place: Side::Above,
        copy: open_popup_copy,
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            // With no shortcut set there is nothing to press: the step only says where to set
            // one, as in the welcome tour (W3).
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
                app.tab = Tab::History;
                app.history.focus_search = true;
            } else {
                app.open_popup(ctx, PopupTab::History);
            }
        }),
        ..Step::BLANK
    },
    // P2
    Step {
        key: "type-to-find",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::SearchTyped { min_len: 2 }),
        // The search field, or the list when the field is hidden (typing still filters it).
        anchor: &[Anchor::PopupSearch, Anchor::PopupList],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Type to find"),
                t("Just start typing. You don't need to click the search field."),
            )
            .try_it(t("Try it: type “meet”."), &[])
            .success(t("Only matching items are left."))
        },
        setup: |app, ctx| app.popup_step_base(ctx),
        show_me: Some(|app, _| {
            if let Some(p) = &mut app.popup.open {
                p.search = "meet".into();
                p.sel = 0;
            }
        }),
        when: opens_popup,
    },
    // P3
    Step {
        key: "snippets-tab",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::PopupTabChanged(Some(PopupTab::Snippets))),
        anchor: &[Anchor::PopupTabs],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Snippets are one key away"),
                t("Press ⇥ to switch between History and Snippets."),
            )
            .try_it(t("Try it: press"), &["⇥".to_string()])
            .success(t("These are your Snippets. Press ⇥ to go back."))
        },
        setup: |app, ctx| app.popup_step_base(ctx),
        show_me: Some(|app, _| {
            if let Some(p) = &mut app.popup.open {
                p.tab = PopupTab::Snippets;
                p.folder = None;
                p.sel = 0;
            }
        }),
        when: opens_popup,
    },
    // P4
    Step {
        key: "paste-or-copy",
        kind: StepKind::Do,
        // Copy only is what the step asks for, but any pick counts (§3.3).
        wait: Wait::Event(EventMatch::Picked {
            how: None,
            kind: None,
        }),
        anchor: &[Anchor::PopupList, Anchor::HistoryList],
        place: Side::Right,
        copy: paste_or_copy,
        setup: |app, ctx| {
            if crate::tour_ui::copy_ctx(app).opens_window {
                app.welcome_base(ctx, false);
                app.whole_list();
            } else {
                app.popup_step_base(ctx);
            }
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.welcome_plain_item(|_| true) {
                app.pick(ctx, Pick::Clip(id), How::CopyOnly);
            }
        }),
        ..Step::BLANK
    },
];

/// P1's words: as W3's, for the pop-up.
fn open_popup_copy(c: &Ctx) -> StepCopy {
    let title = t("Open the pop-up");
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
        .success(t("Here it is."));
    }
    if c.opens_window {
        return StepCopy::new(
            title,
            t("Your shortcut opens the full window. You can change that in Settings → General."),
        )
        .try_it(t("Try it: press"), &c.hotkey)
        .success(t("That's it. It brings ClipCraft up wherever you are."));
    }
    StepCopy::new(
        title,
        t("Press the shortcut in any app. The pop-up opens where your pointer is."),
    )
    .try_it(t("Try it: press"), &c.hotkey)
    .success(t("Here it is."))
}

/// P4's words: what ⏎ and Copy only do, and what the pick was.
fn paste_or_copy(c: &Ctx) -> StepCopy {
    let (body, keys) = if c.pick == PickResult::Copies {
        (
            t("⏎ copies it, so you can paste it yourself.").to_string(),
            vec!["⏎".to_string()],
        )
    } else {
        (
            tf(
                "⏎ pastes into the app you were in. {} only copies it, so you can paste it yourself.",
                &[&crate::theme::sc("⌘", "⏎")],
            ),
            vec![c.cmd.to_string(), "⏎".to_string()],
        )
    };
    StepCopy::new(t("Paste, or just copy"), &last_body(c, &body))
        .try_it(t("Try it: press"), &keys)
        .success(match c.picked {
            Some(How::CopyOnly) => t("Copied only (practice: nothing was copied)."),
            _ => t("Done (practice: nothing was pasted)."),
        })
}

// ------------------------------------------------------------------ history

/// `history`: Use an item (practice, 4 steps).
pub static HISTORY: Tour = Tour {
    id: TourId::History,
    title: || t("Use an item"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: None,
    steps: &HISTORY_STEPS,
};

static HISTORY_STEPS: [Step; 4] = [
    // H1
    Step {
        key: "choose-item",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Selected(IdMatch::Any)),
        anchor: &[Anchor::HistoryList],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Choose an item"),
                t("Click an item, or move with ↑ ↓. Its details show on the right."),
            )
            .success(t("That's the detail panel."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
        },
        show_me: Some(|app, _| {
            let id = app.list_order().get(1).copied();
            app.tour_select(id);
        }),
        ..Step::BLANK
    },
    // H2
    Step {
        key: "use-it",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Picked {
            how: Some(How::Use),
            kind: None,
        }),
        anchor: &[Anchor::DetailPaste],
        place: Side::Left,
        copy: |c| {
            let body = if c.pick == PickResult::Copies {
                t(
                    "Press ⏎, double-click, or click Copy. ClipCraft copies it, so you can paste it yourself.",
                )
            } else {
                t(
                    "Press ⏎, double-click, or click Paste. ClipCraft steps aside and pastes it into the app you were in.",
                )
            };
            StepCopy::new(t("Use it"), body).success(t("Done (practice: nothing was pasted)."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            // The item chosen in H1, if it is plain text, or else the first that is.
            let chosen = app.history.selected;
            let id = app
                .welcome_plain_item(|c| Some(c.id) == chosen)
                .or_else(|| app.welcome_plain_item(|_| true));
            app.tour_select(id);
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.pick(ctx, Pick::Clip(id), How::Use);
            }
        }),
        ..Step::BLANK
    },
    // H3
    Step {
        key: "quick-numbers",
        kind: StepKind::Do,
        // ⌘3 is what the step asks for; any use counts (§3.3).
        wait: Wait::Event(EventMatch::Picked {
            how: None,
            kind: None,
        }),
        anchor: &[Anchor::HistoryRow(TARGET)],
        place: Side::Right,
        copy: |c| {
            StepCopy::new(
                t("Quick numbers"),
                &tf(
                    "The first nine items have numbers. {} uses one straight away.",
                    &[&crate::theme::sc("⌘", "1–9")],
                ),
            )
            .try_it(t("Try it: press"), &[c.cmd.to_string(), "3".into()])
            .success(t("Item 3, used."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            let id = app.list_order().get(2).copied();
            app.tour_select(id);
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.pick(ctx, Pick::Clip(id), How::Use);
            }
        }),
        ..Step::BLANK
    },
    // H4
    Step {
        key: "every-key",
        anchor: &[Anchor::StatusKeysButton],
        place: Side::Above,
        copy: |c| {
            let body = tf(
                "Hold {} on any screen to see the keys for its buttons.",
                &[&c.cmd],
            );
            StepCopy::new(t("Every key, on screen"), &last_body(c, &body))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
        },
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ search

/// `search`: Search and filters (practice, 4 steps).
pub static SEARCH: Tour = Tour {
    id: TourId::Search,
    title: || t("Search and filters"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: None,
    steps: &SEARCH_STEPS,
};

/// S3 and N3: the sidebar's filter, or in the narrow layout the filter button beside the
/// search field.
const PINNED_FILTER: &[Anchor] = &[
    Anchor::SidebarFilter(Filter::Pinned),
    Anchor::NarrowFilterButton,
];

static SEARCH_STEPS: [Step; 4] = [
    // S1
    Step {
        key: "search",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::SearchTyped { min_len: 2 }),
        anchor: &[Anchor::HistorySearch],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Search"),
                t("Type a few letters. The list keeps only what matches."),
            )
            .try_it(
                &tf(
                    "Try it: press {} and type “order”.",
                    &[&crate::theme::sc("⌘", "F")],
                ),
                &[],
            )
            .success(t("Found it."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
        },
        show_me: Some(|app, _| {
            app.history.search = "order".into();
            app.history.selected = None;
        }),
        ..Step::BLANK
    },
    // S2
    Step {
        key: "letters-in-order",
        anchor: &[Anchor::HistorySearch],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Letters in order work too"),
                t(
                    "Smart search also finds “meeting” when you type “mtng”. You can change how search works in Settings → General.",
                ),
            )
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            // Shown in the list, where the person's search mode finds it that way.
            let mode = app.store.lock_or_recover().settings.search_mode;
            if matches!(
                mode,
                crate::store::SearchMode::Mixed | crate::store::SearchMode::Fuzzy
            ) {
                app.history.search = "mtng".into();
            }
        },
        ..Step::BLANK
    },
    // S3
    Step {
        key: "one-kind",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::FilterChosen(None)),
        anchor: PINNED_FILTER,
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Show one kind"),
                t("Choose Pinned, Images or another kind to see only those items."),
            )
            .success(t(
                "Now you only see one kind. Choose All to see everything.",
            ))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
        },
        show_me: Some(|app, _| app.choose(NavTarget::Filter(Filter::Pinned))),
        ..Step::BLANK
    },
    // S4
    Step {
        key: "clear-it",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::SearchCleared),
        anchor: &[Anchor::HistorySearch],
        place: Side::Right,
        copy: |c| {
            StepCopy::new(
                t("Clear it"),
                &last_body(c, t("Press Esc, or click ×, to see everything again.")),
            )
            .success(t("Back to the whole list."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.history.filter = Filter::All;
            // Something to clear, with the keyboard in the field: Esc clears it there.
            if app.history.search.trim().is_empty() {
                app.history.search = "order".into();
            }
            app.history.focus_search = true;
            app.tours.keep_app_focus = true;
        },
        show_me: Some(|app, _| {
            app.history.search.clear();
            app.history.selected = None;
        }),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ pins

/// `pins`: Pin what you reuse (practice, 3 steps).
pub static PINS: Tour = Tour {
    id: TourId::Pins,
    title: || t("Pin what you reuse"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: None,
    steps: &PINS_STEPS,
};

static PINS_STEPS: [Step; 3] = [
    // N1
    Step {
        key: "pick-reused",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Selected(IdMatch::Target)),
        anchor: &[Anchor::HistoryRow(TARGET)],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                t("Pick something you reuse"),
                t("Choose the meeting notes."),
            )
            .success(t("Selected."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            // The meeting notes, pinned or not (choosing is the step), else the first plain
            // item. Pointed at, not chosen: something else is selected.
            let id = app
                .welcome_plain_item(|c| c.text().is_some_and(|t| t.starts_with("Meeting notes")))
                .or_else(|| app.welcome_plain_item(|_| true));
            app.history.selected = app.welcome_plain_item(|c| Some(c.id) != id);
            app.shell.scroll_to_sel = true;
            if let Some(run) = &mut app.tours.run {
                run.set_target(id);
            }
        },
        show_me: Some(|app, _| {
            let id = app.tours.run.as_ref().and_then(Run::target);
            app.tour_select(id);
        }),
        ..Step::BLANK
    },
    // N2
    Step {
        key: "pin-it",
        kind: StepKind::Do,
        // Any pin of any item counts (§3.3).
        wait: Wait::Event(EventMatch::Pinned(IdMatch::Any)),
        anchor: &[Anchor::DetailPin, Anchor::RowPin(TARGET)],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(
                t("Pin it"),
                t("Pinned items stay at the top, and Clear history can keep them."),
            )
            .try_it(
                t("Try it: click the pin, or press"),
                &[c.cmd.to_string(), "P".into()],
            )
            .success(t("Pinned. It moved to the top."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
            let id = app.reused_sample();
            app.tour_select(id);
        },
        show_me: Some(|app, _| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.toggle_pin(id);
            }
        }),
        ..Step::BLANK
    },
    // N3
    Step {
        key: "all-pins",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::FilterChosen(Some(Filter::Pinned))),
        anchor: PINNED_FILTER,
        place: Side::Right,
        copy: |c| {
            let body = tf(
                "The Pinned list shows only pinned items. Press {} again to unpin.",
                &[&crate::theme::sc("⌘", "P")],
            );
            StepCopy::new(t("All your pins"), &last_body(c, &body))
                .success(t("These are your pinned items."))
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.whole_list();
        },
        show_me: Some(|app, _| app.choose(NavTarget::Filter(Filter::Pinned))),
        ..Step::BLANK
    },
];

// ------------------------------------------------------------------ temporary

/// `temporary`: Passwords that clean up after themselves (practice, 4 steps). Offered the
/// first time History shows a temporary item (§3.6).
pub static TEMPORARY: Tour = Tour {
    id: TourId::Temporary,
    title: || t("Passwords that clean up after themselves"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: Some(Trigger::FirstTemporary),
    steps: &TEMPORARY_STEPS,
};

static TEMPORARY_STEPS: [Step; 4] = [
    // T1
    Step {
        key: "spotted",
        anchor: &[Anchor::HistoryRow(TARGET)],
        place: Side::Right,
        copy: |c| {
            let body = match &c.privacy_note {
                // Spotting off, or sensitive text kept or never saved: the welcome's words
                // for that setting (§7.3).
                Some(note) => note.clone(),
                None => tf(
                    "When you copy a card number, password or key, ClipCraft hides it and removes it after {} s. It's never saved to disk. Watch the sample password: it removes itself in a moment.",
                    &[&c.ttl_secs],
                ),
            };
            StepCopy::new(t("Spotted and hidden"), &body)
        },
        setup: |app, ctx| app.temporary_base(ctx),
        ..Step::BLANK
    },
    // T2
    Step {
        key: "peek",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Revealed(IdMatch::Any)),
        anchor: &[Anchor::DetailReveal],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(t("Peek at it"), t("Show reveals it for a few seconds."))
                .try_it(
                    t("Try it: click Show, or press"),
                    &[c.cmd.to_string(), "I".into()],
                )
                .success(t("It hides again by itself."))
        },
        setup: |app, ctx| {
            app.temporary_base(ctx);
            // Hidden again, so there is something to show.
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.history.reveal.remove(&id);
            }
        },
        show_me: Some(|app, ctx| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.history.reveal.remove(&id);
                app.toggle_reveal(ctx, id);
            }
        }),
        ..Step::BLANK
    },
    // T3
    Step {
        key: "keep",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Kept(IdMatch::Any)),
        anchor: &[Anchor::DetailKeep],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(
                t("Keep it after all"),
                t("If it isn't secret, Keep makes it a normal item."),
            )
            .try_it(
                t("Try it: click Keep, or press"),
                &[c.cmd.to_string(), "T".into()],
            )
            .success(t("Kept. It won't remove itself now."))
        },
        setup: |app, ctx| {
            app.temporary_base(ctx);
            // Nothing temporary left to keep (kept already, then Back): the step is done.
            if app.tours.run.as_ref().and_then(Run::target).is_none()
                && let Some(run) = &mut app.tours.run
            {
                run.show_done();
            }
        },
        show_me: Some(|app, _| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.toggle_temporary(id);
            }
        }),
        ..Step::BLANK
    },
    // T4
    Step {
        key: "you-decide",
        // Settings → Privacy & secrets in the sidebar; in the narrow layout, Settings itself.
        anchor: &[
            Anchor::SidebarSection(Section::Privacy),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Right,
        copy: |c| {
            StepCopy::new(
                t("You decide"),
                &last_body(
                    c,
                    t("Choose the time, or turn spotting off, in Settings → Privacy & secrets."),
                ),
            )
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.tab = Tab::Settings;
            app.settings.section = Section::Privacy;
        },
        ..Step::BLANK
    },
];

impl ShelfApp {
    /// The whole history list: no search, no filter.
    fn whole_list(&mut self) {
        self.history.search.clear();
        self.history.filter = Filter::All;
    }

    /// The pop-up open on History with an empty search field.
    fn popup_step_base(&mut self, ctx: &egui::Context) {
        self.welcome_base(ctx, true);
        if let Some(p) = &mut self.popup.open {
            p.tab = PopupTab::History;
            p.folder = None;
            p.search.clear();
            p.sel = 0;
            p.focus_search = true;
        }
    }

    /// The items in the order History lists them with no search or filter: pinned first,
    /// then the rest (`history_tab`'s `visible`), so the n-th is the one ⌘n uses.
    fn list_order(&self) -> Vec<u64> {
        let s = self.store.lock_or_recover();
        let all = s.ordered();
        let pinned = all.iter().filter(|c| c.pinned);
        let rest = all.iter().filter(|c| !c.pinned);
        pinned.chain(rest).map(|c| c.id).collect()
    }

    /// Select `id` as the step's target, scrolled into view.
    fn tour_select(&mut self, id: Option<u64>) {
        if let Some(id) = id {
            self.history.selected = Some(id);
            self.shell.scroll_to_sel = true;
        }
        if let Some(run) = &mut self.tours.run {
            run.set_target(id);
        }
    }

    /// The `pins` tour's item: the sample meeting notes while they aren't pinned, else the
    /// first plain item that isn't.
    fn reused_sample(&self) -> Option<u64> {
        self.welcome_plain_item(|c| {
            !c.pinned && c.text().is_some_and(|t| t.starts_with("Meeting notes"))
        })
        .or_else(|| self.welcome_plain_item(|c| !c.pinned))
    }

    /// Where the `temporary` steps start: History, with the sample card number (or else any
    /// temporary text) selected as the step's target. Practice mode keeps the target from
    /// expiring under the step (§4.2).
    fn temporary_base(&mut self, ctx: &egui::Context) {
        self.welcome_base(ctx, false);
        self.whole_list();
        let id = {
            let s = self.store.lock_or_recover();
            let temporary: Vec<&crate::store::Clip> = s
                .ordered()
                .into_iter()
                .filter(|c| c.expires_at.is_some() && c.text().is_some())
                .collect();
            temporary
                .iter()
                .find(|c| c.sensitive == Some(crate::store::Sensitive::Card))
                .or(temporary.first())
                .map(|c| c.id)
        };
        self.tour_select(id);
        if let Some(p) = &mut self.practice {
            p.target = id;
        }
    }
}

// ------------------------------------------------------------------ batch B (§7.3, §7.4, T8)

/// The keycaps for a fixed shortcut, in this system's words (`theme::sc`): "⇧", "⌘", "N" on a
/// Mac, "Ctrl", "Shift", "N" elsewhere.
fn caps(mods: &str, key: &str) -> Vec<String> {
    let shown = crate::theme::sc(mods, key);
    if crate::theme::os() != crate::theme::Os::Mac {
        return shown.split('+').map(str::to_string).collect();
    }
    let mut out: Vec<String> = Vec::new();
    let mut rest = String::new();
    for ch in shown.chars() {
        if rest.is_empty() && "⌃⌥⇧⌘".contains(ch) {
            out.push(ch.to_string());
        } else {
            rest.push(ch);
        }
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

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
                &caps("⌘", "S"),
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
            .try_it(t("Try it: click Secrets, or press"), &caps("⌥⌘", "3"))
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
                t("Folders keep snippets in order. Each folder can have its own shortcut."),
            )
            .try_it(t("Try it: press"), &caps("⇧⌘", "N"))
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
                t("Give it a title and type the text you reuse."),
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
            .try_it(t("Try it: click {date}."), &[])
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
                t("Record a shortcut here to paste this snippet from any app."),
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
fn snippets_anywhere(c: &Ctx) -> StepCopy {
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
                t("Something in your history that shouldn't be there? Delete it."),
            )
            .try_it(t("Try it: click the bin, or press"), &caps("⌘", "⌫"))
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
            .try_it(t("Try it: press"), &clear_caps())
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
            Anchor::SidebarSection(Section::General),
            Anchor::SidebarTab(Tab::Settings),
        ],
        place: Side::Right,
        copy: |c| {
            StepCopy::new(
                t("Clear on a schedule"),
                &last_body(
                    c,
                    t("Settings → General can clear history when you quit, or every day or week."),
                ),
            )
        },
        setup: |app, ctx| {
            app.welcome_base(ctx, false);
            app.tab = Tab::Settings;
            app.settings.section = Section::General;
        },
        ..Step::BLANK
    },
];

/// Clear history's keys as keycaps: ⌥⌘⌫ on a Mac, Ctrl+Shift+Delete elsewhere (F03).
fn clear_caps() -> Vec<String> {
    if crate::theme::os() == crate::theme::Os::Mac {
        caps("⌥⌘", "⌫")
    } else {
        caps("⇧⌘", "Delete")
    }
}

// ------------------------------------------------------------------ detail

/// `detail`: The detail view (practice, 4 steps).
pub static DETAIL: Tour = Tour {
    id: TourId::Detail,
    title: || t("Everything about an item"),
    rev: 2,
    sandbox: SandboxKind::Practice,
    offer_on: None,
    steps: &DETAIL_STEPS,
};

static DETAIL_STEPS: [Step; 4] =
    [
        // E1
        Step {
            key: "everything-about-it",
            anchor: &[Anchor::DetailMeta],
            place: Side::Left,
            copy: |_| {
                StepCopy::new(
                    t("Everything about it"),
                    t("See when you copied it, how often you used it, and where it came from."),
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
                t("More has Save to Secrets, Make temporary, Add to snippets and Show as code."),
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
        // E3
        Step {
            key: "code-as-code",
            kind: StepKind::Do,
            wait: Wait::Event(EventMatch::ShownAsCode(IdMatch::Any)),
            // More, where Show as code is; once it is code, its Language menu.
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
                        &[&crate::theme::sc("⌘", "E")],
                    ),
                    &[],
                )
                .success(t("Coloured. The Language menu changes how it is read."))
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
                .try_it(t("Try it: press"), &caps("⇧⌘", "F"))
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
                t("Copied pictures show up with a preview."),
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

impl ShelfApp {
    /// History, the whole list, with `id` selected as the step's target.
    fn history_target(&mut self, ctx: &egui::Context, id: Option<u64>) {
        self.welcome_base(ctx, false);
        self.whole_list();
        self.tour_select(id);
    }

    /// K1's item: a temporary password-like sample (not the card number the `temporary` tour
    /// uses), else any temporary text, else the first plain text.
    fn secret_sample(&self) -> Option<u64> {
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
    fn secrets_base(&mut self, ctx: &egui::Context) {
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
    fn snippets_base(&mut self, ctx: &egui::Context) {
        self.welcome_base(ctx, false);
        self.tab = Tab::Snippets;
        self.snippets.search.clear();
        crate::snippets_ui::set_popover_open(ctx, false);
    }

    /// G3–G4's snippet, selected in its folder: the newest one made during the tour, else
    /// the first sample text snippet.
    fn tour_snippet(&mut self) {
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

    /// G3's Show me: {date} at the end of the step's snippet, as the Insert chip puts it there
    /// when the text was never clicked.
    fn insert_sample_date(&mut self) {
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
    fn code_sample(&self) -> Option<u64> {
        self.welcome_plain_item(|c| c.text().is_some_and(|t| t.starts_with("SELECT")))
            .or_else(|| {
                self.welcome_plain_item(|c| c.text().and_then(crate::code::detect).is_some())
            })
            .or_else(|| self.welcome_plain_item(|_| true))
    }

    /// The language to show item `id` as: the one it reads as, else SQL (the sample is a
    /// query).
    fn sample_lang(&self, id: u64) -> crate::code::Lang {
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
    fn picture_base(&mut self, ctx: &egui::Context) {
        let id = self
            .store
            .lock_or_recover()
            .ordered()
            .into_iter()
            .find(|c| c.is_image())
            .map(|c| c.id);
        self.history_target(ctx, id);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::tests::{app_frame, test_app};
    use crate::i18n::Language;
    use crate::secrets::Vault;
    use crate::store::Store;
    use crate::tour_ui::tests::{frame, last_hit, size_for};
    use crate::tours::{CopyNote, Input, Phase, Progress, TourEvent};
    use egui::{Vec2, vec2};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    thread_local! {
        /// The tours this test added to the catalogue (each test runs on its own thread).
        pub(crate) static EXTRA: std::cell::RefCell<Vec<&'static Tour>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Add `tour` to the catalogue for this test: how the tours of T7–T9 will plug into the
    /// offers, the hub and the hooks, before they exist.
    pub(crate) fn add_test_tour(tour: &'static Tour) {
        EXTRA.with(|e| e.borrow_mut().push(tour));
    }

    const WIDE: Vec2 = vec2(1100.0, 680.0);
    const NARROW: Vec2 = vec2(760.0, 480.0);

    fn step(key: &str) -> usize {
        WELCOME.steps.iter().position(|s| s.key == key).unwrap()
    }

    /// One frame as the app runs it: practice mode's watch first (it runs in `logic`), then the
    /// screens and the overlay, at the pop-up's size while it is open.
    fn tick(ctx: &egui::Context, app: &mut ShelfApp, window: Vec2) {
        app.practice_logic();
        let size = size_for(app, window);
        app_frame(ctx, app, size, Vec::new());
    }

    fn welcome_at(key: &str) -> (egui::Context, ShelfApp) {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.open_tour_at(&ctx, &WELCOME, step(key), None);
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        (ctx, app)
    }

    fn phase(app: &ShelfApp) -> Phase {
        app.tours.run.as_ref().expect("the tour runs").phase()
    }

    /// The spec's six steps (§7.3), in order, as a practice tour. Their keys are stored for
    /// Resume, so they are pinned here: renaming one loses saved progress.
    #[test]
    fn the_welcome_tour_is_the_specs_six_steps() {
        assert_eq!(WELCOME.key(), "welcome");
        assert_eq!(WELCOME.sandbox, SandboxKind::Practice);
        assert_eq!(WELCOME.rev, 1);
        let keys: Vec<_> = WELCOME.steps.iter().map(|s| s.key).collect();
        assert_eq!(
            keys,
            [
                "history",
                "copy-something",
                "open-anywhere",
                "pick-one",
                "pin",
                "help"
            ]
        );
        let kinds: Vec<_> = WELCOME.steps.iter().map(|s| s.kind).collect();
        use StepKind::{Do, Look};
        assert_eq!(kinds, [Look, Do, Do, Do, Do, Look]);
        // Every Do step can be done for the person (§3.3: there is always a way on).
        for s in WELCOME.steps.iter().filter(|s| s.kind == Do) {
            assert!(s.show_me.is_some(), "{}: Show me", s.key);
        }
        assert!(
            crate::tour_ui::catalogue("welcome")
                .is_some_and(|t| t.id == TourId::Welcome && t.steps.len() == 6),
            "the overlay finds it"
        );
    }

    /// Steps with no anchor (the card centred, §5.2): none so far. Leaving one out of here is
    /// a decision, not an accident.
    const UNANCHORED: &[(&str, &str)] = &[];

    /// One step of `tour` drawn on its own: is its anchor drawn inside the window, and is the
    /// card inside the window and off it (unless docked and compact)? Returns the problems,
    /// and whether the step showed the pop-up.
    fn check_step(
        tour: &'static Tour,
        i: usize,
        lang: Language,
        scale: f32,
        window: Vec2,
        preview: bool,
    ) -> (Vec<String>, bool) {
        let s = &tour.steps[i];
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        {
            let mut st = app.store.lock_or_recover();
            st.settings.language = lang;
            st.settings.ui_scale = scale;
            st.settings.popup_preview = preview;
        }
        app.open_tour_at(&ctx, tour, i, None);
        // Five frames, and more while a row the step scrolled to is still on its way (the list
        // scrolls smoothly, and a test's frames are 1/60 s apart).
        for n in 0..40 {
            tick(&ctx, &mut app, window);
            let copy = (s.copy)(&crate::tour_ui::copy_ctx(&app));
            let target = app.tours.run.as_ref().and_then(Run::target);
            let drawn = crate::tour_ui::step_anchors(s, &copy)
                .iter()
                .any(|a| last_hit(&ctx, a.resolve(target)).is_some());
            if n >= 4 && drawn {
                // Settled: the card follows its anchor a frame later.
                tick(&ctx, &mut app, window);
                break;
            }
        }
        let popup = app.popup.open.is_some();
        let mut bad = Vec::new();
        // In points: the interface size zooms the window's content.
        let bounds = ctx.content_rect();
        let tag = format!(
            "{} {lang:?} ×{scale} {:?} preview {preview}: {}",
            tour.key(),
            bounds.size(),
            s.key
        );
        if (ctx.zoom_factor() - scale).abs() >= 0.01 {
            bad.push(format!("{tag}: not zoomed"));
        }
        if app.tours.run.as_ref().map(Run::step) != Some(i) {
            bad.push(format!("{tag}: not at its step"));
            return (bad, popup);
        }
        let Some(card) = ctx.memory(|m| m.area_rect(crate::tour_ui::card_id())) else {
            bad.push(format!("{tag}: no card"));
            return (bad, popup);
        };
        if !bounds.expand(0.5).contains_rect(card) {
            bad.push(format!("{tag}: card {card:?} leaves {bounds:?}"));
        }
        let (placement, measured) = app.tours.card_placement();
        if !measured {
            bad.push(format!("{tag}: the card was never shown"));
        }
        let copy = (s.copy)(&crate::tour_ui::copy_ctx(&app));
        let anchors = crate::tour_ui::step_anchors(s, &copy);
        if anchors.is_empty() {
            if !UNANCHORED.contains(&(tour.key(), s.key)) {
                bad.push(format!("{tag}: no anchor, and not in UNANCHORED"));
            }
            return (bad, popup);
        }
        let target = app.tours.run.as_ref().and_then(Run::target);
        let Some(h) = anchors
            .iter()
            .find_map(|a| last_hit(&ctx, a.resolve(target)))
        else {
            bad.push(format!(
                "{tag}: none of {anchors:?} drawn (target {target:?})"
            ));
            return (bad, popup);
        };
        if !bounds.expand(0.5).contains_rect(h.visible) {
            bad.push(format!("{tag}: anchor {:?} outside", h.visible));
        }
        let compact = placement.is_some_and(|p| p.compact);
        if card.intersects(h.visible) && !compact {
            bad.push(format!("{tag}: card {card:?} covers {:?}", h.visible));
        }
        (bad, popup)
    }

    /// §9.4 test 1 (`every_step_anchor_is_drawn`), for one tour: each step's anchor is drawn at
    /// 1100 × 680 and 760 × 480 (a step in the pop-up, with and without its preview), in
    /// English and Portuguese, at interface sizes 1.0 and 1.3; the card is inside the window
    /// and off the anchor (unless docked and compact). One test per tour, so they run side by
    /// side.
    fn every_step_anchor_is_drawn(tour: &'static Tour) {
        let mut bad = Vec::new();
        let mut checked = 0;
        for i in 0..tour.steps.len() {
            for lang in [Language::English, Language::Portuguese] {
                for scale in [1.0, 1.3] {
                    for window in [WIDE, NARROW] {
                        let (b, popup) = check_step(tour, i, lang, scale, window, true);
                        bad.extend(b);
                        checked += 1;
                        // A step in the pop-up: the pop-up without its preview too (the
                        // window's size doesn't matter there).
                        if popup && window == WIDE {
                            bad.extend(check_step(tour, i, lang, scale, window, false).0);
                            checked += 1;
                        }
                    }
                }
            }
        }
        crate::i18n::set_language(Language::English);
        assert!(checked >= tour.steps.len() * 8, "{checked}");
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn every_welcome_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&WELCOME);
    }

    #[test]
    fn every_popup_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&POPUP);
    }

    #[test]
    fn every_history_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&HISTORY);
    }

    #[test]
    fn every_search_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&SEARCH);
    }

    #[test]
    fn every_pins_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&PINS);
    }

    #[test]
    fn every_temporary_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&TEMPORARY);
    }

    /// Every tour of the catalogue has its anchor test above.
    #[test]
    fn every_tour_has_an_anchor_test() {
        let tested = [
            &WELCOME, &POPUP, &HISTORY, &SEARCH, &PINS, &TEMPORARY, &SECRETS, &SNIPPETS, &DELETE,
            &DETAIL, &PICTURES,
        ];
        for tour in TOURS {
            assert!(
                tested.iter().any(|t| t.id == tour.id),
                "{}: add an every_…_step_anchor_is_drawn test",
                tour.key()
            );
        }
    }

    /// Does the action of the Do step `key` the way the app does it (the real action
    /// functions, and the real store's watcher for a copy).
    fn do_step(ctx: &egui::Context, app: &mut ShelfApp, key: &str) {
        match key {
            // The watcher saves a copy made in another app to the real history.
            "copy-something" => {
                let mut r = app.real_store().lock_or_recover();
                r.add_text("copied in another app".into());
                r.last_copy.at += 1;
            }
            "open-anywhere" => app.open_popup(ctx, PopupTab::History),
            "pick-one" => {
                let id = app.welcome_plain_item(|_| true).expect("an item to pick");
                app.pick(ctx, Pick::Clip(id), How::Use);
            }
            "pin" => {
                let id = app
                    .welcome_plain_item(|c| !c.pinned)
                    .expect("an item to pin");
                app.toggle_pin(id);
            }
            other => panic!("{other} isn't a Do step"),
        }
    }

    /// §9.3 `every_step_can_be_completed`, for `welcome`: each Do step, started on its own, is
    /// done by its action (Done), and by Show me (Shown).
    #[test]
    fn every_welcome_step_can_be_completed() {
        for s in WELCOME.steps.iter().filter(|s| s.kind == StepKind::Do) {
            let (ctx, mut app) = welcome_at(s.key);
            assert!(app.practising(), "{}: in practice mode", s.key);
            assert_eq!(phase(&app), Phase::Waiting, "{}", s.key);
            do_step(&ctx, &mut app, s.key);
            for _ in 0..3 {
                tick(&ctx, &mut app, WIDE);
            }
            assert_eq!(phase(&app), Phase::Done, "{}: done by its action", s.key);

            let (ctx, mut app) = welcome_at(s.key);
            app.tour_input(&ctx, Input::ShowMe, true);
            for _ in 0..3 {
                tick(&ctx, &mut app, WIDE);
            }
            assert_eq!(phase(&app), Phase::Shown, "{}: done by Show me", s.key);
        }
        // W3 also takes the shortcut itself, in either mode (the watcher reports it before the
        // shortcut acts).
        let (ctx, mut app) = welcome_at("open-anywhere");
        app.tours
            .observe(TourEvent::HotkeyPressed(crate::hotkeys::HotAction::History));
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Done);
        // And a shortcut it doesn't wait for leaves it waiting.
        let (ctx, mut app) = welcome_at("open-anywhere");
        app.tours
            .observe(TourEvent::HotkeyPressed(crate::hotkeys::HotAction::Secrets));
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Waiting);
    }

    /// W2 keeps waiting for a copy that wasn't saved, and its words say why (§7.3): paused
    /// (with Resume, pointing at the saving switch), or another reason in plain words. A copy
    /// already in the history says it moved to the top.
    #[test]
    fn w2_says_why_a_copy_wasnt_saved() {
        let c = |copy, paused| Ctx {
            copy,
            paused,
            ..Ctx::default()
        };
        let not = |why| {
            Some(CopyNote {
                saved: false,
                recopy: false,
                reason: Some(why),
            })
        };
        let plain = copy_something(&c(None, false));
        assert_eq!(plain.anchor, None);
        assert_eq!(plain.action, None);
        assert_eq!(
            plain.success.as_deref(),
            Some("Got it. Your copy is at the top.")
        );
        let paused = copy_something(&c(not(NotSaved::Paused), true));
        assert_eq!(paused.body, "Saving is paused, so that copy wasn't saved.");
        assert_eq!(
            paused.action,
            Some(("Resume".into(), CardAction::ResumeSaving))
        );
        assert_eq!(paused.anchor, Some(&[Anchor::SavingSwitch][..]));
        // Resumed since: back to the plain words.
        assert_eq!(copy_something(&c(not(NotSaved::Paused), false)), plain);
        for (why, words) in [
            (NotSaved::ExcludedApp, "it came from an app you excluded"),
            (NotSaved::ShortLived, "the app marked it as short-lived"),
            (NotSaved::OtherDevice, "it came from another device"),
            (NotSaved::IgnoreNext, "Ignore next copy was on"),
            (NotSaved::Rules, "it matched one of your rules"),
        ] {
            let copy = copy_something(&c(not(why), false));
            assert_eq!(
                copy.body,
                format!("ClipCraft saw that copy but didn't save it, because {words}.")
            );
            assert!(copy.try_it.is_some() && copy.action.is_none(), "{why:?}");
        }
        let recopy = copy_something(&c(
            Some(CopyNote {
                saved: true,
                recopy: true,
                reason: None,
            }),
            false,
        ));
        assert_eq!(
            recopy.success.as_deref(),
            Some("Got it. It was already in your history, so it moved to the top.")
        );

        // In the app: a copy while paused keeps the step waiting, the card moves to the saving
        // switch, and its Resume turns saving back on.
        let (ctx, mut app) = welcome_at("copy-something");
        app.toggle_saving(&ctx, false);
        {
            let mut r = app.real_store().lock_or_recover();
            r.last_copy.at += 1;
            r.last_seen = 42;
        }
        for _ in 0..4 {
            tick(&ctx, &mut app, WIDE);
        }
        assert_eq!(phase(&app), Phase::Waiting, "not saved: still waiting");
        assert_eq!(
            app.tours.last_copy.and_then(|n| n.reason),
            Some(NotSaved::Paused)
        );
        assert!(
            last_hit(&ctx, Anchor::SavingSwitch).is_some(),
            "the switch is drawn"
        );
        let card = ctx
            .memory(|m| m.area_rect(crate::tour_ui::card_id()))
            .unwrap();
        let (nodes, _) = frame(&ctx, &mut app, WIDE, Vec::new());
        let resume = nodes
            .iter()
            .find(|n| n.1 == "Resume" && card.contains_rect(n.2))
            .expect("the card's Resume")
            .2;
        let press = |pressed| egui::Event::PointerButton {
            pos: resume.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &ctx,
            &mut app,
            WIDE,
            vec![egui::Event::PointerMoved(resume.center()), press(true)],
        );
        frame(&ctx, &mut app, WIDE, vec![press(false)]);
        assert!(!app.real_store().lock_or_recover().paused, "saving resumed");
        assert_eq!(phase(&app), Phase::Waiting, "and the step still waits");
    }

    /// W3 with no shortcut set only says where to set one: it starts done, with Next. With
    /// shortcuts unavailable, Show me opens the pop-up.
    #[test]
    fn w3_follows_the_shortcut() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.hotkey_history.clear();
        app.open_tour_at(&ctx, &WELCOME, step("open-anywhere"), None);
        assert_eq!(phase(&app), Phase::Done, "nothing to press: a Look step");
        let copy = open_anywhere(&crate::tour_ui::copy_ctx(&app));
        assert!(copy.body.starts_with("You haven't set a shortcut yet."));
        assert_eq!((copy.try_it, copy.success), (None, None));
        app.tour_input(&ctx, Input::Next, true);
        assert_eq!(app.tours.run.as_ref().unwrap().step(), step("pick-one"));

        let (ctx, mut app) = welcome_at("open-anywhere");
        app.hotkeys.error = Some("sample error".into());
        let copy = open_anywhere(&crate::tour_ui::copy_ctx(&app));
        assert!(copy.body.starts_with("Shortcuts can't be set up"));
        app.tour_input(&ctx, Input::ShowMe, true);
        assert!(app.popup.open.is_some(), "Show me opened the pop-up");

        let with_keys = open_anywhere(&Ctx {
            hotkey: vec!["⇧".into(), "⌘".into(), "V".into()],
            ..Ctx::default()
        });
        assert_eq!(
            with_keys.try_it,
            Some((
                "Try it: press".into(),
                vec!["⇧".into(), "⌘".into(), "V".into()]
            ))
        );
    }

    /// W4 in full-window mode points at History's list; its success says what choosing does
    /// outside the tour.
    #[test]
    fn w4_follows_the_mode_and_the_paste_permission() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.open_mode = crate::store::OpenMode::Window;
        app.open_tour_at(&ctx, &WELCOME, step("pick-one"), None);
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        assert!(app.popup.open.is_none(), "no pop-up in full-window mode");
        assert!(last_hit(&ctx, Anchor::HistoryList).is_some());
        let words = |pick| {
            pick_one(&Ctx {
                pick,
                ..Ctx::default()
            })
            .success
            .unwrap()
        };
        assert!(words(PickResult::Pastes).contains("pastes it into the app you were in"));
        assert!(words(PickResult::Blocked).contains("Accessibility"));
        assert!(words(PickResult::Copies).contains("paste it yourself"));
        // A check picture follows the paste-blocked hook.
        app.clipboard.paste_blocked = true;
        assert_eq!(crate::tour_ui::copy_ctx(&app).pick, PickResult::Blocked);
    }

    thread_local! {
        /// For each setup run: was practice mode on, with the practice store swapped in?
        static SETUPS: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn note_setup(app: &mut ShelfApp, _: &egui::Context) {
        let practice = app.practising()
            && !Arc::ptr_eq(&app.store, app.real_store())
            && app.store.lock_or_recover().data_dir.is_none();
        SETUPS.with(|s| s.borrow_mut().push(practice));
    }

    static NOTING_STEPS: [Step; 3] = [
        Step {
            key: "one",
            setup: note_setup,
            ..Step::BLANK
        },
        Step {
            key: "two",
            setup: note_setup,
            ..Step::BLANK
        },
        Step {
            key: "three",
            setup: note_setup,
            ..Step::BLANK
        },
    ];

    static NOTING: Tour = Tour {
        id: TourId::Search,
        title: || "Search and filters",
        rev: 1,
        sandbox: SandboxKind::Practice,
        offer_on: None,
        steps: &NOTING_STEPS,
    };

    /// The `CLIPCRAFT_OPEN_TOUR` hook replays the earlier steps' setups (§9.1). For a practice
    /// tour it enters practice mode first, so no setup ever runs against the real store.
    #[test]
    fn a_hook_opened_step_runs_every_setup_in_practice_mode() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        SETUPS.with(|s| s.borrow_mut().clear());
        app.open_tour_at(&ctx, &NOTING, 2, None);
        assert_eq!(
            SETUPS.with(|s| s.borrow().clone()),
            [true, true, true],
            "steps 1 and 2 replayed, then step 3, all on the practice store"
        );
        assert_eq!(app.tours.run.as_ref().unwrap().step(), 2);

        // The welcome tour at its last step: the earlier setups opened the pop-up and chose a
        // sample to pin, none of it in the real store.
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        let real = Arc::clone(&app.store);
        let before = data(&real.lock_or_recover());
        app.open_tour_at(&ctx, &WELCOME, step("help"), None);
        assert!(app.practising());
        assert_eq!(data(&real.lock_or_recover()), before);
    }

    /// A real store in a fresh data folder of its own (never the person's): history with a
    /// pinned item and a picture, snippet folders, a secret in a memory vault, saved.
    pub(crate) fn real_store(name: &str) -> (PathBuf, Store) {
        let dir = crate::store::tests::test_dir(name);
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(std::collections::HashMap::new());
        s.settings.clear_system_clipboard = true;
        s.settings.clear_clipboard_on_expire = true;
        for t in ["first real copy", "second real copy", "third real copy"] {
            s.add_text(t.into());
        }
        s.clips[1].pinned = true;
        let rgba = vec![200u8; 4 * 4 * 4];
        let h = crate::store::hash_image(4, 4, &rgba);
        s.add_image(4, 4, rgba, h);
        s.folders = crate::store::starter_folders(&mut s.next_id);
        s.add_secret("Router", "correct horse").unwrap();
        s.save().unwrap();
        (dir, s)
    }

    pub(crate) fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    todo.push(p);
                } else {
                    let bytes = std::fs::read(&p).unwrap();
                    out.push((p, bytes));
                }
            }
        }
        out.sort();
        out
    }

    /// The person's data in memory: history, snippets, secrets (names and values), every
    /// setting but the tours' own progress, the next id and the flags.
    pub(crate) fn data(s: &Store) -> String {
        let values: Vec<(u64, String)> = s
            .secrets
            .iter()
            .map(|x| (x.id, s.vault.get(x.id).unwrap_or_default()))
            .collect();
        let mut settings = s.settings.clone();
        settings.tours = Default::default();
        let images: std::collections::BTreeSet<&u64> = s.images.keys().collect();
        serde_json::to_string(&(
            (&s.clips, &s.folders, &s.secrets, values, settings),
            (s.next_id, s.paused, s.ignore_next, images),
        ))
        .unwrap()
    }

    /// §9.3's data-safety rule for `welcome`: the whole tour, through the state machine (Next,
    /// Back, Show me, and the steps' events), once doing every step and once with Show me,
    /// leaves the person's files byte for byte and their data in memory as they were, and never
    /// writes the clipboard. Only the tour's own progress is recorded, in the real settings.
    #[test]
    fn the_whole_welcome_tour_leaves_real_data_and_the_clipboard_alone() {
        let (dir, real) = real_store("welcome-tour-safety");
        let before_files = files(&dir);
        let before = data(&real);
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store = Arc::new(Mutex::new(real));
        app.history.selected = None;
        let real = Arc::clone(&app.store);
        for show_me in [false, true] {
            app.start_tour(&ctx, &WELCOME, None);
            let mut went_back = false;
            for _ in 0..40 {
                let Some(run) = app.tours.run.clone() else {
                    break;
                };
                assert!(app.practising(), "the whole tour runs in practice mode");
                assert!(!Arc::ptr_eq(&app.store, &real));
                let key = WELCOME.steps[run.step()].key;
                if run.phase() == Phase::Waiting {
                    if show_me {
                        app.tour_input(&ctx, Input::ShowMe, true);
                    } else {
                        match key {
                            // A copy the watcher saw and saved, as practice mode reports it
                            // (a real copy is the product working, not the tour).
                            "copy-something" => app.tours.observe(TourEvent::CopySeen {
                                saved: true,
                                recopy: false,
                                reason: None,
                            }),
                            // The shortcut, as `handle_global_hotkeys` reports it, then what
                            // it does.
                            "open-anywhere" => {
                                app.tours.observe(TourEvent::HotkeyPressed(
                                    crate::hotkeys::HotAction::History,
                                ));
                                app.open_popup(&ctx, PopupTab::History);
                            }
                            k => do_step(&ctx, &mut app, k),
                        }
                    }
                } else if key == "pin" && !went_back {
                    // Back reruns the previous step's setup (the pop-up again), then on.
                    went_back = true;
                    app.tour_input(&ctx, Input::Back, true);
                } else {
                    app.tour_input(&ctx, Input::Next, true);
                }
                for _ in 0..2 {
                    tick(&ctx, &mut app, WIDE);
                }
            }
            assert!(app.tours.run.is_none(), "show me {show_me}: finished");
            assert!(!app.practising(), "and out of practice mode");
            assert!(Arc::ptr_eq(&app.store, &real), "the real store is back");
            assert_eq!(
                real.lock_or_recover()
                    .settings
                    .tours
                    .progress(TourId::Welcome),
                Progress::Done
            );
        }
        assert_eq!(app.clipboard.writes, 0, "the clipboard was never written");
        assert_eq!(
            data(&real.lock_or_recover()),
            before,
            "the real data in memory"
        );
        assert_eq!(
            files(&dir),
            before_files,
            "the files on disk, byte for byte"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The welcome tour, left unfinished, is offered once more on a new install (§3.8), and
    /// never once an offer of it was shown or turned down, it was finished, or offers are off.
    #[test]
    fn an_unfinished_welcome_is_offered_once_more() {
        let mut st = crate::tours::ToursState {
            start_rev: Some(0),
            ..Default::default()
        };
        assert!(
            !st.offer_welcome_again(),
            "not started: nothing to offer again"
        );
        st.started(&WELCOME, 1);
        assert!(st.offer_welcome_again(), "left halfway");
        let mut ignored = st.clone();
        if let Some(crate::tours::Slot::Known(r)) = ignored.records.get_mut("welcome") {
            r.offers_ignored = 1;
        }
        assert!(!ignored.offer_welcome_again(), "turned down once: no more");
        // "Once more" means once: shown and not answered (the screen left, the app quit)
        // ends it too, so it can't come a third time.
        let mut shown = st.clone();
        assert!(shown.offer_shown(&WELCOME, 2));
        assert!(!shown.offer_welcome_again(), "shown once: no more");
        let mut off = st.clone();
        off.offers = false;
        assert!(!off.offer_welcome_again());
        let mut existing = st.clone();
        existing.start_rev = Some(crate::tours::CATALOGUE_REV);
        assert!(!existing.offer_welcome_again(), "only on a new install");
        st.set_progress(&WELCOME, Progress::Done, 2);
        assert!(!st.offer_welcome_again(), "finished");
    }

    /// The welcome sheet's "Show me around" (Enter on the last page) closes the sheet as
    /// always and starts the tour in practice mode; "Start using ClipCraft" starts none (Q1).
    /// Neither brings Clipy's settings over.
    #[test]
    fn show_me_around_starts_the_welcome_tour() {
        for tour in [false, true] {
            let ctx = crate::theme::a11y_check::context();
            let mut app = test_app(&ctx);
            let real = Arc::clone(&app.store);
            let title_length = real.lock_or_recover().settings.title_length;
            app.dialogs.open_welcome();
            {
                let w = app.dialogs.welcome.as_mut().unwrap();
                w.offer_tour = tour;
                w.go_to(9, cfg!(target_os = "macos"));
            }
            real.lock_or_recover().first_run = true;
            app_frame(&ctx, &mut app, WIDE, Vec::new());
            let enter = vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }];
            app_frame(&ctx, &mut app, WIDE, enter);
            assert!(
                app.dialogs.welcome.is_none(),
                "tour {tour}: the sheet closed"
            );
            assert!(!real.lock_or_recover().first_run);
            assert_eq!(real.lock_or_recover().settings.title_length, title_length);
            assert_eq!(
                app.tours.run.as_ref().map(Run::tour),
                tour.then_some(TourId::Welcome),
                "Enter is Show me around only when the tour is offered"
            );
            assert_eq!(app.practising(), tour);
        }
        // With the hub there (T5), the sheet offers it.
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.dialogs.open_welcome();
        assert!(app.dialogs.welcome.as_ref().unwrap().offer_tour);
    }

    // -------------------------------------------------------------- batch A (T7)

    /// Q12 with batch A at revision 2 (§8.3, `PRE_TOURS_REV`): a new install (start_rev 0)
    /// gets the `popup` and `temporary` offers; an install from before tours that ran 0.6.5
    /// (start_rev 1, the welcome announced there) gets no card, but sees all five as New with
    /// the Help dot; one that skipped 0.6.5 (start_rev 2) gets no card and nothing New, and
    /// finds them in the hub (the dot shows once, as for every install from before tours).
    #[test]
    fn batch_a_is_offered_to_new_installs_and_announced_to_older_ones() {
        let batch = [&POPUP, &HISTORY, &SEARCH, &PINS, &TEMPORARY];
        let offered = [&POPUP, &TEMPORARY];
        for (start, announced, offers, new) in [
            (0, 0, true, true),
            (1, 1, false, true),
            (2, 0, false, false),
        ] {
            let st = crate::tours::ToursState {
                start_rev: Some(start),
                announced_rev: announced,
                ..Default::default()
            };
            for t in offered {
                assert_eq!(
                    st.may_offer(t),
                    offers,
                    "start_rev {start}: {} offered",
                    t.key()
                );
            }
            for t in batch {
                assert_eq!(st.is_new(t), new, "start_rev {start}: {} New", t.key());
                assert!(
                    st.to_announce(t),
                    "start_rev {start}: {} announced",
                    t.key()
                );
            }
            let listed: Vec<&Tour> = batch.to_vec();
            assert!(
                st.help_news(&listed, None),
                "start_rev {start}: the Help dot"
            );
            // Opening the hub clears the dot.
            let mut seen = st.clone();
            seen.mark_announced(crate::tours::CATALOGUE_REV);
            assert!(!seen.help_news(&listed, None), "start_rev {start}");
        }
        // A tour above PRE_TOURS_REV is offered to everyone, as §8.3's example says.
        let later = Tour {
            rev: crate::tours::PRE_TOURS_REV + 1,
            ..TEMPORARY
        };
        for start in [0, 1, 2] {
            let st = crate::tours::ToursState {
                start_rev: Some(start),
                ..Default::default()
            };
            assert!(st.may_offer(&later), "start_rev {start}: a later tour");
        }
    }

    /// The batch A tours (§7.3): practice tours of the spec's lengths, at the catalogue's
    /// revision, each Do step with its Show me; and only `popup` and `temporary` are offered,
    /// by their triggers (§3.6).
    #[test]
    fn the_batch_a_tours_are_the_specs() {
        for (tour, key, steps, offer) in [
            (&POPUP, "popup", 4, Some(Trigger::FirstPopup)),
            (&HISTORY, "history", 4, None),
            (&SEARCH, "search", 4, None),
            (&PINS, "pins", 3, None),
            (&TEMPORARY, "temporary", 4, Some(Trigger::FirstTemporary)),
        ] {
            assert_eq!(tour.key(), key);
            assert_eq!(tour.sandbox, SandboxKind::Practice, "{key}");
            assert_eq!(tour.steps.len(), steps, "{key}");
            assert_eq!(tour.offer_on, offer, "{key}");
            assert_eq!(
                tour.rev,
                crate::tours::CATALOGUE_REV,
                "{key}: new in this revision"
            );
            for s in tour.steps {
                if s.kind == StepKind::Do {
                    assert!(s.show_me.is_some(), "{key}/{}: Show me", s.key);
                } else {
                    assert_eq!(s.wait, Wait::Next, "{key}/{}", s.key);
                }
            }
            assert!(crate::tour_ui::catalogue(key).is_some_and(|t| t.id == tour.id));
        }
    }

    /// §9.4 test 3, `tour_keys_are_stable`: the tour keys and step keys are stored for Resume,
    /// so they are pinned here. Renaming one loses saved progress: add the old key to RETIRED
    /// and pick a new one, or keep the key. Adding a tour means adding its keys here and
    /// bumping CATALOGUE_REV (the highest `rev` is the catalogue's).
    #[test]
    fn tour_keys_are_stable() {
        let want: &[(&str, &[&str])] = &[
            (
                "welcome",
                &[
                    "history",
                    "copy-something",
                    "open-anywhere",
                    "pick-one",
                    "pin",
                    "help",
                ],
            ),
            (
                "popup",
                &[
                    "open-popup",
                    "type-to-find",
                    "snippets-tab",
                    "paste-or-copy",
                ],
            ),
            (
                "history",
                &["choose-item", "use-it", "quick-numbers", "every-key"],
            ),
            (
                "search",
                &["search", "letters-in-order", "one-kind", "clear-it"],
            ),
            ("pins", &["pick-reused", "pin-it", "all-pins"]),
            ("temporary", &["spotted", "peek", "keep", "you-decide"]),
            (
                "secrets",
                &[
                    "save-secret",
                    "your-secrets",
                    "show-secret",
                    "paste-secret",
                    "stored-in",
                ],
            ),
            (
                "snippets",
                &[
                    "make-folder",
                    "add-snippet",
                    "insert-date",
                    "paste-by-shortcut",
                    "snippets-anywhere",
                ],
            ),
            (
                "delete",
                &["delete-one", "undo", "clear-all", "on-a-schedule"],
            ),
            (
                "detail",
                &[
                    "everything-about-it",
                    "more-actions",
                    "code-as-code",
                    "tidy-it-up",
                ],
            ),
            ("pictures", &["pictures-too", "name-it", "only-pictures"]),
        ];
        let got: Vec<(&str, Vec<&str>)> = TOURS
            .iter()
            .map(|t| (t.key(), t.steps.iter().map(|s| s.key).collect()))
            .collect();
        let want: Vec<(&str, Vec<&str>)> = want.iter().map(|(k, s)| (*k, s.to_vec())).collect();
        assert_eq!(
            got, want,
            "renaming a key loses saved progress: add the old key to RETIRED and pick a new one, or keep the key"
        );
        for t in TOURS {
            assert!(
                !crate::tours::RETIRED.contains(&t.key()),
                "{}: retired",
                t.key()
            );
        }
        assert_eq!(
            TOURS.iter().map(|t| t.rev).max(),
            Some(crate::tours::CATALOGUE_REV),
            "a new or rewritten tour bumps CATALOGUE_REV"
        );
    }

    /// The source files outside the tours' own modules, without their tests: where widgets
    /// register anchors and the app reports events.
    fn app_sources() -> Vec<(String, String)> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if !name.ends_with(".rs")
                || ["tours.rs", "tour_catalogue.rs", "tour_ui.rs"].contains(&name.as_str())
            {
                continue;
            }
            let code = std::fs::read_to_string(&p).unwrap();
            let code = code.split("#[cfg(test)]\nmod tests").next().unwrap();
            let code = code
                .split("#[cfg(test)]\npub(crate) mod tests")
                .next()
                .unwrap();
            out.push((name, code.to_string()));
        }
        out
    }

    /// The variant's name: `SidebarFilter(Pinned)` is `SidebarFilter`.
    fn variant(debug: String) -> String {
        debug
            .split(['(', ' ', '{'])
            .next()
            .unwrap_or_default()
            .to_string()
    }

    /// §9.4 test 2, `every_anchor_is_registered_somewhere`, for the anchors the catalogue
    /// uses: each is registered by a widget (`.tour_anchor(Anchor::…)` or `register_rect`) in
    /// the app's own code, so a widget removed with its anchor fails here (and its step fails
    /// test 1). The step's words can point elsewhere (W2's saving switch); those count too.
    #[test]
    fn every_anchor_a_tour_uses_is_registered() {
        let sources = app_sources();
        let mut used: Vec<(String, Anchor)> = Vec::new();
        for tour in TOURS {
            for s in tour.steps {
                for a in s.anchor {
                    used.push((format!("{}/{}", tour.key(), s.key), *a));
                }
            }
        }
        // The anchors a step's words switch to (W2 while saving is paused).
        used.push(("welcome/copy-something".into(), Anchor::SavingSwitch));
        let mut missing = Vec::new();
        for (step, a) in used {
            let name = format!("Anchor::{}", variant(format!("{a:?}")));
            if !sources.iter().any(|(_, code)| code.contains(&name)) {
                missing.push(format!("{step}: {name} is registered nowhere"));
            }
        }
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }

    /// §9.3 `every_wait_has_an_emitter`, for the catalogue: every event a step waits for is
    /// reported by the app's own code (`observe(TourEvent::…)`, or practice mode's own events).
    #[test]
    fn every_wait_has_an_emitter() {
        let sources = app_sources();
        let mut waits: Vec<(String, EventMatch)> = Vec::new();
        for tour in TOURS {
            for s in tour.steps {
                let ms: Vec<EventMatch> = match s.wait {
                    Wait::Event(m) => vec![m],
                    Wait::Any(ms) => ms.to_vec(),
                    Wait::Next | Wait::Poll(_) => Vec::new(),
                };
                for m in ms {
                    waits.push((format!("{}/{}", tour.key(), s.key), m));
                }
            }
        }
        let mut missing = Vec::new();
        for (step, m) in waits {
            // The event each match reads.
            let event = match variant(format!("{m:?}")).as_str() {
                "CopySaved" => "CopySeen".to_string(),
                "SearchCleared" => "SearchTyped".to_string(),
                other => other.to_string(),
            };
            let name = format!("TourEvent::{event}");
            if !sources.iter().any(|(_, code)| code.contains(&name)) {
                missing.push(format!("{step}: nothing reports {name}"));
            }
        }
        assert!(missing.is_empty(), "{}", missing.join("\n"));
    }

    fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// Press `key` with `modifiers`, then settle.
    fn press(ctx: &egui::Context, app: &mut ShelfApp, key: egui::Key, modifiers: egui::Modifiers) {
        let size = size_for(app, WIDE);
        app.practice_logic();
        app_frame(ctx, app, size, vec![key_event(key, modifiers)]);
        for _ in 0..2 {
            tick(ctx, app, WIDE);
        }
    }

    /// Type `text` into whatever has the keyboard focus, then settle.
    fn type_text(ctx: &egui::Context, app: &mut ShelfApp, text: &str) {
        let size = size_for(app, WIDE);
        app.practice_logic();
        app_frame(ctx, app, size, vec![egui::Event::Text(text.into())]);
        for _ in 0..2 {
            tick(ctx, app, WIDE);
        }
    }

    /// Click the middle of anchor `a` once it is drawn (a row the list scrolls to may take a
    /// few frames), then settle.
    fn click_anchor(ctx: &egui::Context, app: &mut ShelfApp, a: Anchor) {
        let target = app.tours.run.as_ref().and_then(Run::target);
        let a = a.resolve(target);
        for _ in 0..40 {
            if last_hit(ctx, a).is_some() {
                break;
            }
            tick(ctx, app, WIDE);
        }
        tick(ctx, app, WIDE);
        let at = last_hit(ctx, a)
            .unwrap_or_else(|| panic!("{a:?} isn't drawn"))
            .visible
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let size = size_for(app, WIDE);
        app_frame(
            ctx,
            app,
            size,
            vec![egui::Event::PointerMoved(at), button(true)],
        );
        app_frame(ctx, app, size, vec![button(false)]);
        for _ in 0..2 {
            tick(ctx, app, WIDE);
        }
    }

    /// Does the batch A Do step `key` the way the person would: its key, a click on what the
    /// step points at, or typing (and for the shortcut, what it does once pressed).
    fn do_batch_a_step(ctx: &egui::Context, app: &mut ShelfApp, key: &str) {
        use egui::{Key, Modifiers};
        match key {
            // The global shortcut, as `handle_global_hotkeys` reports it, then what it does.
            "open-popup" => {
                app.tours
                    .observe(TourEvent::HotkeyPressed(HotAction::History));
                app.open_popup(ctx, PopupTab::History);
                tick(ctx, app, WIDE);
            }
            "type-to-find" => type_text(ctx, app, "meet"),
            "snippets-tab" => press(ctx, app, Key::Tab, Modifiers::NONE),
            "paste-or-copy" => {
                if app.popup.open.is_some() {
                    press(ctx, app, Key::Enter, Modifiers::COMMAND);
                } else {
                    let id = app.welcome_plain_item(|_| true).expect("an item");
                    app.pick(ctx, Pick::Clip(id), How::CopyOnly);
                }
            }
            "choose-item" => press(ctx, app, Key::ArrowDown, Modifiers::NONE),
            "use-it" => click_anchor(ctx, app, Anchor::DetailPaste),
            "quick-numbers" => press(ctx, app, Key::Num3, Modifiers::COMMAND),
            "search" => {
                press(ctx, app, Key::F, Modifiers::COMMAND);
                type_text(ctx, app, "or");
            }
            "one-kind" => click_anchor(ctx, app, Anchor::SidebarFilter(Filter::Images)),
            "clear-it" => press(ctx, app, Key::Escape, Modifiers::NONE),
            "pick-reused" => click_anchor(ctx, app, Anchor::HistoryRow(TARGET)),
            "pin-it" => press(ctx, app, Key::P, Modifiers::COMMAND),
            "all-pins" => click_anchor(ctx, app, Anchor::SidebarFilter(Filter::Pinned)),
            "peek" => click_anchor(ctx, app, Anchor::DetailReveal),
            "keep" => press(ctx, app, Key::T, Modifiers::COMMAND),
            other => panic!("{other} isn't a batch A Do step"),
        }
    }

    const BATCH_A: [&Tour; 5] = [&POPUP, &HISTORY, &SEARCH, &PINS, &TEMPORARY];

    /// `tour` at step `key`, after a few frames, in practice mode.
    fn tour_at(tour: &'static Tour, key: &str) -> (egui::Context, ShelfApp) {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        let i = tour.steps.iter().position(|s| s.key == key).unwrap();
        app.open_tour_at(&ctx, tour, i, None);
        for _ in 0..4 {
            tick(&ctx, &mut app, WIDE);
        }
        (ctx, app)
    }

    /// §9.3 `every_step_can_be_completed`, for batch A: each Do step, started on its own, is
    /// done by the person's own key, click or typing (Done), and by Show me (Shown), in
    /// practice mode.
    #[test]
    fn every_batch_a_step_can_be_completed() {
        for tour in BATCH_A {
            for s in tour.steps.iter().filter(|s| s.kind == StepKind::Do) {
                let tag = format!("{}/{}", tour.key(), s.key);
                let (ctx, mut app) = tour_at(tour, s.key);
                assert!(app.practising(), "{tag}: in practice mode");
                assert_eq!(phase(&app), Phase::Waiting, "{tag}: waiting");
                do_batch_a_step(&ctx, &mut app, s.key);
                for _ in 0..2 {
                    tick(&ctx, &mut app, WIDE);
                }
                assert_eq!(phase(&app), Phase::Done, "{tag}: done by its action");

                let (ctx, mut app) = tour_at(tour, s.key);
                app.tour_input(&ctx, Input::ShowMe, true);
                for _ in 0..3 {
                    tick(&ctx, &mut app, WIDE);
                }
                assert_eq!(phase(&app), Phase::Shown, "{tag}: done by Show me");
            }
        }
    }

    /// A step waits only for its own action: what another step waits for leaves it waiting
    /// (N1 waits for its own item, H2 for a use rather than Copy only).
    #[test]
    fn batch_a_steps_ignore_other_actions() {
        // N1: choosing another item isn't choosing the meeting notes.
        let (ctx, mut app) = tour_at(&PINS, "pick-reused");
        let target = app.tours.run.as_ref().and_then(Run::target).unwrap();
        let other = app.welcome_plain_item(|c| c.id != target).unwrap();
        app.select_clip(other);
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Waiting);
        app.select_clip(target);
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Done);
        // H2: Copy only isn't using it; S1: one letter isn't a search yet.
        let (ctx, mut app) = tour_at(&HISTORY, "use-it");
        let id = app.tours.run.as_ref().and_then(Run::target).unwrap();
        app.pick(&ctx, Pick::Clip(id), How::CopyOnly);
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Waiting);
        let (ctx, mut app) = tour_at(&SEARCH, "search");
        press(&ctx, &mut app, egui::Key::F, egui::Modifiers::COMMAND);
        type_text(&ctx, &mut app, "o");
        assert_eq!(phase(&app), Phase::Waiting, "one letter");
        type_text(&ctx, &mut app, "r");
        assert_eq!(phase(&app), Phase::Done, "two");
        // P3: switching to History isn't switching to Snippets.
        let (ctx, mut app) = tour_at(&POPUP, "snippets-tab");
        app.tours
            .observe(TourEvent::PopupTabChanged(PopupTab::History));
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Waiting);
    }

    /// The success lines follow what was done: P4 says "Copied only" after Copy only, and
    /// what a paste does otherwise.
    #[test]
    fn p4_says_how_it_was_used() {
        let (ctx, mut app) = tour_at(&POPUP, "paste-or-copy");
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::COMMAND);
        let copy = paste_or_copy(&crate::tour_ui::copy_ctx(&app));
        assert_eq!(
            copy.success.as_deref(),
            Some("Copied only (practice: nothing was copied).")
        );
        let (ctx, mut app) = tour_at(&POPUP, "paste-or-copy");
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(phase(&app), Phase::Done);
        let copy = paste_or_copy(&crate::tour_ui::copy_ctx(&app));
        assert_eq!(
            copy.success.as_deref(),
            Some("Done (practice: nothing was pasted).")
        );
        assert!(app.popup.open.is_none(), "the pick closed the pop-up");
    }

    /// `popup` in full-window mode (§7.3): P1 says the shortcut opens the window, P2 and P3
    /// are passed over (forward and back), and P4 points at History's list.
    #[test]
    fn the_popup_tour_skips_its_popup_steps_in_full_window_mode() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.open_mode = crate::store::OpenMode::Window;
        app.start_tour(&ctx, &POPUP, None);
        let copy = open_popup_copy(&crate::tour_ui::copy_ctx(&app));
        assert!(
            copy.body
                .starts_with("Your shortcut opens the full window.")
        );
        app.tour_input(&ctx, Input::ShowMe, true);
        app.tour_input(&ctx, Input::Next, true);
        let step = |app: &ShelfApp| app.tours.run.as_ref().unwrap().step();
        assert_eq!(step(&app), 3, "P2 and P3 passed over");
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        assert!(app.popup.open.is_none());
        assert!(last_hit(&ctx, Anchor::HistoryList).is_some());
        app.tour_input(&ctx, Input::Back, true);
        assert_eq!(step(&app), 0, "and passed over going back");
        // The hook opens a passed-over step at the next one shown.
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.open_mode = crate::store::OpenMode::Window;
        app.open_tour_at(&ctx, &POPUP, 1, None);
        assert_eq!(step(&app), 3);
        // In pop-up mode nothing is passed over.
        let mut app = test_app(&ctx);
        app.start_tour(&ctx, &POPUP, None);
        app.tour_input(&ctx, Input::ShowMe, true);
        app.tour_input(&ctx, Input::Next, true);
        assert_eq!(step(&app), 1);
    }

    /// P1 as W3 (§7.3): with no shortcut set it only says where to set one (done as it
    /// starts); with shortcuts unavailable Show me opens the pop-up.
    #[test]
    fn p1_follows_the_shortcut() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.hotkey_history.clear();
        app.start_tour(&ctx, &POPUP, None);
        assert_eq!(phase(&app), Phase::Done, "nothing to press");
        let copy = open_popup_copy(&crate::tour_ui::copy_ctx(&app));
        assert!(copy.body.starts_with("You haven't set a shortcut yet."));
        let (ctx, mut app) = tour_at(&POPUP, "open-popup");
        app.hotkeys.error = Some("sample error".into());
        let copy = open_popup_copy(&crate::tour_ui::copy_ctx(&app));
        assert!(copy.body.starts_with("Shortcuts can't be set up"));
        app.tour_input(&ctx, Input::ShowMe, true);
        assert!(app.popup.open.is_some(), "Show me opened the pop-up");
    }

    /// T1's words follow Settings → Privacy & secrets (§7.3): the time, or the welcome's line
    /// for spotting off, kept hidden or never saved.
    #[test]
    fn t1_follows_the_privacy_settings() {
        let words = |app: &ShelfApp| (TEMPORARY.steps[0].copy)(&crate::tour_ui::copy_ctx(app)).body;
        let ctx = crate::theme::a11y_check::context();
        let app = test_app(&ctx);
        app.store.lock_or_recover().settings.sensitive_ttl_secs = 45;
        assert!(words(&app).contains("removes it after 45 s"));
        app.store.lock_or_recover().settings.sensitive_action =
            crate::store::SensitiveAction::Ignore;
        assert_eq!(
            words(&app),
            "Passwords and card numbers you copy are spotted and never saved."
        );
        app.store.lock_or_recover().settings.detect_sensitive = false;
        assert!(words(&app).starts_with("Spotting passwords and card numbers is off."));
    }

    /// The `temporary` steps point at the sample card number and keep it: practice mode's
    /// expiry removes the other temporary samples without touching the clipboard, never the
    /// step's own item (§4.2, §6.5).
    #[test]
    fn the_temporary_tour_keeps_its_item_and_lets_the_rest_expire() {
        let (ctx, mut app) = tour_at(&TEMPORARY, "peek");
        let target = app.tours.run.as_ref().and_then(Run::target).unwrap();
        let now = crate::store::now_secs();
        {
            let s = app.store.lock_or_recover();
            let c = s.clips.iter().find(|c| c.id == target).unwrap();
            assert_eq!(c.sensitive, Some(crate::store::Sensitive::Card));
        }
        assert_eq!(app.practice.as_ref().unwrap().target, Some(target));
        // Every temporary item's time is up.
        for c in &mut app.store.lock_or_recover().clips {
            if c.expires_at.is_some() {
                c.expires_at = Some(now - 1);
            }
        }
        app.practice.as_mut().unwrap().last_expire = 0;
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        let s = app.store.lock_or_recover();
        let temporary: Vec<u64> = s
            .clips
            .iter()
            .filter(|c| c.expires_at.is_some())
            .map(|c| c.id)
            .collect();
        assert_eq!(temporary, vec![target], "only the step's own item is left");
        assert!(s.expired_hashes.is_empty() && s.clipboard_wipes.is_empty());
        drop(s);
        assert_eq!(app.clipboard.writes, 0, "no clipboard wipe");
        assert_eq!(phase(&app), Phase::Waiting, "the step still waits");
        assert!(last_hit(&ctx, Anchor::DetailReveal).is_some());
    }

    /// §9.3's data-safety rule, for each batch A and batch B tour: the whole tour, through the state
    /// machine (Next, Back, Show me, and the person's own keys and clicks), once doing every
    /// step and once with Show me, leaves the person's files byte for byte and their data in
    /// memory as they were (secret values, snippets and folder shortcuts included), never
    /// reaches the system vault and never writes the clipboard. For batch B the steps done
    /// include Save to Secrets, a new folder, a deletion and Clear everything. Only the tour's
    /// own progress is recorded, in the real settings.
    fn the_whole_tour_leaves_real_data_and_the_clipboard_alone(tour: &'static Tour) {
        let (dir, real) = real_store(&format!("{}-tour-safety", tour.key()));
        let before_files = files(&dir);
        let before = data(&real);
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store = Arc::new(Mutex::new(real));
        app.history.selected = None;
        let real = Arc::clone(&app.store);
        for show_me in [false, true] {
            app.start_tour(&ctx, tour, None);
            let mut went_back = false;
            for _ in 0..60 {
                let Some(run) = app.tours.run.clone() else {
                    break;
                };
                assert!(
                    app.practising(),
                    "{}: the whole tour runs in practice mode",
                    tour.key()
                );
                assert!(!Arc::ptr_eq(&app.store, &real));
                // The practice store's vault is a memory vault of its own, never the person's.
                {
                    let (p, r) = (app.store.lock_or_recover(), real.lock_or_recover());
                    match (&p.vault, &r.vault) {
                        (Vault::Memory(p), Vault::Memory(r)) => {
                            assert!(!Arc::ptr_eq(p, r), "{}: the real vault", tour.key());
                        }
                        _ => panic!("{}: a system vault in a test", tour.key()),
                    }
                }
                let key = tour.steps[run.step()].key;
                if run.phase() == Phase::Waiting {
                    if show_me {
                        app.tour_input(&ctx, Input::ShowMe, true);
                    } else if BATCH_B.iter().any(|t| t.id == tour.id) {
                        do_batch_b_step(&ctx, &mut app, key);
                    } else {
                        do_batch_a_step(&ctx, &mut app, key);
                    }
                    // A picture used in the tour (⏎, Copy only) writes nothing (§4.3).
                    if tour.id == TourId::Pictures
                        && let Some(id) = app.tours.run.as_ref().and_then(Run::target)
                    {
                        app.pick(&ctx, Pick::Clip(id), How::Use);
                        app.pick(&ctx, Pick::Clip(id), How::CopyOnly);
                    }
                } else if run.step() == 1 && !went_back {
                    // Back reruns the previous step's setup, then on.
                    went_back = true;
                    app.tour_input(&ctx, Input::Back, true);
                } else {
                    app.tour_input(&ctx, Input::Next, true);
                }
                for _ in 0..2 {
                    tick(&ctx, &mut app, WIDE);
                }
            }
            assert!(
                app.tours.run.is_none(),
                "{} show me {show_me}: finished",
                tour.key()
            );
            assert!(!app.practising(), "and out of practice mode");
            assert!(Arc::ptr_eq(&app.store, &real), "the real store is back");
            assert_eq!(
                real.lock_or_recover().settings.tours.progress(tour.id),
                Progress::Done
            );
        }
        assert_eq!(app.clipboard.writes, 0, "the clipboard was never written");
        assert_eq!(
            crate::secrets::SYSTEM_CALLS.with(std::cell::Cell::get),
            0,
            "the system vault was never reached"
        );
        assert_eq!(
            data(&real.lock_or_recover()),
            before,
            "the real data in memory (secrets' values, snippets and folder shortcuts too)"
        );
        assert_eq!(
            files(&dir),
            before_files,
            "the files on disk, byte for byte"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_whole_popup_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&POPUP);
    }

    #[test]
    fn the_whole_history_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&HISTORY);
    }

    #[test]
    fn the_whole_search_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&SEARCH);
    }

    #[test]
    fn the_whole_pins_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&PINS);
    }

    #[test]
    fn the_whole_temporary_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&TEMPORARY);
    }

    /// The `CLIPCRAFT_OPEN_TOUR` hook (§9.1) replays every earlier step's setup inside practice
    /// mode: opening any batch A step leaves the real store as it was.
    #[test]
    fn the_hook_replays_batch_a_setups_in_practice_mode() {
        for tour in BATCH_A {
            for i in 0..tour.steps.len() {
                let ctx = crate::theme::a11y_check::context();
                let mut app = test_app(&ctx);
                let real = Arc::clone(&app.store);
                let before = data(&real.lock_or_recover());
                app.open_tour_at(&ctx, tour, i, None);
                assert!(app.practising(), "{}:{i}", tour.key());
                for _ in 0..2 {
                    tick(&ctx, &mut app, WIDE);
                }
                assert_eq!(data(&real.lock_or_recover()), before, "{}:{i}", tour.key());
                assert_eq!(app.clipboard.writes, 0);
            }
        }
    }

    // -------------------------------------------------------------- batch B (T8)

    const BATCH_B: [&Tour; 5] = [&SECRETS, &SNIPPETS, &DELETE, &DETAIL, &PICTURES];

    #[test]
    fn every_secrets_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&SECRETS);
    }

    #[test]
    fn every_snippets_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&SNIPPETS);
    }

    #[test]
    fn every_delete_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&DELETE);
    }

    #[test]
    fn every_detail_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&DETAIL);
    }

    #[test]
    fn every_pictures_step_anchor_is_drawn() {
        every_step_anchor_is_drawn(&PICTURES);
    }

    /// The batch B tours (§7.3, §7.4): practice tours of the spec's lengths, each Do step with
    /// its Show me; `secrets` and `snippets` offered when their screen opens, `pictures` by
    /// the first picture, and `delete` and `detail` found in the hub only (§3.6).
    #[test]
    fn the_batch_b_tours_are_the_specs() {
        for (tour, key, steps, offer) in [
            (
                &SECRETS,
                "secrets",
                5,
                Some(Trigger::TabOpened(Tab::Secrets)),
            ),
            (
                &SNIPPETS,
                "snippets",
                5,
                Some(Trigger::TabOpened(Tab::Snippets)),
            ),
            (&DELETE, "delete", 4, None),
            (&DETAIL, "detail", 4, None),
            (&PICTURES, "pictures", 3, Some(Trigger::FirstPicture)),
        ] {
            assert_eq!(tour.key(), key);
            assert_eq!(tour.sandbox, SandboxKind::Practice, "{key}");
            assert_eq!(tour.steps.len(), steps, "{key}");
            assert_eq!(tour.offer_on, offer, "{key}");
            for s in tour.steps {
                if s.kind == StepKind::Do {
                    assert!(s.show_me.is_some(), "{key}/{}: Show me", s.key);
                } else {
                    assert_eq!(s.wait, Wait::Next, "{key}/{}", s.key);
                }
            }
            assert!(crate::tour_ui::catalogue(key).is_some_and(|t| t.id == tour.id));
        }
    }

    /// Batch B ships in the same release as batch A (0.7; 0.6.5 is the last release), so it
    /// shares revision 2 (§8.3): CATALOGUE_REV stays 2 and PRE_TOURS_REV stays 2. A new install
    /// (start_rev 0) is offered `secrets`, `snippets` and `pictures`; an install from before
    /// tours that ran 0.6.5 (start_rev 1) gets no card but sees all five as New, with the Help
    /// dot; one that skipped 0.6.5 (start_rev 2) gets no card and nothing New (Q12).
    #[test]
    fn batch_b_is_new_for_0_6_5_and_offered_to_new_installs_only() {
        assert_eq!(crate::tours::CATALOGUE_REV, 2);
        assert_eq!(crate::tours::PRE_TOURS_REV, 2);
        for t in BATCH_B {
            assert_eq!(t.rev, 2, "{}: the revision batch A shipped in", t.key());
        }
        let offered = [&SECRETS, &SNIPPETS, &PICTURES];
        for (start, offers, new) in [(0, true, true), (1, false, true), (2, false, false)] {
            let st = crate::tours::ToursState {
                start_rev: Some(start),
                announced_rev: start.min(1),
                ..Default::default()
            };
            for t in offered {
                assert_eq!(st.may_offer(t), offers, "start_rev {start}: {}", t.key());
            }
            for t in BATCH_B {
                assert_eq!(st.is_new(t), new, "start_rev {start}: {} New", t.key());
                assert!(st.to_announce(t), "start_rev {start}: {}", t.key());
            }
            assert!(
                st.help_news(&BATCH_B, None),
                "start_rev {start}: the Help dot"
            );
            // The card for each trigger, as the app picks it (§3.6).
            for (trigger, tour) in [
                (Trigger::TabOpened(Tab::Secrets), &SECRETS),
                (Trigger::TabOpened(Tab::Snippets), &SNIPPETS),
                (Trigger::FirstPicture, &PICTURES),
            ] {
                let got = crate::tours::offer_now(
                    &st,
                    crate::tours::OfferRun::default(),
                    &tours(),
                    &[trigger],
                    true,
                );
                assert_eq!(
                    got.map(Tour::key),
                    offers.then(|| tour.key()),
                    "start_rev {start}: {trigger:?}"
                );
            }
        }
        // A new install's real settings start at 0: the offers come.
        let dir = crate::store::tests::test_dir("batch-b-new-install");
        let s = Store::load_from(Some(dir.clone()));
        assert_eq!(s.settings.tours.start_rev, Some(0));
        assert!(s.settings.tours.may_offer(&SECRETS));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Click the AccessKit node named `name` in the window (a chip has no anchor of its own).
    fn click_named(ctx: &egui::Context, app: &mut ShelfApp, name: &str) {
        let size = size_for(app, WIDE);
        let (nodes, _) = frame(ctx, app, size, Vec::new());
        let at = nodes
            .iter()
            .find(|n| n.1 == name)
            .unwrap_or_else(|| panic!("nothing named {name:?}"))
            .2
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        app_frame(
            ctx,
            app,
            size,
            vec![egui::Event::PointerMoved(at), button(true)],
        );
        app_frame(ctx, app, size, vec![button(false)]);
        for _ in 0..2 {
            tick(ctx, app, WIDE);
        }
    }

    /// Does the batch B Do step `key` the way the person would: its key, a click on what the
    /// step points at, or typing (and for the shortcut, what it does once pressed).
    fn do_batch_b_step(ctx: &egui::Context, app: &mut ShelfApp, key: &str) {
        use egui::{Key, Modifiers};
        match key {
            // ⌘S opens "Save to Secrets" with its name filled in and the focus in it; Enter
            // there saves.
            "save-secret" => {
                press(ctx, app, Key::S, Modifiers::COMMAND);
                assert!(app.secrets.dialog.is_some(), "the dialog opened");
                press(ctx, app, Key::Enter, Modifiers::NONE);
            }
            "your-secrets" => click_anchor(ctx, app, Anchor::SidebarTab(Tab::Secrets)),
            "show-secret" => click_anchor(ctx, app, Anchor::SecretShow),
            "paste-secret" => click_anchor(ctx, app, Anchor::DetailPaste),
            "make-folder" => press(ctx, app, Key::N, Modifiers::SHIFT | Modifiers::COMMAND),
            "add-snippet" => click_anchor(ctx, app, Anchor::SnippetsNew),
            "insert-date" => click_named(ctx, app, "{date}"),
            "snippets-anywhere" => {
                app.tours
                    .observe(TourEvent::HotkeyPressed(HotAction::Snippets));
                app.open_popup(ctx, PopupTab::Snippets);
                tick(ctx, app, WIDE);
            }
            "delete-one" => press(ctx, app, Key::Backspace, Modifiers::COMMAND),
            "undo" => press(ctx, app, Key::Z, Modifiers::COMMAND),
            // Clear history's keys, then Clear everything in the dialog.
            "clear-all" => {
                let (mods, k) = crate::keys::clear_keys();
                press(ctx, app, k, mods);
                if app.dialogs.confirm_clear {
                    click_anchor(ctx, app, Anchor::ClearDialogEverything);
                }
            }
            "more-actions" => click_anchor(ctx, app, Anchor::DetailMore),
            "code-as-code" => press(ctx, app, Key::E, Modifiers::COMMAND),
            "tidy-it-up" => click_anchor(ctx, app, Anchor::DetailFormat),
            "name-it" => {
                click_anchor(ctx, app, Anchor::PictureName);
                type_text(ctx, app, "Sunset");
            }
            "only-pictures" => {
                click_anchor(ctx, app, Anchor::SidebarFilter(Filter::Images));
            }
            other => panic!("{other} isn't a batch B Do step"),
        }
    }

    /// §9.3 `every_step_can_be_completed`, for batch B: each Do step, started on its own, is
    /// done by the person's own key, click or typing (Done), and by Show me (Shown), in
    /// practice mode.
    #[test]
    fn every_batch_b_step_can_be_completed() {
        for tour in BATCH_B {
            for s in tour.steps.iter().filter(|s| s.kind == StepKind::Do) {
                let tag = format!("{}/{}", tour.key(), s.key);
                let (ctx, mut app) = tour_at(tour, s.key);
                assert!(app.practising(), "{tag}: in practice mode");
                assert_eq!(phase(&app), Phase::Waiting, "{tag}: waiting");
                do_batch_b_step(&ctx, &mut app, s.key);
                for _ in 0..2 {
                    tick(&ctx, &mut app, WIDE);
                }
                assert_eq!(phase(&app), Phase::Done, "{tag}: done by its action");

                let (ctx, mut app) = tour_at(tour, s.key);
                app.tour_input(&ctx, Input::ShowMe, true);
                for _ in 0..3 {
                    tick(&ctx, &mut app, WIDE);
                }
                assert_eq!(phase(&app), Phase::Shown, "{tag}: done by Show me");
            }
        }
        // Show me did what each step asks, in the practice store.
        let (ctx, mut app) = tour_at(&SECRETS, "save-secret");
        let before = app.store.lock_or_recover().secrets.len();
        app.tour_input(&ctx, Input::ShowMe, true);
        assert_eq!(app.store.lock_or_recover().secrets.len(), before + 1);
        let (ctx, mut app) = tour_at(&SNIPPETS, "insert-date");
        app.tour_input(&ctx, Input::ShowMe, true);
        let id = app.snippets.sel_snippet.unwrap();
        let s = app.store.lock_or_recover();
        assert!(s.snippet(id).unwrap().1.content.ends_with("{date}"));
    }

    /// A batch B step waits only for its own action: a pick of a history item isn't a
    /// secret's (K4), another screen isn't Secrets (K2) and the step's own setup moving the
    /// screen doesn't count, another filter isn't Images (F3).
    #[test]
    fn batch_b_steps_ignore_other_actions() {
        let (ctx, mut app) = tour_at(&SECRETS, "paste-secret");
        let clip = app.welcome_plain_item(|_| true).unwrap();
        app.pick(&ctx, Pick::Clip(clip), How::Use);
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Waiting, "a history item");

        // K3 shows Secrets; Back to K2 puts History back: neither is the person opening it.
        let (ctx, mut app) = tour_at(&SECRETS, "show-secret");
        assert_eq!(app.tab, Tab::Secrets);
        app.tour_input(&ctx, Input::Back, true);
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        assert_eq!(app.tab, Tab::History);
        assert_eq!(phase(&app), Phase::Waiting, "the setup's own screen");
        app.tab = Tab::Snippets;
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Waiting, "another screen");
        app.tab = Tab::Secrets;
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Done, "Secrets, however it opened");

        let (ctx, mut app) = tour_at(&PICTURES, "only-pictures");
        app.choose(NavTarget::Filter(Filter::Pinned));
        tick(&ctx, &mut app, WIDE);
        assert_eq!(phase(&app), Phase::Waiting);
    }

    /// The per-system and per-state words (§7.3): K1 names this system's vault, K5 says what
    /// it asks the first time (Windows: nothing), G5 falls back like W3, and D3's success line
    /// says what was cleared, or what Show me opened.
    #[test]
    fn batch_b_words_follow_the_system_and_the_state() {
        let k1 = |vault| {
            (SECRETS.steps[0].copy)(&Ctx {
                vault,
                ..Ctx::default()
            })
            .body
        };
        assert_eq!(
            k1("your macOS Keychain"),
            "Save to Secrets moves an item into your macOS Keychain. Give it a name you'll recognise."
        );
        assert!(k1("Windows Credential Manager").contains("into Windows Credential Manager."));
        assert!(k1("your system keyring (Secret Service)").contains("(Secret Service)"));
        let k5 = |mac, windows| {
            (SECRETS.steps[4].copy)(&Ctx {
                mac,
                windows,
                ..Ctx::default()
            })
            .body
        };
        assert!(k5(true, false).contains("Choose Always Allow."));
        assert_eq!(
            k5(false, true),
            "Your secrets are kept in Windows Credential Manager. Nothing else is needed."
        );
        assert!(k5(false, false).contains("unlock your keyring"));
        // Portuguese has them all.
        crate::i18n::set_language(Language::Portuguese);
        let pt = k1(crate::theme::os_word_for(
            crate::theme::Os::Windows,
            crate::theme::Word::Vault,
        ));
        crate::i18n::set_language(Language::English);
        assert!(
            pt.starts_with("Salvar em Secrets move um item para o Gerenciador"),
            "{pt}"
        );

        let keys = vec!["⇧".to_string(), "⌘".into(), "B".into()];
        let g5 = snippets_anywhere(&Ctx {
            snippets_hotkey: keys.clone(),
            ..Ctx::default()
        });
        assert_eq!(g5.try_it, Some(("Try it: press".into(), keys.clone())));
        assert!(
            snippets_anywhere(&Ctx::default())
                .body
                .starts_with("You haven't set a Snippets shortcut yet.")
        );
        let off = snippets_anywhere(&Ctx {
            snippets_hotkey: keys,
            shortcuts_off: true,
            ..Ctx::default()
        });
        assert!(off.body.starts_with("Shortcuts can't be set up"));
        // No Snippets shortcut: G5 is done as it starts, with Next.
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.hotkey_snippets.clear();
        app.open_tour_at(&ctx, &SNIPPETS, 4, None);
        assert_eq!(phase(&app), Phase::Done);

        let d3 = |cleared| {
            (DELETE.steps[2].copy)(&Ctx {
                cleared,
                ..Ctx::default()
            })
            .success
            .unwrap()
        };
        assert_eq!(d3(Some(true)), "Cleared. Your pinned items stayed.");
        assert_eq!(d3(Some(false)), "Cleared. Here only the sample items went.");
        assert!(d3(None).starts_with("This is Clear history."));
        // In the app: Clear everything says so.
        let (ctx, mut app) = tour_at(&DELETE, "clear-all");
        do_batch_b_step(&ctx, &mut app, "clear-all");
        assert_eq!(crate::tour_ui::copy_ctx(&app).cleared, Some(false));
    }

    /// §6.5 for the `delete` tour: in practice mode "Deleted · Undo" stays up while the Undo
    /// step waits, however long that is, and ⌘Z then works; once the step is left the toast
    /// keeps its 5 s again.
    #[test]
    fn the_undo_step_holds_its_toast() {
        let (ctx, mut app) = tour_at(&DELETE, "undo");
        assert!(app.undo_open(&ctx), "something to undo");
        assert!(app.toasts.hold);
        // Its 5 s are long gone.
        let past = ctx.input(|i| i.time) - 1.0;
        app.toasts.undo.as_mut().unwrap().until = past;
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        assert!(app.undo_open(&ctx), "still offered while the step waits");
        assert!(last_hit(&ctx, Anchor::UndoToast).is_some(), "and shown");
        do_batch_b_step(&ctx, &mut app, "undo");
        assert_eq!(phase(&app), Phase::Done);

        // The next step holds nothing.
        let (ctx, mut app) = tour_at(&DELETE, "undo");
        app.tour_input(&ctx, Input::ShowMe, true);
        app.delete_clip(&ctx, app.welcome_plain_item(|_| true).unwrap());
        app.tour_input(&ctx, Input::Next, true);
        assert!(!app.toasts.hold, "step 3 doesn't hold it");
        app.toasts.undo.as_mut().unwrap().until = ctx.input(|i| i.time) - 1.0;
        for _ in 0..2 {
            tick(&ctx, &mut app, WIDE);
        }
        assert!(app.toasts.undo.is_none(), "over after its time");
    }

    /// The `delete` tour's Undo never crosses the swap (§4.2, §9.3): a sample deleted in the
    /// tour and the tour left, ⌘Z changes nothing real; a real item deleted just before the
    /// tour, ⌘Z in the tour changes nothing in the practice store, and the deletion stands.
    #[test]
    fn the_delete_tours_undo_never_crosses_the_swap() {
        let (dir, real) = real_store("delete-tour-undo");
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store = Arc::new(Mutex::new(real));
        let real = Arc::clone(&app.store);
        let before = data(&real.lock_or_recover());
        app.start_tour(&ctx, &DELETE, None);
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        do_batch_b_step(&ctx, &mut app, "delete-one");
        assert!(
            app.toasts.undo.is_some(),
            "the sample can be undone in the tour"
        );
        app.tour_input(&ctx, Input::Leave, true);
        assert!(!app.practising());
        assert!(app.toasts.undo.is_none() && !app.toasts.hold);
        press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(
            data(&real.lock_or_recover()),
            before,
            "nothing real restored"
        );

        // A real deletion, then the tour: its Undo is gone, and stays gone.
        let id = real.lock_or_recover().clips[0].id;
        app.delete_clip(&ctx, id);
        let deleted = data(&real.lock_or_recover());
        app.start_tour(&ctx, &DELETE, Some("undo"));
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        let practice = data(&app.store.lock_or_recover());
        assert!(
            app.toasts.undo.as_ref().is_some_and(|u| match &u.deleted {
                crate::undo::Deleted::Clip(d) => d.id() != id,
                crate::undo::Deleted::Snippet(_) => false,
            }),
            "only the step's own sample can be undone"
        );
        app.tour_input(&ctx, Input::Leave, true);
        press(&ctx, &mut app, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_ne!(practice, deleted);
        assert_eq!(
            data(&real.lock_or_recover()),
            deleted,
            "the real deletion stands"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The `CLIPCRAFT_OPEN_TOUR` hook replays every earlier step's setup inside practice mode:
    /// opening any batch B step (some of which delete a sample, or open the pop-up) leaves the
    /// real store, its vault and the clipboard as they were.
    #[test]
    fn the_hook_replays_batch_b_setups_in_practice_mode() {
        for tour in BATCH_B {
            for i in 0..tour.steps.len() {
                let ctx = crate::theme::a11y_check::context();
                let mut app = test_app(&ctx);
                let real = Arc::clone(&app.store);
                let before = data(&real.lock_or_recover());
                app.open_tour_at(&ctx, tour, i, None);
                assert!(app.practising(), "{}:{i}", tour.key());
                for _ in 0..2 {
                    tick(&ctx, &mut app, WIDE);
                }
                assert_eq!(data(&real.lock_or_recover()), before, "{}:{i}", tour.key());
                assert_eq!(app.clipboard.writes, 0);
                assert_eq!(crate::secrets::SYSTEM_CALLS.with(std::cell::Cell::get), 0);
            }
        }
    }

    #[test]
    fn the_whole_secrets_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&SECRETS);
    }

    #[test]
    fn the_whole_snippets_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&SNIPPETS);
    }

    #[test]
    fn the_whole_delete_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&DELETE);
    }

    #[test]
    fn the_whole_detail_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&DETAIL);
    }

    #[test]
    fn the_whole_pictures_tour_leaves_real_data_and_the_clipboard_alone() {
        the_whole_tour_leaves_real_data_and_the_clipboard_alone(&PICTURES);
    }
}
