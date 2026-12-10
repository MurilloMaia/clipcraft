//! The minisign signature of a release's checksum file, and the keys it must be made with.

/// The minisign public keys a release's checksum file must be signed with (either one). See
/// docs/user/updates.md for how they are kept and rotated.
pub const SIGNING_KEYS: &[&str] = &[
    // Primary, key id 794848951FA622E5: signs every release, from the `release` environment of
    // `.github/workflows/release.yml`.
    "RWTlIqYflUhIeXJzIueNuqtzL1Odg7dBr8bUr2tOoUQVoRlCfxebAilg",
    // Backup, key id 4A655DD8107DC728: kept offline, never on GitHub. Signs only if the primary
    // is lost or must be replaced.
    "RWQox30Q2F1lSkzWNQfbSnnGWaqg94y7F84rs9FcUaS9A/yeAxxniHTE",
];

/// Why the checksum file's signature is not accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigError {
    /// Not a minisign signature (or not the pre-hashed kind `minisign -S` makes).
    Unreadable,
    /// Made with a key that isn't one of the keys built in.
    UnknownKey,
    /// Made with a known key's id, but it doesn't match the file (changed after signing).
    Invalid,
    /// The trusted comment doesn't name this checksum file.
    WrongFile,
    /// The trusted comment doesn't name this version (a signature of another release).
    WrongVersion,
}

/// Is `sig` (a `.minisig` file) a valid signature of the checksum file `sums`, published as
/// `file` in the release of `version`, by one of `keys` (minisign public keys, base64)?
///
/// The trusted comment is signed too. The release workflow writes
/// `timestamp:<unix> file:<name> version:<version>` there; both `file:` and `version:` must be
/// there exactly once and match, so a signature can't be moved to another file or release.
pub fn verify_sums(
    sums: &[u8],
    sig: &str,
    keys: &[&str],
    file: &str,
    version: &str,
) -> Result<(), SigError> {
    let sig = minisign_verify::Signature::decode(sig).map_err(|_| SigError::Unreadable)?;
    let mut result = Err(SigError::UnknownKey);
    for key in keys {
        let Ok(key) = minisign_verify::PublicKey::from_base64(key) else {
            continue;
        };
        // Legacy (not pre-hashed) signatures are refused: minisign hasn't made them by default
        // for years, and the release workflow never does.
        match key.verify(sums, &sig, false) {
            Ok(()) => {
                result = Ok(());
                break;
            }
            Err(minisign_verify::Error::UnexpectedKeyId) => {}
            Err(minisign_verify::Error::UnexpectedAlgorithm) => result = Err(SigError::Unreadable),
            Err(_) => result = Err(SigError::Invalid),
        }
    }
    result?;
    trusted_comment_names(sig.trusted_comment(), file, version)
}

