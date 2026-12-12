use super::*;

#[test]
fn the_arrows_walk_the_cards_in_reading_order_and_stop_at_the_ends() {
    // Three found apps (two rows: 2 + 1), then five others (3 rows: 2 + 2 + 1).
    let s = [3, 5];
    assert_eq!(step(&s, 2, 0, Key::ArrowRight), 1);
    assert_eq!(step(&s, 2, 1, Key::ArrowRight), 2);
    // From the last found app on into the other section.
    assert_eq!(step(&s, 2, 2, Key::ArrowRight), 3);
    assert_eq!(step(&s, 2, 7, Key::ArrowRight), 7);
    assert_eq!(step(&s, 2, 0, Key::ArrowLeft), 0);
    assert_eq!(step(&s, 2, 3, Key::ArrowLeft), 2);
    assert_eq!(step(&s, 2, 4, Key::Home), 0);
    assert_eq!(step(&s, 2, 0, Key::End), 7);
}

#[test]
fn up_and_down_keep_the_column_across_sections() {
    let s = [3, 5];
    // Column 0 down: row 0 -> row 1 (card 2, alone) -> the other section's first row.
    assert_eq!(step(&s, 2, 0, Key::ArrowDown), 2);
    assert_eq!(step(&s, 2, 2, Key::ArrowDown), 3);
    // Column 1 down from the first row: the second row has no card there, so its last.
    assert_eq!(step(&s, 2, 1, Key::ArrowDown), 2);
    // Into the other section's column 1.
    assert_eq!(step(&s, 2, 3, Key::ArrowDown), 5);
    assert_eq!(step(&s, 2, 4, Key::ArrowDown), 6);
    // The last row has one card: every column ends there; and nothing is below it.
    assert_eq!(step(&s, 2, 6, Key::ArrowDown), 7);
    assert_eq!(step(&s, 2, 7, Key::ArrowDown), 7);
    // Up is the way back, and stops at the top.
    assert_eq!(step(&s, 2, 5, Key::ArrowUp), 3);
    assert_eq!(step(&s, 2, 3, Key::ArrowUp), 2);
    assert_eq!(step(&s, 2, 0, Key::ArrowUp), 0);
    assert_eq!(step(&s, 2, 1, Key::ArrowUp), 1);
}

/// A narrow page draws one card to a row: Up and Down then move one card, not two.
#[test]
fn one_column_moves_one_card_up_and_down() {
    let s = [3, 5];
    assert_eq!(step(&s, 1, 0, Key::ArrowDown), 1);
    assert_eq!(step(&s, 1, 2, Key::ArrowDown), 3);
    assert_eq!(step(&s, 1, 3, Key::ArrowUp), 2);
    assert_eq!(step(&s, 1, 7, Key::ArrowDown), 7);
    // Zero columns is taken as one, not a division by zero.
    assert_eq!(step(&s, 0, 0, Key::ArrowDown), 1);
}

#[test]
fn an_empty_or_single_section_never_panics() {
    assert_eq!(step(&[], 2, 0, Key::ArrowDown), 0);
    assert_eq!(step(&[0, 0], 2, 3, Key::End), 0);
    // Nothing found: the other section alone, from its first row.
    assert_eq!(step(&[0, 3], 2, 0, Key::ArrowDown), 2);
    assert_eq!(step(&[0, 3], 2, 2, Key::ArrowUp), 0);
    assert_eq!(step(&[1], 2, 9, Key::ArrowLeft), 0);
}

#[test]
fn every_app_has_a_name_a_kind_and_a_way_to_say_it_was_renamed() {
    for app in ai_apps::CATALOGUE {
        assert!(!display_name(app).is_empty());
        assert!(!kind_label(app).is_empty());
        assert_eq!(former_label(app).is_some(), app.former.is_some());
    }
}

#[test]
fn the_samples_never_show_a_real_folder() {
    for sample in [Sample::Found, Sample::None] {
        for (_, d) in sample_detection(sample) {
            let shown = d
                .found
                .iter()
                .map(|f| f.path.clone())
                .chain(d.program.iter().map(|p| p.path.clone()));
            for p in shown {
                let p = p.display().to_string();
                assert!(
                    p.starts_with("/Applications/") || p.starts_with("/Users/me/"),
                    "{p}"
                );
            }
        }
    }
    let found = sample_detection(Sample::Found);
    assert!(
        found
            .iter()
            .any(|(id, d)| *id == "claude-code" && d.program.is_some())
    );
    assert!(
        sample_detection(Sample::None)
            .iter()
            .all(|(_, d)| *d == Detection::default())
    );
}

/// The card of an app.
fn card_id(app: &str) -> Id {
    Id::unique(("ai-app-card", app))
}

fn pressed(key: Key) -> egui::RawInput {
    crate::theme::tests::a11y_check::input(vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }])
}

