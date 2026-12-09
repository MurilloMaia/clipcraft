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
mod tests {
    use super::*;
    use clipcraft_bridge::protocol::Status;

    fn status() -> Status {
        Status {
            version: "1.2.3".into(),
            saving: false,
            skip_next: true,
            items: 12,
            pinned: 2,
            snippets: 40,
            kept_folders: 0,
            time_zone: "America/Sao_Paulo".into(),
            rules: Vec::new(),
            own_rules: 0,
        }
    }

    #[test]
    fn each_task_sends_the_command_it_names() {
        assert_eq!(command(Task::Pause, None), Command::Pause);
        assert_eq!(
            command(Task::Clear, None),
            Command::Clear { keep_pinned: true }
        );
        assert_eq!(
            command(Task::CopyTemporary, Some("s".into())),
            Command::Copy {
                text: "s".into(),
                keep: Keep::Temporary
            }
        );
        assert_eq!(command(Task::Status { json: true }, None), Command::Status);
    }

    #[test]
    fn the_output_says_what_happened_and_never_the_text() {
        let line = |task, reply: Reply| render(task, &reply).expect("an answer to the task");
        assert_eq!(
            line(
                Task::Pause,
                Reply::State {
                    saving: false,
                    skip_next: false
                }
            ),
            "Saving is paused."
        );
        assert_eq!(
            line(
                Task::Resume,
                Reply::State {
                    saving: true,
                    skip_next: false
                }
            ),
            "Saving is on."
        );
        let text = line(Task::Status { json: false }, Reply::Status(status()));
        assert!(
            text.contains("saving: paused") && text.contains("items: 12"),
            "{text}"
        );
        let json = line(Task::Status { json: true }, Reply::Status(status()));
        assert!(
            json.starts_with('{') && json.contains(r#""items":12"#),
            "{json}"
        );
        assert!(line(Task::Clear, Reply::Cleared { removed: 3 }).contains("3 item(s)"));
        assert!(
            line(
                Task::CopyTemporary,
                Reply::Copied {
                    clipboard: true,
                    saved: false
                }
            )
            .contains("did not keep it")
        );
    }

    #[test]
    fn an_answer_that_is_not_for_the_task_is_not_trusted() {
        assert_eq!(render(Task::Show, &Reply::Cleared { removed: 1 }), None);
        // "Pause" must not claim success when the app says saving is on.
        assert_eq!(
            render(
                Task::SkipNext,
                &Reply::State {
                    saving: true,
                    skip_next: false
                }
            ),
            None
        );
    }

    #[test]
    fn the_text_of_a_copy_loses_one_trailing_newline_and_nothing_else() {
        let read = |b: &[u8]| read_text(b).ok();
        assert_eq!(read(b"secret\n").as_deref(), Some("secret"));
        assert_eq!(read(b"secret\r\n").as_deref(), Some("secret"));
        assert_eq!(read(b"  two\n\n").as_deref(), Some("  two\n"));
        assert_eq!(read(b"a b").as_deref(), Some("a b"));
        assert!(read_text(&b"\n"[..]).is_err());
        assert!(read_text(&b""[..]).is_err());
        assert!(read_text(&[0xff, 0xfe][..]).is_err());
        let long = vec![b'a'; MAX_TEXT_BYTES + 1];
        assert!(read_text(&long[..]).is_err());
        assert!(read_text(&long[..MAX_TEXT_BYTES]).is_ok());
    }
}
