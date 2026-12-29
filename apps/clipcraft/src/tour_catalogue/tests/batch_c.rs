use super::*;

// -------------------------------------------------------------- batch C (T9)

pub(super) const BATCH_C: [&Tour; if cfg!(feature = "app-store") { 13 } else { 15 }] = [
    &PRIVACY,
    #[cfg(not(feature = "app-store"))]
    &AI_TOOLS,
    &APPEARANCE,
    &SHORTCUTS,
    &TRAY,
    &IMPORT_EXPORT,
    &BACKUPS,
    &POPUP_OPTIONS,
    #[cfg(not(feature = "app-store"))]
    &UPDATES,
    &HEALTH,
    &RESET,
    &START_FRESH,
    &TYPES,
    &ORDER,
    &MENU,
];

/// What revision 3 added or gave a step (0.15.0): three tours, and a step each in
/// `import-export` and `detail`.
pub(super) const REV_3: [&Tour; if cfg!(feature = "app-store") { 4 } else { 5 }] = [
    &FILES,
    #[cfg(not(feature = "app-store"))]
    &AI_TOOLS,
    &BACKUPS,
    &IMPORT_EXPORT,
    &DETAIL,
];

/// The tours that only point at buttons that export, import, reset or set data aside
/// (§4.1: "Real, Look only"), `updates`, which points at the update check, and `ai-tools`,
/// which points at the switch and the grants and changes none of them.
pub(super) const LOOK_ONLY: [&Tour; if cfg!(feature = "app-store") { 4 } else { 6 }] = [
    &IMPORT_EXPORT,
    &BACKUPS,
    &RESET,
    &START_FRESH,
    #[cfg(not(feature = "app-store"))]
    &UPDATES,
    #[cfg(not(feature = "app-store"))]
    &AI_TOOLS,
];

/// A test app with the batch C tours' state: the history unreadable (for `start-fresh`)
/// and "keep running" on (for `tray`), as a person meeting those tours would have it.
pub(super) fn batch_c_app(ctx: &egui::Context) -> ShelfApp {
    let mut app = test_app(ctx);
    stuck(&mut app);
    app.store.lock_or_recover().settings.close_to_tray = true;
    app
}

/// The history can't be read this session (as `CLIPCRAFT_HISTORY=unreadable` does).
pub(super) fn stuck(app: &mut ShelfApp) {
    app.real_store()
        .lock_or_recover()
        .unreadable
        .push(("history.db", "file is not a database".into()));
}

pub(super) fn batch_c_at(tour: &'static Tour, key: &str) -> (egui::Context, ShelfApp) {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = batch_c_app(&ctx);
    let i = tour.steps.iter().position(|s| s.key == key).unwrap();
    app.open_tour_at(&ctx, tour, i, None);
    // Until the row the step scrolls to has settled (the page scrolls smoothly, and a
    // test's frames are 1/60 s apart), so a click lands where the person would click.
    for _ in 0..40 {
        tick(&ctx, &mut app, WIDE);
    }
    (ctx, app)
}

/// What the window's screen-reader tree names, after a frame.
pub(super) fn names(ctx: &egui::Context, app: &mut ShelfApp) -> Vec<String> {
    let size = size_for(app, WIDE);
    let (nodes, _) = frame(ctx, app, size, Vec::new());
    nodes.into_iter().map(|n| n.1).collect()
}

/// The batch C tours (§7.4) and the Real tours of revision 3: Real tours of the spec's lengths,
/// at the revision they shipped or last changed in (§8.3), offered only by their own triggers (§3.6); the three
/// that point at data-moving buttons are Look only, with no Show me (§4.1).
#[test]
fn the_batch_c_tours_are_the_specs() {
    for (tour, key, steps, offer, rev) in [
        (&PRIVACY, "privacy", 5, None, 2),
        #[cfg(not(feature = "app-store"))]
        (
            &AI_TOOLS,
            "ai-tools",
            5,
            Some(Trigger::SectionOpened(Section::AiTools)),
            3,
        ),
        (
            &APPEARANCE,
            "appearance",
            4,
            Some(Trigger::SectionOpened(Section::Appearance)),
            2,
        ),
        (&SHORTCUTS, "shortcuts", 3, None, 2),
        (&TRAY, "tray", 3, Some(Trigger::FirstClose), 2),
        (&IMPORT_EXPORT, "import-export", 5, None, 3),
        (&BACKUPS, "backups", 4, None, 3),
        (&POPUP_OPTIONS, "popup-options", 3, None, 2),
        #[cfg(not(feature = "app-store"))]
        (&UPDATES, "updates", 2, None, 2),
        (&HEALTH, "health", 3, None, 2),
        (&RESET, "reset", 3, None, 2),
        (&START_FRESH, "start-fresh", 4, Some(Trigger::Unreadable), 2),
        (&TYPES, "types", 3, None, 2),
        (&ORDER, "order", 2, None, 2),
        (&MENU, "menu", 3, None, 2),
    ] {
        assert_eq!(tour.key(), key);
        assert_eq!(
            tour.sandbox,
            SandboxKind::Real,
            "{key}: never in practice mode"
        );
        assert_eq!(tour.steps.len(), steps, "{key}");
        assert_eq!(tour.offer_on, offer, "{key}");
        assert_eq!(
            tour.rev, rev,
            "{key}: the revision it shipped or last changed in"
        );
        assert!(crate::tour_ui::catalogue(key).is_some_and(|t| t.id == tour.id));
        for s in tour.steps {
            if s.kind == StepKind::Look {
                assert_eq!(s.wait, Wait::Next, "{key}/{}", s.key);
                assert!(!s.optional, "{key}/{}", s.key);
            }
        }
    }
    for tour in LOOK_ONLY {
        for s in tour.steps {
            assert_eq!(
                s.kind,
                StepKind::Look,
                "{}/{}: Look only",
                tour.key(),
                s.key
            );
            assert!(s.show_me.is_none(), "{}/{}: no Show me", tour.key(), s.key);
        }
    }
    // The settings tours, and only they, have something to put back (§4.5, §7.4).
    for tour in TOURS {
        let settings = [
            TourId::Appearance,
            TourId::Shortcuts,
            TourId::PopupOptions,
            TourId::Types,
            TourId::Order,
            TourId::Menu,
        ]
        .contains(&tour.id);
        assert_eq!(
            !put_back_fields(tour.id).is_empty(),
            settings,
            "{}: put-back list",
            tour.key()
        );
    }
    // The optional steps of §7.4: Next goes on while they wait.
    let optional: Vec<String> = TOURS
        .iter()
        .flat_map(|t| t.steps.iter().map(move |s| (t, s)))
        .filter(|(_, s)| s.optional)
        .map(|(t, s)| format!("{}/{}", t.key(), s.key))
        .collect();
    assert_eq!(optional, ["types/spot-code", "order/what-comes-first"]);
}

