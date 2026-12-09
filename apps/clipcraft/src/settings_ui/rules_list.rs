//! The list of rules and its editor: ONE component for both lists of text rules (#360 and the
//! owner's decision of 2026-12-08, which amends D4 of docs/specs/sensitive-text-rules.md):
//! Settings → Privacy & secrets → Sensitive text (`privacy.rs`) and Settings → Exclusions →
//! Don't save text like this (`exclude.rs`).
//!
//! The component draws what both lists have: rows with a name, a kind and the action in words,
//! the ⋯ menu (Edit, the action, Remove), "Add a rule…" with the catalogue and the form for a
//! rule of the person's own, the pattern checks (does not compile, matches the empty text, name
//! already used), the "matches too much" warning, and "Test a text". It reads and changes a list
//! only through [`RuleList`], so a list is a small adapter: where its rules are kept, what its
//! catalogue holds, which actions it offers. A list with one fixed action (Don't save) offers no
//! choice; a list whose rules have no switch (a pattern either is in the list or is not) draws no
//! checkbox. The matcher behind both is `clipcraft_text::rules`.
//!
//! Keyboard and screen readers: a row's checkbox is named after its rule and described by what
//! it does; the ⋯ button is "Actions for <rule>" and the menu items "Remove <rule>"; Add and
//! Added name their entry; Tab reaches everything, Enter and the arrow keys work the menu, Esc
//! closes it and the dialog, and the focus returns to the button that opened them.

use super::controls::*;
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, Kind, MenuFlags, StatusKind, checkbox};
use clipcraft_text::rules::{PatternError, check_pattern, sample};
use eframe::egui::{self, RichText};

/// One row of a list, as the component draws it. Texts are already translated.
pub(super) struct Row {
    pub name: String,
    /// "Built in", "Catalogue", "Yours", "Preset"…
    pub kind: String,
    /// What it does, in words ("not shared with AI tools"). Empty for a rule that does nothing.
    pub action: String,
    /// The description of a catalogue rule, the pattern of a pattern.
    pub detail: String,
    pub on: bool,
    /// The row can be switched (a checkbox); an unavailable one cannot.
    pub can_switch: bool,
    pub can_edit: bool,
    pub can_remove: bool,
    /// The actions the person may choose for this rule, with the current one marked.
    pub choices: Vec<Choice>,
    /// Why the rule is not in use (a pattern that does not compile), in words.
    pub problem: Option<String>,
}

pub(super) struct Choice {
    pub label: &'static str,
    pub current: bool,
}

/// One entry of the catalogue dialog.
pub(super) struct CatalogEntry {
    pub key: &'static str,
    /// The section it is listed under, already translated ("Brazil · Documents").
    pub group: String,
    pub name: String,
    pub description: String,
    pub example_match: &'static str,
    pub example_miss: &'static str,
    pub added: bool,
}

/// What the person typed into the form for a rule of their own. A new rule starts as
/// "Sensitive", the second of the three actions (the first, "Don't save", is never the quiet
/// default).
#[derive(Clone)]
pub(super) struct Draft {
    pub name: String,
    pub description: String,
    /// The pattern, or the words when `plain`.
    pub pattern: String,
    /// The index of the chosen action in [`Shape::actions`].
    pub action: usize,
    pub plain: bool,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            pattern: String::new(),
            action: 1,
            plain: false,
        }
    }
}

/// How a list differs from the other in what the component draws.
pub(super) struct Shape {
    /// Which list this is: the ids of its widgets.
    pub salt: &'static str,
    /// Rules have a switch (else a rule is in the list or is not).
    pub switchable: bool,
    /// Custom rules have a name and a description (else the pattern is the name).
    pub names: bool,
    /// The form offers "match as plain text, capitals don't matter".
    pub plain: bool,
    /// The actions a custom rule can have, in words for the form; one means fixed.
    pub actions: &'static [&'static str],
    /// A note under the form, if the list has one.
    pub form_note: Option<&'static str>,
    /// The title of the "Test a text" disclosure's answer when nothing matches, etc. are the
    /// list's own: see [`RuleList::test`].
    pub test_hint: &'static str,
    /// The word in "Add a rule…", the form's title and so on.
    pub empty: &'static str,
}

