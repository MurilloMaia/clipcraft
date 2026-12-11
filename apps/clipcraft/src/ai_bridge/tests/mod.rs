mod clipboard;
mod delete;
mod file;
mod kept;
mod rules;
mod write;

use super::*;
use crate::headless::HeadlessExecutor;
use clipcraft_bridge::auth::Transport;
use clipcraft_bridge::protocol::{ClientInfo, Request, Response, decode_response, encode_request};
use clipcraft_model::ai_tools::{Grant, PairingStatus};
use clipcraft_model::{Folder, Lang, Snippet};
use std::sync::atomic::AtomicBool;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn snippet(id: u64, title: &str, content: &str) -> Snippet {
    Snippet {
        id,
        title: title.into(),
        content: content.into(),
        ..Snippet::default()
    }
}

fn folder(id: u64, name: &str, parent: Option<u64>, snippets: Vec<Snippet>) -> Folder {
    Folder {
        id,
        name: name.into(),
        enabled: true,
        snippets,
        parent,
        ..Folder::default()
    }
}

/// A store with a few snippets, AI tools on, and one paired client whose token is [`TOKEN`].
fn store_with(grants: &[(Scope, Grant)]) -> Arc<Mutex<Store>> {
    let mut s = Store::empty(None);
    s.folders = vec![
        folder(
            1,
            "Support",
            None,
            vec![
                Snippet {
                    description: "Tell the customer the refund is done".into(),
                    lang: Some(Lang::Shell),
                    ..snippet(
                        10,
                        "Refund approved",
                        "Hi {ask:Name}, order {ask:Order} is refunded.{cursor} Sent {date}. Clip: {clipboard}",
                    )
                },
                snippet(11, "Thanks", "Thank you!"),
            ],
        ),
        folder(
            2,
            "Mail",
            Some(1),
            vec![snippet(12, "Greeting", "Hello,\n\nrefund details")],
        ),
        folder(
            3,
            "Private",
            None,
            vec![snippet(13, "Hidden by folder", "x")],
        ),
    ];
    s.folders[2].enabled = false;
    s.folders[0].snippets.push(Snippet {
        image: Some((10, 10)),
        ..snippet(14, "A picture", "")
    });
    s.settings.ai_tools.enabled = true;
    let id = s
        .settings
        .ai_tools
        .add_client("Claude Code", grants, ts(1_000));
    let hash = hash_text(TOKEN);
    if let Some(c) = s.settings.ai_tools.clients.iter_mut().find(|c| c.id == id) {
        c.token_hash = hash;
    }
    Arc::new(Mutex::new(s))
}

fn ts(secs: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(secs).unwrap()
}

fn all_read() -> Vec<(Scope, Grant)> {
    vec![
        (Scope::Control, Grant::Always),
        (Scope::SnippetsRead, Grant::Always),
    ]
}

struct Rig {
    store: Arc<Mutex<Store>>,
    auth: AppAuthorizer,
    exec: Logged<HeadlessExecutor>,
}

impl Rig {
    fn new(grants: &[(Scope, Grant)]) -> Self {
        Self::on(store_with(grants), true)
    }

    fn on(store: Arc<Mutex<Store>>, headless: bool) -> Self {
        Rig {
            auth: AppAuthorizer::new(Arc::clone(&store), headless),
            exec: Logged {
                inner: HeadlessExecutor {
                    store: Arc::clone(&store),
                    done: Arc::new(AtomicBool::new(false)),
                },
                store: Arc::clone(&store),
            },
            store,
        }
    }

    /// A request on the wire, answered by the same functions the sockets use.
    fn call_as(&self, creds: Option<Credentials>, command: Command) -> Response {
        let line = encode_request(&Request {
            id: 1,
            client: ClientInfo::new("Claude Code", None),
            credentials: creds,
            command,
        });
        let answer =
            clipcraft_bridge::serve::respond(&self.auth, &self.exec, Transport::LocalSocket, &line);
        // And through the wire once more, as the caller reads it.
        decode_response(&clipcraft_bridge::protocol::encode_response(&answer)).unwrap()
    }

    fn call(&self, command: Command) -> Response {
        self.call_as(Some(creds("c1", TOKEN)), command)
    }

    fn reply(&self, command: Command) -> Reply {
        self.call(command).outcome.unwrap()
    }

    fn denied(&self, creds: Option<Credentials>, command: Command) -> String {
        let r = self.call_as(creds, command).outcome.unwrap_err();
        assert_eq!(r.code, ErrorCode::Denied, "{}", r.message);
        r.message
    }

