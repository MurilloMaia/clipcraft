//! A history item: what was copied, and what is kept about it.

use crate::{AppRef, Lang, Rich};
use serde::{Deserialize, Serialize};

pub fn default_picture_name(width: usize, height: usize) -> String {
    clipcraft_i18n::tf("Picture {} × {}", &[&width, &height])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sensitive {
    Card,
    Password,
    SecretKey,
    Manual,
    /// Made sensitive by a rule of Settings → Privacy & secrets (#360): the rule's place in the
    /// list of this run (`Store::rule_name`). A sensitive item is never written to disk, so the
    /// number never outlives the run.
    Rule(u16),
}

impl Sensitive {
    pub fn label(self) -> &'static str {
        match self {
            Sensitive::Card => clipcraft_i18n::t("Card number"),
            Sensitive::Password => clipcraft_i18n::t("Password"),
            Sensitive::SecretKey => clipcraft_i18n::t("Secret key"),
            Sensitive::Manual => clipcraft_i18n::tc("item", "Temporary"),
            Sensitive::Rule(_) => clipcraft_i18n::t("Sensitive text"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ClipData {
    Text(String),
    Image {
        width: usize,
        height: usize,
    },
    /// A saved secret, shown by its name only; the value stays in the secure vault.
    Secret {
        secret_id: u64,
    },
    /// Files copied in a file manager (#221): where they are, as absolute paths in the order
    /// they were copied. Never their contents, and nothing about them is read until the person
    /// asks (Reveal, Check). Added after 0.11: an older build refuses a history that has them
    /// (see `db::MIGRATIONS`) instead of opening it.
    Files {
        paths: Vec<String>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub id: u64,
    pub data: ClipData,
    pub hash: u64,
    pub created: u64,
    #[serde(default)]
    pub last_used: u64,
    #[serde(default)]
    pub uses: u32,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub sensitive: Option<Sensitive>,
    #[serde(default)]
    pub expires_at: Option<u64>,
    /// A name the person gave it (used for pictures).
    #[serde(default)]
    pub name: Option<String>,
    /// When it was first copied (`created` is the latest copy).
    #[serde(default)]
    pub first_copied: u64,
    /// How many times it has been copied.
    #[serde(default)]
    pub copies: u32,
    /// The app it was copied from, when known.
    #[serde(default)]
    pub source: Option<AppRef>,
    /// Shown as code in this language (None: plain text).
    #[serde(default, deserialize_with = "crate::lenient_lang")]
    pub lang: Option<Lang>,
    /// Its place among the pinned items once they were put in order by hand (#228): 1 is the
    /// first; 0 (not saved at all): no place yet, so it goes after the placed ones. Added after
    /// 0.9: older rows read 0, and a row without a place is written as it always was.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pin_order: u32,
    /// The formatting it was copied with (#220): HTML, and RTF where the system gives it, kept
    /// beside the text, which stays the content for the list, the search and the detection of
    /// passwords. Only put back on the clipboard, never shown. Added after 0.11: older rows have
    /// none, and a row without any is written as it always was. Never on a hidden item. A value
    /// that can't be read loads as none (see [`crate::rich`]).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::rich::lenient"
    )]
    pub rich: Option<Rich>,
    /// The text read from a picture on this computer (#227): `None` while it has not been
    /// looked at, `Some("")` when it was and nothing was kept (no text, text that looked like a
    /// secret, a picture too large or too slow). Only pictures have it, and only while
    /// Settings → "Find pictures by their text" is on. Added after 0.11: older rows read `None`,
    /// and a row that has none is written as it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ocr_text: Option<String>,
    /// The recogniser failed on this picture (#325): how many times, and when it last did. It is
    /// kept apart from "read, nothing found" (`ocr_text` is `Some("")`) so the picture is tried
    /// again later, with a growing wait and a cap (see `ocr::due`). Added after 0.12: older rows
    /// have none, and a row without any is written as it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ocr_failed: Option<OcrFailure>,
    /// The snippet this item was pasted from (#373): its id, kept beside the filled-in text
    /// (which stays the content for the list, the search and a plain paste). Using the item acts
    /// as the snippet as it is *now*; if the snippet is gone, the item is plain text. Added after
    /// 0.14: older rows have none, a row without one is written as it always was, and an older
    /// build ignores the key (so the schema version stays as it was). Never on a hidden item.
    /// A value that can't be read (a damaged row, an id out of range) loads as no link, so it
    /// never stops the item, or the whole history, loading.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_snippet"
    )]
    pub snippet: Option<SnippetRef>,
}

/// `Option<SnippetRef>` as a field of [`Clip`]: whatever is there, the item loads; what can't
/// be read is no link (as for [`crate::rich`]). Every row of `history.db` must read for the
/// history to open, so one bad value must not cost the rest.
fn lenient_snippet<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<SnippetRef>, D::Error> {
    let v = Option::<serde_json::Value>::deserialize(d)?;
    Ok(v.and_then(|v| serde_json::from_value::<SnippetRef>(v).ok()))
}

/// The link from a history item to the snippet it was pasted from (#373). Packed in eight
/// bytes (the id below 2^63, and the `kept` mark in the top bit) so that an item without one
/// costs nothing and `Clip` stays the size the lists were laid out for. Written as
/// `{"id":42}` or `{"id":42,"kept":true}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "SnippetRefRepr", into = "SnippetRefRepr")]
pub struct SnippetRef(std::num::NonZeroU64);

#[derive(serde::Serialize, serde::Deserialize)]
struct SnippetRefRepr {
    id: u64,
    #[serde(default, skip_serializing_if = "is_false")]
    kept: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

const KEPT_BIT: u64 = 1 << 63;

impl SnippetRef {
    /// A link to snippet `id`. `None` for an id that cannot be one (0, or 2^63 and over: ids
    /// count up from 1).
    pub fn new(id: u64, kept: bool) -> Option<Self> {
        if id == 0 || id & KEPT_BIT != 0 {
            return None;
        }
        std::num::NonZeroU64::new(id | if kept { KEPT_BIT } else { 0 }).map(Self)
    }
    /// The snippet's id (ids are never reused, so a missing snippet is a deleted one).
    pub fn id(self) -> u64 {
        self.0.get() & !KEPT_BIT
    }
    /// The snippet is, or last was, in a folder kept from AI tools: the item is kept from them
    /// too, also after the snippet is deleted and the item is plain text. Kept up to date while
    /// the snippet exists (`Store::note_kept_links`).
    pub fn kept(self) -> bool {
        self.0.get() & KEPT_BIT != 0
    }
}

impl From<SnippetRef> for SnippetRefRepr {
    fn from(r: SnippetRef) -> Self {
        Self {
            id: r.id(),
            kept: r.kept(),
        }
    }
}

/// A snippet link whose id is 0 or 2^63 and over: the item loads without a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotASnippetId;

impl std::fmt::Display for NotASnippetId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not a snippet id")
    }
}