/// §9.4 test 5, `every_flow_has_a_tour`: the catalogue has one tour for each flow of §2
/// (F01–F27, in the §2.1 rank), and no other.
#[test]
fn every_flow_has_a_tour() {
    let flows = [
        "welcome",
        "popup",
        "history",
        "search",
        "pins",
        "temporary",
        "secrets",
        "snippets",
        "delete",
        "detail",
        "pictures",
        "files",
        "privacy",
        #[cfg(not(feature = "app-store"))]
        "ai-tools",
        "appearance",
        "shortcuts",
        "tray",
        "import-export",
        "backups",
        "popup-options",
        #[cfg(not(feature = "app-store"))]
        "updates",
        "health",
        "reset",
        "start-fresh",
        "types",
        "order",
        "menu",
    ];
    let got: Vec<&str> = TOURS.iter().map(|t| t.key()).collect();
    assert_eq!(got, flows);
    #[allow(unused_mut, reason = "the store edition takes one out")]
    let mut all: Vec<&str> = TourId::ALL.iter().map(|t| t.key()).collect();
    // The id stays, since settings.json keeps its progress; there is no tour behind it.
    #[cfg(feature = "app-store")]
    all.retain(|k| *k != "updates" && *k != "ai-tools");
    assert_eq!(all, flows, "TourId::ALL");
}

/// §8.3 as built: batch C shipped in the same release as batches A and B, at revision 2, and
/// PRE_TOURS_REV stays 2. A new install (`start_rev` 0) sees it New and gets its offers; an
/// install from before tours that ran 0.6.5 (`start_rev` 1) sees it New with the Help dot, but
/// no offer; one that starts at 2 sees New only what revision 3 added or changed.
#[test]
fn batch_c_is_new_for_0_6_5_and_offered_to_new_installs_only() {
    assert_eq!(crate::tours::PRE_TOURS_REV, 2);
    for (start, offers, new) in [(0, true, true), (1, false, true), (2, false, false)] {
        let st = crate::tours::ToursState {
            start_rev: Some(start),
            announced_rev: start.min(1),
            ..Default::default()
        };
        for t in [&APPEARANCE, &TRAY, &START_FRESH] {
            assert_eq!(st.may_offer(t), offers, "start_rev {start}: {}", t.key());
        }
        for t in BATCH_C {
            let new = new || t.rev > start;
            assert_eq!(st.is_new(t), new, "start_rev {start}: {} New", t.key());
            assert!(st.to_announce(t), "start_rev {start}: {}", t.key());
        }
        assert!(
            st.help_news(&BATCH_C, None),
            "start_rev {start}: the Help dot"
        );
        let got = crate::tours::offer_now(
            &st,
            crate::tours::OfferRun::default(),
            &tours(),
            &[Trigger::SectionOpened(Section::Appearance)],
            true,
        );
        assert_eq!(
            got.map(Tour::key),
            offers.then_some("appearance"),
            "start_rev {start}: the Appearance card"
        );
        // The first close and an unreadable history aren't cards (§3.6).
        let none = crate::tours::offer_now(
            &st,
            crate::tours::OfferRun::default(),
            &tours(),
            &[Trigger::FirstClose, Trigger::Unreadable],
            true,
        );
        assert!(none.is_none(), "start_rev {start}");
    }
}

/// Revision 3 (0.15.0): `files`, `ai-tools` and `backups` are new, and `import-export` and
/// `detail` got a step. Everyone who had tours before sees them New, with the Help dot, and
/// gets the cards of the two that have one, whatever revision they started at; an install
/// that starts at 3 sees nothing new. A tour finished at revision 2 that changed is Updated.
#[test]
fn revision_3_is_new_for_everyone_and_offered_by_its_triggers() {
    assert_eq!(crate::tours::CATALOGUE_REV, 3);
    let highest = TOURS.iter().map(|t| t.rev).max();
    assert_eq!(highest, Some(crate::tours::CATALOGUE_REV));
    let at_3: Vec<&str> = TOURS
        .iter()
        .filter(|t| t.rev == 3)
        .map(|t| t.key())
        .collect();
    let mut want: Vec<&str> = REV_3.iter().map(|t| t.key()).collect();
    want.sort_by_key(|k| TOURS.iter().position(|t| t.key() == *k));
    assert_eq!(at_3, want);
    for start in [0, 1, 2] {
        let st = crate::tours::ToursState {
            start_rev: Some(start),
            announced_rev: start,
            ..Default::default()
        };
        for t in REV_3 {
            assert!(st.is_new(t), "start_rev {start}: {} New", t.key());
            assert!(st.to_announce(t), "start_rev {start}: {}", t.key());
        }
        assert!(
            st.help_news(&REV_3, None),
            "start_rev {start}: the Help dot"
        );
        #[cfg_attr(
            feature = "app-store",
            allow(
                clippy::single_element_loop,
                reason = "the store edition has no AI tools tour"
            )
        )]
        for (trigger, tour) in [
            #[cfg(not(feature = "app-store"))]
            (Trigger::SectionOpened(Section::AiTools), &AI_TOOLS),
            (Trigger::FirstFiles, &FILES),
        ] {
            let got = crate::tours::offer_now(
                &st,
                crate::tours::OfferRun::default(),
                &tours(),
                &[trigger],
                true,
            );
            assert_eq!(got.map(Tour::key), Some(tour.key()), "start_rev {start}");
        }
    }
    let st = crate::tours::ToursState {
        start_rev: Some(3),
        announced_rev: 3,
        ..Default::default()
    };
    for t in REV_3 {
        assert!(!st.is_new(t), "{}: nothing new at 3", t.key());
        assert!(!st.may_offer(t), "{}: no card at 3", t.key());
    }
    assert!(!st.help_news(&REV_3, None));
    // Done at revision 2, then given a step: Updated in the hub.
    let mut st = crate::tours::ToursState {
        start_rev: Some(0),
        ..Default::default()
    };
    st.set_progress(&DETAIL, crate::tours::Progress::Done, 1);
    if let Some(crate::tours::Slot::Known(r)) = st.records.get_mut("detail") {
        r.rev = 2;
    }
    assert!(st.is_updated(&DETAIL));
}

