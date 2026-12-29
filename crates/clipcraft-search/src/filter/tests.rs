use super::*;
use jiff::civil::date;

fn kw() -> Keywords {
    Keywords::english()
}

fn live(input: &str) -> Parsed {
    parse(input, &kw())
}

fn done(input: &str) -> Parsed {
    commit(input, &kw())
}

fn app(name: &str) -> Filter {
    Filter::App(name.into())
}

#[test]
fn every_form_is_read() {
    let p = live("app:Safari today yesterday 7d 30d since:2026-12-01 until:2026-12-31 ");
    assert_eq!(
        p.filters,
        vec![
            app("Safari"),
            Filter::Today,
            Filter::Yesterday,
            Filter::LastDays(7),
            Filter::LastDays(30),
            Filter::Since(date(2026, 12, 1)),
            Filter::Until(date(2026, 12, 31)),
        ]
    );
    assert_eq!(p.text.trim(), "");
}

#[test]
fn the_other_words_stay_as_typed() {
    let p = live("invoice  app:Safari  total");
    assert_eq!(p.filters, vec![app("Safari")]);
    assert_eq!(p.text, "invoice  total");
    // Not a filter, so not touched: spaces, case and order stay.
    let p = live("Meeting   notes");
    assert_eq!(
        p,
        Parsed {
            text: "Meeting   notes".into(),
            filters: vec![]
        }
    );
}

#[test]
fn a_name_can_be_quoted_and_the_app_word_has_any_case() {
    assert_eq!(
        live("app:\"Google Chrome\" x").filters,
        vec![app("Google Chrome")]
    );
    assert_eq!(live("APP:safari x").filters, vec![app("safari")]);
    assert_eq!(live("App:\"  Spaced  \" x").filters, vec![app("Spaced")]);
    // Typing the quote: the unfinished name filters already, but is not finished.
    let typing = "app:\"Google Ch";
    assert_eq!(live(typing).filters, vec![app("Google Ch")]);
    assert!(done(typing).filters.is_empty());
    assert_eq!(done(typing).text, typing);
    // After the closing quote it is done.
    assert_eq!(
        done("app:\"Google Chrome\" ").filters,
        vec![app("Google Chrome")]
    );
}

#[test]
fn what_is_not_a_filter_is_text() {
    for text in [
        "app:",
        "app:\"\"",
        "app:\" \" x",
        "app:\"a\"b x",
        "since:2026-02-30 x",
        "since:2026-13-01 x",
        "since:2026-1-1 x",
        "since:20261201 x",
        "since:yesterday x",
        "since: x",
        "until:abc x",
        "0d x",
        "-3d x",
        "3650d1 x",
        "3651d x",
        "7days x",
        "d x",
        "todays x",
        "color:red x",
        "http://example.com x",
        "12:30 x",
    ] {
        let p = live(text);
        assert!(p.filters.is_empty(), "{text:?} read as {:?}", p.filters);
        assert_eq!(p.text, text, "{text:?}");
    }
}

#[test]
fn the_most_days() {
    assert_eq!(live("3650d x").filters, vec![Filter::LastDays(3650)]);
    assert_eq!(live("1d x").filters, vec![Filter::LastDays(1)]);
}

#[test]
fn a_word_on_its_own_waits_for_its_space() {
    // `today` may be the start of `today's notes`: nothing is hidden until it is finished.
    for word in ["today", "yesterday", "7d"] {
        assert!(live(word).filters.is_empty(), "{word}");
        assert_eq!(live(word).text, word);
        assert_eq!(live(&format!("{word} ")).filters.len(), 1, "{word}");
    }
    // `app:` and the dates filter as they are typed.
    assert_eq!(live("app:Saf").filters, vec![app("Saf")]);
    assert_eq!(
        live("since:2026-12-01").filters,
        vec![Filter::Since(date(2026, 12, 1))]
    );
}

#[test]
fn commit_takes_only_the_finished_ones_out_of_the_box() {
    let p = done("app:Safari report app:Chr");
    assert_eq!(p.filters, vec![app("Safari")]);
    assert_eq!(p.text, "report app:Chr");
    let p = done("today ");
    assert_eq!(p.filters, vec![Filter::Today]);
    assert_eq!(p.text, "");
    // Committing what was committed changes nothing.
    assert_eq!(
        done(&p.text),
        Parsed {
            text: String::new(),
            filters: vec![]
        }
    );
    let again = done("report app:Chr");
    assert_eq!(again.text, "report app:Chr");
    assert!(again.filters.is_empty());
}

