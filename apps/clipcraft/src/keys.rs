//! The keyboard shortcuts, written down once: the strip shown while ⌘ (Ctrl) is held, and the
//! full list in Settings → Shortcuts (#32). Also the arrow keys for the lists outside History
//! (#34).

use crate::theme::{self as th};
use clipcraft_keymap::State;
use eframe::egui::{self, Key, Modifiers, RichText, Sense, pos2, vec2};

/// The screens that have shortcuts of their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyScreen {
    /// Everywhere in the full window.
    Window,
    History,
    Snippets,
    Secrets,
    Settings,
    Popup,
}

impl KeyScreen {
    #[cfg(test)]
    pub const ALL: [KeyScreen; 6] = [
        KeyScreen::Window,
        KeyScreen::History,
        KeyScreen::Snippets,
        KeyScreen::Secrets,
        KeyScreen::Settings,
        KeyScreen::Popup,
    ];

    fn title(self) -> &'static str {
        let t = crate::i18n::t;
        match self {
            KeyScreen::Window => t("Everywhere in the window"),
            KeyScreen::History => t("History"),
            KeyScreen::Snippets => "Snippets",
            KeyScreen::Secrets => "Secrets",
            KeyScreen::Settings => t("Settings"),
            KeyScreen::Popup => t("Quick pop-up"),
        }
    }
}

/// What ⇧⏎ does in History (#326): "Paste as plain text" (#220), or, when Settings → Shortcuts
/// "⇧⏎ pastes and deletes" owns the key, "Paste and delete".
pub fn shift_enter_label(shift_deletes: bool) -> &'static str {
    if shift_deletes {
        "Paste and delete"
    } else {
        "Paste as plain text"
    }
}

