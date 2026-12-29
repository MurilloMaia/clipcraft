use super::*;
use crate::app::tests::test_app;
use crate::tour_catalogue::WELCOME;
use crate::tours::Slot;
use eframe::egui::accesskit::Role;
use eframe::egui::{Pos2, Rect, pos2};
use std::sync::Arc;

/// An AccessKit node as these tests read it: role, name, bounds, disabled.
type Node = (Role, String, Rect, bool);

/// One frame of the whole app at `size`; the AccessKit nodes and the focused node's name.
fn frame(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    size: Vec2,
    events: Vec<egui::Event>,
) -> (Vec<Node>, Option<String>) {
    let mut f = eframe::Frame::_new_kittest();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut f));
    out.textures_delta.clear();
    let Some(u) = out.platform_output.accesskit_update.take() else {
        return (Vec::new(), None);
    };
    let mut focused = None;
    let nodes = u
        .nodes
        .into_iter()
        .map(|(id, n)| {
            let name = n.label().or(n.value()).unwrap_or_default().to_string();
            if id == u.focus {
                focused = Some(name.clone());
            }
            let b = n.bounds().map_or(Rect::NOTHING, |b| {
                Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                )
            });
            (n.role(), name, b, n.is_disabled())
        })
        .collect();
    (nodes, focused)
}

const SIZE: Vec2 = vec2(1100.0, 680.0);

thread_local! {
    /// The window size this test's `frames` and `click` run at.
    static WINDOW: std::cell::Cell<Vec2> = const { std::cell::Cell::new(SIZE) };
}

fn frames(ctx: &egui::Context, app: &mut ShelfApp, n: usize) -> Vec<Node> {
    let mut nodes = Vec::new();
    for _ in 0..n {
        nodes = frame(ctx, app, WINDOW.get(), Vec::new()).0;
    }
    nodes
}

fn node<'a>(nodes: &'a [Node], name: &str) -> &'a Node {
    nodes.iter().find(|n| n.1 == name).unwrap_or_else(|| {
        panic!(
            "nothing named {name:?} in {:#?}",
            nodes.iter().map(|n| &n.1).collect::<Vec<_>>()
        )
    })
}

