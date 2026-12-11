//! The Insert picker of a snippet's text (#403): an "Insert ▾" button under the text that opens a
//! grouped list of everything a snippet can hold between braces, each with a sentence on what it
//! does, today's value where it is a date or a time, and the code in quiet text; and a "?" that
//! opens a reference of all of them.
//!
//! The picker puts the code where the caret was (at the end when the text was never clicked), as
//! the chips it replaces did. It opens by click and by `snippets.insert` (⌘I), the arrow keys
//! move between its rows, Enter chooses and Esc closes it. The syntax and what a placeholder
//! becomes are `clipcraft-snippets`'s (`placeholders.rs`); the examples shown here are made by its
//! `expand`, with the same clock, so they cannot drift from what a paste writes.

use crate::detail;
use crate::i18n::t;
use crate::icons::Icon;
use crate::placeholders::{self, Env};
use crate::theme::{self as th, Hint, Step, Weight, tok};
use crate::tour_ui::{Anchor, TourAnchor};
use crate::widgets::{self as w, ChoiceRow, Kind, field_label, name_field};
use eframe::egui::{self, Margin, RichText, vec2};
use jiff::civil::DateTime;

// ---------------------------------------------------------------- what can be inserted

/// One placeholder the picker puts in with a single choice.
#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    /// What goes into the text.
    pub(super) code: &'static str,
    /// Its name, translated.
    pub(super) title: &'static str,
    /// One sentence on what it does, translated.
    pub(super) what: &'static str,
    /// Whether it comes to a date or a time, which the row shows as today's value.
    pub(super) shows_value: bool,
}

/// The dates and times, with their formats.
pub(super) fn when_entries() -> [Entry; 6] {
    [
        Entry {
            code: "{date}",
            title: t("Date"),
            what: t("Today's date when the snippet is pasted."),
            shows_value: true,
        },
        Entry {
            code: "{date:short}",
            title: t("Date, short"),
            what: t("Today's date with a short month name."),
            shows_value: true,
        },
        Entry {
            code: "{date:long}",
            title: t("Date, long"),
            what: t("Today's date with the month written out, in the language of the app."),
            shows_value: true,
        },
        Entry {
            code: "{date:iso}",
            title: t("Date, ISO"),
            what: t("Year, month and day in that order, the same in every language."),
            shows_value: true,
        },
        Entry {
            code: "{time}",
            title: t("Time"),
            what: t("The time when the snippet is pasted."),
            shows_value: true,
        },
        Entry {
            code: "{time:long}",
            title: t("Time with seconds"),
            what: t("The time when the snippet is pasted, down to the second."),
            shows_value: true,
        },
    ]
}

/// What comes from the computer when the snippet is pasted.
pub(super) fn computer_entries() -> [Entry; 2] {
    [
        Entry {
            code: "{clipboard}",
            title: t("Clipboard"),
            what: t("What is on the clipboard when the snippet is pasted"),
            shows_value: false,
        },
        Entry {
            code: "{selection}",
            title: t("Selected text"),
            what: t(
                "The text selected in the app you were in, read when the snippet is pasted. Empty when nothing is selected.",
            ),
            shows_value: false,
        },
    ]
}

/// Where the cursor goes back to after pasting.
pub(super) fn cursor_entry() -> Entry {
    Entry {
        code: "{cursor}",
        title: t("Put the cursor here"),
        what: t(
            "After pasting, the cursor goes back to this point. Needs permission to paste for you; a few apps ignore it.",
        ),
        shows_value: false,
    }
}

/// The label an `{ask:…}` gets when none was typed, and what is selected after it is inserted.
const ASK_DEFAULT: &str = "Name";

/// The `{ask:Label}` for what was typed: braces and line breaks cannot be in a label (the first
/// `}` ends the placeholder), and an empty one is "Name".
pub(super) fn ask_code(label: &str) -> String {
    let clean: String = label
        .chars()
        .filter(|c| !matches!(c, '{' | '}' | '\n' | '\r'))
        .collect();
    let clean = clean.trim();
    format!(
        "{{ask:{}}}",
        if clean.is_empty() { ASK_DEFAULT } else { clean }
    )
}

