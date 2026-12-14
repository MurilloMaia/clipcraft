use super::*;
use Transform::*;

mod convert;
mod replace;

/// The transforms that cannot fail, as the older tests below use them.
trait Apply {
    fn apply(self, text: &str) -> String;
}

impl Apply for Transform {
    fn apply(self, text: &str) -> String {
        self.try_apply(text, &Replace::default())
            .expect("this transform does not fail")
    }
}

#[test]
fn trimmed_removes_spaces_and_breaks_at_the_ends_only() {
    assert_eq!(Trimmed.apply("  \n\t hello  world \r\n "), "hello  world");
    assert_eq!(Trimmed.apply("já está"), "já está");
    // Other kinds of space count too: no-break space, ideographic space.
    assert_eq!(Trimmed.apply("\u{a0}\u{3000}olá\u{3000}"), "olá");
    assert_eq!(Trimmed.apply("   "), "");
    assert_eq!(Trimmed.apply(""), "");
}

#[test]
fn one_line_turns_breaks_into_single_spaces() {
    assert_eq!(OneLine.apply("a\nb"), "a b");
    assert_eq!(
        OneLine.apply("a\r\nb\rc\u{2028}d\u{2029}e\u{85}f"),
        "a b c d e f"
    );
    // Empty lines and the spaces around a break vanish; the ends are trimmed.
    assert_eq!(OneLine.apply("\n  a  \n\n  b\n"), "a b");
    // Spaces inside a line stay as they are.
    assert_eq!(OneLine.apply("a  b\nc"), "a  b c");
    assert_eq!(OneLine.apply("\n\r\n"), "");
    assert_eq!(OneLine.apply(""), "");
    assert_eq!(OneLine.apply("só uma"), "só uma");
}

#[test]
fn lower_and_upper_follow_unicode() {
    assert_eq!(Lower.apply("ÁÉÍ ÕÇ Ação"), "áéí õç ação");
    assert_eq!(Upper.apply("áéí õç ação"), "ÁÉÍ ÕÇ AÇÃO");
    // German ß: capital form is SS; lower case keeps ß and turns ẞ into ß.
    assert_eq!(Upper.apply("Straße"), "STRASSE");
    assert_eq!(Lower.apply("STRASSE"), "strasse");
    assert_eq!(Lower.apply("Straße ẞ"), "straße ß");
    // A final sigma is written ς by the standard library.
    assert_eq!(Lower.apply("ΟΔΥΣΣΕΥΣ"), "οδυσσευς");
    // Letters without case, digits, emoji and Japanese are not touched.
    assert_eq!(Upper.apply("日本語 123 😀"), "日本語 123 😀");
    assert_eq!(Lower.apply("日本語 123 😀"), "日本語 123 😀");
}

#[test]
fn title_case_capitalises_each_word() {
    assert_eq!(Title.apply("hello wORLD"), "Hello World");
    assert_eq!(Title.apply("o RATO roeu a roupa"), "O Rato Roeu A Roupa");
    // Accents and cedilla.
    assert_eq!(Title.apply("ação ÉPICA ñandú"), "Ação Épica Ñandú");
    // An apostrophe between letters stays inside the word.
    assert_eq!(
        Title.apply("don't STOP, it’s fine"),
        "Don't Stop, It’s Fine"
    );
    // Hyphens, slashes and digits start or continue words as one would expect.
    assert_eq!(Title.apply("well-known a/b 3rd"), "Well-Known A/B 3rd");
    // A quote around a word is not part of it.
    assert_eq!(Title.apply("'quoted' word"), "'Quoted' Word");
    // German ß at the start of a word is Ss; inside a word it stays.
    assert_eq!(Title.apply("ßtraße STRAßE"), "Sstraße Straße");
    // Letters decomposed with a combining accent stay together.
    assert_eq!(Title.apply("e\u{301}cole"), "E\u{301}cole");
    // Line breaks keep their place and start a new word.
    assert_eq!(Title.apply("a b\nc d\r\ne"), "A B\nC D\r\nE");
    assert_eq!(Title.apply(""), "");
    assert_eq!(Title.apply("日本語"), "日本語");
    assert_eq!(Title.apply("ΟΔΥΣΣΕΥΣ"), "Οδυσσευς");
}

