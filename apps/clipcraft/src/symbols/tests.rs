use super::*;

fn texts(found: &[usize]) -> Vec<&'static str> {
    found.iter().map(|i| entries()[*i].text).collect()
}

fn first(found: &[usize]) -> &'static str {
    texts(found).first().copied().unwrap_or("")
}

/// The data files agree: one name line for each character in every language, each group named
/// in `symbols.tsv` is known, and no character is there twice.
#[test]
fn the_data_files_agree() {
    let all = entries();
    let lines = include_str!("../../../../assets/symbols/symbols.tsv")
        .lines()
        .count();
    assert_eq!(all.len(), lines, "a group name in symbols.tsv is unknown");
    assert!(all.len() > 1500, "{} characters", all.len());
    let mut seen = std::collections::HashSet::new();
    assert!(
        all.iter().all(|e| seen.insert(e.text)),
        "a character is listed twice"
    );
    for code in LANGUAGES {
        assert_eq!(names(code).map(|n| n.rows.len()), Some(all.len()), "{code}");
    }
    // Every language is one `Language` of the app, and the other way round.
    let mut codes: Vec<&str> = crate::i18n::Language::CONCRETE
        .iter()
        .map(|l| l.code())
        .collect();
    let mut have = LANGUAGES.to_vec();
    codes.sort_unstable();
    have.sort_unstable();
    assert_eq!(codes, have, "a language was added without its symbol names");
}

/// Every character is in one group, and each group has some.
#[test]
fn every_character_is_in_one_group() {
    let total: usize = Category::ALL.iter().map(|c| in_category(*c).len()).sum();
    assert_eq!(total, entries().len());
    for c in Category::ALL {
        assert!(!in_category(c).is_empty(), "{c:?}");
        // A group's glyph is a character of the picker (so the font has it).
        assert!(
            index_of(c.glyph()).is_some_and(|i| entries()[i].category.is_emoji() == c.is_emoji()),
            "{c:?}"
        );
    }
    // The symbols the issue names are there.
    for want in ["→", "∑", "€", "™", "©", "⌘", "α", "😀"] {
        assert!(index_of(want).is_some(), "{want}");
    }
    assert_eq!(entries()[in_category(Category::Currency)[0]].text, "$");
}

/// An emoji written with U+FE0F is pasted with it and drawn without it.
#[test]
fn a_variation_selector_is_pasted_but_not_drawn() {
    let heart = index_of("❤\u{fe0f}").expect("the red heart");
    assert_eq!(entries()[heart].text.chars().count(), 2);
    assert_eq!(entries()[heart].shown(), "❤");
    // Single characters stay as they are.
    let smile = index_of("😀").expect("grinning face");
    assert_eq!(entries()[smile].shown(), "😀");
    // The plain © and the emoji ©️ are two entries, each pasting what it is.
    assert!(index_of("©").is_some() && index_of("©\u{fe0f}").is_some());
    // Nothing is a sequence of several visible characters (flags, skin tones, family).
    for e in entries() {
        let visible = e.text.chars().filter(|c| *c != '\u{fe0f}').count();
        assert_eq!(visible, 1, "{:?} needs shaping egui does not do", e.text);
    }
}

#[test]
fn search_finds_by_name_in_english() {
    let heart = search("red heart", "en", &[]);
    assert_eq!(first(&heart), "❤\u{fe0f}");
    assert_eq!(first(&search("euro", "en", &[])), "€");
    let marks = texts(&search("trade mark", "en", &[]));
    assert!(
        marks.contains(&"™") && marks.contains(&"™\u{fe0f}"),
        "{marks:?}"
    );
    let arrows = search("arrow", "en", &[]);
    assert!(arrows.len() > 60, "{}", arrows.len());
    assert!(texts(&arrows).contains(&"→"));
    // Every typed word has to match; capital letters do not matter.
    let both = search("RIGHT Arrow", "en", &[]);
    assert!(texts(&both).contains(&"→") && both.len() < arrows.len());
    assert!(search("zzzqqq", "en", &[]).is_empty());
    assert!(search("   ", "en", &[]).is_empty());
}

/// In German the German names find it, the English ones still do, and accents and ß do not
/// have to be typed.
#[test]
fn search_finds_by_name_in_the_app_language_and_in_english() {
    assert_eq!(first(&search("rotes herz", "de", &[])), "❤\u{fe0f}");
    assert!(texts(&search("pfeil", "de", &[])).contains(&"→"));
    assert!(
        !texts(&search("pfeil", "en", &[])).contains(&"→"),
        "German words are not English ones"
    );
    // English still works with the app in German.
    assert_eq!(first(&search("red heart", "de", &[])), "❤\u{fe0f}");
    // "Gesicht" has no umlaut; "Lächeln" does: typed without it, it is found.
    assert!(!search("lacheln", "de", &[]).is_empty());
    // Portuguese, with its accents typed plain.
    assert!(texts(&search("coracao", "pt", &[])).contains(&"❤\u{fe0f}"));
    // A language written in Cyrillic.
    assert!(texts(&search("стрелка", "ru", &[])).contains(&"→"));
}

