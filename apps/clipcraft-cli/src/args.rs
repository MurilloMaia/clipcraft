//! The command line: which command, with which options. Arguments stay `OsString` until they
//! are read, so one that is not valid Unicode is a usage error, never a panic.

use std::ffi::OsString;

/// What the person asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    Help,
    Version,
    Run(Task),
}

/// A command of the CLI, with its options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Pause,
    Resume,
    SkipNext,
    Status {
        json: bool,
    },
    Show,
    /// `clear --keep-pinned`.
    Clear,
    /// `copy --temporary`, with the text from standard input.
    CopyTemporary,
}

pub const USAGE: &str = "\
Usage: clipcraft-cli <command>

Commands for the running ClipCraft (it must be open):
  pause                 stop saving new copies
  resume                save new copies again
  skip-next             do not save the next copy
  status [--json]       saving or paused, and counts (never what is in the history)
  show                  open ClipCraft the way its shortcut does
  clear --keep-pinned   clear the history, keeping pinned items
  copy --temporary      put the text from standard input on the clipboard, and keep it
                        as a temporary item (hidden, gone after the temporary time):
                          printf %s \"$SECRET\" | clipcraft-cli copy --temporary

Options: -h, --help   -V, --version

Exit status: 0 done; 1 refused or failed; 2 ClipCraft is not running; 64 wrong usage.
The messages are in English on purpose: scripts read them, and nothing here reads
ClipCraft's settings.";

/// Why the arguments were not understood: the sentence to print (the usage follows it).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct UsageError(pub String);

/// Read the command line, program name first.
pub fn parse(args: &[OsString]) -> Result<Parsed, UsageError> {
    let mut words = Vec::new();
    for a in args.iter().skip(1) {
        let Some(w) = a.to_str() else {
            return Err(UsageError("an argument is not valid text".into()));
        };
        words.push(w);
    }
    let Some((&command, options)) = words.split_first() else {
        return Err(UsageError("no command given".into()));
    };
    let flag = |name: &str| options.contains(&name);
    // Only the options a command knows; any other word is a mistake worth saying out loud.
    let only = |known: &[&str]| -> Result<(), UsageError> {
        match options.iter().find(|o| !known.contains(o)) {
            Some(o) => Err(UsageError(format!("`{command}` does not take `{o}`"))),
            None => Ok(()),
        }
    };
    match command {
        "-h" | "--help" | "help" => Ok(Parsed::Help),
        "-V" | "--version" => Ok(Parsed::Version),
        "pause" => only(&[]).map(|()| Parsed::Run(Task::Pause)),
        "resume" => only(&[]).map(|()| Parsed::Run(Task::Resume)),
        "skip-next" => only(&[]).map(|()| Parsed::Run(Task::SkipNext)),
        "show" => only(&[]).map(|()| Parsed::Run(Task::Show)),
        "status" => only(&["--json"]).map(|()| {
            Parsed::Run(Task::Status {
                json: flag("--json"),
            })
        }),
        "clear" => {
            only(&["--keep-pinned"])?;
            if flag("--keep-pinned") {
                Ok(Parsed::Run(Task::Clear))
            } else {
                Err(UsageError(
                    "`clear` needs --keep-pinned: clearing pinned items is not done from a script"
                        .into(),
                ))
            }
        }
        "copy" => {
            only(&["--temporary"])?;
            if flag("--temporary") {
                Ok(Parsed::Run(Task::CopyTemporary))
            } else {
                Err(UsageError(
                    "`copy` needs --temporary: it keeps the text only as a temporary item".into(),
                ))
            }
        }
        other => Err(UsageError(format!("unknown command `{other}`"))),
    }
}

#[cfg(test)]
mod tests {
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

    #[cfg(unix)]
    #[test]
    fn an_argument_that_is_not_text_is_a_usage_error() {
        use std::os::unix::ffi::OsStrExt;
        let bad = std::ffi::OsStr::from_bytes(b"\xff\xfe").to_os_string();
        let a = vec![OsString::from("clipcraft-cli"), bad];
        assert!(parse(&a).is_err());
        assert!(parse(&[]).is_err());
    }
}
