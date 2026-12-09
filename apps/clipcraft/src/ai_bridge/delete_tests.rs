//! Tests of `snippet_delete` (#362): that it always asks, what it may delete and what is answered
//! like a snippet that is not there, folders, the question's words, the three answers, a list of
//! deletions, Undo and what the person saw. The window's side (Undo toast, the person's own Undo,
//! a practice tour) is tested in `control.rs`, the two processes in `apps/clipcraft-cli/tests`.

use super::deletes::{self, MAX_SNIPPETS};
use super::write_tests::{Rig, folder, snippet, write_grants};
use super::*;
use clipcraft_bridge::write::{SnippetDelete, SnippetUpdate, SnippetsDeleted};
use clipcraft_model::ai_tools::Grant;
use std::time::Duration;

fn who() -> Who {
    Who {
        id: "c1".into(),
        name: "Tool 1".into(),
        paired_at: 1_000,
    }
}

fn ids(ids: &[u64]) -> SnippetDelete {
    SnippetDelete {
        ids: ids.to_vec(),
        folder: None,
    }
}

fn in_folder(spec: &str) -> SnippetDelete {
    SnippetDelete {
        ids: Vec::new(),
        folder: Some(spec.into()),
    }
}

fn prepare(rig: &Rig, p: &SnippetDelete) -> Result<(Draft, SnippetDelete), ErrorBody> {
    deletes::prepare(&rig.store, &who(), p)
}

fn apply(rig: &Rig, p: &SnippetDelete, asked: bool) -> Result<(Reply, AiChange), ErrorBody> {
    deletes::apply(&rig.store, &who(), p, asked)
}

fn count(rig: &Rig) -> usize {
    rig.store
        .lock_or_recover()
        .folders
        .iter()
        .map(|f| f.snippets.len())
        .sum()
}

/// `store_with`'s folders, without its picture snippet, so `Support` holds only text the tool may
/// see: three snippets, and `Mail` (empty) under it.
fn text_only() -> Rig {
    let rig = Rig::new(&write_grants());
    rig.store.lock_or_recover().folders[0]
        .snippets
        .retain(|s| s.image.is_none());
    rig
}

fn folder_names(rig: &Rig) -> Vec<String> {
    rig.store
        .lock_or_recover()
        .folders
        .iter()
        .map(|f| f.name.clone())
        .collect()
}

// ---- who may delete what

#[test]
fn deleting_needs_the_write_grant_and_a_refusal_is_in_the_log() {
    let rig = Rig::new(&[(Scope::SnippetsRead, Grant::Always)]);
    let e = rig.error(Command::SnippetDelete(ids(&[100])));
    assert_eq!(e.code, ErrorCode::Denied, "{}", e.message);
    assert!(e.message.contains("snippets:write"), "{}", e.message);
    assert!(rig.log().iter().all(|e| e.refused));
    assert_eq!(rig.log()[0].tool, "snippet_delete");
    assert_eq!(count(&rig), 5);
}

