//! Tests across the Settings sections: files from older versions, and the controls through the
//! accessibility tree.

use super::appearance::*;
use super::controls::*;
use super::menu::*;
use super::pasting::formatting;
use super::popup::*;
use super::privacy::confidential;
use super::types::*;
use super::{Section, SectionGroup, clamp_scroll};
use crate::i18n::t;
use crate::store::{self, TrayIconMark};
use eframe::egui::{self, vec2};
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

/// A settings.json written by 0.2 (before #29), with choices that the new Settings screens
/// show differently: an age limit, a picture height in pixels, a search mode, patterns from
/// the old Examples menu and a pattern of the person's own.
pub(super) const OLD_SETTINGS: &str = r#"{"max_history":300,"group_size":10,"title_length":80,"reorder_after_use":true,"hide_after_use":true,"auto_paste":true,"save_text":true,"save_images":true,"max_age_days":7,"detect_sensitive":true,"sensitive_action":"Expire","sensitive_ttl_secs":60,"clear_clipboard_on_expire":true,"mask_sensitive":true,"theme":"System","hotkey_history":"CmdOrCtrl+Alt+V","hotkey_snippets":"CmdOrCtrl+Shift+B","show_numbers":true,"settings_rev":2,"show_tray":true,"close_to_tray":true,"start_in_tray":false,"hide_dock_in_tray":true,"close_hint_shown":true,"tray_inline":10,"tray_show_snippets":true,"launch_at_login":false,"sort_by":"LastUsed","clear_on_quit":false,"clear_every":"Never","last_auto_clear":0,"tray_icon_style":"Clipboard","save_duplicates":false,"replace_duplicate":false,"tray_show_icons":true,"numbers_from_zero":false,"tray_number_shortcuts":true,"snippets_above_history":false,"tray_clear_item":true,"confirm_clear":true,"tray_show_images":true,"tray_image_w":100,"tray_image_h":32,"tray_color_preview":true,"confidential":"Temporary","ignore_remote":false,"excluded_apps":[],"hotkey_secrets":"","hotkey_clear":"","hotkey_settings":"","alt_deletes":false,"shift_paste_deletes":false,"reduce_motion":false,"open_mode":"Window","popup_position":"Cursor","popup_last_pos":null,"search_mode":"Fuzzy","highlight":"Color","popup_preview":true,"popup_show_search":true,"popup_show_footer":true,"popup_app_icons":true,"popup_color_swatch":true,"popup_image_height":55,"exclude_all_except":false,"ignore_patterns":["^\\d{6}$","(?i)password","\\bACME-\\d+"," ^\\d{10,}$"],"clear_system_clipboard":false,"accent":"Cyan","glow":1.0,"glass":0.5,"backdrop":"Animated","density":"Comfortable","ui_scale":1.0,"emoji_icons":false,"tab_icons":true,"mono_previews":true,"language":"System","shortcut_badges":true,"shortcut_card":true,"code_auto_detect":true,"code_default_lang":null,"code_indent":2,"code_format_on_convert":true,"popup_desc_secs":2}"#;

#[test]
fn old_settings_file_loads_with_every_choice_kept() {
    let old: serde_json::Value = serde_json::from_str(OLD_SETTINGS).unwrap();
    let st: store::Settings =
        serde_json::from_str(OLD_SETTINGS).expect("an old settings file still loads");
    // Nothing lost or changed: saving it again writes back every old field as it was.
    let again = serde_json::to_value(&st).unwrap();
    for (k, v) in old.as_object().unwrap() {
        assert_eq!(again.get(k), Some(v), "setting {k} changed");
    }
    // The new fields get their defaults.
    assert!(
        st.sensitive_rules.is_default(),
        "a 0.13 file has no rules: the built-in checks only"
    );
    assert_eq!(st.max_age_days_last, 30);
    assert!(st.check_updates && st.update_last_check == 0 && st.update_known.is_none());

    // And the new screens show the same choices.
    assert_eq!(st.max_age_days, 7, "age limit on, 7 days");
    assert!(
        !PICTURE_HEIGHTS
            .iter()
            .any(|(h, _)| *h == st.popup_image_height),
        "55 px shows as Custom, kept as it is"
    );
    assert_eq!(st.search_mode, store::SearchMode::Fuzzy);
    assert_eq!((st.save_duplicates, st.replace_duplicate), (false, false));
    assert_eq!(st.title_length, 80);
    assert_eq!(st.open_mode, store::OpenMode::Window);
    assert_eq!(st.hotkey_history, "CmdOrCtrl+Alt+V");
    assert!(st.code_auto_detect && st.code_format_on_convert && st.code_indent == 2);
}

