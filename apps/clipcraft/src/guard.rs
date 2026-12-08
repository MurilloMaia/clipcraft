//! The data guard (#288): a debug build (`cargo run`, anything built without `--release`)
//! refuses to open the real data folder, so a developer or an agent testing a change can't
//! read or change the person's own history, snippets, secrets and keychain items.
//!
//! [`data_guard`] is a pure decision over what `main` reads (the command line, the two
//! environment variables, the default data folder); [`check`] gathers them for `main`, which
//! calls it before it touches a file, the database, the keychain, the clipboard, a hotkey, the
//! tray, the single-instance lock or a window. A release build always passes.
//!
//! A `--screenshot` run draws built-in sample data in memory and never opens a data folder
//! (`screenshot::check_store`), so it needs no `CLIPCRAFT_DATA_DIR`; but if the variable is set
//! it must still not name the real folder.

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

/// Why a debug build refuses to start.
#[derive(Debug, PartialEq, Eq)]
pub enum GuardError {
    /// No `CLIPCRAFT_DATA_DIR`, so it would open the real data folder.
    NoDataDir,
    /// `CLIPCRAFT_DATA_DIR` is the real data folder (or inside it).
    RealDataDir(PathBuf),
    /// `--headless` without `CLIPCRAFT_DATA_DIR` (in any build).
    HeadlessWithoutFolder,
    /// `--headless` with the real data folder (in any build).
    HeadlessOnRealFolder(PathBuf),
}

impl std::fmt::Display for GuardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoDataDir => writeln!(
                f,
                "ClipCraft: this is a debug build and CLIPCRAFT_DATA_DIR is not set, so it \
                 would open your real data (history, snippets, secrets)."
            )?,
            Self::RealDataDir(p) => writeln!(
                f,
                "ClipCraft: this is a debug build and CLIPCRAFT_DATA_DIR is your real data \
                 folder ({}).",
                p.display()
            )?,
            Self::HeadlessWithoutFolder => {
                return write!(
                    f,
                    "ClipCraft: --headless is for tests and needs CLIPCRAFT_DATA_DIR on a throw-away \
                     folder (any build; CLIPCRAFT_ALLOW_REAL_DATA does not apply):\n  \
                     CLIPCRAFT_DATA_DIR=$(mktemp -d) clipcraft --headless"
                );
            }
            Self::HeadlessOnRealFolder(p) => {
                return write!(
                    f,
                    "ClipCraft: --headless is for tests and CLIPCRAFT_DATA_DIR is your real data \
                     folder ({}). Use a throw-away folder.",
                    p.display()
                );
            }
        }
        write!(
            f,
            "Run it on a throw-away folder instead:\n  \
             CLIPCRAFT_DATA_DIR=$(mktemp -d) cargo run -p clipcraft\n\
             (or start it with --screenshot <file.png>, which uses sample data). \
             Only the owner, on purpose, sets CLIPCRAFT_ALLOW_REAL_DATA=1."
        )
    }
}

/// May this run start? `debug`: a debug build. `args`: the command line, program name first.
/// `data_dir`, `allow_real`: `CLIPCRAFT_DATA_DIR` and `CLIPCRAFT_ALLOW_REAL_DATA`.
/// `default_dir`: the data folder an unset `CLIPCRAFT_DATA_DIR` would give (the real one).
pub fn data_guard(
    debug: bool,
    args: &[OsString],
    data_dir: Option<&OsStr>,
    allow_real: Option<&OsStr>,
    default_dir: Option<&Path>,
) -> Result<(), GuardError> {
    // A headless run is a test run, whatever the build: it needs its own folder, and the owner's
    // CLIPCRAFT_ALLOW_REAL_DATA does not open the real one for it.
    if args.iter().skip(1).any(|a| a == OsStr::new("--headless")) {
        return match data_dir.filter(|d| !d.is_empty()) {
            None => Err(GuardError::HeadlessWithoutFolder),
            Some(dir) => match default_dir {
                Some(real) if resolve(Path::new(dir)).starts_with(resolve(real)) => {
                    Err(GuardError::HeadlessOnRealFolder(PathBuf::from(dir)))
                }
                _ => Ok(()),
            },
        };
    }
    if !debug || allow_real == Some(OsStr::new("1")) {
        return Ok(());
    }
    let screenshot = args.iter().skip(1).any(|a| a == OsStr::new("--screenshot"));
    match data_dir {
        None if screenshot => Ok(()),
        None => Err(GuardError::NoDataDir),
        Some(dir) => match default_dir {
            Some(real) if resolve(Path::new(dir)).starts_with(resolve(real)) => {
                Err(GuardError::RealDataDir(PathBuf::from(dir)))
            }
            _ => Ok(()),
        },
    }
}

