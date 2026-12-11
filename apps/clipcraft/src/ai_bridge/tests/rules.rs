//! What the sensitive-text rules keep from an AI tool, path by path (#360, docs/specs/
//! sensitive-text-rules.md §8 and §11), and the rule that no reply, count, error or skipped
//! question depends on a withheld text (decision D7). The made-up CPF below belongs to no one.

use super::super::*;
use super::write::{Rig, TOKEN, creds, store_with};
use clipcraft_bridge::files::{CleanupParams, CleanupWhat, ExportParams, ImportParams};
use clipcraft_bridge::history::HistorySearch;
use clipcraft_bridge::write::SnippetUpdate;
use clipcraft_model::ai_tools::Grant;
use clipcraft_model::rules::{RuleAction, RuleEntry, SensitiveRule};
use clipcraft_model::{ClipData, Folder, Snippet};

const CPF: &str = "529.982.247-25";

fn sn(id: u64, title: &str, content: &str) -> Snippet {
    Snippet {
        id,
        title: title.into(),
        content: content.into(),
        ..Snippet::default()
    }
}

/// A rig whose tool may read, write, use files and read the history, with the CPF rule on
/// (AI only), and a folder "People" holding: 200 a text with a CPF, 201 a plain text with a
/// clipboard placeholder, 202 a CPF in its *title*, 203 another with the same text as 200.
fn rig() -> Rig {
    let rig = Rig::new(&[
        (Scope::SnippetsRead, Grant::Always),
        (Scope::SnippetsWrite, Grant::Always),
        (Scope::Files, Grant::Always),
        (Scope::HistoryRead, Grant::Always),
        (Scope::ClipboardWrite, Grant::Always),
        (Scope::Control, Grant::Always),
    ]);
    {
        let mut s = rig.store.lock_or_recover();
        s.folders.push(Folder {
            id: 50,
            name: "People".into(),
            enabled: true,
            snippets: vec![
                sn(200, "Maria's file", &format!("her CPF is {CPF}, thanks")),
                sn(201, "Plain", "Hello {ask:Name}. Clip: {clipboard}"),
                sn(202, CPF, "title holds the number"),
                sn(203, "Same text", &format!("her CPF is {CPF}, thanks")),
            ],
            ..Folder::default()
        });
        s.settings
            .sensitive_rules
            .0
            .push(RuleEntry::Rule(SensitiveRule::catalog(
                "cpf",
                RuleAction::AiOnly,
            )));
    }
    rig
}

fn list(rig: &Rig, query: Option<&str>) -> clipcraft_bridge::ai::SnippetPage {
    let p = ListParams {
        folder: Some("People".into()),
        query: query.map(str::to_string),
        limit: 50,
        cursor: None,
    };
    match rig.call(Command::SnippetsList(p)).outcome {
        Ok(Reply::Snippets(page)) => page,
        other => panic!("not a list: {other:?}"),
    }
}

fn ids(p: &clipcraft_bridge::ai::SnippetPage) -> Vec<u64> {
    p.items.iter().map(|i| i.id).collect()
}

#[test]
fn a_list_shows_a_withheld_snippet_by_title_with_a_marker_and_leaves_out_one_hidden_by_its_title() {
    let rig = rig();
    let page = list(&rig, None);
    assert_eq!(
        ids(&page),
        vec![200, 201, 203],
        "202 has the number in its title"
    );
    assert_eq!(page.total, 3);
    let withheld = page.items.iter().find(|i| i.id == 200).unwrap();
    assert_eq!(withheld.preview, "[not shared: CPF]");
    assert!(withheld.placeholders.is_empty());
    assert!(!format!("{page:?}").contains(CPF));
}

#[test]
fn a_query_never_searches_withheld_text() {
    let rig = rig();
    // Only the withheld texts (and a hidden title) hold these: nothing is found.
    for q in ["529", "her CPF", "247-25", "thanks"] {
        assert!(ids(&list(&rig, Some(q))).is_empty(), "{q}");
    }
    // The title is the person's words and is searched.
    assert_eq!(ids(&list(&rig, Some("Maria"))), vec![200]);
    // A query that matches an open snippet's text still does.
    assert_eq!(ids(&list(&rig, Some("Hello"))), vec![201]);
    // Same answer whether or not a withheld text holds the query: the reply for "529" equals
    // the reply for words that are nowhere.
    assert_eq!(list(&rig, Some("529")), list(&rig, Some("zzzzqq")));
}