/// Click the node named `name` (moving there, pressing, letting go), then settle.
fn click(ctx: &egui::Context, app: &mut ShelfApp, name: &str) {
    let nodes = frames(ctx, app, 2);
    let p = node(&nodes, name).2.center();
    let button = |pressed| egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(ctx, app, WINDOW.get(), vec![egui::Event::PointerMoved(p)]);
    frame(ctx, app, WINDOW.get(), vec![button(true)]);
    frame(ctx, app, WINDOW.get(), vec![button(false)]);
    frames(ctx, app, 2);
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn english() {
    crate::i18n::set_language(crate::i18n::Language::English);
}

/// Every tour has its group (§3.7), and the overlay's demo none; the groups follow the
/// spec's sketch.
#[test]
fn every_tour_has_a_group() {
    for id in TourId::ALL {
        assert!(Group::of(id).is_some(), "{id:?}");
    }
    assert_eq!(Group::of(TourId::Demo), None);
    assert_eq!(Group::of(TourId::Welcome), Some(Group::StartHere));
    assert_eq!(Group::of(TourId::Secrets), Some(Group::Safe));
    assert_eq!(Group::of(TourId::Menu), Some(Group::Yours));
    assert_eq!(Group::of(TourId::StartFresh), Some(Group::Moving));
    let listed = listed(false);
    assert!(listed.iter().any(|t| t.id == TourId::Welcome));
    assert!(listed.iter().all(|t| t.id != TourId::Demo));
    assert!(listed.iter().all(|t| t.id != TourId::StartFresh));
}

/// The row's badges and button follow the record (§3.7, §8.3).
#[test]
fn rows_show_every_state() {
    let tour = &WELCOME;
    let existing = ToursState {
        start_rev: Some(CATALOGUE_REV),
        ..Default::default()
    };
    assert_eq!(row_state(&existing, tour), (vec![], RowButton::Start));
    let new = ToursState {
        start_rev: Some(0),
        ..Default::default()
    };
    assert_eq!(row_state(&new, tour), (vec![Badge::New], RowButton::Start));
    let mut st = existing.clone();
    st.set_progress(
        tour,
        Progress::InProgress {
            step: "pick-one".into(),
        },
        1,
    );
    assert_eq!(
        row_state(&st, tour),
        (
            vec![Badge::Step(4, 6)],
            RowButton::Resume("pick-one".into())
        )
    );
    st.set_progress(
        tour,
        Progress::InProgress {
            step: "gone".into(),
        },
        1,
    );
    assert_eq!(row_state(&st, tour).0, vec![Badge::Step(1, 6)]);
    st.set_progress(tour, Progress::Done, 2);
    assert_eq!(row_state(&st, tour), (vec![Badge::Done], RowButton::Replay));
    st.set_progress(tour, Progress::Skipped, 3);
    assert_eq!(
        row_state(&st, tour),
        (vec![Badge::Skipped], RowButton::Start)
    );
    assert!(seed(&mut st, "welcome=updated", 4).is_empty());
    assert_eq!(
        row_state(&st, tour),
        (vec![Badge::Done, Badge::Updated], RowButton::Replay)
    );
    // Each badge has words (state is never colour alone).
    for b in [
        Badge::Done,
        Badge::Skipped,
        Badge::Step(2, 4),
        Badge::New,
        Badge::Updated,
    ] {
        assert!(!b.text().is_empty(), "{b:?}");
    }
}

/// `CLIPCRAFT_TOURS` reads every state, and says what it can't read.
#[test]
fn the_hook_seeds_every_state() {
    let mut st = ToursState::default();
    assert!(seed(&mut st, "welcome=3", 1).is_empty());
    assert_eq!(
        st.progress(TourId::Welcome),
        Progress::InProgress {
            step: WELCOME.steps[2].key.into()
        }
    );
    assert!(seed(&mut st, " welcome = done ", 1).is_empty());
    assert_eq!(st.progress(TourId::Welcome), Progress::Done);
    assert!(seed(&mut st, "welcome=skipped", 1).is_empty());
    assert_eq!(st.progress(TourId::Welcome), Progress::Skipped);
    assert!(seed(&mut st, "welcome=new", 1).is_empty());
    assert_eq!(st.progress(TourId::Welcome), Progress::NotStarted);
    assert!(st.is_new(&WELCOME));
    assert_eq!(
        seed(&mut st, "welcome=7,nope=done,welcome,demo=done", 1),
        ["welcome=7", "nope=done", "welcome", "demo=done"]
    );
}

/// Reset tour progress forgets what this build knows, and keeps a record it couldn't read.
#[test]
fn reset_keeps_records_this_build_cannot_read() {
    let mut st = ToursState::default();
    assert!(!st.has_progress());
    st.set_progress(&WELCOME, Progress::Done, 1);
    let raw = serde_json::json!({"progress": {"state": "from-the-future"}});
    st.records.insert("sync".into(), Slot::Raw(raw.clone()));
    // A later build's tour (or a removed one), readable but not this build's: kept too.
    let later: crate::tours::TourRecord = serde_json::from_value(
        serde_json::json!({"progress": {"state": "done"}, "rev": 2, "at": 5}),
    )
    .unwrap();
    st.records
        .insert("later-tour".into(), Slot::Known(later.clone()));
    assert!(st.has_progress());
    assert!(st.reset_progress());
    assert_eq!(st.progress(TourId::Welcome), Progress::NotStarted);
    assert_eq!(st.records.get("sync"), Some(&Slot::Raw(raw)));
    assert_eq!(st.records.get("later-tour"), Some(&Slot::Known(later)));
    assert!(!st.has_progress());
    assert!(!st.reset_progress(), "nothing left to reset");
}

/// The Help dot (§5.7, Q12): a tour not announced yet, or one left halfway that isn't the
/// one being taken. Opening the hub announces; offers off stops the announcing only.
#[test]
fn the_help_dot_follows_news_and_tours_left_halfway() {
    let tours = listed(false);
    // An install from before tours: the dot, once.
    let mut st = ToursState {
        start_rev: Some(CATALOGUE_REV),
        ..Default::default()
    };
    assert!(st.help_news(&tours, None));
    assert!(st.mark_announced(CATALOGUE_REV));
    assert!(!st.mark_announced(CATALOGUE_REV), "only once");
    assert!(!st.help_news(&tours, None));
    st.started(&WELCOME, 1);
    assert!(st.help_news(&tours, None), "left halfway");
    assert!(
        !st.help_news(&tours, Some(TourId::Welcome)),
        "not while it is being taken"
    );
    st.set_progress(&WELCOME, Progress::Done, 2);
    assert!(!st.help_news(&tours, None));
    let off = ToursState {
        offers: false,
        ..Default::default()
    };
    assert!(
        !off.help_news(&tours, None),
        "offers off: nothing announced"
    );
}

#[cfg(not(feature = "app-store"))]
#[test]
fn release_notes_is_this_repositorys_releases_page() {
    assert!(crate::update::is_release_page(RELEASE_NOTES_URL));
}

/// §3.7: ⌥⌘↑ ↓ walks the fourteen sections (docs/specs/settings-ia.md), Help just before
/// About; F1 opens Help from any screen.
#[test]
fn f1_opens_help_and_the_sections_are_fourteen() {
    english();
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    frames(&ctx, &mut app, 2);
    frame(
        &ctx,
        &mut app,
        SIZE,
        vec![key(egui::Key::F1, egui::Modifiers::NONE)],
    );
    assert_eq!(
        (app.tab, app.settings.section),
        (Tab::Settings, Section::Help)
    );
    let am = egui::Modifiers::ALT | egui::Modifiers::COMMAND;
    let mut seen = vec![app.settings.section];
    // The store edition has one section less (no AI tools).
    let n = Section::ALL.len();
    for _ in 0..n {
        frame(&ctx, &mut app, SIZE, vec![key(egui::Key::ArrowDown, am)]);
        seen.push(app.settings.section);
    }
    assert_eq!(seen[1], Section::About, "Help is just before About");
    assert_eq!(seen[n], Section::Help, "round all of them");
    let distinct: std::collections::HashSet<_> = seen.iter().collect();
    assert_eq!(distinct.len(), n);
    if cfg!(target_os = "macos") {
        app.tab = Tab::History;
        frame(
            &ctx,
            &mut app,
            SIZE,
            vec![key(
                egui::Key::Slash,
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            )],
        );
        assert_eq!(app.tab, Tab::Settings, "⌘? too");
    }
    // The key is in the strip and in Settings → Shortcuts.
    assert!(
        crate::keys::lines(crate::keys::KeyScreen::Window, true, false)
            .iter()
            .any(
                |(k, what)| Some(k.as_str()) == crate::keymap::shown("window.help").as_deref()
                    && *what == "Help and tours"
            )
    );
}

/// The status bar's Help button opens the hub, which clears its dot (§5.7).
#[test]
fn the_help_button_opens_the_hub_and_clears_its_dot() {
    english();
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.tours = ToursState {
        start_rev: Some(CATALOGUE_REV),
        ..Default::default()
    };
    let nodes = frames(&ctx, &mut app, 3);
    node(&nodes, "Help and tours, new tours, or one to finish");
    click(
        &ctx,
        &mut app,
        "Help and tours, new tours, or one to finish",
    );
    assert_eq!(
        (app.tab, app.settings.section),
        (Tab::Settings, Section::Help)
    );
    let nodes = frames(&ctx, &mut app, 2);
    node(&nodes, "Help and tours");
    assert_eq!(
        app.store.lock_or_recover().settings.tours.announced_rev,
        CATALOGUE_REV
    );
}

/// The section's Tab order is its reading order, and every stop has a name that says what
/// it does (a row's button: to which tour, in which state). Then the status bar's Help and
/// keyboard buttons.
#[test]
fn help_tab_order_and_names() {
    english();
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    {
        let mut s = app.store.lock_or_recover();
        s.settings.tours.set_progress(&WELCOME, Progress::Done, 1);
    }
    app.open_help();
    frames(&ctx, &mut app, 3);
    let mut order: Vec<String> = Vec::new();
    for _ in 0..80 {
        frame(
            &ctx,
            &mut app,
            SIZE,
            vec![crate::app::tests::tab_key(false)],
        );
        let (_, f) = frame(&ctx, &mut app, SIZE, vec![]);
        let f = f.expect("Tab gives the focus to something");
        assert!(!f.is_empty(), "a stop with no name, after {order:?}");
        if order.contains(&f) {
            break;
        }
        order.push(f);
    }
    let at = |name: &str| {
        order
            .iter()
            .position(|n| n == name)
            .unwrap_or_else(|| panic!("Tab never reached {name:?}: {order:#?}"))
    };
    let reading = [
        "Offer tours when I open something new",
        "Replay: Welcome to ClipCraft, Done",
        "Reset tour progress…",
        "Keyboard shortcuts",
        "Show the welcome again",
        #[cfg(not(feature = "app-store"))]
        "Release notes",
        "Help and tours",
        "Show keyboard shortcuts",
    ];
    for pair in reading.windows(2) {
        assert!(at(pair[0]) < at(pair[1]), "{pair:?} in {order:#?}");
    }
}

/// §4.3: in practice mode Help works on the **real** store (the offers switch, the hub's
/// announcement), never on the practice copy; its tour buttons stay on and "Show the
/// welcome again" is off.
#[test]
fn help_in_practice_mode_uses_the_real_store() {
    english();
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    let real = Arc::clone(&app.store);
    app.start_tour(&ctx, &WELCOME, None);
    assert!(app.practising());
    let practice = Arc::clone(&app.store);
    assert!(!Arc::ptr_eq(&real, &practice));
    let practice_tours = practice.lock_or_recover().settings.tours.clone();
    app.open_help();
    let nodes = frames(&ctx, &mut app, 3);
    assert!(app.practising(), "opening Help doesn't leave the tour");
    assert!(!node(&nodes, "Offer tours when I open something new").3);
    assert!(
        node(&nodes, "Show the welcome again").3,
        "off while practising"
    );
    let row = "Resume: Welcome to ClipCraft, Step 1 of 6";
    assert!(!node(&nodes, row).3, "the tour buttons stay on");
    assert_eq!(
        real.lock_or_recover().settings.tours.announced_rev,
        CATALOGUE_REV,
        "announced in the real settings"
    );
    click(&ctx, &mut app, "Offer tours when I open something new");
    assert!(!real.lock_or_recover().settings.tours.offers);
    assert_eq!(
        app.store.lock_or_recover().settings.tours,
        practice_tours,
        "the practice copy is untouched"
    );
    // A row's button starts the tour (here: again, at the saved step), still practising.
    click(&ctx, &mut app, row);
    assert!(app.practising());
    assert_eq!(
        app.tours.run.as_ref().map(|r| (r.tour(), r.step())),
        Some((TourId::Welcome, 0))
    );
    assert_eq!(app.tab, Tab::History, "the step's setup brought its screen");
}

/// W6's "See all tours" finishes the welcome tour as Done, leaves practice mode, and opens
/// the hub.
#[test]
fn see_all_tours_finishes_the_welcome_and_opens_the_hub() {
    english();
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    let real = Arc::clone(&app.store);
    app.open_tour_at(&ctx, &WELCOME, WELCOME.steps.len() - 1, None);
    let nodes = frames(&ctx, &mut app, 4);
    node(&nodes, "See all tours");
    click(&ctx, &mut app, "See all tours");
    assert!(app.tours.run.is_none());
    assert!(!app.practising());
    assert!(Arc::ptr_eq(&app.store, &real));
    assert_eq!(
        real.lock_or_recover()
            .settings
            .tours
            .progress(TourId::Welcome),
        Progress::Done
    );
    assert_eq!(
        (app.tab, app.settings.section),
        (Tab::Settings, Section::Help)
    );
}

/// "Reset tour progress…" asks in place first; Cancel keeps everything, Reset marks every
/// tour as not started.
#[test]
fn reset_tour_progress_asks_in_place() {
    english();
    // Tall enough for the whole list of tours, with the button under it.
    WINDOW.set(vec2(1100.0, 2400.0));
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.store
        .lock_or_recover()
        .settings
        .tours
        .set_progress(&WELCOME, Progress::Done, 1);
    app.open_help();
    click(&ctx, &mut app, "Reset tour progress…");
    click(&ctx, &mut app, "Cancel");
    let done = |app: &ShelfApp| {
        app.store
            .lock_or_recover()
            .settings
            .tours
            .progress(TourId::Welcome)
            == Progress::Done
    };
    assert!(done(&app), "Cancel keeps it");
    click(&ctx, &mut app, "Reset tour progress…");
    let nodes = frames(&ctx, &mut app, 2);
    node(&nodes, "Mark every tour as not started?");
    click(&ctx, &mut app, "Reset");
    assert!(!done(&app));
    let nodes = frames(&ctx, &mut app, 2);
    assert!(
        node(&nodes, "Reset tour progress…").3,
        "nothing left to reset"
    );
    node(&nodes, "Start: Welcome to ClipCraft");
}

/// The store edition updates through the store (App Review 2.4.5 vii): About has no update
/// section, and Help no link to the releases page and its downloads.
#[cfg(feature = "app-store")]
#[test]
fn the_store_edition_offers_no_update_and_no_download() {
    english();
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.tab = Tab::Settings;
    for (section, landmark, gone) in [
        (
            Section::About,
            "What's new",
            &[
                "Updates",
                "Check for updates",
                "Check for updates automatically",
            ][..],
        ),
        (
            Section::Help,
            "Show the welcome again",
            &["Release notes"][..],
        ),
    ] {
        app.settings.section = section;
        let nodes = frames(&ctx, &mut app, 3);
        node(&nodes, landmark);
        for name in gone {
            assert!(!nodes.iter().any(|n| n.1 == *name), "{name}");
        }
    }
}