pub(super) trait RuleList {
    fn shape(&self) -> Shape;
    fn rows(&self) -> Vec<Row>;
    fn switch(&mut self, row: usize, on: bool);
    fn remove(&mut self, row: usize);
    fn choose(&mut self, row: usize, choice: usize);
    fn catalogue(&self) -> Vec<CatalogEntry>;
    fn add(&mut self, key: &str);
    /// The form for row `row`'s rule, when it can be edited.
    fn draft(&self, row: usize) -> Option<Draft>;
    /// Is another rule already called `name`?
    fn name_taken(&self, name: &str, editing: Option<usize>) -> bool;
    /// Save the form (already checked): a new rule, or row `editing` changed.
    fn save(&mut self, editing: Option<usize>, d: &Draft);
    /// What would happen to a pasted text, in a sentence (translated). Saves it nowhere.
    fn test(&self, text: &str) -> String;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Catalogue,
    Form,
}

struct Dialog {
    page: Page,
    search: String,
    editing: Option<usize>,
    draft: Draft,
    /// The button that opened it: it gets the focus back when the dialog closes.
    opener: Option<egui::Id>,
}

/// The state of one list's component: its dialog and the text being tried.
#[derive(Default)]
pub(crate) struct State {
    dialog: Option<Dialog>,
    test: String,
    /// Check pictures: the "Test a text" part starts open.
    test_open: bool,
}

impl State {
    /// Check pictures (`CLIPCRAFT_OPEN_DIALOG`): open the catalogue.
    pub(crate) fn open_catalogue(&mut self) {
        self.dialog = Some(Dialog::catalogue(None));
    }

    /// Check pictures: open the form for a new rule, filled with `pattern` (the sensitive list:
    /// with a pattern that matches too much, to show the warning).
    pub(crate) fn open_form(&mut self, name: &str, pattern: &str) {
        let mut d = Dialog::form(None, Draft::default(), None);
        d.draft.name = name.to_string();
        d.draft.pattern = pattern.to_string();
        self.dialog = Some(d);
    }

    /// Check pictures: "Test a text" open, with this text in it.
    pub(crate) fn open_test(&mut self, text: &str) {
        self.test_open = true;
        self.test = text.to_string();
    }

    /// Is the catalogue or the form open?
    #[cfg(test)]
    pub(crate) fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }
}

impl Dialog {
    fn catalogue(opener: Option<egui::Id>) -> Self {
        Self {
            page: Page::Catalogue,
            search: String::new(),
            editing: None,
            draft: Draft::default(),
            opener,
        }
    }

    fn form(editing: Option<usize>, draft: Draft, opener: Option<egui::Id>) -> Self {
        Self {
            page: Page::Form,
            search: String::new(),
            editing,
            draft,
            opener,
        }
    }
}

// ------------------------------------------------------------------ the checks of the form

/// What is wrong with a form, in words, and what is only worth a warning.
#[derive(Default, PartialEq, Debug)]
pub(super) struct Problems {
    pub name: Option<String>,
    pub pattern: Option<String>,
    /// How many of the sample texts the pattern matches, when more than half.
    pub broad: Option<(usize, usize)>,
}

impl Problems {
    pub(super) fn blocks(&self) -> bool {
        self.name.is_some() || self.pattern.is_some()
    }
}

/// The pattern a draft stands for: what was typed, or the words made into a pattern.
pub(super) fn pattern_of(d: &Draft, plain: bool) -> String {
    if plain {
        crate::rules::word_pattern(d.pattern.trim())
    } else {
        d.pattern.trim().to_string()
    }
}