impl TryFrom<SnippetRefRepr> for SnippetRef {
    type Error = NotASnippetId;
    fn try_from(r: SnippetRefRepr) -> Result<Self, NotASnippetId> {
        Self::new(r.id, r.kept).ok_or(NotASnippetId)
    }
}

/// A picture the recogniser could not read (#325).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OcrFailure {
    /// How many readings failed so far.
    pub attempts: u8,
    /// When the last one did (seconds since 1970).
    pub at: u64,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Clip {
    pub fn text(&self) -> Option<&str> {
        match &self.data {
            ClipData::Text(t) => Some(t),
            _ => None,
        }
    }
    /// What the item is called in lists: its own name, or the default for pictures.
    pub fn display_name(&self) -> Option<String> {
        match &self.data {
            ClipData::Image { width, height } => Some(
                self.name
                    .clone()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| default_picture_name(*width, *height)),
            ),
            ClipData::Files { paths } => Some(crate::files::title(paths)),
            _ => None,
        }
    }

    /// Does it carry formatting that "Paste" can put back?
    pub fn is_formatted(&self) -> bool {
        self.rich.is_some() && self.text().is_some()
    }

    pub fn is_image(&self) -> bool {
        matches!(self.data, ClipData::Image { .. })
    }

    /// The text read from this picture, for the search and for "Copy text" (#227): nothing for
    /// a hidden item, for a picture that was not read, or when nothing was kept.
    pub fn picture_text(&self) -> Option<&str> {
        if self.sensitive.is_some() {
            return None;
        }
        self.ocr_text.as_deref().filter(|t| !t.is_empty())
    }
    /// The paths of a Files item.
    pub fn files(&self) -> Option<&[String]> {
        match &self.data {
            ClipData::Files { paths } => Some(paths),
            _ => None,
        }
    }
    pub fn secret_id(&self) -> Option<u64> {
        match self.data {
            ClipData::Secret { secret_id } => Some(secret_id),
            _ => None,
        }
    }
}

