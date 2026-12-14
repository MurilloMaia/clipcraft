//! The entry point of the `smart` fuzz target in `crates/clipcraft-text/fuzz/` (see `fuzz/README.md`
//! at the top of the repository): raw bytes in, and a check of what must hold for any input. A
//! panic here is a bug in a recogniser.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpus (`fuzz/corpus/smart/`) through the same function, so a crash
//! input saved there stays fixed.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::smart::number::{self, Separators};
use crate::smart::{Enabled, email, json, path, recognise, time};
use jiff::tz::TimeZone;

/// Any copied text, as the detail panel reads it for smart details (#226). Whatever is
/// recognised is one short line; what the details write reads back as the same thing.
pub fn smart(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    for hint in ['.', ','] {
        let d = recognise(&text, &TimeZone::UTC, hint, Enabled::ALL);
        if !d.is_empty() {
            let t = text.trim();
            assert!(t.len() <= 4096 && !t.contains('\n'), "{text:?}");
        }
        if let Some(m) = d.time {
            let back = time::parse(&m.iso_utc(), &TimeZone::UTC).expect("ISO reads back");
            assert_eq!(back.timestamp, m.timestamp);
        }
        if let Some(n) = d.number {
            assert!(
                n.plain
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '-' || c == '.'),
                "{n:?}"
            );
            for sep in [
                Separators::ENGLISH,
                Separators::DOT_GROUPS,
                Separators::SPACE_GROUPS,
            ] {
                let again =
                    number::parse(&n.grouped(sep), sep.decimal).expect("grouped reads back");
                assert_eq!(again.plain, n.plain);
            }
            for spelled in [n.hex(), n.binary(), n.octal()].into_iter().flatten() {
                let back = number::parse(&spelled, '.').expect("a prefixed integer reads back");
                assert_eq!(back.plain, n.plain);
            }
        }
        if let Some(e) = d.email {
            assert_eq!(e.address.matches('@').count(), 1, "{e:?}");
            assert_eq!(
                email::parse(&e.address).map(|x| x.address),
                Some(e.address.clone())
            );
            assert_eq!(format!("{}@{}", e.local(), e.domain()), e.address);
        }
        if let Some(p) = d.path {
            assert!(p.full.ends_with(&p.file_name), "{p:?}");
            assert!(
                !p.file_name.is_empty() && !p.file_name.contains(['/', '\\']),
                "{p:?}"
            );
            assert_eq!(path::parse(&p.full), Some(p.clone()));
        }
    }
    if let Some(min) = json::minify(&text) {
        assert!(min.len() < text.len());
        assert!(
            serde_json::from_str::<serde::de::IgnoredAny>(&min).is_ok(),
            "{min:?}"
        );
        assert_eq!(json::minify(&min), None);
    }
}

/// Any bytes, read as a pattern a person typed, a NUL, and a text (#360): the pattern goes through
/// the form's check, the matcher of the rules (alone and beside the whole catalogue) and the
/// sample-text warning; the text goes through every catalogue check. A pattern the form accepts
/// builds, never panics on any text and never reports a place outside its list.
pub fn rules(data: &[u8]) {
    use crate::rules::{CATALOG, Matcher, Scope, Source, check_pattern, sample};
    let all = String::from_utf8_lossy(data);
    let (pattern, text) = all.split_once('\0').unwrap_or((&all, &all));
    let mut sources: Vec<Source> = CATALOG
        .iter()
        .map(|e| Source::checked(e.pattern, e.check))
        .collect();
    let mine = sources.len();
    sources.push(Source::new(pattern));
    let matcher = Matcher::new(&sources);
    assert_eq!(matcher.len(), sources.len());
    for e in CATALOG {
        assert!(
            matcher
                .error(CATALOG.iter().position(|x| x.id == e.id).expect("listed"))
                .is_none()
        );
    }
    let accepted = check_pattern(pattern).is_ok();
    if accepted {
        assert!(matcher.error(mine).is_none(), "{pattern:?}");
        let _ = sample::broad(pattern);
    }
    for scope in [Scope::Copy, Scope::Anywhere] {
        let hits = matcher.matching(text, scope);
        assert!(hits.iter().all(|&i| i < sources.len()), "{hits:?}");
        assert!(hits.windows(2).all(|w| w[0] < w[1]), "in order: {hits:?}");
        assert_eq!(matcher.first(text, scope), hits.first().copied());
    }
    // "Try a text": the same rules as `matching` anywhere, each with a place the dialog can cut
    // the text at.
    let found = matcher.found(text);
    let sources: Vec<usize> = found.iter().map(|f| f.source).collect();
    assert_eq!(sources, matcher.matching(text, Scope::Anywhere));
    for f in &found {
        assert!(f.start <= f.end && f.count >= 1, "{f:?}");
        assert!(text.get(f.start..f.end).is_some(), "{f:?}");
    }
}

/// Run on the seed corpus `fuzz/corpus/transform/` by the unit tests; it is not a fuzz target of
/// its own yet (that is a line in the fuzz workflow). Any bytes, read as a text to convert and, split at the first NUL, a pair for "Search and
/// replace" (#425, #426): every transform runs on the text and none panics. Encoding then decoding
/// gives the text back, a decode that works gives text that encodes to what it was read from
/// (up to the padding and white space Base64 forgives), a hash is 64 hexadecimal digits, and a
/// pair that is refused is refused for any text.
pub fn transform(data: &[u8]) {
    use crate::transform::{Replace, Transform, TransformError};
    let all = String::from_utf8_lossy(data);
    let (text, pair) = all.split_once('\0').unwrap_or((&all, ""));
    let (find, with) = pair.split_once('\0').unwrap_or((pair, ""));
    let none = Replace::default();
    for t in Transform::ALL {
        let _ = t.try_apply(text, &none);
    }
    let ok = |t: Transform, s: &str| t.try_apply(s, &none).expect("this transform cannot fail");
    assert_eq!(ok(Transform::Sha256, text).len(), 64);
    for (enc, dec) in [
        (Transform::Base64Encode, Transform::Base64Decode),
        (Transform::UrlEncode, Transform::UrlDecode),
    ] {
        let once = ok(enc, text);
        assert_eq!(ok(dec, &once), text, "{enc:?}");
    }
    // Anything may be offered to a decoder: it answers with text or says why not.
    for dec in [Transform::Base64Decode, Transform::UrlDecode] {
        match dec.try_apply(text, &none) {
            Ok(out) => {
                let back = if dec == Transform::Base64Decode {
                    Transform::Base64Encode
                } else {
                    Transform::UrlEncode
                };
                assert_eq!(
                    ok(dec, &ok(back, &out)),
                    out,
                    "a decoded text encodes and decodes again"
                );
            }
            Err(e) => assert!(!matches!(e, TransformError::InvalidPattern { .. })),
        }
    }
    for regex in [false, true] {
        let pair = Replace {
            find: find.to_string(),
            with: with.to_string(),
            regex,
        };
        let first = pair.apply(text);
        if find.is_empty() {
            assert_eq!(first.as_deref(), Ok(text));
        }
        if first.is_err() {
            // A pattern that does not build is refused for every text, even an empty one.
            assert!(pair.apply("").is_err());
        }
    }
}

#[cfg(test)]
mod tests;