/// A unit of the offset: days, weeks, months and years move a date; hours and minutes a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Unit {
    Day,
    Week,
    Month,
    Year,
    Hour,
    Minute,
}

impl Unit {
    #[cfg(test)]
    pub(super) const ALL: [Unit; 6] = [
        Unit::Day,
        Unit::Week,
        Unit::Month,
        Unit::Year,
        Unit::Hour,
        Unit::Minute,
    ];

    /// The letter after the number: `{date+7d}`, `{time-30m}`.
    fn letter(self) -> char {
        match self {
            Unit::Day => 'd',
            Unit::Week => 'w',
            Unit::Month | Unit::Minute => 'm',
            Unit::Year => 'y',
            Unit::Hour => 'h',
        }
    }

    /// Does it move a time (`{time…}`) rather than a date?
    pub(super) fn is_time(self) -> bool {
        matches!(self, Unit::Hour | Unit::Minute)
    }
}

/// How the moved date or time is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Written {
    /// `{date+7d}`: 2026-12-18, or 14:05 for a time.
    Standard,
    /// `{date+7d:short}`. A time has no short form of its own: it is the standard one.
    Short,
    /// `{date+7d:long}`: 18 December 2026, or 14:05:09 for a time.
    Long,
}

/// The most the placeholder reads: five digits.
const MAX_AMOUNT: u32 = 99_999;

/// What the offset builder was asked for.
#[derive(Clone, Copy, Debug)]
pub(super) struct Offset {
    /// Forward from now (`+`), or back (`-`).
    pub(super) ahead: bool,
    pub(super) amount: u32,
    pub(super) unit: Unit,
    pub(super) written: Written,
}

/// The placeholder for an offset, as the parser reads it: `{date+7d}`, `{date-1m:long}`,
/// `{time+2h}`. None when the amount is out of what it reads (1 to 99999).
pub(super) fn offset_code(o: &Offset) -> Option<String> {
    if !(1..=MAX_AMOUNT).contains(&o.amount) {
        return None;
    }
    let what = if o.unit.is_time() { "time" } else { "date" };
    let sign = if o.ahead { '+' } else { '-' };
    let format = match (o.unit.is_time(), o.written) {
        (_, Written::Standard) | (true, Written::Short) => "",
        (false, Written::Short) => ":short",
        (_, Written::Long) => ":long",
    };
    Some(format!(
        "{{{what}{sign}{}{}{format}}}",
        o.amount,
        o.unit.letter()
    ))
}

/// The number typed for an offset: digits only, 1 to 99999.
pub(super) fn parse_amount(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() || text.len() > 5 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok().filter(|n| *n >= 1)
}

/// What `code` comes to at `now`, for the examples: None for what comes to nothing to show (the
/// cursor, the clipboard) or when the clock can't be told. It is `placeholders::expand`, the work
/// a paste does.
pub(super) fn example_of(code: &str, now: Option<DateTime>) -> Option<String> {
    let env = Env {
        clipboard: None,
        selection: None,
        now,
        answers: &[],
    };
    let text = placeholders::expand(code, &env).text;
    (text != code && !text.is_empty()).then_some(text)
}

/// The local clock: the pinned one in a `--screenshot` run.
fn now() -> Option<DateTime> {
    crate::store::local_datetime(crate::store::now_secs())
}

/// Where the caret goes after an insertion: from `from` to `to` (characters); the same for a
/// plain caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Inserted {
    pub(super) from: usize,
    pub(super) to: usize,
}

/// Put `code` into `text` at character `at` (the end when `at` is past it, as for a text that was
/// never clicked). The caret goes after it, except for `{ask:Label}`: the label is selected,
/// ready to be typed over.
pub(super) fn insert_at(text: &mut String, at: usize, code: &str) -> Inserted {
    let at = at.min(text.chars().count());
    let byte = text.char_indices().nth(at).map_or(text.len(), |(b, _)| b);
    text.insert_str(byte, code);
    let end = at + code.chars().count();
    if code.starts_with("{ask:") && code.ends_with('}') {
        Inserted {
            from: at + "{ask:".len(),
            to: end - 1,
        }
    } else {
        Inserted { from: end, to: end }
    }
}