#[test]
fn a_run_with_no_window_deletes_nothing_because_it_could_not_offer_undo() {
    let rig = Rig::new(&write_grants());
    let e = rig.error(Command::SnippetDelete(ids(&[101])));
    assert_eq!(e.code, ErrorCode::Unsupported, "{}", e.message);
    assert_eq!(count(&rig), 5);
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

#[test]
fn it_always_asks_even_for_a_snippet_the_tool_made_itself() {
    let rig = Rig::new(&write_grants());
    // A change to its own, unedited snippet goes through with no question...
    let own_change = write_tests_update(&rig, 101);
    assert!(own_change.is_none(), "an update of its own asks no one");
    // ...a deletion of it does not.
    let (draft, approved) = prepare(&rig, &ids(&[101])).unwrap();
    assert_eq!(draft.kind, AskKind::DeleteSnippets);
    assert_eq!(approved.ids, [101]);
    // And the person's own, and a snippet of another tool, the same.
    for id in [100, 102] {
        let (draft, _) = prepare(&rig, &ids(&[id])).unwrap();
        assert_eq!(draft.kind, AskKind::DeleteSnippets);
    }
}

fn write_tests_update(rig: &Rig, id: u64) -> Option<Draft> {
    let caller_creds = super::write_tests::creds("c1", super::write_tests::TOKEN);
    let caller = clipcraft_bridge::auth::Caller {
        client: &clipcraft_bridge::protocol::ClientInfo::new("t", None),
        credentials: Some(&caller_creds),
        transport: clipcraft_bridge::auth::Transport::LocalSocket,
    };
    writes::prepare(
        &rig.store,
        &caller,
        &Command::SnippetUpdate(SnippetUpdate {
            id,
            title: Some("Renamed".into()),
            content: None,
            description: None,
            lang: None,
            folder: None,
        }),
    )
    .unwrap()
}

#[test]
fn what_the_tool_may_not_see_is_answered_like_a_snippet_that_is_not_there() {
    let rig = Rig::new(&write_grants());
    // A snippet in a folder that is switched off, a picture, and an id that does not exist: one
    // answer, so the tool learns nothing a list would not tell it.
    let mut answers = Vec::new();
    for id in [104, 103, 99_999] {
        let e = prepare(&rig, &ids(&[id])).unwrap_err();
        answers.push((e.code, e.message));
    }
    assert!(answers.iter().all(|a| *a == answers[0]), "{answers:?}");
    assert_eq!(answers[0].0, ErrorCode::NotFound);
    // The same for a folder that is off, one that is not there, and a folder's id for a snippet.
    let mut answers = Vec::new();
    for spec in ["Off", "30", "Nowhere", "Support/Nowhere"] {
        let e = prepare(&rig, &in_folder(spec)).unwrap_err();
        answers.push((e.code, e.message));
    }
    assert!(answers.iter().all(|a| *a == answers[0]), "{answers:?}");
    assert_eq!(answers[0].0, ErrorCode::NotFound);
    // Mixed in with one it may delete, only that one is in the question.
    let (draft, approved) = prepare(&rig, &ids(&[104, 100, 103, 100])).unwrap();
    assert_eq!(approved.ids, [100], "each once, and only what it may see");
    assert_eq!(draft.deletes, Some((1, 0)));
    let said = format!("{draft:?}");
    for never in ["In a folder that is off", "A picture"] {
        assert!(!said.contains(never), "{never} is in the question");
    }
}

#[test]
fn without_the_read_grant_a_tool_deletes_only_what_it_made_and_no_folder() {
    let rig = Rig::new(&[(Scope::SnippetsWrite, Grant::Always)]);
    for id in [100, 102] {
        let e = prepare(&rig, &ids(&[id])).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound, "{id}");
    }
    assert_eq!(prepare(&rig, &ids(&[101])).unwrap().1.ids, [101]);
    // A folder is not found at all, even one it made a snippet in.
    let e = prepare(&rig, &in_folder("Support")).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
}

// ---- the question

#[test]
fn the_question_names_the_snippets_with_their_folder_and_a_short_preview() {
    let rig = Rig::new(&write_grants());
    {
        let mut s = rig.store.lock_or_recover();
        s.folders[0]
            .snippets
            .push(snippet(110, "Long one\u{200b}", &"word ".repeat(200)));
    }
    let (draft, _) = prepare(&rig, &ids(&[100, 110])).unwrap();
    assert_eq!(draft.client, "Tool 1");
    assert_eq!(draft.client_id, "c1");
    assert_eq!(draft.deletes, Some((2, 0)));
    assert_eq!(draft.facts.len(), 2);
    let first = &draft.facts[0];
    assert_eq!(first.what, "Snippet");
    assert!(
        first.text.starts_with("Support › Person's own"),
        "{}",
        first.text
    );
    assert!(first.text.contains("written by the person"));
    let second = &draft.facts[1].text;
    assert!(second.contains("Long one"), "{second}");
    assert!(
        !second.contains('\u{200b}'),
        "hidden characters are dropped"
    );
    assert!(
        second.chars().count() < 260,
        "the preview is short: {second}"
    );
    // The row of a list says what goes in a few words.
    assert_eq!(
        crate::ai_confirm_ui::row_summary(&draft),
        "deletes 2 snippets"
    );
}

