use super::*;

fn found(entry_id: &str, text: &str) -> bool {
    let e = entry(entry_id).expect("in the catalogue");
    let m = Matcher::new(&[Source::checked(e.pattern, e.check)]);
    m.is_match(text, Scope::Anywhere)
}

/// The two made-up examples of every entry behave as the catalogue dialog says, and every
/// pattern compiles.
#[test]
fn every_entry_finds_its_example_and_not_its_lookalike() {
    for e in CATALOG {
        assert!(check_pattern(e.pattern).is_ok(), "{}", e.id);
        assert!(found(e.id, e.example_match), "{}: example", e.id);
        assert!(!found(e.id, e.example_miss), "{}: lookalike", e.id);
        // And the same through the whole list at once, by place.
        let all: Vec<Source> = CATALOG
            .iter()
            .map(|e| Source::checked(e.pattern, e.check))
            .collect();
        let m = Matcher::new(&all);
        let me = CATALOG.iter().position(|x| x.id == e.id).unwrap();
        assert!(m.matching(e.example_match, Scope::Anywhere).contains(&me));
        assert!(!m.matching(e.example_miss, Scope::Anywhere).contains(&me));
    }
}

#[test]
fn cpf_needs_both_check_digits_and_clear_boundaries() {
    assert!(found("cpf", "529.982.247-25"));
    assert!(found("cpf", "52998224725"), "bare digits");
    assert!(found("cpf", "(529.982.247-25)"));
    assert!(found("cpf", "CPF:529.982.247-25, ok"));
    assert!(!found("cpf", "529.982.247-24"), "first digit wrong");
    assert!(!found("cpf", "529.982.247-35"), "second digit wrong");
    assert!(!found("cpf", "111.111.111-11"), "all one digit");
    assert!(!found("cpf", "5299822472599"), "inside a longer digit run");
    assert!(!found("cpf", "1529.982.247-25"), "a digit right before");
    assert!(!found("cpf", "A529.982.247-25"), "a letter right before");
    assert!(!found("cpf", "529.982.247-25x"), "a letter right after");
    assert!(
        found("cpf", "1: 529.982.247-25 2: 529.982.247-26"),
        "any match"
    );
}

#[test]
fn cnpj_checks_digits_and_letters() {
    assert!(found("cnpj", "11.222.333/0001-81"));
    assert!(found("cnpj", "11222333000181"));
    assert!(!found("cnpj", "11.222.333/0001-80"));
    assert!(!found("cnpj", "00.000.000/0000-00"), "all one digit");
    // The alphanumeric CNPJ: each character is worth its ASCII code minus 48.
    assert!(
        found("cnpj", "CNPJ 12.ABC.345/01DE-35"),
        "the Receita's own example"
    );
    assert!(found("cnpj", "12ABC34501DE35"));
    assert!(!found("cnpj", "12.ABC.345/01DE-36"));
    assert!(!found("cnpj", "12.abc.345/01de-35"), "capitals only");
}

#[test]
fn iban_needs_the_country_length_and_mod_97() {
    assert!(found("iban", "DE89 3704 0044 0532 0130 00"));
    assert!(found("iban", "DE89370400440532013000"), "no spaces");
    assert!(found("iban", "GB82 WEST 1234 5698 7654 32"));
    assert!(found("iban", "pay to DE89 3704 0044 0532 0130 00 today"));
    assert!(
        found("iban", "DE89 3704 0044 0532 0130 00 IS MINE"),
        "the next word is not part of it"
    );
    assert!(!found("iban", "DE89 3704 0044 0532 0130 01"));
    assert!(!found("iban", "DE89 3704 0044 0532 0130"), "too short");
    assert!(
        !found("iban", "XX89 3704 0044 0532 0130 00"),
        "unknown country"
    );
    assert!(
        !found("iban", "DE89 3704 0044 0532 0130 001"),
        "a digit after"
    );
}

#[test]
fn a_card_number_in_a_text_passes_luhn() {
    assert!(found(
        "card_in_text",
        "card 4111 1111 1111 1111 expires 12/30"
    ));
    assert!(found("card_in_text", "4111-1111-1111-1111"));
    assert!(!found("card_in_text", "card 4111 1111 1111 1112"));
    assert!(
        !found("card_in_text", "0000 0000 0000 0000"),
        "all one digit"
    );
    assert!(
        !found("card_in_text", "ref 14111111111111111 end"),
        "part of a longer run"
    );
    assert!(!found("card_in_text", "order 1234567"), "too short");
}

