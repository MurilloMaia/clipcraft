use super::*;

/// #28: the action row keeps its buttons in place; when the panel is too narrow, Delete and
/// then the second use button go into More actions instead of overlapping.
#[test]
fn action_row_gives_way_from_the_end() {
    // Main 64, second 84, More 32, icon buttons 32, gaps 8: 144 / 236 / 276 points.
    let fit = |room| RowFit::for_room(room, Some(32.0), 64.0, 84.0, 32.0);
    assert_eq!(fit(400.0), RowFit::All);
    assert_eq!(fit(276.0), RowFit::All);
    assert_eq!(fit(275.0), RowFit::NoDelete);
    assert_eq!(fit(236.0), RowFit::NoDelete);
    assert_eq!(fit(235.0), RowFit::Tight);
    assert_eq!(fit(100.0), RowFit::Tight);
}

/// A row without Pin (a snippet's) drops the icon and its gap, so it keeps more of the row
/// at the same width (spec §5.2).
#[test]
fn action_row_without_pin_drops_its_icon_and_gap() {
    // Main 64, second 84, More 32, gaps 8, no Pin: 104 / 196 / 236 points.
    let fit = |room| RowFit::for_room(room, None, 64.0, 84.0, 32.0);
    assert_eq!(fit(236.0), RowFit::All);
    assert_eq!(fit(235.0), RowFit::NoDelete);
    assert_eq!(fit(196.0), RowFit::NoDelete);
    assert_eq!(fit(195.0), RowFit::Tight);
    // The same room that only fits the tight row with Pin shows more without it.
    let with_pin = RowFit::for_room(235.0, Some(32.0), 64.0, 84.0, 32.0);
    assert!(fit(235.0) > with_pin);
}

/// Spec §5.1: a badge is capped at 120 points, and two long ones still leave the title at
/// least 40 points in the narrowest panel (the badges give way, not the title).
#[test]
fn two_long_badges_leave_the_title_its_room() {
    let w = badge_widths(&[300.0], 1000.0);
    assert_eq!(w, vec![BADGE_MAX_W]);
    let w = badge_widths(&[300.0, 90.0], 1000.0);
    assert_eq!(w, vec![BADGE_MAX_W, 90.0]);

    let ctx = egui::Context::default();
    th::install_fonts(&ctx);
    th::apply_style(&ctx);
    let narrow = tok::DETAIL_W_NARROW - 2.0 * PAD;
    let long = "A folder with a very long name indeed, longer than any badge";
    let mut title_w = 0.0;
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let area = Rect::from_min_size(pos2(10.0, 10.0), vec2(narrow, 80.0));
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            let r = header(
                ui,
                &Tile::Icon(Icon::Snippet, TileKind::Neutral),
                "A title",
                &[(long, BadgeKind::Neutral), (long, BadgeKind::Accent)],
            );
            title_w = r.width();
            assert!(r.right() <= area.right() + 0.5);
        });
    });
    out.textures_delta.clear();
    assert!(title_w >= TITLE_MIN_W - 0.5, "the title got {title_w}");
}

/// Spec §7.4: the whole action row fits the 340-point panel, and at least both use buttons
/// fit the 300-point narrow one, in English and in Portuguese ("Apenas copiar"), measured with
/// the fonts the app draws with.
#[test]
fn detail_actions_fit_in_both_languages() {
    use crate::i18n::{Language, set_language};
    let ctx = egui::Context::default();
    th::install_fonts(&ctx);
    th::apply_style(&ctx);
    for lang in Language::CONCRETE.iter().copied() {
        set_language(lang);
        for auto_paste in [true, false] {
            let mut got = Vec::new();
            let mut out = ctx.run_ui(Default::default(), |ui| {
                got.push(row_fit_in(ui, tok::DETAIL_W - 2.0 * PAD, auto_paste, true));
                got.push(row_fit_in(
                    ui,
                    tok::DETAIL_W_NARROW - 2.0 * PAD,
                    auto_paste,
                    true,
                ));
            });
            out.textures_delta.clear();
            assert_eq!(
                got[0],
                RowFit::All,
                "{lang:?} at 340 (auto paste {auto_paste})"
            );
            assert!(
                got[1] >= RowFit::NoDelete,
                "{lang:?} at 300 (auto paste {auto_paste}): {:?}",
                got[1]
            );
        }
    }
    set_language(Language::English);
}

/// FEATURES §14: text that is one web address gets the chain-link tile; a colour code its
/// swatch; code, hidden and temporary items their own tiles.
#[test]
fn a_single_url_text_gets_the_link_tile() {
    let mut s = crate::store::Store::empty(None);
    for t in [
        "https://example.com/docs/getting-started",
        "see https://example.com",
        "#4078FF",
        "plain words",
    ] {
        s.add_text(t.into());
    }
    let tile = |text: &str| {
        let c = s.clips.iter().find(|c| c.text() == Some(text)).unwrap();
        match text_tile(c, &s.settings) {
            Tile::Icon(i, _) => format!("{i:?}"),
            Tile::Swatch(_) => "swatch".into(),
            Tile::Picture(_) => "picture".into(),
        }
    };
    assert_eq!(tile("https://example.com/docs/getting-started"), "Link");
    assert_eq!(tile("see https://example.com"), "Text");
    assert_eq!(tile("#4078FF"), "swatch");
    assert_eq!(tile("plain words"), "Text");
    assert!(is_link("http://a.b/c") && !is_link("https://") && !is_link("ftp://x"));
}

