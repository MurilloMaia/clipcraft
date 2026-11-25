//! The fonts egui draws with.
//!
//! egui's own fonts (Ubuntu Light, Hack) have no ⌘ ⌥ ⌃ ⌫ ⏎, no arrows in the proportional
//! font, no ✓ ✕ ⚠ ▾, and no emoji. On macOS the system font fallback finds them; on Linux the
//! system may have no font with them (a minimal Debian has none), so they drew as empty boxes
//! (#25). Small subsets of free fonts with exactly those symbols ship in assets/fonts/
//! (made by scripts/make-symbol-fonts.sh) and come last in both families, after egui's fonts.

use eframe::egui::{FontData, FontDefinitions, FontFamily, FontTweak};
use std::sync::Arc;

/// (name, file) of the symbol subsets, in the order they are tried.
const SYMBOL_FONTS: &[(&str, &[u8])] = &[
    ("clipcraft-symbols-dejavu", include_bytes!("../assets/fonts/symbols-dejavu.ttf")),
    ("clipcraft-symbols-noto2", include_bytes!("../assets/fonts/symbols-noto2.ttf")),
    ("clipcraft-symbols-notomath", include_bytes!("../assets/fonts/symbols-notomath.ttf")),
    ("clipcraft-symbols-notoemoji", include_bytes!("../assets/fonts/symbols-notoemoji.ttf")),
];

