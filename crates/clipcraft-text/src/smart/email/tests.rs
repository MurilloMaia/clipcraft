use super::*;

fn address(t: &str) -> Option<String> {
    parse(t).map(|e| e.address)
}

#[test]
fn plain_addresses() {
    for t in [
        "ana@example.com",
        "  ana@example.com\n",
        "ana.silva+news@mail.example.co.uk",
        "a_b-c@sub.example.org",
        "o'brien@example.ie",
        "x@y.io",
        "josé@exemplo.com.br",
        "ana@münchen.de",
        "ana@example.xn--p1ai",
        "ANA@EXAMPLE.COM",
        "1234@example.com",
    ] {
        assert_eq!(address(t).as_deref(), Some(t.trim()), "{t:?}");
    }
    let e = parse("ana.silva+news@mail.example.com").expect("an address");
    assert_eq!(
        (e.local(), e.domain()),
        ("ana.silva+news", "mail.example.com")
    );
}

#[test]
fn a_name_and_an_address() {
    let e = parse("Ana Silva <ana@example.com>").expect("name and address");
    assert_eq!(e.address, "ana@example.com");
    assert_eq!(e.name.as_deref(), Some("Ana Silva"));
    let e = parse("\"Silva, Ana\" <ana@example.com>").expect("a quoted name");
    assert_eq!(e.name.as_deref(), Some("Silva, Ana"));
    let e = parse("<ana@example.com>").expect("brackets only");
    assert_eq!((e.address.as_str(), e.name), ("ana@example.com", None));
}

#[test]
fn mailto_gives_the_address_and_is_never_opened() {
    assert_eq!(
        address("mailto:ana@example.com").as_deref(),
        Some("ana@example.com")
    );
    assert_eq!(
        address("MAILTO:ana@example.com").as_deref(),
        Some("ana@example.com")
    );
    assert_eq!(
        address("mailto:ana@example.com?subject=Hi&body=There").as_deref(),
        Some("ana@example.com")
    );
    assert_eq!(address("mailto:"), None);
    assert_eq!(address("mailto:not an address"), None);
}

#[test]
fn not_an_address() {
    for t in [
        "",
        "@",
        "ana@",
        "@example.com",
        "ana@example", // no dot
        "ana@localhost",
        "ana@@example.com",
        "ana@example..com",
        "ana@.example.com",
        "ana@example.com.",
        "ana@-example.com",
        "ana@example-.com",
        "ana@example.c",   // one-letter TLD
        "ana@example.123", // numeric TLD (an IP address)
        "ana@192.168.0.1",
        ".ana@example.com",
        "ana.@example.com",
        "an..a@example.com",
        "ana smith@example.com",
        "write to ana@example.com please",
        "ana@example.com and bob@example.com",
        "ana@example.com, bob@example.com",
        "https://ana@example.com",
        "https://ana:secret@example.com/path",
        "ssh://git@github.com/x/y.git",
        "git@github.com:user/repo.git",
        "@ana",
        "user@host:/path",
        "<ana@example.com",
        "Ana <ana@example.com> extra",
        "Ana@Bob <ana@example.com>",
        "ana@example.com\nbob@example.com",
        "ana@exa mple.com",
        "ana@example.com?x=1",
    ] {
        assert_eq!(parse(t), None, "{t:?}");
    }
    let long_local = format!("{}@example.com", "a".repeat(65));
    assert_eq!(parse(&long_local), None);
    let long_label = format!("ana@{}.com", "a".repeat(64));
    assert_eq!(parse(&long_label), None);
    assert_eq!(parse(&"a@".repeat(300)), None);
}
