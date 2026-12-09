//! The sensitive-text rules at run time (#360, docs/specs/sensitive-text-rules.md): what
//! `Settings.sensitive_rules` means, compiled once into a [`RuleSet`] over the shared matcher
//! of `clipcraft_text::rules`. No window here: Settings' list is `rules_ui.rs`.
//!
//! * A rule of the action **Don't save** (#367; what "Don't save text like this" in Exclusions
//!   was) runs first: a copy of a text it matches is never saved and no other rule sees it. It
//!   does not depend on the master switch, and it is not in the names an AI tool is told (it
//!   keeps a matching history item from a tool at read time, as the patterns always did).
//!   Unlike the others it accepts a pattern that matches the empty text, as the old list did:
//!   a pattern that used to stop a copy must not silently stop.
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
        "pis" => Some("PIS/PASEP/NIT"),
        "cnh" => Some("CNH"),
        "titulo_eleitor" => Some("Voter ID (título de eleitor)"),
        "renavam" => Some("Renavam"),
        "cns" => Some("SUS card (CNS)"),
        "pix_code" => Some("PIX copy-and-paste code"),
        "boleto_line" => Some("Boleto or utility-bill line"),
        "br_plate" => Some("Mercosul vehicle plate"),
        "br_cep" => Some("CEP (postal code)"),
        "pt_nif" => Some("NIF"),
        "es_dni_nie" => Some("DNI / NIE"),
        "mx_curp" => Some("CURP"),
        "mx_rfc" => Some("RFC"),
        "ar_cuit" => Some("CUIT/CUIL"),
        "cl_rut" => Some("RUT"),
        "us_ssn" => Some("Social Security number"),
        "ca_sin" => Some("SIN"),
        "uk_ni" => Some("National Insurance number"),
        "de_steuer_id" => Some("Steuer-ID"),
        "fr_nir" => Some("NIR (social security number)"),
        "email" => Some("Email address"),
        "six_digits" => Some("6-digit codes, like 482913 (one-time codes)"),
        "long_numbers" => Some("Long numbers (10 digits or more)"),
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

/// "(?i)" and the escaped words: the pattern "anything containing: word" (any capitals).
pub(crate) fn word_pattern(word: &str) -> String {
    format!("(?i){}", regex::escape(word))
}

/// The word, if `pat` is exactly what `word_pattern` makes ("(?i)password" from the old
/// Examples menu is one). Anything else is a real pattern.
pub(crate) fn pattern_word(pat: &str) -> Option<String> {
    let rest = pat.trim().strip_prefix("(?i)")?;
    let mut word = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        word.push(if c == '\\' { chars.next()? } else { c });
    }
    let plain = !word.is_empty() && word.trim() == word && !word.contains(',');
    (plain && regex::escape(&word) == rest).then_some(word)
}

/// What a rule of the person's own is called to an AI tool: its name as typed, or "Your rule" for
/// one the old list made and that has no name (its pattern is never told).
fn own_english(r: &clipcraft_model::rules::SensitiveRule) -> String {
    match r.name.trim() {
        "" => "Your rule".to_string(),
        name => name.to_string(),
    }
}

/// A rule in force: it is on, this build knows it, and its pattern compiles.
struct Active {
    english: String,
    /// What Settings' "Test a text" calls it: the name as typed, or the pattern of a rule with
    /// none (the list shows a word as "Contains “word”").
    shown: String,
    action: RuleAction,
    /// The person's own rule (its name is as typed), not the catalogue's.
    own: bool,
}

/// The rules in force, compiled once. Built from the settings of the moment.
pub(crate) struct RuleSet {
    matcher: Matcher,
    active: Vec<Active>,
    /// The "Don't save" rules: asked first, about the whole text (#367).
    dont_save: Matcher,
    dont_active: Vec<Active>,
    /// Those of them the person set in this list (not `migrated` from the old list): they also
    /// keep a matching snippet's text from AI tools, by these names.
    dont_snippets: Matcher,
    dont_snippet_names: Vec<String>,
    /// How many of `dont_snippet_names` are the person's own rules (counted in `own_rules`).
    dont_own: usize,
    builtin: [bool; 3],
    custom: usize,
}

