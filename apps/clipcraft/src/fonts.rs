//! The fonts egui draws with.
//!
//! The interface font is Inter (Regular, Medium and Semi Bold, spec §2.2), built into the app on
//! every system and made by scripts/make-inter-fonts.sh. egui picks a weight by family name:
//! `FontFamily::Proportional` is Inter Regular, and `Name("inter-medium")` and
//! `Name("inter-semibold")` the other two (`theme::font` hands them out). Monospace stays egui's
//! Hack.
//!
//! egui's own fonts (Ubuntu Light, Hack) have no ⌘ ⌥ ⌃ ⌫ ⏎, no arrows in the proportional
//! font, no ✓ ✕ ⚠ ▾, and no emoji. On macOS the system font fallback finds them; on Linux the
//! system may have no font with them (a minimal Debian has none), so they drew as empty boxes
//! (#25). Small subsets of free fonts with exactly those symbols ship in assets/fonts/
//! (made by scripts/make-symbol-fonts.sh) and come last in every family, after egui's fonts.

use eframe::egui::{FontData, FontDefinitions, FontFamily, FontTweak};
use std::sync::Arc;

/// (name, file) of the symbol subsets, in the order they are tried.
const SYMBOL_FONTS: &[(&str, &[u8])] = &[
    (
        "clipcraft-symbols-dejavu",
        include_bytes!("../../../assets/fonts/symbols-dejavu.ttf"),
    ),
    (
        "clipcraft-symbols-noto2",
        include_bytes!("../../../assets/fonts/symbols-noto2.ttf"),
    ),
    (
        "clipcraft-symbols-notomath",
        include_bytes!("../../../assets/fonts/symbols-notomath.ttf"),
    ),
    (
        "clipcraft-symbols-notoemoji",
        include_bytes!("../../../assets/fonts/symbols-notoemoji.ttf"),
    ),
];

/// Family names of Inter's heavier weights (Regular is `FontFamily::Proportional`).
pub const MEDIUM: &str = "inter-medium";
pub const SEMIBOLD: &str = "inter-semibold";

/// (font name, family it heads, file) of the three Inter weights.
const INTER: &[(&str, Option<&str>, &[u8])] = &[
    (
        "inter-regular",
        None,
        include_bytes!("../../../assets/fonts/inter-regular.otf"),
    ),
    (
        MEDIUM,
        Some(MEDIUM),
        include_bytes!("../../../assets/fonts/inter-medium.otf"),
    ),
    (
        SEMIBOLD,
        Some(SEMIBOLD),
        include_bytes!("../../../assets/fonts/inter-semibold.otf"),
    ),
];

/// The app's fonts: Inter first in the proportional families (all three weights), then egui's
/// fonts, then (with `symbols`) the symbol subsets. The app passes `symbols` on Linux and
/// Windows; macOS keeps the system fallback for symbols, which already has every one and draws
/// them the way the rest of the Mac does.
pub fn definitions(symbols: bool) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut tail = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if symbols {
        for (name, bytes) in SYMBOL_FONTS {
            // DejaVu and Noto draw a little larger than Ubuntu Light.
            let data = FontData::from_static(bytes).tweak(FontTweak {
                scale: 0.9,
                ..Default::default()
            });
            defs.font_data.insert((*name).to_owned(), Arc::new(data));
            defs.families
                .entry(FontFamily::Monospace)
                .or_default()
                .push((*name).to_owned());
            tail.push((*name).to_owned());
        }
    }
    for (name, family, bytes) in INTER {
        defs.font_data
            .insert((*name).to_owned(), Arc::new(FontData::from_static(bytes)));
        let fam = match family {
            Some(f) => FontFamily::Name((*f).into()),
            None => FontFamily::Proportional,
        };
        let mut list = vec![(*name).to_owned()];
        list.extend(tail.iter().cloned());
        defs.families.insert(fam, list);
    }
    defs
}

