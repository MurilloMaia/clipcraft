//! The data guard of the CLI, the counterpart of the app's (#288): a debug build of this
//! program (`cargo run`, anything built without `--release`) refuses to reach the real
//! ClipCraft, so a developer or an agent testing a change cannot pause, clear or overwrite the
//! clipboard of the person's own running app. It needs `CLIPCRAFT_DATA_DIR` to name another
//! folder, the one a test app was started with. A release build always passes.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Why a debug build refuses to go on.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum GuardError {
    #[error(
        "this is a debug build and CLIPCRAFT_DATA_DIR is not set, so it would reach your real ClipCraft.\n\
         Point it at the folder of a test app: CLIPCRAFT_DATA_DIR=<folder> cargo run -p clipcraft-cli -- status"
    )]
    NoDataDir,
    #[error("this is a debug build and CLIPCRAFT_DATA_DIR is your real data folder ({0}).")]
    RealDataDir(PathBuf),
}

/// May this run go on? `debug`: a debug build. `data_dir`, `allow_real`: `CLIPCRAFT_DATA_DIR` and
/// `CLIPCRAFT_ALLOW_REAL_DATA`. `real_dir`: the folder an unset `CLIPCRAFT_DATA_DIR` gives.
pub fn data_guard(
    debug: bool,
    data_dir: Option<&OsStr>,
    allow_real: Option<&OsStr>,
    real_dir: Option<&Path>,
) -> Result<(), GuardError> {
    if !debug || allow_real == Some(OsStr::new("1")) {
        return Ok(());
    }
    match data_dir.filter(|d| !d.is_empty()) {
        None => Err(GuardError::NoDataDir),
        Some(dir) => match real_dir {
            Some(real) if inside(Path::new(dir), real) => {
                Err(GuardError::RealDataDir(PathBuf::from(dir)))
            }
            _ => Ok(()),
        },
    }
}

/// Is `dir` the folder `real`, or in it, once `.`, `..`, symlinks and (where the system ignores
/// case) case are out of the way? A folder that does not exist yet is compared by its nearest
/// existing parent.
fn inside(dir: &Path, real: &Path) -> bool {
    fold(resolve(dir)).starts_with(fold(resolve(real)))
}

fn resolve(path: &Path) -> PathBuf {
    use std::path::Component;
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
    // The longest part that exists is resolved; the rest is appended as written.
    let mut rest = Vec::new();
    let mut existing = clean.clone();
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
    base
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn fold(p: PathBuf) -> PathBuf {
    PathBuf::from(p.to_string_lossy().to_lowercase())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn fold(p: PathBuf) -> PathBuf {
    p
}

#[cfg(test)]
mod tests;
