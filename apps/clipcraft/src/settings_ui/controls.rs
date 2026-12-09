//! Settings: the form lines and controls the sections share (layout, `row`, `group`, drop-downs,
//! number and text fields).

use crate::i18n::t;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, radio, segmented};
use eframe::egui::{self, Align, Layout, RichText, vec2};

// ------------------------------------------------------------------ layout (spec §6.4)

/// The label column of a settings row.
pub(super) const LABEL_W: f32 = 200.0;
/// The content column's widest.
pub(super) const COL_W: f32 = 600.0;
/// Below this much room beside the label column, labels go above their controls (#17).
pub(super) const STACK_BELOW: f32 = 240.0;

pub(crate) fn body_font(ui: &egui::Ui) -> egui::FontId {
    th::font_at(ui.ctx(), Step::Body, Weight::Regular)
}

/// A group's title: `Heading` Semi Bold, 24 below the group before it. Translated.
pub(crate) fn group(ui: &mut egui::Ui, title: &str) {
    let pal = th::pal(ui.ctx());
    ui.add_space(16.0);
    ui.label(
        RichText::new(t(title))
            .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    );
    ui.add_space(2.0);
}

/// A form line: the label in the 200-point column (wrapping when it is long, so the row grows
/// rather than clips), the controls beside it. In a narrow pane the label goes above. Translated.
pub(crate) fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let label = t(label);
    let pal = th::pal(ui.ctx());
    let font = body_font(ui);
    // The drop-downs and number fields on this line take its label as their accessible name.
    w::set_form_label(ui.ctx(), Some(label));
    if ui.available_width() < LABEL_W + STACK_BELOW {
        if !label.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(label).font(font).color(pal.text_primary)).wrap(),
            );
        }
        ui.vertical(add);
    } else {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(LABEL_W - ui.spacing().item_spacing.x, tok::CONTROL_H),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(LABEL_W - ui.spacing().item_spacing.x);
                    ui.add_space((tok::CONTROL_H - Step::Body.line_height()) / 2.0);
                    ui.add(
                        egui::Label::new(RichText::new(label).font(font).color(pal.text_primary))
                            .wrap(),
                    );
                },
            );
            ui.vertical(add);
        });
    }
    w::set_form_label(ui.ctx(), None);
}

/// What `add` draws (a row, a group, a button), named as a tour anchor (docs/specs/tours.md
/// §5.2) so a step can point at it; it scrolls into view when a step that points at it starts.
pub(crate) fn anchored<R>(
    ui: &mut egui::Ui,
    key: crate::tours::SettingKey,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let r = ui.scope(add);
    crate::tour_ui::register_rect_revealed(
        ui,
        crate::tour_ui::Anchor::SettingsRow(key),
        r.response.rect,
    );
    r.inner
}

/// Marks what was drawn since `top` (a `ui.cursor().top()` taken before it) as the tour anchor
/// of `key`: for a group whose body borrows too much to sit in [`anchored`]'s closure.
pub(crate) fn anchor_since(ui: &egui::Ui, key: crate::tours::SettingKey, top: f32) {
    let all = ui.min_rect();
    let bottom = ui.cursor().top().max(top);
    crate::tour_ui::register_rect_revealed(
        ui,
        crate::tour_ui::Anchor::SettingsRow(key),
        egui::Rect::from_min_max(egui::pos2(all.left(), top), egui::pos2(all.right(), bottom)),
    );
}

/// Controls named for a screen reader by `name` (translated), like a form line's: for a
/// drop-down under a group title rather than on a `row`.
pub(super) fn named<R>(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    w::set_form_label(ui.ctx(), Some(t(name)));
    let r = add(ui);
    w::set_form_label(ui.ctx(), None);
    r
}

/// Helper text: `Label` in `text_secondary`, wrapped. Translated.
pub(crate) fn note(ui: &mut egui::Ui, text: &str) {
    note_text(ui, t(text));
}

/// [`note`] for a sentence that is already translated and filled in (one with keys in it).
pub(crate) fn note_text(ui: &mut egui::Ui, text: &str) {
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

/// Controls that belong to the option above them, 26 in (under its label).
pub(super) fn nested<R>(
    ui: &mut egui::Ui,
    enabled: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.horizontal_top(|ui| {
        ui.add_space(26.0 - ui.spacing().item_spacing.x);
        ui.add_enabled_ui(enabled, |ui| ui.vertical(add).inner)
            .inner
    })
    .inner
}

/// A radio for one value of a setting. Translated.
pub(super) fn radio_pick<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, v: T, text: &str) {
    if radio(ui, *value == v, text, None).clicked() {
        *value = v;
    }
}

