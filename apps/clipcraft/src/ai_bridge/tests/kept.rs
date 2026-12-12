//! Folders kept away from AI tools (#360, docs/specs/sensitive-text-rules.md section 5): over MCP
//! such a folder does not exist, its name included, and no answer depends on it (the no-oracle
//! rule, section 8).
//!
//! Every test builds two worlds that differ in one thing: world A has folders the person keeps
//! away from AI tools, world B does not have them at all. The same command goes to both and the
//! two answers, and the visible data afterwards, must be the same. That is the whole claim: a
//! tool cannot tell a folder kept away from a folder that is not there.

use super::super::*;
use super::write::{Rig, folder, history_rig, snippet};
use clipcraft_bridge::files::{CleanupParams, CleanupWhat, ExportParams, ImportParams};
use clipcraft_bridge::protocol::Response;
use clipcraft_bridge::write::{SnippetCreate, SnippetDelete, SnippetFromHistory, SnippetUpdate};
use clipcraft_model::ai_tools::Grant;
use clipcraft_model::{Folder, Snippet};

const CPF: &str = "123.456.789-09";

fn all_grants() -> Vec<(Scope, Grant)> {
    [
        Scope::Control,
        Scope::SnippetsRead,
        Scope::SnippetsWrite,
        Scope::HistoryRead,
        Scope::Files,
    ]
    .into_iter()
    .map(|s| (s, Grant::Always))
    .collect()
}

fn kept(mut f: Folder) -> Folder {
    f.share_with_ai = false;
    f
}

/// The folders A has and B has not: "Personal" (kept; its sub-folder "Kids" is kept through it),
/// "Cousins" (kept on its own, inside the shared "Support"), an empty kept folder, and a kept
/// sub-folder of a shared folder that has nothing else in it.
fn kept_folders() -> Vec<Folder> {
    vec![
        kept(folder(
            500,
            "Personal",
            None,
            vec![
                snippet(501, "CPF", CPF),
                // The same text as a shared snippet: a copy for the clean-up plan, if it counted.
                snippet(502, "Thanks, again", "Thank you!"),
            ],
        )),
        folder(
            510,
            "Kids",
            Some(500),
            vec![snippet(511, "Birthday", "12/03/2015")],
        ),
        kept(folder(
            520,
            "Cousins",
            Some(10),
            vec![snippet(521, "Aunt's phone", "+55 11 91234-5678")],
        )),
        kept(folder(530, "Empty and kept", None, vec![])),
        kept(folder(41, "Kept child", Some(40), vec![])),
    ]
}

/// A rig on a store with the 0.14 test folders. `with_kept`: world A.
fn world(with_kept: bool) -> (Rig, [u64; 6]) {
    let (rig, ids) = history_rig(&all_grants());
    {
        let mut s = rig.store.lock_or_recover();
        // A shared folder that is empty, and in A has a kept sub-folder.
        s.folders
            .push(folder(40, "Only a kept child", None, vec![]));
        // A shared snippet whose text a kept snippet repeats.
        s.folders[0]
            .snippets
            .push(snippet(105, "Thanks", "Thank you!"));
        if with_kept {
            let mut list = kept_folders();
            // The kept folder comes first: "the first folder that is on" must skip it.
            let mut rest = std::mem::take(&mut s.folders);
            list.append(&mut rest);
            s.folders = list;
            assert!(crate::folder_tree::kept_from_ai(&s.folders, 510));
        }
    }
    (rig, ids)
}

fn worlds() -> (Rig, Rig, [u64; 6]) {
    let (a, ids) = world(true);
    let (b, _) = world(false);
    (a, b, ids)
}

/// What the person's folders hold that a tool may know about: the same in A and B after any
/// command, or a tool could tell the worlds apart through a later call.
fn visible_state(rig: &Rig) -> String {
    let s = rig.store.lock_or_recover();
    let mut out = format!("next_id={}\n", s.next_id);
    for f in crate::folder_tree::shared_with_ai(&s.folders) {
        out += &format!("{} {:?} {:?} {}\n", f.id, f.name, f.parent, f.enabled);
        for sn in &f.snippets {
            out += &format!(
                "  {} {:?} {:?} {}\n",
                sn.id,
                sn.title,
                sn.content,
                sn.made_by_ai()
            );
        }
    }
    out
}

/// What A holds that B does not, which must still be exactly as it was.
fn kept_state(rig: &Rig) -> String {
    let s = rig.store.lock_or_recover();
    // Sorted: a folder made beside them moves them in the flat list, which changes nothing.
    let mut lines: Vec<String> = s
        .folders
        .iter()
        .filter(|f| crate::folder_tree::kept_from_ai(&s.folders, f.id))
        .map(|f| format!("{} {:?} {:?} {:?}\n", f.id, f.name, f.parent, f.snippets))
        .collect();
    lines.sort();
    lines.concat()
}

/// Send `command` to both worlds; the answers and the visible data after must be the same. The
/// kept folders themselves must not change.
fn same(command: Command) -> Response {
    let (a, b, _) = worlds();
    same_in(&a, &b, command)
}

fn same_in(a: &Rig, b: &Rig, command: Command) -> Response {
    let kept_before = kept_state(a);
    let ra = a.call(command.clone());
    let rb = b.call(command.clone());
    assert_eq!(
        format!("{:?}", ra.outcome),
        format!("{:?}", rb.outcome),
        "{command:?}"
    );
    assert_eq!(visible_state(a), visible_state(b), "{command:?}");
    assert_eq!(
        kept_state(a),
        kept_before,
        "{command:?} changed a kept folder"
    );
    ra
}

fn list(query: Option<&str>, folder: Option<&str>, limit: u32, cursor: Option<&str>) -> Command {
    Command::SnippetsList(ListParams {
        folder: folder.map(str::to_string),
        query: query.map(str::to_string),
        limit,
        cursor: cursor.map(str::to_string),
    })
}

fn create(folder: Option<&str>) -> Command {
    Command::SnippetCreate(SnippetCreate {
        title: "New".into(),
        content: "new text".into(),
        folder: folder.map(str::to_string),
        description: None,
        lang: None,
    })
}

fn update(id: u64, folder: Option<&str>, title: Option<&str>) -> Command {
    Command::SnippetUpdate(SnippetUpdate {
        id,
        title: title.map(str::to_string),
        content: None,
        description: None,
        lang: None,
        folder: folder.map(str::to_string),
    })
}

