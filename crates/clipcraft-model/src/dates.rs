//! Dates and times as ClipCraft writes them: the fixed forms of the files it writes and the
//! forms in the language of the app (#38, #225), and the local time zone they are read in
//! (`local_zone`). Pure functions of a civil date or time, or of a Unix time and that zone; the
//! clock stays in the app (`store::now_secs`, which a `--screenshot` run pins).

/// "2026-11-24", as chrono's `%Y-%m-%d` wrote it (written by hand: jiff's `strftime` reports
/// errors by panicking in `to_string`).
pub fn ymd(d: jiff::civil::Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day())
}

/// "20:37", as chrono's `%H:%M` wrote it.
pub fn hm(t: jiff::civil::DateTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// Short month names, looked up as "month|Nov" for the current language.
pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn day_month_year(t: jiff::civil::Date) -> String {
    // (Looked up from the list, so the source check can't see it: the date test checks all
    // twelve "month|…" entries.)
    let in_context = clipcraft_i18n::tc;
    let month = in_context("month", MONTHS[t.month() as usize - 1]);
    day_month_year_with(t, month)
}

/// "24 November 2026" / "24 de novembro de 2026": the month in full, for `{date:long}` (#225).
pub fn day_month_year_long(t: jiff::civil::Date) -> String {
    let in_context = clipcraft_i18n::tc;
    let month = in_context("longmonth", LONG_MONTHS[t.month() as usize - 1]);
    day_month_year_with(t, month)
}

/// Full month names, looked up as "longmonth|November" for the current language.
pub const LONG_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn day_month_year_with(t: jiff::civil::Date, month: &str) -> String {
    let mut out = String::new();
    let mut rest = clipcraft_i18n::tc("date", "{} {} {}");
    let (day, year) = (t.day().to_string(), t.year().to_string());
    // The slots are filled in order: year, month, day in Japanese and Chinese (#266).
    let parts = if clipcraft_i18n::current_language().year_first() {
        [year, month.to_string(), day]
    } else {
        [day, month.to_string(), year]
    };
    for part in parts {
        let Some(i) = rest.find("{}") else { break };
        out.push_str(&rest[..i]);
        out.push_str(&part);
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// The local time zone: the one TZ names when it is set and valid, else the computer's own,
/// else UTC. Never panics.
///
/// jiff alone falls back to UTC when TZ is set but invalid; chrono, which ClipCraft used up to
/// 0.4.3, fell back to the computer's zone (#83), and so does this.
pub fn local_zone() -> jiff::tz::TimeZone {
    use std::sync::{Mutex, PoisonError};
    use std::time::{Duration, Instant};
    // jiff caches the zone it finds, but not a failure: keep the fallback for a while, so a bad
    // TZ isn't parsed again for every date on screen.
    static FALLBACK: Mutex<Option<(Instant, jiff::tz::TimeZone)>> = Mutex::new(None);
    // A panic while it is held can only have left the cache as it was (a plain `Option`).
    let mut fallback = FALLBACK.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, tz)) = &*fallback
        && at.elapsed() < Duration::from_secs(300)
    {
        return tz.clone();
    }
    match jiff::tz::TimeZone::try_system() {
        Ok(tz) => {
            *fallback = None;
            tz
        }
        Err(_) => {
            let tz = zone_without_tz_variable().unwrap_or(jiff::tz::TimeZone::UTC);
            *fallback = Some((Instant::now(), tz.clone()));
            tz
        }
    }
}

/// The name of [`local_zone`] to tell a program (MCP's `time_zone`): its IANA name
/// ("America/Sao_Paulo"), or, for a zone that has none (a bare /etc/localtime file), its offset
/// from UTC now ("+02:00"), which a program can still use to show a time.
pub fn local_zone_name() -> String {
    let tz = local_zone();
    if let Some(name) = tz.iana_name() {
        return name.to_string();
    }
    let offset = tz.to_offset(jiff::Timestamp::now());
    let secs = offset.seconds();
    let sign = if secs < 0 { '-' } else { '+' };
    let secs = secs.unsigned_abs();
    format!("{sign}{:02}:{:02}", secs / 3600, secs % 3600 / 60)
}

/// The computer's own zone, ignoring TZ: /etc/localtime, as jiff reads it when TZ is unset.
#[cfg(unix)]
fn zone_without_tz_variable() -> Option<jiff::tz::TimeZone> {
    const LOCALTIME: &str = "/etc/localtime";
    if let Ok(target) = std::fs::read_link(LOCALTIME) {
        let target = target.to_string_lossy();
        if let Some(i) = target.rfind("zoneinfo/")
            && let Ok(tz) = jiff::tz::TimeZone::get(&target[i + "zoneinfo/".len()..])
        {
            return Some(tz);
        }
    }
    jiff::tz::TimeZone::tzif("Local", &std::fs::read(LOCALTIME).ok()?).ok()
}

/// Windows: jiff reads the zone from Windows itself only when TZ is unset, and TZ is rarely set
/// there (chrono ignored it). An invalid one gives UTC.
#[cfg(not(unix))]
fn zone_without_tz_variable() -> Option<jiff::tz::TimeZone> {
    None
}

/// Unix seconds as a local date and time, in `local_zone`. `None` past the years jiff covers
/// (-9999 to 9999); chrono covered more, but no saved time is anywhere near.
pub fn local_datetime(secs: u64) -> Option<jiff::civil::DateTime> {
    // Cast as chrono's callers did, so a (corrupt) value above i64::MAX means the same.
    let t = jiff::Timestamp::from_second(secs as i64).ok()?;
    Some(local_zone().to_datetime(t))
}

/// A fixed "2026-11-24 20:37", for files ClipCraft writes (exports): the same in every language.
/// Dates shown on screen use `shown_date`.
pub fn local_time(secs: u64) -> String {
    local_datetime(secs)
        .map(|t| format!("{} {}", ymd(t.date()), hm(t)))
        .unwrap_or_default()
}

/// The reverse of [`local_time`], for dates in files that come from outside (#217): local
/// "2026-11-24 20:37" (seconds and a `T` are allowed), or a full RFC 3339 time with its zone.
/// None when it isn't a date, or is before 1970.
pub fn parse_local_time(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.len() > 64 {
        return None;
    }
    let secs = if let Ok(ts) = text.parse::<jiff::Timestamp>() {
        ts.as_second()
    } else {
        let normal = text.replacen('T', " ", 1);
        let (date, time) = normal.split_once(' ')?;
        let mut d = date.split('-');
        let (y, m, day) = (d.next()?, d.next()?, d.next()?);
        if d.next().is_some() {
            return None;
        }
        let mut t = time.split(':');
        let (h, mi) = (t.next()?, t.next()?);
        let sec = t.next().unwrap_or("0");
        let sec = sec.split('.').next().unwrap_or("0");
        let civil = jiff::civil::DateTime::new(
            y.parse().ok()?,
            m.parse().ok()?,
            day.parse().ok()?,
            h.parse().ok()?,
            mi.parse().ok()?,
            sec.parse().ok()?,
            0,
        )
        .ok()?;
        local_zone()
            .to_ambiguous_timestamp(civil)
            .compatible()
            .ok()?
            .as_second()
    };
    u64::try_from(secs).ok()
}

/// A date as people read it in the current language (#38) seen at `now` (both Unix seconds), in
/// local time: what the app's `shown_date` answers with the clock's `now`.
pub fn shown_date_seen_at(secs: u64, now: u64) -> String {
    match (local_datetime(secs), local_datetime(now)) {
        (Some(t), Some(now)) => shown_date_at(t, now),
        _ => String::new(),
    }
}

/// `shown_date` for local time `t` seen at local time `now`.
pub fn shown_date_at(t: jiff::civil::DateTime, now: jiff::civil::DateTime) -> String {
    let time = hm(t);
    let (day, today) = (t.date(), now.date());
    if day == today {
        return clipcraft_i18n::tf("Today {}", &[&time]);
    }
    if today.yesterday().ok() == Some(day) {
        return clipcraft_i18n::tf("Yesterday {}", &[&time]);
    }
    day_month_year(day)
}

/// Only the day, for inside a sentence ("kept since 24 Nov 2026"): "24 Nov 2026" /
/// "24 de nov. de 2026", today too.
pub fn shown_day(secs: u64) -> String {
    local_datetime(secs)
        .map(|t| day_month_year(t.date()))
        .unwrap_or_default()
}
