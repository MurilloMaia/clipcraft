//! The list of placeholders under a typed `{` in a snippet's text (#408): the same entries, names
//! and today's examples as the Insert picker (`insert.rs`), in a small list anchored under the
//! caret. Typing filters it, ↑ ↓ move through it, Enter or Tab puts the highlighted one in, Esc
//! closes it and leaves the `{` as typed.
//!
//! Two parts:
//!
//! - **The rules**, plain functions on text and a caret, with no egui: [`update`] says when the
//!   list opens (a `{` typed at the caret, not after another `{`), when it goes on (what is
//!   typed after the brace is one word) and when it closes (a space, a `}`, another `{`, the
//!   caret leaving the word, a selection, the focus leaving the box); [`matching`] filters the
//!   entries; [`press`] moves the highlight; [`accept`] puts the code in place of what was typed.
//! - **[`editor`]**, the snippet's text box with the list: it takes the list's keys from this
//!   frame's input before the `TextEdit` is drawn (so the box never sees them), draws the box,
//!   feeds what happened to the rules and draws the list under the caret.
//!
//! Only while the list is showing do ↑ ↓ Enter Tab and Esc belong to it; with it closed, the
//! box's keys are untouched. A snippet shown as code (`lang` is set) never opens it, because `{`
//! is mostly code there.

use super::insert::{self, Entry, Inserted};
use crate::detail;
use crate::i18n::t;
use crate::theme as th;
use crate::widgets::{self as w, SUGGESTION_ROW_H, SuggestionRow};
use eframe::egui::{self, Rect, Vec2, pos2, vec2};

// ---------------------------------------------------------------- the rules

/// The list while it is open: where its `{` is, what was typed after it and which entry is
/// highlighted. Closed is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Open {
    /// The character index of the `{` that opened it.
    pub(super) brace: usize,
    /// What was typed after the brace, up to the caret.
    pub(super) filter: String,
    /// The highlighted entry, an index into [`matching`]'s answer.
    pub(super) selected: usize,
}

/// A key the list took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Up,
    Down,
    /// Enter or Tab: put the highlighted entry in.
    Accept,
    /// Esc.
    Close,
}

/// What a [`Press`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    /// The highlight moved.
    Moved,
    /// Put entry `n` of the matching ones in.
    Accept(usize),
    Close,
}

/// Does `c` end the word typed after the brace?
fn ends_word(c: char) -> bool {
    c.is_whitespace() || matches!(c, '{' | '}')
}

/// Is the caret at the end of its word: nothing, or something that is not part of a word, comes
/// after it? Typing a `{` in front of a word does not offer the list (what it would replace is
/// only what is before the caret).
fn at_word_end(text: &str, caret: usize) -> bool {
    text.chars()
        .nth(caret)
        .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
}

/// What was typed after the `{` at character `brace`, up to the `caret`: None when there is no
/// brace there, the caret is not after it or past the text, or a word break (space, `{`, `}`) is
/// in between.
pub(super) fn word_after(text: &str, brace: usize, caret: usize) -> Option<String> {
    if caret <= brace {
        return None;
    }
    let mut chars = text.chars().skip(brace);
    if chars.next() != Some('{') {
        return None;
    }
    let word: String = chars.take(caret - brace - 1).collect();
    (word.chars().count() == caret - brace - 1 && !word.chars().any(ends_word)).then_some(word)
}

/// Was `after` made from `before` by typing one `{` at `caret` (just after it), with no `{`
/// right before it? Two braces are a literal brace (`{{`), which offers nothing.
pub(super) fn typed_brace(before: &str, after: &str, caret: usize) -> bool {
    if caret == 0 || after.chars().count() != before.chars().count() + 1 {
        return false;
    }
    let at = caret - 1;
    if after.chars().nth(at) != Some('{') || (at > 0 && after.chars().nth(at - 1) == Some('{')) {
        return false;
    }
    after
        .chars()
        .take(at)
        .chain(after.chars().skip(at + 1))
        .eq(before.chars())
}

/// The list after a frame. `prev` is how it stood, `before` the text before this frame's edit
/// (None when the text was not edited), `text` and `caret` how they are now (`caret` None when
/// the box has no focus or something is selected), `plain` whether the snippet is shown as plain
/// text.
pub(super) fn update(
    prev: Option<Open>,
    before: Option<&str>,
    text: &str,
    caret: Option<usize>,
    plain: bool,
) -> Option<Open> {
    let caret = caret.filter(|_| plain)?;
    if !at_word_end(text, caret) {
        return None;
    }
    if let Some(open) = prev
        && let Some(filter) = word_after(text, open.brace, caret)
    {
        // A new word starts the highlight from the top again.
        let selected = if filter == open.filter {
            open.selected
        } else {
            0
        };
        return Some(Open {
            brace: open.brace,
            filter,
            selected,
        });
    }
    before
        .filter(|b| typed_brace(b, text, caret))
        .map(|_| Open {
            brace: caret - 1,
            filter: String::new(),
            selected: 0,
        })
}

