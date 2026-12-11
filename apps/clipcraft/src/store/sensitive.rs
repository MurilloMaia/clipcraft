//! The sensitive-text detector: card numbers, passwords and secret keys, and how a hidden text is
//! masked.

use super::Sensitive;

pub fn detect_sensitive(text: &str) -> Option<Sensitive> {
    let t = text.trim();
    // A private key is one whatever the size (an 8192-bit RSA key, a kubeconfig).
    if is_private_key_block(t) {
        return Some(Sensitive::SecretKey);
    }
    if t.is_empty() || t.len() > 4096 {
        return None;
    }
    if is_card_number(t) {
        return Some(Sensitive::Card);
    }
    if is_secret_key(t) || has_embedded_secret(t) || has_hex_secret_context(t) {
        return Some(Sensitive::SecretKey);
    }
    if is_password_like(t) {
        return Some(Sensitive::Password);
    }
    None
}

fn is_card_number(t: &str) -> bool {
    if !t
        .chars()
        .all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
    {
        return false;
    }
    let digits: Vec<u32> = t.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    // Luhn checksum.
    let mut sum = 0;
    for (i, d) in digits.iter().rev().enumerate() {
        let mut v = *d;
        if i % 2 == 1 {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
    }
    sum % 10 == 0
}

/// `-----BEGIN … PRIVATE KEY-----` anywhere (PEM, OpenSSH, inside a kubeconfig or a chain).
fn is_private_key_block(t: &str) -> bool {
    t.match_indices("-----BEGIN").any(|(i, _)| {
        t[i..]
            .lines()
            .next()
            .is_some_and(|l| l.contains("PRIVATE KEY"))
    })
}

/// One word that is a key or token on its own.
fn is_secret_key(t: &str) -> bool {
    if t.contains(char::is_whitespace) || t.len() < 16 {
        return false;
    }
    const PREFIXES: [&str; 12] = [
        "sk-",
        "sk_live_",
        "rk_live_",
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "glpat-",
        "xoxb-",
        "xoxp-",
        "AIza",
        "AKIA",
    ];
    if PREFIXES.iter().any(|p| t.starts_with(p)) || is_prefixed_token(t) || is_long_hex(t) {
        return true;
    }
    // JSON web token: three base64url parts.
    let parts: Vec<&str> = t.split('.').collect();
    parts.len() == 3
        && t.starts_with("eyJ")
        && parts.iter().all(|p| {
            p.len() >= 8
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// Shorter or more word-like prefixes: the rest must also look generated (long enough, only
/// the token's own characters, a digit somewhere), so `hf_model_name` is not a key.
fn is_prefixed_token(t: &str) -> bool {
    // (prefix, shortest rest, letters and digits only)
    const TOKENS: [(&str, usize, bool); 18] = [
        ("ghu_", 30, true),
        ("ghr_", 30, true),
        ("sk_test_", 16, true),
        ("rk_test_", 16, true),
        ("whsec_", 24, true),
        ("npm_", 30, true),
        ("hf_", 30, true),
        ("shpat_", 32, true),
        ("shpss_", 32, true),
        ("shpca_", 32, true),
        ("shppa_", 32, true),
        ("xoxa-", 20, false),
        ("xoxe-", 20, false),
        ("xoxs-", 20, false),
        ("xapp-", 20, false),
        ("pypi-", 50, false),
        ("SG.", 40, false),
        ("glrt-", 20, false),
    ];
    let generated = |rest: &str, min: usize, alnum: bool| {
        rest.len() >= min
            && rest.chars().any(|c| c.is_ascii_digit())
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || (!alnum && matches!(c, '-' | '_' | '.')))
    };
    if TOKENS.iter().any(|&(p, min, alnum)| {
        t.strip_prefix(p)
            .is_some_and(|rest| generated(rest, min, alnum))
    }) {
        return true;
    }
    // AWS temporary access key id: ASIA and 16 capitals or digits.
    t.len() == 20
        && t.starts_with("ASIA")
        && t[4..].chars().any(|c| c.is_ascii_digit())
        && t.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// 32 or more hex digits (an API key, a wallet's private key). Bare ones of length 32 (MD5), 40
/// (a git commit, an Ethereum address) and 64 (SHA-256) are left alone on purpose: those are
/// checksums and hashes, copied all the time and not secret. With a `0x` prefix, or with a
/// context word in front (see `has_hex_secret_context`), every length counts.
fn is_long_hex(t: &str) -> bool {
    let (h, prefixed) = match t.strip_prefix("0x") {
        Some(h) => (h, true),
        None => (t, false),
    };
    h.len() >= 32 && (prefixed || !matches!(h.len(), 32 | 40 | 64)) && is_mixed_hex(h)
}

/// Hex digits only, with at least one digit and one letter (so not a plain number or word).
fn is_mixed_hex(h: &str) -> bool {
    h.chars().all(|c| c.is_ascii_hexdigit())
        && h.chars().any(|c| c.is_ascii_digit())
        && h.chars().any(|c| c.is_ascii_alphabetic())
}

/// A hex string of 32 or more digits that something names as a secret: `key=<hex>`,
/// `secret: <hex>`, `token <hex>` (the naming word is right before it, or joined to it by
/// `=` or `:`). This is how a raw key is told from a copied MD5 or SHA-256 checksum.
fn has_hex_secret_context(t: &str) -> bool {
    const WORDS: [&str; 8] = [
        "key",
        "secret",
        "token",
        "password",
        "passwd",
        "credential",
        "auth",
        "private",
    ];
    let names_secret = |name: &str| {
        let name = name.to_ascii_lowercase();
        WORDS.iter().any(|w| name.contains(w))
    };
    let is_hex = |v: &str| {
        let v = v.trim_matches(['"', '\'', ',', ';']);
        let v = v.strip_prefix("0x").unwrap_or(v);
        v.len() >= 32 && is_mixed_hex(v)
    };
    t.lines().any(|line| {
        let mut prev: Option<&str> = None;
        line.split_whitespace().any(|word| {
            let joined = word
                .split_once(['=', ':'])
                .is_some_and(|(name, value)| names_secret(name) && is_hex(value));
            let after =
                prev.is_some_and(|p| names_secret(p.trim_end_matches([':', '=']))) && is_hex(word);
            prev = Some(word);
            joined || after
        })
    })
}

/// A secret inside longer text: a password in a link (`postgres://user:pass@host`), an
/// `Authorization:` or `Bearer` header, or a `.env` line such as `API_KEY=…`.
fn has_embedded_secret(t: &str) -> bool {
    t.split_whitespace().any(url_has_password)
        || t.lines().any(|l| is_auth_header(l) || is_env_secret(l))
}

/// `scheme://user:password@host…` (the user may be empty, as in `redis://:pw@host`).
fn url_has_password(word: &str) -> bool {
    let Some((scheme, rest)) = word.split_once("://") else {
        return false;
    };
    if !scheme.ends_with(|c: char| c.is_ascii_alphanumeric()) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.rsplit_once('@').is_some_and(|(user_info, host)| {
        !host.is_empty()
            && user_info
                .split_once(':')
                .is_some_and(|(_, pw)| !pw.is_empty())
    })
}

/// `Authorization: <scheme> <credential>`, or `Bearer <token>` on its own (curl -H, a header
/// value copied from the browser's tools).
fn is_auth_header(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if let Some(i) = lower.find("authorization:") {
        let words: Vec<&str> = line[i + "authorization:".len()..]
            .split_whitespace()
            .collect();
        // Not a placeholder: `Bearer $TOKEN`, `Bearer <token>`, `Bearer {token}`.
        let real = |c: &str, min: usize| {
            let c = c.trim_end_matches(['"', '\'', ',']);
            c.len() >= min && !c.starts_with(['$', '<', '{', '%'])
        };
        return match words.as_slice() {
            [credential] => real(credential, 16),
            [scheme, credential, ..] => {
                // Prose such as `Authorization: Missing credentials` is not a header: an
                // unknown scheme needs a credential that looks generated.
                const SCHEMES: [&str; 13] = [
                    "basic",
                    "bearer",
                    "digest",
                    "token",
                    "negotiate",
                    "ntlm",
                    "hawk",
                    "apikey",
                    "api-key",
                    "bot",
                    "mac",
                    "dpop",
                    "ssws",
                ];
                let scheme = scheme.to_ascii_lowercase();
                if SCHEMES.contains(&scheme.as_str()) || scheme.starts_with("aws4-") {
                    real(credential, 8)
                } else {
                    real(credential, 16) && credential.chars().any(|c| c.is_ascii_digit())
                }
            }
            [] => false,
        };
    }
    lower.match_indices("bearer ").any(|(i, _)| {
        let starts_word = lower[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        let token = line[i + "bearer ".len()..]
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches(['"', '\'', ',']);
        starts_word
            && token.len() >= 16
            && token.chars().any(|c| c.is_ascii_digit())
            && token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-._~+/=".contains(c))
    })
}

/// `NAME=value` (or `export NAME=value`) where the name says it holds a secret.
fn is_env_secret(line: &str) -> bool {
    let line = line.trim();
    let line = line.strip_prefix("export ").unwrap_or(line);
    let Some((name, value)) = line.split_once('=') else {
        return false;
    };
    let name = name.trim_end();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    {
        return false;
    }
    const SECRET_NAMES: [&str; 9] = [
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "API_KEY",
        "APIKEY",
        "PRIVATE_KEY",
        "ACCESS_KEY",
        "CREDENTIAL",
    ];
    if !SECRET_NAMES.iter().any(|n| name.contains(n)) {
        return false;
    }
    // `SECRET_NAME=my-app-secret`: the name says what is stored, the value is a reference.
    const REFERENCE_SUFFIXES: [&str; 12] = [
        "_NAME", "_ID", "_FILE", "_PATH", "_DIR", "_URL", "_URI", "_TTL", "_TYPE", "_REF",
        "_LABEL", "_FIELD",
    ];
    if REFERENCE_SUFFIXES.iter().any(|s| name.ends_with(s)) {
        return false;
    }
    // Not a placeholder (`${X}`, `<your key>`), a path, a link or a number (`TOKEN_TTL=3600`).
    let value = value.trim().trim_matches(['"', '\'']);
    value.chars().count() >= 8
        && !value.starts_with(['$', '<', '/', '~', '.'])
        && !value.contains("://")
        && !value.chars().all(|c| c.is_ascii_digit())
}

fn is_password_like(t: &str) -> bool {
    let n = t.chars().count();
    if !(8..=64).contains(&n) || t.contains(char::is_whitespace) {
        return false;
    }
    if t.contains("://") || t.starts_with('/') || t.starts_with('~') || t.starts_with('.') {
        return false;
    }
    // A colour code (`#3999d8cc`, `rgb(57,153,216)`) mixes letters, digits and symbols like a
    // password does, and would be hidden and expire as one (#219).
    if clipcraft_color::parse(t, clipcraft_color::Options::default()).is_some() {
        return false;
    }
    // A UUID (8-4-4-4-12 hex) is an identifier, not a password.
    let groups: Vec<usize> = t.split('-').map(str::len).collect();
    if groups == [8, 4, 4, 4, 12] && t.chars().all(|c| c == '-' || c.is_ascii_hexdigit()) {
        return false;
    }
    if t.contains('@') && t.rsplit('@').next().is_some_and(|d| d.contains('.')) && !t.contains('!')
    {
        return false; // looks like an e-mail address
    }
    let lower = t.chars().any(char::is_lowercase);
    let upper = t.chars().any(char::is_uppercase);
    let digit = t.chars().any(|c| c.is_ascii_digit());
    let symbol = t.chars().any(|c| !c.is_alphanumeric());
    let classes = [lower, upper, digit, symbol].iter().filter(|b| **b).count();
    if classes < 3 || !(digit || symbol) {
        return false;
    }
    // Code-like tokens (foo.bar(), a::b, x=y) are not passwords.
    let codey = ["()", "::", "->", "=>", "</", "/>", "{", "}", ";"];
    if codey.iter().any(|s| t.contains(s)) {
        return false;
    }
    // A setting such as `TOKEN_TTL=3600` or `LOG_LEVEL=debug2`: `is_env_secret` already
    // looked at it and found no secret.
    !t.split_once('=').is_some_and(|(name, _)| {
        name.len() >= 3
            && name.starts_with(|c: char| c.is_ascii_uppercase())
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    })
}

pub fn mask(text: &str, kind: Sensitive) -> String {
    let t = text.trim();
    match kind {
        Sensitive::Card => {
            let digits: String = t.chars().filter(char::is_ascii_digit).collect();
            let last = &digits[digits.len().saturating_sub(4)..];
            format!("•••• •••• •••• {last}")
        }
        Sensitive::SecretKey => {
            let head: String = t.chars().take(4).collect();
            format!(
                "{head}•••••••• {}",
                crate::i18n::tn(t.chars().count(), "({} character)", "({} characters)")
            )
        }
        _ => format!(
            "•••••••• {}",
            crate::i18n::tn(t.chars().count(), "({} character)", "({} characters)")
        ),
    }
}