#[test]
fn get_replaces_the_text_by_a_marker_and_names_the_rules() {
    let rig = rig();
    let body = match rig.call(Command::SnippetGet { id: 200 }).outcome {
        Ok(Reply::Snippet(b)) => b,
        other => panic!("{other:?}"),
    };
    assert_eq!(body.content, "[not shared: CPF]");
    assert_eq!(body.withheld, vec!["CPF".to_string()]);
    assert!(body.asks.is_empty());
    assert!(!format!("{body:?}").contains(CPF));
    // An open snippet is as before, and says nothing is withheld.
    let open = match rig.call(Command::SnippetGet { id: 201 }).outcome {
        Ok(Reply::Snippet(b)) => b,
        other => panic!("{other:?}"),
    };
    assert!(open.withheld.is_empty() && open.content.starts_with("Hello"));
    // One hidden by its title does not exist for a tool.
    let err = rig.error(Command::SnippetGet { id: 202 });
    assert_eq!(err.code, ErrorCode::NotFound);
}

/// #375: `{selection}` is the person's own selection in the app in front. A render for an AI
/// tool never reads it: it stays empty, with the clipboard given or not, and is not reported as
/// something the tool could still supply.
#[test]
fn render_never_fills_the_selection() {
    let rig = rig();
    rig.store.lock_or_recover().folders[0].snippets.push(sn(
        210,
        "Quote",
        "Sel: <{selection}> Clip: {clipboard}{cursor}!",
    ));
    for clip in [Clip::On(Some("c")), Clip::On(None), Clip::Off] {
        let Ok(Reply::Rendered(r)) =
            super::super::render(&rig.store, 210, &Default::default(), clip)
        else {
            panic!("not a render");
        };
        assert!(r.text.starts_with("Sel: <> Clip: "), "{}", r.text);
        assert!(
            r.unfilled.iter().all(|u| !u.contains("selection")),
            "{:?}",
            r.unfilled
        );
    }
}

#[test]
fn render_is_refused_for_withheld_text_and_does_not_fill_a_withheld_clipboard() {
    let rig = rig();
    let err = rig.error(Command::SnippetRender {
        id: 200,
        answers: Default::default(),
    });
    assert_eq!(err.code, ErrorCode::Denied);
    assert!(!err.message.contains(CPF));
    // {clipboard}: a text a rule keeps back is not filled in, though the history shows it.
    {
        let mut s = rig.store.lock_or_recover();
        s.settings.sensitive_rules.0.clear();
        s.add_text(format!("note {CPF}"));
        s.add_text("just words".into());
    }
    let render = |text: &str| match super::super::render(
        &rig.store,
        201,
        &Default::default(),
        Clip::On(Some(text)),
    ) {
        Ok(Reply::Rendered(r)) => r,
        other => panic!("{other:?}"),
    };
    assert!(
        render("just words")
            .unfilled
            .iter()
            .all(|u| u != "clipboard"),
        "no rule: filled"
    );
    assert!(
        render(&format!("note {CPF}"))
            .unfilled
            .iter()
            .all(|u| u != "clipboard"),
        "rule off: filled"
    );
    rig.store
        .lock_or_recover()
        .settings
        .sensitive_rules
        .0
        .push(RuleEntry::Rule(SensitiveRule::catalog(
            "cpf",
            RuleAction::AiOnly,
        )));
    let r = render(&format!("note {CPF}"));
    assert!(r.unfilled.iter().any(|u| u == "clipboard"));
    assert!(!r.text.contains(CPF));
    assert!(
        render("just words")
            .unfilled
            .iter()
            .all(|u| u != "clipboard")
    );
}

