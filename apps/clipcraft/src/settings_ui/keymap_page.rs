//! Settings → Shortcuts: the shortcuts that can be changed (#366, docs/specs/shortcuts.md §5).
//!
//! One row per action: its keys as chips (up to three), a clash shown before anything is saved
//! with the ways out (swap, take it, other keys, cancel), "Restore default" per shortcut and
//! for all, and one Undo. The decisions are `clipcraft-keymap`'s (`Keymap::check`, `set`,
//! `swap`, `take`, `restore`); this module hears the keys, asks, and writes the answer back
//! into `Settings` (the six shortcuts that work from any app stay in their old fields).
//!
//! Every shortcut that can be changed is on this page; the keys that are fixed for a reason (Esc,
//! the text fields' own, the chooser's letters) are listed below it with the rest.

use super::controls::*;
use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::shortcuts::RecKey;
use crate::store::Settings;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, Kind, StatusKind};
use clipcraft_keymap::{
    Change, Chord, Dynamic, Keymap, OtherKind, Part, Remap, Report, Scope, Which, Why,
};
use eframe::egui::{self, RichText};

/// What the person chose when a chord clashes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Swap,
    Take,
}

/// A chord that was heard and needs an answer before it is saved.
#[derive(Clone, Debug)]
pub(crate) struct Pending {
    pub id: &'static str,
    pub index: Option<usize>,
    pub chord: Chord,
    pub report: Report,
    pub choice: Option<Choice>,
    /// Can the keys be swapped with the one action that has them?
    pub can_swap: bool,
    /// "Restore default" found its keys taken: taking them back restores the whole default.
    pub restoring: bool,
    pub generation: u32,
}

/// The page's own state.
#[derive(Default)]
pub(crate) struct Editor {
    /// Every change made on this page, newest last: the Undo button takes the last.
    pub undo: Vec<Change>,
    pub pending: Option<Pending>,
    /// What the last change did, said under the heading and to a screen reader.
    pub note: Option<String>,
    /// "Restore defaults…" is asking.
    pub confirm_all: bool,
    pub search: String,
    pub generation: u32,
    /// Settings → General's "Open ClipCraft" box heard keys another shortcut has.
    pub general_clash: Option<String>,
    /// Which rows the filter lets through.
    pub filter: Filter,
    /// "Find by keys": the chord whose users are listed.
    pub find: Option<Chord>,
    /// "Test it" on a global shortcut: which one, and whether its press was heard.
    pub testing: Option<(&'static str, bool)>,
}

/// The filter beside the search field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Filter {
    #[default]
    All,
    Changed,
    NotWorking,
}

/// What hearing a chord led to.
#[derive(Debug)]
pub(crate) enum Heard {
    /// It cannot be used; the sentence says why. The box goes on listening.
    Blocked(String),
    /// The action has it already.
    Same,
    /// It was free and is saved.
    Saved(Change),
    /// It needs an answer first.
    Ask(Box<Pending>),
}

/// The keys of an action as spoken, by a screen reader: "Shift Command V".
pub(crate) fn spoken(chord: &Chord, os: clipcraft_keymap::Os) -> String {
    use clipcraft_keymap::Os;
    let mut words: Vec<String> = Vec::new();
    for part in chord.parts(os) {
        words.push(match part {
            Part::Ctrl => t("Control").to_string(),
            Part::Alt if os == Os::Mac => t("Option").to_string(),
            Part::Alt => t("Alt").to_string(),
            Part::Shift => t("Shift").to_string(),
            Part::Meta => match os {
                Os::Mac => t("Command").to_string(),
                Os::Windows => t("Windows").to_string(),
                Os::Linux => t("Super").to_string(),
            },
            Part::Key(_) => match chord.key.name() {
                "ArrowLeft" => t("Left arrow").to_string(),
                "ArrowRight" => t("Right arrow").to_string(),
                "ArrowUp" => t("Up arrow").to_string(),
                "ArrowDown" => t("Down arrow").to_string(),
                "Enter" => t("Return").to_string(),
                "Escape" => t("Escape").to_string(),
                "Backspace" => t("Backspace").to_string(),
                "Delete" => t("Delete").to_string(),
                "Tab" => t("Tab").to_string(),
                "Space" => t("Space").to_string(),
                "Comma" => t("Comma").to_string(),
                "Period" => t("Period").to_string(),
                "Slash" => t("Slash").to_string(),
                "Question" => t("Question mark").to_string(),
                other => other.to_string(),
            },
        });
    }
    words.join(" ")
}

/// The sentence for a chord that cannot be used.
fn why_text(why: &Why, chord: &Chord, os: clipcraft_keymap::Os) -> String {
    let keys = chord.compact(os);
    match why {
        Why::NeedsModifier | Why::PlainKey => tf(
            th::per_os(
                "{} needs ⌘, ⌃ or ⌥, or it would fire while typing",
                "{} needs Ctrl, Alt or Win, or it would fire while typing",
            ),
            &[&keys],
        ),
        Why::SystemKey => tf(
            "{} is kept for the system and other apps (copy, paste, undo, switching apps)",
            &[&keys],
        ),
        Why::TextKey => tf(
            "{} edits text in every text field (copy, paste, undo, moving the cursor). It cannot be given to a shortcut.",
            &[&keys],
        ),
        Why::EscOrTab => t(
            "Esc and Tab cannot be given to a shortcut: Esc always gets you out, and Tab moves between controls.",
        )
        .to_string(),
        Why::Unseen => tf(
            "{} uses a key this window cannot see (the Windows or Super key). Choose keys with Ctrl, Alt or Shift.",
            &[&keys],
        ),
        Why::NotChangeable => t("These keys cannot be changed.").to_string(),
        Why::TakenByFixed { name } => tf(
            "{} is “{}”, which cannot be changed. Press other keys.",
            &[&keys, &t(name)],
        ),
    }
}

/// The sentence for what already has a chord, with where it works.
pub(crate) fn clash_sentence(report: &Report, chord: &Chord, os: clipcraft_keymap::Os) -> String {
    clash_text(report, chord, os)
}

/// The sentence for what already has a chord, with where it works.
fn clash_text(report: &Report, chord: &Chord, os: clipcraft_keymap::Os) -> String {
    let keys = chord.compact(os);
    let names: Vec<String> = report
        .clashes
        .iter()
        .map(|o| {
            let place = o
                .scopes
                .first()
                .map_or(String::new(), |s| t(s.title()).to_string());
            let name = if o.kind == OtherKind::Action {
                t(&o.name).to_string()
            } else {
                o.name.clone()
            };
            format!("“{name}” ({place})")
        })
        .collect();
    tf(
        "{} is already used by {}. Both would work at once, so one of them has to give way.",
        &[&keys, &names.join(", ")],
    )
}

/// Hear `chord` for `id` (replacing the key at `index`, or as one more): saved at once when it
/// is free, else the sentence or the question. `dynamic` names the snippets' own shortcuts.
pub(crate) fn hear(
    km: &mut Keymap,
    dynamic: Vec<Dynamic>,
    id: &'static str,
    index: Option<usize>,
    chord: Chord,
    generation: u32,
) -> Heard {
    km.set_dynamic(dynamic);
    let os = km.os();
    let report = km.check(id, &chord);
    if let Some(why) = &report.blocked {
        return Heard::Blocked(why_text(why, &chord, os));
    }
    if report.already {
        return Heard::Same;
    }
    if report.clashes.is_empty() && report.advice.is_empty() {
        let list = km.with_chord(id, index, chord);
        return Heard::Saved(km.set(id, list));
    }
    let can_swap = match (index, report.clashes.as_slice()) {
        (Some(i), [one]) if one.kind == OtherKind::Action => {
            km.clone().swap(id, i, chord, &one.id).is_some()
        }
        _ => false,
    };
    Heard::Ask(Box::new(Pending {
        id,
        index,
        chord,
        report,
        choice: None,
        can_swap,
        restoring: false,
        generation,
    }))
}

/// What a row heard, from the recorder's or the typed text.
#[derive(Debug)]
pub(crate) enum HeardChord {
    /// No chord at all.
    Nothing,
    Chord(Chord),
    /// A shortcut that works from any app, with keys the system cannot register, and why.
    Refused(Chord, crate::hotkeys::Refused),
}

/// The chord a row heard.
///
/// An in-app action's chord gets the one spelling the window matches (`keymap::canonical`). A
/// shortcut that works from any app is kept as it was heard and must be one the system can
/// register (`hotkeys::check_shortcut`, the rule of the boxes in General): it is saved into
/// its `hotkey_*` field as text, and a key the global-shortcut library has no name for (`?`)
/// would be shown as assigned and never work.
pub(crate) fn heard_chord(id: &str, text: &str, os: clipcraft_keymap::Os) -> HeardChord {
    // The window names "?" `Questionmark` (egui's name); the keymap calls it `Question`.
    let text = text.replace("Questionmark", "Question");
    let Some(chord) = Chord::parse(&text, os) else {
        return HeardChord::Nothing;
    };
    if !crate::shortcuts::is_global_row(id) {
        return HeardChord::Chord(crate::keymap::canonical(chord));
    }
    match crate::hotkeys::check_shortcut(&chord.stored()) {
        Ok(_) => HeardChord::Chord(chord),
        Err(why) => HeardChord::Refused(chord, why),
    }
}

