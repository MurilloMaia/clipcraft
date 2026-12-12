use super::*;

fn ev(id: u64, kind: Sensitive, in_secs: u64) -> TempEvent {
    TempEvent {
        id,
        kind,
        expires_at: 1_000 + in_secs,
        rule: None,
    }
}

/// A tiny deterministic generator, so the "random" texts are the same on every run.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

/// No notice carries the text of the item or any part of it, whatever the text is: the
/// events are made by the store from real copies.
#[test]
fn a_notice_never_contains_the_copied_text() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let mut rng = Lcg(7);
    for round in 0..200 {
        let mut s = Store::empty(None);
        let mut texts = Vec::new();
        for k in 0..(1 + round % 4) {
            // Card numbers, keys and passwords, each with a long random tail.
            let tail = format!("{:x}{:x}", rng.next(), rng.next());
            let text = match rng.next() % 3 {
                0 => format!("sk-{}{tail}", "abcdefghij"),
                1 => format!("Pw{tail}!Zq{k}"),
                _ => "4242 4242 4242 4242".to_string(),
            };
            s.add_text_rich(text.clone(), false, None);
            texts.push(text);
        }
        let events = drain(&mut s);
        assert!(!events.is_empty(), "round {round}: no event");
        let n = compose(&events, 1_000).expect("a notice");
        let said = format!("{} {}", n.title, n.body);
        for text in &texts {
            // Every piece of 6 characters or more of the text, anywhere in the notice.
            let chars: Vec<char> = text.chars().collect();
            for w in chars.windows(6) {
                let piece: String = w.iter().collect();
                assert!(!said.contains(&piece), "{piece:?} in {said:?}");
            }
        }
    }
}

#[test]
fn one_event_names_its_kind_and_the_time_left() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let n = compose(&[ev(5, Sensitive::Card, 90)], 1_000).unwrap();
    assert_eq!(n.title, "Card number is temporary");
    assert_eq!(n.body, "It will be removed in 1 min.");
    assert_eq!(n.items, [5]);
    assert!(compose(&[], 1_000).is_none());
}

/// #368: a copy a rule made temporary is named by the rule, not "Sensitive text"; the text
/// never gets in.
#[test]
fn a_rule_made_copy_is_named_by_its_rule() {
    use clipcraft_model::rules::{RuleAction, RuleEntry, SensitiveRule};
    crate::i18n::set_language(crate::i18n::Language::English);
    let mut s = Store::empty(None);
    s.settings
        .sensitive_rules
        .0
        .push(RuleEntry::Rule(SensitiveRule::custom(
            "u-1".into(),
            "Project code",
            "",
            "PROJ-\\d+",
            RuleAction::Sensitive,
        )));
    s.add_text_rich("see PROJ-4821 for details".into(), false, None);
    let events = drain(&mut s);
    let n = compose(&events, now_for(&events)).expect("a notice");
    assert_eq!(n.title, "Project code is temporary");
    assert!(!format!("{n:?}").contains("4821"));
    // Without a rule the kind is what is said, as before.
    assert_eq!(
        compose(&[ev(1, Sensitive::Rule(0), 30)], 1_000)
            .unwrap()
            .title,
        "Sensitive text is temporary"
    );
}

fn now_for(events: &[TempEvent]) -> u64 {
    events
        .first()
        .map_or(0, |e| e.expires_at.saturating_sub(60))
}

/// #368: the buttons act on the first item only, so a burst's notice has none.
#[test]
fn only_a_notice_about_one_item_has_buttons() {
    let one = compose(&[ev(1, Sensitive::Card, 60)], 1_000).unwrap();
    let burst = compose(
        &[ev(2, Sensitive::Card, 60), ev(1, Sensitive::Card, 60)],
        1_000,
    )
    .unwrap();
    assert!(one.buttons() && !burst.buttons());
}

#[test]
fn several_are_said_together_with_the_soonest_time() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let n = compose(
        &[
            ev(3, Sensitive::Password, 50),
            ev(2, Sensitive::Card, 20),
            ev(1, Sensitive::SecretKey, 55),
        ],
        1_000,
    )
    .unwrap();
    assert_eq!(n.title, "3 items are temporary");
    assert_eq!(n.body, "The first one will be removed in 20 s.");
    assert_eq!(
        n.items,
        [3, 2, 1],
        "newest first; the click opens the first"
    );
}

#[test]
fn a_burst_becomes_one_notice() {
    let mut b = Batcher::default();
    assert!(b.take_due(0.0).is_none());
    b.push(10.0, [ev(1, Sensitive::Card, 60)]);
    assert!(b.take_due(10.5).is_none(), "still collecting");
    b.push(
        11.0,
        [ev(2, Sensitive::Card, 60), ev(3, Sensitive::Password, 60)],
    );
    assert!(b.due_in(11.0).unwrap() > 0.9);
    assert!(b.take_due(11.9).is_none());
    let burst = b.take_due(12.1).expect("due");
    assert_eq!(
        burst.iter().map(|e| e.id).collect::<Vec<_>>(),
        [3, 2, 1],
        "one batch, newest first"
    );
    assert!(b.take_due(99.0).is_none(), "said once");
    assert!(b.due_in(99.0).is_none());
    // A later copy starts a new burst.
    b.push(100.0, [ev(4, Sensitive::Card, 60)]);
    assert!(b.take_due(102.5).is_some());
}

#[test]
fn a_runaway_script_cannot_grow_the_queue_without_end() {
    let mut b = Batcher::default();
    b.push(0.0, (0..10_000).map(|i| ev(i, Sensitive::Card, 60)));
    assert_eq!(b.take_due(5.0).unwrap().len(), MAX_PENDING);
}

#[test]
fn a_copy_that_became_temporary_is_noted_but_a_confidential_one_is_not() {
    let mut s = Store::empty(None);
    s.add_text_rich("4242 4242 4242 4242".into(), false, None);
    let noted = drain(&mut s);
    assert_eq!(noted.len(), 1);
    assert_eq!(noted[0].kind, Sensitive::Card);
    assert!(drain(&mut s).is_empty(), "taken once");
    // What a password manager marks as concealed is quiet, though it is temporary too.
    s.add_text_rich("Hunter2!Hunter2!".into(), true, None);
    assert!(s.clips[0].expires_at.is_some());
    assert!(drain(&mut s).is_empty(), "quiet for a confidential copy");
    // An ordinary copy is no event.
    s.add_text_rich("just some words".into(), false, None);
    assert!(drain(&mut s).is_empty());
}

#[test]
fn what_was_kept_or_deleted_meanwhile_is_not_said() {
    let mut s = Store::empty(None);
    s.add_text_rich("4242 4242 4242 4242".into(), false, None);
    s.add_text_rich("Zx9!kQ2#vB7$".into(), false, None);
    let events = drain(&mut s);
    assert_eq!(events.len(), 2);
    let kept = events[0].id;
    let c = s.clips.iter_mut().find(|c| c.id == kept).unwrap();
    c.sensitive = None;
    c.expires_at = None;
    let left = still_waiting(&s, events);
    assert_eq!(left.len(), 1);
    assert_ne!(left[0].id, kept);
}
