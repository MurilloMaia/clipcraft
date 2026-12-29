use super::*;

/// #9: Clipy's settings were pre-ticked, so Enter ("Start using ClipCraft") applied them.
#[test]
fn clipy_settings_are_not_applied_unless_ticked() {
    let clipy = ClipyPrefs {
        title_length: Some(20),
        max_history: Some(3000),
        ..Default::default()
    };
    assert!(!clipy.describe().is_empty());
    let mut w = Welcome::new(Some(clipy));
    assert!(!w.import_settings, "the box starts unticked");
    let mut st = Settings::default();
    assert!(!w.apply_choice(&mut st));
    assert_eq!(
        (st.title_length, st.max_history),
        (
            Settings::default().title_length,
            Settings::default().max_history
        )
    );
    // Ticked on purpose: applied.
    w.import_settings = true;
    assert!(w.apply_choice(&mut st));
    assert_eq!((st.title_length, st.max_history), (20, 3000));
    // No Clipy found: nothing to apply.
    assert!(!Welcome::new(None).apply_choice(&mut st));
}

/// #13: the Clipy block shows only on a Mac, and only when Clipy's settings were found.
#[test]
fn clipy_is_offered_only_on_a_mac_where_it_was_found() {
    let w = Welcome::new(Some(ClipyPrefs {
        max_history: Some(3000),
        ..Default::default()
    }));
    assert!(w.clipy_to_offer(true).is_some());
    assert!(
        w.clipy_to_offer(false).is_none(),
        "never on Windows or Linux"
    );
    assert!(
        Welcome::new(None).clipy_to_offer(true).is_none(),
        "not when Clipy wasn't found"
    );
    if !cfg!(target_os = "macos") {
        assert!(importer::clipy_prefs_path().is_none());
    }
}

/// #14: the first-close message names the menu bar or the tray, and the real shortcut.
#[test]
fn close_message_says_where_clipcraft_is() {
    let hk = "CmdOrCtrl+Shift+V";
    let keys = crate::platform::pretty_hotkey(hk);
    let mac = close_hint_text(true, true, hk);
    let other = close_hint_text(false, true, hk);
    assert!(mac.contains(&keys) && other.contains(&keys));
    assert_ne!(mac, other, "menu bar on macOS, tray elsewhere");
    assert!(close_hint_text(false, false, hk).contains(&keys));
    assert!(!close_hint_text(false, true, "").contains('{'));
    assert_ne!(
        close_hint_text(false, false, ""),
        close_hint_text(false, true, "")
    );
}

/// #13: the privacy line follows the settings (the removal time, or that spotting is off).
#[test]
fn privacy_line_follows_the_settings() {
    let mut st = Settings {
        sensitive_ttl_secs: 45,
        ..Default::default()
    };
    st.sensitive_action = SensitiveAction::Expire;
    assert!(privacy_line(&st).contains("45"));
    st.sensitive_action = SensitiveAction::Ignore;
    assert!(!privacy_line(&st).contains("45"));
    st.detect_sensitive = false;
    let off = privacy_line(&st);
    st.sensitive_action = SensitiveAction::Expire;
    assert_eq!(
        privacy_line(&st),
        off,
        "spotting off says so, whatever the action"
    );
}

/// Spec §6.6: three pages on a Mac (the paste permission is page 2), two on Windows and
/// Linux, which need no permission.
#[cfg(all(feature = "app-store", not(feature = "app-store-paste")))]
#[test]
fn a_copy_only_edition_has_no_paste_page() {
    assert_eq!(
        WelcomePage::all(true),
        vec![WelcomePage::Start, WelcomePage::Privacy]
    );
}

#[cfg(any(not(feature = "app-store"), feature = "app-store-paste"))]
#[test]
fn welcome_has_three_pages_on_a_mac_and_two_elsewhere() {
    assert_eq!(
        WelcomePage::all(true),
        vec![WelcomePage::Start, WelcomePage::Paste, WelcomePage::Privacy]
    );
    assert_eq!(
        WelcomePage::all(false),
        vec![WelcomePage::Start, WelcomePage::Privacy]
    );
    // The page-number hook: 1, 2, 3 (2 is already the last page elsewhere).
    let mut w = Welcome::new(None);
    for (n, mac, want) in [
        (1, true, WelcomePage::Start),
        (2, true, WelcomePage::Paste),
        (3, true, WelcomePage::Privacy),
        (9, true, WelcomePage::Privacy),
        (0, true, WelcomePage::Start),
        (2, false, WelcomePage::Privacy),
        (3, false, WelcomePage::Privacy),
    ] {
        w.go_to(n, mac);
        assert_eq!(w.page(mac), want, "page {n}, mac {mac}");
    }
    // "Show the welcome again" opens page 1.
    assert_eq!(Welcome::new(None).page(true), WelcomePage::Start);
}