#[test]
fn a_phone_number_is_written_as_one_and_a_bare_number_is_not() {
    assert!(found("phone", "+5511912345678"));
    assert!(found("phone", "+55 11 91234-5678"));
    assert!(found("phone", "(11) 91234-5678"));
    assert!(found("phone", "call (11) 1234-5678."));
    assert!(found("phone", "+1 415 555 2671"));
    assert!(!found("phone", "11912345678"), "a bare number is no phone");
    assert!(!found("phone", "1710000000"), "nor is a timestamp");
    assert!(
        !found("phone", "9(11) 91234-5678"),
        "a digit right before the ("
    );
    assert!(!found("phone", "+55 11"), "too short");
}

fn m(patterns: &[&str]) -> Matcher {
    Matcher::new(&patterns.iter().map(|p| Source::new(*p)).collect::<Vec<_>>())
}

/// Decision D2: a copy makes a rule match only for one short line; a read matches anywhere.
#[test]
fn on_a_copy_a_rule_needs_one_short_line_and_on_a_read_it_matches_anywhere() {
    let rx = m(&[r"ACME-\d{6}"]);
    assert!(rx.is_match("ACME-123456", Scope::Copy));
    assert!(
        rx.is_match("  order ACME-123456 \n", Scope::Copy),
        "blanks at the ends"
    );
    assert!(rx.is_match("Order ref: ACME-123456", Scope::Copy));
    let long = "Hello, here is the order ACME-123456 for the shipment of the month.";
    assert!(
        !rx.is_match(long, Scope::Copy),
        "more than 20 characters outside"
    );
    assert!(rx.is_match(long, Scope::Anywhere));
    assert!(
        !rx.is_match("ACME-123456\nand more", Scope::Copy),
        "two lines"
    );
    assert!(rx.is_match("ACME-123456\nand more", Scope::Anywhere));
    // Anchored, it names the whole text: no limit on the rest.
    let whole = m(&[r"^(?s)ACME-\d{6}.*$"]);
    assert!(whole.is_match(&format!("ACME-123456\n{}", "x".repeat(300)), Scope::Copy));
}

#[test]
fn a_copy_sees_only_the_first_4096_bytes() {
    let rx = m(&[r"(?s)^.*ACME-\d{6}.*$"]);
    let text = format!("{}ACME-123456", "x".repeat(5000));
    assert!(!rx.is_match(&text, Scope::Copy));
    assert!(rx.is_match(&text, Scope::Anywhere));
    // A cut inside a character is moved back to the character before.
    let wide = "é".repeat(3000);
    let _ = rx.is_match(&wide, Scope::Copy);
}

/// `^…$` names the whole text: a copy longer than the window is not seen whole, so the `$` must
/// not match where the window cuts it.
#[test]
fn an_anchored_rule_does_not_match_a_copy_the_window_cuts() {
    let rx = m(&[r"^\d+$"]);
    assert!(rx.is_match("1234567890", Scope::Copy));
    let long = format!("{}x", "1".repeat(COPY_WINDOW_BYTES + 10));
    assert!(!rx.is_match(&long, Scope::Copy), "not all digits");
    assert!(!rx.is_match(&long, Scope::Anywhere));
}

#[test]
fn a_list_reports_each_pattern_by_its_place_and_keeps_going_past_a_broken_one() {
    let rx = m(&["(", "alpha", "", "beta"]);
    assert_eq!(rx.len(), 4);
    assert!(matches!(rx.error(0), Some(PatternError::Invalid(_))));
    assert_eq!(rx.error(2), Some(&PatternError::Empty));
    assert!(rx.error(1).is_none() && rx.error(3).is_none());
    assert_eq!(rx.matching("beta alpha", Scope::Anywhere), vec![1, 3]);
    assert_eq!(rx.first("only beta", Scope::Anywhere), Some(3));
    assert_eq!(rx.first("gamma", Scope::Anywhere), None);
    assert!(!m(&[]).is_match("anything", Scope::Anywhere));
}