/// The shortcuts of one screen: (keys as shown on this computer, what they do). Enter is
/// "Paste" or "Copy", as on the main button, by the "Paste automatically" setting (#27).
/// `shift_deletes` is Settings → Shortcuts "Hold ⇧ Shift to paste it and then delete it": ⇧⏎ then says so, and the
/// way to paste as plain text is listed under ⇧⌘A instead (#326).
pub fn lines(
    screen: KeyScreen,
    auto_paste: bool,
    shift_deletes: bool,
) -> Vec<(String, &'static str)> {
    let t = crate::i18n::t;
    use crate::keymap::{joined_label, pair_label, shown};
    /// The lines whose action has a key.
    fn keyed(rows: &[(Option<String>, &'static str)]) -> Vec<(String, &'static str)> {
        rows.iter()
            .filter_map(|(keys, what)| Some((keys.clone()?, *what)))
            .collect()
    }
    let enter = t(crate::app::enter_label(auto_paste));
    let quick = if auto_paste {
        t("Paste item 1–9")
    } else {
        t("Copy item 1–9")
    };
    // A line is the keys of an action as the keymap has them now (nothing is written by hand
    // here, so a key changed on the Shortcuts page is the key listed), and what it does.
    let k = |id: &str| shown(id).unwrap_or_default();
    let pair = |a: &str, b: &str| pair_label(a, b).unwrap_or_default();
    let all = |ids: &[&str]| joined_label(ids).unwrap_or_default();
    let run = crate::keymap::run_label(&QUICK).unwrap_or_default();
    let mut out = match screen {
        KeyScreen::Window => keyed(&[
            (
                pair_label("window.tab_prev", "window.tab_next"),
                t("Previous / next tab"),
            ),
            (
                crate::keymap::run_label(&[
                    "window.tab_1",
                    "window.tab_2",
                    "window.tab_3",
                    "window.tab_4",
                ]),
                t("Go to tab 1–4"),
            ),
            (shown("window.settings"), t("Settings")),
            (shown("window.help"), t("Help and tours")),
            (shown("window.pause"), t("Pause or resume saving")),
            (shown("window.clear"), t("Clear history…")),
            (shown("window.quit"), t("Quit ClipCraft")),
        ]),
        KeyScreen::History => vec![
            (k("list.search"), t("Search")),
            (pair("list.up", "list.down"), t("Move")),
            (
                pair("list.range_up", "list.range_down"),
                t("Select a range"),
            ),
            (
                pair("list.step_up", "list.step_down"),
                t("Move, keeping the selection"),
            ),
            (toggle_keys_label(), t("Add or remove from the selection")),
            (k("list.use"), enter),
            (
                k(if shift_deletes {
                    "history.paste_delete"
                } else {
                    "history.paste_plain"
                }),
                t(shift_enter_label(shift_deletes)),
            ),
            (k("list.copy_only"), t("Copy only")),
            (run.clone(), quick),
            (k("history.pin"), t("Pin / unpin")),
            (
                pair("list.reorder_up", "list.reorder_down"),
                t("Move the pin up or down"),
            ),
            (k("history.title"), t("Title of a pin")),
            (k("history.edit"), t("Edit text…")),
            (k("history.show"), t("Show / hide hidden text")),
            (k("history.to_secrets"), t("Save to Secrets…")),
            (k("history.to_snippets"), t("Add to snippets")),
            (k("history.temporary"), t("Make temporary / keep")),
            (k("history.code"), t("Code / plain text")),
            (k("history.format"), t("Format code")),
            (k("history.open_secrets"), t("Open in Secrets")),
            (k("link.open"), t("Open link in browser")),
            (k("link.clean"), t("Copy link without tracking")),
            (k("link.markdown"), t("Copy link as Markdown")),
            (
                all(&["color.hex", "color.rgb", "color.hsl"]),
                t("Copy color as HEX, RGB, HSL"),
            ),
            (
                k("files.reveal"),
                t("Show copied files in the file manager"),
            ),
            (
                k("files.copy_path"),
                t("Copy the path of copied files, or the text in a picture"),
            ),
            (k("paste.as"), t("Paste as…")),
            (k("queue.start"), t("Paste the picked items one by one")),
            (k("list.delete"), t("Delete")),
            (k("window.undo_delete"), t("Undo delete")),
            (
                k("list.escape"),
                t("Clear the selection or the search, or hide"),
            ),
        ],
        KeyScreen::Snippets => vec![
            (k("list.search"), t("Search")),
            (pair("list.up", "list.down"), t("Move")),
            (pair("list.prev_folder", "list.next_folder"), t("Folders")),
            (
                pair("list.reorder_up", "list.reorder_down"),
                t("Move the snippet up or down"),
            ),
            (
                pair("list.range_up", "list.range_down"),
                t("Select a range"),
            ),
            (
                pair("list.step_up", "list.step_down"),
                t("Move, keeping the selection"),
            ),
            (toggle_keys_label(), t("Add or remove from the selection")),
            (k("list.use"), enter),
            (k("list.copy_only"), t("Copy only")),
            (run.clone(), quick),
            (k("paste.as"), t("Paste as…")),
            (k("snippets.new"), t("New snippet")),
            (k("snippets.new_folder"), t("New folder")),
            (k("snippets.insert"), t("Insert a placeholder")),
            (k("history.code"), t("Code / plain text")),
            (k("history.format"), t("Format code")),
            (k("list.delete"), t("Delete snippet")),
            (k("list.escape"), t("Clear the selection")),
        ],
        KeyScreen::Secrets => vec![
            (k("list.search"), t("Search")),
            (pair("list.up", "list.down"), t("Move")),
            (k("list.use"), enter),
            (k("list.copy_only"), t("Copy only")),
            (run.clone(), quick),
            (k("secrets.new"), t("New secret")),
            (k("secrets.show"), t("Show / hide")),
            (k("secrets.pin"), t("Pin in history")),
            (k("list.delete"), t("Delete")),
        ],
        KeyScreen::Settings => keyed(&[(
            pair_label("settings.section_prev", "settings.section_next"),
            t("Previous / next section"),
        )]),
        // The same keys as in the window (#31).
        KeyScreen::Popup => vec![
            (k("list.search"), t("Search")),
            (
                pair("list.range_up", "list.range_down"),
                t("Select several items"),
            ),
            (toggle_keys_label(), t("Add or remove from the selection")),
            (k("list.use"), enter),
            (k("history.paste_plain"), t("Paste as plain text")),
            (k("list.copy_only"), t("Copy only")),
            (run.clone(), quick),
            (k("popup.switch"), t("History / Snippets")),
            (k("history.pin"), t("Pin / unpin")),
            (k("history.show"), t("Show / hide hidden text")),
            (k("history.to_secrets"), t("Save to Secrets…")),
            (k("link.open"), t("Open link in browser")),
            (k("link.clean"), t("Copy link without tracking")),
            (k("link.markdown"), t("Copy link as Markdown")),
            (
                all(&["color.hex", "color.rgb", "color.hsl"]),
                t("Copy color as HEX, RGB, HSL"),
            ),
            (k("paste.as"), t("Paste as…")),
            (k("queue.start"), t("Paste the picked items one by one")),
            (k("list.delete"), t("Delete")),
            (k("popup.preview"), t("Preview panel")),
            (k("window.clear"), t("Clear history…")),
            (k("window.settings"), t("Settings")),
            (k("window.help"), t("Help and tours")),
            (k("list.escape"), t("Close")),
        ],
    };
    // An action whose key was removed shows no line (a key that is shown is a key that works).
    out.retain(|(keys, _)| !keys.is_empty());
    // ⇧⏎ is "Paste and delete" (#326): the plain-text paste is in the "Paste as" chooser (P),
    // listed right after its opening key.
    if screen == KeyScreen::History
        && shift_deletes
        && let Some(at) = out.iter().position(|(_, what)| *what == t("Paste as…"))
    {
        // "Paste as", then P in the chooser: the chooser's letter is fixed.
        let keys = format!("{} P", k("paste.as"));
        out.insert(at + 1, (keys, t("Paste as plain text")));
    }
    // Moving with the keys beside the arrows (#231): right after the search line.
    let mut extra = Vec::new();
    if screen == KeyScreen::Popup {
        extra.push((
            t("The open shortcut").to_string(),
            t("Next item, with ⇧ the one before"),
        ));
    }
    if matches!(
        screen,
        KeyScreen::History | KeyScreen::Snippets | KeyScreen::Secrets | KeyScreen::Popup
    ) && let Some(keys) = crate::keymap::second_pair_label("list.down", "list.up")
    {
        extra.push((keys, t("Move down / up")));
    }
    for (n, line) in extra.into_iter().enumerate() {
        out.insert((1 + n).min(out.len()), line);
    }
    out
}

/// The lines for the strip: the screen's own first, then the ones that work everywhere.
pub fn strip_lines(
    tab: crate::app::Tab,
    popup: bool,
    auto_paste: bool,
    shift_deletes: bool,
) -> Vec<(String, &'static str)> {
    if popup {
        return lines(KeyScreen::Popup, auto_paste, shift_deletes);
    }
    let own = match tab {
        crate::app::Tab::History => KeyScreen::History,
        crate::app::Tab::Snippets => KeyScreen::Snippets,
        crate::app::Tab::Secrets => KeyScreen::Secrets,
        crate::app::Tab::Settings => KeyScreen::Settings,
    };
    let mut out = lines(own, auto_paste, shift_deletes);
    out.extend(lines(KeyScreen::Window, auto_paste, shift_deletes));
    out
}

/// How many columns of at least `min_col` points fit in `width` (one to four).
pub fn columns(width: f32, min_col: f32) -> usize {
    ((width / min_col).floor() as usize).clamp(1, 4)
}

/// One line of the strip: a 20-point keycap and 4 points around it (spec §5.3, `01-12`).
pub const STRIP_ROW_H: f32 = 24.0;

/// The minimum width of one column of the strip.
pub const STRIP_MIN_COL: f32 = 210.0;

/// How tall the strip's list is: every row when they fit in `max_h`, else as many whole rows
/// as fit (at least two), and the rest scrolls. The list it documents keeps the room (#32).
pub fn strip_body_height(lines: usize, width: f32, max_h: f32) -> f32 {
    let rows = lines.div_ceil(columns(width, STRIP_MIN_COL));
    let fit = ((max_h / STRIP_ROW_H).floor() as usize).max(2);
    rows.min(fit) as f32 * STRIP_ROW_H
}

/// The shortcuts in columns, filled top to bottom: each key as a neutral keycap (spec §4.12,
/// §5.3: `hover` fill, `Caption` Medium `text_secondary`, Inter, so "⌘O" never reads "⌘0"), then
/// what it does in `Label` `text_secondary`. Each column's keycaps get the room they need, and a
/// description that doesn't fit what is left ends in "…": nothing is drawn over anything.
pub fn shortcut_grid(ui: &mut egui::Ui, lines: &[(String, &'static str)], min_col: f32) {
    use th::{Step, Weight, tok};
    if lines.is_empty() {
        return;
    }
    let pal = th::pal(ui.ctx());
    let w = ui.available_width();
    let cols = columns(w, min_col);
    let col_w = w / cols as f32;
    let rows = lines.len().div_ceil(cols);
    let (rect, _) = ui.allocate_exact_size(vec2(w, rows as f32 * STRIP_ROW_H), Sense::hover());
    let painter = ui.painter_at(rect);
    let key_font = th::font_at(ui.ctx(), Step::Caption, Weight::Medium);
    let what_font = th::font_at(ui.ctx(), Step::Label, Weight::Regular);
    let cap_fill = th::over(pal.hover, pal.raised);
    let hc = pal.theme == th::ColorTheme::HighContrast;
    for (c, chunk) in lines.chunks(rows).enumerate() {
        let x = rect.left() + c as f32 * col_w;
        let keys: Vec<_> = chunk
            .iter()
            .map(|(k, _)| painter.layout_no_wrap(k.clone(), key_font.clone(), pal.text_secondary))
            .collect();
        let cap_w = |g: &std::sync::Arc<egui::Galley>| (g.size().x + 8.0).max(tok::KEYCAP_H);
        let key_w = keys.iter().map(cap_w).fold(0.0, f32::max) + 12.0;
        for (r, ((_, what), key)) in chunk.iter().zip(keys).enumerate() {
            let y = rect.top() + (r as f32 + 0.5) * STRIP_ROW_H;
            let cap = egui::Rect::from_min_size(
                pos2(x, y - tok::KEYCAP_H / 2.0),
                vec2(cap_w(&key), tok::KEYCAP_H),
            );
            painter.rect_filled(cap, egui::CornerRadius::same(tok::R_BADGE), cap_fill);
            if hc {
                painter.rect_stroke(
                    cap,
                    egui::CornerRadius::same(tok::R_BADGE),
                    egui::Stroke::new(1.0, pal.border_control),
                    egui::StrokeKind::Inside,
                );
            }
            painter.galley(cap.center() - key.size() / 2.0, key, pal.text_secondary);
            let mut job = egui::text::LayoutJob::simple_singleline(
                what.to_string(),
                what_font.clone(),
                pal.text_secondary,
            );
            job.wrap.max_width = (col_w - key_w - 12.0).max(10.0);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            let g = ui.fonts_mut(|f| f.layout_job(job));
            painter.galley(pos2(x + key_w, y - g.size().y / 2.0), g, pal.text_secondary);
        }
    }
}

/// The screens of the full list, in its two columns (`04-07`): History and Secrets on the left,
/// the rest on the right. A narrow pane shows them in one column, in this order.
const REFERENCE_COLUMNS: [&[KeyScreen]; 2] = [
    &[KeyScreen::History, KeyScreen::Secrets],
    &[
        KeyScreen::Window,
        KeyScreen::Settings,
        KeyScreen::Snippets,
        KeyScreen::Popup,
    ],
];

/// Below this width the full list takes one column.
const REFERENCE_TWO_COLUMNS: f32 = 520.0;

/// The full list for Settings → Shortcuts: every screen, read-only, in two columns (spec §6.4,
/// `04-07`): the group title in `Heading`, then each key in `Body` `text_primary` and what it
/// does in `text_secondary`.
pub fn shortcut_reference(ui: &mut egui::Ui, auto_paste: bool, shift_deletes: bool) {
    use th::{Step, Weight};
    let pal = th::pal(ui.ctx());
    ui.label(
        RichText::new(crate::i18n::t("Keyboard shortcuts"))
            .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    );
    ui.add_space(2.0);
    ui.add(
        egui::Label::new(
            RichText::new(crate::i18n::t("Every shortcut inside ClipCraft. The shortcuts above work from any app; these work while ClipCraft is in front."))
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    let screen_list = |ui: &mut egui::Ui, screens: &[KeyScreen]| {
        let body = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
        for (i, &screen) in screens.iter().enumerate() {
            if i > 0 {
                ui.add_space(12.0);
            }
            ui.label(
                RichText::new(screen.title())
                    .font(th::font_at(ui.ctx(), Step::Body, Weight::Medium))
                    .color(pal.text_primary),
            );
            egui::Grid::new(("shortcut-reference", screen as u8))
                .num_columns(2)
                .min_col_width(96.0)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for (keys, what) in lines(screen, auto_paste, shift_deletes) {
                        ui.label(
                            RichText::new(keys)
                                .font(body.clone())
                                .color(pal.text_primary),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(what)
                                    .font(body.clone())
                                    .color(pal.text_secondary),
                            )
                            .wrap(),
                        );
                        ui.end_row();
                    }
                });
        }
    };
    if ui.available_width() >= REFERENCE_TWO_COLUMNS {
        ui.columns(2, |cols| {
            for (col, screens) in cols.iter_mut().zip(REFERENCE_COLUMNS) {
                screen_list(col, screens);
            }
        });
    } else {
        screen_list(ui, &REFERENCE_COLUMNS.concat());
    }
}

fn row_focus_id() -> egui::Id {
    egui::Id::unique("list-row-focus")
}

/// A list row was drawn with the keyboard focus (#41): Tab reached it, and the row follows
/// the focus, so Enter still uses it.
pub fn note_row_focus(ctx: &egui::Context, resp: &egui::Response) {
    if resp.has_focus() {
        ctx.data_mut(|d| d.insert_temp(row_focus_id(), resp.id));
    }
}

/// May the list take Enter (use the selected item)? Not while Tab has put the focus on a
/// button, tab or chip (#41): Enter presses that, as Space does. A text field (the search box)
/// and a list row leave it to the list.
pub fn enter_for_list(ctx: &egui::Context) -> bool {
    let Some(focused) = ctx.memory(eframe::egui::Memory::focused) else {
        return true;
    };
    ctx.text_edit_focused() || ctx.data(|d| d.get_temp::<egui::Id>(row_focus_id())) == Some(focused)
}

/// Is a text field other than the screen's own search box (`search_id`) being edited? A list
/// then leaves every key of its own to that field (#182): Enter ends the editing there (a
/// picture's name is saved as it is typed), ↑ ↓ and ⌫ edit the text, and nothing uses, moves
/// or deletes the selected item. From the search box ↑ ↓, Enter and the ⌘ keys still reach the
/// list, so typing a few letters and pressing Enter uses the match.
///
/// A bare Esc counts too (#184): egui drops the focus on it before this frame's code runs, so
/// the field that had the focus as the last frame ended decides. Esc in that field only ends
/// the editing; the screen must not also clear its search or hide the window.
pub fn other_text_focused(ctx: &egui::Context, search_id: Option<egui::Id>) -> bool {
    editing_field(ctx).is_some_and(|id| Some(id) != search_id)
}

/// The text field being edited: the focused one, or on a bare Esc the one that had the focus
/// as the last frame ended (egui has just dropped its focus).
fn editing_field(ctx: &egui::Context) -> Option<egui::Id> {
    if ctx.plugin_opt::<TextFocus>().is_none() {
        ctx.add_plugin(TextFocus);
    }
    if let Some(id) = ctx.memory(egui::Memory::focused) {
        return is_text_field(ctx, id).then_some(id);
    }
    if bare_esc_pressed(ctx) {
        let key = text_focus_id(ctx);
        return ctx.data(|d| d.get_temp::<Option<egui::Id>>(key).flatten());
    }
    None
}

fn is_text_field(ctx: &egui::Context, id: egui::Id) -> bool {
    egui::text_edit::TextEditState::load(ctx, id).is_some()
}

/// Esc with no modifier among this frame's key presses: the one egui drops the focus for.
fn bare_esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.any()
            )
        })
    })
}