// ---------------------------------------------------------------- the reference

/// One line of the "?" reference.
pub(super) struct RefRow {
    pub(super) code: String,
    pub(super) what: String,
    /// Today's value, for a date or a time.
    pub(super) example: Option<String>,
}

/// Everything the text can hold between braces, in the order of the picker, then the forms the
/// picker builds (an offset), the literal brace and the rule for the rest.
pub(super) fn reference_rows(now: Option<DateTime>) -> Vec<RefRow> {
    let row = |e: Entry| RefRow {
        code: e.code.to_string(),
        what: e.what.to_string(),
        example: e.shows_value.then(|| example_of(e.code, now)).flatten(),
    };
    let mut rows: Vec<RefRow> = when_entries().into_iter().map(row).collect();
    rows.push(RefRow {
        code: "{date+7d}  {time-30m}".into(),
        what: t("Moves a date or a time: d days, w weeks, m months or y years for a date; h hours or m minutes for a time. A format can follow: {date+1w:long}.").into(),
        example: None,
    });
    rows.extend(computer_entries().into_iter().map(row));
    rows.push(RefRow {
        code: "{ask:Name}".into(),
        what: t("Asks for a value before pasting. A label used twice is asked once.").into(),
        example: None,
    });
    rows.push(row(cursor_entry()));
    rows.push(RefRow {
        code: "{{".into(),
        what: t("One plain {. Put it in front of a placeholder, as in {{date}, to paste that text as written.").into(),
        example: None,
    });
    rows
}

// ---------------------------------------------------------------- the pop-overs

/// Which pop-over a check picture opens (`CLIPCRAFT_OPEN_POPOVER=insert|insert-help`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hook {
    Picker,
    Help,
}

fn hook_key() -> egui::Id {
    egui::Id::unique("insert-hook")
}

/// Check pictures only: have the next Insert bar open `which`.
pub(super) fn request_open(ctx: &egui::Context, which: Hook) {
    ctx.data_mut(|d| d.insert_temp(hook_key(), which));
}

fn picker_id() -> egui::Id {
    egui::Id::unique("insert-picker")
}

fn help_id() -> egui::Id {
    egui::Id::unique("insert-help")
}

/// Is the picker or its reference open? The list keys rest while one is (the arrows are theirs).
pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    egui::Popup::is_id_open(ctx, picker_id()) || egui::Popup::is_id_open(ctx, help_id())
}

/// What the person typed in the picker's forms, kept while it is open and after.
#[derive(Clone, Debug)]
struct Form {
    ahead: bool,
    amount: String,
    unit: Unit,
    written: Written,
    label: String,
}

impl Default for Form {
    fn default() -> Self {
        Form {
            ahead: true,
            amount: "7".into(),
            unit: Unit::Day,
            written: Written::Standard,
            label: String::new(),
        }
    }
}

impl Form {
    /// The offset these fields describe, None while the number is not one.
    fn offset(&self) -> Option<Offset> {
        Some(Offset {
            ahead: self.ahead,
            amount: parse_amount(&self.amount)?,
            unit: self.unit,
            written: self.written,
        })
    }
}

fn form_key() -> egui::Id {
    egui::Id::unique("insert-form")
}

