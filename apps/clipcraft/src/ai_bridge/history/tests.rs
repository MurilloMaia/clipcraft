//! The history tools (#317) through the same door the sockets use: every grant path, every class
//! of item that is never returned (by search, by count, by cursor, by id, and in the log), and the
//! limits.

use super::*;
use crate::ai_bridge::{AppAuthorizer, Logged, hash_text};
use crate::headless::HeadlessExecutor;
use clipcraft_bridge::ai::Credentials;
use clipcraft_bridge::auth::Transport;
use clipcraft_bridge::history::{DEFAULT_GET_CHARS, MAX_GET_CHARS};
use clipcraft_bridge::protocol::{
    ClientInfo, Command, ErrorCode, Request, Response, decode_response, encode_request,
};
use clipcraft_model::ai_tools::{Grant, Scope};
use clipcraft_model::{AppRef, ClipData, Lang, Sensitive};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const FAR: u64 = 4_000_000_000;

fn clip(id: u64, data: ClipData, created: u64) -> Clip {
    Clip {
        id,
        data,
        hash: id,
        created,
        last_used: 0,
        uses: 0,
        pinned: false,
        sensitive: None,
        expires_at: None,
        name: None,
        first_copied: created,
        copies: 1,
        source: None,
        lang: None,
        pin_order: 0,
        rich: None,
        ocr_text: None,
        ocr_failed: None,
        snippet: None,
    }
}

fn text_clip(id: u64, text: &str) -> Clip {
    clip(id, ClipData::Text(text.into()), 1_000 + id)
}

fn app(name: &str, id: &str) -> AppRef {
    AppRef {
        name: name.into(),
        id: id.into(),
        path: String::new(),
    }
}

fn now() -> u64 {
    crate::store::now_secs()
}

fn history_read() -> Vec<(Scope, Grant)> {
    vec![
        (Scope::Control, Grant::Always),
        (Scope::HistoryRead, Grant::Always),
    ]
}

fn store_with(grants: &[(Scope, Grant)]) -> Arc<Mutex<Store>> {
    let mut s = Store::empty(None);
    s.settings.ai_tools.enabled = true;
    let ts = jiff::Timestamp::from_second(1_000).unwrap_or_default();
    let id = s.settings.ai_tools.add_client("Claude Code", grants, ts);
    if let Some(c) = s.settings.ai_tools.clients.iter_mut().find(|c| c.id == id) {
        c.token_hash = hash_text(TOKEN);
    }
    Arc::new(Mutex::new(s))
}

struct Rig {
    store: Arc<Mutex<Store>>,
    auth: AppAuthorizer,
    exec: Logged<HeadlessExecutor>,
}

