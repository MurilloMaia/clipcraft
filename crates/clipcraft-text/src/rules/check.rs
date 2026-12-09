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
    /// No check digits: only the boundary rule (the broad entries: email, plate, CEP).
    Boundaries,
    /// Brazil, PIS/PASEP/NIT: eleven digits, the last by mod 11.
    Pis,
    /// Brazil, CNH: eleven digits, two check digits (the widely documented form).
    Cnh,
    /// Brazil, título de eleitor: twelve digits, a state code 01 to 28, two check digits.
    TituloEleitor,
    /// Brazil, Renavam: eleven digits, the last by mod 11.
    Renavam,
    /// Brazil, Cartão SUS (CNS): fifteen digits, by the first digit (1 or 2, 7 to 9).
    Cns,
    /// Brazil, PIX "copia e cola": an EMV payload from `000201` to `6304` and its CRC16.
    Pix,
    /// Brazil, the typeable line of a boleto (47 digits) or utility bill (48), field by field.
    Boleto,
    /// United States Social Security number: the area, group and serial rules.
    Ssn,
    /// United Kingdom National Insurance number: the prefix rules and a suffix A to D.
    UkNi,
    /// Portugal NIF: nine digits, an allowed first digit, mod 11.
    Nif,
    /// Spain DNI or NIE: the check letter.
    DniNie,
    /// Germany Steuer-ID: ISO 7064 mod 11,10 and the digit-repeat rule.
    SteuerId,
    /// France NIR: the key is 97 minus the number mod 97 (Corsica 2A and 2B).
    Nir,
    /// Mexico CURP: the structure and the check digit.
    Curp,
    /// Mexico RFC: the structure and the check character of the homoclave.
    Rfc,
    /// Argentina CUIT/CUIL: a known prefix and mod 11.
    Cuit,
    /// Chile RUT: mod 11 with K.
    Rut,
    /// Canada SIN: nine digits that pass Luhn.
    Sin,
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
            Check::Pix => pix_end(found).map(|n| start + n)?,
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
            Check::Boundaries => true,
            Check::Pis => pis(found),
            Check::Cnh => cnh(found),
            Check::TituloEleitor => titulo_eleitor(found),
            Check::Renavam => renavam(found),
            Check::Cns => cns(found),
            // Already proved by `pix_end`, which is what ends the match.
            Check::Pix => true,
            Check::Boleto => boleto(found),
            Check::Ssn => ssn(found),
            Check::UkNi => uk_ni(found),
            Check::Nif => nif(found),
            Check::DniNie => dni_nie(found),
            Check::SteuerId => steuer_id(found),
            Check::Nir => nir(found),
            Check::Curp => curp(found),
            Check::Rfc => rfc(found),
            Check::Cuit => cuit(found),
            Check::Rut => rut(found),
            Check::Sin => sin(found),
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
    (13..=19).contains(&d.len()) && !all_same(&d) && luhn(&d)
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

// ---------------------------------------------------------------- Brazil

/// A weighted sum of `d` with `weights` (the shorter of the two decides).
fn weighted(d: &[u32], weights: &[u32]) -> u32 {
    d.iter().zip(weights).map(|(a, b)| a * b).sum()
}

fn pis(s: &str) -> bool {
    let d = digits(s);
    d.len() == 11 && !all_same(&d) && d[10] == mod11(&d[..10], &[3, 2, 9, 8, 7, 6, 5, 4, 3, 2])
}

/// The CNH as it is documented most widely: the first check digit weighs the first nine digits
/// 9 down to 1 (a rest of 10 gives 0 and takes 2 off the second), the second weighs them 1 up to 9.
fn cnh(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 11 || all_same(&d) {
        return false;
    }
    let first_sum: u32 = d[..9].iter().zip((1..=9).rev()).map(|(a, w)| a * w).sum();
    let (first, taken) = match first_sum % 11 {
        10 => (0, 2),
        r => (r, 0),
    };
    let second_sum: u32 = d[..9].iter().zip(1..=9).map(|(a, w)| a * w).sum();
    let x = second_sum % 11;
    let second = if x >= taken {
        x - taken
    } else {
        x + 11 - taken
    };
    let second = if second >= 10 { 0 } else { second };
    d[9] == first && d[10] == second
}

