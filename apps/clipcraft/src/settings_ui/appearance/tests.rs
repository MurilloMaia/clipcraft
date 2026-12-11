use super::*;
use crate::settings_ui::tests::OLD_SETTINGS;

/// Slate §3.5 test 1 (the 0.4.x file above, which has no `color_theme`): it loads with the
/// Default colour theme, so it shows the System card as before; saving it again writes every
/// old field unchanged, plus `color_theme`.
#[test]
fn old_settings_load_with_the_default_color_theme() {
    let old: serde_json::Value = serde_json::from_str(OLD_SETTINGS).unwrap();
    assert!(old.get("color_theme").is_none(), "really an old file");
    let st = store::Settings::from_file(OLD_SETTINGS.as_bytes())
        .expect("an old settings file still loads");
    assert_eq!(st.color_theme, ColorTheme::Default);
    assert_eq!(ThemeCard::of(st.theme, st.color_theme), ThemeCard::System);
    let again = serde_json::to_value(&st).unwrap();
    for (k, v) in old.as_object().unwrap() {
        if k == "ignore_patterns" {
            continue;
        }
        assert_eq!(again.get(k), Some(v), "setting {k} changed");
    }
    // The old list is written back from the "Don't save" rules it became (#367): the same
    // patterns, only the stray space of one trimmed.
    assert_eq!(
        again["ignore_patterns"],
        serde_json::json!(["^\\d{6}$", "(?i)password", "\\bACME-\\d+", "^\\d{10,}$"])
    );
    assert_eq!(again["color_theme"], "Default");
    // Existing users keep their look: accent, glow, glass, background, preview font.
    assert_eq!(
        (st.accent, st.glow, st.glass, st.backdrop, st.mono_previews),
        (
            crate::theme::Accent::Cyan,
            1.0,
            0.5,
            crate::theme::Backdrop::Animated,
            true
        )
    );
    // And the palette the app draws with is the Dark or Light one with that accent.
    let p = crate::theme::Prefs {
        color: st.color_theme,
        accent: st.accent,
        glow: st.glow,
        glass: st.glass,
        backdrop: st.backdrop,
        density: st.density,
    };
    assert_eq!(
        crate::theme::palette_for(true, &p).accent_fill,
        crate::theme::Accent::Cyan.tokens(true).fill
    );
}

/// Slate §3.5 test 2: each card stores both fields and reads back as itself, through JSON too.
#[test]
fn theme_cards_round_trip() {
    for card in ThemeCard::ALL {
        let mut st = store::Settings::default();
        card.apply(&mut st);
        assert_eq!(ThemeCard::of(st.theme, st.color_theme), card);
        let back = store::Settings::from_file(&serde_json::to_vec(&st).unwrap()).unwrap();
        assert_eq!(
            ThemeCard::of(back.theme, back.color_theme),
            card,
            "{card:?} after a save"
        );
    }
    // The table of spec §3.2.
    assert_eq!(
        ThemeCard::Midnight.fields(),
        (ThemeChoice::Dark, ColorTheme::Midnight)
    );
    assert_eq!(
        ThemeCard::Sepia.fields(),
        (ThemeChoice::Light, ColorTheme::Sepia)
    );
    assert_eq!(
        ThemeCard::Forest.fields(),
        (ThemeChoice::Dark, ColorTheme::Forest)
    );
    assert_eq!(
        ThemeCard::HighContrast.fields(),
        (ThemeChoice::Dark, ColorTheme::HighContrast)
    );
    assert_eq!(
        ThemeCard::System.fields(),
        (ThemeChoice::System, ColorTheme::Default)
    );
}