impl Rig {
    fn new(grants: &[(Scope, Grant)]) -> Self {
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

    fn clips(&self, clips: Vec<Clip>) {
        self.store.lock_or_recover().clips = clips;
    }

    fn call_as(&self, creds: Option<Credentials>, command: Command) -> Response {
        let line = encode_request(&Request {
            id: 1,
            client: ClientInfo::new("Claude Code", None),
            credentials: creds,
            command,
        });
        let answer =
            clipcraft_bridge::serve::respond(&self.auth, &self.exec, Transport::LocalSocket, &line);
        decode_response(&clipcraft_bridge::protocol::encode_response(&answer)).unwrap()
    }

    fn call(&self, command: Command) -> Result<Reply, ErrorBody> {
        self.call_as(
            Some(Credentials {
                client_id: "c1".into(),
                token: TOKEN.into(),
            }),
            command,
        )
        .outcome
    }

    fn page(&self, q: HistorySearch) -> HistoryPage {
        match self.call(Command::HistorySearch(q)).unwrap() {
            Reply::HistoryPage(p) => p,
            other => panic!("not a page: {other:?}"),
        }
    }

    fn get(&self, id: u64, max_chars: u32) -> Result<HistoryBody, ErrorBody> {
        self.call(Command::HistoryGet { id, max_chars })
            .map(|r| match r {
                Reply::HistoryItem(b) => b,
                other => panic!("not an item: {other:?}"),
            })
    }

    fn log(&self) -> Vec<clipcraft_model::ai_tools::activity::Entry> {
        self.store.lock_or_recover().ai_activity.entries().to_vec()
    }
}

fn search(query: Option<&str>) -> HistorySearch {
    HistorySearch {
        query: query.map(str::to_string),
        mode: Some(HistoryMode::Exact),
        since: None,
        until: None,
        source_app: None,
        pinned: None,
        limit: 20,
        cursor: None,
    }
}

fn ids(p: &HistoryPage) -> Vec<u64> {
    p.items.iter().map(|i| i.id).collect()
}

// ---- the grant decisions

#[test]
fn only_an_always_or_unexpired_history_grant_reads() {
    let reads = |r: &Rig| {
        [
            r.call(Command::HistorySearch(search(None))),
            r.call(Command::HistoryGet {
                id: 1,
                max_chars: 100,
            }),
            r.call(Command::HistoryRecent),
        ]
    };
    let seed = |r: &Rig| r.clips(vec![text_clip(1, "alpha note")]);

    for grant in [Grant::Always, Grant::Until(now() + 3_600)] {
        let rig = Rig::new(&[(Scope::HistoryRead, grant)]);
        seed(&rig);
        for r in reads(&rig) {
            assert!(r.is_ok(), "{grant:?}: {r:?}");
        }
    }

    // Ran out, switched off, never granted, or only another scope: refused, with the reason, and
    // nothing in the answer.
    let cases: Vec<(Vec<(Scope, Grant)>, &str)> = vec![
        (vec![(Scope::HistoryRead, Grant::Until(1_500))], "has ended"),
        (vec![(Scope::HistoryRead, Grant::Never)], "does not let"),
        (vec![(Scope::SnippetsRead, Grant::Always)], "does not let"),
        (
            vec![
                (Scope::Control, Grant::Always),
                (Scope::SnippetsWrite, Grant::Always),
            ],
            "does not let",
        ),
    ];
    for (grants, word) in cases {
        let rig = Rig::new(&grants);
        seed(&rig);
        for r in reads(&rig) {
            let e = r.unwrap_err();
            assert_eq!(e.code, ErrorCode::Denied);
            assert!(e.message.contains(word), "{}", e.message);
            assert!(e.message.contains("history:read"), "{}", e.message);
        }
    }

    // AI tools off: nothing, whatever the grant.
    let rig = Rig::new(&history_read());
    seed(&rig);
    rig.store.lock_or_recover().settings.ai_tools.enabled = false;
    for r in reads(&rig) {
        assert!(r.unwrap_err().message.contains("turned off"));
    }
}

#[test]
fn the_local_user_and_a_wrong_token_do_not_read_the_history() {
    let rig = Rig::new(&history_read());
    rig.clips(vec![text_clip(1, "alpha note")]);
    for c in [
        Command::HistorySearch(search(None)),
        Command::HistoryGet {
            id: 1,
            max_chars: 10,
        },
        Command::HistoryRecent,
    ] {
        let e = rig.call_as(None, c.clone()).outcome.unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        let wrong = Credentials {
            client_id: "c1".into(),
            token: "f".repeat(64),
        };
        let e = rig.call_as(Some(wrong), c).outcome.unwrap_err();
        assert_eq!(e.code, ErrorCode::NotPaired);
    }
}

#[test]
fn pausing_saving_does_not_stop_reads_and_a_read_changes_nothing() {
    let rig = Rig::new(&history_read());
    rig.clips(vec![text_clip(1, "alpha note")]);
    rig.store.lock_or_recover().paused = true;
    assert_eq!(rig.page(search(Some("alpha"))).total, 1);
    assert!(rig.get(1, 100).is_ok());
    let s = rig.store.lock_or_recover();
    assert!(s.paused, "a read does not resume saving");
    assert_eq!(
        (s.clips.len(), s.clips[0].uses),
        (1, 0),
        "or mark an item used"
    );
}

// ---- what is never returned

/// A history with one item that may be shared (id 1) and one of every class that may not, each
/// holding the word "needle" (or, where a word cannot be in it, its own way of being found).
fn mixed(rig: &Rig) -> Vec<(&'static str, u64)> {
    let secret_value = "correct horse battery staple";
    let secret_id = {
        let mut s = rig.store.lock_or_recover();
        s.settings
            .excluded_apps
            .push(app("Bank App", "com.bank.app"));
        s.add_secret("Bank login", secret_value).unwrap()
    };
    let mut hidden = text_clip(2, "needle hidden by the detector at copy time");
    hidden.sensitive = Some(Sensitive::Password);
    let mut temp = text_clip(3, "needle temporary");
    temp.expires_at = Some(FAR);
    let mut manual = text_clip(4, "needle marked temporary by hand");
    manual.sensitive = Some(Sensitive::Manual);
    manual.expires_at = Some(FAR);
    // Kept although a detector knows it (detection off at the time, or "Keep it").
    let card = text_clip(5, "4111 1111 1111 1111");
    let token = text_clip(6, "ghp_abcdefghijklmnop1234");
    let pem = text_clip(
        7,
        "needle -----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXk=\n-----END OPENSSH PRIVATE KEY-----",
    );
    // The value of a saved secret, kept as plain text (an old copy).
    let value = text_clip(8, secret_value);
    let row = clip(9, ClipData::Secret { secret_id }, 1_009);
    let mut picture = clip(
        10,
        ClipData::Image {
            width: 40,
            height: 30,
        },
        1_010,
    );
    picture.ocr_text = Some("needle read from a screenshot".into());
    picture.name = Some("needle picture".into());
    let files = clip(
        11,
        ClipData::Files {
            paths: vec!["/Users/x/needle-taxes.pdf".into()],
        },
        1_011,
    );
    let mut excluded = text_clip(12, "needle from an app now in Exclusions");
    excluded.source = Some(app("Bank App", "com.bank.app"));
    // A long text: the detector gives up past 4096 bytes, so a key deep inside is found by
    // windows, and a start that reads as a key is found on its own.
    let filler = "plain words and more plain words. ".repeat(150);
    let deep = text_clip(
        13,
        &format!("needle {filler} ghp_abcdefghijklmnop1234 {filler}"),
    );
    let start = text_clip(14, &format!("ghp_abcdefghijklmnop1234 needle {filler}"));
    let mut blank = text_clip(15, "   \n ");
    blank.pinned = true;

    let mut shared = text_clip(1, "needle in plain sight");
    shared.source = Some(app("Terminal", "com.apple.Terminal"));
    shared.lang = Some(Lang::Shell);
    rig.clips(vec![
        shared, hidden, temp, manual, card, token, pem, value, row, picture, files, excluded, deep,
        start, blank,
    ]);
    vec![
        ("hidden", 2),
        ("temporary", 3),
        ("marked temporary", 4),
        ("card number", 5),
        ("key", 6),
        ("private key", 7),
        ("saved secret value", 8),
        ("secret row", 9),
        ("picture", 10),
        ("files", 11),
        ("excluded app", 12),
        ("key deep in a long text", 13),
        ("key at the start of a long text", 14),
        ("blank", 15),
    ]
}

#[test]
fn nothing_that_may_not_be_shared_is_returned_counted_or_found() {
    let rig = Rig::new(&history_read());
    let classes = mixed(&rig);

    // Everything: one item, a total of one, no cursor.
    let all = rig.page(search(None));
    assert_eq!(
        (ids(&all), all.total, all.next_cursor.clone()),
        (vec![1], 1, None)
    );
    assert!(!all.incomplete);
    // By the word they share, and by the modes.
    for mode in [HistoryMode::Exact, HistoryMode::Fuzzy, HistoryMode::Pattern] {
        let p = rig.page(HistorySearch {
            mode: Some(mode),
            ..search(Some("needle"))
        });
        assert_eq!((ids(&p), p.total), (vec![1], 1), "{mode:?}");
    }
    // Searches that would hit one class and only it: no result, and a total of zero.
    for q in [
        "4111",
        "ghp_",
        "BEGIN OPENSSH",
        "correct horse",
        "needle read from",
        "needle picture",
        "needle-taxes",
        "from an app now",
        "hunter",
        "temporary",
    ] {
        let p = rig.page(search(Some(q)));
        assert_eq!((p.items.len(), p.total), (0, 0), "{q}");
    }
    // Filters never name one either.
    for f in [
        HistorySearch {
            source_app: Some("bank".into()),
            ..search(None)
        },
        HistorySearch {
            pinned: Some(true),
            ..search(None)
        },
    ] {
        let p = rig.page(f);
        assert_eq!((p.items.len(), p.total), (0, 0));
    }
    // The recent items.
    let Reply::HistoryPage(recent) = rig.call(Command::HistoryRecent).unwrap() else {
        panic!("recent")
    };
    assert_eq!(ids(&recent), [1]);

    // By id: every class, and an id that does not exist, answer the same, word for word.
    let missing = rig.get(9_999, 100).unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
    for (what, id) in classes {
        let e = rig.get(id, MAX_GET_CHARS).unwrap_err();
        assert_eq!(
            (e.code, &e.message),
            (missing.code, &missing.message),
            "{what}"
        );
    }
    let one = rig.get(1, 100).unwrap();
    assert_eq!(one.text, "needle in plain sight");
}

#[test]
fn a_page_size_and_a_cursor_do_not_show_where_an_excluded_item_is() {
    let rig = Rig::new(&history_read());
    // Shareable items 100..=105 with a hidden one, a detected one and a picture between them.
    let mut clips = Vec::new();
    for i in 0..6u64 {
        clips.push(text_clip(100 + i, &format!("note number {i}")));
    }
    let mut hidden = text_clip(200, "note hidden");
    hidden.sensitive = Some(Sensitive::Card);
    hidden.created = 1_103;
    let mut card = text_clip(201, "4111 1111 1111 1111");
    card.created = 1_102;
    let mut picture = clip(
        202,
        ClipData::Image {
            width: 1,
            height: 1,
        },
        1_104,
    );
    picture.ocr_text = Some("note in a picture".into());
    clips.extend([hidden, card, picture]);
    rig.clips(clips);

    let mut seen = Vec::new();
    let mut cursor = None;
    for _ in 0..10 {
        let p = rig.page(HistorySearch {
            limit: 2,
            cursor: cursor.clone(),
            ..search(Some("note"))
        });
        // The total is the same on every page and counts only what can be listed.
        assert_eq!(p.total, 6);
        assert_eq!(
            p.items.len(),
            2,
            "no page is short because of a hidden item"
        );
        seen.extend(ids(&p));
        match p.next_cursor {
            Some(c) => cursor = Some(c),
            None => break,
        }
    }
    seen.sort_unstable();
    assert_eq!(seen, (100..106).collect::<Vec<_>>());
    // Newest first.
    let p = rig.page(search(Some("note")));
    assert_eq!(ids(&p), [105, 104, 103, 102, 101, 100]);
    // A cursor that is not ours is refused.
    let e = rig
        .call(Command::HistorySearch(HistorySearch {
            cursor: Some("s3".into()),
            ..search(None)
        }))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::BadRequest);
}

