use super::*;

fn plain(text: &str) -> Option<String> {
    parse(text, '.').map(|n| n.plain)
}

fn plain_de(text: &str) -> Option<String> {
    parse(text, ',').map(|n| n.plain)
}

#[test]
fn whole_numbers_and_decimals() {
    assert_eq!(plain("42").as_deref(), Some("42"));
    assert_eq!(plain("0").as_deref(), Some("0"));
    assert_eq!(plain("-17").as_deref(), Some("-17"));
    assert_eq!(plain("+17").as_deref(), Some("17"));
    assert_eq!(plain("\u{2212}17").as_deref(), Some("-17"));
    assert_eq!(plain("3.14159").as_deref(), Some("3.14159"));
    assert_eq!(plain("0.5").as_deref(), Some("0.5"));
    assert_eq!(plain("0,5").as_deref(), Some("0.5"));
    assert_eq!(plain("  1234567  ").as_deref(), Some("1234567"));
    assert_eq!(plain("2026").as_deref(), Some("2026"), "a year is a number");
}

#[test]
fn thousands_separators_of_each_style() {
    for t in [
        "1,234,567.89",
        "1.234.567,89",
        "1 234 567,89",
        "1\u{a0}234\u{a0}567,89",
        "1\u{202f}234\u{202f}567,89",
        "1 234 567.89",
        "1'234'567.89",
        "1_234_567.89",
    ] {
        assert_eq!(plain(t).as_deref(), Some("1234567.89"), "{t:?}");
        assert_eq!(
            plain_de(t).as_deref(),
            Some("1234567.89"),
            "{t:?} (comma language)"
        );
    }
    assert_eq!(plain("1,234,567").as_deref(), Some("1234567"));
    assert_eq!(plain("1.234.567").as_deref(), Some("1234567"));
    assert_eq!(plain("12 345").as_deref(), Some("12345"));
    assert_eq!(plain("123,456,789,012").as_deref(), Some("123456789012"));
}

#[test]
fn a_single_separator_is_read_by_the_language() {
    // Three digits after it can be either: the language decides.
    assert_eq!(plain("1,234").as_deref(), Some("1234"));
    assert_eq!(plain("1.234").as_deref(), Some("1.234"));
    assert_eq!(plain_de("1,234").as_deref(), Some("1.234"));
    assert_eq!(plain_de("1.234").as_deref(), Some("1234"));
    assert_eq!(plain("12,345").as_deref(), Some("12345"));
    assert_eq!(plain_de("12.345").as_deref(), Some("12345"));
    // Any other count of digits after it is a fraction, in every language.
    for hint in ['.', ','] {
        assert_eq!(parse("1,5", hint).map(|n| n.plain).as_deref(), Some("1.5"));
        assert_eq!(parse("1.5", hint).map(|n| n.plain).as_deref(), Some("1.5"));
        assert_eq!(
            parse("1234,56", hint).map(|n| n.plain).as_deref(),
            Some("1234.56")
        );
        assert_eq!(
            parse("1,2345", hint).map(|n| n.plain).as_deref(),
            Some("1.2345")
        );
        assert_eq!(
            parse("0.123", hint).map(|n| n.plain).as_deref(),
            Some("0.123")
        );
        assert_eq!(
            parse("0,123", hint).map(|n| n.plain).as_deref(),
            Some("0.123")
        );
    }
}

#[test]
fn currency_signs_and_signs() {
    let n = parse("$1,234.50", '.').expect("dollars");
    assert_eq!(
        (n.plain.as_str(), n.currency.as_deref()),
        ("1234.50", Some("$"))
    );
    for (t, want, cur) in [
        ("-$12.50", "-12.50", "$"),
        ("$-12.50", "-12.50", "$"),
        ("$ 12.50", "12.50", "$"),
        ("€99", "99", "€"),
        ("99 €", "99", "€"),
        ("99€", "99", "€"),
        ("R$ 1.200,50", "1200.50", "R$"),
        ("£1,000", "1000", "£"),
        ("US$5", "5", "US$"),
        ("¥100", "100", "¥"),
        ("-€5", "-5", "€"),
    ] {
        let n = parse(t, '.').unwrap_or_else(|| panic!("{t:?}"));
        assert_eq!(
            (n.plain.as_str(), n.currency.as_deref()),
            (want, Some(cur)),
            "{t:?}"
        );
    }
    for t in [
        "$",
        "€ €",
        "$$5",
        "5$5",
        "--5",
        "-+5",
        "$ -",
        "USD 5",
        "5 dollars",
    ] {
        assert_eq!(parse(t, '.'), None, "{t:?}");
    }
}

