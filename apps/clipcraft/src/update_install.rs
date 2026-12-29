//! "Download and install" a newer ClipCraft (#75), after the update check (`update`, #74) found
//! one.
//!
//! The steps, on a background thread (`start`), each one able to fail without touching the
//! running copy:
//!
//! 1. **Pick the files** from the release's assets ([`pick_asset`], one table in `clipcraft-update`): the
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
// What decides which file is downloaded and whether it is trusted: `crates/clipcraft-update`.
pub use clipcraft_update::{
    Arch, Kind, Net, SIGNING_KEYS, SigError, Target, allowed_url, expected_sum, installable,
    parse_sums, pick_asset, pick_sig, pick_sums, verify_sums,
};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The biggest installer we download (today's are 10–40 MB).
pub const MAX_INSTALLER: u64 = 512 * 1024 * 1024;

/// The biggest checksum file we read.
const MAX_SUMS: u64 = 64 * 1024;

/// The biggest signature file we read (a minisign signature is about 300 bytes).
const MAX_SIG: u64 = 4 * 1024;

/// Redirects followed per download (GitHub uses one: github.com → its asset host).
const MAX_REDIRECTS: usize = 5;

/// The macOS bundle identifier (`apps/clipcraft/Cargo.toml`, `[package.metadata.packager]`).
#[cfg(any(target_os = "macos", test))]
const BUNDLE_ID: &str = "io.github.murillomaia.clipcraft";

/// The publisher's bundle identifier, which macOS releases move to after 0.24.0 (the App Store
/// plan, #475). An update with it is taken only when it is signed with
/// the team's Developer ID ([`DEVELOPER_ID_REQUIREMENT_NEW`]), never self-signed or ad-hoc.
#[cfg(any(target_os = "macos", test))]
const NEW_BUNDLE_ID: &str = "br.com.zairon.clipcraft";

// ------------------------------------------------------------------ which file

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
    #[error("it isn't signed by ClipCraft's publisher, like this copy is ({0})")]
    WrongSigner(String),
    /// A system tool couldn't be started or said no (`run_quiet`): its path, and what it said.
    #[error("{program}: {detail}")]
    Tool { program: String, detail: String },
}

/// macOS: is `app` a ClipCraft bundle of `version` (its Info.plist says so)? Gives its bundle
/// identifier, one of [`BUNDLE_ID`] and [`NEW_BUNDLE_ID`].
#[cfg(any(target_os = "macos", test))]
fn check_bundle(app: &Path, version: &str) -> Result<&'static str, PrepareError> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist"))
        .map_err(|e| PrepareError::InfoPlist(e.to_string()))?;
    let dict = info
        .as_dictionary()
        .ok_or(PrepareError::InfoPlistNotDictionary)?;
    let get = |k: &str| dict.get(k).and_then(plist::Value::as_string).unwrap_or("");
    let Some(id) = [BUNDLE_ID, NEW_BUNDLE_ID]
        .into_iter()
        .find(|id| *id == get("CFBundleIdentifier"))
    else {
        return Err(PrepareError::NotClipCraft(
            get("CFBundleIdentifier").to_string(),
        ));
    };
    if get("CFBundleShortVersionString") != version {
        return Err(PrepareError::WrongVersion {
            found: get("CFBundleShortVersionString").to_string(),
            expected: version.to_string(),
        });
    }
    if !app.join("Contents/MacOS/clipcraft").is_file() {
        return Err(PrepareError::NoExecutable);
    }
    Ok(id)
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

/// macOS: the designated requirement codesign derives for ClipCraft signed with a Developer ID
/// Application certificate of the publisher's team, `7G847XD5U2` (#55; a team id appears in
/// every signature it makes, it is not a secret): issued by Apple for Developer ID, to that
/// team. `codesign -d -r-` prints it with `/* exists */` comments and may leave the team id
/// unquoted; [`requirement_words`] ignores both.
#[cfg(any(target_os = "macos", test))]
pub const DEVELOPER_ID_REQUIREMENT: &str = r#"identifier "io.github.murillomaia.clipcraft" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = "7G847XD5U2""#;

/// [`DEVELOPER_ID_REQUIREMENT`] for the publisher's bundle identifier, [`NEW_BUNDLE_ID`]: the
/// same team, the same Apple-issued Developer ID certificate. There is no self-signed
/// counterpart: a copy with the new identifier is a Developer ID copy or nothing.
#[cfg(any(target_os = "macos", test))]
pub const DEVELOPER_ID_REQUIREMENT_NEW: &str = r#"identifier "br.com.zairon.clipcraft" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = "7G847XD5U2""#;

/// The words of a requirement, without `/* … */` comments and quotes, so two spellings of the
/// same requirement compare equal: runs of white space, comments and quoting don't count,
/// anything else does.
#[cfg(any(target_os = "macos", test))]
fn requirement_words(dr: &str) -> Vec<String> {
    let mut text = String::with_capacity(dr.len());
    let mut rest = dr;
    while let Some(start) = rest.find("/*") {
        text.push_str(&rest[..start]);
        text.push(' ');
        rest = rest[start..]
            .find("*/")
            .map_or("", |end| &rest[start + end + 2..]);
    }
    text.push_str(rest);
    text.replace('"', "")
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// Is `dr` the release requirement?
#[cfg(any(target_os = "macos", test))]
fn is_release_requirement(dr: &str) -> bool {
    requirement_words(dr) == requirement_words(RELEASE_REQUIREMENT)
}

/// Is `dr` the Developer ID requirement of ClipCraft's team, under either bundle identifier?
#[cfg(any(target_os = "macos", test))]
fn is_developer_id_requirement(dr: &str) -> bool {
    let words = requirement_words(dr);
    words == requirement_words(DEVELOPER_ID_REQUIREMENT)
        || words == requirement_words(DEVELOPER_ID_REQUIREMENT_NEW)
}

/// Who signed a published copy of ClipCraft, read from its designated requirement.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Signer {
    /// The project's self-signed release certificate (releases from 0.8.2 on).
    Project,
    /// A Developer ID Application certificate of the publisher's team (#55), under either
    /// bundle identifier.
    DeveloperId,
}

