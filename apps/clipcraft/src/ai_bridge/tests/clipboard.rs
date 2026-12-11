//! Tests of the clipboard tools of an AI tool (#318): `clipboard_copy`, `queue_load`,
//! `history_pin` and `secret_open`: the grants, the history rule, the answers and the activity
//! log, and that no secret value is ever in a reply or a log row. They run through the real
//! authorizer and the headless executor, as `tests.rs` does for the reads. What needs the window
//! (the clipboard itself, the queue's indicator, the toast) is in `ai_clipboard.rs`.

use super::super::*;
use crate::headless::HeadlessExecutor;
use clipcraft_bridge::auth::Transport;
use clipcraft_bridge::clipboard::{ClipboardCopy, HistoryPin, KeepCopy, QueueLoad, SecretOpen};
use clipcraft_bridge::protocol::{ClientInfo, Request, Response, decode_response, encode_request};
use clipcraft_model::ai_tools::Grant;
use std::sync::atomic::AtomicBool;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn grants_for(scopes: &[Scope]) -> Vec<(Scope, Grant)> {
    scopes.iter().map(|s| (*s, Grant::Always)).collect()
}

/// The grants the clipboard tools use together: `clipboard:write`, `history:read` (an id in a
/// copy, a queue or a pin) and `history:write` (a pin changes the history, #319).
fn both() -> Vec<(Scope, Grant)> {
    grants_for(&[
        Scope::ClipboardWrite,
        Scope::HistoryRead,
        Scope::HistoryWrite,
    ])
}

struct Rig {
    store: Arc<Mutex<Store>>,
    auth: AppAuthorizer,
    exec: Logged<HeadlessExecutor>,
}

/// The ids of the history items the rig makes: shown, hidden, temporary, a saved secret's value,
/// a card number, a picture, and a second shown one.
struct Ids {
    shown: u64,
    hidden: u64,
    temporary: u64,
    secret_text: u64,
    card: u64,
    picture: u64,
    other: u64,
}

impl Rig {
    fn new(grants: &[(Scope, Grant)]) -> (Self, Ids) {
        let mut s = Store::empty(None);
        s.next_id = 1_000;
        s.settings.ai_tools.enabled = true;
        let id = s.settings.ai_tools.add_client(
            "Tool 1",
            grants,
            jiff::Timestamp::from_second(1_000).unwrap(),
        );
        let hash = hash_text(TOKEN);
        if let Some(c) = s.settings.ai_tools.clients.iter_mut().find(|c| c.id == id) {
            c.token_hash = hash;
        }
        s.vault = crate::secrets::Vault::memory(std::collections::HashMap::new());
        s.add_text("deploy notes: restart the api".to_string());
        let shown = s.clips[0].id;
        s.add_text("hidden by the sensitivity rules".to_string());
        let hidden = s.clips[0].id;
        s.clips[0].sensitive = Some(crate::store::Sensitive::Manual);
        s.add_text("expires soon".to_string());
        let temporary = s.clips[0].id;
        s.clips[0].expires_at = Some(now_secs() + 600);
        s.add_text("the-vault-value-8899".to_string());
        let secret_text = s.clips[0].id;
        s.add_secret("Wi-Fi", "the-vault-value-8899").unwrap();
        s.add_text("4111 1111 1111 1111".to_string());
        let card = s.clips[0].id;
        s.add_image(2, 2, vec![7u8; 16], 77);
        let picture = s.clips[0].id;
        s.add_text("second shown item".to_string());
        let other = s.clips[0].id;
        let store = Arc::new(Mutex::new(s));
        let rig = Rig {
            auth: AppAuthorizer::new(Arc::clone(&store), true),
            exec: Logged {
                inner: HeadlessExecutor {
                    store: Arc::clone(&store),
                    done: Arc::new(AtomicBool::new(false)),
                },
                store: Arc::clone(&store),
            },
            store,
        };
        (
            rig,
            Ids {
                shown,
                hidden,
                temporary,
                secret_text,
                card,
                picture,
                other,
            },
        )
    }