/// The checks every list shares (decision S3 and §4): a name that is not empty or used, a pattern
/// that compiles and does not match the empty text, and the warning for one that matches most
/// ordinary texts.
pub(super) fn check_draft(list: &dyn RuleList, d: &Draft, editing: Option<usize>) -> Problems {
    let shape = list.shape();
    let mut p = Problems::default();
    if shape.names {
        let name = d.name.trim();
        if name.is_empty() {
            p.name = Some(t("Give the rule a name.").to_string());
        } else if list.name_taken(name, editing) {
            p.name = Some(t("Another rule has this name.").to_string());
        }
    }
    let plain = shape.plain && d.plain;
    if plain && d.pattern.trim().is_empty() {
        p.pattern = Some(t("Type the text to look for.").to_string());
        return p;
    }
    let pattern = pattern_of(d, plain);
    match check_pattern(&pattern) {
        Ok(()) => p.broad = sample::broad(&pattern),
        Err(PatternError::Empty) => p.pattern = Some(t("Type a pattern.").to_string()),
        Err(PatternError::MatchesEmpty) => {
            p.pattern = Some(
                t("This pattern matches the empty text, so it would match every text.").to_string(),
            );
        }
        Err(e @ PatternError::Invalid(_)) => p.pattern = Some(pattern_problem(&e)),
    }
    p
}

/// What is wrong with a pattern, in the person's language: a sentence of ours, with the regex
/// crate's own words (English, technical) kept after it for an invalid one.
pub(super) fn pattern_problem(e: &PatternError) -> String {
    match e {
        PatternError::Empty => t("The pattern is empty.").to_string(),
        PatternError::MatchesEmpty => {
            t("This pattern matches the empty text, so it would match every text.").to_string()
        }
        PatternError::Invalid(why) => tf("This is not a valid pattern: {}", &[&last_line(why)]),
    }
}

/// The regex crate's message is several lines with a drawing of the place; its last line says
/// what is wrong.
fn last_line(why: &str) -> String {
    let line = why.lines().last().unwrap_or(why).trim();
    line.strip_prefix("error: ").unwrap_or(line).to_string()
}

// ------------------------------------------------------------------ drawing

/// Draw the list: its rows, "Add a rule…" and "Test a text", and the dialog when it is open.
pub(super) fn show(ui: &mut egui::Ui, state: &mut State, list: &mut dyn RuleList) {
    let shape = list.shape();
    let rows = list.rows();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if rows.is_empty() {
            note(ui, shape.empty);
        }
        for (i, row) in rows.iter().enumerate() {
            draw_row(ui, state, list, &shape, i, row);
        }
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let add = w::button_icon(ui, Kind::Secondary, Some(Icon::Plus), "Add a rule…");
        if add.clicked() {
            state.dialog = Some(Dialog::catalogue(Some(add.id)));
        }
    });
    ui.add_space(4.0);
    let open = state.test_open;
    w::disclosure(
        ui,
        &format!("{}-test", shape.salt),
        "Test a text",
        open,
        |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            note(ui, shape.test_hint);
            let r = text_field(ui, &mut state.test, t("Paste a text"), 360.0, false, false);
            w::name_control(r, Some(t("Text to test")));
            if !state.test.trim().is_empty() {
                let said = list.test(&state.test);
                note_plain(ui, &said);
            }
        },
    );
    dialog(ui.ctx(), state, list, &shape);
}

/// Helper text already translated.
fn note_plain(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_primary),
        )
        .wrap(),
    );
}