    /// Refused because ClipCraft does not know the credentials: the caller pairs again.
    fn unpaired(&self, creds: Credentials, command: Command) -> String {
        let r = self.call_as(Some(creds), command).outcome.unwrap_err();
        assert_eq!(r.code, ErrorCode::NotPaired, "{}", r.message);
        r.message
    }

    fn log(&self) -> Vec<Entry> {
        self.store.lock_or_recover().ai_activity.entries().to_vec()
    }
}

fn creds(id: &str, token: &str) -> Credentials {
    Credentials {
        client_id: id.into(),
        token: token.into(),
    }
}

fn list(query: Option<&str>, folder: Option<&str>, limit: u32, cursor: Option<&str>) -> Command {
    Command::SnippetsList(ListParams {
        folder: folder.map(str::to_string),
        query: query.map(str::to_string),
        limit,
        cursor: cursor.map(str::to_string),
    })
}

fn page(r: Reply) -> SnippetPage {
    match r {
        Reply::Snippets(p) => p,
        other => panic!("not a page: {other:?}"),
    }
}

// ---- folders in the form the tools take (#363)

#[test]
fn a_folder_comes_back_as_a_path_the_tools_take_and_as_an_unambiguous_list() {
    let rig = Rig::new(&all_read());
    {
        let mut s = rig.store.lock_or_recover();
        // Names with spaces, accents and other scripts, a run of spaces and a hidden character
        // (both of which a reply cleans), and a sub-folder that is only a number.
        s.folders.push(folder(
            20,
            "Café  Notes\u{200b}",
            None,
            vec![snippet(21, "Menu", "x")],
        ));
        s.folders.push(folder(
            22,
            "日本語 メモ",
            Some(20),
            vec![snippet(23, "Memo", "x")],
        ));
        s.folders
            .push(folder(24, "2026", Some(1), vec![snippet(25, "Year", "x")]));
    }
    let all = page(rig.reply(list(None, None, 50, None)));
    let by_id = |id: u64| all.items.iter().find(|i| i.id == id).unwrap();
    // A sub-folder: "Support/Mail", not the screen's "Support › Mail", and the same as a list.
    assert_eq!(by_id(12).folder_path, "Support/Mail");
    assert_eq!(by_id(12).folder, ["Support", "Mail"]);
    assert_eq!(by_id(23).folder, ["Café Notes", "日本語 メモ"]);
    assert!(all.items.iter().all(|i| !i.folder_path.contains('›')));
    assert!(
        all.items
            .iter()
            .all(|i| i.folder_path == i.folder.join("/"))
    );
    // What came back is what the tools take: the path, in any case, finds the same folder again
    // for a write and for a read, and makes nothing.
    let s = rig.store.lock_or_recover();
    for i in &all.items {
        for path in [
            i.folder_path.clone(),
            i.folder_path.to_uppercase(),
            i.folder.join(" › "),
        ] {
            assert_eq!(
                writes::resolve_folder(&s, Some(&path)),
                Ok(writes::Target::Existing(i.folder_id)),
                "{path}"
            );
            let ids = folder_ids(&s, &path).unwrap().unwrap();
            assert_eq!(ids[0], i.folder_id, "{path}");
        }
    }
    // A "/" in a path is always the next level when a tool writes: it cannot make such a folder.
    assert_eq!(
        writes::resolve_folder(&s, Some("New/Deep")),
        Ok(writes::Target::Make {
            parent: None,
            names: vec!["New".into(), "Deep".into()]
        })
    );
    drop(s);
    // `snippet_get` says the same.
    let Reply::Snippet(b) = rig.reply(Command::SnippetGet { id: 12 }) else {
        panic!("not a snippet");
    };
    assert_eq!(
        (b.folder_path.as_str(), b.folder),
        (
            "Support/Mail",
            vec!["Support".to_string(), "Mail".to_string()]
        )
    );
}

