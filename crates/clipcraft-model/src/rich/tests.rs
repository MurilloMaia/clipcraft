use super::*;

fn rich(html: &str) -> Rich {
    Rich::new(Some(html.into()), None).unwrap()
}

/// A small value is written as it is, a large one deflated, and both read back the same.
#[test]
fn it_round_trips_small_and_packed() {
    let small = Rich::new(Some("<b>hi</b>".into()), Some("{\\rtf1 hi}".into())).unwrap();
    let json = serde_json::to_string(&small).unwrap();
    assert!(json.contains("\"html\"") && !json.contains("\"z\""));
    assert_eq!(
        Rich::from_json(&serde_json::from_str(&json).unwrap()),
        Some(small)
    );

    let big = rich(&format!("<p>{}</p>", "formatted words ".repeat(3000)));
    let json = serde_json::to_string(&big).unwrap();
    assert!(json.contains("\"z\"") && !json.contains("formatted words"));
    assert!(json.len() < big.bytes() / 4, "repeated text deflates well");
    assert_eq!(
        Rich::from_json(&serde_json::from_str(&json).unwrap()),
        Some(big)
    );
}

/// Text that doesn't deflate smaller is written as it is, and still reads back.
#[test]
fn an_incompressible_value_round_trips() {
    let mut x: u32 = 12345;
    let noise: String = (0..4000)
        .map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            char::from(b'a' + ((x >> 16) % 26) as u8)
        })
        .collect();
    let r = rich(&noise);
    assert_eq!(Rich::from_json(&r.to_json()), Some(r));
}

/// The size cap is per form: a form over it is dropped, the other stays, and a copy with
/// only a form over the cap is no rich copy at all.
#[test]
fn a_form_over_the_cap_is_dropped() {
    let over = "x".repeat(MAX_FORM_BYTES + 1);
    let exact = "y".repeat(MAX_FORM_BYTES);
    assert_eq!(Rich::new(Some(over.clone()), None), None);
    let r = Rich::new(Some(over), Some(format!("{{\\rtf1 {}}}", "z".repeat(100)))).unwrap();
    assert!(r.html.is_none() && r.rtf.is_some());
    assert!(Rich::new(Some(exact), None).is_some());
}

#[test]
fn blank_nul_and_not_rtf_forms_are_dropped() {
    assert_eq!(Rich::new(Some("  \n".into()), None), None);
    assert_eq!(Rich::new(Some("<b>a\0b</b>".into()), None), None);
    assert_eq!(Rich::new(None, Some("plain words".into())), None);
    assert!(Rich::new(None, Some("  {\\rtf1\\ansi x}".into())).is_some());
}

/// A value that can't be read is no formatting, and never an error: a damaged row keeps
/// its text.
#[test]
fn what_cannot_be_read_is_no_formatting() {
    for bad in [
        r#"{"html": 5}"#,
        r#"{"z": 7}"#,
        r#"{"z": "!!not base64!!"}"#,
        r#"{"z": "AAAA"}"#,
        r"[1,2]",
        r#""text""#,
        r#"{"future": true}"#,
        r#"{"html": ""}"#,
    ] {
        let v: Value = serde_json::from_str(bad).unwrap();
        assert_eq!(Rich::from_json(&v), None, "{bad}");
    }
}

/// A small packed value that unpacks to far more than the cap is refused before it fills
/// memory (a zip bomb in a backup or a database someone else made).
#[test]
fn a_bomb_is_refused() {
    let huge = format!("{{\"html\":\"{}\"}}", "a".repeat(MAX_UNPACKED * 8));
    let z = pack(&huge).unwrap();
    assert!(z.len() < 10_000, "it packs very small: {}", z.len());
    assert_eq!(unpack(&z), None);
    let v = serde_json::json!({ "z": z });
    assert_eq!(Rich::from_json(&v), None);
}

/// A form over the cap loses it when read, as when made.
#[test]
fn caps_apply_when_reading_too() {
    let huge = serde_json::json!({ "html": "a".repeat(MAX_FORM_BYTES + 10) });
    assert_eq!(Rich::from_json(&huge), None);
}

#[test]
fn checked_keeps_what_passes_and_trims_the_rest() {
    let ok = Rich::new(Some("<b>a</b>".into()), None).unwrap();
    assert_eq!(ok.clone().checked(), Some(ok));
    let built = Rich {
        html: Some("x".repeat(MAX_FORM_BYTES + 1).into()),
        rtf: Some("{\\rtf1 a}".into()),
    };
    let c = built.checked().unwrap();
    assert!(c.html.is_none() && c.rtf.is_some());
    let none = Rich {
        html: Some("  ".into()),
        rtf: None,
    };
    assert_eq!(none.checked(), None);
}

#[test]
fn it_counts_bytes_and_drops_the_rtf() {
    let r = Rich::new(Some("<i>a</i>".into()), Some("{\\rtf1 a}".into())).unwrap();
    assert_eq!(r.bytes(), 8 + 9);
    let h = r.without_rtf().unwrap();
    assert_eq!(
        (h.html.as_deref(), h.rtf.as_deref()),
        (Some("<i>a</i>"), None)
    );
    let only_rtf = Rich::new(None, Some("{\\rtf1 a}".into())).unwrap();
    assert_eq!(only_rtf.without_rtf(), None);
}
