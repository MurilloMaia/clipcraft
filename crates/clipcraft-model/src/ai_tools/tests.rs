use super::activity::{self, Entry, RETENTION_SECS};
use super::*;
use crate::Settings;

fn at(secs: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(secs).unwrap()
}

const T0: i64 = 1_795_552_620;

fn tools_with(grants: &[(Scope, Grant)]) -> AiTools {
    let mut ai = AiTools {
        enabled: true,
        ..AiTools::default()
    };
    ai.add_client("Claude Desktop", grants, at(T0));
    ai
}

#[test]
fn off_by_default_and_nothing_is_allowed() {
    let ai = AiTools::default();
    assert!(!ai.enabled && ai.clients.is_empty());
    for s in Scope::ALL {
        assert_eq!(ai.decide("c1", s, at(T0)), Decision::Denied(Denied::Off));
    }
}

#[test]
fn a_grant_decides_per_client_and_per_scope() {
    let mut ai = tools_with(&[(Scope::SnippetsRead, Grant::Always)]);
    ai.add_client("Other", &[(Scope::HistoryRead, Grant::Always)], at(T0));
    assert!(ai.decide("c1", Scope::SnippetsRead, at(T0)).is_allowed());
    // Not granted is Never.
    assert_eq!(
        ai.decide("c1", Scope::HistoryRead, at(T0)),
        Decision::Denied(Denied::Never)
    );
    // Another client's grant is not this one's.
    assert!(ai.decide("c2", Scope::HistoryRead, at(T0)).is_allowed());
    assert!(!ai.decide("c2", Scope::SnippetsRead, at(T0)).is_allowed());
    assert_eq!(
        ai.decide("nobody", Scope::Control, at(T0)),
        Decision::Denied(Denied::NotPaired)
    );
    // The switch beats every grant.
    ai.enabled = false;
    assert_eq!(
        ai.decide("c1", Scope::SnippetsRead, at(T0)),
        Decision::Denied(Denied::Off)
    );
}

#[test]
fn a_time_limited_grant_ends_exactly_when_it_says() {
    let g = Grant::limited(at(T0), Limited::Hour);
    assert_eq!(g, Grant::Until(T0 as u64 + 3_600));
    let ai = tools_with(&[(Scope::HistoryRead, g)]);
    let ok = |t: i64| ai.decide("c1", Scope::HistoryRead, at(t));
    assert!(ok(T0).is_allowed());
    assert!(ok(T0 + 3_599).is_allowed());
    // Expired means Never.
    assert_eq!(ok(T0 + 3_600), Decision::Denied(Denied::Expired));
    assert_eq!(ok(T0 + 999_999), Decision::Denied(Denied::Expired));
    assert_eq!(g.remaining_secs(at(T0 + 600)), Some(3_000));
    assert_eq!(g.remaining_secs(at(T0 + 3_600)), None);
    assert_eq!(Grant::Always.remaining_secs(at(T0)), None);
    // The three lengths are ordered.
    assert!(
        Limited::Hour.secs() < Limited::Day.secs() && Limited::Day.secs() < Limited::Week.secs()
    );
}

#[test]
fn a_grant_that_cannot_be_read_grants_nothing() {
    for bad in [
        r#""sometimes""#,
        r#"{"until":"soon"}"#,
        r#"{"until":5,"extra":1}"#,
        "7",
        "null",
        r#"["always"]"#,
    ] {
        let g: Grant = serde_json::from_str(bad).unwrap();
        assert_eq!(g, Grant::Never, "{bad}");
    }
    let g: Grant = serde_json::from_str(r#"{"until":12}"#).unwrap();
    assert_eq!(g, Grant::Until(12));
    // A scope of a later version is kept and allows nothing known.
    let c: Client = serde_json::from_str(
        r#"{"id":"c1","name":"X","paired_at":1,"grants":{"later:scope":"always","history:read":"always","control":"huh"}}"#,
    )
    .unwrap();
    assert_eq!(c.grant(Scope::HistoryRead), Grant::Always);
    assert_eq!(c.grant(Scope::Control), Grant::Never);
    assert_eq!(c.grants.get("later:scope"), Some(&Grant::Always));
    assert!(
        serde_json::to_string(&c)
            .unwrap()
            .contains("\"later:scope\":\"always\"")
    );
}

#[test]
fn scope_names_round_trip() {
    for s in Scope::ALL {
        assert_eq!(Scope::from_id(s.id()), Some(s));
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            format!("\"{}\"", s.id())
        );
    }
    assert_eq!(Scope::from_id("later:scope"), None);
    // The two scopes of #319 have the names the survey gave them.
    assert_eq!(Scope::from_id("files"), Some(Scope::Files));
    assert_eq!(Scope::from_id("history:write"), Some(Scope::HistoryWrite));
}

