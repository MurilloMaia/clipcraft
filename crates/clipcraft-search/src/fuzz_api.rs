//! The entry point of the `filter` fuzz target in `crates/clipcraft-search/fuzz/` (see
//! `fuzz/README.md` at the top of the repository): raw bytes in, and a check of what must hold
//! for any input. A panic here is a bug in the filter parser.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpus (`fuzz/corpus/filter/`) through the same function, so a
//! crash input saved there stays fixed.

#![allow(
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::filter::{Active, Keywords, commit, parse};
use jiff::tz::TimeZone;

/// Any bytes, read as the text of the search box. Whatever it holds, reading it gives filters
/// that print and read back as themselves, committing leaves nothing more to commit, a word that
/// is not a filter is never lost, and the filters work out for any moment without a panic. The
/// first eight bytes also set the moment and the time it is tested against.
pub fn filter(data: &[u8]) {
    let (head, rest) = data.split_at(data.len().min(8));
    let mut eight = [0u8; 8];
    eight[..head.len()].copy_from_slice(head);
    let moment = i64::from_le_bytes(eight);
    let text = String::from_utf8_lossy(rest);
    for keywords in [
        Keywords::english(),
        Keywords::english()
            .with("heute", "gestern", "seit", "bis", "t")
            .with_kinds("art", "link", "farbe", "code"),
    ] {
        let live = parse(&text, &keywords);
        let done = commit(&text, &keywords);
        assert!(live.filters.len() <= text.split_whitespace().count());
        assert!(done.filters.len() <= live.filters.len());
        // What a chip took out is not in the box any more, and a second commit finds nothing.
        let again = commit(&done.text, &keywords);
        assert!(
            again.filters.is_empty(),
            "{text:?} committed twice: {again:?}"
        );
        // A filter as it is printed is read as the same filter.
        for f in live.filters.iter().chain(&done.filters) {
            let typed = format!("{} ", f.token());
            assert_eq!(
                parse(&typed, &keywords).filters,
                vec![f.clone()],
                "{typed:?}"
            );
        }
        // Matching any moment against any filters never panics, and an app filter never lets a
        // hidden item through, nor does an `is:` filter.
        for zone in [TimeZone::UTC, jiff::tz::offset(-3).to_time_zone()] {
            let active = Active::new(&live.filters, &zone, moment);
            let _ = active.matches(Some("App"), moment.unsigned_abs(), false, || None);
            let has_app = live
                .filters
                .iter()
                .any(|f| matches!(f, crate::filter::Filter::App(_)));
            let has_kind = live
                .filters
                .iter()
                .any(|f| matches!(f, crate::filter::Filter::Is(_)));
            if has_app || has_kind {
                // Hidden: not let through, whatever it would say it is.
                for k in crate::filter::Kind::ALL {
                    assert!(!active.matches(Some("App"), moment.unsigned_abs(), true, || Some(k)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
