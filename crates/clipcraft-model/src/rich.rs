//! The formatting kept beside a copied text (#220): the HTML and the RTF the app that was
//! copied from put on the clipboard next to the plain text.
//!
//! It is only ever put back on the clipboard. Nothing here renders it, runs it or fetches
//! anything it names; the plain text stays the item's content for the list, the search and the
//! detection of passwords.
//!
//! In a row of `history.db` it is the item's `rich` field: small, as `{"html": "...", "rtf":
//! "..."}`, and, above [`PACK_ABOVE`] bytes, as `{"z": "<base64 of the deflated JSON>"}` when
//! that is smaller. It is read leniently: a value that can't be read (a field of the wrong type,
//! damaged base64 or deflate, an unpacked size above [`MAX_UNPACKED`], a form over the size cap)
//! reads as no formatting, never as an error, so the text of the item always loads.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::{Read, Write};
use std::sync::Arc;

/// The most bytes one form (the HTML, or the RTF) may have. A form above it is not kept: the
/// item is saved as plain text, without an error.
pub const MAX_FORM_BYTES: usize = 256 * 1024;

/// Above this many bytes (both forms together) the row is written deflated, if that is smaller.
pub const PACK_ABOVE: usize = 2048;

/// The most a packed value may unpack to: a damaged or hostile file can't make a small row grow
/// without bound in memory.
pub const MAX_UNPACKED: usize = 2 * MAX_FORM_BYTES + 4096;

/// How many bytes of formatting the whole history may keep. Over it, the oldest items lose
/// theirs first (their text stays).
pub const MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;

/// The formatting of a copied text. At least one form is there (see [`Rich::new`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rich {
    /// An HTML fragment or document, as the clipboard held it.
    pub html: Option<Arc<str>>,
    /// Rich Text Format, as the clipboard held it (macOS only so far). Shared like the HTML, so
    /// that copying the history for a save doesn't copy every kilobyte of it.
    pub rtf: Option<Arc<str>>,
}

impl Rich {
    /// The forms worth keeping: one that is blank, over [`MAX_FORM_BYTES`], has a NUL (a C
    /// string would end there) or, for RTF, doesn't start like an RTF document is dropped. None
    /// when nothing is left.
    pub fn new(html: Option<String>, rtf: Option<String>) -> Option<Rich> {
        let html = html.filter(|h| usable(h));
        let rtf = rtf.filter(|r| usable_rtf(r));
        (html.is_some() || rtf.is_some()).then(|| Rich {
            html: html.map(Arc::from),
            rtf: rtf.map(Arc::from),
        })
    }

    /// `self` if every form passes the checks of [`Rich::new`], else what is left of it.
    pub fn checked(self) -> Option<Rich> {
        let html_ok = self.html.as_deref().is_none_or(usable);
        let rtf_ok = self.rtf.as_deref().is_none_or(usable_rtf);
        if html_ok && rtf_ok && (self.html.is_some() || self.rtf.is_some()) {
            return Some(self);
        }
        Rich::new(
            self.html.as_deref().map(str::to_string),
            self.rtf.as_deref().map(str::to_string),
        )
    }

    /// How many bytes it holds (what the history's total is counted in).
    pub fn bytes(&self) -> usize {
        self.html.as_ref().map_or(0, |h| h.len()) + self.rtf.as_ref().map_or(0, |r| r.len())
    }

    /// The same without its RTF: what a platform that can only write HTML puts back. None when
    /// the RTF was the only form.
    pub fn without_rtf(&self) -> Option<Rich> {
        self.html.as_ref().map(|h| Rich {
            html: Some(Arc::clone(h)),
            rtf: None,
        })
    }

