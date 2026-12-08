//! `clipcraft-cli`: a small command line for scripts, talking to the running ClipCraft.
//! The work is in the library (`lib.rs`); this is only the process around it.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    ExitCode::from(clipcraft_cli::run_process(&args))
}
