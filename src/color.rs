//! Colours (#219): which texts are one colour, and the same colour written as HEX, RGB or HSL.
//!
//! Everything here is plain text work, shared by the History rows, the pop-up, the tray menu and
//! the detail panel (one parser, not one per screen). A text is a colour only when the *whole*
//! item is one: `#fff`, `#3999D8CC`, `rgb(57, 153, 216)`, `rgba(57 153 216 / 80%)` or
//! `hsl(204, 67%, 54%)`. Text that merely contains one gets nothing. Two more spellings are off
//! until Settings → Types turns them on, because they would take ordinary words and numbers
//! for colours: hex without the `#` (`3999d8`) and the CSS colour names (`tan`, `red`).
//!
//! `#123` is a colour here (it is `#112233`, as the web reads it), and so is an issue number
//! like it. That costs a swatch, nothing more: Enter still pastes the text as it was copied.

/// A colour with its opacity, each part 0 to 255 (`a` 255 is opaque). The red, green and blue
/// are not multiplied by `a`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn is_opaque(self) -> bool {
        self.a == 255
    }

    /// For painting: egui keeps colours premultiplied, this does that.
    pub fn to_color32(self) -> eframe::egui::Color32 {
        eframe::egui::Color32::from_rgba_unmultiplied(self.r, self.g, self.b, self.a)
    }
}

/// The ways to write a colour that ClipCraft can copy it as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// `#3999D8`, or `#3999D8CC` with some transparency.
    Hex,
    /// `rgb(57, 153, 216)`, or `rgba(57, 153, 216, 0.8)`.
    Rgb,
    /// `hsl(204, 67%, 54%)`, or `hsla(204, 67%, 54%, 0.8)`.
    Hsl,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::Hex, Format::Rgb, Format::Hsl];

    /// The name on a button: the same in every language, like a key name.
    pub fn label(self) -> &'static str {
        match self {
            Format::Hex => "HEX",
            Format::Rgb => "RGB",
            Format::Hsl => "HSL",
        }
    }

    /// The colour written in this format.
    pub fn write(self, c: Rgba) -> String {
        match self {
            Format::Hex => hex(c),
            Format::Rgb => rgb(c),
            Format::Hsl => hsl(c),
        }
    }
}

/// The spellings that are off by default (Settings → Types).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `3999d8` and `3999d8cc`: six or eight hex digits with no `#`.
    pub bare_hex: bool,
    /// `red`, `rebeccapurple`, `transparent`: the CSS colour names.
    pub names: bool,
}

/// The longest text read as a colour: far more than any colour takes, and it keeps a large
/// copy from being looked at character by character.
const MAX_LEN: usize = 80;

/// Read `text` as one colour, or None when it is not one. Spaces around it and any case are
/// fine; a line break, text around it or an unknown function are not.
pub fn parse(text: &str, opts: Options) -> Option<Rgba> {
    let t = text.trim();
    if t.is_empty() || t.len() > MAX_LEN || t.chars().any(char::is_control) {
        return None;
    }
    if let Some(digits) = t.strip_prefix('#') {
        return parse_hex(digits);
    }
    if t.ends_with(')') {
        return parse_function(t);
    }
    if opts.bare_hex && matches!(t.len(), 6 | 8) {
        return parse_hex(t);
    }
    if opts.names {
        return named(t);
    }
    None
}

/// `rgb`, `rrggbb`, `rgba` or `rrggbbaa` (the digits after a `#`).
fn parse_hex(d: &str) -> Option<Rgba> {
    if !matches!(d.len(), 3 | 4 | 6 | 8) || !d.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v: Vec<u8> = d
        .bytes()
        .map(|b| (b as char).to_digit(16).unwrap_or(0) as u8)
        .collect();
    let (r, g, b, a) = if v.len() <= 4 {
        // One digit stands for two of the same: `f` is `ff`.
        let one = |i: usize| v.get(i).map_or(255, |x| x * 17);
        (one(0), one(1), one(2), one(3))
    } else {
        let pair = |i: usize| v.get(i).map_or(255, |x| x * 16 + v[i + 1]);
        (pair(0), pair(2), pair(4), pair(6))
    };
    Some(Rgba { r, g, b, a })
}

