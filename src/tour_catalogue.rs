//! The tours themselves (docs/specs/tours.md §7.3, §7.4): each tour's steps, what they point
//! at, what they wait for, their setup and Show me, and their words for each system and state.
//!
//! The types are `tours.rs`, the overlay that shows a step is `tour_ui.rs`, and a practice tour
//! runs in practice mode (`practice.rs`), so every setup and Show me here acts on the practice
//! store. Only the welcome tour exists so far (T4); T7–T9 add the others.
//!
//! Every visible word goes through `t` or `tf` at the call, so `i18n_check` sees it (§7.1).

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

/// Every tour of the catalogue, in the §2.1 rank.
pub static TOURS: [&Tour; 1] = [&WELCOME];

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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::tests::{app_frame, test_app};
    use crate::i18n::Language;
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

    /// §9.4 test 1, for `welcome`: every step's anchor is drawn at 1100 × 680 and 760 × 480 (the
    /// pop-up step in the pop-up, with and without its preview), in English and Portuguese, at
    /// interface sizes 1.0 and 1.3; the card is inside the window and off the anchor (unless
    /// docked and compact). W6 points at the status bar's Help button.
    #[test]
    fn every_welcome_step_anchor_is_drawn() {
        let mut bad = Vec::new();
        let mut checked = 0;
        for lang in [Language::English, Language::Portuguese] {
            for scale in [1.0, 1.3] {
                for window in [WIDE, NARROW] {
                    for preview in [true, false] {
                        for (i, s) in WELCOME.steps.iter().enumerate() {
                            // Only the pop-up step depends on the preview.
                            if !preview && s.key != "pick-one" {
                                continue;
                            }
                            let ctx = crate::theme::a11y_check::context();
                            let mut app = test_app(&ctx);
                            {
                                let mut st = app.store.lock_or_recover();
                                st.settings.language = lang;
                                st.settings.ui_scale = scale;
                                st.settings.popup_preview = preview;
                            }
                            app.open_tour_at(&ctx, &WELCOME, i, None);
                            for _ in 0..5 {
                                tick(&ctx, &mut app, window);
                            }
                            checked += 1;
                            // In points: the interface size zooms the window's content.
                            let bounds = ctx.content_rect();
                            let tag = format!(
                                "{lang:?} ×{scale} {:?} preview {preview}: {}",
                                bounds.size(),
                                s.key
                            );
                            assert!((ctx.zoom_factor() - scale).abs() < 0.01, "{tag}: zoomed");
                            let Some(card) = ctx.memory(|m| m.area_rect(crate::tour_ui::card_id()))
                            else {
                                bad.push(format!("{tag}: no card"));
                                continue;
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
                            let target = app.tours.run.as_ref().and_then(Run::target);
                            let hit = anchors
                                .iter()
                                .find_map(|a| last_hit(&ctx, a.resolve(target)));
                            let Some(h) = hit else {
                                bad.push(format!("{tag}: none of {anchors:?} drawn"));
                                continue;
                            };
                            if !bounds.expand(0.5).contains_rect(h.visible) {
                                bad.push(format!("{tag}: anchor {:?} outside", h.visible));
                            }
                            let compact = placement.is_some_and(|p| p.compact);
                            if card.intersects(h.visible) && !compact {
                                bad.push(format!("{tag}: card {card:?} covers {:?}", h.visible));
                            }
                        }
                    }
                }
            }
        }
        crate::i18n::set_language(Language::English);
        assert!(checked >= 48, "{checked}");
        assert!(bad.is_empty(), "{}", bad.join("\n"));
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
}
