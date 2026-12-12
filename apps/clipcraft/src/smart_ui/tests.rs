use super::*;
use jiff::tz::TimeZone;

fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).expect("the zone database has it")
}

fn rows_of(text: &str, tz: &TimeZone, lang: &str) -> Option<Smart> {
    // 14 Nov 2023 22:13:20 UTC, ten days before "now".
    build(
        text,
        smart::Enabled::ALL,
        tz,
        1_700_000_000 + 10 * 86_400,
        lang,
    )
}

fn clip(text: &str) -> Clip {
    Clip {
        id: 1,
        data: ClipData::Text(text.to_string()),
        hash: 0,
        created: 0,
        last_used: 0,
        uses: 0,
        pinned: false,
        sensitive: None,
        expires_at: None,
        name: None,
        first_copied: 0,
        copies: 1,
        source: None,
        lang: None,
        pin_order: 0,
        rich: None,
        ocr_text: None,
        ocr_failed: None,
        snippet: None,
    }
}

fn value<'a>(s: &'a Smart, label: &str) -> Option<&'a str> {
    s.rows
        .iter()
        .find(|r| r.label == label)
        .map(|r| r.value.as_str())
}

#[test]
fn a_unix_time_shows_local_utc_relative_and_the_copies() {
    let s = rows_of("1700000000", &zone("Asia/Tokyo"), "en").expect("a time");
    assert_eq!(s.title, "Date and time");
    assert_eq!(value(&s, "Local time"), Some("15 Nov 2023 07:13:20"));
    assert!(s.notes[0].contains("Asia/Tokyo, +09:00"), "{:?}", s.notes);
    assert_eq!(value(&s, "UTC"), Some("14 Nov 2023 22:13:20"));
    assert_eq!(value(&s, "Relative"), Some("10 days ago"));
    let copies: Vec<_> = s.rows.iter().filter_map(|r| r.copy.as_deref()).collect();
    assert!(copies.contains(&"2023-11-14T22:13:20Z"));
    assert!(copies.contains(&"1700000000"));
    assert!(copies.contains(&"1700000000000"));
    assert!(
        s.rows
            .iter()
            .filter(|r| ["Local time", "UTC", "Relative"].contains(&r.label.as_str()))
            .all(|r| r.copy.is_none()),
        "the readings are for reading"
    );
    // The same ten digits are a number too, but the time is what is shown.
    assert!(value(&s, "Plain number").is_none());
}

#[test]
fn a_date_without_a_zone_says_so() {
    let s = rows_of("2023-11-14 22:13", &zone("Europe/Berlin"), "en").expect("a time");
    assert_eq!(value(&s, "UTC"), Some("14 Nov 2023 21:13:00"));
    assert!(s.notes[1].contains("no time zone"), "{:?}", s.notes);
}

#[test]
fn a_number_shows_grouped_for_the_language_and_converted() {
    let en = rows_of("1234567", &TimeZone::UTC, "en").expect("a number");
    assert_eq!(en.title, "Number");
    assert_eq!(value(&en, "Grouped"), Some("1,234,567"));
    assert_eq!(value(&en, "Plain number"), Some("1234567"));
    assert_eq!(value(&en, "Hex"), Some("0x12D687"));
    assert_eq!(value(&en, "Binary"), Some("0b100101101011010000111"));
    let de = rows_of("1.234.567,5", &TimeZone::UTC, "de").expect("a number");
    assert_eq!(value(&de, "Grouped"), Some("1.234.567,5"));
    assert_eq!(value(&de, "Plain number"), Some("1234567.5"));
    assert_eq!(value(&de, "Hex"), None, "no hex for a fraction");
    let hex = rows_of("0xFF", &TimeZone::UTC, "en").expect("a number");
    assert_eq!(value(&hex, "Plain number"), Some("255"));
    assert_eq!(value(&hex, "Hex"), None, "the text is the hex already");
    assert_eq!(value(&hex, "Binary"), Some("0b11111111"));
    let money = rows_of("$1,234.50", &TimeZone::UTC, "en").expect("money");
    assert_eq!(value(&money, "Plain number"), Some("1234.50"));
    assert!(money.notes[0].contains('$'));
}