/// The grid is one Tab stop (only the card that last had the focus), the arrows, Home and
/// End move the focus between the cards, and Enter opens the dialog of the focused one.
#[test]
fn the_grid_is_one_tab_stop_and_the_arrows_move_the_focus() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = crate::app::tests::test_app(&ctx);
    // The run is a `--screenshot` one: sample results, nothing looked at.
    assert_eq!(app.ai_apps_sampled(), Some(Sample::Found));
    let frame = |inp: egui::RawInput, app: &mut ShelfApp| {
        let mut out = ctx.run_ui(inp, |ui| app.ai_gallery(ui, true, &[]));
        out.textures_delta.clear();
    };
    let focused = |ctx: &egui::Context| ctx.memory(egui::Memory::focused);
    for _ in 0..2 {
        frame(crate::theme::tests::a11y_check::input(vec![]), &mut app);
    }
    // Tab visits one card at most, however many times it is pressed.
    let all: Vec<Id> = ai_apps::CATALOGUE.iter().map(|a| card_id(a.id)).collect();
    let mut cards_reached = std::collections::HashSet::new();
    // (Five presses: the Check again button, the one card, off the end, round again, the card.)
    for _ in 0..5 {
        frame(pressed(Key::Tab), &mut app);
        if let Some(f) = focused(&ctx).filter(|f| all.contains(f)) {
            cards_reached.insert(f);
        }
    }
    assert!(
        cards_reached.len() <= 1,
        "{} cards were Tab stops",
        cards_reached.len()
    );
    // From a card the arrows walk in reading order: Claude Code, Grok Build, Zed are found.
    ctx.memory_mut(|m| m.request_focus(card_id("claude-code")));
    frame(crate::theme::tests::a11y_check::input(vec![]), &mut app);
    let go = |key: Key, app: &mut ShelfApp| {
        frame(pressed(key), app);
        frame(crate::theme::tests::a11y_check::input(vec![]), app);
        focused(&ctx)
    };
    assert_eq!(go(Key::ArrowRight, &mut app), Some(card_id("cursor")));
    // Down from the second column: the next row has one card, its last.
    assert_eq!(go(Key::ArrowDown, &mut app), Some(card_id("zed")));
    // On into "Other apps", the first of them (Claude Desktop).
    assert_eq!(
        go(Key::ArrowDown, &mut app),
        Some(card_id("claude-desktop"))
    );
    assert_eq!(go(Key::ArrowLeft, &mut app), Some(card_id("zed")));
    assert_eq!(go(Key::Home, &mut app), Some(card_id("claude-code")));
    assert_eq!(go(Key::ArrowLeft, &mut app), Some(card_id("claude-code")));
    assert_eq!(go(Key::End, &mut app), Some(card_id(ai_apps::OTHER)));
    // Enter opens the dialog of the focused card.
    frame(pressed(Key::Enter), &mut app);
    let open = app.settings.ai_apps.open.as_ref().map(|o| o.id);
    assert_eq!(open, Some(ai_apps::OTHER));
}

/// Every app's dialog draws in every view, Esc closes the steps and returns the focus to the
/// app's card, and Esc in the confirmation goes back to the steps (it runs nothing).
#[test]
fn every_dialog_draws_and_escape_backs_out() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = crate::app::tests::test_app(&ctx);
    let frame = |inp: egui::RawInput, app: &mut ShelfApp| {
        let mut out = ctx.run_ui(inp, |ui| app.ai_apps_dialog(ui.ctx()));
        out.textures_delta.clear();
    };
    let quiet = || crate::theme::tests::a11y_check::input(vec![]);
    for a in ai_apps::CATALOGUE {
        for what in ["steps", "confirm", "ok", "error", "sent"] {
            app.ai_apps_hook(&format!("{what}:{}", a.id));
            frame(quiet(), &mut app);
            frame(quiet(), &mut app);
            assert!(app.settings.ai_apps.open.is_some(), "{what}:{}", a.id);
        }
    }
    app.ai_apps_hook("confirm:claude-code");
    frame(quiet(), &mut app);
    // The confirmation holds the exact program and arguments Run would start.
    let planned = app
        .settings
        .ai_apps
        .open
        .as_ref()
        .and_then(|o| o.planned.clone());
    let (program, args) = planned.expect("a planned command");
    assert_eq!(program, PathBuf::from("/Users/me/.local/bin/claude"));
    assert_eq!(
        args,
        ai_apps::args(
            ai_apps::by_id("claude-code")
                .and_then(|a| a.command.as_ref())
                .expect("command"),
            SAMPLE_CLI
        )
    );
    frame(pressed(Key::Escape), &mut app);
    let open = app.settings.ai_apps.open.as_ref().expect("still open");
    assert_eq!((open.id, open.view), ("claude-code", View::Steps));
    assert!(open.run.is_none() && open.result.is_none());
    assert!(open.planned.is_none());
    frame(quiet(), &mut app);
    frame(pressed(Key::Escape), &mut app);
    assert!(app.settings.ai_apps.open.is_none());
    // An app whose program was not found has no question to ask: the steps show instead.
    app.ai_apps_hook("confirm:gemini-cli");
    frame(quiet(), &mut app);
    let open = app.settings.ai_apps.open.as_ref().expect("open");
    assert_eq!((open.view, open.planned.is_none()), (View::Steps, true));
    assert_eq!(app.settings.ai_apps.focus_card, Some("claude-code"));
}
