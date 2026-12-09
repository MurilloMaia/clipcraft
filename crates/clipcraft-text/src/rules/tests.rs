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
