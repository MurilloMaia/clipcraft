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