#[test]
fn a_folder_says_how_many_snippets_and_sub_folders_go_with_it() {
    let rig = text_only();
    let (draft, approved) = prepare(&rig, &in_folder("Support")).unwrap();
    assert_eq!(draft.deletes, Some((3, 2)));
    assert_eq!(draft.title, "Support");
    let folder = &draft.facts[0];
    assert_eq!(folder.what, "Folder");
    assert!(folder.text.starts_with("Support\n"), "{}", folder.text);
    assert!(
        folder.text.contains("3 snippets, 1 folder"),
        "{}",
        folder.text
    );
    // Its snippets are named too.
    assert_eq!(draft.facts.len(), 1 + 3);
    // The window is handed the snippets and the folder the person saw.
    assert_eq!(approved.ids, [100, 101, 102]);
    assert_eq!(approved.folder.as_deref(), Some("10"));
    assert_eq!(
        crate::ai_confirm_ui::row_summary(&draft),
        "deletes 3 snippets, 2 folders"
    );
}

#[test]
fn a_folder_goes_only_when_everything_in_it_goes() {
    // A picture is not the tool's to see, so the folder that holds it stays, with the picture.
    let rig = Rig::new(&write_grants());
    let (draft, approved) = prepare(&rig, &in_folder("Support")).unwrap();
    assert_eq!(approved.ids, [100, 101, 102]);
    assert_eq!(draft.deletes, Some((3, 1)), "Mail goes, Support stays");
    let (reply, _) = apply(&rig, &approved, true).unwrap();
    assert_eq!(
        reply,
        Reply::SnippetsDeleted(SnippetsDeleted {
            snippets: 3,
            folders: 1
        })
    );
    assert_eq!(folder_names(&rig), ["Support", "Off"]);
    assert!(rig.snippet(103).is_some(), "the picture is still there");
    // A switched-off sub-folder keeps its parent the same way.
    let rig = text_only();
    rig.store.lock_or_recover().folders[1].enabled = false;
    let (draft, _) = prepare(&rig, &in_folder("Support")).unwrap();
    assert_eq!(draft.deletes, Some((3, 0)));
}

#[test]
fn a_folder_by_id_or_path_an_empty_one_and_no_folder() {
    let rig = text_only();
    for spec in ["10", "support", "Support"] {
        assert_eq!(
            prepare(&rig, &in_folder(spec)).unwrap().0.deletes,
            Some((3, 2))
        );
    }
    // A sub-folder with nothing in it is a deletion of one folder.
    let (draft, approved) = prepare(&rig, &in_folder("Support/Mail")).unwrap();
    assert_eq!(draft.deletes, Some((0, 1)));
    assert_eq!(approved.folder.as_deref(), Some("20"));
    assert!(approved.ids.is_empty());
    // "No folder" is never deleted.
    let loose = {
        let mut s = rig.store.lock_or_recover();
        s.ensure_loose();
        s.folders.iter().find(|f| f.loose).map(|f| f.id).unwrap()
    };
    let e = prepare(&rig, &in_folder(&loose.to_string())).unwrap_err();
    assert_eq!(e.code, ErrorCode::BadRequest, "{}", e.message);
}