#[test]
fn a_copy_from_an_excluded_app_never_exists_to_be_read() {
    use crate::monitor::note_text_copy;
    use crate::platform::Marks;
    let rig = Rig::new(&history_read());
    let bank = app("Bank App", "com.bank.app");
    rig.store
        .lock_or_recover()
        .settings
        .excluded_apps
        .push(bank.clone());
    {
        let mut s = rig.store.lock_or_recover();
        let marks = Marks::default();
        // In front, or just switched away from: neither is saved.
        assert!(!note_text_copy(
            &mut s,
            "needle from the bank".into(),
            &marks,
            Some(&bank),
            None,
            false,
            false
        ));
        assert!(!note_text_copy(
            &mut s,
            "needle from the bank 2".into(),
            &marks,
            None,
            Some(&bank),
            false,
            false
        ));
        assert!(
            s.clips.is_empty(),
            "never saved, so there is nothing to serve"
        );
        // A copy from another app is, and is served.
        let other = app("Terminal", "com.apple.Terminal");
        note_text_copy(
            &mut s,
            "needle from the terminal".into(),
            &marks,
            Some(&other),
            None,
            false,
            false,
        );
    }
    let p = rig.page(search(Some("needle")));
    assert_eq!(p.total, 1);
    assert_eq!(p.items[0].source_app.as_deref(), Some("Terminal"));
}