/// egui's fonts plus the symbol subsets. Installed on Linux and Windows; macOS keeps egui's fonts
/// and the system fallback, which already has every symbol and draws them the way the rest of
/// the Mac does.
pub fn with_symbols() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    for (name, bytes) in SYMBOL_FONTS {
        // DejaVu and Noto draw a little larger than Ubuntu Light.
        let data = FontData::from_static(bytes).tweak(FontTweak { scale: 0.9, ..Default::default() });
        defs.font_data.insert((*name).to_owned(), Arc::new(data));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            defs.families.entry(family).or_default().push((*name).to_owned());
        }
    }
    defs
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{
        FontId,
        epaint::text::{Fonts, TextOptions},
    };

    /// The characters outside ASCII in the string and char literals of a Rust file, written as
    /// themselves or as `\u{…}` escapes, leaving out comments and test-only items (`#[cfg(test)]`
    /// modules, functions and imports, wherever they are in the file: test data is never drawn).
    fn literal_chars(src: &str) -> Vec<char> {
        let b: Vec<char> = src.chars().collect();
        let mut out = Vec::new();
        // Inside a test-only item: Some(brace depth), or Some(0) until its body opens.
        let mut skip: Option<usize> = None;
        let mut opened = false;
        let mut i = 0;
        let mut push = |c: char, skip: &Option<usize>| {
            if skip.is_none() && !c.is_ascii() {
                out.push(c);
            }
        };
        while i < b.len() {
            let c = b[i];
            let next = b.get(i + 1).copied();
            if c == '/' && next == Some('/') {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            } else if c == '/' && next == Some('*') {
                while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            } else if c == '#' && next == Some('[') && skip.is_none() {
                // An attribute: is it `#[cfg(test)]` (or `all(…, test, …)`)?
                let end = (i..b.len()).find(|&j| b[j] == ']').unwrap_or(b.len());
                let attr: String = b[i + 2..end].iter().filter(|c| !c.is_whitespace()).collect();
                if cfg_is_test(&attr) {
                    skip = Some(0);
                    opened = false;
                }
                i = end + 1;
            } else if c == 'r' && matches!(next, Some('"' | '#')) && (i == 0 || !(b[i - 1].is_alphanumeric() || b[i - 1] == '_')) {
                // A raw string: r"…" or r#"…"# (no escapes in it).
                let mut j = i + 1;
                let mut hashes = 0;
                while b.get(j) == Some(&'#') {
                    hashes += 1;
                    j += 1;
                }
                if b.get(j) != Some(&'"') {
                    i += 1;
                    continue;
                }
                j += 1;
                while j < b.len() && !(b[j] == '"' && (0..hashes).all(|k| b.get(j + 1 + k) == Some(&'#'))) {
                    push(b[j], &skip);
                    j += 1;
                }
                i = j + 1 + hashes;
            } else if c == '"' {
                let mut j = i + 1;
                while j < b.len() && b[j] != '"' {
                    if b[j] == '\\' {
                        let (ch, len) = escape(&b[j..]);
                        if let Some(ch) = ch {
                            push(ch, &skip);
                        }
                        j += len;
                    } else {
                        push(b[j], &skip);
                        j += 1;
                    }
                }
                i = j + 1;
            } else if c == '\'' && next == Some('\\') {
                // An escaped char literal like '\n' or '\u{2318}'.
                let (ch, len) = escape(&b[i + 1..]);
                if let Some(ch) = ch {
                    push(ch, &skip);
                }
                i += 1 + len + 1;
            } else if c == '\'' && b.get(i + 2) == Some(&'\'') {
                // A char literal like '…' (not a lifetime).
                push(b[i + 1], &skip);
                i += 3;
            } else {
                // Track the extent of a test-only item: up to its `;`, or its matching `}`.
                if let Some(depth) = skip {
                    match c {
                        ';' if !opened => skip = None,
                        '{' => {
                            opened = true;
                            skip = Some(depth + 1);
                        }
                        '}' if opened => skip = if depth <= 1 { None } else { Some(depth - 1) },
                        _ => {}
                    }
                }
                i += 1;
            }
        }
        out
    }

    /// `cfg(test)`, or `cfg(all(…))` with `test` among its parts (not `not(test)`).
    fn cfg_is_test(attr: &str) -> bool {
        let Some(pred) = attr.strip_prefix("cfg(").and_then(|p| p.strip_suffix(')')) else { return false };
        if pred == "test" {
            return true;
        }
        let Some(parts) = pred.strip_prefix("all(").and_then(|p| p.strip_suffix(')')) else { return false };
        let mut depth = 0;
        let mut part = String::new();
        let mut found = false;
        for ch in parts.chars().chain([',']) {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    found |= part == "test";
                    part.clear();
                    continue;
                }
                _ => {}
            }
            part.push(ch);
        }
        found
    }

    /// The character a backslash escape stands for (None for ASCII-only ones such as `\n`), and
    /// how many characters the escape takes, from the backslash on.
    fn escape(s: &[char]) -> (Option<char>, usize) {
        if s.get(1) == Some(&'u') && s.get(2) == Some(&'{') {
            if let Some(close) = s.iter().position(|&c| c == '}') {
                let hex: String = s[3..close].iter().filter(|&&c| c != '_').collect();
                return (u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32), close + 1);
            }
        }
        (None, 2)
    }

    #[test]
    fn literal_chars_skips_comments_and_tests() {
        let src = "// ⌘ comment\nlet a = \"⌥ x\"; /* ⇧ */ let c = '✓'; let r = r#\"⏎\"#; fn f<'a>() {}\n#[cfg(test)]\nmod tests { \"日\" }";
        assert_eq!(literal_chars(src), vec!['⌥', '✓', '⏎']);
    }

    /// Code after a test module is still read, and only the test items themselves are skipped.
    #[test]
    fn literal_chars_reads_on_after_a_test_module() {
        let src = "#[cfg(test)]\nmod tests { fn f() { let x = \"日\"; if a { \"本\" } } }\nfn later() { \"→\" }\n\
                   #[cfg(test)]\nuse std::fmt; const A: &str = \"←\";\n\
                   #[cfg(all(test, target_os = \"macos\"))]\nmod mac { \"語\" }\n\
                   #[cfg(not(test))]\nfn live() { \"✕\" }\n\
                   #[cfg(test)]\nfn helper() { \"{}\"; '}'; \"⌘\" }\nfn last() { \"⚠\" }";
        assert_eq!(literal_chars(src), vec!['→', '←', '✕', '⚠']);
    }

    /// `\u{…}` escapes count, in strings and in char literals.
    #[test]
    fn literal_chars_reads_unicode_escapes() {
        let src = r#"let a = "x\u{2318}y\n"; let b = '\u{21E7}'; let c = '\n'; let d = "\u{1F_512}"; let e = '\'';"#;
        assert_eq!(literal_chars(src), vec!['⌘', '⇧', '🔒']);
    }

    /// Every symbol the app writes in a string, in any file and either language, is in a font
    /// the app installs, in both families, without help from the system's fonts.
    #[test]
    fn every_glyph_the_app_draws_is_covered() {
        let mut fonts = Fonts::new(TextOptions::default(), with_symbols());
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut missing = std::collections::BTreeMap::<char, Vec<String>>::new();
        let mut checked = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            for c in literal_chars(&std::fs::read_to_string(&path).unwrap()) {
                checked += 1;
                for font in [FontId::proportional(13.0), FontId::monospace(13.0)] {
                    if !fonts.has_glyph(&font, c) {
                        missing.entry(c).or_default().push(format!("{name} ({:?})", font.family));
                    }
                }
            }
        }
        // The symbols that once drew as boxes on Linux are among those checked.
        for c in "↑↓⌘⌥⇧⌃⏎⌫✕⚠…▾".chars() {
            assert!(fonts.has_glyph(&FontId::proportional(13.0), c), "{c}");
        }
        assert!(checked > 100, "found only {checked} characters to check");
        assert!(
            missing.is_empty(),
            "no installed font has these (add them to SYMBOLS in scripts/make-symbol-fonts.sh): {missing:?}"
        );
    }

    /// The icon glyphs of "Icons: emoji" mode too, and the symbols other screens may want.
    #[test]
    fn icon_glyphs_and_extra_symbols_are_covered() {
        let mut fonts = Fonts::new(TextOptions::default(), with_symbols());
        let icons = crate::icons::Icon::ALL.iter().map(|i| i.glyph()).collect::<String>();
        for c in icons.chars().chain("✓▸▴▲▼←→⇤⇥↵⌦•●".chars()) {
            assert!(fonts.has_glyph(&FontId::proportional(13.0), c), "U+{:04X} {c}", c as u32);
        }
    }

    /// Without the subsets, egui's fonts really lack them: the test above checks something.
    #[test]
    fn egui_fonts_alone_lack_the_arrows() {
        let mut fonts = Fonts::new(TextOptions::default(), FontDefinitions::default());
        assert!(!fonts.has_glyph(&FontId::proportional(13.0), '↑'));
        assert!(!fonts.has_glyph(&FontId::proportional(13.0), '⌘'));
    }
}