/// #9 with pages: Enter goes Next, Next, then "Start using ClipCraft" on the last page, and
/// none of that brings Clipy's settings over unless the box was ticked.
#[test]
fn enter_walks_the_pages_and_never_applies_clipy() {
    for mac in [true, false] {
        let clipy = ClipyPrefs {
            title_length: Some(20),
            max_history: Some(3000),
            ..Default::default()
        };
        let mut w = Welcome::new(Some(clipy));
        let mut steps = Vec::new();
        loop {
            let s = w.step(mac);
            steps.push((w.page(mac), s));
            if s == WelcomeStep::Finish {
                break;
            }
            w.next(mac);
        }
        let pages: Vec<_> = steps.iter().map(|(p, _)| *p).collect();
        assert_eq!(pages, WelcomePage::all(mac));
        assert!(
            steps[..steps.len() - 1]
                .iter()
                .all(|(_, s)| *s == WelcomeStep::Next)
        );
        let mut st = Settings::default();
        assert!(!w.apply_choice(&mut st), "finishing alone applies nothing");
        assert_eq!(st.title_length, Settings::default().title_length);
        // Next on the last page stays there; Back goes back one page at a time.
        w.next(mac);
        assert_eq!(w.page(mac), WelcomePage::Privacy);
        w.back();
        assert_eq!(
            w.page(mac),
            if mac && crate::platform::PASTES {
                WelcomePage::Paste
            } else {
                WelcomePage::Start
            }
        );
        w.back();
        w.back();
        assert_eq!(w.page(mac), WelcomePage::Start);
    }
}

/// The Clipy block's outcomes (06-02, 06-06): settings found and listed (unticked), found
/// but none matched ours, and not found (no block at all, 06-05's case is never shown on
/// purpose: #13). A snippets file that can't be read gives its reason.
#[test]
fn clipy_outcomes() {
    let found = ClipyPrefs {
        max_history: Some(30),
        paste: Some(true),
        show_icon: Some(true),
        ..Default::default()
    };
    let w = Welcome::new(Some(found.clone()));
    assert_eq!(
        w.clipy_to_offer(true).map(|c| c.describe().len()),
        Some(3),
        "three settings to bring over"
    );
    assert!(!w.import_settings);
    let none_matched = Welcome::new(Some(ClipyPrefs::default()));
    assert!(
        none_matched
            .clipy_to_offer(true)
            .is_some_and(|c| c.describe().is_empty()),
        "found, nothing matched: says so"
    );
    assert!(
        Welcome::new(None).clipy_to_offer(true).is_none(),
        "not found: nothing offered"
    );
    let dir =
        std::env::temp_dir().join(format!("clipcraft-no-such-snippets-{}", std::process::id()));
    assert!(importer::read_snippets_file(&dir.join("missing.xml")).is_err());
    // The strings each outcome shows have their Portuguese.
    for en in [
        "Clipy's settings file was found, but none of its settings matched ours.",
        "Use these {} settings from Clipy",
        "Couldn't import that file.",
        "Bring my Clipy settings over",
    ] {
        assert!(crate::i18n::translated_in_every_language(en), "{en}");
    }
}

/// Restore factory settings: RESET is typed only for "Everything".
#[test]
fn reset_word_is_asked_only_for_everything() {
    assert!(reset_allowed(ResetLevel::Settings, ""));
    assert!(reset_allowed(ResetLevel::SettingsAndHistory, ""));
    assert!(!reset_allowed(ResetLevel::Everything, ""));
    assert!(!reset_allowed(ResetLevel::Everything, "RESE"));
    assert!(reset_allowed(ResetLevel::Everything, " reset "));
}

/// #264: the word is compared with ASCII case rules only, so in every language it is plain
/// letters (a Turkish "SIFIRLA" typed as "sıfırla", or a Swedish "NOLLSTÄLL" typed in lower
/// case, would never match).
#[test]
fn the_reset_word_is_plain_letters_and_typeable_in_lower_case_in_every_language() {
    use crate::i18n::{Language, set_language, t};
    for lang in Language::CONCRETE {
        set_language(*lang);
        let word = t("RESET");
        assert!(
            !word.is_empty() && word.chars().all(|c| c.is_ascii_uppercase()),
            "{lang:?}: {word}"
        );
        assert!(
            reset_allowed(ResetLevel::Everything, &word.to_ascii_lowercase()),
            "{lang:?}"
        );
    }
    set_language(Language::English);
}