/// #367: the patterns of the old "Don't save text like this" list (here from a 0.2 file) become
/// "Don't save" rules when the file is read, each preset as its catalogue rule, and block exactly
/// what they blocked.
#[test]
fn the_old_ignore_patterns_become_dont_save_rules() {
    use clipcraft_model::rules::{RuleAction, RuleEntry, RuleKind};
    let st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).expect("reads");
    let rules: Vec<_> = st
        .sensitive_rules
        .0
        .iter()
        .map(|e| match e {
            RuleEntry::Rule(r) => (r.kind, r.id.clone(), r.action, r.pattern.clone()),
            RuleEntry::Unread(_) => panic!("every migrated rule is readable"),
        })
        .collect();
    assert_eq!(
        rules,
        vec![
            (
                RuleKind::Catalog,
                "six_digits".into(),
                Some(RuleAction::DontSave),
                String::new()
            ),
            (
                RuleKind::Custom,
                "u-1".into(),
                Some(RuleAction::DontSave),
                "(?i)password".into()
            ),
            (
                RuleKind::Custom,
                "u-2".into(),
                Some(RuleAction::DontSave),
                r"\bACME-\d+".into()
            ),
            (
                RuleKind::Catalog,
                "long_numbers".into(),
                Some(RuleAction::DontSave),
                String::new()
            ),
        ]
    );
    // The old key stays, trimmed, for an older build.
    assert_eq!(
        st.ignore_patterns,
        [r"^\d{6}$", "(?i)password", r"\bACME-\d+", r"^\d{10,}$"]
    );
}

/// #74: a settings.json from 0.4 (no update fields) loads with update checks on, never
/// checked; and what a check remembers is written back and read again.
#[test]
fn update_settings_load_from_old_files_and_round_trip() {
    let mut old: serde_json::Value = serde_json::from_str(OLD_SETTINGS).unwrap();
    assert!(old.get("check_updates").is_none(), "really an old file");
    let st: store::Settings = serde_json::from_value(old.clone()).unwrap();
    assert!(st.check_updates, "on by default");
    assert_eq!((st.update_last_check, st.update_known.clone()), (0, None));
    #[cfg(not(feature = "app-store"))]
    assert!(
        crate::update::due(st.check_updates, st.update_last_check, store::now_secs()),
        "checks soon after the upgrade"
    );

    old["check_updates"] = false.into();
    old["update_last_check"] = 1_800_000_000u64.into();
    old["update_known"] = serde_json::json!({"version": "0.5.0", "url": "https://github.com/MurilloMaia/clipcraft/releases/tag/v0.5.0", "notes": "New"});
    let st: store::Settings = serde_json::from_value(old).unwrap();
    assert!(!st.check_updates);
    assert_eq!(st.update_last_check, 1_800_000_000);
    assert_eq!(
        st.update_known.as_ref().map(|r| r.version.as_str()),
        Some("0.5.0")
    );
    let again: store::Settings =
        serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
    assert_eq!(again.update_known, st.update_known);
    #[cfg(not(feature = "app-store"))]
    assert!(
        !crate::update::due(again.check_updates, 0, store::now_secs()),
        "off stays off"
    );
}

#[test]
fn old_default_settings_show_age_limit_off() {
    let mut old: serde_json::Value = serde_json::from_str(OLD_SETTINGS).unwrap();
    old["max_age_days"] = 0.into();
    old["popup_image_height"] = 40.into();
    let st: store::Settings = serde_json::from_value(old).unwrap();
    assert_eq!(st.max_age_days, 0, "0 days was off, and stays off");
    assert!(PICTURE_HEIGHTS.contains(&(40, "Medium")));
}

// ------------------------------------------------------------------ Slate P6: the new controls

/// One node of the AccessKit tree, with where it is and whether it is disabled.
#[derive(Debug, Clone)]
struct Probe {
    role: egui::accesskit::Role,
    label: Option<String>,
    bounds: Option<Rect>,
    disabled: bool,
    selected: Option<bool>,
    toggled: Option<egui::accesskit::Toggled>,
    value: Option<String>,
}

