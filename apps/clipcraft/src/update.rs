//! "Is there a newer ClipCraft?" (#74).
//!
//! Once a day (and when asked from About or the tray menu) a background thread sends one HTTPS
//! GET to this repository's GitHub Releases (`RELEASES_URL`, chosen in #73) and compares the
//! latest published tag with the running version. The request carries no personal data: its
//! User-Agent is the app name, version and system only, like `ClipCraft/0.5.0 (macOS)`.
//!
//! The repository is public, so no token is needed (and none is ever shipped). The API answers
//! 404 when no release is published yet, so 404 means "nothing published yet", never an error. Anything else that goes wrong (403, rate limits,
//! offline, timeouts, garbage) is "couldn't check": a small line in About after a check you asked
//! for, and nothing at all after an automatic one. There are never pop-ups.
//!
//! Downloading and installing is `update_install` (#75); this module only reads the release,
//! including its assets (the installers and `SHA256SUMS.txt`).

use crate::store::{Store, now_secs};
use crate::sync::LockExt;
use eframe::egui;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Where the latest published release is read from. One place, so it can move later.
pub const RELEASES_URL: &str = "https://api.github.com/repos/MurilloMaia/clipcraft/releases/latest";

/// The longest one check may take, from connecting to the last byte.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// Automatic checks: at most one in this many seconds.
pub const CHECK_EVERY_SECS: u64 = 24 * 60 * 60;

/// The first automatic check waits this long after start-up, so it never slows the start.
const STARTUP_DELAY: Duration = Duration::from_secs(20);

/// How often the background thread looks at the clock between checks.
const WAKE_EVERY: Duration = Duration::from_secs(10 * 60);

/// More than this is not a release description: the answer is refused.
const MAX_BODY: u64 = 1024 * 1024;

/// The version this copy of ClipCraft is.
pub fn running_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The only header that says anything about the computer: `ClipCraft/0.5.0 (macOS)`.
pub fn user_agent() -> String {
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    format!("ClipCraft/{} ({os})", running_version())
}

// The record of a newer release (and its files) is what `settings.json` keeps: plain data, in
// `clipcraft-model`.
pub use clipcraft_model::update::{Asset, Release};
// The checks of the answer (decide, the version rule, the links): `crates/clipcraft-update`.
pub use clipcraft_update::{
    Failure, Outcome, decide, is_newer, is_release_download, is_release_page, parse_version,
};

/// Where the update check stands in this session (shared with the background thread).
#[derive(Clone, Debug, Default)]
pub struct State {
    pub checking: bool,
    /// The last check's result (None: none finished since start-up).
    pub last: Option<Outcome>,
    /// The last check was asked for (About or the tray), not automatic.
    pub manual: bool,
    /// When the last check finished (seconds since 1970).
    pub finished_at: u64,
}

impl State {
    /// The newer release to point at, if any: this session's answer, or the one remembered
    /// from an earlier check (`known`, from settings).
    pub fn available<'a>(&'a self, known: Option<&'a Release>) -> Option<&'a Release> {
        match &self.last {
            Some(Outcome::Available(r)) => Some(r),
            // A later answer said otherwise.
            Some(Outcome::UpToDate | Outcome::NoInfo) => None,
            _ => known.filter(|r| is_newer(&r.version, running_version())),
        }
    }
}

pub type Shared = Arc<Mutex<State>>;

/// What the network answered, before it is read.
#[derive(Debug, PartialEq, Eq)]
pub enum Fetched {
    Body(Vec<u8>),
    Status(u16),
    Failed(Failure),
}

/// One GET with only our User-Agent (and the Accept header GitHub asks for), `timeout` in all.
pub fn fetch(url: &str, timeout: Duration) -> Fetched {
    let tls = ureq::tls::TlsConfig::builder();
    // macOS and Windows: the system's own TLS (see apps/clipcraft/Cargo.toml). Linux: rustls.
    #[cfg(not(target_os = "linux"))]
    let tls = tls.provider(ureq::tls::TlsProvider::NativeTls);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .user_agent(user_agent())
        .max_redirects(3)
        // A redirect may never leave https (the tests' fake feed is plain http on 127.0.0.1).
        .https_only(url.starts_with("https://"))
        .tls_config(tls.build())
        .build()
        .into();
    let resp = agent
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call();
    let mut resp = match resp {
        Ok(r) => r,
        Err(e) => return Fetched::Failed(failure_of(&e)),
    };
    let status = resp.status().as_u16();
    if status != 200 {
        return Fetched::Status(status);
    }
    match resp.body_mut().with_config().limit(MAX_BODY).read_to_vec() {
        Ok(b) => Fetched::Body(b),
        Err(ureq::Error::BodyExceedsLimit(_)) => Fetched::Failed(Failure::BadData),
        Err(e) => Fetched::Failed(failure_of(&e)),
    }
}

