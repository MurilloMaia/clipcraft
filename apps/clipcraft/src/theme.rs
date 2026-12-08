//! The "Slate" look (docs/specs/slate.md): design tokens, the six colour themes and seven accents,
//! the theme engine (`palette_for`), egui's own style (`apply_style`), motion and the
//! accessibility helpers. Every colour value equals `docs/wireframes/tools/tokens.py`, and a test
//! checks that it does (`contrast_tests::rust_tokens_equal_tokens_py`).
//!
//! The components themselves live in `crate::widgets`; every screen reaches its colours through
//! the token names of `Pal` (`window`, `text_primary`, `accent_fill`, …).

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Mesh, Pos2, Rect, Response, RichText, Shape,
    Stroke, StrokeKind, Vec2, epaint::Shadow, pos2, vec2,
};

// ------------------------------------------------------------------ colour themes

/// Settings → Appearance → Theme, beside `store::ThemeChoice` (System / Light / Dark). Stored as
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

// ------------------------------------------------------------------ palettes

/// Colour tokens of the current theme (spec §2.5): one field per token of
/// `docs/wireframes/tools/tokens.py`, and the glow setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pal {
    /// The theme's base is dark (Dark, Midnight, Forest, High contrast).
    pub dark: bool,
    pub theme: ColorTheme,
    /// `bg/window`
    pub window: Color32,
    /// `bg/sidebar`
    pub sidebar: Color32,
    /// `bg/surface`
    pub surface: Color32,
    /// `bg/raised`: menus, dialogs, tooltips.
    pub raised: Color32,
    /// `bg/hover`
    pub hover: Color32,
    /// `bg/selected`: an opaque fill, so glass and the grid never lower a selected row's contrast.
    pub selected: Color32,
    /// `border/subtle`: dividers and container edges only.
    pub border_subtle: Color32,
    /// `border/control`: the edge of anything you can click or type in (3:1 on every surface).
    pub border_control: Color32,
    /// `text/primary`
    pub text_primary: Color32,
    /// `text/secondary`
    pub text_secondary: Color32,
    /// `text/tertiary`
    pub text_tertiary: Color32,
    /// `accent/fill`
    pub accent_fill: Color32,
    /// `accent/on-fill`
    pub accent_on_fill: Color32,
    /// `accent/text`
    pub accent_text: Color32,
    /// `focus/ring`: keyboard focus and nothing else.
    pub focus_ring: Color32,
    /// `kind/pinned`
    pub pinned: Color32,
    /// `kind/pinned-bg`
    pub pinned_bg: Color32,
    /// `kind/temporary`
    pub temporary: Color32,
    /// `kind/temporary-bg`
    pub temporary_bg: Color32,
    /// `kind/secret`
    pub secret: Color32,
    /// `kind/secret-bg`
    pub secret_bg: Color32,
    /// `state/danger`
    pub danger: Color32,
    /// `state/danger-bg`
    pub danger_bg: Color32,
    /// `state/danger-fill`
    pub danger_fill: Color32,
    /// `state/on-danger`
    pub on_danger: Color32,
    /// `state/success`
    pub success: Color32,
    /// `state/success-bg`
    pub success_bg: Color32,
    /// `code/keyword`
    pub code_keyword: Color32,
    /// `code/string`
    pub code_string: Color32,
    /// `code/number`
    pub code_number: Color32,
    /// `code/comment`
    pub code_comment: Color32,
    /// `overlay/scrim`: behind dialogs.
    pub scrim: Color32,
    /// `shadow/color`
    pub shadow: Color32,
    /// `fx/glow`: at the theme's glow alpha, before `glow` scales it (`glow_color`).
    pub fx_glow: Color32,
    /// `fx/grid`
    pub fx_grid: Color32,
    /// `fx/grid-major`
    pub fx_grid_major: Color32,
    /// `fx/glass-sidebar`: the sidebar at "Clear" glass (`glass_fill`).
    pub fx_glass_sidebar: Color32,
    /// `fx/glass-surface`: a panel at "Clear" glass (`glass_fill`).
    pub fx_glass_surface: Color32,
    /// Settings → Appearance → Glow (0, 0.6, 1.0, 1.5); 0 in a theme that draws no effects.
    pub glow: f32,
}

/// Opaque `0xRRGGBB`.
const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// `0xRRGGBBAA`, unmultiplied (as `#RRGGBBAA` in tokens.py), never a premultiplied literal.
const fn hexa(v: u32) -> Color32 {
    Color32::from_rgba_unmultiplied_const((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// How many colour tokens a theme has (the `T` table of tokens.py without its `desktop` row,
/// which is the wireframes' backdrop only).
const N_TOKENS: usize = 38;

// The six themes, token by token in the order of `T` in docs/wireframes/tools/tokens.py
// (`Pal::tokens` names them). Hex is `0xRRGGBBAA`.
const LIGHT_HEX: [u32; N_TOKENS] = [
    0xF6F7F9FF, 0xECEEF2FF, 0xFFFFFFFF, 0xFFFFFFFF, 0xE4E7ECFF, 0xDCE8FBFF, 0xDADEE5FF, 0x737C8BFF,
    0x14181FFF, 0x414956FF, 0x566070FF, 0x1F5FD0FF, 0xFFFFFFFF, 0x1B55BDFF, 0x1F5FD0FF, 0x7D5200FF,
    0xFBF0D9FF, 0x9A430AFF, 0xFCE9DCFF, 0x5B3FD6FF, 0xECE8FCFF, 0xB4233CFF, 0xFBE6EAFF, 0xB4233CFF,
    0xFFFFFFFF, 0x0B6E45FF, 0xDFF3EAFF, 0x8A2DA8FF, 0x0B6E45FF, 0x9A430AFF, 0x566070FF, 0x14181F66,
    0x14181F2E, 0x1F5FD047, 0x14181F0A, 0x14181F17, 0xECEEF2EB, 0xFFFFFFEB,
];
const DARK_HEX: [u32; N_TOKENS] = [
    0x16181DFF, 0x111317FF, 0x1E2128FF, 0x262A33FF, 0x2A2E38FF, 0x293346FF, 0x2D323CFF, 0x7C8698FF,
    0xF1F3F7FF, 0xC2C8D2FF, 0x9DA6B5FF, 0x7DB0FFFF, 0x0B1626FF, 0x8CBBFFFF, 0x8CBBFFFF, 0xF2BE5CFF,
    0x3A2F14FF, 0xFF9D5CFF, 0x40281AFF, 0xB7A4FFFF, 0x2B2550FF, 0xFF8093FF, 0x45202AFF, 0xFF6B6BFF,
    0x2A0A10FF, 0x5FD9A3FF, 0x17382BFF, 0xD69CFFFF, 0x7BD8A8FF, 0xFFAE78FF, 0x9DA6B5FF, 0x00000099,
    0x00000073, 0x7DB0FF73, 0xFFFFFF0A, 0xFFFFFF17, 0x111317E1, 0x1E2128E1,
];
const MIDNIGHT_HEX: [u32; N_TOKENS] = [
    0x0B1020FF, 0x070A12FF, 0x121A30FF, 0x1A2440FF, 0x1C2747FF, 0x10334BFF, 0x223052FF, 0x6C82B5FF,
    0xEAF2FFFF, 0xB4C0DCFF, 0x93A1C2FF, 0x56BFD8FF, 0x04121CFF, 0x7AD7ECFF, 0x7AD7ECFF, 0xFFC24AFF,
    0x3A2D10FF, 0xFF9A57FF, 0x3F2414FF, 0xB59CFFFF, 0x261F52FF, 0xFF7A90FF, 0x451C28FF, 0xFF6B6BFF,
    0x2A0A10FF, 0x3DF5A0FF, 0x0E3A2AFF, 0xC9A2FFFF, 0x5BEFB0FF, 0xFFB070FF, 0x93A1C2FF, 0x00000099,
    0x00000080, 0x56BFD873, 0xFFFFFF0A, 0xFFFFFF17, 0x070A12E1, 0x121A30E1,
];
const SEPIA_HEX: [u32; N_TOKENS] = [
    0xF4ECDDFF, 0xEADFCBFF, 0xFBF6EAFF, 0xFFFBF2FF, 0xE6DAC3FF, 0xE8D09BFF, 0xD9CBB0FF, 0x786A4FFF,
    0x2B2317FF, 0x4D4232FF, 0x5A4E3BFF, 0x9A4B12FF, 0xFFFFFFFF, 0x8A4210FF, 0x8A4210FF, 0x734D00FF,
    0xF6EBCFFF, 0x873A0AFF, 0xF6DCC6FF, 0x6B3F5AFF, 0xECDCD8FF, 0x9C2136FF, 0xF5D9D6FF, 0x9C2136FF,
    0xFFFFFFFF, 0x275C27FF, 0xDCE8CCFF, 0x8A2D8AFF, 0x275C27FF, 0x873A0AFF, 0x5A4E3BFF, 0x2B231766,
    0x2B23172E, 0x9A4B1247, 0x2B23170A, 0x2B231717, 0xEADFCBEB, 0xFBF6EAEB,
];
const FOREST_HEX: [u32; N_TOKENS] = [
    0x101A16FF, 0x0B1310FF, 0x17241EFF, 0x1E2F27FF, 0x1F2F26FF, 0x173A2CFF, 0x263A30FF, 0x7A9C8BFF,
    0xECF5EFFF, 0xBFD0C6FF, 0x9DB3A7FF, 0x5FD9A3FF, 0x06231AFF, 0x6FE0AEFF, 0x6FE0AEFF, 0xF2C45CFF,
    0x3A3415FF, 0xFFA366FF, 0x3D2A1BFF, 0xC0AEFFFF, 0x2A2C4AFF, 0xFF8A8AFF, 0x44221FFF, 0xFF6B6BFF,
    0x2A0A0AFF, 0x7BE0A0FF, 0x1A3C2AFF, 0xD6A8FFFF, 0x9BE0A0FF, 0xFFB680FF, 0x9DB3A7FF, 0x00000099,
    0x00000073, 0x5FD9A373, 0xFFFFFF0A, 0xFFFFFF17, 0x0B1310E1, 0x17241EE1,
];
const HIGH_CONTRAST_HEX: [u32; N_TOKENS] = [
    0x000000FF, 0x000000FF, 0x0A0A0AFF, 0x141414FF, 0x262626FF, 0x00306BFF, 0x5C5C5CFF, 0xFFFFFFFF,
    0xFFFFFFFF, 0xF0F0F0FF, 0xD6D6D6FF, 0xFFD60AFF, 0x000000FF, 0xFFD60AFF, 0xFFD60AFF, 0xFFC83DFF,
    0x3D2E00FF, 0xFFA057FF, 0x401E00FF, 0xC9B8FFFF, 0x1F1250FF, 0xFF8A9AFF, 0x4A0012FF, 0xFF8A9AFF,
    0x000000FF, 0x5CF0A8FF, 0x003D22FF, 0xE0B0FFFF, 0x7DF0B0FF, 0xFFB070FF, 0xD6D6D6FF, 0x000000B3,
    0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x000000FF, 0x0A0A0AFF,
];

/// A theme's palette from its row of tokens.
const fn make(dark: bool, theme: ColorTheme, c: &[u32; N_TOKENS]) -> Pal {
    Pal {
        dark,
        theme,
        window: hexa(c[0]),
        sidebar: hexa(c[1]),
        surface: hexa(c[2]),
        raised: hexa(c[3]),
        hover: hexa(c[4]),
        selected: hexa(c[5]),
        border_subtle: hexa(c[6]),
        border_control: hexa(c[7]),
        text_primary: hexa(c[8]),
        text_secondary: hexa(c[9]),
        text_tertiary: hexa(c[10]),
        accent_fill: hexa(c[11]),
        accent_on_fill: hexa(c[12]),
        accent_text: hexa(c[13]),
        focus_ring: hexa(c[14]),
        pinned: hexa(c[15]),
        pinned_bg: hexa(c[16]),
        temporary: hexa(c[17]),
        temporary_bg: hexa(c[18]),
        secret: hexa(c[19]),
        secret_bg: hexa(c[20]),
        danger: hexa(c[21]),
        danger_bg: hexa(c[22]),
        danger_fill: hexa(c[23]),
        on_danger: hexa(c[24]),
        success: hexa(c[25]),
        success_bg: hexa(c[26]),
        code_keyword: hexa(c[27]),
        code_string: hexa(c[28]),
        code_number: hexa(c[29]),
        code_comment: hexa(c[30]),
        scrim: hexa(c[31]),
        shadow: hexa(c[32]),
        fx_glow: hexa(c[33]),
        fx_grid: hexa(c[34]),
        fx_grid_major: hexa(c[35]),
        fx_glass_sidebar: hexa(c[36]),
        fx_glass_surface: hexa(c[37]),
        // High contrast draws no glow whatever the setting says (`palette_for`).
        glow: if matches!(theme, ColorTheme::HighContrast) {
            0.0
        } else {
            1.0
        },
    }
}

pub const LIGHT: Pal = make(false, ColorTheme::Default, &LIGHT_HEX);
pub const DARK: Pal = make(true, ColorTheme::Default, &DARK_HEX);
pub const MIDNIGHT: Pal = make(true, ColorTheme::Midnight, &MIDNIGHT_HEX);
pub const SEPIA: Pal = make(false, ColorTheme::Sepia, &SEPIA_HEX);
pub const FOREST: Pal = make(true, ColorTheme::Forest, &FOREST_HEX);
pub const HIGH_CONTRAST: Pal = make(true, ColorTheme::HighContrast, &HIGH_CONTRAST_HEX);

impl Pal {
    /// Every colour token with its name in tokens.py, in the order of its `T` table.
    #[cfg(test)]
    pub fn tokens(&self) -> [(&'static str, Color32); N_TOKENS] {
        [
            ("bg/window", self.window),
            ("bg/sidebar", self.sidebar),
            ("bg/surface", self.surface),
            ("bg/raised", self.raised),
            ("bg/hover", self.hover),
            ("bg/selected", self.selected),
            ("border/subtle", self.border_subtle),
            ("border/control", self.border_control),
            ("text/primary", self.text_primary),
            ("text/secondary", self.text_secondary),
            ("text/tertiary", self.text_tertiary),
            ("accent/fill", self.accent_fill),
            ("accent/on-fill", self.accent_on_fill),
            ("accent/text", self.accent_text),
            ("focus/ring", self.focus_ring),
            ("kind/pinned", self.pinned),
            ("kind/pinned-bg", self.pinned_bg),
            ("kind/temporary", self.temporary),
            ("kind/temporary-bg", self.temporary_bg),
            ("kind/secret", self.secret),
            ("kind/secret-bg", self.secret_bg),
            ("state/danger", self.danger),
            ("state/danger-bg", self.danger_bg),
            ("state/danger-fill", self.danger_fill),
            ("state/on-danger", self.on_danger),
            ("state/success", self.success),
            ("state/success-bg", self.success_bg),
            ("code/keyword", self.code_keyword),
            ("code/string", self.code_string),
            ("code/number", self.code_number),
            ("code/comment", self.code_comment),
            ("overlay/scrim", self.scrim),
            ("shadow/color", self.shadow),
            ("fx/glow", self.fx_glow),
            ("fx/grid", self.fx_grid),
            ("fx/grid-major", self.fx_grid_major),
            ("fx/glass-sidebar", self.fx_glass_sidebar),
            ("fx/glass-surface", self.fx_glass_surface),
        ]
    }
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

/// An accent's colours in the Light or the Dark theme (spec §2.6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AccentTokens {
    pub fill: Color32,
    pub on_fill: Color32,
    pub text: Color32,
    pub selected: Color32,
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
            Accent::Coral => crate::i18n::t("Coral"),
            Accent::Cyan => crate::i18n::t("Cyan"),
            Accent::Blue => crate::i18n::t("Blue"),
            Accent::Violet => crate::i18n::t("Violet"),
            Accent::Emerald => crate::i18n::t("Emerald"),
            Accent::Amber => crate::i18n::t("Amber"),
            Accent::Rose => crate::i18n::t("Rose"),
        }
    }

    /// Fill, text on the fill, accent text and the selected-row fill, as `ACCENTS` in tokens.py.
    /// Blue is Slate's own: its two sets equal the Light and Dark themes' columns.
    pub fn tokens(self, dark: bool) -> AccentTokens {
        let [fill, on_fill, text, selected] = match (self, dark) {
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
        };
        AccentTokens {
            fill: hex(fill),
            on_fill: hex(on_fill),
            text: hex(text),
            selected: hex(selected),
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

/// Appearance choices, handed to the drawing code once per frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prefs {
    pub color: ColorTheme,
    pub accent: Accent,
    /// 0 = no glow, 1 = as designed, up to 1.5.
    pub glow: f32,
    /// 0 = solid panels, 1 = most see-through.
    pub glass: f32,
    pub backdrop: Backdrop,
    pub density: Density,
}

impl Default for Prefs {
    /// As a new install (`store::Settings::default`).
    fn default() -> Self {
        Self {
            color: ColorTheme::Default,
            accent: Accent::Coral,
            glow: 0.0,
            glass: 0.0,
            backdrop: Backdrop::Plain,
            density: Density::Comfortable,
        }
    }
}

pub fn prefs(ctx: &egui::Context) -> Prefs {
    ctx.data(|d| d.get_temp::<Prefs>(Id::unique("appearance-prefs")))
        .unwrap_or_default()
}

pub fn set_prefs(ctx: &egui::Context, p: Prefs) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("appearance-prefs"), p));
}

/// Row-height factor for the chosen density.
pub fn density(ctx: &egui::Context) -> f32 {
    density_factor(prefs(ctx).density)
}

/// Compact makes a 40-point History row 32 points (#37).
pub fn density_factor(d: Density) -> f32 {
    match d {
        Density::Compact => 0.8,
        Density::Comfortable => 1.0,
        Density::Spacious => 1.2,
    }
}

/// The one function that builds a palette: the drawing code, egui's style and the tests all
/// call it (spec §2.7). `dark` is the base egui is showing; the optional themes ignore it (and
/// the accent), since their base and accent are their own.
pub fn palette_for(dark: bool, p: &Prefs) -> Pal {
    let mut pal = match p.color {
        ColorTheme::Default => {
            let mut pal = if dark { DARK } else { LIGHT };
            let a = p.accent.tokens(dark);
            pal.accent_fill = a.fill;
            pal.accent_on_fill = a.on_fill;
            pal.accent_text = a.text;
            pal.selected = a.selected;
            pal.focus_ring = if dark { a.text } else { a.fill };
            // The accent's fill at the theme's own glow alpha.
            pal.fx_glow = Color32::from_rgba_unmultiplied(
                a.fill.r(),
                a.fill.g(),
                a.fill.b(),
                pal.fx_glow.a(),
            );
            pal
        }
        ColorTheme::Midnight => MIDNIGHT,
        ColorTheme::Sepia => SEPIA,
        ColorTheme::Forest => FOREST,
        ColorTheme::HighContrast => HIGH_CONTRAST,
    };
    pal.glow = if pal.theme.draws_effects() {
        p.glow.max(0.0)
    } else {
        0.0
    };
    pal
}

pub fn pal(ctx: &egui::Context) -> Pal {
    palette_for(ctx.theme() == egui::Theme::Dark, &prefs(ctx))
}

/// `fx_glow` with its alpha scaled by the Glow setting (transparent when the theme draws no
/// effects or Glow is off).
pub fn glow_color(pal: &Pal) -> Color32 {
    if !pal.theme.draws_effects() || pal.glow <= 0.0 {
        return Color32::TRANSPARENT;
    }
    let [r, g, b, a] = pal.fx_glow.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (a as f32 * pal.glow).round().min(255.0) as u8)
}