#[cfg(not(feature = "app-store"))]
#[test]
fn every_ai_tools_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&AI_TOOLS);
}

#[test]
fn every_backups_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&BACKUPS);
}

#[test]
fn every_privacy_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&PRIVACY);
}

#[test]
fn every_appearance_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&APPEARANCE);
}

#[test]
fn every_shortcuts_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&SHORTCUTS);
}

#[test]
fn every_tray_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&TRAY);
}

#[test]
fn every_import_export_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&IMPORT_EXPORT);
}

#[test]
fn every_popup_options_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&POPUP_OPTIONS);
}

#[cfg(not(feature = "app-store"))]
#[test]
fn every_updates_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&UPDATES);
}

#[test]
fn every_health_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&HEALTH);
}

#[test]
fn every_reset_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&RESET);
}

#[test]
fn every_start_fresh_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&START_FRESH);
}

#[test]
fn every_types_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&TYPES);
}

#[test]
fn every_order_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&ORDER);
}

#[test]
fn every_menu_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&MENU);
}

/// One frame with ⌘ (Ctrl) held down on its own, as the person holding it.
pub(super) fn hold_command(ctx: &egui::Context, app: &mut ShelfApp) {
    let size = size_for(app, WIDE);
    app_frame(
        ctx,
        app,
        size,
        vec![egui::Event::ModifiersChanged(egui::Modifiers::COMMAND)],
    );
    app_frame(ctx, app, size, Vec::new());
    app_frame(
        ctx,
        app,
        size,
        vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)],
    );
    tick(ctx, app, WIDE);
}

/// Does the batch C Do step `key` the way the person would: the switch, the card or box
/// they click, the key they hold, the window they close and bring back.
pub(super) fn do_batch_c_step(ctx: &egui::Context, app: &mut ShelfApp, key: &str) {
    match key {
        "pause-saving" => click_anchor(ctx, app, Anchor::SavingSwitch),
        "pick-theme" => click_named(ctx, app, "Forest"),
        "pick-accent" => {
            let now = app.store.lock_or_recover().settings.accent;
            let other = crate::theme::Accent::ALL
                .into_iter()
                .find(|a| *a != now)
                .unwrap();
            click_named(ctx, app, other.name());
        }
        "hold-to-see" => hold_command(ctx, app),
        "keep-on-screen" => click_anchor(ctx, app, Anchor::StatusKeysButton),
        // The window's close button, with "keep running" on, after the first time.
        "close-it" => app.hide_window(ctx),
        // The tray's Open ClipCraft…, or the shortcut.
        "bring-it-back" => app.show_full_from(ctx, crate::tours::ShownFrom::Tray),
        "spot-code" => {
            click_named(ctx, app, "Mark what I copy as code when it looks like code");
        }
        "what-comes-first" => {
            let now = app.store.lock_or_recover().settings.sort_by;
            let want = if now == crate::store::SortBy::MostUsed {
                "Time copied"
            } else {
                "Most used"
            };
            // The drop-down itself (its row's label has the same name).
            let size = size_for(app, WIDE);
            let (nodes, _) = frame(ctx, app, size, Vec::new());
            let at = nodes
                .iter()
                .find(|n| n.1 == "Sort history by" && n.0 == egui::accesskit::Role::ComboBox)
                .expect("the Sort history by drop-down")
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
            tick(ctx, app, WIDE);
            click_named(ctx, app, want);
            let after = app.store.lock_or_recover().settings.sort_by;
            assert_ne!(after, now, "the drop-down changed the order");
        }
        other => panic!("{other} isn't a batch C Do step"),
    }
    for _ in 0..2 {
        tick(ctx, app, WIDE);
    }
}

/// §9.3 `every_step_can_be_completed`, for batch C: each Do step, started on its own, is
/// done by the person's own click, key or window, and Show me marks it shown without
/// changing a single setting (on a Real tour Show me never acts for them, Q10).
#[test]
fn every_batch_c_step_can_be_completed() {
    for tour in BATCH_C {
        for s in tour.steps.iter().filter(|s| s.kind == StepKind::Do) {
            let tag = format!("{}/{}", tour.key(), s.key);
            let (ctx, mut app) = batch_c_at(tour, s.key);
            assert!(!app.practising(), "{tag}: on the real app");
            assert_eq!(phase(&app), Phase::Waiting, "{tag}: waiting");
            do_batch_c_step(&ctx, &mut app, s.key);
            assert_eq!(phase(&app), Phase::Done, "{tag}: done by its action");

            let (ctx, mut app) = batch_c_at(tour, s.key);
            if s.optional {
                // No Show me: the primary is Next, which moves on unanswered.
                let at = app.tours.run.as_ref().unwrap().step();
                assert!(
                    names(&ctx, &mut app).iter().all(|n| n != "Show me"),
                    "{tag}"
                );
                click_named(
                    &ctx,
                    &mut app,
                    if at + 1 == tour.steps.len() {
                        "Done"
                    } else {
                        "Next"
                    },
                );
                let run = app.tours.run.as_ref().map(Run::step);
                assert!(run.is_none_or(|i| i > at), "{tag}: moved on");
                continue;
            }
            let before = data(&app.store.lock_or_recover());
            app.tour_input(&ctx, Input::ShowMe, true);
            for _ in 0..3 {
                tick(&ctx, &mut app, WIDE);
            }
            assert_eq!(phase(&app), Phase::Shown, "{tag}: done by Show me");
            assert_eq!(
                data(&app.store.lock_or_recover()),
                before,
                "{tag}: Show me changed nothing"
            );
        }
    }
}

