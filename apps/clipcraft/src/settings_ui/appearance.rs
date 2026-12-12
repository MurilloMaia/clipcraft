//! Settings → Appearance (spec §2.8): the theme cards, accents, effects and preview, and what
//! turns the stored choices into egui's theme and the title bar's.

use super::controls::*;
use super::language::*;
use crate::i18n::{t, tf};
use crate::store::{self, ThemeChoice};
use crate::theme::{self as th, AccentColors as _, ColorTheme, tok};
use crate::tour_ui::TourAnchor;
use crate::widgets::{self as w, Kind, StatusKind, checkbox, segmented};
use eframe::egui::{self, Align, CornerRadius, Layout, Margin, Sense, Stroke, pos2, vec2};

/// Settings → Appearance → Theme: the seven choices (spec §3.2). UI only: each one writes both
/// stored fields, `theme` (System / Light / Dark) and `color_theme`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeCard {
    System,
    Light,
    Dark,
    Midnight,
    Sepia,
    Forest,
    HighContrast,
}

impl ThemeCard {
    pub const ALL: [ThemeCard; 7] = [
        ThemeCard::System,
        ThemeCard::Light,
        ThemeCard::Dark,
        ThemeCard::Midnight,
        ThemeCard::Sepia,
        ThemeCard::Forest,
        ThemeCard::HighContrast,
    ];

    /// The card the stored fields show: an optional colour theme wins over `theme` (which holds
    /// its base); otherwise the card is `theme`.
    pub fn of(theme: ThemeChoice, color: ColorTheme) -> ThemeCard {
        match (color, theme) {
            (ColorTheme::Midnight, _) => ThemeCard::Midnight,
            (ColorTheme::Sepia, _) => ThemeCard::Sepia,
            (ColorTheme::Forest, _) => ThemeCard::Forest,
            (ColorTheme::HighContrast, _) => ThemeCard::HighContrast,
            (ColorTheme::Default, ThemeChoice::System) => ThemeCard::System,
            (ColorTheme::Default, ThemeChoice::Light) => ThemeCard::Light,
            (ColorTheme::Default, ThemeChoice::Dark) => ThemeCard::Dark,
        }
    }

    /// The (theme, colour theme) this card stores. The optional themes store their base in
    /// `theme`, so an older ClipCraft (which ignores `color_theme`) shows the matching Light or
    /// Dark look instead of resetting.
    pub fn fields(self) -> (ThemeChoice, ColorTheme) {
        match self {
            ThemeCard::System => (ThemeChoice::System, ColorTheme::Default),
            ThemeCard::Light => (ThemeChoice::Light, ColorTheme::Default),
            ThemeCard::Dark => (ThemeChoice::Dark, ColorTheme::Default),
            ThemeCard::Midnight => (ThemeChoice::Dark, ColorTheme::Midnight),
            ThemeCard::Sepia => (ThemeChoice::Light, ColorTheme::Sepia),
            ThemeCard::Forest => (ThemeChoice::Dark, ColorTheme::Forest),
            ThemeCard::HighContrast => (ThemeChoice::Dark, ColorTheme::HighContrast),
        }
    }

    pub fn apply(self, st: &mut store::Settings) {
        (st.theme, st.color_theme) = self.fields();
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeCard::System => crate::i18n::t("System"),
            ThemeCard::Light => crate::i18n::t("Light"),
            ThemeCard::Dark => crate::i18n::t("Dark"),
            ThemeCard::Midnight => crate::i18n::t("Midnight"),
            ThemeCard::Sepia => crate::i18n::t("Sepia"),
            ThemeCard::Forest => crate::i18n::t("Forest"),
            ThemeCard::HighContrast => crate::i18n::t("High contrast"),
        }
    }

    /// The `CLIPCRAFT_THEME` value of each card (check pictures).
    pub fn from_hook(v: &str) -> Option<ThemeCard> {
        Some(match v.trim() {
            "system" => ThemeCard::System,
            "light" => ThemeCard::Light,
            "dark" => ThemeCard::Dark,
            "midnight" => ThemeCard::Midnight,
            "sepia" => ThemeCard::Sepia,
            "forest" => ThemeCard::Forest,
            "high-contrast" => ThemeCard::HighContrast,
            _ => return None,
        })
    }
}