#[test]
fn an_email_and_a_path_show_their_parts() {
    let e = rows_of("Ana <ana@example.com>", &TimeZone::UTC, "en").expect("an address");
    assert_eq!(e.title, "Email address");
    assert_eq!(value(&e, "Address"), Some("ana@example.com"));
    assert_eq!(value(&e, "Name"), Some("Ana"));
    assert_eq!(value(&e, "Domain"), Some("example.com"));
    assert!(e.reveal.is_none());
    let p = rows_of("/Users/ana/notes.txt", &TimeZone::UTC, "en").expect("a path");
    assert_eq!(p.title, "File path");
    assert_eq!(value(&p, "File name"), Some("notes.txt"));
    assert_eq!(value(&p, "Folder"), Some("/Users/ana"));
    assert_eq!(value(&p, "Extension"), Some("txt"));
    assert_eq!(p.reveal.as_deref(), Some("/Users/ana/notes.txt"));
}

#[test]
fn ordinary_text_has_no_details_and_a_switch_removes_them() {
    for t in ["hello", "2026", "meeting 2026-12-07", "415-555-1234"] {
        let s = rows_of(t, &TimeZone::UTC, "en");
        // A year is a number; the rest is nothing.
        assert_eq!(s.is_some(), t == "2026", "{t:?}");
    }
    let off = smart::Enabled {
        path: false,
        ..smart::Enabled::ALL
    };
    assert!(build("/Users/ana/x", off, &TimeZone::UTC, 0, "en").is_none());
}

#[test]
fn a_hidden_item_gets_nothing() {
    let s = store::Settings::default();
    let mut c = clip("1700000000");
    assert!(read(&c, &s).is_some());
    c.sensitive = Some(store::Sensitive::Manual);
    assert!(read(&c, &s).is_none());
    let mut code = clip("/Users/ana/x.txt");
    assert!(read(&code, &s).is_some());
    code.lang = Some(crate::code::Lang::Shell);
    assert!(read(&code, &s).is_none(), "code is code");
}

#[test]
fn relative_time_in_words() {
    let r = |n, unit, future| relative_text(Some(Relative { n, unit, future }));
    assert_eq!(r(1, Unit::Minute, false), "1 minute ago");
    assert_eq!(r(5, Unit::Hour, false), "5 hours ago");
    assert_eq!(r(1, Unit::Day, true), "in 1 day");
    assert_eq!(r(3, Unit::Month, true), "in 3 months");
    assert_eq!(r(2, Unit::Year, false), "2 years ago");
    assert_eq!(relative_text(None), "Just now");
}

#[test]
fn the_offset_is_written_with_a_sign() {
    assert_eq!(offset_text(0), "+00:00");
    assert_eq!(offset_text(7200), "+02:00");
    assert_eq!(offset_text(-12_600), "-03:30");
}

#[test]
fn the_home_folder_is_swapped_in_only_when_asked() {
    let home = std::ffi::OsString::from("/home/ana");
    assert_eq!(
        expand_home("~/Documents/a.txt", Some(&home)),
        Some("/home/ana/Documents/a.txt".into())
    );
    assert_eq!(expand_home("~/x", None), None);
    assert_eq!(
        expand_home("/usr/bin", None),
        Some(std::path::PathBuf::from("/usr/bin"))
    );
}

#[test]
fn an_old_settings_file_reads_the_switches_as_on() {
    let st: store::Settings = serde_json::from_str("{}").expect("an empty file reads");
    assert!(st.smart_time && st.smart_number && st.smart_email && st.smart_path);
    let st: store::Settings =
        serde_json::from_str(r#"{"smart_path": false}"#).expect("a file with a switch off");
    assert!(!st.smart_path && st.smart_time);
    assert!(!st.smart_enabled().path && st.smart_enabled().time);
}

#[test]
fn revealing_a_path_that_is_not_there_says_so_and_runs_nothing() {
    // A name no folder has, under a folder that does not exist: only a look, never a launch.
    let nowhere = std::env::temp_dir()
        .join("clipcraft-test-no-such-folder-226")
        .join("notes.txt");
    assert_eq!(
        crate::platform::reveal(&nowhere),
        crate::platform::Reveal::Missing
    );
}
