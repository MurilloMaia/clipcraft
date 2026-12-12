use super::*;

fn p(list: &[&str]) -> Result<Parsed, UsageError> {
    let mut a = vec![OsString::from("clipcraft-cli")];
    a.extend(list.iter().map(OsString::from));
    parse(&a)
}

#[test]
fn every_command_is_read() {
    assert_eq!(p(&["pause"]), Ok(Parsed::Run(Task::Pause)));
    assert_eq!(p(&["resume"]), Ok(Parsed::Run(Task::Resume)));
    assert_eq!(p(&["skip-next"]), Ok(Parsed::Run(Task::SkipNext)));
    assert_eq!(p(&["show"]), Ok(Parsed::Run(Task::Show)));
    assert_eq!(
        p(&["status"]),
        Ok(Parsed::Run(Task::Status { json: false }))
    );
    assert_eq!(
        p(&["status", "--json"]),
        Ok(Parsed::Run(Task::Status { json: true }))
    );
    assert_eq!(p(&["clear", "--keep-pinned"]), Ok(Parsed::Run(Task::Clear)));
    assert_eq!(
        p(&["copy", "--temporary"]),
        Ok(Parsed::Run(Task::CopyTemporary))
    );
    assert_eq!(p(&["--help"]), Ok(Parsed::Help));
    assert_eq!(p(&["-V"]), Ok(Parsed::Version));
}

#[test]
fn a_command_that_would_do_more_than_was_said_is_refused() {
    // Clearing everything, and copying into the history, are not offered.
    assert!(p(&["clear"]).is_err());
    assert!(p(&["copy"]).is_err());
    assert!(p(&["pause", "--now"]).is_err());
    assert!(p(&["status", "--keep-pinned"]).is_err());
    assert!(p(&["clear", "--keep-pinned", "--all"]).is_err());
    assert!(p(&[]).is_err());
    assert!(p(&["history"]).is_err());
}

#[test]
fn mcp_takes_both_roots_once_each_or_none() {
    // #358: no flags is the normal setup.
    assert_eq!(p(&["mcp"]), Ok(Parsed::Mcp(McpArgs { folders: None })));
    let ok = Parsed::Mcp(McpArgs {
        folders: Some(McpFolders {
            read_root: "/r".into(),
            write_root: "/w".into(),
        }),
    });
    assert_eq!(
        p(&[
            "mcp",
            "--automation-read-root",
            "/r",
            "--automation-write-root",
            "/w"
        ]),
        Ok(ok.clone())
    );
    assert_eq!(
        p(&[
            "mcp",
            "--automation-write-root=/w",
            "--automation-read-root=/r"
        ]),
        Ok(ok)
    );
    for bad in [
        &["mcp", "--automation-read-root", "/r"][..],
        &["mcp", "--automation-write-root", "/w"],
        &[
            "mcp",
            "--automation-read-root",
            "--automation-write-root",
            "/w",
        ],
        &[
            "mcp",
            "--automation-read-root=",
            "--automation-write-root=/w",
        ],
        &[
            "mcp",
            "--automation-read-root=/r",
            "--automation-read-root=/r2",
            "--automation-write-root=/w",
        ],
        &[
            "mcp",
            "--automation-read-root=/r",
            "--automation-write-root=/w",
            "--http",
        ],
        &["mcp", "/r", "/w"],
    ] {
        assert!(p(bad).is_err(), "{bad:?}");
    }
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_text_is_a_usage_error() {
    use std::os::unix::ffi::OsStrExt;
    let bad = std::ffi::OsStr::from_bytes(b"\xff\xfe").to_os_string();
    let a = vec![OsString::from("clipcraft-cli"), bad];
    assert!(parse(&a).is_err());
    assert!(parse(&[]).is_err());
}