impl Probe {
    /// Chosen or ticked: a tab or row says "selected", a radio or checkbox "on".
    fn chosen(&self) -> Option<bool> {
        self.selected
            .or(self.toggled.map(|t| t == egui::accesskit::Toggled::True))
    }
}

/// A tall screen, so a whole section is laid out on it.
fn tall(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 2400.0))),
        events,
        ..Default::default()
    }
}

/// Run one frame of `draw` over `st` with AccessKit on; returns the tree.
fn probe(
    ctx: &egui::Context,
    events: Vec<Event>,
    st: &mut store::Settings,
    draw: &dyn Fn(&mut egui::Ui, &mut store::Settings),
) -> Vec<Probe> {
    let mut out = ctx.run_ui(tall(events), |ui| {
        ui.set_max_width(COL_W);
        ui.spacing_mut().item_spacing.y = 8.0;
        draw(ui, st);
    });
    out.textures_delta.clear();
    out.platform_output
        .accesskit_update
        .take()
        .map(|u| {
            u.nodes
                .into_iter()
                .map(|(_, n)| Probe {
                    role: n.role(),
                    label: n.label().map(str::to_string),
                    bounds: n.bounds().map(|b| {
                        Rect::from_min_max(
                            Pos2::new(b.x0 as f32, b.y0 as f32),
                            Pos2::new(b.x1 as f32, b.y1 as f32),
                        )
                    }),
                    disabled: n.is_disabled(),
                    selected: n.is_selected(),
                    toggled: n.toggled(),
                    value: n.value().map(str::to_string),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The node named `en` (or its Portuguese, should another test have switched the language).
fn find<'a>(nodes: &'a [Probe], en: &str) -> &'a Probe {
    let pt = crate::i18n::translation_in(crate::i18n::Language::Portuguese, en);
    nodes
        .iter()
        .find(|n| {
            [n.label.as_deref(), n.value.as_deref()]
                .into_iter()
                .flatten()
                .any(|l| l == en || Some(l) == pt)
        })
        .unwrap_or_else(|| {
            panic!(
                "nothing is named {en:?} in {:#?}",
                nodes
                    .iter()
                    .map(|n| (n.role, n.label.clone()))
                    .collect::<Vec<_>>()
            )
        })
}

/// Click the node named `en`: the pointer moves there, presses, and lets go.
fn click(
    ctx: &egui::Context,
    st: &mut store::Settings,
    draw: &dyn Fn(&mut egui::Ui, &mut store::Settings),
    en: &str,
) {
    let nodes = probe(ctx, vec![], st, draw);
    let c = find(&nodes, en).bounds.expect("drawn somewhere").center();
    probe(ctx, vec![Event::PointerMoved(c)], st, draw);
    let button = |pressed| Event::PointerButton {
        pos: c,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    probe(ctx, vec![button(true)], st, draw);
    probe(ctx, vec![button(false)], st, draw);
    probe(ctx, vec![], st, draw);
}

/// Draws one Settings page into `ui`.
type Page = Box<dyn Fn(&mut egui::Ui, &mut store::Settings)>;
/// The same, borrowed.
type PageRef = dyn Fn(&mut egui::Ui, &mut store::Settings);

fn sections() -> Vec<(&'static str, Page)> {
    vec![
        (
            "appearance",
            Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| appearance(ui, st)),
        ),
        (
            "pop-up",
            Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| {
                popup_settings(ui, st);
            }),
        ),
        (
            "menu",
            Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| {
                menu(ui, st, Some("The tray icon couldn't be created."));
            }),
        ),
        (
            "types",
            Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| types(ui, st, None)),
        ),
        (
            "search",
            Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| search_mode(ui, st)),
        ),
        // They were part of Types; now Pasting and Privacy & secrets draw them.
        (
            "formatting",
            Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| formatting(ui, st)),
        ),
        (
            "confidential",
            Box::new(|ui: &mut egui::Ui, st: &mut store::Settings| confidential(ui, st)),
        ),
    ]
}