    fn call(&self, command: Command) -> Response {
        let line = encode_request(&Request {
            id: 1,
            client: ClientInfo::new("Whatever it says", None),
            credentials: Some(Credentials {
                client_id: "c1".into(),
                token: TOKEN.into(),
            }),
            command,
        });
        let answer =
            clipcraft_bridge::serve::respond(&self.auth, &self.exec, Transport::LocalSocket, &line);
        decode_response(&clipcraft_bridge::protocol::encode_response(&answer)).unwrap()
    }

    fn ok(&self, command: Command) -> Reply {
        match self.call(command).outcome {
            Ok(r) => r,
            Err(e) => panic!("refused: {e}"),
        }
    }

    fn error(&self, command: Command) -> ErrorBody {
        self.call(command).outcome.unwrap_err()
    }

    fn log(&self) -> Vec<Entry> {
        self.store.lock_or_recover().ai_activity.entries().to_vec()
    }

    fn clip_text(&self, text: &str) -> Option<u64> {
        self.store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.text() == Some(text))
            .map(|c| c.id)
    }

    fn clip(&self, id: u64) -> Option<clipcraft_model::Clip> {
        self.store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == id)
            .cloned()
    }
}

fn copy_text(text: &str) -> Command {
    Command::ClipboardCopy(ClipboardCopy {
        text: Some(text.into()),
        clip_id: None,
        keep: None,
    })
}

fn copy_item(id: u64) -> Command {
    Command::ClipboardCopy(ClipboardCopy {
        text: None,
        clip_id: Some(id),
        keep: None,
    })
}

fn queue_ids(ids: &[u64]) -> Command {
    Command::QueueLoad(QueueLoad {
        ids: ids.to_vec(),
        items: vec![],
    })
}

fn queue_texts(texts: &[&str]) -> Command {
    Command::QueueLoad(QueueLoad {
        ids: vec![],
        items: texts.iter().map(|t| (*t).to_string()).collect(),
    })
}

fn pin(id: u64, pinned: bool, title: Option<&str>) -> Command {
    Command::HistoryPin(HistoryPin {
        id,
        pinned,
        title: title.map(str::to_string),
    })
}

fn open(name: &str) -> Command {
    Command::SecretOpen(SecretOpen { name: name.into() })
}

// ---- the grants

#[test]
fn every_clipboard_tool_needs_the_clipboard_grant() {
    // History alone does not let a tool touch the clipboard, a queue, a pin or a secret.
    let (rig, ids) = Rig::new(&grants_for(&[Scope::HistoryRead, Scope::SnippetsWrite]));
    for command in [
        copy_text("x"),
        copy_item(ids.shown),
        queue_ids(&[ids.shown, ids.other]),
        queue_texts(&["a", "b"]),
        pin(ids.shown, true, None),
        open("Wi-Fi"),
    ] {
        let method = command.method();
        let e = rig.error(command);
        assert_eq!(e.code, ErrorCode::Denied, "{method}: {}", e.message);
        // A pin is a change to the history (#319): its grant is `history:write`.
        let grant = if method == "history_pin" {
            "history:write"
        } else {
            "clipboard:write"
        };
        assert!(e.message.contains(grant), "{method}: {}", e.message);
    }
    // Nothing was pinned, kept or opened, and every refusal is a row.
    assert!(!rig.clip(ids.shown).unwrap().pinned);
    let log = rig.log();
    assert_eq!(log.len(), 6);
    assert!(log.iter().all(|r| r.refused && r.count == 0));
}

#[test]
fn a_tool_that_names_a_history_item_needs_history_read_too() {
    let (rig, ids) = Rig::new(&grants_for(&[Scope::ClipboardWrite, Scope::HistoryWrite]));
    for command in [
        copy_item(ids.shown),
        queue_ids(&[ids.shown, ids.other]),
        pin(ids.shown, true, None),
    ] {
        let method = command.method();
        let e = rig.error(command);
        assert_eq!(e.code, ErrorCode::Denied, "{method}");
        assert!(
            e.message.contains("history:read"),
            "{method}: {}",
            e.message
        );
    }
    // Its own text needs no history grant.
    assert!(matches!(rig.ok(copy_text("hello")), Reply::Copied { .. }));
    assert!(matches!(
        rig.ok(queue_texts(&["one", "two"])),
        Reply::Queued { items: 2 }
    ));
    assert!(matches!(rig.ok(open("Wi-Fi")), Reply::Done));
}

