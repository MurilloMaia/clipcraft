//! The newer release the update check found, as `settings.json` keeps it (`update_known`) and
//! About shows it. Data only: the check itself, the answer's parsing and the installer are in the
//! app (`update.rs`, `update_install.rs`).

use serde::{Deserialize, Serialize};

/// A newer release, as About shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// "0.5.0" (the tag without its "v").
    pub version: String,
    /// The release page on GitHub (https only; empty when the answer had none).
    pub url: String,
    /// The release notes, as written on GitHub (Markdown), shortened.
    pub notes: String,
    /// The release's files (installers, `SHA256SUMS.txt`), links on this repository's release
    /// downloads only (#75). Older settings files have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<Asset>,
}

/// One file of a release, as GitHub lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    /// The file name ("ClipCraft_0.8.0_universal.dmg").
    pub name: String,
    /// Where to download it: `https://github.com/MurilloMaia/clipcraft/releases/download/…`.
    pub url: String,
    /// Its size in bytes, as GitHub says (0: unknown).
    pub size: u64,
}