/// The Insert button and the "?" beside it, under a snippet's text, with their pop-overs. Returns
/// the code the person chose this frame, for the caller to put at the caret (`insert_at`).
/// `edit_id` is the text box: the shortcut is read while it, or nothing, has the focus.
pub(super) fn insert_bar(ui: &mut egui::Ui, edit_id: egui::Id) -> Option<String> {
    let ctx = ui.ctx().clone();
    let (picker, help) = (picker_id(), help_id());
    if let Some(which) = ctx.data(|d| d.get_temp::<Hook>(hook_key())) {
        ctx.data_mut(|d| d.remove::<Hook>(hook_key()));
        let id = if which == Hook::Picker { picker } else { help };
        egui::Popup::open_id(&ctx, id);
    }
    // The shortcut, unless another text field (the title, the description) has the keys.
    let typing = ctx.text_edit_focused();
    let elsewhere = typing && !ctx.memory(|m| m.has_focus(edit_id));
    if !elsewhere && ctx.input_mut(|i| crate::keymap::take_in(i, "snippets.insert", typing)) {
        egui::Popup::close_id(&ctx, help);
        egui::Popup::toggle_id(&ctx, picker);
    }
    let mut chosen = None;
    let (button, question) = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let open = egui::Popup::is_id_open(&ctx, picker);
            let button = w::button_menu(ui, Kind::Secondary, "Insert", open)
                .hint_action("snippets.insert")
                .tour_anchor(Anchor::SnippetInsert);
            let on = egui::Popup::is_id_open(&ctx, help);
            let question = w::icon_button_with(ui, Icon::Help, "About placeholders", on, false);
            (button, question)
        })
        .inner;
    let pal = th::pal(&ctx);
    let screen = ctx.content_rect();
    let width = tok::POPOVER_W_WIDE.min((screen.width() - 16.0).max(260.0));
    // The picker.
    let seen_key = picker.with("seen");
    let was_seen = ctx.data(|d| d.get_temp::<bool>(seen_key)).unwrap_or(false);
    let esc = ctx.input(|i| crate::keymap::pressed_in(i, "dialog.cancel"));
    let shown = beside(&ctx, &button, button.rect, picker)
        .width(width)
        .frame(w::menu_frame(&pal))
        .show(|ui| {
            ui.set_width(width - 10.0);
            let fresh = !was_seen && !ui.is_sizing_pass();
            if !ui.is_sizing_pass() {
                ui.ctx().data_mut(|d| d.insert_temp(seen_key, true));
            }
            egui::ScrollArea::vertical()
                .max_height(tallest(&screen) - 10.0)
                .min_scrolled_height(tallest(&screen) - 10.0)
                .auto_shrink([false, true])
                .show(ui, |ui| picker_contents(ui, fresh))
        });
    match shown {
        Some(r) => {
            remember_height(&ctx, picker, r.inner.content_size.y + 10.0);
            if let Some(code) = r.inner.inner {
                chosen = Some(code);
                egui::Popup::close_id(&ctx, picker);
            } else if esc {
                // Esc closes it (egui does) and gives the keys back to the text, to go on typing.
                ctx.memory_mut(|m| m.request_focus(edit_id));
            }
        }
        None => {
            ctx.data_mut(|d| d.insert_temp(seen_key, false));
        }
    }

    // The reference.
    if let Some(r) = beside(&ctx, &question, button.rect, help)
        .width(width)
        .frame(w::popover_frame(&pal))
        .show(|ui| {
            ui.set_width(w::popover_inner_width(width));
            egui::ScrollArea::vertical()
                .max_height(tallest(&screen) - 34.0)
                .min_scrolled_height(tallest(&screen) - 34.0)
                .auto_shrink([false, true])
                .show(ui, reference_contents)
        })
    {
        remember_height(&ctx, help, r.inner.content_size.y + 34.0);
    }
    chosen
}

/// The most a pop-over is tall: the window less a margin, and at least enough to read.
fn tallest(screen: &egui::Rect) -> f32 {
    (screen.height() - 24.0).clamp(180.0, 720.0)
}

/// A pop-over under construction, opened by `trigger`, that sits beside `near` (the Insert button:
/// the panel is on the right of the window, with the list to its left, so the text stays in
/// view): its top is the button's, moved up as far as it needs to stay inside the window, by the
/// height it had last time. Tall as it is, it then shows most of its rows at once; a short
/// window scrolls it.
fn beside<'a>(
    ctx: &egui::Context,
    trigger: &egui::Response,
    near: egui::Rect,
    id: egui::Id,
) -> egui::Popup<'a> {
    let screen = ctx.content_rect();
    let height = ctx
        .data(|d| d.get_temp::<f32>(id.with("height")))
        .unwrap_or(f32::MAX)
        .min(tallest(&screen));
    let top = near
        .top()
        .min(screen.bottom() - 12.0 - height)
        .max(screen.top() + 12.0);
    let anchor = egui::Rect::from_min_size(egui::pos2(near.left(), top), vec2(near.width(), 1.0));
    egui::Popup::from_toggle_button_response(trigger)
        .id(id)
        .anchor(anchor)
        .align(egui::RectAlign::LEFT_START)
        .gap(8.0)
}