#[test]
fn a_grant_that_ran_out_or_was_never_given_is_a_refusal_and_never_a_change() {
    let (rig, ids) = Rig::new(&both());
    {
        let mut s = rig.store.lock_or_recover();
        // Time-limited and over.
        if let Some(c) = s
            .settings
            .ai_tools
            .clients
            .iter_mut()
            .find(|c| c.id == "c1")
        {
            for scope in ["clipboard:write", "history:write"] {
                c.grants.insert(scope.into(), Grant::Until(now_secs() - 5));
            }
        }
    }
    for command in [pin(ids.shown, true, None), copy_text("late")] {
        let e = rig.error(command);
        assert_eq!(e.code, ErrorCode::Denied);
        assert!(e.message.contains("ended"), "{}", e.message);
    }
    assert!(!rig.clip(ids.shown).unwrap().pinned);
    // AI tools switched off: nothing runs.
    rig.store.lock_or_recover().settings.ai_tools.enabled = false;
    assert_eq!(rig.error(open("Wi-Fi")).code, ErrorCode::Denied);
}

// ---- the history rule

#[test]
fn an_item_history_get_withholds_is_withheld_from_copy_queue_and_pin_alike() {
    let (rig, ids) = Rig::new(&both());
    let withheld = [
        ("hidden", ids.hidden),
        ("temporary", ids.temporary),
        ("a secret's value", ids.secret_text),
        ("a card number", ids.card),
        ("a picture", ids.picture),
        ("no such item", 9_999_999),
    ];
    let mut messages = Vec::new();
    // Failure messages name the case by its place in the list, not by anything of the item.
    for (n, (_, id)) in withheld.into_iter().enumerate() {
        for command in [
            copy_item(id),
            queue_ids(&[ids.shown, id]),
            pin(id, true, None),
        ] {
            let method = command.method();
            let e = rig.error(command);
            assert!(e.code == ErrorCode::NotFound, "{method}, case {n}");
            messages.push(e.message);
        }
        // `history_get` agrees: by the same ids.
        assert!(history::get(&rig.store, id, 4_000).is_err(), "case {n}");
    }
    messages.dedup();
    assert_eq!(
        messages.len(),
        1,
        "one answer for every reason: {messages:?}"
    );
    // Nothing changed, and no withheld text is in any message or row.
    for id in [ids.hidden, ids.temporary, ids.secret_text, ids.card] {
        assert!(!rig.clip(id).is_some_and(|c| c.pinned));
    }
    let all = format!("{messages:?} {:?}", rig.log());
    for text in ["8899", "4111", "hidden by", "expires soon"] {
        assert!(!all.contains(text), "{text}");
    }
    // What history_get gives, these take.
    assert!(history::get(&rig.store, ids.shown, 4_000).is_ok());
    assert!(matches!(rig.ok(copy_item(ids.shown)), Reply::Copied { .. }));
}

#[test]
fn the_history_rule_follows_the_settings_as_they_are_now() {
    let (rig, ids) = Rig::new(&both());
    rig.store
        .lock_or_recover()
        .settings
        .add_dont_save_pattern("^deploy notes");
    let none = rig.error(pin(9_999_999, true, None));
    let e = rig.error(pin(ids.shown, true, None));
    assert_eq!((e.code, e.message), (none.code, none.message));
    assert!(!rig.clip(ids.shown).unwrap().pinned);
}

// ---- clipboard_copy

