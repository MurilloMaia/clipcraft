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
    s.settings.add_dont_save_pattern(r"^\d{3}\.\d{3}");
    assert!(!s.add_text("529.982.247-25".into()), "never saved");
    assert!(s.clips.is_empty());
    s.settings
        .sensitive_rules
        .0
        .retain(|e| !matches!(e, RuleEntry::Rule(r) if r.action == Some(RuleAction::DontSave)));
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

/// #367: every pattern and preset of the old "Don't save text like this" list blocks the same
/// texts after the file is read (as rules), and an older build reading the file this build
/// writes (the `ignore_patterns` key alone) blocks them too.
#[test]
fn every_old_pattern_blocks_the_same_copies_after_the_migration_and_for_an_older_build() {
    let old = [
        r"^\d{6}$",
        r"^\d{10,}$",
        "(?i)password",
        r"\bACME-\d+",
        r"^private ",
        "^.*$x",
        "(",
        " (?i)pin ",
    ];
    // What 0.13 did: the patterns as stored, asked about the trimmed text, anywhere.
    let blocked_by_old = |patterns: &[String], text: &str| {
        let sources: Vec<Source> = patterns.iter().map(Source::new).collect();
        Matcher::new(&sources).is_match(text.trim(), Scope::Anywhere)
    };
    let texts = [
        "482913",
        "4829131",
        "  482913 ",
        "12345678901",
        "123456789",
        "My Password is x",
        "see ACME-12 now",
        "ACME-",
        "private key",
        "x private ",
        "my PIN is 1",
        "nothing at all",
        "",
        "(",
    ];
    let stored = serde_json::json!({ "ignore_patterns": old }).to_string();
    let migrated = Settings::from_file(stored.as_bytes()).unwrap();
    let set = RuleSet::new(&migrated);
    let written = {
        let mut s = migrated.clone();
        s.sync_ignore_patterns();
        serde_json::to_vec(&s).unwrap()
    };
    // An older build knows only the key.
    let older: serde_json::Value = serde_json::from_slice(&written).unwrap();
    let key: Vec<String> = serde_json::from_value(older["ignore_patterns"].clone()).unwrap();
    let old_stored: Vec<String> = old.iter().map(ToString::to_string).collect();
    for text in texts {
        let was = blocked_by_old(&old_stored, text);
        assert_eq!(set.dont_save(text), was, "rules, {text:?}");
        assert_eq!(blocked_by_old(&key, text), was, "an older build, {text:?}");
    }
    // And on a real copy: nothing it blocked is saved.
    let mut s = Store::empty(None);
    s.settings = migrated;
    for text in ["482913", "my PIN is 1", "see ACME-12 now", "12345678901"] {
        assert!(!s.add_text(text.into()), "{text:?}");
    }
    assert!(s.add_text("4829131".into()));
}

/// The order is Don't save, then Sensitive, then AI only: a text all three match is never saved
/// (no other rule sees it); without the first it is sensitive; without that it is kept from AI
/// tools only.
#[test]
fn the_order_is_dont_save_then_sensitive_then_ai_only() {
    let all = |dont: bool, sens: bool| {
        let mut v = vec![custom("u-3", "Any ACME", r"ACME-\d+", RuleAction::AiOnly)];
        if sens {
            v.push(custom("u-2", "Order", r"ACME-\d{6}", RuleAction::Sensitive));
        }
        if dont {
            v.push(custom(
                "u-1",
                "No ACME",
                r"^order ACME-",
                RuleAction::DontSave,
            ));
        }
        with(v)
    };
    let text = "order ACME-123456";
    assert!(matches!(
        test(&all(true, true), text),
        Verdict::DontSave(Hit { ref name, own: true }) if name == "No ACME"
    ));
    assert!(matches!(
        test(&all(false, true), text),
        Verdict::Sensitive(_)
    ));
    assert!(matches!(test(&all(false, false), text), Verdict::AiOnly(_)));
    // On a real copy the same: dropped, then sensitive, then saved as it is.
    let mut s = Store::empty(None);
    s.settings = all(true, true);
    assert!(!s.add_text(text.into()));
    assert!(s.clips.is_empty());
    s.settings = all(false, true);
    assert!(s.add_text(text.into()));
    assert!(clip_of(&s, text).is_some_and(|c| c.sensitive.is_some()));
    s.clips.clear();
    s.settings = all(false, false);
    assert!(s.add_text(text.into()));
    assert!(clip_of(&s, text).is_some_and(|c| c.sensitive.is_none()));
    // The master switch is for Sensitive only: Don't save still runs with it off.
    s.clips.clear();
    s.settings = all(true, true);
    s.settings.detect_sensitive = false;
    assert!(!s.add_text(text.into()));
}

/// An AI tool's read treats a Don't save rule as the old patterns were treated: a matching
/// history item is withheld, whatever the switch says; the rule's name and pattern are not told
/// in `status` (a preset is not a catalogue rule it reports, a pattern not an "own rule").
#[test]
fn a_dont_save_rule_withholds_at_read_time_and_is_not_told() {
    let mut s = Store::empty(None);
    s.settings.add_dont_save_pattern(r"^\d{6}$");
    s.settings.add_dont_save_pattern("(?i)internal");
    s.settings.detect_sensitive = false;
    let gate = crate::ai_bridge::withheld::Gate::new(&s);
    assert!(gate.history_blocked("482913"));
    assert!(gate.history_blocked(" an INTERNAL memo "));
    assert!(!gate.history_blocked("4829131"));
    assert!(
        gate.rule_names("an INTERNAL memo").is_empty(),
        "a snippet is not withheld for it, and no name is given"
    );
    let set = s.rules();
    assert_eq!(set.catalog_names(), Vec::<String>::new());
    assert_eq!(set.custom_count(), 0);
}

/// A rule the person switched off does not stop a copy, and the older key leaves it out.
#[test]
fn a_switched_off_dont_save_rule_stops_nothing() {
    let mut s = Store::empty(None);
    s.settings.add_dont_save_pattern("^skip me$");
    if let Some(RuleEntry::Rule(r)) = s.settings.sensitive_rules.0.first_mut() {
        r.enabled = false;
    }
    s.settings.sync_ignore_patterns();
    assert!(s.settings.ignore_patterns.is_empty());
    assert!(s.add_text("skip me".into()));
}

/// A Don't save rule the person set in the list keeps a snippet's text from AI tools, so `status`
/// tells it as it tells the other actions; one migrated from the old list is not told.
#[test]
fn a_dont_save_rule_set_in_the_list_is_told_and_a_migrated_one_is_not() {
    let preset = RuleEntry::Rule(SensitiveRule::catalog("six_digits", RuleAction::DontSave));
    let own = custom("u-1", "Codes", r"^ACME-\d+$", RuleAction::DontSave);
    let set = RuleSet::new(&with(vec![preset, own]));
    assert_eq!(set.catalog_names().len(), 1);
    assert_eq!(set.custom_count(), 1);
    assert_eq!(set.dont_save_snippet_names("ACME-12"), vec!["Codes"]);
    let mut s = Settings::default();
    s.add_dont_save_pattern(r"^\d{6}$");
    s.add_dont_save_pattern(r"^ACME-\d+$");
    let set = RuleSet::new(&s);
    assert_eq!(set.catalog_names(), Vec::<String>::new());
    assert_eq!(set.custom_count(), 0);
    assert!(set.dont_save_snippet_names("ACME-12").is_empty());
    assert!(set.dont_save("ACME-12"), "still never saved");
}