/// The two panels that can be see-through (Settings → Appearance → Glass panels).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel {
    Sidebar,
    Surface,
}

/// A panel's fill for a glass amount from 0 ("Solid": opaque) to 1 ("Clear": the alpha of
/// `fx/glass-*`). High contrast's glass tokens are opaque, so its panels always are.
pub fn glass_fill(pal: &Pal, panel: Panel, glass: f32) -> Color32 {
    let (base, clear) = match panel {
        Panel::Sidebar => (pal.sidebar, pal.fx_glass_sidebar),
        Panel::Surface => (pal.surface, pal.fx_glass_surface),
    };
    let glass = glass.clamp(0.0, 1.0);
    let a = (255.0 + (clear.a() as f32 - 255.0) * glass).round() as u8;
    Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), a)
}

/// A background grid line (`major`: every fourth). Transparent in High contrast.
pub fn grid_line(pal: &Pal, major: bool) -> Color32 {
    if major {
        pal.fx_grid_major
    } else {
        pal.fx_grid
    }
}

/// The size, radius, stroke and motion tokens of spec §2.1–2.4. One definition each, used by the
/// drawing code (`crate::widgets`) and the tests.
#[allow(
    dead_code,
    reason = "the whole table, so later phases find every value here"
)]
pub mod tok {
    /// The only gaps and paddings (spec §2.1).
    pub const SPACE: [f32; 8] = [2.0, 4.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0];
    /// Selection bar, progress bars.
    pub const R_BAR: u8 = 2;
    /// Badges, keycaps, shortcut badges, menu items, checkboxes, banners.
    pub const R_BADGE: u8 = 4;
    /// Menus, toasts, the segmented track, theme cards.
    pub const R_CARD: u8 = 8;
    /// Dialogs, pop-overs, the welcome sheet.
    pub const R_DIALOG: u8 = 12;
    /// Switch track and knob, radio, dots.
    pub const R_FULL: u8 = 255;
    /// `border/control` on fields, selects, secondary and icon buttons, the switch-off track.
    pub const STROKE_CONTROL: f32 = 1.0;
    /// Checkbox and radio when off.
    pub const STROKE_CHECK_OFF: f32 = 1.5;
    /// The check inside a checkbox.
    pub const STROKE_CHECK: f32 = 1.75;
    /// The left state bar of a banner.
    pub const BANNER_BAR: f32 = 3.0;

    /// Buttons, icon buttons, fields, selects, number fields, segmented control (spec §2.3).
    pub const CONTROL_H: f32 = 32.0;
    pub const ROW_H: f32 = 40.0;
    pub const SIDEBAR_ITEM_H: f32 = 32.0;
    pub const SIDEBAR_ITEM_TWO_LINES_H: f32 = 44.0;
    pub const SECTION_HEADER_H: f32 = 24.0;
    pub const STATUS_H: f32 = 32.0;
    pub const TOAST_H: f32 = 36.0;
    pub const BANNER_H: f32 = 40.0;
    pub const BADGE_H: f32 = 20.0;
    pub const KEYCAP_H: f32 = 20.0;
    pub const HINT_H: f32 = 16.0;
    /// Kind tile, thumbnail, swatch.
    pub const TILE: f32 = 24.0;
    /// Switch track (width, height) and knob (on, off).
    pub const SWITCH: (f32, f32) = (36.0, 20.0);
    pub const SWITCH_KNOB: (f32, f32) = (14.0, 12.0);
    pub const CHECK: f32 = 18.0;
    /// A chip inside its 32-point target.
    pub const CHIP_H: f32 = 28.0;
    pub const DIALOG_W_CONFIRM: f32 = 400.0;
    pub const DIALOG_W_FORM: f32 = 480.0;
    pub const POPOVER_W: f32 = 320.0;
    pub const POPOVER_W_WIDE: f32 = 432.0;
    /// Row slots (spec §2.3): selection bar, index, pin, time.
    pub const ROW_BAR: (f32, f32) = (3.0, 16.0);
    pub const ROW_INDEX_W: f32 = 20.0;
    pub const ROW_PIN_W: f32 = 12.0;
    pub const ROW_TIME_W: f32 = 44.0;
    /// The app shell (spec §2.3, §5.3): the sidebar and its rail, a rail item, the width below
    /// which the sidebar becomes the rail, the width from which the detail panel gets its full
    /// size, the detail panel (full and narrow) and the room the list column always keeps.
    pub const SIDEBAR_W: f32 = 224.0;
    pub const RAIL_W: f32 = 52.0;
    pub const RAIL_ITEM: f32 = 36.0;
    pub const RAIL_BREAKPOINT: f32 = 860.0;
    pub const WIDE_BREAKPOINT: f32 = 900.0;
    pub const DETAIL_W: f32 = 340.0;
    pub const DETAIL_W_NARROW: f32 = 300.0;
    pub const LIST_MIN_W: f32 = 320.0;

    /// Motion (spec §2.4): hover and press cross-fades, selection fade, shortcut badges.
    pub const MOTION_FAST: f32 = 0.09;
    /// Sidebar group opening, banner and in-place confirm height, toast in.
    pub const MOTION_BASE: f32 = 0.14;
    /// Rail collapse.
    pub const MOTION_SLOW: f32 = 0.22;

    /// The type scale (spec §2.2): (size, line height) in points.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Step {
        Title,
        Heading,
        Body,
        Label,
        Caption,
        Mono,
    }

    impl Step {
        pub const ALL: [Step; 6] = [
            Step::Title,
            Step::Heading,
            Step::Body,
            Step::Label,
            Step::Caption,
            Step::Mono,
        ];

        pub fn size(self) -> f32 {
            match self {
                Step::Title => 20.0,
                Step::Heading => 15.0,
                Step::Body => 13.0,
                Step::Label | Step::Mono => 12.0,
                Step::Caption => 11.0,
            }
        }

        pub fn line_height(self) -> f32 {
            match self {
                Step::Title => 28.0,
                Step::Heading => 20.0,
                Step::Body | Step::Mono => 18.0,
                Step::Label => 16.0,
                Step::Caption => 14.0,
            }
        }
    }

    /// `ELEV_POPOVER` (menus, toasts, dialogs, pop-overs): offset and blur.
    pub const ELEV_POPOVER: ([i8; 2], u8) = ([0, 8], 24);
    /// `ELEV_CARD`: offset and blur.
    pub const ELEV_CARD: ([i8; 2], u8) = ([0, 1], 2);

    /// The three weights of Inter (spec §2.2).
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Weight {
        Regular,
        Medium,
        SemiBold,
    }
}

pub use tok::{Step, Weight};

/// The font of a type-scale step in a weight (spec §2.2): Inter Regular is egui's proportional
/// family, Medium and Semi Bold are the named families `crate::fonts` installs. `Mono` is Hack
/// whatever the weight. Use `font_at` where the context might lack the fonts (tests).
pub fn font(step: Step, weight: Weight) -> FontId {
    let family = match (step, weight) {
        (Step::Mono, _) => egui::FontFamily::Monospace,
        (_, Weight::Regular) => egui::FontFamily::Proportional,
        (_, Weight::Medium) => egui::FontFamily::Name(crate::fonts::MEDIUM.into()),
        (_, Weight::SemiBold) => egui::FontFamily::Name(crate::fonts::SEMIBOLD.into()),
    };
    FontId::new(step.size(), family)
}

/// `font`, or the same step in Regular when this context has not installed Inter's weights (a
/// test's bare context: egui panics on a family with no font).
pub fn font_at(ctx: &egui::Context, step: Step, weight: Weight) -> FontId {
    if fonts_installed(ctx) {
        font(step, weight)
    } else {
        font(step, Weight::Regular)
    }
}

fn fonts_key() -> Id {
    Id::unique("clipcraft-fonts-installed")
}

/// Install the app's fonts (Inter on every system, the symbol subsets on Linux and Windows) once
/// per context. `apply_style` calls it, so every styled context, the tests' included, draws with
/// the real fonts.
pub fn install_fonts(ctx: &egui::Context) {
    if !fonts_installed(ctx) {
        ctx.set_fonts(crate::fonts::for_this_system());
        ctx.data_mut(|d| d.insert_temp(fonts_key(), true));
    }
}

pub fn fonts_installed(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(fonts_key()))
        .unwrap_or(false)
}

/// The desktop the app runs on, for the few things that differ (spec §5.2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os {
    Mac,
    Windows,
    Gnome,
    Kde,
}

/// Which `Os` this is, computed once: macOS and Windows by target; on Linux (and other Unix)
/// `XDG_CURRENT_DESKTOP` containing "KDE" is KDE, anything else GNOME.
pub fn os() -> Os {
    static OS: std::sync::OnceLock<Os> = std::sync::OnceLock::new();
    *OS.get_or_init(|| {
        os_from(
            cfg!(target_os = "macos"),
            cfg!(target_os = "windows"),
            std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
        )
    })
}

/// `os()` from its inputs (for tests).
pub fn os_from(mac: bool, windows: bool, desktop: Option<&str>) -> Os {
    if mac {
        Os::Mac
    } else if windows {
        Os::Windows
    } else if desktop.is_some_and(|d| d.to_ascii_uppercase().contains("KDE")) {
        Os::Kde
    } else {
        Os::Gnome
    }
}

