//! `settings.json`'s `sensitive_rules` (#360, docs/specs/sensitive-text-rules.md §4 and §9): the
//! rules that say which text is sensitive, or is never given to an AI tool.
//!
//! A rule is an object: `id`, `kind` (`builtin`, `catalog` or `custom`), `enabled`, `action`
//! (`sensitive` or `ai_only`), and for a custom rule its `name`, `description` and `pattern`. A
//! built-in or catalogue rule stores only `id`, `kind`, `enabled` and `action`, so its name,
//! pattern and check can improve with the app.
//!
//! * **Missing** (every file from before): the built-in rules on and nothing else. A built-in
//!   rule is written only when it differs from that; a catalogue rule is in use if, and only if,
//!   its id is in the list.
//! * **Read leniently.** An entry this build cannot read (a newer version's `kind` or `action`, a
//!   wrong type) is kept as it was read, shown as "not available in this version" and written
//!   back unchanged ([`RuleEntry::Unread`]); a field this build does not know of in a rule it can
//!   read is kept too. Nothing here ever fails the file or costs another setting.
//! * The `action` has three values, in the order the rules apply: `dont_save` (#367: the copy is
//!   never saved; this is what "Don't save text like this" became), `sensitive` and `ai_only`.
//!   A build from before #367 reads a `dont_save` rule as unread and writes it back unchanged.
//! * `Settings.ignore_patterns` (the old list) is still written, derived from the enabled
//!   `dont_save` rules, so an older ClipCraft reading the file keeps not saving what it did not
//!   save before; on reading, its patterns join the list ([`SensitiveRules::add_dont_save`]).

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

/// The built-in checks, in the order Settings lists them: ids of `kind: builtin`.
pub const BUILTIN_IDS: [&str; 3] = ["card", "password", "secret_key"];

/// What finds the text a rule is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    /// Code of the app (today's card, password and secret-key checks): can be switched off.
    Builtin,
    /// A ready-made rule of the app's catalogue: can be added, switched and removed.
    Catalog,
    /// The person's own pattern.
    Custom,
}

/// What a rule does with a text it finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleAction {
    /// The copy is never saved, and no other rule sees it (#367). Runs first.
    DontSave,
    /// The copy becomes sensitive, like a password: temporary, not recorded or kept hidden,
    /// whichever "What happens to it" says. AI tools never get it.
    Sensitive,
    /// The copy stays in the history as it is, but no AI tool gets it.
    AiOnly,
}

/// One rule, as `settings.json` holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SensitiveRule {
    /// A built-in or catalogue id, or `u-<n>` for the person's own rule.
    pub id: String,
    pub kind: RuleKind,
    /// A rule that is not written as `enabled` is on.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// Left out for a built-in rule (always `sensitive`) and when a catalogue rule has its
    /// default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<RuleAction>,
    /// A custom rule's name, as typed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// A custom rule's regular expression.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pattern: String,
    /// A "Don't save" rule made from an entry of the old `ignore_patterns` list
    /// ([`SensitiveRules::add_dont_save`]), not set by the person in this list: it does what the
    /// old list did and no more (a copy is never saved, a matching history item is not given to
    /// an AI tool), so a snippet that was shared before stays shared. Cleared when the person
    /// edits the rule or chooses its action; then "Don't save" also keeps a matching snippet's
    /// text from AI tools (adversarial review of 0.14.0).
    #[serde(default, skip_serializing_if = "is_false")]
    pub migrated: bool,
    /// Fields a later version added to this rule: kept, and written back.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn yes() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl SensitiveRule {
    /// A built-in rule, with only its switch.
    #[must_use]
    pub fn builtin(id: &str, enabled: bool) -> Self {
        Self::bare(id, RuleKind::Builtin, enabled, None)
    }

    /// A catalogue rule in use, with its action.
    #[must_use]
    pub fn catalog(id: &str, action: RuleAction) -> Self {
        Self::bare(id, RuleKind::Catalog, true, Some(action))
    }

    /// A rule of the person's own.
    #[must_use]
    pub fn custom(
        id: String,
        name: &str,
        description: &str,
        pattern: &str,
        action: RuleAction,
    ) -> Self {
        Self {
            name: name.trim().to_string(),
            description: description.trim().to_string(),
            pattern: pattern.trim().to_string(),
            ..Self::bare(&id, RuleKind::Custom, true, Some(action))
        }
    }

    fn bare(id: &str, kind: RuleKind, enabled: bool, action: Option<RuleAction>) -> Self {
        Self {
            id: id.to_string(),
            kind,
            enabled,
            action,
            name: String::new(),
            description: String::new(),
            pattern: String::new(),
            migrated: false,
            extra: Map::new(),
        }
    }
}

