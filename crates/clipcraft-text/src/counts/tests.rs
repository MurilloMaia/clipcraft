use super::*;

fn c(text: &str) -> (usize, usize, usize) {
    let n = counts(text);
    (n.characters, n.words, n.lines)
}

#[test]
fn plain_text() {
    assert_eq!(c(""), (0, 0, 0));
    assert_eq!(c("a"), (1, 1, 1));
    assert_eq!(c("one two\nthree"), (13, 3, 2));
    assert_eq!(c("  spaced   out  "), (16, 2, 1));
}

#[test]
fn lines_follow_every_kind_of_break() {
    assert_eq!(c("a\nb").2, 2);
    assert_eq!(c("a\r\nb").2, 2);
    assert_eq!(c("a\rb").2, 2);
    assert_eq!(c("a\u{2028}b\u{2029}c\u{85}d").2, 4);
    // A break at the end does not start a line; an empty line in the middle is one.
    assert_eq!(c("a\n").2, 1);
    assert_eq!(c("a\n\nb").2, 3);
    assert_eq!(c("\n").2, 1);
    assert_eq!(c("\r\n\r\n").2, 2);
}

#[test]
fn a_character_is_what_a_person_sees() {
    // Precomposed and decomposed é are one each, though one is two code points.
    assert_eq!(c("é").0, 1);
    assert_eq!(c("e\u{301}").0, 1);
    assert_eq!("e\u{301}".chars().count(), 2);
    // Several combining marks on one letter.
    assert_eq!(c("a\u{300}\u{301}\u{323}").0, 1);
    // Emoji: a skin tone, a flag, a family and a keycap are one each.
    assert_eq!(c("👍🏽").0, 1);
    assert_eq!(c("🇧🇷").0, 1);
    assert_eq!(c("👨‍👩‍👧").0, 1);
    assert_eq!(c("1\u{fe0f}\u{20e3}").0, 1);
    assert_eq!(c("👍🏽👍🏽🇧🇷🇺🇸").0, 4);
    // Korean syllables written as separate jamo, and CJK, one per syllable or ideograph.
    assert_eq!(c("\u{1112}\u{1161}\u{11ab}").0, 1);
    assert_eq!(c("日本語").0, 3);
    // Mixed with plain letters.
    assert_eq!(c("ação 🙂").0, 6);
}

#[test]
fn a_windows_line_break_is_one_character() {
    assert_eq!(c("a\r\nb").0, 3);
    assert_eq!(c("a\r\nb\r\n").0, 4);
    // The ASCII shortcut and the general count agree on it.
    assert_eq!(c("a\r\nb\r\nç").0, 5);
    assert_eq!(c("\r\n\r\n").0, 2);
    assert_eq!(c("\r\r\n\n").0, 3);
}

#[test]
fn the_ascii_shortcut_agrees_with_the_unicode_rules() {
    for s in [
        "",
        "abc",
        "a\r\nb",
        "\r\n",
        "\r\r\n\n",
        "x\ry\nz\r\n\r\n",
        "tab\there",
    ] {
        assert_eq!(characters(s), s.graphemes(true).count(), "{s:?}");
    }
}

#[test]
fn words_are_runs_without_white_space() {
    assert_eq!(c("a  b\tc\nd").1, 4);
    assert_eq!(c("   ").1, 0);
    assert_eq!(c("日本語 のテキスト").1, 2);
    assert_eq!(c("don't stop").1, 2);
    assert_eq!(c("a\u{a0}b").1, 2);
}

#[test]
fn a_long_text_is_counted() {
    let text = "palavra acentuação\n".repeat(100_000);
    let n = counts(&text);
    assert_eq!(n.lines, 100_000);
    assert_eq!(n.words, 200_000);
    assert_eq!(n.characters, 1_900_000);
}
