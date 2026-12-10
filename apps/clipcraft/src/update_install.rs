//! "Download and install" a newer ClipCraft (#75), after the update check (`update`, #74) found
//! one.
//!
//! The steps, on a background thread (`start`), each one able to fail without touching the
//! running copy:
//!
//! 1. **Pick the files** from the release's assets ([`pick_asset`], one table, [`RULES`]): the
//!    installer for this system and processor, and `SHA256SUMS.txt`.
//! 2. **Check the signature** of `SHA256SUMS.txt` (`SHA256SUMS.txt.minisig`, [`verify_sums`])
//!    against the minisign keys built into the app ([`SIGNING_KEYS`]), and that its trusted
//!    comment names this file and this version. No valid signature: stop before downloading the
//!    installer. Whoever can publish a release can write the checksums too; only the release key
//!    (kept out of the repository) can sign them.
//! 3. **Read the checksums** ([`parse_sums`]). No entry for the installer: stop before
//!    downloading anything.
//! 4. **Download** the installer to a fresh temporary folder, with progress and Cancel
//!    ([`download_to_file`]). Only HTTPS, only GitHub's download hosts ([`allowed_url`], checked
//!    again on every redirect), only up to [`MAX_INSTALLER`] bytes, and exactly the size the
//!    release says. Cancel or any failure deletes the partial file.
//! 5. **Verify** its SHA-256 against the published one. A mismatch deletes it: an unverified
//!    file is never handed on.
//! 6. **Prepare** it for this system ([`Installer::prepare`]): on macOS the new `ClipCraft.app`
//!    is copied out of the disk image beside the current one; on Linux the AppImage is copied
//!    beside `$APPIMAGE`; the Windows installer and the `.deb` are kept as they are.
//! 7. **Ready.** Nothing restarts until the person presses "Restart to update"
//!    ([`hand_off`]): a small helper swaps the new copy in after ClipCraft quits (and puts the
//!    old one back if the swap fails), or the Windows installer runs. The `.deb`, and a Mac
//!    copy in a folder ClipCraft can't write to, are opened for the person instead.
//!
//! Everything that touches the system (mounting, copying an app, starting a helper or an
//! installer) is behind [`Installer`], so the tests run the whole pipeline against a local fake
//! server and a fake installer, never the network and never a real install.

use crate::sync::LockExt;
use crate::update::{Asset, Release};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The checksum file every release carries (`.github/workflows/release.yml`).
pub const SUMS_NAMES: &[&str] = &["SHA256SUMS.txt", "SHA256SUMS", "sha256sums.txt"];

/// The biggest installer we download (today's are 10–40 MB).
pub const MAX_INSTALLER: u64 = 512 * 1024 * 1024;

/// The biggest checksum file we read.
const MAX_SUMS: u64 = 64 * 1024;

/// The signature of the checksum file is published beside it, under its name plus this.
pub const SIG_SUFFIX: &str = ".minisig";

/// The biggest signature file we read (a minisign signature is about 300 bytes).
const MAX_SIG: u64 = 4 * 1024;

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

/// Redirects followed per download (GitHub uses one: github.com → its asset host).
const MAX_REDIRECTS: usize = 5;

/// The hosts a download may come from, over HTTPS only: the release's own link on github.com
/// and the hosts GitHub redirects asset downloads to.
pub const DOWNLOAD_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// The macOS bundle identifier (`apps/clipcraft/Cargo.toml`, `[package.metadata.packager]`): a staged app
/// with another one is refused.
#[cfg(any(target_os = "macos", test))]
const BUNDLE_ID: &str = "io.github.murillomaia.clipcraft";

// ------------------------------------------------------------------ which file

/// How this copy of ClipCraft was installed, so which installer replaces it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// macOS: the universal `.dmg`.
    Dmg,
    /// Windows: the NSIS per-user `…-setup.exe`.
    NsisSetup,
    /// Linux, running as an AppImage (`$APPIMAGE` is set).
    AppImage,
    /// Linux, installed from the `.deb`.
    Deb,
}

/// The processor, as asset names spell it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    X86_64,
    Aarch64,
    Other,
}

impl Arch {
    pub fn current() -> Arch {
        match std::env::consts::ARCH {
            "x86_64" => Arch::X86_64,
            "aarch64" => Arch::Aarch64,
            _ => Arch::Other,
        }
    }
}

/// What to download for this copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub kind: Kind,
    pub arch: Arch,
}

/// One row of the asset table: the file names (lowercase endings) that are this kind of
/// installer.
pub struct Rule {
    pub kind: Kind,
    pub endings: &'static [&'static str],
}

/// The asset table, in one place so the names can follow the release workflow. Today
/// (cargo-packager 0.11 and `scripts/package-macos.sh`) the names are
/// `ClipCraft_<v>_universal.dmg`, `ClipCraft_<v>_x64-setup.exe`,
/// `ClipCraft_<v>_x86_64.AppImage` and `clipcraft_<v>_amd64.deb`; any name that starts with
/// "clipcraft" (any case) and has the right ending and processor words matches.
pub const RULES: &[Rule] = &[
    Rule {
        kind: Kind::Dmg,
        endings: &[".dmg"],
    },
    Rule {
        kind: Kind::NsisSetup,
        endings: &["-setup.exe", "_setup.exe", ".setup.exe", "-installer.exe"],
    },
    Rule {
        kind: Kind::AppImage,
        endings: &[".appimage"],
    },
    Rule {
        kind: Kind::Deb,
        endings: &[".deb"],
    },
];

/// The words in a file name that say which processor it is for.
pub const ARCH_WORDS: &[(Arch, &[&str])] = &[
    (Arch::X86_64, &["x86_64", "x64", "amd64", "intel"]),
    (Arch::Aarch64, &["aarch64", "arm64", "applesilicon"]),
];

/// The word for "every processor" (macOS universal binaries).
pub const UNIVERSAL_WORDS: &[&str] = &["universal"];

/// Every asset name starts with this (any case).
pub const NAME_PREFIX: &str = "clipcraft";

/// A name we are willing to save as a file: a plain name, no folders, nothing hidden.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

/// The words of a file name: lowercase, split at `_`, `-`, `.` and spaces ("x86_64" is kept
/// whole as well).
fn words(name: &str) -> Vec<String> {
    let lower = name.to_ascii_lowercase();
    let mut out: Vec<String> = lower
        .split(['_', '-', '.', ' '])
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    if lower.contains("x86_64") {
        out.push("x86_64".into());
    }
    out
}

/// How well `name` fits `arch` (higher is better): universal 3, its own processor 2, no
/// processor named 1. Another processor: None.
fn arch_score(name: &str, arch: Arch, kind: Kind) -> Option<u8> {
    let w = words(name);
    let has = |list: &[&str]| list.iter().any(|x| w.iter().any(|y| y == x));
    if kind == Kind::Dmg && has(UNIVERSAL_WORDS) {
        return Some(3);
    }
    let own = ARCH_WORDS.iter().find(|(a, _)| *a == arch).map(|(_, l)| *l);
    if own.is_some_and(has) {
        return Some(2);
    }
    let other = ARCH_WORDS.iter().any(|(a, list)| *a != arch && has(list));
    if other || has(UNIVERSAL_WORDS) {
        return None;
    }
    Some(1)
}

/// The installer for `target` among `assets`, if there is one.
pub fn pick_asset(assets: &[Asset], target: Target) -> Option<&Asset> {
    let rule = RULES.iter().find(|r| r.kind == target.kind)?;
    let mut best: Option<(u8, &Asset)> = None;
    for a in assets {
        let lower = a.name.to_ascii_lowercase();
        if !is_plain_name(&a.name)
            || !lower.starts_with(NAME_PREFIX)
            || !rule.endings.iter().any(|e| lower.ends_with(e))
        {
            continue;
        }
        let Some(score) = arch_score(&a.name, target.arch, target.kind) else {
            continue;
        };
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, a));
        }
    }
    best.map(|(_, a)| a)
}

/// The checksum file among `assets`.
pub fn pick_sums(assets: &[Asset]) -> Option<&Asset> {
    SUMS_NAMES
        .iter()
        .find_map(|n| assets.iter().find(|a| a.name.eq_ignore_ascii_case(n)))
}

/// The signature of the checksum file `sums` among `assets` (`SHA256SUMS.txt.minisig`).
pub fn pick_sig<'a>(assets: &'a [Asset], sums: &Asset) -> Option<&'a Asset> {
    let want = format!("{}{SIG_SUFFIX}", sums.name);
    assets.iter().find(|a| a.name.eq_ignore_ascii_case(&want))
}

/// Can this release be installed from here (an installer, its checksums and their signature
/// are published)? Without them, About points to the release page instead.
pub fn installable(release: &Release, target: Option<Target>) -> bool {
    target.is_some_and(|t| pick_asset(&release.assets, t).is_some())
        && pick_sums(&release.assets).is_some_and(|s| pick_sig(&release.assets, s).is_some())
}

/// How this copy was installed, from what the system says: macOS and Windows always have their
/// installer; Linux has the AppImage when `$APPIMAGE` names a file, the `.deb` when dpkg lists
/// the package and this is its binary, and nothing otherwise (built from source).
pub fn kind_for(
    os: &str,
    appimage: Option<&Path>,
    exe: &Path,
    dpkg_lists_it: bool,
) -> Option<Kind> {
    match os {
        "macos" => Some(Kind::Dmg),
        "windows" => Some(Kind::NsisSetup),
        "linux" => {
            if appimage.is_some_and(Path::is_file) {
                Some(Kind::AppImage)
            } else if dpkg_lists_it && exe == Path::new("/usr/bin/clipcraft") {
                Some(Kind::Deb)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The AppImage file this copy runs from: `$APPIMAGE`, but only when this program is inside
/// that AppImage's mount (`$APPDIR`). Both variables are passed on to every program an
/// AppImage starts, so a `.deb` or source-built ClipCraft started from another application's
/// AppImage (a terminal, a launcher) sees that application's file there, and must never
/// replace it or register it to start at login.
pub fn own_appimage_from(
    appimage: Option<PathBuf>,
    appdir: Option<PathBuf>,
    exe: &Path,
) -> Option<PathBuf> {
    let appimage = appimage.filter(|p| !p.as_os_str().is_empty())?;
    let appdir = appdir.filter(|p| p.is_absolute())?;
    let appdir = appdir.canonicalize().unwrap_or(appdir);
    let exe = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    (exe.starts_with(&appdir) && exe != appdir).then_some(appimage)
}

/// `own_appimage_from` with this process's environment and program.
pub fn own_appimage() -> Option<PathBuf> {
    own_appimage_from(
        std::env::var_os("APPIMAGE").map(PathBuf::from),
        std::env::var_os("APPDIR").map(PathBuf::from),
        &std::env::current_exe().ok()?,
    )
}

/// What this running copy would download, if it can update itself at all.
pub fn detect() -> Option<Target> {
    let appimage = own_appimage();
    let exe = std::env::current_exe().unwrap_or_default();
    let dpkg = cfg!(target_os = "linux") && Path::new("/var/lib/dpkg/info/clipcraft.list").exists();
    let kind = kind_for(std::env::consts::OS, appimage.as_deref(), &exe, dpkg)?;
    Some(Target {
        kind,
        arch: Arch::current(),
    })
}

// ------------------------------------------------------------------ checksums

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

// ------------------------------------------------------------------ signature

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
    let want = crate::update::parse_version(version);
    match versions.as_slice() {
        [v] if want.is_some() && crate::update::parse_version(v) == want => Ok(()),
        _ => Err(SigError::WrongVersion),
    }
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

// ------------------------------------------------------------------ errors and state

/// Why "Download and install" stopped. The running copy is untouched in every case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The release has no installer for this system.
    NoAsset,
    /// The release has no `SHA256SUMS.txt`, or it lists nothing for the installer.
    NoChecksum,
    /// The download's SHA-256 differs from the published one.
    Mismatch,
    /// No connection, or the connection dropped.
    Offline,
    /// No progress for too long.
    Timeout,
    /// The server said no (HTTP status).
    Refused(u16),
    /// A link (or a redirect) to somewhere other than GitHub over HTTPS.
    BadHost,
    /// Bigger than the limit, or not the size the release says.
    WrongSize,
    /// The checksum file isn't readable.
    BadSums,
    /// The release publishes no signature for its checksum file.
    Unsigned,
    /// The checksum file's signature isn't valid, isn't by a key built into the app, or is
    /// for another file or version.
    BadSignature(SigError),
    /// Writing the download failed (disk full, permissions, …).
    Disk(String),
    /// Getting the new version ready failed (mount, copy, check).
    Prepare(String),
    /// Starting the helper or the installer failed.
    Start(String),
}

/// What "Restart to update" (or "Open …") will do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prepared {
    /// macOS: swap the staged `.app` in for the current one after quitting, and start it.
    SwapApp { current: PathBuf, staged: PathBuf },
    /// Linux AppImage: swap the staged file in for `$APPIMAGE` after quitting, and start it.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "made on Linux only")
    )]
    SwapAppImage { current: PathBuf, staged: PathBuf },
    /// Windows: run the (verified) installer, then quit.
    #[cfg_attr(
        not(target_os = "windows"),
        allow(dead_code, reason = "made on Windows only")
    )]
    RunInstaller { file: PathBuf },
    /// Hand the verified file to the person.
    OpenFile { file: PathBuf, why: Manual },
}