/// The fonts as this system installs them.
pub fn for_this_system() -> FontDefinitions {
    definitions(!cfg!(target_os = "macos"))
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
                let attr: String = b[i + 2..end]
                    .iter()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                if cfg_is_test(&attr) {
                    skip = Some(0);
                    opened = false;
                }
                i = end + 1;
            } else if c == 'r'
                && matches!(next, Some('"' | '#'))
                && (i == 0 || !(b[i - 1].is_alphanumeric() || b[i - 1] == '_'))
            {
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
                while j < b.len()
                    && !(b[j] == '"' && (0..hashes).all(|k| b.get(j + 1 + k) == Some(&'#')))
                {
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
        let Some(pred) = attr.strip_prefix("cfg(").and_then(|p| p.strip_suffix(')')) else {
            return false;
        };
        if pred == "test" {
            return true;
        }
        let Some(parts) = pred.strip_prefix("all(").and_then(|p| p.strip_suffix(')')) else {
            return false;
        };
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
        if s.get(1) == Some(&'u')
            && s.get(2) == Some(&'{')
            && let Some(close) = s.iter().position(|&c| c == '}')
        {
            let hex: String = s[3..close].iter().filter(|&&c| c != '_').collect();
            return (
                u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32),
                close + 1,
            );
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

    /// The app's source files and those of the crates it uses (`crates/*/src`).
    fn source_files() -> Vec<std::path::PathBuf> {
        let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut dirs = vec![app.join("src")];
        for entry in std::fs::read_dir(app.join("../../crates")).unwrap() {
            dirs.push(entry.unwrap().path().join("src"));
        }
        let mut files = Vec::new();
        for dir in dirs {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                // A module's tests sit in its `tests.rs` (#407): test data, not text the app draws.
                if path.extension().is_some_and(|e| e == "rs")
                    && path.file_name().is_some_and(|n| n != "tests.rs")
                {
                    files.push(path);
                }
            }
        }
        files.sort();
        files
    }

    /// Every symbol the app writes in a string, in any file and either language, is in a font
    /// the app installs, in both families, without help from the system's fonts.
    #[test]
    fn every_glyph_the_app_draws_is_covered() {
        let mut fonts = Fonts::new(TextOptions::default(), definitions(true));
        let mut missing = std::collections::BTreeMap::<char, Vec<String>>::new();
        let mut checked = 0;
        for path in source_files() {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            for c in literal_chars(&std::fs::read_to_string(&path).unwrap()) {
                checked += 1;
                for font in [
                    FontId::proportional(13.0),
                    FontId::monospace(13.0),
                    medium(),
                    semibold(),
                ] {
                    if !fonts.has_glyph(&font, c) {
                        missing
                            .entry(c)
                            .or_default()
                            .push(format!("{name} ({:?})", font.family));
                    }
                }
            }
        }
        // The translations too: every letter, accent and punctuation mark of every language file
        // (Spanish ñ ¿, German ß, French œ « » and no-break spaces, ...) (#235).
        let locales = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/clipcraft-i18n/locales"
        );
        for entry in std::fs::read_dir(locales).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "yml") {
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&path).unwrap();
            let used: std::collections::BTreeSet<char> = text
                .lines()
                .filter(|l| l.starts_with('"'))
                .flat_map(str::chars)
                .filter(|c| !c.is_ascii())
                .collect();
            for c in used {
                checked += 1;
                for font in [
                    FontId::proportional(13.0),
                    FontId::monospace(13.0),
                    medium(),
                    semibold(),
                ] {
                    if !fonts.has_glyph(&font, c) {
                        missing
                            .entry(c)
                            .or_default()
                            .push(format!("clipcraft-i18n/locales/{name} ({:?})", font.family));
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
        let mut fonts = Fonts::new(TextOptions::default(), definitions(true));
        let icons = crate::icons::Icon::ALL
            .iter()
            .map(|i| i.glyph())
            .collect::<String>();
        for c in icons.chars().chain("✓▸▴▲▼←→⇤⇥↵⌦•●".chars()) {
            assert!(
                fonts.has_glyph(&FontId::proportional(13.0), c),
                "U+{:04X} {c}",
                c as u32
            );
        }
    }

    fn medium() -> FontId {
        FontId::new(13.0, FontFamily::Name(MEDIUM.into()))
    }

    fn semibold() -> FontId {
        FontId::new(13.0, FontFamily::Name(SEMIBOLD.into()))
    }

    /// Inter heads all three proportional families (on every system, macOS included), and holds
    /// every letter English and Portuguese need, and the Mac's key symbols, in each weight.
    #[test]
    fn inter_is_the_interface_font_in_three_weights() {
        for symbols in [false, true] {
            let defs = definitions(symbols);
            for (family, first) in [
                (FontFamily::Proportional, "inter-regular"),
                (FontFamily::Name(MEDIUM.into()), MEDIUM),
                (FontFamily::Name(SEMIBOLD.into()), SEMIBOLD),
            ] {
                let list = &defs.families[&family];
                assert_eq!(list[0], first, "{family:?}");
                // The fallbacks follow it: egui's own fonts, and the symbol subsets when installed.
                assert!(
                    list.iter().any(|n| n == "Ubuntu-Light"),
                    "{family:?}: {list:?}"
                );
                assert_eq!(
                    list.iter().any(|n| n.starts_with("clipcraft-symbols")),
                    symbols,
                    "{family:?}"
                );
            }
            // Monospace stays egui's Hack.
            assert_eq!(defs.families[&FontFamily::Monospace][0], "Hack");
        }
        let defs = definitions(false);
        for name in ["inter-regular", MEDIUM, SEMIBOLD] {
            let mut only = FontDefinitions::empty();
            only.font_data
                .insert(name.into(), defs.font_data[name].clone());
            only.families
                .insert(FontFamily::Proportional, vec![name.into()]);
            let mut fonts = Fonts::new(TextOptions::default(), only);
            for c in "AZaz09ãáàâçéêíóôõúüÃÇÉÓ…–—“”‘’•·×€⌘⌥⇧⌃⏎⌫←↑→↓✓⚠".chars()
            {
                assert!(
                    fonts.has_glyph(&FontId::proportional(13.0), c),
                    "{name} lacks U+{:04X} {c}",
                    c as u32
                );
            }
        }
        // The heavier weights really are other fonts (wider letters), not Regular again.
        let mut fonts = Fonts::new(TextOptions::default(), definitions(false));
        let w = |fonts: &mut Fonts, f: FontId| {
            fonts
                .with_pixels_per_point(1.0)
                .layout_no_wrap("Clipboard history".into(), f, eframe::egui::Color32::WHITE)
                .size()
                .x
        };
        let (r, m, b) = (
            w(&mut fonts, FontId::proportional(13.0)),
            w(&mut fonts, medium()),
            w(&mut fonts, semibold()),
        );
        assert!(r < m && m < b, "{r} {m} {b}");
    }

    /// Without the subsets, egui's fonts really lack them: the test above checks something.
    #[test]
    fn egui_fonts_alone_lack_the_arrows() {
        let mut fonts = Fonts::new(TextOptions::default(), FontDefinitions::default());
        assert!(!fonts.has_glyph(&FontId::proportional(13.0), '↑'));
        assert!(!fonts.has_glyph(&FontId::proportional(13.0), '⌘'));
    }
}
