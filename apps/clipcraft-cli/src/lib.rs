//! `clipcraft-cli` (#233): a small command line for scripts, and an MCP server for AI tools
//! (`clipcraft-cli mcp`, #315). It does nothing by itself: it sends each request to the
//! **running** ClipCraft over the user-only channel in its data folder (a Unix domain socket, or
//! a Windows named pipe) and prints the answer. No command for scripts prints the history or a
//! secret; what an AI tool is given is decided by the app, from the grants the person gave it.
//!
//! * [`args`]: the command line.
//! * [`connect`]: opening the channel.
//! * [`run`]: sending a task and writing the answer.
//! * [`guard`]: a debug build refuses to reach the person's real ClipCraft.
//! * [`mcp`]: `clipcraft-cli mcp`, an MCP server over standard input and output (#315 to #319):
//!   the tools, the pairing and the token file, and the two roots every file path is held to.
//!
//! The exit status is 0 when it is done, 1 when ClipCraft refused or something failed, 2 when
//! ClipCraft is not running, 64 for a command line it does not understand.

pub mod args;
pub mod connect;
// The `tool_args` fuzz target's entry point (apps/clipcraft-cli/fuzz): built for `cargo fuzz` and
// for the tests only.
#[cfg(any(fuzzing, test))]
pub mod fuzz_api;
pub mod guard;
pub mod mcp;
pub mod run;

use std::ffi::OsString;
use std::io::{IsTerminal, Write};

/// Done.
pub const OK: u8 = 0;
/// ClipCraft refused, or something went wrong.
pub const FAILED: u8 = 1;
/// ClipCraft is not running.
pub const NOT_RUNNING: u8 = 2;
/// The command line was not understood.
pub const USAGE: u8 = 64;

fn say(text: &str) {
    // A closed pipe (`| head -1`) is not a failure of the command.
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn complain(text: &str) {
    let _ = writeln!(std::io::stderr(), "clipcraft-cli: {text}");
}

/// The whole program for `args` (program name first); the exit status.
pub fn run_process(args: &[OsString]) -> u8 {
    let (task, mcp_args) = match args::parse(args) {
        Ok(args::Parsed::Help) => {
            say(args::USAGE);
            return OK;
        }
        Ok(args::Parsed::Version) => {
            say(&format!("clipcraft-cli {}", env!("CARGO_PKG_VERSION")));
            return OK;
        }
        Ok(args::Parsed::Run(task)) => (Some(task), None),
        Ok(args::Parsed::Mcp(a)) => (None, Some(a)),
        Err(e) => {
            complain(&e.to_string());
            let _ = writeln!(std::io::stderr(), "{}", args::USAGE);
            return USAGE;
        }
    };
    let (real, real_dirs) = real_data_dirs();
    let env = std::env::var_os("CLIPCRAFT_DATA_DIR");
    let allow_real = std::env::var_os("CLIPCRAFT_ALLOW_REAL_DATA");
    let mut checked = real_dirs
        .iter()
        .map(|d| Some(d.as_path()))
        .collect::<Vec<_>>();
    if checked.is_empty() {
        checked.push(None);
    }
    for dir in checked {
        if let Err(e) = guard::data_guard(
            cfg!(debug_assertions),
            env.as_deref(),
            allow_real.as_deref(),
            dir,
        ) {
            complain(&e.to_string());
            return FAILED;
        }
    }
    let Some(dir) = clipcraft_bridge::endpoint::data_dir(env, real) else {
        complain("could not find ClipCraft's data folder");
        return FAILED;
    };
    if let Some(a) = mcp_args {
        return run_mcp(dir, &a);
    }
    let Some(task) = task else {
        return USAGE;
    };
    // Connect before reading standard input: with ClipCraft closed, `copy` ends at once and the
    // text it was given is never read.
    let stream = match connect::connect(&dir) {
        Ok(s) => s,
        Err(connect::ConnectError::NotRunning) => {
            complain("ClipCraft is not running. Open it, then run this again.");
            return NOT_RUNNING;
        }
        Err(e) => {
            complain(&e.to_string());
            return FAILED;
        }
    };
    let text = if task == args::Task::CopyTemporary {
        if std::io::stdin().is_terminal() {
            complain(
                "`copy` reads the text from standard input: pipe it in, for example: printf %s \"$SECRET\" | clipcraft-cli copy --temporary",
            );
            return USAGE;
        }
        match run::read_text(std::io::stdin().lock()) {
            Ok(t) => Some(t),
            Err(e) => {
                complain(&e.to_string());
                return FAILED;
            }
        }
    } else {
        None
    };
    match run::run(stream, task, text) {
        Ok(line) => {
            say(&line);
            OK
        }
        Err(e) => {
            complain(&e.to_string());
            FAILED
        }
    }
}

/// `mcp`: check the two roots against the data folder when they are given, then serve until the
/// client closes standard input. Standard output belongs to the protocol: only standard error is
/// written to.
fn run_mcp(dir: std::path::PathBuf, args: &args::McpArgs) -> u8 {
    let files = match &args.folders {
        Some(f) => match mcp::roots::check(&f.read_root, &f.write_root, &dir) {
            Ok(r) => mcp::files::FileAccess::Flags(r),
            Err(e) => {
                complain(&e.to_string());
                return FAILED;
            }
        },
        None => mcp::files::FileAccess::Auto {
            data: dir.clone(),
            home: dirs::home_dir(),
        },
    };
    match mcp::run(dir, files) {
        Ok(()) => OK,
        Err(e) => {
            complain(&e.to_string());
            FAILED
        }
    }
}

/// The app's real data folder, as the app picks it, and every folder that holds the person's
/// real data (the guard refuses them all). On macOS the website edition uses the folder it
/// shares with the Mac App Store edition once its data moved there (#512).
fn real_data_dirs() -> (Option<std::path::PathBuf>, Vec<std::path::PathBuf>) {
    #[cfg(target_os = "macos")]
    if let Some(h) = dirs::home_dir() {
        use clipcraft_bridge::folders;
        return (
            Some(folders::website_data_dir(&h)),
            vec![folders::website_dir(&h), folders::shared_dir(&h)],
        );
    }
    let real = dirs::data_dir().map(|d| d.join("ClipCraft"));
    (real.clone(), real.into_iter().collect())
}
