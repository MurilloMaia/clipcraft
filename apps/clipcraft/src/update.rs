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
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Where the latest published release is read from. One place, so it can move later.
pub const RELEASES_URL: &str = "https://api.github.com/repos/MurilloMaia/clipcraft/releases/latest";

/// The only pages "Open the release page" ever opens: this repository's, on github.com.
const RELEASE_PAGES: &str = "https://github.com/MurilloMaia/clipcraft/releases/";

/// Is `url` one of this repository's release pages (https, github.com)? Anything else, even
/// from GitHub's answer or a hand-edited settings.json, is never opened. Like
/// `is_release_download`, no `%` (a browser decodes `%2e%2e` into `..` and leaves the
/// repository), `?` or `#`.
pub fn is_release_page(url: &str) -> bool {
    url.strip_prefix(RELEASE_PAGES).is_some_and(|rest| {
        !rest.is_empty() && !rest.contains(['\\', '@', ' ', '?', '#', '%']) && !rest.contains("..")
    })
}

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

/// Release notes kept for About (and in settings.json, while the update is pending).
const MAX_NOTES: usize = 6000;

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

/// The only links an asset is ever downloaded from: this repository's release downloads, on
/// github.com (GitHub then redirects to its own asset host, checked by `update_install`).
const RELEASE_DOWNLOADS: &str = "https://github.com/MurilloMaia/clipcraft/releases/download/";

/// Is `url` one of this repository's release downloads (`…/download/<tag>/<file>`)?
pub fn is_release_download(url: &str) -> bool {
    url.strip_prefix(RELEASE_DOWNLOADS).is_some_and(|rest| {
        !rest.contains(['\\', '@', ' ', '?', '#', '%'])
            && !rest.contains("..")
            && rest.split_once('/').is_some_and(|(tag, file)| {
                !tag.is_empty() && !file.is_empty() && !file.contains('/')
            })
    })
}

/// More assets than this is not a ClipCraft release: the rest are ignored.
const MAX_ASSETS: usize = 64;

/// Why a check couldn't say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// No connection: offline, the name didn't resolve, the connection was refused.
    Offline,
    /// No answer in time.
    Timeout,
    /// The server said no (403, 429 rate limits, 5xx, …).
    Refused(u16),
    /// The answer wasn't a release we can read.
    BadData,
}

/// What one check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Available(Release),
    UpToDate,
    /// 404: nothing is published where we look (yet). Not an error.
    NoInfo,
    Failed(Failure),
}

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

/// "v0.5.0" / "0.5.0" → a version. Anything else → None.
pub fn parse_version(tag: &str) -> Option<semver::Version> {
    let t = tag.trim();
    let t = t
        .strip_prefix('v')
        .or_else(|| t.strip_prefix('V'))
        .unwrap_or(t);
    let mut v = semver::Version::parse(t).ok()?;
    // Build metadata ("+build.5") never makes a version newer.
    v.build = semver::BuildMetadata::EMPTY;
    Some(v)
}

/// Is `latest` worth telling someone running `current` about? Only when it is higher, and a
/// pre-release only to someone who is already running a pre-release. Malformed: never.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (Some(l), Some(c)) = (parse_version(latest), parse_version(current)) else {
        return false;
    };
    if !l.pre.is_empty() && c.pre.is_empty() {
        return false;
    }
    l > c
}

/// The fields of GitHub's release object that we read.
#[derive(Deserialize)]
struct ReleaseJson {
    tag_name: String,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    /// Read one by one, so one odd asset doesn't hide the release.
    #[serde(default)]
    assets: Vec<serde_json::Value>,
}

/// The assets worth keeping: a name, a link on this repository's release downloads, a size.
fn read_assets(list: &[serde_json::Value]) -> Vec<Asset> {
    list.iter()
        .filter_map(|a| {
            let name = a.get("name")?.as_str()?;
            let url = a.get("browser_download_url")?.as_str()?;
            let size = a
                .get("size")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            (!name.is_empty() && name.len() <= 200 && is_release_download(url)).then(|| Asset {
                name: name.to_string(),
                url: url.to_string(),
                size,
            })
        })
        .take(MAX_ASSETS)
        .collect()
}

/// Shorten to `max` characters, at a line end when there is one near.
fn shorten(text: &str, max: usize) -> String {
    let text = text.replace("\r\n", "\n");
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    let cut = match cut.rfind('\n') {
        Some(i) if i > max / 2 => cut[..i].to_string(),
        _ => cut,
    };
    format!("{}\n…", cut.trim_end())
}

