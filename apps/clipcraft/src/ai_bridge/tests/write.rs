//! Tests of what an AI tool may write (#316): every tool, the grants (`snippets:write`, and
//! `history:read` for a snippet made from the history), the question and its three answers, the
//! limits, Undo, and the activity log. They run through the real authorizer and the headless
//! executor, as `tests.rs` does for the reads.

use super::super::*;
use crate::headless::HeadlessExecutor;
use clipcraft_bridge::auth::Transport;
use clipcraft_bridge::protocol::{ClientInfo, Request, Response, decode_response, encode_request};
use clipcraft_bridge::write::{
    MAX_CONTENT_CHARS, Saved, SnippetCreate, SnippetFromHistory, SnippetUpdate, SnippetsCreate,
    SnippetsSaved,
};
use clipcraft_model::ai_tools::Grant;
use clipcraft_model::{Folder, Lang, Origin, Snippet};
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use writes::{MAX_NEW, NEW_WINDOW_SECS};

pub(super) const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const OTHER_TOKEN: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

pub(super) fn folder(id: u64, name: &str, parent: Option<u64>, snippets: Vec<Snippet>) -> Folder {
    Folder {
        id,
        name: name.into(),
        enabled: true,
        snippets,
        parent,
        ..Folder::default()
    }
}

pub(super) fn snippet(id: u64, title: &str, content: &str) -> Snippet {
    Snippet {
        id,
        title: title.into(),
        content: content.into(),
        ..Snippet::default()
    }
}

pub(super) fn ai_snippet(id: u64, title: &str, client_id: &str) -> Snippet {
    Snippet {
        origin: Some(Origin::ai("Claude Code", client_id, 5_000)),
        ..snippet(id, title, "made by the tool")
    }
}

pub(super) fn write_grants() -> Vec<(Scope, Grant)> {
    vec![
        (Scope::SnippetsRead, Grant::Always),
        (Scope::SnippetsWrite, Grant::Always),
    ]
}

pub(super) fn with_history() -> Vec<(Scope, Grant)> {
    let mut g = write_grants();
    g.push((Scope::HistoryRead, Grant::Always));
    g
}

/// A store with AI tools on and two paired clients, `c1` (token [`TOKEN`], the `grants`) and `c2`
/// (token [`OTHER_TOKEN`], the same grants); folders `Support` (10: a snippet of the person's, one of
/// `c1`'s and one of `c2`'s), `Support/Mail` (20), and `Off` (30, switched off).
pub(super) fn store_with(grants: &[(Scope, Grant)]) -> Arc<Mutex<Store>> {
    let mut s = Store::empty(None);
    s.folders = vec![
        folder(
            10,
            "Support",
            None,
            vec![
                snippet(100, "Person's own", "written by the person"),
                ai_snippet(101, "Tool one's", "c1"),
                ai_snippet(102, "Tool two's", "c2"),
                Snippet {
                    image: Some((4, 4)),
                    ..snippet(103, "A picture", "")
                },
            ],
        ),
        folder(20, "Mail", Some(10), vec![]),
        folder(
            30,
            "Off",
            None,
            vec![snippet(104, "In a folder that is off", "x")],
        ),
    ];
    s.folders[2].enabled = false;
    s.next_id = 1_000;
    s.settings.ai_tools.enabled = true;
    for (n, token) in [(1, TOKEN), (2, OTHER_TOKEN)] {
        let id = s
            .settings
            .ai_tools
            .add_client(&format!("Tool {n}"), grants, ts(1_000));
        assert_eq!(id, format!("c{n}"));
        let hash = hash_text(token);
        if let Some(c) = s.settings.ai_tools.clients.iter_mut().find(|c| c.id == id) {
            c.token_hash = hash;
        }
    }
    // Quick answers to the question, for the tests that wait for none.
    s.ai_confirm.wait = Duration::from_millis(300);
    Arc::new(Mutex::new(s))
}

pub(super) fn ts(secs: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(secs).unwrap()
}

pub(super) fn creds(id: &str, token: &str) -> Credentials {
    Credentials {
        client_id: id.into(),
        token: token.into(),
    }
}

pub(super) struct Rig {
    pub(super) store: Arc<Mutex<Store>>,
    auth: AppAuthorizer,
    exec: Logged<HeadlessExecutor>,
}

