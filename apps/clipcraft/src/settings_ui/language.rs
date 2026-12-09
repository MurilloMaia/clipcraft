//! Settings → Appearance → Language: the drop-down with a search field, also shown in the welcome.

use super::controls::*;
use crate::i18n::t;
use crate::theme::{self as th, tok};
use crate::widgets as w;
use eframe::egui;

/// What the language drop-down remembers while its menu is open (#278).
#[derive(Clone, Default)]
pub(super) struct LanguageSearch {
    /// What was typed in the menu's search field.
    query: String,
    /// The row Enter picks: an index into the languages that match `query`.
    active: usize,
    /// Whether the search field has had the keyboard focus yet. A menu's first frame is only
    /// measured (nothing in it can take the focus), so the field asks again until it has it.
    focused_once: bool,
}

/// The language drop-down of Settings → Appearance and of the welcome: "Match system" first,
/// then every language alphabetically by its own name, with a search field at the top of the
/// menu (focused when it opens) that finds a language by its name, its English name or its
/// code. Returns true when another language was picked.
pub(crate) fn language_select(
    ui: &mut egui::Ui,
    name: Option<&str>,
    value: &mut crate::i18n::Language,
    width: f32,
) -> bool {
    let mut changed = false;
    let current = value.label();
    w::select_with(
        ui,
        "language-select",
        name,
        current,
        width,
        (
            egui::PopupCloseBehavior::CloseOnClickOutside,
            LANGUAGE_MENU_H,
        ),
        |ctx, id, open| {
            let state_id = id.with("search");
            // A menu that was closed starts again, empty, the next time it opens.
            if !open {
                ctx.data_mut(|d| d.remove::<LanguageSearch>(state_id));
            }
            // Check pictures only (`CLIPCRAFT_OPEN_POPOVER=language[:text]`): open the menu,
            // with the text typed in its search.
            if let Some(query) = ctx.data_mut(|d| d.remove_temp::<String>(language_hook_id())) {
                egui::Popup::open_id(ctx, id.with("popup"));
                ctx.data_mut(|d| {
                    d.insert_temp(
                        state_id,
                        LanguageSearch {
                            query,
                            ..Default::default()
                        },
                    )
                });
            }
        },
        |ui, id| {
            changed = language_menu(ui, id.with("search"), value, width);
        },
    );
    changed
}

/// How tall the language menu may grow before its list scrolls (the search field stays).
pub(super) const LANGUAGE_MENU_H: f32 = 340.0;

/// Check pictures only (`CLIPCRAFT_OPEN_POPOVER=language`, or `language:<text>` to type in the
/// search): the next language drop-down drawn opens its menu.
pub(crate) fn language_hook_id() -> egui::Id {
    egui::Id::unique("clipcraft-open-language-menu")
}