/// Why the person installs the file themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Manual {
    /// Linux `.deb`: ClipCraft never runs dpkg or apt as root.
    Deb,
    /// macOS: ClipCraft can't write to the folder it is in.
    ReadOnly(PathBuf),
    /// macOS: this copy isn't an installed `.app` (run from a build folder).
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "made on macOS only")
    )]
    NotAnApp,
}

impl Prepared {
    /// Does finishing restart ClipCraft (rather than open a file)?
    pub fn restarts(&self) -> bool {
        !matches!(self, Prepared::OpenFile { .. })
    }

    /// The staged copy that waits beside the current one, if any.
    fn staged(&self) -> Option<&Path> {
        match self {
            Prepared::SwapApp { staged, .. } | Prepared::SwapAppImage { staged, .. } => {
                Some(staged)
            }
            _ => None,
        }
    }
}

/// Where "Download and install" stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Downloading {
        version: String,
        received: u64,
        total: Option<u64>,
    },
    Verifying {
        version: String,
    },
    Preparing {
        version: String,
    },
    Ready {
        version: String,
        prepared: Prepared,
    },
    /// "Restart to update" was pressed: the helper or installer is starting and ClipCraft quits.
    Restarting {
        version: String,
    },
    Cancelled {
        version: String,
    },
    Failed {
        version: String,
        error: Error,
    },
}

impl Phase {
    /// A download or its checks are running (Download is disabled, Cancel may show).
    pub fn busy(&self) -> bool {
        matches!(
            self,
            Phase::Downloading { .. }
                | Phase::Verifying { .. }
                | Phase::Preparing { .. }
                | Phase::Restarting { .. }
        )
    }
}

/// The shared state: the phase, and the Cancel flag of the download running now.
#[derive(Debug, Default)]
pub struct State {
    pub phase: Phase,
    cancel: Arc<AtomicBool>,
}

pub type Shared = Arc<Mutex<State>>;

/// Start a download of `version`: false when one is already running. A ready update is
/// dropped (its staged copy removed by the caller through `discard`).
pub fn begin(shared: &Shared, version: &str) -> Option<Arc<AtomicBool>> {
    let mut s = shared.lock_or_recover();
    if s.phase.busy() {
        return None;
    }
    s.cancel = Arc::new(AtomicBool::new(false));
    s.phase = Phase::Downloading {
        version: version.to_string(),
        received: 0,
        total: None,
    };
    Some(s.cancel.clone())
}

/// Cancel: the download stops at its next chunk and deletes the partial file.
pub fn cancel(shared: &Shared) {
    let s = shared.lock_or_recover();
    if matches!(s.phase, Phase::Downloading { .. }) {
        s.cancel.store(true, Ordering::Relaxed);
    }
}

fn set(shared: &Shared, phase: Phase) {
    shared.lock_or_recover().phase = phase;
}

// ------------------------------------------------------------------ network

/// Where downloads may come from, and how long they may take.
#[derive(Clone, Copy, Debug)]
pub struct Net {
    /// Tests only: plain http to 127.0.0.1 (the fake server).
    pub local_http: bool,
    pub connect: Duration,
    /// No byte for this long: give up.
    pub per_read: Duration,
    /// The whole download, at most.
    pub total: Duration,
}

impl Net {
    pub const REAL: Net = Net {
        local_http: false,
        connect: Duration::from_secs(15),
        per_read: Duration::from_secs(30),
        total: Duration::from_secs(30 * 60),
    };
}

/// May a download (or one of its redirects) go to `url`? HTTPS to one of [`DOWNLOAD_HOSTS`] on
/// the standard port, with no user name in it; in tests also plain http to 127.0.0.1.
pub fn allowed_url(url: &str, net: &Net) -> bool {
    let Ok(uri) = url.parse::<ureq::http::Uri>() else {
        return false;
    };
    let Some(auth) = uri.authority() else {
        return false;
    };
    if auth.as_str().contains('@') {
        return false;
    }
    let host = auth.host().to_ascii_lowercase();
    match uri.scheme_str() {
        Some("https") => {
            uri.port_u16().is_none_or(|p| p == 443) && DOWNLOAD_HOSTS.contains(&host.as_str())
        }
        Some("http") => net.local_http && host == "127.0.0.1",
        _ => false,
    }
}

fn agent(net: &Net) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder();
    // macOS and Windows: the system's own TLS (see apps/clipcraft/Cargo.toml). Linux: rustls.
    #[cfg(not(target_os = "linux"))]
    let tls = tls.provider(ureq::tls::TlsProvider::NativeTls);
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .user_agent(crate::update::user_agent())
        // Each redirect is checked here (`open`), not followed blindly.
        .max_redirects(0)
        .https_only(!net.local_http)
        .timeout_connect(Some(net.connect))
        .timeout_per_read(Some(net.per_read))
        .timeout_global(Some(net.total))
        .tls_config(tls.build())
        .build()
        .into()
}

fn net_error(e: &ureq::Error) -> Error {
    match e {
        ureq::Error::Timeout(_) => Error::Timeout,
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::TimedOut => Error::Timeout,
        ureq::Error::StatusCode(c) => Error::Refused(*c),
        _ => Error::Offline,
    }
}

/// GET `url`, following redirects only to allowed places. The 200 answer, or why not.
fn open(url: &str, net: &Net) -> Result<ureq::http::Response<ureq::Body>, Error> {
    let agent = agent(net);
    let mut url = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        if !allowed_url(&url, net) {
            return Err(Error::BadHost);
        }
        let resp = agent
            .get(&url)
            .header("Accept", "application/octet-stream")
            .call()
            .map_err(|e| net_error(&e))?;
        let status = resp.status().as_u16();
        if resp.status().is_redirection() {
            url = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or(Error::Refused(status))?
                .to_string();
            continue;
        }
        if status != 200 {
            return Err(Error::Refused(status));
        }
        return Ok(resp);
    }
    Err(Error::BadHost)
}

/// Download `url` into `sink`, at most `max` bytes and exactly `expect` when given, hashing as
/// it goes. Stops when `cancel` is set (None). `progress` hears (received, total).
fn stream(
    url: &str,
    net: &Net,
    sink: &mut dyn Write,
    expect: Option<u64>,
    max: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Option<[u8; 32]>, Error> {
    let resp = open(url, net)?;
    let declared = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok());
    if declared.is_some_and(|n| n > max) || expect.is_some_and(|n| n > max) {
        return Err(Error::WrongSize);
    }
    if let (Some(d), Some(e)) = (declared, expect)
        && d != e
    {
        return Err(Error::WrongSize);
    }
    let total = expect.or(declared);
    let mut reader = resp.into_body().into_with_config().reader();
    let mut hasher = Sha256::new();
    let mut got: u64 = 0;
    let mut buf = vec![0u8; 64 * 1024];
    let mut told = 0u64;
    progress(0, total);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => return Err(Error::Timeout),
            Err(_) => return Err(Error::Offline),
        };
        got += n as u64;
        if got > max || expect.is_some_and(|e| got > e) {
            return Err(Error::WrongSize);
        }
        hasher.update(&buf[..n]);
        sink.write_all(&buf[..n])
            .map_err(|e| Error::Disk(e.to_string()))?;
        // About redraws about four times a second at most; this keeps the lock rare.
        if got - told >= 256 * 1024 {
            told = got;
            progress(got, total);
        }
    }
    if expect.is_some_and(|e| got != e) || declared.is_some_and(|d| got != d) {
        return Err(Error::WrongSize);
    }
    progress(got, total);
    let mut sum = [0u8; 32];
    sum.copy_from_slice(&hasher.finalize());
    Ok(Some(sum))
}

/// Download `url` to the new file `dest`. On any failure, and on Cancel (Ok(None)), the
/// partial file is deleted.
pub fn download_to_file(
    url: &str,
    net: &Net,
    dest: &Path,
    expect: Option<u64>,
    max: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Option<[u8; 32]>, Error> {
    let _ = std::fs::remove_file(dest);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| Error::Disk(e.to_string()))?;
    let got = stream(url, net, &mut file, expect, max, cancel, progress).and_then(|sum| {
        file.sync_all().map_err(|e| Error::Disk(e.to_string()))?;
        Ok(sum)
    });
    drop(file);
    if !matches!(got, Ok(Some(_))) {
        let _ = std::fs::remove_file(dest);
    }
    got
}

/// Download a small file (the checksum file, its signature) into memory, at most `max` bytes.
fn download_small(
    url: &str,
    net: &Net,
    max: u64,
    cancel: &AtomicBool,
) -> Result<Option<Vec<u8>>, Error> {
    let mut buf = Vec::new();
    let sum = stream(url, net, &mut buf, None, max, cancel, &mut |_, _| {})?;
    Ok(sum.map(|_| buf))
}

// ------------------------------------------------------------------ the seam

/// Everything that touches the system. `System` is the real one; the tests use a fake.
pub trait Installer: Send + Sync {
    /// Get the verified `file` (a `kind` installer of `version`) ready: stage the new copy, or
    /// say the person opens it. On error nothing beside the current copy is left behind.
    fn prepare(&self, kind: Kind, file: &Path, version: &str) -> Result<Prepared, Error>;
    /// Start the helper or the installer. The caller quits right after Ok.
    fn hand_off(&self, prepared: &Prepared) -> Result<(), Error>;
    /// Open the file for the person (the `.deb`, the disk image).
    fn open_file(&self, file: &Path) -> bool;
    /// Remove a staged copy that won't be used.
    fn discard(&self, prepared: &Prepared);
}

/// One download, as `run` needs it.
pub struct Job {
    pub release: Release,
    pub target: Target,
    /// The temporary folder for this download (emptied first, removed on failure).
    pub dir: PathBuf,
    pub net: Net,
    /// The keys the checksum file must be signed with: [`SIGNING_KEYS`] (tests: their own).
    pub keys: Vec<String>,
}

impl Job {
    pub fn new(release: Release, target: Target) -> Job {
        // A name nobody can guess beforehand: on Linux the temp folder is shared with other
        // users, so a folder they made first must never be the one we use (`private_dir`).
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "clipcraft-update-{}-{}-{nanos:x}-{n}",
            crate::update::parse_version(&release.version)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "next".into()),
            std::process::id(),
        ));
        Job {
            release,
            target,
            dir,
            net: Net::REAL,
            keys: SIGNING_KEYS.iter().map(ToString::to_string).collect(),
        }
    }
}

/// The whole download, check and preparation, on the calling thread (never the UI one). Ends
/// in Ready, Cancelled or Failed; the folder is removed unless the prepared update needs it.
pub fn run(
    job: &Job,
    installer: &dyn Installer,
    shared: &Shared,
    cancel: &AtomicBool,
    notify: &dyn Fn(),
) {
    let version = job.release.version.clone();
    let phase = match steps(job, installer, shared, cancel, notify) {
        Ok(Some(prepared)) => Phase::Ready { version, prepared },
        Ok(None) => {
            let _ = std::fs::remove_dir_all(&job.dir);
            Phase::Cancelled { version }
        }
        Err(error) => {
            let _ = std::fs::remove_dir_all(&job.dir);
            Phase::Failed { version, error }
        }
    };
    set(shared, phase);
    notify();
}

