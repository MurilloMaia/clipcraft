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
//!
//! Japanese, Chinese, Korean and the other scripts the bundled fonts lack are drawn with the
//! system's own fonts (#266), found on demand by `egui_system_font_provider`. ClipCraft installs
//! that provider itself, rather than eframe's, so that the Han characters take the forms of the
//! language chosen in ClipCraft: a Japanese window draws 直 the Japanese way even on a computer
//! set to Chinese. [`follow_language`] keeps it on the language in force.

use crate::i18n::Language;
use crate::sync::LockExt;
use eframe::egui::{
    self, FontData, FontDefinitions, FontFamily, FontTweak, epaint::text::FontProvider,
};
use std::sync::{Arc, Mutex};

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

/// Noto Emoji (monochrome, Regular), cut down to the emoji of the pop-up's Symbols tab by
/// scripts/make-symbol-fonts.sh (#428). egui draws outlines in one colour; it cannot draw a colour
/// emoji font (COLR or bitmaps), on any system, so the grid shows these in the text colour and
/// the app that gets the paste draws its own, in colour.
const EMOJI_FONT: (&str, &[u8]) = (
    "clipcraft-emoji",
    include_bytes!("../../../assets/fonts/symbols-emoji.ttf"),
);

/// The family the Symbols tab draws emoji with: the emoji font, then the symbol subsets.
pub const EMOJI: &str = "clipcraft-emoji";
/// The family it draws plain symbols with: the same fonts as `Proportional` and always the symbol
/// subsets, also on macOS, whose own fallback fonts draw other shapes (and egui reads none).
pub const SYMBOLS: &str = "clipcraft-symbols";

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
    let egui_tail = tail.clone();
    let mut subsets = Vec::new();
    for (name, bytes) in SYMBOL_FONTS {
        // DejaVu and Noto draw a little larger than Ubuntu Light.
        let data = FontData::from_static(bytes).tweak(FontTweak {
            scale: 0.9,
            ..Default::default()
        });
        defs.font_data.insert((*name).to_owned(), Arc::new(data));
        subsets.push((*name).to_owned());
        if symbols {
            defs.families
                .entry(FontFamily::Monospace)
                .or_default()
                .push((*name).to_owned());
            tail.push((*name).to_owned());
        }
    }
    // The Symbols tab (#428) never leans on a system's fallback fonts.
    let (emoji_name, emoji_bytes) = EMOJI_FONT;
    defs.font_data.insert(
        emoji_name.to_owned(),
        Arc::new(FontData::from_static(emoji_bytes)),
    );
    let mut symbol_list = vec!["inter-regular".to_owned()];
    symbol_list.extend(egui_tail);
    symbol_list.extend(subsets);
    let mut emoji_list = vec![emoji_name.to_owned()];
    emoji_list.extend(symbol_list.iter().cloned());
    defs.families
        .insert(FontFamily::Name(SYMBOLS.into()), symbol_list);
    defs.families
        .insert(FontFamily::Name(EMOJI.into()), emoji_list);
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

/// The font for a character of the Symbols tab, `emoji` for the emoji groups.
pub fn grid_font(size: f32, emoji: bool) -> eframe::egui::FontId {
    let family = if emoji { EMOJI } else { SYMBOLS };
    eframe::egui::FontId::new(size, FontFamily::Name(family.into()))
}

/// The fonts as this system installs them.
pub fn for_this_system() -> FontDefinitions {
    definitions(!cfg!(target_os = "macos"))
}

/// The language whose Han forms the system fonts are picked for: Japanese or Chinese when the
/// app is in one of them, and the system's own locale (`None`) otherwise, so that a Japanese
/// computer with ClipCraft in English still draws Japanese forms.
pub fn han_locale(lang: Language) -> Option<&'static str> {
    match lang {
        Language::Japanese => Some("ja"),
        Language::ChineseSimplified => Some("zh-Hans"),
        _ => None,
    }
}

/// The system font provider for `locale`, made once per locale and shared: making one lists
/// every installed font, on a thread of its own.
fn system_fonts(locale: Option<&'static str>) -> Arc<dyn FontProvider> {
    type Made = Vec<(Option<&'static str>, Arc<dyn FontProvider>)>;
    static MADE: Mutex<Made> = Mutex::new(Vec::new());
    let mut made = MADE.lock_or_recover();
    if let Some((_, p)) = made.iter().find(|(l, _)| *l == locale) {
        return Arc::clone(p);
    }
    let p: Arc<dyn FontProvider> =
        Arc::new(egui_system_font_provider::SystemFontProvider::new().with_locale(locale));
    made.push((locale, Arc::clone(&p)));
    p
}

/// Point the context's system font provider at the language in force, if it is not already.
/// Cheap when nothing changed, so the window calls it every frame.
pub fn follow_language(ctx: &egui::Context) {
    let want = han_locale(crate::i18n::current_language());
    let id = egui::Id::unique("clipcraft-system-fonts-locale");
    if ctx.data(|d| d.get_temp::<Option<&'static str>>(id)) != Some(want) {
        ctx.set_font_providers(vec![system_fonts(want)]);
        ctx.data_mut(|d| d.insert_temp(id, want));
    }
}

#[cfg(test)]
mod tests;
