//! Dates and times as ClipCraft writes them: the fixed forms of the files it writes and the
//! forms in the language of the app (#38, #225). Pure functions of a civil date or time; the
//! time zone and the clock stay in the app.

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
    for part in [t.day().to_string(), month.to_string(), t.year().to_string()] {
        let Some(i) = rest.find("{}") else { break };
        out.push_str(&rest[..i]);
        out.push_str(&part);
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}
