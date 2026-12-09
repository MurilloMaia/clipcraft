//! The catalogue page of the text rules dialog (#369, docs/dev/text-rules.md): two modes in one
//! dialog.
//!
//! * **Browse**: a search box, one line of tag chips and the catalogue as a list. Nothing is
//!   chosen on open, so every rule shows; an entry must have **all** the chosen tags. The search
//!   matches the name, the description and the tag names.
//! * **Try a text**: the same field takes a text, and the list becomes "the rules that find it",
//!   with where. Nothing typed there is saved or logged: it lives in [`Catalogue`], which the
//!   dialog drops when it closes.
//!
//! The focus stays in the field while the arrow keys move the selected row (a command palette).
//! Rows and their Add buttons are not Tab stops; the chips are one. Where each of the owner's
//! open choices lives, so that one can change: the examples show only for the selected row
//! (`draw_row`, `examples`); the combining rule is `has_all`; Broad is a tag like the others
//! (`CHIP_TAGS` in the adapter lists all of them).

use super::controls::*;
use super::rules_list::{CatalogEntry, Excerpt, RuleList, TagInfo, TryRow, TrySection};
use crate::i18n::{fold, t, tf, tn};
use crate::icons::Icon;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui::{self, Key, Modifiers, RichText};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Mode {
    #[default]
    Browse,
    Try,
}

/// What the catalogue page remembers while the dialog is open. Dropped with the dialog.
#[derive(Default)]
pub(super) struct Catalogue {
    pub(super) mode: Mode,
    pub(super) search: String,
    pub(super) try_text: String,
    /// The chosen tags (their ids).
    pub(super) tags: Vec<&'static str>,
    /// The selected row, by key (an entry's id), so it survives filtering.
    pub(super) selected: Option<String>,
    /// The chip that is the Tab stop, and the one that must take the focus next frame.
    chip_tab: usize,
    pending_chip: Option<usize>,
    /// The words last time, to select the first row when they change.
    last_query: String,
    field_id: Option<egui::Id>,
    focus_field: bool,
    scroll_to_selected: bool,
    /// The rows that find the tried text, kept while the text and the rules do not change.
    tried: Option<Tried>,
}

struct Tried {
    text: String,
    verdict: String,
    rows: Vec<TryRow>,
}

impl Catalogue {
    /// Check pictures: words typed, and the first row selected.
    pub(super) fn with_search(words: &str) -> Self {
        Self {
            search: words.to_string(),
            ..Self::default()
        }
    }

    /// Check pictures: tags chosen.
    pub(super) fn with_tags(tags: &[&'static str]) -> Self {
        Self {
            tags: tags.to_vec(),
            ..Self::default()
        }
    }

    /// Check pictures: "Try a text" with this text in it.
    pub(super) fn with_try(text: &str) -> Self {
        Self {
            mode: Mode::Try,
            try_text: text.to_string(),
            ..Self::default()
        }
    }
}

pub(super) enum Action {
    None,
    Create,
    Done,
}

// ------------------------------------------------------------------ what is shown (pure)

/// The words of a query, folded (no case, no accents).
pub(super) fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(fold).collect()
}

/// Does the entry carry every chosen tag? (The combining rule: AND.)
pub(super) fn has_all(e: &CatalogEntry, chosen: &[&str]) -> bool {
    chosen.iter().all(|c| e.tags.iter().any(|t| t.id == *c))
}

/// Does every word of the query appear in the entry's name, description or a tag name?
pub(super) fn has_words(e: &CatalogEntry, words: &[String]) -> bool {
    if words.is_empty() {
        return true;
    }
    let mut hay = format!("{} {}", e.name, e.description);
    for tag in &e.tags {
        hay.push(' ');
        hay.push_str(&tag.name);
    }
    let hay = fold(&hay);
    words.iter().all(|w| hay.contains(w.as_str()))
}

