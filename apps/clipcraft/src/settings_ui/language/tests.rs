use super::*;
use crate::i18n::Language;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

struct Picker {
    ctx: egui::Context,
    value: Language,
    /// The closed drop-down's rect.
    rect: Rect,
    /// The labels of the AccessKit nodes of the last frame, with their roles.
    nodes: Vec<(egui::accesskit::Role, String)>,
}

/// Nodes top to bottom (AccessKit hands them over in no order).
fn top_down(
    mut nodes: Vec<(f64, egui::accesskit::Role, String)>,
) -> Vec<(egui::accesskit::Role, String)> {
    nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
    nodes.into_iter().map(|(_, r, l)| (r, l)).collect()
}

impl Picker {
    fn new() -> Self {
        crate::i18n::set_language(Language::English);
        let mut p = Picker {
            ctx: crate::theme::tests::a11y_check::context(),
            value: Language::System,
            rect: Rect::NOTHING,
            nodes: Vec::new(),
        };
        p.frame(vec![]);
        p
    }

    /// One frame; whether a language was picked in it.
    fn frame(&mut self, events: Vec<Event>) -> bool {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 700.0))),
            events,
            ..Default::default()
        };
        let (mut changed, mut rect) = (false, Rect::NOTHING);
        let value = &mut self.value;
        let mut out = self.ctx.run_ui(input, |ui| {
            let r = ui.horizontal(|ui| {
                changed = language_select(ui, Some("Language"), value, 240.0);
            });
            rect = r.response.rect;
        });
        out.textures_delta.clear();
        self.rect = rect;
        self.nodes = top_down(
            out.platform_output
                .accesskit_update
                .take()
                .map(|u| {
                    u.nodes
                        .into_iter()
                        .map(|(_, n)| {
                            (
                                n.bounds().map_or(0.0, |b| b.y0),
                                n.role(),
                                n.label().unwrap_or_default().to_string(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
        );
        changed
    }

    /// Frames until nothing changes (a menu opens over two frames).
    fn settle(&mut self) -> bool {
        let mut changed = false;
        for _ in 0..4 {
            changed |= self.frame(vec![]);
        }
        changed
    }

    fn press(&mut self, key: Key) -> bool {
        let e = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let changed = self.frame(vec![e(true), e(false)]);
        changed | self.settle()
    }

    fn type_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_string())]);
        self.settle();
    }

    fn open(&mut self) {
        let at = self.rect.center();
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(at), button(true), button(false)]);
        self.settle();
        // The pointer stays out of the way of the rows.
        self.frame(vec![Event::PointerGone]);
        self.settle();
        assert!(self.is_open(), "the menu opened");
    }

    fn is_open(&self) -> bool {
        egui::Popup::is_any_open(&self.ctx)
    }

    /// What the live region says now.
    fn said(&self) -> Option<&str> {
        self.nodes
            .iter()
            .find(|(r, l)| *r == egui::accesskit::Role::Status && !l.is_empty())
            .map(|(_, l)| l.as_str())
    }

    /// The rows of the menu, in order.
    fn rows(&self) -> Vec<&str> {
        self.nodes
            .iter()
            .filter(|(r, _)| *r == egui::accesskit::Role::MenuItemCheckBox)
            .map(|(_, l)| l.as_str())
            .collect()
    }
}

#[test]
fn the_menu_lists_match_system_first_then_the_languages_alphabetically() {
    let mut p = Picker::new();
    p.open();
    assert_eq!(
        p.rows(),
        [
            "Match system",
            "Deutsch",
            "English",
            "Español",
            "Français",
            "Italiano",
            "Nederlands",
            "Polski",
            "Português (Brasil)",
            "Svenska",
            "Türkçe",
            "Русский",
            "Українська",
            "日本語",
            "简体中文"
        ]
    );
    let n = Language::CHOICES.len();
    assert_eq!(
        p.said(),
        Some(format!("{n} languages. Match system").as_str())
    );
}

