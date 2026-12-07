# clipcraft-selection

One selection model for every list that can pick more than one row: the ids in the order they
were picked, where a Shift range started, and how the picked items are joined for one paste.
Plain functions with no screen in them, so the rules are tested without drawing anything.

An internal crate of [ClipCraft](../../README.md) (`publish = false`): its API is only what the app
uses and can change at any time. The module comment in [`src/lib.rs`](src/lib.rs) has the rules;
[ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit together.
