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
mod tests;