fn steps(
    job: &Job,
    installer: &dyn Installer,
    shared: &Shared,
    cancel: &AtomicBool,
    notify: &dyn Fn(),
) -> Result<Option<Prepared>, Error> {
    let version = job.release.version.clone();
    let asset = pick_asset(&job.release.assets, job.target).ok_or(Error::NoAsset)?;
    let sums_asset = pick_sums(&job.release.assets).ok_or(Error::NoChecksum)?;
    let sig_asset = pick_sig(&job.release.assets, sums_asset).ok_or(Error::Unsigned)?;
    // The links come from settings.json too (the last check's answer): checked again here, and
    // the checksums and their signature must come from the same release (the same tag folder)
    // as the installer.
    if !release_link(&asset.url, &job.net)
        || !release_link(&sums_asset.url, &job.net)
        || !release_link(&sig_asset.url, &job.net)
        || release_folder(&asset.url) != release_folder(&sums_asset.url)
        || release_folder(&asset.url) != release_folder(&sig_asset.url)
    {
        return Err(Error::BadHost);
    }
    // The checksum first: without one for this file, nothing is downloaded.
    let Some(raw) = download_small(&sums_asset.url, &job.net, MAX_SUMS, cancel)? else {
        return Ok(None);
    };
    let sig = match download_small(&sig_asset.url, &job.net, MAX_SIG, cancel) {
        Ok(Some(sig)) => sig,
        Ok(None) => return Ok(None),
        Err(Error::Refused(404)) => return Err(Error::Unsigned),
        Err(e) => return Err(e),
    };
    // Only a checksum file signed with a key built into the app is read at all.
    let keys: Vec<&str> = job.keys.iter().map(String::as_str).collect();
    verify_sums(
        &raw,
        &String::from_utf8_lossy(&sig),
        &keys,
        &sums_asset.name,
        &version,
    )
    .map_err(Error::BadSignature)?;
    let sums = parse_sums(&String::from_utf8_lossy(&raw)).map_err(|_| Error::BadSums)?;
    let want = expected_sum(&sums, &asset.name).ok_or(Error::NoChecksum)?;
    if asset.size > MAX_INSTALLER {
        return Err(Error::WrongSize);
    }
    let _ = std::fs::remove_dir_all(&job.dir);
    private_dir(&job.dir).map_err(|e| Error::Disk(e.to_string()))?;
    let part = job.dir.join(format!("{}.part", asset.name));
    let expect = (asset.size > 0).then_some(asset.size);
    let mut progress = |received: u64, total: Option<u64>| {
        set(
            shared,
            Phase::Downloading {
                version: version.clone(),
                received,
                total,
            },
        );
        notify();
    };
    let Some(got) = download_to_file(
        &asset.url,
        &job.net,
        &part,
        expect,
        MAX_INSTALLER,
        cancel,
        &mut progress,
    )?
    else {
        return Ok(None);
    };
    set(
        shared,
        Phase::Verifying {
            version: version.clone(),
        },
    );
    notify();
    if got != want {
        let _ = std::fs::remove_file(&part);
        return Err(Error::Mismatch);
    }
    let file = job.dir.join(&asset.name);
    std::fs::rename(&part, &file).map_err(|e| Error::Disk(e.to_string()))?;
    set(
        shared,
        Phase::Preparing {
            version: version.clone(),
        },
    );
    notify();
    let prepared = installer.prepare(job.target.kind, &file, &version)?;
    // The staged copy is all a swap needs: the download goes.
    if prepared.staged().is_some() {
        let _ = std::fs::remove_dir_all(&job.dir);
    }
    Ok(Some(prepared))
}

/// Is `url` one of this repository's release downloads (in tests also the fake server)?
fn release_link(url: &str, net: &Net) -> bool {
    crate::update::is_release_download(url)
        || (net.local_http && url.starts_with("http://127.0.0.1:"))
}

/// The release folder of a release download link (`…/download/<tag>/`).
fn release_folder(url: &str) -> Option<&str> {
    url.rsplit_once('/').map(|(folder, _)| folder)
}

/// Make the new folder `dir` that only this user can open (0700 on Unix), failing when
/// anything is already there: never a folder (or a link) someone else made first.
fn private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(dir)
    }
    // Windows: the temp folder is the person's own (%TEMP%).
    #[cfg(not(unix))]
    std::fs::DirBuilder::new().create(dir)
}

/// "Download and install": in the background.
pub fn start(shared: Shared, release: Release, target: Target, ctx: eframe::egui::Context) {
    // A ready update of an earlier download is replaced: its staged copy goes first.
    forget_unused(&shared, &System);
    let Some(cancel) = begin(&shared, &release.version) else {
        return;
    };
    let job = Job::new(release, target);
    let _ = std::thread::Builder::new()
        .name("update-download".into())
        .spawn(move || {
            let notify = || ctx.request_repaint();
            run(&job, &System, &shared, &cancel, &notify);
        });
}

/// "Restart to update": start the helper or installer. Ok means: quit now. On error the phase
/// says why, and the ready update stays as it was.
pub fn hand_off(shared: &Shared, installer: &dyn Installer) -> Result<(), Error> {
    let (version, prepared) = match &shared.lock_or_recover().phase {
        Phase::Ready { version, prepared } if prepared.restarts() => {
            (version.clone(), prepared.clone())
        }
        _ => return Err(Error::Start("nothing is ready".into())),
    };
    set(
        shared,
        Phase::Restarting {
            version: version.clone(),
        },
    );
    match installer.hand_off(&prepared) {
        Ok(()) => Ok(()),
        Err(error) => {
            installer.discard(&prepared);
            set(
                shared,
                Phase::Failed {
                    version,
                    error: error.clone(),
                },
            );
            Err(error)
        }
    }
}

/// Quitting without "Restart to update": the staged copy goes (a restart keeps it for the
/// helper).
pub fn forget_unused(shared: &Shared, installer: &dyn Installer) {
    if let Phase::Ready { prepared, .. } = &shared.lock_or_recover().phase {
        installer.discard(prepared);
    }
}

// ------------------------------------------------------------------ the real system

/// The real installer.
pub struct System;

/// Where the helper keeps the old copy while swapping: beside it, hidden.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
fn backup_path(current: &Path) -> PathBuf {
    let name = current
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    current.with_file_name(format!(".{name}.previous"))
}

/// Where the new copy waits beside the current one, hidden.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
fn staged_path(current: &Path) -> PathBuf {
    let name = current
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    current.with_file_name(format!(".{name}.update"))
}

/// macOS: the `.app` this binary is in (`X.app/Contents/MacOS/clipcraft` → `X.app`).
#[cfg(any(target_os = "macos", test))]
pub fn app_bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let ok = macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && app.extension()? == "app";
    ok.then(|| app.to_path_buf())
}

/// Can ClipCraft create files in `dir`? Tried, not guessed from permissions.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".clipcraft-write-test-{}", std::process::id()));
    let ok = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Why the new version couldn't be made ready on macOS (the bundle, its signature or a system
/// tool). `Display` is the text `Error::Prepare` carries to the "couldn't install" message.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum PrepareError {
    /// `Info.plist` couldn't be read.
    #[error("Info.plist: {0}")]
    InfoPlist(String),
    /// `Info.plist` isn't a dictionary.
    #[error("Info.plist is not a dictionary")]
    InfoPlistNotDictionary,
    /// The bundle identifier isn't ClipCraft's.
    #[error("not ClipCraft ({0})")]
    NotClipCraft(String),
    /// The bundle is another version than the release says.
    #[error("version {found} instead of {expected}")]
    WrongVersion { found: String, expected: String },
    /// The bundle has no executable.
    #[error("no Contents/MacOS/clipcraft")]
    NoExecutable,
    /// The staged app isn't signed the way this copy is (`check_signer`); holds its
    /// designated requirement, or "no signature".
    #[error("it isn't signed with ClipCraft's release certificate, like this copy is ({0})")]
    WrongSigner(String),
    /// A system tool couldn't be started or said no (`run_quiet`): its path, and what it said.
    #[error("{program}: {detail}")]
    Tool { program: String, detail: String },
}

/// macOS: is `app` a ClipCraft bundle of `version` (its Info.plist says so)?
#[cfg(any(target_os = "macos", test))]
fn check_bundle(app: &Path, version: &str) -> Result<(), PrepareError> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist"))
        .map_err(|e| PrepareError::InfoPlist(e.to_string()))?;
    let dict = info
        .as_dictionary()
        .ok_or(PrepareError::InfoPlistNotDictionary)?;
    let get = |k: &str| dict.get(k).and_then(plist::Value::as_string).unwrap_or("");
    if get("CFBundleIdentifier") != BUNDLE_ID {
        return Err(PrepareError::NotClipCraft(
            get("CFBundleIdentifier").to_string(),
        ));
    }
    if get("CFBundleShortVersionString") != version {
        return Err(PrepareError::WrongVersion {
            found: get("CFBundleShortVersionString").to_string(),
            expected: version.to_string(),
        });
    }
    if !app.join("Contents/MacOS/clipcraft").is_file() {
        return Err(PrepareError::NoExecutable);
    }
    Ok(())
}

/// macOS: the designated requirement of every release signed with the project's self-signed
/// release certificate (`packaging/macos/clipcraft-release-signing.crt`, SHA-1 `41301fbb…`; see
/// docs/release/macos-signing.md). macOS ties the Accessibility permission and keychain access to it, so
/// it must never change. Pinned in `scripts/package-macos.sh` and
/// `.github/workflows/package.yml` too: change all three together.
#[cfg(any(target_os = "macos", test))]
pub const RELEASE_REQUIREMENT: &str = r#"identifier "io.github.murillomaia.clipcraft" and certificate root = H"41301fbbab6d139c1cedf91ce7f0417ae85ece30""#;

/// The requirement in `codesign -d -r-` output: the text after `designated =>`. An ad-hoc
/// signature's implicit one is printed as `# designated => cdhash H"…"`; it is returned too.
#[cfg(any(target_os = "macos", test))]
fn designated_requirement(codesign_output: &str) -> Option<&str> {
    codesign_output.lines().find_map(|line| {
        let line = line.trim().trim_start_matches('#').trim_start();
        line.strip_prefix("designated =>")
            .map(str::trim)
            .filter(|r| !r.is_empty())
    })
}

/// Is `dr` the release requirement? Runs of white space don't count, anything else does.
#[cfg(any(target_os = "macos", test))]
fn is_release_requirement(dr: &str) -> bool {
    dr.split_whitespace()
        .eq(RELEASE_REQUIREMENT.split_whitespace())
}

/// What a staged update's signature must satisfy, given this copy's own designated requirement
/// (`None`: unsigned, or it couldn't be read).
///
/// - This copy carries the release requirement: the update must carry it too, so an update can
///   never replace a release-signed ClipCraft with an ad-hoc or differently signed one (which
///   would also lose the permissions).
/// - Anything else (ad-hoc releases up to 0.8, ad-hoc CI builds from main, a copy built with the
///   local identity, an unsigned one): only `codesign --verify --strict`, as before. Such a copy
///   can't keep its permissions across an update anyway, and this is how it moves on to a
///   release-signed version.
#[cfg(any(target_os = "macos", test))]
fn required_signer(own: Option<&str>) -> Option<&'static str> {
    own.filter(|dr| is_release_requirement(dr))
        .map(|_| RELEASE_REQUIREMENT)
}

/// The decision of [`required_signer`] applied to the staged app's designated requirement.
/// (`stage_app` also has `codesign` check the staged app against the requirement itself; this
/// catches the wrong signer with a clear message first.)
#[cfg(any(target_os = "macos", test))]
fn check_signer(own: Option<&str>, staged: Option<&str>) -> Result<(), PrepareError> {
    match required_signer(own) {
        None => Ok(()),
        Some(_) if staged.is_some_and(is_release_requirement) => Ok(()),
        Some(_) => Err(PrepareError::WrongSigner(
            staged.unwrap_or("no signature").to_string(),
        )),
    }
}

/// macOS: the designated requirement of the code at `path` (`codesign -d -r-`), if it is signed.
#[cfg(target_os = "macos")]
fn designated_of(path: &Path) -> Option<String> {
    use std::process::Stdio;
    let out = std::process::Command::new("/usr/bin/codesign")
        .arg("-d")
        .arg("-r-")
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    designated_requirement(&String::from_utf8_lossy(&out.stdout)).map(str::to_owned)
}

/// macOS: this copy's own designated requirement, read once from the `.app` it runs from (`None`
/// when it isn't in an `.app`, or isn't signed).
#[cfg(target_os = "macos")]
fn own_requirement() -> Option<&'static str> {
    static OWN: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    OWN.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        designated_of(&app_bundle_of(&exe)?)
    })
    .as_deref()
}