/// A batch C step waits only for its own action: an accent isn't a theme, a window shown
/// isn't one hidden, another setting isn't the one the step points at.
#[test]
fn batch_c_steps_ignore_other_actions() {
    let (ctx, mut app) = batch_c_at(&APPEARANCE, "pick-theme");
    click_named(&ctx, &mut app, "Rose");
    assert_eq!(phase(&app), Phase::Waiting, "an accent isn't a theme");
    let (ctx, mut app) = batch_c_at(&TRAY, "close-it");
    app.show_full(&ctx);
    tick(&ctx, &mut app, WIDE);
    assert_eq!(phase(&app), Phase::Waiting, "shown isn't hidden");
    let (ctx, mut app) = batch_c_at(&TYPES, "spot-code");
    click_named(&ctx, &mut app, "Pictures and screenshots");
    assert_eq!(phase(&app), Phase::Waiting, "Save pictures isn't Spot code");
}

/// The tray tour is skipped up to its last step while closing the window would quit (keep
/// running off), and says why; the accent step is skipped for a theme with its own accent;
/// the confidential step is the Mac's only.
#[test]
fn batch_c_steps_follow_the_state() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.close_to_tray = false;
    app.start_tour(&ctx, &TRAY, None);
    assert_eq!(
        app.tours.run.as_ref().map(Run::step),
        Some(2),
        "straight to Quit"
    );
    let body = (TRAY.steps[2].copy)(&crate::tour_ui::copy_ctx(&app)).body;
    assert!(body.contains("keep running is off"), "{body}");

    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    crate::settings_ui::ThemeCard::Forest.apply(&mut app.store.lock_or_recover().settings);
    app.start_tour(&ctx, &APPEARANCE, None);
    app.tour_input(&ctx, Input::ShowMe, true);
    app.tour_input(&ctx, Input::Next, true);
    assert_eq!(
        app.tours
            .run
            .as_ref()
            .map(|r| APPEARANCE.steps[r.step()].key),
        Some("language"),
        "Forest has its own accent"
    );

    let c = |mac| Ctx {
        mac,
        ..Ctx::default()
    };
    assert!((TYPES.steps[1].when)(&c(true)));
    assert!(!(TYPES.steps[1].when)(&c(false)));
    // The words follow the system: menu bar on a Mac, tray elsewhere.
    let mac = (PRIVACY.steps[1].copy)(&c(true)).body;
    let other = (PRIVACY.steps[1].copy)(&c(false)).body;
    assert!(
        mac.contains("menu-bar") && other.contains("tray"),
        "{mac} / {other}"
    );
}

/// `privacy`: pausing in step 1 is the person's own Pause, and the steps after it offer
/// Resume, which turns saving back on.
#[test]
fn the_privacy_tour_offers_resume_after_a_pause() {
    let (ctx, mut app) = batch_c_at(&PRIVACY, "pause-saving");
    do_batch_c_step(&ctx, &mut app, "pause-saving");
    assert!(app.real_store().lock_or_recover().paused);
    app.tour_input(&ctx, Input::Next, true);
    // "Skip one copy" is at the foot of Exclusions: until it has scrolled into view and the
    // card shows.
    for _ in 0..40 {
        tick(&ctx, &mut app, WIDE);
        if names(&ctx, &mut app).iter().any(|n| n == "Resume saving") {
            break;
        }
    }
    assert!(names(&ctx, &mut app).iter().any(|n| n == "Resume saving"));
    click_named(&ctx, &mut app, "Resume saving");
    assert!(!app.real_store().lock_or_recover().paused, "saving again");
    assert!(app.tours.run.is_some(), "Resume doesn't end the tour");
    assert!(names(&ctx, &mut app).iter().all(|n| n != "Resume saving"));
}

/// The person's own settings changes during `tour`, through the real controls: what
/// `changes` does is up to the test. Returns the app at the tour's last step.
pub(super) fn settings_tour(
    tour: &'static Tour,
    dir_name: &str,
    changes: impl FnOnce(&egui::Context, &mut ShelfApp),
) -> (PathBuf, egui::Context, ShelfApp) {
    let (dir, real) = real_store(dir_name);
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.store = Arc::new(Mutex::new(real));
    app.start_tour(&ctx, tour, None);
    for _ in 0..3 {
        tick(&ctx, &mut app, WIDE);
    }
    changes(&ctx, &mut app);
    // On to the last step, as the person would: done, shown or skipped.
    for _ in 0..10 {
        let Some(run) = app.tours.run.clone() else {
            break;
        };
        if run.step() + 1 == tour.steps.len() {
            break;
        }
        let input = if run.phase() == Phase::Waiting {
            Input::SkipStep
        } else {
            Input::Next
        };
        app.tour_input(&ctx, input, true);
        tick(&ctx, &mut app, WIDE);
    }
    // Until the last step's row has scrolled into view and the card follows it.
    let last = &tour.steps[tour.steps.len() - 1];
    for _ in 0..40 {
        tick(&ctx, &mut app, WIDE);
        if last.anchor.iter().any(|a| last_hit(&ctx, *a).is_some()) {
            break;
        }
    }
    for _ in 0..3 {
        tick(&ctx, &mut app, WIDE);
    }
    (dir, ctx, app)
}

/// The bytes of `settings.json` once the store is saved, with the tours' own progress as
/// `tours` (so only the settings themselves are compared).
pub(super) fn settings_bytes(
    app: &ShelfApp,
    dir: &Path,
    tours: &crate::tours::ToursState,
) -> Vec<u8> {
    {
        let mut s = app.real_store().lock_or_recover();
        s.settings.tours = tours.clone();
        s.touch();
        s.save().unwrap();
    }
    std::fs::read(dir.join("settings.json")).unwrap()
}

