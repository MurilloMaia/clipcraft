//! The sensitive-text rules at run time (#360, docs/specs/sensitive-text-rules.md): what
//! `Settings.sensitive_rules` means, compiled once into a [`RuleSet`] over the shared matcher
//! of `clipcraft_text::rules`. No window here: Settings' list is `rules_ui.rs`.
//!
//! * A rule of the action **Sensitive** makes a copy sensitive (like a password) when the copy
//!   is one short line of it (decision D2); the master switch "Spot sensitive text
//!   automatically" turns that off. A rule of the action **AI only** never touches a copy: it
//!   only keeps the text from AI tools, switch or no switch.
//! * An AI tool's read matches every enabled rule anywhere in a text, whatever its action and
//!   whatever the master switch says (`ai_bridge/withheld.rs`).
//! * The three built-in checks (card, password, secret key) are `store::detect_sensitive`; the
//!   list can switch each off for a copy. A read by an AI tool runs them regardless.
//!
//! Names here are English: they go to AI tools and into tests. What the person reads is
//! translated by the list (`rules_ui.rs`).

use clipcraft_model::rules::{RuleAction, RuleEntry, RuleKind};
use clipcraft_model::{Sensitive, Settings};
use clipcraft_text::rules::{self as engine, Matcher, Scope, Source};

/// The id of the built-in card check, and of the two others (in `BUILTIN_IDS`).
pub(crate) const CARD: &str = "card";
pub(crate) const PASSWORD: &str = "password";
pub(crate) const SECRET_KEY: &str = "secret_key";

/// A built-in check's name in English.
pub(crate) fn builtin_name(id: &str) -> Option<&'static str> {
    match id {
        CARD => Some("Card number"),
        PASSWORD => Some("Password"),
        SECRET_KEY => Some("Secret key"),
        _ => None,
    }
}

/// A catalogue rule's name in English (the id is what `settings.json` keeps).
pub(crate) fn catalog_name(id: &str) -> Option<&'static str> {
    match id {
        "cpf" => Some("CPF"),
        "cnpj" => Some("CNPJ"),
        "iban" => Some("IBAN"),
        "card_in_text" => Some("Card number inside a text"),
        "phone" => Some("Phone number"),
        _ => None,
    }
}

/// What a catalogue rule does when the list does not say.
pub(crate) fn default_action(entry: &engine::Entry) -> RuleAction {
    if entry.sensitive_by_default {
        RuleAction::Sensitive
    } else {
        RuleAction::AiOnly
    }
}

/// A rule in force: it is on, this build knows it, and its pattern compiles.
struct Active {
    english: String,
    action: RuleAction,
    /// The person's own rule (its name is as typed), not the catalogue's.
    own: bool,
}

/// The rules in force, compiled once. Built from the settings of the moment.
pub(crate) struct RuleSet {
    matcher: Matcher,
    active: Vec<Active>,
    builtin: [bool; 3],
    custom: usize,
}

impl RuleSet {
    pub(crate) fn new(settings: &Settings) -> Self {
        let rules = &settings.sensitive_rules;
        let mut sources = Vec::new();
        let mut active = Vec::new();
        let mut custom = 0;
        for e in &rules.0 {
            let RuleEntry::Rule(r) = e else { continue };
            if !r.enabled {
                continue;
            }
            match r.kind {
                RuleKind::Builtin => {}
                RuleKind::Catalog => {
                    let Some(entry) = engine::entry(&r.id) else {
                        continue;
                    };
                    sources.push(Source::checked(entry.pattern, entry.check));
                    active.push(Active {
                        english: catalog_name(&r.id).unwrap_or(&r.id).to_string(),
                        action: r.action.unwrap_or_else(|| default_action(entry)),
                        own: false,
                    });
                }
                RuleKind::Custom => {
                    custom += 1;
                    if engine::check_pattern(&r.pattern).is_err() {
                        continue;
                    }
                    sources.push(Source::new(r.pattern.trim()));
                    active.push(Active {
                        english: r.name.trim().to_string(),
                        action: r.action.unwrap_or(RuleAction::Sensitive),
                        own: true,
                    });
                }
            }
        }
        Self {
            matcher: Matcher::new(&sources),
            active,
            builtin: [CARD, PASSWORD, SECRET_KEY].map(|id| rules.builtin_on(id)),
            custom,
        }
    }