/// An entry of the list: a rule this build reads, or what it could not read, kept as it was.
#[derive(Clone, Debug, PartialEq)]
pub enum RuleEntry {
    Rule(SensitiveRule),
    Unread(Value),
}

impl Serialize for RuleEntry {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            RuleEntry::Rule(r) => r.serialize(s),
            RuleEntry::Unread(v) => v.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for RuleEntry {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(match serde_json::from_value::<SensitiveRule>(v.clone()) {
            Ok(r) => RuleEntry::Rule(r),
            Err(_) => RuleEntry::Unread(v),
        })
    }
}

/// The list. It reads whatever it is given: a value that is not a list reads as no list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SensitiveRules(pub Vec<RuleEntry>);

impl<'de> Deserialize<'de> for SensitiveRules {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        let Value::Array(items) = v else {
            return Ok(Self::default());
        };
        Ok(Self(
            items
                .into_iter()
                .map(|item| {
                    serde_json::from_value::<SensitiveRule>(item.clone())
                        .map_or(RuleEntry::Unread(item), RuleEntry::Rule)
                })
                .collect(),
        ))
    }
}

impl SensitiveRules {
    /// Nothing stored: the built-in rules on, nothing else. Left out of the file then.
    #[must_use]
    pub fn is_default(&self) -> bool {
        self.0.is_empty()
    }

    /// The rule with this id, and where it is.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<(usize, &SensitiveRule)> {
        self.0.iter().enumerate().find_map(|(i, e)| match e {
            RuleEntry::Rule(r) if r.id == id => Some((i, r)),
            _ => None,
        })
    }

    /// Is the built-in check `id` on? On unless the list says otherwise.
    #[must_use]
    pub fn builtin_on(&self, id: &str) -> bool {
        self.0.iter().all(|e| match e {
            RuleEntry::Rule(r) => !(r.kind == RuleKind::Builtin && r.id == id) || r.enabled,
            RuleEntry::Unread(_) => true,
        })
    }

    /// Switch a built-in check. It is written only while it differs from the default (on).
    pub fn set_builtin(&mut self, id: &str, on: bool) {
        let at = self.0.iter().position(
            |e| matches!(e, RuleEntry::Rule(r) if r.kind == RuleKind::Builtin && r.id == id),
        );
        match (at, on) {
            (Some(i), true) => {
                if let RuleEntry::Rule(r) = &mut self.0[i] {
                    r.enabled = true;
                    // Nothing left to say beyond the default: not written at all.
                    if r.extra.is_empty() && r.action.is_none() {
                        self.0.remove(i);
                    }
                }
            }
            (Some(i), false) => {
                if let RuleEntry::Rule(r) = &mut self.0[i] {
                    r.enabled = false;
                }
            }
            (None, false) => self
                .0
                .push(RuleEntry::Rule(SensitiveRule::builtin(id, false))),
            (None, true) => {}
        }
    }
}

/// What a catalogue preset does when the list does not say: it never saves (#367).
fn preset_action(r: &SensitiveRule) -> RuleAction {
    r.action.unwrap_or(RuleAction::DontSave)
}