/// Twelve digits: eight of number, the state (01 to 28), two check digits. For São Paulo and
/// Minas Gerais a rest of 0 gives 1 (the rule as the TSE's table is usually written).
fn titulo_eleitor(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 12 || all_same(&d) {
        return false;
    }
    let uf = d[8] * 10 + d[9];
    if !(1..=28).contains(&uf) {
        return false;
    }
    let fix = |rest: u32| match rest {
        10 => 0,
        0 if uf <= 2 => 1,
        r => r,
    };
    let first = fix(d[..8].iter().zip(2..).map(|(a, w)| a * w).sum::<u32>() % 11);
    let second = fix((d[8] * 7 + d[9] * 8 + first * 9) % 11);
    d[10] == first && d[11] == second
}

fn renavam(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 11 || all_same(&d) {
        return false;
    }
    let rest = weighted(&d[..10], &[3, 2, 9, 8, 7, 6, 5, 4, 3, 2]) * 10 % 11;
    d[10] == if rest == 10 { 0 } else { rest }
}

fn cns(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 15 || all_same(&d) {
        return false;
    }
    let weights: Vec<u32> = (1..=15).rev().collect();
    match d[0] {
        // Provisional numbers: the weighted sum of all fifteen is a multiple of 11.
        7..=9 => weighted(&d, &weights).is_multiple_of(11),
        // Definitive: derived from the PIS in the first eleven digits.
        1 | 2 => {
            let sum = weighted(&d[..11], &weights);
            let dv = |sum: u32| match 11 - sum % 11 {
                11 => 0,
                r => r,
            };
            let (tail, dv) = if dv(sum) == 10 {
                ([0, 0, 1], dv(sum + 2))
            } else {
                ([0, 0, 0], dv(sum))
            };
            d[11..14] == tail && d[14] == dv
        }
        _ => false,
    }
}

/// CRC-16/CCITT-FALSE (polynomial 0x1021, start 0xFFFF), what the PIX payload carries.
fn crc16(bytes: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &b in bytes {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Where a PIX payload that starts `found` ends, in bytes: after the first `6304` and four
/// hexadecimal digits that are the CRC16 of everything before them. The pattern is greedy, so
/// the true end may be before the end of `found`.
fn pix_end(found: &str) -> Option<usize> {
    let bytes = found.as_bytes();
    let mut from = 0;
    while let Some(i) = found.get(from..).and_then(|rest| rest.find("6304")) {
        let at = from + i;
        let end = at + 8;
        if let Some(hex) = found.get(at + 4..end)
            && let Ok(want) = u16::from_str_radix(hex, 16)
            && hex.bytes().all(|b| b.is_ascii_hexdigit())
            && crc16(&bytes[..at + 4]) == want
        {
            return Some(end);
        }
        from = at + 1;
    }
    None
}

/// The check digit of a boleto field in mod 10: weights 2, 1, 2… from the right, the digits of
/// each product added.
fn mod10(d: &[u32]) -> u32 {
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &n)| {
            let p = n * if i % 2 == 0 { 2 } else { 1 };
            p / 10 + p % 10
        })
        .sum();
    (10 - sum % 10) % 10
}

/// Weights 2 to 9 from the right, repeating, summed.
fn mod11_sum(d: &[u32]) -> u32 {
    d.iter()
        .rev()
        .zip((2..=9).cycle())
        .map(|(a, w)| a * w)
        .sum()
}