#[test]
fn a_quoted_word_is_searched_for_as_itself() {
    let p = live("\"today\" notes");
    assert!(p.filters.is_empty());
    assert_eq!(p.text, "today notes");
    let p = live("notes \"7d\"");
    assert!(p.filters.is_empty());
    assert_eq!(p.text, "notes 7d");
    // The box keeps the quotes (without them the word would be a filter the next time).
    let kept = done("\"today\" notes ");
    assert!(kept.filters.is_empty());
    assert_eq!(kept.text, "\"today\" notes ");
    // Other quotes are left alone: they mean something to the pattern search.
    assert_eq!(live("\"a b\" c").text, "\"a b\" c");
}

#[test]
fn translated_words_work_beside_the_english_ones() {
    let de = Keywords::english().with("Heute", "gestern", "seit", "bis", "t");
    let p = parse(
        "heute 7t seit:2026-12-01 bis:2026-12-02 gestern 7d today ",
        &de,
    );
    assert_eq!(
        p.filters,
        vec![
            Filter::Today,
            Filter::LastDays(7),
            Filter::Since(date(2026, 12, 1)),
            Filter::Until(date(2026, 12, 2)),
            Filter::Yesterday,
            Filter::LastDays(7),
            Filter::Today,
        ]
    );
    // A word that could never be a token is ignored instead of breaking the rest.
    let odd = Keywords::english().with("two words", "", "a:b", " ", "x y");
    assert_eq!(parse("today ", &odd).filters, vec![Filter::Today]);
    assert!(parse("two words ", &odd).filters.is_empty());
    // Another language's words are not there unless asked for.
    assert!(parse("heute ", &kw()).filters.is_empty());
}

#[test]
fn a_filter_prints_as_it_is_typed() {
    for f in [
        app("Safari"),
        app("Google Chrome"),
        Filter::Today,
        Filter::Yesterday,
        Filter::LastDays(7),
        Filter::Since(date(2026, 1, 2)),
        Filter::Until(date(2026, 12, 31)),
    ] {
        let typed = format!("{} ", f.token());
        assert_eq!(live(&typed).filters, vec![f], "{typed:?}");
    }
}

/// -03:00, no daylight saving: the day edges are the ones to check.
fn sp() -> TimeZone {
    jiff::tz::offset(-3).to_time_zone()
}

fn at(zone: &TimeZone, y: i16, m: i8, d: i8, h: i8, min: i8) -> u64 {
    let ts = zone.to_timestamp(date(y, m, d).at(h, min, 0, 0)).unwrap();
    u64::try_from(ts.as_second()).unwrap()
}

/// The filters at the moment `y-m-d h:min` in `zone`.
fn active(filters: &[Filter], zone: &TimeZone, now: (i16, i8, i8, i8, i8)) -> Active {
    let (y, m, d, h, min) = now;
    Active::new(
        filters,
        zone,
        i64::try_from(at(zone, y, m, d, h, min)).unwrap(),
    )
}

#[test]
fn today_and_yesterday_end_at_local_midnight() {
    let z = sp();
    let now = (2026, 12, 14, 0, 30);
    let a = active(&[Filter::Today], &z, now);
    assert!(a.matches(None, at(&z, 2026, 12, 14, 0, 0), false, || None));
    assert!(a.matches(None, at(&z, 2026, 12, 14, 23, 59), false, || None));
    assert!(!a.matches(None, at(&z, 2026, 12, 13, 23, 59), false, || None));
    assert!(!a.matches(None, at(&z, 2026, 12, 15, 0, 0), false, || None));
    let y = active(&[Filter::Yesterday], &z, now);
    assert!(y.matches(None, at(&z, 2026, 12, 13, 0, 0), false, || None));
    assert!(y.matches(None, at(&z, 2026, 12, 13, 23, 59), false, || None));
    assert!(!y.matches(None, at(&z, 2026, 12, 14, 0, 0), false, || None));
    assert!(!y.matches(None, at(&z, 2026, 12, 12, 23, 59), false, || None));
}

#[test]
fn the_same_moment_is_another_day_in_another_zone() {
    // 02:30 UTC on the 14th is the 14th in UTC and still the 13th, 23:30, at -03:00.
    let utc = TimeZone::UTC;
    let moment = at(&utc, 2026, 12, 14, 2, 30);
    let now = i64::try_from(at(&utc, 2026, 12, 14, 12, 0)).unwrap();
    assert!(Active::new(&[Filter::Today], &utc, now).matches(None, moment, false, || None));
    assert!(!Active::new(&[Filter::Yesterday], &utc, now).matches(None, moment, false, || None));
    assert!(!Active::new(&[Filter::Today], &sp(), now).matches(None, moment, false, || None));
    assert!(Active::new(&[Filter::Yesterday], &sp(), now).matches(None, moment, false, || None));
}

