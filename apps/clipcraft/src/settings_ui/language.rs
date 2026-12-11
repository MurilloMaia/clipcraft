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
mod tests;
