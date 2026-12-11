//! Reading GitHub's answer for `releases/latest`: is it newer than what runs, and which of its
//! links may ever be opened or downloaded from.

use clipcraft_model::update::{Asset, Release};
use serde::Deserialize;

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

/// Release notes kept for About (and in settings.json, while the update is pending).
pub const MAX_NOTES: usize = 6000;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
