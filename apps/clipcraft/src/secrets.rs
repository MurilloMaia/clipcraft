//! Named secrets. The values live in the operating system's secure store
//! (macOS Keychain, Windows Credential Manager, Linux Secret Service);
//! ClipCraft's own files only keep the names.

use crate::sync::LockExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const SERVICE: &str = "ClipCraft";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SecretMeta {
    pub id: u64,
    pub name: String,
    pub created: u64,
    #[serde(default)]
    pub last_used: u64,
    #[serde(default)]
    pub uses: u32,
    /// Fingerprint of the value in the 0.6.0 scheme ([`legacy_fingerprint`]). Kept only until
    /// the current one ([`Self::fp_mac`]) is known: making that needs the value, which is read
    /// from the vault only when the secret is used, or seen when a plain copy matches this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fp: Option<u64>,
    /// Keyed fingerprint of the value in the current scheme ([`fingerprint`]), so a copy of it
    /// can be recognized in the history: `"v2:"` (the scheme's version) and 32 hex digits. The
    /// key is kept apart, in `fingerprint.key` (readable by its owner only, see
    /// [`local_fingerprint_key`]), so this alone reveals nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fp_mac: Option<String>,
}

impl SecretMeta {
    /// Is `text` this secret's value, as far as its stored fingerprint tells? `mac` is
    /// `fingerprint(key, text)`, made once by the caller for all secrets. Says which scheme
    /// matched, so a match on the 0.6.0 one can be upgraded.
    pub fn matches(&self, key: &FpKey, mac: &str, text: &str) -> Option<FpMatch> {
        if self.fp_mac.as_deref() == Some(mac) {
            Some(FpMatch::Current)
        } else if self.fp_mac.is_none()
            && self.fp.is_some()
            && self.fp == Some(legacy_fingerprint(key, text))
        {
            Some(FpMatch::Legacy)
        } else {
            None
        }
    }

    /// Store the current fingerprint and drop the 0.6.0 one.
    pub fn set_fingerprint(&mut self, mac: String) {
        self.fp_mac = Some(mac);
        self.fp = None;
    }

    /// Has it a fingerprint in either scheme? (Without one it gets one the next time its value
    /// is read.)
    pub fn has_fingerprint(&self) -> bool {
        self.fp_mac.is_some() || self.fp.is_some()
    }

    /// Forget both fingerprints (they were made with a key that is gone).
    pub fn clear_fingerprint(&mut self) {
        self.fp_mac = None;
        self.fp = None;
    }
}

/// Which stored fingerprint recognized a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpMatch {
    /// `fp_mac`, the current scheme.
    Current,
    /// `fp`, the 0.6.0 scheme: store the current one, now that the value is known.
    Legacy,
}

/// The fingerprint key: 128 random bits, saved as two 64-bit hex numbers in `fingerprint.key`
/// (the format 0.6.0 reads too).
pub type FpKey = [u64; 2];

/// The current fingerprint scheme's version, written before its digits.
pub const FP_SCHEME: &str = "v2";