/// A drop-down (§4.5 select) of the given choices; the menu marks the current one. Option texts
/// are translated. Returns true when the value changed.
pub(super) fn pick<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
    width: f32,
) -> bool {
    pick_named(ui, None, value, options, width)
}

/// `pick` for a drop-down that is not on a form line: `name` is what a screen reader calls it.
pub(crate) fn pick_named<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    name: Option<&str>,
    value: &mut T,
    options: &[(T, &str)],
    width: f32,
) -> bool {
    // The menu is known by its choices (no two drop-downs of a page offer the same ones).
    let id = options
        .iter()
        .map(|(_, s)| *s)
        .collect::<Vec<_>>()
        .join("|");
    let current = options
        .iter()
        .find(|(v, _)| *v == *value)
        .map(|(_, s)| t(s))
        .unwrap_or("");
    let mut changed = false;
    let menu = |ui: &mut egui::Ui| {
        ui.set_min_width(width);
        for (v, s) in options {
            let flags = w::MenuFlags {
                checked: Some(*v == *value),
                ..Default::default()
            };
            if w::menu_item(ui, None, s, None, flags).clicked() && *v != *value {
                *value = *v;
                changed = true;
            }
        }
    };
    match name {
        Some(name) => w::select_named(ui, &id, Some(name), current, width, menu),
        None => w::select(ui, &id, current, width, menu),
    };
    changed
}

/// The choices of a numeric drop-down, plus the stored value when it is none of them (a
/// hand-edited file), so the drop-down never shows blank.
pub(super) fn with_current<T: PartialEq + Copy + PartialOrd>(choices: &[T], current: T) -> Vec<T> {
    let mut v = choices.to_vec();
    if !v.contains(&current) {
        v.push(current);
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    }
    v
}

/// `segmented` for a stored number: the option within `tol` of the value is the chosen one (none
/// when the stored value is in between; it is kept until another is picked). Translated.
pub(super) fn segmented_f32(
    ui: &mut egui::Ui,
    value: &mut f32,
    options: &[(f32, &str)],
    tol: f32,
) -> bool {
    let mut i = options
        .iter()
        .position(|(v, _)| (v - *value).abs() < tol)
        .unwrap_or(usize::MAX);
    let opts: Vec<(usize, &str)> = options
        .iter()
        .enumerate()
        .map(|(i, (_, s))| (i, *s))
        .collect();
    if segmented(ui, &mut i, &opts) && i < options.len() {
        *value = options[i].0;
        return true;
    }
    false
}

/// A number field (§4.5): 56 wide, then its unit in `Body` `text_secondary`. Translated unit.
pub(super) fn number(
    ui: &mut egui::Ui,
    v: &mut usize,
    range: std::ops::RangeInclusive<usize>,
    unit: &str,
) {
    ui.horizontal(|ui| {
        th::field_scope(ui, |ui| {
            ui.spacing_mut().interact_size.x = 56.0;
            w::name_control(ui.add(egui::DragValue::new(v).range(range)), None)
        });
        if !unit.is_empty() {
            unit_label(ui, t(unit));
        }
    });
}

pub(super) fn unit_label(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(body_font(ui))
            .color(pal.text_secondary),
    );
}

/// A number field for a setting that can remove items (history limit, age limit).
///
/// egui's `DragValue` writes every keystroke and every drag step straight into the value,
/// so typing "500" over "50" passes through 5, and the history would be trimmed to 5
/// before the second digit. Here the field edits a draft kept in egui's memory, and the
/// new value is returned only once it is committed: Enter, focus leaving the field, or
/// the end of a drag. Returns `None` while editing and when nothing changed.
pub(super) fn committed_number<T>(
    ui: &mut egui::Ui,
    salt: &str,
    current: T,
    range: std::ops::RangeInclusive<T>,
    suffix: &str,
) -> Option<T>
where
    T: egui::emath::Numeric + Send + Sync,
{
    let key = ui.scope_id().with(("committed-number", salt));
    let mut draft = ui.data(|d| d.get_temp::<T>(key)).unwrap_or(current);
    let resp = th::field_scope(ui, |ui| {
        ui.spacing_mut().interact_size.x = 56.0;
        w::name_control(
            ui.add(
                egui::DragValue::new(&mut draft)
                    .range(range)
                    .suffix(suffix)
                    .update_while_editing(false),
            ),
            None,
        )
    });
    if resp.dragged() || resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, draft));
        None
    } else {
        ui.data_mut(|d| d.remove::<T>(key));
        (draft != current).then_some(draft)
    }
}

