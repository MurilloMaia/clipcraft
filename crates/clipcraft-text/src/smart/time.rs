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
mod tests;
