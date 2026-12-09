//! Telling the person that a copy has become temporary (#364).
//!
//! The store notes each copy that became temporary by itself (`TempEvent`: which item, what
//! kind, when it goes: never the text). The window collects a burst of them for `BATCH_SECS`
//! (`Batcher`), keeps those still waiting, and says it once (`compose`), by the way chosen in
//! Settings → Privacy & secrets → Temporary items: Off, a message in ClipCraft's window, or the
//! operating system's notification (`platform::notify_temporary`).
//!
//! What a notice may say is decided here and nowhere else: the kind ("Card number", or the
//! name of the sensitive-text rule that matched, once #360 has them) and the time left. A
//! `TempEvent` has no text field, so the copied text cannot reach a notice, not even a part
//! of it. There is no reminder before the item goes: one notice per copy.
//!
//! No notice for a copy the system marks confidential or concealed (a password manager's own
//! copy): the person did that on purpose and the store does not note it.

use crate::i18n::{t, tf, tn};
use crate::store::Store;
use crate::sync::LockExt;
use clipcraft_model::Sensitive;

/// How long a burst of temporary copies is collected before one notice says it.
pub const BATCH_SECS: f64 = 2.0;

/// The most events kept before the window takes them (a script copying thousands of secrets).
pub const MAX_PENDING: usize = 256;

/// One copy that became temporary. No text, by design.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TempEvent {
    /// The history item.
    pub id: u64,
    /// What it looks like (its label is the kind in the notice).
    pub kind: Sensitive,
    /// When it goes (seconds since 1970).
    pub expires_at: u64,
    /// The name of the rule that made it temporary, as the person reads it (#368): said in the
    /// notice instead of "Sensitive text". A rule's name, never the text or the pattern.
    pub rule: Option<String>,
}

impl TempEvent {
    /// What the notice calls this copy: the rule's name, else the kind.
    fn label(&self) -> String {
        self.rule
            .clone()
            .unwrap_or_else(|| t(kind_label(self.kind)).to_string())
    }
}

/// What a notice says, and which items it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    /// The items, newest first; the actions and the click act on the first.
    pub items: Vec<u64>,
    /// Seconds until the first item goes (the system may take the notification away then).
    pub left: u64,
}

impl Notice {
    /// Does a system notification carry the buttons "Keep it", "Delete now" and "Save to
    /// Secrets…"? Only for one item: the buttons act on the first, so a burst's notice has none
    /// and a click on it opens ClipCraft (#368).
    pub fn buttons(&self) -> bool {
        self.items.len() == 1
    }

    /// Both lines as one sentence pair, for the message in the window.
    pub fn message(&self) -> String {
        format!("{}. {}", self.title, self.body)
    }
}

/// The name of the kind of thing that was copied, for a notice: today the kind of the match.
/// (#360: the name of the rule that matched goes here.)
pub fn kind_label(kind: Sensitive) -> &'static str {
    kind.label()
}

/// The time left in the words of the list rows ("40 s", "2 min").
fn left(secs: u64) -> String {
    crate::views::time_left(secs)
}

/// The notice for `events` (newest first, as the store notes them), at time `now`; `None` when
/// there is nothing to say. One event names its kind and the time left; several are said
/// together, with the time left of the one that goes first.
pub fn compose(events: &[TempEvent], now: u64) -> Option<Notice> {
    let first = events.first()?;
    let soonest = events
        .iter()
        .map(|e| e.expires_at.saturating_sub(now))
        .min()
        .unwrap_or(0);
    let items: Vec<u64> = events.iter().map(|e| e.id).collect();
    let left_secs = first.expires_at.saturating_sub(now);
    Some(if events.len() == 1 {
        Notice {
            title: tf("{} is temporary", &[&first.label()]),
            body: tf("It will be removed in {}.", &[&left(soonest)]),
            items,
            left: left_secs,
        }
    } else {
        Notice {
            title: tn(
                events.len(),
                "{} item is temporary",
                "{} items are temporary",
            ),
            body: tf("The first one will be removed in {}.", &[&left(soonest)]),
            items,
            left: left_secs,
        }
    })
}

