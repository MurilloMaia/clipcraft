use super::*;
use clipcraft_model::rules::{RuleAction, RuleEntry, SensitiveRule};

fn with(rules: Vec<RuleEntry>) -> Settings {
    let mut s = Settings::default();
    s.sensitive_rules.0 = rules;
    s
}

fn cpf(action: RuleAction) -> RuleEntry {
    RuleEntry::Rule(SensitiveRule::catalog("cpf", action))
}

#[test]
fn nothing_stored_is_todays_behaviour() {
    let set = RuleSet::new(&Settings::default());
    assert_eq!(set.for_copy("529.982.247-25"), None);
    assert!(!set.matches("529.982.247-25"));
    assert!(set.builtin_allows(Sensitive::Card) && set.builtin_allows(Sensitive::Password));
    assert_eq!(set.custom_count(), 0);
    assert_eq!(test(&Settings::default(), "529.982.247-25"), Verdict::None);
}

#[test]
fn a_rule_is_in_force_only_when_it_is_on_and_known_and_compiles() {
    let mut off = SensitiveRule::catalog("cpf", RuleAction::AiOnly);
    off.enabled = false;
    let later = SensitiveRule::catalog("ssn_from_a_later_version", RuleAction::AiOnly);
    let broken = SensitiveRule::custom("u-1".into(), "Broken", "(", "", RuleAction::Sensitive);
    let mut b = broken.clone();
    b.pattern = "(".into();
    let set = RuleSet::new(&with(vec![
        RuleEntry::Rule(off),
        RuleEntry::Rule(later),
        RuleEntry::Rule(b),
        RuleEntry::Unread(serde_json::json!({"id": "x", "kind": "quantum"})),
    ]));
    assert!(!set.matches("529.982.247-25"));
    assert_eq!(set.custom_count(), 1, "kept and counted, not in force");
}

#[test]
fn the_action_decides_what_a_copy_does_and_what_a_read_does() {
    let ai_only = RuleSet::new(&with(vec![cpf(RuleAction::AiOnly)]));
    assert_eq!(
        ai_only.for_copy("529.982.247-25"),
        None,
        "a copy is untouched"
    );
    assert_eq!(ai_only.names("my CPF is 529.982.247-25, ok"), vec!["CPF"]);
    let sensitive = RuleSet::new(&with(vec![cpf(RuleAction::Sensitive)]));
    assert_eq!(sensitive.for_copy("CPF: 529.982.247-25"), Some(0));
    assert_eq!(sensitive.name(0), Some("CPF"));
    // D2: a long text holding one is not made sensitive on a copy, and is still withheld.
    let long = "Dear Maria, please find attached the form with the number 529.982.247-25 on it.";
    assert_eq!(sensitive.for_copy(long), None);
    assert_eq!(sensitive.names(long), vec!["CPF"]);
}

#[test]
fn a_checkless_custom_rule_follows_the_same_limits() {
    let own = custom("u-1", "Order IDs", r"ACME-\d{6}", RuleAction::Sensitive);
    let set = RuleSet::new(&with(vec![own]));
    assert_eq!(set.for_copy("ACME-123456"), Some(0));
    assert_eq!(set.names("x ACME-123456 y"), vec!["Order IDs"]);
    assert_eq!(set.catalog_names(), Vec::<String>::new());
    assert_eq!(set.custom_count(), 1);
}

#[test]
fn test_a_text_names_the_first_rule_and_follows_the_master_switch() {
    let mut s = with(vec![
        cpf(RuleAction::AiOnly),
        custom("u-1", "Order IDs", r"order no \d{6}", RuleAction::Sensitive),
    ]);
    let hit = |name: &str, own: bool| Hit {
        name: name.into(),
        own,
    };
    assert_eq!(
        test(&s, "order no 123456"),
        Verdict::Sensitive(hit("Order IDs", true))
    );
    assert_eq!(
        test(&s, "529.982.247-25"),
        Verdict::AiOnly(hit("CPF", false))
    );
    assert_eq!(
        test(&s, "4111 1111 1111 1111"),
        Verdict::Sensitive(hit("Card number", false))
    );
    assert_eq!(test(&s, "hello"), Verdict::None);
    // Master switch off: the "sensitive" actions stop; the AI-only rule keeps working.
    s.detect_sensitive = false;
    assert_eq!(
        test(&s, "order no 123456"),
        Verdict::AiOnly(hit("Order IDs", true))
    );
    assert_eq!(
        test(&s, "529.982.247-25"),
        Verdict::AiOnly(hit("CPF", false))
    );
    assert_eq!(test(&s, "4111 1111 1111 1111"), Verdict::None);
}

// ---------------------------------------------------------------- the copy path (Store)

use crate::store::{SensitiveAction, Store};

fn store_with(rules: Vec<RuleEntry>) -> Store {
    let mut s = Store::empty(None);
    s.settings.sensitive_rules.0 = rules;
    s
}