#[test]
fn a_folder_with_too_many_snippets_is_refused_before_anyone_is_asked() {
    let rig = text_only();
    {
        let mut s = rig.store.lock_or_recover();
        for n in 0..MAX_SNIPPETS as u64 {
            s.folders[0].snippets.push(snippet(2_000 + n, "x", "y"));
        }
    }
    let e = prepare(&rig, &in_folder("Support")).unwrap_err();
    assert_eq!(e.code, ErrorCode::BadRequest, "{}", e.message);
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

#[test]
fn the_wording_of_the_dialog_tells_a_folder_from_snippets() {
    let rig = text_only();
    let (snippets, _) = prepare(&rig, &ids(&[100])).unwrap();
    let (folder, _) = prepare(&rig, &in_folder("Support")).unwrap();
    assert_eq!(
        crate::ai_confirm_ui::heading(&snippets),
        "Tool 1 wants to delete snippets"
    );
    assert_eq!(
        crate::ai_confirm_ui::heading(&folder),
        "Tool 1 wants to delete a folder"
    );
}

// ---- the answers

/// Put the question to a person who answers `allow` (None: nobody answers).
fn asked(rig: &Rig, draft: Draft, allow: Option<bool>) -> Result<Allowed, ErrorBody> {
    let person = allow.map(|a| rig.person_answers(a));
    let result = ask_window(&rig.store, draft, || {});
    if let Some(p) = person {
        assert_eq!(p.join().unwrap(), 1, "the person was asked once");
    }
    result
}

#[test]
fn the_person_allows_denies_or_says_nothing() {
    let rig = Rig::new(&write_grants());
    let (draft, _) = prepare(&rig, &ids(&[101])).unwrap();
    let ok = asked(&rig, draft.clone(), Some(true)).unwrap();
    assert!(!ok.trusted);
    let e = asked(&rig, draft.clone(), Some(false)).unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("said no") && e.message.contains("nothing was deleted"));
    rig.store.lock_or_recover().ai_confirm.wait = Duration::from_millis(80);
    let e = asked(&rig, draft, None).unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("did not answer"), "{}", e.message);
    assert!(
        rig.store.lock_or_recover().ai_confirm.first().is_none(),
        "the question went with the time"
    );
}

#[test]
fn trusting_a_tool_for_a_while_never_covers_a_deletion() {
    let rig = Rig::new(&write_grants());
    rig.store
        .lock_or_recover()
        .ai_confirm
        .trust("c1", crate::store::now_secs());
    assert!(
        rig.store
            .lock_or_recover()
            .trusted_for("c1", crate::store::now_secs())
            .is_some()
    );
    // A change is let through by the trust...
    let change = Draft {
        kind: AskKind::Change,
        client_id: "c1".into(),
        ..Draft::default()
    };
    assert!(ask_window(&rig.store, change, || {}).unwrap().trusted);
    // ...a deletion still waits for the person, who is asked once and can say no.
    let (draft, _) = prepare(&rig, &ids(&[101])).unwrap();
    assert!(!draft.kind.trustable());
    let e = asked(&rig, draft, Some(false)).unwrap_err();
    assert!(e.message.contains("said no"), "{}", e.message);
}

#[test]
fn nothing_is_deleted_without_the_persons_yes_whatever_the_caller_says() {
    let rig = Rig::new(&write_grants());
    let e = apply(&rig, &ids(&[101]), false).err().unwrap();
    assert_eq!(e.code, ErrorCode::Denied);
    assert_eq!(count(&rig), 5);
}

#[test]
fn deleting_waits_while_a_practice_tour_runs() {
    let rig = Rig::new(&write_grants());
    rig.store.lock_or_recover().ai_confirm.held = true;
    assert_eq!(
        prepare(&rig, &ids(&[101])).unwrap_err().code,
        ErrorCode::Busy
    );
    assert_eq!(
        apply(&rig, &ids(&[101]), true).err().unwrap().code,
        ErrorCode::Busy
    );
    assert_eq!(count(&rig), 5);
}

// ---- what the person saw

#[test]
fn only_what_the_person_saw_is_deleted() {
    let rig = text_only();
    let (_, approved) = prepare(&rig, &in_folder("Support")).unwrap();
    // After the question the person (or another tool) put a snippet in the folder and in the
    // sub-folder, and one of the three became private to the tool (its folder was switched off
    // for the sub-folder only).
    {
        let mut s = rig.store.lock_or_recover();
        s.folders[0]
            .snippets
            .push(snippet(150, "Added later", "late"));
        s.folders[1]
            .snippets
            .push(snippet(151, "Added to Mail", "late"));
    }
    let (reply, _) = apply(&rig, &approved, true).unwrap();
    // The three they saw went; the new ones stayed, and so did the folders that now hold them.
    assert_eq!(
        reply,
        Reply::SnippetsDeleted(SnippetsDeleted {
            snippets: 3,
            folders: 0
        })
    );
    assert!(rig.snippet(150).is_some() && rig.snippet(151).is_some());
    assert_eq!(folder_names(&rig), ["Support", "Mail", "Off"]);
}