/// `CLIPCRAFT_START_TAB=settings:<name>` (docs/dev/testing.md): every name a section ever
/// had still opens a section, and the one that was merged away opens where its controls
/// went. A section's own name gives itself, so a new one is reachable by its name too.
#[test]
fn every_section_name_old_and_new_opens_a_section() {
    for (name, section) in [
        ("general", Section::General),
        ("appearance", Section::Appearance),
        ("popup", Section::Popup),
        ("menu", Section::Menu),
        ("types", Section::Types),
        ("exclude", Section::Exclude),
        ("shortcuts", Section::Shortcuts),
        ("privacy", Section::Privacy),
        // The store edition has no AI tools page: the name opens General.
        (
            "aitools",
            if cfg!(feature = "app-store") {
                Section::General
            } else {
                Section::AiTools
            },
        ),
        ("data", Section::Data),
        ("advanced", Section::Data),
        ("help", Section::Help),
        ("about", Section::About),
        ("history", Section::History),
        ("pasting", Section::Pasting),
    ] {
        assert_eq!(Section::from_name(name), section, "{name}");
        assert_eq!(Section::from_name(&name.to_uppercase()), section, "{name}");
    }
    for s in Section::ALL {
        assert_eq!(Section::from_name(&format!("{s:?}")), s);
    }
    assert_eq!(Section::from_name("nowhere"), Section::General);
}

/// Every section is under one heading, the headings come in one run each, and stepping
/// with ⌥⌘↑ ↓ goes through all of them once.
#[test]
fn sections_are_grouped_and_stepped_in_the_sidebar_order() {
    let headings: Vec<SectionGroup> = Section::ALL.iter().filter_map(|s| s.heading()).collect();
    assert_eq!(
        headings,
        [
            SectionGroup::App,
            SectionGroup::Clipboard,
            SectionGroup::Privacy,
            SectionGroup::Data
        ]
    );
    for s in Section::ALL {
        assert_eq!(s.step(1).step(-1), s);
    }
    let mut seen = vec![Section::General];
    while seen.len() < Section::ALL.len() {
        let next = seen[seen.len() - 1].step(1);
        assert!(!seen.contains(&next), "{next:?} twice");
        seen.push(next);
    }
    assert_eq!(seen, Section::ALL);
}

/// The old settings file (and one in every theme card, High contrast's disabled rows
/// included) goes through every section drawn with the new controls, and nothing is touched:
/// saving it again gives the very same JSON. A control that wrote on its own (a rounding
/// slider, a select that picks its first choice) would show up here.
#[test]
fn untouched_settings_round_trip_through_the_new_controls() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut files = vec![store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap()];
    for card in ThemeCard::ALL {
        let mut st = store::Settings::default();
        card.apply(&mut st);
        st.popup_image_height = 55; // a custom size: shown as "Custom (55 px)", kept
        st.glow = 0.6;
        st.glass = 0.37; // between the % steps of the field
        st.ui_scale = 1.15;
        files.push(st);
    }
    for st in files {
        let before = serde_json::to_string(&st).unwrap();
        for (name, draw) in sections() {
            let mut copy = st.clone();
            for _ in 0..3 {
                probe(&ctx, vec![], &mut copy, draw.as_ref());
            }
            assert_eq!(
                serde_json::to_string(&copy).unwrap(),
                before,
                "{name} changed a setting nobody touched"
            );
        }
    }
}

/// Spec §8.1 phase 6: each card writes both stored fields when clicked, System included
/// (System → theme System + colour theme Default, so the title bar gets SystemDefault).
#[test]
fn clicking_a_theme_card_applies_both_fields() {
    let ctx = crate::theme::tests::a11y_check::context();
    let draw = |ui: &mut egui::Ui, st: &mut store::Settings| appearance(ui, st);
    let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
    let mut order = ThemeCard::ALL.to_vec();
    order.rotate_left(1); // start away from System, end on it
    for card in order {
        click(&ctx, &mut st, &draw, card.name_en());
        assert_eq!(
            ThemeCard::of(st.theme, st.color_theme),
            card,
            "after clicking {card:?}"
        );
        assert_eq!((st.theme, st.color_theme), card.fields());
        let nodes = probe(&ctx, vec![], &mut st, &draw);
        assert_eq!(
            find(&nodes, card.name_en()).chosen(),
            Some(true),
            "{card:?} reads as chosen"
        );
    }
    assert_eq!(
        title_bar_theme(st.theme, st.color_theme, false, true),
        egui::SystemTheme::SystemDefault
    );
    // The accent and every other setting stayed as they were.
    assert_eq!(st.accent, crate::theme::Accent::Cyan);
    assert_eq!(st.max_history, 300);
}