/// The worlds really differ for the person, so the tests below are not comparing nothing.
#[test]
fn the_two_worlds_differ_only_in_what_is_kept() {
    let (a, b, _) = worlds();
    let (sa, sb) = (a.store.lock_or_recover(), b.store.lock_or_recover());
    assert!(sa.folders.len() > sb.folders.len());
    for id in [500, 510, 520, 530, 41] {
        assert!(crate::folder_tree::kept_from_ai(&sa.folders, id), "{id}");
    }
    for id in [10, 20, 30, 40] {
        assert!(!crate::folder_tree::kept_from_ai(&sa.folders, id), "{id}");
    }
    // The person still has it all.
    assert!(sa.snippet(501).is_some() && sa.snippet(511).is_some() && sa.snippet(521).is_some());
    drop((sa, sb));
    assert_eq!(visible_state(&a), visible_state(&b));
}

#[test]
fn snippets_list_shows_nothing_of_a_kept_folder_and_counts_none_of_it() {
    for (query, folder) in [
        (None, None),
        // A query that matches only the kept text, title or folder name finds nothing, as in B.
        (Some("123.456"), None),
        (Some("Birthday"), None),
        (Some("Aunt"), None),
        (Some("Personal"), None),
        // A folder asked for by name, path or id is not found, as a missing folder is.
        (None, Some("Personal")),
        (None, Some("personal")),
        (None, Some("500")),
        (None, Some("Personal/Kids")),
        (None, Some("Personal › Kids")),
        (None, Some("510")),
        (None, Some("Support/Cousins")),
        (None, Some("520")),
        (None, Some("Empty and kept")),
        // The parent of a kept sub-folder does not include it.
        (None, Some("Support")),
        (None, Some("10")),
        (Some("phone"), Some("Support")),
    ] {
        let r = same(list(query, folder, 50, None));
        if let Ok(Reply::Snippets(p)) = &r.outcome {
            let all = format!("{p:?}");
            for text in [CPF, "Birthday", "Aunt", "Personal", "Kids", "Cousins"] {
                assert!(!all.contains(text), "{text} in {all}");
            }
        }
    }
    // The pages and the cursor are the same too.
    same(list(None, None, 1, None));
    same(list(None, None, 1, Some("s1")));
    same(list(None, None, 2, Some("s2")));
}

#[test]
fn snippet_get_and_snippet_render_answer_not_found_for_a_kept_snippet_as_for_none() {
    for id in [501, 502, 511, 521, 531, 999_999] {
        let r = same(Command::SnippetGet { id });
        assert_eq!(r.outcome.unwrap_err().code, ErrorCode::NotFound, "{id}");
        let r = same(Command::SnippetRender {
            id,
            answers: Answers::new(),
        });
        assert_eq!(r.outcome.unwrap_err().code, ErrorCode::NotFound, "{id}");
    }
    // A shared snippet beside them still works, and so does the shared one with the same text.
    assert!(matches!(
        same(Command::SnippetGet { id: 105 }).outcome,
        Ok(Reply::Snippet(_))
    ));
}

#[test]
fn creating_in_a_kept_folder_is_answered_as_if_the_folder_were_not_there() {
    for folder in [
        None,
        Some("Personal"),
        Some("personal"),
        Some("500"),
        Some("Personal/Kids"),
        Some("510"),
        Some("Support/Cousins"),
        Some("520"),
        Some("Empty and kept"),
        Some("Only a kept child/Kept child"),
        Some("41"),
    ] {
        let (a, b, _) = worlds();
        let r = same_in(&a, &b, create(folder));
        assert!(r.outcome.is_ok(), "{folder:?}: {:?}", r.outcome);
        // What was made went to a folder the tool may know of, never into a kept one.
        let s = a.store.lock_or_recover();
        let (home, _) = s
            .folders
            .iter()
            .flat_map(|f| f.snippets.iter().map(move |sn| (f, sn)))
            .find(|(_, sn)| sn.title == "New")
            .unwrap();
        assert!(
            !crate::folder_tree::kept_from_ai(&s.folders, home.id),
            "{folder:?}"
        );
    }
}

#[test]
fn moving_a_snippet_into_a_kept_folder_is_answered_as_for_a_folder_that_is_not_there() {
    for folder in [
        "Personal",
        "500",
        "Personal/Kids",
        "510",
        "Support/Cousins",
        "520",
        "Empty and kept",
    ] {
        // 101 is the tool's own snippet: no question for a change of its folder.
        let (a, b, _) = worlds();
        let r = same_in(&a, &b, update(101, Some(folder), None));
        assert!(r.outcome.is_ok(), "{folder}: {r:?}");
        let s = a.store.lock_or_recover();
        let (f, _) = s.snippet(101).unwrap();
        assert!(
            !crate::folder_tree::kept_from_ai(&s.folders, f.id),
            "{folder}"
        );
    }
}

#[test]
fn changing_a_snippet_that_is_in_a_kept_folder_is_not_found() {
    for id in [501, 511, 521] {
        for cmd in [
            update(id, None, Some("Renamed")),
            update(id, Some("Support"), None),
        ] {
            let r = same(cmd);
            assert_eq!(r.outcome.unwrap_err().code, ErrorCode::NotFound, "{id}");
        }
    }
}

#[test]
fn a_snippet_from_the_history_is_answered_the_same_for_a_kept_folder_as_for_none() {
    for folder in [
        "Personal",
        "500",
        "Personal/Kids",
        "Support/Cousins",
        "Empty and kept",
    ] {
        let (a, ids) = world(true);
        let (b, _) = world(false);
        let cmd = Command::SnippetFromHistory(SnippetFromHistory {
            clip_id: ids[0],
            folder: Some(folder.into()),
            title: Some("Hello".into()),
        });
        let r = same_in(&a, &b, cmd);
        assert!(r.outcome.is_ok(), "{folder}: {:?}", r.outcome);
    }
}

#[test]
fn snippets_export_leaves_a_kept_folder_out_entirely() {
    for folder in [
        None,
        Some("Personal"),
        Some("500"),
        Some("Personal/Kids"),
        Some("Support"),
        Some("Support/Cousins"),
    ] {
        let r = same(Command::SnippetsExport(ExportParams {
            folder: folder.map(str::to_string),
        }));
        if let Ok(Reply::Exported(e)) = &r.outcome {
            for text in [
                CPF,
                "Birthday",
                "Aunt",
                "Personal",
                "Kids",
                "Cousins",
                "share_with_ai",
            ] {
                assert!(!e.json.contains(text), "{text} in {}", e.json);
            }
        }
    }
}

fn file(folders: serde_json::Value) -> String {
    folders.to_string()
}

fn import(text: String, dry_run: bool) -> Command {
    Command::SnippetsImport(ImportParams {
        name: "file.json".into(),
        text,
        dry_run,
    })
}