#[test]
fn a_path_that_fits_two_folders_is_refused_never_written_to_the_wrong_one() {
    let rig = Rig::new(&all_read());
    {
        let mut s = rig.store.lock_or_recover();
        // The person can put a "/" or "›" in a folder name; a tool cannot.
        s.folders.push(folder(
            30,
            "Ops/Prod",
            None,
            vec![snippet(31, "Deploy", "go")],
        ));
        s.folders.push(folder(32, "Ops", None, vec![]));
        s.folders.push(folder(
            33,
            "Prod",
            Some(32),
            vec![snippet(34, "Other", "x")],
        ));
        s.folders
            .push(folder(35, "A›B", Some(1), vec![snippet(36, "Arrow", "x")]));
        s.folders.push(folder(
            37,
            "Lone/Name",
            None,
            vec![snippet(38, "Lone", "x")],
        ));
        // Two names that differ only in case, and one that is exactly the same as another.
        s.folders
            .push(folder(40, "Work", None, vec![snippet(41, "W", "x")]));
        s.folders
            .push(folder(42, "work", None, vec![snippet(43, "w", "x")]));
        s.folders.push(folder(44, "Twin", None, vec![]));
        s.folders.push(folder(45, "Twin", None, vec![]));
        // A folder named like another folder's id.
        s.folders.push(folder(46, "30", None, vec![]));
    }
    let all = page(rig.reply(list(None, None, 50, None)));
    let by_id = |id: u64| all.items.iter().find(|i| i.id == id).unwrap();
    // The list is the unambiguous form: one level, whatever the name holds.
    assert_eq!(by_id(31).folder, ["Ops/Prod"]);
    assert_eq!(by_id(34).folder, ["Ops", "Prod"]);
    assert_eq!(by_id(36).folder, ["Support", "A›B"]);
    let s = rig.store.lock_or_recover();
    let refused = |path: &str| {
        let w = writes::resolve_folder(&s, Some(path));
        assert!(
            w.as_ref()
                .is_err_and(|e| e.code == ErrorCode::BadRequest && e.message.contains("folder_id")),
            "{path}: {w:?}"
        );
        let r = folder_ids(&s, path);
        assert!(r.is_err(), "{path}: {r:?}");
    };
    // "Ops/Prod" is both the folder of that name and "Prod" in "Ops": refused, not guessed.
    refused(&by_id(31).folder_path);
    refused(&by_id(34).folder_path);
    refused("ops › prod");
    // A sub-folder with a "›" in its name, and a lone "/" name with nothing it could be confused
    // with but a new folder: refused all the same, rather than making "Lone" and "Name".
    refused(&by_id(36).folder_path);
    refused(&by_id(38).folder_path);
    // Case decides between two names that differ only in it; nothing decides between twins.
    assert_eq!(
        writes::resolve_folder(&s, Some(&by_id(41).folder_path)),
        Ok(writes::Target::Existing(40))
    );
    assert_eq!(
        writes::resolve_folder(&s, Some(&by_id(43).folder_path)),
        Ok(writes::Target::Existing(42))
    );
    refused("WORK");
    refused("Twin");
    // "30" is folder 30's id and folder 46's name.
    refused("30");
    // Each of them is still reached by its id, which is what the refusal says to use.
    for id in [30, 33, 35, 37, 44, 45, 46] {
        assert_eq!(
            writes::resolve_folder(&s, Some(&id.to_string())).ok(),
            (id != 30).then_some(writes::Target::Existing(id)),
            "{id}"
        );
    }
}

// ---- the grant decisions

#[test]
fn a_paired_client_with_the_grant_gets_every_read_tool() {
    let rig = Rig::new(&all_read());
    assert!(matches!(rig.reply(Command::Status), Reply::Status(_)));
    assert!(matches!(
        rig.reply(Command::Pause),
        Reply::State { saving: false, .. }
    ));
    assert!(matches!(
        rig.reply(Command::Resume),
        Reply::State { saving: true, .. }
    ));
    assert!(matches!(
        rig.reply(Command::SkipNext),
        Reply::State {
            skip_next: true,
            ..
        }
    ));
    assert!(matches!(
        rig.reply(list(None, None, 20, None)),
        Reply::Snippets(_)
    ));
    assert!(matches!(
        rig.reply(Command::SnippetGet { id: 10 }),
        Reply::Snippet(_)
    ));
    assert!(matches!(
        rig.reply(Command::SnippetRender {
            id: 10,
            answers: Answers::new()
        }),
        Reply::Rendered(_)
    ));
    let Reply::Grants(g) = rig.reply(Command::AiGrants) else {
        panic!("grants")
    };
    assert_eq!(g.client, "Claude Code");
    assert_eq!(g.scopes, ["control", "snippets:read"]);
}

#[test]
fn a_call_is_refused_when_ai_tools_are_off() {
    let rig = Rig::new(&all_read());
    rig.store.lock_or_recover().settings.ai_tools.enabled = false;
    let m = rig.denied(Some(creds("c1", TOKEN)), Command::Status);
    assert!(m.contains("turned off"), "{m}");
    // Pairing says the same, and nothing waits.
    let m = rig.denied(
        None,
        Command::AiPair {
            scopes: vec![],
            claim: "c".into(),
        },
    );
    assert!(m.contains("turned off"), "{m}");
    assert!(rig.store.lock_or_recover().ai_pairing.pending().is_empty());
}