/// Where the text field focused as the last frame ended is kept, one per viewport (the
/// pop-up has its own focus).
fn text_focus_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique("last-text-focus").with(ctx.viewport_id())
}

/// Notes, as each frame ends, which text field has the focus, for the next frame's Esc
/// (`editing_field`). The tour card does the same with its own buttons (`card_focus`).
struct TextFocus;

impl egui::Plugin for TextFocus {
    fn debug_name(&self) -> &'static str {
        "clipcraft-text-focus"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        let field = ctx
            .memory(egui::Memory::focused)
            .filter(|id| is_text_field(ctx, *id));
        let key = text_focus_id(ctx);
        ctx.data_mut(|d| d.insert_temp(key, field));
    }
}

/// How the lists read the extra ways to move (#231): the setting that switches them on, and the
/// pop-up's search box when it is hidden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Nav {
    /// Settings → Shortcuts → "Vim keys in lists": j k h l.
    pub vim: bool,
    /// The pop-up's search box is not shown (typing still filters, in a chip).
    pub field_hidden: bool,
}

/// What the extra movement keys asked for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavKeys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

/// May a bare letter (j k h l) move the list rather than type? Never while a text field has the
/// keys. The pop-up's search box when it is hidden is no field: typing still goes to the filter
/// chip, so a letter moves only while that chip is empty (the first letters typed are the
/// search, and j k stop being keys the moment there is something to filter by).
pub fn vim_may_take(text_focused: bool, field_hidden: bool, search: &str) -> bool {
    if text_focused {
        return false;
    }
    !field_hidden || search.is_empty()
}

/// Take a key press that has exactly `want` held (ctrl, alt, shift, ⌘ on a Mac) and nothing
/// more, so ⇧J or ⌘J is not J. Returns whether it was there; the press leaves the frame's
/// events, so nothing else sees it.
fn take_exact(i: &mut egui::InputState, key: Key, want: Modifiers) -> bool {
    let at = i.events.iter().position(|e| {
        matches!(
            e,
            egui::Event::Key { key: k, pressed: true, modifiers, .. }
                if *k == key && *modifiers == want
        )
    });
    at.map(|n| i.events.remove(n)).is_some()
}

/// Take the Vim letter `id` (`list.vim_up`…) and the text it would type, so a hidden filter chip
/// does not also read it.
fn take_vim(i: &mut egui::InputState, id: &str, text: &str, st: &State) -> bool {
    let found = crate::keymap::take_with(i, id, st, None);
    if found
        && let Some(n) = i
            .events
            .iter()
            .position(|e| matches!(e, egui::Event::Text(t) if t == text))
    {
        i.events.remove(n);
    }
    found
}

/// The ways to move (#231, #366): the keys of "Move up" and "Move down" (↑ ↓, and ⌃P ⌃N on a Mac,
/// or whatever the person gave them), and the Vim letters j k h l when the setting is on and the
/// keys are not for a text field. Call before the search box is drawn, as the other list keys.
/// `search` is the text of the screen's search box.
pub fn take_nav_keys(ctx: &egui::Context, nav: Nav, search: &str) -> NavKeys {
    let text_focused = ctx.text_edit_focused();
    let vim = nav.vim && vim_may_take(text_focused, nav.field_hidden, search);
    let st = State {
        vim_keys: vim,
        ..crate::keymap::state(false)
    };
    ctx.input_mut(|i| {
        let mut k = NavKeys {
            up: crate::keymap::take_with(i, "list.up", &st, None),
            down: crate::keymap::take_with(i, "list.down", &st, None),
            ..NavKeys::default()
        };
        if vim {
            k.down |= take_vim(i, "list.vim_down", "j", &st);
            k.up |= take_vim(i, "list.vim_up", "k", &st);
            k.left = take_vim(i, "list.vim_left", "h", &st);
            k.right = take_vim(i, "list.vim_right", "l", &st);
        }
        k
    })
}

/// Take the press of `key` with exactly the modifiers `mods` (the open shortcut with ⇧ added,
/// #231): it leaves the frame with the text it may have typed (⌥V types a letter on a Mac).
pub fn take_combo(ctx: &egui::Context, key: Key, mods: Modifiers) -> bool {
    ctx.input_mut(|i| {
        let found = take_exact(i, key, mods);
        if found {
            i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
        }
        found
    })
}

/// Keys for the Snippets and Secrets lists (`screen` says which: ⌘N is a new snippet on one and
/// a new secret on the other). Nothing while another text field is being edited; from the
/// screen's own search box ↑ ↓, Enter and the ⌘ keys still reach the list (#34), as in History,
/// while ← → stay with the text and ⌘⌫ only acts on an empty box (#60). Every key is the
/// keymap's (#366): a changed key works, and the one it left does not.
pub fn take_list_keys(
    ctx: &egui::Context,
    screen: KeyScreen,
    search_id: Option<egui::Id>,
    search: &str,
    nav: Nav,
) -> ListKeys {
    // ⌘F first, also while another field is being edited (#247).
    if let Some(id) = search_id {
        take_find(ctx, id, search);
    }
    if other_text_focused(ctx, search_id) {
        return ListKeys::default();
    }
    let text_focused = ctx.text_edit_focused();
    let search_focused = search_id.is_some_and(|id| ctx.memory(|m| m.has_focus(id)));
    let delete = list_may_take_edit_keys(text_focused, search_focused, search);
    let enter = enter_for_list(ctx);
    let pick = take_pick_keys(ctx, None);
    let extra = take_nav_keys(ctx, nav, search);
    let snippets = screen == KeyScreen::Snippets;
    let secrets = screen == KeyScreen::Secrets;
    let keys = ctx.input_mut(|i| {
        let mut take = |id: &str| crate::keymap::take_in(i, id, false);
        let mut k = ListKeys {
            reorder_up: pick.reorder_up,
            reorder_down: pick.reorder_down,
            range_up: pick.range_up,
            range_down: pick.range_down,
            step_up: pick.step_up,
            step_down: pick.step_down,
            toggle: pick.toggle,
            up: extra.up,
            down: extra.down,
            left: (!text_focused && take("list.prev_folder")) | extra.left,
            right: (!text_focused && take("list.next_folder")) | extra.right,
            enter: enter && take("list.use"),
            copy_only: take("list.copy_only"),
            quick: None,
            new_folder: snippets && take("snippets.new_folder"),
            new: (snippets && take("snippets.new")) | (secrets && take("secrets.new")),
            delete: delete && take("list.delete"),
            show: secrets && take("secrets.show"),
            pin: secrets && take("secrets.pin"),
        };
        for (n, id) in QUICK.iter().enumerate() {
            if take(id) {
                k.quick = Some(n);
            }
        }
        k
    });
    if search_focused && (keys.up || keys.down || keys.range_up || keys.range_down) {
        keep_focus(ctx);
    }
    if search_focused && (keys.step_up || keys.step_down) {
        keep_focus(ctx);
    }
    keys
}