/// The entries that fit what was typed: the code after its brace starts with it (`da` and
/// `date:l` find the dates), or so does the name. All of them for nothing typed, none for what
/// is no placeholder (`{name`, `{date+7d`): the list then has nothing to show and the keys stay
/// the box's.
pub(super) fn matching(filter: &str, entries: &[Entry]) -> Vec<Entry> {
    let f = filter.to_lowercase();
    entries
        .iter()
        .copied()
        .filter(|e| {
            let body = e.code.trim_start_matches('{').trim_end_matches('}');
            body.to_lowercase().starts_with(&f) || e.title.to_lowercase().starts_with(&f)
        })
        .collect()
}

/// A key pressed with `n` entries showing: ↑ and ↓ move the highlight, wrapping round.
pub(super) fn press(open: &mut Open, key: Press, n: usize) -> Outcome {
    let n = n.max(1);
    let at = open.selected.min(n - 1);
    match key {
        Press::Up => {
            open.selected = (at + n - 1) % n;
            Outcome::Moved
        }
        Press::Down => {
            open.selected = (at + 1) % n;
            Outcome::Moved
        }
        Press::Accept => Outcome::Accept(at),
        Press::Close => Outcome::Close,
    }
}

/// Put `code` in the place of the brace and what was typed after it (up to `caret`), and say
/// where the caret goes (`insert::insert_at`: after it, or the label of an `{ask:}` selected).
/// None, and the text untouched, when the brace and the word are no longer there.
pub(super) fn accept(text: &mut String, open: &Open, caret: usize, code: &str) -> Option<Inserted> {
    word_after(text, open.brace, caret)?;
    let byte = |at: usize| text.char_indices().nth(at).map_or(text.len(), |(b, _)| b);
    let (from, to) = (byte(open.brace), byte(caret));
    text.replace_range(from..to, "");
    Some(insert::insert_at(text, open.brace, code))
}

/// Where the list goes: under the caret's line, or above it when it does not fit below and there
/// is more room above; kept inside `screen` (the window above the status bar,
/// `shell::usable_rect`) with a margin. The rectangle is `size`, except that it is shorter when
/// neither side has room for the whole of it: it then takes the side with more room, and its
/// rows scroll.
pub(super) fn place(caret: Rect, size: Vec2, screen: Rect) -> Rect {
    const GAP: f32 = 4.0;
    const MARGIN: f32 = 8.0;
    let below = caret.bottom() + GAP;
    let room_below = (screen.bottom() - MARGIN - below).max(0.0);
    let room_above = (caret.top() - GAP - (screen.top() + MARGIN)).max(0.0);
    let (y, height) = if size.y <= room_below || (size.y > room_above && room_below >= room_above) {
        (below, size.y.min(room_below))
    } else {
        let height = size.y.min(room_above);
        (caret.top() - GAP - height, height)
    };
    let y = y
        .min(screen.bottom() - MARGIN - height)
        .max(screen.top() + MARGIN);
    let x = caret
        .left()
        .min(screen.right() - MARGIN - size.x)
        .max(screen.left() + MARGIN);
    Rect::from_min_size(pos2(x, y), vec2(size.x, height))
}

// ---------------------------------------------------------------- the keys

/// The keys of the list among this frame's events, taken out of them (so the text box, drawn
/// after, never sees them): ↑ and ↓ (`list.up`, `list.down`), Enter (`list.use`), Esc
/// (`dialog.cancel`) and Tab, in the order of the keymap's actions, one press each.
fn take_presses(i: &mut egui::InputState) -> Vec<Press> {
    let mut out = Vec::new();
    loop {
        let key = if crate::keymap::take_in(i, "list.up", true) {
            Press::Up
        } else if crate::keymap::take_in(i, "list.down", true) {
            Press::Down
        } else if crate::keymap::take_in(i, "list.use", true) {
            Press::Accept
        } else if crate::keymap::take_in(i, "dialog.cancel", true) {
            Press::Close
        // ast-grep-ignore: no-raw-key (Tab puts the highlighted placeholder in, as Enter does: the box's own key while its list shows, not an action)
        } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Tab) {
            Press::Accept
        } else {
            return out;
        };
        out.push(key);
        if matches!(key, Press::Accept | Press::Close) {
            return out;
        }
    }
}

// ---------------------------------------------------------------- the state between frames

fn state_key(edit_id: egui::Id) -> egui::Id {
    edit_id.with("autocomplete")
}

fn load(ctx: &egui::Context, edit_id: egui::Id) -> Option<Open> {
    ctx.data(|d| d.get_temp::<Option<Open>>(state_key(edit_id)))
        .flatten()
}