/// Is this copy signed with the project's release certificate? Then macOS should keep its
/// paste permission and keychain access across an update (About says so). Always false off
/// macOS. The first call on macOS runs `codesign` once; [`Installer::prepare`] makes it on the
/// background thread, before About asks.
pub fn release_signed() -> bool {
    #[cfg(target_os = "macos")]
    {
        own_requirement().is_some_and(is_release_requirement)
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// The helper that swaps the new copy in after ClipCraft quits: it waits (up to a minute) for
/// process `$1` to end, moves `$2` (the current copy) to `$4`, `$3` (the staged copy) to `$2`,
/// and puts the old one back if that second move fails. Then it starts `$2`, whichever version
/// it is. It runs as `/bin/sh -c <script> clipcraft-update <pid> <current> <staged> <backup>`:
/// the paths are arguments, never part of the script, and the script is never a file (a file
/// in a shared temp folder could be changed by someone else before it runs).
#[cfg(any(target_os = "macos", target_os = "linux", test))]
pub fn helper_script(launch: &str) -> String {
    format!(
        r#"# ClipCraft update helper (#75). Arguments: pid current staged backup
pid="$1"; current="$2"; staged="$3"; backup="$4"
i=0
while kill -0 "$pid" 2>/dev/null; do
  i=$((i + 1))
  if [ "$i" -gt 600 ]; then exit 1; fi
  sleep 0.1
done
if [ -e "$staged" ]; then
  rm -rf "$backup"
  # A leftover backup that can't be removed: no swap (mv would put the copy inside it).
  if [ ! -e "$backup" ] && [ -e "$current" ] && mv "$current" "$backup"; then
    if mv "$staged" "$current"; then
      rm -rf "$backup"
    else
      mv "$backup" "$current"
    fi
  fi
fi
{launch}
"#
    )
}

/// The launch line of the helper for this system.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
fn launch_line(app_bundle: bool) -> &'static str {
    if app_bundle {
        r#"open "$current""#
    } else {
        r#"nohup "$current" >/dev/null 2>&1 &"#
    }
}

#[cfg(target_os = "macos")]
fn run_quiet(program: &str, args: &[&std::ffi::OsStr]) -> Result<(), PrepareError> {
    use std::process::Stdio;
    let out = std::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| PrepareError::Tool {
            program: program.to_string(),
            detail: e.to_string(),
        })?;
    if out.status.success() {
        Ok(())
    } else {
        Err(PrepareError::Tool {
            program: program.to_string(),
            detail: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        })
    }
}

/// macOS: mount the disk image, copy `ClipCraft.app` beside `current`, check it, unmount.
#[cfg(target_os = "macos")]
fn stage_app(dmg: &Path, current: &Path, version: &str) -> Result<PathBuf, Error> {
    use std::ffi::OsStr;
    let mnt = dmg.with_extension("mount");
    let _ = std::fs::create_dir_all(&mnt);
    run_quiet(
        "/usr/bin/hdiutil",
        &[
            OsStr::new("attach"),
            OsStr::new("-nobrowse"),
            OsStr::new("-readonly"),
            OsStr::new("-noautoopen"),
            OsStr::new("-mountpoint"),
            mnt.as_os_str(),
            dmg.as_os_str(),
        ],
    )
    .map_err(|e| Error::Prepare(e.to_string()))?;
    let staged = staged_path(current);
    let copied = (|| -> Result<(), PrepareError> {
        let src = mnt.join("ClipCraft.app");
        check_bundle(&src, version)?;
        let _ = std::fs::remove_dir_all(&staged);
        run_quiet("/usr/bin/ditto", &[src.as_os_str(), staged.as_os_str()])?;
        check_bundle(&staged, version)?;
        run_quiet(
            "/usr/bin/codesign",
            &[
                OsStr::new("--verify"),
                OsStr::new("--strict"),
                staged.as_os_str(),
            ],
        )?;
        // A release-signed copy only takes an update signed the same way (`required_signer`).
        let own = own_requirement();
        check_signer(own, designated_of(&staged).as_deref())?;
        if let Some(requirement) = required_signer(own) {
            // `-R =<text>`: the requirement as text, checked by codesign against the signature.
            let requirement = format!("={requirement}");
            run_quiet(
                "/usr/bin/codesign",
                &[
                    OsStr::new("--verify"),
                    OsStr::new("--strict"),
                    OsStr::new("-R"),
                    OsStr::new(&requirement),
                    staged.as_os_str(),
                ],
            )?;
        }
        Ok(())
    })();
    let _ = run_quiet(
        "/usr/bin/hdiutil",
        &[OsStr::new("detach"), OsStr::new("-force"), mnt.as_os_str()],
    );
    let _ = std::fs::remove_dir(&mnt);
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&staged);
        return Err(Error::Prepare(e.to_string()));
    }
    Ok(staged)
}

/// Linux: copy the AppImage beside `current`, executable.
#[cfg(target_os = "linux")]
fn stage_appimage(file: &Path, current: &Path) -> Result<PathBuf, Error> {
    use std::os::unix::fs::PermissionsExt;
    let staged = staged_path(current);
    let done = (|| -> std::io::Result<()> {
        let _ = std::fs::remove_file(&staged);
        std::fs::copy(file, &staged)?;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))?;
        std::fs::File::open(&staged)?.sync_all()
    })();
    if let Err(e) = done {
        let _ = std::fs::remove_file(&staged);
        return Err(Error::Prepare(e.to_string()));
    }
    Ok(staged)
}

/// Start the swap helper for `current` ← `staged`, detached, to run after we quit.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn start_helper(current: &Path, staged: &Path, app_bundle: bool) -> Result<(), Error> {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    // `sh -c` runs a script fixed at compile time (`helper_script`); the process id and the
    // paths are passed as positional arguments ($1..), never interpolated into the script, so
    // a path cannot add a command.
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(helper_script(launch_line(app_bundle)))
        .arg("clipcraft-update")
        .arg(std::process::id().to_string())
        .arg(current)
        .arg(staged)
        .arg(backup_path(current))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Its own process group: it outlives ClipCraft.
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(|e| Error::Start(e.to_string()))
}

impl Installer for System {
    #[allow(unused_variables, reason = "each system uses its own arguments")]
    fn prepare(&self, kind: Kind, file: &Path, version: &str) -> Result<Prepared, Error> {
        let file = file.to_path_buf();
        match kind {
            #[cfg(target_os = "macos")]
            Kind::Dmg => {
                // Read this copy's signature now, off the UI thread (About asks for it).
                let _ = release_signed();
                let exe = std::env::current_exe().map_err(|e| Error::Prepare(e.to_string()))?;
                let Some(current) = app_bundle_of(&exe) else {
                    return Ok(Prepared::OpenFile {
                        file,
                        why: Manual::NotAnApp,
                    });
                };
                let dir = current.parent().map(Path::to_path_buf).unwrap_or_default();
                if !writable(&dir) {
                    return Ok(Prepared::OpenFile {
                        file,
                        why: Manual::ReadOnly(dir),
                    });
                }
                let staged = stage_app(&file, &current, version)?;
                Ok(Prepared::SwapApp { current, staged })
            }
            #[cfg(target_os = "windows")]
            Kind::NsisSetup => Ok(Prepared::RunInstaller { file }),
            #[cfg(target_os = "linux")]
            Kind::AppImage => {
                let current = own_appimage()
                    .filter(|p| p.is_file())
                    .ok_or_else(|| Error::Prepare("APPIMAGE is not set".into()))?;
                let dir = current.parent().map(Path::to_path_buf).unwrap_or_default();
                if !writable(&dir) {
                    return Err(Error::Prepare(format!("can't write to {}", dir.display())));
                }
                let staged = stage_appimage(&file, &current)?;
                Ok(Prepared::SwapAppImage { current, staged })
            }
            #[cfg(target_os = "linux")]
            Kind::Deb => Ok(Prepared::OpenFile {
                file,
                why: Manual::Deb,
            }),
            #[allow(unreachable_patterns, reason = "the kinds of the other systems")]
            _ => Err(Error::Prepare("not for this system".into())),
        }
    }

    fn hand_off(&self, prepared: &Prepared) -> Result<(), Error> {
        match prepared {
            #[cfg(target_os = "macos")]
            Prepared::SwapApp { current, staged } => {
                // The relaunch that follows never shows the splash (#294).
                crate::startup::note_update_relaunch_now();
                start_helper(current, staged, true)
            }
            #[cfg(target_os = "linux")]
            Prepared::SwapAppImage { current, staged } => {
                crate::startup::note_update_relaunch_now();
                start_helper(current, staged, false)
            }
            #[cfg(target_os = "windows")]
            Prepared::RunInstaller { file } => {
                crate::startup::note_update_relaunch_now();
                std::process::Command::new(file)
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| Error::Start(e.to_string()))
            }
            _ => Err(Error::Start("not for this system".into())),
        }
    }

    fn open_file(&self, file: &Path) -> bool {
        if !file.is_file() {
            return false;
        }
        // Windows: the shell API, not `explorer` from the PATH.
        #[cfg(target_os = "windows")]
        return crate::platform::shell_open(file.as_os_str());
        #[cfg(not(target_os = "windows"))]
        {
            let program = if cfg!(target_os = "macos") {
                "/usr/bin/open"
            } else {
                "xdg-open"
            };
            std::process::Command::new(program)
                .arg(file)
                .spawn()
                .is_ok()
        }
    }

    fn discard(&self, prepared: &Prepared) {
        if let Some(staged) = prepared.staged() {
            if staged.is_dir() {
                let _ = std::fs::remove_dir_all(staged);
            } else {
                let _ = std::fs::remove_file(staged);
            }
        }
    }
}

// ------------------------------------------------------------------ check pictures

/// Check pictures only (CLIPCRAFT_UPDATE=downloading|verifying|ready|manual|install-failed|
/// cancelled): the install phase About shows, with no network. The release itself comes from
/// `update::demo_state("available")`.
pub fn demo_phase(kind: &str) -> Option<Phase> {
    let version = "0.5.0".to_string();
    Some(match kind {
        "downloading" => Phase::Downloading {
            version,
            received: 14 * 1024 * 1024 + 300 * 1024,
            total: Some(38 * 1024 * 1024),
        },
        "verifying" => Phase::Verifying { version },
        "ready" => Phase::Ready {
            version,
            prepared: Prepared::SwapApp {
                current: "/Applications/ClipCraft.app".into(),
                staged: "/Applications/.ClipCraft.app.update".into(),
            },
        },
        "manual" => Phase::Ready {
            version,
            prepared: Prepared::OpenFile {
                file: if cfg!(target_os = "linux") {
                    "/tmp/clipcraft-update-0.5.0/clipcraft_0.5.0_amd64.deb".into()
                } else {
                    "/tmp/clipcraft-update-0.5.0/ClipCraft_0.5.0_universal.dmg".into()
                },
                why: if cfg!(target_os = "linux") {
                    Manual::Deb
                } else {
                    Manual::ReadOnly("/Applications".into())
                },
            },
        },
        "install-failed" => Phase::Failed {
            version,
            error: Error::Mismatch,
        },
        "cancelled" => Phase::Cancelled { version },
        _ => return None,
    })
}

