//! #288: a debug build refuses to open the real data folder, and `--version` starts nothing.
//!
//! The debug binary runs with every place the system could take a data folder from (HOME,
//! APPDATA, XDG_*) pointing into a fresh temporary folder, no `CLIPCRAFT_DATA_DIR` and no
//! `CLIPCRAFT_ALLOW_REAL_DATA`, so even a guard that failed could not reach the real data; the
//! test then checks that nothing was created there.

#![allow(
    clippy::unwrap_used,
    reason = "a test: a failed setup step should fail the test"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A fresh, empty folder to stand in for the person's home.
fn fresh_home(name: &str) -> PathBuf {
    let home =
        std::env::temp_dir().join(format!("clipcraft-guard-it-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    home.canonicalize().unwrap()
}

fn run<S: AsRef<std::ffi::OsStr>>(home: &Path, args: &[S]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_clipcraft"))
        .args(args)
        .current_dir(home)
        .env_remove("CLIPCRAFT_DATA_DIR")
        .env_remove("CLIPCRAFT_ALLOW_REAL_DATA")
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("APPDATA", home)
        .env("LOCALAPPDATA", home)
        .env("XDG_DATA_HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env("XDG_CACHE_HOME", home)
        .output()
        .unwrap()
}

/// Everything under `dir`, as relative paths.
fn contents(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                todo.push(p.clone());
            }
            found.push(p.strip_prefix(dir).unwrap().to_path_buf());
        }
    }
    found
}

#[test]
fn a_debug_build_without_a_data_dir_refuses_and_creates_nothing() {
    if !cfg!(debug_assertions) {
        return; // a release build always starts, by design
    }
    let home = fresh_home("refuse");
    let out = run(&home, &[] as &[&str]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let found = contents(&home);
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("CLIPCRAFT_DATA_DIR=$(mktemp -d) cargo run -p clipcraft"),
        "{stderr}"
    );
    assert!(out.stdout.is_empty());
    assert!(found.is_empty(), "created under HOME: {found:?}");
}

#[test]
fn version_prints_and_starts_nothing() {
    for flag in ["--version", "-V"] {
        let home = fresh_home("version");
        let out = run(&home, &[flag]);
        let found = contents(&home);
        let _ = std::fs::remove_dir_all(&home);
        assert_eq!(out.status.code(), Some(0), "{flag}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            format!("ClipCraft {}", env!("CARGO_PKG_VERSION"))
        );
        assert!(found.is_empty(), "{flag} created under HOME: {found:?}");
    }
}

/// #283: an argument that isn't Unicode used to panic in `std::env::args()` (exit code 101)
/// before the guard ran.
#[cfg(unix)]
#[test]
fn a_non_unicode_argument_does_not_panic() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let bad = OsStr::from_bytes(b"\xff");
    // Unknown arguments are ignored: a debug build still stops at the guard (status 2) ...
    if cfg!(debug_assertions) {
        let home = fresh_home("nonunicode");
        let out = run(&home, &[bad]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let found = contents(&home);
        let _ = std::fs::remove_dir_all(&home);
        assert_eq!(out.status.code(), Some(2), "{stderr}");
        assert!(found.is_empty(), "created under HOME: {found:?}");
    }
    // ... and `--version` still works with one anywhere on the line.
    let home = fresh_home("nonunicode-version");
    let out = run(&home, &[bad, OsStr::new("--version")]);
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(out.status.code(), Some(0));
}
