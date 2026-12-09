//! Tests of the file and tidy-up tools (#319): `snippets_export`, `snippets_import`,
//! `cleanup_plan` and `history_delete`, through the same door the sockets use (the real
//! authorizer and the headless executor), and the two steps of a deletion and an import on their
//! own. The window's side (Undo toast, the person's own Undo) is tested in `control.rs`; the
//! roots, which only the MCP process knows, in `apps/clipcraft-cli`.

use super::files::MAX_IMPORT_SNIPPETS;
use super::write_tests::{Rig, history_rig, snippet, store_with, write_grants};
use super::*;
use clipcraft_bridge::files::{
    CleanupParams, CleanupWhat, DeleteParams, ExportParams, ImportParams, MAX_GROUPS,
};
use clipcraft_bridge::protocol::ErrorCode;
use clipcraft_model::ai_tools::Grant;
use clipcraft_model::{ClipData, Folder, Snippet};
use std::time::Duration;

fn grants(scopes: &[Scope]) -> Vec<(Scope, Grant)> {
    scopes.iter().map(|s| (*s, Grant::Always)).collect()
}

/// `snippets:read` and `files`: what an export needs.
fn export_grants() -> Vec<(Scope, Grant)> {
    grants(&[Scope::SnippetsRead, Scope::Files])
}

/// `snippets:write` and `files`, and `snippets:read` too (a tool that imports reads).
fn import_grants() -> Vec<(Scope, Grant)> {
    grants(&[Scope::SnippetsRead, Scope::SnippetsWrite, Scope::Files])
}

fn delete_grants() -> Vec<(Scope, Grant)> {
    grants(&[Scope::HistoryRead, Scope::HistoryWrite])
}

fn export(folder: Option<&str>) -> Command {
    Command::SnippetsExport(ExportParams {
        folder: folder.map(str::to_string),
    })
}

/// A file as the app's own export writes it has an `id` on every folder and snippet; the tests
/// write theirs short, and this gives them the ids.
fn numbered(text: &str) -> String {
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(text) else {
        return text.to_string();
    };
    let mut next = 1u64;
    let mut fill = |list: &mut Vec<serde_json::Value>| {
        for f in list.iter_mut() {
            if let Some(o) = f.as_object_mut() {
                o.entry("id").or_insert_with(|| {
                    next += 1;
                    next.into()
                });
                if let Some(sn) = o.get_mut("snippets").and_then(|x| x.as_array_mut()) {
                    for s in sn {
                        if let Some(o) = s.as_object_mut() {
                            o.entry("id").or_insert_with(|| {
                                next += 1;
                                next.into()
                            });
                        }
                    }
                }
            }
        }
    };
    if let Some(list) = v.as_array_mut() {
        fill(list);
    } else if let Some(list) = v.get_mut("snippets").and_then(|x| x.as_array_mut()) {
        fill(list);
    }
    v.to_string()
}

fn import(name: &str, text: &str, dry_run: bool) -> Command {
    Command::SnippetsImport(ImportParams {
        name: name.into(),
        text: numbered(text),
        dry_run,
    })
}

fn delete(ids: &[u64]) -> Command {
    Command::HistoryDelete(DeleteParams { ids: ids.to_vec() })
}

fn cleanup(what: CleanupWhat, days: Option<u32>) -> Command {
    Command::CleanupPlan(CleanupParams { what, days })
}

fn who() -> Who {
    Who {
        id: "c1".into(),
        name: "Tool 1".into(),
        paired_at: 0,
    }
}

impl Rig {
    fn exported(&self, command: Command) -> clipcraft_bridge::files::Exported {
        match self.call(command).outcome {
            Ok(Reply::Exported(e)) => e,
            other => panic!("not an export: {other:?}"),
        }
    }

    fn plan(&self, command: Command) -> clipcraft_bridge::files::ImportReport {
        match self.call(command).outcome {
            Ok(Reply::ImportPlan(r)) => r,
            other => panic!("not an import report: {other:?}"),
        }
    }

    fn snippet_count(&self) -> usize {
        self.store
            .lock_or_recover()
            .folders
            .iter()
            .map(|f| f.snippets.len())
            .sum()
    }
}

/// An export file with two folders and three snippets.
fn file_text() -> String {
    serde_json::json!([
        {"id": 1, "name": "Imported A", "enabled": true, "hotkey": "Ctrl+Alt+K", "snippets": [
            {"id": 1, "title": "One", "content": "first text", "hotkey": "Ctrl+Alt+1",
             "created": 5, "uses": 9, "lang": null, "description": "d"},
            {"id": 2, "title": "Two", "content": "second text", "created": 5, "uses": 0,
             "lang": null, "description": ""},
        ]},
        {"id": 2, "name": "Imported B", "enabled": true, "snippets": [
            {"id": 3, "title": "Three", "content": "third text", "created": 5, "uses": 0,
             "lang": null, "description": ""},
        ]},
    ])
    .to_string()
}

// ---- grants

#[test]
fn each_file_and_tidy_up_tool_needs_its_own_grants() {
    let cases: [(&str, Command, &[Scope]); 4] = [
        (
            "snippets_export",
            export(None),
            &[Scope::SnippetsRead, Scope::Files],
        ),
        (
            "snippets_import",
            import("a.json", &file_text(), true),
            &[Scope::SnippetsWrite, Scope::Files],
        ),
        (
            "history_delete",
            delete(&[1]),
            &[Scope::HistoryWrite, Scope::HistoryRead],
        ),
        (
            "cleanup_plan",
            cleanup(CleanupWhat::EmptyFolders, None),
            &[Scope::SnippetsRead],
        ),
    ];
    for (name, command, needed) in cases {
        // With everything but one of the grants, it is refused; with all of them, it is not.
        for left_out in 0..needed.len() {
            let some: Vec<Scope> = needed
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != left_out)
                .map(|(_, s)| *s)
                .collect();
            let rig = Rig::new(&grants(&some));
            let e = rig.error(command.clone());
            assert_eq!(
                e.code,
                ErrorCode::Denied,
                "{name} without {:?}",
                needed[left_out]
            );
            assert!(e.message.contains(needed[left_out].id()), "{}", e.message);
        }
        let rig = Rig::new(&grants(needed));
        let e = rig.call(command.clone()).outcome.err();
        assert!(
            e.is_none_or(|e| e.code != ErrorCode::Denied || !e.message.contains("does not let")),
            "{name} with every grant"
        );
        // And the person's own control channel, with no credentials, is never a tool.
        let e = rig.call_as(None, command).outcome.unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied, "{name} with no credentials");
    }
    // The grants are the person's to give, never a default: Never is Never.
    let mut g = delete_grants();
    g[1].1 = Grant::Never;
    assert_eq!(Rig::new(&g).error(delete(&[1])).code, ErrorCode::Denied);
}

