//! Smart details for common text (#226): a text item that is one date and time, number, email
//! address or file path shows what it is in the detail panel, one line per part, each with a
//! Copy. The recognisers are in `clipcraft_text::smart`; this file turns what they found into
//! rows in the language of the interface and draws them.
//!
//! Privacy: nothing here touches the network or the file system. A path is never looked at to
//! draw its details; only "Reveal", pressed by the person, asks the system (`platform::reveal`).
//! Hidden items get no details, and the row of the list is unchanged: a text that is a number
//! is still shown as the text.

use crate::icons::Icon;
use crate::store::{self, Clip, ClipData};
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets;
use clipcraft_text::smart::time::{Moment, Reading, Relative, Unit};
use clipcraft_text::smart::{self, number::Separators};
use eframe::egui::{self, Align, Layout, RichText, Sense, Ui, pos2, vec2};

/// One line of the details.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// What the line is, in the interface language.
    pub label: String,
    /// The value as shown.
    pub value: String,
    /// What Copy puts on the clipboard; none: the line has no Copy.
    pub copy: Option<String>,
}

/// What a text item is, ready to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Smart {
    /// The kind, for the header: "Date and time", "Number", "Email address", "File path".
    pub title: String,
    pub rows: Vec<Row>,
    /// A line of small print under the rows ("Read as Unix seconds").
    pub notes: Vec<String>,
    /// The path as written, for Reveal (a file path only).
    pub reveal: Option<String>,
}

/// What a press in the details asks for.
pub enum Press {
    Copy(String),
    Reveal,
}

/// The details of `c`, if it is a text that is one of the things in Settings → Content types →
/// Recognise. Nothing for a hidden item.
pub fn read(c: &Clip, st: &store::Settings) -> Option<Smart> {
    let (ClipData::Text(text), None) = (&c.data, c.sensitive) else {
        return None;
    };
    // Code that happens to be a number or a path is code.
    if c.lang.is_some() {
        return None;
    }
    build(
        text,
        st.smart_enabled(),
        &store::local_zone(),
        i64::try_from(store::now_secs()).unwrap_or(i64::MAX),
        crate::i18n::current_language().code(),
    )
}

/// `read` for a text, a zone, a clock and a language: what the tests call.
pub fn build(
    text: &str,
    on: smart::Enabled,
    zone: &jiff::tz::TimeZone,
    now: i64,
    lang: &str,
) -> Option<Smart> {
    let sep = Separators::for_language(lang);
    let found = smart::recognise(text, zone, sep.decimal, on);
    if found.is_empty() {
        return None;
    }
    let t = crate::i18n::t;
    let mut out = Smart {
        title: String::new(),
        rows: Vec::new(),
        notes: Vec::new(),
        reveal: None,
    };
    if let Some(m) = found.time {
        out.title = t("Date and time").to_string();
        time_rows(&mut out, &m, zone, now);
    }
    // Ten digits that are a time are shown as a time: the number's rows would only crowd them.
    if let Some(n) = found.number.as_ref().filter(|_| found.time.is_none()) {
        out.title = t("Number").to_string();
        let grouped = n.grouped(sep);
        let row = |label: &str, value: String, copy: Option<String>| Row {
            label: label.to_string(),
            value,
            copy,
        };
        out.rows
            .push(row(t("Grouped"), grouped.clone(), Some(grouped.clone())));
        out.rows.push(row(
            t("Plain number"),
            n.plain.clone(),
            Some(n.plain.clone()),
        ));
        use clipcraft_text::smart::number::Radix;
        for (label, radix, value) in [
            (t("Hex"), Radix::Hex, n.hex()),
            (t("Binary"), Radix::Binary, n.binary()),
            (t("Octal"), Radix::Octal, n.octal()),
        ] {
            // The spelling the text already has is the text itself.
            if let Some(v) = value
                && n.radix != radix
            {
                out.rows.push(row(label, v.clone(), Some(v)));
            }
        }
        if let Some(sign) = &n.currency {
            out.notes.push(crate::i18n::tf(
                "Written with the currency sign {}",
                &[sign],
            ));
        }
    }
    if let Some(e) = &found.email {
        out.title = t("Email address").to_string();
        let row = |label: &str, value: &str| Row {
            label: label.to_string(),
            value: value.to_string(),
            copy: Some(value.to_string()),
        };
        out.rows.push(row(t("Address"), &e.address));
        if let Some(name) = &e.name {
            out.rows.push(row(t("Name"), name));
        }
        out.rows.push(row(t("Before the @"), e.local()));
        out.rows.push(row(t("Domain"), e.domain()));
    }
    if let Some(p) = &found.path {
        out.title = t("File path").to_string();
        let row = |label: &str, value: &str| Row {
            label: label.to_string(),
            value: value.to_string(),
            copy: Some(value.to_string()),
        };
        out.rows.push(row(t("File name"), &p.file_name));
        out.rows.push(row(t("Folder"), &p.parent));
        if let Some(ext) = &p.extension {
            out.rows.push(row(t("Extension"), ext));
        }
        out.reveal = Some(p.full.clone());
    }
    Some(out)
}

