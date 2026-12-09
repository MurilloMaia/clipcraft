//! The catalogue of ready-made rules (docs/specs/sensitive-text-rules.md §6, docs/dev/text-rules.md).
//! An entry joins when it rarely matches ordinary text. The ones that cannot promise that (an
//! email address, the Mercosul plate, the CEP) carry the tag [`Tag::Broad`]: the dialog says so under
//! their name, and they never start as "Sensitive". Left out, with the reason: the old vehicle
//! plate `ABC-1234` (it matches issue keys) and a PIX random key (a UUID, so every UUID a
//! developer copies).

use super::check::Check;

/// What an entry is about, for the catalogue dialog's filter and search. A tag is either a place
/// (`Where`: Global or a country) or a kind of thing (`Kind`). Every entry has exactly one place
/// and at least one kind; a test holds that. The `id` of a tag is stable (a person may one day
/// keep a filter by it); the names shown are the app's to translate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tag {
    Global,
    Brazil,
    UnitedStates,
    UnitedKingdom,
    Portugal,
    Spain,
    Germany,
    France,
    Mexico,
    Argentina,
    Chile,
    Canada,
    Documents,
    TaxId,
    Banking,
    Payments,
    Contact,
    Numbers,
    /// No check digits: it catches a lot of ordinary text.
    Broad,
}

/// The two kinds of tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Where,
    Kind,
}

impl Tag {
    /// Every tag, in the order the dialog lists them: the places, then the kinds.
    pub const ALL: &'static [Tag] = &[
        Tag::Global,
        Tag::Brazil,
        Tag::UnitedStates,
        Tag::UnitedKingdom,
        Tag::Portugal,
        Tag::Spain,
        Tag::Germany,
        Tag::France,
        Tag::Mexico,
        Tag::Argentina,
        Tag::Chile,
        Tag::Canada,
        Tag::Documents,
        Tag::TaxId,
        Tag::Banking,
        Tag::Payments,
        Tag::Contact,
        Tag::Numbers,
        Tag::Broad,
    ];

    /// A stable lower-case id.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Tag::Global => "global",
            Tag::Brazil => "brazil",
            Tag::UnitedStates => "united_states",
            Tag::UnitedKingdom => "united_kingdom",
            Tag::Portugal => "portugal",
            Tag::Spain => "spain",
            Tag::Germany => "germany",
            Tag::France => "france",
            Tag::Mexico => "mexico",
            Tag::Argentina => "argentina",
            Tag::Chile => "chile",
            Tag::Canada => "canada",
            Tag::Documents => "documents",
            Tag::TaxId => "tax_id",
            Tag::Banking => "banking",
            Tag::Payments => "payments",
            Tag::Contact => "contact",
            Tag::Numbers => "numbers",
            Tag::Broad => "broad",
        }
    }

    /// The tag with this id.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Tag> {
        Tag::ALL.iter().copied().find(|t| t.id() == id)
    }

    #[must_use]
    pub fn family(self) -> Family {
        if self <= Tag::Canada {
            Family::Where
        } else {
            Family::Kind
        }
    }

    /// The place tag of an ISO 3166 country code ("BR", "pt"), none for a country with no
    /// entries of its own.
    #[must_use]
    pub fn of_country(code: &str) -> Option<Tag> {
        Some(match code.trim().to_ascii_uppercase().as_str() {
            "BR" => Tag::Brazil,
            "US" => Tag::UnitedStates,
            "GB" | "UK" => Tag::UnitedKingdom,
            "PT" => Tag::Portugal,
            "ES" => Tag::Spain,
            "DE" => Tag::Germany,
            "FR" => Tag::France,
            "MX" => Tag::Mexico,
            "AR" => Tag::Argentina,
            "CL" => Tag::Chile,
            "CA" => Tag::Canada,
            _ => return None,
        })
    }
}

/// One ready-made rule. Its name and description are the app's to translate (by `id`); the
/// examples are made up.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// Stable: it is what `settings.json` stores for a rule in use.
    pub id: &'static str,
    pub tags: &'static [Tag],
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

