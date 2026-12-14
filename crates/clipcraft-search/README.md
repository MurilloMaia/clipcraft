# clipcraft-search

The search modes (idea from Maccy): exact, fuzzy, pattern (regular expression) and mixed, where
the matches are (for highlighting), `Query` (a search text compiled once) and `Queries`, which
keeps the last few so a screen can ask for "the query for this text" every frame. `filter` reads
the filters the search box can hold (`app:Safari`, `today`, `7d`, `since:2026-12-01`, #424) and
tests an item against them; it has a fuzz target (`fuzz/`, `filter`).

No egui and no system call, so it is tested alone. An internal crate of
[ClipCraft](../../README.md) (`publish = false`): its API is only what the app uses and can change
at any time. [ARCHITECTURE.md](../../ARCHITECTURE.md#workspace-layout) says how the crates fit
together.