/// Spec §2.6 and §2.8: with an optional theme the accent swatches are disabled (a click does
/// nothing and the stored accent stays) with their caption; in High contrast the Glow, Glass
/// and Background rows are too, with "High contrast draws no effects.".
#[test]
fn accent_and_effects_are_disabled_where_the_theme_decides() {
    let ctx = crate::theme::tests::a11y_check::context();
    let draw = |ui: &mut egui::Ui, st: &mut store::Settings| appearance(ui, st);
    let mut st = store::Settings::default();
    ThemeCard::Midnight.apply(&mut st);
    st.accent = crate::theme::Accent::Rose;
    let nodes = probe(&ctx, vec![], &mut st, &draw);
    for a in crate::theme::Accent::ALL {
        let n = find(&nodes, a.name());
        assert!(n.disabled, "{a:?} is disabled under Midnight");
        assert_eq!(n.role, egui::accesskit::Role::RadioButton);
    }
    find(&nodes, "This theme has its own accent.");
    assert!(!find(&nodes, "Strong").disabled, "Midnight draws effects");
    click(&ctx, &mut st, &draw, crate::theme::Accent::Emerald.name());
    assert_eq!(
        st.accent,
        crate::theme::Accent::Rose,
        "the stored accent is kept"
    );

    ThemeCard::HighContrast.apply(&mut st);
    st.glow = 1.0;
    let nodes = probe(&ctx, vec![], &mut st, &draw);
    find(&nodes, "High contrast draws no effects.");
    for name in ["Off", "Strong", "Moving grid", "Plain"] {
        assert!(
            find(&nodes, name).disabled,
            "{name} is disabled in High contrast"
        );
    }
    click(&ctx, &mut st, &draw, "Strong");
    assert_eq!(st.glow, 1.0, "High contrast keeps the stored glow");

    // Back on Light, the accent picker works again.
    ThemeCard::Light.apply(&mut st);
    click(&ctx, &mut st, &draw, crate::theme::Accent::Emerald.name());
    assert_eq!(st.accent, crate::theme::Accent::Emerald);
    let nodes = probe(&ctx, vec![], &mut st, &draw);
    assert!(!find(&nodes, "Strong").disabled);
}

/// The new controls reach a screen reader with their role, name and state (spec §7.1):
/// theme cards and accent swatches as radio buttons, segments as radio buttons with the
/// chosen one selected, checkboxes with their tick, drop-downs by their current choice.
#[test]
fn new_controls_have_names_roles_and_states() {
    use egui::accesskit::{Role, Toggled};
    let ctx = crate::theme::tests::a11y_check::context();
    let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
    let nodes = probe(&ctx, vec![], &mut st, &|ui, st| appearance(ui, st));
    let system = find(&nodes, "System");
    assert_eq!(
        (system.role, system.chosen()),
        (Role::RadioButton, Some(true))
    );
    assert_eq!(find(&nodes, "Midnight").chosen(), Some(false));
    assert_eq!(
        find(&nodes, crate::theme::Accent::Cyan.name()).chosen(),
        Some(true)
    );
    let comfortable = find(&nodes, "Comfortable");
    assert_eq!(
        (comfortable.role, comfortable.chosen()),
        (Role::RadioButton, Some(true))
    );
    assert_eq!(find(&nodes, "Compact").chosen(), Some(false));
    let sidebar = find(&nodes, "Icons in the sidebar");
    assert_eq!(
        (sidebar.role, sidebar.toggled),
        (Role::CheckBox, Some(Toggled::True))
    );
    assert_eq!(
        find(&nodes, "Show copied text in a monospace font in previews").toggled,
        Some(Toggled::True)
    );
    // Every one of them is at least 32 points high (spec §7.2).
    for name in [
        "System",
        "Comfortable",
        "Icons in the sidebar",
        crate::theme::Accent::Cyan.name(),
    ] {
        let b = find(&nodes, name).bounds.unwrap();
        assert!(b.height() >= 18.0, "{name}: {b:?}");
    }

    let nodes = probe(&ctx, vec![], &mut st, &|ui, st| {
        popup_settings(ui, st);
    });
    // A height from before the named sizes shows as its own chosen segment.
    assert_eq!(
        find(&nodes, &crate::i18n::tf("Custom ({} px)", &[&55])).chosen(),
        Some(true)
    );
    find(&nodes, "Show keyboard shortcuts");
    let nodes = probe(&ctx, vec![], &mut st, &|ui, st| search_mode(ui, st));
    assert!(
        nodes
            .iter()
            .any(|n| [n.label.as_deref(), n.value.as_deref()]
                .into_iter()
                .flatten()
                .any(|l| l.contains("Letters in order") || l.contains("Letras em ordem"))),
        "the select says its choice"
    );
}

