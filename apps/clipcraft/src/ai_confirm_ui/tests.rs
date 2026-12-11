use super::*;
use crate::ai_bridge::{ChangeLine, ask_person};
use crate::app::Tab;
use crate::snippets_ui::tests::screen::{app, click, frame, has, key, named, spoken};
use clipcraft_bridge::protocol::{ErrorBody, ErrorCode};
use std::sync::{Arc, Mutex};

fn draft() -> Draft {
    Draft {
        client: "Claude Desktop".into(),
        title: "Refund approved".into(),
        folder: "Support".into(),
        lines: vec![ChangeLine {
            what: "Text",
            before: "old words".into(),
            after: "new words".into(),
            block: true,
        }],
        ..Draft::default()
    }
}

/// The app with a tool waiting for its answer on another thread.
fn asked(
    wait: Duration,
) -> (
    egui::Context,
    ShelfApp,
    std::thread::JoinHandle<Result<(), ErrorBody>>,
) {
    let ctx = crate::theme::tests::a11y_check::context();
    let app = app(&ctx, Tab::Snippets);
    let store: Arc<Mutex<crate::store::Store>> = Arc::clone(app.real_store());
    store.lock_or_recover().ai_confirm.wait = wait;
    let waiter = std::thread::spawn(move || ask_person(&store, draft(), || {}));
    for _ in 0..400 {
        if app
            .real_store()
            .lock_or_recover()
            .ai_confirm
            .first()
            .is_some()
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    (ctx, app, waiter)
}

fn draw(app: &mut ShelfApp, _ui: &mut egui::Ui, ctx: &egui::Context) {
    app.ai_confirm_dialog(ctx);
}

/// Frames until the dialog is up (its buttons are there).
fn open(
    ctx: &egui::Context,
    app: &mut ShelfApp,
) -> (f64, crate::snippets_ui::tests::screen::Nodes) {
    let mut t = 0.0;
    let mut nodes = Vec::new();
    for _ in 0..4 {
        t += 0.1;
        nodes = frame(ctx, app, t, vec![], draw);
    }
    (t, nodes)
}

#[test]
fn it_says_who_asks_and_what_changes_and_a_screen_reader_hears_it() {
    let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
    let (_, nodes) = open(&ctx, &mut app);
    assert!(app.dialog_open() && app.ai_confirm_open());
    let said = spoken(&nodes);
    for text in [
        "Claude Desktop wants to change a snippet",
        "old words",
        "new words",
        "Deny",
        "Allow change",
    ] {
        assert!(said.contains(text), "{text} in {said}");
    }
    assert!(has(&nodes, "Would become"));
    app.real_store()
        .lock_or_recover()
        .ai_confirm
        .answer_all(false);
    assert!(waiter.join().unwrap().is_err());
}

#[test]
fn enter_denies_because_deny_has_the_focus() {
    let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
    let (t, _) = open(&ctx, &mut app);
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Enter)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    let e = waiter.join().unwrap().unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("said no"), "{}", e.message);
    assert!(!app.ai_confirm_open());
}

#[test]
fn escape_denies() {
    let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
    let (t, _) = open(&ctx, &mut app);
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Escape)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    let e = waiter.join().unwrap().unwrap_err();
    assert!(e.message.contains("said no"), "{}", e.message);
    assert!(
        app.real_store()
            .lock_or_recover()
            .ai_confirm
            .first()
            .is_none()
    );
}

#[test]
fn only_the_allow_button_allows() {
    let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
    let (t, nodes) = open(&ctx, &mut app);
    let allow = named(&nodes, "Allow change");
    let t = t + ARM_SECS;
    frame(&ctx, &mut app, t + 0.1, vec![click(allow)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    assert!(waiter.join().unwrap().is_ok());
    assert!(!app.ai_confirm_open());
}

/// The window comes forward on its own: keys typed for another app right then (a Tab, an
/// Enter) and a click on Allow in the first moment never allow the change.
#[test]
fn keys_and_clicks_in_the_first_moment_cannot_allow() {
    let (ctx, mut app, waiter) = asked(Duration::from_secs(20));
    let (t, nodes) = open(&ctx, &mut app);
    let allow = named(&nodes, "Allow change");
    frame(&ctx, &mut app, t + 0.05, vec![click(allow)], draw);
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Tab)], draw);
    frame(&ctx, &mut app, t + 0.15, vec![], draw);
    assert!(app.ai_confirm_open(), "nothing was answered yet");
    frame(&ctx, &mut app, t + 0.2, vec![key(egui::Key::Enter)], draw);
    frame(&ctx, &mut app, t + 0.25, vec![], draw);
    let e = waiter.join().unwrap().unwrap_err();
    assert!(e.message.contains("said no"), "{}", e.message);
}

