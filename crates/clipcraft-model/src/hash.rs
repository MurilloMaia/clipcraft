//! The content hashes saved in `Clip.hash` (#127): what makes two copies of the same text one
//! history item. They are written to `history.db` (and an old `history.json`), so the algorithm
//! and the byte layout are file-format: a change here rehashes, or fails to find, what is saved.

use crate::{Clip, ClipData};
use std::hash::Hasher;

/// The scheme of the content hashes saved in `Clip.hash` (#127). In `history.db` it is schema
/// version 2 (migration `rehash_rows` in `db.rs`); an old `history.json` has a `hash_scheme`
/// field. Scheme 1 (0.6.0 and earlier, no marker)
/// was `std`'s `DefaultHasher`, whose algorithm may change between Rust releases. Scheme 2 is
/// SipHash-1-3 with zero keys from the `siphasher` crate, over the byte layout spelled out in
/// [`content_hasher`]'s callers: a fixed algorithm, and the one `DefaultHasher` has used so far,
/// so the values 0.6.0 saved come out the same. On loading data without the marker, every hash
/// that can be made again from what is saved (text and secret items) is made again.
pub const HASH_SCHEME: u32 = 2;

/// SipHash-1-3 with zero keys (see [`HASH_SCHEME`]). Integers are fed as 8 little-endian bytes
/// and strings as their UTF-8 bytes and `0xff`: what `Hash` fed `DefaultHasher` on the 64-bit
/// little-endian systems ClipCraft ships for.
fn content_hasher(kind: u8) -> siphasher::sip::SipHasher13 {
    let mut h = siphasher::sip::SipHasher13::new();
    h.write(&[kind]);
    h
}

/// The content hash of a text item.
pub fn hash_text(t: &str) -> u64 {
    let mut h = content_hasher(0);
    h.write(t.as_bytes());
    h.write(&[0xff]);
    h.finish()
}

/// The content hash of a saved secret's name-only item.
pub fn secret_hash(id: u64) -> u64 {
    let mut h = content_hasher(2);
    h.write(&id.to_le_bytes());
    h.finish()
}

/// The content hash of a Files item: how many paths, then each one's length and bytes in order
/// (so `["ab", "c"]` and `["a", "bc"]` differ). Kind 3, after text 0, picture 1 and secret 2: a
/// new kind never shares a number, so it needs no new scheme.
pub fn hash_files(paths: &[String]) -> u64 {
    let mut h = content_hasher(3);
    h.write(&(paths.len() as u64).to_le_bytes());
    for p in paths {
        h.write(&(p.len() as u64).to_le_bytes());
        h.write(p.as_bytes());
    }
    h.finish()
}

/// The content hash of a picture: its size, then its RGBA bytes (with their count first).
pub fn hash_image(w: usize, hgt: usize, bytes: &[u8]) -> u64 {
    let mut h = content_hasher(1);
    h.write(&(w as u64).to_le_bytes());
    h.write(&(hgt as u64).to_le_bytes());
    h.write(&(bytes.len() as u64).to_le_bytes());
    h.write(bytes);
    h.finish()
}

/// Make the content hashes again where what is saved allows it (text and secret items;
/// a picture's pixels are not at hand, so its hash is kept). Returns how many changed.
pub fn rehash_clips(clips: &mut [Clip]) -> usize {
    let mut changed = 0;
    for c in clips {
        let h = match &c.data {
            ClipData::Text(t) => hash_text(t),
            ClipData::Secret { secret_id } => secret_hash(*secret_id),
            ClipData::Files { paths } => hash_files(paths),
            ClipData::Image { .. } => continue,
        };
        if c.hash != h {
            c.hash = h;
            changed += 1;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::Hasher;

    /// The content hashes are fixed (#127): these values were computed outside Rust (a Python
    /// SipHash-1-3 with zero keys written from the paper, checked against its test vector, over
    /// the same bytes), so a change of algorithm fails here.
    #[test]
    fn content_hashes_are_pinned() {
        assert_eq!(hash_text("meeting notes"), 644_727_850_420_431_080);
        assert_eq!(hash_text("old note"), 5_041_229_884_180_591_876);
        assert_eq!(secret_hash(40), 14_133_258_160_708_312_891);
        let px: Vec<u8> = (0..24).collect();
        assert_eq!(hash_image(3, 2, &px), 11_774_531_605_988_737_272);
    }

    /// 0.6.0 computed these hashes with `DefaultHasher`; the fixed scheme gives the same values,
    /// so hashes 0.6.0 saved (pictures' too, which can't be made again) still match. This
    /// compares with `DefaultHasher` itself: if a later Rust changes it, this test (only) may
    /// fail, and the pinned values above are what matters.
    #[test]
    fn content_hashes_match_what_0_6_0_saved() {
        use std::hash::Hash;
        let old_text = |t: &str| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            0u8.hash(&mut h);
            t.hash(&mut h);
            h.finish()
        };
        let old_secret = |id: u64| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            2u8.hash(&mut h);
            id.hash(&mut h);
            h.finish()
        };
        let old_image = |w: usize, hgt: usize, bytes: &[u8]| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            1u8.hash(&mut h);
            w.hash(&mut h);
            hgt.hash(&mut h);
            bytes.hash(&mut h);
            h.finish()
        };
        for t in ["", "meeting notes", "ünïcödé ✓", &"x".repeat(1000)] {
            assert_eq!(hash_text(t), old_text(t), "{t:?}");
        }
        for id in [0, 1, 40, u64::MAX] {
            assert_eq!(secret_hash(id), old_secret(id));
        }
        let px: Vec<u8> = (0..=255).cycle().take(4 * 7 * 5).collect();
        assert_eq!(hash_image(7, 5, &px), old_image(7, 5, &px));
        assert_eq!(hash_image(0, 0, &[]), old_image(0, 0, &[]));
    }
}
