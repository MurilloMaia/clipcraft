use super::*;
use clipcraft_model::rules::{RuleAction, RuleEntry, SensitiveRule};
use clipcraft_model::{Folder, Snippet};

fn sn(title: &str, description: &str, content: &str) -> Snippet {
    Snippet {
        id: 1,
        title: title.into(),
        description: description.into(),
        content: content.into(),
        ..Snippet::default()
    }
}

fn store(rules: Vec<RuleEntry>) -> Store {
    let mut s = Store::empty(None);
    s.settings.sensitive_rules.0 = rules;
    s
}

fn cpf() -> RuleEntry {
    RuleEntry::Rule(SensitiveRule::catalog("cpf", RuleAction::AiOnly))
}

#[test]
fn a_snippet_is_open_withheld_or_hidden() {
    let g = Gate::new(&store(vec![cpf()]));
    assert_eq!(g.snippet(&sn("Hi", "", "hello there")), Verdict::Open);
    assert_eq!(
        g.snippet(&sn("Hi", "", "CPF 529.982.247-25")),
        Verdict::Withheld(vec!["CPF".into()])
    );
    assert_eq!(g.snippet(&sn("529.982.247-25", "", "x")), Verdict::Hidden);
    assert_eq!(
        g.snippet(&sn("Hi", "see 529.982.247-25", "x")),
        Verdict::Hidden
    );
    // Hidden wins over withheld: the title is shown to a tool, the text is not.
    assert_eq!(
        g.snippet(&sn("529.982.247-25", "", "529.982.247-25")),
        Verdict::Hidden
    );
}

#[test]
fn the_built_in_checks_apply_to_snippet_text_too() {
    let g = Gate::new(&store(vec![]));
    let key = format!("{}_{}", "ghp", "a".repeat(24));
    assert_eq!(
        g.snippet(&sn("Token", "", &format!("use {key} for it"))),
        Verdict::Withheld(vec![BUILT_IN.into()])
    );
    assert_eq!(
        g.snippet(&sn("Card", "", "4111 1111 1111 1111")),
        Verdict::Withheld(vec![BUILT_IN.into()])
    );
    assert_eq!(g.snippet(&sn("Hi", "", "plain words")), Verdict::Open);
}

#[test]
fn a_rule_that_is_off_or_broken_withholds_nothing_and_every_action_withholds() {
    let mut off = SensitiveRule::catalog("cpf", RuleAction::AiOnly);
    off.enabled = false;
    let g = Gate::new(&store(vec![RuleEntry::Rule(off)]));
    assert_eq!(g.snippet(&sn("Hi", "", "529.982.247-25")), Verdict::Open);
    let g = Gate::new(&store(vec![RuleEntry::Rule(SensitiveRule::catalog(
        "cpf",
        RuleAction::Sensitive,
    ))]));
    assert!(matches!(
        g.snippet(&sn("Hi", "", "529.982.247-25")),
        Verdict::Withheld(_)
    ));
    // The master switch does not matter to a read.
    let mut s = store(vec![cpf()]);
    s.settings.detect_sensitive = false;
    assert!(Gate::new(&s).history_blocked("pay 529.982.247-25 now"));
}

#[test]
fn the_marker_names_rules_and_never_the_text() {
    assert_eq!(
        marker(&["CPF".into(), "IBAN".into()]),
        "[not shared: CPF, IBAN]"
    );
}

#[test]
fn text_of_a_kept_folders_snippet_is_blocked_as_saved_and_as_pasted() {
    let mut s = store(vec![]);
    s.folders.push(Folder {
        id: 1,
        name: "Personal".into(),
        enabled: true,
        share_with_ai: false,
        snippets: vec![sn("Dinner", "", "dinner at 8, order {ask:Dish}")],
        ..Folder::default()
    });
    let g = Gate::new(&s);
    assert!(g.history_blocked("dinner at 8, order {ask:Dish}"));
    assert!(g.history_blocked("  dinner at 8, order {ask:Dish}\n"));
    assert!(!g.history_blocked("dinner at 9"));
}

