mod batch_a;
mod batch_b;
mod batch_c;

use self::{batch_a::*, batch_b::*, batch_c::*};
use super::*;
use super::{everyday::*, keeping::*, put_back::*, welcome::*};
use crate::app::tests::{app_frame, test_app};
use crate::app::{How, Pick, ShelfApp, Tab};
use crate::history_ui::Filter;
use crate::hotkeys::HotAction;
use crate::i18n::Language;
use crate::popup::PopupTab;
use crate::secrets::Vault;
use crate::settings_ui::Section;
use crate::shell::NavTarget;
use crate::store::Store;
use crate::sync::LockExt;
use crate::tour_ui::tests::{frame, last_hit, size_for};
use crate::tour_ui::{Anchor, TARGET};
use crate::tours::{
    CardAction, Ctx, EventMatch, NotSaved, PickResult, Run, SandboxKind, Step, StepKind, Tour,
    TourId, Trigger, Wait,
};
use crate::tours::{CopyNote, Input, Phase, Progress, TourEvent};
use eframe::egui;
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
    let ctx = crate::theme::tests::a11y_check::context();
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
const UNANCHORED: &[(&str, &str)] = &[
    // Held anywhere: no one place to point at.
    ("shortcuts", "hold-to-see"),
    // The menu-bar / tray menu is the system's (§1 non-goals).
    ("tray", "quit-for-real"),
];

/// Steps whose anchor is gone once Show me has done the step: the card stays, centred
/// (§5.2's fallback), with the success line and Next.
const GONE_ONCE_SHOWN: &[(&str, &str)] = &[
    // Show me opens the pop-up; the status bar's shortcut is in the window behind it.
    ("welcome", "open-anywhere"),
    ("popup", "open-popup"),
    // Show me opens the pop-up on Snippets; the sidebar is in the window behind it.
    ("snippets", "snippets-anywhere"),
    // Keep is pressed: a kept item has no Keep button.
    ("temporary", "keep"),
];

