/// Secrets already in the Keychain / Credential Manager / Secret Service are looked up by
/// these names (on Windows the target is "secret-<id>.ClipCraft"). Never touches the store.
#[test]
fn secure_store_names_stay_the_same() {
    assert_eq!(super::SERVICE, "ClipCraft");
    assert_eq!(super::account(42), "secret-42");
    assert_eq!(super::account(u64::MAX), "secret-18446744073709551615");
}

const KEY: super::FpKey = [0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210];

/// The fingerprint schemes are fixed (#127). These values were computed outside Rust
/// (Python: `hmac` with `hashlib.sha256`, and a SipHash-1-3 written from the paper and checked
/// against its test vector), so a change of algorithm or of the bytes fed to it fails here.
#[test]
fn fingerprints_are_pinned() {
    assert_eq!(
        super::fingerprint(&KEY, "correct horse"),
        "v2:e1a21ebb3a9f2f8f653bf27fde6796fd"
    );
    assert_eq!(
        super::fingerprint(&KEY, " correct horse\n"),
        super::fingerprint(&KEY, "correct horse"),
        "whitespace around the value is ignored"
    );
    assert_ne!(
        super::fingerprint(&[KEY[0], KEY[1] ^ 1], "correct horse"),
        super::fingerprint(&KEY, "correct horse"),
        "another key, another fingerprint"
    );
    assert_eq!(
        super::legacy_fingerprint(&KEY, "correct horse"),
        12_294_673_658_374_257_908
    );
    assert_eq!(
        super::legacy_fingerprint(&KEY, "router-pass"),
        893_591_495_573_735_227
    );
}

/// `legacy_fingerprint` gives what 0.6.0 saved: its code, copied here as it was, run on
/// `DefaultHasher`. If a later Rust changes `DefaultHasher`, this test (only) may fail;
/// the pinned values above are what matters then.
#[test]
fn legacy_fingerprint_is_what_0_6_0_saved() {
    fn fingerprint_0_6_0(key: &super::FpKey, text: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut h);
        "clipcraft-secret-fp".hash(&mut h);
        text.trim().hash(&mut h);
        h.finish()
    }
    for key in [KEY, [0, 0], [u64::MAX, 1]] {
        for text in ["", "correct horse", "  pädd wörd ✓ \t", &"y".repeat(300)] {
            assert_eq!(
                super::legacy_fingerprint(&key, text),
                fingerprint_0_6_0(&key, text),
                "{key:?} {text:?}"
            );
        }
    }
}

/// A secret saved by 0.6.0 matches by its old fingerprint until the new one is stored;
/// after that only the new one counts.
#[test]
fn a_0_6_0_fingerprint_matches_until_upgraded() {
    let mut m: super::SecretMeta = serde_json::from_str(
        r#"{"id": 40, "name": "Wi-Fi", "created": 1, "fp": 12294673658374257908}"#,
    )
    .unwrap();
    let mac = super::fingerprint(&KEY, "correct horse");
    assert_eq!(
        m.matches(&KEY, &mac, "correct horse"),
        Some(super::FpMatch::Legacy)
    );
    let other = super::fingerprint(&KEY, "wrong");
    assert_eq!(m.matches(&KEY, &other, "wrong"), None);
    m.set_fingerprint(mac.clone());
    assert_eq!(
        m.matches(&KEY, &mac, "correct horse"),
        Some(super::FpMatch::Current)
    );
    assert_eq!(m.fp, None);
    let json = serde_json::to_value(&m).unwrap();
    assert_eq!(json["fp_mac"], serde_json::json!(mac));
    assert!(json.get("fp").is_none(), "{json}");
}

#[test]
fn fingerprint_key_is_kept_locally_and_reused() {
    let dir = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/target/test-tmp/fp-key"
    ));
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("fingerprint.key"), "not a key");
    let (k1, new1) = super::local_fingerprint_key(Some(&dir));
    let (k2, new2) = super::local_fingerprint_key(Some(&dir));
    assert_eq!(new1, super::KeyOrigin::New);
    assert_eq!(new2, super::KeyOrigin::Saved);
    assert_eq!(k1, k2);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("fingerprint.key"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}

/// #128: a key file that can't be written is said (`Unsaved`), and written by a later
/// try; a later try never writes over a key that is there by then.
#[cfg(unix)]
#[test]
fn a_key_that_cant_be_written_is_written_later_but_never_over_another() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("fp-key-read-only-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if !crate::store::tests::make_read_only(&dir) {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let (key, origin) = super::local_fingerprint_key(Some(&dir));
    assert!(
        matches!(&origin, super::KeyOrigin::Unsaved(why) if !why.is_empty()),
        "{origin:?}"
    );
    assert!(
        super::save_fingerprint_key(&dir, &key).is_err(),
        "still read-only"
    );
    crate::store::tests::make_writable(&dir);
    assert!(super::save_fingerprint_key(&dir, &key).unwrap(), "written");
    assert_eq!(
        super::local_fingerprint_key(Some(&dir)),
        (key, super::KeyOrigin::Saved)
    );
    assert!(!dir.join("fingerprint.key.tmp").exists());
    let other = [1, 2];
    assert!(
        !super::save_fingerprint_key(&dir, &other).unwrap(),
        "another key is there: left alone"
    );
    assert_eq!(super::local_fingerprint_key(Some(&dir)).0, key);
    let _ = std::fs::remove_dir_all(&dir);
}

/// PR #142 review follow-up: a file that already holds exactly this key counts as written
/// (an earlier save wrote it), and is left as it is. Another key, or a file that can't be
/// read, is still never written over and doesn't count (#134, #141).
#[test]
fn a_key_file_that_already_holds_this_key_counts_as_written() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("fp-key-already-there-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fingerprint.key");
    let key = [0x1234, 0xabcd];
    assert!(super::save_fingerprint_key(&dir, &key).unwrap(), "written");
    let written = std::fs::read(&path).unwrap();
    assert!(
        super::save_fingerprint_key(&dir, &key).unwrap(),
        "the file holds this key: on disk"
    );
    assert_eq!(std::fs::read(&path).unwrap(), written);
    assert!(
        !super::save_fingerprint_key(&dir, &[1, 2]).unwrap(),
        "another key is there: left alone"
    );
    assert_eq!(std::fs::read(&path).unwrap(), written);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Skipped where the file reads anyway (running as root).
        if std::fs::read(&path).is_err() {
            assert!(
                !super::save_fingerprint_key(&dir, &key).unwrap(),
                "can't be read: left alone, even if it may hold this key"
            );
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), written);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A new key file is private from the moment it is made, not only once it is written.
#[test]
fn a_new_key_file_is_private_and_reads_back() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("fp-key-new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("private.txt");
    super::write_private(&path, b"0123456789abcdef-fedcba9876543210").unwrap();
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"0123456789abcdef-fedcba9876543210"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    // Shorter content replaces the old one entirely.
    super::write_private(&path, b"x").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"x");
    let (k, new) = super::local_fingerprint_key(Some(&dir));
    assert_eq!(new, super::KeyOrigin::New);
    assert_eq!(
        super::local_fingerprint_key(Some(&dir)),
        (k, super::KeyOrigin::Saved)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