impl SensitiveRules {
    /// The patterns "Don't save" stands for, for the old `ignore_patterns` key: the enabled
    /// rules of that action, in the list's order. A catalogue rule other than a preset has no
    /// pattern an older build could use (it needs a check), so it is left out.
    #[must_use]
    pub fn dont_save_patterns(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in &self.0 {
            let RuleEntry::Rule(r) = e else { continue };
            if !r.enabled {
                continue;
            }
            let pattern = match r.kind {
                RuleKind::Custom if r.action == Some(RuleAction::DontSave) => r.pattern.trim(),
                RuleKind::Catalog => match clipcraft_text::rules::preset(&r.id) {
                    Some(p) if preset_action(r) == RuleAction::DontSave => p.pattern,
                    _ => continue,
                },
                _ => continue,
            };
            if !pattern.is_empty() && !out.iter().any(|p| p == pattern) {
                out.push(pattern.to_string());
            }
        }
        out
    }

    /// Is `pattern` already a "Don't save" rule here (on or off)?
    fn has_dont_save(&self, pattern: &str) -> bool {
        self.0.iter().any(|e| match e {
            RuleEntry::Rule(r) => match r.kind {
                RuleKind::Custom => {
                    r.action == Some(RuleAction::DontSave) && r.pattern.trim() == pattern
                }
                RuleKind::Catalog => {
                    preset_action(r) == RuleAction::DontSave
                        && clipcraft_text::rules::preset(&r.id)
                            .is_some_and(|p| p.pattern == pattern)
                }
                RuleKind::Builtin => false,
            },
            RuleEntry::Unread(_) => false,
        })
    }

    /// Make an old `ignore_patterns` entry a rule, unless a "Don't save" rule has it already: a
    /// preset becomes its catalogue rule, any other pattern a rule of the person's own with no
    /// name (the list shows the pattern). Nothing is lost: the same texts are never saved. An
    /// empty entry did nothing and is not kept. The rule is marked `migrated`: it does what the
    /// old entry did, and no more. Returns whether a rule was added.
    pub fn add_dont_save(&mut self, pattern: &str) -> bool {
        let p = pattern.trim();
        if p.is_empty() || self.has_dont_save(p) {
            return false;
        }
        // A preset whose catalogue rule is already here with another action (an older build
        // added the pattern back) becomes a rule of the person's own: one id, one rule.
        let rule = match clipcraft_text::rules::preset_for_pattern(p) {
            Some(preset) if self.find(preset.id).is_none() => {
                SensitiveRule::catalog(preset.id, RuleAction::DontSave)
            }
            _ => SensitiveRule::custom(self.next_custom_id(), "", "", p, RuleAction::DontSave),
        };
        self.0.push(RuleEntry::Rule(SensitiveRule {
            migrated: true,
            ..rule
        }));
        true
    }
}

impl SensitiveRules {
    /// The id the next rule of the person's own gets: `u-<n>`, one more than any in the list.
    #[must_use]
    pub fn next_custom_id(&self) -> String {
        let top = self
            .0
            .iter()
            .filter_map(|e| match e {
                RuleEntry::Rule(r) => r.id.strip_prefix("u-")?.parse::<u64>().ok(),
                RuleEntry::Unread(_) => None,
            })
            .max()
            .unwrap_or(0);
        format!("u-{}", top + 1)
    }

    /// Is a custom rule already called `name` (any capitals), other than the one at `except`?
    #[must_use]
    pub fn custom_name_in_use(&self, name: &str, except: Option<usize>) -> bool {
        let key = name.trim().to_lowercase();
        self.0.iter().enumerate().any(|(i, e)| match e {
            RuleEntry::Rule(r) => {
                r.kind == RuleKind::Custom
                    && Some(i) != except
                    && r.name.trim().to_lowercase() == key
            }
            RuleEntry::Unread(_) => false,
        })
    }
}

#[cfg(test)]
mod tests {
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
}