#[test]
fn an_import_plan_and_an_import_ignore_the_kept_folders() {
    // The file brings a folder with the name of a kept one holding the kept text (a copy that
    // a plan must not call "already there"), a sub-folder of a kept folder, a folder with the
    // mark set, and something new.
    let text = file(serde_json::json!([
        {"id": 1, "name": "Personal", "enabled": true, "snippets": [
            {"id": 2, "title": "CPF", "content": CPF, "created": 5, "uses": 0, "lang": null, "description": ""},
            {"id": 3, "title": "New one", "content": "something new", "created": 5, "uses": 0, "lang": null, "description": ""}
        ]},
        {"id": 4, "name": "Kids", "parent": 1, "enabled": true, "snippets": [
            {"id": 5, "title": "Birthday", "content": "12/03/2015", "created": 5, "uses": 0, "lang": null, "description": ""}
        ]},
        {"id": 6, "name": "Support", "enabled": true, "snippets": [
            {"id": 7, "title": "Aunt's phone", "content": "+55 11 91234-5678", "created": 5, "uses": 0, "lang": null, "description": ""}
        ]},
        {"id": 8, "name": "Marked in the file", "enabled": true, "share_with_ai": false, "snippets": [
            {"id": 9, "title": "Own", "content": "own text", "created": 5, "uses": 0, "lang": null, "description": ""}
        ]},
    ]));
    // The plan says the same in both worlds, and changes nothing.
    let (a, b, _) = worlds();
    let before = visible_state(&a);
    let plan = same_in(&a, &b, import(text.clone(), true));
    assert!(matches!(plan.outcome, Ok(Reply::ImportPlan(_))));
    assert_eq!(visible_state(&a), before);

    // The same file, imported with the person's yes, ends the same too.
    let (ha, hb) = (a.person_answers(true), b.person_answers(true));
    let ra = a.call(import(text.clone(), false));
    let rb = b.call(import(text, false));
    assert_eq!(ha.join().unwrap(), hb.join().unwrap());
    assert_eq!(format!("{:?}", ra.outcome), format!("{:?}", rb.outcome));
    assert!(ra.outcome.is_ok(), "{:?}", ra.outcome);
    assert_eq!(visible_state(&a), visible_state(&b));
    // Nothing went into a kept folder; what the file marked is a folder the tool may see.
    assert_eq!(kept_state(&a), kept_state(&world(true).0));
    let s = a.store.lock_or_recover();
    let own = s
        .folders
        .iter()
        .find(|f| f.name == "Marked in the file")
        .unwrap();
    assert!(own.share_with_ai);
}

#[test]
fn cleanup_plans_ignore_the_kept_folders() {
    for what in [
        CleanupWhat::DuplicateSnippets,
        CleanupWhat::EmptyFolders,
        CleanupWhat::UnusedSnippets,
    ] {
        let (a, b, _) = worlds();
        // Everything is old and unused, so the plan names a lot.
        for rig in [&a, &b] {
            for f in &mut rig.store.lock_or_recover().folders {
                for sn in &mut f.snippets {
                    sn.created = 1;
                }
            }
        }
        let r = same_in(
            &a,
            &b,
            Command::CleanupPlan(CleanupParams {
                what,
                days: Some(30),
            }),
        );
        let all = format!("{:?}", r.outcome);
        for text in [
            "CPF",
            "Birthday",
            "Aunt",
            "Personal",
            "Kids",
            "Cousins",
            "Empty and kept",
            "Kept child",
        ] {
            assert!(!all.contains(text), "{what:?}: {text} in {all}");
        }
        // The plan is not empty, or this would prove nothing.
        if let Ok(Reply::Cleanup(c)) = &r.outcome {
            assert!(c.total > 0, "{what:?}");
        }
    }
}

#[test]
fn status_counts_leave_the_kept_snippets_out_and_say_only_how_many_folders() {
    let (a, b, _) = worlds();
    let (Ok(Reply::Status(sa)), Ok(Reply::Status(sb))) = (
        a.call(Command::Status).outcome,
        b.call(Command::Status).outcome,
    ) else {
        panic!("status")
    };
    assert_eq!(sa.snippets, sb.snippets);
    assert_eq!((sa.items, sa.pinned), (sb.items, sb.pinned));
    // Five folders: Personal and its sub-folder, Cousins, the empty one and the kept child.
    assert_eq!((sa.kept_folders, sb.kept_folders), (5, 0));
}

#[test]
fn what_a_tool_made_in_a_folder_that_is_kept_since_does_not_count_against_its_limit() {
    let (a, b, _) = worlds();
    let now = now_secs();
    // The tool's recent snippets are all in a kept folder in A, in a shared one in nowhere in B:
    // the limit must not tell them apart, so in A they are not counted (they are not there).
    let mut made: Vec<Snippet> = (0..writes::MAX_NEW)
        .map(|n| Snippet {
            origin: Some(clipcraft_model::Origin::ai("Tool 1", "c1", now)),
            ..snippet(9_000 + n as u64, "made", "made by the tool")
        })
        .collect();
    a.store.lock_or_recover().folders[0]
        .snippets
        .append(&mut made);
    let ra = a.call(create(None));
    let rb = b.call(create(None));
    assert!(ra.outcome.is_ok() && rb.outcome.is_ok(), "{:?}", ra.outcome);
}

#[test]
fn kept_folders_do_not_count_toward_the_limit_on_folders() {
    let (a, b, _) = worlds();
    let extra = |rig: &Rig, kept_ones: bool| {
        let mut s = rig.store.lock_or_recover();
        let shown = crate::folder_tree::shared_with_ai(&s.folders).count();
        for n in 0..(writes::MAX_FOLDERS - shown) {
            let f = folder(2_000 + n as u64, &format!("Filler {n}"), None, vec![]);
            s.folders.push(f);
        }
        if kept_ones {
            for n in 0..50u64 {
                s.folders.push(kept(folder(
                    3_000 + n,
                    &format!("Hidden {n}"),
                    None,
                    vec![],
                )));
            }
        }
    };
    extra(&a, true);
    extra(&b, false);
    // Both are at the limit for a tool: a new folder is refused with the same words.
    let (ra, rb) = (
        a.call(create(Some("A new one"))),
        b.call(create(Some("A new one"))),
    );
    assert_eq!(format!("{:?}", ra.outcome), format!("{:?}", rb.outcome));
    assert!(ra.outcome.is_err());
}