/// A one-line text field in the Slate box (§4.5), with a `danger` edge when `error`.
pub(super) fn text_field(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    error: bool,
    mono: bool,
) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let font = if mono {
        th::font_at(ui.ctx(), Step::Mono, Weight::Regular)
    } else {
        body_font(ui)
    };
    let inner = w::field_frame(&pal, error).show(ui, |ui| {
        ui.set_width(width - 16.0);
        ui.add(
            egui::TextEdit::singleline(text)
                .frame(egui::Frame::NONE)
                .min_size(vec2(0.0, tok::CONTROL_H))
                .align(egui::Align2::LEFT_CENTER)
                .hint_text(hint)
                .desired_width(width - 16.0)
                .font(font),
        )
    });
    if th::shows_focus(&inner.inner) {
        th::paint_focus_ring(ui.painter(), inner.response.rect, th::control_radius());
    }
    inner.inner
}

/// A dialog's body text: `Body` in `text_secondary`, wrapped.
pub(crate) fn dialog_body(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(body_font(ui))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

    /// Drives one number field in a headless egui context, frame by frame.
    struct Field {
        ctx: egui::Context,
        /// The stored setting.
        value: usize,
        /// `true`: the plain egui `DragValue` the settings used before (to show the bug).
        plain: bool,
        rect: Rect,
        commits: Vec<usize>,
    }

    impl Field {
        fn new(value: usize, plain: bool) -> Self {
            let mut f = Field {
                ctx: egui::Context::default(),
                value,
                plain,
                rect: Rect::NOTHING,
                commits: Vec::new(),
            };
            f.frame(vec![]);
            f
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))),
                events,
                ..Default::default()
            };
            let plain = self.plain;
            let value = &mut self.value;
            let mut rect = Rect::NOTHING;
            let mut commit = None;
            self.ctx
                .run_ui(input, |ui| {
                    rect = ui
                        .horizontal(|ui| {
                            if plain {
                                crate::theme::field_scope(ui, |ui| {
                                    ui.add(egui::DragValue::new(&mut *value).range(5..=10_000))
                                });
                            } else {
                                commit = committed_number(ui, "test", *value, 5..=10_000, "");
                            }
                        })
                        .response
                        .rect;
                })
                .drop_without_applying_deltas();
            self.rect = rect;
            if let Some(v) = commit {
                self.value = v;
                self.commits.push(v);
            }
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }

        fn click(&mut self) {
            let c = self.rect.center();
            self.frame(vec![Event::PointerMoved(c)]);
            self.button(c, true);
            self.button(c, false);
            self.frame(vec![]); // now in text-edit mode, with the text selected
        }

        fn type_text(&mut self, s: &str) {
            for ch in s.chars() {
                self.frame(vec![Event::Text(ch.to_string())]);
            }
        }

        fn enter(&mut self) {
            let key = |pressed| Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![key(true)]);
            self.frame(vec![key(false)]);
            self.frame(vec![]);
        }

        /// Press and drag to the left by `dx` points, in steps, without releasing.
        fn drag_left(&mut self, dx: f32) -> Pos2 {
            let mut p = self.rect.center();
            self.frame(vec![Event::PointerMoved(p)]);
            self.button(p, true);
            for _ in 0..10 {
                p.x -= dx / 10.0;
                self.frame(vec![Event::PointerMoved(p)]);
            }
            p
        }
    }

    /// The bug in #1: typing 500 over 50 passes through 5, and egui stores every step
    /// (the settings screen then trimmed the history to it).
    #[test]
    fn plain_drag_value_applies_each_keystroke() {
        let mut f = Field::new(50, true);
        f.click();
        f.type_text("5");
        assert_eq!(f.value, 5, "egui applies the partial value while typing");
        f.type_text("00");
        assert_eq!(f.value, 500);
    }

    #[test]
    fn typing_commits_only_on_enter() {
        let mut f = Field::new(50, false);
        f.click();
        f.type_text("5");
        assert_eq!(f.value, 50);
        f.type_text("00");
        assert_eq!(f.value, 50);
        assert!(f.commits.is_empty());
        f.enter();
        assert_eq!(f.value, 500);
        assert_eq!(f.commits, vec![500]);
    }

    #[test]
    fn plain_drag_value_applies_while_dragging() {
        let mut f = Field::new(50, true);
        let p = f.drag_left(100.0);
        assert!(f.value < 50, "egui changes the value mid-drag");
        f.button(p, false);
    }

    #[test]
    fn dragging_commits_only_on_release() {
        let mut f = Field::new(50, false);
        let p = f.drag_left(100.0);
        assert_eq!(f.value, 50);
        assert!(f.commits.is_empty());
        f.button(p, false);
        f.frame(vec![]);
        assert_eq!(f.commits.len(), 1, "one commit, when the drag ends");
        assert!(f.value < 50);
    }
}