/// The entries to list, by index, and how many more the words would find outside the chosen tags.
pub(super) fn visible(
    entries: &[CatalogEntry],
    words: &[String],
    chosen: &[&str],
) -> (Vec<usize>, usize) {
    let mut shown = Vec::new();
    let mut hidden = 0;
    for (i, e) in entries.iter().enumerate() {
        if !has_words(e, words) {
            continue;
        }
        if has_all(e, chosen) {
            shown.push(i);
        } else {
            hidden += 1;
        }
    }
    (shown, hidden)
}

/// The key the selection moves to from `selected`, `delta` rows away; it stops at the ends. From
/// no selection a move down selects the first row and a move up the last.
pub(super) fn step(keys: &[String], selected: Option<&str>, delta: isize) -> Option<String> {
    if keys.is_empty() {
        return None;
    }
    let at = selected.and_then(|s| keys.iter().position(|k| k == s));
    let to = match at {
        Some(i) => i.saturating_add_signed(delta).min(keys.len() - 1),
        None if delta >= 0 => 0,
        None => keys.len() - 1,
    };
    keys.get(to).cloned()
}

/// The excerpt of `text` around the match `start..end` (byte offsets): up to 24 characters of
/// context each side, and the match itself cut at 60.
pub(super) fn excerpt(text: &str, start: usize, end: usize, count: usize) -> Excerpt {
    const CONTEXT: usize = 24;
    const MATCH: usize = 60;
    let (before, found, after) = (
        text.get(..start).unwrap_or(""),
        text.get(start..end).unwrap_or(""),
        text.get(end..).unwrap_or(""),
    );
    let n = before.chars().count();
    let mut before_out: String = before.chars().skip(n.saturating_sub(CONTEXT)).collect();
    if n > CONTEXT {
        before_out.insert(0, '…');
    }
    let mut after_out: String = after.chars().take(CONTEXT).collect();
    if after.chars().count() > CONTEXT {
        after_out.push('…');
    }
    let mut found_out: String = found.chars().take(MATCH).collect();
    if found.chars().count() > MATCH {
        found_out.push('…');
    }
    Excerpt {
        before: before_out,
        found: found_out,
        after: after_out,
        more: count.saturating_sub(1),
    }
}

// ------------------------------------------------------------------ the page

/// One row as the list draws it, for either mode.
struct RowView<'a> {
    key: String,
    name: &'a str,
    /// The entry's tags as words ("Brazil · Documents · Tax ID"), Broad left out.
    tag_line: String,
    does: &'a str,
    description: Option<&'a str>,
    broad: bool,
    added: bool,
    /// Can be added from here (a catalogue entry that is not in use).
    add_key: Option<&'static str>,
    examples: Option<(&'static str, &'static str)>,
    excerpt: Option<&'a Excerpt>,
    off: bool,
    /// Try mode: the line of the group it belongs to.
    section: Option<TrySection>,
    a11y: String,
}

fn tag_line(tags: &[TagInfo]) -> String {
    tags.iter()
        .filter(|t| t.id != "broad")
        .map(|t| t.name.as_str())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn rows_of_catalogue<'a>(entries: &'a [CatalogEntry], shown: &[usize]) -> Vec<RowView<'a>> {
    shown
        .iter()
        .map(|&i| {
            let e = &entries[i];
            RowView {
                key: e.key.to_string(),
                name: &e.name,
                tag_line: tag_line(&e.tags),
                does: &e.does,
                description: Some(&e.description),
                broad: e.broad,
                added: e.added,
                add_key: (!e.added).then_some(e.key),
                examples: Some((e.example_match, e.example_miss)),
                excerpt: None,
                off: false,
                section: None,
                a11y: String::new(),
            }
        })
        .collect()
}

