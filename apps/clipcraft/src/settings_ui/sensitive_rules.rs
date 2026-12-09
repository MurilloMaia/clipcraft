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

    fn test(&self, text: &str) -> String {
        match rules::test(self.st, text) {
            Verdict::None => t("No rule matches this text.").to_string(),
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
mod tests {
    use super::*;
    use crate::settings_ui::rules_list::{self, RuleList};

    fn rules_json(st: &store::Settings) -> String {
        serde_json::to_string(&st.sensitive_rules).unwrap()
    }

    /// A rule whose pattern cannot be used says why in a sentence of ours that every language
    /// has, never the matcher's own English words alone ("empty pattern"); an invalid one keeps
    /// the regex crate's detail after it.
    #[test]
    fn a_pattern_that_cannot_be_used_is_explained_in_a_translated_sentence() {
        use clipcraft_text::rules::PatternError;
        let mut st = store::Settings::default();
        for (n, pattern) in ["(", ""].iter().enumerate() {
            st.sensitive_rules
                .0
                .push(RuleEntry::Rule(SensitiveRule::custom(
                    format!("u-{n}"),
                    &format!("Rule {n}"),
                    "",
                    pattern,
                    RuleAction::Sensitive,
                )));
        }
        let list = SensitiveList { st: &mut st };
        let problems: Vec<String> = list.rows().into_iter().filter_map(|r| r.problem).collect();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems
                .iter()
                .all(|p| !p.contains("empty pattern") && !p.contains("error:"))
        );
        for (e, key) in [
            (PatternError::Empty, "The pattern is empty."),
            (
                PatternError::MatchesEmpty,
                "This pattern matches the empty text, so it would match every text.",
            ),
            (
                PatternError::Invalid("unclosed group".into()),
                "This is not a valid pattern: {}",
            ),
        ] {
            assert!(crate::i18n::translated_in_every_language(key), "{key}");
            let said = rules_list::pattern_problem(&e);
            assert_ne!(said, e.to_string(), "the matcher's own words alone");
        }
        assert!(
            rules_list::pattern_problem(&PatternError::Invalid("x\nerror: unclosed group".into()))
                .ends_with("unclosed group")
        );
        for key in ["Description (optional)", "The text to look for"] {
            assert!(crate::i18n::translated_in_every_language(key), "{key}");
        }
    }

    #[test]
    fn the_built_ins_come_first_and_switch_only_when_they_differ() {
        let mut st = store::Settings::default();
        let mut list = SensitiveList { st: &mut st };
        let rows = list.rows();
        assert_eq!(rows.len(), 3);
        assert!(
            rows.iter()
                .all(|r| r.on && r.can_switch && !r.can_remove && !r.can_edit)
        );
        list.switch(1, false);
        assert!(!list.st.sensitive_rules.builtin_on("password"));
        assert!(
            !list.rows()[1].on && list.rows().len() == 3,
            "still one row, not two"
        );
        list.switch(1, true);
        assert!(
            list.st.sensitive_rules.is_default(),
            "back to nothing stored"
        );
    }

    /// An entry from a newer version stays in the file, switched off, through every change the
    /// person makes to the other rules.
    #[test]
    fn what_this_build_cannot_read_stays_as_it_was() {
        let mut st: store::Settings = serde_json::from_str(
            r#"{"sensitive_rules":[{"id":"from_later","kind":"catalog","action":"ai_only"},{"id":"x","kind":"smart"},{"id":"cpf","kind":"catalog","action":"ai_only"}]}"#,
        )
        .unwrap();
        let before = rules_json(&st);
        let mut list = SensitiveList { st: &mut st };
        let rows = list.rows();
        assert_eq!(rows.len(), 6);
        assert_eq!(
            rows[3].name, "CPF",
            "a rule comes before what can't be read"
        );
        for r in &rows[4..6] {
            assert!(!r.on && !r.can_switch && r.can_remove);
            assert_eq!(r.kind, "Not available in this version");
        }
        list.choose(3, 1);
        list.switch(3, false);
        list.switch(3, true);
        let after: serde_json::Value = serde_json::from_str(&rules_json(list.st)).unwrap();
        let was: serde_json::Value = serde_json::from_str(&before).unwrap();
        assert_eq!(after[0], was[0]);
        assert_eq!(after[1], was[1]);
        assert_eq!(after[2]["action"], "sensitive");
        list.remove(3);
        assert_eq!(
            list.rows().len(),
            5,
            "the person removed the CPF, nothing else"
        );
    }

    #[test]
    fn the_catalogue_adds_a_rule_once_with_its_default_action() {
        let mut st = store::Settings::default();
        let mut list = SensitiveList { st: &mut st };
        assert!(list.catalogue().iter().all(|e| !e.added));
        list.add("cpf");
        list.add("cpf");
        list.add("card_in_text");
        list.add("nothing_like_this");
        assert_eq!(list.st.sensitive_rules.0.len(), 2);
        let rows = list.rows();
        // In the order the rules apply: Sensitive before AI only.
        assert_eq!(
            rows[3].action, "made temporary",
            "the card in a text starts as Sensitive"
        );
        assert_eq!(rows[4].action, "not shared with AI tools");
        assert!(list.catalogue().iter().filter(|e| e.added).count() == 2);
    }

    #[test]
    fn a_rule_of_your_own_is_added_edited_and_checked() {
        let mut st = store::Settings::default();
        let mut list = SensitiveList { st: &mut st };
        let mut d = rules_list::Draft {
            name: "Order IDs".into(),
            pattern: r"ACME-\d{6}".into(),
            ..Default::default()
        };
        assert!(!rules_list::check_draft(&list, &d, None).blocks());
        list.save(None, &d);
        assert_eq!(list.st.sensitive_rules.0.len(), 1);
        // The same name (any capitals) is refused; its own name is not, when editing it.
        let dup = rules_list::Draft {
            name: " order ids".into(),
            pattern: "x+".into(),
            ..Default::default()
        };
        assert!(rules_list::check_draft(&list, &dup, None).name.is_some());
        assert!(rules_list::check_draft(&list, &dup, Some(3)).name.is_none());
        assert_eq!(
            dup.action, 1,
            "a new rule starts as Sensitive, not Don't save"
        );
        // Empty name, a pattern that does not compile, one that matches the empty text.
        for (name, pattern) in [("", "x"), ("N", "("), ("N", r"\d*"), ("N", "")] {
            let bad = rules_list::Draft {
                name: name.into(),
                pattern: pattern.into(),
                ..Default::default()
            };
            assert!(
                rules_list::check_draft(&list, &bad, None).blocks(),
                "{name:?} {pattern:?}"
            );
        }
        // A pattern that matches most ordinary texts only warns.
        let broad = rules_list::Draft {
            name: "All".into(),
            pattern: r"\d+".into(),
            ..Default::default()
        };
        let p = rules_list::check_draft(&list, &broad, None);
        assert!(!p.blocks() && p.broad.is_some());
        // Edit it: the id stays, the action changes.
        d.pattern = r"ACME-\d{8}".into();
        d.action = 2;
        let edit = list.draft(3).expect("a custom rule can be edited");
        assert_eq!(edit.name, "Order IDs");
        list.save(Some(3), &d);
        assert_eq!(list.st.sensitive_rules.0.len(), 1);
        let row = &list.rows()[3];
        assert_eq!(
            (row.detail.as_str(), row.action.as_str()),
            (r"ACME-\d{8}", "not shared with AI tools")
        );
        assert!(list.draft(0).is_none(), "a built-in cannot be edited");
    }

    #[test]
    fn a_rule_whose_pattern_stops_compiling_is_kept_and_marked() {
        let mut st: store::Settings = serde_json::from_str(
            r#"{"sensitive_rules":[{"id":"u-1","kind":"custom","name":"Broken","pattern":"(","action":"sensitive"}]}"#,
        )
        .unwrap();
        let list = SensitiveList { st: &mut st };
        let row = &list.rows()[3];
        assert!(row.problem.is_some() && row.can_remove && row.can_edit);
        assert_eq!(list.st.sensitive_rules.0.len(), 1, "never dropped");
        assert!(
            !crate::rules::RuleSet::new(list.st).matches("("),
            "and not in force"
        );
    }

    #[test]
    fn test_a_text_says_what_would_happen_in_words() {
        let mut st = store::Settings::default();
        st.sensitive_rules
            .0
            .push(RuleEntry::Rule(SensitiveRule::catalog(
                "cpf",
                RuleAction::AiOnly,
            )));
        let list = SensitiveList { st: &mut st };
        assert_eq!(list.test("hello"), "No rule matches this text.");
        assert!(
            list.test("CPF 529.982.247-25")
                .contains("no AI tool gets it")
        );
        assert!(
            list.test("4111 1111 1111 1111")
                .starts_with("Matches Card number:")
        );
    }

    /// The one list is drawn by the one component and matched by the one matcher; Exclusions
    /// has no list of text rules any more (#367).
    #[test]
    fn one_list_one_component_and_exclusions_has_only_apps_and_skip_one_copy() {
        let privacy = include_str!("privacy.rs");
        let exclude = include_str!("exclude.rs");
        assert!(privacy.contains("rules_list::show("));
        assert!(
            !exclude.contains("rules_list") && !exclude.contains("IgnoreList"),
            "Exclusions draws no list of text rules"
        );
        assert_eq!(
            exclude.matches("group(ui,").count(),
            2,
            "Exclusions keeps only Apps and Skip one copy"
        );
        assert!(exclude.contains("group(ui, \"Apps\")"));
        assert!(exclude.contains("group(ui, \"Skip one copy\")"));
        let mut state = rules_list::State::default();
        assert!(!state.dialog_open());
        state.open_catalogue();
        assert!(state.dialog_open());
    }

    /// The menu offers the three actions, in the order they apply, and the row says which is on.
    #[test]
    fn a_row_offers_the_three_actions_in_the_order_they_apply() {
        let mut st = store::Settings::default();
        let mut list = SensitiveList { st: &mut st };
        list.add("six_digits");
        list.add("cpf");
        let row = &list.rows()[0];
        let labels: Vec<_> = row.choices.iter().map(|c| c.label).collect();
        assert_eq!(
            labels,
            [
                "Don't save: a copy that matches is never saved, and AI tools don't get a snippet with it",
                "Sensitive: temporary or hidden, like a password",
                "AI only: it stays in your history, but no AI tool gets it",
            ]
        );
        assert_eq!(list.shape().actions.len(), 3);
        assert_eq!(row.action, "never saved");
        assert!(row.choices[0].current);
    }

    /// The rows are in the order the rules apply: Don't save, then the built-in checks and the
    /// Sensitive rules, then AI only, then what this build can't read, whatever the file's order.
    #[test]
    fn the_rows_are_in_the_order_the_rules_apply() {
        let mut st: store::Settings = serde_json::from_str(
            r#"{"sensitive_rules":[{"id":"x","kind":"smart"},{"id":"cpf","kind":"catalog","action":"ai_only"},{"id":"u-1","kind":"custom","name":"Mine","pattern":"m+","action":"sensitive"},{"id":"u-2","kind":"custom","pattern":"^q$","action":"dont_save"},{"id":"six_digits","kind":"catalog","action":"dont_save"}]}"#,
        )
        .unwrap();
        let list = SensitiveList { st: &mut st };
        let rows = list.rows();
        let names: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "^q$",
                "6-digit codes, like 482913 (one-time codes)",
                "Card numbers",
                "Passwords",
                "Secret keys",
                "Mine",
                "CPF",
                "x",
            ]
        );
    }

    /// What the old list made is shown, edited and tested like any other rule.
    #[test]
    fn what_the_old_list_made_is_shown_edited_and_tested_like_any_rule() {
        let mut st = store::Settings::from_file(
            br#"{"ignore_patterns":["(?i)password","\\bACME-\\d+","^\\d{6}$"]}"#,
        )
        .unwrap();
        let mut list = SensitiveList { st: &mut st };
        let rows = list.rows();
        assert_eq!(rows[0].name, "Contains \u{201c}password\u{201d}");
        assert_eq!(rows[0].kind, "Word");
        assert_eq!(rows[1].name, r"\bACME-\d+");
        assert_eq!(rows[2].name, "6-digit codes, like 482913 (one-time codes)");
        assert!(
            rows.iter()
                .take(3)
                .all(|r| r.action == "never saved" && r.can_remove)
        );
        let d = list.draft(0).expect("a word can be edited");
        assert!(d.plain && d.pattern == "password" && d.action == 0);
        assert_eq!(
            list.test("My Password is here"),
            "Not saved: it matches Contains \u{201c}password\u{201d}."
        );
        assert!(
            list.test("482913")
                .starts_with("Not saved: it matches 6-digit codes")
        );
        assert_eq!(list.test("4829131"), "No rule matches this text.");
        // Changing the action keeps the rule; it no longer stops the copy.
        list.choose(0, 2);
        assert!(
            !list
                .st
                .sensitive_rules
                .dont_save_patterns()
                .contains(&"(?i)password".to_string())
        );
    }

    /// A pattern that matches the empty text still works as "Don't save", as in the old list,
    /// and is not called unusable.
    #[test]
    fn an_old_pattern_that_matches_everything_is_kept_working() {
        let mut st = store::Settings::from_file(br#"{"ignore_patterns":["^.*$","("]}"#).unwrap();
        let list = SensitiveList { st: &mut st };
        let rows = list.rows();
        assert!(rows[0].problem.is_none());
        assert!(rows[1].problem.is_some(), "this one does not compile");
        assert!(crate::rules::RuleSet::new(list.st).dont_save("anything at all"));
    }

    /// A `settings.json` written by 0.14.0, with every catalogue rule it could hold, loads as it
    /// was: the same ids, in the same order, each still an entry of the catalogue, and nothing
    /// about the region or the filter is written back.
    #[test]
    fn rule_ids_saved_by_0_14_still_load_unchanged() {
        let file = r#"{"sensitive_rules":[{"id":"cpf","kind":"catalog","action":"ai_only"},{"id":"cnpj","kind":"catalog"},{"id":"iban","kind":"catalog","enabled":false},{"id":"card_in_text","kind":"catalog","action":"sensitive"},{"id":"phone","kind":"catalog"},{"id":"six_digits","kind":"catalog","action":"dont_save"},{"id":"long_numbers","kind":"catalog","action":"dont_save"}]}"#;
        let mut st: store::Settings = serde_json::from_str(file).unwrap();
        let before = rules_json(&st);
        let list = SensitiveList { st: &mut st };
        let rows = list.rows();
        assert_eq!(rows.len(), 3 + 7);
        assert!(rows.iter().all(|r| !r.name.is_empty()));
        assert!(
            rows.iter()
                .all(|r| r.kind != "Not available in this version")
        );
        assert_eq!(list.catalogue().iter().filter(|e| e.added).count(), 7);
        assert_eq!(rules_json(&st), before, "showing them rewrites nothing");
        for key in ["region", "view", "filter"] {
            assert!(!before.contains(key), "{key}");
        }
    }

    /// Every catalogue entry has a name and a description in every language, and the English
    /// name an AI tool is told maps back to the name shown.
    #[test]
    fn every_entry_has_its_words_in_every_language() {
        use crate::i18n::{Language, set_language};
        for lang in Language::CONCRETE {
            set_language(*lang);
            for e in engine::CATALOG {
                let (name, description) = catalog_texts(e.id);
                assert!(!name.is_empty() && !description.is_empty(), "{}", e.id);
                let english = rules::catalog_name(e.id).expect("an English name");
                let hit = Hit {
                    name: english.to_string(),
                    own: false,
                };
                assert_eq!(shown_name(&hit), name, "{} {lang:?}", e.id);
            }
        }
        set_language(Language::English);
    }

    /// The catalogue is ordered by place: the person's country, then Global, then the other
    /// countries A to Z, each in the catalogue's own order; every entry has its tags.
    #[test]
    fn the_catalogue_is_ordered_by_the_persons_country_then_global_then_the_rest() {
        use engine::Tag;
        let places = |home| -> Vec<Tag> {
            let mut p: Vec<Tag> = Tag::ALL
                .iter()
                .copied()
                .filter(|t| t.family() == engine::Family::Where)
                .collect();
            p.sort_by_cached_key(|t| place_order(*t, home));
            p
        };
        let brazil = places(Some(Tag::Brazil));
        assert_eq!(&brazil[..2], [Tag::Brazil, Tag::Global]);
        let rest: Vec<&str> = brazil[2..].iter().map(|t| tag_title(*t)).collect();
        let mut sorted = rest.clone();
        sorted.sort_unstable();
        assert_eq!(rest, sorted, "A to Z");
        assert_eq!(places(None)[0], Tag::Global);
        assert_eq!(places(Some(Tag::Global))[0], Tag::Global);
        let mut st = store::Settings::default();
        let list = SensitiveList { st: &mut st };
        let all = list.catalogue();
        assert_eq!(all.len(), engine::CATALOG.len() + engine::PRESETS.len());
        assert!(all.iter().all(|e| !e.tags.is_empty() && !e.does.is_empty()));
        assert_eq!(
            all.iter().filter(|e| e.broad).count(),
            3,
            "email, plate and CEP"
        );
        let chips = list.tags();
        assert_eq!(chips.len(), 19);
        assert_eq!(chips[chips.len() - 1].id, "broad");
    }

    /// "Try a text" says which rules find a text and where, in the list and in the catalogue.
    #[test]
    fn try_a_text_lists_the_rules_in_use_then_the_catalogue_with_where() {
        let mut st = store::Settings::default();
        let mut list = SensitiveList { st: &mut st };
        list.add("cpf");
        let text = "Invoice for 529.982.247-25, call +55 11 91234-5678";
        let rows = list.try_rows(text);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["CPF", "Phone number"]);
        assert_eq!(rows[0].section, TrySection::Yours);
        assert!(rows[0].added && rows[0].add_key.is_none());
        assert_eq!(rows[1].section, TrySection::Catalogue);
        assert_eq!(rows[1].add_key, Some("phone"));
        let x = rows[0].excerpt.as_ref().unwrap();
        assert_eq!(
            (x.before.as_str(), x.found.as_str()),
            ("Invoice for ", "529.982.247-25")
        );
        assert!(list.try_rows("nothing at all").is_empty());
        assert!(list.try_rows("   ").is_empty());
        // A rule that is switched off still shows, as off.
        list.switch(3, false);
        assert!(list.try_rows(text).iter().any(|r| r.off));
        // Several lines are tried as one.
        assert_eq!(list.try_rows("a\n529.982.247-25").len(), 1);
    }

    // ---------------------------------------------------------------- the keyboard

    use crate::settings_ui::rules_dialog::{Catalogue, Mode, page};
    use eframe::egui;

    fn frame(
        ctx: &egui::Context,
        cat: &mut Catalogue,
        st: &mut store::Settings,
        events: Vec<egui::Event>,
    ) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 900.0),
            )),
            events,
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| {
            let mut list = SensitiveList { st };
            page(ui, cat, &mut list, egui::Id::NULL.with("test-dialog"));
        });
        out.drop_without_applying_deltas();
    }

    fn key(k: egui::Key) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key: k,
            physical_key: Some(k),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]
    }

    /// Type words, Enter adds the first result; the arrows move the selection and Enter adds that
    /// one; Enter on an added row does nothing; all without leaving the field.
    #[test]
    fn typing_arrows_and_enter_add_rules_from_the_field() {
        let ctx = egui::Context::default();
        let mut cat = Catalogue::default();
        let mut st = store::Settings::default();
        // The field takes the focus when the dialog opens.
        for _ in 0..3 {
            frame(&ctx, &mut cat, &mut st, vec![]);
        }
        frame(
            &ctx,
            &mut cat,
            &mut st,
            vec![egui::Event::Text("cpf".into())],
        );
        assert_eq!(cat.selected.as_deref(), Some("cpf"), "the first result");
        frame(&ctx, &mut cat, &mut st, key(egui::Key::Enter));
        assert!(st.sensitive_rules.find("cpf").is_some(), "Enter adds it");
        frame(&ctx, &mut cat, &mut st, key(egui::Key::Enter));
        assert_eq!(
            st.sensitive_rules.0.len(),
            1,
            "on an added row it does nothing"
        );
        // Several results: the arrows move, Enter adds the selected one. The words are erased
        // with Backspace, which every system reads the same way (select-all is a different
        // modifier on each).
        for _ in 0.."cpf".len() {
            frame(&ctx, &mut cat, &mut st, key(egui::Key::Backspace));
        }
        frame(
            &ctx,
            &mut cat,
            &mut st,
            vec![egui::Event::Text("tax".into())],
        );
        let first = cat.selected.clone().expect("a first result");
        frame(&ctx, &mut cat, &mut st, key(egui::Key::ArrowDown));
        let second = cat.selected.clone().expect("moved");
        assert_ne!(first, second);
        frame(&ctx, &mut cat, &mut st, key(egui::Key::ArrowUp));
        assert_eq!(cat.selected.as_deref(), Some(first.as_str()));
        frame(&ctx, &mut cat, &mut st, key(egui::Key::ArrowDown));
        frame(&ctx, &mut cat, &mut st, key(egui::Key::Enter));
        assert!(st.sensitive_rules.find(&second).is_some(), "{second}");
        assert_eq!(cat.mode, Mode::Browse);
    }

    /// The chips are one Tab stop: Tab from the field lands on one, the arrows move along the
    /// line, Space turns a tag on or off, and a chosen tag narrows the list to entries with it.
    #[test]
    fn the_tag_chips_are_one_tab_stop_with_arrows_and_space() {
        let ctx = egui::Context::default();
        let mut cat = Catalogue::default();
        let mut st = store::Settings::default();
        for _ in 0..3 {
            frame(&ctx, &mut cat, &mut st, vec![]);
        }
        let chips = SensitiveList { st: &mut st }.tags();
        frame(&ctx, &mut cat, &mut st, key(egui::Key::Tab));
        frame(&ctx, &mut cat, &mut st, vec![]);
        frame(&ctx, &mut cat, &mut st, key(egui::Key::Space));
        assert_eq!(
            cat.tags,
            [chips[0].id],
            "Tab lands on the first chip; Space chooses it"
        );
        frame(&ctx, &mut cat, &mut st, key(egui::Key::ArrowRight));
        frame(&ctx, &mut cat, &mut st, vec![]);
        frame(&ctx, &mut cat, &mut st, vec![]);
        frame(&ctx, &mut cat, &mut st, key(egui::Key::Space));
        assert_eq!(
            cat.tags,
            [chips[0].id, chips[1].id],
            "the arrow moved along the line"
        );
        frame(&ctx, &mut cat, &mut st, key(egui::Key::End));
        frame(&ctx, &mut cat, &mut st, vec![]);
        frame(&ctx, &mut cat, &mut st, key(egui::Key::Space));
        assert_eq!(
            cat.tags.last(),
            Some(&chips[chips.len() - 1].id),
            "End goes to the last"
        );
        frame(&ctx, &mut cat, &mut st, key(egui::Key::Space));
        assert_eq!(cat.tags.len(), 2, "Space again turns it off");
    }
}