#[test]
fn without_empty_lines_keeps_the_rest_as_it_was() {
    assert_eq!(NoEmptyLines.apply("a\n\nb\n\n\nc"), "a\nb\nc");
    // Lines with only spaces are empty too.
    assert_eq!(NoEmptyLines.apply("a\n  \t\nb"), "a\nb");
    // Each kept line keeps its own ending.
    assert_eq!(NoEmptyLines.apply("a\r\n\r\nb\r\n"), "a\r\nb\r\n");
    // The indentation of kept lines is not touched.
    assert_eq!(NoEmptyLines.apply("  a\n\n    b"), "  a\n    b");
    assert_eq!(NoEmptyLines.apply("\n\n\n"), "");
    assert_eq!(NoEmptyLines.apply(""), "");
    assert_eq!(NoEmptyLines.apply("sem quebras"), "sem quebras");
}

#[test]
fn quoted_prefixes_each_line() {
    assert_eq!(Quoted.apply("a\nb"), "> a\n> b");
    assert_eq!(Quoted.apply("a\r\nb\r\n"), "> a\r\n> b\r\n");
    // An empty line gets the mark without a space after it; a break at the end starts nothing.
    assert_eq!(Quoted.apply("a\n\nb\n"), "> a\n>\n> b\n");
    assert_eq!(Quoted.apply("\n"), ">\n");
    assert_eq!(Quoted.apply("olá, mundo"), "> olá, mundo");
    assert_eq!(Quoted.apply(""), "");
    // Quoting twice quotes the quote.
    assert_eq!(Quoted.apply(&Quoted.apply("a")), "> > a");
}

#[test]
fn splitting_handles_every_kind_of_break() {
    assert_eq!(split_lines("a\r\nb\rc\nd"), ["a", "b", "c", "d"]);
    assert_eq!(split_lines("a\n"), ["a"]);
    assert_eq!(split_lines("\n"), [""]);
    assert_eq!(split_lines(""), Vec::<&str>::new());
    assert_eq!(lines_with_endings("a\r\nb\rc"), ["a\r\n", "b\r", "c"]);
    assert_eq!(lines_with_endings("a\r\r\nb"), ["a\r", "\r\n", "b"]);
    // Putting the pieces back gives the text again.
    let t = "x\r\n\ny\u{2028}z\n";
    assert_eq!(lines_with_endings(t).concat(), t);
}

#[test]
fn nothing_is_lost_or_added_on_empty_and_long_text() {
    // The hash of nothing is the hash of nothing, not nothing (see `sha256_known_values`).
    for t in Transform::ALL.into_iter().filter(|t| *t != Sha256) {
        assert_eq!(t.apply(""), "", "{t:?}");
    }
    // A very long text (a million letters in a few lines) works in one go and keeps its size
    // where the transform doesn't change it.
    let line = "linha com acentuação e ß ";
    let long = line.repeat(40_000) + "\n\n" + &line.repeat(1_000);
    assert!(long.len() > 1_000_000);
    assert_eq!(Trimmed.apply(&long).len(), long.trim().len());
    assert_eq!(NoEmptyLines.apply(&long).len(), long.len() - 1);
    assert_eq!(Quoted.apply(&long).matches("> ").count(), 2);
    assert!(OneLine.apply(&long).len() > 1_000_000);
    assert_eq!(Lower.apply(&long).chars().count(), long.chars().count());
    assert_eq!(Upper.apply(&long).matches("SS").count(), 41_000);
    assert!(Title.apply(&long).starts_with("Linha Com Acentuação E Ss "));
    // Many short lines.
    let many = "a\n".repeat(200_000);
    assert_eq!(Quoted.apply(&many).lines().count(), 200_000);
    assert_eq!(OneLine.apply(&many).split(' ').count(), 200_000);
}

#[test]
fn running_a_transform_twice_changes_nothing_more_where_it_should() {
    let t = "  Olá,\n\n  MUNDO ß  \n";
    for x in [Trimmed, OneLine, Lower, Upper, NoEmptyLines, Title] {
        let once = x.apply(t);
        assert_eq!(x.apply(&once), once, "{x:?}");
    }
}

