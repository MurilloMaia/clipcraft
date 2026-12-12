//! A text that is one number (#226): `1234567`, `1,234,567.89`, `1.234.567,89`, `1 234,5`,
//! `-$12.50`, `€ 99`, `1_000_000`, and the integers `0xFF`, `0b1010`, `0o755`. Digits stay
//! text all the way (no float), so a long number is never rounded.
//!
//! What is not a number: a version (`1.2.3`), a phone number or a date (their dashes and
//! brackets), an id with leading zeros (`007`, a postcode), a percentage, a sentence with a
//! number in it, and a hex code without `0x`.

/// How the digits were written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Radix {
    Decimal,
    Hex,
    Binary,
    Octal,
}

/// A recognised number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Number {
    /// `-1234567.89`: digits, a `-` if negative, a `.` for the decimals, nothing else.
    pub plain: String,
    /// The currency sign it was written with (`$`, `€`, …), if any.
    pub currency: Option<String>,
    /// How it was written; the other spellings of an integer are in [`Number::hex`] and the like.
    pub radix: Radix,
}

/// The characters between digits in a language's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Separators {
    pub decimal: char,
    pub group: char,
}

impl Separators {
    /// `1,234,567.89`
    pub const ENGLISH: Separators = Separators {
        decimal: '.',
        group: ',',
    };
    /// `1.234.567,89`: Portuguese, Spanish and German.
    pub const DOT_GROUPS: Separators = Separators {
        decimal: ',',
        group: '.',
    };
    /// `1 234 567,89` with a narrow no-break space: French.
    pub const SPACE_GROUPS: Separators = Separators {
        decimal: ',',
        group: '\u{202f}',
    };

    /// The separators of the interface language `code` (`en`, `pt`, `es`, `de`, `fr`).
    pub fn for_language(code: &str) -> Separators {
        match code {
            "pt" | "es" | "de" => Self::DOT_GROUPS,
            "fr" => Self::SPACE_GROUPS,
            _ => Self::ENGLISH,
        }
    }
}

/// Currency signs read before or after the digits.
const CURRENCY: [&str; 14] = [
    "US$", "R$", "$", "€", "£", "¥", "₹", "₽", "₩", "₺", "₪", "₫", "₱", "CHF",
];

/// The most digits read: a longer run is an id or a key, not a number to group.
const MAX_DIGITS: usize = 40;

/// The number `text` is, if it is one and nothing else. `decimal_hint` is the language's
/// decimal separator: it settles `1,234` and `1.234`, which can be read both ways.
pub fn parse(text: &str, decimal_hint: char) -> Option<Number> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 80 {
        return None;
    }
    if let Some(n) = prefixed_integer(t) {
        return Some(n);
    }
    let (negative, currency, body) = split_sign_and_currency(t)?;
    let plain = decimal_body(body, decimal_hint)?;
    Some(Number {
        plain: if negative { format!("-{plain}") } else { plain },
        currency: currency.map(str::to_string),
        radix: Radix::Decimal,
    })
}

/// `0xFF`, `0b1010_1010`, `0o755`: up to 64 bits, so a hash or a key is not one.
fn prefixed_integer(t: &str) -> Option<Number> {
    let (radix, base, digits) = match t.get(..2)? {
        "0x" | "0X" => (Radix::Hex, 16, &t[2..]),
        "0b" | "0B" => (Radix::Binary, 2, &t[2..]),
        "0o" | "0O" => (Radix::Octal, 8, &t[2..]),
        _ => return None,
    };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
    {
        return None;
    }
    let clean: String = digits.chars().filter(|c| *c != '_').collect();
    let n = u64::from_str_radix(&clean, base).ok()?;
    Some(Number {
        plain: n.to_string(),
        currency: None,
        radix,
    })
}

/// `-$5`, `$-5`, `+5`, `5 €`, `R$ 1.200,50`: the sign, the currency, the rest.
fn split_sign_and_currency(t: &str) -> Option<(bool, Option<&str>, &str)> {
    let mut rest = t;
    let mut negative = None;
    let mut currency = None;
    // A sign and a currency before the digits, in either order.
    for _ in 0..2 {
        if negative.is_none() {
            if let Some(r) = rest.strip_prefix(['-', '\u{2212}']) {
                negative = Some(true);
                rest = r.trim_start();
            } else if let Some(r) = rest.strip_prefix('+') {
                negative = Some(false);
                rest = r.trim_start();
            }
        }
        if currency.is_none()
            && let Some((sign, r)) = CURRENCY
                .iter()
                .find_map(|c| rest.strip_prefix(c).map(|r| (*c, r)))
        {
            currency = Some(sign);
            rest = r.trim_start();
        }
    }
    // A currency after the digits: `5 €`, `5€`.
    if currency.is_none()
        && let Some((sign, r)) = CURRENCY
            .iter()
            .find_map(|c| rest.strip_suffix(c).map(|r| (*c, r)))
    {
        currency = Some(sign);
        rest = r.trim_end();
    }
    (!rest.is_empty()).then_some((negative == Some(true), currency, rest))
}

