//! Small controls the Snippets and Secrets screens share: the search box, the wrapped
//! checkbox, the Delete button, the hairline, the in-place confirmation and the pick badge.

use crate::icons::Icon;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, Kind};
use eframe::egui::{self, Align2, CornerRadius, Margin, Rect, RichText, Sense, Stroke, pos2, vec2};

/// A search field (spec §4.5) with its own id, so the list keys still work from it (#34): a
/// leading search icon in `text_tertiary`, the text, `hint` (shown as given) while it is empty.
pub(crate) fn search_box(
    ui: &mut egui::Ui,
    text: &mut String,
    id: egui::Id,
    hint: &str,
    width: f32,
) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let inner = w::field_frame(&pal, false).show(ui, |ui| {
        ui.set_width(width - 16.0);
        ui.set_height(tok::CONTROL_H);
        ui.horizontal_centered(|ui| {
            crate::icons::show(ui, Icon::Search, 16.0, pal.text_tertiary);
            let edit = egui::TextEdit::singleline(text)
                .id(id)
                .frame(egui::Frame::NONE)
                .min_size(vec2(0.0, tok::CONTROL_H))
                .align(Align2::LEFT_CENTER)
                .hint_text(hint)
                .desired_width(ui.available_width())
                .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular));
            ui.add(edit)
        })
        .inner
    });
    let r = inner.inner;
    if th::shows_focus(&r) {
        th::paint_focus_ring(ui.painter(), inner.response.rect, th::control_radius());
    }
    r
}

/// A checkbox (spec §4.6) whose label wraps onto more lines in a narrow pop-over. `text` is
/// shown as given.
pub(crate) fn wrapped_checkbox(ui: &mut egui::Ui, on: &mut bool, text: &str) -> egui::Response {
    let pal = th::pal(ui.ctx());
    let width = ui.available_width();
    let g = ui.painter().layout(
        text.to_string(),
        th::font_at(ui.ctx(), Step::Body, Weight::Regular),
        pal.text_primary,
        (width - 26.0).max(60.0),
    );
    let height = (g.size().y + 8.0).max(tok::CONTROL_H);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let hover = th::fade(
        ui.ctx(),
        resp.id.with("hover"),
        resp.hovered(),
        tok::MOTION_FAST,
    );
    let top = rect.center().y - g.size().y / 2.0;
    let first_line = g.rows.first().map_or(g.size().y, |r| r.rect().height());
    let check = Rect::from_center_size(
        pos2(rect.left() + 9.0, top + first_line / 2.0),
        vec2(tok::CHECK, tok::CHECK),
    );
    let p = ui.painter();
    if *on {
        p.rect_filled(check, CornerRadius::same(tok::R_BADGE), pal.accent_fill);
        let at = |x: f32, y: f32| check.center() + vec2(x, y);
        p.line(
            vec![at(-4.5, 0.2), at(-1.4, 3.3), at(4.6, -3.3)],
            Stroke::new(tok::STROKE_CHECK, pal.accent_on_fill),
        );
    } else {
        p.rect_filled(
            check,
            CornerRadius::same(tok::R_BADGE),
            th::lerp(pal.surface, pal.hover, hover),
        );
        p.rect_stroke(
            check,
            CornerRadius::same(tok::R_BADGE),
            Stroke::new(tok::STROKE_CHECK_OFF, pal.border_control),
            egui::StrokeKind::Inside,
        );
    }
    if pal.theme == th::ColorTheme::HighContrast && *on {
        p.rect_stroke(
            check,
            CornerRadius::same(tok::R_BADGE),
            Stroke::new(1.0, pal.border_control),
            egui::StrokeKind::Inside,
        );
    }
    p.galley(pos2(rect.left() + 26.0, top), g, pal.text_primary);
    th::accessible(
        ui,
        &resp,
        check,
        tok::R_BADGE,
        egui::Role::CheckBox,
        text,
        Some(*on),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Delete as a neutral icon button at the end of an action row (spec §4.1): `danger` on hover
/// and focus, and while its question is asked in place (`asking`). `name` is translated.
pub(crate) fn delete_button(ui: &mut egui::Ui, name: &str, asking: bool) -> egui::Response {
    let resp = w::icon_button_with(ui, Icon::Trash, name, false, true);
    if asking {
        let pal = th::pal(ui.ctx());
        let r = CornerRadius::same(th::control_radius());
        ui.painter().rect_filled(resp.rect, r, pal.surface);
        ui.painter().rect_stroke(
            resp.rect,
            r,
            Stroke::new(tok::STROKE_CONTROL, pal.danger),
            egui::StrokeKind::Inside,
        );
        crate::icons::paint_at(
            ui.painter(),
            Icon::Trash,
            resp.rect.center(),
            16.0,
            pal.danger,
        );
        if th::shows_focus(&resp) {
            th::paint_focus_ring(ui.painter(), resp.rect, th::control_radius());
        }
    }
    resp
}

/// A hairline across the column.
pub(crate) fn hairline(ui: &mut egui::Ui) {
    let pal = th::pal(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(
        r.x_range(),
        r.center().y,
        Stroke::new(1.0, pal.border_subtle),
    );
}

/// What an in-place confirmation answered this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    Waiting,
    Cancel,
    Confirm,
}

/// An in-place confirmation (spec §6.2, §6.3; `02-07`, `02-10`, `03-03`): a `danger_bg` card with
/// the warning icon and the question on its own line, then Cancel and the Danger-fill confirm in
/// this system's order. Cancel is the safe default and takes the focus; Esc cancels. `question`
/// and `confirm` are shown as given (pass them through `t`).
pub(crate) fn confirm_in_place(
    ui: &mut egui::Ui,
    id: egui::Id,
    question: &str,
    confirm: &str,
) -> Answer {
    let pal = th::pal(ui.ctx());
    let mut answer = Answer::Waiting;
    let hc = pal.theme == th::ColorTheme::HighContrast;
    egui::Frame::new()
        .fill(pal.danger_bg)
        .stroke(if hc {
            Stroke::new(1.0, pal.danger)
        } else {
            Stroke::NONE
        })
        .corner_radius(CornerRadius::same(tok::R_CARD))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                crate::icons::show(ui, Icon::Warning, 16.0, pal.danger);
                let q = ui.add(
                    egui::Label::new(
                        RichText::new(question)
                            .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
                q.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Alert, true, question));
            });
            ui.add_space(4.0);
            let b = w::dialog_buttons(ui, "Cancel", confirm, Kind::DangerFill, None);
            crate::views::focus_once(ui, id, &b.cancel);
            if b.cancel.clicked() {
                answer = Answer::Cancel;
            }
            if b.confirm.clicked() {
                answer = Answer::Confirm;
            }
        });
    if answer == Answer::Waiting && ui.input(|i| crate::keymap::pressed_in(i, "dialog.cancel")) {
        answer = Answer::Cancel;
    }
    if answer != Answer::Waiting {
        crate::views::forget_focus(ui.ctx(), id);
    }
    answer
}

/// The number badge of a picked snippet: its place in the order it will be pasted.
pub(crate) fn paint_pick_badge(p: &egui::Painter, center: egui::Pos2, n: usize, pal: &th::Pal) {
    p.circle_filled(center, 10.0, pal.accent_fill);
    p.text(
        center,
        Align2::CENTER_CENTER,
        n.to_string(),
        egui::FontId::proportional(12.0),
        pal.accent_on_fill,
    );
}