/// The demo release's assets, so the check pictures show "Download and install".
pub fn demo_assets(version: &str) -> Vec<Asset> {
    let base = format!("https://github.com/MurilloMaia/clipcraft/releases/download/v{version}/");
    [
        format!("ClipCraft_{version}_universal.dmg"),
        format!("ClipCraft_{version}_x64-setup.exe"),
        format!("ClipCraft_{version}_x86_64.AppImage"),
        format!("ClipCraft_{version}_aarch64.AppImage"),
        format!("clipcraft_{version}_amd64.deb"),
        format!("clipcraft_{version}_arm64.deb"),
        "SHA256SUMS.txt".to_string(),
        "SHA256SUMS.txt.minisig".to_string(),
    ]
    .into_iter()
    .map(|name| Asset {
        url: format!("{base}{name}"),
        size: 38 * 1024 * 1024,
        name,
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::LazyLock;
    use std::sync::atomic::AtomicUsize;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.into(),
            url: format!(
                "https://github.com/MurilloMaia/clipcraft/releases/download/v0.8.0/{name}"
            ),
            size: 10,
        }
    }

    fn names(list: &[&str]) -> Vec<Asset> {
        list.iter().map(|n| asset(n)).collect()
    }

    /// `codesign -d -r-` output for an ad-hoc copy (0.8 releases) and a local-identity build.
    const ADHOC_DR: &str = r#"cdhash H"9004932cfde84732f2d1d881701185615e6063b2" or cdhash H"8ce42cd7a910c634754982e0241952dbc2355467""#;
    const LOCAL_DR: &str = r#"identifier "io.github.murillomaia.clipcraft" and certificate root = H"da3a780a88c9169ffed3720c5abcaab55bf8588a""#;

    #[test]
    fn reads_the_designated_requirement_from_codesign_output() {
        assert_eq!(
            designated_requirement(&format!("designated => {RELEASE_REQUIREMENT}\n")),
            Some(RELEASE_REQUIREMENT)
        );
        // Ad-hoc: an implicit requirement, printed as a comment.
        assert_eq!(
            designated_requirement(&format!("# designated => {ADHOC_DR}\n")),
            Some(ADHOC_DR)
        );
        assert_eq!(designated_requirement("Executable=/x\n"), None);
        assert_eq!(designated_requirement("designated => \n"), None);
        assert_eq!(designated_requirement(""), None);
    }

    #[test]
    fn the_release_requirement_is_matched_exactly() {
        assert!(is_release_requirement(RELEASE_REQUIREMENT));
        assert!(is_release_requirement(&format!(
            "  {RELEASE_REQUIREMENT}\n"
        )));
        assert!(is_release_requirement(
            &RELEASE_REQUIREMENT.replace(" and ", "  and\t")
        ));
        assert!(!is_release_requirement(ADHOC_DR));
        assert!(!is_release_requirement(LOCAL_DR));
        // Another bundle id with the same certificate, or more alternatives: not ours.
        assert!(!is_release_requirement(&RELEASE_REQUIREMENT.replace(
            "io.github.murillomaia.clipcraft",
            "com.example.other"
        )));
        assert!(!is_release_requirement(&format!(
            "{RELEASE_REQUIREMENT} or {ADHOC_DR}"
        )));
        assert!(!is_release_requirement(""));
        // The pinned certificate is the published one (scripts/package-macos.sh pins its SHA-1).
        assert!(RELEASE_REQUIREMENT.contains(r#"H"41301fbbab6d139c1cedf91ce7f0417ae85ece30""#));
    }

    #[test]
    fn a_release_signed_copy_only_takes_a_release_signed_update() {
        let own = Some(RELEASE_REQUIREMENT);
        assert_eq!(required_signer(own), Some(RELEASE_REQUIREMENT));
        assert_eq!(check_signer(own, Some(RELEASE_REQUIREMENT)), Ok(()));
        for staged in [Some(ADHOC_DR), Some(LOCAL_DR), Some(""), None] {
            let err = check_signer(own, staged).unwrap_err();
            assert!(
                err.to_string().contains("release certificate"),
                "{staged:?}: {err}"
            );
        }
    }

    /// The texts of the macOS preparation errors are the strings they replaced (#281): they end
    /// up in "couldn't install" through `Error::Prepare`.
    #[test]
    fn prepare_errors_read_as_the_strings_they_replaced() {
        assert_eq!(
            PrepareError::InfoPlist("bad".into()).to_string(),
            "Info.plist: bad"
        );
        assert_eq!(
            PrepareError::InfoPlistNotDictionary.to_string(),
            "Info.plist is not a dictionary"
        );
        assert_eq!(
            PrepareError::NotClipCraft("com.example.other".into()).to_string(),
            "not ClipCraft (com.example.other)"
        );
        assert_eq!(
            PrepareError::WrongVersion {
                found: "0.9.0".into(),
                expected: "0.8.0".into()
            }
            .to_string(),
            "version 0.9.0 instead of 0.8.0"
        );
        assert_eq!(
            PrepareError::NoExecutable.to_string(),
            "no Contents/MacOS/clipcraft"
        );
        assert_eq!(
            PrepareError::WrongSigner("no signature".into()).to_string(),
            "it isn't signed with ClipCraft's release certificate, like this copy is (no signature)"
        );
        assert_eq!(
            PrepareError::Tool {
                program: "/usr/bin/ditto".into(),
                detail: "No such file".into()
            }
            .to_string(),
            "/usr/bin/ditto: No such file"
        );
    }

    /// `check_signer` names what it found, and `check_bundle` says which of its checks failed.
    #[test]
    fn the_checks_return_the_error_for_what_they_found() {
        let own = Some(RELEASE_REQUIREMENT);
        assert_eq!(
            check_signer(own, None),
            Err(PrepareError::WrongSigner("no signature".into()))
        );
        assert_eq!(
            check_signer(own, Some(ADHOC_DR)),
            Err(PrepareError::WrongSigner(ADHOC_DR.into()))
        );
        let tmp = tmp_dir("bundle-errors");
        let app = tmp.join("ClipCraft.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        assert!(matches!(
            check_bundle(&app, "0.8.0"),
            Err(PrepareError::InfoPlist(_))
        ));
        let write = |id: &str, v: &str| {
            let mut d = plist::Dictionary::new();
            d.insert("CFBundleIdentifier".into(), id.into());
            d.insert("CFBundleShortVersionString".into(), v.into());
            plist::Value::Dictionary(d)
                .to_file_xml(app.join("Contents/Info.plist"))
                .unwrap();
        };
        write("com.example.other", "0.8.0");
        assert_eq!(
            check_bundle(&app, "0.8.0"),
            Err(PrepareError::NotClipCraft("com.example.other".into()))
        );
        write(BUNDLE_ID, "0.9.0");
        assert_eq!(
            check_bundle(&app, "0.8.0"),
            Err(PrepareError::WrongVersion {
                found: "0.9.0".into(),
                expected: "0.8.0".into()
            })
        );
        write(BUNDLE_ID, "0.8.0");
        assert_eq!(check_bundle(&app, "0.8.0"), Err(PrepareError::NoExecutable));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn other_copies_keep_todays_check() {
        // Ad-hoc (0.8 and CI builds), the local identity, unsigned or unreadable: no requirement,
        // so they can move to a release-signed version, or to anything that passes --verify.
        for own in [Some(ADHOC_DR), Some(LOCAL_DR), None] {
            assert_eq!(required_signer(own), None, "{own:?}");
            for staged in [
                Some(RELEASE_REQUIREMENT),
                Some(ADHOC_DR),
                Some(LOCAL_DR),
                None,
            ] {
                assert_eq!(check_signer(own, staged), Ok(()), "{own:?} -> {staged:?}");
            }
        }
    }

    /// The same requirement is pinned in the packaging script and the workflow.
    #[test]
    fn the_release_requirement_is_pinned_in_the_packaging_too() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("scripts/package-macos.sh")).unwrap();
        assert!(
            script.contains(&format!("RELEASE_REQUIREMENT='{RELEASE_REQUIREMENT}'")),
            "scripts/package-macos.sh"
        );
        assert!(script.contains("RELEASE_CERT_SHA1=\"41301FBBAB6D139C1CEDF91CE7F0417AE85ECE30\""));
        let workflow = std::fs::read_to_string(root.join(".github/workflows/package.yml")).unwrap();
        // Line by line: a Windows checkout may have CRLF line endings.
        let line = format!("RELEASE_REQUIREMENT: {RELEASE_REQUIREMENT}");
        assert!(
            workflow.lines().any(|l| l.trim() == line),
            ".github/workflows/package.yml"
        );
    }

    /// Today's names, as cargo-packager and package-macos.sh write them.
    const TODAY: &[&str] = &[
        "ClipCraft_0.8.0_universal.dmg",
        "ClipCraft_0.8.0_x64-setup.exe",
        "ClipCraft_0.8.0_x86_64.AppImage",
        "clipcraft_0.8.0_amd64.deb",
        "SHA256SUMS.txt",
        "SHA256SUMS.txt.minisig",
    ];

    fn pick(list: &[&str], kind: Kind, arch: Arch) -> Option<String> {
        pick_asset(&names(list), Target { kind, arch }).map(|a| a.name.clone())
    }

    #[test]
    fn picks_todays_asset_names() {
        let t = |k, a| pick(TODAY, k, a);
        assert_eq!(
            t(Kind::Dmg, Arch::Aarch64).as_deref(),
            Some("ClipCraft_0.8.0_universal.dmg")
        );
        assert_eq!(
            t(Kind::Dmg, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0_universal.dmg")
        );
        assert_eq!(
            t(Kind::NsisSetup, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0_x64-setup.exe")
        );
        assert_eq!(
            t(Kind::AppImage, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0_x86_64.AppImage")
        );
        assert_eq!(
            t(Kind::Deb, Arch::X86_64).as_deref(),
            Some("clipcraft_0.8.0_amd64.deb")
        );
        // No ARM build is published: nothing, never the Intel one.
        assert_eq!(t(Kind::NsisSetup, Arch::Aarch64), None);
        assert_eq!(t(Kind::AppImage, Arch::Aarch64), None);
        assert_eq!(t(Kind::Deb, Arch::Aarch64), None);
        assert_eq!(
            pick_sums(&names(TODAY)).map(|a| a.name.as_str()),
            Some("SHA256SUMS.txt")
        );
        let all = names(TODAY);
        assert_eq!(
            pick_sig(&all, pick_sums(&all).unwrap()).map(|a| a.name.as_str()),
            Some("SHA256SUMS.txt.minisig")
        );
    }

    /// A release also carries the installers under names without the version, for the
    /// website's `releases/latest/download/` links (scripts/release-assets.sh). No copy of the
    /// app may take one of those: it still picks the versioned file, on every system.
    #[test]
    fn the_website_copies_are_never_picked() {
        const COPIES: &[&str] = &[
            "Install-ClipCraft-macOS.dmg",
            "Install-ClipCraft-Windows-x64.exe",
            "Install-ClipCraft-Linux-x86_64.AppImage",
            "Install-ClipCraft-Linux-amd64.deb",
        ];
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("scripts/release-assets.sh")).unwrap();
        for copy in COPIES {
            assert!(
                script.contains(&format!("\"{copy}\"")),
                "{copy} in release-assets.sh"
            );
        }
        for kind in [Kind::Dmg, Kind::NsisSetup, Kind::AppImage, Kind::Deb] {
            for arch in [Arch::X86_64, Arch::Aarch64, Arch::Other] {
                assert_eq!(pick(COPIES, kind, arch), None);
                // Copies listed first or last: the versioned file wins either way.
                let first: Vec<&str> = COPIES.iter().chain(TODAY).copied().collect();
                let last: Vec<&str> = TODAY.iter().chain(COPIES).copied().collect();
                assert_eq!(pick(&first, kind, arch), pick(TODAY, kind, arch));
                assert_eq!(pick(&last, kind, arch), pick(TODAY, kind, arch));
            }
        }
    }

    /// Copies that don't know about signatures (0.8.0, 0.8.1: the same `pick_asset` and
    /// `pick_sums` as here) never take `SHA256SUMS.txt.minisig` for an installer or for the
    /// checksums, so a signed release still installs there as before.
    #[test]
    fn the_signature_is_never_taken_for_another_file() {
        let sig = ["SHA256SUMS.txt.minisig"];
        for kind in [Kind::Dmg, Kind::NsisSetup, Kind::AppImage, Kind::Deb] {
            for arch in [Arch::X86_64, Arch::Aarch64, Arch::Other] {
                assert_eq!(pick(&sig, kind, arch), None);
            }
        }
        assert_eq!(pick_sums(&names(&sig)), None);
        // The signature of another file isn't this one's.
        let other = names(&["SHA256SUMS.txt", "SHA256SUMS.minisig", "sums.txt.minisig"]);
        assert_eq!(pick_sig(&other, &other[0]), None);
    }

    #[test]
    fn asset_names_are_matched_tolerantly() {
        // Per-processor disk images, other spellings and cases.
        let list = [
            "ClipCraft_0.8.0_aarch64.dmg",
            "ClipCraft_0.8.0_x86_64.dmg",
            "clipcraft-0.8.0-arm64-setup.exe",
            "CLIPCRAFT_0.8.0_X64_SETUP.EXE",
            "clipcraft-0.8.0-arm64.AppImage",
            "clipcraft_0.8.0_arm64.deb",
        ];
        assert_eq!(
            pick(&list, Kind::Dmg, Arch::Aarch64).as_deref(),
            Some("ClipCraft_0.8.0_aarch64.dmg")
        );
        assert_eq!(
            pick(&list, Kind::Dmg, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0_x86_64.dmg")
        );
        assert_eq!(
            pick(&list, Kind::NsisSetup, Arch::Aarch64).as_deref(),
            Some("clipcraft-0.8.0-arm64-setup.exe")
        );
        assert_eq!(
            pick(&list, Kind::NsisSetup, Arch::X86_64).as_deref(),
            Some("CLIPCRAFT_0.8.0_X64_SETUP.EXE")
        );
        assert_eq!(
            pick(&list, Kind::AppImage, Arch::Aarch64).as_deref(),
            Some("clipcraft-0.8.0-arm64.AppImage")
        );
        assert_eq!(
            pick(&list, Kind::Deb, Arch::Aarch64).as_deref(),
            Some("clipcraft_0.8.0_arm64.deb")
        );
        // The universal image beats a per-processor one; one with no processor word is the last
        // choice.
        let list = [
            "ClipCraft_0.8.0.dmg",
            "ClipCraft_0.8.0_aarch64.dmg",
            "ClipCraft_0.8.0_universal.dmg",
        ];
        assert_eq!(
            pick(&list, Kind::Dmg, Arch::Aarch64).as_deref(),
            Some("ClipCraft_0.8.0_universal.dmg")
        );
        assert_eq!(
            pick(&list[..2], Kind::Dmg, Arch::Aarch64).as_deref(),
            Some("ClipCraft_0.8.0_aarch64.dmg")
        );
        assert_eq!(
            pick(&list[..2], Kind::Dmg, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0.dmg")
        );
        assert_eq!(
            pick(&["ClipCraft_0.8.0.AppImage"], Kind::AppImage, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0.AppImage")
        );
    }

    #[test]
    fn odd_asset_names_are_never_picked() {
        for bad in [
            "Other_0.8.0_universal.dmg",
            "ClipCraft_0.8.0_universal.dmg.sig",
            "ClipCraft_0.8.0_x64.exe.zip",
            "ClipCraft_0.8.0_x64.msi",
            "../ClipCraft_0.8.0_universal.dmg",
            "ClipCraft/../x_universal.dmg",
            ".ClipCraft_universal.dmg",
            "ClipCraft 0.8.0 universal.dmg",
            "ClipCraft_0.8.0_universal.dmg\u{0}",
        ] {
            assert_eq!(pick(&[bad], Kind::Dmg, Arch::Aarch64), None, "{bad}");
            assert_eq!(pick(&[bad], Kind::NsisSetup, Arch::X86_64), None, "{bad}");
        }
        // A universal AppImage or .deb doesn't exist: never taken as "this processor".
        assert_eq!(
            pick(
                &["ClipCraft_universal.AppImage"],
                Kind::AppImage,
                Arch::X86_64
            ),
            None
        );
        assert!(
            !installable(
                &Release {
                    version: "0.8.0".into(),
                    url: String::new(),
                    notes: String::new(),
                    assets: names(&TODAY[..4])
                },
                Some(Target {
                    kind: Kind::Dmg,
                    arch: Arch::Aarch64
                })
            ),
            "no checksums, no install"
        );
        assert!(
            !installable(
                &Release {
                    version: "0.8.0".into(),
                    url: String::new(),
                    notes: String::new(),
                    assets: names(&TODAY[..5])
                },
                Some(Target {
                    kind: Kind::Dmg,
                    arch: Arch::Aarch64
                })
            ),
            "checksums without a signature, no install"
        );
        assert!(installable(
            &Release {
                version: "0.8.0".into(),
                url: String::new(),
                notes: String::new(),
                assets: names(TODAY)
            },
            Some(Target {
                kind: Kind::Dmg,
                arch: Arch::Aarch64
            })
        ));
        assert!(
            !installable(
                &Release {
                    version: "0.8.0".into(),
                    url: String::new(),
                    notes: String::new(),
                    assets: names(TODAY)
                },
                None
            ),
            "built from source"
        );
    }

    #[test]
    fn how_this_copy_was_installed() {
        let tmp = tmp_dir("kind");
        let image = tmp.join("ClipCraft.AppImage");
        std::fs::write(&image, b"x").unwrap();
        let bin = Path::new("/usr/bin/clipcraft");
        let other = Path::new("/home/me/clipcraft/target/release/clipcraft");
        assert_eq!(kind_for("macos", None, other, false), Some(Kind::Dmg));
        assert_eq!(
            kind_for("windows", None, other, false),
            Some(Kind::NsisSetup)
        );
        assert_eq!(
            kind_for("linux", Some(&image), other, true),
            Some(Kind::AppImage)
        );
        assert_eq!(
            kind_for("linux", Some(&tmp.join("gone")), bin, true),
            Some(Kind::Deb)
        );
        assert_eq!(
            kind_for("linux", None, bin, false),
            None,
            "a /usr/bin copy dpkg doesn't know"
        );
        assert_eq!(
            kind_for("linux", None, other, true),
            None,
            "built from source"
        );
        assert_eq!(kind_for("freebsd", None, other, false), None);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn appimage_is_ours_only_from_inside_its_mount() {
        let tmp = tmp_dir("own-appimage");
        let mount = tmp.join(".mount_ClipCrXYZ");
        std::fs::create_dir_all(mount.join("usr/bin")).unwrap();
        let inside = mount.join("usr/bin/clipcraft");
        std::fs::write(&inside, b"x").unwrap();
        let image = tmp.join("ClipCraft.AppImage");
        let ours = |exe: &Path, appdir: Option<&Path>| {
            own_appimage_from(Some(image.clone()), appdir.map(Path::to_path_buf), exe)
        };
        assert_eq!(ours(&inside, Some(&mount)), Some(image.clone()));
        // Started from another application's AppImage: its variables are inherited.
        let other_mount = tmp.join(".mount_TerminXYZ");
        std::fs::create_dir_all(&other_mount).unwrap();
        let deb = Path::new("/usr/bin/clipcraft");
        assert_eq!(ours(deb, Some(&other_mount)), None, ".deb copy");
        assert_eq!(ours(&inside, Some(&other_mount)), None, "another mount");
        assert_eq!(ours(&inside, None), None, "$APPDIR missing");
        assert_eq!(ours(&inside, Some(Path::new("relative"))), None);
        assert_eq!(ours(&mount, Some(&mount)), None, "the mount itself");
        // A sibling folder whose name only starts the same is not inside.
        let sibling = tmp.join(".mount_ClipCrXYZ2/clipcraft");
        assert_eq!(ours(&sibling, Some(&mount)), None);
        assert_eq!(own_appimage_from(None, Some(mount.clone()), &inside), None);
        assert_eq!(
            own_appimage_from(Some(PathBuf::new()), Some(mount.clone()), &inside),
            None
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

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

    #[test]
    fn only_https_to_githubs_hosts() {
        let real = Net::REAL;
        for ok in [
            "https://github.com/MurilloMaia/clipcraft/releases/download/v0.8.0/x.dmg",
            "https://objects.githubusercontent.com/github-production-release-asset/1/2?x=y",
            "https://release-assets.githubusercontent.com/github-production-release-asset/1/2",
            "https://GitHub.com:443/x",
        ] {
            assert!(allowed_url(ok, &real), "{ok}");
        }
        for bad in [
            "http://github.com/x",
            "https://github.com.evil.example/x",
            "https://evil.example/github.com",
            "https://user@github.com/x",
            "https://github.com:8443/x",
            "https://api.github.com/x",
            "ftp://github.com/x",
            "file:///etc/passwd",
            "/relative/path",
            "http://127.0.0.1:8080/x",
            "",
        ] {
            assert!(!allowed_url(bad, &real), "{bad}");
        }
        assert!(allowed_url("http://127.0.0.1:8080/x", &local()));
        assert!(!allowed_url("http://localhost:8080/x", &local()));
    }

    #[test]
    fn phases_move_one_way_at_a_time() {
        let shared: Shared = Default::default();
        assert!(!shared.lock_or_recover().phase.busy());
        let flag = begin(&shared, "0.8.0").expect("starts");
        assert!(begin(&shared, "0.8.0").is_none(), "one download at a time");
        cancel(&shared);
        assert!(
            flag.load(Ordering::Relaxed),
            "Cancel reaches the running download"
        );
        // A finished (or failed, or cancelled) download can start again, with a fresh flag.
        for end in [
            Phase::Cancelled {
                version: "0.8.0".into(),
            },
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::Offline,
            },
            Phase::Ready {
                version: "0.8.0".into(),
                prepared: Prepared::RunInstaller { file: "x".into() },
            },
        ] {
            set(&shared, end);
            let again = begin(&shared, "0.8.0").expect("again");
            assert!(!again.load(Ordering::Relaxed));
        }
        // Cancel outside a download changes nothing.
        set(
            &shared,
            Phase::Verifying {
                version: "0.8.0".into(),
            },
        );
        let flag = shared.lock_or_recover().cancel.clone();
        cancel(&shared);
        assert!(!flag.load(Ordering::Relaxed));
        // Restart only from Ready, and only for an update that restarts.
        let fake = Fake::default();
        assert!(hand_off(&shared, &fake).is_err());
        set(
            &shared,
            Phase::Ready {
                version: "0.8.0".into(),
                prepared: Prepared::OpenFile {
                    file: "x.deb".into(),
                    why: Manual::Deb,
                },
            },
        );
        assert!(
            hand_off(&shared, &fake).is_err(),
            "a .deb is opened, not restarted into"
        );
        assert_eq!(fake.handed.load(Ordering::Relaxed), 0);
        let ready = Prepared::SwapAppImage {
            current: "a".into(),
            staged: ".a.update".into(),
        };
        set(
            &shared,
            Phase::Ready {
                version: "0.8.0".into(),
                prepared: ready.clone(),
            },
        );
        assert!(hand_off(&shared, &fake).is_ok());
        assert_eq!(
            shared.lock_or_recover().phase,
            Phase::Restarting {
                version: "0.8.0".into()
            }
        );
        assert!(shared.lock_or_recover().phase.busy());
        // A helper that won't start: the staged copy goes, and the phase says why.
        let broken = Fake {
            fail_hand_off: true,
            ..Fake::default()
        };
        set(
            &shared,
            Phase::Ready {
                version: "0.8.0".into(),
                prepared: ready.clone(),
            },
        );
        assert_eq!(hand_off(&shared, &broken), Err(Error::Start("no".into())));
        assert_eq!(broken.discarded.load(Ordering::Relaxed), 1);
        assert!(matches!(
            shared.lock_or_recover().phase,
            Phase::Failed { .. }
        ));
        // Quitting without restarting removes the staged copy; while restarting it stays.
        let fake = Fake::default();
        set(
            &shared,
            Phase::Ready {
                version: "0.8.0".into(),
                prepared: ready,
            },
        );
        forget_unused(&shared, &fake);
        assert_eq!(fake.discarded.load(Ordering::Relaxed), 1);
        set(
            &shared,
            Phase::Restarting {
                version: "0.8.0".into(),
            },
        );
        forget_unused(&shared, &fake);
        assert_eq!(fake.discarded.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn mac_bundle_and_helper_pieces() {
        assert_eq!(
            app_bundle_of(Path::new(
                "/Applications/ClipCraft.app/Contents/MacOS/clipcraft"
            )),
            Some(PathBuf::from("/Applications/ClipCraft.app"))
        );
        assert_eq!(
            app_bundle_of(Path::new("/Users/me/clipcraft/target/release/clipcraft")),
            None
        );
        assert_eq!(
            app_bundle_of(Path::new("/x/Contents/MacOS/clipcraft")),
            None
        );
        assert_eq!(
            staged_path(Path::new("/Applications/ClipCraft.app")),
            PathBuf::from("/Applications/.ClipCraft.app.update")
        );
        assert_eq!(
            backup_path(Path::new("/home/me/Apps/ClipCraft.AppImage")),
            PathBuf::from("/home/me/Apps/.ClipCraft.AppImage.previous")
        );
        // The helper takes the paths as arguments and puts the old copy back when the swap fails.
        let s = helper_script(launch_line(true));
        assert!(!s.contains("$0"), "never a script file to remove (sh -c)");
        assert!(s.contains(r#"pid="$1"; current="$2"; staged="$3"; backup="$4""#));
        assert!(s.contains(r#"mv "$backup" "$current""#));
        assert!(s.contains(r#"open "$current""#));
        assert!(!s.contains("/Applications"));
        assert!(helper_script(launch_line(false)).contains(r#"nohup "$current""#));
        // Info.plist checks: identifier and version.
        let tmp = tmp_dir("bundle");
        let app = tmp.join("ClipCraft.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/clipcraft"), b"bin").unwrap();
        let info = |id: &str, v: &str| {
            let mut d = plist::Dictionary::new();
            d.insert("CFBundleIdentifier".into(), id.into());
            d.insert("CFBundleShortVersionString".into(), v.into());
            plist::Value::Dictionary(d)
                .to_file_xml(app.join("Contents/Info.plist"))
                .unwrap();
        };
        info(BUNDLE_ID, "0.8.0");
        assert_eq!(check_bundle(&app, "0.8.0"), Ok(()));
        assert!(check_bundle(&app, "0.9.0").is_err(), "another version");
        info("com.example.other", "0.8.0");
        assert!(check_bundle(&app, "0.8.0").is_err(), "another app");
        assert!(writable(&tmp));
        assert!(!writable(&tmp.join("missing")));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The real helper swaps two folders after the "app" quits, and starts the new one; when
    /// the staged copy can't be moved in, the old one is put back. Runs `/bin/sh` on temporary
    /// folders only.
    #[cfg(unix)]
    #[test]
    fn the_helper_swaps_and_puts_back() {
        let tmp = tmp_dir("helper");
        let current = tmp.join("ClipCraft.app");
        let staged = staged_path(&current);
        let backup = backup_path(&current);
        std::fs::create_dir_all(&current).unwrap();
        std::fs::write(current.join("v"), "old").unwrap();
        std::fs::create_dir_all(&staged).unwrap();
        std::fs::write(staged.join("v"), "new").unwrap();
        let launched = tmp.join("launched");
        // As `start_helper` runs it: `/bin/sh -c <script> clipcraft-update <args>`.
        let helper = |script: &str, staged: &Path, quiet: bool| {
            std::process::Command::new("/bin/sh")
                .arg("-c")
                .arg(script)
                .arg("clipcraft-update")
                .arg(pid_of_ended().to_string())
                .arg(&current)
                .arg(staged)
                .arg(&backup)
                .stderr(if quiet {
                    std::process::Stdio::null()
                } else {
                    std::process::Stdio::inherit()
                })
                .status()
                .unwrap()
        };
        let st = helper(
            &helper_script(&format!("echo \"$current\" > '{}'", launched.display())),
            &staged,
            false,
        );
        assert!(st.success());
        assert_eq!(std::fs::read_to_string(current.join("v")).unwrap(), "new");
        assert!(!staged.exists() && !backup.exists());
        assert_eq!(
            std::fs::read_to_string(&launched).unwrap().trim(),
            current.display().to_string()
        );
        // No staged copy (it was discarded): nothing moves, the current copy starts.
        let st = helper(&helper_script("true"), &staged, false);
        assert!(st.success());
        assert_eq!(std::fs::read_to_string(current.join("v")).unwrap(), "new");
        // The staged copy can't be moved in (it sits in a folder that can't be written, so
        // `mv` can't take it out): the old copy is put back. Root can move it anyway, so this
        // part is skipped as root (the Linux check in Docker).
        let root = std::process::Command::new("id")
            .arg("-u")
            .output()
            .map(|o| o.stdout.starts_with(b"0\n"))
            .unwrap_or(true);
        if !root {
            use std::os::unix::fs::PermissionsExt;
            let locked = tmp.join("locked");
            let stuck = locked.join("ClipCraft.app");
            std::fs::create_dir_all(&stuck).unwrap();
            std::fs::write(stuck.join("v"), "newer").unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
            let st = helper(&helper_script("true"), &stuck, true);
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert!(st.success());
            assert_eq!(
                std::fs::read_to_string(current.join("v")).unwrap(),
                "new",
                "put back"
            );
            assert!(!backup.exists());
            assert!(stuck.exists(), "the stuck copy stays where it was");
            // A leftover backup that can't be removed (its folder is locked): no swap at all,
            // the current copy stays where it is (mv would otherwise move it inside).
            let keep = backup.join("inner");
            std::fs::create_dir_all(keep.join("x")).unwrap();
            std::fs::set_permissions(&keep, std::fs::Permissions::from_mode(0o555)).unwrap();
            let st = helper(&helper_script("true"), &staged_again(&staged), true);
            std::fs::set_permissions(&keep, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert!(st.success());
            assert_eq!(
                std::fs::read_to_string(current.join("v")).unwrap(),
                "new",
                "untouched"
            );
            assert_eq!(
                std::fs::read_to_string(staged.join("v")).unwrap(),
                "newest",
                "the staged copy waits"
            );
            let _ = std::fs::remove_dir_all(&backup);
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A process id that has just ended (it stands in for ClipCraft having quit).
    #[cfg(unix)]
    fn pid_of_ended() -> u32 {
        let mut p = std::process::Command::new("/bin/sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        let pid = p.id();
        p.wait().unwrap();
        pid
    }

    /// Stage a fresh "newest" copy at `staged` again.
    #[cfg(unix)]
    fn staged_again(staged: &Path) -> PathBuf {
        std::fs::create_dir_all(staged).unwrap();
        std::fs::write(staged.join("v"), "newest").unwrap();
        staged.to_path_buf()
    }

    /// The download folder is made fresh, private (0700 on Unix), and never one that is already
    /// there (someone else's, on a shared temp folder).
    #[test]
    fn the_download_folder_is_private_and_new() {
        let tmp = tmp_dir("private");
        let d = tmp.join("dl");
        private_dir(&d).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&d).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700);
        }
        assert!(private_dir(&d).is_err(), "already there: refused");
        #[cfg(unix)]
        {
            let link = tmp.join("link");
            std::os::unix::fs::symlink(&d, &link).unwrap();
            assert!(private_dir(&link).is_err(), "a link: refused");
        }
        // Two jobs never share a folder name, and the name isn't just the version.
        let r = Release {
            version: "0.8.0".into(),
            url: String::new(),
            notes: String::new(),
            assets: Vec::new(),
        };
        let t = Target {
            kind: Kind::NsisSetup,
            arch: Arch::X86_64,
        };
        let a = Job::new(r.clone(), t).dir;
        let b = Job::new(r, t).dir;
        assert_ne!(a, b);
        assert_ne!(a, std::env::temp_dir().join("clipcraft-update-0.8.0"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ---------------------------------------------------------------- signatures

    /// Test keys, made for this test run (never the real ones, which are not in the repo).
    static TEST_KEY: LazyLock<minisign::KeyPair> =
        LazyLock::new(|| minisign::KeyPair::generate_unencrypted_keypair().unwrap());
    static OTHER_KEY: LazyLock<minisign::KeyPair> =
        LazyLock::new(|| minisign::KeyPair::generate_unencrypted_keypair().unwrap());

    const SIG_PATH: &str = "/dl/SHA256SUMS.txt.minisig";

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

    // ---------------------------------------------------------------- the pipeline

    fn local() -> Net {
        Net {
            local_http: true,
            connect: Duration::from_secs(5),
            per_read: Duration::from_secs(2),
            total: Duration::from_secs(20),
        }
    }

    fn tmp_dir(tag: &str) -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!(
            "clipcraft-install-test-{}-{tag}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A fake installer: records what it was asked, never touches the system.
    #[derive(Default)]
    struct Fake {
        prepared: AtomicUsize,
        handed: AtomicUsize,
        discarded: AtomicUsize,
        fail_prepare: bool,
        fail_hand_off: bool,
        manual: bool,
    }

    impl Installer for Fake {
        fn prepare(&self, kind: Kind, file: &Path, _version: &str) -> Result<Prepared, Error> {
            self.prepared.fetch_add(1, Ordering::Relaxed);
            assert!(
                file.is_file(),
                "only a verified, finished file is handed on"
            );
            if self.fail_prepare {
                return Err(Error::Prepare("mount failed".into()));
            }
            Ok(if self.manual || kind == Kind::Deb {
                Prepared::OpenFile {
                    file: file.to_path_buf(),
                    why: Manual::Deb,
                }
            } else {
                Prepared::RunInstaller {
                    file: file.to_path_buf(),
                }
            })
        }
        fn hand_off(&self, _p: &Prepared) -> Result<(), Error> {
            self.handed.fetch_add(1, Ordering::Relaxed);
            if self.fail_hand_off {
                Err(Error::Start("no".into()))
            } else {
                Ok(())
            }
        }
        fn open_file(&self, _file: &Path) -> bool {
            true
        }
        fn discard(&self, _p: &Prepared) {
            self.discarded.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A fake GitHub on 127.0.0.1: answers each path from `routes` (status line, headers, body),
    /// as many requests as come. `{base}` in a header is replaced by the server's address.
    ///
    /// A route for `/dl/SHA256SUMS.txt` without one for its `.minisig` gets a valid signature
    /// from the test key ([`test_sign`], version 0.8.0), as every release has.
    fn fake_server(mut routes: Vec<(&'static str, String, Vec<u8>)>) -> String {
        let sums = routes
            .iter()
            .find(|(p, _, _)| *p == "/dl/SHA256SUMS.txt")
            .map(|(_, _, body)| body.clone());
        if let Some(sums) = sums
            && !routes.iter().any(|(p, _, _)| *p == SIG_PATH)
        {
            let sig = test_sign(&TEST_KEY, &sums, &comment("SHA256SUMS.txt", "0.8.0"));
            routes.push((SIG_PATH, "200 OK".into(), sig.into_bytes()));
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let b2 = base.clone();
        std::thread::spawn(move || {
            for sock in listener.incoming() {
                let Ok(mut sock) = sock else { return };
                let routes = routes.clone();
                let base = b2.clone();
                std::thread::spawn(move || {
                    let mut head = Vec::new();
                    let mut buf = [0u8; 1024];
                    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                        match sock.read(&mut buf) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => head.extend_from_slice(&buf[..n]),
                        }
                    }
                    let head = String::from_utf8_lossy(&head).into_owned();
                    let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
                    let Some((_, status_headers, body)) =
                        routes.iter().find(|(p, _, _)| *p == path)
                    else {
                        let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    };
                    let sh = status_headers.replace("{base}", &base);
                    if sh == "SLOW" {
                        // Half the body, then silence.
                        let _ = sock.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                        let _ = sock.write_all(&body[..body.len() / 2]);
                        std::thread::sleep(Duration::from_secs(4));
                        return;
                    }
                    let mut resp = format!(
                        "HTTP/1.1 {sh}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .into_bytes();
                    resp.extend_from_slice(body);
                    // Big bodies in chunks, so Cancel can land in between.
                    for chunk in resp.chunks(16 * 1024) {
                        if sock.write_all(chunk).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        base
    }

    fn sha(bytes: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(bytes);
        let mut s = [0u8; 32];
        s.copy_from_slice(&h.finalize());
        to_hex(&s)
    }

    /// A release on `base` with the installer `name` (`size` as published) and SHA256SUMS.txt.
    fn job(base: &str, dir: &Path, name: &str, size: u64, kind: Kind) -> Job {
        Job {
            release: Release {
                version: "0.8.0".into(),
                url: String::new(),
                notes: String::new(),
                assets: vec![
                    Asset {
                        name: name.into(),
                        url: format!("{base}/dl/{name}"),
                        size,
                    },
                    Asset {
                        name: "SHA256SUMS.txt".into(),
                        url: format!("{base}/dl/SHA256SUMS.txt"),
                        size: 0,
                    },
                    Asset {
                        name: "SHA256SUMS.txt.minisig".into(),
                        url: format!("{base}{SIG_PATH}"),
                        size: 0,
                    },
                ],
            },
            target: Target {
                kind,
                arch: Arch::X86_64,
            },
            dir: dir.to_path_buf(),
            net: local(),
            keys: vec![public_key(&TEST_KEY)],
        }
    }

    fn run_job(job: &Job, fake: &Fake) -> Phase {
        let shared: Shared = Default::default();
        let cancel = begin(&shared, "0.8.0").unwrap();
        run(job, fake, &shared, &cancel, &|| {});
        shared.lock_or_recover().phase.clone()
    }

    const SETUP: &str = "ClipCraft_0.8.0_x64-setup.exe";

    #[test]
    fn downloads_verifies_and_prepares() {
        let payload: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let sums = format!("{}  {SETUP}\n{SUM_A}  other.dmg\n", sha(&payload));
        let base = fake_server(vec![
            // GitHub's redirect from the release link to its asset host.
            (
                "/dl/ClipCraft_0.8.0_x64-setup.exe",
                "302 Found\r\nLocation: {base}/asset/1".into(),
                vec![],
            ),
            ("/asset/1", "200 OK".into(), payload.clone()),
            ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
        ]);
        let dir = tmp_dir("ok");
        let fake = Fake::default();
        let phase = run_job(
            &job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup),
            &fake,
        );
        let Phase::Ready {
            version,
            prepared: Prepared::RunInstaller { file },
        } = phase
        else {
            panic!("{phase:?}")
        };
        assert_eq!(version, "0.8.0");
        assert_eq!(file, dir.join(SETUP));
        assert_eq!(
            std::fs::read(&file).unwrap(),
            payload,
            "the verified file is kept for the installer"
        );
        assert!(!dir.join(format!("{SETUP}.part")).exists());
        assert_eq!(fake.prepared.load(Ordering::Relaxed), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_mismatch_is_deleted_and_never_installed() {
        let payload = b"pretend installer".to_vec();
        let sums = format!("{SUM_A}  {SETUP}\n");
        let base = fake_server(vec![
            (
                "/dl/ClipCraft_0.8.0_x64-setup.exe",
                "200 OK".into(),
                payload.clone(),
            ),
            ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
        ]);
        let dir = tmp_dir("mismatch");
        let fake = Fake::default();
        let phase = run_job(
            &job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup),
            &fake,
        );
        assert_eq!(
            phase,
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::Mismatch
            }
        );
        assert_eq!(fake.prepared.load(Ordering::Relaxed), 0, "never handed on");
        assert!(!dir.exists(), "the download is gone");
    }

    #[test]
    fn no_checksum_no_download() {
        // The sums file lists other files only: the installer is never even requested (the
        // fake server doesn't know its path, so asking would end in 404, not NoChecksum).
        let base = fake_server(vec![(
            "/dl/SHA256SUMS.txt",
            "200 OK".into(),
            format!("{SUM_A}  other.dmg\n").into_bytes(),
        )]);
        let dir = tmp_dir("nosum");
        let fake = Fake::default();
        let phase = run_job(&job(&base, &dir, SETUP, 10, Kind::NsisSetup), &fake);
        assert_eq!(
            phase,
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::NoChecksum
            }
        );
        assert!(!dir.exists());
        // No SHA256SUMS.txt in the release at all.
        let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        j.release.assets.truncate(1);
        assert_eq!(
            run_job(&j, &fake),
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::NoChecksum
            }
        );
        // The sums file is missing on the server (404).
        let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        j.release.assets[1].url = format!("{base}/dl/gone.txt");
        assert_eq!(
            run_job(&j, &fake),
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::Refused(404)
            }
        );
        // No installer for this system.
        let j = job(&base, &dir, SETUP, 10, Kind::AppImage);
        assert_eq!(
            run_job(&j, &fake),
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::NoAsset
            }
        );
        // Conflicting sums.
        let base = fake_server(vec![(
            "/dl/SHA256SUMS.txt",
            "200 OK".into(),
            format!("{SUM_A}  {SETUP}\n{}  {SETUP}\n", SUM_A.replace('9', "8")).into_bytes(),
        )]);
        let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        assert_eq!(
            run_job(&j, &fake),
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::BadSums
            }
        );
        // The checksums of another release (another tag folder): refused before any download.
        let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        j.release.assets[1].url = format!("{base}/other/SHA256SUMS.txt");
        assert_eq!(
            run_job(&j, &fake),
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::BadHost
            }
        );
        // A link that isn't a release download (say, an edited settings.json): refused.
        let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        j.release.assets[0].url = format!("https://github.com/someone/else/raw/main/{SETUP}");
        assert_eq!(
            run_job(&j, &fake),
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::BadHost
            }
        );
        assert_eq!(fake.prepared.load(Ordering::Relaxed), 0);
    }

    /// Checksums without a valid signature by a built-in key are never read, and the installer
    /// is never requested (the fake server doesn't know its path: asking would end in 404).
    #[test]
    fn unsigned_checksums_no_download() {
        let sums = format!("{SUM_A}  {SETUP}\n").into_bytes();
        let failed = |error| Phase::Failed {
            version: "0.8.0".into(),
            error,
        };
        let fake = Fake::default();
        let dir = tmp_dir("unsigned");
        let serve = |sig: Option<String>| {
            let mut routes = vec![("/dl/SHA256SUMS.txt", "200 OK".into(), sums.clone())];
            routes.push(match sig {
                Some(sig) => (SIG_PATH, "200 OK".into(), sig.into_bytes()),
                // Listed in the release, but gone from the server.
                None => (SIG_PATH, "404 Not Found".into(), vec![]),
            });
            fake_server(routes)
        };
        // The release lists no signature.
        let base = serve(None);
        let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        j.release.assets.truncate(2);
        assert_eq!(run_job(&j, &fake), failed(Error::Unsigned));
        // It lists one, but it isn't there.
        let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        assert_eq!(run_job(&j, &fake), failed(Error::Unsigned));
        // Signed by a key the app doesn't know.
        let other = test_sign(&OTHER_KEY, &sums, &comment("SHA256SUMS.txt", "0.8.0"));
        let base = serve(Some(other));
        let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        assert_eq!(
            run_job(&j, &fake),
            failed(Error::BadSignature(SigError::UnknownKey))
        );
        // Signed for another version (an older release's file and signature, reused).
        let old = test_sign(&TEST_KEY, &sums, &comment("SHA256SUMS.txt", "0.7.0"));
        let base = serve(Some(old));
        let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        assert_eq!(
            run_job(&j, &fake),
            failed(Error::BadSignature(SigError::WrongVersion))
        );
        // A good signature of other checksums.
        let elsewhere = test_sign(
            &TEST_KEY,
            format!("{SUM_A}  other.dmg\n").as_bytes(),
            &comment("SHA256SUMS.txt", "0.8.0"),
        );
        let base = serve(Some(elsewhere));
        let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        assert_eq!(
            run_job(&j, &fake),
            failed(Error::BadSignature(SigError::Invalid))
        );
        // Garbage.
        let base = serve(Some("not a signature".into()));
        let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        assert_eq!(
            run_job(&j, &fake),
            failed(Error::BadSignature(SigError::Unreadable))
        );
        // The signature from another release's folder: refused before any download.
        let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        j.release.assets[2].url = format!("{base}/other{SIG_PATH}");
        assert_eq!(run_job(&j, &fake), failed(Error::BadHost));
        // The real keys don't know the test key.
        let base = serve(Some(test_sign(
            &TEST_KEY,
            &sums,
            &comment("SHA256SUMS.txt", "0.8.0"),
        )));
        let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
        j.keys = SIGNING_KEYS.iter().map(ToString::to_string).collect();
        assert_eq!(
            run_job(&j, &fake),
            failed(Error::BadSignature(SigError::UnknownKey))
        );
        assert_eq!(fake.prepared.load(Ordering::Relaxed), 0);
        assert!(!dir.exists());
    }

    #[test]
    fn wrong_sizes_and_hosts_are_refused() {
        let payload = vec![7u8; 5000];
        let sums = format!("{}  {SETUP}\n", sha(&payload));
        let base = fake_server(vec![
            (
                "/dl/ClipCraft_0.8.0_x64-setup.exe",
                "200 OK".into(),
                payload.clone(),
            ),
            (
                "/dl/SHA256SUMS.txt",
                "200 OK".into(),
                sums.clone().into_bytes(),
            ),
        ]);
        let fake = Fake::default();
        let dir = tmp_dir("size");
        // The release says another size.
        let phase = run_job(&job(&base, &dir, SETUP, 4000, Kind::NsisSetup), &fake);
        assert_eq!(
            phase,
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::WrongSize
            }
        );
        assert!(!dir.exists());
        // Bigger than the limit.
        let phase = run_job(
            &job(&base, &dir, SETUP, MAX_INSTALLER + 1, Kind::NsisSetup),
            &fake,
        );
        assert_eq!(
            phase,
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::WrongSize
            }
        );
        // A redirect away from the allowed hosts.
        let base = fake_server(vec![
            (
                "/dl/ClipCraft_0.8.0_x64-setup.exe",
                "302 Found\r\nLocation: http://localhost:1/evil".into(),
                vec![],
            ),
            (
                "/dl/SHA256SUMS.txt",
                "200 OK".into(),
                sums.clone().into_bytes(),
            ),
        ]);
        let phase = run_job(&job(&base, &dir, SETUP, 5000, Kind::NsisSetup), &fake);
        assert_eq!(
            phase,
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::BadHost
            }
        );
        // A redirect loop.
        let base = fake_server(vec![
            (
                "/dl/ClipCraft_0.8.0_x64-setup.exe",
                "302 Found\r\nLocation: {base}/dl/ClipCraft_0.8.0_x64-setup.exe".into(),
                vec![],
            ),
            ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
        ]);
        let phase = run_job(&job(&base, &dir, SETUP, 5000, Kind::NsisSetup), &fake);
        assert_eq!(
            phase,
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::BadHost
            }
        );
        // The real network rules refuse the fake server's plain http outright.
        let mut j = job(&base, &dir, SETUP, 5000, Kind::NsisSetup);
        j.net = Net::REAL;
        assert_eq!(
            run_job(&j, &fake),
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::BadHost
            }
        );
        assert_eq!(fake.prepared.load(Ordering::Relaxed), 0);
        assert!(!dir.exists());
    }

    #[test]
    fn a_stalled_download_times_out_and_cleans_up() {
        let payload = vec![1u8; 100_000];
        let sums = format!("{}  {SETUP}\n", sha(&payload));
        let base = fake_server(vec![
            (
                "/dl/ClipCraft_0.8.0_x64-setup.exe",
                "SLOW".into(),
                payload.clone(),
            ),
            ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
        ]);
        let dir = tmp_dir("slow");
        let mut j = job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup);
        j.net.per_read = Duration::from_millis(300);
        let fake = Fake::default();
        let started = std::time::Instant::now();
        let phase = run_job(&j, &fake);
        assert!(
            matches!(
                &phase,
                Phase::Failed {
                    error: Error::Timeout | Error::Offline,
                    ..
                }
            ),
            "{phase:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "{:?}",
            started.elapsed()
        );
        assert!(!dir.exists(), "the partial file is gone");
    }

    #[test]
    fn cancel_stops_and_deletes_the_partial_file() {
        let payload = vec![3u8; 4 * 1024 * 1024];
        let sums = format!("{}  {SETUP}\n", sha(&payload));
        let base = fake_server(vec![
            (
                "/dl/ClipCraft_0.8.0_x64-setup.exe",
                "200 OK".into(),
                payload.clone(),
            ),
            ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
        ]);
        let dir = tmp_dir("cancel");
        let j = job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup);
        let shared: Shared = Default::default();
        let flag = begin(&shared, "0.8.0").unwrap();
        // Press Cancel once the first progress arrives.
        let s2 = shared.clone();
        let seen = Arc::new(AtomicBool::new(false));
        let seen2 = seen.clone();
        let part = dir.join(format!("{SETUP}.part"));
        let notify = move || {
            let phase = s2.lock_or_recover().phase.clone();
            if let Phase::Downloading { received, .. } = phase
                && received > 0
            {
                seen2.store(true, Ordering::Relaxed);
                cancel(&s2);
            }
        };
        let fake = Fake::default();
        run(&j, &fake, &shared, &flag, &notify);
        assert!(seen.load(Ordering::Relaxed), "it was downloading");
        assert_eq!(
            shared.lock_or_recover().phase,
            Phase::Cancelled {
                version: "0.8.0".into()
            }
        );
        assert!(!part.exists() && !dir.exists(), "nothing left behind");
        assert_eq!(fake.prepared.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_failed_preparation_leaves_nothing() {
        let payload = b"setup".to_vec();
        let sums = format!("{}  {SETUP}\n", sha(&payload));
        let base = fake_server(vec![
            (
                "/dl/ClipCraft_0.8.0_x64-setup.exe",
                "200 OK".into(),
                payload.clone(),
            ),
            ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
        ]);
        let dir = tmp_dir("prep");
        let fake = Fake {
            fail_prepare: true,
            ..Fake::default()
        };
        let phase = run_job(
            &job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup),
            &fake,
        );
        assert_eq!(
            phase,
            Phase::Failed {
                version: "0.8.0".into(),
                error: Error::Prepare("mount failed".into())
            }
        );
        assert!(!dir.exists());
        // A .deb ends ready to open, not to restart.
        let deb = "clipcraft_0.8.0_amd64.deb";
        let base = fake_server(vec![
            (
                "/dl/clipcraft_0.8.0_amd64.deb",
                "200 OK".into(),
                payload.clone(),
            ),
            (
                "/dl/SHA256SUMS.txt",
                "200 OK".into(),
                format!("{}  {deb}\n", sha(&payload)).into_bytes(),
            ),
        ]);
        let phase = run_job(
            &job(&base, &dir, deb, payload.len() as u64, Kind::Deb),
            &Fake::default(),
        );
        let Phase::Ready { prepared, .. } = phase else {
            panic!("{phase:?}")
        };
        assert!(!prepared.restarts());
        assert_eq!(
            prepared,
            Prepared::OpenFile {
                file: dir.join(deb),
                why: Manual::Deb
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_picture_phases() {
        for k in [
            "downloading",
            "verifying",
            "ready",
            "manual",
            "install-failed",
            "cancelled",
        ] {
            assert!(demo_phase(k).is_some(), "{k}");
        }
        assert!(demo_phase("available").is_none());
        let r = Release {
            version: "0.5.0".into(),
            url: String::new(),
            notes: String::new(),
            assets: demo_assets("0.5.0"),
        };
        for kind in [Kind::Dmg, Kind::NsisSetup, Kind::AppImage, Kind::Deb] {
            assert!(
                installable(
                    &r,
                    Some(Target {
                        kind,
                        arch: Arch::X86_64
                    })
                ),
                "{kind:?}"
            );
        }
    }
}
