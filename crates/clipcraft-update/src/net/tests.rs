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
