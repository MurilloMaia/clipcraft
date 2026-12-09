//! ClipCraft's keymap (#366): the one registry of every shortcut, its defaults on each
//! system, where it works, whether it can be changed, and the logic around it: reading the
//! person's changes, finding clashes, remapping with undo, and writing only what differs.
//!
//! No window and no system call, so all three systems are tested on any machine. The app turns
//! its key events into a [`Chord`] and asks the [`Keymap`]; the screens show keys from it, so
//! what is shown cannot drift from what is handled. `docs/specs/shortcuts.md` is the design.

mod chord;
// The entry points of the fuzz targets (`crates/clipcraft-keymap/fuzz/`), built for `cargo fuzz` and
// the tests only.
#[cfg(any(fuzzing, test))]
pub mod fuzz_api;
mod keymap;
mod registry;
mod rules;
mod scope;

pub use chord::{Chord, Key, Mods, Os, Part};
pub use keymap::{
    Bound, Change, Dynamic, Keymap, MAX_CHORDS, Other, OtherKind, Problem, Report, State, Step,
    Which,
};
pub use registry::{
    ACTIONS, Action, Def, Fixed, Flag, OsSet, RETIRED, Remap, When, find, is_global,
};
pub use rules::{Desktop, Note, Why, advice, global_refusal, in_app_refusal};
pub use scope::{Scope, sets_overlap};

#[cfg(test)]
mod tests;