fn store(ctx: &egui::Context, edit_id: egui::Id, open: Option<Open>) {
    ctx.data_mut(|d| d.insert_temp(state_key(edit_id), open));
}

fn showing_key() -> egui::Id {
    egui::Id::unique("autocomplete-showing")
}

/// Is the list showing? Keys that would act under it rest while it is (↑ ↓ Enter are its).
pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(showing_key()))
        .unwrap_or(false)
}

fn hook_key() -> egui::Id {
    egui::Id::unique("autocomplete-hook")
}

/// Check pictures only: have the next snippet text open the list, with `filter` typed after the
/// brace (`CLIPCRAFT_OPEN_POPOVER=autocomplete` or `autocomplete:da`).
pub(super) fn request_open(ctx: &egui::Context, filter: &str) {
    ctx.data_mut(|d| d.insert_temp(hook_key(), filter.to_string()));
}

// ---------------------------------------------------------------- the box and its list

/// What [`editor`] did.
pub(super) struct Edit {
    /// The text box's response.
    pub(super) response: egui::Response,
    /// The text changed: edited, or a placeholder was put in.
    pub(super) changed: bool,
    /// A placeholder was chosen from the list.
    pub(super) inserted: bool,
}

/// The most entries the list shows before it scrolls.
const MAX_ROWS: usize = 6;
/// How wide the list is: room for a name, its example and its code on one line; an example
/// that does not fit is left out of the row.
const LIST_W: f32 = 360.0;
/// The menu frame's margin and edge, on each side.
const FRAME: f32 = 5.0;

/// The snippet's text box (`detail::content_editor`) with the list of placeholders under a typed
/// `{`. `edit_id` is the box's id; `lang` is the language it is shown as (None: plain text, the
/// only kind that offers the list).
pub(super) fn editor(
    ui: &mut egui::Ui,
    edit_id: egui::Id,
    text: &mut String,
    lang: Option<crate::code::Lang>,
    max_h: f32,
) -> Edit {
    let ctx = ui.ctx().clone();
    let plain = lang.is_none();
    let mut open = if plain { load(&ctx, edit_id) } else { None };
    let mut changed = false;
    let mut inserted = false;
    let entries = insert::all_entries();

    // A check picture asks for the list open on a `{` at the end of the text.
    if plain && let Some(filter) = ctx.data_mut(|d| d.remove_temp::<String>(hook_key())) {
        if !text.is_empty() && !text.ends_with(char::is_whitespace) {
            text.push(' ');
        }
        let brace = text.chars().count();
        text.push('{');
        text.push_str(&filter);
        let end = text.chars().count();
        insert::select_inserted(&ctx, edit_id, Inserted { from: end, to: end });
        open = Some(Open {
            brace,
            filter,
            selected: 0,
        });
        changed = true;
    }

    // The list's keys, before the box is drawn.
    let mut shown = open
        .as_ref()
        .map(|o| matching(&o.filter, &entries))
        .unwrap_or_default();
    let focused = ctx.memory(|m| m.has_focus(edit_id));
    if let Some(list) = open.as_mut()
        && focused
        && !shown.is_empty()
    {
        let presses = ctx.input_mut(take_presses);
        let mut chosen = None;
        let mut close = false;
        for p in presses {
            match press(list, p, shown.len()) {
                Outcome::Moved => {}
                Outcome::Accept(n) => chosen = shown.get(n).copied(),
                Outcome::Close => close = true,
            }
        }
        if close {
            open = None;
        } else if let Some(entry) = chosen {
            let caret = egui::TextEdit::load_state(&ctx, edit_id)
                .and_then(|s| s.cursor.char_range())
                .map(|r| r.primary.index.0);
            if let (Some(list), Some(caret)) = (open.take(), caret)
                && let Some(done) = accept(text, &list, caret, entry.code)
            {
                insert::select_inserted(&ctx, edit_id, done);
                changed = true;
                inserted = true;
            }
        }
        shown = open
            .as_ref()
            .map(|o| matching(&o.filter, &entries))
            .unwrap_or_default();
    }
    let showing = open.is_some() && !shown.is_empty();

    // A click on the list must not take the focus away from the box.
    let list_id = edit_id.with("autocomplete-list");
    let list_layer = egui::LayerId::new(egui::Order::Foreground, list_id);
    let on_list =
        showing && ctx.pointer_interact_pos().and_then(|p| ctx.layer_id_at(p)) == Some(list_layer);
    let surrender = ctx.options(|o| o.input_options.surrender_focus_on);
    if on_list {
        ctx.options_mut(|o| o.input_options.surrender_focus_on = egui::SurrenderFocusOn::Never);
    }
    let before = (plain && focused).then(|| text.clone());
    let drawn = detail::content_editor(ui, edit_id, text, lang, max_h, showing);
    if on_list {
        ctx.options_mut(|o| o.input_options.surrender_focus_on = surrender);
    }
    let response = drawn.response;
    changed |= response.changed();

    // What this frame did to the list.
    // The box has the keys by the memory's word, which a window that is not in front (a check
    // picture) shares with one that is.
    let has_keys = ctx.memory(|m| m.has_focus(edit_id));
    let caret = drawn.caret.filter(|_| has_keys);
    let edited = response.changed().then_some(before.as_deref()).flatten();
    open = update(open, edited, text, caret, plain);
    let shown = open
        .as_ref()
        .map(|o| matching(&o.filter, &entries))
        .unwrap_or_default();
    let mut visible = false;
    if let (Some(list), Some(at), Some(caret)) = (open.as_mut(), drawn.caret_rect, caret)
        && !shown.is_empty()
    {
        visible = true;
        let out = list_under(&ctx, list_id, at, &shown, list.selected);
        if let Some(n) = out.hovered {
            list.selected = n;
        }
        if let Some(id) = out.selected_row {
            // A screen reader hears the highlighted entry while the keys stay in the box.
            ctx.accesskit_node_builder(edit_id, |n| {
                n.set_active_descendant(id.accesskit_id());
                n.set_expanded(true);
            });
        }
        if let Some(entry) = out.clicked.and_then(|n| shown.get(n).copied())
            && let Some(done) = accept(text, list, caret, entry.code)
        {
            open = None;
            insert::select_inserted(&ctx, edit_id, done);
            changed = true;
            inserted = true;
        }
    }
    ctx.data_mut(|d| d.insert_temp(showing_key(), visible));
    store(&ctx, edit_id, open);
    Edit {
        response,
        changed,
        inserted,
    }
}

