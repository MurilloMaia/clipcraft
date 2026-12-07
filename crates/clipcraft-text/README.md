# clipcraft-text

Plain text work that needs no window: links ([`src/link.rs`](src/link.rs): recognise a web
address, remove tracking parameters, write a Markdown link) and the "Paste as" text transforms
([`src/transform.rs`](src/transform.rs)). Nothing here draws, reads the clipboard or reaches the
network.

An internal crate of [ClipCraft](../../README.md) (`publish = false`): its API is only what the app
uses and can change at any time.
[ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit together.