#[test]
fn a_copy_of_text_is_kept_as_the_tool_says_and_never_pastes() {
    let (rig, _) = Rig::new(&both());
    let before = rig.store.lock_or_recover().clips.len();
    // The default keeps it in the history; "none" does not; "temporary" keeps it hidden.
    let saved =
        |keep: Option<KeepCopy>, text: &str| match rig.ok(Command::ClipboardCopy(ClipboardCopy {
            text: Some(text.into()),
            clip_id: None,
            keep,
        })) {
            Reply::Copied { saved, .. } => saved,
            other => panic!("{other:?}"),
        };
    assert!(saved(None, "kept by default"));
    assert!(!saved(Some(KeepCopy::None), "not kept at all"));
    assert!(saved(Some(KeepCopy::Temporary), "kept hidden for a while"));
    let s = rig.store.lock_or_recover();
    assert_eq!(s.clips.len(), before + 2);
    let find = |t: &str| s.clips.iter().find(|c| c.text() == Some(t));
    assert!(find("kept by default").is_some_and(|c| c.sensitive.is_none()));
    assert!(find("not kept at all").is_none());
    assert!(find("kept hidden for a while").is_some_and(|c| c.sensitive.is_some()));
}

#[test]
fn a_paused_clipcraft_keeps_nothing_new_from_a_copy() {
    let (rig, _) = Rig::new(&both());
    rig.store.lock_or_recover().paused = true;
    let before = rig.store.lock_or_recover().clips.len();
    assert!(matches!(
        rig.ok(copy_text("while paused")),
        Reply::Copied { saved: false, .. }
    ));
    assert_eq!(rig.store.lock_or_recover().clips.len(), before);
}

#[test]
fn text_with_hidden_or_control_characters_is_not_put_on_the_clipboard() {
    let (rig, ids) = Rig::new(&both());
    for bad in ["ls\u{1b}[2J", "a\u{202e}b", "zero\u{200b}width", "nul\u{0}"] {
        for command in [
            copy_text(bad),
            queue_texts(&["fine", bad]),
            pin(ids.shown, true, Some(bad)),
        ] {
            let method = command.method();
            let e = rig.error(command);
            assert_eq!(e.code, ErrorCode::BadRequest, "{method} {bad:?}");
        }
    }
    // Tabs and line breaks are text.
    assert!(matches!(
        rig.ok(copy_text("a\tb\nc\r\nd")),
        Reply::Copied { .. }
    ));
}

// ---- queue_load

#[test]
fn a_queue_takes_two_or_more_different_items_the_tool_may_read() {
    let (rig, ids) = Rig::new(&both());
    assert!(matches!(
        rig.ok(queue_ids(&[ids.shown, ids.other, ids.shown])),
        Reply::Queued { items: 2 }
    ));
    // The same item twice is one item: that is not a queue.
    let e = rig.error(queue_ids(&[ids.shown, ids.shown]));
    assert_eq!(e.code, ErrorCode::BadRequest);
    let e = rig.error(queue_texts(&["same", "same"]));
    assert_eq!(e.code, ErrorCode::BadRequest);
    let log = rig.log();
    let row = log.iter().find(|r| r.tool == "queue_load").unwrap();
    assert_eq!((row.count, row.client_id.as_str()), (2, "c1"));
    assert!(!row.refused);
}

#[test]
fn queued_texts_are_kept_in_the_history_and_only_while_saving_is_on() {
    let (rig, _) = Rig::new(&both());
    assert!(matches!(
        rig.ok(queue_texts(&["queued one", "queued two"])),
        Reply::Queued { items: 2 }
    ));
    {
        let s = rig.store.lock_or_recover();
        for t in ["queued one", "queued two"] {
            assert!(s.clips.iter().any(|c| c.text() == Some(t)), "{t}");
        }
    }
    rig.store.lock_or_recover().paused = true;
    let e = rig.error(queue_texts(&["later one", "later two"]));
    assert_eq!(e.code, ErrorCode::Failed);
    let s = rig.store.lock_or_recover();
    assert!(s.clips.iter().all(|c| c.text() != Some("later one")));
}