/// Does the (verified) trusted comment name `file` and `version`, each exactly once?
fn trusted_comment_names(comment: &str, file: &str, version: &str) -> Result<(), SigError> {
    let mut files = Vec::new();
    let mut versions = Vec::new();
    for word in comment.split_whitespace() {
        if let Some(f) = word.strip_prefix("file:") {
            files.push(f);
        } else if let Some(v) = word.strip_prefix("version:") {
            versions.push(v);
        }
    }
    if files.as_slice() != [file] {
        return Err(SigError::WrongFile);
    }
    let want = crate::release::parse_version(version);
    match versions.as_slice() {
        [v] if want.is_some() && crate::release::parse_version(v) == want => Ok(()),
        _ => Err(SigError::WrongVersion),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    const SUM_A: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    /// Test keys, made for this test run (never the real ones, which are not in the repo).
    static TEST_KEY: LazyLock<minisign::KeyPair> =
        LazyLock::new(|| minisign::KeyPair::generate_unencrypted_keypair().unwrap());
    static OTHER_KEY: LazyLock<minisign::KeyPair> =
        LazyLock::new(|| minisign::KeyPair::generate_unencrypted_keypair().unwrap());

    fn public_key(key: &minisign::KeyPair) -> String {
        key.pk.to_base64()
    }

    /// `data` signed with `key` as `minisign -S -t <trusted>` would.
    fn test_sign(key: &minisign::KeyPair, data: &[u8], trusted: &str) -> String {
        minisign::sign(
            Some(&key.pk),
            &key.sk,
            std::io::Cursor::new(data),
            Some(trusted),
            Some("signature from a test key"),
        )
        .unwrap()
        .into_string()
    }

    /// The trusted comment the release workflow writes.
    fn comment(file: &str, version: &str) -> String {
        format!("timestamp:1764633600 file:{file} version:{version}")
    }

    #[test]
    fn the_built_in_keys_are_the_published_ones() {
        use base64::Engine as _;
        let ids: Vec<String> = SIGNING_KEYS
            .iter()
            .map(|k| {
                assert!(minisign_verify::PublicKey::from_base64(k).is_ok(), "{k}");
                let raw = base64::engine::general_purpose::STANDARD.decode(k).unwrap();
                assert_eq!(&raw[..2], b"Ed", "an Ed25519 key");
                // minisign shows the key id as the little-endian number in its bytes 2..10.
                raw[2..10]
                    .iter()
                    .rev()
                    .map(|b| format!("{b:02X}"))
                    .collect()
            })
            .collect();
        assert_eq!(ids, ["794848951FA622E5", "4A655DD8107DC728"]);
    }

    /// A signature made by the minisign command line (0.12) with the release workflow's exact
    /// commands, by a throwaway key whose private half was deleted right after: the format the
    /// workflow writes is the one the app reads.
    #[test]
    fn reads_what_the_minisign_tool_writes() {
        const PUBLIC: &str = "RWSIKSLHIAkwIY3G8deQXeYQkt8hQXTqc6PFSCvfFxFNacVsM117kYh1";
        const SIG: &str = "untrusted comment: ClipCraft 0.9.0 release signature
RUSIKSLHIAkwIckC4tRx1OBwEVFUTtMtuqkbxbIJyJiZMfCovoDZcrP/9OtfzF6vxmP+hStsI03PXMM27/aKcXWy9+coFq2zHww=
trusted comment: timestamp:1796218883 file:SHA256SUMS.txt version:0.9.0
XAvYnaeW8UUIN233Cgg9GdmnXshb7V0sLxSaIjjGxeWPMCdF2hDZ6fhvvsdnMJ2aURMI3AgDRaD5I8lyESeHBg==
";
        let sums = format!("{}  ClipCraft_0.8.0_universal.dmg\n", "0".repeat(64));
        let check = |sums: &str, version| {
            verify_sums(sums.as_bytes(), SIG, &[PUBLIC], "SHA256SUMS.txt", version)
        };
        assert_eq!(check(&sums, "0.9.0"), Ok(()));
        assert_eq!(
            check(&sums.replace('0', "1"), "0.9.0"),
            Err(SigError::Invalid)
        );
        assert_eq!(check(&sums, "0.8.1"), Err(SigError::WrongVersion));
        assert_eq!(
            verify_sums(
                sums.as_bytes(),
                SIG,
                SIGNING_KEYS,
                "SHA256SUMS.txt",
                "0.9.0"
            ),
            Err(SigError::UnknownKey)
        );
    }

    #[test]
    fn only_signed_checksums_of_this_release_pass() {
        let sums = format!("{SUM_A}  ClipCraft_0.9.0_universal.dmg\n").into_bytes();
        let ours = public_key(&TEST_KEY);
        let backup = public_key(&OTHER_KEY);
        let file = "SHA256SUMS.txt";
        let good = test_sign(&TEST_KEY, &sums, &comment(file, "0.9.0"));
        let check = |data: &[u8], sig: &str, keys: &[&str], version: &str| {
            verify_sums(data, sig, keys, file, version)
        };
        assert_eq!(check(&sums, &good, &[&ours], "0.9.0"), Ok(()));
        // Either built-in key will do (the backup signs only if the primary is gone).
        assert_eq!(check(&sums, &good, &[&backup, &ours], "0.9.0"), Ok(()));
        let by_backup = test_sign(&OTHER_KEY, &sums, &comment(file, "0.9.0"));
        assert_eq!(check(&sums, &by_backup, &[&ours, &backup], "0.9.0"), Ok(()));
        // The version the update check found, however its tag was written.
        assert_eq!(check(&sums, &good, &[&ours], "v0.9.0"), Ok(()));

        // Changed after signing: one byte is enough.
        let mut tampered = sums.clone();
        tampered[0] = b'0';
        assert_eq!(
            check(&tampered, &good, &[&ours], "0.9.0"),
            Err(SigError::Invalid)
        );
        let mut more = sums.clone();
        more.extend_from_slice(format!("{SUM_A}  evil.exe\n").as_bytes());
        assert_eq!(
            check(&more, &good, &[&ours], "0.9.0"),
            Err(SigError::Invalid)
        );
        // Signed, but by a key that isn't built in.
        assert_eq!(
            check(&sums, &by_backup, &[&ours], "0.9.0"),
            Err(SigError::UnknownKey)
        );
        assert_eq!(check(&sums, &good, &[], "0.9.0"), Err(SigError::UnknownKey));
        // A real signature of another release, put into this one.
        assert_eq!(
            check(&sums, &good, &[&ours], "0.9.1"),
            Err(SigError::WrongVersion)
        );
        let old = test_sign(&TEST_KEY, &sums, &comment(file, "0.8.1"));
        assert_eq!(
            check(&sums, &old, &[&ours], "0.9.0"),
            Err(SigError::WrongVersion)
        );
        // A signature of another file (the same bytes under another name).
        let other_file = test_sign(&TEST_KEY, &sums, &comment("notes.txt", "0.9.0"));
        assert_eq!(
            check(&sums, &other_file, &[&ours], "0.9.0"),
            Err(SigError::WrongFile)
        );
        // The trusted comment must say both, once each.
        for (case, trusted) in [
            "timestamp:1764633600".to_string(),
            "file:SHA256SUMS.txt".to_string(),
            format!("{} file:SHA256SUMS.txt", comment(file, "0.9.0")),
            format!("{} version:0.8.0", comment(file, "0.9.0")),
            "file:SHA256SUMS.txt version:".to_string(),
        ]
        .iter()
        .enumerate()
        {
            let sig = test_sign(&TEST_KEY, &sums, trusted);
            assert!(
                check(&sums, &sig, &[&ours], "0.9.0").is_err(),
                "case {case}"
            );
        }
        // The untrusted comment is not part of the signature: changing it changes nothing.
        let relabelled = good.replacen("signature from a test key", "anything", 1);
        assert_eq!(check(&sums, &relabelled, &[&ours], "0.9.0"), Ok(()));
        // The trusted comment is: changing it breaks the signature.
        let edited = good.replacen("version:0.9.0", "version:0.9.1", 1);
        assert_eq!(
            check(&sums, &edited, &[&ours], "0.9.1"),
            Err(SigError::Invalid)
        );
        // Not a signature at all.
        for bad in [
            "",
            "untrusted comment: x\n",
            "hello\nworld\n",
            &good[..good.len() / 2],
        ] {
            assert_eq!(
                check(&sums, bad, &[&ours], "0.9.0"),
                Err(SigError::Unreadable),
                "{bad:?}"
            );
        }
    }
}