#[test]
fn client_ids_are_never_reused() {
    let mut ai = AiTools::default();
    let a = ai.add_client(" A ", &[], at(T0));
    let b = ai.add_client("B", &[], at(T0));
    assert_eq!((a.as_str(), b.as_str()), ("c1", "c2"));
    assert_eq!(ai.client("c1").map(|c| c.name.as_str()), Some("A"));
    assert!(ai.remove_client("c2"));
    assert!(!ai.remove_client("c2"));
    assert_eq!(ai.add_client("C", &[], at(T0)), "c3");
}

#[test]
fn settings_without_the_key_load_off_and_are_written_unchanged() {
    // A file from before this feature.
    let old = br#"{"max_history": 77}"#;
    let st = Settings::from_file(old).unwrap();
    assert_eq!(st.max_history, 77);
    assert!(st.ai_tools.is_default());
    // Written back, it has no `ai_tools` key: every other field is as it was.
    let json = serde_json::to_value(&st).unwrap();
    assert!(json.get("ai_tools").is_none());
    let with_default = Settings {
        max_history: 77,
        ..Settings::default()
    };
    assert_eq!(json, serde_json::to_value(&with_default).unwrap());
}

#[test]
fn settings_round_trip_with_clients() {
    let st = Settings {
        ai_tools: tools_with(&[
            (Scope::SnippetsRead, Grant::Always),
            (Scope::HistoryRead, Grant::Until(T0 as u64 + 60)),
            (Scope::ClipboardWrite, Grant::Never),
        ]),
        ..Settings::default()
    };
    let bytes = serde_json::to_vec(&st).unwrap();
    let back = Settings::from_file(&bytes).unwrap();
    assert_eq!(back.ai_tools, st.ai_tools);
    assert!(back.ai_tools.enabled);
    // The other fields are untouched by it.
    assert_eq!(back.max_history, Settings::default().max_history);
}

#[test]
fn unreadable_ai_tools_read_as_off_without_losing_the_file() {
    for bad in [
        r#"{"max_history": 9, "ai_tools": 5}"#,
        r#"{"max_history": 9, "ai_tools": "on"}"#,
        r#"{"max_history": 9, "ai_tools": {"enabled": "yes"}}"#,
        r#"{"max_history": 9, "ai_tools": null}"#,
    ] {
        let st = Settings::from_file(bad.as_bytes()).unwrap();
        assert_eq!(st.max_history, 9, "{bad}");
        assert!(
            !st.ai_tools.enabled && st.ai_tools.clients.is_empty(),
            "{bad}"
        );
    }
    // One client that can't be read is left out; the others stay.
    let st = Settings::from_file(
        br#"{"ai_tools": {"enabled": true, "next_client": 3, "clients": [
            {"id": "c1", "name": "Good", "paired_at": 1, "grants": {"control": "always"}},
            {"id": 7},
            {"id": "c2", "name": "Odd", "paired_at": 2, "grants": ["x"]}]}}"#,
    )
    .unwrap();
    assert!(st.ai_tools.enabled);
    assert_eq!(st.ai_tools.clients.len(), 2);
    assert!(
        st.ai_tools
            .decide("c1", Scope::Control, at(T0))
            .is_allowed()
    );
    assert!(
        !st.ai_tools
            .decide("c2", Scope::Control, at(T0))
            .is_allowed()
    );
}

// ---- pairing

fn on() -> AiTools {
    AiTools {
        enabled: true,
        ..AiTools::default()
    }
}

#[test]
fn pairing_is_refused_while_off() {
    let mut q = PairingQueue::default();
    assert_eq!(
        q.request(&AiTools::default(), "X", &[Scope::Control], 100),
        Err(PairingError::Off)
    );
    assert!(q.pending().is_empty());
}

#[test]
fn approving_creates_the_client_with_the_chosen_grants() {
    let mut ai = on();
    let mut q = PairingQueue::default();
    let id = q
        .request(
            &ai,
            "Claude Code",
            &[Scope::HistoryRead, Scope::SnippetsRead],
            100,
        )
        .unwrap();
    assert_eq!(q.status(id), PairingStatus::Pending);
    assert_eq!(
        q.pending()[0].scopes,
        vec![Scope::SnippetsRead, Scope::HistoryRead]
    );
    let client = q
        .approve(
            &mut ai,
            id,
            &[(Scope::SnippetsRead, Grant::Always)],
            at(100),
        )
        .unwrap();
    assert_eq!(client, "c1");
    assert_eq!(
        q.status(id),
        PairingStatus::Done(PairingOutcome::Approved {
            client_id: "c1".into()
        })
    );
    assert!(ai.decide("c1", Scope::SnippetsRead, at(100)).is_allowed());
    // What was asked for but not granted stays Never.
    assert!(!ai.decide("c1", Scope::HistoryRead, at(100)).is_allowed());
    // An answered request can't be approved twice.
    assert!(q.approve(&mut ai, id, &[], at(100)).is_none());
    assert_eq!(ai.clients.len(), 1);
}