#[test]
fn no_answer_in_time_is_a_no_and_the_dialog_goes() {
    let (ctx, mut app, waiter) = asked(Duration::from_millis(150));
    let (mut t, _) = open(&ctx, &mut app);
    let e = waiter.join().unwrap().unwrap_err();
    assert!(e.message.contains("did not answer"), "{}", e.message);
    for _ in 0..3 {
        t += 0.1;
        frame(&ctx, &mut app, t, vec![], draw);
    }
    assert!(!app.ai_confirm_open(), "the dialog went with the question");
}

#[test]
fn a_second_question_arriving_does_not_move_the_focus_off_deny() {
    let (ctx, mut app, first) = asked(Duration::from_secs(20));
    let (t, _) = open(&ctx, &mut app);
    // A second tool asks while the first is shown.
    let store = Arc::clone(app.real_store());
    let second = std::thread::spawn(move || ask_person(&store, draft(), || {}));
    std::thread::sleep(Duration::from_millis(50));
    frame(&ctx, &mut app, t + 0.1, vec![], draw);
    frame(&ctx, &mut app, t + 0.12, vec![], draw);
    frame(&ctx, &mut app, t + 0.15, vec![key(egui::Key::Enter)], draw);
    assert!(first.join().unwrap().is_err());
    let (t, _) = {
        let mut t = t + 0.2;
        for _ in 0..4 {
            t += 0.1;
            frame(&ctx, &mut app, t, vec![], draw);
        }
        (t, ())
    };
    // Enter denies the second one too: the focus was given again, not left on Allow.
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Enter)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    assert!(second.join().unwrap().is_err());
}

// ---- several questions from one tool, as one list (#359)

fn row_draft(title: &str) -> Draft {
    Draft {
        client_id: "c1".into(),
        title: title.into(),
        ..draft()
    }
}

type Waiter = std::thread::JoinHandle<Result<(), ErrorBody>>;

/// The app with `titles.len()` questions of one tool waiting.
fn asked_many(titles: &[&str]) -> (egui::Context, ShelfApp, Vec<Waiter>) {
    asked_drafts(titles.iter().map(|t| row_draft(t)).collect())
}

