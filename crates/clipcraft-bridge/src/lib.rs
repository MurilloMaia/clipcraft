//! The bridge between a running ClipCraft and the programs that drive it (`clipcraft-cli` and
//! its MCP server, `clipcraft-cli mcp`; docs/dev/mcp.md): what a message looks like, how
//! messages are framed on a stream, and the one place that decides whether a caller may do
//! something.
//!
//! Nothing here opens a socket, a pipe or a file: the app and the CLI each bring their own
//! stream (a Unix domain socket, a Windows named pipe, or a buffer in a test) and hand it to
//! [`serve::serve_connection`] or [`client::call`]. So all of it is tested in one process, and
//! the decoder is fuzzed (`crates/clipcraft-bridge/fuzz`).
//!
//! # Wire format
//!
//! One JSON object per line (`\n`), at most [`frame::MAX_FRAME_BYTES`] long, UTF-8. The caller
//! sends a request and reads one response per request, in order.
//!
//! ```text
//! -> {"v":1,"id":7,"client":{"name":"clipcraft-cli","version":"0.13.0"},"method":"clear","params":{"keep_pinned":true}}
//! <- {"v":1,"id":7,"ok":true,"result":{"kind":"cleared","removed":12}}
//! <- {"v":1,"id":7,"ok":false,"error":{"code":"denied","message":"..."}}
//! ```
//!
//! * `v` is [`protocol::PROTOCOL_VERSION`]. A server that does not speak the version answers
//!   `unsupported_version` and keeps the connection; a change that old callers can still read
//!   (a new method, a new optional field) does not bump it.
//! * `id` is the caller's number; the response carries it back (`null` when the request was
//!   too broken to have one).
//! * `client` says who is calling. It is self-declared: the name is for the activity log and
//!   the pairing sheet, never a proof of anything.
//! * `auth` (`client_id` and `token`, [`ai::Credentials`]) is sent only by a paired AI tool. A
//!   request without it is the local user's control command.
//! * `method` and `params` are the [`protocol::Command`].
//!
//! # Authorization
//!
//! Every request passes [`auth::Authorizer::authorize`] before anything runs. The implementation
//! here, [`auth::LocalUser`], allows what the local user may do with the control commands and
//! refuses the MCP commands. The app implements the same trait for paired AI tools (its
//! `ai_bridge::AppAuthorizer`): the switch, the token and the per-client grant for the scopes in
//! [`protocol::Scope`]. Each command says which scope it needs ([`protocol::Command::scope`]),
//! and a second one where it has one ([`protocol::Command::also_needs`]).
//!
//! # The MCP commands
//!
//! Their parameters, limits and answers are plain data in [`ai`] (pairing, snippets), [`history`]
//! (search and read), [`mod@write`] (saving snippets), [`clipboard`] (the clipboard, the paste queue,
//! pins, opening a Secret) and [`files`] (export, import, the tidy-up plan, deleting history
//! items). No command carries a file path: `clipcraft-cli` is the one that opens files.

pub mod ai;
pub mod auth;
pub mod client;
pub mod clipboard;
pub mod endpoint;
pub mod files;
pub mod folders;
pub mod frame;
pub mod history;
pub mod protocol;
pub mod serve;
pub mod write;

// The `decode` fuzz target's entry point (crates/clipcraft-bridge/fuzz): built for `cargo fuzz`
// and for the tests only.
#[cfg(any(fuzzing, test))]
pub mod fuzz_api;