#[test]
fn a_queued_text_that_is_a_saved_secrets_value_is_its_entry_and_leaks_nothing() {
    let (rig, ids) = Rig::new(&both());
    // A tool that guesses the value gets the same answer as for any other text.
    let guess = rig.ok(queue_texts(&["the-vault-value-8899", "another text"]));
    let other = rig.ok(queue_texts(&["not the value", "another text again"]));
    assert_eq!(guess, other);
    // The value is never in a reply or a row.
    let all = format!("{guess:?} {:?}", rig.log());
    assert!(!all.contains("8899"));
    let _ = ids;
}

/// What a tool is told about text it gives never depends on whether the history already holds
/// a hidden item with that text: "kept" is decided by the capture rules, not by a lookup. (Before
/// the review, "Save duplicates" off made a copy of a hidden item's text answer `saved: false`,
/// and "Don't save" sensitive copies let a queue of a hidden card number succeed only if it was
/// already in the history.)
#[test]
fn whether_a_hidden_item_has_that_text_never_changes_the_answer() {
    let (rig, ids) = Rig::new(&both());
    let text_of = |id: u64| rig.clip(id).unwrap().text().unwrap().to_string();
    let (hidden, temporary, card) = (
        text_of(ids.hidden),
        text_of(ids.temporary),
        text_of(ids.card),
    );
    let saved = |command: Command| match rig.ok(command) {
        Reply::Copied { saved, .. } => saved,
        other => panic!("{other:?}"),
    };
    rig.store.lock_or_recover().settings.save_duplicates = false;
    for keep in [None, Some(KeepCopy::Temporary)] {
        let copy = |t: &str| {
            Command::ClipboardCopy(ClipboardCopy {
                text: Some(t.into()),
                clip_id: None,
                keep,
            })
        };
        let fresh = saved(copy(&format!("never copied before {keep:?}")));
        assert_eq!(saved(copy(&hidden)), fresh, "{keep:?}");
        assert_eq!(saved(copy(&temporary)), fresh, "{keep:?}");
    }
    // A detected card number while sensitive copies are "Don't save": never kept, in the
    // history already or not, and a queue of it answers alike.
    rig.store.lock_or_recover().settings.sensitive_action =
        clipcraft_model::SensitiveAction::Ignore;
    let other_card = "5500 0000 0000 0004";
    assert!(!saved(copy_text(&card)));
    assert!(!saved(copy_text(other_card)));
    let known = rig.error(queue_texts(&[&card, "a plain line"]));
    let unknown = rig.error(queue_texts(&[other_card, "another plain line"]));
    assert_eq!((known.code, known.message), (unknown.code, unknown.message));
}

#[test]
fn a_tool_adds_only_so_many_items_to_the_history_in_a_while() {
    let (rig, _) = Rig::new(&both());
    let n = super::super::clipboard::MAX_ADDS;
    for i in 0..n - 2 {
        rig.ok(copy_text(&format!("line {i}")));
    }
    // A queue of three would go over: refused whole, nothing kept.
    let e = rig.error(queue_texts(&["q one", "q two", "q three"]));
    assert_eq!(e.code, ErrorCode::Busy);
    assert!(rig.clip_text("q one").is_none());
    rig.ok(queue_texts(&["q one", "q two"]));
    let e = rig.error(copy_text("one too many"));
    assert_eq!(e.code, ErrorCode::Busy);
    assert!(rig.clip_text("one too many").is_none());
    // Copies the history does not keep, and items it has, are not limited.
    rig.ok(Command::ClipboardCopy(ClipboardCopy {
        text: Some("clipboard only".into()),
        clip_id: None,
        keep: Some(KeepCopy::None),
    }));
    let first = rig.clip_text("line 0").unwrap();
    let second = rig.clip_text("line 1").unwrap();
    rig.ok(copy_item(first));
    rig.ok(queue_ids(&[first, second]));
    // The window lets time pass: a mark older than the window does not count.
    for (_, at) in rig.store.lock_or_recover().ai_marks.adds_mut().iter_mut() {
        *at = at.saturating_sub(super::super::clipboard::ADDS_WINDOW_SECS);
    }
    rig.ok(copy_text("later on"));
}