#[test]
fn the_last_days_include_today() {
    let z = sp();
    let a = active(&[Filter::LastDays(7)], &z, (2026, 12, 14, 15, 0));
    assert!(
        a.matches(None, at(&z, 2026, 12, 8, 0, 0), false, || None),
        "6 days back, from midnight"
    );
    assert!(!a.matches(None, at(&z, 2026, 12, 7, 23, 59), false, || None));
    assert!(a.matches(None, at(&z, 2026, 12, 14, 15, 0), false, || None));
    let one = active(&[Filter::LastDays(1)], &z, (2026, 12, 14, 15, 0));
    assert!(one.matches(None, at(&z, 2026, 12, 14, 0, 0), false, || None));
    assert!(!one.matches(None, at(&z, 2026, 12, 13, 23, 59), false, || None));
    // Across a month and a year.
    let ny = active(&[Filter::LastDays(30)], &z, (2027, 1, 5, 9, 0));
    assert!(ny.matches(None, at(&z, 2026, 12, 7, 0, 0), false, || None));
    assert!(!ny.matches(None, at(&z, 2026, 12, 6, 23, 0), false, || None));
}

#[test]
fn since_and_until_count_whole_days_and_make_a_range() {
    let z = sp();
    let now = (2026, 12, 14, 9, 0);
    let range = [
        Filter::Since(date(2026, 12, 10)),
        Filter::Until(date(2026, 12, 12)),
    ];
    let a = active(&range, &z, now);
    assert!(!a.matches(None, at(&z, 2026, 12, 9, 23, 59), false, || None));
    assert!(a.matches(None, at(&z, 2026, 12, 10, 0, 0), false, || None));
    assert!(
        a.matches(None, at(&z, 2026, 12, 12, 23, 59), false, || None),
        "until the end of that day"
    );
    assert!(!a.matches(None, at(&z, 2026, 12, 13, 0, 0), false, || None));
    // Two dates narrow: the days they share. Nothing is left when they do not meet.
    let shared = active(&[Filter::Today, Filter::Since(date(2026, 12, 14))], &z, now);
    assert!(shared.matches(None, at(&z, 2026, 12, 14, 8, 0), false, || None));
    let none = active(&[Filter::Today, Filter::Until(date(2026, 12, 13))], &z, now);
    assert!(!none.matches(None, at(&z, 2026, 12, 14, 8, 0), false, || None));
    assert!(!none.matches(None, at(&z, 2026, 12, 13, 8, 0), false, || None));
}

#[test]
fn a_day_with_a_clock_change_runs_from_midnight_to_midnight() {
    let Ok(ny) = TimeZone::get("America/New_York") else {
        return; // no time zone database here
    };
    // 8 Mar 2026: the clocks go forward at 02:00, a 23-hour day. 1 Nov 2026: 25 hours.
    for (m, d, next) in [(3, 8, 9), (11, 1, 2)] {
        let a = active(&[Filter::Today], &ny, (2026, m, d, 12, 0));
        assert!(a.matches(None, at(&ny, 2026, m, d, 0, 0), false, || None));
        assert!(a.matches(None, at(&ny, 2026, m, d, 23, 59), false, || None));
        assert!(!a.matches(None, at(&ny, 2026, m, next, 0, 0), false, || None));
        assert!(!a.matches(None, at(&ny, 2026, m, d, 0, 0) - 1, false, || None));
    }
}

#[test]
fn the_edges_of_what_a_date_can_be_do_not_panic() {
    let z = sp();
    let now = i64::try_from(at(&z, 2026, 12, 14, 9, 0)).unwrap();
    for f in [
        Filter::Since(date(1, 1, 1)),
        Filter::Until(date(9999, 12, 31)),
        Filter::Until(date(1, 1, 1)),
        Filter::Since(date(9999, 12, 31)),
        Filter::LastDays(3650),
    ] {
        let _ = Active::new(&[f], &z, now).matches(None, 0, false, || None);
    }
    for odd_now in [0, -1, i64::MIN, i64::MAX] {
        let a = Active::new(&[Filter::Today, Filter::LastDays(7)], &z, odd_now);
        let _ = a.matches(None, u64::MAX, false, || None);
    }
    assert!(
        Active::new(&[Filter::Until(date(9999, 12, 31))], &z, now).matches(None, 5, false, || None)
    );
}