/// Slate §3.5 test 3: an optional theme wins over a `theme` that doesn't match its base.
#[test]
fn optional_theme_wins_over_an_inconsistent_base() {
    let st = store::Settings::from_file(br#"{"theme":"Light","color_theme":"Midnight"}"#).unwrap();
    assert_eq!(ThemeCard::of(st.theme, st.color_theme), ThemeCard::Midnight);
    let p = crate::theme::Prefs {
        color: st.color_theme,
        ..Default::default()
    };
    // Whatever base egui is in, the palette is Midnight's dark one.
    assert!(crate::theme::palette_for(false, &p).dark);
    assert_eq!(
        crate::theme::palette_for(false, &p),
        crate::theme::palette_for(true, &p)
    );
    assert_eq!(
        egui_theme(st.theme, st.color_theme),
        egui::ThemePreference::Dark
    );
    assert_eq!(
        title_bar_theme(st.theme, st.color_theme, false, false),
        egui::SystemTheme::Dark
    );
    // And Sepia is light even when `theme` says Dark.
    assert_eq!(
        egui_theme(ThemeChoice::Dark, ColorTheme::Sepia),
        egui::ThemePreference::Light
    );
}

/// Spec §5.2: the System card hands the title bar back to the system (so macOS keeps
/// following its appearance), except on X11; every other card pins its base.
#[test]
fn system_card_lets_the_title_bar_follow_the_system() {
    for resolved_dark in [false, true] {
        assert_eq!(
            title_bar_theme(
                ThemeChoice::System,
                ColorTheme::Default,
                false,
                resolved_dark
            ),
            egui::SystemTheme::SystemDefault
        );
    }
    assert_eq!(
        title_bar_theme(ThemeChoice::System, ColorTheme::Default, true, true),
        egui::SystemTheme::Dark
    );
    assert_eq!(
        title_bar_theme(ThemeChoice::System, ColorTheme::Default, true, false),
        egui::SystemTheme::Light
    );
    assert_eq!(
        egui_theme(ThemeChoice::System, ColorTheme::Default),
        egui::ThemePreference::System
    );
    for card in ThemeCard::ALL
        .into_iter()
        .filter(|c| *c != ThemeCard::System)
    {
        let (theme, color) = card.fields();
        let want = if color.base_dark().unwrap_or(theme == ThemeChoice::Dark) {
            egui::SystemTheme::Dark
        } else {
            egui::SystemTheme::Light
        };
        for x11 in [false, true] {
            assert_eq!(title_bar_theme(theme, color, x11, false), want, "{card:?}");
        }
    }
}

/// Phase 8 (spec §5.2, the X11 quirk): with the System card on X11 the title bar pins the
/// base egui resolved, so when the system's theme changes later the key changes and
/// `SetTheme` is sent again; elsewhere, and for cards with a fixed base, the resolved base
/// plays no part (nothing is re-sent, macOS keeps following the system on its own).
#[test]
fn x11_title_bar_follows_a_later_system_change() {
    let (sys, def) = (ThemeChoice::System, ColorTheme::Default);
    let (before, after) = (
        title_bar_key(sys, def, true, false),
        title_bar_key(sys, def, true, true),
    );
    assert_ne!(
        before, after,
        "X11: the key changes with the system's theme"
    );
    assert_eq!(
        title_bar_theme(sys, def, true, true),
        egui::SystemTheme::Dark
    );
    assert_eq!(
        title_bar_key(sys, def, false, false),
        title_bar_key(sys, def, false, true),
        "not X11: nothing to re-send"
    );
    for card in ThemeCard::ALL
        .into_iter()
        .filter(|c| *c != ThemeCard::System)
    {
        let (theme, color) = card.fields();
        assert_eq!(
            title_bar_key(theme, color, true, false),
            title_bar_key(theme, color, true, true),
            "{card:?}"
        );
    }
}

/// Slate §3.5 test 7 and §8.2: the look hooks of check pictures.
#[test]
fn look_hooks_set_the_right_fields() {
    use crate::theme::{Accent, Backdrop, Density};
    let with = |pairs: &[(&str, &str)]| {
        let mut st = store::Settings::default();
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        apply_look_hooks(&mut st, |k| {
            pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
        });
        st
    };
    for (v, card) in [
        ("system", ThemeCard::System),
        ("light", ThemeCard::Light),
        ("dark", ThemeCard::Dark),
        ("midnight", ThemeCard::Midnight),
        ("sepia", ThemeCard::Sepia),
        ("forest", ThemeCard::Forest),
        ("high-contrast", ThemeCard::HighContrast),
    ] {
        let st = with(&[("CLIPCRAFT_THEME", v)]);
        assert_eq!(
            ThemeCard::of(st.theme, st.color_theme),
            card,
            "CLIPCRAFT_THEME={v}"
        );
    }
    // An unknown value changes nothing.
    let st = with(&[("CLIPCRAFT_THEME", "ocean")]);
    assert_eq!(
        (st.theme, st.color_theme),
        (ThemeChoice::System, ColorTheme::Default)
    );
    for a in Accent::ALL {
        assert_eq!(
            with(&[("CLIPCRAFT_ACCENT", &format!("{a:?}").to_lowercase())]).accent,
            a
        );
    }
    let on = with(&[("CLIPCRAFT_FX", "on")]);
    assert_eq!(
        (on.glow, on.glass, on.backdrop),
        (1.0, 0.5, Backdrop::Still)
    );
    let off = with(&[("CLIPCRAFT_FX", "off"), ("CLIPCRAFT_ACCENT", "rose")]);
    assert_eq!(
        (off.glow, off.glass, off.backdrop, off.accent),
        (0.0, 0.0, Backdrop::Plain, Accent::Rose)
    );
    for (v, d) in [
        ("compact", Density::Compact),
        ("comfortable", Density::Comfortable),
        ("spacious", Density::Spacious),
    ] {
        assert_eq!(with(&[("CLIPCRAFT_DENSITY", v)]).density, d);
    }
    // No hooks: the settings stay as they were.
    let none = with(&[]);
    assert_eq!(
        serde_json::to_value(&none).unwrap(),
        serde_json::to_value(store::Settings::default()).unwrap()
    );
}

/// The Theme row lists the seven cards in their language, and the accent row is disabled
/// with its caption for the themes that have their own accent (spec §2.6, Q4).
#[test]
fn theme_names_are_translated() {
    use crate::i18n::{Language, set_language};
    set_language(Language::Portuguese);
    let names: Vec<_> = ThemeCard::ALL.iter().map(|c| c.name()).collect();
    assert_eq!(
        names,
        [
            "Sistema",
            "Claro",
            "Escuro",
            "Meia-noite",
            "Sépia",
            "Floresta",
            "Alto contraste"
        ]
    );
    assert_eq!(
        crate::i18n::t("This theme has its own accent."),
        "Este tema tem sua própria cor."
    );
    set_language(Language::English);
    for card in ThemeCard::ALL {
        let (_, color) = card.fields();
        assert_eq!(
            color.own_accent(),
            !matches!(card, ThemeCard::System | ThemeCard::Light | ThemeCard::Dark),
            "{card:?}"
        );
    }
}