#[test]
fn an_item_without_a_known_app_says_why_and_the_zone_comes_with_the_page() {
    let rig = Rig::new(&history_read());
    let mut named = text_clip(1, "from a named app");
    named.source = Some(app("Terminal", "com.apple.Terminal"));
    let mut unnamed = text_clip(2, "from an app the system gave no name");
    unnamed.source = Some(app("  ", "x.y"));
    let unseen = text_clip(3, "copied where no app was seen");
    rig.clips(vec![named, unnamed, unseen]);
    let p = rig.page(search(None));
    let by_id = |id: u64| p.items.iter().find(|i| i.id == id).unwrap();
    assert_eq!(
        (
            by_id(1).source_app.as_deref(),
            by_id(1).source_app_reason.as_deref()
        ),
        (Some("Terminal"), None)
    );
    assert_eq!(
        (
            by_id(2).source_app.as_deref(),
            by_id(2).source_app_reason.as_deref()
        ),
        (None, Some("unnamed"))
    );
    assert_eq!(
        (
            by_id(3).source_app.as_deref(),
            by_id(3).source_app_reason.as_deref()
        ),
        (None, Some("unknown"))
    );
    // The zone is the one `since` and `until` dates are read in, and each time stays UTC.
    assert!(!p.time_zone.is_empty());
    assert_eq!(p.time_zone, clipcraft_model::dates::local_zone_name());
    assert!(by_id(3).copied_at.ends_with('Z'));
    let body = rig.get(3, 100).unwrap();
    assert_eq!(body.source_app_reason.as_deref(), Some("unknown"));
    assert_eq!(body.time_zone, p.time_zone);
}