    /// The JSON it is written as (see the module's text).
    fn to_json(&self) -> Value {
        let mut o = Map::new();
        if let Some(h) = &self.html {
            o.insert("html".into(), Value::String(h.to_string()));
        }
        if let Some(r) = &self.rtf {
            o.insert("rtf".into(), Value::String(r.to_string()));
        }
        let plain = Value::Object(o);
        if self.bytes() <= PACK_ABOVE {
            return plain;
        }
        match pack(&plain.to_string()) {
            Some(z) if z.len() < self.bytes() => {
                let mut o = Map::new();
                o.insert("z".into(), Value::String(z));
                Value::Object(o)
            }
            _ => plain,
        }
    }

    /// Read what [`Self::to_json`] wrote (a key a later build adds is ignored). None when there
    /// is nothing usable in it.
    pub fn from_json(v: &Value) -> Option<Rich> {
        let o = v.as_object()?;
        if let Some(z) = o.get("z") {
            let inner: Value = serde_json::from_str(&unpack(z.as_str()?)?).ok()?;
            let inner = inner.as_object()?;
            return Rich::new(text(inner, "html"), text(inner, "rtf"));
        }
        Rich::new(text(o, "html"), text(o, "rtf"))
    }
}

fn usable(form: &str) -> bool {
    !form.trim().is_empty() && form.len() <= MAX_FORM_BYTES && !form.contains('\0')
}

fn usable_rtf(form: &str) -> bool {
    usable(form) && form.trim_start().starts_with("{\\rtf")
}

fn text(o: &Map<String, Value>, key: &str) -> Option<String> {
    o.get(key).and_then(Value::as_str).map(str::to_string)
}

fn pack(json: &str) -> Option<String> {
    let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(json.as_bytes()).ok()?;
    Some(STANDARD.encode(enc.finish().ok()?))
}

fn unpack(z: &str) -> Option<String> {
    let bytes = STANDARD.decode(z).ok()?;
    let mut out = String::new();
    // One byte over the limit tells "exactly the limit" from "more".
    flate2::read::DeflateDecoder::new(bytes.as_slice())
        .take(MAX_UNPACKED as u64 + 1)
        .read_to_string(&mut out)
        .ok()?;
    (out.len() <= MAX_UNPACKED).then_some(out)
}

impl Serialize for Rich {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_json().serialize(s)
    }
}