#[test]
fn denying_adds_nobody() {
    let mut ai = on();
    let mut q = PairingQueue::default();
    let id = q.request(&ai, "X", &[Scope::Control], 0).unwrap();
    assert!(q.deny(id));
    assert!(!q.deny(id));
    assert_eq!(q.status(id), PairingStatus::Done(PairingOutcome::Denied));
    assert!(ai.clients.is_empty());
    assert!(q.approve(&mut ai, id, &[], at(0)).is_none());
}

#[test]
fn the_queue_is_bounded_and_expires() {
    let ai = on();
    let mut q = PairingQueue::default();
    let first = q.request(&ai, "A", &[], 1_000).unwrap();
    // The same name again is the same request, with the scopes added.
    assert_eq!(
        q.request(&ai, "A", &[Scope::Control], 1_001).unwrap(),
        first
    );
    assert_eq!(
        q.request(&ai, "A", &[Scope::HistoryRead], 1_002).unwrap(),
        first
    );
    assert_eq!(q.pending().len(), 1);
    assert_eq!(
        q.pending()[0].scopes,
        vec![Scope::Control, Scope::HistoryRead]
    );
    for n in 1..MAX_PENDING {
        q.request(&ai, &format!("client {n}"), &[], 1_003).unwrap();
    }
    assert_eq!(
        q.request(&ai, "one too many", &[], 1_003),
        Err(PairingError::Full)
    );
    // Nobody answered: A (asked at 1_000) is dropped first, which makes room.
    assert!(q.expire(1_000 + PENDING_TTL_SECS));
    assert_eq!(
        q.status(first),
        PairingStatus::Done(PairingOutcome::Expired)
    );
    assert_eq!(q.pending().len(), MAX_PENDING - 1);
    assert!(
        q.request(&ai, "one too many", &[], 1_000 + PENDING_TTL_SECS)
            .is_ok()
    );
}

#[test]
fn a_client_name_is_cleaned_and_required() {
    let ai = on();
    let mut q = PairingQueue::default();
    assert_eq!(q.request(&ai, "  \n ", &[], 0), Err(PairingError::NoName));
    let id = q
        .request(&ai, &format!("Evil\u{7}\nname{}", "x".repeat(200)), &[], 0)
        .unwrap();
    let name = &q.pending().iter().find(|p| p.id == id).unwrap().client_name;
    assert!(name.chars().count() <= 64 && !name.chars().any(char::is_control));
}

#[test]
fn switching_off_ends_the_waiting_requests() {
    let mut ai = on();
    let mut q = PairingQueue::default();
    let id = q.request(&ai, "X", &[], 0).unwrap();
    ai.enabled = false;
    assert!(q.approve(&mut ai, id, &[], at(0)).is_none());
    q.clear();
    assert!(q.pending().is_empty());
}

// ---- the token a client proves itself with (#315)

#[test]
fn a_paired_client_keeps_a_hash_and_the_token_waits_for_the_one_who_asked() {
    let mut ai = on();
    let mut q = PairingQueue::default();
    let id = q
        .request(&ai, "Claude Code", &[Scope::Control], 100)
        .unwrap();
    q.add_claim(id, "hash-of-my-code");
    assert_eq!(
        q.status_for(id, "hash-of-my-code", 100),
        ClaimStatus::Pending
    );
    // Somebody who guessed the number but does not hold the code gets nothing.
    assert_eq!(q.status_for(id, "other", 100), ClaimStatus::Unknown);
    let client = q
        .approve_paired(
            &mut ai,
            id,
            &[(Scope::Control, Grant::Always)],
            at(110),
            "hash-of-token",
            "the-token",
        )
        .unwrap();
    assert_eq!(ai.client(&client).unwrap().token_hash, "hash-of-token");
    assert_eq!(
        q.status_for(id, "hash-of-my-code", 120),
        ClaimStatus::Approved {
            client_id: client.clone(),
            token: Some("the-token".into())
        }
    );
    assert_eq!(q.status_for(id, "other", 120), ClaimStatus::Unknown);
    // Not collected in time: the client stays, the token is gone, and nothing prints it.
    let late = 110 + TOKEN_TTL_SECS;
    assert!(matches!(
        q.status_for(id, "hash-of-my-code", late),
        ClaimStatus::Approved { token: None, .. }
    ));
    q.expire(late);
    assert!(!format!("{q:?}").contains("the-token"));
}