#[test]
fn detection_is_run_again_at_read_time() {
    let rig = Rig::new(&history_read());
    // Saved while detection was off.
    rig.store.lock_or_recover().settings.detect_sensitive = false;
    rig.store
        .lock_or_recover()
        .add_text("ghp_abcdefghijklmnop1234".into());
    rig.store.lock_or_recover().add_text("plain note".into());
    let s = rig.store.lock_or_recover();
    assert!(
        s.clips.iter().all(|c| c.sensitive.is_none()),
        "the premise: not flagged"
    );
    drop(s);
    let p = rig.page(search(None));
    assert_eq!(p.items.len(), 1);
    assert_eq!(p.items[0].preview, "plain note");
}

// ---- what is returned

#[test]
fn a_search_gives_previews_and_facts_and_get_gives_the_text_with_its_cut_stated() {
    let rig = Rig::new(&history_read());
    let long = format!("line one\n\u{1b}[31m{}\u{202e}end", "word ".repeat(1_200));
    let mut a = text_clip(1, &long);
    a.pinned = true;
    a.name = Some("Deploy".into());
    a.source = Some(app("Terminal", "com.apple.Terminal"));
    a.lang = Some(Lang::Shell);
    a.created = 1_000;
    rig.clips(vec![a, text_clip(2, "short")]);

    let p = rig.page(search(Some("word")));
    let it = &p.items[0];
    assert_eq!(it.id, 1);
    assert_eq!(
        (
            it.pinned,
            it.pin_title.as_deref(),
            it.source_app.as_deref(),
            it.lang.as_deref()
        ),
        (true, Some("Deploy"), Some("Terminal"), Some("sh"))
    );
    assert_eq!(it.copied_at, "1970-01-01T00:16:40Z");
    assert_eq!(it.chars, long.chars().count() as u64);
    assert!(
        it.preview.chars().count() <= PREVIEW_CHARS,
        "{}",
        it.preview.len()
    );
    assert!(!it.preview.contains('\u{1b}') && !it.preview.contains('\u{202e}'));

    // The default cut, a longer one, and one that is whole.
    let b = rig.get(1, DEFAULT_GET_CHARS).unwrap();
    assert_eq!((b.text.chars().count(), b.truncated), (4_000, true));
    assert!(b.has_hidden_characters);
    let b = rig.get(1, MAX_GET_CHARS).unwrap();
    assert_eq!((b.text.as_str(), b.truncated), (long.as_str(), false));
    let b = rig.get(1, 5).unwrap();
    assert_eq!(
        (b.text.as_str(), b.truncated, b.chars),
        ("line ", true, long.chars().count() as u64)
    );
    assert!(!rig.get(2, 100).unwrap().truncated);
    // The cut is on a character, never inside one.
    rig.clips(vec![text_clip(3, "héllo wörld")]);
    assert_eq!(rig.get(3, 2).unwrap().text, "hé");
}