#[test]
fn a_snippet_that_stopped_being_the_tools_to_see_is_left_alone() {
    let rig = Rig::new(&write_grants());
    let (_, approved) = prepare(&rig, &ids(&[100, 101])).unwrap();
    rig.store.lock_or_recover().folders[0].enabled = false;
    let e = apply(&rig, &approved, true).err().unwrap();
    assert_eq!(e.code, ErrorCode::NotFound);
    assert_eq!(count(&rig), 5);
    // Gone already (the person deleted it): the rest still goes.
    rig.store.lock_or_recover().folders[0].enabled = true;
    rig.store.lock_or_recover().remove_snippet(100);
    let (reply, _) = apply(&rig, &approved, true).unwrap();
    assert_eq!(
        reply,
        Reply::SnippetsDeleted(SnippetsDeleted {
            snippets: 1,
            folders: 0
        })
    );
}

// ---- Undo

fn all_folders(rig: &Rig) -> String {
    serde_json::to_string(&rig.store.lock_or_recover().folders).unwrap()
}

#[test]
fn undo_brings_snippets_back_each_where_it_was() {
    let rig = Rig::new(&write_grants());
    let before = all_folders(&rig);
    let (_, approved) = prepare(&rig, &ids(&[100, 102])).unwrap();
    let (reply, change) = apply(&rig, &approved, true).unwrap();
    assert!(matches!(reply, Reply::SnippetsDeleted(d) if d.snippets == 2));
    assert!(change.is_delete() && change.deleted_snippets() == 2);
    assert_ne!(all_folders(&rig), before);
    assert!(rig.store.lock_or_recover().dirty);
    assert!(rig.store.lock_or_recover().undo_ai_change(change));
    assert_eq!(all_folders(&rig), before);
}

#[test]
fn undo_brings_a_folder_with_its_snippets_and_sub_folder_back_in_place() {
    let rig = text_only();
    {
        // Folders around it, and a snippet in the sub-folder, so places matter.
        let mut s = rig.store.lock_or_recover();
        s.folders
            .insert(0, folder(5, "First", None, vec![snippet(50, "a", "b")]));
        s.folders[2]
            .snippets
            .push(snippet(120, "In Mail", "mail text"));
        s.folders[1].hotkey = "Ctrl+Alt+K".into();
    }
    let before = all_folders(&rig);
    let (draft, approved) = prepare(&rig, &in_folder("Support")).unwrap();
    assert_eq!(draft.deletes, Some((4, 2)));
    let (reply, change) = apply(&rig, &approved, true).unwrap();
    assert!(matches!(reply, Reply::SnippetsDeleted(d) if d.snippets == 4 && d.folders == 2));
    assert!(
        change.has_hotkey(),
        "the folder's shortcut must be registered again"
    );
    assert_eq!(folder_names(&rig), ["First", "Off"]);
    assert!(rig.snippet(120).is_none() && rig.snippet(100).is_none());
    assert!(rig.store.lock_or_recover().undo_ai_change(change));
    assert_eq!(all_folders(&rig), before, "the same tree, the same places");
    // And once more is nothing to undo.
}

