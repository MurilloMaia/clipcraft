use super::*;

fn by_hand() -> Eligibility {
    Eligibility {
        setting_on: true,
        ..Eligibility::default()
    }
}

#[test]
fn it_is_never_shown_where_it_would_be_noise() {
    assert!(by_hand().allowed());
    for off in [
        Eligibility {
            hidden_start: true,
            ..by_hand()
        },
        Eligibility {
            screenshot: true,
            ..by_hand()
        },
        Eligibility {
            after_update: true,
            ..by_hand()
        },
        Eligibility {
            setting_on: false,
            ..by_hand()
        },
    ] {
        assert!(!off.allowed());
        // However late the start is, it stays hidden.
        assert_eq!(plan(off, 5000, Some(5000), None, false), Plan::Hidden);
        assert_eq!(plan(off, 5000, None, None, false), Plan::Hidden);
    }
}

#[test]
fn a_fast_start_never_shows_it_and_a_slow_one_does() {
    let e = by_hand();
    // Ready before the delay: nothing, whatever the clock says afterwards.
    assert_eq!(plan(e, 120, Some(120), None, false), Plan::Hidden);
    assert_eq!(plan(e, 2000, Some(DELAY_MS - 1), None, false), Plan::Hidden);
    // Not ready yet: wait for the delay, then show.
    assert_eq!(plan(e, DELAY_MS - 1, None, None, false), Plan::Hidden);
    assert_eq!(plan(e, DELAY_MS, None, None, false), Plan::Show);
    // Ready, but late: shown.
    assert_eq!(plan(e, 340, Some(340), None, false), Plan::Show);
}

#[test]
fn once_shown_it_stays_a_minimum_and_goes_by_the_maximum() {
    let e = by_hand();
    let at = 340;
    // Ready: not closed before the minimum, closed after it.
    assert_eq!(
        plan(e, at + MIN_ON_MS - 1, Some(at), Some(at), false),
        Plan::Show
    );
    assert_eq!(
        plan(e, at + MIN_ON_MS, Some(at), Some(at), false),
        Plan::Close
    );
    // Not ready: stays until the maximum, then goes anyway.
    assert_eq!(
        plan(e, at + MAX_ON_MS - 1, None, Some(at), false),
        Plan::Show
    );
    assert_eq!(plan(e, at + MAX_ON_MS, None, Some(at), false), Plan::Close);
    const { assert!(MIN_ON_MS < MAX_ON_MS && DELAY_MS < MAX_ON_MS) };
}

/// A click or Esc closes it at once, even inside the minimum time.
#[test]
fn a_click_or_escape_closes_it_at_once() {
    let e = by_hand();
    assert_eq!(plan(e, 350, Some(340), Some(340), true), Plan::Close);
    assert_eq!(plan(e, 350, None, Some(340), true), Plan::Close);
}

#[test]
fn the_fade_follows_the_spec_and_reduce_motion_has_none() {
    // In: from nothing to full over FADE_IN_MS, never going back down.
    assert_eq!(opacity(0, None, false), 0.0);
    assert_eq!(opacity(FADE_IN_MS, None, false), 1.0);
    assert_eq!(opacity(10_000, None, false), 1.0);
    let mut last = 0.0;
    for t in (0..=FADE_IN_MS).step_by(10) {
        let a = opacity(t, None, false);
        assert!(a >= last);
        last = a;
    }
    // Out: from where it was down to nothing over FADE_OUT_MS.
    assert_eq!(opacity(0, Some((0, 0.6)), false), 0.6);
    assert_eq!(opacity(0, Some((FADE_OUT_MS, 0.6)), false), 0.0);
    assert!(opacity(0, Some((FADE_OUT_MS / 2, 1.0)), false) < 1.0);
    // Reduce motion: shown at full opacity at once, gone at once.
    assert_eq!(opacity(0, None, true), 1.0);
    assert_eq!(opacity(0, Some((0, 1.0)), true), 0.0);
    // The two fades are the design tokens' durations.
    assert_eq!(FADE_IN_MS as f32 / 1000.0, tok::MOTION_BASE);
    assert_eq!(FADE_OUT_MS as f32 / 1000.0, tok::MOTION_FAST);
}

/// While nothing moves it asks for no repaint until the time something changes.
#[test]
fn it_wakes_only_for_fades_and_its_timers() {
    assert_eq!(wake_in(0, false, true), 16);
    assert_eq!(wake_in(50, true, true), 16);
    assert_eq!(wake_in(FADE_IN_MS, false, true), MIN_ON_MS - FADE_IN_MS);
    assert_eq!(wake_in(FADE_IN_MS, false, false), MAX_ON_MS - FADE_IN_MS);
    assert_eq!(wake_in(MAX_ON_MS + 5, false, false), 1);
}

#[test]
fn the_card_sits_inside_its_window() {
    let (size, card) = layout(true);
    assert!(card.max.x < size.x && card.max.y < size.y);
    let (size, card) = layout(false);
    assert_eq!(card.size(), size);
}

/// What the splash's window reads from its input: Esc and a click close it, other keys and a
/// quiet frame do not.
#[test]
fn escape_and_a_click_ask_to_close_and_nothing_else_does() {
    let ctx = crate::theme::tests::a11y_check::context();
    let asked = |events: Vec<egui::Event>| {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut asked = false;
        let mut out = ctx.run_ui(input, |ui| asked = ui.ctx().input(asked_to_close));
        out.textures_delta.clear();
        asked
    };
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    assert!(!asked(vec![]));
    assert!(!asked(vec![key(egui::Key::A)]));
    assert!(asked(vec![key(egui::Key::Escape)]));
    assert!(asked(vec![egui::Event::PointerButton {
        pos: egui::pos2(50.0, 50.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }]));
}

/// Both forms paint, in every theme, with one accessible node that says it politely.
#[test]
fn it_paints_in_every_colour_theme_and_in_both_forms() {
    use crate::theme::tests::a11y_check::{frame, input, named};
    use th::ColorTheme as C;
    for theme in [
        C::Default,
        C::Midnight,
        C::Sepia,
        C::Forest,
        C::HighContrast,
    ] {
        for transparent in [true, false] {
            let ctx = crate::theme::tests::a11y_check::context();
            th::set_prefs(
                &ctx,
                th::Prefs {
                    color: theme,
                    ..th::Prefs::default()
                },
            );
            let (nodes, _) = frame(&ctx, input(vec![]), |ui| paint(ui, transparent, 1.0));
            let said = crate::i18n::t("ClipCraft is starting");
            // One node says it, so it is read once; the icon and texts add none.
            assert_eq!(named(&nodes, said).role, egui::accesskit::Role::Label);
            let n = nodes.iter().filter(|n| n.label.as_deref() == Some(said));
            assert_eq!(n.count(), 1);
        }
    }
}

#[test]
fn the_default_state_is_never_shown() {
    let s = Splash::default();
    assert!(!s.is_open());
    assert!(!Splash::new(Eligibility::default()).is_open());
}
