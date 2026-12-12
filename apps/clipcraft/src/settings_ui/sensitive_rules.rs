//! Settings → Privacy & secrets → Text rules: the one list of rules (#360, #367), as an adapter of
//! the shared list component (`rules_list`) over `Settings.sensitive_rules`. Each rule has one
//! of three actions, in the order they apply: Don't save, Sensitive, AI only. The three built-in
//! checks come first (they are code: they can be switched off, nothing else), then the rules in
//! the settings file, in its order: catalogue rules, the person's own, and anything a newer
//! version wrote that this build can't read (shown as "Not available in this version", never
//! changed, and removed only when the person says so).

use super::rules_dialog;
use super::rules_list::{
    self, CatalogEntry, Choice, Draft, Row, RuleList, Shape, TagInfo, TryRow, TrySection,
};
use crate::i18n::{t, tf, tn};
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
        "pis" => (
            t("PIS/PASEP/NIT"),
            t("Brazilian worker registration number, checked by its check digit."),
        ),
        "cnh" => (
            t("CNH"),
            t(
                "Brazilian driver's licence number, checked by its two check digits. It finds any 11-digit number that passes the check.",
            ),
        ),
        "titulo_eleitor" => (
            t("Voter ID (título de eleitor)"),
            t(
                "Brazilian voter registration number: 12 digits with a state code and two check digits.",
            ),
        ),
        "renavam" => (
            t("Renavam"),
            t("Brazilian vehicle registration number, 11 digits, checked by its check digit."),
        ),
        "cns" => (
            t("SUS card (CNS)"),
            t("Brazilian national health card number, 15 digits, checked by its weighted sum."),
        ),
        "pix_code" => (
            t("PIX copy-and-paste code"),
            t(
                "A PIX payment code (it starts with 000201) whose CRC at the end is right. It names who is paid, and may hold an amount.",
            ),
        ),
        "boleto_line" => (
            t("Boleto or utility-bill line"),
            t(
                "The 47 or 48 digits of a boleto or utility bill, with the check digit of every field right.",
            ),
        ),
        "br_plate" => (
            t("Mercosul vehicle plate"),
            t("Three letters, a digit, a letter and two digits, like ABC1D23."),
        ),
        "br_cep" => (
            t("CEP (postal code)"),
            t("Brazilian postal code written 12345-678."),
        ),
        "pt_nif" => (
            t("NIF"),
            t("Portuguese taxpayer number, nine digits, checked by its check digit."),
        ),
        "es_dni_nie" => (
            t("DNI / NIE"),
            t(
                "Spanish identity number: eight digits (DNI) or X, Y or Z and seven digits (NIE), with its check letter.",
            ),
        ),
        "mx_curp" => (
            t("CURP"),
            t("Mexican population registry key, 18 characters, checked by its check digit."),
        ),
        "mx_rfc" => (
            t("RFC"),
            t(
                "Mexican taxpayer key for a person (13 characters) or a company (12), checked by its last character.",
            ),
        ),
        "ar_cuit" => (
            t("CUIT/CUIL"),
            t("Argentine tax or labour ID, 11 digits with a check digit."),
        ),
        "cl_rut" => (
            t("RUT"),
            t("Chilean national ID, written 12.345.678-5, with its check digit or K."),
        ),
        "us_ssn" => (
            t("Social Security number"),
            t(
                "US Social Security number written 123-45-6789, leaving out the area, group and serial numbers that are never issued.",
            ),
        ),
        "ca_sin" => (
            t("SIN"),
            t("Canadian Social Insurance Number written 123-456-789, checked by the Luhn check."),
        ),
        "uk_ni" => (
            t("National Insurance number"),
            t(
                "UK National Insurance number, like AB 12 34 56 C, leaving out the prefixes that are never issued.",
            ),
        ),
        "de_steuer_id" => (
            t("Steuer-ID"),
            t(
                "German tax ID, 11 digits, checked by its check digit and the rule on repeated digits.",
            ),
        ),
        "fr_nir" => (
            t("NIR (social security number)"),
            t("French social security number, 15 digits, checked by its two-digit key."),
        ),
        "email" => (
            t("Email address"),
            t("Any email address. It finds one in most signatures and snippets."),
        ),
        "six_digits" => (
            preset_name("six_digits"),
            t("A text that is only six digits."),
        ),
        "long_numbers" => (
            preset_name("long_numbers"),
            t("A text that is only digits, ten or more."),
        ),
        _ => ("", ""),
    }
}