#[test]
fn hex_binary_and_octal_integers() {
    let n = parse("0xFF", '.').expect("hex");
    assert_eq!((n.plain.as_str(), n.radix), ("255", Radix::Hex));
    assert_eq!(
        parse("0XdeadBEEF", '.').map(|n| n.plain).as_deref(),
        Some("3735928559")
    );
    assert_eq!(
        parse("0b1010_1010", '.').map(|n| n.plain).as_deref(),
        Some("170")
    );
    assert_eq!(parse("0o755", '.').map(|n| n.plain).as_deref(), Some("493"));
    assert_eq!(
        parse("0xFFFFFFFFFFFFFFFF", '.').map(|n| n.plain).as_deref(),
        Some("18446744073709551615")
    );
    for t in [
        "0x",
        "0xG1",
        "0x_FF",
        "0xFF_",
        "0xF__F",
        "0b102",
        "0o789",
        "0x10000000000000000", // 65 bits: a hash or a key
        "deadbeef",
        "FF",
        "0xFF.5",
    ] {
        assert_eq!(parse(t, '.'), None, "{t:?}");
    }
}

#[test]
fn conversions_of_a_whole_number() {
    let n = parse("255", '.').expect("a number");
    assert_eq!(n.hex().as_deref(), Some("0xFF"));
    assert_eq!(n.binary().as_deref(), Some("0b11111111"));
    assert_eq!(n.octal().as_deref(), Some("0o377"));
    let max = parse("18446744073709551615", '.').expect("2^64 - 1");
    assert_eq!(max.hex().as_deref(), Some("0xFFFFFFFFFFFFFFFF"));
    let big = parse("18446744073709551616", '.').expect("2^64");
    assert_eq!(big.hex(), None, "too large for 64 bits");
    for t in ["-5", "1.5", "0.5"] {
        let n = parse(t, '.').expect("a number");
        assert_eq!(
            (n.hex(), n.binary(), n.octal()),
            (None, None, None),
            "{t:?}"
        );
    }
    let h = parse("0x1F", '.').expect("hex");
    assert_eq!(h.binary().as_deref(), Some("0b11111"));
    assert_eq!(h.plain, "31");
}

#[test]
fn grouping_for_each_language() {
    let n = parse("-1234567.89", '.').expect("a number");
    assert_eq!(n.grouped(Separators::ENGLISH), "-1,234,567.89");
    assert_eq!(n.grouped(Separators::DOT_GROUPS), "-1.234.567,89");
    assert_eq!(
        n.grouped(Separators::SPACE_GROUPS),
        "-1\u{202f}234\u{202f}567,89"
    );
    for (t, want) in [
        ("0", "0"),
        ("12", "12"),
        ("123", "123"),
        ("1234", "1,234"),
        ("123456", "123,456"),
        ("1234567", "1,234,567"),
        ("1000.5", "1,000.5"),
    ] {
        let n = parse(t, '.').expect("a number");
        assert_eq!(n.grouped(Separators::ENGLISH), want, "{t:?}");
    }
    assert_eq!(Separators::for_language("de"), Separators::DOT_GROUPS);
    assert_eq!(Separators::for_language("fr"), Separators::SPACE_GROUPS);
    assert_eq!(Separators::for_language("en"), Separators::ENGLISH);
    assert_eq!(Separators::for_language("xx"), Separators::ENGLISH);
    // A grouped number reads back to the same number.
    for sep in [
        Separators::ENGLISH,
        Separators::DOT_GROUPS,
        Separators::SPACE_GROUPS,
    ] {
        let g = n.grouped(sep);
        assert_eq!(parse(&g, sep.decimal), Some(n.clone()), "{g:?}");
    }
}

#[test]
fn what_looks_like_a_number_but_is_not() {
    for t in [
        "",
        " ",
        "-",
        ".",
        ",",
        "1.2.3",   // a version
        "1.2.3.4", // an address
        "3.14.15",
        "1,2,3",
        "007", // an id
        "00",
        "01234", // a postcode
        "0 123",
        "12 34", // not groups of three
        "1 2345",
        "12,34,567", // Indian grouping
        "1,234.567.89",
        "1.234,567,89",
        "555-1234", // a phone number
        "(212) 555-1234",
        "+55 11 91234-5678",
        "2026-12-07",
        "12:30",
        "50%",
        "1e9",
        "1.5e3",
        "5.",
        ".5",
        "5,",
        "1 000,",
        "1,000 000", // two kinds of grouping
        "1'000_000",
        "12abc",
        "abc12",
        "one",
        "1 2 3",
        "42 apples",
        "about 42",
        "42\n43",
        "4 2",
        "١٢٣",    // Arabic-Indic digits
        "１２３", // full-width digits
    ] {
        assert_eq!(parse(t, '.'), None, "{t:?}");
        assert_eq!(parse(t, ','), None, "{t:?} (comma language)");
    }
    assert_eq!(parse(&"9".repeat(41), '.'), None, "more than 40 digits");
    assert!(parse(&"9".repeat(40), '.').is_some());
    assert_eq!(
        parse(&format!("{}1", " ".repeat(100)), '.'),
        Some(Number {
            plain: "1".into(),
            currency: None,
            radix: Radix::Decimal,
        }),
        "blanks around it are trimmed first"
    );
}