/// The search has the keys when the menu opens: typing filters, one match left and Enter
/// picks it.
#[test]
fn typing_filters_and_enter_picks_the_one_match() {
    let mut p = Picker::new();
    p.open();
    p.type_text("ger");
    assert_eq!(p.rows(), ["Deutsch"]);
    assert_eq!(p.said(), Some("1 language. Deutsch"));
    assert!(p.press(Key::Enter), "Enter picks it");
    assert_eq!(p.value, Language::German);
    assert!(!p.is_open(), "and the menu closes");
}

#[test]
fn arrows_move_and_enter_picks_the_row_they_are_on() {
    let mut p = Picker::new();
    p.open();
    // Match system, then Deutsch, English.
    p.press(Key::ArrowDown);
    p.press(Key::ArrowDown);
    let n = Language::CHOICES.len();
    assert_eq!(p.said(), Some(format!("{n} languages. English").as_str()));
    p.press(Key::ArrowUp);
    assert_eq!(p.said(), Some(format!("{n} languages. Deutsch").as_str()));
    // Up from the first row goes to the last: the keys never run out.
    p.press(Key::ArrowUp);
    p.press(Key::ArrowUp);
    assert_eq!(p.said(), Some(format!("{n} languages. 简体中文").as_str()));
    assert!(p.press(Key::Enter));
    assert_eq!(p.value, Language::ChineseSimplified);
    assert!(!p.is_open());
}

#[test]
fn typing_moves_the_row_enter_picks_back_to_the_first_match() {
    let mut p = Picker::new();
    p.open();
    p.type_text("an");
    // Deutsch ("German"), Español ("Spanish"), Français, Italiano ("Italian"), Nederlands, and
    // the English names "Russian", "Ukrainian" and "Japanese".
    assert_eq!(
        p.rows(),
        [
            "Deutsch",
            "Español",
            "Français",
            "Italiano",
            "Nederlands",
            "Русский",
            "Українська",
            "日本語"
        ]
    );
    p.press(Key::ArrowDown);
    assert_eq!(p.said(), Some("8 languages. Español"));
    assert!(p.press(Key::Enter));
    assert_eq!(p.value, Language::Spanish);
}

#[test]
fn no_match_says_so_and_enter_does_nothing() {
    let mut p = Picker::new();
    p.open();
    p.type_text("klingon");
    assert!(p.rows().is_empty());
    assert_eq!(p.said(), Some("No language matches"));
    assert!(!p.press(Key::Enter));
    assert_eq!(p.value, Language::System);
    assert!(p.is_open(), "the menu stays, the search can be fixed");
}

#[test]
fn escape_closes_without_picking_and_the_next_open_starts_empty() {
    let mut p = Picker::new();
    p.open();
    p.type_text("fr");
    assert!(!p.press(Key::Escape));
    assert!(!p.is_open());
    assert_eq!(p.value, Language::System);
    p.open();
    assert_eq!(
        p.rows().len(),
        Language::CHOICES.len(),
        "the old search is gone"
    );
}

/// The welcome and Settings → Appearance show the same component, so a change (the order,
/// the search) lands in both.
#[test]
fn the_welcome_and_settings_use_the_same_drop_down() {
    let call = "settings_ui::language_select(";
    assert!(include_str!("../../onboarding.rs").contains(call));
    assert!(include_str!("../appearance.rs").contains("scope(|ui| language_select("));
    // The welcome and every file of the Settings screen.
    let files: Vec<_> = crate::i18n::coverage::app_files()
        .into_iter()
        .filter(|(name, _)| name == "onboarding.rs" || name.starts_with("settings_ui/"))
        .collect();
    assert!(
        files.len() > 2,
        "the Settings files moved: update this test"
    );
    for (file, path) in files {
        let old = ["Language::", "CHOICES"].concat();
        // Only the code outside the tests counts: the tests name what they forbid.
        let code = crate::i18n::coverage::code_only(&std::fs::read_to_string(&path).unwrap());
        assert!(!code.contains(&old), "{file} lists the languages itself");
    }
}