#[test]
fn an_app_is_a_name_prefix_ignoring_case() {
    let z = sp();
    let on = |name: &str| Active::new(&[app(name)], &z, 1_800_000_000);
    let a = on("saf");
    assert!(a.matches(Some("Safari"), 5, false, || None));
    assert!(a.matches(Some("SAFARI"), 5, false, || None));
    assert!(
        !a.matches(Some("Unsafe app"), 5, false, || None),
        "a prefix, not any part"
    );
    assert!(!a.matches(Some("Chrome"), 5, false, || None));
    // Capitals that fold to more letters, and other alphabets.
    assert!(on("ßt").matches(Some("ßtart"), 5, false, || None));
    assert!(on("почта").matches(Some("Почта"), 5, false, || None));
    assert!(on("Google Chrome").matches(Some("Google Chrome"), 5, false, || None));
    assert!(!on("Google Chrome Canary").matches(Some("Google Chrome"), 5, false, || None));
}

#[test]
fn an_item_with_no_app_matches_no_app_filter_but_every_other() {
    let z = sp();
    let now = (2026, 12, 14, 9, 0);
    let a = active(&[app("Safari")], &z, now);
    assert!(!a.matches(None, at(&z, 2026, 12, 14, 8, 0), false, || None));
    let d = active(&[Filter::Today], &z, now);
    assert!(d.matches(None, at(&z, 2026, 12, 14, 8, 0), false, || None));
    // An app that has no name is no app either.
    assert!(!a.matches(Some(""), at(&z, 2026, 12, 14, 8, 0), false, || None));
}

#[test]
fn several_apps_let_through_any_of_them_and_a_date_narrows_them() {
    let z = sp();
    let a = active(
        &[app("Safari"), app("Notes"), Filter::Today],
        &z,
        (2026, 12, 14, 9, 0),
    );
    let now = at(&z, 2026, 12, 14, 8, 0);
    assert!(a.matches(Some("Safari"), now, false, || None));
    assert!(a.matches(Some("Notes"), now, false, || None));
    assert!(!a.matches(Some("Terminal"), now, false, || None));
    assert!(!a.matches(Some("Safari"), at(&z, 2026, 12, 13, 8, 0), false, || None));
}

#[test]
fn hidden_items_are_never_let_through_by_an_app() {
    let z = sp();
    let now = (2026, 12, 14, 9, 0);
    let a = active(&[app("Safari")], &z, now);
    let t = at(&z, 2026, 12, 14, 8, 0);
    assert!(a.matches(Some("Safari"), t, false, || None));
    assert!(!a.matches(Some("Safari"), t, true, || None));
    // A date alone does not look at the app, so it cannot tell anything about it.
    let d = active(&[Filter::Today], &z, now);
    assert_eq!(
        d.matches(Some("Safari"), t, true, || None),
        d.matches(None, t, true, || None)
    );
}

#[test]
fn no_filter_lets_everything_through() {
    let a = Active::new(&[], &sp(), 0);
    assert!(a.is_empty());
    assert!(a.matches(None, 0, true, || None));
    assert!(a.matches(Some("x"), u64::MAX, true, || None));
    assert!(!Active::new(&[Filter::Today], &sp(), 0).is_empty());
}

/// Whatever the text, reading it never invents words: every word left was typed (a quoted word
/// without its quotes), and never more filters than words.
#[test]
fn reading_keeps_every_word_that_is_not_a_filter() {
    for text in [
        "",
        " ",
        "app:",
        "a app:b c",
        "today today today",
        "x \"today\" y",
        "ß İ 日本語 app:日本 7d",
        "app:\"",
        "app:\"a",
        "\"",
        "a\tapp:b\nc",
    ] {
        for read in [live(text), done(text)] {
            let typed: Vec<&str> = text.split_whitespace().collect();
            assert!(read.filters.len() <= typed.len(), "{text:?}");
            for w in read.text.split_whitespace() {
                assert!(
                    typed.iter().any(|t| *t == w || t.trim_matches('"') == w),
                    "{text:?} invented {w:?}"
                );
            }
        }
    }
}

// ------------------------------------------------------------------ is: (#462)