// Pins you can name and order (#228).
impl Clip {
    /// The title the person gave a pinned text item (None: no title, not pinned, not text). A
    /// title is kept when the item is unpinned, and shows again when it is pinned again.
    pub fn pin_title(&self) -> Option<&str> {
        if !self.pinned || self.text().is_none() {
            return None;
        }
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
    }

    /// Pin or unpin. A pin made now has no place yet (it goes after the ones put in order by
    /// hand), and an unpinned item forgets its place. Returns whether it changed.
    pub fn set_pinned(&mut self, on: bool) -> bool {
        if self.pinned == on {
            return false;
        }
        self.pinned = on;
        self.pin_order = 0;
        if on {
            self.expires_at = None; // pinned items stay
        }
        true
    }

    /// What names a pinned item in a toast or a drag: its title, or the start of its text.
    pub fn pin_label(&self) -> String {
        if let Some(t) = self.pin_title() {
            return t.to_string();
        }
        match &self.data {
            ClipData::Text(t) if self.sensitive.is_none() => t
                .trim()
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(40)
                .collect(),
            _ => self.display_name().unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The oldest rows had only these four fields: the rest read as their defaults, and unknown
    /// fields (a later build's) are ignored.
    #[test]
    fn an_old_row_reads_with_defaults() {
        let c: Clip = serde_json::from_str(
            r#"{"id":1,"data":{"Text":"hello"},"hash":42,"created":100,"future":{"a":1}}"#,
        )
        .unwrap();
        assert_eq!((c.text(), c.hash, c.created), (Some("hello"), 42, 100));
        assert_eq!(
            (c.last_used, c.uses, c.copies, c.first_copied),
            (0, 0, 0, 0)
        );
        assert!(!c.pinned && c.sensitive.is_none() && c.expires_at.is_none());
        assert!(c.name.is_none() && c.source.is_none() && c.lang.is_none());
    }

    /// A pin's place is not written while 0, so a row nobody ordered is written as it always was.
    #[test]
    fn a_pin_place_is_written_only_when_set() {
        let mut c: Clip =
            serde_json::from_str(r#"{"id":1,"data":{"Text":"x"},"hash":1,"created":1}"#).unwrap();
        assert!(!serde_json::to_string(&c).unwrap().contains("pin_order"));
        assert!(c.set_pinned(true));
        c.pin_order = 3;
        assert!(
            serde_json::to_string(&c)
                .unwrap()
                .contains(r#""pin_order":3"#)
        );
        assert!(c.set_pinned(false));
        assert_eq!(c.pin_order, 0);
    }

    /// The formatting is a field of the row that older rows lack and a row without it doesn't
    /// write, and what can't be read in it never fails the row (#220).
    #[test]
    fn formatting_is_optional_in_a_row() {
        let mut c: Clip =
            serde_json::from_str(r#"{"id":1,"data":{"Text":"x"},"hash":1,"created":1}"#).unwrap();
        assert!(c.rich.is_none() && !c.is_formatted());
        assert!(!serde_json::to_string(&c).unwrap().contains("rich"));
        c.rich = Rich::new(Some("<b>x</b>".into()), None);
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""rich":{"html":"<b>x</b>"}"#));
        let back: Clip = serde_json::from_str(&json).unwrap();
        assert_eq!(back.rich, c.rich);
        assert!(back.is_formatted());
        // Damaged: the item and its text load, with no formatting.
        let bad: Clip = serde_json::from_str(
            r#"{"id":1,"data":{"Text":"x"},"hash":1,"created":1,"rich":{"z":"@@"}}"#,
        )
        .unwrap();
        assert_eq!(bad.text(), Some("x"));
        assert!(bad.rich.is_none());
    }

    /// The snippet link (#373) packs the id and the kept mark in eight bytes and writes them as
    /// two keys; whatever is in the row can't be read is no link, and never fails the row (every
    /// row must read for `history.db` to open).
    #[test]
    fn a_snippet_link_round_trips_and_a_bad_one_is_no_link() {
        let max = (1u64 << 63) - 1;
        for (id, kept) in [(1, false), (1, true), (42, true), (max, false), (max, true)] {
            let r = SnippetRef::new(id, kept).unwrap();
            assert_eq!((r.id(), r.kept()), (id, kept));
            let json = serde_json::to_string(&r).unwrap();
            assert_eq!(serde_json::from_str::<SnippetRef>(&json).unwrap(), r);
        }
        assert_eq!(SnippetRef::new(0, false), None);
        assert_eq!(SnippetRef::new(1 << 63, false), None);
        assert_eq!(SnippetRef::new(u64::MAX, true), None);
        let row = |v: &str| {
            serde_json::from_str::<Clip>(&format!(
                r#"{{"id":1,"data":{{"Text":"x"}},"hash":1,"created":1,"snippet":{v}}}"#
            ))
        };
        assert_eq!(
            row(r#"{"id":7,"kept":true}"#).unwrap().snippet,
            SnippetRef::new(7, true)
        );
        for bad in [
            r#"{"id":0}"#,
            r#"{"id":9223372036854775808}"#,
            r#"{"id":18446744073709551615,"kept":true}"#,
            r#"{"id":-3}"#,
            r#"{"id":"7"}"#,
            r#"{"kept":true}"#,
            r#""x""#,
            "null",
            "[]",
        ] {
            let c = row(bad).unwrap_or_else(|e| panic!("{bad}: {e}"));
            assert_eq!(c.text(), Some("x"), "{bad}");
            assert!(c.snippet.is_none(), "{bad}");
        }
    }

    /// A Files item reads back as it was written, in a row with the usual fields.
    #[test]
    fn a_files_item_round_trips() {
        let json = r#"{"id":4,"data":{"Files":{"paths":["/Users/a/My File.txt","/tmp/b"]}},"hash":9,"created":5}"#;
        let c: Clip = serde_json::from_str(json).unwrap();
        assert_eq!(c.files().unwrap(), ["/Users/a/My File.txt", "/tmp/b"]);
        assert!(c.text().is_none() && !c.is_image() && c.secret_id().is_none());
        let again: Clip = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(again.files(), c.files());
    }

    /// What each kind of item is stored as.
    #[test]
    fn the_kinds_of_item_are_stored_by_name() {
        let w = |d: ClipData| serde_json::to_string(&d).unwrap();
        assert_eq!(w(ClipData::Text("a".into())), r#"{"Text":"a"}"#);
        assert_eq!(
            w(ClipData::Image {
                width: 2,
                height: 3
            }),
            r#"{"Image":{"width":2,"height":3}}"#
        );
        assert_eq!(
            w(ClipData::Secret { secret_id: 7 }),
            r#"{"Secret":{"secret_id":7}}"#
        );
        assert_eq!(
            w(ClipData::Files {
                paths: vec!["/a/b.txt".into(), "C:\\x\\y.txt".into()]
            }),
            r#"{"Files":{"paths":["/a/b.txt","C:\\x\\y.txt"]}}"#
        );
        assert_eq!(
            serde_json::to_string(&Sensitive::SecretKey).unwrap(),
            r#""SecretKey""#
        );
    }
}