/// The height a pop-over would have with all of its content in view, for `beside` to place it by
/// next frame.
fn remember_height(ctx: &egui::Context, id: egui::Id, natural: f32) {
    ctx.data_mut(|d| d.insert_temp(id.with("height"), natural));
}

/// What the picker holds. Returns the code chosen.
fn picker_contents(ui: &mut egui::Ui, fresh: bool) -> Option<String> {
    let ctx = ui.ctx().clone();
    let now = now();
    let mut chosen = None;
    let mut first = fresh;
    ui.spacing_mut().item_spacing.y = 0.0;
    let pick = |ui: &mut egui::Ui, e: Entry, first: &mut bool| {
        let value = e
            .shows_value
            .then(|| example_of(e.code, now))
            .flatten()
            .map(|v| format!("→ {v}"));
        let r = w::choice_row(
            ui,
            &ChoiceRow {
                title: e.title,
                code: e.code,
                example: value.as_deref(),
                what: e.what,
            },
        );
        if std::mem::take(first) {
            r.request_focus();
        }
        if r.gained_focus() {
            r.scroll_to_me(None);
        }
        r.clicked().then(|| e.code.to_string())
    };

    w::menu_header(ui, "Date and time");
    for e in when_entries() {
        chosen = chosen.or(pick(ui, e, &mut first));
    }
    let mut form: Form = ctx.data(|d| d.get_temp(form_key())).unwrap_or_default();
    chosen = chosen.or(offset_form(ui, &mut form, now));
    w::menu_separator(ui);
    w::menu_header(ui, "From your computer");
    for e in computer_entries() {
        chosen = chosen.or(pick(ui, e, &mut first));
    }
    w::menu_separator(ui);
    w::menu_header(ui, "Ask when pasting");
    chosen = chosen.or(ask_form(ui, &mut form));
    w::menu_separator(ui);
    w::menu_header(ui, "Cursor");
    chosen = chosen.or(pick(ui, cursor_entry(), &mut first));
    ctx.data_mut(|d| d.insert_temp(form_key(), form));
    chosen
}

/// "Move the date or time": a number, a direction, a unit and how it is written; shows the
/// placeholder it builds and what it comes to. Returns it when Insert (or Enter) is pressed.
fn offset_form(ui: &mut egui::Ui, form: &mut Form, now: Option<DateTime>) -> Option<String> {
    let mut chosen = None;
    // A time has no short form: it is written as the standard one.
    if form.unit.is_time() && form.written == Written::Short {
        form.written = Written::Standard;
    }
    egui::Frame::new()
        .inner_margin(Margin::symmetric(8, 8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, detail::FIELD_GAP * 2.0);
            field_label(ui, t("Move the date or time"));
            detail::note(ui, t("Counted from when the snippet is pasted."));
            let amount_id = egui::Id::unique("insert-amount");
            ui.horizontal(|ui| {
                let r = ui.add(th::field(
                    egui::TextEdit::singleline(&mut form.amount)
                        .id(amount_id)
                        .desired_width(64.0)
                        .hint_text("7"),
                ));
                name_field(&r, t("Amount"));
                if r.changed() {
                    form.amount.retain(|c| c.is_ascii_digit());
                    form.amount.truncate(5);
                }
                // ast-grep-ignore: no-raw-key (Enter in a text field inserts what the form shows)
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter && let Some(code) = form.offset().and_then(|o| offset_code(&o)) {
                    chosen = Some(code);
                }
                w::segmented(ui, &mut form.ahead, &[(true, "Later"), (false, "Earlier")]);
            });
            ui.horizontal_wrapped(|ui| {
                w::segmented(
                    ui,
                    &mut form.unit,
                    &[
                        (Unit::Day, "days"),
                        (Unit::Week, "weeks"),
                        (Unit::Month, "months"),
                        (Unit::Year, "years"),
                    ],
                );
                w::segmented(
                    ui,
                    &mut form.unit,
                    &[(Unit::Hour, "hours"), (Unit::Minute, "minutes")],
                );
            });
            // The ways to write it, each shown as it comes out today.
            let (standard, short, long) = if form.unit.is_time() {
                ("{time}", "", "{time:long}")
            } else {
                ("{date}", "{date:short}", "{date:long}")
            };
            let label = |code: &str, fallback: &str| {
                example_of(code, now).unwrap_or_else(|| t(fallback).to_string())
            };
            let mut options = vec![(Written::Standard, label(standard, "Standard"))];
            if !form.unit.is_time() {
                options.push((Written::Short, label(short, "Short")));
            }
            options.push((Written::Long, label(long, "Long")));
            let options: Vec<(Written, &str)> =
                options.iter().map(|(v, s)| (*v, s.as_str())).collect();
            ui.horizontal_wrapped(|ui| {
                w::segmented(ui, &mut form.written, &options);
            });
            let code = form.offset().and_then(|o| offset_code(&o));
            ui.horizontal(|ui| {
                match &code {
                    Some(c) => {
                        let pal = th::pal(ui.ctx());
                        ui.label(
                            RichText::new(c)
                                .font(th::font_at(ui.ctx(), Step::Mono, Weight::Regular))
                                .color(pal.text_primary),
                        );
                        if let Some(v) = example_of(c, now) {
                            ui.label(
                                RichText::new(format!("→ {v}"))
                                    .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                                    .color(pal.text_secondary),
                            );
                        }
                    }
                    None => detail::note(ui, t("Type a number from 1 to 99999.")),
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ok = ui
                        .add_enabled_ui(code.is_some(), |ui| {
                            w::button(ui, Kind::Secondary, "Insert")
                        })
                        .inner;
                    if ok.clicked() {
                        chosen = code.clone();
                    }
                });
            });
        });
    chosen
}

