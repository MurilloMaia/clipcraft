//! The appearance choices `settings.json` stores: the colour theme, the accent, the backdrop and
//! the density. Data only: the colours they stand for (`Pal`, the accent's `tokens`) are in the
//! app, beside egui.

// ------------------------------------------------------------------ colour themes

/// Settings → Appearance → Theme, beside `ThemeChoice` (System / Light / Dark). Stored as
/// `color_theme` in settings.json (new in 0.6; older files lack it and get `Default`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize)]
pub enum ColorTheme {
    /// The Light and Dark themes (and System), with the chosen accent.
    #[default]
    Default,
    Midnight,
    Sepia,
    Forest,
    HighContrast,
}

impl ColorTheme {
    /// None: follows `ThemeChoice` (System / Light / Dark). Some(dark): the theme's fixed base.
    pub fn base_dark(self) -> Option<bool> {
        match self {
            ColorTheme::Default => None,
            ColorTheme::Sepia => Some(false),
            ColorTheme::Midnight | ColorTheme::Forest | ColorTheme::HighContrast => Some(true),
        }
    }

    /// The optional themes bring their own accent; the accent picker applies to Default only.
    pub fn own_accent(self) -> bool {
        self != ColorTheme::Default
    }

    /// Glow, glass panels and the background grid: drawn in every theme but High contrast.
    pub fn draws_effects(self) -> bool {
        self != ColorTheme::HighContrast
    }

    /// The name stored in settings.json.
    fn from_stored(s: &str) -> Option<ColorTheme> {
        match s {
            "Default" => Some(ColorTheme::Default),
            "Midnight" => Some(ColorTheme::Midnight),
            "Sepia" => Some(ColorTheme::Sepia),
            "Forest" => Some(ColorTheme::Forest),
            "HighContrast" => Some(ColorTheme::HighContrast),
            _ => None,
        }
    }
}

/// `color_theme` as read from settings.json: an unknown name (a theme of a later version) or a
/// value of the wrong type reads as `Default` instead of failing, because one field that fails
/// to read makes `Store::load` drop the whole file back to the defaults (spec §3.3).
pub fn lenient_color_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ColorTheme, D::Error> {
    use serde::Deserialize as _;
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_str()
        .and_then(ColorTheme::from_stored)
        .unwrap_or_default())
}

// ------------------------------------------------------------------ appearance preferences

/// Accent colors offered in Settings → Appearance (for the Default colour theme only).
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Accent {
    Coral,
    Cyan,
    Blue,
    Violet,
    Emerald,
    Amber,
    Rose,
}

impl Accent {
    pub const ALL: [Accent; 7] = [
        Accent::Coral,
        Accent::Cyan,
        Accent::Blue,
        Accent::Violet,
        Accent::Emerald,
        Accent::Amber,
        Accent::Rose,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Accent::Coral => clipcraft_i18n::t("Coral"),
            Accent::Cyan => clipcraft_i18n::t("Cyan"),
            Accent::Blue => clipcraft_i18n::t("Blue"),
            Accent::Violet => clipcraft_i18n::t("Violet"),
            Accent::Emerald => clipcraft_i18n::t("Emerald"),
            Accent::Amber => clipcraft_i18n::t("Amber"),
            Accent::Rose => clipcraft_i18n::t("Rose"),
        }
    }

    /// Fill, text on the fill, accent text and the selected-row fill, as `0xRRGGBB`, in the Light
    /// (`dark` false) or the Dark theme: `ACCENTS` in `docs/wireframes/tools/tokens.py` (spec
    /// §2.6). Blue is Slate's own: its two sets equal the Light and Dark themes' columns. The app
    /// turns them into egui colours (`theme::AccentColors`).
    pub fn rgb(self, dark: bool) -> [u32; 4] {
        match (self, dark) {
            (Accent::Coral, false) => [0xB83F2F, 0xFFFFFF, 0xAE3A2E, 0xF8E4E0],
            (Accent::Coral, true) => [0xF08070, 0x2A1410, 0xFF9A8D, 0x4A2926],
            (Accent::Cyan, false) => [0x006BA1, 0xFFFFFF, 0x006091, 0xDBEAF2],
            (Accent::Cyan, true) => [0x22E4FF, 0x041B1F, 0x3DE7FF, 0x183941],
            (Accent::Blue, false) => [0x1F5FD0, 0xFFFFFF, 0x1B55BD, 0xDCE8FB],
            (Accent::Blue, true) => [0x7DB0FF, 0x0B1626, 0x8CBBFF, 0x293346],
            (Accent::Violet, false) => [0x6247EB, 0xFFFFFF, 0x5840D4, 0xE9E5FC],
            (Accent::Violet, true) => [0xB59CFF, 0x16131F, 0xBEA8FF, 0x333046],
            (Accent::Emerald, false) => [0x0B7449, 0xFFFFFF, 0x0A6842, 0xDDECE6],
            (Accent::Emerald, true) => [0x3DF5A0, 0x071D13, 0x54F6AB, 0x1B372F],
            (Accent::Amber, false) => [0x8B5B00, 0xFFFFFF, 0x7D5200, 0xEFE8DB],
            (Accent::Amber, true) => [0xFFC24A, 0x1F1709, 0xFFC960, 0x3B3324],
            (Accent::Rose, false) => [0xBF285D, 0xFFFFFF, 0xAC2454, 0xF6E1E8],
            (Accent::Rose, true) => [0xFF7AA8, 0x1F0F14, 0xFF8AB2, 0x452C39],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Backdrop {
    /// The background grid, drifting slowly.
    Animated,
    /// The grid, standing still.
    Still,
    /// The window colour only.
    Plain,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Density {
    Compact,
    Comfortable,
    Spacious,
}
