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
//! * The `action` is an enum with room for a third value: #367 merges "Don't save text like this"
//!   into this list as `dont_save`, and an older build reads such a rule as unread.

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
        let json = r#"[{"id":"cpf","kind":"catalog","action":"ai_only","from_later":{"a":[1,2]}},{"id":"x","kind":"smart","enabled":true},{"id":"y","kind":"custom","action":"dont_save","pattern":"p"},{"id":7},"text",null,{"id":"z","kind":"custom","enabled":"yes"}]"#;
        let rules = read(json);
        assert_eq!(rules.0.len(), 7);
        assert!(matches!(&rules.0[0], RuleEntry::Rule(r) if r.extra.contains_key("from_later")));
        for i in 1..7 {
            assert!(matches!(rules.0[i], RuleEntry::Unread(_)), "{i}");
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
}
