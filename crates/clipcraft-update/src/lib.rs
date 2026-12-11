//! The checks that decide what ClipCraft downloads and installs when it updates itself, the parts
//! that need no window, no network and no system call: the answer from `releases/latest`
//! ([`decide`], [`Outcome`]), the links it may carry ([`is_release_page`], [`is_release_download`]),
//! the choice of installer, checksum file and signature among a release's assets
//! ([`pick_asset`], [`pick_sums`], [`pick_sig`], [`installable`]), the checksums
//! ([`parse_sums`], [`expected_sum`]), the minisign signature ([`verify_sums`], [`SIGNING_KEYS`])
//! and the hosts a download may come from ([`allowed_url`], [`Net`]).
//!
//! The asset names, `SHA256SUMS.txt` and `SHA256SUMS.txt.minisig` are the contract with every
//! installed copy of the app. Reading the network, downloading, preparing and swapping the new
//! copy in, and everything about the window stay in the app (`update.rs`, `update_install.rs`).
//!
//! The `release_json`, `sha256sums` and `minisig` fuzz targets are next to this crate
//! (`crates/clipcraft-update/fuzz`).

mod assets;
#[cfg(any(fuzzing, test))]
pub mod fuzz_api;
mod net;
mod release;
mod signature;
mod sums;

pub use assets::{Arch, Kind, Target, installable, pick_asset, pick_sig, pick_sums};
pub use net::{Net, allowed_url};
pub use release::{
    Failure, MAX_NOTES, Outcome, decide, is_newer, is_release_download, is_release_page,
    parse_version,
};
pub use signature::{SIGNING_KEYS, SigError, verify_sums};
pub use sums::{SumsError, expected_sum, parse_sums};