/// `R_CONTROL` (spec §2.1): 6 on macOS and GNOME, 4 on Windows and KDE.
pub fn control_radius() -> u8 {
    control_radius_for(os())
}

pub fn control_radius_for(os: Os) -> u8 {
    match os {
        Os::Mac | Os::Gnome => 6,
        Os::Windows | Os::Kde => 4,
    }
}

/// A shadow of the theme's `shadow` colour (none in High contrast, whose shadow is transparent).
pub fn shadow(pal: &Pal, elev: ([i8; 2], u8)) -> Shadow {
    Shadow {
        offset: elev.0,
        blur: elev.1,
        spread: 0,
        color: pal.shadow,
    }
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// WCAG relative luminance of an sRGB color.
fn luminance(c: Color32) -> f64 {
    let ch = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// WCAG contrast ratio between two opaque colors (1 to 21).
pub(crate) fn contrast(a: Color32, b: Color32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The tour overlay's dim (tours spec §5.4, §6.4): the theme's `scrim` colour at the largest
/// alpha, at most half of `scrim`'s, that keeps every text colour readable on the dimmed
/// surfaces (4.5:1, and `text_tertiary` 5.0:1 on a dimmed selected row) and the ring
/// (`accent_fill`, 3:1) visible against them. Searched in 1/255 steps. High contrast draws no
/// dim (alpha 0), as it draws no glow or grid.
pub fn tour_dim(pal: &Pal) -> Color32 {
    if pal.theme == ColorTheme::HighContrast {
        return Color32::TRANSPARENT;
    }
    let [r, g, b, a] = pal.scrim.to_srgba_unmultiplied();
    (1..=a / 2)
        .rev()
        .map(|k| Color32::from_rgba_unmultiplied(r, g, b, k))
        .find(|dim| tour_dim_keeps_contrast(pal, *dim))
        .unwrap_or(Color32::TRANSPARENT)
}

/// Does `dim` over the window's surfaces keep the text and the ring at their contrast bars?
pub(crate) fn tour_dim_keeps_contrast(pal: &Pal, dim: Color32) -> bool {
    const TEXT: f64 = 4.5;
    const HEAD_TEXT: f64 = 5.0;
    const UI: f64 = 3.0;
    let texts = [pal.text_primary, pal.text_secondary, pal.text_tertiary];
    let text_ok = [pal.window, pal.sidebar, pal.surface, pal.selected]
        .into_iter()
        .all(|bg| {
            let dimmed = over(dim, bg);
            let tertiary_bar = if bg == pal.selected { HEAD_TEXT } else { TEXT };
            texts.iter().all(|t| contrast(*t, dimmed) >= TEXT)
                && contrast(pal.text_tertiary, dimmed) >= tertiary_bar
        });
    let ring_ok = [
        pal.window,
        pal.sidebar,
        pal.surface,
        pal.raised,
        pal.selected,
        pal.hover,
    ]
    .into_iter()
    .all(|bg| contrast(pal.accent_fill, over(dim, over(bg, pal.window))) >= UI);
    text_ok && ring_ok
}

/// A (premultiplied, possibly translucent) color painted over an opaque one.
pub(crate) fn over(top: Color32, bg: Color32) -> Color32 {
    let k = 1.0 - top.a() as f32 / 255.0;
    let m = |t: u8, b: u8| (t as f32 + b as f32 * k).round().min(255.0) as u8;
    Color32::from_rgb(m(top.r(), bg.r()), m(top.g(), bg.g()), m(top.b(), bg.b()))
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}

/// A number `t` of the way from `a` to `b`.
pub fn lerp_f(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Every palette the app can show (the six theme cards × the seven accents), named, as the
/// contrast tests check them (spec §7.3), for other modules' contrast tests.
#[cfg(test)]
pub(crate) fn contrast_palettes() -> Vec<(String, Pal)> {
    contrast_tests::palettes()
        .into_iter()
        .map(|(label, _, p)| (label, p))
        .collect()
}

pub(crate) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

// ------------------------------------------------------------------ motion

/// "Reduce motion" (Settings → General) turns every animation into an instant change.
pub fn reduce_motion(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::unique("reduce-motion")))
        .unwrap_or(false)
}

pub fn set_reduce_motion(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("reduce-motion"), on));
}

/// How long a movement takes: none when motion is reduced (spec §2.4).
pub fn move_secs(reduce: bool, secs: f32) -> f32 {
    if reduce { 0.0 } else { secs }
}

/// How long an opacity fade takes. Reduce motion keeps fades, at most `MOTION_FAST` (spec §2.4:
/// "every duration 0 except opacity fades at MOTION_FAST"), since a fade moves nothing.
pub fn fade_secs(reduce: bool, secs: f32) -> f32 {
    if reduce {
        secs.min(tok::MOTION_FAST)
    } else {
        secs
    }
}

/// 0..1 eased animation towards `on`, keyed by a stable id, for anything that moves or changes
/// size: instant when motion is reduced.
pub fn anim(ctx: &egui::Context, id: Id, on: bool, secs: f32) -> f32 {
    ease_out(ctx.animate_bool_with_time(id, on, move_secs(reduce_motion(ctx), secs)))
}

/// 0..1 for an opacity cross-fade (hover, press, selection, a toast's fade): kept when motion is
/// reduced, at `MOTION_FAST`.
pub fn fade(ctx: &egui::Context, id: Id, on: bool, secs: f32) -> f32 {
    ease_out(ctx.animate_bool_with_time(id, on, fade_secs(reduce_motion(ctx), secs)))
}

/// Smoothly follow a value (for sliding indicators).
pub fn follow(ctx: &egui::Context, id: Id, value: f32, secs: f32) -> f32 {
    ctx.animate_value_with_time(id, value, move_secs(reduce_motion(ctx), secs))
}

/// Seconds since start, frozen at 0 when motion is reduced.
pub fn time(ctx: &egui::Context) -> f64 {
    if reduce_motion(ctx) {
        0.0
    } else {
        ctx.input(|i| i.time)
    }
}

// ------------------------------------------------------------------ drawing helpers

pub fn glow(
    p: &egui::Painter,
    rect: Rect,
    radius: u8,
    color: Color32,
    blur: u8,
    spread: u8,
    offset: [i8; 2],
) {
    if color.a() == 0 {
        return;
    }
    let s = Shadow {
        offset,
        blur,
        spread,
        color,
    };
    p.add(s.as_shape(rect, CornerRadius::same(radius)));
}

/// Circular progress ring, clockwise from 12 o'clock.
pub fn ring(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    frac: f32,
    track: Color32,
    color: Color32,
    width: f32,
) {
    p.circle_stroke(center, radius, Stroke::new(width, track));
    let frac = frac.clamp(0.0, 1.0);
    if frac <= 0.0 {
        return;
    }
    let steps = ((radius * std::f32::consts::TAU * frac) / 1.5)
        .ceil()
        .max(4.0) as usize;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2
                + std::f32::consts::TAU * frac * i as f32 / steps as f32;
            center + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(width, color)));
}

/// The bottom of a vertical scroll area fades into the window background while there is more
/// below, so a page that scrolls says so even when its scroll handle is faint (#30).
pub fn bottom_fade<R>(ui: &egui::Ui, out: &egui::scroll_area::ScrollAreaOutput<R>) {
    bottom_fade_to(ui, out, pal(ui.ctx()).window);
}

/// `bottom_fade` into a given background (a list on a plain panel, like the pop-up's).
pub fn bottom_fade_to<R>(ui: &egui::Ui, out: &egui::scroll_area::ScrollAreaOutput<R>, bg: Color32) {
    bottom_fade_keeping(ui, out, bg, None);
}

/// `bottom_fade_to` that never covers `keep` (the selected row): the fade starts below it, and
/// is left out when the row reaches the bottom. A tall picture row selected at the end of the
/// list stays fully readable.
pub fn bottom_fade_keeping<R>(
    ui: &egui::Ui,
    out: &egui::scroll_area::ScrollAreaOutput<R>,
    bg: Color32,
    keep: Option<Rect>,
) {
    let view = out.inner_rect;
    let below = out.content_size.y - out.state.clamped_offset().y - view.height();
    let band = fade_band(view, below, keep);
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::unique("list-fade"), band));
    let Some((top, bottom)) = band else { return };
    // Leave the scroll handle uncovered.
    let (x0, x1) = (view.left() - 2.0, view.right() - SCROLL_HANDLE_ROOM - 2.0);
    let mut mesh = Mesh::default();
    for (y, col) in [(top, alpha(bg, 0)), (bottom, alpha(bg, 235))] {
        mesh.colored_vertex(pos2(x0, y), col);
        mesh.colored_vertex(pos2(x1, y), col);
    }
    mesh.add_triangle(0, 1, 3);
    mesh.add_triangle(0, 3, 2);
    ui.painter()
        .with_clip_rect(view.expand2(vec2(4.0, 0.0)))
        .add(Shape::mesh(mesh));
}

/// The band the last `bottom_fade_keeping` drew (for tests).
#[cfg(test)]
pub fn last_list_fade(ctx: &egui::Context) -> Option<(f32, f32)> {
    ctx.data(|d| d.get_temp::<Option<(f32, f32)>>(Id::unique("list-fade")))
        .flatten()
}

/// The band a list's bottom fade covers, top to bottom, for a scroll view with `below` points of
/// content under it: up to 36 high, shorter as the end comes near (so the last lines are never
/// hidden under it), and never over `keep` (a selected row on screen). `None`: no fade.
pub fn fade_band(view: Rect, below: f32, keep: Option<Rect>) -> Option<(f32, f32)> {
    if below <= 1.0 {
        return None;
    }
    let mut top = view.bottom() - below.min(36.0);
    if let Some(k) = keep.filter(|k| k.bottom() > top && k.top() < view.bottom()) {
        top = k.bottom();
    }
    // Under 4 points it reads as a smudge, not a fade.
    (view.bottom() - top >= 4.0).then_some((top, view.bottom()))
}

/// Window background: the `window` colour, then (unless Background is Plain or the theme draws
/// no effects) a faint 1-point grid every 32 points, every fourth line major, drifting 4 points a
/// second when the background moves.
pub fn background(ui: &egui::Ui, rect: Rect) {
    let ctx = ui.ctx();
    let pal = pal(ctx);
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::ZERO, pal.window);

    let backdrop = prefs(ctx).backdrop;
    if backdrop == Backdrop::Plain || !pal.theme.draws_effects() {
        return;
    }
    let t = if backdrop == Backdrop::Still {
        0.0
    } else {
        time(ctx) as f32
    };

    // Grid: 1px lines every 32px, every 4th a little brighter, drifting 4px/s.
    let step = 32.0;
    let off = (t * 4.0) % step;
    let line_col = |i: i32| grid_line(&pal, i % 4 == 0);
    let ppp = ctx.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp + 0.5 / ppp;
    let mut i = 0;
    let mut x = rect.left() - step + off;
    while x < rect.right() {
        let xs = snap(x);
        p.line_segment(
            [pos2(xs, rect.top()), pos2(xs, rect.bottom())],
            Stroke::new(1.0 / ppp, line_col(i)),
        );
        x += step;
        i += 1;
    }
    let mut j = 0;
    let mut y = rect.top() - step + off;
    while y < rect.bottom() {
        let ys = snap(y);
        p.line_segment(
            [pos2(rect.left(), ys), pos2(rect.right(), ys)],
            Stroke::new(1.0 / ppp, line_col(j)),
        );
        y += step;
        j += 1;
    }
    // Pixel-snapped motion at 4px/s only needs a few frames a second, and none when unfocused.
    if backdrop == Backdrop::Animated && !reduce_motion(ctx) && ctx.input(|i| i.focused) {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

/// A side panel's fill with the chosen glass amount (Settings → Appearance): `glass_fill` of
/// the surface.
pub fn surface_fill(ctx: &egui::Context) -> Color32 {
    glass_fill(&pal(ctx), Panel::Surface, prefs(ctx).glass)
}

/// Every dialog of the app (#36): egui's `Modal` in the app's look, a `raised` card with a
/// subtle edge, the popover elevation and the `scrim` over the window.
pub fn dialog(ctx: &egui::Context, id: Id) -> egui::Modal {
    let pal = pal(ctx);
    egui::Modal::new(id)
        .frame(crate::widgets::dialog_frame(&pal))
        .backdrop_color(pal.scrim)
}

/// A dialog's title: `Heading` Semi Bold in `text_primary`, no icon (spec §4.9).
pub fn dialog_title(ui: &mut egui::Ui, text: &str) {
    let pal = pal(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    );
}

// ------------------------------------------------------------------ egui's own style

/// egui's own widgets in the Slate tokens (spec §2.7; was `views::setup_style`). egui keeps two
/// styles, Dark and Light: the slot of the active theme's base gets `palette_for` of the current
/// prefs, the other slot the Default theme's palette for that base. Call it again whenever the
/// colour theme or the accent changes.
pub fn apply_style(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 26.0;
        // Checkboxes and radios at the spec's 18 points, 8 from their label (§4.6).
        s.spacing.icon_width = tok::CHECK;
        s.spacing.icon_width_inner = 8.0;
        s.spacing.icon_spacing = 8.0;
        // The type scale (§2.2): body text 13, buttons 13, small text 11 (never under 11, #41).
        s.text_styles.insert(
            egui::TextStyle::Body,
            FontId::proportional(Step::Body.size()),
        );
        s.text_styles.insert(
            egui::TextStyle::Button,
            FontId::proportional(Step::Body.size()),
        );
        s.text_styles.insert(
            egui::TextStyle::Small,
            FontId::proportional(Step::Caption.size()),
        );
        s.text_styles.insert(
            egui::TextStyle::Heading,
            FontId::proportional(Step::Title.size()),
        );
        s.text_styles.insert(
            egui::TextStyle::Monospace,
            FontId::monospace(Step::Mono.size()),
        );
        // Menus: 4 points around the items (§4.7).
        s.spacing.menu_margin = egui::Margin::same(4);
        // A thin scroll handle stays visible, so a cut-off panel shows that it scrolls.
        s.spacing.scroll.dormant_handle_opacity = 0.5;
        // Disabled controls at 0.45 opacity (§4).
        s.visuals.disabled_alpha = 0.45;
        s.visuals.window_corner_radius = CornerRadius::same(tok::R_DIALOG);
        s.visuals.menu_corner_radius = CornerRadius::same(tok::R_CARD);
        for w in [
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.noninteractive,
            &mut s.visuals.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(control_radius());
            w.expansion = 0.0;
        }
    });
    let prefs = prefs(ctx);
    let (dark, light) = style_palettes(&prefs);
    ctx.style_mut_of(egui::Theme::Dark, |s| style_from(s, &dark));
    ctx.style_mut_of(egui::Theme::Light, |s| style_from(s, &light));
}

