use super::*;

fn at(secs: u64) -> Option<DateTime> {
    crate::store::local_datetime(secs)
}

fn offset(ahead: bool, amount: u32, unit: Unit, written: Written) -> Option<String> {
    offset_code(&Offset {
        ahead,
        amount,
        unit,
        written,
    })
}

/// The code the offset builder writes: the sign, the number, the unit's letter, the format
/// only when it is not the standard one, `date` for days to years and `time` for hours and
/// minutes.
#[test]
fn the_offset_builder_writes_the_code() {
    assert_eq!(
        offset(true, 7, Unit::Day, Written::Standard).as_deref(),
        Some("{date+7d}")
    );
    assert_eq!(
        offset(false, 1, Unit::Month, Written::Long).as_deref(),
        Some("{date-1m:long}")
    );
    assert_eq!(
        offset(true, 2, Unit::Week, Written::Short).as_deref(),
        Some("{date+2w:short}")
    );
    assert_eq!(
        offset(true, 1, Unit::Year, Written::Standard).as_deref(),
        Some("{date+1y}")
    );
    assert_eq!(
        offset(true, 2, Unit::Hour, Written::Standard).as_deref(),
        Some("{time+2h}")
    );
    assert_eq!(
        offset(false, 30, Unit::Minute, Written::Long).as_deref(),
        Some("{time-30m:long}")
    );
    // A time has no short form of its own: it is written as the standard one.
    assert_eq!(
        offset(true, 5, Unit::Minute, Written::Short).as_deref(),
        Some("{time+5m}")
    );
    // What the placeholder reads: 1 to 99999.
    assert_eq!(offset(true, 0, Unit::Day, Written::Standard), None);
    assert_eq!(offset(true, 100_000, Unit::Day, Written::Standard), None);
    assert!(offset(true, 99_999, Unit::Day, Written::Standard).is_some());
}

/// The number typed for the offset.
#[test]
fn the_amount_is_digits_from_one_to_99999() {
    assert_eq!(parse_amount("7"), Some(7));
    assert_eq!(parse_amount(" 30 "), Some(30));
    assert_eq!(parse_amount("99999"), Some(99_999));
    for bad in ["", "0", "-1", "+3", "1.5", "7d", "123456", "٣"] {
        assert_eq!(parse_amount(bad), None, "{bad:?}");
    }
}

/// Every placeholder form the parser knows can be made from the picker, and each means what
/// it says: the codes of its rows, an offset in every unit and format, an `{ask:}` and the
/// cursor all expand to something other than themselves, while a made-up one does not.
#[test]
fn everything_the_picker_makes_is_a_placeholder() {
    let now = at(1_795_552_620);
    assert!(now.is_some());
    let env = Env {
        clipboard: Some("CLIP"),
        selection: Some("SEL"),
        now,
        answers: &[("Name".to_string(), "ANSWER".to_string())],
    };
    let known = |code: &str| placeholders::expand(code, &env).text != code;
    let mut codes: Vec<String> = Vec::new();
    codes.extend(when_entries().iter().map(|e| e.code.to_string()));
    codes.extend(computer_entries().iter().map(|e| e.code.to_string()));
    codes.push(cursor_entry().code.to_string());
    codes.push(ask_code("Name"));
    codes.push(ask_code(""));
    for ahead in [true, false] {
        for unit in Unit::ALL {
            for written in [Written::Standard, Written::Short, Written::Long] {
                codes.extend(offset(ahead, 3, unit, written));
            }
        }
    }
    assert!(codes.len() > 30);
    for code in &codes {
        assert!(known(code), "{code} is not a placeholder");
    }
    assert!(
        !known("{name}"),
        "the check tells a placeholder from other braces"
    );
    assert!(!known("{date+7x}"));
    // The placeholders of the parser that the picker has a row for: every format of a date and
    // of a time (the standard ones, `short` and `iso` of a time are the same as `long` and
    // the default, so they are no rows of their own).
    for code in [
        "{date}",
        "{date:short}",
        "{date:long}",
        "{date:iso}",
        "{time}",
        "{time:long}",
    ] {
        assert!(codes.iter().any(|c| c == code), "{code} has no row");
    }
}

