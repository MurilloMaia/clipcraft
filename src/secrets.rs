//! Named secrets. The values live in the operating system's secure store
//! (macOS Keychain, Windows Credential Manager, Linux Secret Service);
//! ClipCraft's own files only keep the names.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
    /// Keyed fingerprint of the value, so a copy of it can be recognized in the history.
    /// The key is kept apart, in `fingerprint.key` (readable by its owner only, see
    /// [`local_fingerprint_key`]), so this alone reveals nothing.
    #[serde(default)]
    pub fp: Option<u64>,
}

pub type FpKey = [u64; 2];

/// Fingerprint of a secret value (whitespace around it is ignored).
pub fn fingerprint(key: &FpKey, text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    "clipcraft-secret-fp".hash(&mut h);
    text.trim().hash(&mut h);
    h.finish()
}

/// The key for value fingerprints, kept in ClipCraft's own folder (readable only by you), so
/// starting the app never has to open the Keychain. Returns (key, newly made).
pub fn local_fingerprint_key(dir: Option<&std::path::Path>) -> (FpKey, bool) {
    let parse = |v: &str| -> Option<FpKey> {
        let (a, b) = v.trim().split_once('-')?;
        Some([
            u64::from_str_radix(a, 16).ok()?,
            u64::from_str_radix(b, 16).ok()?,
        ])
    };
    let Some(dir) = dir else {
        return ([random_u64(), random_u64()], true);
    };
    let path = dir.join("fingerprint.key");
    if let Some(k) = std::fs::read_to_string(&path)
        .ok()
        .as_deref()
        .and_then(parse)
    {
        return (k, false);
    }
    let key = [random_u64(), random_u64()];
    let _ = std::fs::create_dir_all(dir);
    if write_private(&path, format!("{:016x}-{:016x}", key[0], key[1]).as_bytes()).is_ok() {
        #[cfg(unix)]
        {
            // A file that was already there (unreadable as a key) keeps its old mode otherwise.
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
    }
    (key, true)
}

/// Write `bytes` to `path`, a new file being readable by its owner only from the start (Unix
/// 0600), so there is no moment when other accounts on the computer could read it.
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(bytes)
}

fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    h.finish()
}

/// The account name of a secret in the secure store. Saved secrets are found by this and
/// [`SERVICE`], so these names must never change.
fn account(id: u64) -> String {
    format!("secret-{id}")
}

pub enum Vault {
    /// The operating system's secure store.
    System,
    /// Kept in memory only (sample data for pictures, and tests).
    Memory(HashMap<u64, String>),
}

impl Vault {
    fn entry(id: u64) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, &account(id)).map_err(|e| e.to_string())
    }

    pub fn set(&mut self, id: u64, value: &str) -> Result<(), String> {
        match self {
            Vault::System => Self::entry(id)?
                .set_password(value)
                .map_err(|e| e.to_string()),
            Vault::Memory(m) => {
                m.insert(id, value.to_string());
                Ok(())
            }
        }
    }

    pub fn get(&self, id: u64) -> Result<String, String> {
        match self {
            Vault::System => Self::entry(id)?.get_password().map_err(|e| e.to_string()),
            Vault::Memory(m) => m.get(&id).cloned().ok_or_else(|| "not found".to_string()),
        }
    }

    pub fn delete(&mut self, id: u64) -> Result<(), String> {
        match self {
            Vault::System => match Self::entry(id)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(e.to_string()),
            },
            Vault::Memory(m) => {
                m.remove(&id);
                Ok(())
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
        assert!(new1);
        assert!(!new2);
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
        assert!(new);
        assert_eq!(super::local_fingerprint_key(Some(&dir)), (k, false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