#[test]
fn an_unknown_client_and_a_wrong_token_get_the_same_answer() {
    let rig = Rig::new(&all_read());
    let unknown = rig.unpaired(creds("c9", TOKEN), Command::Status);
    let wrong = rig.unpaired(creds("c1", &"f".repeat(64)), Command::Status);
    assert_eq!(unknown, wrong);
    assert!(unknown.contains("not paired"), "{unknown}");
    // A client with no hash (paired before tokens) can prove nothing, even with an empty-looking one.
    rig.store.lock_or_recover().settings.ai_tools.clients[0]
        .token_hash
        .clear();
    rig.unpaired(creds("c1", TOKEN), Command::Status);
}

#[test]
fn a_scope_that_is_never_or_ran_out_is_refused_with_its_reason() {
    let rig = Rig::new(&[
        (Scope::Control, Grant::Never),
        (Scope::SnippetsRead, Grant::Until(1_500)),
    ]);
    let m = rig.denied(Some(creds("c1", TOKEN)), Command::Pause);
    assert!(m.contains("does not let this tool use \"control\""), "{m}");
    // The paused flag did not change: a refusal runs nothing.
    assert!(!rig.store.lock_or_recover().paused);
    // The time-limited grant ran out long ago (the clock is the real one).
    let m = rig.denied(Some(creds("c1", TOKEN)), Command::SnippetGet { id: 10 });
    assert!(m.contains("has ended"), "{m}");
    // And a scope with no entry is Never.
    let m = rig.denied(Some(creds("c1", TOKEN)), Command::Status);
    assert!(m.contains("control"), "{m}");
}

#[test]
fn removing_the_client_in_settings_revokes_it_at_once() {
    let rig = Rig::new(&all_read());
    assert!(rig.call(Command::Status).outcome.is_ok());
    rig.store
        .lock_or_recover()
        .settings
        .ai_tools
        .remove_client("c1");
    let m = rig.unpaired(creds("c1", TOKEN), Command::Status);
    assert!(m.contains("not paired"), "{m}");
}

#[test]
fn what_no_ai_tool_does_is_refused_even_with_every_grant() {
    let rig = Rig::new(&Scope::ALL.map(|s| (s, Grant::Always)));
    for c in [
        Command::Show,
        Command::Clear { keep_pinned: true },
        Command::Copy {
            text: "x".into(),
            keep: clipcraft_bridge::protocol::Keep::Temporary,
        },
        Command::Shutdown,
    ] {
        let m = rig.denied(Some(creds("c1", TOKEN)), c);
        assert!(m.contains("does not offer"), "{m}");
    }
}

#[test]
fn the_commands_of_a_paired_tool_need_credentials_and_the_local_ones_do_not() {
    let rig = Rig::new(&all_read());
    for c in [
        Command::AiGrants,
        Command::SnippetGet { id: 10 },
        list(None, None, 20, None),
    ] {
        let m = rig.denied(None, c);
        assert!(m.contains("paired AI tool"), "{m}");
    }
    // `clipcraft-cli`'s own commands are the local user's, as before.
    assert!(rig.call_as(None, Command::Status).outcome.is_ok());
    assert!(rig.call_as(None, Command::Pause).outcome.is_ok());
}

#[test]
fn test_approve_exists_only_in_a_headless_run() {
    let approve = Command::TestApprove {
        scopes: vec![WireScope::Control],
    };
    let rig = Rig::on(store_with(&all_read()), false);
    let m = rig.denied(None, approve.clone());
    assert!(m.contains("--headless"), "{m}");
    // Even if the authorizer were bypassed, the app's executor does not do it.
    let client = ClientInfo::new("t", None);
    let caller = Caller {
        client: &client,
        credentials: None,
        transport: Transport::LocalSocket,
    };
    let r = handle(&rig.store, &caller, &approve, false).unwrap();
    assert_eq!(r.map_err(|e| e.code), Err(ErrorCode::Unsupported));
    // A run with --headless does it.
    let rig = Rig::on(store_with(&all_read()), true);
    assert!(rig.call_as(None, approve).outcome.is_ok());
}

// ---- the log

