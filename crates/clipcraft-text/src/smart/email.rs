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
mod tests;