/// A decimal number, no exponent: `57`, `-3`, `+.5`, `80.25`.
fn number(s: &str) -> Option<f64> {
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    let mut dots = 0;
    let mut digits = 0;
    for c in body.chars() {
        match c {
            '0'..='9' => digits += 1,
            '.' => dots += 1,
            _ => return None,
        }
    }
    if digits == 0 || dots > 1 {
        return None;
    }
    s.parse().ok()
}

/// A number or a percentage: (value, was a percentage).
fn number_or_percent(s: &str) -> Option<(f64, bool)> {
    match s.strip_suffix('%') {
        Some(n) => Some((number(n)?, true)),
        None => Some((number(s)?, false)),
    }
}

/// A red, green or blue: 0 to 255, or 0% to 100%; out of range is clamped.
fn channel(s: &str) -> Option<u8> {
    let (v, percent) = number_or_percent(s)?;
    let v = if percent { v * 2.55 } else { v };
    Some(v.clamp(0.0, 255.0).round() as u8)
}

/// An opacity: 0 to 1, or 0% to 100%; out of range is clamped.
fn alpha(s: &str) -> Option<u8> {
    let (v, percent) = number_or_percent(s)?;
    let v = if percent { v / 100.0 } else { v };
    Some((v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// A hue as an angle in degrees, 0 up to 360: a plain number, or one with `deg`, `grad`,
/// `rad` or `turn`.
fn hue(s: &str) -> Option<f64> {
    let lower = s.to_ascii_lowercase();
    let (n, per_turn) = if let Some(n) = lower.strip_suffix("deg") {
        (n, 360.0)
    } else if let Some(n) = lower.strip_suffix("grad") {
        (n, 400.0)
    } else if let Some(n) = lower.strip_suffix("rad") {
        (n, std::f64::consts::TAU)
    } else if let Some(n) = lower.strip_suffix("turn") {
        (n, 1.0)
    } else {
        (lower.as_str(), 360.0)
    };
    Some((number(n)? / per_turn * 360.0).rem_euclid(360.0))
}

/// A saturation or lightness: a percentage, clamped to 0 to 100, as a fraction.
fn percent(s: &str) -> Option<f64> {
    let (v, is_percent) = number_or_percent(s)?;
    is_percent.then(|| v.clamp(0.0, 100.0) / 100.0)
}

/// The three values and the opacity inside the brackets, in either syntax: `57, 153, 216, 0.8`
/// (commas; the fourth is the opacity) or `57 153 216 / 80%` (spaces; opacity after a slash).
/// The two are not mixed.
fn arguments(inner: &str) -> Option<([&str; 3], Option<&str>)> {
    fn one(s: &str) -> Option<&str> {
        let s = s.trim();
        (!s.is_empty() && !s.contains(char::is_whitespace)).then_some(s)
    }
    if inner.contains(',') {
        if inner.contains('/') {
            return None;
        }
        let mut parts = inner.split(',');
        let three = [
            one(parts.next()?)?,
            one(parts.next()?)?,
            one(parts.next()?)?,
        ];
        let a = match parts.next() {
            Some(s) => Some(one(s)?),
            None => None,
        };
        return parts.next().is_none().then_some((three, a));
    }
    let (values, a) = match inner.split_once('/') {
        Some((v, a)) => (v, Some(one(a)?)),
        None => (inner, None),
    };
    let mut parts = values.split_whitespace();
    let three = [parts.next()?, parts.next()?, parts.next()?];
    parts.next().is_none().then_some((three, a))
}

/// `rgb()`, `rgba()`, `hsl()` or `hsla()` (either name takes an opacity).
fn parse_function(t: &str) -> Option<Rgba> {
    let open = t.find('(')?;
    let inner = &t[open + 1..t.len() - 1];
    if inner.contains(['(', ')']) {
        return None;
    }
    let name = t[..open].to_ascii_lowercase();
    let (v, a) = arguments(inner)?;
    let a = match a {
        Some(s) => alpha(s)?,
        None => 255,
    };
    match name.as_str() {
        "rgb" | "rgba" => Some(Rgba {
            r: channel(v[0])?,
            g: channel(v[1])?,
            b: channel(v[2])?,
            a,
        }),
        "hsl" | "hsla" => {
            let (r, g, b) = hsl_to_rgb(hue(v[0])?, percent(v[1])?, percent(v[2])?);
            Some(Rgba { r, g, b, a })
        }
        _ => None,
    }
}

/// Hue in degrees (0 up to 360), saturation and lightness (0 to 1) to red, green, blue.
fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to(r), to(g), to(b))
}

/// Red, green, blue to hue in degrees (0 up to 360), saturation and lightness (0 to 1).
fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s.clamp(0.0, 1.0), l)
}