#[test]
fn every_call_is_written_down_refused_ones_too_and_never_the_content() {
    let rig = Rig::new(&all_read());
    rig.reply(Command::Status);
    rig.reply(list(Some("refund"), None, 20, None));
    rig.reply(Command::SnippetGet { id: 10 });
    rig.reply(Command::SnippetRender {
        id: 10,
        answers: [("Name".to_string(), "Ana Secretname".to_string())].into(),
    });
    rig.reply(Command::Pause);
    // `tools/list` (ai_grants) is not a tool call: not logged when allowed.
    rig.reply(Command::AiGrants);
    // A refused one.
    rig.store.lock_or_recover().settings.ai_tools.clients[0]
        .set_grant(Scope::SnippetsRead, Grant::Never);
    rig.denied(
        Some(creds("c1", TOKEN)),
        list(Some("password"), None, 5, None),
    );
    rig.unpaired(creds("c1", &"0".repeat(64)), Command::Status);
    let log = rig.log();
    let row = |i: usize| (log[i].tool.as_str(), log[i].count, log[i].refused);
    assert_eq!(row(0), ("status", 0, false));
    assert_eq!(row(1), ("snippets_list", 2, false));
    assert_eq!(log[1].search.as_deref(), Some("refund"));
    assert_eq!(log[1].ids, [10, 12]);
    assert_eq!(row(2), ("snippet_get", 1, false));
    assert_eq!(log[2].ids, [10]);
    assert_eq!(row(3), ("snippet_render", 1, false));
    assert_eq!(row(4), ("capture_control", 0, false));
    assert_eq!(log.len(), 7, "{log:?}");
    assert_eq!(row(5), ("snippets_list", 0, true));
    assert_eq!(log[5].search.as_deref(), Some("password"));
    assert_eq!(log[5].client, "Claude Code");
    assert_eq!(row(6), ("status", 0, true));
    // A wrong token is logged under the id it claimed, with the name the caller declared.
    assert_eq!(log[6].client_id, "c1");
    // No row holds a snippet's text or an answer.
    let all = serde_json::to_string(&log).unwrap();
    for (n, word) in ["Ana Secretname", "Thank you", "refunded", "Hello,"]
        .into_iter()
        .enumerate()
    {
        assert!(!all.contains(word), "word {n} of a snippet is in the log");
    }
}

// ---- status and capture control

#[test]
fn capture_control_changes_the_store_and_status_tells_it() {
    let rig = Rig::new(&all_read());
    rig.reply(Command::Pause);
    let Reply::Status(s) = rig.reply(Command::Status) else {
        panic!()
    };
    assert!(!s.saving);
    assert_eq!(s.snippets, 5, "counts the snippets of every folder");
    rig.reply(Command::Resume);
    assert!(!rig.store.lock_or_recover().paused);
}

// ---- snippets

#[test]
fn the_list_is_ordered_paged_and_limited() {
    let rig = Rig::new(&all_read());
    let all = page(rig.reply(list(None, None, 50, None)));
    // Folders and snippets in the order of the store; no picture, none from a folder switched off.
    assert_eq!(
        all.items.iter().map(|i| i.id).collect::<Vec<_>>(),
        [10, 11, 12]
    );
    assert_eq!(all.total, 3);
    assert_eq!(all.next_cursor, None);
    let first = all.items[0].clone();
    assert_eq!(first.title, "Refund approved");
    assert_eq!(first.folder_path, "Support");
    assert_eq!(first.folder, ["Support"]);
    assert_eq!(first.lang.as_deref(), Some(Lang::Shell.tag()));
    assert_eq!(first.placeholders, ["Name", "Order"]);
    assert_eq!(
        page(rig.reply(list(None, None, 50, None))),
        all,
        "the same twice"
    );
    // Two pages of two and one.
    let p1 = page(rig.reply(list(None, None, 2, None)));
    assert_eq!(p1.items.len(), 2);
    let cursor = p1.next_cursor.clone().unwrap();
    let p2 = page(rig.reply(list(None, None, 2, Some(&cursor))));
    assert_eq!(p2.items.iter().map(|i| i.id).collect::<Vec<_>>(), [12]);
    assert_eq!(p2.next_cursor, None);
    // A cursor that is not one of ours.
    let e = rig
        .call(list(None, None, 2, Some("DROP TABLE")))
        .outcome
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::BadRequest);
}