/// Do what the person chose for a pending chord. None: it could not be done (the keymap
/// changed under it).
pub(crate) fn resolve(km: &mut Keymap, p: &Pending) -> Option<Change> {
    if p.report.clashes.is_empty() {
        let list = km.with_chord(p.id, p.index, p.chord);
        return Some(km.set(p.id, list));
    }
    match p.choice? {
        Choice::Swap => {
            let other = p.report.clashes.first()?;
            km.swap(p.id, p.index?, p.chord, &other.id)
        }
        Choice::Take if p.restoring => {
            // The keys go back to the action whose default they are: taken from whoever has
            // them, then the whole default is restored, as one change.
            let mut change = Change::default();
            for other in p
                .report
                .clashes
                .iter()
                .filter(|o| o.kind == OtherKind::Action)
            {
                let without: Vec<Chord> = km
                    .chords(&other.id)
                    .into_iter()
                    .filter(|c| *c != p.chord)
                    .collect();
                change.steps.extend(km.set(&other.id, without).steps);
            }
            change.steps.extend(km.restore(Which::One(p.id)).steps);
            Some(change)
        }
        Choice::Take => Some(km.take(p.id, p.index, p.chord)),
    }
}

/// The old settings field of a global shortcut.
fn global_field<'a>(st: &'a mut Settings, id: &str) -> Option<&'a mut String> {
    Some(match id {
        "global.history" => &mut st.hotkey_history,
        "global.snippets" => &mut st.hotkey_snippets,
        "global.secrets" => &mut st.hotkey_secrets,
        "global.clear" => &mut st.hotkey_clear,
        "global.settings" => &mut st.hotkey_settings,
        "global.queue_next" => &mut st.hotkey_queue,
        _ => return None,
    })
}

/// What a change to `km` writes into `st`: the in-app changes into `keymap`, the six global
/// shortcuts into their old fields (the default text when they are the default again, so
/// "CmdOrCtrl+Shift+V" stays what it was).
pub(crate) fn write_back(st: &mut Settings, km: &Keymap, change: &Change) {
    st.keymap = km.to_file(&st.keymap);
    let defaults = Settings::default();
    for step in &change.steps {
        let original = {
            let mut d = defaults.clone();
            global_field(&mut d, step.id).map(|f| f.clone())
        };
        if let (Some(field), Some(original)) = (global_field(st, step.id), original) {
            *field = if km.is_changed(step.id) {
                km.chords(step.id)
                    .first()
                    .map(Chord::stored)
                    .unwrap_or_default()
            } else {
                original
            };
        }
    }
}

/// Which actions have a row: the ones that can be changed on this system, in registry order,
/// grouped by where they work.
fn changeable(km: &Keymap) -> Vec<(Scope, Vec<&'static str>)> {
    let mut out: Vec<(Scope, Vec<&'static str>)> = Vec::new();
    for action in clipcraft_keymap::ACTIONS {
        if action.remap_on(km.os()) != Remap::Free {
            continue;
        }
        let scope = action.scopes.first().copied().unwrap_or(Scope::Window);
        match out.iter_mut().find(|(s, _)| *s == scope) {
            Some((_, ids)) => ids.push(action.id),
            None => out.push((scope, vec![action.id])),
        }
    }
    out
}

/// A key chip: the keys in a box (a button), as the recorder's box looks.
fn chip(ui: &mut egui::Ui, text: &str, name: &str, recording: bool) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let font = th::font_at(ui.ctx(), Step::Body, Weight::Medium);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), pal.text_primary);
    let width = (galley.size().x + 24.0).max(64.0);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, tok::CONTROL_H), egui::Sense::click());
    let radius = th::control_radius();
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(radius),
        if r.hovered() && !recording {
            pal.hover
        } else {
            pal.surface
        },
    );
    let edge = if recording {
        egui::Stroke::new(2.0, pal.accent_fill)
    } else {
        egui::Stroke::new(tok::STROKE_CONTROL, pal.border_control)
    };
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(radius),
        edge,
        egui::StrokeKind::Inside,
    );
    th::text_elided(
        ui.painter(),
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        if recording {
            pal.accent_text
        } else {
            pal.text_primary
        },
        rect.width() - 16.0,
    );
    th::accessible(
        ui,
        &r,
        rect,
        radius,
        egui::Role::Button,
        name,
        Some(recording),
    );
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The global shortcut an action id is.
fn hot_action(id: &str) -> Option<crate::hotkeys::HotAction> {
    use crate::hotkeys::HotAction;
    Some(match id {
        "global.history" => HotAction::History,
        "global.snippets" => HotAction::Snippets,
        "global.secrets" => HotAction::Secrets,
        "global.clear" => HotAction::Clear,
        "global.settings" => HotAction::Settings,
        "global.queue_next" => HotAction::QueueNext,
        _ => return None,
    })
}

/// ← and → pressed on a focused chip: the row's own arrows.
fn chip_arrows(ui: &egui::Ui) -> (bool, bool) {
    ui.input_mut(|i| {
        // ast-grep-ignore: no-raw-key (the chips' own arrows)
        let left = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft);
        // ast-grep-ignore: no-raw-key (the chips' own arrows)
        let right = i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight);
        (left, right)
    })
}

/// The id of a global shortcut's action.
pub(crate) fn id_of(a: crate::hotkeys::HotAction) -> &'static str {
    use crate::hotkeys::HotAction;
    match a {
        HotAction::History => "global.history",
        HotAction::Snippets => "global.snippets",
        HotAction::Secrets => "global.secrets",
        HotAction::Clear => "global.clear",
        HotAction::Settings => "global.settings",
        HotAction::QueueNext => "global.queue_next",
    }
}

/// Why a fixed shortcut is fixed, in a sentence.
fn why_fixed(why: clipcraft_keymap::Fixed) -> &'static str {
    use clipcraft_keymap::Fixed;
    match why {
        Fixed::Esc => t("Esc always gets you out of a dialog, a list or a tour."),
        Fixed::Tab => t("Tab moves between controls."),
        Fixed::Keys => t("Enter, Space and the arrows work on whatever has the focus."),
        Fixed::TextKeys => t("Every text field uses these keys itself."),
        Fixed::System => t("The system's own key."),
        Fixed::Chooser => t("Each letter is the one shown in the “Paste as” list."),
        Fixed::AiQuestion => t("A question from an AI tool is never answered by a key."),
        Fixed::Follows => t("It follows another shortcut."),
        Fixed::Setting => t("Switched on by the Vim keys setting above."),
        Fixed::NotYet => t("It cannot be changed in this version."),
    }
}

/// What a row asks for.
enum RowAct {
    Record(Option<usize>),
    Remove(usize),
    Restore,
}