/// The palettes of egui's (Dark, Light) style slots for these prefs.
fn style_palettes(p: &Prefs) -> (Pal, Pal) {
    let default = Prefs {
        color: ColorTheme::Default,
        ..*p
    };
    match p.color.base_dark() {
        None => (palette_for(true, p), palette_for(false, p)),
        Some(true) => (palette_for(true, p), palette_for(false, &default)),
        Some(false) => (palette_for(true, &default), palette_for(false, p)),
    }
}

fn style_from(s: &mut egui::Style, p: &Pal) {
    let v = &mut s.visuals;
    v.dark_mode = p.dark;
    v.panel_fill = p.window;
    // Menus, drop-downs and tooltips sit raised above the panels (#36); dialogs use `dialog`.
    v.window_fill = p.raised;
    v.faint_bg_color = p.surface;
    // Text edits.
    v.extreme_bg_color = p.surface;
    v.code_bg_color = p.window;
    v.window_stroke = Stroke::new(1.0, p.border_subtle);
    v.hyperlink_color = p.accent_text;
    // Secondary text in the tertiary token, which reaches 4.5:1 (#41); egui's own is the normal
    // text made see-through.
    v.weak_text_color = Some(p.text_tertiary);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent_fill);
    v.selection.bg_fill = p.selected;
    v.selection.stroke = Stroke::new(1.0, p.accent_text);
    v.warn_fg_color = p.temporary;
    v.error_fg_color = p.danger;
    v.popup_shadow = shadow(p, tok::ELEV_POPOVER);
    v.window_shadow = v.popup_shadow;
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border_subtle);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text_secondary);
    w.inactive.bg_fill = p.surface;
    w.inactive.weak_bg_fill = Color32::TRANSPARENT;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border_control);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text_secondary);
    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.text_tertiary);
    w.hovered.fg_stroke = Stroke::new(1.5, p.text_primary);
    w.active.bg_fill = p.selected;
    w.active.weak_bg_fill = p.selected;
    w.active.bg_stroke = Stroke::new(1.5, p.focus_ring);
    w.active.fg_stroke = Stroke::new(1.5, p.text_primary);
    w.open.bg_fill = p.raised;
    w.open.weak_bg_fill = p.raised;
    w.open.bg_stroke = Stroke::new(1.0, p.text_tertiary);
    w.open.fg_stroke = Stroke::new(1.0, p.text_primary);
}

// ------------------------------------------------------------------ accessibility

/// Width of the keyboard focus ring (#41; 2 points outside the control in Slate, spec §7.1).
pub const FOCUS_RING_W: f32 = 2.0;

/// A hand-drawn control's name, role and state for a screen reader, and a visible ring while
/// it has the keyboard focus (#41). Call it after painting the control, so the ring sits on
/// top. `selected` is the on / off state of a tab, chip or list row (None: it has none).
pub fn accessible(
    ui: &egui::Ui,
    resp: &Response,
    rect: Rect,
    radius: u8,
    role: egui::Role,
    label: &str,
    selected: Option<bool>,
) {
    let enabled = ui.is_enabled();
    // A tab or list row is "selected", a chip or switch is "on" (egui writes both as on / off).
    let picks = matches!(
        role,
        egui::Role::Tab | egui::Role::ListItem | egui::Role::ListBoxOption
    );
    resp.widget_info(|| match selected {
        Some(on) if !picks => egui::WidgetInfo::selected(role, enabled, on, label),
        _ => egui::WidgetInfo::labeled(role, enabled, label),
    });
    if let (true, Some(on)) = (picks, selected) {
        resp.ctx
            .accesskit_node_builder(resp.id, |n| n.set_selected(on));
    }
    focus_ring(ui.painter(), resp, rect, radius);
}

/// The ring of a control that has the keyboard focus (#41, spec §4.18): 2 points in `focus_ring`,
/// outside `rect` (so its outer edge is at the control's radius + 2). (No glow around it: egui's
/// blurred shadow would also tint the control it is drawn over.) Where the painter's clip would cut an outside ring (a row filling its list),
/// it is drawn just inside instead, so it is always whole.
pub fn focus_ring(p: &egui::Painter, resp: &Response, rect: Rect, radius: u8) {
    if shows_focus(resp) {
        paint_focus_ring(p, rect, radius);
    }
}

/// The focus ring itself, whatever has the focus (the components gallery draws it on purpose).
pub fn paint_focus_ring(p: &egui::Painter, rect: Rect, radius: u8) {
    let pal = pal(p.ctx());
    let outside = p.clip_rect().contains_rect(rect.expand(FOCUS_RING_W));
    let kind = if outside {
        StrokeKind::Outside
    } else {
        StrokeKind::Inside
    };
    p.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(FOCUS_RING_W, pal.focus_ring),
        kind,
    );
}

/// Set once at start: check pictures (`--screenshot` with CLIPCRAFT_TAB) draw the ring of the
/// control that holds the focus although their window, never active, has no keyboard focus.
static FORCE_FOCUS_RING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Should the focus ring be drawn in a window that is not active? Only for a check picture
/// that pressed Tab: a normal run must not show a ring while the window is in the background.
pub fn forces_focus_ring(screenshot: bool, tab_var: Option<&std::ffi::OsStr>) -> bool {
    screenshot && tab_var.is_some()
}

/// Called once by the app at start, with what `forces_focus_ring` says.
pub fn set_force_focus_ring(on: bool) {
    FORCE_FOCUS_RING.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Does this control have the keyboard focus? (`has_focus` is false while the window is in
/// the background; check pictures, which never take the focus, show it with
/// `--screenshot` and CLIPCRAFT_TAB.)
pub fn shows_focus(resp: &Response) -> bool {
    let forced = FORCE_FOCUS_RING.load(std::sync::atomic::Ordering::Relaxed);
    resp.has_focus() || (forced && resp.ctx.memory(|m| m.has_focus(resp.id)))
}

/// `.named("Delete")` on a response: the name a screen reader says for a button that shows
/// only an icon (its tooltip says the same to the eye).
pub trait Named {
    fn named(self, label: &str) -> Self;
}

impl Named for Response {
    fn named(self, label: &str) -> Self {
        let enabled = self.enabled();
        self.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
        self
    }
}

// ------------------------------------------------------------------ fields

/// Height of every control you type in or pick from: the buttons and search fields are 32
/// points, and text fields, number fields and drop-downs match them (#41, from the #72 review).
pub const FIELD_H: f32 = 32.0;

/// A one-line text field 32 points high, its text centered, like the search fields.
pub fn field(edit: egui::TextEdit<'_>) -> egui::TextEdit<'_> {
    edit.margin(egui::Margin::symmetric(8, 6))
        .min_size(vec2(0.0, FIELD_H))
        .align(Align2::LEFT_CENTER)
}

/// egui's number fields and drop-downs drawn in `add` are 32 points high (they take their
/// height from `interact_size`, which stays 26 for checkboxes and the rest).
pub fn field_scope<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = FIELD_H;
        add(ui)
    })
    .inner
}

/// Room left at the right of a scrolling form, so the (always faintly visible) scroll handle
/// never sits on the edges of its fields or card.
pub const SCROLL_HANDLE_ROOM: f32 = 8.0;

/// Paint one line of text no wider than `max_w`, cut with "…" by measured width.
/// Returns the rect it took (empty when there is no room at all).
pub fn text_elided(
    p: &egui::Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
) -> Rect {
    if max_w < 8.0 {
        return Rect::from_min_size(pos, Vec2::ZERO);
    }
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w);
    let g = p.layout_job(job);
    let rect = anchor.anchor_size(pos, g.size());
    p.galley(rect.min, g, color);
    rect
}

// ------------------------------------------------------------------ shortcut hints

/// A shortcut as shown on this computer: `sc("⌥⌘", "1")` → "⌥⌘1" on a Mac, "Ctrl+Alt+1" elsewhere.
/// Modifiers are given with the Mac symbols ⌃ ⌥ ⇧ ⌘.
pub fn sc(mods: &str, key: &str) -> String {
    sc_for(os(), mods, key)
}

/// `sc` for a given system (spec §5.2, `10-05`): on a Mac the symbols in Apple's order
/// ⌃ ⌥ ⇧ ⌘ whatever order they were given in, then the key; elsewhere the words
/// Ctrl+Alt+Shift+key.
pub fn sc_for(os: Os, mods: &str, key: &str) -> String {
    if os == Os::Mac {
        let ordered: String = ['⌃', '⌥', '⇧', '⌘']
            .into_iter()
            .filter(|m| mods.contains(*m))
            .collect();
        return format!("{ordered}{key}");
    }
    let mut parts: Vec<&str> = Vec::new();
    if mods.contains('⌘') || mods.contains('⌃') {
        parts.push("Ctrl");
    }
    if mods.contains('⌥') {
        parts.push("Alt");
    }
    if mods.contains('⇧') {
        parts.push("Shift");
    }
    let key = match key {
        "⌫" => "Backspace",
        "⏎" => "Enter",
        other => other,
    };
    parts.push(key);
    parts.join("+")
}

/// A word that differs per system (spec §5.2): the interface never shows "X / Y" for two
/// systems. Whole sentences that differ pick theirs with `per_os`, so each stays one
/// translatable string.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    /// The key that uses an item: "Return" on a Mac, "Enter" elsewhere.
    Return,
    /// The key held to see the shortcuts: "⌘" on a Mac, "Ctrl" elsewhere.
    Command,
    /// The Option key: "⌥ Option" on a Mac, "Alt" elsewhere.
    Alt,
    /// Where secrets are kept (`secrets::Vault::place`): the system's own name for its vault.
    Vault,
}

/// `os_word` on this computer.
pub fn os_word(w: Word) -> &'static str {
    os_word_for(os(), w)
}

/// The English word; callers translate it with `i18n::t` where it is shown alone.
pub fn os_word_for(os: Os, w: Word) -> &'static str {
    let mac = os == Os::Mac;
    match w {
        Word::Return => {
            if mac {
                "Return"
            } else {
                "Enter"
            }
        }
        Word::Command => {
            if mac {
                "⌘"
            } else {
                "Ctrl"
            }
        }
        Word::Alt => {
            if mac {
                "⌥ Option"
            } else {
                "Alt"
            }
        }
        Word::Vault => match os {
            Os::Mac => "your macOS Keychain",
            Os::Windows => "Windows Credential Manager",
            Os::Gnome | Os::Kde => "your system keyring (Secret Service)",
        },
    }
}

/// The macOS wording or the one for every other system ("menu bar" / "tray"), for whole
/// sentences that differ (spec §5.2).
pub fn per_os<'a>(mac: &'a str, other: &'a str) -> &'a str {
    if os() == Os::Mac { mac } else { other }
}

/// Shortcut helpers chosen in Settings → Shortcuts: (badges on buttons, the shortcuts card).
pub fn hint_prefs(ctx: &egui::Context) -> (bool, bool) {
    ctx.data(|d| d.get_temp::<(bool, bool)>(Id::unique("hint-prefs")))
        .unwrap_or((true, true))
}

pub fn set_hint_prefs(ctx: &egui::Context, badges: bool, card: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("hint-prefs"), (badges, card)));
}

/// Is ⌘ (Ctrl elsewhere) held right now? Shortcut badges show while it is. Outside the Mac it
/// has to be held on its own: Ctrl is also half of Ctrl+C, Ctrl+V and every other shortcut there,
/// so pressing another key with it hides the badges until Ctrl is let go (#32).
pub fn command_held(ctx: &egui::Context) -> bool {
    hints_forced()
        || (ctx.input(|i| i.modifiers.command && !i.pointer.any_down()) && hold(ctx).active())
}

/// How long ⌘ (Ctrl) is held before the shortcuts strip shows.
pub const STRIP_DELAY: f64 = 0.6;

/// Holding ⌘ (Ctrl) to see the shortcuts: since when it is held, and whether another key or a
/// click came with it (then it was a shortcut such as Ctrl+C, not a request for help).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoldToShow {
    since: Option<f64>,
    spoiled: bool,
}

impl HoldToShow {
    /// One frame: is the key `held`, did `other` input come with it this frame, and does that
    /// other input cancel the hold (`alone`, outside the Mac)?
    pub fn update(&mut self, held: bool, other: bool, alone: bool, now: f64) {
        if !held {
            *self = HoldToShow::default();
            return;
        }
        self.since.get_or_insert(now);
        if other && alone {
            self.spoiled = true;
        }
    }

    /// Held, and not as part of another shortcut.
    pub fn active(&self) -> bool {
        self.since.is_some() && !self.spoiled
    }

    /// Seconds left before the strip shows (zero: show it now), or `None` when it shouldn't.
    pub fn strip_in(&self, now: f64) -> Option<f64> {
        let since = self.since.filter(|_| !self.spoiled)?;
        Some((STRIP_DELAY - (now - since)).max(0.0))
    }
}

/// Did this frame bring a key, typed text, a copy / cut / paste or a click (anything
/// that makes a held ⌘ / Ctrl part of a shortcut)?
pub fn other_input(i: &egui::InputState) -> bool {
    i.pointer.any_pressed()
        || i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key { pressed: true, .. }
                    | egui::Event::Text(_)
                    | egui::Event::Copy
                    | egui::Event::Cut
                    | egui::Event::Paste(_)
            )
        })
}

/// Follow the ⌘ (Ctrl) key for this frame. Call once per frame, before anything takes the keys.
pub fn track_hold(ctx: &egui::Context) {
    let (held, other, now) = ctx.input(|i| (i.modifiers.command, other_input(i), i.time));
    let mut h = hold(ctx);
    h.update(held, other, !cfg!(target_os = "macos"), now);
    ctx.data_mut(|d| d.insert_temp(Id::unique("cmd-hold"), h));
}

/// The ⌘ (Ctrl) hold as followed by `track_hold`.
pub fn hold(ctx: &egui::Context) -> HoldToShow {
    ctx.data(|d| d.get_temp::<HoldToShow>(Id::unique("cmd-hold")))
        .unwrap_or_default()
}

/// CLIPCRAFT_SHOW_HINTS=1 shows the badges and strip without holding the key (for check pictures).
pub fn hints_forced() -> bool {
    static FORCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FORCE.get_or_init(|| crate::hooks::is_set("CLIPCRAFT_SHOW_HINTS"))
}

