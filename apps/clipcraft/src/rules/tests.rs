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
        custom("u-1", "Order IDs", r"ACME-\d{6}", RuleAction::Sensitive),
    ]);
    let hit = |name: &str, own: bool| Hit {
        name: name.into(),
        own,
    };
    assert_eq!(
        test(&s, "ACME-123456"),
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
        test(&s, "ACME-123456"),
        Verdict::AiOnly(hit("Order IDs", true))
    );
    assert_eq!(
        test(&s, "529.982.247-25"),
        Verdict::AiOnly(hit("CPF", false))
    );
    assert_eq!(test(&s, "4111 1111 1111 1111"), Verdict::None);
}