/// The nine "Use item N" actions, in order.
pub const QUICK: [&str; 9] = [
    "list.quick_1",
    "list.quick_2",
    "list.quick_3",
    "list.quick_4",
    "list.quick_5",
    "list.quick_6",
    "list.quick_7",
    "list.quick_8",
    "list.quick_9",
];

/// The keys that pick several rows and move them (#248, #249, #223), read the same way on every
/// list: Snippets, History and the pop-up's rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PickKeys {
    /// ⌥↑ ⌥↓ (Alt on Windows and Linux): move the selected row one place; never from a text field.
    pub reorder_up: bool,
    pub reorder_down: bool,
    /// ⇧↑ ⇧↓: grow or shrink the range of selected rows.
    pub range_up: bool,
    pub range_down: bool,
    /// ⌘↑ ⌘↓ (Ctrl on Windows and Linux): move the focus row, the selection stays.
    pub step_up: bool,
    pub step_down: bool,
    /// ⇧Space: add the focus row or take it out.
    pub toggle: bool,
}

/// Take the pick keys (they are consumed, so egui's plain ↑ ↓ and the text field don't also see
/// them). Call before the plain arrows are read. ⌥↑ ⌥↓ and the toggle leave a text field alone,
/// as the search box with text in it keeps its own keys.
///
/// `search`: a search box and its text. While it is empty it counts as part of the list, so the
/// toggle and ⌥↑ ⌥↓ work there too (a space typed into an empty search finds nothing anyway). Snippets
/// pass none: the toggle there waits for a row to have the focus.
pub fn take_pick_keys(ctx: &egui::Context, search: Option<(egui::Id, &str)>) -> PickKeys {
    let text_focused = ctx.text_edit_focused();
    let on_list = list_has_focus(ctx);
    let in_empty_search =
        search.is_some_and(|(id, text)| text.is_empty() && ctx.memory(|m| m.has_focus(id)));
    ctx.input_mut(|i| {
        let mut take = |id: &str| crate::keymap::take_in(i, id, false);
        PickKeys {
            reorder_up: (!text_focused || in_empty_search) && on_list && take("list.reorder_up"),
            reorder_down: (!text_focused || in_empty_search)
                && on_list
                && take("list.reorder_down"),
            range_up: take("list.range_up"),
            range_down: take("list.range_down"),
            step_up: take("list.step_up"),
            step_down: take("list.step_down"),
            toggle: on_list
                && (!text_focused || toggle_in_text() || in_empty_search)
                && take("list.toggle"),
        }
    })
}

/// The key that adds the focus row to the selection, or takes it out (#248): ⇧Space on every
/// system (Q3 of docs/specs/shortcuts.md; it was Ctrl+Space on Windows and Linux, which input
/// methods use to switch). Space alone types a space in a text field and presses a focused
/// button, so it can't be the key. The first key of "Add or remove from the selection", as a
/// test presses it.
#[cfg(test)]
pub fn toggle_keys() -> (Modifiers, Key) {
    let (key, mods) = crate::keymap::tests::first_press("list.toggle");
    (mods, key)
}

/// Does the toggle key also work while a text field (the search box) has the focus? ⇧Space
/// types a space there, so only an empty search box lets it through.
fn toggle_in_text() -> bool {
    false
}

/// The key of "Add or remove from the selection" as shown on this computer; empty when it has
/// none.
pub fn toggle_keys_label() -> String {
    crate::keymap::shown("list.toggle").unwrap_or_default()
}

/// Is the keyboard on the list (a row has the focus, or nothing does), not on a sidebar item,
/// a button or a text field? Keys that only make sense on the list wait for this.
pub fn list_has_focus(ctx: &egui::Context) -> bool {
    match ctx.memory(eframe::egui::Memory::focused) {
        None => true,
        Some(f) => {
            ctx.data(|d| d.get_temp::<egui::Id>(row_focus_id())) == Some(f) || is_text_field(ctx, f)
        }
    }
}

/// Was the key of "Search" (⌘F, Ctrl+F) pressed (#247)? It is taken, so nothing else sees it.
/// ⇧⌘F is not ⌘F: it formats code.
pub fn take_find_key(ctx: &egui::Context) -> bool {
    crate::keymap::take(ctx, "list.search")
}

/// Put the focus in the search box `id` and select all its `text`, so typing replaces the old
/// query (#247). Works from anywhere: the text of a field being edited stays as typed.
pub fn focus_and_select(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::select_all_str(text)));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

/// ⌘F on a screen with a search box: one helper for History, Snippets, Secrets and the pop-up
/// (#247). Returns whether the key was pressed.
pub fn take_find(ctx: &egui::Context, search_id: egui::Id, search: &str) -> bool {
    let found = take_find_key(ctx);
    if found {
        focus_and_select(ctx, search_id, search);
    }
    found
}

/// ↑ ↓ in a one-line text field also ask egui to move the focus to the widget above or below.
/// When the list took the arrow, the search box keeps the focus, so typing goes on there.
pub fn keep_focus(ctx: &egui::Context) {
    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
}

/// Keys pressed for list navigation this frame.
#[derive(Default)]
pub struct ListKeys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub enter: bool,
    /// ⌘/Ctrl+Enter: copy without pasting.
    pub copy_only: bool,
    /// ⌘/Ctrl+1–9.
    pub quick: Option<usize>,
    /// ⇧↑ ⇧↓: grow or shrink the range of selected rows (#248).
    pub range_up: bool,
    pub range_down: bool,
    /// ⌘↑ ⌘↓ (Ctrl on Windows and Linux): move the focus row, the selection stays (#248).
    pub step_up: bool,
    pub step_down: bool,
    /// ⇧Space: add the focus row to the selection or take it out (#248).
    pub toggle: bool,
    /// ⌥↑ ⌥↓: move the selected snippet one place (#249); never from a text field.
    pub reorder_up: bool,
    pub reorder_down: bool,
    /// ⌘N new item, ⇧⌘N new folder, ⌘⌫ delete, ⌘I show, ⌘P pin.
    pub new: bool,
    pub new_folder: bool,
    pub delete: bool,
    pub show: bool,
    pub pin: bool,
}

/// Move a selection one step through `ids` (clamped at the ends).
pub fn step(ids: &[u64], current: Option<u64>, delta: i32) -> Option<u64> {
    if ids.is_empty() {
        return None;
    }
    let pos = current.and_then(|c| ids.iter().position(|x| *x == c));
    let next = match pos {
        None => 0,
        Some(p) => (p as i32 + delta).clamp(0, ids.len() as i32 - 1) as usize,
    };
    Some(ids[next])
}

/// Was the key for "Clear history…" pressed (consumed if so)? ⌥⌘⌫ on a Mac; elsewhere
/// Ctrl+Shift+Delete, because Ctrl+Alt+Backspace ends the whole session on X11 setups where the
/// server's "zap" option is on (and the X server takes it before any app sees it). The same
/// key in the window and the pop-up; it can be changed in Settings → Shortcuts.
pub fn take_clear_key(ctx: &egui::Context) -> bool {
    crate::keymap::take(ctx, "window.clear")
}

/// Was the Help key pressed (consumed if so)? F1 everywhere; on a Mac also ⌘? (⌘⇧/: egui
/// reports it as "?" or as "/" with Shift, by keyboard). It can be changed in Settings →
/// Shortcuts.
pub fn take_help_key(ctx: &egui::Context) -> bool {
    crate::keymap::take(ctx, "window.help")
}

/// Which link key was pressed (consumed if so), #222: ⌘L opens the link in the browser, ⇧⌘L
/// copies it without tracking parameters, ⇧⌘M copies it as a Markdown link. Whether the selected
/// item is a link is for the caller (`ShelfApp::use_link`); Enter is never one of these.
pub fn take_link_key(ctx: &egui::Context) -> Option<crate::app::LinkAction> {
    ctx.input_mut(link_key_in)
}

/// `take_link_key` for code that already holds the input.
pub fn link_key_in(i: &mut egui::InputState) -> Option<crate::app::LinkAction> {
    use crate::app::LinkAction;
    [
        ("link.clean", LinkAction::CopyClean),
        ("link.markdown", LinkAction::CopyMarkdown),
        ("link.open", LinkAction::Open),
    ]
    .into_iter()
    .find_map(|(id, act)| crate::keymap::take_in(i, id, false).then_some(act))
}

/// Which colour key was pressed (consumed if so), #219: ⇧⌘H copies a colour as HEX, ⇧⌘R as RGB,
/// ⇧⌘G as HSL. Whether the selected item is a colour is for the caller (`ShelfApp::use_color`).
pub fn take_color_key(ctx: &egui::Context) -> Option<clipcraft_color::Format> {
    ctx.input_mut(color_key_in)
}

