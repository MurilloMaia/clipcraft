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
    let stream = connect::connect(data_dir).map_err(|e| match e {
        ConnectError::NotRunning => LinkError::NotRunning,
        ConnectError::Io(e) => LinkError::Channel(e.to_string()),
    })?;
    let response = call(stream, request).map_err(|e| LinkError::Channel(e.to_string()))?;
    response.outcome.map_err(LinkError::Refused)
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
            let dir = self.data_dir.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(exchange(&dir, &request));
            });
            rx.recv_timeout(std::time::Duration::from_secs(30))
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
