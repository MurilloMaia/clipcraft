# clipcraft-cli

The `clipcraft-cli` binary: a small command line for scripts, and an MCP server for AI tools.
It does nothing by itself. It sends each request to the **running** ClipCraft over the channel
in its data folder (a Unix domain socket, or a named pipe on Windows) and prints the answer.
It comes with every download, next to the app
([README → From a script](../../README.md#from-a-script)).

- **The commands** ([`src/args.rs`](src/args.rs), [`src/run.rs`](src/run.rs)): `pause`, `resume`,
  `skip-next`, `status [--json]`, `show`, `clear --keep-pinned` and `copy --temporary` (the text
  from standard input). No command prints the history or a secret. Exit status: 0 done, 1 refused
  or failed, 2 ClipCraft is not running, 64 wrong usage.
- **`mcp`** ([`src/mcp/`](src/mcp)): an MCP server over standard input and output (the `rmcp`
  SDK, revision 2026-07-28 only), with no options needed (`--automation-read-root` and
  `--automation-write-root` together are optional: without them the file tools use the client's
  roots, else a file window ClipCraft shows). It holds no policy: the person pairs each tool and sets its grants in ClipCraft,
  Settings → AI tools, and the app checks every call. It keeps the paired tools' tokens in
  `mcp-clients.json` in the data folder, and it is the only code that touches a path a tool
  names (`src/mcp/roots.rs`).
- **The guard** ([`src/guard.rs`](src/guard.rs)): a debug build refuses to run without
  `CLIPCRAFT_DATA_DIR`, or with the real data folder, as the app does.
- [`tests/`](tests): the two-process tests, which start the app with `--headless`. The
  `tool_args` fuzz target is in [`fuzz/`](fuzz/) (see [fuzz/README.md](../../fuzz/README.md)).

No egui, no eframe and no keyring; `tokio` and `rmcp` are only here, never in the app. The
protocol is the [`clipcraft-bridge`](../../crates/clipcraft-bridge/README.md) crate.
[docs/dev/mcp.md](../../docs/dev/mcp.md) has the decisions and what each tool does, and
[docs/dev/testing.md](../../docs/dev/testing.md#control-channel-and---headless) how to test it.