/// egui's theme for the stored fields: the colour theme's fixed base when it has one, otherwise
/// `theme` as before.
pub fn egui_theme(theme: ThemeChoice, color: ColorTheme) -> egui::ThemePreference {
    match (color.base_dark(), theme) {
        (Some(true), _) | (None, ThemeChoice::Dark) => egui::ThemePreference::Dark,
        (Some(false), _) | (None, ThemeChoice::Light) => egui::ThemePreference::Light,
        (None, ThemeChoice::System) => egui::ThemePreference::System,
    }
}

/// The native title bar's theme (`ViewportCommand::SetTheme`, spec §5.2). The System card hands
/// the window back to the system (`SystemDefault`): pinning the resolved base would stop macOS
/// from following the system's appearance. Only on X11, where winit writes the dark hint for
/// `SystemDefault`, System gets the base egui resolved (`resolved_dark`).
pub fn title_bar_theme(
    theme: ThemeChoice,
    color: ColorTheme,
    x11: bool,
    resolved_dark: bool,
) -> egui::SystemTheme {
    let base = |dark: bool| {
        if dark {
            egui::SystemTheme::Dark
        } else {
            egui::SystemTheme::Light
        }
    };
    match egui_theme(theme, color) {
        egui::ThemePreference::Dark => egui::SystemTheme::Dark,
        egui::ThemePreference::Light => egui::SystemTheme::Light,
        egui::ThemePreference::System if x11 => base(resolved_dark),
        egui::ThemePreference::System => egui::SystemTheme::SystemDefault,
    }
}

/// What decides the title bar's theme: the card, and on X11 for the System card the base egui
/// resolved. When it changes, `ViewportCommand::SetTheme` is sent again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TitleBarKey {
    pub theme: ThemeChoice,
    pub color: ColorTheme,
    /// Only on X11 with the System card: the resolved base (dark or not).
    pub resolved_dark: Option<bool>,
}

/// The `TitleBarKey` for a card. Off X11, or with a card that pins its base, the resolved base
/// plays no part (macOS, Windows and Wayland follow the system themselves once handed
/// `SystemDefault`).
pub fn title_bar_key(
    theme: ThemeChoice,
    color: ColorTheme,
    x11: bool,
    resolved_dark: bool,
) -> TitleBarKey {
    let follows_system = egui_theme(theme, color) == egui::ThemePreference::System;
    TitleBarKey {
        theme,
        color,
        resolved_dark: (x11 && follows_system).then_some(resolved_dark),
    }
}

/// The look hooks of check pictures (`--screenshot` runs only), read through `var`:
/// `CLIPCRAFT_THEME` (system, light, dark, midnight, sepia, forest, high-contrast),
/// `CLIPCRAFT_ACCENT` (coral, cyan, blue, violet, emerald, amber, rose), `CLIPCRAFT_FX` (on: glow 1.0,
/// glass 0.5, still grid; off: none of them), and `CLIPCRAFT_DENSITY` (compact,
/// comfortable, spacious).
pub fn apply_look_hooks(st: &mut store::Settings, var: impl Fn(&str) -> Option<String>) {
    use crate::theme::{Accent, Backdrop, Density};
    if let Some(card) = var("CLIPCRAFT_THEME")
        .as_deref()
        .and_then(ThemeCard::from_hook)
    {
        card.apply(st);
    }
    if let Some(a) = var("CLIPCRAFT_ACCENT").and_then(|v| {
        Accent::ALL
            .into_iter()
            .find(|a| format!("{a:?}").eq_ignore_ascii_case(v.trim()))
    }) {
        st.accent = a;
    }
    match var("CLIPCRAFT_FX").as_deref().map(str::trim) {
        Some("on") => (st.glow, st.glass, st.backdrop) = (1.0, 0.5, Backdrop::Still),
        Some("off") => (st.glow, st.glass, st.backdrop) = (0.0, 0.0, Backdrop::Plain),
        _ => {}
    }
    match var("CLIPCRAFT_DENSITY").as_deref().map(str::trim) {
        Some("compact") => st.density = Density::Compact,
        Some("comfortable") => st.density = Density::Comfortable,
        Some("spacious") => st.density = Density::Spacious,
        _ => {}
    }
}

