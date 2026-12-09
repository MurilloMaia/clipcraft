//! The command line: which command, with which options. Arguments stay `OsString` until they
//! are read, so one that is not valid Unicode is a usage error, never a panic.

use std::ffi::OsString;
use std::path::PathBuf;

/// What the person asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    Help,
    Version,
    Run(Task),
    /// `mcp`: serve MCP on standard input and output (#315).
    Mcp(McpArgs),
}

/// The two folders an AI tool's file access is limited to (docs/dev/mcp.md decision 5): both,
/// or neither (#358: then the client's roots, or a file window the person uses, say where).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpArgs {
    pub folders: Option<McpFolders>,
}

/// `--automation-read-root` and `--automation-write-root`, as given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpFolders {
    pub read_root: PathBuf,
    pub write_root: PathBuf,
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

An MCP server for AI tools (the person approves each tool in ClipCraft, Settings → AI tools):
  mcp                   speak MCP (revision 2026-07-28 only) on standard input and output.
                        Add it to an AI tool's MCP settings; nothing else is needed. The two
                        tools that use a file (snippets_export, snippets_import) find it in
                        this order: the folders given with the two options below; else the
                        folders the tool's client works in (its MCP roots), when it offers
                        them (never your home folder or anything that holds it); else the
                        system's file window, where you choose the file each time.
  mcp --automation-read-root <folder> --automation-write-root <folder>
                        the same, with the file tools kept inside these two folders (give both
                        or neither; neither may overlap ClipCraft's data folder).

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
        "mcp" => parse_mcp(options),
        other => Err(UsageError(format!("unknown command `{other}`"))),
    }
}

const READ_ROOT: &str = "--automation-read-root";
const WRITE_ROOT: &str = "--automation-write-root";

/// `mcp`'s options: both roots, each once, as `--flag folder` or `--flag=folder`, or none.
fn parse_mcp(options: &[&str]) -> Result<Parsed, UsageError> {
    let (mut read, mut write): (Option<PathBuf>, Option<PathBuf>) = (None, None);
    let mut rest = options.iter();
    while let Some(&option) = rest.next() {
        let (flag, inline) = match option.split_once('=') {
            Some((f, v)) => (f, Some(v)),
            None => (option, None),
        };
        let slot = match flag {
            READ_ROOT => &mut read,
            WRITE_ROOT => &mut write,
            _ => return Err(UsageError(format!("`mcp` does not take `{option}`"))),
        };
        let value = match inline {
            Some(v) => v,
            None => rest
                .next()
                .copied()
                .ok_or_else(|| UsageError(format!("{flag} needs a folder")))?,
        };
        if value.is_empty() {
            return Err(UsageError(format!("{flag} needs a folder")));
        }
        if slot.replace(PathBuf::from(value)).is_some() {
            return Err(UsageError(format!("{flag} is given twice")));
        }
    }
    match (read, write) {
        (Some(read_root), Some(write_root)) => Ok(Parsed::Mcp(McpArgs {
            folders: Some(McpFolders {
                read_root,
                write_root,
            }),
        })),
        (None, None) => Ok(Parsed::Mcp(McpArgs { folders: None })),
        _ => Err(UsageError(format!(
            "`mcp` takes {READ_ROOT} <folder> and {WRITE_ROOT} <folder> together, or neither (then the tool's own folders, or a file window, are used)"
        ))),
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
}