#[test]
fn the_filters_and_the_modes_of_a_search_work() {
    let rig = Rig::new(&history_read());
    let mut a = text_clip(1, "Meeting notes for Monday");
    a.created = 1_000_000;
    a.source = Some(app("Notes", "com.apple.Notes"));
    let mut b = text_clip(2, "select * from users");
    b.created = 2_000_000;
    b.pinned = true;
    b.name = Some("Users query".into());
    let mut c = text_clip(3, "mtng agenda");
    c.created = 3_000_000;
    rig.clips(vec![a, b, c]);
    let q = |f: HistorySearch| ids(&rig.page(f));

    assert_eq!(q(search(None)), [3, 2, 1]);
    // Exact ignores case; fuzzy finds the letters in order; a pattern is a pattern.
    assert_eq!(q(search(Some("MEETING"))), [1]);
    assert_eq!(
        q(HistorySearch {
            mode: Some(HistoryMode::Fuzzy),
            ..search(Some("mtng"))
        }),
        [3, 1]
    );
    assert_eq!(
        q(HistorySearch {
            mode: Some(HistoryMode::Pattern),
            ..search(Some(r"^select\s+\*"))
        }),
        [2]
    );
    // A pin's title is searched like the text, as in the window.
    assert_eq!(q(search(Some("users query"))), [2]);
    // An unfinished pattern matches nothing, and is not an error.
    assert_eq!(
        q(HistorySearch {
            mode: Some(HistoryMode::Pattern),
            ..search(Some("(unclosed"))
        }),
        Vec::<u64>::new()
    );
    // Time, app and pin filters; a date is the start of that day.
    assert_eq!(
        q(HistorySearch {
            since: Some("1970-01-01T00:00:00Z".into()),
            until: Some("1970-01-25T00:00:00Z".into()),
            ..search(None)
        }),
        [2, 1]
    );
    assert_eq!(
        q(HistorySearch {
            since: Some("1970-03-01".into()),
            ..search(None)
        }),
        Vec::<u64>::new()
    );
    assert_eq!(
        q(HistorySearch {
            source_app: Some("noTES".into()),
            ..search(None)
        }),
        [1]
    );
    assert_eq!(
        q(HistorySearch {
            pinned: Some(true),
            ..search(None)
        }),
        [2]
    );
    assert_eq!(
        q(HistorySearch {
            pinned: Some(false),
            ..search(None)
        }),
        [3, 1]
    );
    // A time that is not one is refused, naming the field.
    let e = rig
        .call(Command::HistorySearch(HistorySearch {
            since: Some("yesterday".into()),
            ..search(None)
        }))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::BadRequest);
    assert!(e.message.contains("since"), "{}", e.message);
}