impl ThemeCard {
    /// The palette a card's mini window is drawn with: the card's own, never the active one
    /// (README "hard" #10). System shows both bases, so it asks for one.
    pub(super) fn palette(self, dark: bool, accent: crate::theme::Accent) -> th::Pal {
        let (theme, color) = self.fields();
        let dark = match (self, color.base_dark()) {
            (ThemeCard::System, _) => dark,
            (_, Some(d)) => d,
            (_, None) => theme == ThemeChoice::Dark,
        };
        th::palette_for(
            dark,
            &th::Prefs {
                color,
                accent,
                glow: 0.0,
                glass: 0.0,
                ..Default::default()
            },
        )
    }
}

/// A theme card's mini window: the theme's window colour, two text lines and an accent bar.
pub(super) fn paint_mini_window(p: &egui::Painter, area: egui::Rect, pal: &th::Pal) {
    p.rect_filled(area, CornerRadius::same(tok::R_BADGE), pal.window);
    p.rect_stroke(
        area,
        CornerRadius::same(tok::R_BADGE),
        Stroke::new(1.0, pal.border_subtle),
        egui::StrokeKind::Inside,
    );
    let x = area.left() + 8.0;
    let bar = |y: f32, w: f32, h: f32, c| {
        p.rect_filled(
            egui::Rect::from_min_size(pos2(x, area.top() + y), vec2(w.min(area.width() - 16.0), h)),
            CornerRadius::same(1),
            c,
        )
    };
    bar(8.0, 36.0, 3.0, pal.text_primary);
    bar(14.0, 26.0, 3.0, pal.text_secondary);
    bar(22.0, 22.0, 7.0, pal.accent_fill);
}

/// One card of the Theme grid (112 × 72): the mini window in the card's own palette, its name,
/// and when chosen an accent stroke and a check badge (`focus_ring` is for the keyboard only).
pub(super) fn theme_card(
    ui: &mut egui::Ui,
    card: ThemeCard,
    chosen: bool,
    accent: crate::theme::Accent,
) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(112.0, 72.0), Sense::click());
    let hover = ui.is_enabled() && resp.hovered();
    let p = ui.painter();
    let r = CornerRadius::same(tok::R_CARD);
    p.rect_filled(rect, r, if hover { pal.hover } else { pal.surface });
    let edge = if chosen {
        Stroke::new(2.0, pal.accent_fill)
    } else {
        Stroke::new(tok::STROKE_CONTROL, pal.border_control)
    };
    p.rect_stroke(rect, r, edge, egui::StrokeKind::Inside);
    let area =
        egui::Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 34.0));
    if card == ThemeCard::System {
        let (l, d) = (card.palette(false, accent), card.palette(true, accent));
        paint_mini_window(p, area, &l);
        let right = egui::Rect::from_min_max(pos2(area.center().x + 4.0, area.top()), area.max);
        paint_mini_window(p, right, &d);
    } else {
        paint_mini_window(p, area, &card.palette(false, accent));
    }
    p.text(
        pos2(rect.left() + 8.0, rect.bottom() - 14.0),
        egui::Align2::LEFT_CENTER,
        card.name(),
        body_font(ui),
        pal.text_primary,
    );
    if chosen {
        let c = pos2(rect.right() - 12.0, rect.top() + 12.0);
        p.circle_filled(c, 8.0, pal.accent_fill);
        crate::icons::paint_at(p, crate::icons::Icon::Check, c, 11.0, pal.accent_on_fill);
    }
    th::accessible(
        ui,
        &resp,
        rect,
        tok::R_CARD,
        egui::Role::RadioButton,
        card.name(),
        Some(chosen),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One accent swatch (24 in a 32 target); the chosen one has a `text_primary` ring and a check.
pub(super) fn accent_swatch(
    ui: &mut egui::Ui,
    a: crate::theme::Accent,
    chosen: bool,
) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(tok::CONTROL_H, tok::CONTROL_H), Sense::click());
    let tokens = a.tokens(pal.dark);
    let p = ui.painter();
    p.circle_filled(rect.center(), if chosen { 10.0 } else { 12.0 }, tokens.fill);
    if chosen {
        p.circle_stroke(rect.center(), 14.5, Stroke::new(2.0, pal.text_primary));
        crate::icons::paint_at(
            p,
            crate::icons::Icon::Check,
            rect.center(),
            12.0,
            tokens.on_fill,
        );
    }
    th::accessible(
        ui,
        &resp,
        rect,
        tok::R_FULL,
        egui::Role::RadioButton,
        a.name(),
        Some(chosen),
    );
    resp.on_hover_text(a.name())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A small sample of the interface with the current appearance choices: three real rows and