#[test]
fn history_items_matching_a_rule_are_withheld_whole_even_when_copied_before_the_rule() {
    let rig = rig();
    {
        let mut s = rig.store.lock_or_recover();
        s.settings.sensitive_rules.0.clear();
        s.add_text(format!("Invoice for {CPF}, paid"));
        s.add_text("plain note".into());
        s.settings
            .sensitive_rules
            .0
            .push(RuleEntry::Rule(SensitiveRule::catalog(
                "cpf",
                RuleAction::AiOnly,
            )));
    }
    let search = |q: Option<&str>| match rig
        .call(Command::HistorySearch(HistorySearch {
            query: q.map(str::to_string),
            mode: None,
            since: None,
            until: None,
            source_app: None,
            pinned: None,
            limit: 20,
            cursor: None,
        }))
        .outcome
    {
        Ok(Reply::HistoryPage(p)) => p,
        other => panic!("{other:?}"),
    };
    let all = search(None);
    assert_eq!(all.total, 1);
    assert!(all.items.iter().all(|i| !i.preview.contains(CPF)));
    assert_eq!(
        search(Some("Invoice")).total,
        0,
        "not even counted or found"
    );
    let id = {
        let s = rig.store.lock_or_recover();
        s.clips
            .iter()
            .find(|c| matches!(&c.data, ClipData::Text(t) if t.contains("Invoice")))
            .map(|c| c.id)
            .unwrap()
    };
    let err = rig.error(Command::HistoryGet { id, max_chars: 100 });
    assert_eq!(err.code, ErrorCode::NotFound);
    assert!(!super::super::history::shareable(&rig.store.lock_or_recover(), id).is_some());
}

#[test]
fn an_update_of_a_withheld_snippet_always_asks_even_when_nothing_changes() {
    let rig = rig();
    let same = format!("her CPF is {CPF}, thanks");
    let asked = rig.person_answers(true);
    let reply = rig.call(Command::SnippetUpdate(SnippetUpdate {
        id: 200,
        title: None,
        content: Some(same),
        description: None,
        lang: None,
        folder: None,
    }));
    assert!(reply.outcome.is_ok(), "{reply:?}");
    assert_eq!(
        asked.join().unwrap(),
        1,
        "the person was asked about a no-change"
    );
    // A snippet that is not withheld still changes nothing silently.
    let reply = rig.call(Command::SnippetUpdate(SnippetUpdate {
        id: 201,
        title: Some("Plain".into()),
        content: None,
        description: None,
        lang: None,
        folder: None,
    }));
    assert!(reply.outcome.is_ok());
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    // And a person who says no leaves it refused.
    let asked = rig.person_answers(false);
    let reply = rig.call(Command::SnippetUpdate(SnippetUpdate {
        id: 200,
        title: None,
        content: Some("anything".into()),
        description: None,
        lang: None,
        folder: None,
    }));
    asked.join().unwrap();
    assert!(reply.outcome.is_err());
}

fn one_snippet_file(title: &str, content: &str) -> String {
    let s = rig().store;
    let s = s.lock_or_recover();
    let f = Folder {
        id: 1,
        name: "People".into(),
        enabled: true,
        snippets: vec![sn(1, title, content)],
        ..Folder::default()
    };
    String::from_utf8(crate::importer::export_json(&s, &[f]).unwrap()).unwrap()
}

#[test]
fn an_import_plan_does_not_count_a_match_against_withheld_text() {
    let rig = rig();
    let plan = |text: String| match rig
        .call(Command::SnippetsImport(ImportParams {
            name: "f.json".into(),
            text,
            dry_run: true,
        }))
        .outcome
    {
        Ok(Reply::ImportPlan(r)) => r,
        other => panic!("{other:?}"),
    };
    // The same text as the withheld snippet 200: reported as new, like a text that is nowhere.
    let guess = plan(one_snippet_file(
        "Maria's file",
        &format!("her CPF is {CPF}, thanks"),
    ));
    let nowhere = plan(one_snippet_file(
        "Maria's file",
        "a text that is in no snippet at all",
    ));
    assert_eq!((guess.add, guess.already_there), (1, 0));
    // The whole reply, not only the counts: the two worlds answer alike.
    assert_eq!(guess, nowhere);
    // An open snippet's text is still found as there already (the existing contract).
    let open = plan(one_snippet_file(
        "Plain",
        "Hello {ask:Name}. Clip: {clipboard}",
    ));
    assert_eq!(open.already_there, 1);
}