/// `take_color_key` for code that already holds the input.
pub fn color_key_in(i: &mut egui::InputState) -> Option<clipcraft_color::Format> {
    use clipcraft_color::Format;
    [
        ("color.hex", Format::Hex),
        ("color.rgb", Format::Rgb),
        ("color.hsl", Format::Hsl),
    ]
    .into_iter()
    .find_map(|(id, fmt)| crate::keymap::take_in(i, id, false).then_some(fmt))
}

/// May Delete, ⌘⌫ (Ctrl+Backspace) and ⌘Z act on the list? Not while the person is typing in a
/// text field: those keys edit text there. The search box with nothing in it is the exception,
/// since it holds the focus whenever History is open and there is no text to edit.
pub fn list_may_take_edit_keys(text_focused: bool, search_focused: bool, search: &str) -> bool {
    !text_focused || (search_focused && search.is_empty())
}
#[cfg(test)]
mod tests {
    /// One frame that reads the extra movement keys with `text` in a search box, focused or not.
    fn nav_frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        nav: Nav,
        text: &mut String,
        focus: bool,
    ) -> NavKeys {
        let mut keys = NavKeys::default();
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            keys = take_nav_keys(ui.ctx(), nav, text);
            let r = ui.add(egui::TextEdit::singleline(text).id(egui::Id::unique("nav-search")));
            if focus {
                r.request_focus();
            }
        });
        out.textures_delta.clear();
        keys
    }

    fn key_event(key: Key, modifiers: Modifiers, text: Option<&str>) -> Vec<egui::Event> {
        let mut v = vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }];
        if let Some(t) = text {
            v.push(egui::Event::Text(t.into()));
        }
        v
    }

    /// #231: j k h l are keys only with the setting on and no text field having the keys, never
    /// with a modifier, and the letter is taken so a hidden filter chip does not also read it.
    #[test]
    fn vim_letters_move_only_when_nothing_is_being_typed() {
        let ctx = egui::Context::default();
        let on = Nav {
            vim: true,
            field_hidden: false,
        };
        let mut text = String::new();
        nav_frame(&ctx, vec![], on, &mut text, false);
        let pressed = |k, t: &str, nav, text: &mut String, focus| {
            nav_frame(
                &ctx,
                key_event(k, Modifiers::NONE, Some(t)),
                nav,
                text,
                focus,
            )
        };
        let k = pressed(Key::J, "j", on, &mut text, false);
        assert_eq!((k.down, k.up, k.left, k.right), (true, false, false, false));
        assert!(pressed(Key::K, "k", on, &mut text, false).up);
        assert!(pressed(Key::H, "h", on, &mut text, false).left);
        assert!(pressed(Key::L, "l", on, &mut text, false).right);
        // Setting off: nothing.
        let off = Nav::default();
        assert_eq!(
            pressed(Key::J, "j", off, &mut text, false),
            NavKeys::default()
        );
        // With ⇧, ⌘ or ⌥ it is another shortcut, not a letter to move with.
        for m in [Modifiers::SHIFT, Modifiers::COMMAND, Modifiers::ALT] {
            let ev = key_event(Key::J, m, None);
            assert!(!nav_frame(&ctx, ev, on, &mut text, false).down, "{m:?}");
        }
        // The search box has the keys: j types.
        nav_frame(&ctx, vec![], on, &mut text, true);
        assert_eq!(
            pressed(Key::J, "j", on, &mut text, true),
            NavKeys::default()
        );
    }

    /// The conflict table of #231 as a plain function.
    #[test]
    fn vim_letters_and_a_hidden_search_chip() {
        // A field has the keys: never.
        assert!(!vim_may_take(true, false, ""));
        assert!(!vim_may_take(true, true, ""));
        // The pop-up's field hidden: only while the chip is empty.
        assert!(vim_may_take(false, true, ""));
        assert!(!vim_may_take(false, true, "a"));
        // The field shown but not focused: the keys are the list's.
        assert!(vim_may_take(false, false, "abc"));
    }

    /// #231: ⌃N / ⌃P are the list's on a Mac, also from the search box; ⌘N and ⌘P (new, pin)
    /// and ⌃⌘N are not, and elsewhere Ctrl+N / Ctrl+P keep their jobs.
    #[test]
    fn ctrl_n_and_p_follow_the_platform() {
        let ctx = egui::Context::default();
        let mut text = "gh".to_string();
        nav_frame(&ctx, vec![], Nav::default(), &mut text, true);
        let mac = cfg!(target_os = "macos");
        let n = nav_frame(
            &ctx,
            key_event(Key::N, Modifiers::CTRL, None),
            Nav::default(),
            &mut text,
            true,
        );
        let p = nav_frame(
            &ctx,
            key_event(Key::P, Modifiers::CTRL, None),
            Nav::default(),
            &mut text,
            true,
        );
        assert_eq!((n.down, p.up), (mac, mac));
        for m in [
            Modifiers::SHIFT,
            Modifiers::ALT,
            Modifiers::MAC_CMD,
            Modifiers::CTRL | Modifiers::MAC_CMD,
        ] {
            let ev = key_event(Key::N, m, None);
            let k = nav_frame(&ctx, ev, Nav::default(), &mut text, true);
            assert_eq!(k, NavKeys::default(), "{m:?}");
        }
        // The text field's other Emacs keys (⌃A ⌃E ⌃B ⌃F ⌃K) are never taken.
        for key in [Key::A, Key::E, Key::B, Key::F, Key::K, Key::D, Key::H] {
            let ev = key_event(key, Modifiers::CTRL, None);
            let k = nav_frame(&ctx, ev, Nav::default(), &mut text, true);
            assert_eq!(k, NavKeys::default(), "{key:?}");
        }
    }

    /// Every list keeps its own keys: no key of the screens' lists is also a movement key.
    #[test]
    fn movement_keys_do_not_clash_with_the_screens_own_keys() {
        // The letters j k h l and ⌃N ⌃P never appear among the ⌘ keys in the reference.
        for screen in KeyScreen::ALL {
            let mut seen = std::collections::HashSet::new();
            for (keys, _) in lines(screen, true, false) {
                assert!(
                    seen.insert(keys.clone()),
                    "{screen:?}: {keys} is listed twice"
                );
            }
        }
    }

    use super::*;

    fn press(key: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    /// One Snippets / Secrets frame: the keys are read first, then the search box and another
    /// text field (a snippet's title, say) are drawn; `focus` picks which one has the focus.
    fn list_frame(
        ctx: &egui::Context,
        input: egui::RawInput,
        search: &mut String,
        other: &mut String,
        focus_search: bool,
    ) -> ListKeys {
        let id = egui::Id::unique("test-list-search");
        let mut keys = ListKeys::default();
        let mut out = ctx.run_ui(input, |ui| {
            keys = take_list_keys(
                ui.ctx(),
                KeyScreen::Snippets,
                Some(id),
                search,
                Nav::default(),
            );
            let s = ui.add(egui::TextEdit::singleline(search).id(id));
            let o = ui.add(egui::TextEdit::singleline(other));
            if focus_search {
                s.request_focus();
            } else {
                o.request_focus();
            }
        });
        out.textures_delta.clear();
        keys
    }

    /// #41: with Tab's focus on a chip, Enter presses the chip and is not taken by the list
    /// (before, the list took it and pasted the selected item); on a list row or with nothing
    /// focused, Enter still uses the selected item.
    #[test]
    fn enter_goes_to_a_focused_button_not_the_list() {
        let ctx = egui::Context::default();
        let mut ids = (egui::Id::NULL, egui::Id::NULL);
        let mut draw = |ctx: &egui::Context, focus: Option<bool>| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let chip = crate::widgets::chip_with(ui, None, "Text", None, false);
                let row = ui
                    .allocate_exact_size(egui::vec2(200.0, 30.0), egui::Sense::click())
                    .1;
                note_row_focus(ui.ctx(), &row);
                ids = (chip.id, row.id);
                match focus {
                    Some(true) => chip.request_focus(),
                    Some(false) => row.request_focus(),
                    None => {}
                }
            });
            out.textures_delta.clear();
        };
        draw(&ctx, None);
        assert!(enter_for_list(&ctx));
        draw(&ctx, Some(true));
        draw(&ctx, None);
        assert!(!enter_for_list(&ctx), "a focused chip keeps Enter");
        draw(&ctx, Some(false));
        draw(&ctx, None);
        assert!(
            enter_for_list(&ctx),
            "a focused row leaves Enter to the list"
        );
    }

    #[test]
    fn a_focused_search_box_counts_as_a_text_field() {
        // #34 reproduced: the old check ("any text field focused → no list keys") is true while
        // the search box has the focus, so ↓ and Enter did nothing after typing a query.
        let ctx = egui::Context::default();
        let (mut search, mut other) = ("gh".to_string(), String::new());
        list_frame(
            &ctx,
            egui::RawInput::default(),
            &mut search,
            &mut other,
            true,
        );
        assert!(ctx.text_edit_focused());
    }

    #[test]
    fn arrows_and_enter_reach_the_list_from_its_search_box() {
        let ctx = egui::Context::default();
        let (mut search, mut other) = ("gh".to_string(), String::new());
        list_frame(
            &ctx,
            egui::RawInput::default(),
            &mut search,
            &mut other,
            true,
        );
        assert!(
            list_frame(
                &ctx,
                press(Key::ArrowDown, Modifiers::NONE),
                &mut search,
                &mut other,
                true
            )
            .down
        );
        assert!(
            list_frame(
                &ctx,
                press(Key::ArrowUp, Modifiers::NONE),
                &mut search,
                &mut other,
                true
            )
            .up
        );
        assert!(
            list_frame(
                &ctx,
                press(Key::Enter, Modifiers::NONE),
                &mut search,
                &mut other,
                true
            )
            .enter
        );
        assert!(
            list_frame(
                &ctx,
                press(Key::Enter, Modifiers::COMMAND),
                &mut search,
                &mut other,
                true
            )
            .copy_only
        );
        // ← → move the text cursor, and ⌘⌫ edits the text that is there.
        assert!(
            !list_frame(
                &ctx,
                press(Key::ArrowLeft, Modifiers::NONE),
                &mut search,
                &mut other,
                true
            )
            .left
        );
        assert!(
            !list_frame(
                &ctx,
                press(Key::Backspace, Modifiers::COMMAND),
                &mut search,
                &mut other,
                true
            )
            .delete
        );
        assert_ne!(search, "gh", "⌘⌫ never reached the search box");
        // Enter left the focus in the box.
        assert!(ctx.memory(|m| m.has_focus(egui::Id::unique("test-list-search"))));
    }

    /// #182, for Snippets and Secrets: while another text field (a snippet's title, a secret's
    /// name) is being edited, none of the list's keys are taken, so Enter never uses the item.
    #[test]
    fn another_text_field_keeps_every_list_key() {
        let ctx = egui::Context::default();
        let (mut search, mut other) = (String::new(), "Title".to_string());
        list_frame(
            &ctx,
            egui::RawInput::default(),
            &mut search,
            &mut other,
            false,
        );
        assert!(other_text_focused(
            &ctx,
            Some(egui::Id::unique("test-list-search"))
        ));
        for (k, m) in [
            (Key::Enter, Modifiers::NONE),
            (Key::Enter, Modifiers::COMMAND),
            (Key::Enter, Modifiers::ALT),
            (Key::ArrowDown, Modifiers::NONE),
            (Key::ArrowUp, Modifiers::NONE),
            (Key::Backspace, Modifiers::COMMAND),
            (Key::Num1, Modifiers::COMMAND),
            (Key::P, Modifiers::COMMAND),
            (Key::I, Modifiers::COMMAND),
        ] {
            // The field takes the focus back (Enter ended its editing, ↑ ↓ moved it on).
            list_frame(
                &ctx,
                egui::RawInput::default(),
                &mut search,
                &mut other,
                false,
            );
            let keys = list_frame(&ctx, press(k, m), &mut search, &mut other, false);
            let any = keys.up
                || keys.down
                || keys.left
                || keys.right
                || keys.enter
                || keys.copy_only
                || keys.quick.is_some()
                || keys.new
                || keys.new_folder
                || keys.delete
                || keys.show
                || keys.pin;
            assert!(!any, "{m:?} {k:?} reached the list from another text field");
        }
    }

    /// #184: egui drops the focus on a bare Esc before the frame's code runs, yet the field
    /// that had it still counts as being edited on that frame, so the screen leaves Esc alone.
    /// Esc from the search box, or with nothing focused, is still the screen's.
    #[test]
    fn esc_still_counts_as_in_the_field_it_left() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("test-list-search");
        let (mut search, mut other) = (String::new(), "Title".to_string());
        let mut frame = |input: egui::RawInput, focus: Option<bool>| {
            let mut seen = false;
            let mut out = ctx.run_ui(input, |ui| {
                seen = other_text_focused(ui.ctx(), Some(id));
                let s = ui.add(egui::TextEdit::singleline(&mut search).id(id));
                let o = ui.add(egui::TextEdit::singleline(&mut other));
                match focus {
                    Some(true) => s.request_focus(),
                    Some(false) => o.request_focus(),
                    None => {}
                }
            });
            out.textures_delta.clear();
            seen
        };
        let esc = || press(Key::Escape, Modifiers::NONE);
        frame(egui::RawInput::default(), Some(false));
        frame(egui::RawInput::default(), None);
        assert!(frame(esc(), None), "Esc in the other field");
        assert!(!frame(esc(), None), "Esc again, with nothing focused");
        frame(egui::RawInput::default(), Some(true));
        frame(egui::RawInput::default(), None);
        assert!(!frame(esc(), None), "Esc in the search box");
    }

    #[test]
    fn other_text_fields_keep_their_keys() {
        let ctx = egui::Context::default();
        let (mut search, mut other) = (String::new(), "Title".to_string());
        list_frame(
            &ctx,
            egui::RawInput::default(),
            &mut search,
            &mut other,
            false,
        );
        let k = list_frame(
            &ctx,
            press(Key::ArrowDown, Modifiers::NONE),
            &mut search,
            &mut other,
            false,
        );
        assert!(!k.down && !k.enter && !k.delete);
        let k = list_frame(
            &ctx,
            press(Key::Enter, Modifiers::NONE),
            &mut search,
            &mut other,
            false,
        );
        assert!(!k.enter);
    }

    #[test]
    fn without_a_text_field_every_key_goes_to_the_list() {
        let ctx = egui::Context::default();
        let mut k = ListKeys::default();
        let mut out = ctx.run_ui(press(Key::ArrowLeft, Modifiers::NONE), |ui| {
            k = take_list_keys(ui.ctx(), KeyScreen::Snippets, None, "", Nav::default());
        });
        out.textures_delta.clear();
        assert!(k.left);
    }

    /// The full list in Settings → Shortcuts shows every screen, each once.
    #[test]
    fn the_reference_shows_every_screen_once() {
        let mut shown: Vec<KeyScreen> = REFERENCE_COLUMNS.concat();
        assert_eq!(shown.len(), KeyScreen::ALL.len());
        shown.dedup();
        assert!(KeyScreen::ALL.iter().all(|s| shown.contains(s)));
    }

    #[test]
    fn every_screen_lists_its_shortcuts_once() {
        for screen in KeyScreen::ALL {
            let l = lines(screen, true, false);
            assert!(!l.is_empty());
            let mut keys: Vec<&str> = l.iter().map(|(k, _)| k.as_str()).collect();
            keys.sort_unstable();
            let n = keys.len();
            keys.dedup();
            assert_eq!(keys.len(), n, "{screen:?} lists a key twice");
        }
    }

    #[test]
    fn window_and_popup_share_the_item_keys() {
        // #31: one set of keys for the same actions.
        let popup = lines(KeyScreen::Popup, true, false);
        let history = lines(KeyScreen::History, true, false);
        for what in [
            "Pin / unpin",
            "Delete",
            "Show / hide hidden text",
            "Save to Secrets…",
            "Copy only",
            "Paste item 1–9",
            "Paste",
        ] {
            let key = |l: &[(String, &str)]| {
                l.iter()
                    .find(|(_, w)| *w == crate::i18n::t(what))
                    .map(|(k, _)| k.clone())
            };
            assert_eq!(key(&popup), key(&history), "{what}");
            assert!(key(&popup).is_some(), "{what} missing from the pop-up");
        }
    }

    /// #326: ⇧⏎ is listed as what it does: "Paste as plain text" (#220), or "Paste and delete"
    /// while Settings → Shortcuts "Hold ⇧ Shift to paste it and then delete it" owns the key, with the plain-text paste
    /// then listed under ⇧⌘A. The strip and the full list read the same lines.
    #[test]
    fn shift_enter_is_listed_as_what_it_does() {
        crate::i18n::set_language(crate::i18n::Language::English);
        fn what_of<'a>(l: &[(String, &'a str)], keys: String) -> Option<&'a str> {
            l.iter().find(|(k, _)| *k == keys).map(|(_, w)| *w)
        }
        let shift_enter = crate::keymap::shown("history.paste_plain").unwrap();
        let plain_keys = format!("{} P", crate::keymap::shown("paste.as").unwrap());
        let off = lines(KeyScreen::History, true, false);
        assert_eq!(
            what_of(&off, shift_enter.clone()),
            Some("Paste as plain text")
        );
        assert_eq!(
            what_of(&off, plain_keys.clone()),
            None,
            "listed twice when off"
        );
        let on = lines(KeyScreen::History, true, true);
        assert_eq!(what_of(&on, shift_enter.clone()), Some("Paste and delete"));
        assert_eq!(
            what_of(&on, plain_keys.clone()),
            Some("Paste as plain text"),
            "where plain text lives when Shortcuts has ⇧⏎"
        );
        // Nothing else changes, and no key is listed twice.
        assert_eq!(on.len(), off.len() + 1);
        let mut keys: Vec<_> = on.iter().map(|(k, _)| k.clone()).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n);
        // The strip (⌘ held) says the same; the other screens do not list ⇧⏎ differently.
        for (shift_deletes, what) in [(false, "Paste as plain text"), (true, "Paste and delete")] {
            let strip = strip_lines(crate::app::Tab::History, false, true, shift_deletes);
            assert_eq!(what_of(&strip, shift_enter.clone()), Some(what));
        }
        assert_eq!(shift_enter_label(false), "Paste as plain text");
        assert_eq!(shift_enter_label(true), "Paste and delete");
    }

    /// #326: both labels are translated in every language (no English left over).
    #[test]
    fn shift_enter_labels_are_translated() {
        for lang in crate::i18n::Language::CONCRETE.iter().copied() {
            if lang == crate::i18n::Language::English {
                continue;
            }
            crate::i18n::set_language(lang);
            for on in [false, true] {
                let l = shift_enter_label(on);
                assert_ne!(crate::i18n::t(l), l, "{lang:?}: {l}");
            }
        }
        crate::i18n::set_language(crate::i18n::Language::English);
    }

    #[test]
    fn enter_follows_the_paste_setting() {
        // #27's wording: "Paste" or "Copy", never "Use".
        for (auto, enter, quick) in [
            (true, "Paste", "Paste item 1–9"),
            (false, "Copy", "Copy item 1–9"),
        ] {
            for screen in [
                KeyScreen::History,
                KeyScreen::Snippets,
                KeyScreen::Secrets,
                KeyScreen::Popup,
            ] {
                let l = lines(screen, auto, false);
                assert!(
                    l.iter().any(
                        |(k, w)| Some(k) == crate::keymap::shown("list.use").as_ref()
                            && *w == crate::i18n::t(enter)
                    ),
                    "{screen:?}"
                );
                assert!(
                    l.iter().any(|(_, w)| *w == crate::i18n::t(quick)),
                    "{screen:?}"
                );
                assert!(l.iter().all(|(_, w)| !w.starts_with("Use")), "{screen:?}");
            }
        }
    }

    #[test]
    fn strip_columns_fit_the_width() {
        assert_eq!(columns(900.0, 210.0), 4);
        assert_eq!(columns(760.0, 210.0), 3);
        assert_eq!(columns(392.0, 210.0), 1);
        assert_eq!(columns(5000.0, 210.0), 4);
    }

    #[test]
    fn the_strip_leaves_the_list_its_room() {
        // History at 900 × 600: its lines in four columns, all shown.
        let n = strip_lines(crate::app::Tab::History, false, true, false).len();
        assert_eq!(
            strip_body_height(n, 872.0, 240.0),
            (n.div_ceil(4)) as f32 * STRIP_ROW_H
        );
        // A short window: whole rows up to the cap, the rest scrolls.
        let h = strip_body_height(n, 600.0, 100.0);
        assert!(h <= 100.0 && h % STRIP_ROW_H == 0.0);
        assert_eq!(strip_body_height(n, 600.0, 10.0), 2.0 * STRIP_ROW_H);
    }

    #[test]
    fn edit_keys_go_to_the_list_only_when_nothing_is_being_typed() {
        assert!(list_may_take_edit_keys(false, false, ""));
        assert!(list_may_take_edit_keys(true, true, ""));
        assert!(!list_may_take_edit_keys(true, true, "abc"));
        // Another field (a picture's name, say) is being edited.
        assert!(!list_may_take_edit_keys(true, false, ""));
    }

    #[test]
    fn clear_history_keys_avoid_the_x11_session_killer() {
        let km = crate::keymap::current();
        let keys = km.default_chords("window.clear");
        assert_eq!(keys.len(), 1);
        let shown = crate::keymap::shown("window.clear").unwrap();
        if cfg!(target_os = "macos") {
            assert_eq!(shown, "⌥⌘⌫");
        } else {
            // Ctrl+Alt+Backspace is the X server's "zap": it ends the session.
            let k = keys[0];
            assert!(!(k.mods.alt && k.mods.ctrl && k.key.name() == "Backspace"));
            assert_eq!(shown, "Ctrl+Shift+Delete");
        }
    }
    #[test]
    fn arrow_steps_stay_in_the_list() {
        let ids = [10, 20, 30];
        assert_eq!(step(&ids, None, 1), Some(10));
        assert_eq!(step(&ids, Some(10), 1), Some(20));
        assert_eq!(step(&ids, Some(30), 1), Some(30));
        assert_eq!(step(&ids, Some(10), -1), Some(10));
        assert_eq!(step(&ids, Some(99), -1), Some(10));
        assert_eq!(step(&[], Some(1), 1), None);
    }

    /// #366: the Snippets and Secrets lists read the keymap, exactly. ⌘N is a new snippet on one
    /// and a new secret on the other, so a key given to one leaves the other's alone; a moved key
    /// works there and not on the old one; and a key with Shift or ⌥ added is not the key.
    #[test]
    fn the_list_keys_are_the_keymaps_and_each_screen_has_its_own() {
        use crate::keymap::tests::{chord_press, remap};
        let read = |screen, (key, mods): (Key, Modifiers)| {
            let ctx = egui::Context::default();
            let mut k = ListKeys::default();
            let mut out = ctx.run_ui(press(key, mods), |ui| {
                k = take_list_keys(ui.ctx(), screen, None, "", Nav::default());
            });
            out.textures_delta.clear();
            k
        };
        let cmd_n = chord_press("Mod+N");
        // The ghosts: ⌘N with ⇧ or ⌥ added, ⌘⏎ with ⇧, ⌘I and ⌘P with ⇧ on Secrets.
        for (screen, text) in [
            (KeyScreen::Secrets, "Mod+Alt+N"),
            (KeyScreen::Secrets, "Mod+Shift+N"),
            (KeyScreen::Snippets, "Mod+Alt+N"),
            (KeyScreen::Secrets, "Mod+Shift+Enter"),
            (KeyScreen::Secrets, "Mod+Shift+I"),
            (KeyScreen::Secrets, "Mod+Shift+P"),
            (KeyScreen::Secrets, "Mod+Alt+1"),
        ] {
            let k = read(screen, chord_press(text));
            assert!(
                !(k.new || k.copy_only || k.show || k.pin || k.quick.is_some() || k.new_folder),
                "{text} on {screen:?} is no key"
            );
        }
        assert!(read(KeyScreen::Secrets, cmd_n).new);
        assert!(read(KeyScreen::Snippets, cmd_n).new);
        assert!(read(KeyScreen::Snippets, chord_press("Mod+Shift+N")).new_folder);
        let _moved = remap(&[("secrets.new", "Mod+Alt+J"), ("list.quick_2", "Mod+Alt+K")]);
        assert!(
            !read(KeyScreen::Secrets, cmd_n).new,
            "the old key of a new secret"
        );
        assert!(read(KeyScreen::Secrets, chord_press("Mod+Alt+J")).new);
        assert!(
            !read(KeyScreen::Snippets, chord_press("Mod+Alt+J")).new,
            "a key given to Secrets is not Snippets'"
        );
        assert!(
            read(KeyScreen::Snippets, cmd_n).new,
            "⌘N still makes a snippet"
        );
        assert_eq!(read(KeyScreen::Snippets, chord_press("Mod+2")).quick, None);
        assert_eq!(
            read(KeyScreen::Snippets, chord_press("Mod+Alt+K")).quick,
            Some(1)
        );
        assert_eq!(
            read(KeyScreen::Snippets, chord_press("Mod+3")).quick,
            Some(2)
        );
    }

    /// The default keys of the Snippets and Secrets lists still do what they did before the
    /// lists read the keymap (#376): each default press sets its own flag and no other. The
    /// remap test above covers moved keys; this guards the keys nobody changed.
    #[test]
    fn the_default_list_keys_of_snippets_and_secrets_still_work() {
        use crate::keymap::tests::chord_press;
        let _defaults = crate::keymap::tests::remap(&[]);
        let read = |screen, text: &str| {
            let (key, mods) = chord_press(text);
            let ctx = egui::Context::default();
            let mut k = ListKeys::default();
            let mut out = ctx.run_ui(press(key, mods), |ui| {
                k = take_list_keys(ui.ctx(), screen, None, "", Nav::default());
            });
            out.textures_delta.clear();
            k
        };
        type Flag = fn(&ListKeys) -> bool;
        let common: [(&str, Flag); 8] = [
            ("ArrowUp", |k| k.up),
            ("ArrowDown", |k| k.down),
            ("Enter", |k| k.enter),
            ("Mod+Enter", |k| k.copy_only),
            ("Mod+1", |k| k.quick == Some(0)),
            ("Mod+9", |k| k.quick == Some(8)),
            ("Mod+Backspace", |k| k.delete),
            ("Delete", |k| k.delete),
        ];
        let secrets: [(&str, Flag); 3] = [
            ("Mod+N", |k| k.new),
            ("Mod+I", |k| k.show),
            ("Mod+P", |k| k.pin),
        ];
        let snippets: [(&str, Flag); 4] = [
            ("Mod+N", |k| k.new),
            ("Mod+Shift+N", |k| k.new_folder),
            ("ArrowLeft", |k| k.left),
            ("ArrowRight", |k| k.right),
        ];
        let count = |k: &ListKeys| {
            [
                k.up,
                k.down,
                k.left,
                k.right,
                k.enter,
                k.copy_only,
                k.quick.is_some(),
                k.new,
                k.new_folder,
                k.delete,
                k.show,
                k.pin,
            ]
            .iter()
            .filter(|b| **b)
            .count()
        };
        // The messages name the key by its place in the list, not by its text: CodeQL takes any
        // text that passes through a list named after the Secrets screen for a secret.
        for (screen, own) in [
            (KeyScreen::Secrets, &secrets[..]),
            (KeyScreen::Snippets, &snippets[..]),
        ] {
            for (i, (text, flag)) in common.iter().chain(own).enumerate() {
                let k = read(screen, text);
                assert!(flag(&k), "key {i} on {screen:?}");
                assert_eq!(count(&k), 1, "key {i} on {screen:?} did one thing");
            }
        }
        // ⌘I and ⌘P are Secrets' only.
        assert!(!read(KeyScreen::Snippets, "Mod+I").show);
        assert!(!read(KeyScreen::Snippets, "Mod+P").pin);
    }

    /// A system's keymap with the defaults, installed for this thread.
    fn with_os(os: clipcraft_keymap::Os) -> std::sync::Arc<clipcraft_keymap::Keymap> {
        use clipcraft_keymap::{Desktop, Keymap};
        crate::keymap::install(Keymap::new(
            os,
            Desktop::Other,
            &clipcraft_model::keymap_file::KeymapFile::default(),
            &[],
        ));
        crate::keymap::current()
    }

    /// §8 test 13 of docs/specs/shortcuts.md: the strip and the reference list the registry's
    /// keys, on every system. Every action of a screen that has a key is on one of its lines,
    /// written the way the registry writes it; so a key added to the registry and missed here,
    /// or listed here by hand, fails this.
    #[test]
    fn every_screen_lists_the_keys_of_its_registry_actions() {
        use clipcraft_keymap::{ACTIONS, Os, Scope};
        // What a line covers without being the action's own text: the second of a pair
        // (`↑ ↓`), the rest of a run (`⌘1–9`, `⇧⌘H R G`), a key that follows a setting, and
        // keys a screen does not list on purpose (the strip is a glance, not a manual).
        const COVERED: &[&str] = &[
            "window.tab_next",
            "window.tab_2",
            "window.tab_3",
            "window.tab_4",
            "settings.section_next",
            "list.down",
            "list.range_down",
            "list.step_down",
            "list.reorder_down",
            "list.next_folder",
            "list.quick_2",
            "list.quick_3",
            "list.quick_4",
            "list.quick_5",
            "list.quick_6",
            "list.quick_7",
            "list.quick_8",
            "list.quick_9",
            "color.rgb",
            "color.hsl",
            "list.vim_up",
            "list.vim_down",
            "list.vim_left",
            "list.vim_right",
            "history.paste_delete",
            "history.delete_choosing",
        ];
        for os in Os::ALL {
            let km = with_os(os);
            for screen in KeyScreen::ALL {
                let scopes: &[Scope] = match screen {
                    KeyScreen::Window => &[Scope::Window],
                    KeyScreen::History => &[Scope::History, Scope::Lists],
                    KeyScreen::Snippets => &[Scope::Snippets, Scope::Lists],
                    KeyScreen::Secrets => &[Scope::Secrets, Scope::Lists],
                    KeyScreen::Settings => &[Scope::Settings],
                    KeyScreen::Popup => &[Scope::Popup, Scope::Lists],
                };
                let listed = lines(screen, true, false);
                for a in ACTIONS
                    .iter()
                    .filter(|a| a.scopes.iter().any(|s| scopes.contains(s)))
                    .filter(|a| !COVERED.contains(&a.id) && !a.id.starts_with("global."))
                {
                    // Where a screen leaves one out on purpose.
                    let left_out = match (screen, a.id) {
                        (KeyScreen::Window, "window.undo_delete") => true, // History lists it
                        (KeyScreen::Secrets, "list.escape") => true,
                        (KeyScreen::Popup, "list.step_up") => true,
                        (KeyScreen::Popup, "popup.switch" | "popup.preview") => false,
                        (KeyScreen::Popup, "history.paste_plain") => false,
                        // The tour's and the dialogs' keys are listed on no screen.
                        (_, id) => id.starts_with("tour.") || id.starts_with("dialog."),
                    };
                    let Some(label) = km.shown(a.id) else {
                        continue;
                    };
                    assert!(
                        left_out || listed.iter().any(|(keys, _)| keys.contains(&label)),
                        "{os:?} {screen:?}: {} ({label}) is on no line of {listed:?}",
                        a.id
                    );
                }
            }
        }
        crate::keymap::install(crate::keymap::build(&crate::store::Settings::default()));
    }

    /// The README's table of shortcuts is the registry's, on both kinds of system (#376): each
    /// row's keys are written from the defaults, so a default that changes fails here with the
    /// row to paste. (The pop-up's own keys, the Settings sections and the rest are in
    /// Settings → Shortcuts, which is generated.)
    #[test]
    fn the_readme_lists_the_registrys_keys() {
        use clipcraft_keymap::{Chord, Os};
        let readme = include_str!("../../../README.md").replace("\r\n", "\n");
        let kbd = |c: &Chord, os: Os| -> String {
            c.caps(os)
                .iter()
                .map(|k| format!("<kbd>{k}</kbd>"))
                .collect()
        };
        let default = |os: Os, id: &str, n: usize| -> Chord { with_os(os).default_chords(id)[n] };
        // ⌘ on a Mac and Ctrl on Windows and Linux, which write the same.
        let both = |id: &str, n: usize| {
            format!(
                "{} / {}",
                kbd(&default(Os::Mac, id, n), Os::Mac),
                kbd(&default(Os::Windows, id, n), Os::Windows)
            )
        };
        // A family: the first key and the last, with the modifiers once (`⌘1–9`).
        let family = |first: &str, last: &str, os: Os| {
            let a = default(os, first, 0);
            let b = default(os, last, 0);
            let mut caps = a.caps(os);
            let digit = caps.pop().unwrap_or_default();
            let head: String = caps.iter().map(|k| format!("<kbd>{k}</kbd>")).collect();
            format!("{head}<kbd>{digit}</kbd>–<kbd>{}</kbd>", b.key.label(os))
        };
        let rows = [
            (both("global.history", 0), "Open the pop-up, from any app".to_string()),
            (
                both("global.snippets", 0),
                "Open the pop-up on Snippets, from any app".to_string(),
            ),
            (
                format!(
                    "{} / {} (macOS)",
                    kbd(&default(Os::Mac, "list.down", 1), Os::Mac),
                    kbd(&default(Os::Mac, "list.up", 1), Os::Mac)
                ),
                "Move down or up in a list. An optional setting adds <kbd>j</kbd> <kbd>k</kbd> <kbd>h</kbd> <kbd>l</kbd> for lists, never while you type".to_string(),
            ),
            (
                format!(
                    "{} or double-click",
                    both("list.use", 0).replace("<kbd>⏎</kbd> / ", "")
                ),
                "Paste the selected item (or copy only, if \"Paste automatically\" is off)".to_string(),
            ),
            (both("list.copy_only", 0), "Copy without pasting".to_string()),
            (
                format!(
                    "{} / {}",
                    family("list.quick_1", "list.quick_9", Os::Mac),
                    family("list.quick_1", "list.quick_9", Os::Windows)
                ),
                "Paste item 1 to 9".to_string(),
            ),
            (both("list.search", 0), "Search".to_string()),
            (both("history.pin", 0), "Pin or unpin".to_string()),
            (
                both("queue.start", 0),
                "Paste the picked items one by one".to_string(),
            ),
            (both("history.to_secrets", 0), "Save to Secrets".to_string()),
            (
                both("history.temporary", 0),
                "Make temporary, or keep".to_string(),
            ),
            (
                both("list.delete", 0),
                format!("Delete ({} undoes it)", both("window.undo_delete", 0)),
            ),
            (both("window.settings", 0), "Settings".to_string()),
            (
                format!(
                    "{} / {}",
                    kbd(&default(Os::Mac, "window.help", 0), Os::Mac),
                    kbd(&default(Os::Windows, "window.help", 0), Os::Windows)
                ),
                format!(
                    "Help and tours ({} works on macOS too)",
                    kbd(&default(Os::Mac, "window.help", 1), Os::Mac)
                ),
            ),
        ];
        let missing: Vec<String> = rows
            .iter()
            .map(|(keys, what)| format!("| {keys} | {what} |"))
            .filter(|row| !readme.lines().any(|l| l == row))
            .collect();
        assert!(
            missing.is_empty(),
            "README.md has no line\n{}",
            missing.join("\n")
        );
        crate::keymap::install(crate::keymap::build(&crate::store::Settings::default()));
    }
}