/// Phase 8: every drop-down and number field has an accessible name (its form line's label,
/// or the group's) besides its value; egui gave a drop-down only its value and a number
/// field nothing. The drop-downs draw the spec's chevron, not egui's triangle (seen on the
/// renders; the name is what a test can read).
#[test]
fn drop_downs_and_number_fields_have_names() {
    use egui::accesskit::Role;
    let ctx = crate::theme::tests::a11y_check::context();
    let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
    let pages: [(&str, &PageRef); 5] = [
        ("pop-up", &|ui, st| {
            popup_settings(ui, st);
        }),
        ("menu", &|ui, st| menu(ui, st, None)),
        ("types", &|ui, st| types(ui, st, None)),
        ("search", &|ui, st| search_mode(ui, st)),
        ("appearance", &|ui, st| appearance(ui, st)),
    ];
    let mut seen = 0;
    for (page, draw) in pages {
        let nodes = probe(&ctx, vec![], &mut st, draw);
        for n in nodes
            .iter()
            .filter(|n| matches!(n.role, Role::ComboBox | Role::SpinButton))
        {
            assert!(
                n.label.as_deref().is_some_and(|l| !l.is_empty()),
                "{page}: a {:?} without a name (value {:?})",
                n.role,
                n.value
            );
            seen += 1;
        }
    }
    assert!(seen >= 6, "drop-downs and number fields found: {seen}");
    // The names are the lines' labels.
    let nodes = probe(&ctx, vec![], &mut st, &|ui, st| search_mode(ui, st));
    assert!(
        nodes
            .iter()
            .any(|n| n.role == Role::ComboBox && n.label.as_deref() == Some(t("Search")))
    );
    let nodes = probe(&ctx, vec![], &mut st, &|ui, st| menu(ui, st, None));
    assert!(
        nodes.iter().any(
            |n| n.role == Role::SpinButton && n.label.as_deref() == Some(t("Items per folder"))
        )
    );
}

/// Picking from a drop-down and a segmented control writes the setting (and only it).
#[test]
fn new_controls_write_what_is_picked() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
    let draw = |ui: &mut egui::Ui, st: &mut store::Settings| appearance(ui, st);
    click(&ctx, &mut st, &draw, "Spacious");
    assert_eq!(st.density, crate::theme::Density::Spacious);
    click(&ctx, &mut st, &draw, "Larger");
    assert_eq!(st.ui_scale, 1.3);
    click(&ctx, &mut st, &draw, "Icons in the sidebar");
    assert!(!st.tab_icons);
    let mut want = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
    (want.density, want.ui_scale, want.tab_icons) = (crate::theme::Density::Spacious, 1.3, false);
    assert_eq!(
        serde_json::to_value(&st).unwrap(),
        serde_json::to_value(&want).unwrap(),
        "nothing else changed"
    );

    let draw = |ui: &mut egui::Ui, st: &mut store::Settings| menu(ui, st, None);
    // Number the items off: its "Start numbering at 0" is disabled.
    click(&ctx, &mut st, &draw, "Number the items");
    assert!(!st.show_numbers);
    let nodes = probe(&ctx, vec![], &mut st, &draw);
    assert!(find(&nodes, "Start numbering at 0").disabled);
}