#[test]
fn the_kind_words_are_read_in_any_case() {
    let p = live("is:link IS:Color is:colour is:code ");
    assert_eq!(
        p.filters,
        vec![
            Filter::Is(Kind::Link),
            Filter::Is(Kind::Color),
            Filter::Is(Kind::Color),
            Filter::Is(Kind::Code),
        ]
    );
    assert_eq!(p.text.trim(), "");
    // Not a kind, no kind, or no colon: text.
    for text in ["is:pdf", "is:", "is", "is:link:x", "islink"] {
        assert!(live(text).filters.is_empty(), "{text}");
        assert_eq!(live(text).text, text);
    }
}

#[test]
fn a_kind_word_filters_while_it_is_typed_and_becomes_a_chip_with_its_space() {
    // Like app:, it is a key:value, so it filters before the space…
    assert_eq!(live("is:link").filters, vec![Filter::Is(Kind::Link)]);
    assert!(done("is:link").filters.is_empty());
    // …and a word still being typed is not one yet.
    assert!(live("is:lin").filters.is_empty());
    let d = done("invoice is:code total");
    assert_eq!(d.filters, vec![Filter::Is(Kind::Code)]);
    assert_eq!(d.text, "invoice total");
}

#[test]
fn translated_kind_words_work_beside_the_english_ones() {
    let de = Keywords::english().with_kinds("Art", "Link", "Farbe", "Code");
    assert_eq!(
        parse("art:farbe is:farbe art:color ", &de).filters,
        vec![
            Filter::Is(Kind::Color),
            Filter::Is(Kind::Color),
            Filter::Is(Kind::Color),
        ]
    );
    // A word with a colon or a space in it is left out.
    let odd = Keywords::english().with_kinds("a:b", "two words", "", "c");
    assert!(parse("a:b:two ", &odd).filters.is_empty());
    assert_eq!(parse("is:c ", &odd).filters, vec![Filter::Is(Kind::Code)]);
}

#[test]
fn a_kind_prints_as_it_is_typed() {
    for k in Kind::ALL {
        let f = Filter::Is(k);
        assert_eq!(live(&format!("{} ", f.token())).filters, vec![f]);
    }
}

#[test]
fn several_kinds_let_through_any_of_them_and_the_other_filters_narrow() {
    let z = sp();
    let now = (2026, 12, 14, 12, 0);
    let any = active(&[Filter::Is(Kind::Link), Filter::Is(Kind::Color)], &z, now);
    let at_noon = at(&z, 2026, 12, 14, 12, 0);
    assert!(any.matches(None, at_noon, false, || Some(Kind::Link)));
    assert!(any.matches(None, at_noon, false, || Some(Kind::Color)));
    assert!(!any.matches(None, at_noon, false, || Some(Kind::Code)));
    assert!(!any.matches(None, at_noon, false, || None));
    // With an app and a day, all three must hold.
    let all = active(
        &[Filter::Is(Kind::Link), app("Safari"), Filter::Today],
        &z,
        now,
    );
    assert!(all.matches(Some("Safari"), at_noon, false, || Some(Kind::Link)));
    assert!(!all.matches(Some("Mail"), at_noon, false, || Some(Kind::Link)));
    assert!(
        !all.matches(Some("Safari"), at(&z, 2026, 12, 13, 12, 0), false, || Some(
            Kind::Link
        ))
    );
    assert!(!all.is_empty());
}

#[test]
fn the_kind_is_asked_only_when_a_kind_filter_is_in_force() {
    let z = sp();
    let now = (2026, 12, 14, 12, 0);
    let asked = std::cell::Cell::new(0);
    let kind = || {
        asked.set(asked.get() + 1);
        Some(Kind::Link)
    };
    let t = at(&z, 2026, 12, 14, 12, 0);
    assert!(active(&[Filter::Today], &z, now).matches(None, t, false, kind));
    assert!(Active::default().matches(None, t, false, kind));
    assert_eq!(asked.get(), 0);
    // A date that already says no does not ask either.
    let link = active(&[Filter::Is(Kind::Link), Filter::Yesterday], &z, now);
    assert!(!link.matches(None, t, false, kind));
    assert_eq!(asked.get(), 0);
    assert!(active(&[Filter::Is(Kind::Link)], &z, now).matches(None, t, false, kind));
    assert_eq!(asked.get(), 1);
}

#[test]
fn hidden_items_are_never_let_through_by_a_kind() {
    let z = sp();
    let a = active(&[Filter::Is(Kind::Code)], &z, (2026, 12, 14, 12, 0));
    let t = at(&z, 2026, 12, 14, 12, 0);
    assert!(a.matches(None, t, false, || Some(Kind::Code)));
    assert!(!a.matches(None, t, true, || Some(Kind::Code)));
}