/// What the list drew.
struct ListOut {
    /// The entry the pointer moved onto.
    hovered: Option<usize>,
    /// The entry that was clicked.
    clicked: Option<usize>,
    /// The highlighted row, for the text box to point at.
    selected_row: Option<egui::Id>,
}

/// The list at the caret's line `caret`: a list box in a menu frame, `MAX_ROWS` rows tall at
/// most and scrolling after that, with `selected` highlighted. Above the line when there is no
/// room under it.
fn list_under(
    ctx: &egui::Context,
    id: egui::Id,
    caret: Rect,
    entries: &[Entry],
    selected: usize,
) -> ListOut {
    let pal = th::pal(ctx);
    let screen = crate::shell::usable_rect(ctx);
    let width = LIST_W.min((screen.width() - 16.0).max(200.0));
    let rows = entries.len().min(MAX_ROWS);
    let size = vec2(width, rows as f32 * SUGGESTION_ROW_H + 2.0 * FRAME);
    // Above the status bar, whichever side of the caret has the room: the rows scroll when the
    // list is cut short.
    let at = place(caret, size, screen);
    let height = (at.height() - 2.0 * FRAME).max(0.0);
    let now = insert::now();
    let selected = selected.min(entries.len().saturating_sub(1));
    let moved_key = id.with("highlighted");
    let last = ctx.data(|d| d.get_temp::<usize>(moved_key));
    let mut out = ListOut {
        hovered: None,
        clicked: None,
        selected_row: None,
    };
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(at.min)
        .constrain(true)
        .interactable(true)
        .role(egui::accesskit::Role::ListBox)
        .accessible_name(t("Placeholders"))
        .show(ctx, |ui| {
            w::menu_frame(&pal).show(ui, |ui| {
                ui.set_width(width - 2.0 * FRAME);
                ui.spacing_mut().item_spacing.y = 0.0;
                let pointer_moved = ui.input(|i| i.pointer.is_moving());
                egui::ScrollArea::vertical()
                    .id_salt("autocomplete-rows")
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (n, e) in entries.iter().enumerate() {
                            let example = e
                                .shows_value
                                .then(|| insert::example_of(e.code, now))
                                .flatten()
                                .map(|v| format!("→ {v}"));
                            let r = w::suggestion_row(
                                ui,
                                &SuggestionRow {
                                    title: e.title,
                                    example: example.as_deref(),
                                    code: e.code,
                                    what: e.what,
                                    selected: n == selected,
                                },
                            );
                            if n == selected {
                                out.selected_row = Some(r.id);
                                if last != Some(selected) {
                                    r.scroll_to_me(None);
                                }
                            }
                            if r.hovered() && pointer_moved && n != selected {
                                out.hovered = Some(n);
                            }
                            if r.clicked() {
                                out.clicked = Some(n);
                            }
                        }
                    });
            });
        });
    ctx.data_mut(|d| d.insert_temp(moved_key, selected));
    out
}

#[cfg(test)]
mod tests;