/// The app with these questions waiting, in order, each on a thread of its own.
fn asked_drafts(drafts: Vec<Draft>) -> (egui::Context, ShelfApp, Vec<Waiter>) {
    let ctx = crate::theme::tests::a11y_check::context();
    let app = app(&ctx, Tab::Snippets);
    let store: Arc<Mutex<crate::store::Store>> = Arc::clone(app.real_store());
    store.lock_or_recover().ai_confirm.wait = Duration::from_secs(20);
    let mut waiters = Vec::new();
    for (n, d) in drafts.into_iter().enumerate() {
        let st = Arc::clone(&store);
        waiters.push(std::thread::spawn(move || ask_person(&st, d, || {})));
        for _ in 0..400 {
            if store
                .lock_or_recover()
                .ai_confirm
                .first()
                .is_some_and(|(_, waiting)| waiting > n)
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    (ctx, app, waiters)
}

#[test]
fn several_questions_of_one_tool_are_one_list_that_says_how_many_and_what() {
    let (ctx, mut app, waiters) = asked_many(&["Parse CSV", "Read JSON", "Write file"]);
    let (_, nodes) = open(&ctx, &mut app);
    let said = spoken(&nodes);
    for text in [
        "Claude Desktop wants to make 3 changes",
        "Support › Parse CSV",
        "Support › Write file",
        "Deny all",
        "Allow all (3)",
    ] {
        assert!(said.contains(text), "{text} in {said}");
    }
    assert!(
        said.contains("text: 1 → 1 lines"),
        "each row says what changes: {said}"
    );
    app.real_store()
        .lock_or_recover()
        .ai_confirm
        .answer_all(false);
    for w in waiters {
        assert!(w.join().unwrap().is_err());
    }
}

#[test]
fn in_a_list_enter_and_escape_deny_all_because_deny_all_has_the_focus() {
    for key_name in [egui::Key::Enter, egui::Key::Escape] {
        let (ctx, mut app, waiters) = asked_many(&["a", "b", "c"]);
        let (t, _) = open(&ctx, &mut app);
        frame(&ctx, &mut app, t + 0.1, vec![key(key_name)], draw);
        frame(&ctx, &mut app, t + 0.2, vec![], draw);
        for w in waiters {
            let e = w.join().unwrap().unwrap_err();
            assert!(e.message.contains("said no"), "{}", e.message);
        }
        assert!(!app.ai_confirm_open());
    }
}

#[test]
fn nothing_allows_a_list_in_the_first_moment_and_then_allow_all_does_by_keyboard() {
    let (ctx, mut app, waiters) = asked_many(&["a", "b", "c"]);
    let (t, nodes) = open(&ctx, &mut app);
    let all = named(&nodes, "Allow all (3)");
    let row = named(&nodes, "Allow “Support › a”");
    frame(&ctx, &mut app, t + 0.05, vec![click(all)], draw);
    frame(&ctx, &mut app, t + 0.06, vec![click(row)], draw);
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Tab)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    assert!(app.ai_confirm_open(), "nothing was answered yet");
    assert_eq!(
        app.real_store()
            .lock_or_recover()
            .ai_confirm
            .first()
            .map(|(_, n)| n),
        Some(3)
    );
    // Armed: Tab from Deny all reaches Allow all, and Enter allows them all.
    let t = t + ARM_SECS + 0.5;
    frame(&ctx, &mut app, t, vec![], draw);
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Tab)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![key(egui::Key::Enter)], draw);
    frame(&ctx, &mut app, t + 0.3, vec![], draw);
    for w in waiters {
        assert!(w.join().unwrap().is_ok());
    }
    assert!(!app.ai_confirm_open());
}

