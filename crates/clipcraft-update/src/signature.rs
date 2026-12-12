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
mod tests;
