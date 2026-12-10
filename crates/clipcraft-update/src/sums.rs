//! Reading a release's `SHA256SUMS.txt`.

use std::collections::HashMap;

/// Why the checksum file can't be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SumsError {
    /// Two different checksums for the same file.
    Conflict(String),
}

/// Read a `sha256sum` file: `<64 hex>  <name>` (or `<hex> *<name>`, binary mode), and the BSD
/// form `SHA256 (<name>) = <hex>`. A folder in front of the name (`dist/…`, `./…`) is dropped.
/// Lines that are neither are skipped.
pub fn parse_sums(text: &str) -> Result<HashMap<String, [u8; 32]>, SumsError> {
    let mut out: HashMap<String, [u8; 32]> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parsed = if let Some(rest) = line.strip_prefix("SHA256 (") {
            rest.split_once(") = ").map(|(n, h)| (n, h.trim()))
        } else {
            line.split_once(char::is_whitespace)
                .map(|(h, n)| (n.trim_start().trim_start_matches('*'), h))
        };
        let Some((name, hex)) = parsed else {
            continue;
        };
        let Some(sum) = parse_hex(hex) else {
            continue;
        };
        let name = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
        if name.is_empty() {
            continue;
        }
        match out.get(name) {
            Some(old) if *old != sum => return Err(SumsError::Conflict(name.to_string())),
            _ => {
                out.insert(name.to_string(), sum);
            }
        }
    }
    Ok(out)
}

/// 64 hex digits (any case) → 32 bytes.
fn parse_hex(hex: &str) -> Option<[u8; 32]> {
    let b = hex.as_bytes();
    // Hex digits only (`from_str_radix` alone would also take a "+").
    if b.len() != 64 || !b.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in b.chunks(2).enumerate() {
        let s = std::str::from_utf8(pair).ok()?;
        out[i] = u8::from_str_radix(s, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
fn to_hex(sum: &[u8; 32]) -> String {
    sum.iter().map(|b| format!("{b:02x}")).collect()
}

/// The published checksum of `name` (exact name, or the same name in another case).
pub fn expected_sum(sums: &HashMap<String, [u8; 32]>, name: &str) -> Option<[u8; 32]> {
    if let Some(sum) = sums.get(name) {
        return Some(*sum);
    }
    // Another case: only when every such entry agrees (never a guess between two).
    let mut found = sums
        .iter()
        .filter(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, s)| *s);
    let first = found.next()?;
    found.all(|s| s == first).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUM_A: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    #[test]
    fn reads_checksum_files() {
        let text = format!(
            "# made by release.yml\n{SUM_A}  ClipCraft_0.8.0_universal.dmg\n{}  *ClipCraft_0.8.0_x64-setup.exe\nSHA256 (dist/clipcraft_0.8.0_amd64.deb) = {}\n\nnot a line\n{SUM_A}\n",
            SUM_A.to_uppercase(),
            SUM_A
        );
        let sums = parse_sums(&text).unwrap();
        let a = parse_hex(SUM_A).unwrap();
        assert_eq!(sums.len(), 3, "{sums:?}");
        assert_eq!(
            expected_sum(&sums, "ClipCraft_0.8.0_universal.dmg"),
            Some(a)
        );
        assert_eq!(
            expected_sum(&sums, "ClipCraft_0.8.0_x64-setup.exe"),
            Some(a),
            "binary mode, upper case"
        );
        assert_eq!(
            expected_sum(&sums, "clipcraft_0.8.0_amd64.deb"),
            Some(a),
            "BSD form, folder dropped"
        );
        assert_eq!(
            expected_sum(&sums, "CLIPCRAFT_0.8.0_AMD64.DEB"),
            Some(a),
            "any case"
        );
        assert_eq!(
            expected_sum(&sums, "ClipCraft_0.8.0_x86_64.AppImage"),
            None,
            "missing entry"
        );
        assert_eq!(to_hex(&a), SUM_A);
        // Two entries that differ only in case and disagree: no guess between them.
        let other = SUM_A.replace('9', "8");
        let sums = parse_sums(&format!("{SUM_A}  A.dmg\n{other}  a.DMG\n")).unwrap();
        assert_eq!(expected_sum(&sums, "a.dmg"), None, "ambiguous");
        assert_eq!(expected_sum(&sums, "A.dmg"), Some(a), "the exact name wins");
        assert!(
            parse_sums(&format!("+{}  a.dmg\n", &SUM_A[1..]))
                .unwrap()
                .is_empty(),
            "a sign is not a hex digit"
        );
        // Short, long or non-hex sums are skipped.
        let sums = parse_sums(&format!(
            "{}  a.dmg\n{SUM_A}0  b.dmg\n{}  c.dmg\n",
            &SUM_A[..63],
            SUM_A.replace('9', "g")
        ))
        .unwrap();
        assert!(sums.is_empty(), "{sums:?}");
        // The same file twice with different sums: refused.
        let other = SUM_A.replace('9', "8");
        assert_eq!(
            parse_sums(&format!("{SUM_A}  a.dmg\n{other}  dist/a.dmg\n")),
            Err(SumsError::Conflict("a.dmg".into()))
        );
        assert!(
            parse_sums(&format!("{SUM_A}  a.dmg\n{SUM_A}  ./a.dmg\n")).is_ok(),
            "same sum twice is fine"
        );
    }
}