#[test]
fn a_folder_a_tool_makes_carries_its_origin_and_a_duplicate_of_a_kept_name_is_noticed_once() {
    let (a, b, _) = worlds();
    // The tool's answer is the same as in the world without the kept folder (checked by
    // `same_in`); only the person's data differs: the new folder says who made it.
    same_in(&a, &b, create(Some("Personal")));
    let named = |rig: &Rig| {
        crate::folder_tree::tool_folders_named_like_kept(&rig.store.lock_or_recover().folders)
    };
    let found = named(&a);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(named(&b).is_empty());
    {
        let s = a.store.lock_or_recover();
        let f = s.folders.iter().find(|f| f.id == found[0]).unwrap();
        assert!(f.made_by_ai() && f.share_with_ai && f.name == "Personal");
        assert_eq!(f.origin.as_ref().unwrap().client_id, "c1");
    }
    // Another write into the same folder is still one notice, not two.
    same_in(&a, &b, create(Some("Personal")));
    assert_eq!(named(&a), found);
    // A path that makes folders of its own marks each, and a folder the person made does not.
    same_in(&a, &b, create(Some("Brand new/Inner")));
    let s = a.store.lock_or_recover();
    for name in ["Brand new", "Inner"] {
        assert!(
            s.folders
                .iter()
                .find(|f| f.name == name)
                .unwrap()
                .made_by_ai()
        );
    }
    assert!(!s.folders.iter().find(|f| f.id == 10).unwrap().made_by_ai());
}

#[test]
fn a_move_and_an_import_that_make_folders_mark_them() {
    let (a, b, _) = worlds();
    same_in(&a, &b, update(101, Some("Personal"), None));
    let text = file(serde_json::json!([
        {"id": 1, "name": "Imported fresh", "enabled": true, "origin": {"kind": "ai", "client": "x", "client_id": "c9", "at": 1},
         "snippets": [{"id": 2, "title": "T", "content": "imported text", "created": 5, "uses": 0, "lang": null, "description": ""}]},
    ]));
    let (ha, hb) = (a.person_answers(true), b.person_answers(true));
    a.call(import(text.clone(), false));
    b.call(import(text, false));
    let _ = (ha.join(), hb.join());
    assert_eq!(visible_state(&a), visible_state(&b));
    let s = a.store.lock_or_recover();
    for name in ["Personal", "Imported fresh"] {
        let made: Vec<_> = s
            .folders
            .iter()
            .filter(|f| f.name == name && f.made_by_ai())
            .collect();
        assert_eq!(made.len(), 1, "{name}");
        // The mark is the tool's that did it (c1), not the one the file carried.
        assert_eq!(made[0].origin.as_ref().unwrap().client_id, "c1", "{name}");
    }
}

#[test]
fn clipcraft_cli_status_counts_every_snippet_and_only_a_tools_status_leaves_the_kept_out() {
    let (a, b, _) = worlds();
    let count = |r: Response| match r.outcome {
        Ok(Reply::Status(s)) => (s.snippets, s.kept_folders),
        other => panic!("{other:?}"),
    };
    // The person's own command: no token.
    let own = count(a.call_as(None, Command::Status));
    let tool = count(a.call(Command::Status));
    let plain = count(b.call(Command::Status));
    let all: u64 = a
        .store
        .lock_or_recover()
        .folders
        .iter()
        .map(|f| f.snippets.len() as u64)
        .sum();
    assert_eq!(own.0, all);
    assert!(tool.0 < own.0);
    assert_eq!(tool.0, plain.0);
}

/// A kept folder takes no part in what makes a path ambiguous (#363): a kept folder that is named
/// like a shared one, like a shared folder's id, or with a "/" in its name changes no answer.
#[test]
fn a_kept_folder_never_makes_a_path_ambiguous() {
    let (a, b, _) = worlds();
    {
        let mut s = a.store.lock_or_recover();
        s.folders.push(kept(folder(600, "Support", None, vec![])));
        s.folders.push(kept(folder(601, "10", None, vec![])));
        s.folders.push(kept(folder(602, "Ops/Prod", None, vec![])));
    }
    for spec in ["Support", "support", "10", "Ops/Prod", "Support/Mail"] {
        same_in(&a, &b, list(None, Some(spec), 20, None));
        same_in(&a, &b, create(Some(spec)));
        same_in(&a, &b, update(101, Some(spec), None));
    }
}

/// Delete in the notice about a tool folder named like a kept one takes back only what tools put
/// there, as the AI Undo does: the folder goes when nothing of the person's is in it; a snippet
/// the person added, or a tool's snippet they edited, stays with its folder; a folder the person
/// made, and the kept folder itself, are never touched.
#[test]
fn deleting_a_tool_folder_takes_back_only_what_tools_put_there() {
    let (a, b, _) = worlds();
    same_in(&a, &b, create(Some("Personal")));
    same_in(&a, &b, create(Some("Second/Inner")));
    let kept_before = kept_state(&a);
    let mut s = a.store.lock_or_recover();
    let tool_folder = |s: &Store, name: &str| {
        s.folders
            .iter()
            .find(|f| f.name == name && f.made_by_ai())
            .map(|f| f.id)
    };
    // Only the tool's snippet in it: the folder goes, the kept "Personal" stays as it was.
    let personal = tool_folder(&s, "Personal").unwrap();
    let (gone, change) = s.take_back_tool_folder(personal);
    assert!(gone);
    assert!(tool_folder(&s, "Personal").is_none());
    assert!(s.folders.iter().any(|f| f.id == 500));
    // It can be undone (#368): the folder and its snippet come back, as they were.
    let before = s.folders.len();
    assert!(s.undo_ai_change(change.expect("an Undo is offered")));
    assert_eq!(s.folders.len(), before + 1);
    assert!(tool_folder(&s, "Personal").is_some_and(|id| {
        s.folders
            .iter()
            .find(|f| f.id == id)
            .is_some_and(|f| f.snippets.len() == 1)
    }));
    let personal = tool_folder(&s, "Personal").unwrap();
    assert!(s.take_back_tool_folder(personal).0);

    // The person added a snippet of their own in the sub-folder: it stays, so do its folders,
    // and only the tool's snippet goes.
    let second = tool_folder(&s, "Second").unwrap();
    let inner = tool_folder(&s, "Inner").unwrap();
    let mine = s.new_id();
    let at = s.folders.iter().position(|f| f.id == inner).unwrap();
    s.folders[at]
        .snippets
        .push(snippet(mine, "Mine", "my own text"));
    let edited = s.new_id();
    let mut origin = clipcraft_model::Origin::ai("Tool 1", "c1", 5);
    origin.edited = true;
    s.folders[at].snippets.push(Snippet {
        origin: Some(origin),
        ..snippet(edited, "Edited", "the tool's, edited by the person")
    });
    assert!(!s.take_back_tool_folder(second).0);
    assert!(s.snippet(mine).is_some() && s.snippet(edited).is_some());
    assert!(
        s.folders
            .iter()
            .flat_map(|f| f.snippets.iter())
            .all(|sn| sn.title != "New")
    );
    assert!(s.folders.iter().any(|f| f.id == second));

    // A folder the person made is never taken: nothing changes.
    let n = s.folders.len();
    assert!(s.take_back_tool_folder(10).1.is_none());
    assert_eq!(s.folders.len(), n);
    assert!(
        s.folders
            .iter()
            .find(|f| f.id == 10)
            .is_some_and(|f| !f.snippets.is_empty())
    );
    drop(s);
    assert_eq!(kept_state(&a), kept_before);
}