fn rows_of_try(rows: &[TryRow]) -> Vec<RowView<'_>> {
    rows.iter()
        .map(|r| RowView {
            key: r.key.clone(),
            name: &r.name,
            tag_line: tag_line(&r.tags),
            does: &r.does,
            description: Some(r.description.as_str()).filter(|d| !d.is_empty()),
            broad: r.broad,
            added: r.added,
            add_key: r.add_key,
            examples: r.examples,
            excerpt: r.excerpt.as_ref(),
            off: r.off,
            section: Some(r.section),
            a11y: r
                .excerpt
                .as_ref()
                .map(|x| tf("Finds “{}”", &[&x.found]))
                .unwrap_or_default(),
        })
        .collect()
}

/// Draw the catalogue page. `id` is the dialog's id (its focus bookkeeping).
pub(super) fn page(
    ui: &mut egui::Ui,
    cat: &mut Catalogue,
    list: &mut dyn RuleList,
    id: egui::Id,
) -> Action {
    let mut action = Action::None;
    th::dialog_title(ui, t("Add a rule"));
    let entries = list.catalogue();
    let chips = list.tags();

    // The mode.
    let mut mode = cat.mode;
    if w::segmented(
        ui,
        &mut mode,
        &[(Mode::Browse, "Browse"), (Mode::Try, "Try a text")],
    ) {
        cat.mode = mode;
        cat.focus_field = true;
        cat.scroll_to_selected = true;
    }

    // The keys of the field act before it is drawn, so that the field never sees an arrow.
    let browse = cat.mode == Mode::Browse;
    let query_words = words(&cat.search);
    if !browse && cat.tried.as_ref().is_none_or(|t| t.text != cat.try_text) {
        cat.tried = Some(Tried {
            text: cat.try_text.clone(),
            verdict: if cat.try_text.trim().is_empty() {
                String::new()
            } else {
                list.test(&cat.try_text)
            },
            rows: list.try_rows(&cat.try_text),
        });
    }
    let keys: Vec<String> = if browse {
        let (shown, _) = visible(&entries, &query_words, &cat.tags);
        rows_of_catalogue(&entries, &shown)
            .into_iter()
            .map(|r| r.key)
            .collect()
    } else {
        cat.tried
            .as_ref()
            .map(|t| rows_of_try(&t.rows).into_iter().map(|r| r.key).collect())
            .unwrap_or_default()
    };
    let field_had_focus = cat.field_id.is_some_and(|f| ui.memory(|m| m.has_focus(f)));
    let mut enter = false;
    if field_had_focus {
        let moves = [
            (Key::ArrowDown, 1),
            (Key::ArrowUp, -1),
            (Key::PageDown, 5),
            (Key::PageUp, -5),
        ];
        for (key, delta) in moves {
            // ast-grep-ignore: no-raw-key (the catalogue's own list arrows)
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                cat.selected = step(&keys, cat.selected.as_deref(), delta);
                cat.scroll_to_selected = true;
            }
        }
        // ast-grep-ignore: no-raw-key (Enter adds the selected rule from the search field)
        enter = ui.input(|i| i.key_pressed(Key::Enter));
    }

    // The field.
    let field = if browse {
        w::search_field_with_id(
            ui,
            &mut cat.search,
            "Search by name, description or tag",
            None,
            tok::DIALOG_W_FORM + 40.0,
            None,
        )
        .accessible_name(t("Search the catalogue"))
    } else {
        let r = text_field(
            ui,
            &mut cat.try_text,
            t("Paste or type a text"),
            tok::DIALOG_W_FORM + 40.0,
            false,
            false,
        )
        .accessible_name(t("Text to try"));
        // A pasted text of several lines is tried as one.
        if cat.try_text.contains(['\n', '\r']) {
            cat.try_text = cat.try_text.replace(['\r', '\n'], " ");
        }
        r
    };
    cat.field_id = Some(field.id);
    crate::views::focus_once(ui, id, &field);
    if cat.focus_field {
        field.request_focus();
        cat.focus_field = false;
    }

    // The words changed: the first row is selected.
    let query = if browse {
        cat.search.clone()
    } else {
        cat.try_text.clone()
    };
    if query != cat.last_query {
        cat.last_query = query.clone();
        cat.selected = None;
        cat.scroll_to_selected = true;
    }
    // The rows follow the words as typed this frame, not as they were before the field took
    // them (the arrows above use the earlier ones, since they act before the field is drawn).
    let query_words = words(&cat.search);

    if browse {
        tag_chips(ui, cat, &chips);
    } else {
        ui.spacing_mut().item_spacing.y = 6.0;
        w::status(
            ui,
            StatusKind::Info,
            t("Nothing you type here is saved or logged. It is forgotten when this window closes."),
        );
        if let Some(t) = cat.tried.as_ref().filter(|t| !t.verdict.is_empty()) {
            w::status(ui, StatusKind::Info, &t.verdict);
        }
    }

    // What to list.
    let (shown, hidden) = visible(&entries, &query_words, &cat.tags);
    let browse_rows = rows_of_catalogue(&entries, &shown);
    let tried = cat.tried.take();
    let try_rows = tried.as_ref().map(|t| rows_of_try(&t.rows));
    let rows: &[RowView] = if browse {
        &browse_rows
    } else {
        try_rows.as_deref().unwrap_or(&[])
    };
    if cat.selected.is_none() && !rows.is_empty() && !query.trim().is_empty() {
        cat.selected = rows.first().map(|r| r.key.clone());
    }
    if cat
        .selected
        .as_ref()
        .is_some_and(|s| !rows.iter().any(|r| &r.key == s))
    {
        cat.selected = None;
    }

    // Enter adds the selected row.
    let mut to_add: Option<&'static str> = None;
    if enter && field.lost_focus() {
        // The field gives up the focus on Enter; it keeps it here even with nothing to add, so
        // the next arrow key still moves the selection.
        field.request_focus();
        if let Some(r) = rows.iter().find(|r| Some(&r.key) == cat.selected.as_ref()) {
            to_add = r.add_key;
        }
    }

    count_line(ui, cat, rows.len());

    // The list.
    let height = (ui.ctx().content_rect().height() - 340.0).clamp(140.0, 340.0);
    let mut clicked: Option<String> = None;
    egui::ScrollArea::vertical()
        .max_height(height)
        .min_scrolled_height(height.min(140.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 16.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut section = None;
            for r in rows {
                if r.section != section {
                    section = r.section;
                    if let Some(s) = section {
                        w::section_heading(
                            ui,
                            match s {
                                TrySection::Yours => t("Your rules"),
                                TrySection::Catalogue => t("In the catalogue"),
                            },
                        );
                    }
                }
                let selected = cat.selected.as_deref() == Some(r.key.as_str());
                let out = draw_row(ui, r, selected, cat.scroll_to_selected);
                if out.clicked {
                    clicked = Some(r.key.clone());
                }
                if out.add {
                    to_add = r.add_key;
                }
            }
            cat.scroll_to_selected = false;
            empty_notes(
                ui,
                cat,
                &rows.len(),
                hidden,
                !chips.is_empty(),
                !query_words.is_empty(),
            );
        });
    if let Some(key) = clicked {
        cat.selected = if cat.selected.as_deref() == Some(key.as_str()) {
            None
        } else {
            Some(key)
        };
    }
    cat.tried = tried;
    if let Some(key) = to_add {
        list.add(key);
        cat.tried = None;
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let create = w::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Plus),
            "Create your own rule…",
        );
        if create.clicked() {
            action = Action::Create;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let done = w::button(ui, Kind::Primary, "Done");
            if done.clicked() || th::Hint::hint_action(done, "dialog.cancel").clicked() {
                action = Action::Done;
            }
        });
    });
    action
}

