//! Ordinary texts, to try a new rule on. A rule that matches more than half of them would catch
//! most of what people copy: with the action "sensitive" it would make nearly every copy
//! temporary. The form says so before the rule is saved. No pass over the person's history is
//! needed (decision D10), and no text here is anyone's: they are made up.

use super::matcher::{Matcher, Scope, Source};

/// The texts. Prose, code, a link, an address, a number, a date, a path, a command, a list.
pub const SAMPLES: &[&str] = &[
    "Thanks for the update. I will send the report by Friday, after the 3 o'clock meeting.",
    "fn main() {\n    let total = items.iter().map(|i| i.price).sum::<u32>();\n    println!(\"{total}\");\n}",
    "https://example.com/docs/getting-started?page=2&lang=en",
    "maria.silva@example.com",
    "42",
    "2026-12-09 14:30",
    "/Users/maria/Documents/notes/meeting-2026-12.md",
    "git commit -m \"Fix the overflow in the header\" && git push origin main",
    "- eggs\n- milk\n- 2 loaves of bread\n- coffee",
    "Rua das Flores, 120, apt 4 - Centro",
    "The quick brown fox jumps over the lazy dog.",
    "{\"name\": \"widget\", \"count\": 12, \"tags\": [\"a\", \"b\"]}",
];

/// How many of the [`SAMPLES`] `pattern` matches, and how many there are, when it matches more
/// than half of them. None for a narrow pattern, and for one that does not compile (it is
/// refused for that reason before this question matters).
#[must_use]
pub fn broad(pattern: &str) -> Option<(usize, usize)> {
    let matcher = Matcher::new(&[Source::new(pattern)]);
    if matcher.error(0).is_some() {
        return None;
    }
    let hits = SAMPLES
        .iter()
        .filter(|t| matcher.is_match(t, Scope::Anywhere))
        .count();
    (hits * 2 > SAMPLES.len()).then_some((hits, SAMPLES.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_for_everything_is_flagged_and_a_narrow_one_is_not() {
        assert_eq!(broad("."), Some((SAMPLES.len(), SAMPLES.len())));
        assert!(broad(r"\d+").is_some(), "most ordinary texts have a digit");
        assert_eq!(broad(r"ACME-\d{6}"), None);
        assert_eq!(broad("(?i)password"), None);
        assert_eq!(broad("(["), None, "not a pattern: refused elsewhere");
    }
}
