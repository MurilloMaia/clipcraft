//! The MCP server's way to the running app: one connection per call, over the control channel
//! (`connect`). Behind a trait so the tests can put an app of their own at the other end.

use crate::connect::{self, ConnectError};
use clipcraft_bridge::ai::Credentials;
use clipcraft_bridge::client::call;
use clipcraft_bridge::protocol::{ClientInfo, Command, ErrorBody, Reply, Request};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// Why a call did not get an answer it can use.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// ClipCraft is not running (or not the copy whose data folder this is).
    #[error("ClipCraft is not running")]
    NotRunning,
    /// ClipCraft answered, and said no.
    #[error("{0}")]
    Refused(ErrorBody),
    /// The channel failed or the answer could not be read.
    #[error("could not talk to ClipCraft: {0}")]
    Channel(String),
}

/// The app, as far as the MCP server is concerned.
pub trait App: Send + Sync + 'static {
    /// Send `command` as `who`, with `creds` when the caller is a paired tool.
    fn call(
        &self,
        who: &ClientInfo,
        creds: Option<&Credentials>,
        command: Command,
    ) -> Result<Reply, LinkError>;
}

/// The control channel of the app whose data folder this is.
pub struct Socket {
    data_dir: PathBuf,
    next: AtomicU64,
}

impl Socket {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            next: AtomicU64::new(1),
        }
    }
}

/// One request to the app at `data_dir`, and its answer.
fn exchange(data_dir: &std::path::Path, request: &Request) -> Result<Reply, LinkError> {
    let wait = wait_secs(&request.command);
    let stream = connect::connect_waiting(data_dir, wait).map_err(|e| match e {
        ConnectError::NotRunning => LinkError::NotRunning,
        ConnectError::Io(e) => LinkError::Channel(e.to_string()),
    })?;
    let response = call(stream, request).map_err(|e| LinkError::Channel(e.to_string()))?;
    response.outcome.map_err(LinkError::Refused)
}

/// How long to wait for the app's answer: longer for a change the person may be asked about.
fn wait_secs(command: &Command) -> u64 {
    // A change the person is asked about waits for them: an update, a batch of new snippets, adding a file's snippets
    // (a plan asks no one), deleting snippets and deleting history items.
    if matches!(
        command,
        Command::SnippetsExportAsk(_) | Command::SnippetsImportAsk(_)
    ) {
        // The person chooses a file in a window (and, to add, answers a question after it).
        connect::FILE_WINDOW_WAIT_SECS
    } else if matches!(
        command,
        Command::SnippetUpdate(_)
            | Command::SnippetsCreate(_)
            | Command::SnippetDelete(_)
            | Command::HistoryDelete(_)
    ) || matches!(&command, Command::SnippetsImport(p) if !p.dry_run)
    {
        connect::ASKING_WAIT_SECS
    } else {
        10
    }
}

impl App for Socket {
    fn call(
        &self,
        who: &ClientInfo,
        creds: Option<&Credentials>,
        command: Command,
    ) -> Result<Reply, LinkError> {
        let request = Request {
            id: self.next.fetch_add(1, Ordering::Relaxed),
            client: who.clone(),
            credentials: creds.cloned(),
            command,
        };
        // A Unix socket has read and write time-outs (`connect`). A Windows pipe has none, and
        // this program may not call the system to cancel one: the call runs on a thread and is
        // given up on after a while (the thread ends with the process).
        #[cfg(windows)]
        {
            let command_kind = request.command.clone();
            let dir = self.data_dir.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(exchange(&dir, &request));
            });
            let wait = wait_secs(&command_kind).max(30);
            rx.recv_timeout(std::time::Duration::from_secs(wait))
                .unwrap_or_else(|_| {
                    Err(LinkError::Channel(
                        "ClipCraft did not answer in time".into(),
                    ))
                })
        }
        #[cfg(not(windows))]
        {
            exchange(&self.data_dir, &request)
        }
    }
}