/// Fingerprint of a secret value (whitespace around it is ignored), scheme 2 (#127):
/// HMAC-SHA256 (RFC 2104 over FIPS 180-4) keyed with the 16 bytes of `key` (each half
/// little-endian), over `clipcraft-secret-fp-v2`, a zero byte and the trimmed text. The first
/// 128 bits are kept, as lowercase hex after `"v2:"`. Both algorithms are fixed by their
/// standards, so the value never depends on the Rust release that built the app.
pub fn fingerprint(key: &FpKey, text: &str) -> String {
    use hmac::{KeyInit, Mac};
    // `Hmac::new` takes a key of exactly the block size (64 bytes for SHA-256), so it cannot
    // fail. HMAC pads a shorter key with zero bytes, so padding it here changes nothing (#280).
    let mut k = hmac::digest::Key::<hmac::Hmac<sha2::Sha256>>::default();
    k[..8].copy_from_slice(&key[0].to_le_bytes());
    k[8..16].copy_from_slice(&key[1].to_le_bytes());
    let mut mac = hmac::Hmac::<sha2::Sha256>::new(&k);
    mac.update(b"clipcraft-secret-fp-v2\0");
    mac.update(text.trim().as_bytes());
    let out = mac.finalize().into_bytes();
    let mut s = String::with_capacity(FP_SCHEME.len() + 33);
    s.push_str(FP_SCHEME);
    s.push(':');
    for b in &out[..16] {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// The 0.6.0 fingerprint (scheme 1), kept only to recognize values fingerprinted by 0.6.0 and
/// earlier. Those used `DefaultHasher`, which is SipHash-1-3 with zero keys, fed the key array
/// (its length, 2, then both halves), `clipcraft-secret-fp` and the trimmed text, each string
/// followed by `0xff` as `Hash for str` writes it. That byte stream is spelled out here and
/// hashed with the `siphasher` crate, so the result no longer depends on what `DefaultHasher`
/// does in a later Rust release.
pub fn legacy_fingerprint(key: &FpKey, text: &str) -> u64 {
    use std::hash::Hasher;
    let mut h = siphasher::sip::SipHasher13::new();
    h.write(&2u64.to_le_bytes());
    h.write(&key[0].to_le_bytes());
    h.write(&key[1].to_le_bytes());
    h.write(b"clipcraft-secret-fp");
    h.write(&[0xff]);
    h.write(text.trim().as_bytes());
    h.write(&[0xff]);
    h.finish()
}

/// Where the fingerprint key of this session comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyOrigin {
    /// Read from `fingerprint.key`: the saved fingerprints were made with it.
    Saved,
    /// Made now (there was no usable key file): fingerprints saved before can't be checked.
    New,
    /// For this session only, never saved: `fingerprint.key` is there but couldn't be read
    /// (the system's words here), or there is no random source. The saved fingerprints may
    /// still be right, so they are kept, and none made with this key may be saved.
    SessionOnly(String),
    /// Made now, but `fingerprint.key` couldn't be written (the system's words here). Like
    /// `SessionOnly` until [`save_fingerprint_key`] manages to write it (the store tries again
    /// on each save), so no fingerprint is saved that the next start couldn't check.
    Unsaved(String),
}

/// The key for value fingerprints, kept in ClipCraft's own folder (readable only by you), so
/// starting the app never has to open the Keychain. Returns the key and where it comes from.
pub fn local_fingerprint_key(dir: Option<&std::path::Path>) -> (FpKey, KeyOrigin) {
    let Some(dir) = dir else {
        return (
            random_key().unwrap_or_else(session_only_key),
            KeyOrigin::New,
        );
    };
    let path = dir.join("fingerprint.key");
    match std::fs::read(&path) {
        Ok(bytes) => {
            if let Some(k) = parse_key(&bytes) {
                return (k, KeyOrigin::Saved);
            }
            // Read, but not a key: nothing can be checked with it, so a new one replaces it.
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            // There, but unreadable (no permission, an I/O error): it may well be fine, and
            // every saved fingerprint was made with it. Never write over it.
            eprintln!("fingerprint.key couldn't be read ({e}); using a key for this session only");
            return (session_only_key(), KeyOrigin::SessionOnly(e.to_string()));
        }
    }
    // Only when there is no usable key: an existing one is kept (and is what scheme 2 uses), so
    // the fingerprints made with it stay valid.
    let Some(key) = random_key() else {
        return (
            session_only_key(),
            KeyOrigin::SessionOnly("no random source".into()),
        );
    };
    match write_key_file(dir, &key) {
        Ok(()) => (key, KeyOrigin::New),
        Err(e) => {
            eprintln!("fingerprint.key couldn't be written ({e}); will try again on the next save");
            (key, KeyOrigin::Unsaved(e.to_string()))
        }
    }
}

/// Try again to write a key that [`local_fingerprint_key`] couldn't (`KeyOrigin::Unsaved`).
/// Ok(true): on disk, so fingerprints made with it may be saved now (written now, or the file
/// holds exactly this key already: an earlier save wrote it, and that save's result may be
/// recorded after this one's). Ok(false): left alone, since `fingerprint.key` now holds another
/// key or can't be read (it is never written over then); the session keeps its key to itself.
/// Err: the write failed again.
pub fn save_fingerprint_key(dir: &std::path::Path, key: &FpKey) -> std::io::Result<bool> {
    match std::fs::read(dir.join("fingerprint.key")) {
        Ok(bytes) if parse_key(&bytes).is_some() => return Ok(parse_key(&bytes) == Some(*key)),
        // Read, but not a key: written over, as at start.
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Ok(false),
    }
    write_key_file(dir, key).map(|()| true)
}

fn parse_key(v: &[u8]) -> Option<FpKey> {
    let (a, b) = std::str::from_utf8(v).ok()?.trim().split_once('-')?;
    Some([
        u64::from_str_radix(a, 16).ok()?,
        u64::from_str_radix(b, 16).ok()?,
    ])
}

/// Write `key` to `dir/fingerprint.key` (see [`write_private`]).
fn write_key_file(dir: &std::path::Path, key: &FpKey) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    write_private(
        &dir.join("fingerprint.key"),
        format!("{:016x}-{:016x}", key[0], key[1]).as_bytes(),
    )
}

