use super::*;

fn utc() -> TimeZone {
    TimeZone::UTC
}

fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).expect("the zone database has it")
}

fn iso_of(text: &str) -> Option<String> {
    parse(text, &utc()).map(|m| m.iso_utc())
}

#[test]
fn unix_seconds_and_milliseconds_have_their_digits() {
    let m = parse("1700000000", &utc()).expect("ten digits");
    assert_eq!(m.reading, Reading::UnixSeconds);
    assert_eq!(m.iso_utc(), "2023-11-14T22:13:20Z");
    assert_eq!(
        (m.unix_seconds(), m.unix_millis()),
        (1_700_000_000, 1_700_000_000_000)
    );
    let ms = parse(" 1700000000123\n", &utc()).expect("thirteen digits, trimmed");
    assert_eq!(ms.reading, Reading::UnixMillis);
    assert_eq!(ms.iso_utc(), "2023-11-14T22:13:20.123Z");
    assert_eq!(ms.unix_seconds(), 1_700_000_000);
}

#[test]
fn digits_outside_the_sane_range_or_of_another_length_are_not_times() {
    for t in [
        "999999999",        // nine digits
        "99999999999",      // eleven digits
        "100000000",        // nine digits: 1973
        "0123456789",       // ten digits that start with a zero
        "4155551234",       // a US phone number, after 2040
        "5551234567",       // another
        "9999999999",       // the year 2286
        "2208988800",       // 1 Jan 2040 is the first one out
        "1699999999999999", // sixteen digits (microseconds)
        "999999999999",     // twelve digits
        "2026",             // a year on its own
        "20261207",         // a compact date: not read
    ] {
        assert_eq!(parse(t, &utc()), None, "{t:?}");
    }
    // The range ends are exact.
    assert!(parse("1000000000", &utc()).is_some());
    assert!(parse("2208988799", &utc()).is_some());
    assert!(parse("1000000000000", &utc()).is_some());
    assert!(parse("2208988800000", &utc()).is_none());
}

#[test]
fn digits_with_anything_else_are_not_times() {
    for t in [
        "1700000000.5",
        "+1700000000",
        "-1700000000",
        "1,700,000,000",
        "1700000000s",
        "ts=1700000000",
        "1700000000 1700000001",
        "1700 000000",
        "(212) 555-1234",
        "+55 11 91234-5678",
    ] {
        assert_eq!(parse(t, &utc()), None, "{t:?}");
    }
}

#[test]
fn iso_dates_and_times_with_a_zone_are_exact() {
    assert_eq!(
        iso_of("2026-12-07T14:30:05Z").as_deref(),
        Some("2026-12-07T14:30:05Z")
    );
    assert_eq!(
        iso_of("2026-12-07t14:30:05z").as_deref(),
        Some("2026-12-07T14:30:05Z")
    );
    assert_eq!(
        iso_of("2026-12-07T14:30:05+02:00").as_deref(),
        Some("2026-12-07T12:30:05Z")
    );
    assert_eq!(
        iso_of("2026-12-07 14:30:05.250-03:00").as_deref(),
        Some("2026-12-07T17:30:05.25Z")
    );
    assert_eq!(
        iso_of("2026-12-07T14:30:05+0530").as_deref(),
        Some("2026-12-07T09:00:05Z")
    );
    let m = parse("2026-12-07T14:30:05Z", &zone("Asia/Tokyo")).expect("a moment");
    assert_eq!(
        m.reading,
        Reading::Iso,
        "the zone in the text beats the person's"
    );
    assert_eq!(m.iso_utc(), "2026-12-07T14:30:05Z");
}

#[test]
fn a_date_without_a_zone_is_read_in_the_zone_given() {
    let berlin = zone("Europe/Berlin");
    let m = parse("2026-12-07 14:30", &berlin).expect("date and time");
    assert_eq!(m.reading, Reading::IsoLocal);
    assert_eq!(m.iso_utc(), "2026-12-07T13:30:00Z");
    let d = parse("2026-12-07", &berlin).expect("a date");
    assert_eq!(d.reading, Reading::IsoDate);
    assert_eq!(d.iso_utc(), "2026-12-06T23:00:00Z");
    assert_eq!(d.civil_in(&berlin).to_string(), "2026-12-07T00:00:00");
    // The clock jumps from 02:00 to 03:00 on 29 Mar 2026: the time that does not exist
    // still reads as a moment.
    assert!(parse("2026-03-29T02:30:00", &berlin).is_some());
}

#[test]
fn near_misses_of_iso_are_not_moments() {
    for t in [
        "2026-13-07",
        "2026-02-30",
        "2026-12-07T25:00:00Z",
        "2026-12-07T14:30:05 and more",
        "2026-12-07T14",
        "2026-12-07T",
        "2026-12",
        "26-12-07",
        "2026-12-07T14:30:05[Europe/Berlin]",
        "1850-01-01",
        "2300-01-01",
        "0001-01-01",
        "07/12/2026",
        "12/07/2026",
        "2026/12/07",
        "Dec 7, 2026",
        "14:30:05",
        "see 2026-12-07",
        "2026-12-07\n2026-12-08",
        "v2026-12-07",
        "2026-12-07Z",
    ] {
        assert_eq!(parse(t, &utc()), None, "{t:?}");
    }
}

#[test]
fn rfc_2822_dates_are_read() {
    assert_eq!(
        iso_of("Mon, 07 Dec 2026 14:30:05 +0000").as_deref(),
        Some("2026-12-07T14:30:05Z")
    );
    assert_eq!(
        iso_of("Mon, 07 Dec 2026 14:30:05 -0300").as_deref(),
        Some("2026-12-07T17:30:05Z")
    );
    assert_eq!(
        parse("Mon, 07 Dec 2026 14:30:05 GMT", &utc()).map(|m| m.reading),
        Some(Reading::Rfc2822)
    );
    for t in [
        "Monday and Tuesday and more",
        "Mon, hello world, nice to meet you",
        "December 7th is my birthday",
        "Mon, 07 Dec 2026 14:30:05 +0000 and then",
        "Mon, 07 Dec 1850 14:30:05 +0000",
    ] {
        assert_eq!(parse(t, &utc()), None, "{t:?}");
    }
}

#[test]
fn non_ascii_and_long_text_is_not_read() {
    assert_eq!(parse("２０２６-１２-０７", &utc()), None);
    assert_eq!(parse(&"1".repeat(5000), &utc()), None);
    assert_eq!(parse("", &utc()), None);
    assert_eq!(parse("  ", &utc()), None);
}

#[test]
fn relative_time_rounds_down_to_one_unit() {
    let now = 1_800_000_000;
    let r = |d: i64| relative(now, now + d);
    let ago = |n, unit| {
        Some(Relative {
            n,
            unit,
            future: false,
        })
    };
    assert_eq!(r(0), None);
    assert_eq!(r(44), None);
    assert_eq!(r(-44), None);
    assert_eq!(r(-45), ago(1, Unit::Minute));
    assert_eq!(r(-2 * 3600), ago(2, Unit::Hour));
    assert_eq!(
        r(3 * 86_400 + 5),
        Some(Relative {
            n: 3,
            unit: Unit::Day,
            future: true
        })
    );
    assert_eq!(r(-40 * 86_400), ago(1, Unit::Month));
    assert_eq!(r(-400 * 86_400), ago(1, Unit::Year));
    assert_eq!(r(-5 * 365 * 86_400), ago(5, Unit::Year));
    assert_eq!(
        r(23 * 3600),
        Some(Relative {
            n: 1,
            unit: Unit::Day,
            future: true
        })
    );
}