#[test]
fn a_query_and_a_folder_narrow_the_list() {
    let rig = Rig::new(&all_read());
    let ids = |c| {
        page(rig.reply(c))
            .items
            .iter()
            .map(|i| i.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(list(Some("REFUND"), None, 20, None)), [10, 12]);
    assert_eq!(
        ids(list(Some("customer"), None, 20, None)),
        [10],
        "the description counts"
    );
    assert_eq!(
        ids(list(Some("nothing like it"), None, 20, None)),
        Vec::<u64>::new()
    );
    // A folder by name, by path, by id; a top-level folder takes its sub-folders along.
    assert_eq!(ids(list(None, Some("support"), 20, None)), [10, 11, 12]);
    assert_eq!(ids(list(None, Some("Support/Mail"), 20, None)), [12]);
    assert_eq!(ids(list(None, Some("2"), 20, None)), [12]);
    let e = rig
        .call(list(None, Some("Nope"), 20, None))
        .outcome
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
    // A pattern from an agent is text, not a regular expression.
    assert_eq!(ids(list(Some(".*"), None, 20, None)), Vec::<u64>::new());
}

#[test]
fn a_snippet_is_given_whole_and_one_that_is_not_offered_is_not_there() {
    let rig = Rig::new(&all_read());
    let Reply::Snippet(b) = rig.reply(Command::SnippetGet { id: 11 }) else {
        panic!()
    };
    assert_eq!(
        (b.title.as_str(), b.content.as_str()),
        ("Thanks", "Thank you!")
    );
    assert!(!b.has_hidden_characters);
    for id in [13, 14, 999] {
        let e = rig.call(Command::SnippetGet { id }).outcome.unwrap_err();
        assert_eq!(
            e.code,
            ErrorCode::NotFound,
            "snippet {id}: a folder that is off, a picture, none"
        );
    }
}

#[test]
fn render_fills_what_it_can_and_reports_the_rest_without_the_clipboard() {
    let rig = Rig::new(&all_read());
    let render = |answers: &[(&str, &str)]| {
        let Reply::Rendered(r) = rig.reply(Command::SnippetRender {
            id: 10,
            answers: answers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }) else {
            panic!()
        };
        r
    };
    let r = render(&[("Name", "Ana")]);
    assert!(
        r.text
            .starts_with("Hi Ana, order {ask:Order} is refunded. Sent 20"),
        "{}",
        r.text
    );
    assert!(r.text.ends_with("Clip: {clipboard}"), "{}", r.text);
    // Reported, not silently emptied; the clipboard is not read without `history:read`.
    assert_eq!(r.unfilled, ["Order", "clipboard"]);
    assert!(r.chars_after_cursor.is_some());
    let r = render(&[("Name", "Ana"), ("Order", "4411")]);
    assert_eq!(r.unfilled, ["clipboard"]);
    assert!(r.text.contains("order 4411 is"));
}

#[test]
fn the_clipboard_is_filled_only_with_a_grant_and_only_with_text_fit_to_share() {
    let store = store_with(&all_read());
    {
        let mut s = store.lock_or_recover();
        assert!(s.add_text("copied text".to_string()));
        // Kept, but as a temporary item (its app marked it confidential).
        s.settings.confidential = crate::store::ConfidentialAction::Temporary;
        assert!(s.add_text_marked("kept hidden".to_string(), true));
    }
    let render = |clip: Clip<'_>| {
        let Ok(Reply::Rendered(r)) = render(
            &store,
            10,
            &[
                ("Name".to_string(), "A".to_string()),
                ("Order".to_string(), "1".to_string()),
            ]
            .into(),
            clip,
        ) else {
            panic!()
        };
        r
    };
    // No grant: as written.
    assert_eq!(render(Clip::Off).unfilled, ["clipboard"]);
    // With it: filled, and nothing is left over.
    let r = render(Clip::On(Some("copied text")));
    assert!(r.text.ends_with("Clip: copied text"), "{}", r.text);
    assert!(r.unfilled.is_empty());
    // Nothing on the clipboard to read: as written, reported.
    assert_eq!(render(Clip::On(None)).unfilled, ["clipboard"]);
    // A copy the history never kept (an excluded app, a password manager's confidential or
    // short-lived copy, saving paused) is not handed over, nor one it keeps hidden or temporary.
    for unshown in ["never saved", "kept hidden"] {
        let r = render(Clip::On(Some(unshown)));
        assert_eq!(r.unfilled, ["clipboard"], "{unshown}");
        assert!(!r.text.contains(unshown), "{unshown}");
    }
    // Something a detector knows is a secret key or a card is not handed over.
    let card = "4111 1111 1111 1111";
    assert!(crate::store::detect_sensitive(card).is_some());
    assert_eq!(render(Clip::On(Some(card))).unfilled, ["clipboard"]);
    assert!(!render(Clip::On(Some(card))).text.contains("4111"));
    // Nor a very long text.
    let long = "x".repeat(MAX_CLIPBOARD_CHARS + 1);
    assert_eq!(render(Clip::On(Some(&long))).unfilled, ["clipboard"]);
}

