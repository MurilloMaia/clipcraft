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

/// The socket of the app whose data folder is `data_dir`.
pub fn socket_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SOCKET_FILE)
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
mod tests {
    use super::*;

    #[test]
    fn the_endpoint_is_in_the_data_folder() {
        let d = Path::new("/data/ClipCraft");
        assert_eq!(socket_path(d), d.join("control.sock"));
        assert_eq!(pipe_file(d), d.join("control.pipe"));
    }

    #[test]
    fn only_a_pipe_name_with_a_full_random_part_is_one() {
        let nonce = "0123456789abcdef0123456789abcdef";
        assert!(is_pipe_name(&pipe_name(nonce)));
        for bad in [
            "",
            r"\\.\pipe\other",
            &pipe_name("0123"),
            &pipe_name("0123456789ABCDEF0123456789ABCDEF"),
            &pipe_name("0123456789abcdef0123456789abcdeg"),
            &format!("{}x", pipe_name(nonce)),
            r"\\server\pipe\clipcraft-control-0123456789abcdef0123456789abcdef",
        ] {
            assert!(!is_pipe_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_variable_wins_unless_it_is_empty() {
        let default = Some(PathBuf::from("/default"));
        assert_eq!(
            data_dir(Some("/tmp/x".into()), default.clone()),
            Some(PathBuf::from("/tmp/x"))
        );
        assert_eq!(data_dir(Some(OsString::new()), default.clone()), default);
        assert_eq!(data_dir(None, default.clone()), default);
        assert_eq!(data_dir(None, None), None);
    }
}