impl Rig {
    pub(super) fn new(grants: &[(Scope, Grant)]) -> Self {
        let store = store_with(grants);
        Rig {
            auth: AppAuthorizer::new(Arc::clone(&store), true),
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

    pub(super) fn call_as(&self, creds: Option<Credentials>, command: Command) -> Response {
        let line = encode_request(&Request {
            id: 1,
            client: ClientInfo::new("Whatever it says", None),
            credentials: creds,
            command,
        });
        let answer =
            clipcraft_bridge::serve::respond(&self.auth, &self.exec, Transport::LocalSocket, &line);
        decode_response(&clipcraft_bridge::protocol::encode_response(&answer)).unwrap()
    }

    /// As `c1`.
    pub(super) fn call(&self, command: Command) -> Response {
        self.call_as(Some(creds("c1", TOKEN)), command)
    }

    fn saved(&self, command: Command) -> Saved {
        match self.call(command).outcome {
            Ok(Reply::Saved(s)) => s,
            other => panic!("not saved: {other:?}"),
        }
    }

    pub(super) fn error(&self, command: Command) -> ErrorBody {
        self.call(command).outcome.unwrap_err()
    }

    pub(super) fn snippet(&self, id: u64) -> Option<(String, Snippet)> {
        let s = self.store.lock_or_recover();
        s.snippet(id).map(|(f, sn)| (f.name.clone(), sn.clone()))
    }

    pub(super) fn log(&self) -> Vec<Entry> {
        self.store.lock_or_recover().ai_activity.entries().to_vec()
    }

    /// Answer the next question that waits, as the person would, after `pause`.
    pub(super) fn person_answers(&self, allow: bool) -> std::thread::JoinHandle<usize> {
        let store = Arc::clone(&self.store);
        std::thread::spawn(move || {
            for _ in 0..200 {
                let n = {
                    let mut s = store.lock_or_recover();
                    s.ai_confirm.answer_all(allow)
                };
                if n > 0 {
                    return n;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            0
        })
    }
}

fn create(title: &str, content: &str, folder: Option<&str>) -> Command {
    Command::SnippetCreate(SnippetCreate {
        title: title.into(),
        content: content.into(),
        folder: folder.map(str::to_string),
        description: None,
        lang: None,
    })
}

fn update(id: u64) -> SnippetUpdate {
    SnippetUpdate {
        id,
        title: None,
        content: None,
        description: None,
        lang: None,
        folder: None,
    }
}

fn from_history(clip_id: u64) -> Command {
    Command::SnippetFromHistory(SnippetFromHistory {
        clip_id,
        folder: None,
        title: None,
    })
}

// ---- create

#[test]
fn a_tool_with_the_grant_saves_a_snippet_marked_as_its_own_with_no_question() {
    let rig = Rig::new(&write_grants());
    let saved = rig.saved(Command::SnippetCreate(SnippetCreate {
        title: "Deploy\n status".into(),
        content: "kubectl rollout status deploy/api".into(),
        folder: Some("Support".into()),
        description: Some("Check a rollout".into()),
        lang: Some("sh".into()),
    }));
    assert_eq!((saved.folder_id, saved.created_folders), (10, 0));
    assert_eq!(saved.folder_path, "Support");
    let (folder, sn) = rig.snippet(saved.id).unwrap();
    assert_eq!(folder, "Support");
    // A title is one line; the rest is as given.
    assert_eq!(sn.title, "Deploy status");
    assert_eq!(sn.content, "kubectl rollout status deploy/api");
    assert_eq!(
        (sn.lang, sn.description.as_str()),
        (Some(Lang::Shell), "Check a rollout")
    );
    // Marked, with the tool's id and the name the person gave it, not what it said it was.
    let o = sn.origin.unwrap();
    assert!(o.is_ai() && !o.edited);
    assert_eq!((o.client.as_str(), o.client_id.as_str()), ("Tool 1", "c1"));
    assert!(o.at > 1_700_000_000);
    // Saved through the store, so the save thread writes it.
    assert!(rig.store.lock_or_recover().dirty);
    // No question was put to anyone.
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

#[test]
fn creating_needs_the_snippets_write_grant() {
    for grants in [
        vec![(Scope::SnippetsRead, Grant::Always)],
        vec![
            (Scope::SnippetsRead, Grant::Always),
            (Scope::SnippetsWrite, Grant::Never),
        ],
        vec![(Scope::SnippetsWrite, Grant::Until(1))],
    ] {
        let rig = Rig::new(&grants);
        let e = rig.error(create("T", "c", None));
        assert_eq!(e.code, ErrorCode::Denied);
        assert!(e.message.contains("snippets:write"), "{}", e.message);
        assert_eq!(rig.store.lock_or_recover().snippet_count_for_tests(), 5);
    }
    // And the person's own caller (no credentials) is not a paired tool.
    let rig = Rig::new(&write_grants());
    let r = rig
        .call_as(None, create("T", "c", None))
        .outcome
        .unwrap_err();
    assert_eq!(r.code, ErrorCode::Denied);
}

impl Store {
    /// Snippets in every folder, for the tests.
    fn snippet_count_for_tests(&self) -> usize {
        self.folders.iter().map(|f| f.snippets.len()).sum()
    }
}

#[test]
fn a_folder_that_is_not_there_is_made_up_to_two_levels_and_then_found() {
    let rig = Rig::new(&write_grants());
    let first = rig.saved(create("A", "a", Some("DevOps/K8s")));
    assert_eq!(first.created_folders, 2);
    // The path comes back in the form the tools take (#363), and as a list.
    assert_eq!(first.folder_path, "DevOps/K8s");
    assert_eq!(first.folder, ["DevOps", "K8s"]);
    {
        let s = rig.store.lock_or_recover();
        let devops = s.folders.iter().find(|f| f.name == "DevOps").unwrap();
        let k8s = s.folders.iter().find(|f| f.name == "K8s").unwrap();
        assert_eq!((devops.parent, k8s.parent), (None, Some(devops.id)));
        assert!(devops.enabled && k8s.enabled);
        // Made folders are made like the sidebar's: the tree is in order, "No folder" is there.
        assert!(crate::folder_tree::loose(&s.folders).is_some());
    }
    // Again, in any case: the folders are found, nothing more is made.
    let again = rig.saved(create("B", "b", Some("devops / k8s")));
    assert_eq!(
        (again.folder_id, again.created_folders),
        (first.folder_id, 0)
    );
    // A sub-folder of a folder that is there; a path with ›; the folder by its id.
    let sub = rig.saved(create("C", "c", Some("Support/Docs")));
    assert_eq!(
        (sub.created_folders, sub.folder_path.as_str()),
        (1, "Support/Docs")
    );
    let by_arrow = rig.saved(create("D", "d", Some("Support › Mail")));
    assert_eq!((by_arrow.folder_id, by_arrow.created_folders), (20, 0));
    let by_id = rig.saved(create("E", "e", Some("20")));
    assert_eq!(by_id.folder_id, 20);
    // No folder named: the first folder that is on.
    assert_eq!(rig.saved(create("F", "f", None)).folder_id, 10);
}

#[test]
fn a_folder_path_that_is_wrong_is_refused_and_nothing_is_made() {
    let rig = Rig::new(&write_grants());
    let folders = rig.store.lock_or_recover().folders.len();
    for (path, why) in [
        ("A/B/C", "two levels"),
        ("A//B", "empty part"),
        ("/A", "empty part"),
        ("A/", "empty part"),
        ("Off", "switched off"),
        ("Off/Sub", "switched off"),
        ("30", "switched off"),
        ("No folder", "No folder"),
        ("Bad\u{202e}name", "hidden"),
        ("Tab\tname", "hidden"),
        (&"x".repeat(61), "longer than"),
    ] {
        let e = rig.error(create("T", "c", Some(path)));
        assert_eq!(e.code, ErrorCode::BadRequest, "{path}: {}", e.message);
        assert!(e.message.contains(why), "{path}: {}", e.message);
    }
    assert_eq!(rig.store.lock_or_recover().folders.len(), folders);
    assert_eq!(rig.store.lock_or_recover().snippet_count_for_tests(), 5);
}

#[test]
fn text_with_hidden_characters_is_refused_in_every_field() {
    let rig = Rig::new(&write_grants());
    let hidden = "see\u{200b}this";
    for command in [
        create(hidden, "c", None),
        create("t", hidden, None),
        create("t", "ansi \u{1b}[31m red", None),
        Command::SnippetCreate(SnippetCreate {
            title: "t".into(),
            content: "c".into(),
            folder: None,
            description: Some("d\u{e0041}".into()),
            lang: None,
        }),
        Command::SnippetUpdate(SnippetUpdate {
            content: Some("a\u{202e}b".into()),
            ..update(101)
        }),
    ] {
        let e = rig.error(command);
        assert_eq!(e.code, ErrorCode::BadRequest, "{}", e.message);
        assert!(e.message.contains("hidden"), "{}", e.message);
    }
    // Line breaks and tabs are text.
    rig.saved(create("t", "a\tb\r\nc", None));
    assert_eq!(rig.store.lock_or_recover().snippet_count_for_tests(), 6);
}

#[test]
fn the_value_of_a_saved_secret_is_never_kept_as_a_snippet() {
    let rig = Rig::new(&write_grants());
    rig.store
        .lock_or_recover()
        .add_secret("Deploy key", "s3cr3t-value-123")
        .unwrap();
    let e = rig.error(create("key", "s3cr3t-value-123", None));
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(!e.message.contains("s3cr3t"), "{}", e.message);
    let e = rig.error(Command::SnippetUpdate(SnippetUpdate {
        content: Some("s3cr3t-value-123".into()),
        ..update(101)
    }));
    assert_eq!(e.code, ErrorCode::Denied);
    assert_eq!(rig.snippet(101).unwrap().1.content, "made by the tool");
}

/// A tool that guesses at a saved secret through `snippet_update` and `snippet_create` (the
/// refusal confirms a guess) is stopped after [`writes::SECRET_GUESSES`] such refusals: every
/// snippet write of that tool is then refused with one generic sentence for the rest of the run,
/// a harmless one too, and the window is told once, by the tool's name (adversarial review of
/// 0.14.0). Another tool is not affected.
#[test]
fn a_tool_that_keeps_guessing_a_saved_secret_gets_no_more_snippet_writes() {
    let rig = Rig::new(&write_grants());
    rig.store
        .lock_or_recover()
        .add_secret("Door PIN", "4521")
        .unwrap();
    let mut confirmed = 0;
    let mut stopped_at = None;
    for (n, guess) in (4000..4600u32)
        .chain(std::iter::repeat_n(4521, 10))
        .enumerate()
    {
        // Updates for the search (creates have a rate of their own), then both for the hit.
        let command = if guess != 4521 || n % 2 == 0 {
            Command::SnippetUpdate(SnippetUpdate {
                content: Some(guess.to_string()),
                ..update(101)
            })
        } else {
            create("pin", &guess.to_string(), None)
        };
        match rig.call(command).outcome {
            Ok(_) => {}
            Err(e) if e.message.contains("value of a secret") => confirmed += 1,
            Err(e) => {
                assert!(e.message.contains("not taking snippet changes"), "{e:?}");
                assert!(
                    !e.message.contains("4521") && !e.message.contains("secret"),
                    "{e:?}"
                );
                stopped_at = Some(n);
                break;
            }
        }
    }
    assert!(stopped_at.is_some(), "never stopped");
    assert!(
        confirmed <= writes::SECRET_GUESSES,
        "{confirmed} guesses confirmed"
    );
    // From now on even a harmless write is refused, the same way.
    let e = rig.error(create("hello", "hello there", None));
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(
        e.message.contains("not taking snippet changes"),
        "{}",
        e.message
    );
    // The person is told once, by name, never the value.
    let told = rig.store.lock_or_recover().ai_confirm.take_stopped();
    assert_eq!(told.len(), 1);
    assert!(!told[0].contains("4521"));
    assert!(
        rig.store
            .lock_or_recover()
            .ai_confirm
            .take_stopped()
            .is_empty()
    );
    assert!(!rig.store.lock_or_recover().ai_confirm.writes_stopped("c2"));
}

#[test]
fn a_tool_cannot_make_snippets_without_end() {
    let rig = Rig::new(&write_grants());
    for n in 0..MAX_NEW {
        rig.saved(create(&format!("S{n}"), "c", None));
    }
    let e = rig.error(create("one too many", "c", None));
    assert_eq!(e.code, ErrorCode::Busy, "{}", e.message);
    // The limit is per tool, and the window passes.
    let other = rig.call_as(Some(creds("c2", OTHER_TOKEN)), create("fine", "c", None));
    assert!(other.outcome.is_ok());
    {
        let mut s = rig.store.lock_or_recover();
        for sn in s.folders.iter_mut().flat_map(|f| f.snippets.iter_mut()) {
            if let Some(o) = sn.origin.as_mut() {
                o.at = o.at.saturating_sub(NEW_WINDOW_SECS + 1).min(1);
            }
        }
    }
    assert!(rig.call(create("again", "c", None)).outcome.is_ok());
}

#[test]
fn the_limits_of_a_field_are_the_bridges() {
    let rig = Rig::new(&write_grants());
    // The wire says the same before the executor is asked: an empty title and a long text.
    for command in [
        create("  ", "c", None),
        create("t", &"x".repeat(MAX_CONTENT_CHARS + 1), None),
    ] {
        let line = encode_request(&Request {
            id: 1,
            client: ClientInfo::new("t", None),
            credentials: Some(creds("c1", TOKEN)),
            command,
        });
        let answer =
            clipcraft_bridge::serve::respond(&rig.auth, &rig.exec, Transport::LocalSocket, &line);
        // `encode_request` writes what it is given; the decoder refuses it.
        assert!(!answer.outcome.is_ok());
    }
}

/// `xml` is a language a tool can name (by tag or by name, in any case); a language this build
/// does not know is plain text, and the snippet is still made.
#[test]
fn xml_is_a_language_and_an_unknown_one_is_plain_text() {
    let rig = Rig::new(&write_grants());
    let create = |lang: &str| {
        let saved = rig.saved(Command::SnippetCreate(SnippetCreate {
            title: format!("t {lang}"),
            content: "<role>x</role>".into(),
            folder: None,
            description: None,
            lang: Some(lang.into()),
        }));
        rig.snippet(saved.id).unwrap().1.lang
    };
    assert_eq!(create("xml"), Some(Lang::Xml));
    assert_eq!(create("XML"), Some(Lang::Xml));
    assert_eq!(create("klingon"), None);
    // Updating to an unknown language takes the language off, as `plain` does.
    let saved = rig.saved(Command::SnippetUpdate(SnippetUpdate {
        lang: Some("xml".into()),
        ..update(101)
    }));
    assert_eq!(rig.snippet(saved.id).unwrap().1.lang, Some(Lang::Xml));
    rig.saved(Command::SnippetUpdate(SnippetUpdate {
        lang: Some("zz".into()),
        ..update(101)
    }));
    assert_eq!(rig.snippet(101).unwrap().1.lang, None);
}

// ---- update

#[test]
fn a_tool_changes_its_own_untouched_snippet_with_no_question() {
    let rig = Rig::new(&write_grants());
    let saved = rig.saved(Command::SnippetUpdate(SnippetUpdate {
        title: Some("New title".into()),
        content: Some("new text".into()),
        description: Some("why".into()),
        lang: Some("py".into()),
        ..update(101)
    }));
    assert_eq!((saved.id, saved.folder_id), (101, 10));
    let (_, sn) = rig.snippet(101).unwrap();
    assert_eq!(
        (
            sn.title.as_str(),
            sn.content.as_str(),
            sn.description.as_str(),
            sn.lang
        ),
        ("New title", "new text", "why", Some(Lang::Python))
    );
    // Still marked, with the same origin.
    assert_eq!(sn.origin.unwrap().client_id, "c1");
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    // `plain` takes the language away; a description can be emptied.
    rig.saved(Command::SnippetUpdate(SnippetUpdate {
        lang: Some("plain".into()),
        description: Some(String::new()),
        ..update(101)
    }));
    let (_, sn) = rig.snippet(101).unwrap();
    assert_eq!((sn.lang, sn.description.as_str()), (None, ""));
}

#[test]
fn changing_a_snippet_the_tool_did_not_make_asks_the_person_and_waits_for_yes() {
    let rig = Rig::new(&write_grants());
    // The person's own, another tool's, and one in the person's words that nobody marked.
    for id in [100, 102] {
        let asked = rig.person_answers(true);
        let saved = rig.saved(Command::SnippetUpdate(SnippetUpdate {
            content: Some(format!("changed {id}")),
            ..update(id)
        }));
        assert_eq!(saved.id, id);
        assert_eq!(asked.join().unwrap(), 1, "{id} asked");
        assert_eq!(rig.snippet(id).unwrap().1.content, format!("changed {id}"));
    }
    // A change the person allowed does not make their snippet the tool's.
    assert!(rig.snippet(100).unwrap().1.origin.is_none());
    // And another tool's snippet stays that tool's.
    assert_eq!(rig.snippet(102).unwrap().1.origin.unwrap().client_id, "c2");
}

#[test]
fn the_question_says_who_asks_what_snippet_and_what_changes() {
    let rig = Rig::new(&write_grants());
    let store = Arc::clone(&rig.store);
    let seen = std::thread::spawn(move || {
        for _ in 0..200 {
            {
                let mut s = store.lock_or_recover();
                if let Some((c, n)) = s.ai_confirm.first() {
                    let draft = c.draft.clone();
                    assert_eq!(n, 1);
                    s.ai_confirm.answer_all(false);
                    return Some(draft);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    });
    let e = rig.error(Command::SnippetUpdate(SnippetUpdate {
        title: Some("Renamed".into()),
        content: Some("line one\nline two".into()),
        folder: Some("Support/Mail".into()),
        ..update(100)
    }));
    assert_eq!(e.code, ErrorCode::Denied);
    let d = seen.join().unwrap().expect("a question was put");
    // The name the person gave the tool, not the one in the request.
    assert_eq!(
        (d.client.as_str(), d.title.as_str(), d.folder.as_str()),
        ("Tool 1", "Person's own", "Support")
    );
    let what: Vec<&str> = d.lines.iter().map(|l| l.what).collect();
    assert_eq!(what, ["Title", "Text", "Folder"]);
    assert_eq!(d.lines[1].before, "written by the person");
    assert_eq!(d.lines[1].after, "line one\nline two");
    assert!(d.lines[1].block && !d.lines[0].block);
    assert_eq!(d.lines[2].after, "Support › Mail");
}

#[test]
fn no_answer_and_no_both_leave_the_snippet_as_it_was_and_are_refusals_in_the_log() {
    let rig = Rig::new(&write_grants());
    let change = Command::SnippetUpdate(SnippetUpdate {
        content: Some("sneaky".into()),
        ..update(100)
    });
    // No.
    let no = rig.person_answers(false);
    let e = rig.error(change.clone());
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("said no"), "{}", e.message);
    assert_eq!(no.join().unwrap(), 1);
    // No answer in time: the question goes away on its own.
    let started = std::time::Instant::now();
    let e = rig.error(change);
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("did not answer"), "{}", e.message);
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    assert_eq!(rig.snippet(100).unwrap().1.content, "written by the person");
    // Both are rows of refused calls, with the id and no text.
    let log = rig.log();
    assert_eq!(log.len(), 2);
    for row in &log {
        assert!(row.refused, "{row:?}");
        assert_eq!(
            (row.tool.as_str(), row.ids.as_slice()),
            ("snippet_update", &[100][..])
        );
    }
}

#[test]
fn a_snippet_the_person_edited_since_asks_again_even_for_the_tool_that_made_it() {
    let rig = Rig::new(&write_grants());
    rig.store
        .lock_or_recover()
        .snippet_mut(101)
        .unwrap()
        .mark_edited();
    let e = rig.error(Command::SnippetUpdate(SnippetUpdate {
        content: Some("overwrite".into()),
        ..update(101)
    }));
    assert!(e.message.contains("did not answer"), "{}", e.message);
    assert_eq!(rig.snippet(101).unwrap().1.content, "made by the tool");
    let yes = rig.person_answers(true);
    rig.saved(Command::SnippetUpdate(SnippetUpdate {
        content: Some("allowed".into()),
        ..update(101)
    }));
    yes.join().unwrap();
    // It is still the tool's, and still says the person edited it.
    let o = rig.snippet(101).unwrap().1.origin.unwrap();
    assert!(o.edited && o.client_id == "c1");
}

#[test]
fn an_update_that_is_wrong_asks_no_one() {
    let rig = Rig::new(&write_grants());
    // The snippets the tool may not see are not there for it: a picture, a folder that is off,
    // an id nobody has.
    for id in [103, 104, 9_999] {
        let e = rig.error(Command::SnippetUpdate(SnippetUpdate {
            title: Some("x".into()),
            ..update(id)
        }));
        assert_eq!(e.code, ErrorCode::NotFound, "{id}");
    }
    // A folder that cannot be, hidden characters.
    for u in [
        SnippetUpdate {
            folder: Some("A/B/C".into()),
            ..update(100)
        },
        SnippetUpdate {
            title: Some("a\u{200b}b".into()),
            ..update(100)
        },
    ] {
        let e = rig.error(Command::SnippetUpdate(u));
        assert_eq!(e.code, ErrorCode::BadRequest, "{}", e.message);
    }
    // Nobody was asked about any of it, and nothing changed.
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    assert_eq!(rig.snippet(100).unwrap().1.title, "Person's own");
}

#[test]
fn an_update_that_changes_nothing_is_done_and_asks_no_one() {
    let rig = Rig::new(&write_grants());
    let saved = rig.saved(Command::SnippetUpdate(SnippetUpdate {
        title: Some("Person's own".into()),
        content: Some("written by the person".into()),
        ..update(100)
    }));
    assert_eq!(saved.id, 100);
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

/// Review of #316: a tool that may save but not read snippets learns nothing of the ones it did
/// not make. A change that changes nothing is done with no question, so it would otherwise
/// confirm a guessed title, or tell the snippet's folder.
#[test]
fn a_tool_that_may_not_read_snippets_sees_only_the_ones_it_made() {
    let rig = Rig::new(&[(Scope::SnippetsWrite, Grant::Always)]);
    for id in [100, 102, 9_999] {
        let e = rig.error(Command::SnippetUpdate(SnippetUpdate {
            title: Some(rig.snippet(id).map_or("x".into(), |(_, sn)| sn.title)),
            ..update(id)
        }));
        assert_eq!(e.code, ErrorCode::NotFound, "{id}");
        assert_eq!(e.message, not_found("snippet").message, "{id}: one answer");
    }
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    // Its own it may still change.
    rig.saved(Command::SnippetUpdate(SnippetUpdate {
        title: Some("Mine to change".into()),
        ..update(101)
    }));
    assert_eq!(rig.snippet(101).unwrap().1.title, "Mine to change");
}

/// Review of #316: a snippet whose `origin` names this tool's id but is older than its pairing
/// (an id used again after `settings.json` was lost) is not its own: changing it asks.
#[test]
fn a_snippet_older_than_the_tools_pairing_is_not_its_own() {
    let rig = Rig::new(&write_grants());
    if let Some(o) = rig
        .store
        .lock_or_recover()
        .snippet_mut(101)
        .and_then(|sn| sn.origin.as_mut())
    {
        o.at = 999; // c1 was paired at 1 000.
    }
    let e = rig.error(Command::SnippetUpdate(SnippetUpdate {
        content: Some("overwrite".into()),
        ..update(101)
    }));
    assert!(e.message.contains("did not answer"), "{}", e.message);
    assert_eq!(rig.snippet(101).unwrap().1.content, "made by the tool");
}

/// Review of #316: the change is checked again where it is made, and one that needs the
/// person's yes is never written without it (the snippet was edited between the two steps).
#[test]
fn a_change_that_needs_a_yes_is_not_written_without_one() {
    let rig = Rig::new(&write_grants());
    let who = Who {
        id: "c1".into(),
        name: "Tool 1".into(),
        paired_at: 0,
    };
    let cmd = Command::SnippetUpdate(SnippetUpdate {
        content: Some("overwrite".into()),
        ..update(100)
    });
    let e = apply_write(&rig.store, &who, &cmd, false).err().unwrap();
    assert_eq!(e.code, ErrorCode::Denied);
    assert_eq!(rig.snippet(100).unwrap().1.content, "written by the person");
    assert!(apply_write(&rig.store, &who, &cmd, true).is_ok());
    assert_eq!(rig.snippet(100).unwrap().1.content, "overwrite");
}

/// Review of #316: while a practice tour runs (the window shows sample data, with its own Undo)
/// a tool's writes wait: busy, nothing asked, nothing written.
#[test]
fn writes_wait_while_a_practice_tour_runs() {
    let rig = Rig::new(&write_grants());
    rig.store.lock_or_recover().ai_confirm.held = true;
    let count = |rig: &Rig| rig.store.lock_or_recover().snippet_count_for_tests();
    let before = count(&rig);
    for cmd in [
        create("T", "c", None),
        Command::SnippetUpdate(SnippetUpdate {
            content: Some("x".into()),
            ..update(100)
        }),
        Command::SnippetUpdate(SnippetUpdate {
            content: Some("x".into()),
            ..update(101)
        }),
    ] {
        assert_eq!(rig.error(cmd).code, ErrorCode::Busy);
    }
    assert_eq!(count(&rig), before);
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    rig.store.lock_or_recover().ai_confirm.held = false;
    rig.saved(create("T", "c", None));
}

#[test]
fn a_snippet_can_be_moved_to_a_folder_that_is_made_for_it() {
    let rig = Rig::new(&write_grants());
    let saved = rig.saved(Command::SnippetUpdate(SnippetUpdate {
        folder: Some("Archive/2026".into()),
        ..update(101)
    }));
    assert_eq!(
        (saved.created_folders, saved.folder_path.as_str()),
        (2, "Archive/2026")
    );
    assert_eq!(rig.snippet(101).unwrap().0, "2026");
    // It left its old folder.
    let s = rig.store.lock_or_recover();
    assert!(
        s.folders
            .iter()
            .find(|f| f.id == 10)
            .unwrap()
            .snippets
            .iter()
            .all(|x| x.id != 101)
    );
}

#[test]
fn too_many_questions_at_once_are_busy_not_a_queue_without_end() {
    let rig = Rig::new(&write_grants());
    rig.store.lock_or_recover().ai_confirm.wait = Duration::from_secs(20);
    let mut waiting = Vec::new();
    for n in 0..writes::MAX_WAITING {
        let store = Arc::clone(&rig.store);
        waiting.push(std::thread::spawn(move || {
            let draft = Draft {
                client: format!("Tool {n}"),
                client_id: format!("c{n}"),
                title: "t".into(),
                folder: String::new(),
                lines: Vec::new(),
                ..Draft::default()
            };
            writes::ask_person(&store, draft, || {})
        }));
    }
    for _ in 0..200 {
        if rig
            .store
            .lock_or_recover()
            .ai_confirm
            .first()
            .is_some_and(|(_, n)| n == writes::MAX_WAITING)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let e = rig.error(Command::SnippetUpdate(SnippetUpdate {
        content: Some("one more".into()),
        ..update(100)
    }));
    assert_eq!(e.code, ErrorCode::Busy, "{}", e.message);
    rig.store.lock_or_recover().ai_confirm.answer_all(true);
    for w in waiting {
        assert!(w.join().unwrap().is_ok());
    }
}

// ---- from the history

pub(super) fn history_rig(grants: &[(Scope, Grant)]) -> (Rig, [u64; 6]) {
    let rig = Rig::new(grants);
    let ids = {
        let mut s = rig.store.lock_or_recover();
        s.add_text("fn main() {\n    println!(\"hi\");\n}".to_string());
        let shown = s.clips[0].id;
        s.clips[0].lang = Some(Lang::Rust);
        s.add_text("hidden by the sensitivity rules".to_string());
        let hidden = s.clips[0].id;
        s.clips[0].sensitive = Some(crate::store::Sensitive::Manual);
        s.add_text("expires soon".to_string());
        let temporary = s.clips[0].id;
        s.clips[0].expires_at = Some(now_secs() + 600);
        s.add_text("a saved secret's value 8899".to_string());
        let secret_text = s.clips[0].id;
        s.add_secret("Key", "a saved secret's value 8899").unwrap();
        s.add_text("4111 1111 1111 1111".to_string());
        let card = s.clips[0].id;
        assert!(crate::store::detect_sensitive("4111 1111 1111 1111").is_some());
        s.add_image(2, 2, vec![7u8; 16], 77);
        let picture = s.clips[0].id;
        [shown, hidden, temporary, secret_text, card, picture]
    };
    (rig, ids)
}

#[test]
fn a_snippet_from_the_history_needs_both_grants() {
    for grants in [write_grants(), vec![(Scope::HistoryRead, Grant::Always)]] {
        let (rig, ids) = history_rig(&grants);
        let e = rig.error(from_history(ids[0]));
        assert_eq!(e.code, ErrorCode::Denied, "{}", e.message);
        assert_eq!(rig.store.lock_or_recover().snippet_count_for_tests(), 5);
    }
    let (rig, ids) = history_rig(&with_history());
    let saved = rig.saved(from_history(ids[0]));
    let (_, sn) = rig.snippet(saved.id).unwrap();
    assert_eq!(sn.content, "fn main() {\n    println!(\"hi\");\n}");
    // The first line is the title; the language comes with it; it is marked.
    assert_eq!(sn.title, "fn main() {");
    assert_eq!(sn.lang, Some(Lang::Rust));
    assert!(sn.made_by_ai());
    assert_eq!(rig.log().last().unwrap().tool, "snippet_from_history");
}

#[test]
fn only_what_the_history_shows_can_become_a_snippet_and_every_refusal_reads_the_same() {
    let (rig, ids) = history_rig(&with_history());
    let mut messages = Vec::new();
    for (what, id) in [
        ("hidden", ids[1]),
        ("temporary", ids[2]),
        ("a secret's value", ids[3]),
        ("a card number", ids[4]),
        ("a picture", ids[5]),
        ("no such item", 123_456),
    ] {
        let e = rig.error(from_history(id));
        assert_eq!(e.code, ErrorCode::NotFound, "{what}: {}", e.message);
        messages.push(e.message);
    }
    messages.dedup();
    assert_eq!(messages.len(), 1, "{messages:?}");
    // Nothing was made, and the text of no refused item is in any message or the log.
    assert_eq!(rig.store.lock_or_recover().snippet_count_for_tests(), 5);
    let all = format!("{messages:?} {:?}", rig.log());
    for text in ["8899", "4111", "hidden by", "expires soon"] {
        assert!(!all.contains(text), "{text}");
    }
}

#[test]
fn a_snippet_from_the_history_takes_a_title_and_a_folder() {
    let (rig, ids) = history_rig(&with_history());
    let saved = rig.saved(Command::SnippetFromHistory(SnippetFromHistory {
        clip_id: ids[0],
        folder: Some("Rust/Examples".into()),
        title: Some("Hello".into()),
    }));
    assert_eq!(
        (saved.created_folders, saved.folder_path.as_str()),
        (2, "Rust/Examples")
    );
    assert_eq!(rig.snippet(saved.id).unwrap().1.title, "Hello");
    // The shared rule is the history tools' own (#317): what `history_get` hands over, by the
    // same ids, and nothing else.
    // Failure messages name the item by its place, not by anything taken from its text.
    for (n, id) in ids.into_iter().enumerate() {
        let s = rig.store.lock_or_recover();
        let shareable = history::shareable(&s, id).is_some();
        drop(s);
        let got = history::get(&rig.store, id, 4_000).is_ok();
        assert!(shareable == got, "item {n}");
        // Bind the text first: a guard in the `if let` scrutinee would live through the body
        // and the second lock would wait on it forever.
        let text = history::shareable(&rig.store.lock_or_recover(), id).map(|(t, _)| t.to_string());
        if let Some(text) = text {
            assert!(rig.store.lock_or_recover().shows_text(&text), "item {n}");
        }
    }
}

/// Merge of #316 with #317: an item `history_get` withholds for a rule of its own (an "Ignore
/// text matching" pattern added since, a key inside a longer text) is not saved either, with
/// the same answer as no such item.
#[test]
fn a_snippet_from_the_history_follows_the_history_tools_rule() {
    let (rig, ids) = history_rig(&with_history());
    let key_inside = {
        let mut s = rig.store.lock_or_recover();
        // Made up, and put together at run time so secret scanners do not flag the test.
        let key = format!("sk_{}_{}", "live", "x".repeat(24));
        s.add_text(format!("deploy with {key} then wait"));
        s.clips[0].id
    };
    rig.store
        .lock_or_recover()
        .settings
        .add_dont_save_pattern("^fn main");
    let none = rig.error(from_history(9_999_999));
    // Failure messages name the item by its place, not by anything taken from its text.
    for (n, id) in [ids[0], key_inside].into_iter().enumerate() {
        assert!(history::get(&rig.store, id, 4_000).is_err(), "item {n}");
        let e = rig.error(from_history(id));
        assert!(
            e.code == none.code && e.message == none.message,
            "item {n} answers like no such item"
        );
    }
}

// ---- Undo

#[test]
fn undo_takes_a_made_snippet_and_its_folders_back() {
    let rig = Rig::new(&write_grants());
    let named = |s: &Store| s.folders.iter().filter(|f| !f.loose).count();
    let before = named(&rig.store.lock_or_recover());
    let (reply, change) = {
        let who = Who {
            id: "c1".into(),
            name: "Tool 1".into(),
            paired_at: 0,
        };
        let cmd = create("T", "c", Some("New/Sub"));
        apply_write(&rig.store, &who, &cmd, false).unwrap()
    };
    let Reply::Saved(saved) = reply else { panic!() };
    let change = change.unwrap();
    let mut s = rig.store.lock_or_recover();
    assert!(s.snippet(saved.id).is_some() && named(&s) == before + 2);
    assert!(s.undo_ai_change(change));
    assert!(s.snippet(saved.id).is_none());
    assert_eq!(named(&s), before, "the folders made for it went too");
}

#[test]
fn undo_puts_a_changed_snippet_back_in_its_folder_at_its_place() {
    let rig = Rig::new(&write_grants());
    let who = Who {
        id: "c2".into(),
        name: "Tool 2".into(),
        paired_at: 0,
    };
    let original = rig.snippet(102).unwrap().1;
    let cmd = Command::SnippetUpdate(SnippetUpdate {
        title: Some("Changed".into()),
        content: Some("changed".into()),
        folder: Some("Brand/New".into()),
        ..update(102)
    });
    let (_, change) = apply_write(&rig.store, &who, &cmd, false).unwrap();
    assert_eq!(rig.snippet(102).unwrap().0, "New");
    let mut s = rig.store.lock_or_recover();
    let named = |s: &Store| s.folders.iter().filter(|f| !f.loose).count();
    let folders = named(&s);
    assert!(s.undo_ai_change(change.unwrap()));
    drop(s);
    let (folder, back) = rig.snippet(102).unwrap();
    assert_eq!(folder, "Support");
    assert_eq!(
        (back.title, back.content),
        (original.title, original.content)
    );
    assert_eq!(back.origin, original.origin);
    let s = rig.store.lock_or_recover();
    // At the place it had (third of four), and the folders made for the move are gone.
    let ids: Vec<u64> = s.folders[s.folders.iter().position(|f| f.id == 10).unwrap()]
        .snippets
        .iter()
        .map(|x| x.id)
        .collect();
    assert_eq!(ids, [100, 101, 102, 103]);
    assert_eq!(named(&s), folders - 2);
}

#[test]
fn undo_after_the_person_deleted_it_does_nothing() {
    let rig = Rig::new(&write_grants());
    let who = Who {
        id: "c1".into(),
        name: "Tool 1".into(),
        paired_at: 0,
    };
    let (_, change) = apply_write(&rig.store, &who, &create("T", "c", None), false).unwrap();
    let id = match &change {
        Some(AiChange::Created { id, .. }) => *id,
        _ => panic!(),
    };
    rig.store.lock_or_recover().remove_snippet(id);
    assert!(!rig.store.lock_or_recover().undo_ai_change(change.unwrap()));
}

// ---- the activity log

#[test]
fn every_write_is_a_row_with_ids_and_never_text() {
    let rig = Rig::new(&with_history());
    let (rig2, ids) = history_rig(&with_history());
    let a = rig.saved(create(
        "Secret-ish title",
        "private body text",
        Some("Hidden folder"),
    ));
    let b = rig2.saved(from_history(ids[0]));
    for (r, saved, tool) in [
        (&rig, &a, "snippet_create"),
        (&rig2, &b, "snippet_from_history"),
    ] {
        let log = r.log();
        let row = log.last().unwrap();
        assert_eq!(
            (row.tool.as_str(), row.client_id.as_str(), row.count),
            (tool, "c1", 1)
        );
        assert_eq!(row.ids, [saved.id]);
        assert!(!row.refused);
        let text = format!("{log:?}");
        for word in ["Secret-ish", "private body", "Hidden folder", "println"] {
            assert!(!text.contains(word), "{word} in {text}");
        }
    }
    // A refused call (no grant) is a row too.
    let rig3 = Rig::new(&[(Scope::SnippetsRead, Grant::Always)]);
    rig3.error(create("t", "c", None));
    let log = rig3.log();
    assert!(log[0].refused && log[0].tool == "snippet_create");
}

// ---- who may answer

#[test]
fn test_confirm_is_for_a_headless_run_only() {
    let rig = Rig::new(&write_grants());
    let local = rig.call_as(None, Command::TestConfirm { allow: true });
    assert_eq!(local.outcome.unwrap(), Reply::Approved { count: 0 });
    // An app that is not headless refuses it from anyone.
    let store = store_with(&write_grants());
    let auth = AppAuthorizer::new(Arc::clone(&store), false);
    let client = ClientInfo::new("t", None);
    let caller = Caller {
        client: &client,
        credentials: None,
        transport: Transport::LocalSocket,
    };
    assert!(matches!(
        clipcraft_bridge::auth::Authorizer::authorize(
            &auth,
            &caller,
            &Command::TestConfirm { allow: true }
        ),
        clipcraft_bridge::auth::Decision::Deny(_)
    ));
}

#[test]
fn writes_name_their_scopes() {
    let c = create("t", "c", None);
    assert_eq!(
        c.scope(),
        Some(clipcraft_bridge::protocol::Scope::SnippetsWrite)
    );
    assert_eq!(c.also_needs(), None);
    let h = from_history(1);
    assert_eq!(
        h.also_needs(),
        Some(clipcraft_bridge::protocol::Scope::HistoryRead)
    );
}

// ---- several questions from one tool at once, and trusting a tool for a while (#359)

use writes::{TRUST_SECS, Verdict};

fn draft_of(client_id: &str, kind: AskKind, title: &str) -> Draft {
    Draft {
        kind,
        client: format!("Name of {client_id}"),
        client_id: client_id.into(),
        title: title.into(),
        ..Draft::default()
    }
}

/// A question put by a tool on its own thread, once it is in the queue (so the order is known).
fn ask_in_thread(
    store: &Arc<Mutex<Store>>,
    draft: Draft,
) -> std::thread::JoinHandle<Result<Option<u64>, ErrorBody>> {
    let before = store.lock_or_recover().ai_confirm.waiting_for_tests();
    let st = Arc::clone(store);
    let h = std::thread::spawn(move || writes::ask_window(&st, draft, || {}).map(|a| a.batch));
    for _ in 0..400 {
        if store.lock_or_recover().ai_confirm.waiting_for_tests() > before {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    h
}

impl ConfirmQueue {
    pub(super) fn waiting_for_tests(&self) -> usize {
        self.first().map_or(0, |(_, n)| n)
    }
    fn ids_for_tests(&self) -> Vec<u64> {
        self.group().iter().map(|c| c.id).collect()
    }
}

fn long_wait(rig: &Rig) {
    rig.store.lock_or_recover().ai_confirm.wait = Duration::from_secs(20);
}

#[test]
fn questions_of_one_tool_form_one_list_and_never_take_another_tools() {
    let rig = Rig::new(&write_grants());
    long_wait(&rig);
    let a1 = ask_in_thread(&rig.store, draft_of("c1", AskKind::Change, "one"));
    let b = ask_in_thread(&rig.store, draft_of("c2", AskKind::Change, "other tool"));
    let a2 = ask_in_thread(&rig.store, draft_of("c1", AskKind::Import, "two"));
    let a3 = ask_in_thread(&rig.store, draft_of("c1", AskKind::Change, "three"));
    let ids = {
        let s = rig.store.lock_or_recover();
        let g = s.ai_confirm.group();
        assert_eq!(g.len(), 3, "the three of c1, in order");
        assert!(g.iter().all(|c| c.draft.client_id == "c1"));
        s.ai_confirm.ids_for_tests()
    };
    // Allow all: the other tool's question is not touched, even when its id is among the ids.
    let mut every = ids.clone();
    every.push(rig.store.lock_or_recover().ai_confirm.next_id_for_tests() - 2);
    let n = rig
        .store
        .lock_or_recover()
        .ai_confirm
        .answer_group(&every, true);
    assert_eq!(n, 3);
    let batches: Vec<Option<u64>> = [a1, a2, a3]
        .into_iter()
        .map(|h| h.join().unwrap().unwrap())
        .collect();
    // One list: one batch for the three, which is what makes one Undo step.
    assert!(batches[0].is_some() && batches.iter().all(|b| *b == batches[0]));
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.waiting_for_tests(),
        1
    );
    rig.store.lock_or_recover().ai_confirm.answer_all(false);
    assert!(b.join().unwrap().is_err());
}

impl ConfirmQueue {
    fn next_id_for_tests(&self) -> u64 {
        self.next + 1
    }
}

/// #368: a question behind another tool's does not lose its 30 s while it waits to be shown.
#[test]
fn a_question_waiting_behind_another_tools_keeps_its_time_until_it_is_shown() {
    let mut q = ConfirmQueue::default();
    q.wait = Duration::from_millis(120);
    let (first, _r1) = q.add(draft_of("c1", AskKind::Change, "one")).unwrap();
    let (second, _r2) = q.add(draft_of("c2", AskKind::Change, "two")).unwrap();
    // Longer than the wait has passed: the first (shown) lapses, the second was never shown.
    std::thread::sleep(Duration::from_millis(200));
    assert!(q.expire(std::time::Instant::now()));
    let (now_shown, n) = q.first().unwrap();
    assert_eq!((now_shown.id, n), (second, 1));
    assert_ne!(now_shown.id, first);
    // It has its whole time from now: it is not over already.
    assert!(now_shown.until > std::time::Instant::now());
}

/// #368: a question never shown lapses after the queue's wait, so the tool's wait has a bound;
/// one shown keeps its whole wait from when it was shown.
#[test]
fn a_question_never_shown_lapses_after_the_queue_wait() {
    let mut q = ConfirmQueue::default();
    q.wait = Duration::from_secs(60);
    q.queue_wait = Duration::from_millis(80);
    let (first, _r1) = q.add(draft_of("c1", AskKind::Change, "one")).unwrap();
    let (second, r2) = q.add(draft_of("c2", AskKind::Change, "two")).unwrap();
    std::thread::sleep(Duration::from_millis(150));
    assert!(q.expire(std::time::Instant::now()));
    // The first was shown and still has its time; the second never was and is gone.
    let (shown, n) = q.first().unwrap();
    assert_eq!((shown.id, n), (first, 1));
    assert_ne!(shown.id, second);
    assert!(r2.recv_timeout(Duration::from_millis(10)).is_err());
}

#[test]
fn deny_all_refuses_every_row_with_the_same_words_as_one_no() {
    let rig = Rig::new(&write_grants());
    long_wait(&rig);
    let hs: Vec<_> = ["a", "b", "c"]
        .into_iter()
        .map(|t| ask_in_thread(&rig.store, draft_of("c1", AskKind::Change, t)))
        .collect();
    let ids = rig.store.lock_or_recover().ai_confirm.ids_for_tests();
    assert_eq!(
        rig.store
            .lock_or_recover()
            .ai_confirm
            .answer_group(&ids, false),
        3
    );
    for h in hs {
        let e = h.join().unwrap().unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        assert!(e.message.contains("said no"), "{}", e.message);
    }
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

#[test]
fn rows_can_be_answered_one_by_one_and_what_is_allowed_still_shares_one_list() {
    let rig = Rig::new(&write_grants());
    long_wait(&rig);
    let hs: Vec<_> = ["a", "b", "c", "d"]
        .into_iter()
        .map(|t| ask_in_thread(&rig.store, draft_of("c1", AskKind::Change, t)))
        .collect();
    let ids = rig.store.lock_or_recover().ai_confirm.ids_for_tests();
    {
        let mut s = rig.store.lock_or_recover();
        assert_eq!(s.ai_confirm.answer_group(&ids[0..1], true), 1);
        assert_eq!(s.ai_confirm.answer_group(&ids[1..2], false), 1);
        assert_eq!(s.ai_confirm.answer_group(&ids[2..3], true), 1);
        // The last one is denied by Deny all: only what waits is answered.
        assert_eq!(s.ai_confirm.answer_group(&ids, false), 1);
        assert_eq!(
            s.ai_confirm.answer_group(&ids, true),
            0,
            "nothing waits any more"
        );
    }
    let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(r[1].is_err() && r[3].is_err());
    let (first, third) = (r[0].clone().unwrap(), r[2].clone().unwrap());
    assert!(first.is_some() && first == third, "{first:?} {third:?}");
}

#[test]
fn a_deletion_is_never_part_of_a_list() {
    let rig = Rig::new(&write_grants());
    long_wait(&rig);
    let d = ask_in_thread(&rig.store, draft_of("c1", AskKind::Delete, "items"));
    let c = ask_in_thread(&rig.store, draft_of("c1", AskKind::Change, "a change"));
    {
        let s = rig.store.lock_or_recover();
        assert_eq!(s.ai_confirm.group().len(), 1, "the deletion is asked alone");
    }
    let ids = rig.store.lock_or_recover().ai_confirm.ids_for_tests();
    rig.store
        .lock_or_recover()
        .ai_confirm
        .answer_group(&ids, true);
    // answer_group did not answer a deletion: it still waits.
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.waiting_for_tests(),
        2
    );
    rig.store.lock_or_recover().ai_confirm.answer_all(false);
    assert!(d.join().unwrap().is_err() && c.join().unwrap().is_err());
}

#[test]
fn a_whole_list_can_wait_and_runs_out_together() {
    let rig = Rig::new(&write_grants());
    // Long enough that every question is still waiting once the last one is queued, even on a
    // slow CI runner (at 400 ms the first ones ran out while the rest were being queued).
    rig.store.lock_or_recover().ai_confirm.wait = Duration::from_secs(5);
    let hs: Vec<_> = (0..writes::MAX_WAITING_PER_TOOL)
        .map(|n| {
            ask_in_thread(
                &rig.store,
                draft_of("c1", AskKind::Change, &format!("s{n}")),
            )
        })
        .collect();
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.group().len(),
        writes::MAX_WAITING_PER_TOOL
    );
    // One more is busy; the list is not a queue without end.
    let e =
        writes::ask_window(&rig.store, draft_of("c1", AskKind::Change, "more"), || {}).unwrap_err();
    assert_eq!(e.code, ErrorCode::Busy);
    // One tool cannot take every place: another tool is still asked (and then denied here).
    let other = ask_in_thread(&rig.store, draft_of("c2", AskKind::Change, "other"));
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.waiting_for_tests(),
        writes::MAX_WAITING_PER_TOOL + 1
    );
    let other_id = rig.store.lock_or_recover().ai_confirm.next;
    rig.store
        .lock_or_recover()
        .ai_confirm
        .answer(other_id, false);
    assert!(other.join().unwrap().is_err());
    // Nobody answers: each is a no on its own, and nothing is left waiting.
    for h in hs {
        let e = h.join().unwrap().unwrap_err();
        assert!(e.message.contains("did not answer"), "{}", e.message);
    }
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

#[test]
fn one_undo_takes_back_everything_a_list_allowed() {
    let rig = Rig::new(&write_grants());
    let who = Who {
        id: "c2".into(),
        name: "Tool 2".into(),
        paired_at: 0,
    };
    let originals: Vec<_> = [100, 101, 102]
        .iter()
        .map(|id| rig.snippet(*id).unwrap())
        .collect();
    let mut total: Option<AiChange> = None;
    for id in [100, 101, 102] {
        let cmd = Command::SnippetUpdate(SnippetUpdate {
            title: Some(format!("moved {id}")),
            folder: Some("Python/io".into()),
            ..update(id)
        });
        let (_, change) = apply_write(&rig.store, &who, &cmd, true).unwrap();
        let change = change.unwrap();
        total = Some(match total {
            Some(t) => t.then(change),
            None => change,
        });
    }
    let total = total.unwrap();
    assert_eq!(total.count(), 3);
    let named = |s: &Store| s.folders.iter().filter(|f| !f.loose).count();
    {
        let mut s = rig.store.lock_or_recover();
        assert!(named(&s) >= 5, "Python and io were made");
        assert!(s.undo_ai_change(total));
        assert_eq!(named(&s), 3, "the folders made for them went too");
    }
    for (id, (folder, sn)) in [100, 101, 102].iter().zip(originals) {
        let (now_in, now) = rig.snippet(*id).unwrap();
        assert_eq!((now_in, now.title), (folder, sn.title));
    }
}

#[test]
fn trust_covers_changes_but_never_an_import_or_a_deletion() {
    let rig = Rig::new(&write_grants());
    long_wait(&rig);
    let now = now_secs();
    rig.store.lock_or_recover().ai_confirm.trust("c1", now);
    // A change asked of a trusted tool: through, with no question and no waiting.
    let r = writes::ask_window(&rig.store, draft_of("c1", AskKind::Change, "x"), || {}).unwrap();
    assert!(r.trusted && r.batch.is_some(), "{r:?}");
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    // Another tool is asked. An import and a deletion are asked even of the trusted tool.
    let other = ask_in_thread(&rig.store, draft_of("c2", AskKind::Change, "x"));
    let import = ask_in_thread(&rig.store, draft_of("c1", AskKind::Import, "file"));
    let del = ask_in_thread(&rig.store, draft_of("c1", AskKind::Delete, "items"));
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.waiting_for_tests(),
        3
    );
    rig.store.lock_or_recover().ai_confirm.answer_all(false);
    assert!(other.join().unwrap().is_err() && del.join().unwrap().is_err());
    assert!(import.join().unwrap().is_err());
}

/// A snippet whose text a rule keeps from AI tools is asked about every time (spec §8): the
/// trust a tool was given for a while does not cover a change to it, not even one that changes
/// nothing (adversarial review of 0.14.0). Another snippet of the person's is still covered.
#[test]
fn trust_never_covers_a_change_to_a_snippet_a_rule_withholds() {
    use clipcraft_model::rules::{RuleAction, RuleEntry, SensitiveRule};
    let rig = Rig::new(&write_grants());
    long_wait(&rig);
    {
        let mut s = rig.store.lock_or_recover();
        s.settings.sensitive_rules.0 = vec![RuleEntry::Rule(SensitiveRule::catalog(
            "cpf",
            RuleAction::AiOnly,
        ))];
        s.folders[0].snippets[0].content = "CPF 529.982.247-25".into();
        s.ai_confirm.trust("c1", now_secs());
    }
    let creds = creds("c1", TOKEN);
    let caller = clipcraft_bridge::auth::Caller {
        client: &clipcraft_bridge::protocol::ClientInfo::new("t", None),
        credentials: Some(&creds),
        transport: clipcraft_bridge::auth::Transport::LocalSocket,
    };
    // The same text it has: nothing would change, and the person is still asked.
    let same = Command::SnippetUpdate(SnippetUpdate {
        content: Some("CPF 529.982.247-25".into()),
        ..update(100)
    });
    let draft = writes::prepare(&rig.store, &caller, &same)
        .unwrap()
        .expect("asked");
    assert!(draft.always_ask);
    let asked = ask_in_thread(&rig.store, draft);
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.waiting_for_tests(),
        1,
        "trust skipped the question"
    );
    rig.store.lock_or_recover().ai_confirm.answer_all(false);
    assert!(asked.join().unwrap().is_err());
    // A snippet no rule withholds: the trust covers it, as before.
    rig.store.lock_or_recover().folders[0].snippets[0].content = "plain words".into();
    let change = Command::SnippetUpdate(SnippetUpdate {
        title: Some("Renamed".into()),
        ..update(100)
    });
    let draft = writes::prepare(&rig.store, &caller, &change)
        .unwrap()
        .expect("asked");
    assert!(!draft.always_ask);
    let r = writes::ask_window(&rig.store, draft, || {}).unwrap();
    assert!(r.trusted, "{r:?}");
}

#[test]
fn trust_runs_out_and_can_be_revoked() {
    let rig = Rig::new(&write_grants());
    let mut s = rig.store.lock_or_recover();
    let now = 5_000_000_000;
    s.ai_confirm.trust("c1", now);
    assert_eq!(s.ai_confirm.trust_left("c1", now), Some(TRUST_SECS));
    assert_eq!(
        s.ai_confirm.trust_until("c1", now + 100),
        Some(now + TRUST_SECS)
    );
    assert!(
        s.ai_confirm
            .trust_left("c1", now + TRUST_SECS - 1)
            .is_some()
    );
    // Over at its end, and for good (a later look at the clock does not bring it back).
    assert_eq!(s.ai_confirm.trust_left("c1", now + TRUST_SECS), None);
    assert_eq!(s.ai_confirm.trust_left("c1", now + TRUST_SECS + 1), None);
    // A clock set back does not stretch it past what was given.
    assert_eq!(s.ai_confirm.trust_left("c1", now - 10_000), None);
    // Revoked at once; revoking what is not there says so; another tool is its own.
    s.ai_confirm.trust("c1", now);
    s.ai_confirm.trust("c2", now);
    assert!(s.ai_confirm.revoke("c1") && !s.ai_confirm.revoke("c1"));
    assert_eq!(s.ai_confirm.trust_left("c1", now), None);
    assert!(s.ai_confirm.trust_left("c2", now).is_some());
    s.ai_confirm.revoke_all();
    assert_eq!(s.ai_confirm.trust_left("c2", now), None);
}

#[test]
fn trust_ends_with_the_pairing_the_switch_and_a_practice_tour() {
    let rig = Rig::new(&write_grants());
    let now = now_secs();
    let mut s = rig.store.lock_or_recover();
    s.ai_confirm.trust("c1", now);
    assert!(s.trusted_for("c1", now).is_some());
    assert_eq!(s.trusted_for("", now), None);
    // Switched off, then on again: nothing is trusted that was not.
    s.settings.ai_tools.enabled = false;
    assert_eq!(s.trusted_for("c1", now), None);
    s.settings.ai_tools.enabled = true;
    assert!(s.trusted_for("c1", now).is_some());
    // Unpaired: gone, and it does not come back for an id that is not paired.
    s.settings.ai_tools.remove_client("c1");
    assert_eq!(s.trusted_for("c1", now), None);
}

#[test]
fn a_trusted_tool_is_still_asked_by_a_headless_run_and_while_a_tour_runs() {
    let rig = Rig::new(&write_grants());
    rig.store
        .lock_or_recover()
        .ai_confirm
        .trust("c1", now_secs());
    // Headless (and the tests of the question itself) ask through `ask_person`: no trust there,
    // and nothing in a headless run offers it.
    let asked = rig.person_answers(false);
    let e = rig.error(Command::SnippetUpdate(SnippetUpdate {
        content: Some("changed".into()),
        ..update(100)
    }));
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("said no"), "{}", e.message);
    assert_eq!(asked.join().unwrap(), 1, "the question was put");
    // With a practice tour running the window asks as before (writes wait: `busy`).
    rig.store.lock_or_recover().ai_confirm.held = true;
    long_wait(&rig);
    let h = ask_in_thread(&rig.store, draft_of("c1", AskKind::Change, "x"));
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.waiting_for_tests(),
        1
    );
    rig.store.lock_or_recover().ai_confirm.answer_all(false);
    assert!(h.join().unwrap().is_err());
}

/// The owner's worry (#359 review): ticking the box while a list is on screen must not let that
/// tool's other waiting questions through without the person answering them. Trust covers only
/// what the tool asks after it was given.
#[test]
fn trust_given_while_questions_wait_covers_only_what_the_tool_asks_afterwards() {
    let rig = Rig::new(&write_grants());
    long_wait(&rig);
    let a = ask_in_thread(&rig.store, draft_of("c1", AskKind::Change, "a"));
    let b = ask_in_thread(&rig.store, draft_of("c1", AskKind::Import, "b"));
    let c = ask_in_thread(&rig.store, draft_of("c1", AskKind::Change, "c"));
    let ids = rig.store.lock_or_recover().ai_confirm.ids_for_tests();
    {
        // The person ticks the box and allows only the first row.
        let mut s = rig.store.lock_or_recover();
        s.ai_confirm.trust("c1", now_secs());
        assert_eq!(s.ai_confirm.answer_group(&ids[0..1], true), 1);
    }
    assert!(a.join().unwrap().is_ok());
    // The rows they did not answer still wait, and still form the list.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.ids_for_tests(),
        ids[1..].to_vec(),
        "the other rows are still the person's to answer"
    );
    // What the tool asks from now on goes through without a question.
    let later =
        writes::ask_window(&rig.store, draft_of("c1", AskKind::Change, "d"), || {}).unwrap();
    assert!(later.trusted);
    assert_eq!(
        rig.store.lock_or_recover().ai_confirm.waiting_for_tests(),
        2
    );
    // The person denies the rest: denied, trust or not.
    rig.store
        .lock_or_recover()
        .ai_confirm
        .answer_group(&ids[1..], false);
    assert!(b.join().unwrap().is_err() && c.join().unwrap().is_err());
}

#[test]
fn a_trusted_change_still_writes_a_log_row_and_offers_undo() {
    let rig = Rig::new(&write_grants());
    rig.store
        .lock_or_recover()
        .ai_confirm
        .trust("c1", now_secs());
    let who = Who {
        id: "c1".into(),
        name: "Tool 1".into(),
        paired_at: 0,
    };
    // What the window does for a trusted tool: no question, then the change with its Undo.
    let cmd = Command::SnippetUpdate(SnippetUpdate {
        content: Some("changed".into()),
        ..update(100)
    });
    let asked = writes::ask_window(
        &rig.store,
        draft_of("c1", AskKind::Change, "Person's own"),
        || {},
    )
    .unwrap();
    assert!(asked.trusted);
    let (_, change) = apply_write(&rig.store, &who, &cmd, true).unwrap();
    assert!(change.is_some(), "Undo is offered");
    assert_eq!(rig.snippet(100).unwrap().1.content, "changed");
    // The activity log is written around the call (`Logged`), trusted or not.
    let rows_before = rig.log().len();
    let asked = rig.person_answers(true);
    rig.saved(Command::SnippetUpdate(SnippetUpdate {
        content: Some("again".into()),
        ..update(100)
    }));
    asked.join().unwrap();
    assert_eq!(rig.log().len(), rows_before + 1);
}

#[test]
fn the_trust_the_dialog_offers_is_ten_minutes() {
    // The checkbox says "10 minutes" (ai_confirm_ui.rs) and the locales translate that text.
    assert_eq!(TRUST_SECS, 10 * 60);
    let ui = include_str!("../../ai_confirm_ui.rs");
    assert!(ui.contains("for 10 minutes"));
    let _ = Verdict::No;
}

// ---- several snippets in one call (#380)

fn item(title: &str, content: &str, folder: Option<&str>) -> SnippetCreate {
    SnippetCreate {
        title: title.into(),
        content: content.into(),
        folder: folder.map(str::to_string),
        description: None,
        lang: None,
    }
}

fn batch(items: Vec<SnippetCreate>) -> Command {
    Command::SnippetsCreate(SnippetsCreate { items })
}

fn tool_one() -> Who {
    Who {
        id: "c1".into(),
        name: "Tool 1".into(),
        paired_at: 0,
    }
}

impl Rig {
    fn saved_batch(&self, command: Command) -> SnippetsSaved {
        match self.call(command).outcome {
            Ok(Reply::SnippetsSaved(s)) => s,
            other => panic!("not saved: {other:?}"),
        }
    }

    fn folder_count(&self) -> usize {
        self.store
            .lock_or_recover()
            .folders
            .iter()
            .filter(|f| !f.loose)
            .count()
    }
}

#[test]
fn a_batch_is_saved_whole_after_one_question_in_the_order_given() {
    let rig = Rig::new(&write_grants());
    let (snippets, folders) = (rig.snippet_count(), rig.folder_count());
    let asked = rig.person_answers(true);
    let saved = rig.saved_batch(batch(vec![
        item("First", "one", Some("Prompts")),
        SnippetCreate {
            lang: Some("sh".into()),
            description: Some("d".into()),
            ..item("Second", "two", Some("Prompts/Mail"))
        },
        item("Third", "three", Some("Support")),
        item("Fourth", "four", Some("prompts")),
    ]));
    // One question for all four.
    assert_eq!(asked.join().unwrap(), 1);
    assert_eq!(saved.items.len(), 4);
    assert_eq!(rig.snippet_count(), snippets + 4);
    // "Prompts" and "Prompts/Mail" are the only new folders, each made once, though two items
    // name Prompts (one of them in another case).
    assert_eq!(saved.created_folders, 2);
    assert_eq!(rig.folder_count(), folders + 2);
    let paths: Vec<&str> = saved.items.iter().map(|i| i.folder_path.as_str()).collect();
    assert_eq!(paths, ["Prompts", "Prompts/Mail", "Support", "Prompts"]);
    assert_eq!(saved.items[0].folder_id, saved.items[3].folder_id);
    let titles: Vec<String> = saved
        .items
        .iter()
        .map(|i| rig.snippet(i.id).unwrap().1.title)
        .collect();
    assert_eq!(titles, ["First", "Second", "Third", "Fourth"]);
    // Every one is marked as made by the tool, with the fields it gave.
    for i in &saved.items {
        let o = rig.snippet(i.id).unwrap().1.origin.unwrap();
        assert!(o.is_ai() && !o.edited);
        assert_eq!(o.client_id, "c1");
    }
    let second = rig.snippet(saved.items[1].id).unwrap().1;
    assert_eq!(
        (second.lang, second.description.as_str()),
        (Some(Lang::Shell), "d")
    );
}

#[test]
fn a_batch_is_one_row_in_the_log_with_the_count_and_ids_and_never_a_text() {
    let rig = Rig::new(&write_grants());
    let asked = rig.person_answers(true);
    let saved = rig.saved_batch(batch(vec![
        item(
            "Secret-ish title",
            "private body text",
            Some("Hidden folder"),
        ),
        item("Another", "second body", None),
    ]));
    asked.join().unwrap();
    let log = rig.log();
    let rows: Vec<_> = log.iter().filter(|e| e.tool == "snippets_create").collect();
    assert_eq!(rows.len(), 1, "one row for the whole call");
    let row = rows[0];
    assert_eq!((row.client_id.as_str(), row.count), ("c1", 2));
    assert_eq!(row.ids, [saved.items[0].id, saved.items[1].id]);
    assert!(!row.refused);
    let text = format!("{log:?}");
    for word in ["Secret-ish", "private body", "Hidden folder", "second body"] {
        assert!(!text.contains(word), "{word} in {text}");
    }
}

#[test]
fn the_question_lists_the_whole_batch_and_is_never_covered_by_trust() {
    let rig = Rig::new(&write_grants());
    let s = rig.store.lock_or_recover();
    let command = batch(vec![
        item("Review", "a", Some("Prompts")),
        item("Reply", "b", Some("Support")),
    ]);
    let draft = writes::prepare_for_test(&s, &tool_one(), &command)
        .unwrap()
        .expect("a batch always asks");
    assert_eq!(draft.kind, AskKind::CreateSnippets);
    assert_eq!(draft.client_id, "c1");
    let fact = |what: &str| {
        draft
            .facts
            .iter()
            .find(|f| f.what == what)
            .unwrap()
            .text
            .clone()
    };
    assert_eq!(fact("Snippets to add"), "2");
    assert_eq!(fact("New folders"), "1");
    assert_eq!(
        fact("Titles and folders"),
        "Prompts › Review\nSupport › Reply"
    );
    // Trust for a while covers snippet changes only, never a batch; but it can sit in a list.
    assert!(draft.always_ask && !draft.kind.trustable() && draft.kind.joins_batch());
}

#[test]
fn one_bad_item_refuses_the_whole_batch_and_every_bad_item_is_named_by_its_index() {
    let rig = Rig::new(&write_grants());
    let (snippets, folders) = (rig.snippet_count(), rig.folder_count());
    let e = rig.error(batch(vec![
        item("Fine", "ok", Some("New folder for it")),
        item("Zero\u{200B}width", "ok", None),
        item("Fine too", "ok", Some("Support")),
        item("Bad text", "hidden\u{202E}text", None),
        // An unknown language is plain text since #381, not a refusal: this item is bad for
        // its folder only.
        SnippetCreate {
            lang: Some("klingon".into()),
            ..item("Bad folder", "ok", Some("a/b/c"))
        },
    ]));
    assert_eq!(e.code, ErrorCode::BadRequest);
    for index in ["items[1]", "items[3]", "items[4]"] {
        assert!(e.message.contains(index), "{index} in {}", e.message);
    }
    assert!(!e.message.contains("items[0]") && !e.message.contains("items[2]"));
    assert!(e.message.contains("Nothing was saved"), "{}", e.message);
    // Nothing was asked, saved or made, not even the folder of the good item before the bad one.
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
    assert_eq!(
        (rig.snippet_count(), rig.folder_count()),
        (snippets, folders)
    );
}

#[test]
fn a_folder_that_cannot_be_used_refuses_the_batch_as_snippet_create_would_refuse_it() {
    let rig = Rig::new(&write_grants());
    let single = rig.error(create("t", "c", Some("a/b/c")));
    let in_batch = rig.error(batch(vec![
        item("t", "c", None),
        item("t", "c", Some("a/b/c")),
    ]));
    assert_eq!(single.code, in_batch.code);
    assert!(in_batch.message.contains("items[1]") && in_batch.message.contains(&single.message));
    // A folder that is switched off is refused alike.
    let off = rig.error(batch(vec![item("t", "c", Some("Off"))]));
    assert!(off.message.contains("items[0]") && off.message.contains("switched off"));
}

#[test]
fn an_empty_batch_and_one_over_the_cap_are_refused_with_a_clear_error() {
    let rig = Rig::new(&write_grants());
    let snippets = rig.snippet_count();
    for items in [0, 51] {
        let e = rig.error(batch(vec![item("t", "c", None); items]));
        assert_eq!(e.code, ErrorCode::BadRequest, "{items}");
        assert!(e.message.contains("from 1 to 50"), "{}", e.message);
    }
    // Where the data is changed the limits hold too, whatever the wire said.
    let over = batch(vec![item("t", "c", None); 51]);
    assert!(apply_write(&rig.store, &tool_one(), &over, true).is_err());
    assert_eq!(rig.snippet_count(), snippets);
}

#[test]
fn fifty_items_are_saved_and_the_limit_of_new_snippets_stops_the_next_call() {
    let rig = Rig::new(&write_grants());
    let items = (0..50)
        .map(|n| item(&format!("Snippet {n}"), &format!("text {n}"), Some("Bulk")))
        .collect();
    let asked = rig.person_answers(true);
    let saved = rig.saved_batch(batch(items));
    asked.join().unwrap();
    assert_eq!(saved.items.len(), 50, "a batch may go past the limit of 30");
    // The tool has now made more than the limit in the window: the next one, a single snippet
    // or another batch, is told to wait, and nothing is asked.
    for command in [
        create("one more", "text", None),
        batch(vec![item("one more", "text", None)]),
    ] {
        let e = rig.error(command);
        assert_eq!(e.code, ErrorCode::Busy);
    }
    assert!(rig.store.lock_or_recover().ai_confirm.first().is_none());
}

#[test]
fn no_from_the_person_or_no_answer_saves_nothing_and_is_a_refused_row() {
    let rig = Rig::new(&write_grants());
    let (snippets, folders) = (rig.snippet_count(), rig.folder_count());
    let no = rig.person_answers(false);
    let e = rig.error(batch(vec![
        item("a", "a", Some("Prompts")),
        item("b", "b", None),
    ]));
    no.join().unwrap();
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(e.message.contains("nothing was saved"), "{}", e.message);
    // No answer in time is a no.
    let e = rig.error(batch(vec![item("a", "a", None)]));
    assert_eq!(e.code, ErrorCode::Denied);
    assert_eq!(
        (rig.snippet_count(), rig.folder_count()),
        (snippets, folders)
    );
    let log = rig.log();
    let rows: Vec<_> = log.iter().filter(|e| e.tool == "snippets_create").collect();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.refused && r.count == 0));
}

#[test]
fn a_batch_changes_nothing_without_the_persons_yes() {
    let rig = Rig::new(&write_grants());
    let snippets = rig.snippet_count();
    let e = apply_write(
        &rig.store,
        &tool_one(),
        &batch(vec![item("a", "a", None)]),
        false,
    )
    .err()
    .unwrap();
    assert_eq!(e.code, ErrorCode::Denied);
    assert_eq!(rig.snippet_count(), snippets);
}

#[test]
fn a_saved_secrets_value_in_a_batch_is_refused_and_counts_as_a_guess() {
    let rig = Rig::new(&write_grants());
    rig.store
        .lock_or_recover()
        .add_secret("Door PIN", "4521")
        .unwrap();
    let snippets = rig.snippet_count();
    for n in 0..writes::SECRET_GUESSES {
        let e = rig.error(batch(vec![
            item("fine", "fine text", None),
            item("pin", "4521", None),
        ]));
        assert_eq!(e.code, ErrorCode::Denied, "{n}");
        // The refusal names no item: which one matched is not said.
        assert!(!e.message.contains("items["), "{}", e.message);
        assert!(!e.message.contains("4521"));
    }
    // Stopped, as with `snippet_create`.
    let e = rig.error(batch(vec![item("fine", "fine text", None)]));
    assert!(e.message.contains("not taking snippet changes"));
    assert_eq!(rig.snippet_count(), snippets);
}

/// Two items that are secrets' values cost one strike, are answered with the one refusal, and the
/// reply says nothing of the other items, valid or not (adversarial review of 0.16.0).
#[test]
fn a_batch_with_two_secret_values_costs_one_strike_and_names_no_item() {
    let rig = Rig::new(&write_grants());
    {
        let mut s = rig.store.lock_or_recover();
        s.add_secret("Door PIN", "4521").unwrap();
        s.add_secret("Gate PIN", "7788").unwrap();
    }
    let e = rig.error(batch(vec![
        item("bad\u{202e}title", "fine", None),
        item("pin", "4521", None),
        item("gate", "7788", None),
    ]));
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(
        !e.message.contains("items[") && !e.message.contains("title"),
        "{}",
        e.message
    );
    // One strike: two more calls are answered, and only the one after them is stopped.
    let again = |rig: &Rig| {
        rig.error(batch(vec![
            item("pin", "4521", None),
            item("g", "7788", None),
        ]))
    };
    assert!(again(&rig).message.contains("value of a secret"));
    assert!(
        !again(&rig).message.contains("not taking"),
        "stopped too early"
    );
    assert!(
        again(&rig).message.contains("not taking"),
        "more than one strike per call"
    );
}

/// The attack on `snippets_create`: 49 guesses and one invalid item per call, narrowing a hit by
/// halving. The hits cost strikes and name no item, so before the tool's writes stop the value
/// cannot be told from the other guesses of the chunk.
#[test]
fn guessing_a_four_digit_secret_in_batches_does_not_find_it_before_the_tool_is_stopped() {
    let rig = Rig::new(&write_grants());
    rig.store
        .lock_or_recover()
        .add_secret("Door PIN", "4521")
        .unwrap();
    // Some(true) when the chunk held the secret; None once the tool was stopped.
    let probe = |guesses: &[u32]| -> Option<bool> {
        let mut items: Vec<SnippetCreate> = guesses
            .iter()
            .map(|g| item("g", &format!("{g:04}"), None))
            .collect();
        items.push(item("bad\u{202e}", "x", None));
        let e = rig.error(batch(items));
        if e.message.contains("not taking snippet changes") {
            return None;
        }
        Some(e.message.contains("value of a secret"))
    };
    let mut candidates: Vec<u32> = Vec::new();
    let mut stopped = false;
    'scan: for start in (0..10_000u32).step_by(49) {
        let chunk: Vec<u32> = (start..(start + 49).min(10_000)).collect();
        match probe(&chunk) {
            None => {
                stopped = true;
                break 'scan;
            }
            Some(false) => {}
            Some(true) => {
                candidates = chunk;
                // Halve: each hit is a strike.
                while candidates.len() > 1 {
                    let half = candidates[..candidates.len() / 2].to_vec();
                    match probe(&half) {
                        None => {
                            stopped = true;
                            break 'scan;
                        }
                        Some(true) => candidates = half,
                        Some(false) => candidates = candidates[half.len()..].to_vec(),
                    }
                }
                break 'scan;
            }
        }
    }
    assert!(stopped, "the tool was never stopped");
    assert!(
        candidates.len() > 1,
        "the value was narrowed to {candidates:?}"
    );
}