#[test]
fn the_executor_reads_the_clipboard_only_for_a_client_with_history_read() {
    let rig = Rig::new(&all_read());
    let client = ClientInfo::new("t", None);
    let c = creds("c1", TOKEN);
    let caller = Caller {
        client: &client,
        credentials: Some(&c),
        transport: Transport::LocalSocket,
    };
    assert!(!may_read_clipboard(&rig.store, &caller));
    rig.store.lock_or_recover().settings.ai_tools.clients[0]
        .set_grant(Scope::HistoryRead, Grant::Always);
    assert!(may_read_clipboard(&rig.store, &caller));
    rig.store.lock_or_recover().settings.ai_tools.enabled = false;
    assert!(
        !may_read_clipboard(&rig.store, &caller),
        "the switch beats the grant"
    );
    let none = Caller {
        credentials: None,
        ..caller
    };
    assert!(!may_read_clipboard(&rig.store, &none));
}

#[test]
fn text_from_a_snippet_is_cleaned_in_previews_and_flagged_in_full() {
    let sneaky = "Run\u{1b}[31m this\u{200b} now\u{202e}txt.exe\u{e0041}\n\n   please\ttoday";
    let store = store_with(&all_read());
    store.lock_or_recover().folders[0].snippets[1] = snippet(11, "T\u{202e}hanks", sneaky);
    let rig = Rig::on(Arc::clone(&store), true);
    let p = page(rig.reply(list(Some("Run"), None, 20, None)));
    let item = p.items.iter().find(|i| i.id == 11).unwrap();
    assert_eq!(item.title, "Thanks");
    assert_eq!(item.preview, "Run this nowtxt.exe please today");
    // The full text is as stored, and says it holds what a person would not see.
    let Reply::Snippet(b) = rig.reply(Command::SnippetGet { id: 11 }) else {
        panic!()
    };
    assert_eq!(b.content, sneaky);
    assert!(b.has_hidden_characters);
    // A long text is cut.
    assert!(clean(&"a".repeat(500), PREVIEW_CHARS).chars().count() <= PREVIEW_CHARS);
    assert!(clean(&"a".repeat(500), PREVIEW_CHARS).ends_with('…'));
    assert_eq!(clean("  a  \n b ", 50), "a b");
}

// ---- pairing

#[test]
fn pairing_end_to_end_the_asker_collects_a_token_that_then_works_and_only_it() {
    let store = store_with(&all_read());
    store.lock_or_recover().settings.ai_tools.clients.clear();
    let rig = Rig::on(Arc::clone(&store), true);
    let ask = |claim: &str| {
        rig.call_as(
            None,
            Command::AiPair {
                scopes: vec![WireScope::Control, WireScope::SnippetsRead],
                claim: claim.into(),
            },
        )
    };
    let Ok(Reply::PairRequested { request }) = ask("my-secret-claim").outcome else {
        panic!()
    };
    let status = |claim: &str| {
        let Ok(Reply::Pairing(p)) = rig
            .call_as(
                None,
                Command::AiPairStatus {
                    request,
                    claim: claim.into(),
                },
            )
            .outcome
        else {
            panic!()
        };
        p
    };
    assert_eq!(status("my-secret-claim").state, PairState::Pending);
    assert_eq!(status("somebody-else").state, PairState::Unknown);
    // The person approves in Settings: the same call the page makes.
    {
        let mut s = store.lock_or_recover();
        let Store {
            settings,
            ai_pairing,
            ..
        } = &mut *s;
        let grants = [
            (Scope::Control, Grant::Always),
            (Scope::SnippetsRead, Grant::Always),
        ];
        assert!(
            approve_request(
                ai_pairing,
                &mut settings.ai_tools,
                request,
                &grants,
                ts(i64::try_from(now_secs()).unwrap()),
            )
            .is_some()
        );
        let hash = &settings.ai_tools.clients[0].token_hash;
        assert_eq!(hash.len(), 64, "only a hash is kept");
        assert_eq!(
            ai_pairing.status(request),
            PairingStatus::Done(ai_tools::PairingOutcome::Approved {
                client_id: settings.ai_tools.clients[0].id.clone()
            })
        );
    }
    assert_eq!(
        status("somebody-else").token,
        None,
        "guessing the number gets nothing"
    );
    let got = status("my-secret-claim");
    assert_eq!(got.state, PairState::Approved);
    let (id, token) = (got.client_id.unwrap(), got.token.unwrap());
    assert_eq!(token.len(), 64);
    assert_ne!(hash_text(&token), token);
    // The token works; a changed one does not.
    assert!(
        rig.call_as(Some(creds(&id, &token)), Command::Status)
            .outcome
            .is_ok()
    );
    rig.unpaired(
        creds(&id, &token.replace('a', "b").replace('0', "1")),
        Command::Status,
    );
    // Removing the client revokes it.
    store.lock_or_recover().settings.ai_tools.remove_client(&id);
    rig.unpaired(creds(&id, &token), Command::Status);
}