/// The menu of `language_select`: the search field, then the matching languages.
pub(super) fn language_menu(
    ui: &mut egui::Ui,
    state_id: egui::Id,
    value: &mut crate::i18n::Language,
    width: f32,
) -> bool {
    use crate::i18n::{Language, tn};
    let mut st = ui
        .data(|d| d.get_temp::<LanguageSearch>(state_id))
        .unwrap_or_default();
    let search_id = state_id.with("field");
    ui.set_min_width(width);

    // Arrows and Enter belong to the list while the search field has the keys (it has them
    // when the menu opens); on a row that was reached with Tab they keep their usual jobs, so
    // the keyboard never gets stuck in the field.
    let in_field = !st.focused_once || ui.memory(|m| m.has_focus(search_id));
    let before = Language::picker_matches(&st.query);
    let (mut down, mut up, mut enter) = (false, false, false);
    if in_field {
        ui.input_mut(|i| {
            // ast-grep-ignore: no-raw-key (the language menu's own arrows)
            down = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
            // ast-grep-ignore: no-raw-key (the language menu's own arrows)
            up = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
            // ast-grep-ignore: no-raw-key (the language menu's own Enter)
            enter = i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        });
    }
    let n = before.len();
    let mut moved = false;
    if n > 0 {
        st.active = st.active.min(n - 1);
        if down {
            st.active = (st.active + 1) % n;
            moved = true;
        }
        if up {
            st.active = (st.active + n - 1) % n;
            moved = true;
        }
    }
    let mut picked = if enter && n > 0 {
        Some(before[st.active])
    } else {
        None
    };

    let field = w::search_field_with_id(
        ui,
        &mut st.query,
        "Search languages",
        None,
        width,
        Some(search_id),
    )
    .accessible_name(t("Search languages"));
    if field.has_focus() {
        st.focused_once = true;
    } else if !st.focused_once {
        field.request_focus();
    }
    let matches = if field.changed() {
        st.active = 0;
        Language::picker_matches(&st.query)
    } else {
        before
    };
    let n = matches.len();
    st.active = st.active.min(n.saturating_sub(1));

    // What a screen reader says: the count of what is left, and the name the keys are on.
    let said = match matches.get(st.active) {
        Some(l) => format!("{}. {}", tn(n, "{} language", "{} languages"), l.label()),
        None => t("No language matches").to_string(),
    };
    w::live_text(ui.ctx(), "clipcraft-language-live-region", said);

    if matches.is_empty() {
        ui.add_space(4.0);
        note(ui, "No language matches");
        ui.add_space(4.0);
    }
    let row_h = tok::CONTROL_H;
    egui::ScrollArea::vertical()
        .max_height(row_h * 8.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Rows touch, as in the app's other menus.
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, l) in matches.iter().enumerate() {
                let flags = w::MenuFlags {
                    checked: Some(*l == *value),
                    ..Default::default()
                };
                let r = w::menu_item(ui, None, l.label(), None, flags);
                // The row Enter picks wears the focus ring while the search field has the keys.
                if i == st.active && in_field {
                    th::paint_focus_ring(ui.painter(), r.rect, tok::R_BADGE);
                }
                if i == st.active && moved {
                    r.scroll_to_me(None);
                }
                if r.clicked() {
                    picked = Some(*l);
                }
                // "Match system" stands apart from the languages.
                if *l == Language::System && n > 1 {
                    w::menu_separator(ui);
                }
            }
        });
    ui.data_mut(|d| d.insert_temp(state_id, st));

    match picked {
        Some(l) => {
            ui.close();
            let changed = l != *value;
            *value = l;
            changed
        }
        None => false,
    }
}

/// The language drop-down (#278): the keyboard flow in a headless egui context, the screen
/// reader's announcement, and that both places that show it use the one component.
#[cfg(test)]
mod tests {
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
                ctx: crate::theme::a11y_check::context(),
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
                "Português (Brasil)"
            ]
        );
        assert_eq!(p.said(), Some("6 languages. Match system"));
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
        assert_eq!(p.said(), Some("6 languages. English"));
        p.press(Key::ArrowUp);
        assert_eq!(p.said(), Some("6 languages. Deutsch"));
        // Up from the first row goes to the last: the keys never run out.
        p.press(Key::ArrowUp);
        p.press(Key::ArrowUp);
        assert_eq!(p.said(), Some("6 languages. Português (Brasil)"));
        assert!(p.press(Key::Enter));
        assert_eq!(p.value, Language::Portuguese);
        assert!(!p.is_open());
    }

    #[test]
    fn typing_moves_the_row_enter_picks_back_to_the_first_match() {
        let mut p = Picker::new();
        p.open();
        p.type_text("an");
        // Deutsch ("German"), Español ("Spanish"), Français.
        assert_eq!(p.rows(), ["Deutsch", "Español", "Français"]);
        p.press(Key::ArrowDown);
        assert_eq!(p.said(), Some("3 languages. Español"));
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
        assert_eq!(p.rows().len(), 6, "the old search is gone");
    }

    /// The welcome and Settings → Appearance show the same component, so a change (the order,
    /// the search) lands in both.
    #[test]
    fn the_welcome_and_settings_use_the_same_drop_down() {
        let call = "settings_ui::language_select(";
        assert!(include_str!("../onboarding.rs").contains(call));
        assert!(include_str!("appearance.rs").contains("scope(|ui| language_select("));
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
}
