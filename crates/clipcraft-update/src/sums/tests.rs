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
