//! `clipcraft-cli mcp` (#315): an MCP server over stdio for the running ClipCraft.
//!
//! * [`server`]: the MCP handler (`rmcp`), the pairing, and the words of a refusal.
//! * [`clipboard`]: the clipboard, paste queue, pin and secret tools (#318).
//! * [`history`]: the history tools and the recent-items resource (#317).
//! * [`files`]: the file and tidy-up tools (#319): the only code that touches a path a tool named.
//! * [`tools`]: the tools, their schemas and what a call becomes on the bridge.
//! * [`link`]: the way to the app (the control channel), behind a trait for the tests.
//! * [`clients`]: `mcp-clients.json`, the tokens of the paired tools.
//! * [`roots`]: `--automation-read-root` and `--automation-write-root`, and the roots a client
//!   offers (#358).
//!
//! Standard output is the protocol and nothing else; messages for a person go to standard error.
//! This process holds no policy: it never reads ClipCraft's settings or history, and a tool's
//! rights are whatever the app says each request is allowed (docs/dev/mcp.md).

pub mod clients;
pub mod clipboard;
pub mod files;
pub mod history;
pub mod link;
pub mod roots;
pub mod server;
pub mod tools;

#[cfg(test)]
mod tests;

use rmcp::ServiceExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Why the server could not run.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("could not start the async runtime: {0}")]
    Runtime(#[from] std::io::Error),
    /// The client did not open with a request this server speaks: only MCP 2026-07-28 is.
    #[error(
        "the MCP client did not start a 2026-07-28 session (this server speaks only revision 2026-07-28): {0}"
    )]
    Start(String),
    #[error("the MCP connection failed: {0}")]
    Serve(String),
}

/// Serve MCP on standard input and output until the client closes it.
pub fn run(data_dir: PathBuf, files: files::FileAccess) -> Result<(), RunError> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let app = Arc::new(link::Socket::new(data_dir.clone()));
    let server = server::ClipCraftMcp::with_files(app, clients::Clients::new(&data_dir), files);
    let outcome = rt.block_on(async move {
        let running = server
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|e| RunError::Start(e.to_string()))?;
        running
            .waiting()
            .await
            .map(|_| ())
            .map_err(|e| RunError::Serve(e.to_string()))
    });
    // A read of standard input cannot be cancelled: do not wait for one.
    rt.shutdown_timeout(Duration::from_millis(200));
    outcome
}