/// One line of tag chips (one Tab stop): ← → move between them, Home and End go to the ends,
/// Space and Enter turn one on or off. "Clear filters" is after the last, while any is chosen.
fn tag_chips(ui: &mut egui::Ui, cat: &mut Catalogue, chips: &[TagInfo]) {
    if chips.is_empty() {
        return;
    }
    cat.chip_tab = cat.chip_tab.min(chips.len() - 1);
    let base = ui.scope_id().with("tag-chips");
    let mut focus_next: Option<usize> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 2.0);
        for (i, chip) in chips.iter().enumerate() {
            let on = cat.tags.contains(&chip.id);
            let id = base.with(i);
            let r = w::chip_toggle(ui, id, i == cat.chip_tab, &chip.name, on);
            if cat.pending_chip == Some(i) {
                r.request_focus();
                cat.pending_chip = None;
            }
            if r.clicked() {
                toggle(cat, chip.id);
                cat.chip_tab = i;
            }
            if r.has_focus() {
                cat.chip_tab = i;
                let last = chips.len() - 1;
                ui.input_mut(|inp| {
                    let mut go = |key, to: usize| {
                        // ast-grep-ignore: no-raw-key (the tag chips' own arrows)
                        if inp.consume_key(Modifiers::NONE, key) {
                            focus_next = Some(to);
                        }
                    };
                    go(Key::ArrowRight, (i + 1).min(last));
                    go(Key::ArrowLeft, i.saturating_sub(1));
                    go(Key::Home, 0);
                    go(Key::End, last);
                });
            }
        }
    });
    if let Some(to) = focus_next {
        cat.chip_tab = to;
        cat.pending_chip = Some(to);
        ui.ctx().request_repaint();
    }
}