/// The guard for this process: reads the real environment and default folder (read-only:
/// nothing is created).
pub fn check(args: &[OsString]) -> Result<(), GuardError> {
    data_guard(
        cfg!(debug_assertions),
        args,
        std::env::var_os("CLIPCRAFT_DATA_DIR").as_deref(),
        std::env::var_os("CLIPCRAFT_ALLOW_REAL_DATA").as_deref(),
        crate::store::Store::default_dir_unset().as_deref(),
    )
}

/// `path` as an absolute path with `.`/`..` removed and symlinks resolved, also when its end
/// doesn't exist yet: the longest existing ancestor is canonicalized and the rest appended.
/// Case-folded on macOS and Windows, whose folders ignore case.
fn resolve(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_or_else(|_| path.to_path_buf(), |c| c.join(path))
    };
    let mut clean = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            other => clean.push(other.as_os_str()),
        }
    }
    let mut existing = clean.clone();
    let mut rest: Vec<OsString> = Vec::new();
    let mut base = loop {
        if let Ok(c) = existing.canonicalize() {
            break c;
        }
        match (existing.file_name().map(OsStr::to_owned), existing.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                existing = parent.to_path_buf();
            }
            _ => break clean.clone(),
        }
    };
    for name in rest.into_iter().rev() {
        base.push(name);
    }
    fold_case(base)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn fold_case(p: PathBuf) -> PathBuf {
    PathBuf::from(p.to_string_lossy().to_lowercase())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn fold_case(p: PathBuf) -> PathBuf {
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("clipcraft-guard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn guard(
        debug: bool,
        a: &[&str],
        data: Option<&Path>,
        allow: Option<&str>,
        real: &Path,
    ) -> Result<(), GuardError> {
        data_guard(
            debug,
            &args(a),
            data.map(Path::as_os_str),
            allow.map(OsStr::new),
            Some(real),
        )
    }

    fn refused(r: &Result<(), GuardError>) -> bool {
        matches!(r, Err(GuardError::RealDataDir(_)))
    }

    #[test]
    fn debug_without_data_dir_refuses() {
        let real = temp("real-a");
        assert_eq!(
            guard(true, &["clipcraft"], None, None, &real),
            Err(GuardError::NoDataDir)
        );
        assert_eq!(
            guard(true, &["clipcraft", "--hidden"], None, None, &real),
            Err(GuardError::NoDataDir)
        );
        let _ = std::fs::remove_dir_all(&real);
    }

    #[test]
    fn debug_with_the_real_folder_refuses() {
        let real = temp("real-b");
        let a = ["clipcraft"];
        assert!(refused(&guard(true, &a, Some(&real), None, &real)));
        // A dotted spelling of the same folder.
        let dotted = real.join("x").join("..");
        assert!(refused(&guard(true, &a, Some(&dotted), None, &real)));
        // Inside the real folder, also when it doesn't exist yet.
        let inside = real.join("not-there-yet");
        assert!(refused(&guard(true, &a, Some(&inside), None, &real)));
        // --screenshot doesn't make the real folder acceptable.
        let shot = ["clipcraft", "--screenshot", "a.png"];
        assert!(refused(&guard(true, &shot, Some(&real), None, &real)));
        let _ = std::fs::remove_dir_all(&real);
    }

    #[cfg(unix)]
    #[test]
    fn debug_with_a_symlink_to_the_real_folder_refuses() {
        let real = temp("real-c");
        let link =
            std::env::temp_dir().join(format!("clipcraft-guard-link-{}", std::process::id()));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let a = ["clipcraft"];
        let direct = guard(true, &a, Some(&link), None, &real);
        // Through the link, to a folder that doesn't exist yet.
        let below = guard(true, &a, Some(&link.join("new")), None, &real);
        // The default folder is the link, the data dir the target.
        let reversed = guard(true, &a, Some(&real), None, &link);
        let _ = std::fs::remove_file(&link);
        let _ = std::fs::remove_dir_all(&real);
        assert!(refused(&direct) && refused(&below) && refused(&reversed));
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn the_real_folder_is_compared_without_case() {
        let real = temp("real-d");
        let shouted = PathBuf::from(real.to_string_lossy().to_uppercase());
        let r = guard(true, &["clipcraft"], Some(&shouted), None, &real);
        let _ = std::fs::remove_dir_all(&real);
        assert!(refused(&r), "{r:?}");
    }

    #[test]
    fn debug_with_a_temporary_folder_passes() {
        let real = temp("real-e");
        let other = temp("other-e");
        let a = ["clipcraft"];
        assert_eq!(guard(true, &a, Some(&other), None, &real), Ok(()));
        // A folder that only shares a name prefix with the real one is another folder.
        let sibling = PathBuf::from(format!("{}-2", real.display()));
        assert_eq!(guard(true, &a, Some(&sibling), None, &real), Ok(()));
        let _ = std::fs::remove_dir_all(&real);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn debug_screenshot_passes_without_a_data_dir() {
        let real = temp("real-f");
        let a = ["clipcraft", "--screenshot", "a.png"];
        assert_eq!(guard(true, &a, None, None, &real), Ok(()));
        let _ = std::fs::remove_dir_all(&real);
    }

    #[test]
    fn allow_real_data_lets_a_debug_build_through_only_when_it_is_1() {
        let real = temp("real-g");
        let a = ["clipcraft"];
        assert_eq!(guard(true, &a, None, Some("1"), &real), Ok(()));
        assert_eq!(guard(true, &a, Some(&real), Some("1"), &real), Ok(()));
        for v in ["", "0", "true", "yes"] {
            assert!(guard(true, &a, None, Some(v), &real).is_err(), "{v:?}");
        }
        let _ = std::fs::remove_dir_all(&real);
    }

    #[test]
    fn a_release_build_always_passes() {
        let real = temp("real-h");
        let a = ["clipcraft"];
        assert_eq!(guard(false, &a, None, None, &real), Ok(()));
        assert_eq!(guard(false, &a, Some(&real), None, &real), Ok(()));
        let _ = std::fs::remove_dir_all(&real);
    }

    #[test]
    fn no_default_folder_still_needs_a_data_dir() {
        let a = args(&["clipcraft"]);
        assert_eq!(
            data_guard(true, &a, None, None, None),
            Err(GuardError::NoDataDir)
        );
        assert_eq!(
            data_guard(true, &a, Some(OsStr::new("x")), None, None),
            Ok(())
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_non_unicode_argument_is_not_a_screenshot_and_does_not_panic() {
        use std::os::unix::ffi::OsStrExt;
        let real = temp("real-i");
        let mut a = args(&["clipcraft"]);
        a.push(OsStr::from_bytes(b"\xff").to_os_string());
        assert_eq!(
            data_guard(true, &a, None, None, Some(&real)),
            Err(GuardError::NoDataDir)
        );
        a.push(OsString::from("--screenshot"));
        assert_eq!(data_guard(true, &a, None, None, Some(&real)), Ok(()));
        let _ = std::fs::remove_dir_all(&real);
    }

    #[test]
    fn headless_needs_its_own_folder_in_every_build() {
        let real = temp("real-j");
        let other = temp("other-j");
        let a = ["clipcraft", "--headless"];
        for debug in [true, false] {
            // No folder, or the real one: refused even in a release build, and even with the
            // owner's switch.
            for allow in [None, Some("1")] {
                assert_eq!(
                    guard(debug, &a, None, allow, &real),
                    Err(GuardError::HeadlessWithoutFolder)
                );
                let r = guard(debug, &a, Some(&real), allow, &real);
                assert!(
                    matches!(r, Err(GuardError::HeadlessOnRealFolder(_))),
                    "{r:?}"
                );
                let inside = real.join("not-there-yet");
                let r = guard(debug, &a, Some(&inside), allow, &real);
                assert!(
                    matches!(r, Err(GuardError::HeadlessOnRealFolder(_))),
                    "{r:?}"
                );
            }
            assert_eq!(guard(debug, &a, Some(&other), None, &real), Ok(()));
        }
        // --screenshot with it makes no difference.
        let both = ["clipcraft", "--headless", "--screenshot", "a.png"];
        assert_eq!(
            guard(false, &both, None, None, &real),
            Err(GuardError::HeadlessWithoutFolder)
        );
        let _ = std::fs::remove_dir_all(&real);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn the_message_names_the_safe_command() {
        let text = GuardError::NoDataDir.to_string();
        assert!(text.contains("CLIPCRAFT_DATA_DIR=$(mktemp -d) cargo run -p clipcraft"));
    }
}
