//! The catalogue of ready-made rules (docs/specs/sensitive-text-rules.md §6). Short on purpose:
//! an entry joins only when it rarely matches ordinary text. Left out, with the reason: email
//! addresses (they would withhold most signatures), the old vehicle plate `ABC-1234` (it matches
//! issue keys), a PIX random key (a UUID, so every UUID a developer copies), RG, the US SSN and
//! the UK NI number (on request), and the CEP (low value).

use super::check::Check;

/// How the catalogue dialog groups its entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    DocumentsBrazil,
    Banking,
    Contact,
}

/// One ready-made rule. Its name and description are the app's to translate (by `id`); the
/// examples are made up.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// Stable: it is what `settings.json` stores for a rule in use.
    pub id: &'static str,
    pub group: Group,
    /// The regular expression that finds a candidate; [`Entry::check`] decides.
    pub pattern: &'static str,
    pub check: Check,
    /// Whether the rule starts as "Sensitive" (else "AI only"): see decision D1.
    pub sensitive_by_default: bool,
    /// A text the rule finds.
    pub example_match: &'static str,
    /// A text that looks like it and is not found.
    pub example_miss: &'static str,
}

/// The catalogue, in the order the dialog shows it.
pub const CATALOG: &[Entry] = &[
    Entry {
        id: "cpf",
        group: Group::DocumentsBrazil,
        pattern: r"\d{3}\.?\d{3}\.?\d{3}-?\d{2}",
        check: Check::Cpf,
        sensitive_by_default: false,
        example_match: "CPF: 529.982.247-25",
        example_miss: "CPF: 529.982.247-26",
    },
    Entry {
        id: "cnpj",
        group: Group::DocumentsBrazil,
        pattern: r"[0-9A-Z]{2}\.?[0-9A-Z]{3}\.?[0-9A-Z]{3}/?[0-9A-Z]{4}-?\d{2}",
        check: Check::Cnpj,
        sensitive_by_default: false,
        example_match: "CNPJ 11.222.333/0001-81",
        example_miss: "CNPJ 11.222.333/0001-82",
    },
    Entry {
        id: "iban",
        group: Group::Banking,
        pattern: r"[A-Z]{2}\d{2}(?: ?[A-Z0-9]{1,4}){2,8}",
        check: Check::Iban,
        sensitive_by_default: false,
        example_match: "DE89 3704 0044 0532 0130 00",
        example_miss: "DE89 3704 0044 0532 0130 01",
    },
    Entry {
        id: "card_in_text",
        group: Group::Banking,
        pattern: r"\d(?:[ -]?\d){12,18}",
        check: Check::Card,
        sensitive_by_default: true,
        example_match: "my card is 4111 1111 1111 1111, thanks",
        example_miss: "my card is 4111 1111 1111 1112, thanks",
    },
    Entry {
        id: "phone",
        group: Group::Contact,
        pattern: r"\+\d{1,3}[ -]?\(?\d{2,3}\)?[ -]?\d{3,5}[ -]?\d{4}|\(\d{2}\) ?\d{4,5}-?\d{4}",
        check: Check::Phone,
        sensitive_by_default: false,
        example_match: "call +55 11 91234-5678",
        example_miss: "order 11912345678",
    },
];

/// The entry with this id.
#[must_use]
pub fn entry(id: &str) -> Option<&'static Entry> {
    CATALOG.iter().find(|e| e.id == id)
}