// ---- snippet_delete (#362)

/// The worlds without the picture in Support, so a deletion of Support can take all of it. A
/// headless rig refuses deletions, so the two steps the window takes are called directly.
fn delete_worlds() -> (Rig, Rig) {
    let (a, b, _) = worlds();
    for rig in [&a, &b] {
        let mut s = rig.store.lock_or_recover();
        for f in &mut s.folders {
            f.snippets.retain(|sn| sn.image.is_none());
        }
    }
    (a, b)
}

fn deleter() -> writes::Who {
    writes::Who {
        id: "c1".into(),
        name: "Tool 1".into(),
        paired_at: 1_000,
    }
}

/// What A held that B never had, by id, whatever the folders are now marked.
fn kept_content(rig: &Rig) -> String {
    let s = rig.store.lock_or_recover();
    s.folders
        .iter()
        .filter(|f| [500, 510, 520, 530, 41].contains(&f.id))
        .map(|f| format!("{f:?}\n"))
        .collect()
}

fn tool_status(rig: &Rig) -> (u64, u64) {
    match rig.call(Command::Status).outcome {
        Ok(Reply::Status(s)) => (s.snippets, s.kept_folders),
        other => panic!("{other:?}"),
    }
}

/// The person's yes to `p` in both worlds: the same answer to the tool (or the same refusal
/// before anyone is asked), the same data for it afterwards, the same `status` as before, and
/// what A keeps away untouched. A's change, for Undo.
fn delete_same(a: &Rig, b: &Rig, p: &SnippetDelete) -> Option<AiChange> {
    let (kept_before, status_a, status_b) = (kept_content(a), tool_status(a), tool_status(b));
    let run = |rig: &Rig| {
        deletes::prepare(&rig.store, &deleter(), p)
            .and_then(|(_, approved)| deletes::apply(&rig.store, &deleter(), &approved, true))
    };
    let (ra, rb) = (run(a), run(b));
    assert_eq!(
        format!("{:?}", ra.as_ref().map(|r| &r.0)),
        format!("{:?}", rb.as_ref().map(|r| &r.0)),
        "{p:?}"
    );
    assert_eq!(visible_state(a), visible_state(b), "{p:?}");
    assert_eq!(kept_content(a), kept_before, "{p:?} changed a kept folder");
    // The tool's `status` moved the same way in both (its kept count not at all).
    let (after_a, after_b) = (tool_status(a), tool_status(b));
    assert_eq!(status_a.1, after_a.1, "{p:?}");
    assert_eq!(status_b.1, after_b.1, "{p:?}");
    assert_eq!(status_a.0 - after_a.0, status_b.0 - after_b.0, "{p:?}");
    ra.ok().map(|r| r.1)
}

fn by_ids(ids: &[u64]) -> SnippetDelete {
    SnippetDelete {
        ids: ids.to_vec(),
        folder: None,
    }
}

fn by_folder(spec: &str) -> SnippetDelete {
    SnippetDelete {
        ids: Vec::new(),
        folder: Some(spec.into()),
    }
}

#[test]
fn deleting_a_kept_folder_or_a_kept_snippet_is_answered_as_for_none() {
    for spec in [
        "Personal",
        "500",
        "Personal/Kids",
        "510",
        "Support/Cousins",
        "520",
        "Empty and kept",
        "530",
        "Only a kept child/Kept child",
        "41",
    ] {
        let (a, b) = delete_worlds();
        assert!(delete_same(&a, &b, &by_folder(spec)).is_none(), "{spec}");
    }
    let (a, b) = delete_worlds();
    assert!(delete_same(&a, &b, &by_ids(&[501, 511, 521])).is_none());
    // With a snippet it may see, only that one goes.
    let (a, b) = delete_worlds();
    assert!(delete_same(&a, &b, &by_ids(&[501, 100, 521])).is_some());
    assert!(a.snippet(100).is_none() && a.snippet(501).is_some() && a.snippet(521).is_some());
}

/// A folder with a kept sub-folder: for the tool it goes as it would without the sub-folder
/// (the same reply, counts included, and the folder no longer there for a list, a path or a
/// count). For the person it stays, with the kept sub-folder, kept away itself; Undo brings
/// everything back as it was, the folder shared again.
#[test]
fn a_folder_around_a_kept_sub_folder_goes_for_the_tool_and_stays_for_the_person() {
    for spec in ["Support", "10", "Only a kept child", "40"] {
        let (a, b) = delete_worlds();
        // In the order the store keeps (a parent before its sub-folders), as Undo leaves it.
        crate::folder_tree::repair(&mut a.store.lock_or_recover().folders);
        let before = serde_json::to_string(&a.store.lock_or_recover().folders).unwrap();
        let change = delete_same(&a, &b, &by_folder(spec)).expect(spec);
        let support = matches!(spec, "Support" | "10");
        let root = if support { 10 } else { 40 };
        {
            let s = a.store.lock_or_recover();
            let f = s.folders.iter().find(|f| f.id == root).expect("it stays");
            assert!(!f.share_with_ai, "{spec}: kept away now");
            assert!(f.snippets.is_empty(), "{spec}: what the tool saw went");
            assert_eq!(s.folders.iter().all(|f| f.id != 20), support, "Mail");
        }
        // A later call cannot tell either: the path is not there in both.
        let mut later = vec![by_folder(spec)];
        if support {
            later.push(by_folder("Support/Mail"));
        }
        for p in later {
            assert!(delete_same(&a, &b, &p).is_none(), "{spec}");
        }
        assert!(a.store.lock_or_recover().undo_ai_change(change));
        assert_eq!(
            serde_json::to_string(&a.store.lock_or_recover().folders).unwrap(),
            before,
            "{spec}: Undo puts it all back"
        );
    }
}

