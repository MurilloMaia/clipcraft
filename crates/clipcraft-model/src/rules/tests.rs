use super::*;

fn read(json: &str) -> SensitiveRules {
    serde_json::from_str(json).expect("never fails")
}

fn written(r: &SensitiveRules) -> String {
    serde_json::to_string(r).expect("writes")
}

/// A rule the migration made says so in the file, and keeps saying so after a round trip;
/// one the person added says nothing.
#[test]
fn a_migrated_rule_is_marked_and_the_mark_is_kept() {
    let mut rules = SensitiveRules::default();
    assert!(rules.add_dont_save(r"^\d{6}$"));
    assert!(rules.add_dont_save("(?i)internal"));
    rules.0.push(RuleEntry::Rule(SensitiveRule::catalog(
        "long_numbers",
        RuleAction::DontSave,
    )));
    let text = written(&rules);
    assert_eq!(text.matches(r#""migrated":true"#).count(), 2, "{text}");
    let again = read(&text);
    assert_eq!(again, rules);
    let marks: Vec<bool> = again
        .0
        .iter()
        .map(|e| matches!(e, RuleEntry::Rule(r) if r.migrated))
        .collect();
    assert_eq!(marks, [true, true, false]);
}

#[test]
fn what_this_build_writes_reads_back_the_same() {
    let mut rules = SensitiveRules::default();
    rules.set_builtin("password", false);
    rules.0.push(RuleEntry::Rule(SensitiveRule::catalog(
        "cpf",
        RuleAction::AiOnly,
    )));
    rules.0.push(RuleEntry::Rule(SensitiveRule::custom(
        "u-1".into(),
        " Order IDs ",
        "",
        r" ACME-\d{6} ",
        RuleAction::Sensitive,
    )));
    let json = written(&rules);
    assert_eq!(
        json,
        r#"[{"id":"password","kind":"builtin","enabled":false},{"id":"cpf","kind":"catalog","action":"ai_only"},{"id":"u-1","kind":"custom","action":"sensitive","name":"Order IDs","pattern":"ACME-\\d{6}"}]"#
    );
    assert_eq!(read(&json), rules);
}

#[test]
fn missing_or_not_a_list_is_the_default() {
    assert!(read("null").is_default());
    assert!(read(r#""rules""#).is_default());
    assert!(read(r#"{"id":"cpf"}"#).is_default());
    assert!(read("[]").is_default());
    for id in BUILTIN_IDS {
        assert!(SensitiveRules::default().builtin_on(id));
    }
}

/// An entry from a newer version (an unknown kind or action, a wrong type, a field this
/// build lacks) never fails the list and is written back as it was.
#[test]
fn what_a_newer_version_wrote_survives_a_round_trip() {
    let json = r#"[{"id":"cpf","kind":"catalog","action":"ai_only","from_later":{"a":[1,2]}},{"id":"x","kind":"smart","enabled":true},{"id":"y","kind":"custom","action":"quarantine","pattern":"p"},{"id":7},"text",null,{"id":"z","kind":"custom","enabled":"yes"}]"#;
    let rules = read(json);
    assert_eq!(rules.0.len(), 7);
    assert!(matches!(&rules.0[0], RuleEntry::Rule(r) if r.extra.contains_key("from_later")));
    for (i, entry) in rules.0.iter().enumerate().skip(1) {
        assert!(matches!(entry, RuleEntry::Unread(_)), "{i}");
    }
    let back: Value = serde_json::from_str(&written(&rules)).unwrap();
    let same: Value = serde_json::from_str(json).unwrap();
    assert_eq!(back, same);
    assert!(rules.find("cpf").is_some());
    assert!(rules.find("x").is_none(), "unread entries have no rule");
}

#[test]
fn a_builtin_is_written_only_while_it_differs_from_on() {
    let mut r = SensitiveRules::default();
    r.set_builtin("card", true);
    assert!(r.is_default());
    r.set_builtin("card", false);
    assert!(!r.builtin_on("card") && r.builtin_on("password"));
    assert_eq!(
        written(&r),
        r#"[{"id":"card","kind":"builtin","enabled":false}]"#
    );
    r.set_builtin("card", true);
    assert!(r.is_default(), "back to the default: left out again");
}

#[test]
fn ids_and_names_of_the_persons_own_rules() {
    let mut r = SensitiveRules::default();
    assert_eq!(r.next_custom_id(), "u-1");
    for (id, name) in [("u-1", "Order IDs"), ("u-7", "Staff")] {
        r.0.push(RuleEntry::Rule(SensitiveRule::custom(
            id.into(),
            name,
            "",
            "x+",
            RuleAction::Sensitive,
        )));
    }
    assert_eq!(r.next_custom_id(), "u-8");
    assert!(r.custom_name_in_use(" order ids", None));
    assert!(!r.custom_name_in_use("order ids", Some(0)), "its own name");
    assert!(!r.custom_name_in_use("Other", None));
}

/// In the whole file: a list this build reads is kept, one it cannot read costs nothing else,
/// and a file with no list is written back without one.
#[test]
fn the_settings_file_reads_and_writes_the_list_without_losing_anything_else() {
    let with = br#"{"max_history":77,"sensitive_rules":[{"id":"cpf","kind":"catalog","action":"ai_only"},{"id":"q","kind":"quantum"}]}"#;
    let s = crate::Settings::from_file(with).expect("reads");
    assert_eq!(s.max_history, 77);
    assert_eq!(s.sensitive_rules.0.len(), 2);
    let back: Value = serde_json::to_value(&s).unwrap();
    assert_eq!(
        back["sensitive_rules"],
        serde_json::from_str::<Value>(
            r#"[{"id":"cpf","kind":"catalog","action":"ai_only"},{"id":"q","kind":"quantum"}]"#
        )
        .unwrap()
    );
    for bad in [
        r#""sensitive_rules":5"#,
        r#""sensitive_rules":{"a":1}"#,
        r#""sensitive_rules":null"#,
    ] {
        let s = crate::Settings::from_file(format!(r#"{{"max_history":77,{bad}}}"#).as_bytes())
            .expect("a bad list never fails the file");
        assert_eq!(s.max_history, 77);
        assert!(s.sensitive_rules.is_default());
    }
    let none = crate::Settings::from_file(br#"{"max_history":77}"#).unwrap();
    assert!(
        serde_json::to_value(&none)
            .unwrap()
            .get("sensitive_rules")
            .is_none()
    );
}

fn file(json: &str) -> crate::Settings {
    crate::Settings::from_file(json.as_bytes()).expect("reads")
}

fn saved(s: &crate::Settings) -> String {
    let mut s = s.clone();
    s.sync_ignore_patterns();
    serde_json::to_string(&s).expect("writes")
}

/// Every old pattern becomes a rule of the action Don't save, a preset as its catalogue rule,
/// and the old key is written back derived from the rules (trimmed, the empty one gone).
#[test]
fn the_old_patterns_become_dont_save_rules_and_the_old_key_stays() {
    let s = file(
        r#"{"ignore_patterns":["^\\d{6}$"," ^\\d{10,}$ ","(?i)password","\\bACME-\\d+","","(","^\\d{6}$"]}"#,
    );
    assert!(
        s.sensitive_rules
            .0
            .iter()
            .all(|e| matches!(e, RuleEntry::Rule(_)))
    );
    let kinds: Vec<(RuleKind, String, Option<RuleAction>)> = s
        .sensitive_rules
        .0
        .iter()
        .filter_map(|e| match e {
            RuleEntry::Rule(r) => Some((r.kind, r.id.clone(), r.action)),
            RuleEntry::Unread(_) => None,
        })
        .collect();
    let d = Some(RuleAction::DontSave);
    assert_eq!(
        kinds,
        vec![
            (RuleKind::Catalog, "six_digits".into(), d),
            (RuleKind::Catalog, "long_numbers".into(), d),
            (RuleKind::Custom, "u-1".into(), d),
            (RuleKind::Custom, "u-2".into(), d),
            (RuleKind::Custom, "u-3".into(), d),
        ],
        "the empty one did nothing and the second six-digit preset is the same rule"
    );
    assert_eq!(
        s.ignore_patterns,
        [r"^\d{6}$", r"^\d{10,}$", "(?i)password", r"\bACME-\d+", "("]
    );
    // The file it writes holds both: the rules, and the key an older build reads.
    let v: Value = serde_json::from_str(&saved(&s)).unwrap();
    assert_eq!(v["sensitive_rules"].as_array().map(Vec::len), Some(5));
    assert_eq!(v["ignore_patterns"].as_array().map(Vec::len), Some(5));
}

/// Reading what was written changes nothing, however many times (no duplicate rules).
#[test]
fn reading_the_written_file_again_changes_nothing() {
    let first = file(
        r#"{"ignore_patterns":["^\\d{6}$","(?i)password","\\bACME-\\d+"],"sensitive_rules":[{"id":"cpf","kind":"catalog","action":"ai_only"}]}"#,
    );
    let mut text = saved(&first);
    for _ in 0..3 {
        let again = file(&text);
        assert_eq!(again.sensitive_rules, first.sensitive_rules);
        assert_eq!(again.ignore_patterns, first.ignore_patterns);
        let next = saved(&again);
        assert_eq!(next, text, "the file is the same every time");
        text = next;
    }
    assert_eq!(first.sensitive_rules.0.len(), 4);
}

/// A rule that is off, or whose action was changed, is not written to the old key, and a
/// switched-off rule is not brought back by the key it was left out of.
#[test]
fn the_old_key_follows_the_rules_that_are_on() {
    let mut s = file(r#"{"ignore_patterns":["^\\d{6}$","(?i)password"]}"#);
    if let RuleEntry::Rule(r) = &mut s.sensitive_rules.0[1] {
        r.enabled = false;
    }
    s.sync_ignore_patterns();
    assert_eq!(s.ignore_patterns, [r"^\d{6}$"]);
    let back = file(&saved(&s));
    assert_eq!(
        back.sensitive_rules, s.sensitive_rules,
        "still off, not added twice"
    );
    // Another action: a catalogue rule other than a preset has no pattern an older build
    // could use, and a preset moved to Sensitive no longer stops the copy.
    let mut s = file(r#"{"ignore_patterns":["^\\d{6}$"]}"#);
    s.sensitive_rules
        .0
        .push(RuleEntry::Rule(SensitiveRule::catalog(
            "cpf",
            RuleAction::DontSave,
        )));
    assert_eq!(s.sensitive_rules.dont_save_patterns(), [r"^\d{6}$"]);
    if let RuleEntry::Rule(r) = &mut s.sensitive_rules.0[0] {
        r.action = Some(RuleAction::Sensitive);
    }
    assert!(s.sensitive_rules.dont_save_patterns().is_empty());
}

/// A preset pattern in the old key while its catalogue rule is here with another action
/// still stops the copy, without a second rule of the same id.
#[test]
fn a_preset_whose_rule_has_another_action_comes_back_as_its_pattern() {
    let s = file(
        r#"{"ignore_patterns":["^\\d{6}$"],"sensitive_rules":[{"id":"six_digits","kind":"catalog","action":"sensitive"}]}"#,
    );
    let ids: Vec<&str> = s
        .sensitive_rules
        .0
        .iter()
        .filter_map(|e| match e {
            RuleEntry::Rule(r) => Some(r.id.as_str()),
            RuleEntry::Unread(_) => None,
        })
        .collect();
    assert_eq!(ids, ["six_digits", "u-1"]);
    assert_eq!(s.ignore_patterns, [r"^\d{6}$"]);
    assert_eq!(file(&saved(&s)).sensitive_rules, s.sensitive_rules);
}

/// What a newer version might add to this list (an action this build lacks) is still
/// kept next to the migrated rules.
#[test]
fn migrating_keeps_what_this_build_cannot_read() {
    let s = file(
        r#"{"ignore_patterns":["(?i)x"],"sensitive_rules":[{"id":"q","kind":"custom","action":"quarantine","pattern":"p"}]}"#,
    );
    assert!(matches!(s.sensitive_rules.0[0], RuleEntry::Unread(_)));
    assert!(matches!(&s.sensitive_rules.0[1], RuleEntry::Rule(r) if r.id == "u-1"));
    let v: Value = serde_json::from_str(&saved(&s)).unwrap();
    assert_eq!(v["sensitive_rules"][0]["action"], "quarantine");
}
