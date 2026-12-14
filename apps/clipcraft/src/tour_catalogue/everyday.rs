//! Batch A (T7, §7.3): the practice tours of everyday use: popup, history, search, pins and
//! temporary.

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
    Ctx, EventMatch, IdMatch, PickResult, Run, SandboxKind, Step, StepCopy, StepKind, Tour, TourId,
    Trigger, Wait,
};
use eframe::egui;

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
        optional: false,
    },
    // P3
    Step {
        key: "snippets-tab",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::PopupTabChanged(Some(PopupTab::Snippets))),
        anchor: &[Anchor::PopupTabs],
        place: Side::Right,
        copy: |_| {
            // The key that switches is the keymap's (Q7 of docs/specs/shortcuts.md): Tab until
            // the person changes it, and nothing to name when they took it away.
            match crate::keymap::shown("popup.switch") {
                Some(keys) => StepCopy::new(
                    t("Snippets are one key away"),
                    &tf("Press {} to switch between History, Snippets and Symbols.", &[&keys]),
                )
                .try_it(t("Try it: press"), &caps_for("popup.switch"))
                .success(&tf(
                    "These are your Snippets. Press {} to go on to Symbols, and once more to come back to History.",
                    &[&keys],
                )),
                None => StepCopy::new(
                    t("Snippets are one key away"),
                    t("Click the tabs to switch between History, Snippets and Symbols."),
                )
                .try_it(t("Try it: click Snippets."), &[])
                .success(t("These are your Snippets.")),
            }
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
        optional: false,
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
pub(super) fn open_popup_copy(c: &Ctx) -> StepCopy {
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
    .success(t(
        "Here it is. Press the shortcut again to move to the next item.",
    ))
}

/// P4's words: what ⏎ and Copy only do, and what the pick was.
pub(super) fn paste_or_copy(c: &Ctx) -> StepCopy {
    let (body, keys) = if c.pick == PickResult::Copies {
        (
            tf(
                "{} copies it, so you can paste it yourself.",
                &[&crate::keymap::key_or_none("list.use")],
            ),
            caps_for("list.use"),
        )
    } else {
        (
            tf(
                "{} pastes into the app you were in. {} only copies it, so you can paste it yourself.",
                &[
                    &crate::keymap::key_or_none("list.use"),
                    &crate::keymap::key_or_none("list.copy_only"),
                ],
            ),
            caps_for("list.copy_only"),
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
                &tf(
                    "Click an item, or move with {}. Its details show on the right. Shift-click or ⌘-click (Ctrl-click) picks several to paste together, or one by one with {}.",
                    &[
                        &crate::keymap::pair_or_none("list.up", "list.down"),
                        &crate::keymap::key_or_none("queue.start"),
                    ],
                ),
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
                tf(
                    "Press {}, double-click, or click Copy. ClipCraft copies it, so you can paste it yourself.",
                    &[&crate::keymap::key_or_none("list.use")],
                )
            } else {
                tf(
                    "Press {}, double-click, or click Paste. ClipCraft steps aside and pastes it into the app you were in.",
                    &[&crate::keymap::key_or_none("list.use")],
                )
            };
            StepCopy::new(t("Use it"), &body).success(t("Done (practice: nothing was pasted)."))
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
        copy: |_| {
            StepCopy::new(
                t("Quick numbers"),
                &tf(
                    "The first nine items have numbers. {} uses one straight away.",
                    &[&crate::keymap::quick_or_none()],
                ),
            )
            .try_it(t("Try it: press"), &caps_for("list.quick_3"))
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
                t("Type a few letters. The list keeps only what matches. The same key finds the search box on Snippets, Secrets and the pop-up."),
            )
            .try_it(
                &tf(
                    "Try it: press {} and type “order”.",
                    &[&crate::keymap::key_or_none("list.search")],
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
                "The Pinned list shows only pinned items. Press {} again to unpin. With a pin selected, {} gives it a title, {} moves it, and {} edits its text.",
                &[
                    &crate::keymap::key_or_none("history.pin"),
                    &crate::keymap::key_or_none("history.title"),
                    &crate::keymap::pair_or_none("list.reorder_up", "list.reorder_down"),
                    &crate::keymap::key_or_none("history.edit"),
                ],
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
                    t(
                        "Choose the time, what counts as sensitive, and whether ClipCraft tells you, in Settings → Privacy & secrets.",
                    ),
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
    pub(super) fn whole_list(&mut self) {
        self.history.search.clear();
        self.history.filter = Filter::All;
    }

    /// The pop-up open on History with an empty search field.
    pub(super) fn popup_step_base(&mut self, ctx: &egui::Context) {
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
    pub(super) fn list_order(&self) -> Vec<u64> {
        let s = self.store.lock_or_recover();
        let all = s.ordered();
        let pinned = all.iter().filter(|c| c.pinned);
        let rest = all.iter().filter(|c| !c.pinned);
        pinned.chain(rest).map(|c| c.id).collect()
    }

    /// Select `id` as the step's target, scrolled into view.
    pub(super) fn tour_select(&mut self, id: Option<u64>) {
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
    pub(super) fn reused_sample(&self) -> Option<u64> {
        self.welcome_plain_item(|c| {
            !c.pinned && c.text().is_some_and(|t| t.starts_with("Meeting notes"))
        })
        .or_else(|| self.welcome_plain_item(|c| !c.pinned))
    }

    /// Where the `temporary` steps start: History, with the sample card number (or else any
    /// temporary text) selected as the step's target. Practice mode keeps the target from
    /// expiring under the step (§4.2).
    pub(super) fn temporary_base(&mut self, ctx: &egui::Context) {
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