fn boleto(s: &str) -> bool {
    let d = digits(s);
    if all_same(&d) {
        return false;
    }
    match d.len() {
        47 => {
            let field = |from: usize, to: usize| mod10(&d[from..to]) == d[to];
            if !(field(0, 9) && field(10, 20) && field(21, 31)) {
                return false;
            }
            // The bar code: bank and currency, the general digit's place, the due factor and
            // value, then the free field spread over the three fields.
            let mut code: Vec<u32> = d[..4].to_vec();
            code.extend(&d[33..47]);
            code.extend(&d[4..9]);
            code.extend(&d[10..20]);
            code.extend(&d[21..31]);
            let dv = match 11 - mod11_sum(&code) % 11 {
                0 | 10 | 11 => 1,
                r => r,
            };
            d[32] == dv
        }
        48 => {
            if d[0] != 8 {
                return false;
            }
            d.chunks(12).all(|block| {
                let (body, dv) = block.split_at(11);
                let want = match d[2] {
                    6 | 7 => mod10(body),
                    8 | 9 => match mod11_sum(body) % 11 {
                        0 | 1 => 0,
                        r => 11 - r,
                    },
                    _ => return false,
                };
                dv[0] == want
            })
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- the others

fn ssn(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 9 || all_same(&d) {
        return false;
    }
    let area = d[0] * 100 + d[1] * 10 + d[2];
    let group = d[3] * 10 + d[4];
    let serial = d[5] * 1000 + d[6] * 100 + d[7] * 10 + d[8];
    area != 0 && area != 666 && area < 900 && group != 0 && serial != 0
}

fn uk_ni(s: &str) -> bool {
    let c: Vec<char> = s.chars().filter(|c| *c != ' ').collect();
    if c.len() != 9 || !c[2..8].iter().all(char::is_ascii_digit) || !matches!(c[8], 'A'..='D') {
        return false;
    }
    let prefix: String = c[..2].iter().collect();
    !"DFIQUV".contains(c[0])
        && !"DFIOQUV".contains(c[1])
        && !["BG", "GB", "NK", "KN", "TN", "NT", "ZZ"].contains(&prefix.as_str())
}

fn nif(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 9 || all_same(&d) {
        return false;
    }
    let two = d[0] * 10 + d[1];
    let kind = matches!(d[0], 1 | 2 | 3 | 5 | 6 | 8)
        || matches!(two, 45 | 70..=72 | 74 | 75 | 77..=79 | 90 | 91 | 98 | 99);
    let rest = weighted(&d[..8], &[9, 8, 7, 6, 5, 4, 3, 2]) % 11;
    let check = if rest < 2 { 0 } else { 11 - rest };
    kind && d[8] == check
}

fn dni_nie(s: &str) -> bool {
    const LETTERS: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";
    let c: Vec<char> = s
        .chars()
        .filter(|c| !matches!(c, '.' | '-' | ' '))
        .collect();
    let Some((&letter, body)) = c.split_last() else {
        return false;
    };
    // A NIE starts with X, Y or Z (0, 1, 2 in the sum); a DNI is eight digits.
    let (prefix, number) = match body.split_first() {
        Some((&p @ ('X' | 'Y' | 'Z'), rest)) => (Some(p), rest),
        _ => (None, body),
    };
    let d: Vec<u32> = number.iter().filter_map(|c| c.to_digit(10)).collect();
    if d.len() != number.len() || d.len() != if prefix.is_some() { 7 } else { 8 } || all_same(&d) {
        return false;
    }
    let lead = match prefix {
        Some('Y') => 1,
        Some('Z') => 2,
        _ => 0,
    };
    let n = d.iter().fold(lead, |n, d| n * 10 + *d as usize);
    letter == char::from(LETTERS[n % 23])
}

fn steuer_id(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 11 || d[0] == 0 {
        return false;
    }
    let mut count = [0usize; 10];
    for &x in &d[..10] {
        count[x as usize] += 1;
    }
    // Exactly one digit appears twice or three times, every other at most once; three of
    // them never stand side by side.
    let repeated: Vec<usize> = (0..10).filter(|&x| count[x] > 1).collect();
    if repeated.len() != 1 || count[repeated[0]] > 3 {
        return false;
    }
    if d[..10].windows(3).any(|w| w[0] == w[1] && w[1] == w[2]) {
        return false;
    }
    let mut product = 10;
    for &x in &d[..10] {
        let mut sum = (x + product) % 10;
        if sum == 0 {
            sum = 10;
        }
        product = sum * 2 % 11;
    }
    let check = match 11 - product {
        10 => 0,
        r => r,
    };
    d[10] == check
}

fn nir(s: &str) -> bool {
    let c: Vec<char> = s.chars().filter(|c| *c != ' ').collect();
    if c.len() != 15 || !matches!(c[0], '1' | '2' | '3' | '4' | '7' | '8') {
        return false;
    }
    let month = match (c[3].to_digit(10), c[4].to_digit(10)) {
        (Some(a), Some(b)) => a * 10 + b,
        _ => return false,
    };
    if !(1..=12).contains(&month) && month < 20 {
        return false;
    }
    // Corsica: 2A and 2B stand for 19 and 18 in the sum.
    let corsica = c[5] == '2' && matches!(c[6], 'A' | 'B');
    let mut number = String::new();
    for (i, ch) in c[..13].iter().enumerate() {
        match i {
            5 if corsica => number.push_str(if c[6] == 'A' { "19" } else { "18" }),
            6 if corsica => {}
            _ if ch.is_ascii_digit() => number.push(*ch),
            _ => return false,
        }
    }
    let (Ok(n), Ok(key)) = (
        number.parse::<u64>(),
        c[13..].iter().collect::<String>().parse::<u64>(),
    ) else {
        return false;
    };
    key != 0 && key == 97 - n % 97
}

fn plausible_date(month_day: &[char]) -> bool {
    let num = |a: char, b: char| Some(a.to_digit(10)? * 10 + b.to_digit(10)?);
    matches!(
        (
            num(month_day[0], month_day[1]),
            num(month_day[2], month_day[3])
        ),
        (Some(1..=12), Some(1..=31))
    )
}

fn curp(s: &str) -> bool {
    const CHARS: &str = "0123456789ABCDEFGHIJKLMNÑOPQRSTUVWXYZ";
    let c: Vec<char> = s.chars().collect();
    if c.len() != 18 || !c[4..10].iter().all(char::is_ascii_digit) || !plausible_date(&c[6..10]) {
        return false;
    }
    if !matches!(c[10], 'H' | 'M' | 'X') || !c[17].is_ascii_digit() {
        return false;
    }
    let mut sum = 0usize;
    for (i, ch) in c[..17].iter().enumerate() {
        let Some(v) = CHARS.chars().position(|x| x == *ch) else {
            return false;
        };
        sum += v * (18 - i);
    }
    c[17].to_digit(10) == Some(((10 - sum % 10) % 10) as u32)
}

fn rfc(s: &str) -> bool {
    const CHARS: &str = "0123456789ABCDEFGHIJKLMN&OPQRSTUVWXYZ Ñ";
    let c: Vec<char> = s.chars().collect();
    let letters = match c.len() {
        12 => 3,
        13 => 4,
        _ => return false,
    };
    if !c[letters..letters + 6].iter().all(char::is_ascii_digit)
        || !plausible_date(&c[letters + 2..letters + 6])
        || !c[letters + 6..].iter().all(|x| x.is_ascii_alphanumeric())
    {
        return false;
    }
    // A company's twelve characters are padded with a space in front.
    let padded: Vec<char> = if letters == 3 {
        std::iter::once(' ')
            .chain(c[..11].iter().copied())
            .collect()
    } else {
        c[..12].to_vec()
    };
    let mut sum = 0usize;
    for (i, ch) in padded.iter().enumerate() {
        let Some(v) = CHARS.chars().position(|x| x == *ch) else {
            return false;
        };
        sum += v * (13 - i);
    }
    let check = match 11 - sum % 11 {
        11 => '0',
        10 => 'A',
        r => char::from_digit(r as u32, 10).unwrap_or('?'),
    };
    c[c.len() - 1] == check
}

fn cuit(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 11 || !matches!(d[0] * 10 + d[1], 20 | 23 | 24 | 27 | 30 | 33 | 34) {
        return false;
    }
    let sum = weighted(&d[..10], &[5, 4, 3, 2, 7, 6, 5, 4, 3, 2]);
    match 11 - sum % 11 {
        // 10 has no digit: such a number does not exist.
        10 => false,
        11 => d[10] == 0,
        r => d[10] == r,
    }
}

fn rut(s: &str) -> bool {
    let c: Vec<char> = s.chars().filter(|c| *c != '.').collect();
    let n = c.len();
    if n < 9 || c[n - 2] != '-' {
        return false;
    }
    let body: Vec<u32> = c[..n - 2].iter().filter_map(|c| c.to_digit(10)).collect();
    if body.len() != n - 2 || !(7..=8).contains(&body.len()) || all_same(&body) {
        return false;
    }
    let sum: u32 = body
        .iter()
        .rev()
        .zip((2..=7).cycle())
        .map(|(a, w)| a * w)
        .sum();
    let check = match 11 - sum % 11 {
        11 => '0',
        10 => 'K',
        r => char::from_digit(r, 10).unwrap_or('?'),
    };
    c[n - 1].to_ascii_uppercase() == check
}

fn sin(s: &str) -> bool {
    let d = digits(s);
    d.len() == 9 && !matches!(d[0], 0 | 8) && !all_same(&d) && luhn(&d)
}

/// The Luhn check over a run of digits.
fn luhn(d: &[u32]) -> bool {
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