fn time_rows(out: &mut Smart, m: &Moment, zone: &jiff::tz::TimeZone, now: i64) {
    let t = crate::i18n::t;
    let local = m.civil_in(zone);
    let utc = m.civil_in(&jiff::tz::TimeZone::UTC);
    let offset = zone.to_offset(m.timestamp).seconds();
    let show = |d: jiff::civil::DateTime| {
        format!(
            "{} {:02}:{:02}:{:02}",
            store::day_month_year(d.date()),
            d.hour(),
            d.minute(),
            d.second()
        )
    };
    let plain = |label: &str, value: String| Row {
        label: label.to_string(),
        value,
        copy: None,
    };
    let copy = |label: &str, value: String| Row {
        label: label.to_string(),
        value: value.clone(),
        copy: Some(value),
    };
    out.rows.push(plain(t("Local time"), show(local)));
    out.rows.push(plain(t("UTC"), show(utc)));
    out.rows.push(plain(
        t("Relative"),
        relative_text(smart::time::relative(now, m.unix_seconds())),
    ));
    out.rows.push(copy(t("ISO 8601"), m.iso_utc()));
    out.rows
        .push(copy(t("Unix time"), m.unix_seconds().to_string()));
    out.rows
        .push(copy(t("Unix time (ms)"), m.unix_millis().to_string()));
    let place = match zone.iana_name() {
        Some(name) => format!("{name}, {}", offset_text(offset)),
        None => offset_text(offset),
    };
    out.notes
        .push(crate::i18n::tf("Your time zone: {}", &[&place]));
    out.notes.push(
        match m.reading {
            Reading::UnixSeconds => t("Read as Unix time in seconds"),
            Reading::UnixMillis => t("Read as Unix time in milliseconds"),
            Reading::Iso | Reading::Rfc2822 => t("Read with the time zone it has"),
            Reading::IsoLocal | Reading::IsoDate => {
                t("It has no time zone: read in your time zone")
            }
        }
        .to_string(),
    );
}

/// `+02:00`, `-03:30`, `+00:00`.
fn offset_text(secs: i32) -> String {
    let sign = if secs < 0 { '-' } else { '+' };
    let a = secs.unsigned_abs();
    format!("{sign}{:02}:{:02}", a / 3600, a % 3600 / 60)
}

/// "3 days ago", "in 2 hours", "Just now".
fn relative_text(r: Option<Relative>) -> String {
    use crate::i18n::tn;
    let Some(r) = r else {
        return crate::i18n::t("Just now").to_string();
    };
    let n = usize::try_from(r.n).unwrap_or(usize::MAX);
    match (r.future, r.unit) {
        (false, Unit::Minute) => tn(n, "{} minute ago", "{} minutes ago"),
        (false, Unit::Hour) => tn(n, "{} hour ago", "{} hours ago"),
        (false, Unit::Day) => tn(n, "{} day ago", "{} days ago"),
        (false, Unit::Month) => tn(n, "{} month ago", "{} months ago"),
        (false, Unit::Year) => tn(n, "{} year ago", "{} years ago"),
        (true, Unit::Minute) => tn(n, "in {} minute", "in {} minutes"),
        (true, Unit::Hour) => tn(n, "in {} hour", "in {} hours"),
        (true, Unit::Day) => tn(n, "in {} day", "in {} days"),
        (true, Unit::Month) => tn(n, "in {} month", "in {} months"),
        (true, Unit::Year) => tn(n, "in {} year", "in {} years"),
    }
}