/// Is a dialog open over the window? Then the window's own badges stay hidden.
pub fn set_dialog_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("dialog-open"), open));
}

fn dialog_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::unique("dialog-open")))
        .unwrap_or(false)
}

/// Paint the shortcut badge of a wide control (a sidebar item, a search field) while ⌘ is held:
/// inside its trailing end, vertically centred, where these controls keep free room (`01-12`).
/// A narrow one (a rail item) gets it on its top edge like a button.
pub fn paint_hint(ctx: &egui::Context, rect: Rect, text: &str) {
    let at = if rect.width() >= TRAILING_MIN_W {
        BadgeAt::Trailing
    } else {
        BadgeAt::TopCentre
    };
    paint_badge(ctx, egui::Order::Background, rect, text, at);
}

/// The narrowest control whose badge goes inside its trailing end.
const TRAILING_MIN_W: f32 = 120.0;

/// The badge of a control on a given layer, centred on its top edge (spec §4.12): badges of the
/// window sit just above its panels (so a dialog covers them), badges inside a dialog or menu
/// sit above that dialog.
pub fn paint_hint_on(ctx: &egui::Context, widget_order: egui::Order, rect: Rect, text: &str) {
    paint_badge(ctx, widget_order, rect, text, BadgeAt::TopCentre);
}

/// How visible the shortcut badges and row keycaps are this frame (0 hidden … 1 shown): ⌘ (Ctrl)
/// held, badges on in Settings → Shortcuts, no dialog over the window. A fade, so it stays (at
/// `MOTION_FAST`) when motion is reduced.
pub fn hints_alpha(ctx: &egui::Context) -> f32 {
    let on = hint_prefs(ctx).0 && command_held(ctx);
    fade(ctx, Id::unique("shortcut-hints"), on, tok::MOTION_FAST)
}

/// The same for the window's own rows and controls, which a dialog hides.
fn window_hints_alpha(ctx: &egui::Context) -> f32 {
    if dialog_open(ctx) {
        0.0
    } else {
        hints_alpha(ctx)
    }
}

/// Where the shortcut strip is (spec §5.3), so no badge or keycap is drawn over it: the strip of
/// the last frame (it is drawn after the content). `None` while it is hidden.
pub fn set_hint_block(ctx: &egui::Context, strip: Option<Rect>) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("hint-block"), strip));
}

fn hint_block(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Option<Rect>>(Id::unique("hint-block")))
        .flatten()
}

/// The last key of a chord as `sc` shows it: "⇧⌘F" → "F", "Ctrl+Shift+F" → "F", "⌃Space" →
/// "Space", "⌘1–9" → "1–9".
pub fn last_key(chord: &str) -> &str {
    if let Some((_, k)) = chord.rsplit_once('+').filter(|(_, k)| !k.is_empty()) {
        return k;
    }
    chord.trim_start_matches(['⌘', '⌥', '⇧', '⌃'])
}

/// What a badge on a control `control_w` wide says (spec §4.12): the whole chord when its badge
/// fits on the control, else only its last key, else nothing (the strip names it). The widths
/// are the badges' (text and padding).
pub fn badge_label<'a>(
    chord: &'a str,
    chord_w: f32,
    last: &'a str,
    last_w: f32,
    control_w: f32,
) -> Option<&'a str> {
    if chord_w <= control_w {
        Some(chord)
    } else if last_w <= control_w {
        Some(last)
    } else {
        None
    }
}

/// Where a badge `size` sits on `control`: centred on its top edge (y = top − 8), or inside the
/// trailing end of a wide control; then moved into `screen` if it would leave it.
pub fn badge_rect(control: Rect, size: Vec2, at: BadgeAt, screen: Rect) -> Rect {
    let r = match at {
        BadgeAt::TopCentre => Rect::from_center_size(pos2(control.center().x, control.top()), size),
        BadgeAt::Trailing => Rect::from_center_size(
            pos2(control.right() - 8.0 - size.x / 2.0, control.center().y),
            size,
        ),
        BadgeAt::RowIndex => Rect::from_center_size(row_index_center(control), size),
    };
    let dx =
        (screen.left() + 1.0 - r.left()).max(0.0) + (screen.right() - 1.0 - r.right()).min(0.0);
    let dy =
        (screen.top() + 1.0 - r.top()).max(0.0) + (screen.bottom() - 1.0 - r.bottom()).min(0.0);
    r.translate(vec2(dx, dy))
}

/// The middle of a row's index slot, for a row whose rect was shrunk by (4, 6) as the callers of
/// `paint_hint_in` pass it: the slot is 20 wide after the 4-point padding and the selection bar
/// (`widgets::list_row`).
fn row_index_center(r: Rect) -> Pos2 {
    pos2(
        r.left() - 4.0 + 4.0 + tok::ROW_BAR.0 + 4.0 + tok::ROW_INDEX_W / 2.0,
        r.center().y,
    )
}

/// May a badge go at `r`? Not over a badge already placed this frame on its layer, nor over the
/// strip (#32: two badges used to sit on top of each other, and row badges over the strip).
/// Badges never move away from their control to make room: one that would overlap is left out.
pub fn badge_spot(r: Rect, placed: &[Rect], block: Option<Rect>) -> Option<Rect> {
    let clear = !placed.iter().any(|p| p.expand(1.0).intersects(r))
        && !block.is_some_and(|b| b.intersects(r));
    clear.then_some(r)
}

/// Where a badge sits on the thing it labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeAt {
    /// Centred on the control's top edge (buttons, fields, segments; spec §4.12).
    TopCentre,
    /// Inside the trailing end, vertically centred (sidebar items, the search field).
    Trailing,
    /// A keycap in place of a list row's index (spec §4.3): nothing moves.
    RowIndex,
}

fn paint_badge(
    ctx: &egui::Context,
    widget_order: egui::Order,
    rect: Rect,
    text: &str,
    at: BadgeAt,
) {
    // Badges of the window don't show through a dialog that is open over it.
    let a = if widget_order == egui::Order::Background {
        window_hints_alpha(ctx)
    } else {
        hints_alpha(ctx)
    };
    if a <= 0.02 || text.is_empty() {
        return;
    }
    let pal = pal(ctx);
    let layer = if widget_order == egui::Order::Background {
        egui::LayerId::new(egui::Order::Middle, Id::unique("shortcut-hint-layer"))
    } else {
        egui::LayerId::new(egui::Order::Tooltip, Id::unique("shortcut-hint-layer-top"))
    };
    let painter = ctx.layer_painter(layer);
    // Proportional letters: in the mono font "⌘O" reads as "⌘0" (#32).
    let font = font_at(ctx, Step::Caption, Weight::Medium);
    let width = |s: &str| {
        painter
            .layout_no_wrap(s.to_string(), font.clone(), pal.surface)
            .size()
            .x
            + 8.0
    };
    let (label, size) = if at == BadgeAt::RowIndex {
        // A keycap with the digit, in the row's 20-point index slot.
        let k = last_key(text);
        (k, vec2(width(k).max(tok::KEYCAP_H), tok::KEYCAP_H))
    } else {
        let last = last_key(text);
        let room = if at == BadgeAt::Trailing {
            rect.width() - 16.0
        } else {
            rect.width()
        };
        let Some(label) = badge_label(text, width(text), last, width(last), room) else {
            return;
        };
        (label, vec2(width(label), tok::HINT_H))
    };
    let Some(r) = place_badge(ctx, layer, badge_rect(rect, size, at, ctx.content_rect())) else {
        return;
    };
    let galley = painter.layout_no_wrap(label.to_string(), font, pal.surface);
    let k = (255.0 * a) as u8;
    if at == BadgeAt::RowIndex {
        // A neutral keycap (spec §4.12), opaque so the index under it is gone.
        painter.rect_filled(
            r,
            CornerRadius::same(tok::R_BADGE),
            alpha(over(pal.hover, pal.surface), k),
        );
        if pal.theme == ColorTheme::HighContrast {
            painter.rect_stroke(
                r,
                CornerRadius::same(tok::R_BADGE),
                Stroke::new(1.0, alpha(pal.border_control, k)),
                StrokeKind::Inside,
            );
        }
        painter.galley_with_override_text_color(
            r.center() - galley.size() / 2.0,
            galley,
            alpha(pal.text_secondary, k),
        );
    } else {
        // The shortcut badge (spec §4.12): `surface` text on `text_primary`, 16 high, radius 4.
        painter.rect_filled(
            r,
            CornerRadius::same(tok::R_BADGE),
            alpha(pal.text_primary, k),
        );
        painter.galley_with_override_text_color(
            r.center() - galley.size() / 2.0,
            galley,
            alpha(pal.surface, k),
        );
    }
}

/// Note a badge on its layer for this frame, or leave it out when it would overlap one already
/// there or the strip.
fn place_badge(ctx: &egui::Context, layer: egui::LayerId, r: Rect) -> Option<Rect> {
    let key = Id::unique("badges-placed").with(layer.order);
    let frame = ctx.cumulative_pass_nr();
    let mut placed = ctx
        .data(|d| d.get_temp::<(u64, Vec<Rect>)>(key))
        .filter(|(f, _)| *f == frame)
        .map(|(_, v)| v)
        .unwrap_or_default();
    let block = if layer.order == egui::Order::Middle {
        hint_block(ctx)
    } else {
        None
    };
    let r = badge_spot(r, &placed, block)?;
    placed.push(r);
    ctx.data_mut(|d| d.insert_temp(key, (frame, placed)));
    Some(r)
}

/// The badges and keycaps placed on the window's badge layer in the last frame (for tests).
#[cfg(test)]
pub fn placed_badges(ctx: &egui::Context) -> Vec<Rect> {
    ctx.data(|d| {
        d.get_temp::<(u64, Vec<Rect>)>(Id::unique("badges-placed").with(egui::Order::Middle))
    })
    .map(|(_, v)| v)
    .unwrap_or_default()
}

/// `.hint("⌘", "P")` on any widget response: shows its shortcut while ⌘ is held.
pub trait Hint {
    fn hint(self, mods: &str, key: &str) -> Self;
}

impl Hint for Response {
    fn hint(self, mods: &str, key: &str) -> Self {
        // Not for a widget scrolled or pushed out of view (its badge would float over other things).
        if self.interact_rect.is_positive() {
            paint_hint_on(&self.ctx, self.layer_id.order, self.rect, &sc(mods, key));
        }
        self
    }
}

/// The keycap of a list row (⌘1–9): while ⌘ / Ctrl is held the row's index becomes a keycap with
/// its digit in the same slot (spec §4.3, §6.9), so nothing moves; only while the row is in view
/// and clear of the strip. `rect` is the row shrunk by (4, 6).
pub fn paint_hint_in(ui: &egui::Ui, rect: Rect, text: &str) {
    if ui.clip_rect().contains(row_index_center(rect)) {
        paint_badge(
            ui.ctx(),
            egui::Order::Background,
            rect,
            text,
            BadgeAt::RowIndex,
        );
    }
}