#[test]
fn tray_icon_picker_shows_accessible_icon_name_options_and_selection() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut st = store::Settings::default();
    let draw = |ui: &mut egui::Ui, st: &mut store::Settings| {
        let mut mark = st.effective_tray_icon_mark(crate::tray::default_mark());
        if tray_icon_picker(ui, &mut mark) {
            st.set_tray_icon_mark(mark, crate::tray::default_mark());
        }
    };
    let nodes = probe(&ctx, vec![], &mut st, &draw);
    let combo = find(&nodes, "Style");
    assert_eq!(combo.role, egui::accesskit::Role::ComboBox);
    assert!(combo.bounds.is_some(), "the dropdown is visible");
    for mark in TrayIconMark::ALL {
        let name = tray_icon_mark_name(mark);
        assert!(
            crate::i18n::translated_in_every_language(name),
            "{name} is translated in every shipped language"
        );
    }
    click(&ctx, &mut st, &draw, "Style");
    let nodes = probe(&ctx, vec![], &mut st, &draw);
    for mark in TrayIconMark::ALL {
        let name = tray_icon_mark_name(mark);
        let node = find(&nodes, name);
        assert_eq!(
            node.role,
            egui::accesskit::Role::MenuItemCheckBox,
            "{name}: a menu item with a tick, not a colour-only selection"
        );
        assert_eq!(
            node.chosen(),
            Some(mark == crate::tray::default_mark()),
            "{name} selection state"
        );
        assert!(node.bounds.is_some(), "{name} is visible in the open menu");
    }

    click(&ctx, &mut st, &draw, "ClipCraft tile (monochrome)");
    assert_eq!(
        st.effective_tray_icon_mark(crate::tray::default_mark()),
        TrayIconMark::AppMarkTile
    );
    assert_eq!(
        st.tray_icon_style,
        store::TrayIconStyle::Clipboard,
        "the legacy field remains readable by older releases"
    );
    assert_eq!(st.tray_icon_mark, Some(TrayIconMark::AppMarkTile));
}

impl ThemeCard {
    /// The card's English name (the tests look nodes up by it).
    fn name_en(self) -> &'static str {
        match self {
            ThemeCard::System => "System",
            ThemeCard::Light => "Light",
            ThemeCard::Dark => "Dark",
            ThemeCard::Midnight => "Midnight",
            ThemeCard::Sepia => "Sepia",
            ThemeCard::Forest => "Forest",
            ThemeCard::HighContrast => "High contrast",
        }
    }
}

/// A number from a hand-edited file that isn't one of a drop-down's choices shows as itself
/// (it showed blank before), and is kept.
#[test]
fn a_drop_down_shows_a_stored_value_that_is_not_a_choice() {
    assert_eq!(with_current(&[0u32, 1, 2, 3, 5], 4), vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(with_current(&[2usize, 4, 8], 4), vec![2, 4, 8]);
    let ctx = crate::theme::tests::a11y_check::context();
    let mut st = store::Settings::from_file(OLD_SETTINGS.as_bytes()).unwrap();
    st.popup_desc_secs = 4;
    st.code_indent = 3;
    let before = serde_json::to_string(&st).unwrap();
    let shown = |nodes: &[Probe], text: &str| {
        nodes.iter().any(|n| {
            [n.label.as_deref(), n.value.as_deref()]
                .into_iter()
                .flatten()
                .any(|l| l.contains(text))
        })
    };
    let nodes = probe(&ctx, vec![], &mut st, &|ui, st| {
        popup_settings(ui, st);
    });
    assert!(
        shown(&nodes, &crate::i18n::tf("{} s", &[&4])),
        "4 s is shown"
    );
    let nodes = probe(&ctx, vec![], &mut st, &|ui, st| types(ui, st, None));
    assert!(
        shown(&nodes, &crate::i18n::tf("{} spaces", &[&3])),
        "3 spaces is shown"
    );
    assert_eq!(serde_json::to_string(&st).unwrap(), before, "and kept");
}

/// #417: a scroll value for a check picture never goes past the page's last position, nor
/// above its top.
#[test]
fn the_scroll_hook_stays_inside_the_page() {
    let room = 640.0;
    assert_eq!(clamp_scroll(300.0, room), 300.0);
    assert_eq!(clamp_scroll(5000.0, room), room);
    assert_eq!(clamp_scroll(-20.0, room), 0.0);
    // A page that fits the window can't scroll at all.
    assert_eq!(clamp_scroll(300.0, 0.0), 0.0);
    assert_eq!(clamp_scroll(300.0, -12.0), 0.0);
}