/// the real action row.
pub(super) fn appearance_preview(ui: &mut egui::Ui) {
    use crate::icons::Icon;
    let pal = th::pal(ui.ctx());
    egui::Frame::new()
        .fill(th::glass_fill(
            &pal,
            th::Panel::Surface,
            th::prefs(ui.ctx()).glass,
        ))
        .stroke(Stroke::new(1.0, pal.border_subtle))
        .corner_radius(CornerRadius::same(tok::R_CARD))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            let rows = [
                w::RowSpec {
                    index: Some(1),
                    icon: Icon::Text,
                    tile: w::TileKind::Neutral,
                    title: t("Meeting notes: launch review on Thursday"),
                    masked: false,
                    quiet: crate::widgets::Quiet::default(),
                    badge: None,
                    pinned: false,
                    time: Some("32 s"),
                    temporary: false,
                    selected: true,
                    pick: None,
                    source_icon: None,
                    marks_after_fill: false,
                },
                w::RowSpec {
                    index: Some(2),
                    icon: Icon::Lock,
                    tile: w::TileKind::Secret,
                    title: t("Bank card"),
                    masked: true,
                    quiet: crate::widgets::Quiet::default(),
                    badge: None,
                    pinned: false,
                    time: Some(t("now")),
                    temporary: false,
                    selected: false,
                    pick: None,
                    source_icon: None,
                    marks_after_fill: false,
                },
                w::RowSpec {
                    index: Some(3),
                    icon: Icon::Timer,
                    tile: w::TileKind::Temporary,
                    title: t("Card number"),
                    masked: true,
                    quiet: crate::widgets::Quiet::default(),
                    badge: None,
                    pinned: false,
                    time: Some("40 s"),
                    temporary: true,
                    selected: false,
                    pick: None,
                    source_icon: None,
                    marks_after_fill: false,
                },
            ];
            for r in &rows {
                w::list_row(ui, r);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                w::button(ui, Kind::Primary, "Paste");
                w::button(ui, Kind::Secondary, "Copy only");
                w::icon_button(ui, Icon::Pin, "Pin");
                w::icon_button(ui, Icon::More, "More actions");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    w::icon_button_with(ui, Icon::Trash, "Delete", false, true);
                });
            });
        });
}