fn failure_of(e: &ureq::Error) -> Failure {
    match e {
        ureq::Error::Timeout(_) => Failure::Timeout,
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::TimedOut => Failure::Timeout,
        ureq::Error::StatusCode(c) => Failure::Refused(*c),
        _ => Failure::Offline,
    }
}

/// From what the network answered to what About shows.
pub fn outcome_of(fetched: Fetched, current: &str) -> Outcome {
    match fetched {
        Fetched::Body(b) => decide(&b, current),
        Fetched::Status(404) => Outcome::NoInfo,
        Fetched::Status(c) => Outcome::Failed(Failure::Refused(c)),
        Fetched::Failed(f) => Outcome::Failed(f),
    }
}

/// Check `url` now, on this thread.
pub fn check(url: &str, current: &str, timeout: Duration) -> Outcome {
    outcome_of(fetch(url, timeout), current)
}

/// Is an automatic check due at `now`, with the last one at `last` (0: never)? Never when the
/// setting is off. A clock set back past the last check counts as due, or it would wait for
/// the clock to catch up.
pub fn due(enabled: bool, last: u64, now: u64) -> bool {
    enabled && (last == 0 || now < last || now - last >= CHECK_EVERY_SECS)
}

/// Mark a check as started. False when one is already running.
fn begin(shared: &Shared, manual: bool) -> bool {
    let mut s = shared.lock_or_recover();
    if s.checking {
        // A click while an automatic check runs makes its result count as asked for.
        s.manual |= manual;
        return false;
    }
    s.checking = true;
    s.manual = manual;
    true
}

/// Record a finished check: in this session's state, and the time and any newer release in
/// settings (so the quiet indicator is still there after a restart).
pub fn finish(shared: &Shared, store: &Mutex<Store>, outcome: Outcome, now: u64) {
    {
        let mut st = store.lock_or_recover();
        match &outcome {
            Outcome::Available(r) => st.settings.update_known = Some(r.clone()),
            Outcome::UpToDate | Outcome::NoInfo => st.settings.update_known = None,
            // Couldn't say: what we knew stays.
            Outcome::Failed(_) => {}
        }
        st.touch();
    }
    let mut s = shared.lock_or_recover();
    s.checking = false;
    s.last = Some(outcome);
    s.finished_at = now;
}

/// Run one check on the calling thread (which is never the UI thread).
fn run(shared: &Shared, store: &Mutex<Store>, ctx: &egui::Context, manual: bool) {
    if !begin(shared, manual) {
        return;
    }
    {
        // The time of the attempt, so an offline start doesn't retry every few minutes.
        let mut st = store.lock_or_recover();
        st.settings.update_last_check = now_secs();
        st.touch();
    }
    ctx.request_repaint();
    let outcome = check(RELEASES_URL, running_version(), TIMEOUT);
    finish(shared, store, outcome, now_secs());
    ctx.request_repaint();
}

/// "Check for updates" (About, tray): check now, in the background.
pub fn check_now(shared: Shared, store: Arc<Mutex<Store>>, ctx: egui::Context) {
    let _ = std::thread::Builder::new()
        .name("update-check".into())
        .spawn(move || run(&shared, &store, &ctx, true));
}

/// The automatic check: a background thread that wakes now and then and checks when `due`.
pub fn spawn_scheduler(shared: Shared, store: Arc<Mutex<Store>>, ctx: egui::Context) {
    let _ = std::thread::Builder::new()
        .name("update-schedule".into())
        .spawn(move || {
            std::thread::sleep(STARTUP_DELAY);
            loop {
                let (enabled, last) = {
                    let s = store.lock_or_recover();
                    (s.settings.check_updates, s.settings.update_last_check)
                };
                if due(enabled, last, now_secs()) {
                    run(&shared, &store, &ctx, false);
                }
                std::thread::sleep(WAKE_EVERY);
            }
        });
}

/// Check pictures only (CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking): the state
/// About and the indicators show, without any network.
pub fn demo_state(kind: &str) -> Option<State> {
    let last = match kind {
        "available" => Some(Outcome::Available(Release {
            version: "0.5.0".into(),
            url: "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0".into(),
            notes: "### Added\n- Check for a new version: once a day, or from About and the tray menu.\n- A small dot on Settings when a new version is out.\n\n### Fixed\n- The pop-up keeps its place on a second screen.".into(),
            assets: crate::update_install::demo_assets("0.5.0"),
        })),
        "none" => Some(Outcome::UpToDate),
        "failed" => Some(Outcome::Failed(Failure::Offline)),
        "noinfo" => Some(Outcome::NoInfo),
        "checking" => None,
        _ => return None,
    };
    Some(State {
        checking: kind == "checking",
        last,
        manual: true,
        finished_at: now_secs().saturating_sub(120),
    })
}

#[cfg(test)]
mod tests;