#[test]
fn a_pattern_is_refused_for_a_reason() {
    assert_eq!(check_pattern("  "), Err(PatternError::Empty));
    assert!(matches!(check_pattern("a("), Err(PatternError::Invalid(_))));
    assert_eq!(check_pattern(r"\d*"), Err(PatternError::MatchesEmpty));
    assert_eq!(check_pattern("(?i)x?"), Err(PatternError::MatchesEmpty));
    assert!(check_pattern(r"ACME-\d{6}").is_ok());
    // No lookaround: the crate has none, so the person is told, not given a wrong match.
    assert!(matches!(
        check_pattern(r"(?<!\d)\d{3}"),
        Err(PatternError::Invalid(_))
    ));
    // A pattern too large for the size limit.
    assert!(matches!(
        check_pattern(r"(\pL{100}){100}"),
        Err(PatternError::Invalid(_))
    ));
}

/// The ignore list's old behaviour is kept: a plain pattern matches anywhere in the text it is
/// given, and the set agrees with each pattern asked alone.
#[test]
fn the_set_agrees_with_each_pattern_alone() {
    let patterns = ["^\\d{6}$", "(?i)password", r"\bACME-\d+"];
    let all = m(&patterns);
    for text in [
        "482913",
        "My PASSWORD",
        "an ACME-77 order",
        "nothing",
        "4829133",
    ] {
        let alone: Vec<usize> = patterns
            .iter()
            .enumerate()
            .filter(|(_, p)| m(&[p]).is_match(text, Scope::Anywhere))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(all.matching(text, Scope::Anywhere), alone, "{text}");
    }
}

// ------------------------------------------------------------------ the larger catalogue (#369)

/// For every format with check digits: a valid number is found, the same number with one digit
/// changed is not, and a run of one repeated digit is not (the check alone would often accept it).
/// The numbers are made up with each format's own algorithm, except the few the authorities
/// print in their documentation as examples (marked).
#[test]
fn every_check_digit_format_takes_a_valid_number_and_refuses_a_changed_or_repeated_one() {
    // (entry, valid, one digit changed, all digits equal)
    let cases: &[(&str, &str, &str, &str)] = &[
        ("pis", "123.45678.90-0", "123.45678.90-1", "000.00000.00-0"),
        ("pis", "23456789013", "23456789012", "11111111111"),
        ("cnh", "98765432109", "98765432108", "00000000000"),
        // Made up; the first rest is 10, so the first digit is 0 and 2 comes off the second.
        ("cnh", "31415926507", "31415926508", "99999999999"),
        (
            "titulo_eleitor",
            "1234 5678 1198",
            "1234 5678 1199",
            "0000 0000 0000",
        ),
        // São Paulo (01), where a rest of 0 gives 1.
        (
            "titulo_eleitor",
            "234567890191",
            "234567890192",
            "111111111111",
        ),
        ("renavam", "54321098764", "54321098765", "00000000000"),
        (
            "cns",
            "298 7654 3210 0018",
            "298 7654 3210 0019",
            "111 1111 1111 1111",
        ),
        // A definitive number whose first check digit is 10 (it takes "001").
        (
            "cns",
            "100003000000018",
            "100003000000019",
            "222222222222222",
        ),
        // Provisional (starts with 7 to 9).
        (
            "cns",
            "898765432109870",
            "898765432109871",
            "999999999999999",
        ),
        ("pt_nif", "234 567 899", "234 567 898", "888 888 888"),
        // The number every guide uses.
        ("pt_nif", "123456789", "123456788", "111111111"),
        ("es_dni_nie", "87654321X", "87654321Y", "00000000T"),
        ("es_dni_nie", "12.345.678-Z", "12.345.678-A", "11111111H"),
        ("es_dni_nie", "X1234567L", "X1234567M", "X0000000T"),
        ("es_dni_nie", "Y-7654321-G", "Y-7654321-H", "Y1111111H"),
        // Wikipedia's example.
        ("de_steuer_id", "65929970489", "65929970488", "11111111111"),
        (
            "de_steuer_id",
            "12 345 678 911",
            "12 345 678 910",
            "22 222 222 222",
        ),
        (
            "fr_nir",
            "2 90 07 75 012 345 50",
            "2 90 07 75 012 345 51",
            "1 11 11 11 111 111 11",
        ),
        // Wikipedia's example.
        (
            "fr_nir",
            "184127645108946",
            "184127645108947",
            "222222222222222",
        ),
        (
            "mx_curp",
            "PXZA900101HDFRXN00",
            "PXZA900101HDFRXN01",
            "AAAA000000HAAAAA00",
        ),
        ("mx_rfc", "PXZA850101KL8", "PXZA850101KL9", "AAAA000000AAA0"),
        // A company: twelve characters, padded with a space for the sum.
        ("mx_rfc", "PXZ850101KL9", "PXZ850101KL8", "AAA000000AA0"),
        ("ar_cuit", "30-71234567-1", "30-71234567-2", "11-11111111-1"),
        ("ar_cuit", "20123456786", "20123456787", "00000000000"),
        ("cl_rut", "7.654.321-6", "7.654.321-7", "11.111.111-1"),
        ("cl_rut", "12.345.678-5", "12.345.678-4", "22.222.222-2"),
        ("ca_sin", "123-456-782", "123-456-783", "222-222-222"),
        ("ca_sin", "734 567 894", "734 567 895", "000 000 000"),
        (
            "pix_code",
            PIX,
            PIX_CHANGED,
            "000201111111111111111111111111116304AAAA",
        ),
        (
            "boleto_line",
            BOLETO_47,
            BOLETO_47_CHANGED,
            "11111111111111111111111111111111111111111111111",
        ),
        (
            "boleto_line",
            BOLETO_48_M10,
            BOLETO_48_CHANGED,
            "111111111111111111111111111111111111111111111111",
        ),
        (
            "boleto_line",
            BOLETO_48_M11,
            BOLETO_48_M11_CHANGED,
            "888888888888888888888888888888888888888888888888",
        ),
    ];
    for (id, valid, changed, equal) in cases {
        assert!(found(id, valid), "{id}: {valid}");
        assert!(
            found(id, &format!("see {valid}, thanks")),
            "{id}: in a text"
        );
        assert!(!found(id, changed), "{id}: one digit changed: {changed}");
        assert!(!found(id, equal), "{id}: all equal: {equal}");
    }
}