/// The height the details take, for the content box above them to leave room.
pub fn height(s: &Smart) -> f32 {
    let lines = s.rows.len() + usize::from(s.reveal.is_some());
    let notes = s.notes.len() as f32 * (Step::Body.line_height() + 4.0);
    lines as f32 * (tok::CONTROL_H + crate::detail::GAP) + notes
}

/// The label column is as wide as its longest label, between these.
const LABEL_MIN: f32 = 72.0;
const LABEL_MAX: f32 = 150.0;

/// The rows, then the small print and Reveal. Returns what was pressed.
pub fn show(ui: &mut Ui, s: &Smart) -> Option<Press> {
    let pal = th::pal(ui.ctx());
    let gap = crate::detail::GAP;
    let mut press = None;
    let label_font = th::font_at(ui.ctx(), Step::Body, Weight::Medium);
    let label_w = s
        .rows
        .iter()
        .map(|r| {
            ui.fonts_mut(|f| {
                f.layout_no_wrap(r.label.clone(), label_font.clone(), pal.text_secondary)
                    .size()
                    .x
            })
        })
        .fold(LABEL_MIN, f32::max)
        .min(LABEL_MAX)
        + 6.0;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = gap;
        for row in &s.rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let (label, _) =
                    ui.allocate_exact_size(vec2(label_w, tok::CONTROL_H), Sense::hover());
                ui.painter().text(
                    pos2(label.left(), label.center().y),
                    egui::Align2::LEFT_CENTER,
                    &row.label,
                    th::font_at(ui.ctx(), Step::Body, Weight::Medium),
                    pal.text_secondary,
                );
                // The Copy button's place is kept on the lines that have one.
                let button = if row.copy.is_some() {
                    tok::CONTROL_H + gap
                } else {
                    0.0
                };
                let room = (ui.available_width() - button).max(40.0);
                ui.allocate_ui_with_layout(
                    vec2(room, tok::CONTROL_H),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&row.value)
                                    .font(th::font_at(ui.ctx(), Step::Mono, Weight::Regular))
                                    .color(pal.text_primary),
                            )
                            .truncate()
                            .selectable(true),
                        );
                    },
                );
                if let Some(copy) = &row.copy {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let name = crate::i18n::tf("Copy {}", &[&row.label]);
                        if widgets::icon_button(ui, Icon::Copy, &name)
                            .on_hover_text(&name)
                            .clicked()
                        {
                            press = Some(Press::Copy(copy.clone()));
                        }
                    });
                }
            });
        }
        for note in &s.notes {
            ui.add(
                egui::Label::new(
                    RichText::new(note)
                        .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                        .color(pal.text_secondary),
                )
                .wrap(),
            );
        }
        if s.reveal.is_some()
            && widgets::button_icon(ui, widgets::Kind::Secondary, Some(Icon::Folder), "Reveal")
                .on_hover_text(crate::i18n::t(
                    "Show it in your file manager. ClipCraft looks for the file only when you do this.",
                ))
                .clicked()
        {
            press = Some(Press::Reveal);
        }
    });
    press
}

/// The path with a leading `~` swapped for the home folder `home`, as a path to hand to the
/// system. None when it starts with `~` and there is no home folder to swap in.
pub fn expand_home(path: &str, home: Option<&std::ffi::OsStr>) -> Option<std::path::PathBuf> {
    match path.strip_prefix('~') {
        None => Some(path.into()),
        Some(rest) => {
            let mut p = std::path::PathBuf::from(home?);
            p.push(rest.trim_start_matches(['/', '\\']));
            Some(p)
        }
    }
}

/// The folder a person's `~` stands for, from the environment (never from the file system).
pub fn home_dir() -> Option<std::ffi::OsString> {
    let home = if cfg!(windows) {
        std::env::var_os("USERPROFILE")
    } else {
        std::env::var_os("HOME")
    };
    home.filter(|h| !h.is_empty())
}

#[cfg(test)]
mod tests {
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
}