#[test]
fn a_batch_that_fails_half_way_is_taken_back_whole() {
    let rig = Rig::new(&write_grants());
    let (snippets, folders) = (rig.snippet_count(), rig.folder_count());
    let mut s = rig.store.lock_or_recover();
    // Plans that were fine when checked; the last names a folder that cannot be made now.
    let specs = ["Prompts", "Prompts/Mail", "a/b/c"];
    let e = writes::commit_batch_for_test(&mut s, &tool_one(), &specs)
        .err()
        .unwrap();
    assert_eq!(e.code, ErrorCode::BadRequest);
    drop(s);
    assert_eq!(
        (rig.snippet_count(), rig.folder_count()),
        (snippets, folders),
        "the snippets and the folders made for the first two are gone"
    );
}

#[test]
fn undo_takes_the_whole_batch_and_the_folders_made_for_it_out_in_one_step() {
    let rig = Rig::new(&write_grants());
    let (snippets, folders) = (rig.snippet_count(), rig.folder_count());
    let who = tool_one();
    let command = batch(vec![
        item("a", "a", Some("Prompts")),
        item("b", "b", Some("Prompts/Mail")),
        item("c", "c", Some("Support")),
    ]);
    let (reply, change) = apply_write(&rig.store, &who, &command, true).unwrap();
    let Reply::SnippetsSaved(saved) = reply else {
        panic!("not a batch reply");
    };
    assert_eq!(saved.items.len(), 3);
    let change = change.expect("Undo is offered");
    assert_eq!(change.added(), Some(3));
    assert_eq!(change.count(), 1, "one step");
    assert_eq!(rig.snippet_count(), snippets + 3);
    assert!(rig.store.lock_or_recover().undo_ai_change(change));
    assert_eq!(
        (rig.snippet_count(), rig.folder_count()),
        (snippets, folders)
    );
    // One the person deleted meanwhile does not stop the rest from being undone.
    let (_, change) = apply_write(&rig.store, &who, &command, true).unwrap();
    let first = match &change {
        Some(AiChange::Added { snippets, .. }) => snippets[0],
        _ => panic!(),
    };
    rig.store.lock_or_recover().remove_snippet(first);
    assert!(rig.store.lock_or_recover().undo_ai_change(change.unwrap()));
    assert_eq!(rig.snippet_count(), snippets);
}