fn clip_of<'a>(s: &'a Store, text: &str) -> Option<&'a crate::store::Clip> {
    s.clips.iter().find(|c| c.text() == Some(text))
}

/// Decision D2 on a real copy: a lone number, or one after a few words, becomes sensitive; a
/// long text that holds one does not. An AI-only rule never touches a copy.
#[test]
fn a_copy_becomes_sensitive_only_for_a_short_line_of_a_sensitive_rule() {
    let mut s = store_with(vec![cpf(RuleAction::Sensitive)]);
    assert!(s.add_text("529.982.247-25".into()));
    assert!(s.add_text("CPF: 529.982.247-25".into()));
    let long = "Dear Maria, please find attached the form with 529.982.247-25 on it.";
    assert!(s.add_text(long.into()));
    assert!(matches!(
        clip_of(&s, "529.982.247-25").and_then(|c| c.sensitive),
        Some(Sensitive::Rule(0))
    ));
    assert!(
        clip_of(&s, "CPF: 529.982.247-25")
            .is_some_and(|c| c.sensitive.is_some() && c.expires_at.is_some())
    );
    assert!(clip_of(&s, long).is_some_and(|c| c.sensitive.is_none()));
    // The same copies with the action "AI only": nothing happens to them.
    let mut s = store_with(vec![cpf(RuleAction::AiOnly)]);
    assert!(s.add_text("529.982.247-25".into()));
    assert!(
        clip_of(&s, "529.982.247-25")
            .is_some_and(|c| c.sensitive.is_none() && c.expires_at.is_none())
    );
}

#[test]
fn what_happens_to_it_applies_to_a_rules_copies_too() {
    let mut s = store_with(vec![cpf(RuleAction::Sensitive)]);
    s.settings.sensitive_action = SensitiveAction::Ignore;
    assert!(!s.add_text("529.982.247-25".into()), "not recorded");
    s.settings.sensitive_action = SensitiveAction::Keep;
    assert!(s.add_text("529.982.247-25".into()));
    let c = clip_of(&s, "529.982.247-25").unwrap();
    assert!(
        c.sensitive.is_some() && c.expires_at.is_none(),
        "kept, hidden"
    );
}

/// The master switch turns off the actions "sensitive" and "don't record": nothing is spotted;
/// a rule of the action AI only is a matter for AI tools alone and keeps working.
#[test]
fn the_master_switch_stops_spotting_but_not_the_ai_only_rules() {
    let mut s = store_with(vec![
        cpf(RuleAction::Sensitive),
        custom("u-1", "Order IDs", r"ACME-\d{6}", RuleAction::AiOnly),
    ]);
    s.settings.detect_sensitive = false;
    assert!(s.add_text("529.982.247-25".into()));
    assert!(clip_of(&s, "529.982.247-25").is_some_and(|c| c.sensitive.is_none()));
    assert!(s.add_text("4111 1111 1111 1111".into()));
    assert!(clip_of(&s, "4111 1111 1111 1111").is_some_and(|c| c.sensitive.is_none()));
    let gate = crate::ai_bridge::withheld::Gate::new(&s);
    assert!(
        gate.history_blocked("note ACME-123456"),
        "AI only still works with it off"
    );
    assert!(
        gate.history_blocked("CPF 529.982.247-25"),
        "and so does a read of any rule"
    );
}

#[test]
fn the_built_in_checks_can_be_switched_off_one_by_one_for_a_copy() {
    let mut s = Store::empty(None);
    s.settings.sensitive_rules.set_builtin("card", false);
    assert!(s.add_text("4111 1111 1111 1111".into()));
    assert!(clip_of(&s, "4111 1111 1111 1111").is_some_and(|c| c.sensitive.is_none()));
    assert!(s.add_text("Tr0ub4dor&3x".into()));
    assert!(
        clip_of(&s, "Tr0ub4dor&3x").is_some_and(|c| c.sensitive.is_some()),
        "passwords still on"
    );
}

/// "Don't save text like this" runs before the rules: a copy it catches is never saved, so no
/// rule sees it (decision D4).
#[test]
fn dont_save_runs_before_the_rules() {
    let mut s = store_with(vec![cpf(RuleAction::Sensitive)]);
    s.settings.ignore_patterns = vec![r"^\d{3}\.\d{3}".into()];
    assert!(!s.add_text("529.982.247-25".into()), "never saved");
    assert!(s.clips.is_empty());
    s.settings.ignore_patterns.clear();
    assert!(s.add_text("529.982.247-25".into()));
    assert!(clip_of(&s, "529.982.247-25").is_some_and(|c| c.sensitive.is_some()));
}

#[test]
fn the_rules_are_compiled_again_when_the_list_changes() {
    let mut s = Store::empty(None);
    assert!(s.add_text("529.982.247-25".into()));
    s.clips.clear();
    s.settings
        .sensitive_rules
        .0
        .push(cpf(RuleAction::Sensitive));
    assert!(s.add_text("529.982.247-25".into()));
    assert!(s.clips[0].sensitive.is_some());
}