fn toggle(cat: &mut Catalogue, id: &'static str) {
    match cat.tags.iter().position(|t| *t == id) {
        Some(at) => {
            cat.tags.remove(at);
        }
        None => cat.tags.push(id),
    }
}

fn count_line(ui: &mut egui::Ui, cat: &mut Catalogue, n: usize) {
    let pal = th::pal(ui.ctx());
    let browse = cat.mode == Mode::Browse;
    ui.horizontal(|ui| {
        if browse && !cat.tags.is_empty() && w::text_button(ui, "Clear filters", None).clicked() {
            cat.tags.clear();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let query = if browse { &cat.search } else { &cat.try_text };
            let text = if query.trim().is_empty() && cat.tags.is_empty() && browse {
                tn(n, "{} rule", "{} rules")
            } else if query.trim().is_empty() && !browse {
                String::new()
            } else {
                tn(n, "{} found", "{} found")
            };
            let r = ui.label(
                RichText::new(text)
                    .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                    .color(pal.text_tertiary),
            );
            // Counts are announced when they change.
            ui.ctx().accesskit_node_builder(r.id, |n| {
                n.set_live(egui::accesskit::Live::Polite);
            });
        });
    });
}

/// What the list says when it is empty, and the row for matches the chosen tags hide.
fn empty_notes(
    ui: &mut egui::Ui,
    cat: &mut Catalogue,
    shown: &usize,
    hidden: usize,
    tagged: bool,
    searching: bool,
) {
    let browse = cat.mode == Mode::Browse;
    if browse {
        if *shown == 0 {
            note(ui, "Nothing in the catalogue matches.");
            if hidden == 0 {
                quiet(ui, t("Try another word, or create your own rule."));
            }
        }
        if hidden > 0 && tagged && searching {
            ui.horizontal(|ui| {
                quiet(
                    ui,
                    &tn(
                        hidden,
                        "{} more outside these tags",
                        "{} more outside these tags",
                    ),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if w::button(ui, Kind::Secondary, "Clear filters").clicked() {
                        cat.tags.clear();
                    }
                });
            });
        }
    } else if cat.try_text.trim().is_empty() {
        quiet(
            ui,
            t("Type or paste a text above to see which rules find it."),
        );
    } else if *shown == 0 {
        note(ui, "No rule matches this text.");
        quiet(ui, t("Check the text, or create your own rule."));
    }
}