/// How much of a row's index shows (1 − the keycap's fade): `widgets::list_row` fades the digit
/// out while its keycap fades in.
pub fn row_index_alpha(ctx: &egui::Context) -> f32 {
    1.0 - window_hints_alpha(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ctrl+C typed slowly: Ctrl down at 0.0, C at 0.1, Ctrl still held at 0.7 and 1.0.
    fn slow_copy(alone: bool) -> Vec<Option<f64>> {
        let mut h = HoldToShow::default();
        [(0.0, false), (0.1, true), (0.7, false), (1.0, false)]
            .into_iter()
            .map(|(now, other)| {
                h.update(true, other, alone, now);
                h.strip_in(now)
            })
            .collect()
    }

    #[test]
    fn holding_ctrl_through_a_copy_popped_the_strip_up() {
        // #32 reproduced with the rule the Mac keeps: the strip shows at 0.7 s, mid-Ctrl+C.
        assert_eq!(slow_copy(false).last(), Some(&Some(0.0)));
    }

    #[test]
    fn ctrl_must_be_held_alone_outside_the_mac() {
        assert!(
            slow_copy(true)
                .iter()
                .skip(1)
                .all(std::option::Option::is_none)
        );
        // Let go and hold it alone: the strip comes after the usual wait.
        let mut h = HoldToShow::default();
        h.update(true, true, true, 0.0);
        assert!(!h.active());
        h.update(false, false, true, 0.2);
        h.update(true, false, true, 0.3);
        assert!(h.active());
        assert!(h.strip_in(0.5).is_some_and(|s| s > 0.0));
        assert_eq!(h.strip_in(0.9), Some(0.0));
    }

    #[test]
    fn copy_and_paste_count_as_other_keys() {
        let ctx = egui::Context::default();
        for e in [
            egui::Event::Copy,
            egui::Event::Paste("x".into()),
            egui::Event::Text("c".into()),
        ] {
            let mut other = false;
            let input = egui::RawInput {
                events: vec![e],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| other = ui.input(other_input));
            out.textures_delta.clear();
            assert!(other);
        }
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(!ui.input(other_input));
        });
        out.textures_delta.clear();
    }

    /// Spec §4.12 (rewrite of the #32 test): a badge is centred on its control's top edge, moved
    /// into the window when it would leave it, never wider than its control, and never on top of
    /// another badge or the strip.
    #[test]
    fn badges_never_overlap_and_stay_in_the_window() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
        let size = vec2(30.0, tok::HINT_H);
        // Buttons in a row 8 apart (the detail panel's action row), and one at each window edge.
        let controls: Vec<Rect> = [2.0, 60.0, 100.0, 140.0, 366.0]
            .iter()
            .map(|x| Rect::from_min_size(pos2(*x, 4.0), vec2(32.0, 32.0)))
            .collect();
        let strip = Rect::from_min_max(pos2(0.0, 240.0), pos2(400.0, 300.0));
        let mut placed: Vec<Rect> = Vec::new();
        for c in &controls {
            let r = badge_rect(*c, size, BadgeAt::TopCentre, screen);
            assert!(screen.contains_rect(r), "{r:?} leaves the window");
            assert!(r.width() <= c.width(), "{r:?} is wider than its control");
            // Centred on the top edge, only moved down into the window.
            assert_eq!(r.center().x, c.center().x);
            assert!(r.center().y >= c.top() && r.top() <= c.top());
            if let Some(r) = badge_spot(r, &placed, Some(strip)) {
                placed.push(r);
            }
        }
        // 8 apart, every badge fits: all five are shown, none on another.
        assert_eq!(placed.len(), controls.len());
        for (i, a) in placed.iter().enumerate() {
            assert!(
                placed.iter().skip(i + 1).all(|b| !a.intersects(*b)),
                "{a:?} overlaps"
            );
        }
        // A badge that would sit on another one, or on the strip, is left out (never moved).
        assert_eq!(
            badge_spot(placed[1].translate(vec2(5.0, 0.0)), &placed, None),
            None
        );
        let low = badge_rect(
            Rect::from_min_size(pos2(200.0, 236.0), vec2(32.0, 32.0)),
            size,
            BadgeAt::TopCentre,
            screen,
        );
        assert_eq!(badge_spot(low, &[], Some(strip)), None);
        // A badge with nothing in the way stays where it was.
        let free = badge_rect(
            Rect::from_min_size(pos2(200.0, 100.0), vec2(32.0, 32.0)),
            size,
            BadgeAt::TopCentre,
            screen,
        );
        assert_eq!(free.center(), pos2(216.0, 100.0));
        assert_eq!(badge_spot(free, &placed, Some(strip)), Some(free));
    }

    /// Spec §4.12: a chord too wide for its control shows its last key; when even that doesn't
    /// fit, no badge (the strip names it).
    #[test]
    fn a_badge_is_never_wider_than_its_control() {
        assert_eq!(badge_label("⌘⏎", 30.0, "⏎", 18.0, 32.0), Some("⌘⏎"));
        assert_eq!(badge_label("⇧⌘F", 40.0, "F", 16.0, 32.0), Some("F"));
        assert_eq!(
            badge_label("Ctrl+Backspace", 90.0, "Backspace", 64.0, 32.0),
            None
        );
        for (chord, last) in [
            ("⇧⌘F", "F"),
            ("Ctrl+Shift+F", "F"),
            ("⌃Space", "Space"),
            ("Ctrl+Space", "Space"),
            ("⌘1–9", "1–9"),
            ("⌘⌫", "⌫"),
            ("⏎", "⏎"),
            ("esc", "esc"),
        ] {
            assert_eq!(last_key(chord), last, "{chord}");
        }
    }

    /// Spec §4.3: a row's keycap sits in its 20-point index slot, centred on the row, so nothing
    /// moves while it shows.
    #[test]
    fn row_keycaps_sit_in_the_index_slot() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
        let row = Rect::from_min_size(pos2(10.0, 50.0), vec2(300.0, 40.0));
        let r = badge_rect(
            row.shrink2(vec2(4.0, 6.0)),
            vec2(tok::KEYCAP_H, tok::KEYCAP_H),
            BadgeAt::RowIndex,
            screen,
        );
        let slot_left = row.left() + 4.0 + tok::ROW_BAR.0 + 4.0;
        assert_eq!(
            r.center(),
            pos2(slot_left + tok::ROW_INDEX_W / 2.0, row.center().y)
        );
        assert!(r.left() >= slot_left - 0.01 && r.right() <= slot_left + tok::ROW_INDEX_W + 0.01);
    }

    /// From the #79 review: the ring is drawn without the window's focus only in a check
    /// picture that pressed Tab, never in a normal run that has CLIPCRAFT_TAB set.
    #[test]
    fn focus_ring_is_forced_only_for_check_pictures() {
        let three = std::ffi::OsStr::new("3");
        assert!(forces_focus_ring(true, Some(three)));
        assert!(!forces_focus_ring(false, Some(three)));
        assert!(!forces_focus_ring(true, None));
        assert!(!forces_focus_ring(false, None));
    }

    /// Reduce motion (spec §2.4, `00-06`): every movement is instant, but opacity fades stay, at
    /// `MOTION_FAST`. Without it both take their time.
    #[test]
    fn reduce_motion_keeps_only_opacity_fades() {
        assert_eq!(move_secs(true, tok::MOTION_BASE), 0.0);
        assert_eq!(fade_secs(true, tok::MOTION_BASE), tok::MOTION_FAST);
        assert_eq!(fade_secs(true, tok::MOTION_FAST), tok::MOTION_FAST);
        assert_eq!((move_secs(false, 0.2), fade_secs(false, 0.2)), (0.2, 0.2));
        for reduce in [true, false] {
            let ctx = egui::Context::default();
            set_reduce_motion(&ctx, reduce);
            let (a, f) = (Id::unique("move"), Id::unique("fade"));
            let at = |t: f64| egui::RawInput {
                time: Some(t),
                predicted_dt: 1.0 / 60.0,
                ..Default::default()
            };
            let mut got = (0.0, 0.0, 0.0);
            for (i, t) in [0.0, 1.0 / 60.0, 2.0 / 60.0].into_iter().enumerate() {
                let on = i > 0;
                let mut out = ctx.run_ui(at(t), |ui| {
                    got = (
                        anim(ui.ctx(), a, on, tok::MOTION_BASE),
                        fade(ui.ctx(), f, on, tok::MOTION_BASE),
                        follow(
                            ui.ctx(),
                            a.with("f"),
                            if on { 10.0 } else { 0.0 },
                            tok::MOTION_BASE,
                        ),
                    );
                });
                out.textures_delta.clear();
            }
            let (moved, faded, followed) = got;
            if reduce {
                assert_eq!(moved, 1.0, "a movement jumps to its end");
                assert_eq!(followed, 10.0, "a followed value jumps too");
                assert!(faded > 0.0 && faded < 1.0, "a fade still fades: {faded}");
            } else {
                assert!(moved < 1.0 && faded < 1.0 && followed < 10.0, "{got:?}");
            }
        }
    }

    #[test]
    fn os_and_control_radius() {
        assert_eq!(os_from(true, false, None), Os::Mac);
        assert_eq!(os_from(false, true, Some("KDE")), Os::Windows);
        assert_eq!(os_from(false, false, Some("KDE")), Os::Kde);
        assert_eq!(os_from(false, false, Some("ubuntu:GNOME")), Os::Gnome);
        assert_eq!(os_from(false, false, None), Os::Gnome);
        assert_eq!(
            [Os::Mac, Os::Windows, Os::Gnome, Os::Kde].map(control_radius_for),
            [6, 4, 6, 4]
        );
    }

    /// The list's bottom fade never covers a selected row on screen (a tall picture row at the
    /// end of the view): it starts under the row, or is left out.
    #[test]
    fn list_fade_never_covers_the_selected_row() {
        let view = Rect::from_min_max(pos2(0.0, 40.0), pos2(380.0, 440.0));
        assert_eq!(fade_band(view, 0.0, None), None, "nothing below: no fade");
        assert_eq!(fade_band(view, 100.0, None), Some((404.0, 440.0)));
        assert_eq!(
            fade_band(view, 20.0, None),
            Some((420.0, 440.0)),
            "shorter near the end"
        );
        // A 72-point picture row selected near the bottom: the fade starts under it.
        let row = Rect::from_min_max(pos2(0.0, 360.0), pos2(380.0, 432.0));
        assert_eq!(fade_band(view, 100.0, Some(row)), Some((432.0, 440.0)));
        // Reaching the bottom (or cut by it): no fade at all.
        for bottom in [438.0, 440.0, 470.0] {
            let row = Rect::from_min_max(pos2(0.0, bottom - 72.0), pos2(380.0, bottom));
            assert_eq!(fade_band(view, 100.0, Some(row)), None, "row to {bottom}");
        }
        // A selected row well above the fade, or scrolled out of view, changes nothing.
        for row in [
            Rect::from_min_max(pos2(0.0, 100.0), pos2(380.0, 140.0)),
            Rect::from_min_max(pos2(0.0, 500.0), pos2(380.0, 540.0)),
        ] {
            assert_eq!(fade_band(view, 100.0, Some(row)), Some((404.0, 440.0)));
        }
    }

    /// Shortcut labels per system (`10-05`): Mac symbols in Apple's order ⌃ ⌥ ⇧ ⌘ whatever order
    /// the caller wrote, then the key; words Ctrl+Alt+Shift+key elsewhere, Return as Enter.
    #[test]
    fn shortcut_labels_per_system() {
        assert_eq!(sc_for(Os::Mac, "⇧⌘", "V"), "⇧⌘V");
        assert_eq!(sc_for(Os::Mac, "⌘⇧", "V"), "⇧⌘V");
        assert_eq!(sc_for(Os::Mac, "⌘⌥", "⌫"), "⌥⌘⌫");
        assert_eq!(sc_for(Os::Mac, "⌘⇧⌥⌃", "K"), "⌃⌥⇧⌘K");
        assert_eq!(sc_for(Os::Mac, "⌘", "⏎"), "⌘⏎");
        for os in [Os::Windows, Os::Gnome, Os::Kde] {
            assert_eq!(sc_for(os, "⇧⌘", "V"), "Ctrl+Shift+V");
            assert_eq!(sc_for(os, "⌘⌥", "⌫"), "Ctrl+Alt+Backspace");
            assert_eq!(sc_for(os, "⌘", "⏎"), "Ctrl+Enter");
            assert_eq!(sc_for(os, "⌃", "Space"), "Ctrl+Space");
        }
    }

    /// The per-system words (spec §5.2): Return / Enter, ⌘ / Ctrl, ⌥ Option / Alt, and each
    /// system's own name for its vault (`07-13`). No word names two systems ("X / Y").
    #[test]
    fn words_per_system() {
        let all = [Os::Mac, Os::Windows, Os::Gnome, Os::Kde];
        assert_eq!(
            all.map(|o| os_word_for(o, Word::Return)),
            ["Return", "Enter", "Enter", "Enter"]
        );
        assert_eq!(
            all.map(|o| os_word_for(o, Word::Command)),
            ["⌘", "Ctrl", "Ctrl", "Ctrl"]
        );
        assert_eq!(
            all.map(|o| os_word_for(o, Word::Alt)),
            ["⌥ Option", "Alt", "Alt", "Alt"]
        );
        assert_eq!(
            all.map(|o| os_word_for(o, Word::Vault)),
            [
                "your macOS Keychain",
                "Windows Credential Manager",
                "your system keyring (Secret Service)",
                "your system keyring (Secret Service)"
            ]
        );
        for o in all {
            for w in [Word::Return, Word::Command, Word::Alt, Word::Vault] {
                let word = os_word_for(o, w);
                assert!(!word.contains(" / "), "{o:?} {w:?}: {word}");
            }
            // The vault's name is shown inside translated sentences, so it has its Portuguese.
            let vault = os_word_for(o, Word::Vault);
            assert!(
                crate::i18n::translated_in_every_language(vault),
                "{vault} has its translations"
            );
        }
    }

    #[test]
    fn contrast_matches_known_values() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(hex(0x223052), hex(0x0B1020)) - 1.45).abs() < 0.01); // the old edge, from #24
    }
}

/// WCAG contrast over every palette the app can show (spec §7.3): the six theme cards (Light,
/// Dark, Midnight, Sepia, Forest, High contrast) × the seven accents, each built by `palette_for`,
/// the call the app makes. Successor of the 0.4 tests `control_edges_reach_three_to_one_in_both_themes`,
/// `text_colors_reach_four_and_a_half_to_one_in_both_themes`, `light_grid_is_fainter`,
/// `egui_weak_text_is_the_weak_color`, `egui_widgets_use_the_strong_edge` and
/// `badge_text_reaches_four_and_a_half_to_one`.
#[cfg(test)]
mod contrast_tests {
    use super::*;

    const TEXT: f64 = 4.5;
    const UI: f64 = 3.0;
    /// Headroom on the selected row, where the eye is (critique M1).
    const HEAD_TEXT: f64 = 5.0;
    const HEAD_UI: f64 = 3.3;
    /// Same-hue fills told apart by lightness (critique M15).
    const DISTINCT: f64 = 1.08;

    /// The six theme cards as (name, base dark, colour theme).
    const CARDS: [(&str, bool, ColorTheme); 6] = [
        ("Light", false, ColorTheme::Default),
        ("Dark", true, ColorTheme::Default),
        ("Midnight", true, ColorTheme::Midnight),
        ("Sepia", false, ColorTheme::Sepia),
        ("Forest", true, ColorTheme::Forest),
        ("High contrast", true, ColorTheme::HighContrast),
    ];

    /// All 36 (label, prefs, palette), as the app builds them.
    pub(super) fn palettes() -> Vec<(String, Prefs, Pal)> {
        let mut out = Vec::new();
        for (name, dark, color) in CARDS {
            for accent in Accent::ALL {
                let p = Prefs {
                    color,
                    accent,
                    ..Prefs::default()
                };
                out.push((format!("{name} + {accent:?}"), p, palette_for(dark, &p)));
            }
        }
        out
    }

    /// `pairs` that fall below their target, as "theme + accent: fg on bg is r:1 (needs n)".
    fn low(label: &str, pairs: &[(&str, Color32, &str, Color32, f64)]) -> Vec<String> {
        pairs
            .iter()
            .filter_map(|(f, fg, b, bg, need)| {
                let r = contrast(*fg, *bg);
                (r < *need).then(|| format!("{label}: {f} on {b} is {r:.2}:1 (needs {need})"))
            })
            .collect()
    }

