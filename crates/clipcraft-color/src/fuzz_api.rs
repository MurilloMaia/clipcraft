//! The entry point of the `color` fuzz target in `crates/clipcraft-color/fuzz/` (see
//! `fuzz/README.md` at the top of the repository): raw bytes in, and a check of what must hold for
//! any input. A panic here is a bug in the parser.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpus (`fuzz/corpus/color/`) through the same function, so a crash
//! input saved there stays fixed.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate as color;
use crate::{Format, Options};

/// Any copied text, as Settings → Content types and the swatches read it as a colour (#219). Whatever
/// reads is one short line with no control characters; it is written as HEX and as RGB and reads
/// back as exactly the same colour, and as HSL reads back too, with the same opacity.
pub fn color(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    for bare_hex in [false, true] {
        for names in [false, true] {
            let opts = Options { bare_hex, names };
            let Some(c) = color::parse(&text, opts) else {
                continue;
            };
            let t = text.trim();
            assert!(t.len() <= 80 && !t.chars().any(char::is_control), "{t:?}");
            for f in [Format::Hex, Format::Rgb] {
                assert_eq!(color::parse(&f.write(c), opts), Some(c), "{f:?} {c:?}");
            }
            let back = color::parse(&Format::Hsl.write(c), opts).expect("HSL reads back");
            assert_eq!(back.a, c.a);
        }
    }
}

#[cfg(test)]
mod tests;