impl ShelfApp {
    /// The page: a note, the search and filter, the count and "Restore defaults…", then the
    /// groups of rows, and the keys that are fixed with their reasons.
    pub(super) fn keymap_editor(&mut self, ui: &mut egui::Ui, st: &mut Settings) {
        let ctx = ui.ctx().clone();
        self.hear_find();
        // ⌘Z (Ctrl+Z) takes back the page's last change, while no text is being edited.
        if !self.keys.editor.undo.is_empty()
            && self.recorder.key.is_none()
            && !ctx.text_edit_focused()
            && ctx.input_mut(|i| crate::keymap::take_in(i, "window.undo_delete", false))
        {
            self.undo_keymap(&ctx, st);
        }
        let mut km = crate::keymap::build(st);
        let dynamic = self.dynamic_shortcuts();
        km.set_dynamic(dynamic);
        let os = km.os();
        let changed = km.changed().len();
        let not_working = self.not_working(&km);
        group(ui, "Change a shortcut");
        note(
            ui,
            "Click a shortcut and press the new keys. Esc cancels, Tab leaves without changing. Each action can have up to three.",
        );
        // What the last change did, with Undo.
        if let Some(text) = self.keys.editor.note.clone() {
            ui.horizontal(|ui| {
                w::status(ui, StatusKind::Success, &text);
                if !self.keys.editor.undo.is_empty()
                    && w::button_icon(ui, Kind::Ghost, Some(crate::icons::Icon::Undo), "Undo")
                        .clicked()
                {
                    self.undo_keymap(ui.ctx(), st);
                }
            });
        }
        if !not_working.is_empty() {
            w::status(
                ui,
                StatusKind::Warning,
                &crate::i18n::tn(
                    not_working.len(),
                    "{} shortcut is not working",
                    "{} shortcuts are not working",
                ),
            );
        }
        w::search_field(
            ui,
            &mut self.keys.editor.search,
            "Search a shortcut",
            None,
            280.0,
        );
        let finding = self.recorder.key == Some(RecKey::Find);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let label = if finding {
                "Press the keys…"
            } else {
                "Find by keys"
            };
            if w::button_icon(
                ui,
                Kind::Secondary,
                Some(crate::icons::Icon::Keyboard),
                label,
            )
            .clicked()
            {
                self.recorder.key = if finding { None } else { Some(RecKey::Find) };
                self.recorder.alive = true;
                self.recorder.recorded = None;
                self.recorder.refused = None;
                self.keys.editor.pending = None;
            }
            w::segmented(
                ui,
                &mut self.keys.editor.filter,
                &[
                    (Filter::All, "All"),
                    (Filter::Changed, "Changed"),
                    (Filter::NotWorking, "Not working"),
                ],
            );
        });
        if finding {
            note(ui, "Press the keys to look for. Esc cancels.");
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(changed > 0, |ui| {
                if w::button(ui, Kind::Secondary, "Restore defaults…").clicked() {
                    self.keys.editor.confirm_all = true;
                }
            });
            if changed > 0 {
                note_inline(ui, &tf("{} changed", &[&changed]));
            }
        });
        if self.keys.editor.confirm_all {
            self.restore_all_panel(ui, st, &mut km);
        }
        // What uses the keys that were pressed for "Find by keys".
        let users: Option<Vec<&'static str>> = self.keys.editor.find.map(|chord| {
            clipcraft_keymap::ACTIONS
                .iter()
                .filter(|a| km.chords(a.id).contains(&chord))
                .map(|a| a.id)
                .collect()
        });
        if let (Some(chord), Some(users)) = (self.keys.editor.find, &users) {
            self.find_result(ui, &km, chord, users);
        }
        let query = self.keys.editor.search.trim().to_lowercase();
        let filter = self.keys.editor.filter;
        let mut shown_any = false;
        for (scope, ids) in changeable(&km) {
            let ids: Vec<&'static str> = ids
                .into_iter()
                .filter(|id| {
                    let name = km.action(id).map_or("", |a| a.name);
                    query.is_empty()
                        || name.to_lowercase().contains(&query)
                        || t(name).to_lowercase().contains(&query)
                        || t(scope.title()).to_lowercase().contains(&query)
                })
                .filter(|id| match filter {
                    Filter::All => true,
                    Filter::Changed => km.is_changed(id),
                    Filter::NotWorking => not_working.contains(id),
                })
                .filter(|id| users.as_ref().is_none_or(|u| u.contains(id)))
                .collect();
            if ids.is_empty() {
                continue;
            }
            shown_any = true;
            group(ui, scope.title());
            // One click puts back every changed shortcut of the group.
            let plan = km.restore_plan(Which::Group(scope)).len();
            if plan > 0 && w::button(ui, Kind::Ghost, "Restore this group").clicked() {
                let change = km.restore(Which::Group(scope));
                write_back(st, &km, &change);
                self.keys.editor.undo.push(change);
                let text = tf("{} shortcuts are back to their original keys.", &[&plan]);
                w::announce(&ctx, text.clone());
                self.keys.editor.note = Some(text);
            }
            if scope == Scope::Global {
                if crate::platform::wayland_session() {
                    w::status(
                        ui,
                        StatusKind::Warning,
                        t(
                            "This system does not let an app take keys from other apps. Set a key in your system's keyboard settings that runs “clipcraft-cli show”.",
                        ),
                    );
                } else {
                    note(
                        ui,
                        "These work from any app. A key another app already uses may do nothing: use Type the keys.",
                    );
                }
            }
            for id in ids {
                self.keymap_row(ui, st, &mut km, id);
            }
            if scope == Scope::Global {
                if let Some(e) = &self.hotkeys.error {
                    w::status(ui, StatusKind::Danger, e);
                }
                note(
                    ui,
                    "Snippet folders and single snippets get their own shortcuts on the Snippets screen.",
                );
            }
        }
        if !shown_any {
            note(ui, "No shortcut to show.");
        }
        // The keys that cannot be changed, each with its reason.
        if query.is_empty() && filter == Filter::All && users.is_none() {
            self.fixed_list(ui, &km);
        }
        // Q1 of docs/specs/shortcuts.md: the default for "Open history" is also paste in most
        // terminals. Said until it has been tried on GNOME and KDE and a new default chosen.
        if crate::keymap::takes_terminal_paste(&st.hotkey_history) {
            w::status(
                ui,
                StatusKind::Info,
                t(
                    "Ctrl+Shift+V also pastes in most Linux terminals. If that bothers you, give Open history other keys.",
                ),
            );
        }
        let _ = os;
    }

    /// "Find by keys" heard a chord: it is kept as the search, and the recording ends.
    fn hear_find(&mut self) {
        if self.recorder.key != Some(RecKey::Find) {
            return;
        }
        self.recorder.alive = true;
        self.recorder.manual.raw = true;
        let Some(text) = self.recorder.recorded.take() else {
            return;
        };
        self.recorder.key = None;
        let os = crate::keymap::os();
        let text = text.replace("Questionmark", "Question");
        if let Some(chord) = Chord::parse(&text, os).map(crate::keymap::canonical) {
            // Tab leaves without searching, as it does when recording a key.
            let tab = chord.key.name() == "Tab"
                && !chord.mods.ctrl
                && !chord.mods.alt
                && !chord.mods.meta;
            if !tab {
                self.keys.editor.find = Some(chord);
            }
        }
    }

    /// What the actions that have `chord` are, and whether they can meet.
    fn find_result(
        &mut self,
        ui: &mut egui::Ui,
        km: &Keymap,
        chord: Chord,
        users: &[&'static str],
    ) {
        let keys = chord.compact(km.os());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            match users.len() {
                0 => note_text(ui, &tf("Nothing uses {}. It is free.", &[&keys])),
                1 => note_text(ui, &tf("{} is used by one action.", &[&keys])),
                n => {
                    let meet = users.iter().enumerate().any(|(i, a)| {
                        users[i + 1..]
                            .iter()
                            .any(|b| match (km.action(a), km.action(b)) {
                                (Some(a), Some(b)) => {
                                    clipcraft_keymap::sets_overlap(a.scopes, b.scopes)
                                }
                                _ => false,
                            })
                    });
                    let first = tf("{} is used by {} actions.", &[&keys, &n]);
                    let second = if meet {
                        t("Some of them work at the same time, so one has to give way.")
                    } else {
                        t("They never work at the same time.")
                    };
                    note_text(ui, &format!("{first} {second}"));
                }
            }
            if w::button(ui, Kind::Ghost, "Clear search").clicked() {
                self.keys.editor.find = None;
            }
        });
        // The fixed ones have no row to show them in.
        let fixed: Vec<String> = users
            .iter()
            .filter_map(|id| km.action(id))
            .filter(|a| a.remap_on(km.os()) != Remap::Free)
            .map(|a| t(a.name).to_string())
            .collect();
        if !fixed.is_empty() {
            note_text(ui, &tf("Also fixed: {}.", &[&fixed.join(", ")]));
        }
    }

    /// The actions that are not working: a saved key that could not be used, or a global
    /// shortcut the system did not register.
    fn not_working(&self, km: &Keymap) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = km
            .problems()
            .iter()
            .filter_map(|p| match p {
                clipcraft_keymap::Problem::Refused { id, .. }
                | clipcraft_keymap::Problem::Unreadable { id } => {
                    clipcraft_keymap::find(id).map(|a| a.id)
                }
            })
            .collect();
        for a in &self.hotkeys.failed {
            if let crate::hotkeys::HotTarget::Action(a) = a {
                out.push(id_of(*a));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The keys that cannot be changed, each with why.
    fn fixed_list(&self, ui: &mut egui::Ui, km: &Keymap) {
        let os = km.os();
        let fixed: Vec<&'static clipcraft_keymap::Action> = clipcraft_keymap::ACTIONS
            .iter()
            .filter(|a| matches!(a.remap_on(os), Remap::Fixed(_)))
            .filter(|a| !km.shown_all(a.id).is_empty())
            .collect();
        if fixed.is_empty() {
            return;
        }
        group(ui, "Fixed shortcuts");
        note(ui, "These keys cannot be changed. Each one says why.");
        for a in fixed {
            let Remap::Fixed(why) = a.remap_on(os) else {
                continue;
            };
            row(ui, a.name, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let pal = th::pal(ui.ctx());
                    ui.add(
                        egui::Label::new(
                            RichText::new(km.shown_all(a.id).join(" · "))
                                .font(th::font_at(ui.ctx(), Step::Body, Weight::Medium))
                                .color(pal.text_primary),
                        )
                        .wrap(),
                    );
                    note_inline(ui, why_fixed(why));
                });
            });
        }
    }

    fn undo_keymap(&mut self, ctx: &egui::Context, st: &mut Settings) {
        let Some(change) = self.keys.editor.undo.pop() else {
            return;
        };
        let mut km = crate::keymap::build(st);
        km.revert(&change);
        write_back(st, &km, &change);
        self.keys.editor.note = Some(t("Undone.").to_string());
        w::announce(ctx, t("Undone.").to_string());
    }

    fn restore_all_panel(&mut self, ui: &mut egui::Ui, st: &mut Settings, km: &mut Keymap) {
        let plan = km.restore_plan(Which::All);
        if plan.is_empty() {
            self.keys.editor.confirm_all = false;
            return;
        }
        let os = km.os();
        note(
            ui,
            &tf(
                "{} shortcuts go back to their original keys:",
                &[&plan.len()],
            ),
        );
        for (id, now, default) in &plan {
            let name = km.action(id).map_or("", |a| a.name);
            let keys = |c: &[Chord]| {
                if c.is_empty() {
                    t("no key").to_string()
                } else {
                    c.iter()
                        .map(|c| c.compact(os))
                        .collect::<Vec<_>>()
                        .join(" · ")
                }
            };
            note_inline(
                ui,
                &format!("{}: {} → {}", t(name), keys(now), keys(default)),
            );
        }
        let cancel_id = egui::Id::unique("keymap-restore-all");
        let confirm_text = tf("Restore {} shortcuts", &[&plan.len()]);
        let b = w::dialog_buttons(ui, "Cancel", &confirm_text, Kind::Primary, None);
        crate::views::focus_once(ui, cancel_id, &b.cancel);
        if b.cancel.clicked() {
            self.keys.editor.confirm_all = false;
        }
        if b.confirm.clicked() {
            let change = km.restore(Which::All);
            write_back(st, km, &change);
            self.keys.editor.undo.push(change);
            self.keys.editor.confirm_all = false;
            let text = tf(
                "{} shortcuts are back to their original keys.",
                &[&plan.len()],
            );
            w::announce(ui.ctx(), text.clone());
            self.keys.editor.note = Some(text);
        }
    }

    fn keymap_row(
        &mut self,
        ui: &mut egui::Ui,
        st: &mut Settings,
        km: &mut Keymap,
        id: &'static str,
    ) {
        let Some(action) = km.action(id) else {
            return;
        };
        let os = km.os();
        let name = t(action.name);
        let chords = km.chords(id);
        let recording_idx: Option<Option<usize>> = match self.recorder.key {
            Some(RecKey::Keymap(rid, i)) if rid == id => {
                Some((i != u8::MAX).then_some(usize::from(i)))
            }
            _ => None,
        };
        let is_changed = km.is_changed(id);
        let defaults = km
            .default_chords(id)
            .iter()
            .map(|c| c.compact(os))
            .collect::<Vec<_>>()
            .join(" · ");
        let mut act: Option<RowAct> = None;
        let mut test = false;
        row(ui, action.name, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // The chips and the button after them, left to right: ← and → move between them.
                let mut ring: Vec<egui::Id> = Vec::new();
                for (i, c) in chords.iter().enumerate() {
                    let active = recording_idx == Some(Some(i));
                    let shown = c.compact(os);
                    let label = tf(
                        "{}, shortcut {}. Press Enter to change it, Delete to remove it.",
                        &[&name, &spoken(c, os)],
                    );
                    let mut r = chip(ui, &shown, &label, active);
                    ring.push(r.id);
                    if i == 0
                        && let Some(a) = hot_action(id)
                    {
                        r = crate::tour_ui::TourAnchor::tour_anchor(
                            r,
                            crate::tour_ui::Anchor::ShortcutField(a),
                        );
                    }
                    if r.clicked() {
                        act = Some(RowAct::Record(Some(i)));
                    }
                    if r.has_focus()
                        && ui.input(|i| {
                            // ast-grep-ignore: no-raw-key (Delete and Backspace on a focused key chip remove it (the page's own control))
                            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)
                        })
                    {
                        act = Some(RowAct::Remove(i));
                    }
                }
                if chords.is_empty() {
                    let active = recording_idx == Some(None);
                    let label = tf("{}, no shortcut. Press Enter to add one.", &[&name]);
                    let mut r = chip(ui, t("Add a key…"), &label, active);
                    ring.push(r.id);
                    if let Some(a) = hot_action(id) {
                        r = crate::tour_ui::TourAnchor::tour_anchor(
                            r,
                            crate::tour_ui::Anchor::ShortcutField(a),
                        );
                    }
                    if r.clicked() {
                        act = Some(RowAct::Record(None));
                    }
                } else if chords.len() < km.max_chords(id) {
                    let add = w::icon_button(
                        ui,
                        crate::icons::Icon::Plus,
                        &tf("Add another key to {}", &[&name]),
                    );
                    ring.push(add.id);
                    if add.clicked() {
                        act = Some(RowAct::Record(None));
                    }
                }
                // The arrows are the row's own: egui would look for the nearest control.
                for id in &ring {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            *id,
                            egui::EventFilter {
                                horizontal_arrows: true,
                                ..egui::EventFilter::default()
                            },
                        );
                    });
                }
                if let Some(at) = ring.iter().position(|id| ui.memory(|m| m.has_focus(*id))) {
                    let (left, right) = chip_arrows(ui);
                    if right && let Some(next) = ring.get(at + 1) {
                        ui.memory_mut(|m| m.request_focus(*next));
                        // The row's own arrows reach the new chip a frame after it has the focus.
                        ui.ctx().request_repaint();
                    } else if left && let Some(prev) = at.checked_sub(1).and_then(|p| ring.get(p)) {
                        ui.memory_mut(|m| m.request_focus(*prev));
                        ui.ctx().request_repaint();
                    }
                }
                if is_changed {
                    note_inline(ui, t("changed"));
                    let tip = if defaults.is_empty() {
                        t("Restore default (no key)").to_string()
                    } else {
                        tf("Restore default ({})", &[&defaults])
                    };
                    if w::ghost_icon_button(ui, crate::icons::Icon::Undo, &tip).clicked() {
                        act = Some(RowAct::Restore);
                    }
                }
                // A shortcut that works from any app can be tried: the system does not say when
                // another app has the keys, so the test is to press them.
                if let Some(a) = hot_action(id)
                    && a != crate::hotkeys::HotAction::QueueNext
                    && let Some(first) = chords.first()
                {
                    match self.keys.editor.testing {
                        Some((tid, true)) if tid == id => {
                            w::status(ui, StatusKind::Success, t("Heard it."));
                        }
                        Some((tid, false)) if tid == id => {
                            note_inline(ui, &tf("Press {} now to test it.", &[&first.compact(os)]));
                            ui.ctx().request_repaint();
                        }
                        _ => {
                            if w::button(ui, Kind::Ghost, "Test it").clicked() {
                                test = true;
                            }
                        }
                    }
                }
            });
        });
        if test {
            self.keys.editor.testing = Some((id, false));
        }
        if let Some(a) = hot_action(id) {
            self.global_status(ui, km, a, &chords);
        }
        match act {
            Some(RowAct::Record(index)) => {
                self.keys.editor.pending = None;
                self.keys.editor.testing = None;
                let key = RecKey::Keymap(id, index.map_or(u8::MAX, |i| i as u8));
                self.recorder.key = if self.recorder.key == Some(key) {
                    None
                } else {
                    Some(key)
                };
                self.recorder.alive = true;
                self.recorder.recorded = None;
                self.recorder.refused = None;
                if self.recorder.key.is_some() {
                    w::announce(
                        ui.ctx(),
                        tf(
                            "Recording keys for {}. Press the new keys. Escape cancels, Tab leaves.",
                            &[&name],
                        ),
                    );
                }
            }
            Some(RowAct::Remove(i)) => {
                let mut list = chords.clone();
                if i < list.len() {
                    list.remove(i);
                }
                let change = km.set(id, list);
                self.finish(ui.ctx(), st, km, change, name, None);
            }
            Some(RowAct::Restore) => {
                self.restore_one(ui, st, km, id, name);
            }
            None => {}
        }
        if let Some(index) = recording_idx {
            self.recorder_panel(ui, st, km, id, index, name);
        }
        if self
            .keys
            .editor
            .pending
            .as_ref()
            .is_some_and(|p| p.id == id)
        {
            self.pending_panel(ui, st, km, name);
        }
    }

    /// What is known about a shortcut that works from any app: it did not register, or it works
    /// only while pasting one by one.
    fn global_status(
        &self,
        ui: &mut egui::Ui,
        km: &Keymap,
        action: crate::hotkeys::HotAction,
        chords: &[Chord],
    ) {
        use crate::hotkeys::{HotAction, HotTarget};
        let Some(first) = chords.first() else {
            return;
        };
        if self.hotkeys.failed.contains(&HotTarget::Action(action)) {
            w::status(
                ui,
                StatusKind::Danger,
                &tf(
                    "Not working: another app or the system has {}.",
                    &[&first.compact(km.os())],
                ),
            );
        }
        if action == HotAction::QueueNext {
            note(ui, "Works only while you paste items one by one.");
        }
    }

    /// One shortcut back to its default. When another action has those keys now, the
    /// question for the clash opens, with the default as the keys heard.
    fn restore_one(
        &mut self,
        ui: &mut egui::Ui,
        st: &mut Settings,
        km: &mut Keymap,
        id: &'static str,
        name: &str,
    ) {
        let defaults = km.default_chords(id);
        let dynamic = self.dynamic_shortcuts();
        km.set_dynamic(dynamic);
        let clash = defaults.iter().any(|c| !km.uses(id, c).clashes.is_empty());
        if clash && let Some(first) = defaults.first() {
            self.keys.editor.generation += 1;
            let report = km.check(id, first);
            self.keys.editor.pending = Some(Pending {
                id,
                index: None,
                chord: *first,
                report,
                choice: None,
                can_swap: false,
                restoring: true,
                generation: self.keys.editor.generation,
            });
            return;
        }
        let change = km.restore(Which::One(id));
        self.finish(ui.ctx(), st, km, change, name, Some(()));
    }

    /// The snippets' and folders' own global shortcuts, for the clash check.
    fn dynamic_shortcuts(&self) -> Vec<Dynamic> {
        use crate::sync::LockExt;
        let wanted = crate::hotkeys::wanted(&self.real_store().lock_or_recover());
        let os = crate::keymap::os();
        wanted
            .into_iter()
            .filter_map(|(label, text, target)| {
                let kind = match target {
                    crate::hotkeys::HotTarget::Folder(n) => OtherKind::Folder(n),
                    crate::hotkeys::HotTarget::Snippet(n) => OtherKind::Snippet(n),
                    crate::hotkeys::HotTarget::Action(_) => return None,
                };
                Some(Dynamic {
                    kind,
                    name: label,
                    chord: Chord::parse(&text, os)?,
                })
            })
            .collect()
    }

    /// A change was made: write it, keep it for Undo, say it.
    fn finish(
        &mut self,
        ctx: &egui::Context,
        st: &mut Settings,
        km: &Keymap,
        change: Change,
        name: &str,
        restored: Option<()>,
    ) {
        if change.is_empty() {
            return;
        }
        write_back(st, km, &change);
        // A tour step that waits for a shortcut to be recorded hears it from here too.
        for step in &change.steps {
            if let Some(a) = hot_action(step.id) {
                self.tours
                    .observe(crate::tours::TourEvent::ShortcutRecorded(RecKey::Action(a)));
            }
        }
        let keys = change
            .steps
            .last()
            .map(|s| km.shown_all(s.id).join(" · "))
            .unwrap_or_default();
        let text = if restored.is_some() {
            tf("“{}” is back to its default.", &[&name])
        } else if keys.is_empty() {
            tf("“{}” has no key now.", &[&name])
        } else {
            tf("“{}” is now {}.", &[&name, &keys])
        };
        self.keys.editor.undo.push(change);
        w::announce(ctx, text.clone());
        self.keys.editor.note = Some(text);
        self.recorder.key = None;
        self.keys.editor.pending = None;
    }

    /// The recorder under its row: the box that listens, what it heard, how to leave.
    fn recorder_panel(
        &mut self,
        ui: &mut egui::Ui,
        st: &mut Settings,
        km: &mut Keymap,
        id: &'static str,
        index: Option<usize>,
        name: &str,
    ) {
        self.recorder.alive = true;
        self.recorder.manual.raw = true;
        let os = km.os();
        let heard = self.recorder.recorded.take();
        if let Some(text) = heard {
            self.hear_text(ui, st, km, id, index, name, &text);
        }
        // The recording may have ended with that.
        if self.recorder.key != Some(RecKey::Keymap(id, index.map_or(u8::MAX, |i| i as u8))) {
            return;
        }
        let pal = th::pal(ui.ctx());
        ui.indent(("keymap-recorder", id), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let heading = tf("New keys for “{}”", &[&name]);
            ui.add(
                egui::Label::new(
                    RichText::new(heading)
                        .font(th::font_at(ui.ctx(), Step::Label, Weight::SemiBold))
                        .color(pal.text_primary),
                )
                .wrap(),
            );
            let held = crate::shortcuts::held_modifiers(crate::shortcuts::Mods::from_egui(
                ui.input(|i| i.modifiers),
            ));
            let shown = if held.is_empty() {
                t("Press the keys…").to_string()
            } else {
                format!("{held}…")
            };
            let label = tf(
                "Recording keys for {}. Press the new keys. Escape cancels, Tab leaves.",
                &[&name],
            );
            chip(ui, &shown, &label, true);
            if let Some(why) = &self.recorder.refused {
                w::status(ui, StatusKind::Danger, why);
            }
            note(ui, "Esc cancels · Tab leaves without changing.");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let button = w::icon_button(ui, crate::icons::Icon::Keyboard, "Type the keys…");
                if let Some(text) = crate::shortcuts::type_shortcut_popover(
                    ui,
                    &button,
                    egui::Id::unique(("keymap-type", id)),
                    &mut self.recorder.manual,
                    false,
                ) {
                    self.hear_text(ui, st, km, id, index, name, &text);
                }
                if let Some(i) = index
                    && w::button(ui, Kind::Ghost, "Remove this key").clicked()
                {
                    let mut list = km.chords(id);
                    if i < list.len() {
                        list.remove(i);
                    }
                    let change = km.set(id, list);
                    self.finish(ui.ctx(), st, km, change, name, None);
                }
                if w::button(ui, Kind::Secondary, "Cancel").clicked() {
                    self.recorder.key = None;
                }
            });
        });
        let _ = os;
        ui.ctx().request_repaint();
    }

    /// A chord was heard (pressed, or typed with "Type the keys…").
    #[allow(
        clippy::too_many_arguments,
        reason = "one call from each of the two ways to hear a chord"
    )]
    fn hear_text(
        &mut self,
        ui: &mut egui::Ui,
        st: &mut Settings,
        km: &mut Keymap,
        id: &'static str,
        index: Option<usize>,
        name: &str,
        text: &str,
    ) {
        let os = km.os();
        let chord = match heard_chord(id, text, os) {
            HeardChord::Chord(chord) => chord,
            HeardChord::Refused(chord, why) => {
                let why = crate::hotkeys::refused_text(&chord.stored(), &why);
                w::announce(ui.ctx(), why.clone());
                self.recorder.refused = Some(why);
                return;
            }
            HeardChord::Nothing => return,
        };
        // Tab leaves without changing; it is never recorded.
        if chord.key.name() == "Tab" && !chord.mods.ctrl && !chord.mods.alt && !chord.mods.meta {
            self.recorder.key = None;
            return;
        }
        self.keys.editor.generation += 1;
        let dynamic = self.dynamic_shortcuts();
        let generation = self.keys.editor.generation;
        match hear(km, dynamic, id, index, chord, generation) {
            Heard::Blocked(sentence) => {
                w::announce(ui.ctx(), sentence.clone());
                self.recorder.refused = Some(sentence);
            }
            Heard::Same => {
                let keys = chord.compact(os);
                self.keys.editor.note = Some(tf("“{}” already has {}.", &[&name, &keys]));
                self.recorder.key = None;
            }
            Heard::Saved(change) => self.finish(ui.ctx(), st, km, change, name, None),
            Heard::Ask(pending) => {
                let spoken_keys = spoken(&pending.chord, os);
                let said = if pending.report.clashes.is_empty() {
                    tf(
                        "{} has a warning. Choose: use it anyway, other keys, or cancel.",
                        &[&spoken_keys],
                    )
                } else {
                    tf(
                        "{} is already used. Choose: swap, take it, other keys, or cancel.",
                        &[&spoken_keys],
                    )
                };
                w::announce(ui.ctx(), said);
                self.keys.editor.pending = Some(*pending);
                self.recorder.key = None;
            }
        }
    }

    /// The question under a row: what has the keys, the choices, and the buttons.
    fn pending_panel(&mut self, ui: &mut egui::Ui, st: &mut Settings, km: &mut Keymap, name: &str) {
        let Some(mut p) = self.keys.editor.pending.clone() else {
            return;
        };
        let os = km.os();
        let keys = p.chord.compact(os);
        let mut done = false;
        let mut other_keys = false;
        let mut confirm = false;
        ui.indent(("keymap-pending", p.id), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if !p.report.clashes.is_empty() {
                w::status(ui, StatusKind::Warning, &clash_text(&p.report, &p.chord, os));
                let others: Vec<String> = p
                    .report
                    .clashes
                    .iter()
                    .map(|o| {
                        if o.kind == OtherKind::Action {
                            t(&o.name).to_string()
                        } else {
                            o.name.clone()
                        }
                    })
                    .collect();
                let dynamic_only = p.report.clashes.iter().any(|o| o.kind != OtherKind::Action);
                if dynamic_only {
                    note(
                        ui,
                        "A snippet's own shortcut has these keys. Change it on the Snippets screen, or press other keys.",
                    );
                } else {
                    if p.can_swap
                        && w::radio(
                            ui,
                            p.choice == Some(Choice::Swap),
                            &tf("Swap: “{}” gets the key you are replacing", &[&others.join(", ")]),
                            None,
                        )
                        .clicked()
                    {
                        p.choice = Some(Choice::Swap);
                    }
                    if w::radio(
                        ui,
                        p.choice == Some(Choice::Take),
                        &tf("Take it: “{}” is left without {}", &[&others.join(", "), &keys]),
                        None,
                    )
                    .clicked()
                    {
                        p.choice = Some(Choice::Take);
                    }
                }
            }
            for n in &p.report.advice {
                w::status(ui, StatusKind::Info, &tf(n.text, &[&keys]));
            }
            let ready = p.report.clashes.is_empty()
                || (p.choice.is_some() && p.report.clashes.iter().all(|o| o.kind == OtherKind::Action));
            let confirm_text = match p.choice {
                Some(Choice::Swap) => t("Swap"),
                Some(Choice::Take) => t("Take it"),
                None if p.report.clashes.is_empty() => t("Use it anyway"),
                None => t("Choose one"),
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let cancel = w::button(ui, Kind::Secondary, "Cancel");
                crate::views::focus_once(
                    ui,
                    egui::Id::unique(("keymap-pending-focus", p.generation)),
                    &cancel,
                );
                if cancel.clicked() {
                    done = true;
                }
                if w::button(ui, Kind::Ghost, "Other keys").clicked() {
                    other_keys = true;
                }
                ui.add_enabled_ui(ready, |ui| {
                    if w::button(ui, Kind::Primary, confirm_text).clicked() {
                        confirm = true;
                    }
                });
            });
        });
        if done {
            self.keys.editor.pending = None;
            return;
        }
        if other_keys {
            self.keys.editor.pending = None;
            self.recorder.key = Some(RecKey::Keymap(p.id, p.index.map_or(u8::MAX, |i| i as u8)));
            self.recorder.alive = true;
            return;
        }
        if confirm {
            if let Some(change) = resolve(km, &p) {
                let restored = p.restoring.then_some(());
                self.finish(ui.ctx(), st, km, change, name, restored);
            } else {
                self.keys.editor.pending = None;
            }
            return;
        }
        self.keys.editor.pending = Some(p);
    }
}