fn draw_row(
    ui: &mut egui::Ui,
    state: &mut State,
    list: &mut dyn RuleList,
    shape: &Shape,
    i: usize,
    row: &Row,
) {
    let wide = ui.available_width();
    let has_menu = row.can_edit || row.can_remove || !row.choices.is_empty();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((wide - if has_menu { 44.0 } else { 0.0 }).max(120.0));
            let mut words = vec![row.kind.clone()];
            if !row.action.is_empty() {
                words.push(row.action.clone());
            }
            if !row.detail.is_empty() {
                words.push(row.detail.clone());
            }
            let help = words.join(" · ");
            if shape.switchable {
                let mut on = row.on && row.problem.is_none();
                let resp = ui
                    .add_enabled_ui(row.can_switch && row.problem.is_none(), |ui| {
                        checkbox(ui, &mut on, &row.name, Some(&help))
                    })
                    .inner;
                // A screen reader hears what it does after the name.
                let said = if row.action.is_empty() {
                    row.kind.clone()
                } else {
                    format!("{}, {}", row.kind, row.action)
                };
                resp.ctx
                    .accesskit_node_builder(resp.id, |n| n.set_description(said));
                if resp.changed() {
                    list.switch(i, on);
                }
            } else {
                static_row(ui, row, &help);
            }
            if let Some(why) = &row.problem {
                ui.horizontal(|ui| {
                    ui.add_space(26.0);
                    w::status(ui, StatusKind::Danger, why);
                });
            }
        });
        if has_menu {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                row_menu(ui, state, list, shape, i, row);
            });
        }
    });
}

/// A row with no switch: its name, and what it is and does under it.
fn static_row(ui: &mut egui::Ui, row: &Row, help: &str) {
    let pal = th::pal(ui.ctx());
    ui.add_space(6.0);
    let name = ui.add(
        egui::Label::new(
            RichText::new(&row.name)
                .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                .color(pal.text_primary),
        )
        .wrap(),
    );
    name.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &row.name));
    ui.add(
        egui::Label::new(
            RichText::new(help)
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
    ui.add_space(6.0);
}

fn row_menu(
    ui: &mut egui::Ui,
    state: &mut State,
    list: &mut dyn RuleList,
    shape: &Shape,
    i: usize,
    row: &Row,
) {
    let pal = th::pal(ui.ctx());
    let button = w::icon_button(ui, Icon::More, &tf("Actions for {}", &[&row.name]));
    // After the menu closes (an item, Esc or a click away) the button has the focus again.
    let was_open = ui.data(|d| d.get_temp::<bool>(button.id.with("menu-was-open")));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&button));
    if was_open == Some(true) && !open {
        button.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(button.id.with("menu-was-open"), open));
    egui::Popup::menu(&button)
        .frame(w::menu_frame(&pal))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            ui.set_min_width(240.0);
            if row.can_edit
                && w::menu_item(
                    ui,
                    Some(Icon::Pencil),
                    &tf("Edit {}…", &[&row.name]),
                    None,
                    MenuFlags::default(),
                )
                .clicked()
                && let Some(draft) = list.draft(i)
            {
                state.dialog = Some(Dialog::form(Some(i), draft, Some(button.id)));
            }
            if !row.choices.is_empty() {
                w::menu_header(ui, "What it does");
                for (n, c) in row.choices.iter().enumerate() {
                    let flags = MenuFlags {
                        checked: Some(c.current),
                        ..MenuFlags::default()
                    };
                    if w::menu_item(ui, None, c.label, None, flags).clicked() {
                        list.choose(i, n);
                    }
                }
            }
            if row.can_remove {
                if row.can_edit || !row.choices.is_empty() {
                    w::menu_separator(ui);
                }
                let flags = MenuFlags {
                    danger: true,
                    ..MenuFlags::default()
                };
                if w::menu_item(
                    ui,
                    Some(Icon::Trash),
                    &tf("Remove {}", &[&row.name]),
                    None,
                    flags,
                )
                .clicked()
                {
                    list.remove(i);
                }
            }
        });
    let _ = shape;
}

// ------------------------------------------------------------------ the dialog