/// An unpinned item is trimmed when the history is full, so a tool may not unpin what the
/// person pinned: only what it pinned itself.
#[test]
fn a_tool_unpins_only_what_it_pinned() {
    let (rig, ids) = Rig::new(&both());
    rig.store
        .lock_or_recover()
        .clips
        .iter_mut()
        .find(|c| c.id == ids.other)
        .unwrap()
        .set_pinned(true);
    let e = rig.error(pin(ids.other, false, None));
    assert_eq!(e.code, ErrorCode::Denied);
    assert!(
        rig.clip(ids.other).unwrap().pinned,
        "the person's pin stays"
    );
    // Pinning what is pinned already does not make it the tool's.
    rig.ok(pin(ids.other, true, None));
    assert_eq!(
        rig.error(pin(ids.other, false, None)).code,
        ErrorCode::Denied
    );
    // Its own pin it may take back; unpinning what is not pinned is fine too.
    rig.ok(pin(ids.shown, true, None));
    rig.ok(pin(ids.shown, false, None));
    assert!(!rig.clip(ids.shown).unwrap().pinned);
    rig.ok(pin(ids.shown, false, None));
}

// ---- history_pin

#[test]
fn a_pin_is_made_and_taken_back_and_a_title_never_replaces_the_persons() {
    let (rig, ids) = Rig::new(&both());
    assert!(matches!(
        rig.ok(pin(ids.shown, true, Some("Deploy notes"))),
        Reply::Pinned { pinned: true, .. }
    ));
    let c = rig.clip(ids.shown).unwrap();
    assert!(c.pinned);
    assert_eq!(c.pin_title(), Some("Deploy notes"));
    assert!(rig.store.lock_or_recover().dirty);
    // Pinning again changes nothing; unpinning does; the title stays for a later pin.
    assert!(matches!(
        rig.ok(pin(ids.shown, true, None)),
        Reply::Pinned { pinned: true, .. }
    ));
    assert!(matches!(
        rig.ok(pin(ids.shown, false, None)),
        Reply::Pinned { pinned: false, .. }
    ));
    assert!(!rig.clip(ids.shown).unwrap().pinned);
    // An item the person titled keeps its title.
    {
        let mut s = rig.store.lock_or_recover();
        s.rename_clip(ids.other, "Mine");
    }
    let e = rig.error(pin(ids.other, true, Some("Theirs")));
    assert_eq!(e.code, ErrorCode::Denied);
    assert_eq!(rig.clip(ids.other).unwrap().name.as_deref(), Some("Mine"));
    assert!(!rig.clip(ids.other).unwrap().pinned);
    // Pinned without a title, it keeps the person's.
    rig.ok(pin(ids.other, true, None));
    assert_eq!(rig.clip(ids.other).unwrap().pin_title(), Some("Mine"));
    // The log says which item, never its text or its title.
    let log = rig.log();
    let row = log.iter().find(|r| r.tool == "history_pin").unwrap();
    assert_eq!((row.count, row.ids.as_slice()), (1, [ids.shown].as_slice()));
    let text = format!("{log:?}");
    for word in ["Deploy notes", "Mine", "restart the api"] {
        assert!(!text.contains(word), "{word}");
    }
}

// ---- secret_open

#[test]
fn a_secret_is_found_by_name_and_its_value_never_leaves() {
    let (rig, ids) = Rig::new(&both());
    let secret_id = rig.store.lock_or_recover().secrets[0].id;
    let reply = rig.ok(open("  wi-fi "));
    assert_eq!(reply, Reply::Done);
    // Not found, and a name with hidden characters, are the tool's to fix.
    assert_eq!(rig.error(open("Nope")).code, ErrorCode::NotFound);
    assert_eq!(rig.error(open("Wi\u{200b}-Fi")).code, ErrorCode::BadRequest);
    // Two secrets with one name: the tool cannot choose for the person.
    rig.store
        .lock_or_recover()
        .add_secret("wi-fi", "a second value 4242")
        .unwrap();
    let e = rig.error(open("Wi-Fi"));
    assert_eq!(e.code, ErrorCode::BadRequest);
    // Whatever the tool saw, and whatever was written down: no value, no name, no id.
    let seen = format!(
        "{reply:?} {:?} {:?} {:?}",
        e,
        rig.error(open("Nope")),
        rig.log()
    );
    for word in ["the-vault-value-8899", "4242", "Wi-Fi", "wi-fi"] {
        assert!(
            !seen.to_lowercase().contains(&word.to_lowercase()),
            "{word}"
        );
    }
    let log = rig.log();
    let row = log.iter().find(|r| r.tool == "secret_open").unwrap();
    assert!(row.ids.is_empty() && row.search.is_none(), "{row:?}");
    assert!(!row.ids.contains(&secret_id));
    let _ = ids;
}