const PIX: &str = "00020126370014BR.GOV.BCB.PIX0115joe@example.com5204000053039865802BR5912LOJA EXEMPLO6009SAO PAULO62070503***63047449";
const PIX_CHANGED: &str = "00020126370014BR.GOV.BCB.PIX0115joe@example.com5204000053039865802BR5912LOJA EXEMPLO6009SAO PAULO62070503***63047448";
const BOLETO_47: &str = "34191.23454 67890.123457 67890.123457 1 98760000012345";
const BOLETO_47_CHANGED: &str = "34191.23454 67890.123457 67890.123457 2 98760000012345";
const BOLETO_48_M10: &str = "826000000008 123456789015 987654321015 112233445561";
const BOLETO_48_CHANGED: &str = "826000000008 123456789015 987654321015 112233445562";
const BOLETO_48_M11: &str = "888000000005123456789010987654321011112233445560";
const BOLETO_48_M11_CHANGED: &str = "888000000005123456789010987654321011112233445561";

#[test]
fn a_boleto_is_47_or_48_digits_with_each_field_checked() {
    assert!(found(
        "boleto_line",
        "826000000008-123456789015-987654321015-112233445561"
            .replace('-', " ")
            .as_str()
    ));
    assert!(
        found(
            "boleto_line",
            "34191234546789012345767890123457198760000012345"
        ),
        "bare"
    );
    // A change in one field is caught by that field's digit, one in the amount by the general one.
    assert!(!found(
        "boleto_line",
        "34191.23454 67890.123457 67890.123457 1 98760000012346"
    ));
    assert!(!found(
        "boleto_line",
        "34191.23455 67890.123457 67890.123457 1 98760000012345"
    ));
    // A 48-digit line must start with 8 and name its module in the third digit.
    assert!(!found(
        "boleto_line",
        "926000000008 123456789015 987654321015 112233445561"
    ));
    assert!(!found(
        "boleto_line",
        "820000000008 123456789015 987654321015 112233445561"
    ));
    assert!(
        !found(
            "boleto_line",
            "3419123454678901234576789012345719876000001234"
        ),
        "46 digits"
    );
}

#[test]
fn a_pix_code_ends_at_its_crc_and_a_longer_text_around_it_is_fine() {
    assert!(found("pix_code", &format!("pague: {PIX} obrigado")));
    assert!(
        !found("pix_code", &PIX.replace("EXEMPLO", "EXEMPLA")),
        "any change breaks the CRC"
    );
    assert!(!found("pix_code", &PIX[..PIX.len() - 4]), "no CRC");
    // The CRC may be written in lower case.
    assert!(found(
        "pix_code",
        &format!(
            "{}{}",
            &PIX[..PIX.len() - 4],
            PIX[PIX.len() - 4..].to_lowercase()
        )
    ));
}