fn dialog(ctx: &egui::Context, state: &mut State, list: &mut dyn RuleList, shape: &Shape) {
    let Some(mut dlg) = state.dialog.take() else {
        return;
    };
    let id = egui::Id::unique("text-rules-dialog");
    let mut close = false;
    let mut next: Option<Dialog> = None;
    let resp = th::dialog(ctx, id).show(ctx, |ui| {
        ui.set_width(tok::DIALOG_W_FORM + 40.0);
        ui.spacing_mut().item_spacing.y = 10.0;
        match dlg.page {
            Page::Catalogue => catalogue_page(ui, &mut dlg, list, id, &mut close, &mut next),
            Page::Form => form_page(ui, &mut dlg, list, shape, id, &mut close, &mut next),
        }
    });
    if resp.should_close() {
        close = true;
    }
    if close {
        crate::views::forget_focus(ctx, id);
        if let Some(opener) = dlg.opener {
            ctx.memory_mut(|m| m.request_focus(opener));
        }
        return;
    }
    state.dialog = Some(next.unwrap_or(dlg));
}

fn catalogue_page(
    ui: &mut egui::Ui,
    dlg: &mut Dialog,
    list: &mut dyn RuleList,
    id: egui::Id,
    close: &mut bool,
    next: &mut Option<Dialog>,
) {
    let pal = th::pal(ui.ctx());
    th::dialog_title(ui, t("Add a rule"));
    let search = w::search_field(ui, &mut dlg.search, "Search the catalogue", None, 360.0);
    crate::views::focus_once(ui, id, &search);
    let query = dlg.search.trim().to_lowercase();
    let entries: Vec<CatalogEntry> = list
        .catalogue()
        .into_iter()
        .filter(|e| {
            query.is_empty()
                || e.name.to_lowercase().contains(&query)
                || e.description.to_lowercase().contains(&query)
        })
        .collect();
    egui::ScrollArea::vertical()
        .max_height(340.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Room for the scroll bar, so it never sits on a button.
            ui.set_max_width(ui.available_width() - 16.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            if entries.is_empty() {
                note(ui, "Nothing in the catalogue matches.");
            }
            let mut group = "";
            for e in &entries {
                if e.group != group {
                    group = &e.group;
                    ui.add_space(6.0);
                    w::menu_header(ui, group);
                }
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width(360.0);
                        ui.label(
                            RichText::new(&e.name)
                                .font(th::font_at(ui.ctx(), Step::Body, Weight::Medium))
                                .color(pal.text_primary),
                        );
                        note_plain_secondary(ui, &e.description);
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            examples(ui, e);
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if e.added {
                            let r = ui.add_enabled_ui(false, |ui| {
                                w::button(ui, Kind::Secondary, "Added")
                            });
                            r.inner.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    false,
                                    tf("{} is added", &[&e.name]),
                                )
                            });
                        } else {
                            let r = w::button(ui, Kind::Secondary, "Add");
                            let r = r.on_hover_text(tf("Add {}", &[&e.name]));
                            r.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    true,
                                    tf("Add {}", &[&e.name]),
                                )
                            });
                            if r.clicked() {
                                list.add(e.key);
                            }
                        }
                    });
                });
            }
        });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let create = w::button_icon(
            ui,
            Kind::Secondary,
            Some(Icon::Plus),
            "Create your own rule…",
        );
        if create.clicked() {
            let mut n = Dialog::form(None, Draft::default(), dlg.opener);
            n.search = std::mem::take(&mut dlg.search);
            *next = Some(n);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let done = w::button(ui, Kind::Primary, "Done");
            if done.clicked() || th::Hint::hint(done, "", "esc").clicked() {
                *close = true;
            }
        });
    });
}

fn note_plain_secondary(ui: &mut egui::Ui, text: &str) {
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

/// The two made-up examples of an entry, in words and in mono: what it finds, and what it
/// does not.
fn examples(ui: &mut egui::Ui, e: &CatalogEntry) {
    let pal = th::pal(ui.ctx());
    let mono = th::font_at(ui.ctx(), Step::Mono, Weight::Regular);
    for (label, text) in [
        (t("Finds"), e.example_match),
        (t("Does not find"), e.example_miss),
    ] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
            note_plain_secondary(ui, label);
            ui.label(
                RichText::new(text)
                    .font(mono.clone())
                    .color(pal.text_primary),
            );
        });
    }
}