/// The person's question says the folder stays and why; it is theirs, so it may.
#[test]
fn the_person_is_told_that_a_folder_with_a_kept_sub_folder_stays() {
    let (a, _) = delete_worlds();
    let (draft, _) = deletes::prepare(&a.store, &deleter(), &by_folder("Support")).unwrap();
    let said: String = draft.facts.iter().map(|f| f.text.clone() + "\n").collect();
    assert!(said.contains("It stays"), "{said}");
    assert!(!said.contains("Cousins"), "{said}");
    assert_eq!(draft.deletes, Some((4, 1)), "Mail goes, Support stays");
}

// ------------------------------------------------------------------ a guess through the history

fn find_in_history(q: &str) -> Command {
    Command::HistorySearch(clipcraft_bridge::history::HistorySearch {
        query: Some(q.into()),
        mode: Some(clipcraft_bridge::history::HistoryMode::Exact),
        since: None,
        until: None,
        source_app: None,
        pinned: None,
        limit: 20,
        cursor: None,
    })
}

/// One item as a search shows it, without what differs between two rigs anyway (ids, times):
/// characters, pinned, pin title, preview.
type Shown = (u64, bool, Option<String>, String);

/// What a search shows: the total and the items.
fn found(r: &Response) -> (u64, Vec<Shown>) {
    match &r.outcome {
        Ok(Reply::HistoryPage(p)) => (
            p.total,
            p.items
                .iter()
                .map(|i| (i.chars, i.pinned, i.pin_title.clone(), i.preview.clone()))
                .collect(),
        ),
        other => panic!("{other:?}"),
    }
}

fn copy_guess(text: &str, keep: clipcraft_bridge::clipboard::KeepCopy) -> Command {
    Command::ClipboardCopy(clipcraft_bridge::clipboard::ClipboardCopy {
        text: Some(text.into()),
        clip_id: None,
        keep: Some(keep),
    })
}

/// A tool must not confirm a guess at a kept snippet's text by copying the guess and searching
/// the history (adversarial review of 0.14.0): world A has a kept folder holding the text and the
/// person's own history item with it; world B has neither. Whatever the tool copies, and however
/// it keeps it, the history answers the same in both: the person's item never comes into view.
#[test]
fn a_tools_copy_of_a_kept_text_never_brings_the_persons_item_into_view() {
    use clipcraft_bridge::clipboard::KeepCopy;
    const GUESS: &str = "gate code 4521 then ring twice";
    let mut grants = all_grants();
    grants.push((Scope::ClipboardWrite, Grant::Always));
    grants.push((Scope::HistoryWrite, Grant::Always));
    let (a, _) = history_rig(&grants);
    let (b, _) = history_rig(&grants);
    let person_item = {
        let mut s = a.store.lock_or_recover();
        s.folders.push(kept(folder(
            900,
            "Home",
            None,
            vec![snippet(901, "Gate", GUESS)],
        )));
        assert!(s.add_text(GUESS.to_string()));
        s.clips[0].id
    };
    let search = || {
        let (ra, rb) = (
            a.call(find_in_history("gate code")),
            b.call(find_in_history("gate code")),
        );
        assert_eq!(found(&ra), found(&rb));
        found(&ra).0
    };
    assert_eq!(search(), 0);
    // Copied and kept nowhere: still nothing in either world.
    let (ra, rb) = (
        a.call(copy_guess(GUESS, KeepCopy::None)),
        b.call(copy_guess(GUESS, KeepCopy::None)),
    );
    assert_eq!(format!("{:?}", ra.outcome), format!("{:?}", rb.outcome));
    assert_eq!(search(), 0, "the person's item came into view");
    // Copied and kept in the history: the tool's own item, the same in both worlds.
    let (ra, rb) = (
        a.call(copy_guess(GUESS, KeepCopy::History)),
        b.call(copy_guess(GUESS, KeepCopy::History)),
    );
    assert_eq!(format!("{:?}", ra.outcome), format!("{:?}", rb.outcome));
    assert_eq!(search(), 1);
    // The person's own item is still there for them, and still withheld from the tool.
    {
        let s = a.store.lock_or_recover();
        assert!(s.clips.iter().any(|c| c.id == person_item));
        assert!(history::shareable(&s, person_item).is_none());
    }
    let e = a.call(Command::HistoryGet {
        id: person_item,
        max_chars: 100,
    });
    assert!(e.outcome.is_err(), "{:?}", e.outcome);
    // A pin title a tool gives the person's item is the tool's own text: the item answers as it
    // did before, whether or not a kept snippet holds that title.
    let other = {
        let mut sa = a.store.lock_or_recover();
        let mut sb = b.store.lock_or_recover();
        assert!(sa.add_text("parking level 3".into()) && sb.add_text("parking level 3".into()));
        (sa.clips[0].id, sb.clips[0].id)
    };
    let pin = |id: u64| {
        Command::HistoryPin(clipcraft_bridge::clipboard::HistoryPin {
            id,
            pinned: true,
            title: Some(GUESS.into()),
        })
    };
    let (ra, rb) = (a.call(pin(other.0)), b.call(pin(other.1)));
    assert_eq!(
        format!("{:?}", ra.outcome).replace(&other.0.to_string(), "ID"),
        format!("{:?}", rb.outcome).replace(&other.1.to_string(), "ID")
    );
    let (fa, fb) = (
        found(&a.call(find_in_history("parking"))),
        found(&b.call(find_in_history("parking"))),
    );
    assert_eq!(fa, fb);
    assert_eq!(fa.0, 1);
}

/// The two worlds of the guess tests: A has a kept folder holding `text` and the person's own
/// history item with it, B has neither.
fn guess_worlds(text: &str) -> (Rig, Rig, u64) {
    let mut grants = all_grants();
    grants.push((Scope::ClipboardWrite, Grant::Always));
    let (a, _) = history_rig(&grants);
    let (b, _) = history_rig(&grants);
    let person_item = {
        let mut s = a.store.lock_or_recover();
        s.folders.push(kept(folder(
            900,
            "Home",
            None,
            vec![snippet(901, "Gate", text)],
        )));
        assert!(s.add_text(text.to_string()));
        s.clips[0].id
    };
    (a, b, person_item)
}

fn same_copy(a: &Rig, b: &Rig, text: &str, keep: clipcraft_bridge::clipboard::KeepCopy) {
    let (ra, rb) = (
        a.call(copy_guess(text, keep)),
        b.call(copy_guess(text, keep)),
    );
    assert_eq!(format!("{:?}", ra.outcome), format!("{:?}", rb.outcome));
}

fn same_search(a: &Rig, b: &Rig, q: &str) -> u64 {
    let (fa, fb) = (
        found(&a.call(find_in_history(q))),
        found(&b.call(find_in_history(q))),
    );
    assert_eq!(fa, fb, "the two worlds answer differently");
    fa.0
}

