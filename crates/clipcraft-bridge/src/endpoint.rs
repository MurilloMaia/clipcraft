//! Where the control channel is, from the data folder: a Unix domain socket in it, or a named
//! pipe on Windows. Only names are worked out here; opening them is the app's and the CLI's.
//!
//! * macOS and Linux: `control.sock` in the data folder, which only its owner may open (0700),
//!   the socket itself 0600.
//! * Windows: a pipe is in a namespace every account shares, so its name carries a random part
//!   that is not guessable, and the app writes the whole name to `control.pipe` in the data
//!   folder (in the person's own profile). A program that does not read that file cannot find
//!   the pipe, and one that opens it first cannot be mistaken for ClipCraft. The pipe itself
//!   is made for the current user only, and refuses remote clients.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The socket's file name.
pub const SOCKET_FILE: &str = "control.sock";
/// The file that holds the pipe's name (Windows).
pub const PIPE_FILE: &str = "control.pipe";
/// The start of every pipe name.
pub const PIPE_PREFIX: &str = r"\\.\pipe\clipcraft-control-";
/// How many hex digits the random part has (128 bits).
pub const NONCE_HEX_LEN: usize = 32;

/// The longest socket path macOS takes: `sun_path` holds 104 bytes with the closing NUL.
pub const MACOS_SOCKET_PATH_MAX: usize = 103;

/// The socket of the app whose data folder is `data_dir`: `control.sock` in it. On macOS, when
/// that path is too long for a socket (the folder shared with the Mac App Store edition is,
/// #512), a short one in the person's own `~/Library/Caches/ClipCraft` instead, named after the
/// data folder so two folders never share one. The app and `clipcraft-cli` both call this, so
/// they agree.
pub fn socket_path(data_dir: &Path) -> PathBuf {
    socket_path_in(
        data_dir,
        std::env::var_os("HOME").map(PathBuf::from).as_deref(),
    )
}

/// [`socket_path`] with the home folder given (tests).
pub fn socket_path_in(data_dir: &Path, home: Option<&Path>) -> PathBuf {
    let inside = data_dir.join(SOCKET_FILE);
    if !cfg!(target_os = "macos") || inside.as_os_str().len() <= MACOS_SOCKET_PATH_MAX {
        return inside;
    }
    match home {
        Some(home) => home
            .join("Library/Caches/ClipCraft")
            .join(format!("control-{:016x}.sock", fnv1a(data_dir))),
        None => inside,
    }
}

/// FNV-1a over the folder's bytes: the same in every process and every build, unlike the
/// standard hasher.
fn fnv1a(dir: &Path) -> u64 {
    dir.as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        })
}

/// The file in `data_dir` that names the pipe.
pub fn pipe_file(data_dir: &Path) -> PathBuf {
    data_dir.join(PIPE_FILE)
}

/// The pipe's name for a random part of [`NONCE_HEX_LEN`] lowercase hex digits.
pub fn pipe_name(nonce_hex: &str) -> String {
    format!("{PIPE_PREFIX}{nonce_hex}")
}

/// Is `name` one [`pipe_name`] could have made? A client opens only such names, whatever a file
/// says.
pub fn is_pipe_name(name: &str) -> bool {
    name.strip_prefix(PIPE_PREFIX).is_some_and(|nonce| {
        nonce.len() == NONCE_HEX_LEN
            && nonce
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// The data folder a program uses: `CLIPCRAFT_DATA_DIR` when it is set and not empty, else the
/// system's default (`<data dir>/ClipCraft`), which the caller reads from the system.
pub fn data_dir(env_value: Option<OsString>, system_default: Option<PathBuf>) -> Option<PathBuf> {
    match env_value {
        Some(v) if !v.is_empty() => Some(PathBuf::from(v)),
        _ => system_default,
    }
}

#[cfg(test)]
mod tests;
