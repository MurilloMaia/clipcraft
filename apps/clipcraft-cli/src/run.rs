//! Doing one task: send the command, and say what happened in a sentence a script can log.
//! Never prints what is in the history or in a secret: the protocol has no such answer, and the
//! text of a `copy` is never repeated.

use crate::args::Task;
use clipcraft_bridge::client::{CallError, call};
use clipcraft_bridge::protocol::{
    ClientInfo, Command, ErrorBody, Keep, MAX_TEXT_BYTES, Reply, Request,
};
use std::io::{Read, Write};

/// Why a task did not finish.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("{0}")]
    Call(#[from] CallError),
    /// ClipCraft answered, and said no.
    #[error("ClipCraft refused: {0}")]
    Refused(ErrorBody),
    /// An answer that does not belong to the command.
    #[error("ClipCraft sent an answer that does not belong to this command")]
    Unexpected,
}

/// Who this program says it is.
pub fn client() -> ClientInfo {
    ClientInfo::new("clipcraft-cli", Some(env!("CARGO_PKG_VERSION")))
}

/// The command of the protocol for a task. `text` is what `copy` reads from standard input.
pub fn command(task: Task, text: Option<String>) -> Command {
    match task {
        Task::Pause => Command::Pause,
        Task::Resume => Command::Resume,
        Task::SkipNext => Command::SkipNext,
        Task::Status { .. } => Command::Status,
        Task::Show => Command::Show,
        Task::Clear => Command::Clear { keep_pinned: true },
        Task::CopyTemporary => Command::Copy {
            text: text.unwrap_or_default(),
            keep: Keep::Temporary,
        },
    }
}

/// Send `task` over `stream` and return what to print.
pub fn run<S: Read + Write>(
    stream: S,
    task: Task,
    text: Option<String>,
) -> Result<String, RunError> {
    let request = Request::new(1, client(), command(task, text));
    let response = call(stream, &request)?;
    let reply = response.outcome.map_err(RunError::Refused)?;
    render(task, &reply).ok_or(RunError::Unexpected)
}

/// The line to print for `reply`, or None when it is not an answer to `task`.
pub fn render(task: Task, reply: &Reply) -> Option<String> {
    Some(match (task, reply) {
        (Task::Pause | Task::Resume, Reply::State { saving: false, .. }) => {
            "Saving is paused.".to_string()
        }
        (Task::Pause | Task::Resume, Reply::State { saving: true, .. }) => {
            "Saving is on.".to_string()
        }
        (Task::SkipNext, Reply::State { skip_next: true, .. }) => {
            "The next copy will not be saved.".to_string()
        }
        (Task::Status { json: true }, Reply::Status(s)) => serde_json::to_string(s).ok()?,
        (Task::Status { json: false }, Reply::Status(s)) => {
            let yes = |b: bool| if b { "yes" } else { "no" };
            format!(
                "ClipCraft {}\nsaving: {}\nskip next copy: {}\nitems: {}\npinned: {}\nsnippets: {}",
                s.version,
                if s.saving { "on" } else { "paused" },
                yes(s.skip_next),
                s.items,
                s.pinned,
                s.snippets
            )
        }
        (Task::Show, Reply::Done) => "Opened ClipCraft.".to_string(),
        (Task::Clear, Reply::Cleared { removed }) => {
            format!("Cleared {removed} item(s); pinned items kept.")
        }
        (Task::CopyTemporary, Reply::Copied { clipboard, saved }) => match (clipboard, saved) {
            (true, true) => "Copied. It is also a temporary item in ClipCraft.".to_string(),
            (true, false) => {
                "Copied to the clipboard only: ClipCraft did not keep it (saving is paused, or Settings leave it out).".to_string()
            }
            (false, true) => "Not copied to the clipboard; kept as a temporary item.".to_string(),
            (false, false) => "Nothing was copied or kept.".to_string(),
        },
        _ => return None,
    })
}

/// Why standard input is not a text to copy.
#[derive(Debug, thiserror::Error)]
pub enum TextError {
    #[error("could not read standard input: {0}")]
    Read(#[from] std::io::Error),
    #[error("the text is longer than {MAX_TEXT_BYTES} bytes")]
    TooLong,
    #[error("the text is not valid UTF-8")]
    NotUtf8,
    #[error("there is nothing to copy")]
    Empty,
}

/// The text of a `copy`, from `input`: one trailing newline is dropped (`echo secret | ...`
/// must not paste a line break into a form), and the rest is kept as it is.
pub fn read_text<R: Read>(input: R) -> Result<String, TextError> {
    let mut bytes = Vec::new();
    input
        .take(MAX_TEXT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_TEXT_BYTES {
        return Err(TextError::TooLong);
    }
    let mut text = String::from_utf8(bytes).map_err(|_| TextError::NotUtf8)?;
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    if text.trim().is_empty() {
        return Err(TextError::Empty);
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