/// Check pictures only (`CLIPCRAFT_KEYMAP=changed`, docs/dev/testing.md): a few changed
/// shortcuts, written the way the page writes them.
pub(crate) fn sample_changes(st: &mut Settings) {
    let mut km = crate::keymap::build(st);
    let os = km.os();
    let parse = |text: &str| Chord::parse(text, os);
    let mut change = Change::default();
    for (id, text) in [
        ("window.pause", "Alt+Cmd+J"),
        ("window.tab_1", "Ctrl+Alt+Shift+Cmd+K"),
    ] {
        // On a system with no Win or Super key in a window the sample uses Ctrl and Alt only.
        let text = if os == clipcraft_keymap::Os::Mac {
            text.to_string()
        } else {
            text.replace("Cmd", "Ctrl")
        };
        if let Some(c) = parse(&text) {
            change.steps.extend(km.set(id, vec![c]).steps);
        }
    }
    change
        .steps
        .extend(km.set("window.clear", Vec::new()).steps);
    if let Some(c) = parse("Ctrl+Alt+V") {
        change.steps.extend(km.set("global.history", vec![c]).steps);
    }
    write_back(st, &km, &change);
}

impl ShelfApp {
    /// Check pictures only: `CLIPCRAFT_KEYMAP=listening|blocked|clash|advice|restore` puts the
    /// page in that state (docs/dev/testing.md).
    pub(crate) fn keymap_hook(&mut self, mode: &str) {
        use crate::sync::LockExt;
        let st = self.store.lock_or_recover().settings.clone();
        let mut km = crate::keymap::build(&st);
        let os = km.os();
        let dynamic = self.dynamic_shortcuts();
        let listen = |app: &mut Self, id: &'static str| {
            app.recorder.key = Some(RecKey::Keymap(id, 0));
            app.recorder.alive = true;
        };
        match mode {
            "listening" => listen(self, "window.pause"),
            "blocked" => {
                listen(self, "window.pause");
                if let Some(c) = Chord::parse("Cmd+V", os).or_else(|| Chord::parse("Ctrl+V", os))
                    && let Heard::Blocked(why) =
                        hear(&mut km, dynamic, "window.pause", Some(0), c, 1)
                {
                    self.recorder.refused = Some(why);
                }
            }
            "clash" | "advice" => {
                let (id, text) = if mode == "clash" {
                    let pause = km.chords("window.pause");
                    (
                        "global.settings",
                        pause.first().map(Chord::stored).unwrap_or_default(),
                    )
                } else {
                    let text = match os {
                        clipcraft_keymap::Os::Mac => "Cmd+H",
                        clipcraft_keymap::Os::Windows => "Alt+Space",
                        clipcraft_keymap::Os::Linux => "Alt+F2",
                    };
                    ("global.secrets", text.to_string())
                };
                if let Some(c) = Chord::parse(&text, os)
                    && let Heard::Ask(p) = hear(&mut km, dynamic, id, None, c, 1)
                {
                    self.keys.editor.pending = Some(*p);
                }
            }
            "restore" => self.keys.editor.confirm_all = true,
            _ => {}
        }
    }
}