/// A temporary copy first, then a copy kept in the history (re-check of the 0.14.0 fixes): in
/// world B the temporary copy makes a hidden item; in world A it must not be swallowed by the
/// person's item. A tool's copy lands only on an item that tool made, so both worlds end with
/// the same tool item, hidden in both.
#[test]
fn a_temporary_copy_then_a_kept_copy_answers_the_same_in_both_worlds() {
    use clipcraft_bridge::clipboard::KeepCopy;
    const GUESS: &str = "gate code 4521 then ring twice";
    let (a, b, person_item) = guess_worlds(GUESS);
    same_copy(&a, &b, GUESS, KeepCopy::Temporary);
    same_copy(&a, &b, GUESS, KeepCopy::History);
    same_search(&a, &b, "gate code");
    // The person's own item was not touched by either copy.
    let s = a.store.lock_or_recover();
    let c = s.clips.iter().find(|c| c.id == person_item).unwrap();
    assert!(c.sensitive.is_none() && c.expires_at.is_none() && c.copies <= 1);
}

/// With "sort by last used" the person's item can move ahead of the tool's own item; a second
/// copy of the tool's must still land on the tool's item, as in the world with no such item, and
/// not make another one.
#[test]
fn a_second_copy_lands_on_the_tools_own_item_under_sort_by_last_used() {
    use clipcraft_bridge::clipboard::KeepCopy;
    const GUESS: &str = "gate code 4521 then ring twice";
    let (a, b, person_item) = guess_worlds(GUESS);
    for rig in [&a, &b] {
        rig.store.lock_or_recover().settings.sort_by = clipcraft_model::SortBy::LastUsed;
    }
    same_copy(&a, &b, GUESS, KeepCopy::History);
    assert_eq!(same_search(&a, &b, "gate code"), 1);
    a.store.lock_or_recover().mark_used(person_item);
    assert_eq!(
        a.store.lock_or_recover().clips[0].id,
        person_item,
        "the person's item is first now"
    );
    same_copy(&a, &b, GUESS, KeepCopy::History);
    assert_eq!(same_search(&a, &b, "gate code"), 1);
    same_copy(&a, &b, GUESS, KeepCopy::Temporary);
    assert_eq!(same_search(&a, &b, "gate code"), 1);
}

/// `{clipboard}` after a tool's own copy (re-check of the 0.14.0 fixes): the text is the tool's,
/// so a render fills it in both worlds, whatever the copy kept and however the history is set
/// (duplicates kept or not, moved to the top or not, sorted by last use). Before, world A (the
/// person's item and a kept snippet with that text) filled it and world B did not.
#[test]
fn clipboard_holding_the_tools_own_text_renders_the_same_in_both_worlds() {
    use clipcraft_bridge::clipboard::KeepCopy;
    const GUESS: &str = "gate code 4521 then ring twice";
    for keep in [KeepCopy::None, KeepCopy::Temporary, KeepCopy::History] {
        for setting in 0..4u8 {
            let (a, b, _) = guess_worlds(GUESS);
            for rig in [&a, &b] {
                let mut s = rig.store.lock_or_recover();
                s.folders.push(folder(
                    950,
                    "Shared",
                    None,
                    vec![snippet(951, "Clip", "Clip: {clipboard}")],
                ));
                match setting {
                    1 => s.settings.save_duplicates = false,
                    2 => s.settings.replace_duplicate = false,
                    3 => s.settings.sort_by = clipcraft_model::SortBy::LastUsed,
                    _ => {}
                }
            }
            same_copy(&a, &b, GUESS, keep);
            let render = |rig: &Rig| {
                format!(
                    "{:?}",
                    super::super::render(
                        &rig.store,
                        951,
                        &Default::default(),
                        Clip::On(Some(GUESS))
                    )
                )
            };
            let (ra, rb) = (render(&a), render(&b));
            assert_eq!(ra, rb, "{keep:?}, setting {setting}");
            assert!(ra.contains("Clip: gate code"), "{ra}");
        }
    }
}

/// A snippet pasted from a kept folder leaves a history item (#373) that a tool must not be able
/// to tell from a world with no such snippet: not in a search, not counted, not by its id, not
/// after the folder is kept later, not after the snippet is deleted (the item is plain text
/// then). The control: the same paste from a shared folder is in the history for a tool.
#[test]
fn an_item_pasted_from_a_kept_snippet_is_not_there_for_a_tool() {
    const FILLED: &str = "gate code 4521 then ring twice";
    let (a, b, _) = guess_worlds("a different kept text");
    // World A: the person pasted the kept snippet "Gate" with the answer 4521.
    let item = {
        let mut s = a.store.lock_or_recover();
        s.folders.push(kept(folder(
            910,
            "Kept",
            None,
            vec![snippet(
                911,
                "Gate code",
                "gate code {ask:Code} then ring twice",
            )],
        )));
        assert!(s.record_snippet_paste(911, FILLED.to_string()));
        s.clips[0].id
    };
    let ask_both = |q: &str| {
        let (fa, fb) = (
            found(&a.call(find_in_history(q))),
            found(&b.call(find_in_history(q))),
        );
        assert_eq!(fa, fb, "{q}");
        fa.0
    };
    // The search, in every spelling of what it holds; and the item by its id.
    for q in ["gate code", "4521", "ring twice", "Gate", "Kept"] {
        assert_eq!(ask_both(q), 0, "{q}");
    }
    let get = |rig: &Rig, id| rig.call(Command::HistoryGet { id, max_chars: 100 });
    let (ga, gb) = (get(&a, item), get(&b, 999_999));
    assert_eq!(
        format!("{:?}", ga.outcome),
        format!("{:?}", gb.outcome),
        "an item that is not offered is one that does not exist"
    );
    // The snippet is deleted: plain text for the person, still not there for a tool.
    a.store.lock_or_recover().remove_snippet(911);
    assert_eq!(ask_both("4521"), 0);
    assert!(a.store.lock_or_recover().clips.iter().any(|c| c.id == item));
    // A copy of that text by a tool does not bring the person's item into view either.
    assert_eq!(ask_both("gate code"), 0);
    // The control: a snippet in a shared folder is an item for a tool, as a copy would be.
    {
        let mut s = a.store.lock_or_recover();
        s.folders.push(folder(
            920,
            "Shared",
            None,
            vec![snippet(921, "Parking", "parking level {ask:N}")],
        ));
        assert!(s.record_snippet_paste(921, "parking level 3".to_string()));
    }
    let r = found(&a.call(find_in_history("parking")));
    assert_eq!(r.0, 1);
    // The folder becomes kept after the paste: the item follows it at once...
    {
        let mut s = a.store.lock_or_recover();
        s.folders.last_mut().unwrap().share_with_ai = false;
        s.touch();
    }
    assert_eq!(found(&a.call(find_in_history("parking"))).0, 0);
    // ... and it stays kept when the snippet is deleted.
    a.store.lock_or_recover().remove_snippet(921);
    assert_eq!(found(&a.call(find_in_history("parking"))).0, 0);
}