/// The two presets' names (they were "Don't save text like this" choices before #367).
fn preset_name(id: &str) -> &'static str {
    match id {
        "six_digits" => t("6-digit codes, like 482913 (one-time codes)"),
        _ => t("Long numbers (10 digits or more)"),
    }
}

/// What a rule of the person's own is called in the list: its name, or, for one the old "Don't
/// save text like this" made, the word it looks for or its pattern.
fn own_title(r: &SensitiveRule) -> String {
    let name = r.name.trim();
    if !name.is_empty() {
        return name.to_string();
    }
    match rules::pattern_word(&r.pattern) {
        Some(w) => tf("Contains “{}”", &[&w]),
        None => r.pattern.trim().to_string(),
    }
}

/// A tag's name in the language shown.
pub(super) fn tag_title(tag: engine::Tag) -> &'static str {
    use engine::Tag::*;
    match tag {
        Global => t("Global"),
        Brazil => t("Brazil"),
        UnitedStates => t("United States"),
        UnitedKingdom => t("United Kingdom"),
        Portugal => t("Portugal"),
        Spain => t("Spain"),
        Germany => t("Germany"),
        France => t("France"),
        Mexico => t("Mexico"),
        Argentina => t("Argentina"),
        Chile => t("Chile"),
        Canada => t("Canada"),
        Documents => t("Documents"),
        TaxId => t("Tax ID"),
        Banking => t("Banking"),
        Payments => t("Payments"),
        Contact => t("Contact"),
        Numbers => t("Numbers"),
        Broad => t("Broad"),
    }
}

/// The place tag of an entry.
fn place(tags: &[engine::Tag]) -> engine::Tag {
    tags.iter()
        .copied()
        .find(|t| t.family() == engine::Family::Where)
        .unwrap_or(engine::Tag::Global)
}

/// The person's country as a place tag, which decides the order of the catalogue and nothing
/// else: the system's country, else the app's language (pt to Brazil, es to Spain, de to
/// Germany, fr to France; English alone gives none). A check picture takes it from
/// `CLIPCRAFT_COUNTRY=<code>|none` (default: Brazil for the Portuguese interface, none
/// otherwise), so that two machines draw the same picture.
pub(super) fn home_place() -> Option<engine::Tag> {
    use crate::i18n::Language;
    let by_language = || match crate::i18n::current_language() {
        Language::Portuguese => Some(engine::Tag::Brazil),
        Language::Spanish => Some(engine::Tag::Spain),
        Language::German => Some(engine::Tag::Germany),
        Language::French => Some(engine::Tag::France),
        _ => None,
    };
    if crate::hooks::active() {
        return match crate::hooks::var("CLIPCRAFT_COUNTRY") {
            Some(v) => engine::Tag::of_country(&v),
            None => (crate::i18n::current_language() == Language::Portuguese)
                .then_some(engine::Tag::Brazil),
        };
    }
    // Tests never read the machine's country: the order would depend on where they run.
    if cfg!(test) {
        return by_language();
    }
    crate::i18n::system_country()
        .and_then(|c| engine::Tag::of_country(&c))
        .or_else(by_language)
}

/// Where an entry's place stands in the catalogue: the person's country, then Global, then the
/// other countries A to Z in the language shown.
pub(super) fn place_order(place: engine::Tag, home: Option<engine::Tag>) -> (u8, String) {
    if Some(place) == home {
        (0, String::new())
    } else if place == engine::Tag::Global {
        (1, String::new())
    } else {
        (2, crate::i18n::fold(tag_title(place)))
    }
}

fn tag_infos(tags: &[engine::Tag]) -> Vec<TagInfo> {
    tags.iter()
        .map(|t| TagInfo {
            id: t.id(),
            name: tag_title(*t).to_string(),
        })
        .collect()
}