/// A small line of secondary text beside a control.
fn note_inline(ui: &mut egui::Ui, text: &str) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Tab;
    use eframe::egui::{Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};

    fn os() -> clipcraft_keymap::Os {
        crate::keymap::os()
    }

    fn chord(text: &str) -> Chord {
        Chord::parse(text, os()).unwrap()
    }

    /// A chord that is free in every scope on every system.
    fn free() -> Chord {
        chord("Ctrl+Alt+J")
    }

    /// A row of a shortcut that works from any app saves only what the system can register:
    /// its text goes into `hotkey_*`, which the global-shortcut library reads. ⇧ with the `/`
    /// key stays "Shift+Slash" (an in-app row calls it `Question`, a name that library does not
    /// have: the row showed the key as assigned and it never worked), and a chord named `?` is
    /// refused with the reason instead of saved.
    #[test]
    fn a_global_row_saves_only_keys_the_system_can_register() {
        use crate::hotkeys::check_shortcut;
        for id in [
            "global.history",
            "global.snippets",
            "global.secrets",
            "global.clear",
            "global.settings",
            "global.queue_next",
        ] {
            // As the recorder of a global shortcut names ⇧ and the `/` key.
            let HeardChord::Chord(chord) = heard_chord(id, "Ctrl+Alt+Shift+Slash", os()) else {
                panic!("{id}: a chord the system registers");
            };
            let mut st = Settings::default();
            let mut km = crate::keymap::build(&st);
            let change = km.set(id, vec![chord]);
            write_back(&mut st, &km, &change);
            let mut read = st.clone();
            let field = global_field(&mut read, id).unwrap().clone();
            // The id only: CodeQL reads any field of `Settings` as possibly secret.
            assert!(check_shortcut(&field).is_ok(), "{id}");
            // Named by what it types (typed by hand, or heard from the window): not saved.
            for text in ["Ctrl+Alt+Shift+Questionmark", "Ctrl+Alt+Question"] {
                assert!(
                    matches!(heard_chord(id, text, os()), HeardChord::Refused(..)),
                    "{id}: {text}"
                );
            }
        }
        // An in-app row keeps the window's one spelling.
        let HeardChord::Chord(inside) = heard_chord("window.pause", "Ctrl+Shift+Slash", os())
        else {
            panic!("an in-app chord");
        };
        assert_eq!(inside.key.name(), "Question");
        assert!(matches!(
            heard_chord("window.pause", "no such key", os()),
            HeardChord::Nothing
        ));
    }

    fn saved(heard: Heard) -> Change {
        match heard {
            Heard::Saved(change) => change,
            other => panic!("expected a saved change, got {other:?}"),
        }
    }

    fn ask(heard: Heard) -> Pending {
        match heard {
            Heard::Ask(p) => *p,
            other => panic!("expected a question, got {other:?}"),
        }
    }

    /// A free key is saved at once, written into the settings, and read back as it was.
    #[test]
    fn a_free_key_is_saved_and_written_back() {
        let mut st = Settings::default();
        let mut km = crate::keymap::build(&st);
        let change = saved(hear(&mut km, vec![], "window.pause", Some(0), free(), 1));
        write_back(&mut st, &km, &change);
        let json = serde_json::to_string(&st.keymap).unwrap();
        assert!(json.contains("window.pause"), "{json}");
        assert_eq!(crate::keymap::build(&st).chords("window.pause"), [free()]);
        // Undo: the keymap field goes away again.
        let mut km = crate::keymap::build(&st);
        km.revert(&change);
        write_back(&mut st, &km, &change);
        assert!(st.keymap.is_empty());
        assert!(
            !serde_json::to_string(&st).unwrap().contains("\"keymap\""),
            "a file with no change has no `keymap`"
        );
    }

    /// What cannot be used is said, and nothing is saved.
    #[test]
    fn a_refused_key_is_said_not_saved() {
        let st = Settings::default();
        let mut km = crate::keymap::build(&st);
        let paste = if os() == clipcraft_keymap::Os::Mac {
            chord("Cmd+V")
        } else {
            chord("Ctrl+V")
        };
        match hear(&mut km, vec![], "window.pause", Some(0), paste, 1) {
            Heard::Blocked(sentence) => assert!(!sentence.is_empty()),
            other => panic!("{other:?}"),
        }
        assert!(!km.is_changed("window.pause"));
        // Esc is never recorded.
        let esc = chord("Escape");
        assert!(matches!(
            hear(&mut km, vec![], "window.pause", Some(0), esc, 1),
            Heard::Blocked(_)
        ));
        // The key that is already there is no change.
        let own = km.chords("window.pause")[0];
        assert!(matches!(
            hear(&mut km, vec![], "window.pause", Some(0), own, 1),
            Heard::Same
        ));
    }

    /// A clash is asked about, never decided: Take leaves the other action with no key, Swap
    /// trades the two, both as one change that Undo puts back whole.
    #[test]
    fn a_clash_is_asked_then_taken_or_swapped() {
        let st = Settings::default();
        let km = crate::keymap::build(&st);
        let pause = km.chords("window.pause")[0];
        let tab_one = km.chords("window.tab_1")[0];

        // Take: "Settings" gets pause's keys; pause has none.
        let mut take = km.clone();
        let mut p = ask(hear(
            &mut take,
            vec![],
            "window.settings",
            Some(0),
            pause,
            1,
        ));
        assert_eq!(p.report.clashes.len(), 1);
        assert_eq!(p.report.clashes[0].id, "window.pause");
        assert!(
            resolve(&mut take, &p).is_none(),
            "nothing is chosen for the person"
        );
        p.choice = Some(Choice::Take);
        let change = resolve(&mut take, &p).unwrap();
        assert_eq!(take.chords("window.settings"), [pause]);
        assert!(take.chords("window.pause").is_empty());
        let mut st2 = st.clone();
        write_back(&mut st2, &take, &change);
        assert_eq!(
            crate::keymap::build(&st2).chords("window.settings"),
            [pause]
        );
        take.revert(&change);
        assert_eq!(take.chords("window.pause"), [pause]);

        // Swap: tab 1 and pause trade keys.
        let mut swap = km.clone();
        let mut p = ask(hear(&mut swap, vec![], "window.pause", Some(0), tab_one, 2));
        assert!(p.can_swap);
        p.choice = Some(Choice::Swap);
        let change = resolve(&mut swap, &p).unwrap();
        assert_eq!(swap.chords("window.pause"), [tab_one]);
        assert_eq!(swap.chords("window.tab_1"), [pause]);
        swap.revert(&change);
        assert_eq!(swap.chords("window.pause"), [pause]);
        assert_eq!(swap.chords("window.tab_1"), [tab_one]);
    }

    /// A key that works from any app meets every screen: the window's own keys are checked
    /// against it (C8), and a snippet's own shortcut is named.
    #[test]
    fn a_global_shortcut_is_checked_against_the_window_and_snippets() {
        let st = Settings::default();
        let mut km = crate::keymap::build(&st);
        let pause = km.chords("window.pause")[0];
        let p = ask(hear(&mut km, vec![], "global.settings", None, pause, 1));
        assert_eq!(p.report.clashes[0].id, "window.pause");
        let snippet = Dynamic {
            kind: OtherKind::Snippet(4),
            name: "Greeting".into(),
            chord: free(),
        };
        let p = ask(hear(
            &mut km,
            vec![snippet],
            "window.pause",
            Some(0),
            free(),
            2,
        ));
        assert_eq!(p.report.clashes[0].kind, OtherKind::Snippet(4));
        assert_eq!(p.report.clashes[0].name, "Greeting");
    }

    /// The six global shortcuts keep living in their old fields, in the old text form; a
    /// default is written back as the text it always was.
    #[test]
    fn global_shortcuts_stay_in_their_old_fields() {
        let mut st = Settings::default();
        let mut km = crate::keymap::build(&st);
        let change = saved(hear(&mut km, vec![], "global.secrets", None, free(), 1));
        write_back(&mut st, &km, &change);
        assert_eq!(st.hotkey_secrets, free().stored());
        assert!(st.keymap.is_empty(), "global shortcuts are not in `keymap`");
        let change = saved(hear(
            &mut km,
            vec![],
            "global.history",
            Some(0),
            chord("Ctrl+Alt+V"),
            2,
        ));
        write_back(&mut st, &km, &change);
        assert_eq!(st.hotkey_history, chord("Ctrl+Alt+V").stored());
        let back = km.restore(Which::One("global.history"));
        write_back(&mut st, &km, &back);
        assert_eq!(st.hotkey_history, Settings::default().hotkey_history);
    }

    /// A key the system or a common app uses is allowed, with the warning, after one more step.
    #[test]
    fn a_warning_is_asked_about_before_it_is_saved() {
        let st = Settings::default();
        let mut km = crate::keymap::build(&st);
        let key = match os() {
            clipcraft_keymap::Os::Mac => chord("Cmd+H"),
            clipcraft_keymap::Os::Windows => chord("Alt+Space"),
            clipcraft_keymap::Os::Linux => chord("Alt+F2"),
        };
        let mut p = ask(hear(&mut km, vec![], "global.secrets", None, key, 1));
        assert!(p.report.clashes.is_empty() && !p.report.advice.is_empty());
        assert!(!km.is_changed("global.secrets"));
        p.choice = None;
        let change = resolve(&mut km, &p).unwrap();
        assert_eq!(km.chords("global.secrets"), [key]);
        assert!(!change.is_empty());
    }

    /// "Restore default" finds its keys taken by another action: it asks, and taking them
    /// back gives the whole default back in one change, leaving the other without them.
    #[test]
    fn restoring_a_default_that_another_action_has_asks_first() {
        let st = Settings::default();
        let mut km = crate::keymap::build(&st);
        let default = km.chords("window.tab_1")[0];
        km.take("window.pause", Some(0), default);
        assert!(km.chords("window.tab_1").is_empty());
        assert_eq!(km.chords("window.pause"), [default]);
        let report = km.uses("window.tab_1", &default);
        assert_eq!(report.clashes.len(), 1);
        let mut p = Pending {
            id: "window.tab_1",
            index: None,
            chord: default,
            report,
            choice: Some(Choice::Take),
            can_swap: false,
            restoring: true,
            generation: 1,
        };
        let change = resolve(&mut km, &p).unwrap();
        assert_eq!(km.chords("window.tab_1"), [default]);
        assert!(
            !km.is_changed("window.tab_1"),
            "the default is not a change"
        );
        assert!(km.chords("window.pause").is_empty());
        km.revert(&change);
        assert!(km.chords("window.tab_1").is_empty());
        assert_eq!(km.chords("window.pause"), [default]);
        p.choice = None;
        assert!(resolve(&mut km, &p).is_none());
    }

    // ---- the page, with keys

    fn frame(ctx: &egui::Context, app: &mut ShelfApp, t: f64, events: Vec<Event>) {
        let mut f = eframe::Frame::_new_kittest();
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1400.0))),
                time: Some(t),
                events,
                ..RawInput::default()
            },
            |ui| eframe::App::ui(app, ui, &mut f),
        );
        out.textures_delta.clear();
    }

    fn press(c: &Chord) -> Event {
        let (key, modifiers) = {
            let key = crate::keymap::tests::egui_key(c.key.name()).unwrap();
            (key, crate::keymap::tests::egui_mods(c))
        };
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// Recording on the page: a free key is saved, a clash is asked about and Cancel (which has
    /// the focus) changes nothing, Esc ends the recording, and a refused key is said while the
    /// box goes on listening.
    #[test]
    fn recording_a_key_on_the_page() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = crate::app::tests::test_app(&ctx);
        app.tab = Tab::Settings;
        app.settings.section = super::super::Section::Shortcuts;
        let mut t = 1.0;
        let mut next = |app: &mut ShelfApp, events: Vec<Event>| {
            t += 0.1;
            frame(&ctx, app, t, events);
        };
        next(&mut app, vec![]);
        let pause = crate::keymap::current().chords("window.pause")[0];

        // A free key.
        app.recorder.key = Some(RecKey::Keymap("window.pause", 0));
        app.recorder.alive = true;
        next(&mut app, vec![]);
        next(&mut app, vec![press(&free())]);
        next(&mut app, vec![]);
        let km = crate::keymap::build(&app.store.lock().unwrap().settings);
        assert_eq!(km.chords("window.pause"), [free()]);
        assert!(app.recorder.key.is_none());

        // A clash: asked, not decided; Cancel changes nothing.
        app.recorder.key = Some(RecKey::Keymap("window.settings", 0));
        app.recorder.alive = true;
        next(&mut app, vec![]);
        let tab_two = km.chords("window.tab_2")[0];
        next(&mut app, vec![press(&tab_two)]);
        next(&mut app, vec![]);
        assert!(app.keys.editor.pending.is_some(), "the question is open");
        let st = app.store.lock().unwrap().settings.clone();
        assert_eq!(
            crate::keymap::build(&st).chords("window.tab_2"),
            [tab_two],
            "nothing was taken"
        );
        app.keys.editor.pending = None;

        // A refused key: said, and still listening.
        app.recorder.key = Some(RecKey::Keymap("window.settings", 0));
        app.recorder.alive = true;
        next(&mut app, vec![]);
        let paste = if crate::keymap::os() == clipcraft_keymap::Os::Mac {
            chord("Cmd+V")
        } else {
            chord("Ctrl+V")
        };
        next(&mut app, vec![press(&paste)]);
        next(&mut app, vec![]);
        assert!(app.recorder.refused.is_some());
        assert!(app.recorder.key.is_some(), "it goes on listening");
        // Esc ends it with nothing changed.
        next(
            &mut app,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        next(&mut app, vec![]);
        assert!(app.recorder.key.is_none());
        let st = app.store.lock().unwrap().settings.clone();
        assert_eq!(
            crate::keymap::build(&st).chords("window.settings"),
            crate::keymap::build(&st).default_chords("window.settings")
        );
        let _ = pause;
    }

    /// Only a row of this page hears any chord: after recording here, the box for a folder's
    /// global shortcut still refuses a plain letter (it would be taken from every app).
    #[test]
    fn the_other_recorders_keep_the_global_rules_after_this_page() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = crate::app::tests::test_app(&ctx);
        app.tab = Tab::Settings;
        app.settings.section = super::super::Section::Shortcuts;
        let mut t = 1.0;
        let mut next = |app: &mut ShelfApp, events: Vec<Event>| {
            t += 0.1;
            frame(&ctx, app, t, events);
        };
        next(&mut app, vec![]);
        app.recorder.key = Some(RecKey::Keymap("window.pause", 0));
        app.recorder.alive = true;
        next(&mut app, vec![]);
        next(&mut app, vec![]);
        app.recorder.key = Some(RecKey::Folder(1));
        app.recorder.alive = true;
        next(&mut app, vec![press(&chord("K"))]);
        assert_eq!(
            app.recorder.recorded, None,
            "a plain K is not a global shortcut"
        );
        assert!(app.recorder.refused.is_some());
    }

    /// A changed key is the one the window answers to, and the old one no longer is.
    #[test]
    fn a_remapped_key_works_in_the_window_and_the_old_one_does_not() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = crate::app::tests::test_app(&ctx);
        app.tab = Tab::History;
        let mut t = 1.0;
        let mut next = |app: &mut ShelfApp, events: Vec<Event>| {
            t += 0.1;
            frame(&ctx, app, t, events);
        };
        next(&mut app, vec![]);
        let mut st = app.store.lock().unwrap().settings.clone();
        let mut km = crate::keymap::build(&st);
        let old = km.chords("window.tab_3")[0];
        let new = chord("Ctrl+Alt+Shift+J");
        let change = km.set("window.tab_3", vec![new]);
        write_back(&mut st, &km, &change);
        app.store.lock().unwrap().settings = st;
        next(&mut app, vec![]);
        next(&mut app, vec![press(&old)]);
        assert_eq!(app.tab, Tab::History, "the old key does nothing");
        next(&mut app, vec![press(&new)]);
        assert_eq!(app.tab, Tab::Secrets, "the new one goes to the third tab");
    }

    /// The page open on Shortcuts, with a frame helper that counts time.
    fn page() -> (egui::Context, ShelfApp) {
        let ctx = crate::theme::a11y_check::context();
        let mut app = crate::app::tests::test_app(&ctx);
        app.tab = Tab::Settings;
        app.settings.section = super::super::Section::Shortcuts;
        frame(&ctx, &mut app, 1.0, vec![]);
        (ctx, app)
    }

    /// Everything the page says to a screen reader or shows as text, in one string.
    fn page_text(ctx: &egui::Context, app: &mut ShelfApp, t: f64) -> String {
        let mut f = eframe::Frame::_new_kittest();
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 4000.0))),
                time: Some(t),
                events: vec![],
                ..RawInput::default()
            },
            |ui| eframe::App::ui(app, ui, &mut f),
        );
        out.textures_delta.clear();
        let nodes = out
            .platform_output
            .accesskit_update
            .take()
            .map(|u| u.nodes)
            .unwrap_or_default();
        nodes
            .iter()
            .flat_map(|(_, n)| [n.label(), n.value()])
            .flatten()
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// "Find by keys": the next chord pressed is looked up, not saved, and the page lists what
    /// has it; a key nothing has is free. ⌘Z takes back the last change; the fixed keys are
    /// listed with their reasons.
    #[test]
    fn find_by_keys_undo_and_the_fixed_list() {
        let (ctx, mut app) = page();
        crate::i18n::set_language(crate::i18n::Language::English);
        let mut t = 2.0;
        let mut next = |app: &mut ShelfApp, events: Vec<Event>| {
            t += 0.1;
            frame(&ctx, app, t, events);
        };
        // Find: ⌘P is History's pin and the pop-up's, and Secrets' own pin.
        app.recorder.key = Some(RecKey::Find);
        app.recorder.alive = true;
        next(&mut app, vec![]);
        let pin = crate::keymap::current().chords("history.pin")[0];
        next(&mut app, vec![press(&pin)]);
        next(&mut app, vec![]);
        assert_eq!(
            app.keys.editor.find,
            Some(pin),
            "the chord is kept for the search"
        );
        assert!(app.recorder.key.is_none(), "and it stops listening");
        let st = app.store.lock().unwrap().settings.clone();
        assert!(st.keymap.is_empty(), "nothing is saved");
        let text = page_text(&ctx, &mut app, 3.5);
        assert!(text.contains("is used by 2 actions"), "{text}");
        assert!(text.contains("never work at the same time"), "{text}");
        // A key nothing has is free.
        app.keys.editor.find = Some(chord("Ctrl+Alt+Shift+F11"));
        let text = page_text(&ctx, &mut app, 3.6);
        assert!(text.contains("It is free."), "{text}");
        app.keys.editor.find = None;
        // The fixed keys and why.
        let text = page_text(&ctx, &mut app, 3.7);
        assert!(text.contains("Fixed shortcuts"), "{text}");
        assert!(text.contains("Esc always gets you out"), "{text}");
        // A change, then ⌘Z takes it back.
        app.recorder.key = Some(RecKey::Keymap("window.pause", 0));
        app.recorder.alive = true;
        next(&mut app, vec![]);
        next(&mut app, vec![press(&free())]);
        next(&mut app, vec![]);
        let km = crate::keymap::build(&app.store.lock().unwrap().settings);
        assert_eq!(km.chords("window.pause"), [free()]);
        assert_eq!(app.keys.editor.undo.len(), 1);
        let undo = crate::keymap::current().chords("window.undo_delete")[0];
        next(&mut app, vec![press(&undo)]);
        next(&mut app, vec![]);
        let km = crate::keymap::build(&app.store.lock().unwrap().settings);
        assert_eq!(
            km.chords("window.pause"),
            km.default_chords("window.pause"),
            "⌘Z put it back"
        );
        assert!(app.keys.editor.undo.is_empty());
    }

    /// "Restore this group" puts back a group's changed shortcuts and nothing else; the filter
    /// shows what is changed.
    #[test]
    fn restore_this_group_and_the_filter() {
        use super::super::keymap_page::Filter;
        let (ctx, mut app) = page();
        crate::i18n::set_language(crate::i18n::Language::English);
        {
            let mut s = app.store.lock().unwrap();
            crate::keymap::tests::remap_settings(
                &mut s.settings,
                &[
                    ("window.pause", "Mod+Alt+Shift+J"),
                    ("history.pin", "Mod+Alt+Shift+K"),
                ],
            );
        }
        frame(&ctx, &mut app, 2.0, vec![]);
        app.keys.editor.filter = Filter::Changed;
        let text = page_text(&ctx, &mut app, 2.1);
        assert!(
            text.contains("Pause or resume saving") && text.contains("Pin / unpin"),
            "{text}"
        );
        assert!(
            !text.contains("Previous tab"),
            "only what changed is shown: {text}"
        );
        // Restore the window's group: Pause is back, Pin stays changed.
        let mut km = crate::keymap::build(&app.store.lock().unwrap().settings);
        let change = km.restore(clipcraft_keymap::Which::Group(Scope::Window));
        assert_eq!(change.steps.len(), 1);
        write_back(&mut app.store.lock().unwrap().settings, &km, &change);
        let km = crate::keymap::build(&app.store.lock().unwrap().settings);
        assert!(!km.is_changed("window.pause") && km.is_changed("history.pin"));
    }

    /// ← and → move between the chips of a row.
    #[test]
    fn arrows_move_between_the_chips_of_a_row() {
        let (ctx, mut app) = page();
        let mut t = 2.0;
        // One frame; the label of the control that has the focus (what a screen reader says).
        let mut next = |app: &mut ShelfApp, events: Vec<Event>| -> (Option<egui::Id>, String) {
            t += 0.1;
            let mut f = eframe::Frame::_new_kittest();
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1400.0))),
                    time: Some(t),
                    events,
                    ..RawInput::default()
                },
                |ui| eframe::App::ui(app, ui, &mut f),
            );
            out.textures_delta.clear();
            let focused = ctx.memory(egui::Memory::focused);
            let label = focused
                .and_then(|id| {
                    out.platform_output.accesskit_update.take().and_then(|u| {
                        u.nodes
                            .iter()
                            .find(|(n, _)| *n == id.accesskit_id())
                            .and_then(|(_, n)| n.label().map(str::to_string))
                    })
                })
                .unwrap_or_default();
            (focused, label)
        };
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        next(&mut app, vec![]);
        // Tab until a chip of "Previous tab" has the focus.
        let mut first = None;
        for _ in 0..80 {
            let (id, label) = next(&mut app, vec![key(Key::Tab, Modifiers::NONE)]);
            if label.contains("Previous tab, shortcut") {
                first = id;
                break;
            }
        }
        let first = first.expect("Tab reaches the chips of Previous tab");
        // The row's own arrows take effect once the chip has had the focus for a frame.
        next(&mut app, vec![]);
        let (second, label) = next(&mut app, vec![key(Key::ArrowRight, Modifiers::NONE)]);
        assert_ne!(second, Some(first), "→ moved to the next chip");
        assert!(
            label.contains("Previous tab, shortcut"),
            "{label}: the row's second key"
        );
        next(&mut app, vec![]);
        let (back, _) = next(&mut app, vec![key(Key::ArrowLeft, Modifiers::NONE)]);
        assert_eq!(back, Some(first), "← moved back");
    }

    /// A global shortcut the system refused says so on its row, and "Test it" waits for the
    /// press and says it was heard, without doing what the shortcut does.
    #[test]
    fn a_global_shortcut_that_did_not_register_says_so_and_can_be_tested() {
        use crate::hotkeys::{HotAction, HotTarget};
        let (ctx, mut app) = page();
        crate::i18n::set_language(crate::i18n::Language::English);
        app.hotkeys
            .failed
            .push(HotTarget::Action(HotAction::History));
        let text = page_text(&ctx, &mut app, 2.0);
        assert!(
            text.contains("Not working: another app or the system has"),
            "{text}"
        );
        assert!(text.contains("1 shortcut is not working"), "{text}");
        // Test it: a press is heard, and the pop-up does not open.
        app.keys.editor.testing = Some(("global.history", false));
        app.on_global_hotkey(&ctx, Some(HotTarget::Action(HotAction::History)));
        assert_eq!(app.keys.editor.testing, Some(("global.history", true)));
        assert!(app.popup.open.is_none(), "a test only listens");
        let text = page_text(&ctx, &mut app, 2.1);
        assert!(text.contains("Heard it."), "{text}");
    }
}