#[test]
fn the_cleanup_plan_never_groups_by_withheld_text_and_export_leaves_it_out_with_a_count() {
    let rig = rig();
    let report = match rig
        .call(Command::CleanupPlan(CleanupParams {
            what: CleanupWhat::DuplicateSnippets,
            days: None,
        }))
        .outcome
    {
        Ok(Reply::Cleanup(r)) => r,
        other => panic!("{other:?}"),
    };
    assert!(
        report
            .groups
            .iter()
            .all(|g| g.entries.iter().all(|e| e.id != 200 && e.id != 203)),
        "200 and 203 are equal but withheld: {report:?}"
    );
    let exported = match rig
        .call(Command::SnippetsExport(ExportParams {
            folder: Some("People".into()),
        }))
        .outcome
    {
        Ok(Reply::Exported(e)) => e,
        other => panic!("{other:?}"),
    };
    assert_eq!(exported.snippets, 1, "only the plain one");
    assert_eq!(
        exported.withheld, 2,
        "200 and 203; the hidden 202 does not exist for a tool and is not counted"
    );
    assert!(!exported.json.contains(CPF));
}

#[test]
fn status_names_the_catalogue_rules_and_only_counts_the_persons_own() {
    let rig = rig();
    rig.store
        .lock_or_recover()
        .settings
        .sensitive_rules
        .0
        .push(RuleEntry::Rule(SensitiveRule::custom(
            "u-1".into(),
            "Secret project",
            "",
            "PROJ-\\d+",
            RuleAction::Sensitive,
        )));
    let status = match rig.call(Command::Status).outcome {
        Ok(Reply::Status(s)) => s,
        other => panic!("{other:?}"),
    };
    assert_eq!(status.rules, vec!["CPF".to_string()]);
    assert_eq!(status.own_rules, 1);
    assert!(
        !format!("{status:?}").contains("PROJ")
            && !format!("{status:?}").contains("Secret project")
    );
}

/// Two worlds that differ only in the snippets hidden by their title (a CPF in it): in A "People"
/// also holds 202, and the folder "Solo" holds only 210; in B neither snippet exists.
fn hidden_title_worlds() -> (Rig, Rig) {
    let (a, b) = (rig(), rig());
    for (rig, with) in [(&a, true), (&b, false)] {
        let mut s = rig.store.lock_or_recover();
        s.folders.push(Folder {
            id: 51,
            name: "Solo".into(),
            enabled: true,
            snippets: if with {
                vec![sn(210, CPF, "also hidden")]
            } else {
                Vec::new()
            },
            ..Folder::default()
        });
        if !with {
            s.folders
                .iter_mut()
                .find(|f| f.id == 50)
                .unwrap()
                .snippets
                .retain(|sn| sn.id != 202);
        }
    }
    (a, b)
}

fn tool_answers(rig: &Rig) -> String {
    let status = rig.call(Command::Status).outcome;
    let export = match rig
        .call(Command::SnippetsExport(ExportParams { folder: None }))
        .outcome
    {
        Ok(Reply::Exported(e)) => format!("{} {} {}", e.snippets, e.folders, e.withheld),
        other => format!("{other:?}"),
    };
    let empty = rig
        .call(Command::CleanupPlan(CleanupParams {
            what: CleanupWhat::EmptyFolders,
            days: None,
        }))
        .outcome;
    format!("{status:?}\n{export}\n{empty:?}")
}

#[test]
fn a_snippet_hidden_by_its_title_is_in_no_count_or_plan() {
    let (a, b) = hidden_title_worlds();
    assert_eq!(tool_answers(&a), tool_answers(&b));
    // And "Solo", which holds only a hidden snippet, is an empty folder for the tool.
    assert!(tool_answers(&a).contains("Solo"));
}

