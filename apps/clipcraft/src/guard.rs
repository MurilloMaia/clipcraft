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
    let data_dir = std::env::var_os("CLIPCRAFT_DATA_DIR");
    let allow_real = std::env::var_os("CLIPCRAFT_ALLOW_REAL_DATA");
    let real = crate::store::Store::real_dirs();
    if real.is_empty() {
        return data_guard(
            cfg!(debug_assertions),
            args,
            data_dir.as_deref(),
            allow_real.as_deref(),
            None,
        );
    }
    // Every real folder (on macOS the website edition's own and the shared one, #512).
    for dir in &real {
        data_guard(
            cfg!(debug_assertions),
            args,
            data_dir.as_deref(),
            allow_real.as_deref(),
            Some(dir),
        )?;
    }
    Ok(())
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
mod tests;
