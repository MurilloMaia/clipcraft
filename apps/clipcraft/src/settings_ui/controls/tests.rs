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