fn quiet(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

struct RowOut {
    clicked: bool,
    add: bool,
}

/// A row: the chevron, the name, the tags, what it does and its description; the Add button or
/// "Added" at the right; for a broad entry the warning; for the selected one the examples.
fn draw_row(ui: &mut egui::Ui, r: &RowView, selected: bool, scroll: bool) -> RowOut {
    let pal = th::pal(ui.ctx());
    let mut out = RowOut {
        clicked: false,
        add: false,
    };
    let bg = ui.painter().add(egui::Shape::Noop);
    let full = ui.available_width();
    let button_w = 84.0;
    let inner = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 2.0);
        let left = ui.vertical(|ui| {
            ui.set_width((full - button_w - 12.0).max(120.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                crate::icons::show(
                    ui,
                    if selected {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    12.0,
                    pal.text_tertiary,
                );
                ui.label(
                    RichText::new(r.name)
                        .font(th::font_at(ui.ctx(), Step::Body, Weight::Medium))
                        .color(pal.text_primary),
                );
                if !r.tag_line.is_empty() {
                    ui.label(
                        RichText::new(&r.tag_line)
                            .font(th::font_at(ui.ctx(), Step::Caption, Weight::Regular))
                            .color(pal.text_tertiary),
                    );
                }
            });
            let mut second = r.does.to_string();
            if r.off {
                second = format!("{second} · {}", t("switched off"));
            }
            if let (Some(d), true) = (r.description, r.section.is_none() || selected) {
                second = format!("{second} · {d}");
            }
            indent(ui, |ui| quiet(ui, &second));
            if let Some(x) = r.excerpt {
                indent(ui, |ui| excerpt_line(ui, x));
            }
            if r.broad {
                indent(ui, |ui| {
                    w::status(
                        ui,
                        StatusKind::Warning,
                        t("Catches a lot of ordinary text."),
                    );
                });
            }
            if let (true, Some((yes, no))) = (selected, r.examples) {
                indent(ui, |ui| examples(ui, yes, no));
            }
            ui.add_space(6.0);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.add_space(4.0);
            if r.added {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let added = ui.label(
                        RichText::new(t("Added"))
                            .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                            .color(pal.text_secondary),
                    );
                    added.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Label,
                            true,
                            tf("{} is added", &[&r.name]),
                        )
                    });
                    crate::icons::show(ui, Icon::Check, 14.0, pal.success);
                });
            } else if r.add_key.is_some() {
                let b = w::button(ui, Kind::Secondary, "Add");
                b.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, tf("Add {}", &[&r.name]))
                });
                if b.clicked() {
                    out.add = true;
                }
            }
        });
        left.response.rect
    });
    let rect = inner.response.rect;
    let left_rect = inner.inner;
    let id = ui.scope_id().with(("rule-row", &r.key));
    let resp = ui.interact(left_rect, id, egui::Sense::CLICK);
    if resp.clicked() {
        out.clicked = true;
    }
    let hover = resp.hovered();
    if selected || hover {
        let fill = if selected {
            pal.selected
        } else {
            th::alpha(pal.hover, 160)
        };
        ui.painter().set(
            bg,
            egui::epaint::RectShape::filled(
                rect,
                egui::CornerRadius::same(th::control_radius()),
                fill,
            ),
        );
    }
    if selected {
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
        ui.painter().rect_filled(bar, 0.0, pal.accent_fill);
        if scroll {
            ui.scroll_to_rect(rect, None);
        }
        if pal.theme == th::ColorTheme::HighContrast {
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(th::control_radius()),
                egui::Stroke::new(1.0, pal.border_control),
                egui::StrokeKind::Inside,
            );
        }
    }
    let name = r.name.to_string();
    let described = [
        r.tag_line.clone(),
        r.does.to_string(),
        r.description.unwrap_or("").to_string(),
        r.a11y.clone(),
        if r.broad {
            t("Catches a lot of ordinary text.").to_string()
        } else {
            String::new()
        },
        if r.added {
            t("Added").to_string()
        } else {
            String::new()
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(". ");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListItem, true, &name));
    ui.ctx().accesskit_node_builder(resp.id, |n| {
        n.set_description(described);
        n.set_selected(selected);
    });
    ui.add_space(2.0);
    out
}

