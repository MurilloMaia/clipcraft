//! Smart details for common text (#226): a text that is one date and time, one number, one email
//! address or one file path gets read-only details in the detail panel and copy actions for the
//! parts. Each recogniser is a plain function from the text to what it is, or None, and each
//! reads the whole text: a sentence with a date in it is not a date.
//!
//! Privacy: nothing here touches the network or the file system. A path is only split into
//! parts, so whether it exists is not known here (the app looks only when the person asks to
//! reveal it), and the text of a hidden item is never passed in (the caller's job, since this
//! crate does not know which items are hidden).

pub mod email;
pub mod json;
pub mod number;
pub mod path;
pub mod time;

use jiff::tz::TimeZone;

/// Which recognisers are on (Settings → Content types → Dates, numbers and addresses).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enabled {
    pub time: bool,
    pub number: bool,
    pub email: bool,
    pub path: bool,
}

impl Enabled {
    pub const ALL: Enabled = Enabled {
        time: true,
        number: true,
        email: true,
        path: true,
    };
}

/// What a text is, for each kind that can be read from it. A text can be more than one: ten
/// digits are a number and, by their size, a Unix time as well.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    pub time: Option<time::Moment>,
    pub number: Option<number::Number>,
    pub email: Option<email::Email>,
    pub path: Option<path::Path>,
}

impl Details {
    /// Whether nothing was recognised.
    pub fn is_empty(&self) -> bool {
        self.time.is_none() && self.number.is_none() && self.email.is_none() && self.path.is_none()
    }
}

/// The longest text looked at: the recognisers want one short line, so a long text costs one
/// comparison.
const MAX_LEN: usize = 4096;

/// What `text` is. `zone` is where a date without a zone is read, `decimal_hint` the decimal
/// separator of the interface language (it settles `1,234`). Cheap: it looks at one short line.
pub fn recognise(text: &str, zone: &TimeZone, decimal_hint: char, on: Enabled) -> Details {
    let t = text.trim();
    if t.is_empty() || t.len() > MAX_LEN || t.contains('\n') {
        return Details::default();
    }
    Details {
        time: on.time.then(|| time::parse(t, zone)).flatten(),
        number: on.number.then(|| number::parse(t, decimal_hint)).flatten(),
        email: on.email.then(|| email::parse(t)).flatten(),
        path: on.path.then(|| path::parse(t)).flatten(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Details {
        recognise(text, &TimeZone::UTC, '.', Enabled::ALL)
    }

    #[test]
    fn each_kind_reads_its_own_text() {
        assert!(read("2026-12-07T14:30:05Z").time.is_some());
        assert!(read("1,234.5").number.is_some());
        assert!(read("ana@example.com").email.is_some());
        assert!(read("/Users/ana/notes.txt").path.is_some());
        assert!(read("hello").is_empty());
        assert!(read("").is_empty());
    }

    #[test]
    fn ten_digits_are_a_number_and_a_time_but_a_year_is_only_a_number() {
        let d = read("1700000000");
        assert!(d.time.is_some() && d.number.is_some());
        let year = read("2026");
        assert!(year.time.is_none() && year.number.is_some());
        let phone = read("(415) 555-1234");
        assert!(phone.is_empty());
        let phone = read("415-555-1234");
        assert!(phone.is_empty());
        let phone = read("4155551234");
        assert!(
            phone.time.is_none(),
            "after 2040: a phone number, not a time"
        );
    }

    #[test]
    fn a_switch_turns_its_kind_off() {
        let off = Enabled {
            time: false,
            ..Enabled::ALL
        };
        assert!(
            recognise("1700000000", &TimeZone::UTC, '.', off)
                .time
                .is_none()
        );
        assert!(
            recognise("1700000000", &TimeZone::UTC, '.', off)
                .number
                .is_some()
        );
        let none = Enabled {
            time: false,
            number: false,
            email: false,
            path: false,
        };
        for t in ["1700000000", "ana@example.com", "/a/b", "42"] {
            assert!(recognise(t, &TimeZone::UTC, '.', none).is_empty(), "{t:?}");
        }
    }

    #[test]
    fn long_and_multi_line_text_is_left_alone() {
        assert!(read("1700000000\n1700000001").is_empty());
        assert!(read(&"1".repeat(10_000)).is_empty());
        assert!(read(&format!("{}\n", "a".repeat(10_000))).is_empty());
        // One line with blanks around it is the same as without.
        assert_eq!(read("  42  \n"), read("42"));
    }

    #[test]
    fn ordinary_text_is_never_recognised() {
        for t in [
            "Meeting at 3pm on 2026-12-07 with Ana",
            "Call me at 555-1234",
            "The total is $1,234.50 today",
            "hello@",
            "version 1.2.3",
            "v1.2.3",
            "1.2.3",
            "192.168.0.1",
            "12:30",
            "#4078FF",
            "rgb(64, 120, 255)",
            "https://example.com/a/b",
            "git@github.com:user/repo.git",
            "SELECT * FROM t WHERE id = 1700000000",
            "fn main() { println!(\"1700000000\"); }",
            "a/b/c",
            "TODO: fix /etc/hosts later",
            "100%",
            "N/A",
            "2026-12-07 and 2026-12-08",
        ] {
            assert!(read(t).is_empty(), "{t:?} read as {:?}", read(t));
        }
    }
}
