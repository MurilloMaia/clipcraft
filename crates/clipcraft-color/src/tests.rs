use super::*;

const ALL: Options = Options {
    bare_hex: true,
    names: true,
};

fn p(t: &str) -> Option<Rgba> {
    parse(t, Options::default())
}

fn c(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

#[test]
fn every_hex_length() {
    assert_eq!(p("#fff"), Some(c(255, 255, 255, 255)));
    assert_eq!(p("#39d"), Some(c(0x33, 0x99, 0xdd, 255)));
    assert_eq!(p("#39d8"), Some(c(0x33, 0x99, 0xdd, 0x88)));
    assert_eq!(p("#3999D8"), Some(c(57, 153, 216, 255)));
    assert_eq!(p("#3999D8CC"), Some(c(57, 153, 216, 204)));
    assert_eq!(p("#00000000"), Some(c(0, 0, 0, 0)));
    // Any case, and spaces or a line break around it.
    assert_eq!(p("  #3999d8cc\n"), p("#3999D8CC"));
    assert_eq!(p("#AbCdEf"), Some(c(0xab, 0xcd, 0xef, 255)));
}

#[test]
fn hex_that_is_not_a_colour() {
    for t in [
        "",
        "#",
        "#1",
        "#12",
        "#12345",
        "#1234567",
        "#123456789",
        "#ggg",
        "#12 34 56",
        "# 123",
        "##123",
        "#12345g",
        "#３９９９D8",
        "3999D8",
        "x#fff",
        "#fff;",
        "#fff #000",
        "color: #fff",
    ] {
        assert_eq!(p(t), None, "{t:?}");
    }
}

/// #123 is read as the colour #112233, as the web does. That is the issue's rule (`#rgb`), and
/// the price of it: issue numbers of three or four digits get a swatch. Longer ones and any
/// text around them do not.
#[test]
fn short_numbers_with_a_hash_are_colours_by_the_rule() {
    assert_eq!(p("#123"), Some(c(0x11, 0x22, 0x33, 255)));
    assert_eq!(p("#1234"), Some(c(0x11, 0x22, 0x33, 0x44)));
    for t in [
        "#12",
        "#12345",
        "fixes #123",
        "#123, #456",
        "Closes #219",
        "#hashtag",
        "#1 priority",
    ] {
        assert_eq!(p(t), None, "{t:?}");
    }
}

#[test]
fn rgb_in_both_syntaxes() {
    for t in [
        "rgb(57, 153, 216)",
        "rgb(57,153,216)",
        "rgb( 57 , 153 , 216 )",
        "RGB(57, 153, 216)",
        "rgb(57 153 216)",
        "rgb(  57   153   216  )",
        "rgb(22.35% 60% 84.7%)",
        "rgb(57.4, 152.6, 216.2)",
        "rgb(+57, 153, 216.)",
        "rgba(57, 153, 216, 1)",
        "rgba(57 153 216 / 100%)",
        "rgb(57 153 216 / 1)",
    ] {
        assert_eq!(p(t), Some(c(57, 153, 216, 255)), "{t:?}");
    }
    for t in [
        "rgba(57, 153, 216, 0.8)",
        "rgba(57 153 216 / 80%)",
        "rgb(57 153 216 / 0.8)",
        "rgb(57 153 216/.8)",
        "RGBA(57,153,216,80%)",
        "rgb(57, 153, 216, 0.8)",
    ] {
        assert_eq!(p(t), Some(c(57, 153, 216, 204)), "{t:?}");
    }
}

#[test]
fn values_are_clamped() {
    assert_eq!(p("rgb(300, -20, 256)"), Some(c(255, 0, 255, 255)));
    assert_eq!(p("rgb(150% -5% 100%)"), Some(c(255, 0, 255, 255)));
    assert_eq!(p("rgba(1, 2, 3, 7)"), Some(c(1, 2, 3, 255)));
    assert_eq!(p("rgba(1, 2, 3, -1)"), Some(c(1, 2, 3, 0)));
    assert_eq!(p("rgba(1, 2, 3, 250%)"), Some(c(1, 2, 3, 255)));
    assert_eq!(p("hsl(120, 150%, 50%)"), p("hsl(120, 100%, 50%)"));
    assert_eq!(p("hsl(120, -9%, 50%)"), p("hsl(120, 0%, 50%)"));
    assert_eq!(p("hsl(0, 100%, 200%)"), Some(c(255, 255, 255, 255)));
}

#[test]
fn rgb_that_is_not_a_colour() {
    for t in [
        "rgb()",
        "rgb(1, 2)",
        "rgb(1 2)",
        "rgb(1, 2, 3, 4, 5)",
        "rgb(1 2 3 4)",
        "rgb(1, 2 3)",
        "rgb(1 2 3, 4)",
        "rgb(1, 2, 3 / 0.5)",
        "rgb(1 2 3 / 0.5 / 0.2)",
        "rgb(1 2 3 /)",
        "rgb(1, 2, )",
        "rgb(a, b, c)",
        "rgb(1e2, 2, 3)",
        "rgb(1..5, 2, 3)",
        "rgb(--1, 2, 3)",
        "rgb(1, 2, 3",
        "rgb 1, 2, 3)",
        "rgb (1, 2, 3)",
        "rgb(1, 2, 3))",
        "rgb((1), 2, 3)",
        "rgb(1, 2, 3) rgb(1, 2, 3)",
        "foo(1, 2, 3)",
        "rgbx(1, 2, 3)",
        "color(1, 2, 3)",
        "rgb(inf, nan, 1)",
        "rgb(1, 2, 3)x",
        "(1, 2, 3)",
        "1, 2, 3",
        "rgb(1, 2, 3)\nrgb(4, 5, 6)",
    ] {
        assert_eq!(p(t), None, "{t:?}");
    }
}

#[test]
fn hsl_in_both_syntaxes() {
    for t in [
        "hsl(204, 67%, 54%)",
        "hsl(204,67%,54%)",
        "HSL(204deg 67% 54%)",
        "hsl(204 67% 54%)",
        "hsla(204, 67%, 54%, 1)",
        "hsl(564, 67%, 54%)",
        "hsl(-156, 67%, 54%)",
        "hsl(0.5666667turn 67% 54%)",
        "hsl(226.667grad 67% 54%)",
    ] {
        assert_eq!(p(t), Some(c(59, 153, 216, 255)), "{t:?}");
    }
    assert_eq!(p("hsla(204, 67%, 54%, 0.8)"), Some(c(59, 153, 216, 204)));
    assert_eq!(p("hsl(204 67% 54% / 80%)"), Some(c(59, 153, 216, 204)));
    assert_eq!(p("hsl(0, 100%, 50%)"), Some(c(255, 0, 0, 255)));
    assert_eq!(p("hsl(120, 100%, 50%)"), Some(c(0, 255, 0, 255)));
    assert_eq!(p("hsl(240, 100%, 50%)"), Some(c(0, 0, 255, 255)));
    assert_eq!(p("hsl(360, 100%, 50%)"), Some(c(255, 0, 0, 255)));
    assert_eq!(p("hsl(1.5707963rad, 100%, 50%)"), p("hsl(90, 100%, 50%)"));
    assert_eq!(p("hsl(0, 0%, 0%)"), Some(c(0, 0, 0, 255)));
    assert_eq!(p("hsl(0, 0%, 100%)"), Some(c(255, 255, 255, 255)));
}

#[test]
fn hsl_that_is_not_a_colour() {
    for t in [
        "hsl(204, 67, 54)",
        "hsl(204, 67%, 54)",
        "hsl(204, 67%)",
        "hsl(, 67%, 54%)",
        "hsl(red, 67%, 54%)",
        "hsl(204px, 67%, 54%)",
        "hsl(204 67% 54% 0.5)",
        "hsl(204, 67%, 54%, )",
        "hsl(204 67% 54% / )",
    ] {
        assert_eq!(p(t), None, "{t:?}");
    }
    // A huge number is a number; it wraps like any other angle.
    assert!(p(&format!("hsl({}, 1%, 1%)", "9".repeat(58))).is_some());
}

#[test]
fn text_around_a_colour_is_not_a_colour() {
    for t in [
        "background: #3999d8;",
        "the color is #3999D8",
        "#3999d8 and #fff",
        "rgb(1, 2, 3) is red",
        "use rgb(1, 2, 3)",
        "#3999d8\n#ffffff",
        "#3999d8\t#fff",
        "red",
        "tan",
        "3999d8",
        "decade",
        "123456",
    ] {
        assert_eq!(p(t), None, "{t:?}");
    }
}

#[test]
fn bare_hex_only_when_asked() {
    let bare = Options {
        bare_hex: true,
        names: false,
    };
    assert_eq!(p("3999d8"), None);
    assert_eq!(parse("3999d8", bare), Some(c(57, 153, 216, 255)));
    assert_eq!(parse(" 3999D8CC ", bare), Some(c(57, 153, 216, 204)));
    // Only six or eight digits: "fed", "dead" and "beef" are words.
    for t in [
        "fff", "fed", "dead", "beef", "12345", "1234567", "3999dg", "decade1",
    ] {
        assert_eq!(parse(t, bare), None, "{t:?}");
    }
    // A six-letter hex word is exactly why it is off by default.
    assert!(parse("facade", bare).is_some());
    assert_eq!(parse("facade", Options::default()), None);
    // The # forms do not depend on it.
    assert_eq!(parse("#fff", bare), p("#fff"));
}

#[test]
fn names_only_when_asked() {
    let names = Options {
        bare_hex: false,
        names: true,
    };
    assert_eq!(p("red"), None);
    assert_eq!(parse("red", names), Some(c(255, 0, 0, 255)));
    assert_eq!(
        parse(" RebeccaPurple\n", names),
        Some(c(0x66, 0x33, 0x99, 255))
    );
    assert_eq!(parse("tan", names), Some(c(0xd2, 0xb4, 0x8c, 255)));
    assert_eq!(parse("Transparent", names), Some(c(0, 0, 0, 0)));
    assert_eq!(parse("grey", names), parse("gray", names));
    for t in [
        "reddish",
        "red green",
        "red;",
        "colour",
        "",
        "blue1",
        "r e d",
        "tanned",
    ] {
        assert_eq!(parse(t, names), None, "{t:?}");
    }
    // The two switches are independent.
    assert_eq!(parse("3999d8", names), None);
    let bare = Options {
        bare_hex: true,
        names: false,
    };
    assert_eq!(parse("red", bare), None);
    // The functions do not depend on either.
    assert_eq!(parse("rgb(1, 2, 3)", ALL), Some(c(1, 2, 3, 255)));
}

#[test]
fn the_name_table_is_sorted_complete_and_right() {
    assert_eq!(NAMES.len(), 148);
    assert!(
        NAMES.windows(2).all(|w| w[0].0 < w[1].0),
        "sorted, no repeats"
    );
    for (name, v) in NAMES {
        assert!(name.bytes().all(|b| b.is_ascii_lowercase()), "{name}");
        assert!(*v <= 0xffffff, "{name}");
        assert!(named(name).is_some() && named(&name.to_uppercase()).is_some());
    }
    for (name, want) in [
        ("black", "#000000"),
        ("white", "#FFFFFF"),
        ("red", "#FF0000"),
        ("lime", "#00FF00"),
        ("blue", "#0000FF"),
        ("gray", "#808080"),
        ("silver", "#C0C0C0"),
        ("orange", "#FFA500"),
        ("navy", "#000080"),
        ("rebeccapurple", "#663399"),
        ("yellowgreen", "#9ACD32"),
        ("aliceblue", "#F0F8FF"),
    ] {
        assert_eq!(hex(named(name).unwrap()), want, "{name}");
    }
}

#[test]
fn writing_a_colour() {
    let col = c(57, 153, 216, 255);
    assert_eq!(hex(col), "#3999D8");
    assert_eq!(rgb(col), "rgb(57, 153, 216)");
    assert_eq!(hsl(col), "hsl(204, 67%, 54%)");
    let see = c(57, 153, 216, 204);
    assert_eq!(hex(see), "#3999D8CC");
    assert_eq!(rgb(see), "rgba(57, 153, 216, 0.8)");
    assert_eq!(hsl(see), "hsla(204, 67%, 54%, 0.8)");
    assert_eq!(hex(c(0, 0, 0, 0)), "#00000000");
    assert_eq!(rgb(c(0, 0, 0, 0)), "rgba(0, 0, 0, 0)");
    assert_eq!(rgb(c(1, 2, 3, 128)), "rgba(1, 2, 3, 0.5)");
    assert_eq!(rgb(c(1, 2, 3, 1)), "rgba(1, 2, 3, 0.004)");
    assert_eq!(hsl(c(0, 0, 0, 255)), "hsl(0, 0%, 0%)");
    assert_eq!(hsl(c(255, 255, 255, 255)), "hsl(0, 0%, 100%)");
    assert_eq!(hsl(c(255, 0, 0, 255)), "hsl(0, 100%, 50%)");
    assert_eq!(hsl(c(128, 128, 128, 255)), "hsl(0, 0%, 50%)");
    assert_eq!(hsl(c(255, 0, 1, 255)), "hsl(0, 100%, 50%)");
    assert_eq!(Format::Hex.write(col), hex(col));
    assert_eq!(Format::Rgb.write(col), rgb(col));
    assert_eq!(Format::Hsl.write(col), hsl(col));
}

/// Every opacity 0 to 255 is written so that it reads back as itself.
#[test]
fn every_opacity_round_trips() {
    for a in 0..=255u8 {
        let col = c(10, 20, 30, a);
        for f in Format::ALL {
            let back = p(&f.write(col)).unwrap_or_else(|| panic!("{f:?} {a}"));
            assert_eq!(back.a, a, "{f:?} {a}: {}", f.write(col));
        }
        assert_eq!(p(&hex(col)), Some(col));
        assert_eq!(p(&rgb(col)), Some(col));
    }
}

/// HEX and RGB come back exactly; HSL, written in whole numbers, within a few steps.
#[test]
fn colours_round_trip() {
    let mut worst = 0i32;
    for r in (0..=255u16).step_by(5) {
        for g in (0..=255u16).step_by(5) {
            for b in (0..=255u16).step_by(5) {
                let col = c(r as u8, g as u8, b as u8, 255);
                assert_eq!(p(&hex(col)), Some(col));
                assert_eq!(p(&rgb(col)), Some(col));
                let back = p(&hsl(col)).unwrap();
                let d = (back.r as i32 - col.r as i32)
                    .abs()
                    .max((back.g as i32 - col.g as i32).abs())
                    .max((back.b as i32 - col.b as i32).abs());
                worst = worst.max(d);
                assert!(d <= 5, "{col:?} -> {} -> {back:?}", hsl(col));
            }
        }
    }
    assert!(worst > 0, "HSL in whole numbers is not exact");
}

#[test]
fn grays_and_primaries_come_back_in_hsl() {
    for v in [0u8, 51, 102, 128, 153, 204, 255] {
        let back = p(&hsl(c(v, v, v, 255))).unwrap();
        assert!((back.r as i32 - v as i32).abs() <= 1, "{v}");
        assert!(back.r == back.g && back.g == back.b);
    }
    for col in [
        c(255, 0, 0, 255),
        c(0, 255, 0, 255),
        c(0, 0, 255, 255),
        c(255, 255, 0, 255),
    ] {
        assert_eq!(p(&hsl(col)), Some(col));
    }
}

#[test]
fn converting_between_the_spellings() {
    let col = p("hsl(204, 67%, 54%)").unwrap();
    assert_eq!(hex(col), "#3B99D8");
    assert_eq!(rgb(p("#3999D8CC").unwrap()), "rgba(57, 153, 216, 0.8)");
    assert_eq!(hex(p("rgba(57 153 216 / 80%)").unwrap()), "#3999D8CC");
    assert_eq!(hex(p("#fff").unwrap()), "#FFFFFF");
    assert_eq!(hex(p("#f008").unwrap()), "#FF000088");
    assert_eq!(
        rgb(parse("rebeccapurple", ALL).unwrap()),
        "rgb(102, 51, 153)"
    );
}

#[test]
fn a_long_or_odd_text_is_quickly_nothing() {
    assert_eq!(p(&"f".repeat(10_000)), None);
    assert_eq!(p(&format!("#{}", "f".repeat(10_000))), None);
    assert_eq!(p(&format!("rgb({})", "1,".repeat(10_000))), None);
    assert_eq!(parse(&"a".repeat(10_000), ALL), None);
    assert_eq!(p("\u{0}"), None);
    assert_eq!(p("#fff\u{0}"), None);
    assert_eq!(p("\u{feff}#fff"), None);
}

#[test]
fn the_checkerboard_shows_through_only_when_see_through() {
    let solid = c(10, 20, 30, 255);
    assert_eq!(over_checker(solid, 0, 0, 4), [10, 20, 30]);
    assert_eq!(over_checker(solid, 5, 0, 4), [10, 20, 30]);
    let none = c(0, 0, 0, 0);
    assert_eq!(over_checker(none, 0, 0, 4), [255, 255, 255]);
    assert_eq!(over_checker(none, 4, 0, 4), [204, 204, 204]);
    assert_eq!(over_checker(none, 4, 4, 4), [255, 255, 255]);
    let half = c(0, 0, 0, 128);
    assert_eq!(over_checker(half, 0, 0, 4), [127, 127, 127]);
    assert!(checker_cell(24.0) >= 3.0 && checker_cell(2.0) == 3.0);
}