/// Each settings tour's own fields, changed the way the person changes them (§4.5).
pub(super) fn change_own(tour: TourId, st: &mut crate::store::Settings) {
    use crate::store::{OpenMode, SortBy};
    match tour {
        TourId::Appearance => {
            crate::settings_ui::ThemeCard::Sepia.apply(st);
            st.ui_scale = 1.3;
            st.density = crate::theme::Density::Spacious;
        }
        TourId::Shortcuts => {
            st.hotkey_history = "Ctrl+Alt+H".into();
            st.hotkey_secrets.clear();
        }
        TourId::PopupOptions => {
            st.popup_show_footer = !st.popup_show_footer;
            st.open_mode = OpenMode::Window;
            st.popup_desc_secs = 5;
        }
        TourId::Types => {
            st.save_images = false;
            st.code_auto_detect = !st.code_auto_detect;
            st.code_indent = 8;
        }
        TourId::Order => {
            st.sort_by = SortBy::MostUsed;
            st.save_duplicates = !st.save_duplicates;
        }
        TourId::Menu => {
            st.tray_inline = 3;
            st.tray_image_w += 10;
            st.snippets_above_history = !st.snippets_above_history;
        }
        _ => panic!("not a settings tour"),
    }
}

pub(super) const SETTINGS_TOURS: [&Tour; 6] = [
    &APPEARANCE,
    &SHORTCUTS,
    &POPUP_OPTIONS,
    &TYPES,
    &ORDER,
    &MENU,
];