#[test]
fn a_search_that_runs_out_of_time_says_so_and_a_pattern_stays_bounded() {
    let rig = Rig::new(&history_read());
    rig.clips((1..=50).map(|i| text_clip(i, "needle")).collect());
    // No time at all: it looked at nothing, and says it may have missed some.
    let Reply::HistoryPage(p) =
        search_within(&rig.store, &search(Some("needle")), Duration::ZERO).unwrap()
    else {
        panic!("page")
    };
    assert!(p.incomplete);
    assert!(p.items.is_empty());
    // A pattern whose compiled form is too big is not compiled: it matches nothing, quickly.
    let started = Instant::now();
    let p = rig.page(HistorySearch {
        mode: Some(HistoryMode::Pattern),
        query: Some("(((a{100}){100}){100}){100}".into()),
        ..search(None)
    });
    assert_eq!(p.total, 0);
    // And a pattern that is slow for a backtracking engine is not, here, on a long text.
    rig.clips(vec![text_clip(1, &"a".repeat(100_000))]);
    let p = rig.page(HistorySearch {
        mode: Some(HistoryMode::Pattern),
        query: Some("(a+)+$b".into()),
        ..search(None)
    });
    assert_eq!(p.total, 0);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn history_calls_are_logged_with_ids_and_the_search_but_never_the_text() {
    let rig = Rig::new(&history_read());
    mixed(&rig);
    rig.page(search(Some("needle")));
    rig.get(1, 10).unwrap();
    let _ = rig.get(2, 10); // refused as "no such item": still a call, still a row
    rig.call(Command::HistoryRecent).unwrap();
    let log = rig.log();
    let rows: Vec<(&str, u32, &[u64], Option<&str>)> = log
        .iter()
        .map(|e| {
            (
                e.tool.as_str(),
                e.count,
                e.ids.as_slice(),
                e.search.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("history_search", 1, &[1][..], Some("needle")),
            ("history_get", 1, &[1][..], None),
            ("history_get", 0, &[][..], None),
            ("history_recent", 1, &[1][..], None),
        ]
    );
    // The file's form, whole: none of the texts in the history is in it.
    let written = serde_json::to_string(&log).unwrap();
    for text in [
        "in plain sight",
        "hidden by the detector",
        "correct horse",
        "ghp_",
        "4111",
        "screenshot",
    ] {
        assert!(!written.contains(text), "{text}");
    }
    // A refused call is a row too, with the search and without ids.
    rig.store.lock_or_recover().settings.ai_tools.clients[0]
        .grants
        .clear();
    let e = rig
        .call(Command::HistorySearch(search(Some("password"))))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::Denied);
    let last = rig.log().pop().unwrap();
    assert_eq!(
        (
            last.tool.as_str(),
            last.refused,
            last.count,
            last.search.as_deref()
        ),
        ("history_search", true, 0, Some("password"))
    );
}

/// What reaches a tool from the history is only what `shared_text` lets through: this pins that
/// the module does not read what it must not (the vault, the formatting, a picture's text), by
/// reading its source.
#[test]
fn the_history_module_reads_only_text_and_never_the_vault_or_pictures() {
    let src = include_str!("../history.rs");
    let body = src.split("#[cfg(test)]").next().unwrap_or(src);
    for needle in [
        "vault",
        "read_secret",
        "use_secret",
        "secrets::",
        "picture_text",
        "ocr_text",
        ".rich",
        ".files()",
        "history_export",
        "persist",
        "mark_used",
        "touch(",
    ] {
        let hits: Vec<&str> = body
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .filter(|l| l.contains(needle))
            .collect();
        assert!(hits.is_empty(), "`{needle}` appears: {hits:?}");
    }
    // The only way to a text is `shared_text`.
    let direct: Vec<&str> = body
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| l.contains(".text()"))
        .collect();
    assert_eq!(direct.len(), 2, "{direct:?}");
}