#[test]
fn the_last_one_used_is_offered_first() {
    assert_eq!(ordered(None), Transform::ALL.to_vec());
    let o = ordered(Some(Quoted));
    assert_eq!(o.len(), Transform::ALL.len());
    assert_eq!(o[0], Quoted);
    assert_eq!(o[1], Trimmed);
    assert_eq!(o.iter().filter(|t| **t == Quoted).count(), 1);
    assert_eq!(ordered(Some(Trimmed)), Transform::ALL.to_vec());
}

#[test]
fn a_saved_choice_reads_back() {
    let s = serde_json::to_string(&Some(Title)).unwrap();
    assert_eq!(
        serde_json::from_str::<Option<Transform>>(&s).unwrap(),
        Some(Title)
    );
}

#[test]
fn every_transform_has_its_own_letter_and_label() {
    let mut letters: Vec<char> = Transform::ALL.iter().map(|t| t.letter()).collect();
    letters.sort_unstable();
    letters.dedup();
    assert_eq!(
        letters.len(),
        Transform::ALL.len(),
        "a letter is used twice"
    );
    // P and F are the chooser's "Plain text" and "With formatting" (#220).
    assert!(!letters.contains(&'P') && !letters.contains(&'F'));
    // The letters of the first seven did not move when more were added.
    let first: String = Transform::ALL[..7].iter().map(|t| t.letter()).collect();
    assert_eq!(first, "TOLUCEQ");
    let mut labels: Vec<&str> = Transform::ALL.iter().map(|t| t.label()).collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), Transform::ALL.len());
}

#[test]
fn the_groups_cover_the_list_in_order() {
    // A group is one run of the list, "Change" first: the menu shows a heading before each run.
    let order: Vec<Group> = Transform::ALL.iter().map(|t| t.group()).collect();
    let changes = order.iter().filter(|g| **g == Group::Change).count();
    assert!(order[..changes].iter().all(|g| *g == Group::Change));
    assert!(order[changes..].iter().all(|g| *g == Group::Convert));
    assert!(changes > 0 && changes < order.len());
    assert_eq!(SearchReplace.group(), Group::Change);
    assert_eq!(Sha256.group(), Group::Convert);
}

#[test]
fn a_saved_choice_of_every_transform_reads_back() {
    for t in Transform::ALL {
        let s = serde_json::to_string(&Some(t)).unwrap();
        assert_eq!(
            serde_json::from_str::<Option<Transform>>(&s).unwrap(),
            Some(t)
        );
    }
}

#[test]
fn the_rows_list_each_transform_once_under_its_heading() {
    for last in std::iter::once(None).chain(Transform::ALL.into_iter().map(Some)) {
        let rows = rows(last);
        let items: Vec<Transform> = rows
            .iter()
            .filter_map(|r| match r {
                Row::Item(t) => Some(*t),
                Row::Heading(_) => None,
            })
            .collect();
        // Every transform once, and the first item is what the first key takes.
        let mut sorted = items.clone();
        sorted.sort_by_key(|t| t.letter());
        sorted.dedup();
        assert_eq!(sorted.len(), Transform::ALL.len(), "{last:?}");
        assert_eq!(items.first(), ordered(last).first(), "{last:?}");
        // Each item after a heading belongs to that heading.
        let mut under = None;
        for (i, row) in rows.iter().enumerate() {
            match row {
                Row::Heading(g) => under = Some(*g),
                Row::Item(t) if i > 0 || last.is_none() => assert_eq!(Some(t.group()), under),
                Row::Item(_) => {}
            }
        }
    }
    // Nothing used yet: both headings, the first of them at the top.
    assert_eq!(rows(None)[0], Row::Heading(Group::Change));
    assert_eq!(
        rows(None)
            .iter()
            .filter(|r| matches!(r, Row::Heading(_)))
            .count(),
        2
    );
    // The last one used is on top, without a heading of its own.
    assert_eq!(rows(Some(Sha256))[0], Row::Item(Sha256));
    assert_eq!(rows(Some(Sha256))[1], Row::Heading(Group::Change));
}