/// Read GitHub's answer for `releases/latest` and decide, for someone running `current`.
pub fn decide(body: &[u8], current: &str) -> Outcome {
    let Ok(r) = serde_json::from_slice::<ReleaseJson>(body) else {
        return Outcome::Failed(Failure::BadData);
    };
    let Some(v) = parse_version(&r.tag_name) else {
        return Outcome::Failed(Failure::BadData);
    };
    // A draft is not published; the API doesn't hand them out without a token anyway.
    if r.draft {
        return Outcome::NoInfo;
    }
    let running_pre = parse_version(current).is_some_and(|c| !c.pre.is_empty());
    if r.prerelease && !running_pre {
        return Outcome::UpToDate;
    }
    if !is_newer(&v.to_string(), current) {
        return Outcome::UpToDate;
    }
    // Only this repository's release page is ever opened from here.
    let url = r
        .html_url
        .filter(|u| is_release_page(u))
        .unwrap_or_default();
    Outcome::Available(Release {
        version: v.to_string(),
        url,
        notes: shorten(r.body.as_deref().unwrap_or(""), MAX_NOTES),
        assets: read_assets(&r.assets),
    })
}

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
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn versions_compare_as_semver() {
        assert!(is_newer("v0.5.0", "0.4.1"), "newer");
        assert!(is_newer("0.4.10", "0.4.9"), "numbers, not text");
        assert!(is_newer("v1.0.0", "0.99.99"));
        assert!(!is_newer("v0.4.1", "0.4.1"), "same");
        assert!(!is_newer("v0.4.0", "0.4.1"), "older");
        assert!(
            !is_newer("v0.4.1+build.9", "0.4.1"),
            "build metadata doesn't count"
        );
        // Pre-releases: only for someone already on one.
        assert!(!is_newer("v0.5.0-beta.1", "0.4.1"));
        assert!(is_newer("v0.5.0-beta.2", "0.5.0-beta.1"));
        assert!(
            is_newer("v0.5.0", "0.5.0-rc.1"),
            "the release after its own release candidate"
        );
        assert!(!is_newer("v0.5.0-rc.1", "0.5.0"));
        // Malformed: never an update.
        for bad in [
            "",
            "latest",
            "v1",
            "v1.2",
            "1.2.3.4",
            "v 1.2.3",
            "nightly-2026-11-25",
            "vv1.2.3",
        ] {
            assert!(!is_newer(bad, "0.4.1"), "{bad:?}");
        }
        assert!(
            !is_newer("v9.9.9", "garbage"),
            "can't tell what is running: say nothing"
        );
        assert_eq!(
            parse_version("V0.5.0").map(|v| v.to_string()).as_deref(),
            Some("0.5.0")
        );
    }

    fn release(tag: &str) -> String {
        serde_json::json!({
            "tag_name": tag,
            "name": format!("ClipCraft {tag}"),
            "html_url": format!("https://github.com/MurilloMaia/clipcraft/releases/tag/{tag}"),
            "body": "### Added\r\n- Something new",
            "draft": false,
            "prerelease": false,
            "assets": [],
        })
        .to_string()
    }

    #[test]
    fn reads_githubs_release() {
        let got = decide(release("v0.5.0").as_bytes(), "0.4.1");
        let Outcome::Available(r) = got else {
            panic!("{got:?}")
        };
        assert_eq!(r.version, "0.5.0");
        assert_eq!(
            r.url,
            "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0"
        );
        assert_eq!(r.notes, "### Added\n- Something new");
        assert_eq!(
            decide(release("v0.4.1").as_bytes(), "0.4.1"),
            Outcome::UpToDate
        );
        assert_eq!(
            decide(release("v0.3.0").as_bytes(), "0.4.1"),
            Outcome::UpToDate
        );
        assert_eq!(
            decide(release("v0.5.0-rc.1").as_bytes(), "0.4.1"),
            Outcome::UpToDate
        );
        assert_eq!(
            decide(release("not-a-version").as_bytes(), "0.4.1"),
            Outcome::Failed(Failure::BadData)
        );
    }

    /// #75: the assets are kept, but only links on this repository's release downloads, and an
    /// odd asset never hides the release.
    #[test]
    fn reads_the_release_assets() {
        let mut v: serde_json::Value = serde_json::from_str(&release("v0.8.0")).unwrap();
        let dl = "https://github.com/MurilloMaia/clipcraft/releases/download/v0.8.0/";
        v["assets"] = serde_json::json!([
            {"name": "ClipCraft_0.8.0_universal.dmg", "browser_download_url": format!("{dl}ClipCraft_0.8.0_universal.dmg"), "size": 31_000_000},
            {"name": "SHA256SUMS.txt", "browser_download_url": format!("{dl}SHA256SUMS.txt"), "size": 400},
            {"name": "evil.dmg", "browser_download_url": "https://evil.example/evil.dmg", "size": 1},
            {"name": "up.dmg", "browser_download_url": format!("{dl}../../x/up.dmg")},
            {"name": "http.dmg", "browser_download_url": "http://github.com/MurilloMaia/clipcraft/releases/download/v0.8.0/http.dmg"},
            {"name": 5, "browser_download_url": format!("{dl}x")},
            "not an object",
        ]);
        let Outcome::Available(r) = decide(v.to_string().as_bytes(), "0.7.1") else {
            panic!()
        };
        let names: Vec<&str> = r.assets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["ClipCraft_0.8.0_universal.dmg", "SHA256SUMS.txt"]);
        assert_eq!(r.assets[0].size, 31_000_000);
        // Kept in settings.json, and an older file without them still reads.
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Release>(&json).unwrap(), r);
        let old: Release =
            serde_json::from_str(r#"{"version":"0.5.0","url":"","notes":""}"#).unwrap();
        assert!(old.assets.is_empty());
        assert!(
            !serde_json::to_string(&old).unwrap().contains("assets"),
            "no empty list written"
        );
        assert!(!is_release_download(&format!("{dl}x.dmg?evil=1")));
        assert!(!is_release_download(dl));
    }

    #[test]
    fn odd_answers_are_never_updates() {
        let bad = Outcome::Failed(Failure::BadData);
        assert_eq!(decide(b"", "0.4.1"), bad);
        assert_eq!(decide(b"<html>rate limited</html>", "0.4.1"), bad);
        assert_eq!(decide(b"{\"tag_name\": 5}", "0.4.1"), bad);
        assert_eq!(decide(b"{\"message\": \"Not Found\"}", "0.4.1"), bad);
        assert_eq!(decide(b"[]", "0.4.1"), bad);
        // Marked as a draft or a pre-release.
        let mut v: serde_json::Value = serde_json::from_str(&release("v0.5.0")).unwrap();
        v["draft"] = true.into();
        assert_eq!(decide(v.to_string().as_bytes(), "0.4.1"), Outcome::NoInfo);
        v["draft"] = false.into();
        v["prerelease"] = true.into();
        assert_eq!(decide(v.to_string().as_bytes(), "0.4.1"), Outcome::UpToDate);
        assert!(matches!(
            decide(v.to_string().as_bytes(), "0.5.0-beta.1"),
            Outcome::Available(_)
        ));
        // A link that isn't this repository's release page is dropped; the version still shows.
        v["prerelease"] = false.into();
        for bad in [
            "file:///etc/passwd",
            "http://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0",
            "https://evil.example/MurilloMaia/clipcraft/releases/tag/v0.5.0",
            "https://github.com.evil.example/MurilloMaia/clipcraft/releases/tag/v0.5.0",
            "https://github.com/someone-else/clipcraft/releases/tag/v0.5.0",
            "https://github.com/MurilloMaia/clipcraft/releases/",
            "https://github.com/MurilloMaia/clipcraft/releases/../../../x",
            "https://github.com/MurilloMaia/clipcraft/releases/%2e%2e/%2e%2e/%2e%2e/someone-else/x/releases/tag/v9",
            "https://github.com/MurilloMaia/clipcraft/releases/%2E%2E/x",
            "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0?x=1",
            "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0#x",
        ] {
            v["html_url"] = bad.into();
            let Outcome::Available(r) = decide(v.to_string().as_bytes(), "0.4.1") else {
                panic!()
            };
            assert_eq!(r.url, "", "{bad}");
        }
        assert!(is_release_page(
            "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0"
        ));
        // Very long notes are shortened.
        v["body"] = "line\n".repeat(5000).into();
        let Outcome::Available(r) = decide(v.to_string().as_bytes(), "0.4.1") else {
            panic!()
        };
        assert!(r.notes.chars().count() <= MAX_NOTES + 2 && r.notes.ends_with('…'));
    }

    #[test]
    fn statuses_and_failures() {
        assert_eq!(
            outcome_of(Fetched::Status(404), "0.4.1"),
            Outcome::NoInfo,
            "nothing published yet"
        );
        assert_eq!(
            outcome_of(Fetched::Status(403), "0.4.1"),
            Outcome::Failed(Failure::Refused(403))
        );
        assert_eq!(
            outcome_of(Fetched::Status(429), "0.4.1"),
            Outcome::Failed(Failure::Refused(429))
        );
        assert_eq!(
            outcome_of(Fetched::Status(502), "0.4.1"),
            Outcome::Failed(Failure::Refused(502))
        );
        assert_eq!(
            outcome_of(Fetched::Failed(Failure::Offline), "0.4.1"),
            Outcome::Failed(Failure::Offline)
        );
    }

    #[test]
    fn at_most_once_a_day_and_never_when_off() {
        let day = CHECK_EVERY_SECS;
        let t0 = 1_800_000_000;
        assert!(due(true, 0, t0), "never checked");
        assert!(!due(false, 0, t0), "off");
        assert!(!due(true, t0, t0 + 60));
        assert!(!due(true, t0, t0 + day - 1));
        assert!(due(true, t0, t0 + day));
        assert!(!due(false, t0, t0 + 10 * day), "off, however long ago");
        assert!(due(true, t0, t0 - 3600), "clock set back");
    }

    #[test]
    fn user_agent_is_name_version_and_system_only() {
        let ua = user_agent();
        assert_eq!(
            ua,
            format!(
                "ClipCraft/{} ({})",
                env!("CARGO_PKG_VERSION"),
                match std::env::consts::OS {
                    "macos" => "macOS",
                    "windows" => "Windows",
                    "linux" => "Linux",
                    o => o,
                }
            )
        );
    }

    #[test]
    fn remembered_release_shows_until_an_answer_says_otherwise() {
        let r = Release {
            version: "99.0.0".into(),
            url: String::new(),
            notes: String::new(),
            assets: Vec::new(),
        };
        let mut s = State::default();
        assert_eq!(
            s.available(Some(&r)),
            Some(&r),
            "from settings, after a restart"
        );
        s.last = Some(Outcome::Failed(Failure::Timeout));
        assert_eq!(
            s.available(Some(&r)),
            Some(&r),
            "a failed check changes nothing"
        );
        s.last = Some(Outcome::UpToDate);
        assert_eq!(s.available(Some(&r)), None);
        // Already running it (or newer): not shown.
        let old = Release {
            version: "0.0.1".into(),
            ..r.clone()
        };
        assert_eq!(State::default().available(Some(&old)), None);
    }

    #[test]
    fn finishing_a_check_updates_settings() {
        let store = Mutex::new(Store::empty(None));
        let shared: Shared = Default::default();
        let r = Release {
            version: "99.0.0".into(),
            url: String::new(),
            notes: "n".into(),
            assets: Vec::new(),
        };
        assert!(begin(&shared, false));
        assert!(!begin(&shared, true), "one at a time");
        assert!(shared.lock_or_recover().manual, "the click still counts");
        finish(&shared, &store, Outcome::Available(r.clone()), 5);
        assert_eq!(
            store.lock_or_recover().settings.update_known.as_ref(),
            Some(&r)
        );
        let s = shared.lock_or_recover().clone();
        assert!(!s.checking && s.finished_at == 5);
        finish(&shared, &store, Outcome::Failed(Failure::Offline), 6);
        assert_eq!(
            store.lock_or_recover().settings.update_known.as_ref(),
            Some(&r),
            "kept"
        );
        finish(&shared, &store, Outcome::NoInfo, 7);
        assert_eq!(store.lock_or_recover().settings.update_known, None);
    }

    /// A one-request HTTP server on 127.0.0.1. Returns its URL and, once a request came, the
    /// request's head.
    fn fake_feed(response: Option<String>) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://{}/repos/MurilloMaia/clipcraft/releases/latest",
            listener.local_addr().unwrap()
        );
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let Ok((mut sock, _)) = listener.accept() else {
                return;
            };
            let mut head = Vec::new();
            let mut buf = [0u8; 1024];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                match sock.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => head.extend_from_slice(&buf[..n]),
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&head).into_owned());
            match response {
                Some(r) => {
                    let _ = sock.write_all(r.as_bytes());
                }
                // Never answer: hold the connection open past the client's timeout.
                None => std::thread::sleep(Duration::from_secs(3)),
            }
        });
        (url, rx)
    }

    fn http(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    const QUICK: Duration = Duration::from_secs(5);

    #[test]
    fn checks_a_local_fake_feed() {
        let (url, req) = fake_feed(Some(http("200 OK", &release("v99.1.0"))));
        let got = check(&url, "0.4.1", QUICK);
        let Outcome::Available(r) = got else {
            panic!("{got:?}")
        };
        assert_eq!(r.version, "99.1.0");
        // What was sent: a GET with our User-Agent, and nothing that identifies anyone.
        let head = req.recv_timeout(QUICK).unwrap().to_lowercase();
        assert!(
            head.starts_with("get /repos/murillomaia/clipcraft/releases/latest http/1.1\r\n"),
            "{head}"
        );
        assert!(
            head.contains(&format!(
                "\r\nuser-agent: {}\r\n",
                user_agent().to_lowercase()
            )),
            "{head}"
        );
        for line in head.lines().skip(1).filter(|l| !l.is_empty()) {
            let name = line.split(':').next().unwrap_or("");
            assert!(
                ["host", "user-agent", "accept"].contains(&name),
                "unexpected header {line:?}"
            );
        }
        assert!(!head.contains("cookie") && !head.contains("authorization"));
    }

    #[test]
    fn same_and_older_versions_are_up_to_date() {
        let (url, _) = fake_feed(Some(http(
            "200 OK",
            &release(&format!("v{}", running_version())),
        )));
        assert_eq!(check(&url, running_version(), QUICK), Outcome::UpToDate);
        let (url, _) = fake_feed(Some(http("200 OK", &release("v0.0.1"))));
        assert_eq!(check(&url, running_version(), QUICK), Outcome::UpToDate);
        let (url, _) = fake_feed(Some(http("200 OK", &release("v99.0.0-beta.1"))));
        assert_eq!(
            check(&url, "0.4.1", QUICK),
            Outcome::UpToDate,
            "pre-release"
        );
    }

    #[test]
    fn fake_feed_errors() {
        let (url, _) = fake_feed(Some(http("404 Not Found", r#"{"message":"Not Found"}"#)));
        assert_eq!(check(&url, "0.4.1", QUICK), Outcome::NoInfo);
        let (url, _) = fake_feed(Some(http(
            "403 Forbidden",
            r#"{"message":"API rate limit exceeded"}"#,
        )));
        assert_eq!(
            check(&url, "0.4.1", QUICK),
            Outcome::Failed(Failure::Refused(403))
        );
        let (url, _) = fake_feed(Some(http("200 OK", "{ this is not json")));
        assert_eq!(
            check(&url, "0.4.1", QUICK),
            Outcome::Failed(Failure::BadData)
        );
        let (url, _) = fake_feed(Some("garbage that is not HTTP\r\n\r\n".into()));
        assert!(matches!(check(&url, "0.4.1", QUICK), Outcome::Failed(_)));
    }

    #[test]
    fn huge_answers_are_refused() {
        // More than MAX_BODY: refused, not read into memory.
        let notes = "x".repeat(2 * MAX_BODY as usize);
        let body = serde_json::json!({"tag_name": "v99.0.0", "body": notes}).to_string();
        let (url, _) = fake_feed(Some(http("200 OK", &body)));
        assert_eq!(
            check(&url, "0.4.1", QUICK),
            Outcome::Failed(Failure::BadData)
        );
        // Just under the limit, one long line with no line breaks: kept, shortened.
        let body =
            serde_json::json!({"tag_name": "v99.0.0", "body": "é".repeat(400_000)}).to_string();
        let Outcome::Available(r) = decide(body.as_bytes(), "0.4.1") else {
            panic!()
        };
        assert!(r.notes.chars().count() <= MAX_NOTES + 2);
    }

    #[test]
    fn fake_feed_that_never_answers_times_out() {
        let (url, _) = fake_feed(None);
        let started = std::time::Instant::now();
        assert_eq!(
            check(&url, "0.4.1", Duration::from_millis(400)),
            Outcome::Failed(Failure::Timeout)
        );
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "gave up in time: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn offline_is_a_quiet_failure() {
        // A port nobody listens on (bound, then closed).
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let got = check(
            &format!("http://127.0.0.1:{port}/releases/latest"),
            "0.4.1",
            QUICK,
        );
        assert_eq!(got, Outcome::Failed(Failure::Offline));
    }

    #[test]
    fn the_feed_is_this_repos_releases() {
        assert_eq!(
            RELEASES_URL,
            "https://api.github.com/repos/MurilloMaia/clipcraft/releases/latest"
        );
    }
}
