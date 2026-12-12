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