/// Write `bytes` to `path` through a new temporary file beside it, readable by its owner only
/// from the start (Unix 0600), so there is no moment when other accounts on the computer could
/// read it. The file is synced before it takes `path`'s place, so a power cut leaves the old
/// file or the new one, never an empty one.
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("key.tmp");
    // A leftover from an earlier attempt would keep its own mode.
    match std::fs::remove_file(&tmp) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options.open(&tmp).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()
    });
    if let Err(e) = written.and_then(|()| std::fs::rename(&tmp, path)) {
        // Best effort: what may be left is the temporary file, never the key itself.
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// A new fingerprint key from the operating system's random source (`getrandom`, made for
/// keys). None if that source failed.
fn random_key() -> Option<FpKey> {
    let mut b = [0u8; 16];
    if let Err(e) = getrandom::fill(&mut b) {
        eprintln!("no random source for the fingerprint key ({e}); using one for this session");
        return None;
    }
    let (lo, hi) = b.split_at(8);
    Some([
        u64::from_le_bytes(lo.try_into().ok()?),
        u64::from_le_bytes(hi.try_into().ok()?),
    ])
}

/// A key for this session only, should the system's random source fail: never saved, so it
/// can't become the long-lived key.
fn session_only_key() -> FpKey {
    use std::hash::{BuildHasher, Hasher};
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let state = std::collections::hash_map::RandomState::new();
    let part = |i: u8| {
        let mut h = state.build_hasher();
        h.write_u8(i);
        h.write_u128(now);
        h.finish()
    };
    [part(0), part(1)]
}

/// The account name of a secret in the secure store. Saved secrets are found by this and
/// [`SERVICE`], so these names must never change.
fn account(id: u64) -> String {
    format!("secret-{id}")
}

/// Why the secure store refused.
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    /// The operating system's store (its own words).
    #[error(transparent)]
    System(#[from] keyring::Error),
    /// Not in the memory-only vault.
    #[error("not found")]
    NotFound,
}

#[cfg(test)]
thread_local! {
    /// How many times this test's thread reached the system's vault (every call goes through
    /// `Vault::entry`). The tours' data-safety tests check it stays 0 (docs/specs/tours.md §4).
    pub(crate) static SYSTEM_CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Where secret values are kept. Cheap to clone, and every call takes `&self`, so a copy can
/// be asked with the store unlocked (the system's store may block on a password prompt, #126).
#[derive(Clone)]
pub enum Vault {
    /// The operating system's secure store.
    System,
    /// Kept in memory only (sample data for pictures, and tests); clones share the values.
    Memory(Arc<Mutex<HashMap<u64, String>>>),
}

impl Vault {
    /// A memory-only vault holding `values`.
    pub fn memory(values: HashMap<u64, String>) -> Vault {
        Vault::Memory(Arc::new(Mutex::new(values)))
    }

    fn entry(id: u64) -> Result<keyring::Entry, VaultError> {
        #[cfg(test)]
        SYSTEM_CALLS.with(|n| n.set(n.get() + 1));
        Ok(keyring::Entry::new(SERVICE, &account(id))?)
    }

    pub fn set(&self, id: u64, value: &str) -> Result<(), VaultError> {
        match self {
            Vault::System => Ok(Self::entry(id)?.set_password(value)?),
            Vault::Memory(m) => {
                m.lock_or_recover().insert(id, value.to_string());
                Ok(())
            }
        }
    }

    pub fn get(&self, id: u64) -> Result<String, VaultError> {
        match self {
            Vault::System => Ok(Self::entry(id)?.get_password()?),
            Vault::Memory(m) => m
                .lock_or_recover()
                .get(&id)
                .cloned()
                .ok_or(VaultError::NotFound),
        }
    }

    pub fn delete(&self, id: u64) -> Result<(), VaultError> {
        match self {
            Vault::System => match Self::entry(id)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(e.into()),
            },
            Vault::Memory(m) => {
                m.lock_or_recover().remove(&id);
                Ok(())
            }
        }
    }

    /// Give the values new ids (`map`: old id → new id; ids not in it keep theirs). Only a
    /// memory-only vault can be renumbered: practice mode keeps its sample secrets apart from
    /// the person's this way (docs/specs/tours.md §4.2). The system's store is never touched,
    /// and answers false.
    pub fn rekey(&self, map: &HashMap<u64, u64>) -> bool {
        match self {
            Vault::System => false,
            Vault::Memory(m) => {
                let mut m = m.lock_or_recover();
                let old = std::mem::take(&mut *m);
                *m = old
                    .into_iter()
                    .map(|(k, v)| (map.get(&k).copied().unwrap_or(k), v))
                    .collect();
                true
            }
        }
    }

    pub fn place(&self) -> &'static str {
        match self {
            Vault::Memory(_) => crate::i18n::t("memory only (sample data)"),
            // "your macOS Keychain", "Windows Credential Manager" or "your system keyring
            // (Secret Service)" (spec §5.2, `07-13`).
            Vault::System => crate::theme::os_word(crate::theme::Word::Vault),
        }
    }
}

#[cfg(test)]
mod tests {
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
}