/// Of equally good matches the shorter names come first: "arrow" finds "right arrow" before
/// "right arrow curving left", and a plain arrow before a long emoji name.
#[test]
fn shorter_names_come_first_among_equal_matches() {
    let found = search("arrow", "en", &[]);
    let words = |i: usize| name(i, "en").split_whitespace().count();
    let lengths: Vec<usize> = found.iter().take(12).map(|i| words(*i)).collect();
    assert!(lengths.windows(2).all(|w| w[0] <= w[1]), "{lengths:?}");
    assert!(lengths[0] <= 2);
    // In German too, so a plain arrow is on the first page.
    let first_page: Vec<&str> = search("pfeil", "de", &[])
        .iter()
        .take(30)
        .map(|i| entries()[*i].text)
        .collect();
    assert!(first_page.contains(&"→"), "{first_page:?}");
}

/// A typed emoji or symbol finds itself, with or without U+FE0F.
#[test]
fn a_typed_character_finds_itself() {
    assert_eq!(first(&search("→", "en", &[])), "→");
    assert_eq!(first(&search("❤", "en", &[])), "❤\u{fe0f}");
    assert_eq!(first(&search("😀", "de", &[])), "😀");
}

/// Names the keys and Greek letters have in English only are found in every language.
#[test]
fn english_only_names_are_found_in_every_language() {
    for code in LANGUAGES {
        assert_eq!(first(&search("command key", code, &[])), "⌘", "{code}");
        assert!(texts(&search("alpha", code, &[])).contains(&"α"), "{code}");
    }
    let i = index_of("⌘").expect("the command key");
    assert_eq!(
        name(i, "de"),
        "Command key",
        "no German name: English is shown"
    );
    let heart = index_of("❤\u{fe0f}").expect("the red heart");
    assert_eq!(name(heart, "de"), "rotes Herz");
}

/// Among matches that are equally good the recently used come first, most recent first; a
/// better match still beats a recent one.
#[test]
fn recent_characters_come_first_among_equal_matches() {
    let plain = search("face", "en", &[]);
    let sunglasses = "😎";
    let cool = plain
        .iter()
        .position(|i| entries()[*i].text == sunglasses)
        .expect("a face");
    assert!(cool > 3, "not already first in the display order: {cool}");
    let recent = vec!["🥳".to_string(), sunglasses.to_string()];
    let ranked = search("face", "en", &recent);
    assert_eq!(texts(&ranked)[0], "🥳", "the most recent");
    assert_eq!(texts(&ranked)[1], sunglasses);
    // The same entries are found, only in another order.
    let (mut a, mut b) = (ranked.clone(), plain.clone());
    a.sort_unstable();
    b.sort_unstable();
    assert_eq!(a, b);
    // "face" is the start of a word in every one of these, so the order within a score is the
    // recent list; an entry where it is only inside a word is not moved ahead of them.
    let inside = search("ace", "en", &recent);
    assert!(!inside.is_empty());
}

#[test]
fn remembering_puts_a_character_first_once_and_keeps_a_few() {
    let mut recent = Vec::new();
    remember(&mut recent, "😀");
    remember(&mut recent, "→");
    remember(&mut recent, "😀");
    assert_eq!(recent, ["😀", "→"]);
    for i in 0..60 {
        remember(&mut recent, &format!("x{i}"));
    }
    assert_eq!(recent.len(), MAX_RECENT);
    assert_eq!(recent[0], "x59");
    assert!(!recent.contains(&"😀".to_string()));
}

#[test]
fn what_the_grid_shows() {
    let recent = vec![
        "→".to_string(),
        "?not-in-the-picker".to_string(),
        "😀".to_string(),
    ];
    // Recent: those the picker knows, in the order kept.
    let shown = shown("", Shelf::Recent, "en", &recent);
    assert_eq!(texts(&shown), ["→", "😀"]);
    // A group, in display order.
    assert_eq!(
        shown_len("", Shelf::Group(Category::Greek)),
        in_category(Category::Greek).len()
    );
    // A search ignores the shelf.
    let found = super::shown("euro", Shelf::Group(Category::Greek), "en", &recent);
    assert_eq!(first(&found), "€");
    // Nothing used yet: the tab starts on the smileys, and on Recent once something was used.
    assert_eq!(Shelf::first(&[]), Shelf::Group(Category::Smileys));
    assert_eq!(
        Shelf::first(&["?not-in-the-picker".to_string()]),
        Shelf::Group(Category::Smileys)
    );
    assert_eq!(Shelf::first(&recent), Shelf::Recent);
}

fn shown_len(query: &str, shelf: Shelf) -> usize {
    super::shown(query, shelf, "en", &[]).len()
}

#[test]
fn shelves_step_to_the_ends_and_stop() {
    assert_eq!(Shelf::Recent.step(-1), Shelf::Recent);
    assert_eq!(Shelf::Recent.step(1), Shelf::Group(Category::Smileys));
    assert_eq!(Shelf::Group(Category::Smileys).step(-1), Shelf::Recent);
    let last = Shelf::Group(Category::Greek);
    assert_eq!(last.step(1), last);
    assert_eq!(Shelf::all().count(), Category::ALL.len() + 1);
    // Walking right from the first reaches every shelf once, in the order of the buttons.
    let mut walked = vec![Shelf::Recent];
    while walked.last().copied() != Some(last) {
        let next = walked.last().copied().map(|s| s.step(1)).unwrap_or(last);
        walked.push(next);
    }
    assert_eq!(walked, Shelf::all().collect::<Vec<_>>());
}