// ---- export

#[test]
fn an_export_is_clipcrafts_own_file_of_the_text_snippets_that_are_switched_on() {
    let rig = Rig::new(&export_grants());
    {
        let mut s = rig.store.lock_or_recover();
        s.folders[0].hotkey = "Ctrl+Alt+S".into();
        s.folders[0].snippets[0].hotkey = "Ctrl+Alt+1".into();
    }
    let e = rig.exported(export(None));
    // Folder 10 has three text snippets (the picture is not offered); "Off" is switched off;
    // "Mail" is empty.
    assert_eq!((e.snippets, e.folders, e.withheld), (3, 2, 0));
    // The file reads back with the app's own reader, as any export does.
    let read = clipcraft_import::snippets_file::parse_snippets(&e.json).unwrap();
    let titles: Vec<&str> = read
        .folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(|s| s.title.as_str()))
        .collect();
    assert_eq!(titles, ["Person's own", "Tool one's", "Tool two's"]);
    // No shortcut goes to a file, no picture, nothing from a folder that is off.
    assert!(!e.json.contains("Ctrl+Alt"), "{}", e.json);
    assert!(!e.json.contains("A picture") && !e.json.contains("In a folder that is off"));
    assert!(!e.json.contains("png_base64"));
    // It is a read: the store was not touched, and the log has a row with a count only.
    let row = rig.log().last().cloned().unwrap();
    assert_eq!(
        (row.tool.as_str(), row.count, row.ids.len()),
        ("snippets_export", 3, 0)
    );
}

#[test]
fn an_export_never_holds_what_the_history_tools_withhold() {
    let rig = Rig::new(&export_grants());
    let card = "4111 1111 1111 1111";
    let key = format!("{}_{}", "ghp", "abcdefghijklmnop1234");
    {
        let mut s = rig.store.lock_or_recover();
        s.add_secret("Bank login", "correct horse battery staple")
            .unwrap();
        // What is in the history, and in settings and the vault, is not in a snippets file
        // whatever the snippets say.
        s.add_text("history text that is only in the history".into());
        s.add_text("hidden history text".into());
        s.clips[0].sensitive = Some(crate::store::Sensitive::Manual);
        s.settings.excluded_apps.push(clipcraft_model::AppRef {
            name: "Bank App".into(),
            id: "com.bank.app".into(),
            path: String::new(),
        });
        s.folders[0].snippets.push(snippet(
            110,
            "A saved secret's value",
            "correct horse battery staple",
        ));
        s.folders[0].snippets.push(snippet(111, "A card", card));
        s.folders[0].snippets.push(snippet(112, "A token", &key));
        s.folders[0]
            .snippets
            .push(snippet(113, "Fine", "an ordinary snippet"));
    }
    let e = rig.exported(export(None));
    assert_eq!(e.withheld, 3);
    assert_eq!(e.snippets, 4, "the three before and the ordinary one");
    for never in [
        "correct horse battery staple",
        card,
        key.as_str(),
        "history text",
        "Bank login",
        "Bank App",
        "token_hash",
    ] {
        assert!(!e.json.contains(never), "{never} is in the file");
    }
    assert!(e.json.contains("an ordinary snippet"));
}

#[test]
fn an_export_can_be_limited_to_a_folder_and_a_wrong_folder_is_not_found() {
    let rig = Rig::new(&export_grants());
    rig.store.lock_or_recover().folders[1]
        .snippets
        .push(snippet(120, "In the sub-folder", "mail text"));
    let all = rig.exported(export(None));
    assert_eq!(all.snippets, 4);
    let sub = rig.exported(export(Some("Support/Mail")));
    assert_eq!((sub.snippets, sub.folders), (1, 1));
    assert!(!sub.json.contains("Person's own"));
    let e = rig.error(export(Some("Nowhere")));
    assert_eq!(e.code, ErrorCode::NotFound);
    // A folder that is switched off has nothing to give.
    assert_eq!(rig.exported(export(Some("Off"))).snippets, 0);
}

#[test]
fn an_export_too_large_for_a_tool_is_refused_not_cut() {
    let rig = Rig::new(&export_grants());
    {
        let mut s = rig.store.lock_or_recover();
        for n in 0..30 {
            s.folders[0]
                .snippets
                .push(snippet(200 + n, "Big", &"word ".repeat(10_000)));
        }
    }
    let e = rig.error(export(None));
    assert_eq!(e.code, ErrorCode::TooLarge, "{}", e.message);
}

// ---- import: the plan

#[test]
fn a_plan_says_what_would_be_added_and_changes_nothing_and_asks_no_one() {
    let rig = Rig::new(&import_grants());
    let before = rig.snippet_count();
    let folders = rig.store.lock_or_recover().folders.len();
    let r = rig.plan(import("snippets.json", &file_text(), true));
    assert!(!r.applied);
    assert_eq!(
        (r.in_file, r.add, r.new_folders, r.already_there),
        (3, 3, 2, 0)
    );
    assert_eq!(rig.snippet_count(), before);
    assert_eq!(rig.store.lock_or_recover().folders.len(), folders);
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    // A plan is a row, with no count of what was added.
    let row = rig.log().last().cloned().unwrap();
    assert_eq!((row.tool.as_str(), row.count), ("snippets_import", 0));
}

