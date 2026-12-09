//! Settings → Privacy & secrets → Sensitive text: the list of rules (#360), as an adapter of the
//! shared list component (`rules_list`) over `Settings.sensitive_rules`. The three built-in
//! checks come first (they are code: they can be switched off, nothing else), then the rules in
//! the settings file, in its order: catalogue rules, the person's own, and anything a newer
//! version wrote that this build can't read (shown as "Not available in this version", never
//! changed, and removed only when the person says so).

use super::rules_list::{CatalogEntry, Choice, Draft, Row, RuleList, Shape};
use crate::i18n::{t, tf};
use crate::rules::{self, Hit, Verdict};
use crate::store::{self, SensitiveAction};
use clipcraft_model::rules::{BUILTIN_IDS, RuleAction, RuleEntry, RuleKind, SensitiveRule};
use clipcraft_text::rules as engine;

pub(super) struct SensitiveList<'a> {
    pub(super) st: &'a mut store::Settings,
}

/// What a row stands for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Builtin(&'static str),
    Entry(usize),
}

/// The words of a catalogue rule's name and description, by id (translated).
pub(super) fn catalog_texts(id: &str) -> (&'static str, &'static str) {
    match id {
        "cpf" => (
            t("CPF"),
            t("Brazilian taxpayer number, checked by its two check digits."),
        ),
        "cnpj" => (
            t("CNPJ"),
            t("Brazilian company number, letters allowed, checked by its two check digits."),
        ),
        "iban" => (
            t("IBAN"),
            t(
                "International bank account number, checked by its country, length and check digits.",
            ),
        ),
        "card_in_text" => (
            t("Card number inside a text"),
            t("13–19 digits that pass the Luhn check, even inside a longer text."),
        ),
        "phone" => (
            t("Phone number"),
            t("A number written with + and a country code, or with an area code in brackets."),
        ),
        _ => ("", ""),
    }
}

fn group_title(g: engine::Group) -> &'static str {
    match g {
        engine::Group::DocumentsBrazil => t("Documents: Brazil"),
        engine::Group::Banking => t("Banking"),
        engine::Group::Contact => t("Contact"),
    }
}

/// A rule's English name (from `rules`) in the language shown. The person's own are as typed.
pub(super) fn shown_name(hit: &Hit) -> String {
    if hit.own {
        return hit.name.clone();
    }
    match hit.name.as_str() {
        "Card number" => t("Card number"),
        "Password" => t("Password"),
        "Secret key" => t("Secret key"),
        "CPF" => t("CPF"),
        "CNPJ" => t("CNPJ"),
        "IBAN" => t("IBAN"),
        "Card number inside a text" => t("Card number inside a text"),
        "Phone number" => t("Phone number"),
        other => other,
    }
    .to_string()
}

fn builtin_texts(id: &str) -> (&'static str, &'static str) {
    match id {
        rules::CARD => (
            t("Card numbers"),
            t("13–19 digits that pass the Luhn check"),
        ),
        rules::PASSWORD => (
            t("Passwords"),
            t("One word, 8–64 characters, 3 kinds of characters"),
        ),
        _ => (
            t("Secret keys"),
            t("Key prefixes, login tokens, private-key blocks"),
        ),
    }
}

impl SensitiveList<'_> {
    fn slots(&self) -> Vec<Slot> {
        let mut out: Vec<Slot> = BUILTIN_IDS.iter().map(|id| Slot::Builtin(id)).collect();
        for (i, e) in self.st.sensitive_rules.0.iter().enumerate() {
            let is_builtin_row = matches!(
                e,
                RuleEntry::Rule(r) if r.kind == RuleKind::Builtin && BUILTIN_IDS.contains(&r.id.as_str())
            );
            if !is_builtin_row {
                out.push(Slot::Entry(i));
            }
        }
        out
    }

    /// What a rule with this action does, in words, given the choices above the list.
    fn words(&self, action: RuleAction) -> String {
        match action {
            RuleAction::AiOnly => t("not shared with AI tools").to_string(),
            RuleAction::Sensitive if !self.st.detect_sensitive => {
                t("not applied while spotting is off").to_string()
            }
            RuleAction::Sensitive => match self.st.sensitive_action {
                SensitiveAction::Expire => t("made temporary"),
                SensitiveAction::Ignore => t("not recorded"),
                SensitiveAction::Keep => t("kept hidden"),
            }
            .to_string(),
        }
    }

    fn rule_mut(&mut self, slot: Slot) -> Option<&mut SensitiveRule> {
        match slot {
            Slot::Entry(i) => match self.st.sensitive_rules.0.get_mut(i) {
                Some(RuleEntry::Rule(r)) => Some(r),
                _ => None,
            },
            Slot::Builtin(_) => None,
        }
    }
}