// ---- found in the security review

fn pinned(id: u64, text: &str, title: &str) -> Clip {
    let mut c = text_clip(id, text);
    c.pinned = true;
    c.name = Some(title.into());
    c
}

#[test]
fn a_pin_title_that_is_a_key_or_a_card_withholds_the_item() {
    let rig = Rig::new(&history_read());
    rig.clips(vec![
        pinned(
            1,
            "deploy notes",
            "ghp_16C7e42F292c6912E7710c838347Ae178B4a",
        ),
        pinned(2, "my card", "4111 1111 1111 1111"),
        pinned(3, "release steps", "Release"),
    ]);
    let p = rig.page(search(None));
    assert_eq!((ids(&p), p.total), (vec![3], 1));
    for id in [1, 2] {
        assert_eq!(rig.get(id, 100).unwrap_err().code, ErrorCode::NotFound);
    }
    // Nor can a search through the title find or count it.
    assert_eq!(rig.page(search(Some("ghp_"))).total, 0);
    assert_eq!(rig.page(search(Some("4111"))).total, 0);
}

#[test]
fn an_ignore_pattern_added_after_the_copy_withholds_it() {
    let rig = Rig::new(&history_read());
    rig.clips(vec![
        text_clip(1, "ACME-1234 internal ticket"),
        text_clip(2, "plain words"),
    ]);
    assert_eq!(rig.page(search(None)).total, 2);
    rig.store
        .lock_or_recover()
        .settings
        .add_dont_save_pattern(r"\bACME-\d+");
    let p = rig.page(search(None));
    assert_eq!((ids(&p), p.total), (vec![2], 1));
    assert_eq!(rig.get(1, 100).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn a_text_too_long_to_check_with_the_store_locked_is_not_shared() {
    let rig = Rig::new(&history_read());
    let long = "word ".repeat(MAX_SHARED_BYTES / 5 + 1);
    rig.clips(vec![text_clip(1, &long), text_clip(2, "word")]);
    let p = rig.page(search(Some("word")));
    assert_eq!((ids(&p), p.total), (vec![2], 1));
    assert_eq!(rig.get(1, 100).unwrap_err().code, ErrorCode::NotFound);
}

/// Many connections searching at once must not keep the window from the store: a search lets
/// the lock go between slices, and only one history call runs at a time.
#[test]
fn searches_at_once_leave_the_store_to_the_window() {
    use std::sync::atomic::Ordering;
    let rig = Rig::new(&history_read());
    let text = "lorem ipsum dolor sit amet consectetur adipiscing elit ".repeat(20);
    rig.clips((1..=20_000).map(|i| text_clip(i, &text)).collect());
    let stop = Arc::new(AtomicBool::new(false));
    let searchers: Vec<_> = (0..4)
        .map(|_| {
            let store = Arc::clone(&rig.store);
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                let q = HistorySearch {
                    mode: Some(HistoryMode::Fuzzy),
                    ..search(Some("zzzz"))
                };
                while !stop.load(Ordering::Relaxed) {
                    let _ = super::search(&store, &q);
                }
            })
        })
        .collect();
    std::thread::sleep(Duration::from_millis(50));
    let mut worst = Duration::ZERO;
    for _ in 0..20 {
        let t = Instant::now();
        drop(rig.store.lock_or_recover());
        worst = worst.max(t.elapsed());
        std::thread::sleep(Duration::from_millis(16));
    }
    stop.store(true, Ordering::Relaxed);
    for s in searchers {
        let _ = s.join();
    }
    // A whole search's budget is far more than one slice: waiting that long means the lock was
    // held across slices or handed from one search to the next.
    assert!(worst < SEARCH_BUDGET, "the window waited {worst:?}");
}
