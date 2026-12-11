//! The command line (#283). Arguments stay `OsString`: a path or any other argument that isn't
//! valid Unicode (a Unix file name with arbitrary bytes, a Windows name with a lone surrogate)
//! must never make `std::env::args()` panic at startup, so `main` reads `args_os()` and nothing
//! here converts an argument to `String` (a number is read from the argument by reference).

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

/// What `main` needs from the command line. Unknown arguments are ignored.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Cli {
    /// `--version` or `-V`: print the version and exit.
    pub version: bool,
    /// `--screenshot <file.png>`: the path exactly as given.
    pub screenshot: Option<PathBuf>,
    /// `--hidden`: start with the window hidden.
    pub hidden: bool,
    /// `--headless`: a test run with no window, no clipboard watcher and no system vault, that
    /// serves the control channel on `CLIPCRAFT_DATA_DIR` (`headless.rs`, docs/dev/testing.md).
    pub headless: bool,
    /// `--headless-timeout <seconds>`: how long a headless run lasts when nobody ends it.
    pub headless_timeout: Option<u64>,
}

impl Cli {
    /// Reads `args`, program name first.
    pub fn parse(args: &[OsString]) -> Self {
        let rest = args.get(1..).unwrap_or_default();
        Self {
            version: rest.iter().any(|a| a == "--version" || a == "-V"),
            screenshot: rest
                .iter()
                .position(|a| a == OsStr::new("--screenshot"))
                .and_then(|i| rest.get(i + 1))
                .map(PathBuf::from),
            hidden: rest.iter().any(|a| a == "--hidden"),
            headless: rest.iter().any(|a| a == "--headless"),
            headless_timeout: rest
                .iter()
                .position(|a| a == OsStr::new("--headless-timeout"))
                .and_then(|i| rest.get(i + 1))
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse().ok()),
        }
    }
}

#[cfg(test)]
mod tests;
