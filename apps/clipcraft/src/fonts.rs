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
mod tests;