#[test]
fn a_file_that_cannot_be_imported_is_refused_with_nothing_asked_or_added() {
    let rig = Rig::new(&import_grants());
    let big: Vec<serde_json::Value> = (0..=MAX_IMPORT_SNIPPETS)
        .map(|n| serde_json::json!({"title": format!("S{n}"), "content": format!("c{n}"), "uses": 0}))
        .collect();
    let many = serde_json::json!([{"name": "Many", "enabled": true, "snippets": big}]).to_string();
    let hidden = serde_json::json!([{"name": "F", "enabled": true, "snippets": [
        {"title": "T", "content": "looks fine\u{202e}but is not", "uses": 0}]}])
    .to_string();
    let hidden_title = serde_json::json!([{"name": "F", "enabled": true, "snippets": [
        {"title": "T\u{200b}", "content": "c", "uses": 0}]}])
    .to_string();
    let folder_name = serde_json::json!([{"name": "F\u{1b}[31m", "enabled": true, "snippets": [
        {"title": "T", "content": "c", "uses": 0}]}])
    .to_string();
    let long_folder = serde_json::json!([{"name": "x".repeat(61), "enabled": true, "snippets": [
        {"title": "T", "content": "c", "uses": 0}]}])
    .to_string();
    let empty = serde_json::json!([{"name": "F", "enabled": true, "snippets": []}]).to_string();
    let picture = serde_json::json!([{"name": "F", "enabled": true, "snippets": [
        {"title": "T", "content": "", "image": [2, 2], "uses": 0}]}])
    .to_string();
    let before = rig.snippet_count();
    for (what, text) in [
        ("more than a tool adds at a time", many),
        ("hidden characters in a text", hidden),
        ("hidden characters in a title", hidden_title),
        ("an escape code in a folder name", folder_name),
        ("a folder name that is too long", long_folder),
        ("no snippets", empty),
        ("only a picture", picture),
        (
            "not a snippets file",
            "just some words, not a file".to_string(),
        ),
        (
            "not a snippets file either",
            r#"{"app":"other"}"#.to_string(),
        ),
    ] {
        for dry in [true, false] {
            let e = rig.error(import("f.json", &text, dry));
            assert!(
                matches!(e.code, ErrorCode::BadRequest | ErrorCode::Denied),
                "{what}: {e}"
            );
        }
    }
    assert_eq!(rig.snippet_count(), before);
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

/// Review of #319: a file with a saved secret's value adds nothing, and says so only after the
/// person's yes. A plan, or a refusal before anyone is asked, would tell a tool whether a guess
/// is a secret's value, hundreds of guesses a call with nobody seeing it.
#[test]
fn a_saved_secrets_value_is_never_added_and_is_not_told_before_the_persons_yes() {
    let rig = Rig::new(&import_grants());
    rig.store
        .lock_or_recover()
        .add_secret("Bank login", "correct horse battery staple")
        .unwrap();
    let file = |content: &str| {
        serde_json::json!([{"name": "Guesses", "enabled": true, "snippets": [
            {"title": "T", "content": content, "uses": 0}]}])
        .to_string()
    };
    // A plan reads the same for the secret's value and for any other text.
    let hit = rig.plan(import(
        "g.json",
        &file("correct horse battery staple"),
        true,
    ));
    let miss = rig.plan(import("g.json", &file("a wrong guess"), true));
    assert_eq!(hit, miss);
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    // Adding asks the person first; after their yes it is refused and nothing is added.
    let before = rig.snippet_count();
    let answers = rig.person_answers(true);
    let e = rig.error(import(
        "g.json",
        &file("correct horse battery staple"),
        false,
    ));
    assert_eq!(answers.join().unwrap(), 1, "the person was asked");
    assert_eq!(e.code, ErrorCode::Denied, "{e}");
    assert_eq!(rig.snippet_count(), before);
    assert!(
        !rig.store
            .lock_or_recover()
            .folders
            .iter()
            .any(|f| f.name == "Guesses")
    );
}

// ---- import: asking, adding, Undo

#[test]
fn adding_the_snippets_of_a_file_asks_the_person_and_marks_them_as_the_tools() {
    let rig = Rig::new(&import_grants());
    let before = rig.snippet_count();
    let answers = rig.person_answers(true);
    let r = rig.plan(import("snippets.json", &file_text(), false));
    assert_eq!(answers.join().unwrap(), 1, "the person was asked once");
    assert!(r.applied);
    assert_eq!((r.add, r.new_folders), (3, 2));
    assert_eq!(rig.snippet_count(), before + 3);
    let s = rig.store.lock_or_recover();
    let added: Vec<&Snippet> = s
        .folders
        .iter()
        .filter(|f| f.name.starts_with("Imported"))
        .flat_map(|f| f.snippets.iter())
        .collect();
    assert_eq!(added.len(), 3);
    for sn in added {
        let o = sn.origin.as_ref().expect("marked");
        assert!(o.is_ai() && o.client_id == "c1" && o.client == "Tool 1");
        // A shortcut in a file is never set by a tool.
        assert!(sn.hotkey.is_empty(), "{}", sn.hotkey);
    }
    assert!(
        s.folders
            .iter()
            .filter(|f| f.name.starts_with("Imported"))
            .all(|f| f.hotkey.is_empty())
    );
    drop(s);
    let row = rig.log().last().cloned().unwrap();
    assert_eq!(
        (row.tool.as_str(), row.count, row.refused),
        ("snippets_import", 3, false)
    );
}

#[test]
fn the_question_for_an_import_names_the_tool_the_file_and_the_counts() {
    let rig = Rig::new(&import_grants());
    let store = Arc::clone(&rig.store);
    let asked = std::thread::spawn(move || {
        for _ in 0..400 {
            let draft = store
                .lock_or_recover()
                .ai_confirm
                .first()
                .map(|(c, _)| c.draft.clone());
            if let Some(d) = draft {
                store.lock_or_recover().ai_confirm.answer_all(false);
                return Some(d);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    });
    let e = rig.error(import("my snippets.json", &file_text(), false));
    let draft = asked.join().unwrap().expect("the person was asked");
    assert_eq!(draft.kind, AskKind::Import);
    assert_eq!(draft.client, "Tool 1");
    let said: Vec<(&str, &str)> = draft
        .facts
        .iter()
        .map(|f| (f.what, f.text.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("File", "my snippets.json"),
            ("Snippets to add", "3"),
            ("New folders", "2"),
            ("Already in ClipCraft", "0"),
        ]
    );
    // No is no: nothing was added, and the row is a refusal.
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("nothing was added"), "{}", e.message);
    assert!(rig.log().last().unwrap().refused);
    assert!(
        rig.store
            .lock_or_recover()
            .folders
            .iter()
            .all(|f| !f.name.starts_with("Imported"))
    );
}

#[test]
fn no_answer_in_time_adds_nothing() {
    let rig = Rig::new(&import_grants());
    let before = rig.snippet_count();
    let e = rig.error(import("snippets.json", &file_text(), false));
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("did not answer"), "{}", e.message);
    assert_eq!(rig.snippet_count(), before);
}

#[test]
fn an_import_only_adds_and_a_second_one_of_the_same_file_adds_nothing_and_asks_no_one() {
    let rig = Rig::new(&import_grants());
    let answers = rig.person_answers(true);
    rig.plan(import("a.json", &file_text(), false));
    answers.join().unwrap();
    // What was there is as it was.
    let (title, content) = {
        let s = rig.store.lock_or_recover();
        let sn = &s.snippet(100).unwrap().1;
        (sn.title.clone(), sn.content.clone())
    };
    assert_eq!(
        (title.as_str(), content.as_str()),
        ("Person's own", "written by the person")
    );
    let count = rig.snippet_count();
    let again = rig.plan(import("a.json", &file_text(), false));
    assert!(!again.applied);
    assert_eq!(
        (again.add, again.new_folders, again.already_there),
        (0, 0, 3)
    );
    assert_eq!(rig.snippet_count(), count);
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

#[test]
fn a_snippet_in_the_file_never_replaces_one_with_the_same_title() {
    let rig = Rig::new(&import_grants());
    let text = serde_json::json!([{"name": "Support", "enabled": true, "snippets": [
        {"title": "Person's own", "content": "the file's different words", "uses": 0}]}])
    .to_string();
    let answers = rig.person_answers(true);
    let r = rig.plan(import("a.json", &text, false));
    answers.join().unwrap();
    assert_eq!(r.add, 1, "added next to it");
    let s = rig.store.lock_or_recover();
    assert_eq!(s.snippet(100).unwrap().1.content, "written by the person");
    let own = s.folders[0]
        .snippets
        .iter()
        .filter(|sn| sn.title == "Person's own")
        .count();
    assert_eq!(own, 2);
}

#[test]
fn a_backups_history_is_never_added_by_a_tool_only_counted() {
    let rig = Rig::new(&import_grants());
    let text = serde_json::json!({
        "app": "ClipCraft", "version": "0.13.0",
        "settings": {"max_history": 5},
        "snippets": [{"name": "From backup", "enabled": true, "snippets": [
            {"title": "S", "content": "snippet text", "uses": 0}]}],
        "history": [{"text": "history text one"}, {"text": "history text two"}],
        "secret_names": ["Bank login"],
    })
    .to_string();
    let clips = rig.store.lock_or_recover().clips.len();
    let max = rig.store.lock_or_recover().settings.max_history;
    let answers = rig.person_answers(true);
    let r = rig.plan(import("backup.json", &text, false));
    answers.join().unwrap();
    assert_eq!((r.add, r.history_left_out), (1, 2));
    let s = rig.store.lock_or_recover();
    assert_eq!(s.clips.len(), clips, "no history was added");
    assert_eq!(s.settings.max_history, max, "no setting was taken");
    assert!(
        s.clips
            .iter()
            .all(|c| !matches!(&c.data, ClipData::Text(t) if t.contains("history text")))
    );
}

#[test]
fn pictures_in_a_file_are_left_out_and_counted() {
    let rig = Rig::new(&import_grants());
    let text = serde_json::json!([{"name": "Mixed", "enabled": true, "snippets": [
        {"title": "Text", "content": "words", "uses": 0},
        {"title": "Pic", "content": "", "image": [2, 2], "uses": 0}]}])
    .to_string();
    let answers = rig.person_answers(true);
    let r = rig.plan(import("a.json", &text, false));
    answers.join().unwrap();
    assert_eq!((r.in_file, r.add, r.unusable), (1, 1, 1));
    let s = rig.store.lock_or_recover();
    assert!(
        s.folders
            .iter()
            .filter(|f| f.name == "Mixed")
            .flat_map(|f| f.snippets.iter())
            .all(|sn| sn.image.is_none())
    );
}

#[test]
fn an_import_is_not_made_without_the_persons_yes_whatever_the_caller_says() {
    let rig = Rig::new(&import_grants());
    let before = rig.snippet_count();
    let p = ImportParams {
        name: "a.json".into(),
        text: file_text(),
        dry_run: false,
    };
    let e = apply_import(&rig.store, &who(), &p, false).err().unwrap();
    assert_eq!(e.code, ErrorCode::Denied);
    assert_eq!(rig.snippet_count(), before);
    // And with the yes it is: this is the window's step.
    let (reply, change) = apply_import(&rig.store, &who(), &p, true).unwrap();
    assert!(matches!(reply, Reply::ImportPlan(r) if r.applied && r.add == 3));
    assert!(change.is_some_and(|c| c.is_import()));
    // A plan asks nothing and never changes anything, asked or not.
    let plan = ImportParams { dry_run: true, ..p };
    let count = rig.snippet_count();
    let (reply, change) = apply_import(&rig.store, &who(), &plan, true).unwrap();
    assert!(matches!(reply, Reply::ImportPlan(r) if !r.applied));
    assert!(change.is_none());
    assert_eq!(rig.snippet_count(), count);
}

#[test]
fn undo_takes_the_imported_snippets_and_the_folders_made_for_them_out_again() {
    let rig = Rig::new(&import_grants());
    // The file also has a folder that is there already: the snippet goes in, the folder stays.
    let text = serde_json::json!([
        {"name": "Support", "enabled": true, "snippets": [
            {"title": "Into an old folder", "content": "old folder text", "uses": 0}]},
        {"name": "Brand new", "enabled": true, "snippets": [
            {"title": "Into a new one", "content": "new folder text", "uses": 0}]},
    ])
    .to_string();
    let named = |s: &Store| s.folders.iter().filter(|f| !f.loose).count();
    let folders = named(&rig.store.lock_or_recover());
    let snippets = rig.snippet_count();
    let p = ImportParams {
        name: "a.json".into(),
        text: numbered(&text),
        dry_run: false,
    };
    let (_, change) = apply_import(&rig.store, &who(), &p, true).unwrap();
    {
        let s = rig.store.lock_or_recover();
        assert_eq!(
            (named(&s), rig.snippet_count_locked(&s)),
            (folders + 1, snippets + 2)
        );
    }
    let mut s = rig.store.lock_or_recover();
    assert!(s.undo_ai_change(change.unwrap()));
    assert_eq!(named(&s), folders);
    assert_eq!(
        s.folders.iter().map(|f| f.snippets.len()).sum::<usize>(),
        snippets
    );
    assert!(s.folders.iter().all(|f| f.name != "Brand new"));
    // The person's own snippets are as they were.
    assert_eq!(s.snippet(100).unwrap().1.content, "written by the person");
}

impl Rig {
    fn snippet_count_locked(&self, s: &Store) -> usize {
        s.folders.iter().map(|f| f.snippets.len()).sum()
    }
}

#[test]
fn undo_leaves_what_the_person_put_in_a_new_folder_in_the_meantime() {
    let rig = Rig::new(&import_grants());
    let text = serde_json::json!([{"name": "Brand new", "enabled": true, "snippets": [
        {"title": "Imported", "content": "imported text", "uses": 0}]}])
    .to_string();
    let p = ImportParams {
        name: "a.json".into(),
        text: numbered(&text),
        dry_run: false,
    };
    let (_, change) = apply_import(&rig.store, &who(), &p, true).unwrap();
    let mut s = rig.store.lock_or_recover();
    let fid = s.folders.iter().find(|f| f.name == "Brand new").unwrap().id;
    let mine = s.new_id();
    s.folders
        .iter_mut()
        .find(|f| f.id == fid)
        .unwrap()
        .snippets
        .push(snippet(mine, "The person's, added since", "mine"));
    assert!(s.undo_ai_change(change.unwrap()));
    assert!(
        s.snippet(mine).is_some(),
        "what the person added stays, and so does its folder"
    );
}

#[test]
fn a_safety_backup_is_written_first_and_when_it_cannot_be_nothing_is_added() {
    let dir = crate::store::tests::test_dir("ai-import-backup");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(std::collections::HashMap::new());
    let before = s.folders.iter().map(|f| f.snippets.len()).sum::<usize>();
    let store = Arc::new(Mutex::new(s));
    let p = ImportParams {
        name: "a.json".into(),
        text: file_text(),
        dry_run: false,
    };
    // A backup folder that is a file: nowhere to write.
    let blocked = dir.join("not-a-folder");
    std::fs::write(&blocked, b"x").unwrap();
    store.lock_or_recover().settings.backup_folder = blocked.display().to_string();
    let e = apply_import(&store, &who(), &p, true).err().unwrap();
    assert_eq!(e.code, ErrorCode::Failed, "{}", e.message);
    assert!(e.message.contains("safety backup"), "{}", e.message);
    let count = |s: &Mutex<Store>| {
        s.lock_or_recover()
            .folders
            .iter()
            .map(|f| f.snippets.len())
            .sum::<usize>()
    };
    assert_eq!(count(&store), before, "nothing was added");
    // With a place for it: the backup is there before the snippets.
    store.lock_or_recover().settings.backup_folder = String::new();
    apply_import(&store, &who(), &p, true).unwrap();
    assert_eq!(count(&store), before + 3);
    let made: Vec<String> = std::fs::read_dir(dir.join("backups"))
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect();
    assert!(
        made.iter()
            .any(|n| n.starts_with("clipcraft-before-ai-import")),
        "{made:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_import_waits_while_a_practice_tour_runs() {
    let rig = Rig::new(&import_grants());
    rig.store.lock_or_recover().ai_confirm.held = true;
    let e = rig.error(import("a.json", &file_text(), true));
    assert_eq!(e.code, ErrorCode::Busy);
    let e = rig.error(import("a.json", &file_text(), false));
    assert_eq!(e.code, ErrorCode::Busy);
}

// ---- cleanup_plan

#[test]
fn cleanup_plan_finds_copies_and_says_which_to_keep_and_changes_nothing() {
    let rig = Rig::new(&grants(&[Scope::SnippetsRead]));
    {
        let mut s = rig.store.lock_or_recover();
        let mut a = snippet(300, "Greeting", "Hello there");
        a.created = 100;
        a.uses = 1;
        let mut b = snippet(301, "Greeting copy", "Hello there\n");
        b.created = 50;
        b.uses = 7;
        let mut c = snippet(302, "Greeting again", "  Hello there");
        c.created = 10;
        s.folders[1].snippets = vec![snippet(310, "Unrelated", "other")];
        s.folders[0].snippets.extend([a, b, c]);
        s.dirty = false;
    }
    let version = rig.store.lock_or_recover().version;
    let r = match rig
        .call(cleanup(CleanupWhat::DuplicateSnippets, None))
        .outcome
    {
        Ok(Reply::Cleanup(r)) => r,
        other => panic!("{other:?}"),
    };
    // The tool's two snippets in Support share their text too: that is a group of its own.
    assert_eq!(r.total, 2);
    let g = r.groups.iter().find(|g| g.keep == Some(301)).unwrap();
    assert_eq!(g.entries.len(), 3);
    assert_eq!(g.keep, Some(301), "the one used most");
    // It names ids, titles and folders; it holds no text.
    let wire = serde_json::to_string(&r).unwrap();
    assert!(!wire.contains("Hello there"), "{wire}");
    // And it changes nothing.
    let s = rig.store.lock_or_recover();
    assert_eq!(s.version, version);
    assert!(!s.dirty);
    drop(s);
    let row = rig.log().last().cloned().unwrap();
    assert_eq!((row.tool.as_str(), row.count), ("cleanup_plan", 2));
}

#[test]
fn cleanup_plan_finds_empty_folders_and_snippets_nobody_uses() {
    let rig = Rig::new(&grants(&[Scope::SnippetsRead]));
    let now = now_secs();
    {
        let mut s = rig.store.lock_or_recover();
        s.folders.push(Folder {
            id: 40,
            name: "Nothing here".into(),
            enabled: true,
            ..Folder::default()
        });
        s.folders.push(Folder {
            id: 41,
            name: "Switched off and empty".into(),
            enabled: false,
            ..Folder::default()
        });
        let mut old = snippet(320, "Old and unused", "old words");
        old.created = now - 200 * 86_400;
        let mut recent = snippet(321, "New and unused", "new words");
        recent.created = now - 3 * 86_400;
        let mut used = snippet(322, "Old but used", "used words");
        used.created = now - 400 * 86_400;
        used.uses = 4;
        let mut keyed = snippet(323, "Old with a shortcut", "keyed words");
        keyed.created = now - 400 * 86_400;
        keyed.hotkey = "Ctrl+Alt+K".into();
        let undated = snippet(324, "No date", "undated words");
        s.folders[0]
            .snippets
            .extend([old, recent, used, keyed, undated]);
    }
    let report = |what, days| match rig.call(cleanup(what, days)).outcome {
        Ok(Reply::Cleanup(r)) => r,
        other => panic!("{other:?}"),
    };
    let empty = report(CleanupWhat::EmptyFolders, None);
    let names: Vec<&str> = empty
        .groups
        .iter()
        .flat_map(|g| g.entries.iter().map(|e| e.title.as_str()))
        .collect();
    // "Mail" (20) is empty; "Nothing here" is; the folder that is off is not offered.
    assert_eq!(names, ["Mail", "Nothing here"]);
    let unused = report(CleanupWhat::UnusedSnippets, None);
    let ids: Vec<u64> = unused
        .groups
        .iter()
        .flat_map(|g| g.entries.iter().map(|e| e.id))
        .collect();
    // Only the old one that nothing uses: the others are too new, used, on a shortcut or
    // undated, and the person's own with no date have no age.
    assert_eq!(ids, [320]);
    let week = report(CleanupWhat::UnusedSnippets, Some(1));
    let ids: Vec<u64> = week
        .groups
        .iter()
        .flat_map(|g| g.entries.iter().map(|e| e.id))
        .collect();
    assert!(ids.contains(&320) && ids.contains(&321));
    assert!(!ids.contains(&322) && !ids.contains(&323) && !ids.contains(&324));
    assert!(week.groups[0].entries[0].age_days >= 200 || week.groups[0].entries[0].id != 320);
}

#[test]
fn cleanup_plan_lists_a_bounded_number_of_groups_and_says_how_many_there_are() {
    let rig = Rig::new(&grants(&[Scope::SnippetsRead]));
    {
        let mut s = rig.store.lock_or_recover();
        for n in 0..(MAX_GROUPS as u64 + 20) {
            s.folders.push(Folder {
                id: 1_000 + n,
                name: format!("Empty {n}"),
                enabled: true,
                ..Folder::default()
            });
        }
    }
    let r = match rig.call(cleanup(CleanupWhat::EmptyFolders, None)).outcome {
        Ok(Reply::Cleanup(r)) => r,
        other => panic!("{other:?}"),
    };
    assert_eq!(r.groups.len(), MAX_GROUPS);
    assert_eq!(r.total, MAX_GROUPS as u64 + 21);
}

#[test]
fn cleanup_plan_has_no_way_to_delete_and_the_module_deletes_nothing_but_history() {
    // The plan only proposes: the code that makes it never calls a function that removes a
    // snippet or a folder (a test reads the source, as the history module's does).
    let source = include_str!("files.rs");
    let from = source.find("fn report(").unwrap();
    let to = source.find("/// `cleanup_plan`: a report").unwrap();
    let plan = &source[from..to];
    for call in [
        "remove_snippet",
        "remove_tree",
        "take_snippet",
        "take_clip",
        ".remove(",
        ".retain(",
        "lock_or_recover",
        "&mut Store",
    ] {
        assert!(!plan.contains(call), "the cleanup plan calls {call}");
    }
}

// ---- history_delete

fn ids_of(draft: &Draft) -> usize {
    draft.facts.len()
}

#[test]
fn only_items_the_tool_could_read_can_be_named_for_deletion_and_each_refusal_reads_the_same() {
    let (rig, ids) = history_rig(&delete_grants());
    let [shown, hidden, temporary, secret_text, card, picture] = ids;
    let withheld = [hidden, temporary, secret_text, card, picture, 99_999];
    let mut answers = Vec::new();
    for id in withheld {
        let e = prepare_delete(&rig.store, &who(), &DeleteParams { ids: vec![id] }).unwrap_err();
        answers.push((e.code, e.message));
    }
    assert!(answers.iter().all(|a| *a == answers[0]), "{answers:?}");
    assert_eq!(answers[0].0, ErrorCode::NotFound);
    // Mixed in with one that may be: only that one is in the question and in the ids.
    let (draft, approved) = prepare_delete(
        &rig.store,
        &who(),
        &DeleteParams {
            ids: vec![hidden, shown, shown, secret_text, card],
        },
    )
    .unwrap();
    assert_eq!(approved, [shown], "each once, and only what may be shared");
    assert_eq!(ids_of(&draft), 1);
    let said = format!("{draft:?}");
    for never in [
        "hidden by the sensitivity",
        "a saved secret's value",
        "4111",
        "expires soon",
    ] {
        assert!(!said.contains(never), "{never} is in the question");
    }
    assert!(
        said.contains("fn main()"),
        "the item it asks about is shown"
    );
    assert_eq!(draft.kind, AskKind::Delete);
}

#[test]
fn a_copy_from_an_app_in_exclude_apps_and_one_matching_ignore_text_are_not_deletable() {
    let (rig, _) = history_rig(&delete_grants());
    let (excluded, ignored) = {
        let mut s = rig.store.lock_or_recover();
        s.settings.excluded_apps.push(clipcraft_model::AppRef {
            name: "Bank App".into(),
            id: "com.bank.app".into(),
            path: String::new(),
        });
        s.settings.add_dont_save_pattern(r"\bACME-\d+");
        s.add_text("copied from the bank".into());
        let excluded = s.clips[0].id;
        s.clips[0].source = Some(clipcraft_model::AppRef {
            name: "Bank App".into(),
            id: "com.bank.app".into(),
            path: String::new(),
        });
        s.add_text("ticket ACME-4411 is private".into());
        (excluded, s.clips[0].id)
    };
    for id in [excluded, ignored] {
        let e = prepare_delete(&rig.store, &who(), &DeleteParams { ids: vec![id] }).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
    }
}

#[test]
fn nothing_is_deleted_without_the_persons_yes() {
    let (rig, ids) = history_rig(&delete_grants());
    let before = rig.store.lock_or_recover().clips.len();
    let e = apply_delete(&rig.store, &DeleteParams { ids: vec![ids[0]] }, false)
        .err()
        .unwrap();
    assert_eq!(e.code, ErrorCode::Denied);
    assert_eq!(rig.store.lock_or_recover().clips.len(), before);
}

#[test]
fn a_deletion_hands_the_items_back_so_undo_restores_them_where_they_were() {
    let (rig, ids) = history_rig(&delete_grants());
    let shown = ids[0];
    let (before_len, at) = {
        let s = rig.store.lock_or_recover();
        (
            s.clips.len(),
            s.clips.iter().position(|c| c.id == shown).unwrap(),
        )
    };
    let taken = apply_delete(&rig.store, &DeleteParams { ids: vec![shown] }, true).unwrap();
    assert_eq!(taken.len(), 1);
    {
        let s = rig.store.lock_or_recover();
        assert_eq!(s.clips.len(), before_len - 1);
        assert!(s.clips.iter().all(|c| c.id != shown));
    }
    let mut s = rig.store.lock_or_recover();
    assert_eq!(s.restore_clips(taken), 1);
    assert_eq!(s.clips.len(), before_len);
    assert_eq!(s.clips.iter().position(|c| c.id == shown), Some(at));
}

#[test]
fn only_what_the_person_saw_is_deleted_and_what_stopped_being_shareable_is_left() {
    let (rig, ids) = history_rig(&delete_grants());
    let shown = ids[0];
    let (extra_a, extra_b) = {
        let mut s = rig.store.lock_or_recover();
        s.add_text("another one the tool may read".into());
        let a = s.clips[0].id;
        s.add_text("and one more".into());
        (a, s.clips[0].id)
    };
    let (_, approved) = prepare_delete(
        &rig.store,
        &who(),
        &DeleteParams {
            ids: vec![shown, extra_a],
        },
    )
    .unwrap();
    assert_eq!(approved, [shown, extra_a]);
    // Between the question and the answer one of them became private.
    rig.store
        .lock_or_recover()
        .clips
        .iter_mut()
        .find(|c| c.id == extra_a)
        .unwrap()
        .sensitive = Some(crate::store::Sensitive::Manual);
    // The window deletes the list it was given, and never one that was not on it.
    let taken = apply_delete(&rig.store, &DeleteParams { ids: approved }, true).unwrap();
    assert_eq!(taken.len(), 1, "the one that is private now was left alone");
    let s = rig.store.lock_or_recover();
    assert!(s.clips.iter().any(|c| c.id == extra_a));
    assert!(s.clips.iter().any(|c| c.id == extra_b));
    assert!(s.clips.iter().all(|c| c.id != shown));
}

#[test]
fn a_run_with_no_window_deletes_nothing_because_it_could_not_offer_undo() {
    let (rig, ids) = history_rig(&delete_grants());
    let before = rig.store.lock_or_recover().clips.len();
    let e = rig.error(delete(&[ids[0]]));
    assert_eq!(e.code, ErrorCode::Unsupported, "{}", e.message);
    assert_eq!(rig.store.lock_or_recover().clips.len(), before);
}

#[test]
fn deleting_waits_while_a_practice_tour_runs() {
    let (rig, ids) = history_rig(&delete_grants());
    rig.store.lock_or_recover().ai_confirm.held = true;
    let p = DeleteParams { ids: vec![ids[0]] };
    assert_eq!(
        prepare_delete(&rig.store, &who(), &p).unwrap_err().code,
        ErrorCode::Busy
    );
    assert_eq!(
        apply_delete(&rig.store, &p, true).err().unwrap().code,
        ErrorCode::Busy
    );
}

#[test]
fn the_log_of_the_file_tools_holds_counts_and_never_a_path_a_text_or_an_id_that_was_named() {
    let rig = Rig::new(&import_grants());
    let answers = rig.person_answers(true);
    rig.plan(import("secret-plans.json", &file_text(), false));
    answers.join().unwrap();
    rig.plan(import("secret-plans.json", &file_text(), true));
    rig.call(export(Some("Support")));
    rig.call(cleanup(CleanupWhat::EmptyFolders, None));
    let wire = serde_json::to_string(&rig.log()).unwrap();
    for never in [
        "secret-plans",
        "first text",
        "second text",
        "Imported A",
        "Support",
    ] {
        assert!(!wire.contains(never), "{never} is in the log: {wire}");
    }
    let log = rig.log();
    let tools: Vec<&str> = log.iter().map(|e| e.tool.as_str()).collect();
    assert!(tools.contains(&"snippets_import") && tools.contains(&"snippets_export"));
    // A deletion that names ids that may not be shared leaves no id in the log either.
    let (rig, ids) = history_rig(&delete_grants());
    let _ = rig.call(delete(&[ids[1], ids[3]]));
    assert!(rig.log().iter().all(|e| e.ids.is_empty()));
}

#[test]
fn the_scope_names_of_the_two_sides_agree_for_the_new_scopes() {
    use clipcraft_bridge::protocol::Scope as Wire;
    for w in Wire::ALL {
        assert_eq!(model_scope(w).id(), w.name());
    }
    assert_eq!(Wire::ALL.len(), Scope::ALL.len());
    let _ = store_with(&write_grants());
}

/// A file that is not a snippets file is refused without a word of what is in it: the JSON
/// parser quotes values (`invalid type: string "…"`), and the file may be one the person picked
/// in the Open window, which the tool never saw (adversarial review of 0.14.0). The line is told.
#[test]
fn a_file_that_cannot_be_read_is_refused_without_quoting_it() {
    let rig = Rig::new(&import_grants());
    for text in [
        r#"[{"name": "Folder", "snippets": "private-words-7731"}]"#,
        "{\n\"snippets\": [{\"name\": 42, \"snippets\": [{\"title\": \"private-words-7731\", \"content\": 9}]}]}",
        "[\"private-words-7731\" oops",
    ] {
        let e = rig.error(import("f.json", text, true));
        assert_eq!(e.code, ErrorCode::BadRequest, "{e:?}");
        assert!(!e.message.contains("private-words"), "{}", e.message);
        assert!(!e.message.contains('"'), "{}", e.message);
    }
    let e = rig.error(import("f.json", "{\n\n\"snippets\": [1,]}", true));
    assert!(e.message.contains("line 3"), "{}", e.message);
}

/// Re-check of the 0.14.0 fixes: `snippets_import` is held to the same strike count as the
/// snippet writes. A file holding a saved secret's value is always put to the person ("allow
/// this tool's changes for a while" never answers for it, so trust cannot automate guessing);
/// each import refused for it after their yes is one strike; at `SECRET_GUESSES` the tool's
/// imports (and snippet writes) stop for the run, with one generic sentence, and the window is
/// told once.
#[test]
fn imports_holding_a_secrets_value_always_ask_and_count_toward_the_stop() {
    let rig = Rig::new(&import_grants());
    let now = crate::store::now_secs();
    {
        let mut s = rig.store.lock_or_recover();
        s.add_secret("Door PIN", "4521").unwrap();
        s.ai_confirm.wait = std::time::Duration::from_secs(20);
        s.ai_confirm.trust("c1", now);
    }
    let file = |content: &str| {
        numbered(
            &serde_json::json!([{"name": "Guesses", "enabled": true, "snippets": [
                {"title": "T", "content": content, "uses": 0}]}])
            .to_string(),
        )
    };
    let params = |content: &str| ImportParams {
        name: "g.json".into(),
        text: file(content),
        dry_run: false,
    };
    // Trusted: a harmless file goes through with no question; one with the secret's value asks.
    let (_, draft) = super::files::prepare_import(&rig.store, &who(), &params("plain")).unwrap();
    let draft = draft.expect("adds");
    assert!(!draft.always_ask);
    assert!(
        writes::ask_window(&rig.store, draft, || {})
            .unwrap()
            .trusted
    );
    let (_, draft) = super::files::prepare_import(&rig.store, &who(), &params("4521")).unwrap();
    let draft = draft.expect("adds");
    assert!(draft.always_ask);
    let st = Arc::clone(&rig.store);
    let asked =
        std::thread::spawn(move || writes::ask_window(&st, draft, || {}).map(|a| a.trusted));
    let mut waiting = 0;
    for _ in 0..400 {
        waiting = rig.store.lock_or_recover().ai_confirm.waiting_for_tests();
        if waiting > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        waiting, 1,
        "trust answered for a file with a secret's value"
    );
    rig.store.lock_or_recover().ai_confirm.answer_all(false);
    assert!(asked.join().unwrap().is_err());
    rig.store.lock_or_recover().ai_confirm.wait = std::time::Duration::from_millis(300);
    // Three imports refused after the person's yes: then no more, whatever the file holds.
    for n in 0..writes::SECRET_GUESSES {
        let answers = rig.person_answers(true);
        let e = rig.error(import("g.json", &file("4521"), false));
        assert_eq!(answers.join().unwrap(), 1, "asked, round {n}");
        assert!(e.message.contains("value of a secret"), "{e:?}");
    }
    let e = rig.error(import("g.json", &file("hello there"), false));
    assert!(e.message.contains("not taking snippet changes"), "{e:?}");
    assert!(
        rig.store.lock_or_recover().ai_confirm.first().is_none(),
        "nobody asked"
    );
    let told = rig.store.lock_or_recover().ai_confirm.take_stopped();
    assert_eq!(told.len(), 1);
    // A plan is still only a plan.
    rig.plan(import("g.json", &file("hello there"), true));
}
