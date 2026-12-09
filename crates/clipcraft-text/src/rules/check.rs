//! What is run on each match of a catalogue rule's regular expression: the boundaries (no letter
//! or digit right before or after, which the regex crate cannot say because it has no lookaround)
//! and the checksum that tells a real number from a lookalike.

/// The code a catalogue rule runs on a match of its pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// A Brazilian taxpayer number: eleven digits, both check digits right, not all one digit.
    Cpf,
    /// A Brazilian company number, digits or letters (the alphanumeric CNPJ of July 2026).
    Cnpj,
    /// An IBAN: a known country, its length, and mod 97 = 1.
    Iban,
    /// A card number: 13 to 19 digits that pass the Luhn check.
    Card,
    /// A phone number written in one of the accepted forms, with a plausible length.
    Phone,
}

impl Check {
    /// Does the match `text[start..end]` hold? On success, where the number really ends: that is
    /// `end`, except for an IBAN, whose pattern may have taken the start of the next word.
    #[must_use]
    pub fn verify(self, text: &str, start: usize, end: usize) -> Option<usize> {
        let found = text.get(start..end)?;
        if !clear_before(text, start) {
            return None;
        }
        let end = match self {
            Check::Iban => iban_end(found).map(|n| start + n)?,
            _ => end,
        };
        if !clear_after(text, end) {
            return None;
        }
        let found = &text[start..end];
        let ok = match self {
            Check::Cpf => cpf(found),
            Check::Cnpj => cnpj(found),
            Check::Iban => iban(found),
            Check::Card => card(found),
            Check::Phone => phone(found),
        };
        ok.then_some(end)
    }
}

/// No letter or digit right before `at`.
fn clear_before(text: &str, at: usize) -> bool {
    !text[..at]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
}

/// No letter or digit right at `at`.
fn clear_after(text: &str, at: usize) -> bool {
    !text[at..].chars().next().is_some_and(char::is_alphanumeric)
}

fn digits(s: &str) -> Vec<u32> {
    s.chars().filter_map(|c| c.to_digit(10)).collect()
}

fn all_same(d: &[u32]) -> bool {
    d.windows(2).all(|w| w[0] == w[1])
}

/// The check digit of `d` with `weights`, in the mod-11 form both Brazilian numbers use.
fn mod11(d: &[u32], weights: &[u32]) -> u32 {
    let sum: u32 = d.iter().zip(weights).map(|(a, b)| a * b).sum();
    let rest = sum % 11;
    if rest < 2 { 0 } else { 11 - rest }
}

fn cpf(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 11 || all_same(&d) {
        return false;
    }
    let first = mod11(&d[..9], &[10, 9, 8, 7, 6, 5, 4, 3, 2]);
    let second = mod11(&d[..10], &[11, 10, 9, 8, 7, 6, 5, 4, 3, 2]);
    d[9] == first && d[10] == second
}

fn cnpj(s: &str) -> bool {
    // Each character is worth its ASCII code minus 48: a digit is itself, `A` is 17.
    let v: Vec<u32> = s
        .chars()
        .filter(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
        .map(|c| u32::from(c) - 48)
        .collect();
    let plain = s.chars().filter(|c| !matches!(c, '.' | '/' | '-')).count();
    if v.len() != 14 || plain != 14 || all_same(&v) || v[12] > 9 || v[13] > 9 {
        return false;
    }
    let first = mod11(&v[..12], &[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]);
    let second = mod11(&v[..13], &[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]);
    v[12] == first && v[13] == second
}

/// The length of an IBAN by its country (ISO 13616; the countries that publish one).
fn iban_len(country: &str) -> Option<usize> {
    #[rustfmt::skip]
    const LENGTHS: &[(&str, usize)] = &[
        ("AD", 24), ("AE", 23), ("AL", 28), ("AT", 20), ("AZ", 28), ("BA", 20), ("BE", 16),
        ("BG", 22), ("BH", 22), ("BR", 29), ("BY", 28), ("CH", 21), ("CR", 22), ("CY", 28),
        ("CZ", 24), ("DE", 22), ("DK", 18), ("DO", 28), ("EE", 20), ("EG", 29), ("ES", 24),
        ("FI", 18), ("FO", 18), ("FR", 27), ("GB", 22), ("GE", 22), ("GI", 23), ("GL", 18),
        ("GR", 27), ("GT", 28), ("HR", 21), ("HU", 28), ("IE", 22), ("IL", 23), ("IQ", 23),
        ("IS", 26), ("IT", 27), ("JO", 30), ("KW", 30), ("KZ", 20), ("LB", 28), ("LC", 32),
        ("LI", 21), ("LT", 20), ("LU", 20), ("LV", 21), ("MC", 27), ("MD", 24), ("ME", 22),
        ("MK", 19), ("MR", 27), ("MT", 31), ("MU", 30), ("NL", 18), ("NO", 15), ("PK", 24),
        ("PL", 28), ("PS", 29), ("PT", 25), ("QA", 29), ("RO", 24), ("RS", 22), ("SA", 24),
        ("SC", 31), ("SE", 24), ("SI", 19), ("SK", 24), ("SM", 27), ("ST", 25), ("SV", 28),
        ("TL", 23), ("TN", 24), ("TR", 26), ("UA", 29), ("VA", 22), ("VG", 24), ("XK", 20),
    ];
    LENGTHS.iter().find(|(c, _)| *c == country).map(|(_, n)| *n)
}

/// Where an IBAN that starts `found` ends, in bytes: after as many letters and digits (single
/// spaces between them are skipped) as its country's length says. None for an unknown country.
fn iban_end(found: &str) -> Option<usize> {
    let want = iban_len(found.get(..2)?)?;
    let mut taken = 0;
    for (i, c) in found.char_indices() {
        if c == ' ' {
            continue;
        }
        if !c.is_ascii_alphanumeric() {
            return None;
        }
        taken += 1;
        if taken == want {
            return Some(i + 1);
        }
    }
    None
}

fn iban(found: &str) -> bool {
    let compact: String = found.chars().filter(|c| *c != ' ').collect();
    let Some(country) = compact.get(..2) else {
        return false;
    };
    if iban_len(country) != Some(compact.len()) || !compact.is_ascii() {
        return false;
    }
    // Move the first four to the end, read the letters as 10..=35, and the number mod 97 is 1.
    let moved = compact[4..].chars().chain(compact[..4].chars());
    let mut rest = 0u32;
    for c in moved {
        let Some(v) = c.to_digit(36) else {
            return false;
        };
        rest = if v >= 10 {
            (rest * 100 + v) % 97
        } else {
            (rest * 10 + v) % 97
        };
    }
    rest == 1
}

fn card(found: &str) -> bool {
    let d = digits(found);
    if !(13..=19).contains(&d.len()) || all_same(&d) {
        return false;
    }
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &n)| {
            if i % 2 == 1 {
                let x = n * 2;
                if x > 9 { x - 9 } else { x }
            } else {
                n
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn phone(found: &str) -> bool {
    let n = digits(found).len();
    if found.starts_with('+') {
        // E.164 allows 15 digits at most; fewer than 10 is a local number or something else.
        (10..=15).contains(&n)
    } else {
        // `(11) 91234-5678`: the area code and 8 or 9 digits.
        (10..=11).contains(&n)
    }
}
