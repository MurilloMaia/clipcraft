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

impl App for Socket {
    fn call(
        &self,
        who: &ClientInfo,
        creds: Option<&Credentials>,
        command: Command,
    ) -> Result<Reply, LinkError> {
        let stream = connect::connect(&self.data_dir).map_err(|e| match e {
            ConnectError::NotRunning => LinkError::NotRunning,
            ConnectError::Io(e) => LinkError::Channel(e.to_string()),
        })?;
        let request = Request {
            id: self.next.fetch_add(1, Ordering::Relaxed),
            client: who.clone(),
            credentials: creds.cloned(),
            command,
        };
        let response = call(stream, &request).map_err(|e| LinkError::Channel(e.to_string()))?;
        response.outcome.map_err(LinkError::Refused)
    }
}