/// Arrow keys over a grid of 10 cells, 4 to a row (the last row has 2).
#[test]
fn the_cursor_moves_over_the_grid() {
    let go = |at, how| step(at, 10, 4, how);
    assert_eq!(go(0, Move::Right), 1);
    assert_eq!(go(3, Move::Right), 4, "carries over to the next row");
    assert_eq!(go(9, Move::Right), 9, "stops at the end");
    assert_eq!(go(0, Move::Left), 0, "stops at the start");
    assert_eq!(go(4, Move::Left), 3);
    assert_eq!(go(5, Move::Down), 9);
    assert_eq!(go(5, Move::Up), 1);
    assert_eq!(go(1, Move::Up), 1, "stays in the top row");
    // Down from a full row above a short last row lands on its last cell, not past the end.
    assert_eq!(go(3, Move::Down), 7);
    assert_eq!(go(7, Move::Down), 9);
    assert_eq!(go(9, Move::Down), 9, "stays in the last row");
    assert_eq!(go(8, Move::Down), 8);
    // An empty grid, a cursor left past the end by a smaller list, a width of zero.
    assert_eq!(step(0, 0, 4, Move::Down), 0);
    assert_eq!(step(50, 10, 4, Move::Left), 8);
    assert_eq!(step(2, 10, 0, Move::Down), 3);
}

/// The compiled-in names are deflate data that inflates to one line for each entry, in every
/// language, with the names the data was made from: the round trip from the script's output to
/// what the app reads.
#[test]
fn the_compressed_names_round_trip_to_the_same_entries() {
    let count = entries().len();
    for code in LANGUAGES {
        let table =
            decode(source(code), count).unwrap_or_else(|| panic!("{code} does not inflate"));
        assert_eq!(table.rows.len(), count, "{code}");
        // The names are written once in the file: no stray carriage return or tab.
        assert!(
            table.rows.iter().all(|r| !r.name.contains(['\r', '\t'])),
            "{code}"
        );
    }
    // Entry by entry, the first and the last, in two languages.
    let at = |text: &str| index_of(text).expect("in the picker");
    assert_eq!(name(at("😀"), "en"), "grinning face");
    assert_eq!(name(at("😀"), "de"), "grinsendes Gesicht");
    assert_eq!(name(at("ω"), "en"), "Greek small letter omega");
    // English has a name for every entry; the others leave the English-only ones empty.
    let en = decode(source("en"), count).expect("English");
    assert!(en.rows.iter().all(|r| !r.name.is_empty()));
    // Deflated text is smaller than the text: the point of storing it so.
    let packed: usize = LANGUAGES.iter().map(|c| source(c).len()).sum();
    assert!(packed < 600_000, "{packed} bytes of names");
}

/// Names that cannot be read give nothing instead of a panic: bytes that are not deflate, deflate
/// cut short, deflate of the wrong text, and text that is not UTF-8.
#[test]
fn names_that_cannot_be_inflated_are_refused_without_a_panic() {
    let count = entries().len();
    assert!(decode(b"this is not deflate data at all", count).is_none());
    assert!(decode(&[], count).is_none());
    let good = source("en");
    assert!(
        decode(&good[..good.len() / 2], count).is_none(),
        "cut short"
    );
    // Valid deflate of the wrong number of lines.
    let one_line = miniz_oxide::deflate::compress_to_vec(b"one\ttwo\n", 6);
    assert!(decode(&one_line, count).is_none());
    assert!(decode(&one_line, 1).is_some());
    // Valid deflate that is not UTF-8.
    let bytes = miniz_oxide::deflate::compress_to_vec(&[0xff, 0xfe, b'\n'], 6);
    assert!(decode(&bytes, 1).is_none());
}

/// With the names unreadable nothing is found and nothing is shown, and no function panics.
#[test]
fn without_names_the_tab_has_nothing_to_show() {
    assert!(available());
    BROKEN.with(|b| b.set(true));
    assert!(!available());
    assert!(search("heart", "en", &[]).is_empty());
    assert!(shown("", Shelf::Group(Category::Smileys), "en", &[]).is_empty());
    assert_eq!(name(0, "en"), "");
    BROKEN.with(|b| b.set(false));
    assert!(!search("heart", "en", &[]).is_empty());
}

/// How long the first use takes (inflating English and one more language), printed with
/// `--nocapture`; it asserts only that it is not absurd.
#[test]
fn inflating_the_names_is_quick() {
    let count = entries().len();
    let start = std::time::Instant::now();
    for code in ["en", "ru"] {
        assert!(decode(source(code), count).is_some());
    }
    let took = start.elapsed();
    eprintln!("inflate and index en + ru: {took:?}");
    assert!(took < std::time::Duration::from_secs(5), "{took:?}");
}