#[test]
fn approving_again_under_the_same_name_replaces_the_client_and_its_token() {
    let mut ai = on();
    let mut q = PairingQueue::default();
    let first = q.request(&ai, "Claude Code", &[], 0).unwrap();
    let old = q
        .approve_paired(
            &mut ai,
            first,
            &[(Scope::Control, Grant::Always)],
            at(1),
            "old",
            "t1",
        )
        .unwrap();
    let second = q.request(&ai, "Claude Code", &[], 2).unwrap();
    let new = q
        .approve_paired(&mut ai, second, &[], at(3), "new", "t2")
        .unwrap();
    assert_ne!(old, new, "an id is never reused");
    assert!(ai.client(&old).is_none(), "the old token stops working");
    assert_eq!(ai.clients.len(), 1);
    assert_eq!(ai.client(&new).unwrap().token_hash, "new");
    // The new client starts with nothing the old one had.
    assert!(!ai.decide(&new, Scope::Control, at(3)).is_allowed());
}

#[test]
fn a_client_with_no_hash_is_written_without_one_and_a_hash_survives_the_file() {
    let mut ai = on();
    ai.add_client("Old", &[], at(T0));
    let text = serde_json::to_string(&ai).unwrap();
    assert!(!text.contains("token_hash"), "{text}");
    let mut q = PairingQueue::default();
    let id = q.request(&ai, "New", &[], 0).unwrap();
    q.approve_paired(&mut ai, id, &[], at(1), "abc123", "tok");
    let back: AiTools = serde_json::from_str(&serde_json::to_string(&ai).unwrap()).unwrap();
    assert_eq!(back, ai);
    assert!(back.clients.iter().any(|c| c.token_hash == "abc123"));
    assert!(back.clients.iter().any(|c| c.token_hash.is_empty()));
}

#[test]
fn only_a_few_programs_can_wait_on_one_request() {
    let ai = on();
    let mut q = PairingQueue::default();
    let id = q.request(&ai, "X", &[], 0).unwrap();
    for n in 0..10 {
        q.add_claim(id, &format!("h{n}"));
    }
    let known = (0..10)
        .filter(|n| q.status_for(id, &format!("h{n}"), 0) == ClaimStatus::Pending)
        .count();
    assert_eq!(known, 4);
}

// ---- activity entries

#[test]
fn an_entry_holds_names_and_ids_never_content() {
    let ids: Vec<u64> = (0..500).collect();
    let e = Entry::new(
        T0 as u64,
        "history_search",
        "c1",
        "Claude",
        500,
        &ids,
        Some(&"q".repeat(1_000)),
    );
    assert_eq!(e.ids.len(), activity::MAX_IDS);
    assert_eq!(
        e.search.as_deref().map(|s| s.chars().count()),
        Some(activity::MAX_SEARCH_CHARS)
    );
    assert_eq!(e.count, 500);
    // No text field other than the tool, the client and the search text exists.
    let json: serde_json::Value = serde_json::from_str(&e.to_line()).unwrap();
    let mut keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "client",
            "client_id",
            "count",
            "ids",
            "search",
            "time",
            "tool"
        ]
    );
    assert!(!e.to_line().contains('\n'));
    assert_eq!(Entry::new(1, "t", "c", "C", 0, &[], Some("")).search, None);
}

#[test]
fn entries_round_trip_and_a_bad_line_is_skipped() {
    let a = Entry::new(10, "snippet_get", "c1", "A", 1, &[4], None);
    let mut b = Entry::new(20, "history_get", "c2", "B", 0, &[], Some("ssh"));
    b.refused = true;
    let file = activity::to_file(&[a.clone(), b.clone()]);
    assert_eq!(activity::parse(file.as_bytes()), vec![a.clone(), b.clone()]);
    let damaged = format!(
        "{{not json\n{}\n\n{{\"time\":1}}\n{}",
        a.to_line(),
        b.to_line()
    );
    assert_eq!(activity::parse(damaged.as_bytes()), vec![a, b]);
    assert!(activity::parse(&[0xff, 0xfe, b'\n']).is_empty());
}

#[test]
fn entries_older_than_seven_days_are_dropped() {
    let now = 10_000_000u64;
    let mk = |t: u64| Entry::new(t, "status", "c1", "A", 0, &[], None);
    let kept = activity::recent(
        vec![
            mk(now - RETENTION_SECS - 1),
            mk(now - RETENTION_SECS),
            mk(now - RETENTION_SECS + 1),
            mk(now),
            // A clock that went backwards: not dropped.
            mk(now + 500),
        ],
        now,
    );
    let times: Vec<u64> = kept.iter().map(|e| e.time).collect();
    assert_eq!(times, vec![now - RETENTION_SECS + 1, now, now + 500]);
    assert_eq!(RETENTION_SECS, 7 * 24 * 3600);
}
