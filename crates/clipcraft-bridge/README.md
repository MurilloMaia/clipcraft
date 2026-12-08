# clipcraft-bridge

The local control protocol between a running ClipCraft and the programs that drive it
(`clipcraft-cli` and its MCP server):

- **The messages** ([`src/protocol.rs`](src/protocol.rs)): one JSON object per line, with `v`
  (`PROTOCOL_VERSION`), `id`, `client`, `method` and `params`; every `Command`, its `Reply`, the
  error codes, and the seven scopes (`Scope`) a command can need. The parameters of the MCP
  commands, with their limits, are in `ai`, `history`, `write`, `clipboard` and `files`.
- **Framing** ([`src/frame.rs`](src/frame.rs)): a line is at most `MAX_FRAME_BYTES` long.
- **The one place that decides** ([`src/auth.rs`](src/auth.rs)): every request passes an
  `Authorizer` before anything runs. `LocalUser` is the rule for a request with no credentials;
  the app adds the per-client grants of Settings → AI tools.
- **Both ends** ([`src/serve.rs`](src/serve.rs), [`src/client.rs`](src/client.rs)): serving a
  connection (one deadline per request, `REQUEST_BUDGET`) and making a call, over any stream.
- **Where the channel is** ([`src/endpoint.rs`](src/endpoint.rs)): `control.sock` in the data
  folder on macOS and Linux; on Windows a named pipe whose name is written to `control.pipe`.

Nothing here opens a socket, a pipe or a file: the app (`apps/clipcraft/src/control.rs`) and the
CLI bring their own stream, so all of it is tested in one process. The `decode` fuzz target is in
[`fuzz/`](fuzz/), with its seeds (see [fuzz/README.md](../../fuzz/README.md)).

No egui and no system call. An internal crate of [ClipCraft](../../README.md)
(`publish = false`): its API is only what the app and `clipcraft-cli` use and can change at any
time. [docs/dev/mcp.md](../../docs/dev/mcp.md) has the decisions behind it, and
[docs/dev/testing.md](../../docs/dev/testing.md#control-channel-and---headless) how it is tested.