#[test]
fn undo_puts_back_nothing_that_is_there_already() {
    // The folder and one of its snippets came back by other means before Undo (the person's own
    // Undo of something older, or an import): Undo does not make a second of either, and the
    // rest still comes back.
    let rig = text_only();
    let (_, approved) = prepare(&rig, &in_folder("Support")).unwrap();
    let (_, change) = apply(&rig, &approved, true).unwrap();
    rig.store.lock_or_recover().folders.push(folder(
        10,
        "Support",
        None,
        vec![snippet(100, "x", "y")],
    ));
    assert!(rig.store.lock_or_recover().undo_ai_change(change));
    let s = rig.store.lock_or_recover();
    assert_eq!(s.folders.iter().filter(|f| f.id == 10).count(), 1);
    let ids = |id: u64| {
        s.folders
            .iter()
            .flat_map(|f| &f.snippets)
            .filter(|x| x.id == id)
            .count()
    };
    assert_eq!((ids(100), ids(101), ids(102)), (1, 1, 1));
    assert!(
        s.folders.iter().any(|f| f.id == 20),
        "the sub-folder is back"
    );
}

#[test]
fn two_deletions_of_one_list_are_one_undo_step() {
    let rig = Rig::new(&write_grants());
    let before = all_folders(&rig);
    let (_, a) = prepare(&rig, &ids(&[100])).unwrap();
    let (_, b) = prepare(&rig, &ids(&[102])).unwrap();
    let (_, first) = apply(&rig, &a, true).unwrap();
    let (_, second) = apply(&rig, &b, true).unwrap();
    let both = first.then(second);
    assert_eq!(both.count(), 2);
    assert_eq!(both.deleted_snippets(), 2);
    assert!(rig.store.lock_or_recover().undo_ai_change(both));
    assert_eq!(all_folders(&rig), before);
}

// ---- a list of deletions (#359)

type Answer = std::thread::JoinHandle<Result<Allowed, ErrorBody>>;

