use super::*;
use clipcraft_update::MAX_NOTES;
use std::io::{Read, Write};
use std::net::TcpListener;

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
    let body = serde_json::json!({"tag_name": "v99.0.0", "body": "é".repeat(400_000)}).to_string();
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