fn indent(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.add_space(18.0);
        ui.vertical(|ui| add(ui));
    });
}

/// "Finds" and "Does not find", the two values in one column.
fn examples(ui: &mut egui::Ui, yes: &str, no: &str) {
    let pal = th::pal(ui.ctx());
    let mono = th::font_at(ui.ctx(), Step::Mono, Weight::Regular);
    egui::Grid::new(ui.scope_id().with("examples"))
        .num_columns(2)
        .spacing(egui::vec2(10.0, 2.0))
        .show(ui, |ui| {
            for (label, text) in [(t("Finds"), yes), (t("Does not find"), no)] {
                ui.add(
                    egui::Label::new(
                        RichText::new(label)
                            .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                            .color(pal.text_secondary),
                    )
                    .extend(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(text)
                            .font(mono.clone())
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
                ui.end_row();
            }
        });
}

/// "Finds ...5299…": the matched part has a fill, an underline and a heavier weight.
fn excerpt_line(ui: &mut egui::Ui, x: &Excerpt) {
    let pal = th::pal(ui.ctx());
    let regular = th::font_at(ui.ctx(), Step::Mono, Weight::Regular);
    let heavy = th::font_at(ui.ctx(), Step::Mono, Weight::Medium);
    let plain = egui::TextFormat {
        font_id: regular,
        color: pal.text_secondary,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    job.append(
        &format!("{} ", t("Finds")),
        0.0,
        egui::TextFormat {
            font_id: th::font_at(ui.ctx(), Step::Label, Weight::Regular),
            color: pal.text_secondary,
            ..Default::default()
        },
    );
    job.append(&x.before, 0.0, plain.clone());
    job.append(
        &x.found,
        0.0,
        egui::TextFormat {
            font_id: heavy,
            color: pal.text_primary,
            background: pal.selected,
            underline: egui::Stroke::new(1.5, pal.accent_text),
            ..Default::default()
        },
    );
    job.append(&x.after, 0.0, plain);
    ui.add(egui::Label::new(job).wrap());
    if x.more > 0 {
        quiet(ui, &tn(x.more, "and {} more", "and {} more"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &'static str, name: &str, tags: &[(&'static str, &str)]) -> CatalogEntry {
        CatalogEntry {
            key,
            name: name.into(),
            description: format!("{name} description"),
            example_match: "",
            example_miss: "",
            added: false,
            tags: tags
                .iter()
                .map(|(id, n)| TagInfo {
                    id,
                    name: (*n).into(),
                })
                .collect(),
            does: String::new(),
            broad: false,
        }
    }

    fn sample() -> Vec<CatalogEntry> {
        vec![
            entry("cpf", "CPF", &[("brazil", "Brazil"), ("tax_id", "Tax ID")]),
            entry(
                "cnh",
                "CNH",
                &[("brazil", "Brasil"), ("documents", "Documentos")],
            ),
            entry(
                "ssn",
                "Social Security number",
                &[("united_states", "United States"), ("tax_id", "Tax ID")],
            ),
            entry(
                "email",
                "Email address",
                &[("global", "Global"), ("broad", "Broad")],
            ),
        ]
    }

    /// Choosing tags narrows the list: an entry must have all of them.
    #[test]
    fn a_chosen_tag_narrows_and_two_narrow_more() {
        let all = sample();
        let keys =
            |shown: Vec<usize>| -> Vec<&str> { shown.into_iter().map(|i| all[i].key).collect() };
        assert_eq!(
            keys(visible(&all, &[], &[]).0),
            ["cpf", "cnh", "ssn", "email"]
        );
        assert_eq!(keys(visible(&all, &[], &["tax_id"]).0), ["cpf", "ssn"]);
        assert_eq!(keys(visible(&all, &[], &["tax_id", "brazil"]).0), ["cpf"]);
        assert!(visible(&all, &[], &["brazil", "global"]).0.is_empty());
        assert_eq!(keys(visible(&all, &[], &["broad"]).0), ["email"]);
    }

    /// The search matches the name, the description and the tag names, with no case or accents,
    /// and every word has to be found.
    #[test]
    fn search_matches_names_descriptions_and_tags_and_needs_every_word() {
        let all = sample();
        let find = |q: &str, tags: &[&str]| -> Vec<&str> {
            visible(&all, &words(q), tags)
                .0
                .into_iter()
                .map(|i| all[i].key)
                .collect()
        };
        assert_eq!(find("cpf", &[]), ["cpf"]);
        assert_eq!(
            find("TAX brazil", &[]),
            ["cpf"],
            "words in the tags, in any order"
        );
        assert_eq!(find("tax", &[]), ["cpf", "ssn"]);
        assert_eq!(find("documentos", &[]), ["cnh"]);
        assert_eq!(find("DOCUMENTOS", &[]), ["cnh"]);
        assert_eq!(find("description", &[]).len(), 4, "the description too");
        assert!(find("tax nothing", &[]).is_empty());
        assert_eq!(find("e-mail", &[]).len(), 0);
        assert_eq!(find("broad", &[]), ["email"], "Broad is searchable");
    }

    /// Matches the chosen tags hide are counted, so the list can say so.
    #[test]
    fn matches_hidden_by_the_chosen_tags_are_counted() {
        let all = sample();
        let (shown, hidden) = visible(&all, &words("tax"), &["brazil"]);
        assert_eq!((shown.len(), hidden), (1, 1));
        let (shown, hidden) = visible(&all, &words("zzz"), &["brazil"]);
        assert_eq!((shown.len(), hidden), (0, 0));
    }

    #[test]
    fn the_selection_moves_a_row_or_a_page_and_stops_at_the_ends() {
        let keys: Vec<String> = (0..8).map(|i| format!("k{i}")).collect();
        assert_eq!(step(&keys, None, 1).as_deref(), Some("k0"));
        assert_eq!(step(&keys, None, -1).as_deref(), Some("k7"));
        assert_eq!(step(&keys, Some("k0"), -1).as_deref(), Some("k0"));
        assert_eq!(step(&keys, Some("k3"), 1).as_deref(), Some("k4"));
        assert_eq!(step(&keys, Some("k3"), 5).as_deref(), Some("k7"));
        assert_eq!(step(&keys, Some("k7"), 1).as_deref(), Some("k7"));
        assert_eq!(step(&keys, Some("gone"), 1).as_deref(), Some("k0"));
        assert_eq!(step(&[], Some("k1"), 1), None);
    }

    #[test]
    fn an_excerpt_marks_the_match_and_cuts_the_context() {
        let text =
            "Invoice for 529.982.247-25, call +55 11 91234-5678 and then some more words after it";
        let start = text.find("529").unwrap();
        let x = excerpt(text, start, start + 14, 3);
        assert_eq!(x.found, "529.982.247-25");
        assert_eq!(x.before, "Invoice for ");
        assert!(x.after.starts_with(", call ") && x.after.ends_with('…'));
        assert_eq!(x.more, 2);
        let far = format!("{}X{}", "a".repeat(100), "b".repeat(100));
        let x = excerpt(&far, 100, 101, 1);
        assert!(x.before.starts_with('…') && x.before.chars().count() == 25);
        assert_eq!(x.more, 0);
        // A match cut at a character, never a panic on a wrong range.
        let _ = excerpt("é", 1, 2, 1);
    }

    /// Nothing tried in the dialog stays once it is closed: the text lives in the page's state,
    /// which the dialog owns.
    #[test]
    fn the_tried_text_lives_only_in_the_dialogs_state() {
        let mut state = super::super::rules_list::State::default();
        state.open_try("a text that is nobody's");
        assert!(state.dialog_open());
        state.close_dialog();
        assert!(!state.dialog_open(), "the dialog and its text are gone");
    }
}