#[test]
fn the_us_and_uk_numbers_follow_their_prefix_rules() {
    assert!(found("us_ssn", "123-45-6789"));
    assert!(found("us_ssn", "123 45 6789"));
    for bad in [
        "000-45-6789",
        "666-45-6789",
        "900-45-6789",
        "987-65-4321",
        "123-00-6789",
        "123-45-0000",
        "123456789",
    ] {
        assert!(!found("us_ssn", bad), "{bad}");
    }
    assert!(found("uk_ni", "AB123456C"));
    assert!(found("uk_ni", "ab 12 34 56 c".to_uppercase().as_str()));
    for bad in [
        "DA 12 34 56 A",
        "AO 12 34 56 A",
        "BG 12 34 56 A",
        "GB 12 34 56 A",
        "NK 12 34 56 A",
        "KN 12 34 56 A",
        "TN 12 34 56 A",
        "NT 12 34 56 A",
        "ZZ 12 34 56 A",
        "AB 12 34 56 E",
        "AB 12 34 5 C",
    ] {
        assert!(!found("uk_ni", bad), "{bad}");
    }
}

#[test]
fn a_sin_never_starts_with_0_or_8() {
    assert!(
        !found("ca_sin", "046 454 286"),
        "Luhn holds, the first digit does not"
    );
}

#[test]
fn corsica_takes_2a_and_2b_as_19_and_18() {
    assert!(found("fr_nir", "2 85 12 2A 001 005 35"));
    assert!(found("fr_nir", "2 85 12 2B 001 005 62"));
    assert!(!found("fr_nir", "2 85 12 2A 001 005 36"));
    assert!(!found("fr_nir", "2 85 12 2C 001 005 35"), "only 2A and 2B");
    // The same key does not fit the ordinary department 19 or 18: it is another number.
    assert!(!found("fr_nir", "2 85 12 20 001 005 35"));
    assert!(
        !found("fr_nir", "5 85 12 2A 001 005 35"),
        "no such first digit"
    );
}

#[test]
fn the_broad_entries_say_so_and_never_start_as_sensitive() {
    let broad: Vec<&str> = CATALOG
        .iter()
        .filter(|e| e.is_broad())
        .map(|e| e.id)
        .collect();
    assert_eq!(broad, ["br_plate", "br_cep", "email"]);
    for e in CATALOG {
        assert_eq!(
            e.is_broad(),
            e.check == Check::Boundaries,
            "{}: broad means no check digits",
            e.id
        );
        assert!(!(e.is_broad() && e.sensitive_by_default), "{}", e.id);
    }
    assert!(found("email", "mail ana.souza@example.com now"));
    assert!(!found("email", "ana.souza@example"));
    assert!(found("br_plate", "ABC1D23"));
    assert!(!found("br_plate", "ABC1D234"), "a digit after");
    assert!(found("br_cep", "01310-100"));
    assert!(!found("br_cep", "01310100"), "only the written form");
    // None of the broad ones matches more than half of the ordinary sample texts.
    for e in CATALOG.iter().filter(|e| e.is_broad()) {
        assert!(sample::broad(e.pattern).is_none(), "{}", e.id);
    }
}

/// Every catalogue pattern, tried on the ordinary sample texts, finds nothing in most of them:
/// the bar a new entry must pass (docs/dev/text-rules.md).
#[test]
fn no_catalogue_entry_catches_most_ordinary_texts() {
    for e in CATALOG {
        let m = Matcher::new(&[Source::checked(e.pattern, e.check)]);
        let hits = sample::SAMPLES
            .iter()
            .filter(|t| m.is_match(t, Scope::Anywhere))
            .count();
        assert!(
            hits * 4 <= sample::SAMPLES.len(),
            "{}: {hits} samples",
            e.id
        );
    }
}

/// Entries and presets: unique ids, and no two entries share an example.
#[test]
fn ids_and_examples_are_unique() {
    let mut ids: Vec<&str> = CATALOG
        .iter()
        .map(|e| e.id)
        .chain(PRESETS.iter().map(|p| p.id))
        .collect();
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "an id is used twice");
    let mut examples: Vec<&str> = CATALOG.iter().map(|e| e.example_match).collect();
    examples.sort_unstable();
    examples.dedup();
    assert_eq!(
        examples.len(),
        CATALOG.len(),
        "two entries share an example"
    );
}