/// The opacity as CSS writes it: `0.8`, as short as will read back as the same 0 to 255.
fn alpha_text(a: u8) -> String {
    for places in [2usize, 3] {
        let s = format!("{:.places$}", a as f64 / 255.0);
        let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        let s = if s.is_empty() { "0".to_string() } else { s };
        if alpha(&s) == Some(a) {
            return s;
        }
    }
    format!("{:.3}", a as f64 / 255.0)
}

/// `#3999D8`, or `#3999D8CC` when it is not opaque.
pub fn hex(c: Rgba) -> String {
    if c.is_opaque() {
        format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
    } else {
        format!("#{:02X}{:02X}{:02X}{:02X}", c.r, c.g, c.b, c.a)
    }
}

/// `rgb(57, 153, 216)`, or `rgba(57, 153, 216, 0.8)` when it is not opaque.
pub fn rgb(c: Rgba) -> String {
    if c.is_opaque() {
        format!("rgb({}, {}, {})", c.r, c.g, c.b)
    } else {
        format!("rgba({}, {}, {}, {})", c.r, c.g, c.b, alpha_text(c.a))
    }
}

/// `hsl(204, 67%, 54%)`, or `hsla(204, 67%, 54%, 0.8)` when it is not opaque. Hue, saturation
/// and lightness are whole numbers, so converting back can differ from the original by a few
/// steps in one of red, green and blue; HEX and RGB are exact.
pub fn hsl(c: Rgba) -> String {
    let (h, s, l) = rgb_to_hsl(c.r, c.g, c.b);
    let h = (h.round() as u32) % 360;
    let (s, l) = ((s * 100.0).round(), (l * 100.0).round());
    if c.is_opaque() {
        format!("hsl({h}, {s}%, {l}%)")
    } else {
        format!("hsla({h}, {s}%, {l}%, {})", alpha_text(c.a))
    }
}

