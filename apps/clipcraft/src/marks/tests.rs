use super::*;

#[test]
fn the_ends_are_cut_off_and_the_middle_is_left_alone() {
    let e = split("  \tfoo bar\n baz \n\n");
    assert_eq!(e.lead, "  \t");
    assert_eq!(e.body, "foo bar\n baz");
    assert_eq!(e.trail, " \n\n");
    assert!(e.any());
    let plain = split("no blanks");
    assert_eq!((plain.lead, plain.body, plain.trail), ("", "no blanks", ""));
    assert!(!plain.any());
    // All blank: one run, never marked twice.
    let blank = split(" \n ");
    assert_eq!((blank.lead, blank.body, blank.trail), (" \n ", "", ""));
    let e = split("");
    assert_eq!((e.lead, e.body, e.trail), ("", "", ""));
    // Pieces always add up to the text.
    for t in ["a", " a", "a ", "\u{a0}a\u{200b}", "\r\na\r\n", "é \u{85}"] {
        let e = split(t);
        assert_eq!(format!("{}{}{}", e.lead, e.body, e.trail), t);
    }
}

#[test]
fn every_kind_of_blank_has_its_mark() {
    assert_eq!(mark_of(' '), Some(SPACE));
    assert_eq!(mark_of('\t'), Some(TAB));
    assert_eq!(mark_of('\n'), Some(LINE));
    assert_eq!(mark_of('\r'), Some(LINE));
    assert_eq!(mark_of('\u{a0}'), Some(NBSP));
    assert_eq!(mark_of('\u{202f}'), Some(NBSP));
    assert_eq!(mark_of('\u{200b}'), Some(ZERO_WIDTH));
    assert_eq!(mark_of('\u{feff}'), Some(ZERO_WIDTH));
    assert_eq!(mark_of('\u{3000}'), Some(SPACE), "an ideographic space");
    assert_eq!(mark_of('a'), None);
    assert_eq!(mark_of('-'), None);
}

#[test]
fn a_trailing_line_break_is_found() {
    assert!(ends_with_line_break("echo hi\n"));
    assert!(ends_with_line_break("echo hi\r\n"));
    assert!(ends_with_line_break("echo hi \n "));
    assert!(!ends_with_line_break("echo hi"));
    assert!(!ends_with_line_break("echo hi  "));
    assert!(!ends_with_line_break("a\nb"));
    assert!(!ends_with_line_break("\n"), "only blanks: nothing to end");
    assert!(!ends_with_line_break(""));
}

#[test]
fn marks_run_together_in_a_row_and_keep_the_lines_in_the_detail() {
    assert_eq!(glyphs("  \t", false), "␣␣⇥");
    assert_eq!(glyphs(" \r\n\n", false), "␣↵↵", "CRLF is one line break");
    assert_eq!(glyphs(" \r\n\n", true), "␣↵\n↵\n");
    assert_eq!(glyphs("\u{a0}\u{200b}", false), "⍽∅");
    assert_eq!(glyphs("", true), "");
    let long = " ".repeat(30);
    let g = glyphs(&long, false);
    assert_eq!(g.chars().count(), MAX_MARKS + 1);
    assert!(g.ends_with('…'));
    // Exactly the cap: no "…".
    assert_eq!(
        glyphs(&" ".repeat(MAX_MARKS), false).chars().count(),
        MAX_MARKS
    );
}

#[test]
fn a_row_marks_the_start_and_the_end_of_a_single_line() {
    assert_eq!(row_marks("  hello \n"), ("␣␣".into(), "␣↵".into()));
    assert_eq!(row_marks("hello"), (String::new(), String::new()));
    assert_eq!(row_marks("\thello"), ("⇥".into(), String::new()));
    // More than one line: the end belongs to the last line, which the row doesn't show.
    assert_eq!(row_marks(" a\nb \n"), ("␣".into(), String::new()));
}

#[test]
fn wrapping_a_job_keeps_the_text_and_adds_only_the_marks() {
    let font = FontId::proportional(13.0);
    let body = LayoutJob::simple("foo".into(), font.clone(), Color32::WHITE, 100.0);
    let job = wrap_job(
        body,
        &glyphs("  ", true),
        &glyphs(" \n", true),
        &font,
        Color32::GRAY,
    );
    assert_eq!(job.text, "␣␣foo␣↵\n");
    assert_eq!(job.sections.len(), 3);
    let mid = &job.sections[1].byte_range;
    assert_eq!(&job.text[mid.start.0..mid.end.0], "foo");
    assert_eq!(job.sections[0].format.color, Color32::GRAY);
    assert_eq!(job.sections[1].format.color, Color32::WHITE);
    assert_eq!(job.sections[2].format.color, Color32::GRAY);
    // Sections cover the text exactly, in order.
    let mut at = 0;
    for s in &job.sections {
        assert_eq!(s.byte_range.start.0, at);
        at = s.byte_range.end.0;
    }
    assert_eq!(at, job.text.len());
    // Nothing to mark: the job is the body.
    let body = LayoutJob::simple("foo".into(), font.clone(), Color32::WHITE, 100.0);
    let same = wrap_job(body, "", "", &font, Color32::GRAY);
    assert_eq!(same.text, "foo");
    assert_eq!(same.sections.len(), 1);
}