/// "Ask when pasting": the label of the field, then Insert.
fn ask_form(ui: &mut egui::Ui, form: &mut Form) -> Option<String> {
    let mut chosen = None;
    egui::Frame::new()
        .inner_margin(Margin::symmetric(8, 8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, detail::FIELD_GAP * 2.0);
            detail::note(
                ui,
                t("Asks for a value before pasting. A label used twice is asked once."),
            );
            field_label(ui, t("Label of the field"));
            ui.horizontal(|ui| {
                let room = (ui.available_width() - 80.0 - 8.0).max(80.0);
                let r = ui.add(th::field(
                    egui::TextEdit::singleline(&mut form.label)
                        .id(egui::Id::unique("insert-ask-label"))
                        .desired_width(room)
                        .hint_text(t("Name")),
                ));
                name_field(&r, t("Label of the field"));
                // ast-grep-ignore: no-raw-key (Enter in a text field inserts what the form shows)
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let ok = w::button(ui, Kind::Secondary, "Insert");
                if ok.clicked() || enter {
                    chosen = Some(ask_code(&form.label));
                }
            });
        });
    chosen
}

/// The "?" reference: every placeholder with a line on what it does, then the rule for the rest.
fn reference_contents(ui: &mut egui::Ui) {
    let pal = th::pal(ui.ctx());
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.label(
        RichText::new(t("Placeholders"))
            .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    );
    detail::note(
        ui,
        t(
            "Write one between braces in the text of a snippet, or choose it with Insert. It is filled in each time the snippet is pasted.",
        ),
    );
    let now = now();
    for row in reference_rows(now) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new(&row.code)
                        .font(th::font_at(ui.ctx(), Step::Mono, Weight::Regular))
                        .color(pal.text_primary),
                );
                if let Some(v) = &row.example {
                    ui.label(
                        RichText::new(format!("→ {v}"))
                            .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                            .color(pal.text_secondary),
                    );
                }
            });
            detail::note(ui, &row.what);
        });
    }
    ui.separator();
    detail::note(
        ui,
        t("Anything else between braces, like {name} or ${HOME}, is pasted as it is written."),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: u64) -> Option<DateTime> {
        crate::store::local_datetime(secs)
    }

    fn offset(ahead: bool, amount: u32, unit: Unit, written: Written) -> Option<String> {
        offset_code(&Offset {
            ahead,
            amount,
            unit,
            written,
        })
    }

    /// The code the offset builder writes: the sign, the number, the unit's letter, the format
    /// only when it is not the standard one, `date` for days to years and `time` for hours and
    /// minutes.
    #[test]
    fn the_offset_builder_writes_the_code() {
        assert_eq!(
            offset(true, 7, Unit::Day, Written::Standard).as_deref(),
            Some("{date+7d}")
        );
        assert_eq!(
            offset(false, 1, Unit::Month, Written::Long).as_deref(),
            Some("{date-1m:long}")
        );
        assert_eq!(
            offset(true, 2, Unit::Week, Written::Short).as_deref(),
            Some("{date+2w:short}")
        );
        assert_eq!(
            offset(true, 1, Unit::Year, Written::Standard).as_deref(),
            Some("{date+1y}")
        );
        assert_eq!(
            offset(true, 2, Unit::Hour, Written::Standard).as_deref(),
            Some("{time+2h}")
        );
        assert_eq!(
            offset(false, 30, Unit::Minute, Written::Long).as_deref(),
            Some("{time-30m:long}")
        );
        // A time has no short form of its own: it is written as the standard one.
        assert_eq!(
            offset(true, 5, Unit::Minute, Written::Short).as_deref(),
            Some("{time+5m}")
        );
        // What the placeholder reads: 1 to 99999.
        assert_eq!(offset(true, 0, Unit::Day, Written::Standard), None);
        assert_eq!(offset(true, 100_000, Unit::Day, Written::Standard), None);
        assert!(offset(true, 99_999, Unit::Day, Written::Standard).is_some());
    }

    /// The number typed for the offset.
    #[test]
    fn the_amount_is_digits_from_one_to_99999() {
        assert_eq!(parse_amount("7"), Some(7));
        assert_eq!(parse_amount(" 30 "), Some(30));
        assert_eq!(parse_amount("99999"), Some(99_999));
        for bad in ["", "0", "-1", "+3", "1.5", "7d", "123456", "٣"] {
            assert_eq!(parse_amount(bad), None, "{bad:?}");
        }
    }

    /// Every placeholder form the parser knows can be made from the picker, and each means what
    /// it says: the codes of its rows, an offset in every unit and format, an `{ask:}` and the
    /// cursor all expand to something other than themselves, while a made-up one does not.
    #[test]
    fn everything_the_picker_makes_is_a_placeholder() {
        let now = at(1_795_552_620);
        assert!(now.is_some());
        let env = Env {
            clipboard: Some("CLIP"),
            selection: Some("SEL"),
            now,
            answers: &[("Name".to_string(), "ANSWER".to_string())],
        };
        let known = |code: &str| placeholders::expand(code, &env).text != code;
        let mut codes: Vec<String> = Vec::new();
        codes.extend(when_entries().iter().map(|e| e.code.to_string()));
        codes.extend(computer_entries().iter().map(|e| e.code.to_string()));
        codes.push(cursor_entry().code.to_string());
        codes.push(ask_code("Name"));
        codes.push(ask_code(""));
        for ahead in [true, false] {
            for unit in Unit::ALL {
                for written in [Written::Standard, Written::Short, Written::Long] {
                    codes.extend(offset(ahead, 3, unit, written));
                }
            }
        }
        assert!(codes.len() > 30);
        for code in &codes {
            assert!(known(code), "{code} is not a placeholder");
        }
        assert!(
            !known("{name}"),
            "the check tells a placeholder from other braces"
        );
        assert!(!known("{date+7x}"));
        // The placeholders of the parser that the picker has a row for: every format of a date and
        // of a time (the standard ones, `short` and `iso` of a time are the same as `long` and
        // the default, so they are no rows of their own).
        for code in [
            "{date}",
            "{date:short}",
            "{date:long}",
            "{date:iso}",
            "{time}",
            "{time:long}",
        ] {
            assert!(codes.iter().any(|c| c == code), "{code} has no row");
        }
    }

    /// An example is made by the same expansion as a paste, so it is today's value in the
    /// language and form a paste gives; what is no date or time has none.
    #[test]
    fn examples_are_what_a_paste_writes() {
        let now = at(1_795_552_620);
        let date = example_of("{date}", now).expect("a date");
        assert_eq!(date.len(), 10, "{date}");
        assert_eq!(example_of("{date:iso}", now), Some(date.clone()));
        let long = example_of("{date:long}", now).expect("a long date");
        assert!(long.len() > date.len());
        let next_week = example_of("{date+7d}", now).expect("a date a week on");
        assert_ne!(next_week, date);
        assert_eq!(example_of("{time}", now).map(|t| t.len()), Some(5));
        assert_eq!(example_of("{time:long}", now).map(|t| t.len()), Some(8));
        assert_eq!(example_of("{clipboard}", now), None);
        assert_eq!(example_of("{cursor}", now), None);
        assert_eq!(
            example_of("{date}", None),
            None,
            "without a clock, no example"
        );
    }

    /// The label of an `{ask:}` is what was typed, without what would end or break the
    /// placeholder; nothing typed asks for "Name".
    #[test]
    fn the_ask_label_is_cleaned() {
        assert_eq!(ask_code("City"), "{ask:City}");
        assert_eq!(ask_code("  Due date "), "{ask:Due date}");
        assert_eq!(ask_code("a}b{c\nd"), "{ask:abcd}");
        assert_eq!(ask_code(""), "{ask:Name}");
        assert_eq!(ask_code(" {} "), "{ask:Name}");
        // Read back, the label is the one typed.
        assert_eq!(placeholders::asks(&ask_code("Due date")), vec!["Due date"]);
    }

    /// #48: a choice goes in at the caret, counting characters, not bytes; at the end when the
    /// text was never clicked.
    #[test]
    fn a_placeholder_goes_in_at_the_caret() {
        let mut s = String::from("Olá, até logo");
        let done = insert_at(&mut s, 4, " {date}");
        assert_eq!(s, "Olá, {date} até logo");
        assert_eq!(done, Inserted { from: 11, to: 11 });
        let mut s = String::from("Hi");
        let done = insert_at(&mut s, usize::MAX, "{time}");
        assert_eq!(s, "Hi{time}");
        assert_eq!(done, Inserted { from: 8, to: 8 });
        let mut s = String::new();
        assert_eq!(insert_at(&mut s, 0, "{clipboard}").to, 11);
        assert_eq!(s, "{clipboard}");
        // In the middle of a multi-byte character's neighbours: never splits one.
        let mut s = String::from("日本語");
        insert_at(&mut s, 1, "{cursor}");
        assert_eq!(s, "日{cursor}本語");
    }

    /// `{ask:Label}` leaves the label selected, ready to be typed over, wherever it goes in.
    #[test]
    fn an_ask_selects_its_label() {
        let mut s = String::from("Hello  and bye");
        let done = insert_at(&mut s, 6, &ask_code("City"));
        assert_eq!(s, "Hello {ask:City} and bye");
        let chars: Vec<char> = s.chars().collect();
        assert_eq!(chars[done.from..done.to].iter().collect::<String>(), "City");
        // At the end, for a text that was never clicked.
        let mut s = String::from("é");
        let done = insert_at(&mut s, usize::MAX, &ask_code(""));
        assert_eq!(s, "é{ask:Name}");
        let chars: Vec<char> = s.chars().collect();
        assert_eq!(chars[done.from..done.to].iter().collect::<String>(), "Name");
    }

    /// The "?" lists every row of the picker, and the forms and rules the picker does not have a
    /// row for: the offset, `{ask:}`, the literal brace.
    #[test]
    fn the_reference_lists_everything() {
        let rows = reference_rows(at(1_795_552_620));
        let codes: Vec<&str> = rows.iter().map(|r| r.code.as_str()).collect();
        let mut picker: Vec<&str> = when_entries().iter().map(|e| e.code).collect();
        picker.extend(computer_entries().iter().map(|e| e.code));
        picker.push(cursor_entry().code);
        for code in picker {
            assert!(codes.contains(&code), "{code} is not in the reference");
        }
        assert!(codes.iter().any(|c| c.starts_with("{date+")));
        assert!(codes.iter().any(|c| c.contains("{time-")));
        assert!(codes.iter().any(|c| c.starts_with("{ask:")));
        assert!(codes.contains(&"{{"));
        for r in &rows {
            assert!(!r.what.is_empty(), "{} has no sentence", r.code);
        }
    }
}