impl Entry {
    /// The pattern catches a lot of ordinary text (it has no check digits): the dialog says so.
    #[must_use]
    pub fn is_broad(&self) -> bool {
        self.tags.contains(&Tag::Broad)
    }
}

/// The catalogue, in the order the dialog shows it.
pub const CATALOG: &[Entry] = &[
    Entry {
        id: "cpf",
        tags: &[Tag::Brazil, Tag::Documents, Tag::TaxId],
        pattern: r"\d{3}\.?\d{3}\.?\d{3}-?\d{2}",
        check: Check::Cpf,
        sensitive_by_default: false,
        example_match: "CPF: 529.982.247-25",
        example_miss: "CPF: 529.982.247-26",
    },
    Entry {
        id: "cnpj",
        tags: &[Tag::Brazil, Tag::Documents, Tag::TaxId],
        pattern: r"[0-9A-Z]{2}\.?[0-9A-Z]{3}\.?[0-9A-Z]{3}/?[0-9A-Z]{4}-?\d{2}",
        check: Check::Cnpj,
        sensitive_by_default: false,
        example_match: "CNPJ 11.222.333/0001-81",
        example_miss: "CNPJ 11.222.333/0001-82",
    },
    Entry {
        id: "iban",
        tags: &[Tag::Global, Tag::Banking],
        pattern: r"[A-Z]{2}\d{2}(?: ?[A-Z0-9]{1,4}){2,8}",
        check: Check::Iban,
        sensitive_by_default: false,
        example_match: "DE89 3704 0044 0532 0130 00",
        example_miss: "DE89 3704 0044 0532 0130 01",
    },
    Entry {
        id: "card_in_text",
        tags: &[Tag::Global, Tag::Banking, Tag::Payments],
        pattern: r"\d(?:[ -]?\d){12,18}",
        check: Check::Card,
        sensitive_by_default: true,
        example_match: "my card is 4111 1111 1111 1111, thanks",
        example_miss: "my card is 4111 1111 1111 1112, thanks",
    },
    Entry {
        id: "phone",
        tags: &[Tag::Global, Tag::Contact],
        pattern: r"\+\d{1,3}[ -]?\(?\d{2,3}\)?[ -]?\d{3,5}[ -]?\d{4}|\(\d{2}\) ?\d{4,5}-?\d{4}",
        check: Check::Phone,
        sensitive_by_default: false,
        example_match: "call +55 11 91234-5678",
        example_miss: "order 11912345678",
    },
    Entry {
        id: "pis",
        tags: &[Tag::Brazil, Tag::Documents],
        pattern: r"\d{3}\.?\d{5}\.?\d{2}-?\d",
        check: Check::Pis,
        sensitive_by_default: false,
        example_match: "PIS 123.45678.90-0",
        example_miss: "PIS 123.45678.90-1",
    },
    Entry {
        id: "cnh",
        tags: &[Tag::Brazil, Tag::Documents],
        pattern: r"\d{11}",
        check: Check::Cnh,
        sensitive_by_default: false,
        example_match: "CNH 98765432109",
        example_miss: "CNH 98765432108",
    },
    Entry {
        id: "titulo_eleitor",
        tags: &[Tag::Brazil, Tag::Documents],
        pattern: r"\d{4} ?\d{4} ?\d{4}",
        check: Check::TituloEleitor,
        sensitive_by_default: false,
        example_match: "1234 5678 1198",
        example_miss: "1234 5678 1199",
    },
    Entry {
        id: "renavam",
        tags: &[Tag::Brazil, Tag::Documents],
        pattern: r"\d{11}",
        check: Check::Renavam,
        sensitive_by_default: false,
        example_match: "Renavam 54321098764",
        example_miss: "Renavam 54321098765",
    },
    Entry {
        id: "cns",
        tags: &[Tag::Brazil, Tag::Documents],
        pattern: r"\d{3} ?\d{4} ?\d{4} ?\d{4}",
        check: Check::Cns,
        sensitive_by_default: false,
        example_match: "SUS 298 7654 3210 0018",
        example_miss: "SUS 298 7654 3210 0019",
    },
    Entry {
        id: "pix_code",
        tags: &[Tag::Brazil, Tag::Payments],
        pattern: r"000201[\x20-\x7E]{20,500}6304[0-9A-Fa-f]{4}",
        check: Check::Pix,
        sensitive_by_default: true,
        example_match: "00020126370014BR.GOV.BCB.PIX0115joe@example.com5204000053039865802BR5912LOJA EXEMPLO6009SAO PAULO62070503***63047449",
        example_miss: "00020126370014BR.GOV.BCB.PIX0115joe@example.com5204000053039865802BR5912LOJA EXEMPLO6009SAO PAULO62070503***63047448",
    },
    Entry {
        id: "boleto_line",
        tags: &[Tag::Brazil, Tag::Payments],
        pattern: r"\d{11}-?\d ?\d{11}-?\d ?\d{11}-?\d ?\d{11}-?\d|\d{5}\.?\d{5} ?\d{5}\.?\d{6} ?\d{5}\.?\d{6} ?\d ?\d{14}",
        check: Check::Boleto,
        sensitive_by_default: true,
        example_match: "34191.23454 67890.123457 67890.123457 1 98760000012345",
        example_miss: "34191.23454 67890.123457 67890.123457 2 98760000012345",
    },
    Entry {
        id: "br_plate",
        tags: &[Tag::Brazil, Tag::Documents, Tag::Broad],
        pattern: r"[A-Z]{3}\d[A-Z]\d{2}",
        check: Check::Boundaries,
        sensitive_by_default: false,
        example_match: "plate ABC1D23",
        example_miss: "plate ABC12D3",
    },
    Entry {
        id: "br_cep",
        tags: &[Tag::Brazil, Tag::Contact, Tag::Broad],
        pattern: r"\d{5}-\d{3}",
        check: Check::Boundaries,
        sensitive_by_default: false,
        example_match: "CEP 01310-100",
        example_miss: "CEP 01310-10",
    },
    Entry {
        id: "pt_nif",
        tags: &[Tag::Portugal, Tag::Documents, Tag::TaxId],
        pattern: r"\d{3} ?\d{3} ?\d{3}",
        check: Check::Nif,
        sensitive_by_default: false,
        example_match: "NIF 234 567 899",
        example_miss: "NIF 234 567 898",
    },
    Entry {
        id: "es_dni_nie",
        tags: &[Tag::Spain, Tag::Documents, Tag::TaxId],
        pattern: r"(?:\d{2}\.?\d{3}\.?\d{3}|[XYZ]-?\d{7})[- ]?[A-Z]",
        check: Check::DniNie,
        sensitive_by_default: false,
        example_match: "DNI 87654321X",
        example_miss: "DNI 87654321A",
    },
    Entry {
        id: "mx_curp",
        tags: &[Tag::Mexico, Tag::Documents, Tag::TaxId],
        pattern: r"[A-ZÑ]{4}\d{6}[HMX][A-Z]{2}[B-DF-HJ-NP-TV-ZÑ]{3}[A-Z0-9]\d",
        check: Check::Curp,
        sensitive_by_default: false,
        example_match: "PXZA900101HDFRXN00",
        example_miss: "PXZA900101HDFRXN01",
    },
    Entry {
        id: "mx_rfc",
        tags: &[Tag::Mexico, Tag::Documents, Tag::TaxId],
        pattern: r"[A-ZÑ&]{3,4}\d{6}[A-Z0-9]{3}",
        check: Check::Rfc,
        sensitive_by_default: false,
        example_match: "RFC PXZA850101KL8",
        example_miss: "RFC PXZA850101KL9",
    },
    Entry {
        id: "ar_cuit",
        tags: &[Tag::Argentina, Tag::Documents, Tag::TaxId],
        pattern: r"\d{2}-?\d{8}-?\d",
        check: Check::Cuit,
        sensitive_by_default: false,
        example_match: "CUIT 30-71234567-1",
        example_miss: "CUIT 30-71234567-2",
    },
    Entry {
        id: "cl_rut",
        tags: &[Tag::Chile, Tag::Documents, Tag::TaxId],
        pattern: r"\d{1,2}\.?\d{3}\.?\d{3}-[\dkK]",
        check: Check::Rut,
        sensitive_by_default: false,
        example_match: "RUT 7.654.321-6",
        example_miss: "RUT 7.654.321-7",
    },
    Entry {
        id: "us_ssn",
        tags: &[Tag::UnitedStates, Tag::Documents, Tag::TaxId],
        pattern: r"\d{3}[- ]\d{2}[- ]\d{4}",
        check: Check::Ssn,
        sensitive_by_default: false,
        example_match: "SSN 123-45-6789",
        example_miss: "SSN 666-45-6789",
    },
    Entry {
        id: "ca_sin",
        tags: &[Tag::Canada, Tag::Documents, Tag::TaxId],
        pattern: r"\d{3}[- ]\d{3}[- ]\d{3}",
        check: Check::Sin,
        sensitive_by_default: false,
        example_match: "SIN 123-456-782",
        example_miss: "SIN 123-456-783",
    },
    Entry {
        id: "uk_ni",
        tags: &[Tag::UnitedKingdom, Tag::Documents],
        pattern: r"[A-Z]{2} ?\d{2} ?\d{2} ?\d{2} ?[A-D]",
        check: Check::UkNi,
        sensitive_by_default: false,
        example_match: "NI number AB 12 34 56 C",
        example_miss: "NI number QQ 12 34 56 C",
    },
    Entry {
        id: "de_steuer_id",
        tags: &[Tag::Germany, Tag::Documents, Tag::TaxId],
        pattern: r"[1-9]\d ?\d{3} ?\d{3} ?\d{3}",
        check: Check::SteuerId,
        sensitive_by_default: false,
        example_match: "Steuer-ID 12 345 678 911",
        example_miss: "Steuer-ID 12 345 678 910",
    },
    Entry {
        id: "fr_nir",
        tags: &[Tag::France, Tag::Documents],
        pattern: r"[1-478] ?\d{2} ?\d{2} ?(?:\d{2}|2[AB]) ?\d{3} ?\d{3} ?\d{2}",
        check: Check::Nir,
        sensitive_by_default: false,
        example_match: "NIR 2 90 07 75 012 345 50",
        example_miss: "NIR 2 90 07 75 012 345 51",
    },
    Entry {
        id: "email",
        tags: &[Tag::Global, Tag::Contact, Tag::Broad],
        pattern: r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}",
        check: Check::Boundaries,
        sensitive_by_default: false,
        example_match: "write to ana.souza@example.com today",
        example_miss: "write to ana.souza@example today",
    },
];