/// An example is made by the same expansion as a paste, so it is today's value in the
/// language and form a paste gives; what is no date or time has none.
#[test]
fn examples_are_what_a_paste_writes() {
    let now = at(1_795_552_620);
    let date = example_of("{date}", now).expect("a date");
    assert_eq!(date.len(), 10, "{date}");
    assert_eq!(example_of("{date:iso}", now), Some(date.clone()));
    let long = example_of("{date:long}", now).expect("a long date");
    assert!(long.len() > date.len());
    let next_week = example_of("{date+7d}", now).expect("a date a week on");
    assert_ne!(next_week, date);
    assert_eq!(example_of("{time}", now).map(|t| t.len()), Some(5));
    assert_eq!(example_of("{time:long}", now).map(|t| t.len()), Some(8));
    assert_eq!(example_of("{clipboard}", now), None);
    assert_eq!(example_of("{cursor}", now), None);
    assert_eq!(
        example_of("{date}", None),
        None,
        "without a clock, no example"
    );
}

/// The label of an `{ask:}` is what was typed, without what would end or break the
/// placeholder; nothing typed asks for "Name".
#[test]
fn the_ask_label_is_cleaned() {
    assert_eq!(ask_code("City"), "{ask:City}");
    assert_eq!(ask_code("  Due date "), "{ask:Due date}");
    assert_eq!(ask_code("a}b{c\nd"), "{ask:abcd}");
    assert_eq!(ask_code(""), "{ask:Name}");
    assert_eq!(ask_code(" {} "), "{ask:Name}");
    // Read back, the label is the one typed.
    assert_eq!(placeholders::asks(&ask_code("Due date")), vec!["Due date"]);
}

/// #48: a choice goes in at the caret, counting characters, not bytes; at the end when the
/// text was never clicked.
#[test]
fn a_placeholder_goes_in_at_the_caret() {
    let mut s = String::from("Olá, até logo");
    let done = insert_at(&mut s, 4, " {date}");
    assert_eq!(s, "Olá, {date} até logo");
    assert_eq!(done, Inserted { from: 11, to: 11 });
    let mut s = String::from("Hi");
    let done = insert_at(&mut s, usize::MAX, "{time}");
    assert_eq!(s, "Hi{time}");
    assert_eq!(done, Inserted { from: 8, to: 8 });
    let mut s = String::new();
    assert_eq!(insert_at(&mut s, 0, "{clipboard}").to, 11);
    assert_eq!(s, "{clipboard}");
    // In the middle of a multi-byte character's neighbours: never splits one.
    let mut s = String::from("日本語");
    insert_at(&mut s, 1, "{cursor}");
    assert_eq!(s, "日{cursor}本語");
}

/// `{ask:Label}` leaves the label selected, ready to be typed over, wherever it goes in.
#[test]
fn an_ask_selects_its_label() {
    let mut s = String::from("Hello  and bye");
    let done = insert_at(&mut s, 6, &ask_code("City"));
    assert_eq!(s, "Hello {ask:City} and bye");
    let chars: Vec<char> = s.chars().collect();
    assert_eq!(chars[done.from..done.to].iter().collect::<String>(), "City");
    // At the end, for a text that was never clicked.
    let mut s = String::from("é");
    let done = insert_at(&mut s, usize::MAX, &ask_code(""));
    assert_eq!(s, "é{ask:Name}");
    let chars: Vec<char> = s.chars().collect();
    assert_eq!(chars[done.from..done.to].iter().collect::<String>(), "Name");
}

/// The "?" lists every row of the picker, and the forms and rules the picker does not have a
/// row for: the offset, `{ask:}`, the literal brace.
#[test]
fn the_reference_lists_everything() {
    let rows = reference_rows(at(1_795_552_620));
    let codes: Vec<&str> = rows.iter().map(|r| r.code.as_str()).collect();
    let mut picker: Vec<&str> = when_entries().iter().map(|e| e.code).collect();
    picker.extend(computer_entries().iter().map(|e| e.code));
    picker.push(cursor_entry().code);
    for code in picker {
        assert!(codes.contains(&code), "{code} is not in the reference");
    }
    assert!(codes.iter().any(|c| c.starts_with("{date+")));
    assert!(codes.iter().any(|c| c.contains("{time-")));
    assert!(codes.iter().any(|c| c.starts_with("{ask:")));
    assert!(codes.contains(&"{{"));
    for r in &rows {
        assert!(!r.what.is_empty(), "{} has no sentence", r.code);
    }
}