/// The strongest action never shares more (adversarial review of 0.14.0): a snippet whose text a
/// "Don't save" rule matches is withheld as it is for "AI only" and "Sensitive", for a catalogue
/// rule and one of the person's own. A rule made from the old `ignore_patterns` list
/// (`migrated`) keeps doing only what that list did, so a snippet shared in 0.13.1 stays shared,
/// until the person chooses its action again.
#[test]
fn a_dont_save_rule_withholds_a_snippet_unless_it_came_from_the_old_list() {
    let cpf_text = sn("Ana", "", "CPF 529.982.247-25");
    for a in [
        RuleAction::AiOnly,
        RuleAction::Sensitive,
        RuleAction::DontSave,
    ] {
        let g = Gate::new(&store(vec![RuleEntry::Rule(SensitiveRule::catalog(
            "cpf", a,
        ))]));
        assert_eq!(
            g.snippet(&cpf_text),
            Verdict::Withheld(vec!["CPF".into()]),
            "{a:?}"
        );
    }
    let code = sn("Door", "", "482913");
    let own = SensitiveRule::custom("u-1".into(), "Codes", "", r"^\d{6}$", RuleAction::DontSave);
    let g = Gate::new(&store(vec![RuleEntry::Rule(own)]));
    assert_eq!(g.snippet(&code), Verdict::Withheld(vec!["Codes".into()]));
    let preset = SensitiveRule::catalog("six_digits", RuleAction::DontSave);
    let g = Gate::new(&store(vec![RuleEntry::Rule(preset)]));
    assert!(matches!(g.snippet(&code), Verdict::Withheld(_)));
    // From the old list: the copy is still never saved and the history item still withheld,
    // and the snippet is shared as before.
    let mut s = store(Vec::new());
    s.settings.add_dont_save_pattern(r"^\d{6}$");
    s.settings.add_dont_save_pattern("(?i)internal");
    let g = Gate::new(&s);
    assert!(g.history_blocked("482913"));
    assert_eq!(g.snippet(&code), Verdict::Open);
    assert_eq!(
        g.snippet(&sn("Memo", "", "an INTERNAL memo")),
        Verdict::Open
    );
    // Chosen again by the person: now it withholds the snippet too.
    for e in &mut s.settings.sensitive_rules.0 {
        if let RuleEntry::Rule(r) = e {
            assert!(r.migrated);
            r.migrated = false;
        }
    }
    let g = Gate::new(&s);
    assert!(matches!(g.snippet(&code), Verdict::Withheld(_)));
    assert!(matches!(
        g.snippet(&sn("Memo", "", "an INTERNAL memo")),
        Verdict::Withheld(_)
    ));
}

/// Re-check of the 0.14.0 fixes: a "Don't save" rule the person set hides a snippet whose title
/// or description it matches, exactly as an "AI only" rule does (so the snippet is the same for a
/// tool either way); one migrated from the old list does not.
#[test]
fn a_dont_save_rule_hides_a_snippet_by_its_title_or_description_as_ai_only_does() {
    let by_title = sn("482913", "", "the door");
    let by_description = sn("Door", "482913", "the door");
    for action in [RuleAction::AiOnly, RuleAction::DontSave] {
        let own = SensitiveRule::custom("u-1".into(), "Codes", "", r"^\d{6}$", action);
        let g = Gate::new(&store(vec![RuleEntry::Rule(own)]));
        assert_eq!(g.snippet(&by_title), Verdict::Hidden, "{action:?}");
        assert_eq!(g.snippet(&by_description), Verdict::Hidden, "{action:?}");
        assert_eq!(g.snippet(&sn("Door", "", "the door")), Verdict::Open);
    }
    let preset = SensitiveRule::catalog("six_digits", RuleAction::DontSave);
    let g = Gate::new(&store(vec![RuleEntry::Rule(preset)]));
    assert_eq!(g.snippet(&by_title), Verdict::Hidden);
    let mut s = store(Vec::new());
    s.settings.add_dont_save_pattern(r"^\d{6}$");
    let g = Gate::new(&s);
    assert_eq!(g.snippet(&by_title), Verdict::Open, "migrated: as before");
}