/// The review's finding on #116: on the last page the dots sat on "Back" ("Voltar" in pt).
/// Every page, in both languages, at the sheet's width: the dots touch no button.
#[test]
fn welcome_dots_never_touch_a_button() {
    use crate::i18n::{Language, set_language};
    let ctx = crate::theme::tests::a11y_check::context();
    for lang in Language::CONCRETE.iter().copied() {
        for mac in [true, false] {
            // With and without "Show me around" on the last page (tours spec §3.2).
            for tour in [false, true] {
                let n = WelcomePage::all(mac).len();
                for current in 0..n {
                    let step = if current + 1 == n {
                        WelcomeStep::Finish
                    } else {
                        WelcomeStep::Next
                    };
                    let mut rects = None;
                    for _ in 0..2 {
                        set_language(lang);
                        let mut out =
                            ctx.run_ui(crate::theme::tests::a11y_check::input(vec![]), |ui| {
                                ui.set_width(tok::DIALOG_W_FORM - 40.0);
                                let f = welcome_footer(ui, n, current, step, tour);
                                rects = Some((
                                    f.dots.rect,
                                    vec![f.skip.rect, f.next.rect]
                                        .into_iter()
                                        .chain(f.back.map(|b| b.rect))
                                        .chain(f.tour.map(|b| b.rect))
                                        .collect::<Vec<_>>(),
                                ));
                            });
                        out.textures_delta.clear();
                    }
                    let (dots, buttons) = rects.unwrap();
                    let tag = format!("{lang:?}, mac {mac}, tour {tour}, page {}", current + 1);
                    for (i, b) in buttons.iter().enumerate() {
                        assert!(
                            !dots.intersects(*b),
                            "{tag}: dots {dots:?} touch a button {b:?}"
                        );
                        for o in &buttons[i + 1..] {
                            assert!(!b.intersects(*o), "{tag}: {b:?} overlaps {o:?}");
                        }
                    }
                    let tour_button = tour && step == WelcomeStep::Finish;
                    assert_eq!(
                        buttons.len(),
                        usize::from(current > 0) + 2 + usize::from(tour_button),
                        "{tag}: Back from page 2 on, Show me around on the last page"
                    );
                    assert!(
                        buttons
                            .iter()
                            .all(|b| b.left() >= -1.0
                                && b.right() <= tok::DIALOG_W_FORM - 40.0 + 1.0),
                        "{tag}: the buttons fit the sheet"
                    );
                }
            }
        }
    }
    set_language(Language::English);
}

/// #446: the last page with the tour offered either keeps its four buttons on one row, or lays
/// them out on purpose in two: the two main actions share the whole top row, and Skip and Back
/// sit below it, at the left. Never a half-empty first row of Skip and Back with the main
/// actions wrapped under it.
#[test]
fn the_last_welcome_page_is_one_row_or_a_planned_two() {
    use crate::i18n::{Language, set_language};
    let ctx = crate::theme::tests::a11y_check::context();
    let width = tok::DIALOG_W_FORM - 40.0;
    let mut two_rows_seen = false;
    for lang in Language::CONCRETE.iter().copied() {
        let mut footer = None;
        for _ in 0..2 {
            set_language(lang);
            let mut out = ctx.run_ui(crate::theme::tests::a11y_check::input(vec![]), |ui| {
                ui.set_width(width);
                let f = welcome_footer(ui, 4, 3, WelcomeStep::Finish, true);
                footer = Some((
                    f.skip.rect,
                    f.back.map(|b| b.rect),
                    f.next.rect,
                    f.tour.map(|b| b.rect),
                ));
            });
            out.textures_delta.clear();
        }
        let (skip, back, next, tour) = footer.unwrap();
        let (back, tour) = (back.unwrap(), tour.unwrap());
        let tag = format!("{lang:?}");
        let one_row = [back, next, tour]
            .iter()
            .all(|r| (r.center().y - skip.center().y).abs() < 1.0);
        if one_row {
            continue;
        }
        two_rows_seen = true;
        // The main actions: one row, the top one, across the whole width.
        assert!((next.center().y - tour.center().y).abs() < 1.0, "{tag}");
        assert!(
            next.left() <= skip.left() + 1.0,
            "{tag}: starts at the left edge"
        );
        assert!(tour.right() >= width - 1.0, "{tag}: ends at the right edge");
        assert!(
            next.right() < tour.left(),
            "{tag}: Start, then Show me around"
        );
        // Skip and Back: together, below them.
        assert!((skip.center().y - back.center().y).abs() < 1.0, "{tag}");
        assert!(
            skip.top() > next.bottom(),
            "{tag}: Skip and Back come below"
        );
        assert!(skip.right() < back.left(), "{tag}: Skip, then Back");
    }
    set_language(Language::English);
    assert!(two_rows_seen, "a long language takes the two-row layout");
}

/// The store edition checks for nothing, and the welcome says so instead of the daily check.
#[cfg(feature = "app-store")]
#[test]
fn the_store_edition_welcome_says_it_never_connects() {
    crate::i18n::set_language(crate::i18n::Language::English);
    for check_updates in [true, false] {
        let st = Settings {
            check_updates,
            ..Settings::default()
        };
        assert_eq!(
            updates_line(&st),
            "ClipCraft never connects to the internet."
        );
    }
}
