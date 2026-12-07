# clipcraft-color

Which copied texts are one colour (`#3999D8`, `rgb(…)`, `hsl(…)`, and optionally bare hex and CSS
names), and the same colour written as HEX, RGB or HSL. Plain text work: no egui, no system call,
so it is tested and fuzzed alone (`fuzz/fuzz_targets/color.rs`).

An internal crate of [ClipCraft](../../README.md) (`publish = false`): its API is only what the app
uses and can change at any time. The module comment in [`src/lib.rs`](src/lib.rs) has the rules;
[ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit together.