/// The CSS colour names, sorted (the lookup is a binary search), with their RGB.
const NAMES: &[(&str, u32)] = &[
    ("aliceblue", 0xf0f8ff),
    ("antiquewhite", 0xfaebd7),
    ("aqua", 0x00ffff),
    ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff),
    ("beige", 0xf5f5dc),
    ("bisque", 0xffe4c4),
    ("black", 0x000000),
    ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2),
    ("brown", 0xa52a2a),
    ("burlywood", 0xdeb887),
    ("cadetblue", 0x5f9ea0),
    ("chartreuse", 0x7fff00),
    ("chocolate", 0xd2691e),
    ("coral", 0xff7f50),
    ("cornflowerblue", 0x6495ed),
    ("cornsilk", 0xfff8dc),
    ("crimson", 0xdc143c),
    ("cyan", 0x00ffff),
    ("darkblue", 0x00008b),
    ("darkcyan", 0x008b8b),
    ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xa9a9a9),
    ("darkkhaki", 0xbdb76b),
    ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f),
    ("darkorange", 0xff8c00),
    ("darkorchid", 0x9932cc),
    ("darkred", 0x8b0000),
    ("darksalmon", 0xe9967a),
    ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f),
    ("darkslategrey", 0x2f4f4f),
    ("darkturquoise", 0x00ced1),
    ("darkviolet", 0x9400d3),
    ("deeppink", 0xff1493),
    ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969),
    ("dimgrey", 0x696969),
    ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0),
    ("forestgreen", 0x228b22),
    ("fuchsia", 0xff00ff),
    ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff),
    ("gold", 0xffd700),
    ("goldenrod", 0xdaa520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xadff2f),
    ("grey", 0x808080),
    ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4),
    ("indianred", 0xcd5c5c),
    ("indigo", 0x4b0082),
    ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5),
    ("lawngreen", 0x7cfc00),
    ("lemonchiffon", 0xfffacd),
    ("lightblue", 0xadd8e6),
    ("lightcoral", 0xf08080),
    ("lightcyan", 0xe0ffff),
    ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3),
    ("lightgreen", 0x90ee90),
    ("lightgrey", 0xd3d3d3),
    ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a),
    ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa),
    ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de),
    ("lightyellow", 0xffffe0),
    ("lime", 0x00ff00),
    ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6),
    ("magenta", 0xff00ff),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa),
    ("mediumblue", 0x0000cd),
    ("mediumorchid", 0xba55d3),
    ("mediumpurple", 0x9370db),
    ("mediumseagreen", 0x3cb371),
    ("mediumslateblue", 0x7b68ee),
    ("mediumspringgreen", 0x00fa9a),
    ("mediumturquoise", 0x48d1cc),
    ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1),
    ("moccasin", 0xffe4b5),
    ("navajowhite", 0xffdead),
    ("navy", 0x000080),
    ("oldlace", 0xfdf5e6),
    ("olive", 0x808000),
    ("olivedrab", 0x6b8e23),
    ("orange", 0xffa500),
    ("orangered", 0xff4500),
    ("orchid", 0xda70d6),
    ("palegoldenrod", 0xeee8aa),
    ("palegreen", 0x98fb98),
    ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xdb7093),
    ("papayawhip", 0xffefd5),
    ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f),
    ("pink", 0xffc0cb),
    ("plum", 0xdda0dd),
    ("powderblue", 0xb0e0e6),
    ("purple", 0x800080),
    ("rebeccapurple", 0x663399),
    ("red", 0xff0000),
    ("rosybrown", 0xbc8f8f),
    ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513),
    ("salmon", 0xfa8072),
    ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57),
    ("seashell", 0xfff5ee),
    ("sienna", 0xa0522d),
    ("silver", 0xc0c0c0),
    ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd),
    ("slategray", 0x708090),
    ("slategrey", 0x708090),
    ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f),
    ("steelblue", 0x4682b4),
    ("tan", 0xd2b48c),
    ("teal", 0x008080),
    ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347),
    ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee),
    ("wheat", 0xf5deb3),
    ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
];

/// A CSS colour name (any case), or `transparent`.
fn named(t: &str) -> Option<Rgba> {
    let name = t.to_ascii_lowercase();
    if name == "transparent" {
        return Some(Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        });
    }
    let i = NAMES
        .binary_search_by_key(&name.as_str(), |(n, _)| n)
        .ok()?;
    let v = NAMES[i].1;
    Some(Rgba::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// The size of a square of the checkerboard behind a see-through colour, for a swatch `side`
/// points wide: four across, never under 3.
pub fn checker_cell(side: f32) -> f32 {
    (side / 4.0).floor().max(3.0)
}

/// The two greys of the checkerboard: a see-through colour is told from a pale one by it.
pub const CHECKER: [u8; 2] = [255, 204];

/// What shows at a pixel of a swatch: the colour over the checkerboard, squares `cell` wide.
/// Opaque colours are themselves. Used where a picture is built from pixels (the tray menu).
pub fn over_checker(c: Rgba, x: u32, y: u32, cell: u32) -> [u8; 3] {
    if c.is_opaque() {
        return [c.r, c.g, c.b];
    }
    let cell = cell.max(1);
    let back = CHECKER[((x / cell + y / cell) % 2) as usize];
    let a = c.a as u32;
    let mix = |fg: u8| ((fg as u32 * a + back as u32 * (255 - a) + 127) / 255) as u8;
    [mix(c.r), mix(c.g), mix(c.b)]
}

#[cfg(test)]
mod tests {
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
}