/// Every entry and preset has exactly one place and at least one kind, and no tag twice.
#[test]
fn every_entry_has_one_place_and_a_kind() {
    let all = CATALOG
        .iter()
        .map(|e| (e.id, e.tags))
        .chain(PRESETS.iter().map(|p| (p.id, p.tags)));
    for (id, tags) in all {
        let places = tags.iter().filter(|t| t.family() == Family::Where).count();
        let kinds = tags.iter().filter(|t| t.family() == Family::Kind).count();
        assert_eq!(places, 1, "{id}: one place");
        assert!((1..=3).contains(&kinds), "{id}: one to three kinds");
        let mut sorted = tags.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), tags.len(), "{id}: a tag twice");
    }
}

/// The tag ids are stable, unique and round-trip; there are nineteen, twelve of them places.
#[test]
fn tag_ids_are_stable_and_unique() {
    assert_eq!(Tag::ALL.len(), 19);
    assert_eq!(
        Tag::ALL
            .iter()
            .filter(|t| t.family() == Family::Where)
            .count(),
        12
    );
    for t in Tag::ALL {
        assert_eq!(Tag::from_id(t.id()), Some(*t));
    }
    assert!(Tag::ALL.windows(2).all(|w| w[0] < w[1]), "listed in order");
    // These ids may be kept by a later version: never change them.
    let ids: Vec<&str> = Tag::ALL.iter().map(|t| t.id()).collect();
    assert_eq!(
        ids,
        [
            "global",
            "brazil",
            "united_states",
            "united_kingdom",
            "portugal",
            "spain",
            "germany",
            "france",
            "mexico",
            "argentina",
            "chile",
            "canada",
            "documents",
            "tax_id",
            "banking",
            "payments",
            "contact",
            "numbers",
            "broad"
        ]
    );
}

#[test]
fn a_country_code_names_a_place_tag() {
    assert_eq!(Tag::of_country("BR"), Some(Tag::Brazil));
    assert_eq!(Tag::of_country("pt"), Some(Tag::Portugal));
    assert_eq!(Tag::of_country("GB"), Some(Tag::UnitedKingdom));
    assert_eq!(Tag::of_country("NL"), None);
    assert_eq!(Tag::of_country(""), None);
    for t in Tag::ALL.iter().filter(|t| t.family() == Family::Where) {
        assert!(t.family() == Family::Where);
    }
}

/// The ids saved by 0.14.0 still name an entry or a preset, and a rule saved by an earlier
/// version names its entry by id alone.
#[test]
fn the_ids_of_earlier_versions_still_exist() {
    for id in ["cpf", "cnpj", "iban", "card_in_text", "phone"] {
        assert!(entry(id).is_some(), "{id}");
    }
    for id in ["six_digits", "long_numbers"] {
        assert!(preset(id).is_some(), "{id}");
    }
    assert_eq!(
        entry("iban").map(|e| e.tags.contains(&Tag::Global)),
        Some(true)
    );
    assert_eq!(
        entry("cpf").map(|e| e.tags.contains(&Tag::Brazil)),
        Some(true)
    );
}

/// "Try a text" needs where a rule found something: the first place that passes its check, and
/// how many there are.
#[test]
fn a_matcher_says_where_the_first_match_is_and_how_many() {
    let cpf = entry("cpf").expect("cpf");
    let phone = entry("phone").expect("phone");
    let m = Matcher::new(&[
        Source::checked(cpf.pattern, cpf.check),
        Source::checked(phone.pattern, phone.check),
        Source::new(r"zzz"),
    ]);
    let text = "bad 529.982.247-26, ok 529.982.247-25 and 111.444.777-35, call +55 11 91234-5678";
    let found = m.found(text);
    let sources: Vec<usize> = found.iter().map(|f| f.source).collect();
    assert_eq!(
        sources,
        [0, 1],
        "in list order, none for a rule that finds nothing"
    );
    assert_eq!(&text[found[0].start..found[0].end], "529.982.247-25");
    assert_eq!(
        found[0].count, 2,
        "the second valid CPF counts, the bad one does not"
    );
    assert_eq!(&text[found[1].start..found[1].end], "+55 11 91234-5678");
    assert_eq!(found[1].count, 1);
    // The same rules as `matching` says.
    assert_eq!(m.matching(text, Scope::Anywhere), sources);
    assert!(m.found("nothing here").is_empty());
}