fn form_page(
    ui: &mut egui::Ui,
    dlg: &mut Dialog,
    list: &mut dyn RuleList,
    shape: &Shape,
    id: egui::Id,
    close: &mut bool,
    next: &mut Option<Dialog>,
) {
    let editing = dlg.editing;
    th::dialog_title(
        ui,
        if editing.is_some() {
            t("Edit the rule")
        } else {
            t("Your own rule")
        },
    );
    let problems = check_draft(list, &dlg.draft, editing);
    let d = &mut dlg.draft;
    if shape.names {
        field_label(ui, t("Name"));
        let r = text_field(
            ui,
            &mut d.name,
            t("Order IDs"),
            400.0,
            problems.name.is_some(),
            false,
        );
        w::name_control(r.clone(), Some(t("Name")));
        crate::views::focus_once(ui, id, &r);
        if let Some(p) = &problems.name {
            w::status(ui, StatusKind::Danger, p);
        }
        field_label(ui, t("Description (optional)"));
        let r = text_field(
            ui,
            &mut d.description,
            t("What it keeps out"),
            400.0,
            false,
            false,
        );
        w::name_control(r, Some(t("Description")));
    }
    field_label(
        ui,
        if shape.plain && d.plain {
            t("The text to look for")
        } else {
            t("Pattern")
        },
    );
    let mono = !(shape.plain && d.plain);
    let hint = if mono {
        t("ACME-\\d{6}")
    } else {
        t("password")
    };
    let r = text_field(
        ui,
        &mut d.pattern,
        hint,
        400.0,
        problems.pattern.is_some(),
        mono,
    );
    w::name_control(r.clone(), Some(t("Pattern")));
    if !shape.names {
        crate::views::focus_once(ui, id, &r);
    }
    if let Some(p) = &problems.pattern {
        w::status(ui, StatusKind::Danger, p);
    }
    if shape.plain {
        checkbox(
            ui,
            &mut d.plain,
            "Plain text: capital letters don't matter",
            None,
        );
    }
    if !(shape.plain && d.plain) {
        note(
            ui,
            "A regular expression. There is no look-around, and \\b is the word boundary there is: it does not work before + or (.",
        );
    }
    if shape.actions.len() > 1 {
        field_label(ui, t("What it does"));
        for (n, label) in shape.actions.iter().enumerate() {
            if w::radio(ui, d.action == n, label, None).clicked() {
                d.action = n;
            }
        }
    }
    if let Some((hits, of)) = problems.broad {
        w::status(
            ui,
            StatusKind::Warning,
            &tf(
                "This rule matches {} of {} ordinary sample texts: it would catch most of what you copy.",
                &[&hits, &of],
            ),
        );
    }
    if let Some(n) = shape.form_note {
        note(ui, n);
    }
    let confirm = if editing.is_some() {
        "Save"
    } else {
        "Add the rule"
    };
    let b = w::dialog_buttons(ui, "Cancel", confirm, Kind::Primary, None);
    if b.confirm.clicked() && !problems.blocks() {
        list.save(editing, &dlg.draft);
        *close = true;
    }
    if b.cancel.clicked() || th::Hint::hint(b.cancel, "", "esc").clicked() {
        if editing.is_none() {
            *next = Some(Dialog {
                page: Page::Catalogue,
                search: std::mem::take(&mut dlg.search),
                editing: None,
                draft: Draft::default(),
                opener: dlg.opener,
            });
        } else {
            *close = true;
        }
    }
}

fn field_label(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add_space(2.0);
    ui.label(
        RichText::new(text)
            .font(th::font_at(ui.ctx(), Step::Label, Weight::Medium))
            .color(pal.text_primary),
    );
}