    /// Does the list leave this built-in finding on for a copy?
    pub(crate) fn builtin_allows(&self, found: Sensitive) -> bool {
        match found {
            Sensitive::Card => self.builtin[0],
            Sensitive::Password => self.builtin[1],
            Sensitive::SecretKey => self.builtin[2],
            Sensitive::Manual | Sensitive::Rule(_) => true,
        }
    }

    /// The first rule of the action Sensitive that a copy of `text` matches (D2). The number is
    /// the rule's place in this set, what `Sensitive::Rule` holds.
    pub(crate) fn for_copy(&self, text: &str) -> Option<u16> {
        self.matcher
            .matching(text, Scope::Copy)
            .into_iter()
            .find(|&i| self.active[i].action == RuleAction::Sensitive)
            .and_then(|i| u16::try_from(i).ok())
    }

    /// The names of every rule in force that matches `text` anywhere, whatever its action, each
    /// once, in the list's order. What an AI tool's read asks.
    pub(crate) fn names(&self, text: &str) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for i in self.matcher.matching(text, Scope::Anywhere) {
            let n = self.active[i].english.as_str();
            if !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }

    /// Does any rule in force match `text` anywhere?
    pub(crate) fn matches(&self, text: &str) -> bool {
        self.matcher.is_match(text, Scope::Anywhere)
    }

    /// The name of rule number `i` of this set (a `Sensitive::Rule`).
    #[cfg(test)]
    pub(crate) fn name(&self, i: u16) -> Option<&str> {
        self.active.get(usize::from(i)).map(|a| a.english.as_str())
    }

    /// The catalogue rules in force, by name: what `status` tells an AI tool is kept from it.
    pub(crate) fn catalog_names(&self) -> Vec<String> {
        self.active
            .iter()
            .filter(|a| !a.own)
            .map(|a| a.english.clone())
            .collect()
    }

    /// How many of the person's own rules are on (their names and patterns are never told).
    pub(crate) fn custom_count(&self) -> usize {
        self.custom
    }
}

/// The rule that decided, for "Test a text": its English name, and whether it is the person's
/// own (then the name is as typed and never translated).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hit {
    pub(crate) name: String,
    pub(crate) own: bool,
}

/// What a rule of the list would do with a text, for "Test a text" in Settings and for tests:
/// the first rule that matches in order, built-in checks first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Nothing matches.
    None,
    /// A copy of it would be sensitive.
    Sensitive(Hit),
    /// A copy stays as it is, but an AI tool does not get it.
    AiOnly(Hit),
}

/// What happens to `text` when it is copied, and what an AI tool is told: the same decisions as
/// the real paths, over the settings given.
pub(crate) fn test(settings: &Settings, text: &str) -> Verdict {
    let set = RuleSet::new(settings);
    let hit = |i: usize| Hit {
        name: set.active[i].english.clone(),
        own: set.active[i].own,
    };
    if settings.detect_sensitive {
        if let Some(found) = crate::store::detect_sensitive(text)
            && set.builtin_allows(found)
        {
            let id = match found {
                Sensitive::Card => CARD,
                Sensitive::Password => PASSWORD,
                _ => SECRET_KEY,
            };
            return Verdict::Sensitive(Hit {
                name: builtin_name(id).unwrap_or(id).to_string(),
                own: false,
            });
        }
        if let Some(i) = set.for_copy(text) {
            return Verdict::Sensitive(hit(usize::from(i)));
        }
    }
    match set.matcher.first(text, Scope::Anywhere) {
        Some(i) => Verdict::AiOnly(hit(i)),
        None => Verdict::None,
    }
}

/// A rule of the person's own, as stored, for tests.
#[cfg(test)]
pub(crate) fn custom(id: &str, name: &str, pattern: &str, action: RuleAction) -> RuleEntry {
    RuleEntry::Rule(clipcraft_model::rules::SensitiveRule::custom(
        id.into(),
        name,
        "",
        pattern,
        action,
    ))
}

#[cfg(test)]
mod tests;