/// The entry with this id.
#[must_use]
pub fn entry(id: &str) -> Option<&'static Entry> {
    CATALOG.iter().find(|e| e.id == id)
}

/// A ready-made "Don't save" rule (#367): the two presets of the old "Don't save text like this"
/// list. Each is one regular expression for the whole text with no check, so what it matches is
/// exactly what the pattern says; `settings.json` stores only its `id` (and its action, which
/// starts as "Don't save").
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    /// Stable: it is what `settings.json` stores for a preset in use.
    pub id: &'static str,
    pub tags: &'static [Tag],
    pub pattern: &'static str,
    pub example_match: &'static str,
    pub example_miss: &'static str,
}

/// The presets, in the order the dialog shows them. Their patterns are the ones the old list
/// wrote into `ignore_patterns`, which is how they are told apart there.
pub const PRESETS: &[Preset] = &[
    Preset {
        id: "six_digits",
        tags: &[Tag::Global, Tag::Numbers],
        pattern: r"^\d{6}$",
        example_match: "482913",
        example_miss: "4829131",
    },
    Preset {
        id: "long_numbers",
        tags: &[Tag::Global, Tag::Numbers],
        pattern: r"^\d{10,}$",
        example_match: "1234567890",
        example_miss: "123456789",
    },
];

/// The preset with this id.
#[must_use]
pub fn preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// The preset whose pattern is exactly `pattern` (trimmed).
#[must_use]
pub fn preset_for_pattern(pattern: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.pattern == pattern.trim())
}