/// `Option<Rich>` as a field of [`crate::Clip`]: whatever is there, the item loads; what can't
/// be read is no formatting.
pub(crate) fn lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Rich>, D::Error> {
    let v = Option::<Value>::deserialize(d)?;
    Ok(v.as_ref().and_then(Rich::from_json))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rich(html: &str) -> Rich {
        Rich::new(Some(html.into()), None).unwrap()
    }

    /// A small value is written as it is, a large one deflated, and both read back the same.
    #[test]
    fn it_round_trips_small_and_packed() {
        let small = Rich::new(Some("<b>hi</b>".into()), Some("{\\rtf1 hi}".into())).unwrap();
        let json = serde_json::to_string(&small).unwrap();
        assert!(json.contains("\"html\"") && !json.contains("\"z\""));
        assert_eq!(
            Rich::from_json(&serde_json::from_str(&json).unwrap()),
            Some(small)
        );

        let big = rich(&format!("<p>{}</p>", "formatted words ".repeat(3000)));
        let json = serde_json::to_string(&big).unwrap();
        assert!(json.contains("\"z\"") && !json.contains("formatted words"));
        assert!(json.len() < big.bytes() / 4, "repeated text deflates well");
        assert_eq!(
            Rich::from_json(&serde_json::from_str(&json).unwrap()),
            Some(big)
        );
    }

    /// Text that doesn't deflate smaller is written as it is, and still reads back.
    #[test]
    fn an_incompressible_value_round_trips() {
        let mut x: u32 = 12345;
        let noise: String = (0..4000)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                char::from(b'a' + ((x >> 16) % 26) as u8)
            })
            .collect();
        let r = rich(&noise);
        assert_eq!(Rich::from_json(&r.to_json()), Some(r));
    }

    /// The size cap is per form: a form over it is dropped, the other stays, and a copy with
    /// only a form over the cap is no rich copy at all.
    #[test]
    fn a_form_over_the_cap_is_dropped() {
        let over = "x".repeat(MAX_FORM_BYTES + 1);
        let exact = "y".repeat(MAX_FORM_BYTES);
        assert_eq!(Rich::new(Some(over.clone()), None), None);
        let r = Rich::new(Some(over), Some(format!("{{\\rtf1 {}}}", "z".repeat(100)))).unwrap();
        assert!(r.html.is_none() && r.rtf.is_some());
        assert!(Rich::new(Some(exact), None).is_some());
    }

    #[test]
    fn blank_nul_and_not_rtf_forms_are_dropped() {
        assert_eq!(Rich::new(Some("  \n".into()), None), None);
        assert_eq!(Rich::new(Some("<b>a\0b</b>".into()), None), None);
        assert_eq!(Rich::new(None, Some("plain words".into())), None);
        assert!(Rich::new(None, Some("  {\\rtf1\\ansi x}".into())).is_some());
    }

    /// A value that can't be read is no formatting, and never an error: a damaged row keeps
    /// its text.
    #[test]
    fn what_cannot_be_read_is_no_formatting() {
        for bad in [
            r#"{"html": 5}"#,
            r#"{"z": 7}"#,
            r#"{"z": "!!not base64!!"}"#,
            r#"{"z": "AAAA"}"#,
            r#"[1,2]"#,
            r#""text""#,
            r#"{"future": true}"#,
            r#"{"html": ""}"#,
        ] {
            let v: Value = serde_json::from_str(bad).unwrap();
            assert_eq!(Rich::from_json(&v), None, "{bad}");
        }
    }

    /// A small packed value that unpacks to far more than the cap is refused before it fills
    /// memory (a zip bomb in a backup or a database someone else made).
    #[test]
    fn a_bomb_is_refused() {
        let huge = format!("{{\"html\":\"{}\"}}", "a".repeat(MAX_UNPACKED * 8));
        let z = pack(&huge).unwrap();
        assert!(z.len() < 10_000, "it packs very small: {}", z.len());
        assert_eq!(unpack(&z), None);
        let v = serde_json::json!({ "z": z });
        assert_eq!(Rich::from_json(&v), None);
    }

    /// A form over the cap loses it when read, as when made.
    #[test]
    fn caps_apply_when_reading_too() {
        let huge = serde_json::json!({ "html": "a".repeat(MAX_FORM_BYTES + 10) });
        assert_eq!(Rich::from_json(&huge), None);
    }

    #[test]
    fn checked_keeps_what_passes_and_trims_the_rest() {
        let ok = Rich::new(Some("<b>a</b>".into()), None).unwrap();
        assert_eq!(ok.clone().checked(), Some(ok));
        let built = Rich {
            html: Some("x".repeat(MAX_FORM_BYTES + 1).into()),
            rtf: Some("{\\rtf1 a}".into()),
        };
        let c = built.checked().unwrap();
        assert!(c.html.is_none() && c.rtf.is_some());
        let none = Rich {
            html: Some("  ".into()),
            rtf: None,
        };
        assert_eq!(none.checked(), None);
    }

    #[test]
    fn it_counts_bytes_and_drops_the_rtf() {
        let r = Rich::new(Some("<i>a</i>".into()), Some("{\\rtf1 a}".into())).unwrap();
        assert_eq!(r.bytes(), 8 + 9);
        let h = r.without_rtf().unwrap();
        assert_eq!(
            (h.html.as_deref(), h.rtf.as_deref()),
            (Some("<i>a</i>"), None)
        );
        let only_rtf = Rich::new(None, Some("{\\rtf1 a}".into())).unwrap();
        assert_eq!(only_rtf.without_rtf(), None);
    }
}
