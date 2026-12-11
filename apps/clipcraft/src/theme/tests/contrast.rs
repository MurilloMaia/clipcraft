use super::super::*;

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
pub(in crate::theme) fn palettes() -> Vec<(String, Prefs, Pal)> {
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
    let py = include_str!("../../../../../docs/wireframes/tools/tokens.py");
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
    let acc =
        regex::Regex::new(r#""(\w+)":\s*\{"Light":\s*\[([^\]]*)\],\s*"Dark":\s*\[([^\]]*)\]\}"#)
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