/// §4.5 and the T9 acceptance: run each settings tour, change its own settings, and "Put
/// back what I had" on the last step writes `settings.json` byte for byte as it was. A
/// setting outside the tour's own list, changed meanwhile (here the history limit and the
/// glow), stays as the person left it.
#[test]
fn put_back_restores_only_the_tours_own_settings_byte_for_byte() {
    for tour in SETTINGS_TOURS {
        let key = tour.key();
        let (dir, ctx, mut app) = settings_tour(tour, &format!("{key}-put-back"), |_, app| {
            change_own(tour.id, &mut app.store.lock_or_recover().settings);
        });
        let tours_before = app.store.lock_or_recover().settings.tours.clone();
        let before = settings_bytes(&app, &dir, &tours_before);
        // The card lists what changed, and offers to put it back.
        let shown = names(&ctx, &mut app);
        assert!(
            shown.iter().any(|n| n == "Put back what I had"),
            "{key}: {:?}",
            app.settings_changes()
        );
        assert!(shown.iter().any(|n| n == "Keep them"), "{key}");
        let copy = (tour.steps[tour.steps.len() - 1].copy)(&crate::tour_ui::copy_ctx(&app));
        let (title, lines) = copy.changes.clone().expect("the put-back card");
        assert!(title.starts_with("You changed"), "{key}: {title}");
        assert!(!lines.is_empty() && lines.len() <= 3, "{key}: {lines:?}");
        // Put back, without the tour's progress in the comparison.
        let original = {
            let (_, real) = real_store(&format!("{key}-put-back-original"));
            let mut s = real.settings.clone();
            s.tours = tours_before.clone();
            s
        };
        click_named(&ctx, &mut app, "Put back what I had");
        assert!(app.tours.run.is_none(), "{key}: finished");
        assert_eq!(
            app.store.lock_or_recover().settings.tours.progress(tour.id),
            crate::tours::Progress::Done,
            "{key}"
        );
        let after = settings_bytes(&app, &dir, &tours_before);
        assert_ne!(before, after, "{key}: something was put back");
        {
            let mut s = app.store.lock_or_recover();
            let mut now = s.settings.clone();
            now.tours = tours_before.clone();
            assert_eq!(
                serde_json::to_value(&now).unwrap(),
                serde_json::to_value(&original).unwrap(),
                "{key}: every setting as it was"
            );
            s.settings.tours = tours_before.clone();
        }
        let (orig_dir, orig) = real_store(&format!("{key}-put-back-bytes"));
        let want = {
            let mut s = orig;
            s.settings.tours = tours_before.clone();
            s.touch();
            s.save().unwrap();
            std::fs::read(orig_dir.join("settings.json")).unwrap()
        };
        assert_eq!(after, want, "{key}: settings.json, byte for byte");
        crate::i18n::set_language(crate::i18n::Language::English);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&orig_dir);
    }

    // Only the tour's own fields: what the person changed elsewhere stays.
    for tour in SETTINGS_TOURS {
        let key = tour.key();
        let (dir, ctx, mut app) = settings_tour(tour, &format!("{key}-put-back-only"), |_, app| {
            let mut s = app.store.lock_or_recover();
            change_own(tour.id, &mut s.settings);
            s.settings.max_history = 77;
            s.settings.glow = 0.0;
        });
        click_named(&ctx, &mut app, "Put back what I had");
        let s = app.store.lock_or_recover();
        assert_eq!(s.settings.max_history, 77, "{key}: never the history limit");
        assert_eq!(s.settings.glow, 0.0, "{key}: not this tour's");
        drop(s);
        crate::i18n::set_language(crate::i18n::Language::English);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// "Keep them" (the primary) keeps the changes and finishes; a tour where nothing changed
/// has no put-back card at all.
#[test]
fn keep_them_keeps_the_changes() {
    let (dir, ctx, mut app) = settings_tour(&ORDER, "order-keep", |_, app| {
        change_own(TourId::Order, &mut app.store.lock_or_recover().settings);
    });
    click_named(&ctx, &mut app, "Keep them");
    assert!(app.tours.run.is_none());
    assert_eq!(
        app.store.lock_or_recover().settings.sort_by,
        crate::store::SortBy::MostUsed
    );
    let _ = std::fs::remove_dir_all(&dir);
    let (dir, ctx, mut app) = settings_tour(&ORDER, "order-nothing", |_, _| {});
    let shown = names(&ctx, &mut app);
    assert!(
        shown.iter().all(|n| n != "Put back what I had"),
        "{shown:?}"
    );
    assert!(shown.iter().any(|n| n == "Done"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The person's theme change through the Appearance cards themselves (not set by the
/// test), put back by the card: the look is the one they had.
#[test]
fn a_theme_picked_in_the_tour_is_put_back() {
    let (dir, ctx, mut app) = settings_tour(&APPEARANCE, "appearance-click", |ctx, app| {
        do_batch_c_step(ctx, app, "pick-theme");
    });
    assert_eq!(
        app.store.lock_or_recover().settings.color_theme,
        crate::theme::ColorTheme::Forest
    );
    assert!(
        names(&ctx, &mut app)
            .iter()
            .any(|n| n.starts_with("Theme: "))
    );
    click_named(&ctx, &mut app, "Put back what I had");
    assert_eq!(
        app.store.lock_or_recover().settings.color_theme,
        crate::theme::ColorTheme::Default
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Leaving a settings tour before its last step, by any route, keeps what the person
/// changed (§4.5: only the last step offers to put it back, and a change made in Settings
/// is kept, as anywhere), and the tour can be resumed where it was (§3.8, §4.6):
/// * × or Esc, "Skip the tour", and starting another tour end it, changes kept;
/// * the tray doesn't end a Real tour (only practice mode leaves for it, §4.3), and its
///   put-back still works at the end;
/// * quitting records it in progress at its step, and saves the changes.
#[test]
fn leaving_a_settings_tour_keeps_the_changes() {
    let changed = |app: &ShelfApp| {
        app.real_store().lock_or_recover().settings.color_theme == crate::theme::ColorTheme::Sepia
    };
    let start = |name: &str| {
        let (dir, real) = real_store(name);
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store = Arc::new(Mutex::new(real));
        app.start_tour(&ctx, &APPEARANCE, None);
        change_own(
            TourId::Appearance,
            &mut app.store.lock_or_recover().settings,
        );
        app.tour_input(&ctx, Input::ShowMe, true);
        app.tour_input(&ctx, Input::Next, true);
        for _ in 0..3 {
            tick(&ctx, &mut app, WIDE);
        }
        (dir, ctx, app)
    };
    let in_progress = |app: &ShelfApp| {
        matches!(
            app.real_store()
                .lock_or_recover()
                .settings
                .tours
                .progress(TourId::Appearance),
            crate::tours::Progress::InProgress { .. }
        )
    };

    // Esc from the card.
    let (dir, ctx, mut app) = start("leave-esc");
    app.tour_input(&ctx, Input::Leave, true);
    assert!(app.tours.run.is_none() && app.tours.before.is_none());
    assert!(changed(&app) && in_progress(&app), "Esc keeps them");
    // Resuming takes the settings as they are now: nothing left to put back.
    let resume = app
        .real_store()
        .lock_or_recover()
        .settings
        .tours
        .progress(TourId::Appearance);
    let crate::tours::Progress::InProgress { step } = resume else {
        panic!("in progress")
    };
    app.start_tour(&ctx, &APPEARANCE, Some(&step));
    assert!(app.settings_changes().is_empty());
    let _ = std::fs::remove_dir_all(&dir);

    // "Skip the tour".
    let (dir, ctx, mut app) = start("leave-skip");
    app.tour_input(&ctx, Input::SkipTour, true);
    assert!(changed(&app), "skipping keeps them");
    let _ = std::fs::remove_dir_all(&dir);

    // Another tour.
    let (dir, ctx, mut app) = start("leave-other");
    app.start_tour(&ctx, &MENU, None);
    assert_eq!(app.tours.run.as_ref().map(Run::tour), Some(TourId::Menu));
    assert!(
        changed(&app) && in_progress(&app),
        "another tour keeps them"
    );
    assert!(
        app.settings_changes().is_empty(),
        "the menu tour's own list"
    );
    let _ = std::fs::remove_dir_all(&dir);

    // The tray: the tour goes on, and still puts back at its end.
    let (dir, ctx, mut app) = start("leave-tray");
    app.store.lock_or_recover().settings.show_tray = false;
    app.screenshot = None;
    app.window
        .pending_tray
        .lock_or_recover()
        .push(crate::tray::SHOW.to_string());
    app.handle_tray(&ctx);
    app.screenshot = Some(std::env::temp_dir().join("clipcraft-test-never-written.png"));
    assert_eq!(
        app.tours.run.as_ref().map(Run::tour),
        Some(TourId::Appearance)
    );
    assert!(changed(&app));
    while app
        .tours
        .run
        .as_ref()
        .is_some_and(|r| r.step() + 1 < APPEARANCE.steps.len())
    {
        app.tour_input(&ctx, Input::Next, true);
    }
    for _ in 0..3 {
        tick(&ctx, &mut app, WIDE);
    }
    click_named(&ctx, &mut app, "Put back what I had");
    assert!(!changed(&app), "put back after the tray");
    let _ = std::fs::remove_dir_all(&dir);

    // Quitting: in progress where it was, and the change saved.
    let (dir, _ctx, mut app) = start("leave-quit");
    let at = APPEARANCE.steps[app.tours.run.as_ref().unwrap().step()].key;
    app.screenshot = None;
    app.before_quit();
    let back = Store::load_from(Some(dir.clone()));
    assert_eq!(back.settings.color_theme, crate::theme::ColorTheme::Sepia);
    assert_eq!(
        back.settings.tours.progress(TourId::Appearance),
        crate::tours::Progress::InProgress { step: at.into() }
    );
    crate::i18n::set_language(crate::i18n::Language::English);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pure part of §4.5: `put_back` copies only the listed fields, and only those that
/// changed; `changed_lines` names each with its value now.
#[test]
fn put_back_lists_and_restores_only_its_fields() {
    let before = crate::store::Settings::default();
    let mut now = before.clone();
    crate::settings_ui::ThemeCard::Forest.apply(&mut now);
    now.max_history = 9;
    let lines = crate::tours::changed_lines(&APPEARANCE_FIELDS, &before, &now);
    assert_eq!(lines, ["Theme: Forest"]);
    assert_eq!(
        crate::tours::put_back(&APPEARANCE_FIELDS, &before, &mut now),
        1
    );
    assert_eq!(
        (now.theme, now.color_theme),
        (before.theme, before.color_theme)
    );
    assert_eq!(now.max_history, 9, "not in the list");
    assert_eq!(
        crate::tours::put_back(&APPEARANCE_FIELDS, &before, &mut now),
        0
    );
    // No list ever holds what deletes data (§4.5).
    let mut deleting = before.clone();
    deleting.max_history = 5;
    deleting.clear_on_quit = !deleting.clear_on_quit;
    deleting.clear_every = crate::store::ClearEvery::Hour;
    deleting.max_age_days = 3;
    for tour in TOURS {
        assert!(
            crate::tours::changed_lines(put_back_fields(tour.id), &before, &deleting).is_empty(),
            "{}",
            tour.key()
        );
    }
}

/// The Look-only tours (and `updates`, `health`), run start to end with Next, Back and
/// Show me, and every step opened by the hook, leave the person's files byte for byte and
/// their data as it was: nothing exported, imported, reset or set aside, the history file
/// still unread, no reset or "Start fresh?" dialog opened, no update check asked.
#[test]
fn the_look_only_tours_never_touch_data() {
    for tour in [
        &IMPORT_EXPORT,
        &RESET,
        &START_FRESH,
        #[cfg(not(feature = "app-store"))]
        &UPDATES,
        &HEALTH,
    ] {
        let key = tour.key();
        let (dir, mut real) = real_store(&format!("{key}-look-only"));
        real.unreadable
            .push(("history.db", "file is not a database".into()));
        let before_files = files(&dir);
        let before = data(&real);
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store = Arc::new(Mutex::new(real));
        let checks = crate::app::UPDATE_CHECKS.with(std::cell::Cell::get);
        app.start_tour(&ctx, tour, None);
        let mut went_back = false;
        for _ in 0..30 {
            let Some(run) = app.tours.run.clone() else {
                break;
            };
            assert!(!app.practising(), "{key}: a Real tour");
            app.tour_input(&ctx, Input::ShowMe, true);
            if run.step() == 1 && !went_back {
                went_back = true;
                app.tour_input(&ctx, Input::Back, true);
            } else {
                app.tour_input(&ctx, Input::Next, true);
            }
            for _ in 0..2 {
                tick(&ctx, &mut app, WIDE);
            }
        }
        assert!(app.tours.run.is_none(), "{key}: finished");
        for i in 0..tour.steps.len() {
            app.open_tour_at(&ctx, tour, i, Some("shown"));
            for _ in 0..2 {
                tick(&ctx, &mut app, WIDE);
            }
        }
        app.leave_tour(&ctx);
        assert!(app.dialogs.reset.is_none(), "{key}: no reset dialog");
        assert!(
            app.dialogs.confirm_set_aside.is_none(),
            "{key}: no Start fresh?"
        );
        assert_eq!(
            crate::app::UPDATE_CHECKS.with(std::cell::Cell::get),
            checks,
            "{key}"
        );
        assert_eq!(app.clipboard.writes, 0, "{key}");
        let s = app.store.lock_or_recover();
        assert!(
            !s.unreadable.is_empty(),
            "{key}: the history file left as it was"
        );
        assert_eq!(data(&s), before, "{key}: the data in memory");
        drop(s);
        // All but SQLite's wal-index (`history.db-shm`): `import-export` and `reset` now end on
        // Backup & data, whose Storage line asks the database how large its index is, and any
        // reader rewrites that file's lock table. It holds no data: the database and its log
        // are compared like every other file.
        let kept = |all: Vec<(PathBuf, Vec<u8>)>| -> Vec<(PathBuf, Vec<u8>)> {
            all.into_iter()
                .filter(|(p, _)| !p.ends_with("history.db-shm"))
                .collect()
        };
        assert!(
            kept(before_files.clone())
                .iter()
                .any(|(p, _)| p.ends_with("history.db")),
            "{key}: the database is among the files compared"
        );
        assert_eq!(
            kept(files(&dir)),
            kept(before_files),
            "{key}: the files, byte for byte"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The guards themselves (§4.1): a tour's own code (a setup or a Show me) can't reset,
/// set the history aside, import, export or check for updates, even if a step asked. Each
/// call is made from a test tour's setup and refused; the same call made by the person
/// (outside a tour's own code) goes through, so it is the guard that refused.
#[test]
fn a_tours_own_code_cannot_reset_set_aside_import_export_or_check() {
    static ROGUE_STEPS: [Step; 1] = [Step {
        key: "rogue",
        setup: |app, ctx| {
            app.factory_reset(ctx, crate::onboarding::ResetLevel::Everything);
            app.ask_set_history_aside();
            #[cfg(not(feature = "app-store"))]
            {
                app.check_for_updates(ctx);
                app.download_update(ctx);
                app.restart_to_update();
                app.open_update_file(ctx, std::path::Path::new("x.deb"));
            }
            let imported = app.import_snippets(None);
            let exported = app.export_snippets(&[], "snippets.json");
            assert_eq!(imported, Some(crate::practice::blocked_toast()), "import");
            assert_eq!(exported, Some(crate::practice::blocked_toast()), "export");
        },
        ..Step::BLANK
    }];
    static ROGUE: Tour = Tour {
        id: TourId::Reset,
        title: || "Rogue",
        rev: 2,
        sandbox: SandboxKind::Real,
        offer_on: None,
        steps: &ROGUE_STEPS,
    };
    add_test_tour(&ROGUE);
    let (dir, mut real) = real_store("rogue-tour");
    real.unreadable
        .push(("history.db", "file is not a database".into()));
    let before = data(&real);
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.store = Arc::new(Mutex::new(real));
    let checks = crate::app::UPDATE_CHECKS.with(std::cell::Cell::get);
    let downloads = crate::app::UPDATE_DOWNLOADS.with(std::cell::Cell::get);
    let dialogs = crate::snippets_ui::FILE_DIALOGS.with(std::cell::Cell::get);
    app.start_tour(&ctx, &ROGUE, None);
    app.open_tour_at(&ctx, &ROGUE, 0, None);
    assert_eq!(data(&app.store.lock_or_recover()), before, "nothing reset");
    assert_eq!(
        crate::snippets_ui::FILE_DIALOGS.with(std::cell::Cell::get),
        dialogs,
        "no import or export dialog asked for"
    );
    assert!(
        app.dialogs.confirm_set_aside.is_none(),
        "not asked to set aside"
    );
    assert_eq!(crate::app::UPDATE_CHECKS.with(std::cell::Cell::get), checks);
    assert_eq!(
        crate::app::UPDATE_DOWNLOADS.with(std::cell::Cell::get),
        downloads,
        "no update downloaded, restarted into or opened"
    );
    app.leave_tour(&ctx);
    #[cfg(not(feature = "app-store"))]
    {
        // In practice mode the person can't either (#75).
        app.enter_practice(&ctx, None);
        app.download_update(&ctx);
        app.restart_to_update();
        assert_eq!(
            crate::app::UPDATE_DOWNLOADS.with(std::cell::Cell::get),
            downloads
        );
        app.leave_practice_keeping_place();
        // As the person, outside a tour, each goes through (a test app never downloads).
        app.download_update(&ctx);
        app.restart_to_update();
        app.open_update_file(&ctx, std::path::Path::new("x.deb"));
        assert_eq!(
            crate::app::UPDATE_DOWNLOADS.with(std::cell::Cell::get),
            downloads + 3
        );
    }
    // The person's own presses go through.
    app.ask_set_history_aside();
    assert!(app.dialogs.confirm_set_aside.is_some(), "the person may");
    #[cfg(not(feature = "app-store"))]
    {
        app.check_for_updates(&ctx);
        assert_eq!(
            crate::app::UPDATE_CHECKS.with(std::cell::Cell::get),
            checks + 1
        );
    }
    // Import… and Export… as the person: each asks for its dialog (none opens in tests).
    assert_eq!(app.import_snippets(None), None);
    assert_eq!(app.export_snippets(&[], "snippets.json"), None);
    assert_eq!(
        crate::snippets_ui::FILE_DIALOGS.with(std::cell::Cell::get),
        dialogs + 2,
        "the person may import and export"
    );
    app.factory_reset(&ctx, crate::onboarding::ResetLevel::Settings);
    assert_ne!(
        data(&app.store.lock_or_recover()),
        before,
        "the person may reset"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The `CLIPCRAFT_OPEN_TOUR` hook (§9.1) replays every earlier step's setup of a batch C
/// tour on the real app (they are Real tours): opening any step changes no data and no
/// setting, writes no clipboard and asks no update check.
#[test]
fn the_hook_replays_batch_c_setups_without_touching_data() {
    let checks = crate::app::UPDATE_CHECKS.with(std::cell::Cell::get);
    for tour in BATCH_C {
        for i in 0..tour.steps.len() {
            let ctx = crate::theme::tests::a11y_check::context();
            let mut app = batch_c_app(&ctx);
            let before = data(&app.store.lock_or_recover());
            app.open_tour_at(&ctx, tour, i, None);
            assert!(!app.practising(), "{}:{i}", tour.key());
            assert!(app.tours.run.is_some(), "{}:{i}", tour.key());
            for _ in 0..2 {
                tick(&ctx, &mut app, WIDE);
            }
            assert_eq!(
                data(&app.store.lock_or_recover()),
                before,
                "{}:{i}",
                tour.key()
            );
            assert_eq!(app.clipboard.writes, 0);
        }
    }
    assert_eq!(crate::app::UPDATE_CHECKS.with(std::cell::Cell::get), checks);
}

/// `start-fresh` is there only while the history can't be read (§3.7): it can't be
/// started, opened by the hook or listed otherwise; with the history unreadable it is, and
/// the banner's "What happened?" starts it.
#[test]
fn start_fresh_is_there_only_while_stuck() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.start_tour(&ctx, &START_FRESH, None);
    assert!(app.tours.run.is_none(), "not started");
    app.open_tour_at(&ctx, &START_FRESH, 0, None);
    assert!(app.tours.run.is_none(), "not opened by the hook");
    stuck(&mut app);
    tick(&ctx, &mut app, WIDE);
    click_named(&ctx, &mut app, "What happened?");
    assert_eq!(
        app.tours.run.as_ref().map(Run::tour),
        Some(TourId::StartFresh)
    );
    for _ in 0..3 {
        tick(&ctx, &mut app, WIDE);
    }
    assert!(
        last_hit(&ctx, Anchor::Banner).is_some(),
        "pointing at the banner"
    );
}

/// "ClipCraft is still running"'s "Show me how it works" starts the tray tour, and the
/// Appearance section offers its tour on a new install (§3.6).
#[test]
fn batch_c_offers_come_from_their_triggers() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    {
        let mut s = app.store.lock_or_recover();
        s.settings.tours.start_rev = Some(0);
        s.settings.close_to_tray = true;
    }
    app.dialogs.close_hint = true;
    tick(&ctx, &mut app, WIDE);
    click_named(&ctx, &mut app, "Show me how it works");
    assert_eq!(app.tours.run.as_ref().map(Run::tour), Some(TourId::Tray));
    assert!(!app.practising());

    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.tours.start_rev = Some(0);
    // A new install has the temporary offer first on History: start on Appearance.
    app.tab = Tab::Settings;
    app.settings.section = Section::Appearance;
    for _ in 0..3 {
        tick(&ctx, &mut app, WIDE);
    }
    let shown = names(&ctx, &mut app);
    assert!(
        shown.iter().any(|n| n == "Tour offer: Appearance"),
        "the Appearance offer: {:?} {shown:?}",
        app.tours.offers.showing
    );
}

/// `CLIPCRAFT_OPEN_TOUR=putback:<tour>` (§9.1) shows each settings tour's last step with
/// two of its settings changed.
#[test]
fn the_putback_hook_shows_two_changes() {
    for tour in SETTINGS_TOURS {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = test_app(&ctx);
        app.putback_hook(&ctx, tour);
        assert_eq!(
            app.tours.run.as_ref().map(Run::step),
            Some(tour.steps.len() - 1),
            "{}",
            tour.key()
        );
        assert_eq!(app.settings_changes().len(), 2, "{}", tour.key());
        crate::i18n::set_language(crate::i18n::Language::English);
    }
}