// ---------------------------------------------------------------- inside the window (#410)

/// The window above the status bar of a window `w` by `h`.
fn usable_of(w: f32, h: f32) -> egui::Rect {
    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(w, h - tok::STATUS_H))
}

/// How tall a pop-over may be, and where its top goes: the window above the status bar less a
/// margin at each end, never above 720; and for any height up to that, wherever the button is,
/// the pop-over ends inside the window, as near the button's top as it can be.
#[test]
fn a_popover_is_never_taller_than_the_room_and_always_inside_it() {
    let sizes = [
        (760.0, 480.0),
        (860.0, 560.0),
        (1100.0, 680.0),
        (585.0, 369.0),
        (1400.0, 2000.0),
    ];
    for (w, h) in sizes {
        let usable = usable_of(w, h);
        let room = room(usable);
        assert!(room > 0.0 && room <= 720.0 && room <= usable.height() - 24.0 + 0.001);
        // The scrolling part, its footer and its frame fit in the room.
        assert!(picker_body_max(room) + PICKER_CHROME + FOOTER_H <= room + 0.001);
        for height in [0.0, 100.0, room / 2.0, room] {
            for near in [
                -50.0,
                0.0,
                100.0,
                usable.height() / 2.0,
                usable.bottom(),
                h + 100.0,
            ] {
                let top = top_for(near, height, usable);
                let what = format!("{w}x{h}: {height} tall from {near} goes to {top}");
                assert!(top >= usable.top() + 12.0, "{what}");
                assert!(top + height <= usable.bottom() - 12.0 + 0.001, "{what}");
                // It moves up only as far as it has to.
                if near >= usable.top() + 12.0 && near + height <= usable.bottom() - 12.0 {
                    assert_eq!(top, near, "{what}");
                }
            }
        }
    }
}

/// The picker and the "?" reference, drawn in windows of the supported sizes with the button at
/// different heights, end inside the window above the status bar, and are no taller than the
/// room they were given, however much they hold.
#[test]
fn the_pickers_height_never_exceeds_the_room() {
    for (w, h) in [
        (760.0, 480.0),
        (860.0, 560.0),
        (1100.0, 680.0),
        (585.0, 369.0),
    ] {
        let usable = usable_of(w, h);
        for which in [Hook::Picker, Hook::Help] {
            for button_y in [0.0, 120.0, 250.0, usable.bottom() - 40.0] {
                let ctx = crate::theme::tests::a11y_check::context();
                request_open(&ctx, which);
                let id = if which == Hook::Picker {
                    picker_id()
                } else {
                    help_id()
                };
                let mut seen = None;
                for n in 0..5 {
                    let mut input = crate::theme::tests::a11y_check::input(vec![]);
                    input.screen_rect =
                        Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h)));
                    input.time = Some(1.0 + f64::from(n) * 0.1);
                    let mut out = ctx.run_ui(input, |ui| {
                        ui.add_space(button_y);
                        ui.horizontal(|ui| {
                            ui.add_space(w - 140.0);
                            insert_bar(ui, egui::Id::unique("test-edit"));
                        });
                    });
                    out.textures_delta.clear();
                    seen = ctx.memory(|m| m.area_rect(id));
                }
                let r = seen.expect("the pop-over is open");
                let what = format!("{which:?} at {w}x{h}, button at {button_y}: {r:?}");
                assert!(
                    r.height() <= room(usable) + 1.0,
                    "taller than the room: {what}"
                );
                assert!(r.top() >= usable.top(), "above the window: {what}");
                assert!(r.bottom() <= usable.bottom(), "over the status bar: {what}");
            }
        }
    }
}