fn is_group_char(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\'' | '_')
}

/// The digits of a decimal number with its separators, as `1234567.89`.
fn decimal_body(body: &str, hint: char) -> Option<String> {
    let first = body.chars().next()?;
    if !first.is_ascii_digit() || !body.ends_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    if !body
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',') || is_group_char(c))
        || body.chars().filter(char::is_ascii_digit).count() > MAX_DIGITS
    {
        return None;
    }
    let last_dot = body.rfind('.');
    let last_comma = body.rfind(',');
    let dots = body.matches('.').count();
    let commas = body.matches(',').count();
    // Which of the two is the decimal separator, if any.
    let decimal = match (last_dot, last_comma) {
        (None, None) => None,
        (Some(_), None) => single_kind(body, '.', dots, hint),
        (None, Some(_)) => single_kind(body, ',', commas, hint),
        // Both: the one that comes last is the decimal separator, and it appears once.
        (Some(d), Some(c)) => {
            let (sep, count) = if d > c { ('.', dots) } else { (',', commas) };
            if count != 1 {
                return None;
            }
            Some(sep)
        }
    };
    let (int_part, frac) = match decimal {
        Some(d) => {
            let (i, f) = body.split_once(d)?;
            (i, Some(f))
        }
        None => (body, None),
    };
    if let Some(f) = frac
        && !f.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    // The grouping in the whole part: one kind of separator, groups of three behind a first
    // group of one to three digits.
    let mut kind = None;
    for c in int_part.chars().filter(|c| !c.is_ascii_digit()) {
        let c = if matches!(c, '\u{a0}' | '\u{202f}') {
            ' '
        } else {
            c
        };
        match kind {
            None => kind = Some(c),
            Some(k) if k == c => {}
            Some(_) => return None,
        }
    }
    let mut digits = String::new();
    if kind.is_none() {
        if int_part.len() > 1 && int_part.starts_with('0') {
            return None;
        }
        digits.push_str(int_part);
    } else {
        for (i, part) in int_part.split(|c: char| !c.is_ascii_digit()).enumerate() {
            let ok = if i == 0 {
                // `0 123` and `012 345` are not grouping.
                (1..=3).contains(&part.len()) && !part.starts_with('0')
            } else {
                part.len() == 3
            };
            if !ok {
                return None;
            }
            digits.push_str(part);
        }
    }
    Some(match frac {
        Some(f) => format!("{digits}.{f}"),
        None => digits,
    })
}

/// One of `.` and `,` is in the text, `count` times. Twice or more it groups. Once, it is the
/// decimal separator, unless exactly three digits follow and the language writes the other:
/// `1,234` is a thousand two hundred and thirty-four in English, `1,234` is one and a bit in German.
fn single_kind(body: &str, sep: char, count: usize, hint: char) -> Option<char> {
    if count > 1 {
        return None;
    }
    let (before, after) = body.split_once(sep)?;
    let whole = before.chars().filter(char::is_ascii_digit).count();
    let leading_zero = before.starts_with('0');
    if after.len() == 3 && !leading_zero && whole <= 3 && sep != hint {
        None
    } else {
        Some(sep)
    }
}

impl Number {
    /// Whether there is a fraction.
    pub fn is_decimal(&self) -> bool {
        self.plain.contains('.')
    }

    /// The value of a whole number from 0 to 2^64 - 1 (the ones that have a hex or a binary
    /// spelling here).
    pub fn unsigned(&self) -> Option<u64> {
        if self.is_decimal() {
            return None;
        }
        self.plain.parse().ok()
    }

    /// `0xFF`, for a whole number from 0 to 2^64 - 1.
    pub fn hex(&self) -> Option<String> {
        self.unsigned().map(|n| format!("0x{n:X}"))
    }

    /// `0b11111111`, for a whole number from 0 to 2^64 - 1.
    pub fn binary(&self) -> Option<String> {
        self.unsigned().map(|n| format!("0b{n:b}"))
    }

    /// `0o377`, for a whole number from 0 to 2^64 - 1.
    pub fn octal(&self) -> Option<String> {
        self.unsigned().map(|n| format!("0o{n:o}"))
    }

    /// The number as the language writes it: `1,234,567.89`, `1.234.567,89`, `1 234 567,89`. A
    /// hex, binary or octal number is shown in decimal here.
    pub fn grouped(&self, sep: Separators) -> String {
        let (sign, rest) = match self.plain.strip_prefix('-') {
            Some(r) => ("-", r),
            None => ("", self.plain.as_str()),
        };
        let (int, frac) = match rest.split_once('.') {
            Some((i, f)) => (i, Some(f)),
            None => (rest, None),
        };
        let mut out = String::from(sign);
        for (i, c) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                out.push(sep.group);
            }
            out.push(c);
        }
        if let Some(f) = frac {
            out.push(sep.decimal);
            out.push_str(f);
        }
        out
    }
}

#[cfg(test)]
mod tests;