#[test]
fn rows_can_be_answered_one_by_one_and_the_last_one_falls_back_to_the_single_dialog() {
    let (ctx, mut app, mut waiters) = asked_many(&["a", "b"]);
    let (t, nodes) = open(&ctx, &mut app);
    let t = t + ARM_SECS + 0.5;
    frame(&ctx, &mut app, t, vec![], draw);
    // Deny the first row on its own; the second is asked alone then.
    let deny = named(&nodes, "Deny “Support › a”");
    frame(&ctx, &mut app, t + 0.1, vec![click(deny)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    assert!(waiters.remove(0).join().unwrap().is_err());
    let (t, nodes) = {
        let mut t = t + 0.3;
        let mut nodes = Vec::new();
        for _ in 0..4 {
            t += 0.1;
            nodes = frame(&ctx, &mut app, t, vec![], draw);
        }
        (t, nodes)
    };
    assert!(
        has(&nodes, "Allow change"),
        "one question: the single dialog"
    );
    let t = t + ARM_SECS;
    frame(
        &ctx,
        &mut app,
        t,
        vec![click(named(&nodes, "Allow change"))],
        draw,
    );
    frame(&ctx, &mut app, t + 0.1, vec![], draw);
    assert!(waiters.remove(0).join().unwrap().is_ok());
}

#[test]
fn the_trust_box_starts_unticked_and_only_an_allow_with_it_ticked_trusts() {
    let (ctx, mut app, waiters) = asked_many(&["a", "b"]);
    let (t, nodes) = open(&ctx, &mut app);
    assert!(has(&nodes, "Also allow this tool's changes for 10 minutes"));
    // Denying with the box ticked trusts nobody.
    app.dialogs.ai_confirm_trust = true;
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Enter)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    for w in waiters {
        assert!(w.join().unwrap().is_err());
    }
    let now = crate::store::now_secs();
    assert_eq!(
        app.real_store()
            .lock_or_recover()
            .ai_confirm
            .trust_left("c1", now),
        None
    );
}

#[test]
fn a_row_that_joins_the_list_starts_the_wait_again() {
    let (ctx, mut app, waiters) = asked_many(&["a", "b"]);
    let (t, _) = open(&ctx, &mut app);
    let t = t + ARM_SECS + 0.5;
    frame(&ctx, &mut app, t, vec![], draw);
    let before = app.dialogs.ai_confirm_since;
    let store = Arc::clone(app.real_store());
    let late = std::thread::spawn(move || ask_person(&store, row_draft("late"), || {}));
    std::thread::sleep(Duration::from_millis(100));
    frame(&ctx, &mut app, t + 0.1, vec![], draw);
    assert!(app.dialogs.ai_confirm_since > before, "armed again later");
    app.real_store()
        .lock_or_recover()
        .ai_confirm
        .answer_all(false);
    for w in waiters {
        let _ = w.join().unwrap();
    }
    let _ = late.join().unwrap();
}

/// #359 review: the box ticked while a list is on screen trusts the tool for what it asks
/// afterwards; the rows the person did not allow are still theirs to answer.
#[test]
fn allowing_one_row_with_the_trust_ticked_leaves_the_other_rows_on_screen() {
    let (ctx, mut app, mut waiters) = asked_many(&["a", "b", "c"]);
    let (t, nodes) = open(&ctx, &mut app);
    let t = t + ARM_SECS + 0.5;
    frame(&ctx, &mut app, t, vec![], draw);
    app.dialogs.ai_confirm_trust = true;
    let allow_a = named(&nodes, "Allow “Support › a”");
    frame(&ctx, &mut app, t + 0.1, vec![click(allow_a)], draw);
    assert!(waiters.remove(0).join().unwrap().is_ok());
    for n in 0..6 {
        frame(&ctx, &mut app, t + 0.2 + f64::from(n) * 0.1, vec![], draw);
    }
    {
        let s = app.real_store().lock_or_recover();
        assert!(
            s.ai_confirm
                .trust_left("c1", crate::store::now_secs())
                .is_some()
        );
        assert_eq!(
            s.ai_confirm.first().map(|(_, n)| n),
            Some(2),
            "b and c still wait for the person"
        );
    }
    assert!(app.ai_confirm_open());
    app.real_store()
        .lock_or_recover()
        .ai_confirm
        .answer_all(false);
    for w in waiters {
        assert!(w.join().unwrap().is_err());
    }
}

/// A row that leaves and another that joins in the same moment keep the count: Allow all
/// must still wait again, so it never allows a row the person has not seen.
#[test]
fn a_row_swapped_for_another_starts_the_wait_again_and_allow_all_waits() {
    let (ctx, mut app, mut waiters) = asked_many(&["a", "b", "c"]);
    let (t, _) = open(&ctx, &mut app);
    let t = t + ARM_SECS + 0.5;
    let nodes = frame(&ctx, &mut app, t, vec![], draw);
    let all = named(&nodes, "Allow all (3)");
    let store = Arc::clone(app.real_store());
    let first = store
        .lock_or_recover()
        .ai_confirm
        .first()
        .map(|(c, _)| c.id);
    store
        .lock_or_recover()
        .ai_confirm
        .answer(first.unwrap_or_default(), false);
    assert!(waiters.remove(0).join().unwrap().is_err());
    let st = Arc::clone(&store);
    let late = std::thread::spawn(move || ask_person(&st, row_draft("late"), || {}));
    for _ in 0..400 {
        if store.lock_or_recover().ai_confirm.first().map(|(_, n)| n) == Some(3) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    frame(&ctx, &mut app, t + 0.1, vec![click(all)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    assert_eq!(
        store.lock_or_recover().ai_confirm.first().map(|(_, n)| n),
        Some(3),
        "nothing was allowed"
    );
    store.lock_or_recover().ai_confirm.answer_all(false);
    for w in waiters {
        assert!(w.join().unwrap().is_err());
    }
    assert!(late.join().unwrap().is_err());
}

// ---- deleting snippets (#362)

fn delete_draft(title: &str, folder_too: bool) -> Draft {
    Draft {
        kind: AskKind::DeleteSnippets,
        client: "Claude Desktop".into(),
        client_id: "c1".into(),
        title: title.into(),
        folder: if folder_too {
            String::new()
        } else {
            "Support".into()
        },
        facts: vec![crate::ai_bridge::Fact {
            what: "Snippet",
            text: format!("Support › {title}\ntext of {title}"),
            block: true,
        }],
        deletes: Some(if folder_too { (3, 2) } else { (1, 0) }),
        ..Draft::default()
    }
}

#[test]
fn a_deletion_says_what_goes_and_only_its_red_button_allows_it() {
    let (ctx, mut app, w) = asked_drafts(vec![delete_draft("Refund", false)]);
    let (t, nodes) = open(&ctx, &mut app);
    let said = spoken(&nodes);
    for text in [
        "Claude Desktop wants to delete snippets",
        "These snippets would be deleted from yours. Allow it?",
        "Support › Refund",
        "text of Refund",
        "Deny",
        "Delete snippets",
        "Undo brings everything back",
    ] {
        assert!(said.contains(text), "{text} in {said}");
    }
    assert!(
        !said.contains("for 10 minutes"),
        "no deletion is ever covered by trust: {said}"
    );
    // Enter and Esc deny; a click in the first moment does nothing.
    let allow = named(&nodes, "Delete snippets");
    frame(&ctx, &mut app, t + 0.05, vec![click(allow)], draw);
    assert!(app.ai_confirm_open());
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Enter)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    let e = w.into_iter().next().unwrap().join().unwrap().unwrap_err();
    assert!(e.message.contains("nothing was deleted"), "{}", e.message);
    // After the first moment the button allows.
    let (ctx, mut app, w) = asked_drafts(vec![delete_draft("Refund", false)]);
    let (t, nodes) = open(&ctx, &mut app);
    let t = t + ARM_SECS;
    frame(
        &ctx,
        &mut app,
        t,
        vec![click(named(&nodes, "Delete snippets"))],
        draw,
    );
    frame(&ctx, &mut app, t + 0.1, vec![], draw);
    assert!(w.into_iter().next().unwrap().join().unwrap().is_ok());
}

#[test]
fn a_folder_deletion_says_so_and_a_list_of_deletions_has_no_trust_box() {
    let (ctx, mut app, w) = asked_drafts(vec![delete_draft("Old", true)]);
    let (_, nodes) = open(&ctx, &mut app);
    let said = spoken(&nodes);
    for text in [
        "Claude Desktop wants to delete a folder",
        "This folder and its snippets would be deleted from yours. Allow it?",
        "Delete folder",
    ] {
        assert!(said.contains(text), "{text} in {said}");
    }
    app.real_store()
        .lock_or_recover()
        .ai_confirm
        .answer_all(false);
    for w in w {
        assert!(w.join().unwrap().is_err());
    }
    // Two deletions of one tool are a list of their own.
    let (ctx, mut app, waiters) =
        asked_drafts(vec![delete_draft("One", false), delete_draft("Two", false)]);
    let (t, nodes) = open(&ctx, &mut app);
    let said = spoken(&nodes);
    for text in [
        "Claude Desktop wants to make 2 deletions",
        "Support › One",
        "deletes 1 snippet",
        "Deny all",
        "Allow all (2)",
    ] {
        assert!(said.contains(text), "{text} in {said}");
    }
    assert!(!said.contains("for 10 minutes"), "{said}");
    // Enter is Deny all.
    frame(&ctx, &mut app, t + 0.1, vec![key(egui::Key::Enter)], draw);
    frame(&ctx, &mut app, t + 0.2, vec![], draw);
    for w in waiters {
        assert!(w.join().unwrap().is_err());
    }
}

#[test]
fn a_list_of_changes_and_a_deletion_of_one_tool_are_asked_one_after_the_other() {
    // The change and the deletion never share a list, so an Allow all of changes cannot allow
    // the deletion: the first question is shown alone, the other waits behind it.
    let (ctx, mut app, waiters) = asked_drafts(vec![row_draft("a"), delete_draft("Gone", false)]);
    let (_, nodes) = open(&ctx, &mut app);
    let said = spoken(&nodes);
    assert!(said.contains("wants to change a snippet"), "{said}");
    assert!(!said.contains("Delete snippets"), "{said}");
    assert!(said.contains("1 more questions are waiting."), "{said}");
    app.real_store()
        .lock_or_recover()
        .ai_confirm
        .answer_all(false);
    for w in waiters {
        assert!(w.join().unwrap().is_err());
    }
}
