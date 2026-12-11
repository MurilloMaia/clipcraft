//! Where a download may come from.

use std::time::Duration;

/// The hosts a download may come from, over HTTPS only: the release's own link on github.com
/// and the hosts GitHub redirects asset downloads to.
pub const DOWNLOAD_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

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
    let Ok(uri) = url.parse::<http::Uri>() else {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn local() -> Net {
        Net {
            local_http: true,
            connect: Duration::from_secs(5),
            per_read: Duration::from_secs(2),
            total: Duration::from_secs(20),
        }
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
}
