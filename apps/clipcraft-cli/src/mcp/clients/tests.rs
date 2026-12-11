use super::*;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cc-clients-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn creds(id: &str) -> Credentials {
    Credentials {
        client_id: id.into(),
        token: format!("token-of-{id}"),
    }
}

#[test]
fn credentials_are_kept_per_name_and_forgotten() {
    let d = dir("keep");
    let c = Clients::new(&d);
    assert_eq!(c.get("Claude Code"), None);
    c.save("Claude Code", &creds("c1")).unwrap();
    c.save("Cursor", &creds("c2")).unwrap();
    assert_eq!(c.get("Claude Code"), Some(creds("c1")));
    assert_eq!(c.get("Cursor"), Some(creds("c2")));
    // Another handle on the same folder sees the same.
    assert_eq!(Clients::new(&d).get("Cursor"), Some(creds("c2")));
    c.forget("Claude Code").unwrap();
    assert_eq!(c.get("Claude Code"), None);
    assert_eq!(c.get("Cursor"), Some(creds("c2")));
    c.forget("nobody").unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_waiting_request_is_kept_until_the_tool_is_paired() {
    let d = dir("pending");
    let c = Clients::new(&d);
    let p = Pending {
        request: 7,
        claim: "claim".into(),
    };
    c.set_pending("T", p.clone()).unwrap();
    assert_eq!(c.pending("T"), Some(p));
    c.save("T", &creds("c1")).unwrap();
    assert_eq!(c.pending("T"), None);
    c.set_pending(
        "U",
        Pending {
            request: 8,
            claim: "x".into(),
        },
    )
    .unwrap();
    c.clear_pending("U").unwrap();
    assert_eq!(c.pending("U"), None);
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[test]
fn the_file_is_for_its_owner_only_whatever_the_umask() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("mode");
    let c = Clients::new(&d);
    c.save("T", &creds("c1")).unwrap();
    c.save("T", &creds("c2")).unwrap();
    let mode = std::fs::metadata(d.join(FILE))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
    assert!(!d.join(format!("{FILE}.tmp")).exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_file_that_cannot_be_read_is_set_aside_not_lost() {
    let d = dir("bad");
    std::fs::write(d.join(FILE), b"{not json").unwrap();
    let c = Clients::new(&d);
    assert_eq!(c.get("T"), None);
    assert_eq!(
        std::fs::read(d.join(format!("{FILE}.unreadable"))).unwrap(),
        b"{not json"
    );
    c.save("T", &creds("c1")).unwrap();
    assert_eq!(c.get("T"), Some(creds("c1")));
    let _ = std::fs::remove_dir_all(&d);
}
