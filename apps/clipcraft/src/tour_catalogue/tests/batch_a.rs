use super::*;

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
        assert_eq!(tour.rev, 2, "{key}: the revision it shipped in");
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
                "paste-another-way",
                "code-as-code",
                "tidy-it-up",
            ],
        ),
        ("pictures", &["pictures-too", "name-it", "only-pictures"]),
        ("files", &["files-too", "find-them", "only-files"]),
        (
            "privacy",
            &[
                "pause-saving",
                "skip-one",
                "never-these-apps",
                "text-never-saved",
                "hide-from-sharing",
            ],
        ),
        #[cfg(not(feature = "app-store"))]
        (
            "ai-tools",
            &[
                "off-until-you-say",
                "connect-a-tool",
                "stays-private",
                "what-it-may-do",
                "activity",
            ],
        ),
        (
            "appearance",
            &["pick-theme", "pick-accent", "language", "bigger-or-calmer"],
        ),
        (
            "shortcuts",
            &["hold-to-see", "keep-on-screen", "change-any"],
        ),
        ("tray", &["close-it", "bring-it-back", "quit-for-real"]),
        (
            "import-export",
            &[
                "from-another-app",
                "bring-in",
                "take-out",
                "history-file",
                "before-reset",
            ],
        ),
        (
            "backups",
            &["back-up-now", "automatic", "restore", "storage"],
        ),
        (
            "popup-options",
            &["where-it-opens", "what-it-shows", "popup-or-window"],
        ),
        #[cfg(not(feature = "app-store"))]
        ("updates", &["new-versions", "your-choice"]),
        ("health", &["is-it-working", "fix-it", "support-details"]),
        ("reset", &["a-little-or-a-lot", "keep-a-copy", "everything"]),
        (
            "start-fresh",
            &[
                "couldnt-read",
                "what-still-works",
                "start-fresh",
                "getting-it-back",
            ],
        ),
        ("types", &["whats-saved", "marked-private", "spot-code"]),
        ("order", &["what-comes-first", "copying-the-same"]),
        ("menu", &["the-icon", "how-much", "snippets-in-menu"]),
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
pub(super) fn app_sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    // Module folders (`settings_ui/`) count too; the test modules are left out.
    for (name, p) in crate::i18n::coverage::app_files() {
        if ["tours.rs", "tour_ui.rs"].contains(&name.as_str())
            || name.starts_with("tour_catalogue/")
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
pub(super) fn variant(debug: String) -> String {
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

pub(super) fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Press `key` with `modifiers`, then settle.
pub(super) fn press(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    key: egui::Key,
    modifiers: egui::Modifiers,
) {
    let size = size_for(app, WIDE);
    app.practice_logic();
    app_frame(ctx, app, size, vec![key_event(key, modifiers)]);
    for _ in 0..2 {
        tick(ctx, app, WIDE);
    }
}

/// Type `text` into whatever has the keyboard focus, then settle.
pub(super) fn type_text(ctx: &egui::Context, app: &mut ShelfApp, text: &str) {
    let size = size_for(app, WIDE);
    app.practice_logic();
    app_frame(ctx, app, size, vec![egui::Event::Text(text.into())]);
    for _ in 0..2 {
        tick(ctx, app, WIDE);
    }
}

/// Click the middle of anchor `a` once it is drawn (a row the list scrolls to may take a
/// few frames), then settle.
pub(super) fn click_anchor(ctx: &egui::Context, app: &mut ShelfApp, a: Anchor) {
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
pub(super) fn do_batch_a_step(ctx: &egui::Context, app: &mut ShelfApp, key: &str) {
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

pub(super) const BATCH_A: [&Tour; 5] = [&POPUP, &HISTORY, &SEARCH, &PINS, &TEMPORARY];

/// `tour` at step `key`, after a few frames, in practice mode.
pub(super) fn tour_at(tour: &'static Tour, key: &str) -> (egui::Context, ShelfApp) {
    let ctx = crate::theme::tests::a11y_check::context();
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
    let ctx = crate::theme::tests::a11y_check::context();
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
    let ctx = crate::theme::tests::a11y_check::context();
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
    let ctx = crate::theme::tests::a11y_check::context();
    let app = test_app(&ctx);
    app.store.lock_or_recover().settings.sensitive_ttl_secs = 45;
    assert!(words(&app).contains("removes it after 45 s"));
    app.store.lock_or_recover().settings.sensitive_action = crate::store::SensitiveAction::Ignore;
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
pub(super) fn the_whole_tour_leaves_real_data_and_the_clipboard_alone(tour: &'static Tour) {
    let (dir, real) = real_store(&format!("{}-tour-safety", tour.key()));
    let before_files = files(&dir);
    let before = data(&real);
    let ctx = crate::theme::tests::a11y_check::context();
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
            let ctx = crate::theme::tests::a11y_check::context();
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
