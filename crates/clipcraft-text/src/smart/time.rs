//! A text that is one moment in time (#226): a Unix timestamp in seconds or milliseconds, an ISO
//! 8601 / RFC 3339 date or date and time, or an RFC 2822 date. The whole text must be the
//! moment, and nothing else is read: a year on its own, a time of day, a phone number, a
//! sentence with a date in it and a date written 07/12/2026 (day first or month first, nobody
//! can tell) are not moments.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

/// The Unix timestamps read from digits, in seconds (ten digits): from 9 Sep 2001 to the end of
/// 2039. A ten-digit number outside that is far more likely a phone number or an id than a time;
/// the only phone numbers inside it are the US area codes 201 to 220.
const SECONDS: std::ops::Range<i64> = 1_000_000_000..2_208_988_800;
/// The same range in milliseconds (thirteen digits).
const MILLIS: std::ops::Range<i64> = 1_000_000_000_000..2_208_988_800_000;

/// The years a written date may have: older and later ones are typos or ids.
const YEARS: std::ops::RangeInclusive<i16> = 1900..=2200;

/// How the text spelled the moment, which the details say ("Read as Unix seconds").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Ten digits.
    UnixSeconds,
    /// Thirteen digits.
    UnixMillis,
    /// An ISO 8601 date and time with a `Z` or an offset: one exact moment.
    Iso,
    /// An ISO 8601 date and time without a zone: read in the person's own zone.
    IsoLocal,
    /// An ISO 8601 date only: midnight in the person's own zone.
    IsoDate,
    /// An RFC 2822 date, as in an email header.
    Rfc2822,
}

/// A recognised moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub timestamp: Timestamp,
    pub reading: Reading,
}

impl Moment {
    /// UTC as ISO 8601 with a `Z`: `2026-12-07T14:30:05Z` (a fraction of a second only when
    /// there is one).
    pub fn iso_utc(&self) -> String {
        self.timestamp.to_string()
    }

    /// Seconds since 1970, rounded down.
    pub fn unix_seconds(&self) -> i64 {
        self.timestamp.as_second()
    }

    /// Milliseconds since 1970, rounded down.
    pub fn unix_millis(&self) -> i64 {
        self.timestamp.as_millisecond()
    }

    /// The moment as a date and time on the wall clock of `zone`.
    pub fn civil_in(&self, zone: &TimeZone) -> DateTime {
        zone.to_datetime(self.timestamp)
    }
}

/// The moment `text` is, if it is one and nothing else. `zone` is where a date without a zone
/// is read (the person's own).
pub fn parse(text: &str, zone: &TimeZone) -> Option<Moment> {
    let t = text.trim();
    if t.len() < 10 || t.len() > 48 || !t.is_ascii() {
        return None;
    }
    let first = t.as_bytes()[0];
    if t.bytes().all(|b| b.is_ascii_digit()) {
        return unix(t);
    }
    if first.is_ascii_digit() {
        return iso(t, zone);
    }
    if first.is_ascii_alphabetic() {
        return rfc2822(t);
    }
    None
}

fn unix(digits: &str) -> Option<Moment> {
    let n: i64 = digits.parse().ok()?;
    let (timestamp, reading) = match digits.len() {
        10 if SECONDS.contains(&n) => (Timestamp::from_second(n).ok()?, Reading::UnixSeconds),
        13 if MILLIS.contains(&n) => (Timestamp::from_millisecond(n).ok()?, Reading::UnixMillis),
        _ => return None,
    };
    Some(Moment { timestamp, reading })
}

fn digits_at(b: &[u8], from: usize, n: usize) -> bool {
    b.len() >= from + n && b[from..from + n].iter().all(u8::is_ascii_digit)
}

fn iso(t: &str, zone: &TimeZone) -> Option<Moment> {
    let b = t.as_bytes();
    // `dddd-dd-dd`, then nothing, or a `T` or a space and the time.
    if !(digits_at(b, 0, 4) && b[4] == b'-' && digits_at(b, 5, 2) && b[7] == b'-')
        || !digits_at(b, 8, 2)
    {
        return None;
    }
    let year: i16 = t[..4].parse().ok()?;
    if !YEARS.contains(&year) {
        return None;
    }
    // Only what ISO 8601 uses: digits, `-`, `:`, `.`, `T`, a space, `Z`, `+`.
    if !b
        .iter()
        .all(|c| c.is_ascii_digit() || b"-:.Tt Zz+".contains(c))
    {
        return None;
    }
    if t.len() == 10 {
        let date: jiff::civil::Date = t.parse().ok()?;
        let timestamp = resolve(date.at(0, 0, 0, 0), zone)?;
        return Some(Moment {
            timestamp,
            reading: Reading::IsoDate,
        });
    }
    if !matches!(b[10], b'T' | b't' | b' ') || !digits_at(b, 11, 2) || b.get(13) != Some(&b':') {
        return None;
    }
    // jiff reads the `T` form; a space means the same.
    let normal = format!("{}T{}", &t[..10], &t[11..]);
    if normal[11..].contains(['Z', 'z', '+', '-']) {
        let timestamp: Timestamp = normal.parse().ok()?;
        Some(Moment {
            timestamp,
            reading: Reading::Iso,
        })
    } else {
        let civil: DateTime = normal.parse().ok()?;
        Some(Moment {
            timestamp: resolve(civil, zone)?,
            reading: Reading::IsoLocal,
        })
    }
}

/// A date and time on the wall clock of `zone`; in the hour that happens twice, the earlier.
fn resolve(civil: DateTime, zone: &TimeZone) -> Option<Timestamp> {
    zone.to_ambiguous_timestamp(civil).compatible().ok()
}

fn rfc2822(t: &str) -> Option<Moment> {
    // `Mon, 07 Dec 2026 14:30:05 +0000`: the comma is what tells it from a sentence.
    if !t.contains(',') {
        return None;
    }
    let timestamp = jiff::fmt::rfc2822::DateTimeParser::new()
        .parse_timestamp(t)
        .ok()?;
    let year = TimeZone::UTC.to_datetime(timestamp).year();
    YEARS.contains(&year).then_some(Moment {
        timestamp,
        reading: Reading::Rfc2822,
    })
}

/// The unit of a [`Relative`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Minute,
    Hour,
    Day,
    Month,
    Year,
}

/// How far a moment is from now, in one whole unit: "3 days ago", "in 2 hours". Plain
/// arithmetic on seconds (a month is 30 days and a year 365): it is a hint, not a calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relative {
    pub n: u64,
    pub unit: Unit,
    pub future: bool,
}

/// `then` seen from `now` (both Unix seconds). None within 45 seconds of now.
pub fn relative(now: i64, then: i64) -> Option<Relative> {
    let future = then > now;
    let secs = now.abs_diff(then);
    if secs < 45 {
        return None;
    }
    let days = secs / 86_400;
    let (n, unit) = if secs < 45 * 60 {
        ((secs / 60).max(1), Unit::Minute)
    } else if secs < 22 * 3600 {
        ((secs / 3600).max(1), Unit::Hour)
    } else if days < 30 {
        (days.max(1), Unit::Day)
    } else if days < 365 {
        (days / 30, Unit::Month)
    } else {
        (days / 365, Unit::Year)
    };
    Some(Relative { n, unit, future })
}

#[cfg(test)]
mod tests {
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
}