/// Settings → Appearance (spec §2.8). Writes only what the person changes.
pub(super) fn appearance(ui: &mut egui::Ui, st: &mut store::Settings) {
    use crate::theme::{Accent, Backdrop, Density};
    appearance_preview(ui);

    group(ui, "Language");
    let mut lang = st.language;
    // A drop-down with a search: the languages (each in its own words) do not fit in one
    // segmented row at the narrow window width, and the list will keep growing (#278).
    let _ = ui
        .scope(|ui| language_select(ui, Some(t("Language")), &mut lang, 240.0))
        .response
        .tour_anchor(crate::tour_ui::Anchor::LanguageSegment);
    if lang != st.language {
        st.language = lang;
        crate::i18n::set_language(lang);
    }
    if st.language == crate::i18n::Language::System {
        note(
            ui,
            &tf(
                "This computer is set to {}.",
                &[&crate::i18n::system_language().label()],
            ),
        );
    }

    group(ui, "Theme");
    let current = ThemeCard::of(st.theme, st.color_theme);
    let _ = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for card in ThemeCard::ALL {
                if theme_card(ui, card, current == card, st.accent).clicked() && current != card {
                    card.apply(st);
                }
            }
        })
        .response
        .tour_anchor(crate::tour_ui::Anchor::ThemeGrid);
    note(
        ui,
        "Sepia, Midnight, Forest and High contrast use their own colors.",
    );
    // Midnight, Sepia, Forest and High contrast bring their own accent; the stored one is kept
    // for when Light or Dark is chosen again (Q4).
    let own = st.color_theme.own_accent();
    let accent_row = ui.scope(|ui| {
        row(ui, "Accent color", |ui| {
            ui.add_enabled_ui(!own, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for a in Accent::ALL {
                        if accent_swatch(ui, a, st.accent == a && !own).clicked() {
                            st.accent = a;
                        }
                    }
                });
            });
            if own {
                w::status(ui, StatusKind::Info, t("This theme has its own accent."));
            }
        });
    });
    let _ = accent_row
        .response
        .tour_anchor(crate::tour_ui::Anchor::AccentRow);

    group(ui, "Effects");
    // High contrast draws none of them: the rows are disabled and keep their stored values.
    let effects = st.color_theme.draws_effects();
    ui.add_enabled_ui(effects, |ui| {
        row(ui, "Glow", |ui| {
            segmented_f32(
                ui,
                &mut st.glow,
                &[
                    (0.0, "Off"),
                    (0.6, "Soft"),
                    (1.0, "Normal"),
                    (1.5, "Strong"),
                ],
                0.05,
            );
            note(ui, "The light around focused and selected things.");
        });
        row(ui, "Glass panels", |ui| {
            ui.horizontal(|ui| {
                unit_label(ui, t("Solid"));
                let shown = (st.glass * 100.0).round();
                let slider = egui::Slider::new(&mut st.glass, 0.0..=1.0);
                let typed = slider_with_field_parts(ui, slider, shown);
                if let Some(v) = typed {
                    st.glass = v / 100.0;
                }
            });
            note(ui, "How much the background shows through the side panels.");
        });
        row(ui, "Background", |ui| {
            segmented(
                ui,
                &mut st.backdrop,
                &[
                    (Backdrop::Animated, "Moving grid"),
                    (Backdrop::Still, "Still grid"),
                    (Backdrop::Plain, "Plain"),
                ],
            );
        });
    });
    if !effects {
        w::status(ui, StatusKind::Info, t("High contrast draws no effects."));
    }
    // Not one of the theme's effects: it stays usable in High contrast.
    checkbox(
        ui,
        &mut st.reduce_motion,
        "Reduce motion (no moving background, pulses or slides)",
        None,
    );

    group(ui, "Layout");
    row(ui, "Density", |ui| {
        segmented(
            ui,
            &mut st.density,
            &[
                (Density::Compact, "Compact"),
                (Density::Comfortable, "Comfortable"),
                (Density::Spacious, "Spacious"),
            ],
        );
        note(ui, "How tall the rows in lists are.");
    });
    anchored(ui, crate::tours::SettingKey::UiScale, |ui| {
        row(ui, "Interface size", |ui| {
            segmented_f32(
                ui,
                &mut st.ui_scale,
                &[
                    (0.9, "Small"),
                    (1.0, "Normal"),
                    (1.15, "Large"),
                    (1.3, "Larger"),
                ],
                0.02,
            );
            note(ui, "Makes text and controls bigger or smaller everywhere.");
        });
    });
    row(ui, "Icons", |ui| {
        segmented(
            ui,
            &mut st.emoji_icons,
            &[(false, "Line icons"), (true, "Emoji")],
        );
    });
    checkbox(ui, &mut st.tab_icons, "Icons in the sidebar", None);
    checkbox(
        ui,
        &mut st.mono_previews,
        "Show copied text in a monospace font in previews",
        None,
    );
    checkbox(
        ui,
        &mut st.show_marks,
        "Show spaces and line breaks at the ends",
        None,
    );
}

/// The Glass panels slider, "Clear", and its % field. Returns the typed percentage.
pub(super) fn slider_with_field_parts(
    ui: &mut egui::Ui,
    slider: egui::Slider<'_>,
    shown: f32,
) -> Option<f32> {
    w::slider_scope(ui, |ui| {
        ui.spacing_mut().slider_width = 140.0;
        ui.add(slider.show_value(false).trailing_fill(true))
    });
    unit_label(ui, crate::i18n::tc("glass", "Clear"));
    let mut v = shown;
    let r = th::field_scope(ui, |ui| {
        ui.spacing_mut().interact_size.x = 64.0;
        w::name_control(
            ui.add(
                egui::DragValue::new(&mut v)
                    .range(0.0..=100.0)
                    .suffix(" %")
                    .speed(1.0)
                    .max_decimals(0),
            ),
            None,
        )
    });
    (r.changed() && v != shown).then_some(v)
}

#[cfg(test)]
mod tests;