/// Collects the events of a burst so it is said once.
#[derive(Default)]
pub struct Batcher {
    /// When the first event of the burst arrived (the window's clock, seconds).
    since: Option<f64>,
    events: Vec<TempEvent>,
}

impl Batcher {
    /// Add `events` (oldest first, as the store notes them), arrived at `now`.
    pub fn push(&mut self, now: f64, events: impl IntoIterator<Item = TempEvent>) {
        let before = self.events.len();
        // Newest first, whatever the order they came in.
        for e in events {
            if self.events.len() < MAX_PENDING {
                self.events.insert(0, e);
            }
        }
        if self.events.len() > before && self.since.is_none() {
            self.since = Some(now);
        }
    }

    /// The burst, when its time is up (and the batcher is empty again); nothing before.
    pub fn take_due(&mut self, now: f64) -> Option<Vec<TempEvent>> {
        let since = self.since?;
        if now - since < BATCH_SECS {
            return None;
        }
        self.since = None;
        Some(std::mem::take(&mut self.events))
    }

    /// How long until the burst is due, for the window to draw again then.
    pub fn due_in(&self, now: f64) -> Option<f64> {
        self.since.map(|s| (BATCH_SECS - (now - s)).max(0.0))
    }
}

/// What a button on a system notification (or a click on it) asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Open ClipCraft on the item.
    Open,
    /// "Keep it": no longer temporary.
    Keep,
    /// "Delete now".
    Delete,
    /// "Save to Secrets…".
    SaveToSecrets,
    /// The system could not show the notification after it was handed over (no notification
    /// service, or the permission was refused): say it in the window instead (#368).
    NotShown,
}

/// What the system's notification buttons asked for since the last frame; the platform code
/// (`platform::notify_temporary`) posts them from the system's own thread.
static INBOX: std::sync::Mutex<Vec<(Action, u64)>> = std::sync::Mutex::new(Vec::new());
static WAKER: std::sync::OnceLock<eframe::egui::Context> = std::sync::OnceLock::new();

/// Remember the window's context so a click on a notification wakes it.
pub fn set_waker(ctx: &eframe::egui::Context) {
    let _ = WAKER.set(ctx.clone());
}

/// A button of a notification was pressed (any thread).
pub fn post(action: Action, item: u64) {
    INBOX.lock_or_recover().push((action, item));
    if let Some(ctx) = WAKER.get() {
        ctx.request_repaint();
    }
}

/// The buttons pressed since the last call.
pub fn take_actions() -> Vec<(Action, u64)> {
    std::mem::take(&mut *INBOX.lock_or_recover())
}

/// Window-side state of the notices and of the tray clock.
#[derive(Default)]
pub struct State {
    pub batch: Batcher,
    /// The history version and the window time the clock was last worked out at.
    pub clock_version: Option<u64>,
    pub clock_at: f64,
    /// The items a system notification was sent for and may still be showing.
    pub delivered: Vec<u64>,
    /// What each of them said, to say in the window if the system turns out not to show it.
    pub messages: std::collections::HashMap<u64, String>,
    /// Whether the system's answer about notifications has been looked up (it doesn't ask).
    pub support_read: bool,
}

/// Take the events the store has noted.
pub fn drain(store: &mut Store) -> Vec<TempEvent> {
    std::mem::take(&mut store.temp_events)
}

/// Keep only the events whose item is still waiting to be removed (not kept, deleted, pinned or
/// saved to Secrets in the meantime).
pub fn still_waiting(store: &Store, events: Vec<TempEvent>) -> Vec<TempEvent> {
    events
        .into_iter()
        .filter(|e| is_waiting(store, e.id))
        .collect()
}

/// Is item `id` a temporary item that has not been removed, kept or pinned?
pub fn is_waiting(store: &Store, id: u64) -> bool {
    store
        .clips
        .iter()
        .any(|c| c.id == id && c.sensitive.is_some() && c.expires_at.is_some() && !c.pinned)
}

#[cfg(test)]
mod tests {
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
}