/// #219: each spelling of a colour gets the swatch tile; a text that only has one in it, and
/// the two spellings that are off by default, do not (until Settings turns them on).
#[test]
fn every_colour_spelling_gets_a_swatch_and_other_text_does_not() {
    let mut s = crate::store::Store::empty(None);
    let colours = [
        "#fff",
        "#4078FF",
        "#4078FF80",
        "rgb(64, 120, 255)",
        "rgba(64 120 255 / 50%)",
        "hsl(222, 100%, 63%)",
        "hsla(222, 100%, 63%, 0.5)",
    ];
    let words = [
        "background: #4078FF;",
        "4078FF",
        "tan",
        "see rgb(1, 2, 3)",
        "plain words",
    ];
    for t in colours.iter().chain(&words) {
        s.add_text((*t).into());
    }
    let tile = |s: &crate::store::Store, text: &str| {
        let c = s.clips.iter().find(|c| c.text() == Some(text)).unwrap();
        matches!(text_tile(c, &s.settings), Tile::Swatch(_))
    };
    for t in colours {
        assert!(tile(&s, t), "{t}");
    }
    for t in words {
        assert!(!tile(&s, t), "{t}");
    }
    // See-through colours keep their opacity in the swatch.
    let c = s
        .clips
        .iter()
        .find(|c| c.text() == Some("#4078FF80"))
        .unwrap();
    match text_tile(c, &s.settings) {
        Tile::Swatch(col) => {
            assert_eq!((col.r, col.g, col.b, col.a), (0x40, 0x78, 0xff, 0x80));
        }
        _ => panic!("a swatch"),
    }
    s.settings.color_bare_hex = true;
    s.settings.color_names = true;
    assert!(tile(&s, "4078FF") && tile(&s, "tan"));
    assert!(!tile(&s, "background: #4078FF;") && !tile(&s, "plain words"));
    // A hidden item never gets one, even when it is a colour.
    let i = s
        .clips
        .iter()
        .position(|c| c.text() == Some("#fff"))
        .unwrap();
    s.clips[i].sensitive = Some(store::Sensitive::Manual);
    assert!(!tile(&s, "#fff"));
}

#[test]
fn the_countdown_turns_danger_in_its_last_ten_seconds() {
    let pal = th::palette_for(false, &th::Prefs::default());
    assert_eq!(countdown_color(&pal, 11), pal.temporary);
    assert_eq!(countdown_color(&pal, 10), pal.danger);
    assert_eq!(countdown_color(&pal, 0), pal.danger);
}

/// #417: the values of `CLIPCRAFT_OPEN_POPOVER` that open a snippet's More actions menu.
#[test]
fn more_actions_hook_values() {
    assert_eq!(MoreHook::parse("snippet-more"), Some(MoreHook::Menu));
    assert_eq!(
        MoreHook::parse("snippet-more:paste-as"),
        Some(MoreHook::PasteAs)
    );
    assert_eq!(
        MoreHook::parse("snippet-more:folder"),
        Some(MoreHook::Folder)
    );
    assert_eq!(MoreHook::parse("snippet-more:nope"), None);
    assert_eq!(MoreHook::parse("folder"), None);
}

/// The buttons an action row draws in `room` points, with or without actions of its own for
/// More actions.
fn row_buttons(room: f32, more: bool) -> usize {
    let ctx = egui::Context::default();
    th::install_fonts(&ctx);
    th::apply_style(&ctx);
    let opts = RowOptions {
        pin: Some(false),
        delete: "Delete",
        asking: false,
        more,
    };
    let mut out = ctx.run_ui(Default::default(), |ui| {
        let area = Rect::from_min_size(pos2(10.0, 10.0), vec2(room, 60.0));
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            action_row(ui, true, &opts, |_| {});
        });
    });
    out.textures_delta.clear();
    ctx.viewport(|v| {
        v.prev_pass
            .widgets
            .layer_ids()
            .flat_map(|l| v.prev_pass.widgets.get_layer(l))
            .filter(|w| w.sense.senses_click())
            .count()
    })
}

/// A copied file has no text actions: with nothing for More actions and room for every
/// button, the row has no More button, so no empty menu opens. In a narrow row More actions
/// stays, because Delete and the second use button move into it.
#[test]
fn an_item_with_nothing_for_more_actions_has_no_more_button() {
    let wide = tok::DETAIL_W - 2.0 * PAD;
    assert_eq!(row_buttons(wide, false) + 1, row_buttons(wide, true));
    let narrow = 150.0;
    assert_eq!(row_buttons(narrow, false), row_buttons(narrow, true));
    assert!(row_buttons(narrow, false) >= 2, "Paste and More actions");
}
