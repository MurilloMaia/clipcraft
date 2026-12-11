use super::*;

// -------------------------------------------------------------- batch B (T8)

pub(super) const BATCH_B: [&Tour; 5] = [&SECRETS, &SNIPPETS, &DELETE, &DETAIL, &PICTURES];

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

#[test]
fn every_files_step_anchor_is_drawn() {
    every_step_anchor_is_drawn(&FILES);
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
        (&DETAIL, "detail", 5, None),
        (&PICTURES, "pictures", 3, Some(Trigger::FirstPicture)),
        (&FILES, "files", 3, Some(Trigger::FirstFiles)),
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

/// Batch B shipped in the same release as batch A (0.7), so it shares revision 2 (§8.3) and
/// PRE_TOURS_REV stays 2; `detail` got a step in revision 3, so it is New again for an install
/// that started at 2. A new install
/// (start_rev 0) is offered `secrets`, `snippets` and `pictures`; an install from before
/// tours that ran 0.6.5 (start_rev 1) gets no card but sees all five as New, with the Help
/// dot; one that skipped 0.6.5 (start_rev 2) gets no card and nothing New (Q12).
#[test]
fn batch_b_is_new_for_0_6_5_and_offered_to_new_installs_only() {
    assert_eq!(crate::tours::PRE_TOURS_REV, 2);
    for t in BATCH_B {
        let rev = if t.id == TourId::Detail { 3 } else { 2 };
        assert_eq!(t.rev, rev, "{}", t.key());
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
            let new = new || t.rev > start;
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
pub(super) fn click_named(ctx: &egui::Context, app: &mut ShelfApp, name: &str) {
    click_where(ctx, app, name, |n| n == name);
}

/// Click the first AccessKit node whose name `is` what is wanted (`what` says it, for the
/// failure): a row of the Insert picker is named "Date. Today's date when…".
pub(super) fn click_where(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    what: &str,
    is: impl Fn(&str) -> bool,
) {
    let size = size_for(app, WIDE);
    let (nodes, _) = frame(ctx, app, size, Vec::new());
    let at = nodes
        .iter()
        .find(|n| is(&n.1))
        .unwrap_or_else(|| panic!("nothing named {what:?}"))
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
pub(super) fn do_batch_b_step(ctx: &egui::Context, app: &mut ShelfApp, key: &str) {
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
        // Insert ▾ opens the picker, then its first row is the date (#403).
        "insert-date" => {
            click_named(ctx, app, "Insert");
            click_where(ctx, app, "Date. …", |n| n.starts_with("Date. "));
        }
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
            let (k, mods) = crate::keymap::tests::first_press("window.clear");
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
    let ctx = crate::theme::tests::a11y_check::context();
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
    let ctx = crate::theme::tests::a11y_check::context();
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
            crate::undo::Deleted::Snippet(_)
            | crate::undo::Deleted::Snippets(_)
            | crate::undo::Deleted::Clips(_)
            | crate::undo::Deleted::MovedPins(_)
            | crate::undo::Deleted::Edited(_)
            | crate::undo::Deleted::Ai(_)
            | crate::undo::Deleted::Duplicated(_)
            | crate::undo::Deleted::Moved(_) => false,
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