#[test]
fn no_clipboard_tool_can_return_a_value_from_the_vault() {
    // Every answer a clipboard tool can give is one of these, and each is only counts, ids,
    // flags or nothing: there is no field a value could be in.
    for reply in [
        Reply::Copied {
            clipboard: true,
            saved: true,
        },
        Reply::Queued { items: 2 },
        Reply::Pinned {
            id: 1,
            pinned: true,
        },
        Reply::Done,
    ] {
        let json = serde_json::to_string(&reply).unwrap();
        assert!(!json.contains("text") && !json.contains("value"), "{json}");
    }
}

// ---- a practice tour, and the log

#[test]
fn nothing_is_done_while_a_practice_tour_runs() {
    let (rig, ids) = Rig::new(&both());
    rig.store.lock_or_recover().ai_confirm.held = true;
    for command in [
        copy_text("x"),
        queue_texts(&["a", "b"]),
        pin(ids.shown, true, None),
        open("Wi-Fi"),
    ] {
        let method = command.method();
        assert_eq!(rig.error(command).code, ErrorCode::Busy, "{method}");
    }
    assert!(!rig.clip(ids.shown).unwrap().pinned);
}

#[test]
fn every_call_is_a_row_with_counts_and_ids_and_never_text() {
    let (rig, ids) = Rig::new(&both());
    rig.ok(copy_text("private words of the tool"));
    rig.ok(copy_item(ids.shown));
    rig.ok(queue_texts(&["queue words one", "queue words two"]));
    rig.ok(pin(ids.other, true, Some("A private title")));
    rig.ok(open("Wi-Fi"));
    let log = rig.log();
    let rows: Vec<(&str, u32, &[u64])> = log
        .iter()
        .map(|r| (r.tool.as_str(), r.count, r.ids.as_slice()))
        .collect();
    assert_eq!(
        rows,
        [
            ("clipboard_copy", 1, [].as_slice()),
            ("clipboard_copy", 1, [ids.shown].as_slice()),
            ("queue_load", 2, [].as_slice()),
            ("history_pin", 1, [ids.other].as_slice()),
            ("secret_open", 1, [].as_slice()),
        ]
    );
    let text = format!("{log:?}");
    for word in [
        "private words",
        "queue words",
        "A private title",
        "restart the api",
    ] {
        assert!(!text.contains(word), "{word}");
    }
    assert!(log.iter().all(|r| !r.refused && r.search.is_none()));
}

// ---- the source

/// The checks and the store's half never touch the vault, a key press or the window's
/// clipboard: this pins it by reading the source, minus the tests (the way `tests.rs` does for
/// `ai_bridge.rs`).
#[test]
fn the_clipboard_tools_module_never_touches_the_vault_or_a_key_press() {
    let src = include_str!("../clipboard.rs");
    for needle in [
        "vault",
        "read_secret",
        "use_secret",
        "put_secret",
        "secrets::",
        "paste_into_front_app",
        "press_paste",
        "after_use",
        "queue_next",
        "enigo",
        "CGEvent",
        "set_clipboard",
    ] {
        let hits: Vec<&str> = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .filter(|l| l.contains(needle))
            .collect();
        assert!(hits.is_empty(), "`{needle}` appears: {hits:?}");
    }
}
