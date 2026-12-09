//! The matcher behind ClipCraft's two lists of text rules (#360): the sensitive-text rules of
//! Settings → Privacy & secrets and the "Don't save text like this" patterns of Settings →
//! Exclusions. Both are the same thing, a list of patterns asked about a text, so both use
//! [`Matcher`]: every pattern compiled once into a `RegexSet`, one size limit, one window.
//!
//! * [`catalog`]: the ready-made rules (documents, banking and contact formats of several
//!   regions), each a regular expression and a [`Check`] (checksum and boundaries) run on every
//!   match, with two made-up example texts and the [`Region`] it belongs to.
//! * [`matcher`]: [`Matcher`], [`Scope`] (what a copy sees, what an AI tool's read sees) and
//!   [`check_pattern`], the reasons a person's own pattern is refused.
//! * [`sample`]: the ordinary texts a new rule is tried on, so a pattern that would catch most of
//!   what people copy is flagged before it is saved ([`sample::broad`]).
//!
//! No window, no clock, no file: text in, an answer out. Everything made up here (the example
//! numbers) belongs to no one.

pub mod catalog;
mod check;
pub mod matcher;
pub mod sample;

pub use catalog::{
    CATALOG, Entry, Family, PRESETS, Preset, Tag, entry, preset, preset_for_pattern,
};
pub use check::Check;
pub use matcher::{
    COPY_OUTSIDE_CHARS, COPY_WINDOW_BYTES, Found, Matcher, PatternError, SIZE_LIMIT, Scope, Source,
    check_pattern,
};

#[cfg(test)]
mod tests;