#[test]
fn deleting_a_folder_with_a_snippet_hidden_by_its_title_is_answered_as_without_it() {
    let who = || super::super::writes::Who {
        id: "c1".into(),
        name: "Tool 1".into(),
        paired_at: 1_000,
    };
    for folder in ["Solo", "People"] {
        let (a, b) = hidden_title_worlds();
        let run = |rig: &Rig| {
            let p = clipcraft_bridge::write::SnippetDelete {
                ids: Vec::new(),
                folder: Some(folder.into()),
            };
            super::super::deletes::prepare(&rig.store, &who(), &p).and_then(|(_, approved)| {
                super::super::deletes::apply(&rig.store, &who(), &approved, true)
            })
        };
        let (ra, rb) = (run(&a), run(&b));
        assert_eq!(
            format!("{:?}", ra.as_ref().map(|r| &r.0)),
            format!("{:?}", rb.as_ref().map(|r| &r.0)),
            "{folder}"
        );
        // What the tool sees afterwards is the same too: the folder is gone for it.
        assert_eq!(tool_answers(&a), tool_answers(&b), "{folder}");
        // For the person the hidden snippet is still there.
        assert!(
            a.snippet(if folder == "Solo" { 210 } else { 202 })
                .is_some()
        );
    }
}

/// #368: a folder the person keeps away that holds only a snippet hidden by its title is, for a
/// tool, the empty kept folder it would be without that snippet: counted the same.
#[test]
fn a_kept_folder_holding_only_a_hidden_snippet_counts_as_the_empty_one() {
    let (a, b) = (rig(), rig());
    for (rig, with) in [(&a, true), (&b, false)] {
        let mut s = rig.store.lock_or_recover();
        s.folders.push(Folder {
            id: 52,
            name: "Locked".into(),
            enabled: true,
            share_with_ai: false,
            snippets: if with {
                vec![sn(220, CPF, "hidden and kept")]
            } else {
                Vec::new()
            },
            ..Folder::default()
        });
    }
    assert_eq!(tool_answers(&a), tool_answers(&b));
    let kept = |rig: &Rig| match rig.call(Command::Status).outcome {
        Ok(Reply::Status(st)) => st.kept_folders,
        other => panic!("{other:?}"),
    };
    assert_eq!(kept(&a), 1);
}

/// The creds and the token are the rig's; keep the import used.
#[test]
fn the_rig_is_the_one_of_the_write_tests() {
    let _ = (creds("c1", TOKEN), store_with(&[]));
}

/// The person pastes a snippet from a folder kept away from AI tools: its text is on the
/// clipboard, and {clipboard} must not hand it to a tool, nor must the history item the copy
/// may have become.
#[test]
fn the_text_of_a_kept_folders_snippet_is_never_filled_in_from_the_clipboard() {
    let rig = rig();
    let kept_text = "dinner at 8 with the neighbours";
    {
        let mut s = rig.store.lock_or_recover();
        s.folders.push(Folder {
            id: 60,
            name: "Personal".into(),
            enabled: true,
            share_with_ai: false,
            snippets: vec![sn(300, "Dinner", kept_text)],
            ..Folder::default()
        });
        s.add_text(kept_text.into());
        s.add_text("something else entirely".into());
    }
    let render = |text: &str| match super::super::render(
        &rig.store,
        201,
        &Default::default(),
        Clip::On(Some(text)),
    ) {
        Ok(Reply::Rendered(r)) => r,
        other => panic!("{other:?}"),
    };
    let r = render(kept_text);
    assert!(r.unfilled.iter().any(|u| u == "clipboard"), "{r:?}");
    assert!(!r.text.contains("dinner"));
    assert!(
        render("something else entirely")
            .unfilled
            .iter()
            .all(|u| u != "clipboard")
    );
    // The history item with that text is withheld too.
    let id = {
        let s = rig.store.lock_or_recover();
        s.clips
            .iter()
            .find(|c| matches!(&c.data, ClipData::Text(t) if t == kept_text))
            .map(|c| c.id)
            .unwrap()
    };
    assert!(super::super::history::shareable(&rig.store.lock_or_recover(), id).is_none());
}