impl RuleSet {
    pub(crate) fn new(settings: &Settings) -> Self {
        let rules = &settings.sensitive_rules;
        let mut sources = Vec::new();
        let mut active = Vec::new();
        let mut dont_sources = Vec::new();
        let mut dont_active = Vec::new();
        let mut snippet_sources = Vec::new();
        let mut dont_snippet_names = Vec::new();
        let mut dont_own = 0;
        let mut custom = 0;
        for e in &rules.0 {
            let RuleEntry::Rule(r) = e else { continue };
            if !r.enabled {
                continue;
            }
            // What the rule finds, what it is called, what it does, whether it is the person's.
            let (source, english, action, own) = match r.kind {
                RuleKind::Builtin => continue,
                RuleKind::Catalog => {
                    if let Some(entry) = engine::entry(&r.id) {
                        (
                            Source::checked(entry.pattern, entry.check),
                            catalog_name(&r.id).unwrap_or(&r.id).to_string(),
                            r.action.unwrap_or_else(|| default_action(entry)),
                            false,
                        )
                    } else if let Some(preset) = engine::preset(&r.id) {
                        (
                            Source::new(preset.pattern),
                            catalog_name(&r.id).unwrap_or(&r.id).to_string(),
                            r.action.unwrap_or(RuleAction::DontSave),
                            false,
                        )
                    } else {
                        continue;
                    }
                }
                RuleKind::Custom => {
                    let action = r.action.unwrap_or(RuleAction::Sensitive);
                    if action != RuleAction::DontSave {
                        custom += 1;
                        if engine::check_pattern(&r.pattern).is_err() {
                            continue;
                        }
                    }
                    (Source::new(r.pattern.trim()), own_english(r), action, true)
                }
            };
            let shown = match (own, r.name.trim()) {
                (true, "") => r.pattern.trim().to_string(),
                _ => english.clone(),
            };
            let entry = Active {
                english,
                shown,
                action,
                own,
            };
            if action == RuleAction::DontSave {
                if !r.migrated {
                    snippet_sources.push(source.clone());
                    dont_snippet_names.push(entry.english.clone());
                    dont_own += usize::from(own);
                }
                dont_sources.push(source);
                dont_active.push(entry);
            } else {
                sources.push(source);
                active.push(entry);
            }
        }
        Self {
            matcher: Matcher::new(&sources),
            active,
            dont_save: Matcher::new(&dont_sources),
            dont_active,
            dont_snippets: Matcher::new(&snippet_sources),
            dont_snippet_names,
            dont_own,
            builtin: [CARD, PASSWORD, SECRET_KEY].map(|id| rules.builtin_on(id)),
            custom,
        }
    }

    /// Does a "Don't save" rule match `text`? The whole text, trimmed, as the old list asked.
    pub(crate) fn dont_save(&self, text: &str) -> bool {
        self.dont_save.is_match(text.trim(), Scope::Anywhere)
    }

    /// The names of the "Don't save" rules the person set in this list (not those `migrated`
    /// from the old list) that match a snippet's text: such a text is kept from AI tools too,
    /// so the strongest action never shares more than "AI only" (adversarial review of 0.14.0).
    /// Asked as [`RuleSet::dont_save`] asks, about the whole text.
    pub(crate) fn dont_save_snippet_names(&self, text: &str) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for i in self.dont_snippets.matching(text.trim(), Scope::Anywhere) {
            let n = self.dont_snippet_names[i].as_str();
            if !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }

    /// Does one of those rules (see [`RuleSet::dont_save_snippet_names`]) match `text`? What a
    /// snippet's title and description are asked, as the other rules are asked there.
    pub(crate) fn dont_save_snippet_matches(&self, text: &str) -> bool {
        self.dont_snippets.is_match(text.trim(), Scope::Anywhere)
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

    /// The name of rule number `i` as the person reads it (#368, the notice that a copy became
    /// temporary): a catalogue rule in the language in use, their own as typed. Never the
    /// pattern, and never the text.
    pub(crate) fn shown_name(&self, i: u16) -> Option<String> {
        let a = self.active.get(usize::from(i))?;
        Some(if a.own {
            a.english.clone()
        } else {
            crate::i18n::t(&a.english).to_string()
        })
    }

    /// The catalogue rules in force, by name: what `status` tells an AI tool is kept from it.
    /// With them, the "Don't save" catalogue rules that also keep a snippet's text from AI tools
    /// (not one `migrated` from the old list).
    pub(crate) fn catalog_names(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .active
            .iter()
            .filter(|a| !a.own)
            .map(|a| a.english.clone())
            .collect();
        for n in &self.dont_snippet_names {
            let own = self.dont_active.iter().any(|a| a.own && a.english == *n);
            if !own && !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }

    /// How many of the person's own rules are on (their names and patterns are never told),
    /// with the "Don't save" ones that also keep a snippet's text from AI tools.
    pub(crate) fn custom_count(&self) -> usize {
        self.custom + self.dont_own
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
    /// A copy of it would never be saved (#367).
    DontSave(Hit),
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
        name: set.active[i].shown.clone(),
        own: set.active[i].own,
    };
    if let Some(i) = set.dont_save.first(text.trim(), Scope::Anywhere) {
        return Verdict::DontSave(Hit {
            name: set.dont_active[i].shown.clone(),
            own: set.dont_active[i].own,
        });
    }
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