/// A rule's English name (from `rules`) in the language shown. The person's own are as typed.
pub(super) fn shown_name(hit: &Hit) -> String {
    if hit.own {
        // A rule with no name is called by its pattern; a word reads as the word.
        return match rules::pattern_word(&hit.name) {
            Some(w) => tf("Contains “{}”", &[&w]),
            None => hit.name.clone(),
        };
    }
    match hit.name.as_str() {
        "Card number" => t("Card number"),
        "Password" => t("Password"),
        "Secret key" => t("Secret key"),
        "6-digit codes, like 482913 (one-time codes)" => preset_name("six_digits"),
        "Long numbers (10 digits or more)" => preset_name("long_numbers"),
        // A catalogue rule: its English name (what AI tools are told) in the language shown.
        other => match engine::CATALOG
            .iter()
            .find(|e| rules::catalog_name(e.id) == Some(other))
        {
            Some(e) => catalog_texts(e.id).0,
            None => other,
        },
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
    /// The rows in the order the rules apply (#367): the "Don't save" rules, then the built-in
    /// checks and the "Sensitive" rules, then "AI only", each in the order of the file; what
    /// this build cannot read comes last.
    fn slots(&self) -> Vec<Slot> {
        let mut keyed: Vec<(u8, Slot)> = BUILTIN_IDS
            .iter()
            .map(|id| (1, Slot::Builtin(id)))
            .collect();
        for (i, e) in self.st.sensitive_rules.0.iter().enumerate() {
            let key = match e {
                RuleEntry::Rule(r) => match r.kind {
                    RuleKind::Builtin if BUILTIN_IDS.contains(&r.id.as_str()) => continue,
                    _ => match effective_action(r) {
                        Some(RuleAction::DontSave) => 0,
                        Some(RuleAction::Sensitive) => 1,
                        Some(RuleAction::AiOnly) => 2,
                        None => 3,
                    },
                },
                RuleEntry::Unread(_) => 3,
            };
            keyed.push((key, Slot::Entry(i)));
        }
        keyed.sort_by_key(|(key, _)| *key);
        keyed.into_iter().map(|(_, slot)| slot).collect()
    }

    /// What a rule with this action does, in words, given the choices above the list.
    fn words(&self, action: RuleAction) -> String {
        match action {
            RuleAction::DontSave => t("never saved").to_string(),
            // "text": what is not shared is the copied text (the words beside it, "made temporary",
            // agree with it), not the rule or a folder.
            RuleAction::AiOnly => crate::i18n::tc("text", "not shared with AI tools").to_string(),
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

    /// A row for a catalogue entry or preset, in use or not.
    fn catalog_row(
        &self,
        id: &'static str,
        tags: &'static [engine::Tag],
        examples: (&'static str, &'static str),
        added: bool,
    ) -> TryRow {
        let action = match (engine::entry(id), engine::preset(id)) {
            (Some(e), _) => rules::default_action(e),
            _ => RuleAction::DontSave,
        };
        let (name, description) = catalog_texts(id);
        TryRow {
            key: id.to_string(),
            add_key: (!added).then_some(id),
            section: if added {
                TrySection::Yours
            } else {
                TrySection::Catalogue
            },
            name: name.to_string(),
            does: self.words(action),
            description: description.to_string(),
            tags: tag_infos(tags),
            broad: tags.contains(&engine::Tag::Broad),
            examples: Some(examples),
            excerpt: None,
            added,
            off: false,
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

/// What a rule does, as the list shows it. None for a rule this build does not know.
fn effective_action(r: &SensitiveRule) -> Option<RuleAction> {
    match r.kind {
        RuleKind::Catalog => {
            let default = match (engine::entry(&r.id), engine::preset(&r.id)) {
                (Some(e), _) => rules::default_action(e),
                (None, Some(_)) => RuleAction::DontSave,
                (None, None) => return None,
            };
            Some(r.action.unwrap_or(default))
        }
        RuleKind::Custom => Some(r.action.unwrap_or(RuleAction::Sensitive)),
        RuleKind::Builtin => None,
    }
}

/// The actions in the order they apply, which is the order the menu and the form list them.
const ACTIONS: [RuleAction; 3] = [
    RuleAction::DontSave,
    RuleAction::Sensitive,
    RuleAction::AiOnly,
];

impl RuleList for SensitiveList<'_> {
    fn shape(&self) -> Shape {
        Shape {
            salt: "text-rules",
            switchable: true,
            names: true,
            plain: true,
            actions: &[
                "Don't save: a copy that matches is never saved, and AI tools don't get a snippet with it",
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
                            None => match engine::preset(&r.id) {
                                Some(_) => {
                                    let action = r.action.unwrap_or(RuleAction::DontSave);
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
                        },
                        RuleKind::Custom => {
                            let action = r.action.unwrap_or(RuleAction::Sensitive);
                            // "Don't save" keeps what the old list did: a pattern that matches
                            // the empty text still works, so it is not called unusable.
                            let problem = match engine::check_pattern(&r.pattern) {
                                Err(engine::PatternError::MatchesEmpty)
                                    if action == RuleAction::DontSave =>
                                {
                                    None
                                }
                                Err(e) => {
                                    Some(tf("Not in use: {}", &[&rules_list::pattern_problem(&e)]))
                                }
                                Ok(()) => None,
                            };
                            let title = own_title(r);
                            let unnamed = r.name.trim().is_empty();
                            Row {
                                kind: if unnamed && rules::pattern_word(&r.pattern).is_some() {
                                    t("Word").to_string()
                                } else {
                                    t("Yours").to_string()
                                },
                                detail: if unnamed && title == r.pattern.trim() {
                                    String::new()
                                } else {
                                    r.pattern.clone()
                                },
                                name: title,
                                action: self.words(action),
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
            // Chosen here: no longer only what the old list did (see `SensitiveRule::migrated`).
            r.migrated = false;
        }
    }

    fn catalogue(&self) -> Vec<CatalogEntry> {
        let home = home_place();
        let entries = engine::CATALOG.iter().map(|e| {
            (
                e.id,
                e.tags,
                e.example_match,
                e.example_miss,
                rules::default_action(e),
            )
        });
        let presets = engine::PRESETS.iter().map(|p| {
            (
                p.id,
                p.tags,
                p.example_match,
                p.example_miss,
                RuleAction::DontSave,
            )
        });
        // By place, in the catalogue's order inside each (the sort is stable).
        let mut all: Vec<_> = entries.chain(presets).collect();
        all.sort_by_cached_key(|(_, tags, ..)| place_order(place(tags), home));
        all.into_iter()
            .map(|(id, tags, example_match, example_miss, action)| {
                let (name, description) = catalog_texts(id);
                CatalogEntry {
                    key: id,
                    name: name.to_string(),
                    description: description.to_string(),
                    example_match,
                    example_miss,
                    added: self.st.sensitive_rules.find(id).is_some(),
                    tags: tag_infos(tags),
                    does: self.words(action),
                    broad: tags.contains(&engine::Tag::Broad),
                }
            })
            .collect()
    }

    /// The chips: the person's country, Global, the other countries A to Z, then the kinds.
    fn tags(&self) -> Vec<TagInfo> {
        let home = home_place();
        let mut places: Vec<engine::Tag> = engine::Tag::ALL
            .iter()
            .copied()
            .filter(|t| t.family() == engine::Family::Where)
            .collect();
        places.sort_by_cached_key(|t| place_order(*t, home));
        let kinds = engine::Tag::ALL
            .iter()
            .copied()
            .filter(|t| t.family() == engine::Family::Kind);
        tag_infos(&places.into_iter().chain(kinds).collect::<Vec<_>>())
    }

    fn try_rows(&self, text: &str) -> Vec<TryRow> {
        let text = text.replace(['\r', '\n'], " ");
        if text.trim().is_empty() {
            return Vec::new();
        }
        let mut rows: Vec<TryRow> = Vec::new();
        // The built-in check that takes the whole text, if it applies.
        if let Some(found) = crate::store::detect_sensitive(&text) {
            let id = match found {
                clipcraft_model::Sensitive::Card => rules::CARD,
                clipcraft_model::Sensitive::Password => rules::PASSWORD,
                _ => rules::SECRET_KEY,
            };
            let (name, detail) = builtin_texts(id);
            rows.push(TryRow {
                key: format!("builtin:{id}"),
                add_key: None,
                section: TrySection::Yours,
                name: name.to_string(),
                does: self.words(RuleAction::Sensitive),
                description: detail.to_string(),
                tags: Vec::new(),
                broad: false,
                examples: None,
                excerpt: None,
                added: false,
                off: !self.st.sensitive_rules.builtin_on(id),
            });
        }
        // Every rule in the list (switched off ones too), then the entries not added yet.
        let mut sources: Vec<engine::Source> = Vec::new();
        let mut shells: Vec<TryRow> = Vec::new();
        for e in &self.st.sensitive_rules.0 {
            let RuleEntry::Rule(r) = e else { continue };
            let (source, row) = match r.kind {
                RuleKind::Catalog => match (engine::entry(&r.id), engine::preset(&r.id)) {
                    (Some(c), _) => (
                        engine::Source::checked(c.pattern, c.check),
                        self.catalog_row(c.id, c.tags, (c.example_match, c.example_miss), true),
                    ),
                    (None, Some(p)) => (
                        engine::Source::new(p.pattern),
                        self.catalog_row(p.id, p.tags, (p.example_match, p.example_miss), true),
                    ),
                    (None, None) => continue,
                },
                RuleKind::Custom => {
                    let action = r.action.unwrap_or(RuleAction::Sensitive);
                    if action != RuleAction::DontSave && engine::check_pattern(&r.pattern).is_err()
                    {
                        continue;
                    }
                    (
                        engine::Source::new(r.pattern.trim()),
                        TryRow {
                            key: format!("rule:{}", r.id),
                            add_key: None,
                            section: TrySection::Yours,
                            name: own_title(r),
                            does: self.words(action),
                            description: r.description.clone(),
                            tags: Vec::new(),
                            broad: false,
                            examples: None,
                            excerpt: None,
                            added: false,
                            off: false,
                        },
                    )
                }
                RuleKind::Builtin => continue,
            };
            let mut row = row;
            row.off = !r.enabled;
            if let (Some(a), false) = (r.action, row.add_key.is_some()) {
                row.does = self.words(a);
            }
            sources.push(source);
            shells.push(row);
        }
        for e in engine::CATALOG {
            if self.st.sensitive_rules.find(e.id).is_none() {
                sources.push(engine::Source::checked(e.pattern, e.check));
                shells.push(self.catalog_row(
                    e.id,
                    e.tags,
                    (e.example_match, e.example_miss),
                    false,
                ));
            }
        }
        for p in engine::PRESETS {
            if self.st.sensitive_rules.find(p.id).is_none() {
                sources.push(engine::Source::new(p.pattern));
                shells.push(self.catalog_row(
                    p.id,
                    p.tags,
                    (p.example_match, p.example_miss),
                    false,
                ));
            }
        }
        let matcher = engine::Matcher::new(&sources);
        let mut shells: Vec<Option<TryRow>> = shells.into_iter().map(Some).collect();
        for f in matcher.found(&text) {
            if let Some(mut row) = shells.get_mut(f.source).and_then(Option::take) {
                row.excerpt = Some(rules_dialog::excerpt(&text, f.start, f.end, f.count));
                rows.push(row);
            }
        }
        rows
    }

    fn add(&mut self, key: &str) {
        if self.st.sensitive_rules.find(key).is_some() {
            return;
        }
        let action = match (engine::entry(key), engine::preset(key)) {
            (Some(e), _) => rules::default_action(e),
            (None, Some(_)) => RuleAction::DontSave,
            (None, None) => return,
        };
        self.st
            .sensitive_rules
            .0
            .push(RuleEntry::Rule(SensitiveRule::catalog(key, action)));
    }

    fn draft(&self, row: usize) -> Option<Draft> {
        let Slot::Entry(i) = self.slots().get(row).copied()? else {
            return None;
        };
        let RuleEntry::Rule(r) = &self.st.sensitive_rules.0[i] else {
            return None;
        };
        (r.kind == RuleKind::Custom).then(|| {
            // A word the old list made is edited as a word, a pattern as a pattern.
            let word = rules::pattern_word(&r.pattern);
            Draft {
                name: own_title(r),
                description: r.description.clone(),
                plain: word.is_some(),
                pattern: word.unwrap_or_else(|| r.pattern.clone()),
                action: ACTIONS
                    .iter()
                    .position(|a| Some(*a) == r.action)
                    .unwrap_or(1),
            }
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
            r.pattern = rules_list::pattern_of(d, d.plain);
            r.action = Some(action);
            r.migrated = false;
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
                &rules_list::pattern_of(d, d.plain),
                action,
            )));
    }

    fn test(&self, text: &str, in_catalogue: usize) -> String {
        match rules::test(self.st, text) {
            Verdict::None if in_catalogue == 0 => t("No rule matches this text.").to_string(),
            Verdict::None => tn(
                in_catalogue,
                "None of your rules match this text; {} in the catalogue does.",
                "None of your rules match this text; {} in the catalogue do.",
            ),
            Verdict::DontSave(hit) => tf("Not saved: it matches {}.", &[&shown_name(&hit)]),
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
            label: t(
                "Don't save: a copy that matches is never saved, and AI tools don't get a snippet with it",
            ),
            current: current == RuleAction::DontSave,
        },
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

#[cfg(test)]
mod tests;