/// No oracle on the folders kept away from AI tools (D7): a text a tool gave ClipCraft itself
/// (here as a queue) is answered the same whether or not a kept snippet holds it, in the history
/// and in {clipboard}. Otherwise a tool could put a guess on the clipboard and see whether it
/// vanished.
#[test]
fn a_tools_own_text_is_answered_the_same_whether_or_not_a_kept_snippet_holds_it() {
    let rig = rig();
    let kept_text = "dinner at 8 with the neighbours";
    let other = "lunch at 1 with the team";
    {
        let mut s = rig.store.lock_or_recover();
        s.folders.push(Folder {
            id: 60,
            name: "Personal".into(),
            enabled: true,
            share_with_ai: false,
            snippets: vec![
                sn(300, "Dinner", kept_text),
                sn(301, "Breakfast", "breakfast at 7"),
            ],
            ..Folder::default()
        });
        let ids = super::super::keep_all(&mut s, &[kept_text.to_string(), other.to_string()])
            .expect("both kept");
        assert_eq!(ids.len(), 2);
    }
    let shared = |text: &str| {
        let s = rig.store.lock_or_recover();
        let id = s
            .clips
            .iter()
            .find(|c| matches!(&c.data, ClipData::Text(t) if t == text))
            .map(|c| c.id)
            .unwrap();
        super::super::history::shareable(&s, id).is_some()
    };
    assert_eq!(shared(kept_text), shared(other));
    assert!(shared(other));
    // A pin title the tool chose is its own text too.
    {
        let mut s = rig.store.lock_or_recover();
        let id = s
            .clips
            .iter()
            .find(|c| matches!(&c.data, ClipData::Text(t) if t == other))
            .map(|c| c.id)
            .unwrap();
        assert!(super::super::pin_item(
            &mut s,
            id,
            true,
            Some("breakfast at 7")
        ));
    }
    assert!(
        shared(other),
        "titled with a kept snippet's text by the tool"
    );
    let filled = |text: &str| match super::super::render(
        &rig.store,
        201,
        &Default::default(),
        Clip::On(Some(text)),
    ) {
        Ok(Reply::Rendered(r)) => r.unfilled.iter().all(|u| u != "clipboard"),
        other => panic!("{other:?}"),
    };
    assert_eq!(filled(kept_text), filled(other));
    assert!(filled(other));
}

// ------------------------------------------------------------------ a pasted hidden snippet (#373)

fn history_hits(rig: &Rig, q: &str) -> u64 {
    let search = HistorySearch {
        query: Some(q.into()),
        mode: Some(clipcraft_bridge::history::HistoryMode::Exact),
        since: None,
        until: None,
        source_app: None,
        pinned: None,
        limit: 20,
        cursor: None,
    };
    match rig.call(Command::HistorySearch(search)).outcome {
        Ok(Reply::HistoryPage(p)) => p.total,
        other => panic!("not a page: {other:?}"),
    }
}

/// #373 with #360: a snippet a rule hides by its title does not exist for a tool, so the
/// history item its paste leaves must not exist for it either. The text of 202 matches no
/// rule itself; before the fix one paste made it readable through `history_search` and
/// `history_get`. World A: the person pasted the hidden snippet; world B: there is no such
/// snippet and nothing was pasted. The control: the plain snippet's paste is an item for a tool.
#[test]
fn an_item_pasted_from_a_snippet_hidden_by_its_title_is_not_there_for_a_tool() {
    let (a, b) = hidden_title_worlds();
    let item = {
        let mut s = a.store.lock_or_recover();
        assert!(s.record_snippet_paste(202, "title holds the number".into()));
        s.clips[0].id
    };
    for q in ["title holds", "number"] {
        assert_eq!(history_hits(&a, q), history_hits(&b, q), "{q}");
        assert_eq!(history_hits(&a, q), 0, "{q}");
    }
    let get = |rig: &Rig, id| {
        let r = rig.call(Command::HistoryGet { id, max_chars: 100 });
        format!("{:?}", r.outcome)
    };
    assert_eq!(get(&a, item), get(&b, 999_999));
    // The snippet is deleted: its item is plain text for the person, and still not for a tool.
    assert!(a.store.lock_or_recover().take_snippet(202).is_some());
    assert!(a.store.lock_or_recover().clips.iter().any(|c| c.id == item));
    assert_eq!(history_hits(&a, "title holds"), 0);
    assert_eq!(get(&a, item), get(&b, 999_999));
    // The control: a paste of a snippet no rule touches is in the history for a tool, before
    // and after that snippet is deleted.
    assert!(
        a.store
            .lock_or_recover()
            .record_snippet_paste(201, "Hello Ana. Clip: none".into())
    );
    assert_eq!(history_hits(&a, "Hello Ana"), 1);
    assert!(a.store.lock_or_recover().take_snippet(201).is_some());
    assert_eq!(history_hits(&a, "Hello Ana"), 1);
}