/// Re-check of #373: the kept mark of a pasted snippet's item follows the snippet when it moves
/// into a kept folder and is deleted at once (no other change between), and a tool that guesses
/// the filled-in text and copies it into the history sees its own item only, as in a world with
/// no such snippet. World A: the person pasted a snippet that then went into a kept folder and
/// was deleted; world B: none of that. The control: a snippet moved out of a kept folder, then
/// deleted, leaves an item a tool may see, as a copy of that text would be.
#[test]
fn a_pasted_snippet_moved_into_a_kept_folder_and_deleted_stays_out_of_view() {
    use clipcraft_bridge::clipboard::KeepCopy;
    const FILLED: &str = "door code 7788 at the back";
    let (a, b, _) = guess_worlds("an unrelated kept text");
    let item = {
        let mut s = a.store.lock_or_recover();
        s.folders.push(folder(
            930,
            "Shared",
            None,
            vec![snippet(931, "Door", "door code {ask:Code} at the back")],
        ));
        s.folders.push(kept(folder(940, "Private", None, vec![])));
        assert!(s.record_snippet_paste(931, FILLED.to_string()));
        assert!(!s.clips[0].snippet.unwrap().kept());
        // Moved into the kept folder and deleted, with no `touch` between the two.
        let from = s.folders.iter_mut().find(|f| f.id == 930).unwrap();
        let sn = from.snippets.remove(0);
        s.folders
            .iter_mut()
            .find(|f| f.id == 940)
            .unwrap()
            .snippets
            .push(sn);
        s.remove_snippet(931);
        s.clips[0].id
    };
    assert!(a.store.lock_or_recover().clips[0].snippet.unwrap().kept());
    for q in ["door code", "7788", "back"] {
        assert_eq!(same_search(&a, &b, q), 0, "{q}");
    }
    let (ga, gb) = (
        a.call(Command::HistoryGet {
            id: item,
            max_chars: 100,
        }),
        b.call(Command::HistoryGet {
            id: 999_999,
            max_chars: 100,
        }),
    );
    assert_eq!(format!("{:?}", ga.outcome), format!("{:?}", gb.outcome));
    // A tool's guess, copied and kept nowhere, then into the history: its own item only.
    same_copy(&a, &b, FILLED, KeepCopy::None);
    assert_eq!(same_search(&a, &b, "door code"), 0);
    same_copy(&a, &b, FILLED, KeepCopy::History);
    assert_eq!(same_search(&a, &b, "door code"), 1);
    assert!(
        history::shareable(&a.store.lock_or_recover(), item).is_none(),
        "the person's item is still kept"
    );

    // The control: out of a kept folder, then deleted, the item is shared like a copy.
    let other = {
        let mut s = a.store.lock_or_recover();
        s.folders
            .iter_mut()
            .find(|f| f.id == 940)
            .unwrap()
            .snippets
            .push(snippet(941, "Locker", "locker {ask:N}"));
        assert!(s.record_snippet_paste(941, "locker 12".to_string()));
        assert!(s.clips[0].snippet.unwrap().kept());
        let from = s.folders.iter_mut().find(|f| f.id == 940).unwrap();
        let sn = from.snippets.remove(0);
        s.folders
            .iter_mut()
            .find(|f| f.id == 930)
            .unwrap()
            .snippets
            .push(sn);
        s.remove_snippet(941);
        s.clips[0].id
    };
    let s = a.store.lock_or_recover();
    assert!(!s.clips[0].snippet.unwrap().kept());
    assert_eq!(
        history::shareable(&s, other).map(|t| t.0),
        Some("locker 12")
    );
}

/// #380: `snippets_create` follows the rule of `snippet_create` for a folder kept away from AI
/// tools: naming one (by path, by id, or a path under one) is answered exactly as for a folder
/// that is not there, the question and the answer included, and the kept folders do not change.
#[test]
fn a_batch_into_a_kept_folder_is_answered_as_if_the_folder_were_not_there() {
    use clipcraft_bridge::write::SnippetsCreate;
    for folder in [
        None,
        Some("Personal"),
        Some("personal"),
        Some("500"),
        Some("Personal/Kids"),
        Some("510"),
        Some("Support/Cousins"),
        Some("520"),
        Some("Empty and kept"),
        Some("Only a kept child/Kept child"),
        Some("41"),
    ] {
        let (a, b, _) = worlds();
        let kept_before = kept_state(&a);
        let command = Command::SnippetsCreate(SnippetsCreate {
            items: vec![
                SnippetCreate {
                    title: "First".into(),
                    content: "one".into(),
                    folder: folder.map(str::to_string),
                    description: None,
                    lang: None,
                },
                SnippetCreate {
                    title: "Second".into(),
                    content: "two".into(),
                    folder: None,
                    description: None,
                    lang: None,
                },
            ],
        });
        let mut answers = Vec::new();
        let mut questions = Vec::new();
        for rig in [&a, &b] {
            let draft = {
                let s = rig.store.lock_or_recover();
                let who = Who {
                    id: "c1".into(),
                    name: "Tool 1".into(),
                    paired_at: 0,
                };
                writes::prepare_for_test(&s, &who, &command)
            };
            questions.push(format!("{draft:?}"));
            let asked = rig.person_answers(true);
            answers.push(format!("{:?}", rig.call(command.clone()).outcome));
            asked.join().unwrap();
        }
        assert_eq!(answers[0], answers[1], "{folder:?}");
        assert_eq!(questions[0], questions[1], "{folder:?}");
        assert!(
            answers[0].contains("SnippetsSaved"),
            "{folder:?}: {}",
            answers[0]
        );
        assert_eq!(visible_state(&a), visible_state(&b), "{folder:?}");
        assert_eq!(
            kept_state(&a),
            kept_before,
            "{folder:?} changed a kept folder"
        );
        // What was made went to a folder the tool may know of.
        let s = a.store.lock_or_recover();
        for title in ["First", "Second"] {
            let home = s
                .folders
                .iter()
                .find(|f| f.snippets.iter().any(|sn| sn.title == title))
                .unwrap();
            assert!(
                !crate::folder_tree::kept_from_ai(&s.folders, home.id),
                "{folder:?}"
            );
        }
    }
}