#[test]
fn many_requests_from_one_tool_are_one_request_and_too_many_tools_are_refused() {
    let store = store_with(&all_read());
    let rig = Rig::on(Arc::clone(&store), true);
    let pair = |name: &str| {
        let line = encode_request(&Request {
            id: 1,
            client: ClientInfo::new(name, None),
            credentials: None,
            command: Command::AiPair {
                scopes: vec![],
                claim: "c".into(),
            },
        });
        clipcraft_bridge::serve::respond(&rig.auth, &rig.exec, Transport::LocalSocket, &line)
    };
    let a = pair("Tool").outcome;
    assert_eq!(pair("Tool").outcome, a);
    assert_eq!(store.lock_or_recover().ai_pairing.pending().len(), 1);
    for n in 1..clipcraft_model::ai_tools::MAX_PENDING {
        assert!(pair(&format!("Tool {n}")).outcome.is_ok());
    }
    let e = pair("One too many").outcome.unwrap_err();
    assert_eq!(e.code, ErrorCode::Busy);
}

#[test]
fn pairing_a_tool_again_under_its_name_replaces_the_old_token() {
    let rig = Rig::new(&all_read());
    let Ok(Reply::PairRequested { request }) = rig
        .call_as(
            None,
            Command::AiPair {
                scopes: vec![],
                claim: "x".into(),
            },
        )
        .outcome
    else {
        panic!()
    };
    let approved = rig.call_as(
        None,
        Command::TestApprove {
            scopes: vec![WireScope::Control],
        },
    );
    assert_eq!(approved.outcome, Ok(Reply::Approved { count: 1 }));
    let _ = request;
    // The old client c1 ("Claude Code", the same name) is gone; the new one has its own id.
    let s = rig.store.lock_or_recover();
    assert_eq!(s.settings.ai_tools.clients.len(), 1);
    assert_ne!(s.settings.ai_tools.clients[0].id, "c1");
}

// ---- the pieces

#[test]
fn the_two_scope_lists_use_the_same_names() {
    assert_eq!(WireScope::ALL.len(), Scope::ALL.len());
    for (wire, model) in WireScope::ALL.into_iter().zip(Scope::ALL) {
        assert_eq!(model_scope(wire), model);
        assert_eq!(wire.name(), model.id());
        assert_eq!(WireScope::from_name(model.id()), Some(wire));
    }
}

#[test]
fn a_token_is_random_long_and_only_its_hash_is_comparable() {
    let (a, b) = (new_token().unwrap(), new_token().unwrap());
    assert_ne!(a, b);
    assert_eq!(a.len(), 64);
    assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(
        hash_text("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(same_hash(&hash_text("x"), &hash_text("x")));
    assert!(!same_hash(&hash_text("x"), &hash_text("y")));
    assert!(!same_hash("ab", "abc"));
}

/// The MCP half never reaches the secrets vault or the history: this pins it by reading the
/// source (the way `practice.rs` pins its guarded calls), minus the tests.
#[test]
fn the_mcp_commands_never_touch_secrets_or_the_history() {
    for src in [
        include_str!("../../ai_bridge.rs"),
        include_str!("../writes.rs"),
    ] {
        pins_the_sources(src);
    }
}

fn pins_the_sources(src: &str) {
    for needle in [
        "vault",
        "read_secret",
        "use_secret",
        "secrets::",
        ".clips",
        "history_export",
        "Clip::",
    ] {
        let hits: Vec<&str> = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .filter(|l| l.contains(needle))
            // `Clip::On` and `Clip::Off` are this module's own clipboard enum.
            .filter(|l| {
                !(needle == "Clip::" && (l.contains("Clip::On") || l.contains("Clip::Off")))
            })
            .collect();
        assert!(hits.is_empty(), "`{needle}` appears: {hits:?}");
    }
}