const ACTIONS: [RuleAction; 2] = [RuleAction::Sensitive, RuleAction::AiOnly];

impl RuleList for SensitiveList<'_> {
    fn shape(&self) -> Shape {
        Shape {
            salt: "sensitive-rules",
            switchable: true,
            names: true,
            plain: false,
            actions: &[
                "Sensitive: temporary or hidden, like a password",
                "AI only: it stays in your history, but no AI tool gets it",
            ],
            form_note: Some(
                "Items you copied before are kept as they are; AI tools stop getting them now.",
            ),
            test_hint: "Paste a text to see which rule matches it. Nothing you paste here is saved.",
            empty: "No rules yet.",
        }
    }

    fn rows(&self) -> Vec<Row> {
        let builtin_words = self.words(RuleAction::Sensitive);
        self.slots()
            .into_iter()
            .map(|slot| match slot {
                Slot::Builtin(id) => {
                    let (name, detail) = builtin_texts(id);
                    Row {
                        name: name.to_string(),
                        kind: t("Built in").to_string(),
                        action: builtin_words.clone(),
                        detail: detail.to_string(),
                        on: self.st.sensitive_rules.builtin_on(id),
                        can_switch: true,
                        can_edit: false,
                        can_remove: false,
                        choices: Vec::new(),
                        problem: None,
                    }
                }
                Slot::Entry(i) => match &self.st.sensitive_rules.0[i] {
                    RuleEntry::Unread(v) => unavailable(
                        v.get("id")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or(t("Unknown rule")),
                    ),
                    RuleEntry::Rule(r) => match r.kind {
                        RuleKind::Catalog => match engine::entry(&r.id) {
                            Some(e) => {
                                let action = r.action.unwrap_or_else(|| rules::default_action(e));
                                let (name, detail) = catalog_texts(&r.id);
                                Row {
                                    name: name.to_string(),
                                    kind: t("Catalogue").to_string(),
                                    action: self.words(action),
                                    detail: detail.to_string(),
                                    on: r.enabled,
                                    can_switch: true,
                                    can_edit: false,
                                    can_remove: true,
                                    choices: choices(action),
                                    problem: None,
                                }
                            }
                            None => unavailable(&r.id),
                        },
                        RuleKind::Custom => {
                            let action = r.action.unwrap_or(RuleAction::Sensitive);
                            let problem = engine::check_pattern(&r.pattern).err().map(|e| {
                                let why = e.to_string();
                                let why = why.lines().last().unwrap_or("").trim();
                                let why = why.strip_prefix("error: ").unwrap_or(why);
                                tf("Not in use: {}", &[&why])
                            });
                            Row {
                                name: r.name.clone(),
                                kind: t("Yours").to_string(),
                                action: self.words(action),
                                detail: r.pattern.clone(),
                                on: r.enabled,
                                can_switch: true,
                                can_edit: true,
                                can_remove: true,
                                choices: choices(action),
                                problem,
                            }
                        }
                        // A built-in rule this build does not know (a newer version's).
                        RuleKind::Builtin => unavailable(&r.id),
                    },
                },
            })
            .collect()
    }

    fn switch(&mut self, row: usize, on: bool) {
        match self.slots().get(row).copied() {
            Some(Slot::Builtin(id)) => self.st.sensitive_rules.set_builtin(id, on),
            Some(slot) => {
                if let Some(r) = self.rule_mut(slot) {
                    r.enabled = on;
                }
            }
            None => {}
        }
    }

    fn remove(&mut self, row: usize) {
        if let Some(Slot::Entry(i)) = self.slots().get(row).copied() {
            self.st.sensitive_rules.0.remove(i);
        }
    }

    fn choose(&mut self, row: usize, choice: usize) {
        let Some(&action) = ACTIONS.get(choice) else {
            return;
        };
        if let Some(slot) = self.slots().get(row).copied()
            && let Some(r) = self.rule_mut(slot)
        {
            r.action = Some(action);
        }
    }

    fn catalogue(&self) -> Vec<CatalogEntry> {
        engine::CATALOG
            .iter()
            .map(|e| {
                let (name, description) = catalog_texts(e.id);
                CatalogEntry {
                    key: e.id,
                    group: group_title(e.group),
                    name: name.to_string(),
                    description: description.to_string(),
                    example_match: e.example_match,
                    example_miss: e.example_miss,
                    added: self.st.sensitive_rules.find(e.id).is_some(),
                }
            })
            .collect()
    }

    fn add(&mut self, key: &str) {
        if let Some(e) = engine::entry(key)
            && self.st.sensitive_rules.find(key).is_none()
        {
            self.st
                .sensitive_rules
                .0
                .push(RuleEntry::Rule(SensitiveRule::catalog(
                    key,
                    rules::default_action(e),
                )));
        }
    }

    fn draft(&self, row: usize) -> Option<Draft> {
        let Slot::Entry(i) = self.slots().get(row).copied()? else {
            return None;
        };
        let RuleEntry::Rule(r) = &self.st.sensitive_rules.0[i] else {
            return None;
        };
        (r.kind == RuleKind::Custom).then(|| Draft {
            name: r.name.clone(),
            description: r.description.clone(),
            pattern: r.pattern.clone(),
            action: ACTIONS
                .iter()
                .position(|a| Some(*a) == r.action)
                .unwrap_or(0),
            plain: false,
        })
    }

    fn name_taken(&self, name: &str, editing: Option<usize>) -> bool {
        let except = editing.and_then(|row| match self.slots().get(row) {
            Some(Slot::Entry(i)) => Some(*i),
            _ => None,
        });
        self.st.sensitive_rules.custom_name_in_use(name, except)
    }

    fn save(&mut self, editing: Option<usize>, d: &Draft) {
        let action = ACTIONS
            .get(d.action)
            .copied()
            .unwrap_or(RuleAction::Sensitive);
        let slot = editing.and_then(|row| self.slots().get(row).copied());
        if let Some(Slot::Entry(i)) = slot
            && let Some(RuleEntry::Rule(r)) = self.st.sensitive_rules.0.get_mut(i)
        {
            r.name = d.name.trim().to_string();
            r.description = d.description.trim().to_string();
            r.pattern = d.pattern.trim().to_string();
            r.action = Some(action);
            return;
        }
        let id = self.st.sensitive_rules.next_custom_id();
        self.st
            .sensitive_rules
            .0
            .push(RuleEntry::Rule(SensitiveRule::custom(
                id,
                &d.name,
                &d.description,
                &d.pattern,
                action,
            )));
    }

    fn test(&self, text: &str) -> String {
        match rules::test(self.st, text) {
            Verdict::None => t("No rule matches this text.").to_string(),
            Verdict::Sensitive(hit) => tf(
                "Matches {}: a copy of it would be {}.",
                &[&shown_name(&hit), &self.words(RuleAction::Sensitive)],
            ),
            Verdict::AiOnly(hit) => tf(
                "Matches {}: it stays in your history, but no AI tool gets it.",
                &[&shown_name(&hit)],
            ),
        }
    }
}

fn choices(current: RuleAction) -> Vec<Choice> {
    vec![
        Choice {
            label: t("Sensitive: temporary or hidden, like a password"),
            current: current == RuleAction::Sensitive,
        },
        Choice {
            label: t("AI only: it stays in your history, but no AI tool gets it"),
            current: current == RuleAction::AiOnly,
        },
    ]
}

/// A rule this build can't read: shown, switched off, never changed.
fn unavailable(what: &str) -> Row {
    Row {
        name: what.to_string(),
        kind: t("Not available in this version").to_string(),
        action: String::new(),
        detail: String::new(),
        on: false,
        can_switch: false,
        can_edit: false,
        can_remove: true,
        choices: Vec::new(),
        problem: None,
    }
}
