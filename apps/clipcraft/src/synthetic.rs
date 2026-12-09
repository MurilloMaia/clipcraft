//! A made-up history of any size, for the tests and the benchmark of large histories (#234).
//!
//! Text only, from a fixed seed, so a run is repeatable: words from a small made-up vocabulary
//! (a few of them rare, so a search for one finds about one item in a hundred), a few URLs and
//! lines of code, and every length from a few words to a few paragraphs.

use crate::store::{Clip, ClipData, hash_text};

/// A small, fast, repeatable random number generator (xorshift64*).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

const SYLLABLES: &[&str] = &[
    "ba", "ko", "ri", "ten", "mu", "sol", "pra", "vin", "de", "lu", "gor", "han", "ex", "pli",
    "to", "cam", "ner", "ul", "ar", "fe", "dor", "min", "ska", "tro", "wi", "jo", "qua", "zen",
];

/// The vocabulary: `size` words of one to four syllables. Word `i` is the same on every run.
pub fn vocabulary(size: usize) -> Vec<String> {
    let mut rng = Rng::new(7);
    (0..size)
        .map(|_| {
            (0..1 + rng.below(4))
                .map(|_| SYLLABLES[rng.below(SYLLABLES.len())])
                .collect::<String>()
        })
        .collect()
}

/// One text of `words` words. Common words come up often, later ones (the long tail of the
/// vocabulary) rarely.
fn text(rng: &mut Rng, vocab: &[String], words: usize) -> String {
    let mut out = String::new();
    for i in 0..words {
        // Squaring the draw favours the first words of the vocabulary.
        let r = rng.below(vocab.len());
        let w = &vocab[r * r / vocab.len()];
        if i > 0 {
            out.push(if rng.below(14) == 0 { '\n' } else { ' ' });
        }
        if rng.below(9) == 0 {
            out.push_str(&w.to_uppercase());
        } else {
            out.push_str(w);
        }
    }
    out
}

/// `n` text items, newest first, with ids 1..=n counted from the oldest. One in twenty is a
/// URL and one in twenty a line of code; the rest are words. Every tenth is pinned.
pub fn history(n: usize, seed: u64) -> Vec<Clip> {
    let vocab = vocabulary(3000);
    let mut rng = Rng::new(seed);
    let mut clips = Vec::with_capacity(n);
    for i in 0..n {
        let t = match rng.below(20) {
            0 => format!(
                "https://www.{}.example/{}/{}?id={}",
                vocab[rng.below(200)],
                vocab[rng.below(200)],
                vocab[rng.below(200)],
                rng.below(100_000)
            ),
            1 => format!(
                "let {} = {}({}, {});",
                vocab[rng.below(100)],
                vocab[rng.below(100)],
                rng.below(500),
                vocab[rng.below(100)]
            ),
            _ => {
                let long = rng.below(10) == 0;
                let words = 2 + rng.below(if long { 120 } else { 25 });
                text(&mut rng, &vocab, words)
            }
        };
        let created = 1_700_000_000 + i as u64 * 60;
        clips.push(Clip {
            id: i as u64 + 1,
            hash: hash_text(&t),
            data: ClipData::Text(t),
            created,
            last_used: 0,
            uses: 0,
            pinned: i % 10 == 9,
            sensitive: None,
            expires_at: None,
            name: None,
            first_copied: created,
            copies: 1,
            source: None,
            lang: None,
            pin_order: 0,
            ocr_text: None,
            ocr_failed: None,
            snippet: None,
            rich: None,
        });
    }
    clips.reverse();
    clips
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_history() {
        let a = history(300, 5);
        let b = history(300, 5);
        assert_eq!(
            a.iter().map(|c| c.hash).collect::<Vec<_>>(),
            b.iter().map(|c| c.hash).collect::<Vec<_>>()
        );
        assert_eq!(a[0].id, 300, "newest first");
        assert!(a.iter().any(|c| c.pinned) && a.iter().any(|c| !c.pinned));
    }
}