    fn texts(p: &Pal) -> [(&'static str, Color32); 4] {
        [
            ("text/primary", p.text_primary),
            ("text/secondary", p.text_secondary),
            ("text/tertiary", p.text_tertiary),
            ("accent/text", p.accent_text),
        ]
    }

    fn kinds(p: &Pal) -> [(&'static str, Color32); 5] {
        [
            ("kind/pinned", p.pinned),
            ("kind/temporary", p.temporary),
            ("kind/secret", p.secret),
            ("state/danger", p.danger),
            ("state/success", p.success),
        ]
    }

    fn surfaces(p: &Pal) -> [(&'static str, Color32); 4] {
        [
            ("bg/window", p.window),
            ("bg/sidebar", p.sidebar),
            ("bg/surface", p.surface),
            ("bg/raised", p.raised),
        ]
    }

    /// A fill with another colour at 10 % over it (a primary or danger-fill button's hover).
    fn hover_over(fill: Color32, on: Color32) -> Color32 {
        over(alpha(on, 26), fill)
    }

    /// 1. The token pairs of tokens.py (and the button hover fills it leaves out).
    #[test]
    fn token_pairs_reach_aa_in_every_theme_and_accent() {
        let mut bad = Vec::new();
        for (label, _, p) in palettes() {
            let mut pairs = Vec::new();
            let mut bgs = surfaces(&p).to_vec();
            bgs.push(("bg/hover", p.hover));
            bgs.push(("bg/selected", p.selected));
            for (f, fg) in texts(&p) {
                for (b, bg) in &bgs {
                    let need = if (f, *b) == ("text/tertiary", "bg/selected") {
                        HEAD_TEXT
                    } else {
                        TEXT
                    };
                    pairs.push((f, fg, *b, *bg, need));
                }
            }
            for (f, fg) in kinds(&p) {
                for (b, bg) in surfaces(&p)
                    .into_iter()
                    .chain([("bg/selected", p.selected)])
                {
                    pairs.push((f, fg, b, bg, TEXT));
                }
            }
            pairs.extend([
                (
                    "accent/on-fill",
                    p.accent_on_fill,
                    "accent/fill",
                    p.accent_fill,
                    TEXT,
                ),
                (
                    "accent/on-fill",
                    p.accent_on_fill,
                    "primary button hover",
                    hover_over(p.accent_fill, p.accent_on_fill),
                    TEXT,
                ),
                (
                    "state/on-danger",
                    p.on_danger,
                    "state/danger-fill",
                    p.danger_fill,
                    TEXT,
                ),
                (
                    "state/on-danger",
                    p.on_danger,
                    "danger button hover",
                    hover_over(p.danger_fill, p.on_danger),
                    TEXT,
                ),
                ("kind/pinned", p.pinned, "kind/pinned-bg", p.pinned_bg, TEXT),
                (
                    "kind/temporary",
                    p.temporary,
                    "kind/temporary-bg",
                    p.temporary_bg,
                    TEXT,
                ),
                ("kind/secret", p.secret, "kind/secret-bg", p.secret_bg, TEXT),
                (
                    "state/danger",
                    p.danger,
                    "state/danger-bg",
                    p.danger_bg,
                    TEXT,
                ),
                (
                    "state/success",
                    p.success,
                    "state/success-bg",
                    p.success_bg,
                    TEXT,
                ),
                (
                    "text/primary",
                    p.text_primary,
                    "kind/pinned-bg",
                    p.pinned_bg,
                    TEXT,
                ),
                (
                    "text/primary",
                    p.text_primary,
                    "kind/temporary-bg",
                    p.temporary_bg,
                    TEXT,
                ),
                (
                    "text/primary",
                    p.text_primary,
                    "kind/secret-bg",
                    p.secret_bg,
                    TEXT,
                ),
                (
                    "text/primary",
                    p.text_primary,
                    "state/danger-bg",
                    p.danger_bg,
                    TEXT,
                ),
                (
                    "text/primary",
                    p.text_primary,
                    "state/success-bg",
                    p.success_bg,
                    TEXT,
                ),
                (
                    "bg/surface",
                    p.surface,
                    "text/primary (shortcut badge)",
                    p.text_primary,
                    TEXT,
                ),
                ("focus/ring", p.focus_ring, "bg/selected", p.selected, UI),
                ("accent/fill", p.accent_fill, "bg/selected", p.selected, UI),
                (
                    "border/control",
                    p.border_control,
                    "bg/selected",
                    p.selected,
                    HEAD_UI,
                ),
                ("border/control", p.border_control, "bg/hover", p.hover, UI),
            ]);
            for (f, fg) in [
                ("code/keyword", p.code_keyword),
                ("code/string", p.code_string),
                ("code/number", p.code_number),
                ("code/comment", p.code_comment),
            ] {
                pairs.push((f, fg, "bg/surface", p.surface, TEXT));
                pairs.push((f, fg, "bg/window", p.window, TEXT));
            }
            for (b, bg) in surfaces(&p) {
                for (f, fg) in [
                    ("border/control", p.border_control),
                    ("focus/ring", p.focus_ring),
                    ("accent/fill", p.accent_fill),
                    ("state/danger-fill", p.danger_fill),
                ] {
                    pairs.push((f, fg, b, bg, UI));
                }
            }
            bad.extend(low(&label, &pairs));
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// 2. Glass at "Clear", composited over the worst thing behind it (a major grid line).
    #[test]
    fn text_on_clear_glass_reaches_aa() {
        let mut bad = Vec::new();
        for (label, _, p) in palettes() {
            let behind = over(grid_line(&p, true), p.window);
            let mut pairs = Vec::new();
            for (panel_name, panel) in [
                ("glass sidebar", Panel::Sidebar),
                ("glass surface", Panel::Surface),
            ] {
                let bg = over(glass_fill(&p, panel, 1.0), behind);
                for (f, fg) in texts(&p) {
                    pairs.push((f, fg, panel_name, bg, TEXT));
                }
                pairs.push(("border/control", p.border_control, panel_name, bg, UI));
            }
            bad.extend(low(&label, &pairs));
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// 3. Unselected rows sit on the window with the grid behind them.
    #[test]
    fn text_over_the_grid_reaches_aa() {
        let mut bad = Vec::new();
        for (label, _, p) in palettes() {
            let bg = over(grid_line(&p, true), p.window);
            let mut pairs: Vec<_> = texts(&p)
                .into_iter()
                .chain(kinds(&p))
                .map(|(f, fg)| (f, fg, "major grid line on bg/window", bg, TEXT))
                .collect();
            pairs.push((
                "border/control",
                p.border_control,
                "major grid line on bg/window",
                bg,
                UI,
            ));
            bad.extend(low(&label, &pairs));
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// 4. Same-hue fills are told apart by lightness too.
    #[test]
    fn same_hue_fills_differ_in_lightness() {
        for (label, _, p) in palettes() {
            let mut pairs = Vec::new();
            if matches!(
                p.theme,
                ColorTheme::Sepia | ColorTheme::Forest | ColorTheme::Midnight
            ) {
                pairs.push(("bg/selected", p.selected, "bg/hover", p.hover, DISTINCT));
            }
            if p.theme == ColorTheme::Sepia {
                pairs.push((
                    "kind/pinned-bg",
                    p.pinned_bg,
                    "bg/selected",
                    p.selected,
                    DISTINCT,
                ));
                pairs.push(("kind/pinned-bg", p.pinned_bg, "bg/hover", p.hover, DISTINCT));
            }
            let bad = low(&label, &pairs);
            assert!(bad.is_empty(), "{}", bad.join("\n"));
        }
    }

    /// 5. High contrast draws no glow, grid, glass or shadow, whatever the settings say.
    #[test]
    fn high_contrast_draws_no_effects() {
        for accent in Accent::ALL {
            for glow in [0.0, 0.6, 1.0, 1.5] {
                for glass in [0.0, 0.5, 1.0] {
                    for backdrop in [Backdrop::Animated, Backdrop::Still, Backdrop::Plain] {
                        let prefs = Prefs {
                            color: ColorTheme::HighContrast,
                            accent,
                            glow,
                            glass,
                            backdrop,
                            density: Density::Comfortable,
                        };
                        let p = palette_for(true, &prefs);
                        assert_eq!(glow_color(&p).a(), 0);
                        assert_eq!((grid_line(&p, false).a(), grid_line(&p, true).a()), (0, 0));
                        assert_eq!(glass_fill(&p, Panel::Sidebar, glass).a(), 255);
                        assert_eq!(glass_fill(&p, Panel::Surface, glass).a(), 255);
                        assert_eq!(p.shadow.a(), 0);
                        assert_eq!(p.glow, 0.0);
                    }
                }
            }
        }
        // The background is the window colour and nothing else (no grid lines).
        for backdrop in [Backdrop::Animated, Backdrop::Still] {
            let ctx = egui::Context::default();
            set_prefs(
                &ctx,
                Prefs {
                    color: ColorTheme::HighContrast,
                    glow: 1.5,
                    glass: 1.0,
                    backdrop,
                    ..Prefs::default()
                },
            );
            ctx.set_theme(egui::ThemePreference::Dark);
            let mut out = ctx.run_ui(super::a11y_check::input(vec![]), |ui| {
                background(ui, ui.max_rect());
            });
            out.textures_delta.clear();
            assert_eq!(out.shapes.len(), 1, "{backdrop:?}: only the window fill");
            // While the other themes draw their grid.
            set_prefs(
                &ctx,
                Prefs {
                    color: ColorTheme::Midnight,
                    backdrop,
                    ..Prefs::default()
                },
            );
            let mut out = ctx.run_ui(super::a11y_check::input(vec![]), |ui| {
                background(ui, ui.max_rect());
            });
            out.textures_delta.clear();
            assert!(
                out.shapes.len() > 10,
                "{backdrop:?}: Midnight draws the grid"
            );
        }
    }

    /// 6. The optional themes ignore the accent: all six give the same palette.
    #[test]
    fn optional_themes_ignore_the_accent() {
        for (name, dark, color) in CARDS.into_iter().filter(|c| c.2 != ColorTheme::Default) {
            let first = palette_for(
                dark,
                &Prefs {
                    color,
                    accent: Accent::Cyan,
                    ..Prefs::default()
                },
            );
            for accent in Accent::ALL {
                for base in [true, false] {
                    assert_eq!(
                        palette_for(
                            base,
                            &Prefs {
                                color,
                                accent,
                                ..Prefs::default()
                            }
                        ),
                        first,
                        "{name} + {accent:?}"
                    );
                }
            }
            assert_eq!(
                first.dark,
                color.base_dark().unwrap(),
                "{name}: its own base"
            );
        }
        // The Default theme does take it.
        let p = |accent| {
            palette_for(
                false,
                &Prefs {
                    accent,
                    ..Prefs::default()
                },
            )
        };
        assert_ne!(p(Accent::Cyan).accent_fill, p(Accent::Rose).accent_fill);
    }

    /// 7. egui's own style after `apply_style`, in every theme and accent: secondary text in the
    ///    tertiary token, and control edges at 3:1 on the window, surface and raised fills.
    #[test]
    fn egui_style_uses_the_tokens() {
        for (label, prefs, p) in palettes() {
            let ctx = egui::Context::default();
            set_prefs(&ctx, prefs);
            apply_style(&ctx);
            let slot = if p.dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            };
            let style = ctx.style_of(slot);
            assert_eq!(style.visuals.weak_text_color(), p.text_tertiary, "{label}");
            assert_eq!(style.visuals.panel_fill, p.window, "{label}");
            let w = &style.visuals.widgets;
            for (state, stroke) in [
                ("inactive", w.inactive.bg_stroke),
                ("hovered", w.hovered.bg_stroke),
                ("open", w.open.bg_stroke),
            ] {
                for (b, bg) in [
                    ("window", p.window),
                    ("surface", p.surface),
                    ("raised", p.raised),
                ] {
                    let r = contrast(stroke.color, bg);
                    assert!(
                        r >= UI && stroke.width >= 1.0,
                        "{label} {state} edge on {b}: {r:.2}:1"
                    );
                }
            }
            // The other slot holds the Default theme of the other base.
            let other = if p.dark {
                egui::Theme::Light
            } else {
                egui::Theme::Dark
            };
            let want = palette_for(
                !p.dark,
                &Prefs {
                    color: ColorTheme::Default,
                    ..prefs
                },
            );
            assert_eq!(
                ctx.style_of(other).visuals.panel_fill,
                want.window,
                "{label}: other slot"
            );
        }
    }

    /// #53, against the Slate badge: every badge kind (Secret, Pinned, Temporary, …) keeps its
    /// text at 4.5:1 in every theme and accent, on an opaque fill, never a see-through tint.
    #[test]
    fn badge_text_reaches_four_and_a_half_to_one() {
        use crate::widgets::{BadgeKind, badge_colors};
        // The fixed violet secrets had before Slate.
        const OLD_SECRET: Color32 = Color32::from_rgb(168, 130, 255);
        let mut bad = Vec::new();
        for (label, _, p) in palettes() {
            for kind in [
                BadgeKind::Neutral,
                BadgeKind::Accent,
                BadgeKind::New,
                BadgeKind::Pinned,
                BadgeKind::Temporary,
                BadgeKind::Secret,
                BadgeKind::Danger,
                BadgeKind::Success,
            ] {
                let name = format!("{kind:?}");
                let (fill, fg) = badge_colors(&p, kind);
                assert_eq!(fill.a(), 255, "{label}: {name} badge fill is opaque");
                let r = contrast(fg, fill);
                if r < TEXT {
                    bad.push(format!("{label}: {name} badge is {r:.2}:1"));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        // As the review measured it: the plain violet on a see-through tint of itself, in light,
        // was below 4.5:1 (#53), which is why badges no longer use one.
        let fill = over(OLD_SECRET.gamma_multiply(0.18), LIGHT.surface);
        assert!(contrast(OLD_SECRET, fill) < 4.5);
    }

    /// `palette_for`'s rules (spec §2.7).
    #[test]
    fn palette_for_follows_the_rules() {
        // Blue is Slate's own accent: Light + Blue and Dark + Blue are the themes exactly.
        let blue = |dark| {
            palette_for(
                dark,
                &Prefs {
                    accent: Accent::Blue,
                    glow: 1.0,
                    ..Prefs::default()
                },
            )
        };
        assert_eq!(blue(false), LIGHT);
        assert_eq!(blue(true), DARK);
        // An accent overwrites exactly its tokens; the focus ring is its fill in Light, its
        // text in Dark; the glow is its fill at the theme's glow alpha.
        for accent in Accent::ALL {
            for dark in [false, true] {
                let p = palette_for(
                    dark,
                    &Prefs {
                        accent,
                        ..Prefs::default()
                    },
                );
                let a = accent.tokens(dark);
                assert_eq!(
                    (p.accent_fill, p.accent_on_fill, p.accent_text, p.selected),
                    (a.fill, a.on_fill, a.text, a.selected)
                );
                assert_eq!(p.focus_ring, if dark { a.text } else { a.fill });
                let base = if dark { DARK } else { LIGHT };
                assert_eq!(
                    p.fx_glow,
                    Color32::from_rgba_unmultiplied(
                        a.fill.r(),
                        a.fill.g(),
                        a.fill.b(),
                        base.fx_glow.a()
                    )
                );
                assert_eq!(
                    (p.window, p.text_primary, p.danger),
                    (base.window, base.text_primary, base.danger)
                );
            }
        }
        // Glow scales the glow token's alpha (clamped), and Off draws none.
        for (color, dark) in [
            (ColorTheme::Default, false),
            (ColorTheme::Default, true),
            (ColorTheme::Sepia, false),
            (ColorTheme::Forest, true),
        ] {
            let at = |glow| {
                glow_color(&palette_for(
                    dark,
                    &Prefs {
                        color,
                        glow,
                        ..Prefs::default()
                    },
                ))
                .a()
            };
            let a = palette_for(
                dark,
                &Prefs {
                    color,
                    ..Prefs::default()
                },
            )
            .fx_glow
            .a();
            assert_eq!(at(0.0), 0);
            assert_eq!(at(1.0), a);
            assert_eq!(at(1.5), (a as f32 * 1.5).round().min(255.0) as u8);
            assert!(at(0.6) < at(1.0));
        }
        // Glass: 0 is solid, 1 the token's alpha, opaque base colour either way.
        let p = palette_for(false, &Prefs::default());
        assert_eq!(glass_fill(&p, Panel::Surface, 0.0), p.surface);
        assert_eq!(
            glass_fill(&p, Panel::Sidebar, 1.0).a(),
            p.fx_glass_sidebar.a()
        );
    }

    /// No text under 11 points (spec §2.2, #41).
    #[test]
    fn type_scale_is_eleven_points_or_more() {
        for s in tok::Step::ALL {
            assert!(s.size() >= 11.0 && s.line_height() > s.size(), "{s:?}");
        }
        let ctx = egui::Context::default();
        apply_style(&ctx);
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            assert!(ctx.style_of(theme).text_styles[&egui::TextStyle::Small].size >= 11.0);
        }
    }

    /// 8. The Rust tokens are the design's: every value of `T` and `ACCENTS` in
    ///    docs/wireframes/tools/tokens.py equals the palette `palette_for` gives. Change a colour
    ///    in both files in the same PR (and run `python3 docs/wireframes/tools/tokens.py`).
    #[test]
    fn rust_tokens_equal_tokens_py() {
        let py = include_str!("../../../docs/wireframes/tools/tokens.py");
        let parse = |h: &str| {
            let h = h.trim().trim_matches('"').trim_start_matches('#');
            let v = u32::from_str_radix(h, 16).unwrap_or_else(|_| panic!("bad colour {h}"));
            if h.len() == 6 {
                hexa(v << 8 | 0xFF)
            } else {
                hexa(v)
            }
        };
        let list = |s: &str| {
            s.split(',')
                .filter(|x| !x.trim().is_empty())
                .map(parse)
                .collect::<Vec<_>>()
        };
        // The T table: `"bg/window": ["#F6F7F9", …],` between `T = {` and the closing `}`.
        let t_start = py.find("\nT = {").expect("tokens.py has a T table");
        let t_block = &py[t_start..t_start + py[t_start..].find("\n}").unwrap()];
        let row = regex::Regex::new(r#""([a-z/-]+)":\s*\[([^\]]*)\]"#).unwrap();
        let mut t = std::collections::HashMap::new();
        for c in row.captures_iter(t_block) {
            t.insert(c[1].to_string(), list(&c[2]));
        }
        assert_eq!(
            t.len(),
            N_TOKENS + 1,
            "every token (and `desktop`) was read"
        );
        // The six themes, in the column order of `THEMES`.
        let themes = [LIGHT, DARK, MIDNIGHT, SEPIA, FOREST, HIGH_CONTRAST];
        for (i, pal) in themes.iter().enumerate() {
            for (name, c) in pal.tokens() {
                let want = t
                    .get(name)
                    .unwrap_or_else(|| panic!("{name} is not in tokens.py"))[i];
                assert_eq!(c, want, "{:?} {name}", pal.theme);
            }
            // And `palette_for` gives the constant for each card.
            let (_, dark, color) = CARDS[i];
            assert_eq!(
                palette_for(
                    dark,
                    &Prefs {
                        color,
                        accent: Accent::Blue,
                        glow: 1.0,
                        ..Prefs::default()
                    }
                ),
                *pal
            );
        }
        // ACCENTS: `"Cyan": {"Light": [fill, on-fill, text, selected], "Dark": […]},`.
        let acc = regex::Regex::new(
            r#""(\w+)":\s*\{"Light":\s*\[([^\]]*)\],\s*"Dark":\s*\[([^\]]*)\]\}"#,
        )
        .unwrap();
        let mut seen = 0;
        for c in acc.captures_iter(py) {
            let accent = Accent::ALL
                .into_iter()
                .find(|a| format!("{a:?}") == c[1])
                .unwrap_or_else(|| panic!("unknown accent {}", &c[1]));
            for (dark, col) in [(false, 2), (true, 3)] {
                let v = list(&c[col]);
                let a = accent.tokens(dark);
                assert_eq!(
                    [a.fill, a.on_fill, a.text, a.selected],
                    [v[0], v[1], v[2], v[3]],
                    "{accent:?} dark={dark}"
                );
                // `accent_value()` of tokens.py for every token of the Default theme.
                let pal = palette_for(
                    dark,
                    &Prefs {
                        accent,
                        glow: 1.0,
                        ..Prefs::default()
                    },
                );
                let col_i = if dark { 1 } else { 0 };
                for (name, got) in pal.tokens() {
                    let want = match name {
                        "accent/fill" => v[0],
                        "accent/on-fill" => v[1],
                        "accent/text" => v[2],
                        "bg/selected" => v[3],
                        "focus/ring" if accent == Accent::Blue => t["focus/ring"][col_i],
                        "focus/ring" => {
                            if dark {
                                v[2]
                            } else {
                                v[0]
                            }
                        }
                        "fx/glow" => Color32::from_rgba_unmultiplied(
                            v[0].r(),
                            v[0].g(),
                            v[0].b(),
                            t["fx/glow"][col_i].a(),
                        ),
                        _ => t[name][col_i],
                    };
                    assert_eq!(got, want, "{accent:?} dark={dark} {name}");
                }
            }
            seen += 1;
        }
        assert_eq!(seen, Accent::ALL.len(), "every accent was read");
    }

    /// Tours spec §6.4, checks 2 and 4: the tour dim keeps every text colour at AA on the
    /// dimmed window, sidebar and surface (and `text_tertiary` at 5.0 on a dimmed selected row),
    /// in all 36 palettes; High contrast has no dim; and every other theme does dim.
    #[test]
    fn tour_dim_keeps_tertiary_text_at_aa() {
        let mut bad = Vec::new();
        for (label, _, p) in palettes() {
            let dim = tour_dim(&p);
            if p.theme == ColorTheme::HighContrast {
                assert_eq!(dim.a(), 0, "{label}: High contrast draws no dim");
                continue;
            }
            assert!(dim.a() > 0, "{label}: the dim is on");
            assert!(
                dim.a() <= p.scrim.a() / 2 + 1,
                "{label}: at most half the scrim"
            );
            for (b, bg) in [
                ("window", p.window),
                ("sidebar", p.sidebar),
                ("surface", p.surface),
                ("selected", p.selected),
            ] {
                let dimmed = over(dim, bg);
                for (f, fg) in texts(&p).into_iter().take(3) {
                    let need = if b == "selected" && f == "text/tertiary" {
                        HEAD_TEXT
                    } else {
                        TEXT
                    };
                    bad.extend(low(&label, &[(f, fg, b, dimmed, need)]));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Tours spec §6.4, check 1: the ring (`accent_fill`) stands out at 3:1 against the
    /// surfaces an anchor sits on, undimmed (the anchor's own hole) and dimmed (the ring's outer
    /// edge meets the dim), in all 36 palettes.
    #[test]
    fn tour_ring_stands_out_dimmed_and_not() {
        let mut bad = Vec::new();
        for (label, _, p) in palettes() {
            let dim = tour_dim(&p);
            for (b, bg) in [
                ("window", p.window),
                ("sidebar", p.sidebar),
                ("surface", p.surface),
                ("raised", p.raised),
                ("selected", p.selected),
                ("hover", p.hover),
            ] {
                let bg = over(bg, p.window);
                bad.extend(low(
                    &label,
                    &[
                        ("accent/fill", p.accent_fill, b, bg, UI),
                        ("accent/fill", p.accent_fill, b, over(dim, bg), UI),
                    ],
                ));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}

/// Headless checks of what a screen reader gets from the hand-drawn controls (#41): egui
/// builds the AccessKit tree eframe hands to VoiceOver (and the Windows and Linux readers)
/// once `enable_accesskit` is on.
#[cfg(test)]
pub(crate) mod a11y_check {
    use eframe::egui::{self, Color32, accesskit};

    /// One node of the tree, as a screen reader would read it.
    #[derive(Debug, Clone)]
    pub struct Node {
        pub role: accesskit::Role,
        pub label: Option<String>,
        pub selected: Option<bool>,
        pub toggled: Option<accesskit::Toggled>,
        pub expanded: Option<bool>,
    }

    pub fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 600.0),
            )),
            events,
            ..Default::default()
        }
    }

    pub fn tab() -> egui::RawInput {
        input(vec![egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }])
    }

    /// A context with AccessKit on, as eframe makes it when a screen reader asks.
    pub fn context() -> egui::Context {
        let ctx = egui::Context::default();
        super::apply_style(&ctx);
        ctx.enable_accesskit();
        ctx
    }

    /// Run one frame; returns the tree's nodes and whether a focus ring was painted.
    pub fn frame(
        ctx: &egui::Context,
        input: egui::RawInput,
        ui_fn: impl FnMut(&mut egui::Ui),
    ) -> (Vec<Node>, bool) {
        let mut out = ctx.run_ui(input, ui_fn);
        out.textures_delta.clear(); // nothing is painted in a test
        let nodes = out
            .platform_output
            .accesskit_update
            .take()
            .map(|u| {
                u.nodes
                    .into_iter()
                    .map(|(_, n)| Node {
                        role: n.role(),
                        label: n.label().map(str::to_string),
                        selected: n.is_selected(),
                        toggled: n.toggled(),
                        expanded: n.is_expanded(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let ring = super::pal(ctx).focus_ring;
        let rings = out.shapes.iter().any(|s| is_ring(&s.shape, ring));
        (nodes, rings)
    }

    fn is_ring(s: &egui::Shape, color: Color32) -> bool {
        match s {
            egui::Shape::Rect(r) => {
                r.stroke.width == super::FOCUS_RING_W && r.stroke.color == color
            }
            egui::Shape::Circle(c) => {
                c.stroke.width == super::FOCUS_RING_W && c.stroke.color == color
            }
            egui::Shape::Vec(v) => v.iter().any(|s| is_ring(s, color)),
            _ => false,
        }
    }

    /// The node named `label`; fails with the whole tree when there is none.
    pub fn named<'a>(nodes: &'a [Node], label: &str) -> &'a Node {
        nodes
            .iter()
            .find(|n| n.label.as_deref() == Some(label))
            .unwrap_or_else(|| panic!("nothing is named {label:?} in {nodes:#?}"))
    }
}

#[cfg(test)]
mod a11y_tests {
    use super::a11y_check::{context, frame, input, named, tab};
    use crate::widgets as w;
    use eframe::egui::{self, accesskit::Role, accesskit::Toggled};

    /// A sidebar item read as a list item, as the Secrets and settings lists once drew theirs.
    fn list_item(
        ui: &mut egui::Ui,
        current: bool,
        icon: crate::icons::Icon,
        label: &str,
    ) -> egui::Response {
        w::sidebar_item(
            ui,
            &w::SidebarItem {
                icon: Some(icon),
                label,
                current,
                role: Some(Role::ListItem),
                ..Default::default()
            },
        )
    }

    /// #41 reproduced: before, a chip, a settings item or a ‹ › button painted on its own
    /// rectangle reached the tree as a nameless, roleless node (or not at all). Now each has
    /// its role, its name and its on / off or selected state.
    #[test]
    fn hand_drawn_controls_have_names_and_states() {
        let ctx = context();
        let draw = |ui: &mut egui::Ui| {
            ui.horizontal(|ui| {
                w::chip_with(ui, None, "All", Some(12), true);
                w::chip_with(ui, None, "Pinned", Some(2), false);
            });
            list_item(ui, true, crate::icons::Icon::Lock, "Bank card");
            list_item(ui, false, crate::icons::Icon::Lock, "Wi-Fi");
            w::button(ui, w::Kind::Primary, "Copy");
            w::button(ui, w::Kind::Secondary, "Cancel");
            use super::Named as _;
            w::icon_button_with(ui, crate::icons::Icon::Trash, "", false, true).named("Delete");
        };
        frame(&ctx, input(vec![]), draw);
        let (nodes, _) = frame(&ctx, input(vec![]), draw);
        let all = named(&nodes, &format!("{}  12", crate::i18n::t("All")));
        assert_eq!((all.role, all.toggled), (Role::Button, Some(Toggled::True)));
        assert_eq!(
            named(&nodes, &format!("{}  2", crate::i18n::t("Pinned"))).toggled,
            Some(Toggled::False)
        );
        let card = named(&nodes, "Bank card");
        assert_eq!((card.role, card.selected), (Role::ListItem, Some(true)));
        assert_eq!(named(&nodes, "Wi-Fi").selected, Some(false));
        assert_eq!(named(&nodes, crate::i18n::t("Copy")).role, Role::Button);
        assert_eq!(named(&nodes, crate::i18n::t("Cancel")).role, Role::Button);
        assert_eq!(named(&nodes, "Delete").role, Role::Button);
        // No clickable thing in the tree is left without a name.
        let nameless: Vec<_> = nodes
            .iter()
            .filter(|n| {
                matches!(n.role, Role::Button | Role::ListItem | Role::Tab) && n.label.is_none()
            })
            .collect();
        assert!(nameless.is_empty(), "nameless controls: {nameless:#?}");
    }

    /// #41: Tab moves the focus through the controls in the order they are laid out, and the
    /// focused one shows the 1.5-point ring (nothing did before, so the focus was invisible).
    #[test]
    fn tab_focus_shows_a_ring_in_layout_order() {
        let ctx = context();
        let mut ids = Vec::new();
        let mut draw = |ui: &mut egui::Ui| {
            ids = vec![
                w::chip_with(ui, None, "Text", None, false).id,
                list_item(ui, false, crate::icons::Icon::Gear, "General").id,
                w::button(ui, w::Kind::Primary, "Copy").id,
            ];
        };
        let (_, ring) = frame(&ctx, input(vec![]), &mut draw);
        assert!(!ring, "no ring before anything has the focus");
        let mut order = Vec::new();
        for _ in 0..3 {
            frame(&ctx, tab(), &mut draw);
            let (_, ring) = frame(&ctx, input(vec![]), &mut draw);
            assert!(ring, "the focused control shows its ring");
            order.push(
                ctx.memory(eframe::egui::Memory::focused)
                    .expect("Tab gave the focus to something"),
            );
        }
        assert_eq!(order, ids, "Tab follows the layout");
    }
}