/// `drafts` asked at once, each on a thread of its own (a tool that sends its calls in
/// parallel), in order.
fn ask_all(rig: &Rig, drafts: Vec<Draft>) -> Vec<Answer> {
    rig.store.lock_or_recover().ai_confirm.wait = Duration::from_secs(20);
    let mut waiters = Vec::new();
    for (n, draft) in drafts.into_iter().enumerate() {
        let store = Arc::clone(&rig.store);
        let for_thread = Arc::clone(&store);
        waiters.push(std::thread::spawn(move || {
            ask_window(&for_thread, draft, || {})
        }));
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
    waiters
}

#[test]
fn deletions_of_one_tool_are_one_list_and_never_share_one_with_changes() {
    let rig = Rig::new(&write_grants());
    let del = |id: u64, tool: &str| {
        let mut d = deletes::prepare(&rig.store, &who(), &ids(&[id])).unwrap().0;
        d.client_id = tool.into();
        d
    };
    let change = Draft {
        kind: AskKind::Change,
        client_id: "c1".into(),
        title: "A change".into(),
        ..Draft::default()
    };
    // Order: a deletion, a change of the same tool, a deletion, another tool's deletion.
    let waiters = ask_all(
        &rig,
        vec![del(100, "c1"), change, del(102, "c1"), del(101, "c2")],
    );
    let (listed, batch) = {
        let s = rig.store.lock_or_recover();
        let group = s.ai_confirm.group();
        (
            group.iter().map(|c| c.id).collect::<Vec<_>>(),
            group
                .iter()
                .all(|c| c.draft.kind == AskKind::DeleteSnippets),
        )
    };
    assert_eq!(listed.len(), 2, "the two deletions of c1, nothing else");
    assert!(batch);
    // Allow all: both are yes in one batch; the change and the other tool's question still wait.
    assert_eq!(
        rig.store
            .lock_or_recover()
            .ai_confirm
            .answer_group(&listed, true),
        2
    );
    let mut got = Vec::new();
    let mut waiting = Vec::new();
    for (n, w) in waiters.into_iter().enumerate() {
        if [0, 2].contains(&n) {
            got.push(w.join().unwrap().unwrap());
        } else {
            waiting.push(w);
        }
    }
    // Nobody answered the change or the other tool's deletion: they are still on the queue.
    std::thread::sleep(Duration::from_millis(30));
    assert!(waiting.iter().all(|w| !w.is_finished()));
    rig.store.lock_or_recover().ai_confirm.answer_all(false);
    for w in waiting {
        assert!(w.join().unwrap().is_err());
    }
    assert_eq!(got[0].batch, got[1].batch);
    assert!(got[0].batch.is_some() && !got[0].trusted);
}

#[test]
fn an_answer_to_a_list_of_changes_cannot_allow_a_deletion() {
    let rig = Rig::new(&write_grants());
    let del = deletes::prepare(&rig.store, &who(), &ids(&[100]))
        .unwrap()
        .0;
    let change = Draft {
        kind: AskKind::Change,
        client_id: "c1".into(),
        ..Draft::default()
    };
    let waiters = ask_all(&rig, vec![change.clone(), del, change]);
    let both: Vec<u64> = {
        let s = rig.store.lock_or_recover();
        s.ai_confirm.group().iter().map(|c| c.id).collect()
    };
    assert_eq!(both.len(), 2, "the list holds the two changes");
    // Even with the deletion's id in the answer, it is not answered.
    let all: Vec<u64> = (1..=3).collect();
    assert_eq!(
        rig.store
            .lock_or_recover()
            .ai_confirm
            .answer_group(&all, true),
        2
    );
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(waiters.iter().filter(|w| w.is_finished()).count(), 2);
    rig.store.lock_or_recover().ai_confirm.answer_all(false);
    for w in waiters {
        let _ = w.join();
    }
}

// ---- the log

#[test]
fn the_question_and_the_reply_leave_no_text_in_the_log_or_the_answer() {
    let rig = Rig::new(&write_grants());
    let reply = Reply::SnippetsDeleted(SnippetsDeleted {
        snippets: 2,
        folders: 1,
    });
    let wire = serde_json::to_string(&reply).unwrap();
    for never in ["Person's own", "written by the person", "Support"] {
        assert!(!wire.contains(never), "{wire}");
    }
    // A refused call logs the tool and who, never the ids it named.
    let _ = rig.call(Command::SnippetDelete(ids(&[100, 104])));
    let log = serde_json::to_string(&rig.log()).unwrap();
    assert!(log.contains("snippet_delete"));
    for never in ["Person's own", "written by the person", "\"ids\":[100"] {
        assert!(!log.contains(never), "{log}");
    }
    assert!(rig.log().iter().all(|e| e.ids.is_empty()));
}

/// Review: the window reads the folder the person allowed by its id. A folder the person named
/// like that id meanwhile does not turn the yes into "that path fits two folders".
#[test]
fn a_folder_named_like_the_allowed_folders_id_changes_nothing() {
    let rig = text_only();
    let (_, approved) = prepare(&rig, &in_folder("Support")).unwrap();
    assert_eq!(approved.folder.as_deref(), Some("10"));
    rig.store.lock_or_recover().folders.push(folder(
        60,
        "10",
        None,
        vec![snippet(600, "Mine", "keep")],
    ));
    let (reply, _) = apply(&rig, &approved, true).unwrap();
    assert_eq!(
        reply,
        Reply::SnippetsDeleted(SnippetsDeleted {
            snippets: 3,
            folders: 2
        })
    );
    assert!(rig.snippet(600).is_some());
    assert_eq!(folder_names(&rig), ["Off", "10"]);
}

/// Review: for a folder, the person allowed what was in it. A snippet they moved out of it
/// before answering stays where they put it; the folder still goes when the rest of it does.
#[test]
fn a_snippet_moved_out_of_the_folder_before_the_answer_stays() {
    let rig = text_only();
    let (_, approved) = prepare(&rig, &in_folder("Support")).unwrap();
    {
        let mut s = rig.store.lock_or_recover();
        let at = s.folders[0]
            .snippets
            .iter()
            .position(|sn| sn.id == 100)
            .unwrap();
        let moved = s.folders[0].snippets.remove(at);
        s.folders.push(folder(70, "Elsewhere", None, vec![moved]));
    }
    let (reply, _) = apply(&rig, &approved, true).unwrap();
    assert_eq!(
        reply,
        Reply::SnippetsDeleted(SnippetsDeleted {
            snippets: 2,
            folders: 2
        })
    );
    assert!(rig.snippet(100).is_some());
}