#[cfg(any(target_os = "macos", test))]
impl Signer {
    fn of(dr: &str) -> Option<Self> {
        if is_release_requirement(dr) {
            Some(Self::Project)
        } else if is_developer_id_requirement(dr) {
            Some(Self::DeveloperId)
        } else {
            None
        }
    }

    /// Does a copy signed this way take an update whose designated requirement is `staged`?
    /// A project-signed copy also takes Developer ID, so releases can move to Developer ID;
    /// a Developer ID copy never goes back.
    fn accepts(self, staged: &str) -> bool {
        match (self, Self::of(staged)) {
            (Self::Project, Some(_)) | (Self::DeveloperId, Some(Self::DeveloperId)) => true,
            (_, _) => false,
        }
    }

    /// The requirement `codesign --verify -R` checks the staged copy against: what
    /// [`Self::accepts`] allows.
    fn requirement(self) -> String {
        match self {
            Self::Project => format!(
                "({RELEASE_REQUIREMENT}) or ({DEVELOPER_ID_REQUIREMENT}) or ({DEVELOPER_ID_REQUIREMENT_NEW})"
            ),
            Self::DeveloperId => {
                format!("({DEVELOPER_ID_REQUIREMENT}) or ({DEVELOPER_ID_REQUIREMENT_NEW})")
            }
        }
    }
}

/// How a staged update must be signed, given this copy's own designated requirement (`None`:
/// unsigned, or it couldn't be read).
///
/// - This copy is a release, signed with the project certificate or with Developer ID: the
///   update must be a release too ([`Signer::accepts`]), so an update can never replace it with
///   an ad-hoc or otherwise signed one.
/// - Anything else (ad-hoc releases up to 0.8, ad-hoc CI builds from main, a copy built with the
///   local identity, an unsigned one): only `codesign --verify --strict`, as before. Such a copy
///   can't keep its permissions across an update anyway, and this is how it moves on to a
///   release.
#[cfg(any(target_os = "macos", test))]
fn required_signer(own: Option<&str>) -> Option<Signer> {
    own.and_then(Signer::of)
}

/// The decision of [`required_signer`] applied to the staged app's designated requirement.
/// (`stage_app` also has `codesign` check the staged app against the requirement itself; this
/// catches the wrong signer with a clear message first.)
#[cfg(any(target_os = "macos", test))]
fn check_signer(own: Option<&str>, staged: Option<&str>) -> Result<(), PrepareError> {
    match required_signer(own) {
        None => Ok(()),
        Some(signer) if staged.is_some_and(|dr| signer.accepts(dr)) => Ok(()),
        Some(_) => Err(PrepareError::WrongSigner(
            staged.unwrap_or("no signature").to_string(),
        )),
    }
}

/// The publisher's bundle identifier goes with its Developer ID signature and nothing else, for
/// every copy (a release, or a local or ad-hoc build alike): a staged app whose Info.plist says
/// [`NEW_BUNDLE_ID`] must be signed with [`DEVELOPER_ID_REQUIREMENT_NEW`], and one that says
/// [`BUNDLE_ID`] must not carry that signature. `id` is what [`check_bundle`] found.
#[cfg(any(target_os = "macos", test))]
fn check_identity(id: &str, staged: Option<&str>) -> Result<(), PrepareError> {
    let new_signature = staged
        .is_some_and(|dr| requirement_words(dr) == requirement_words(DEVELOPER_ID_REQUIREMENT_NEW));
    if (id == NEW_BUNDLE_ID) == new_signature {
        Ok(())
    } else {
        Err(PrepareError::WrongSigner(
            staged.unwrap_or("no signature").to_string(),
        ))
    }
}

/// The requirement `codesign --verify -R` checks a staged app against, or None for only
/// `--verify --strict`: a copy with the publisher's identifier must carry its Developer ID
/// signature, whoever this copy is; otherwise what [`required_signer`] asks.
#[cfg(any(target_os = "macos", test))]
fn staged_requirement(id: &str, signer: Option<Signer>) -> Option<String> {
    if id == NEW_BUNDLE_ID {
        Some(DEVELOPER_ID_REQUIREMENT_NEW.to_owned())
    } else {
        signer.map(Signer::requirement)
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

/// Is this copy a release, signed with the project's certificate or with Developer ID? Then
/// an update must be a release too, and macOS should keep its
/// paste permission and keychain access across an update (About says so). Always false off
/// macOS. The first call on macOS runs `codesign` once; [`Installer::prepare`] makes it on the
/// background thread, before About asks.
pub fn release_signed() -> bool {
    #[cfg(target_os = "macos")]
    {
        required_signer(own_requirement()).is_some()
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
        let id = check_bundle(&src, version)?;
        let _ = std::fs::remove_dir_all(&staged);
        run_quiet("/usr/bin/ditto", &[src.as_os_str(), staged.as_os_str()])?;
        if check_bundle(&staged, version)? != id {
            return Err(PrepareError::NotClipCraft(id.to_string()));
        }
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
        let staged_dr = designated_of(&staged);
        check_signer(own, staged_dr.as_deref())?;
        check_identity(id, staged_dr.as_deref())?;
        if let Some(requirement) = staged_requirement(id, required_signer(own)) {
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
mod tests;
