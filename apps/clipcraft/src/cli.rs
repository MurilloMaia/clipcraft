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
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    /// An argument that is not valid Unicode.
    #[cfg(unix)]
    fn invalid() -> OsString {
        use std::os::unix::ffi::OsStrExt;
        OsStr::from_bytes(b"\xff\xfe-x").to_os_string()
    }

    #[cfg(windows)]
    fn invalid() -> OsString {
        use std::os::windows::ffi::OsStringExt;
        OsString::from_wide(&[0x78, 0xD800, 0x79]) // a lone surrogate
    }

    #[test]
    fn reads_the_headless_flags() {
        let cli = Cli::parse(&args(&[
            "clipcraft",
            "--headless",
            "--headless-timeout",
            "20",
        ]));
        assert!(cli.headless && cli.screenshot.is_none());
        assert_eq!(cli.headless_timeout, Some(20));
        // No number, or not one: the default timeout.
        assert_eq!(
            Cli::parse(&args(&["c", "--headless-timeout"])).headless_timeout,
            None
        );
        assert_eq!(
            Cli::parse(&args(&["c", "--headless", "--headless-timeout", "x"])).headless_timeout,
            None
        );
        assert!(!Cli::parse(&args(&["c"])).headless);
    }

    #[test]
    fn reads_the_known_flags_and_ignores_the_rest() {
        let cli = Cli::parse(&args(&["clipcraft", "--hidden", "--nope", "-V"]));
        assert!(cli.version && cli.hidden && cli.screenshot.is_none());
        assert_eq!(Cli::parse(&args(&["clipcraft"])), Cli::default());
        assert_eq!(Cli::parse(&[]), Cli::default());
        // The program name is not an option; a trailing --screenshot has no path.
        assert!(!Cli::parse(&args(&["--version"])).version);
        assert_eq!(Cli::parse(&args(&["c", "--screenshot"])).screenshot, None);
        let shot = Cli::parse(&args(&["c", "--screenshot", "a.png"])).screenshot;
        assert_eq!(shot, Some(PathBuf::from("a.png")));
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn a_non_unicode_argument_does_not_panic_or_hide_the_flags() {
        let a = vec![
            OsString::from("clipcraft"),
            invalid(),
            OsString::from("--hidden"),
            invalid(),
            OsString::from("-V"),
        ];
        let cli = Cli::parse(&a);
        assert!(cli.hidden && cli.version);
        assert_eq!(cli.screenshot, None);
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn a_non_unicode_screenshot_path_is_kept_exactly() {
        let bad = invalid();
        let a = vec![
            OsString::from("clipcraft"),
            OsString::from("--screenshot"),
            bad.clone(),
        ];
        let got = Cli::parse(&a).screenshot.unwrap();
        assert_eq!(got.as_os_str(), bad.as_os_str());
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            assert_eq!(got.as_os_str().as_bytes(), b"\xff\xfe-x");
        }
    }
}
