mod a11y;
/// Headless checks of what a screen reader gets from the hand-drawn controls (#41): egui
/// builds the AccessKit tree eframe hands to VoiceOver (and the Windows and Linux readers)
/// once `enable_accesskit` is on.
pub(crate) mod a11y_check;
/// WCAG contrast over every palette the app can show (spec §7.3): the six theme cards (Light,
/// Dark, Midnight, Sepia, Forest, High contrast) × the seven accents, each built by `palette_for`,
/// the call the app makes. Successor of the 0.4 tests `control_edges_reach_three_to_one_in_both_themes`,
/// `text_colors_reach_four_and_a_half_to_one_in_both_themes`, `light_grid_is_fainter`,
/// `egui_weak_text_is_the_weak_color`, `egui_widgets_use_the_strong_edge` and
/// `badge_text_reaches_four_and_a_half_to_one`.
pub(super) mod contrast;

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

/// The per-system words (spec §5.2): ⌘ / Ctrl, ⌥ Option / Alt, and each
/// system's own name for its vault (`07-13`). No word names two systems ("X / Y").
#[test]
fn words_per_system() {
    let all = [Os::Mac, Os::Windows, Os::Gnome, Os::Kde];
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
        for w in [Word::Command, Word::Alt, Word::Vault] {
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