/// One step of `tour` drawn on its own, in `phase` (`CLIPCRAFT_TOUR_PHASE`'s words; None:
/// waiting): is its anchor drawn inside the window, with the whole ring around it, and no
/// warning? Is the card inside the window, no wider than placed (nothing runs past its
/// edge), and off the anchor (unless docked and compact) and the toasts? Returns the
/// problems, and whether the step showed the pop-up.
fn check_step(
    tour: &'static Tour,
    i: usize,
    lang: Language,
    scale: f32,
    window: Vec2,
    preview: bool,
    phase: Option<&str>,
) -> (Vec<String>, bool) {
    let s = &tour.steps[i];
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    {
        let mut st = app.store.lock_or_recover();
        st.settings.language = lang;
        st.settings.ui_scale = scale;
        st.settings.popup_preview = preview;
    }
    // The state these tours are for: an unreadable history, "keep running" on.
    if tour.id == TourId::StartFresh {
        stuck(&mut app);
    }
    if tour.id == TourId::Tray {
        app.store.lock_or_recover().settings.close_to_tray = true;
    }
    // A step this system or state doesn't show (the Mac's confidential row) isn't drawn.
    if !(s.when)(&crate::tour_ui::copy_ctx(&app)) {
        return (Vec::new(), false);
    }
    app.open_tour_at(&ctx, tour, i, phase);
    // A step settles in about 0.4 s: its anchor scrolls into view (the list and Settings
    // scroll smoothly), the card is measured, the ring moves to it, the card fades in. A
    // test's frames are 1/60 s apart, so 24 frames, and more while the anchor is on its
    // way (a step whose anchor is gone shows its card centred after half a second).
    for n in 0..60 {
        tick(&ctx, &mut app, window);
        let copy = (s.copy)(&crate::tour_ui::copy_ctx(&app));
        let target = app.tours.run.as_ref().and_then(Run::target);
        let drawn = crate::tour_ui::step_anchors(s, &copy)
            .iter()
            .any(|a| last_hit(&ctx, a.resolve(target)).is_some());
        if n >= 24 && drawn {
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
        "{} {lang:?} ×{scale} {:?} preview {preview} {}: {}",
        tour.key(),
        bounds.size(),
        phase.unwrap_or("waiting"),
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
    // Nothing in the card is wider than the card: a row of buttons or a word too long
    // for it would widen the area past where it was placed (and the text past its edge).
    if let Some(p) = placement
        && card.width() > p.rect.width() + 0.5
    {
        bad.push(format!(
            "{tag}: the card's content is {} wide in a {}-wide card",
            card.width(),
            p.rect.width()
        ));
    }
    // No toast under the card: an error or "Deleted · Undo" stays readable (and its
    // buttons reachable) while the tour shows.
    for toast in crate::toast::shown_toasts(&ctx) {
        if card.intersects(toast) && !anchor_is_toast(&app, s) {
            bad.push(format!("{tag}: card {card:?} over the toast {toast:?}"));
        }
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
        if phase == Some("shown") && GONE_ONCE_SHOWN.contains(&(tour.key(), s.key)) {
            if placement.is_none_or(|p| p.side.is_some() || p.docked) {
                bad.push(format!("{tag}: anchor gone, but the card isn't centred"));
            }
            return (bad, popup);
        }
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
    // The ring, its 3-point stroke included, is whole: the window's edge cuts none of it.
    match app.tours.ring_drawn() {
        Some(ring) if !bounds.expand(0.01).contains_rect(ring) => {
            bad.push(format!(
                "{tag}: the ring {ring:?} is cut by the window's edge"
            ));
        }
        Some(_) => {}
        None => bad.push(format!("{tag}: no ring around {:?}", h.visible)),
    }
    // The anchor came without the "none of its anchors on screen" warning.
    if app.tours.warned_missing() {
        bad.push(format!("{tag}: warned that no anchor was on screen"));
    }
    (bad, popup)
}

/// Does `s` point at a toast (so its placement keeps the card off it)?
fn anchor_is_toast(app: &ShelfApp, s: &crate::tours::Step) -> bool {
    let copy = (s.copy)(&crate::tour_ui::copy_ctx(app));
    crate::tour_ui::step_anchors(s, &copy).contains(&crate::tour_ui::Anchor::UndoToast)
}

/// §9.4 test 1 (`every_step_anchor_is_drawn`), for one tour: each step, at 1100 × 680 and
/// 760 × 480 (a step in the pop-up, with and without its preview), in English and
/// Portuguese, at interface size 1.0 in every phase and 1.3 waiting, passes
/// [`check_step`] (the T11 audit, §12). One test per tour, so they run side by side.
fn every_step_anchor_is_drawn(tour: &'static Tour) {
    let mut bad = Vec::new();
    let mut checked = 0;
    for i in 0..tour.steps.len() {
        for lang in Language::CONCRETE.iter().copied() {
            for scale in [1.0, 1.3] {
                // Every phase at the interface's own size; waiting at 1.3 as well.
                let phases: &[Option<&str>] = if scale == 1.0 {
                    &[None, Some("done"), Some("shown")]
                } else {
                    &[None]
                };
                for &phase in phases {
                    for window in [WIDE, NARROW] {
                        let (b, popup) = check_step(tour, i, lang, scale, window, true, phase);
                        bad.extend(b);
                        checked += 1;
                        // A step in the pop-up: the pop-up without its preview too (the
                        // window's size doesn't matter there).
                        if popup && window == WIDE {
                            bad.extend(check_step(tour, i, lang, scale, window, false, phase).0);
                            checked += 1;
                        }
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
    let mut tested = vec![
        &WELCOME, &POPUP, &HISTORY, &SEARCH, &PINS, &TEMPORARY, &SECRETS, &SNIPPETS, &DELETE,
        &DETAIL, &PICTURES, &FILES,
    ];
    tested.extend(BATCH_C);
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
    let ctx = crate::theme::tests::a11y_check::context();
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
    let ctx = crate::theme::tests::a11y_check::context();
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
    assert!(words(PickResult::Blocked).contains("Privacy & Security"));
    assert!(words(PickResult::Copies).contains("paste it yourself"));
    // A check picture follows the paste-blocked hook.
    app.clipboard.paste_blocked = true;
    let blocked = if crate::platform::PASTES {
        PickResult::Blocked
    } else {
        PickResult::Copies
    };
    assert_eq!(crate::tour_ui::copy_ctx(&app).pick, blocked);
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
    let ctx = crate::theme::tests::a11y_check::context();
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
    let ctx = crate::theme::tests::a11y_check::context();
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
    let ctx = crate::theme::tests::a11y_check::context();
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
        let ctx = crate::theme::tests::a11y_check::context();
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
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.dialogs.open_welcome();
    assert!(app.dialogs.welcome.as_ref().unwrap().offer_tour);
}

/// The store edition has no update check, so no tour about it.
#[cfg(feature = "app-store")]
#[test]
fn the_store_edition_has_no_tour_of_the_update_check() {
    assert!(
        !crate::tour_catalogue::tours()
            .iter()
            .any(|t| t.id == crate::tours::TourId::Updates)
    );
}
