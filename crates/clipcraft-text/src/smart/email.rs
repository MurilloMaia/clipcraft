//! A text that is one email address (#226): `ana@example.com`, `Ana Silva <ana@example.com>`
//! or `mailto:ana@example.com`. Nothing is opened or sent; the details only copy the parts.

/// A recognised email address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Email {
    /// `ana@example.com`
    pub address: String,
    /// The name in `Ana Silva <ana@example.com>`, without quotes.
    pub name: Option<String>,
}

impl Email {
    /// The part before the `@`.
    pub fn local(&self) -> &str {
        self.address.rsplit_once('@').map_or("", |(l, _)| l)
    }

    /// The part after the `@`.
    pub fn domain(&self) -> &str {
        self.address.rsplit_once('@').map_or("", |(_, d)| d)
    }
}

/// The address `text` is, if it is one and nothing else.
pub fn parse(text: &str) -> Option<Email> {
    let t = text.trim();
    if t.len() > 320 || t.len() < 6 || t.chars().any(char::is_control) {
        return None;
    }
    if let Some(rest) = strip_scheme(t) {
        // `mailto:ana@example.com?subject=Hi`: only the address.
        let address = rest.split_once('?').map_or(rest, |(a, _)| a);
        return valid_address(address).then(|| Email {
            address: address.to_string(),
            name: None,
        });
    }
    if let Some(open) = t.strip_suffix('>').and_then(|s| s.rfind('<')) {
        let address = &t[open + 1..t.len() - 1];
        let name = t[..open].trim().trim_matches('"').trim();
        if !valid_address(address) || name.contains(['<', '>', '@']) {
            return None;
        }
        return Some(Email {
            address: address.to_string(),
            name: (!name.is_empty()).then(|| name.to_string()),
        });
    }
    valid_address(t).then(|| Email {
        address: t.to_string(),
        name: None,
    })
}

fn strip_scheme(t: &str) -> Option<&str> {
    let head = t.get(..7)?;
    head.eq_ignore_ascii_case("mailto:").then(|| &t[7..])
}

/// `local@domain` as people use it: not the whole of RFC 5322 (no quoted local parts, no
/// comments, no address literals), so a rare valid address is not offered but a sentence never is.
fn valid_address(a: &str) -> bool {
    let Some((local, domain)) = a.split_once('@') else {
        return false;
    };
    local_ok(local) && domain_ok(domain)
}

fn local_ok(local: &str) -> bool {
    !local.is_empty()
        && local.len() <= 64
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .chars()
            .all(|c| c.is_alphanumeric() || "!#$%&'*+=?^_`{|}~.-".contains(c))
}

fn domain_ok(domain: &str) -> bool {
    if domain.len() > 253 {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    let label_ok = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    let tld = labels[labels.len() - 1];
    labels.iter().all(|l| label_ok(l))
        && (tld.starts_with("xn--")
            || (tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic)))
}

#[cfg(test)]
mod tests {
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
}
