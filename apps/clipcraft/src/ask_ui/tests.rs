use super::*;
use crate::app::How;
use crate::app::tests::test_app;
use crate::sync::LockExt;
use eframe::egui::{Key, Modifiers};

fn setup(contents: &[&str]) -> (egui::Context, ShelfApp, Vec<u64>) {
    let ctx = crate::theme::tests::a11y_check::context();
    let app = test_app(&ctx);
    let ids = {
        let mut s = app.store.lock_or_recover();
        contents
            .iter()
            .map(|c| s.add_text_snippet(None, "Snippet", c))
            .collect()
    };
    (ctx, app, ids)
}

/// One frame with `key` pressed, the sheet reading its keys in it.
fn press(ctx: &egui::Context, app: &mut ShelfApp, key: Key, mods: Modifiers) {
    let mut input = egui::RawInput::default();
    input.events.push(egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: mods,
    });
    let mut out = ctx.run_ui(input, |ui| app.ask_keys(ui.ctx()));
    out.textures_delta.clear();
}

fn type_in(app: &mut ShelfApp, field: usize, text: &str) {
    app.dialogs.ask.as_mut().unwrap().values[field] = text.to_string();
}

#[test]
fn a_snippet_without_fields_does_not_ask() {
    let (ctx, mut app, ids) = setup(&["Hi {date} {cursor}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    assert!(!app.ask_open());
    let text = app.clipboard.last_text.clone().unwrap();
    assert!(text.starts_with("Hi 20") && !text.contains('{'), "{text}");
}

#[test]
fn a_snippet_with_fields_asks_first_and_copies_nothing() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}, {ask:Name} from {ask:City}"]);
    let writes = app.clipboard.writes;
    app.use_snippet_id(&ctx, ids[0], false);
    assert!(app.ask_open());
    assert_eq!(
        app.dialogs.ask.as_ref().unwrap().labels,
        vec!["Name".to_string(), "City".to_string()],
        "a label is one field"
    );
    assert_eq!(app.clipboard.writes, writes, "nothing is copied yet");
}

#[test]
fn filling_in_copies_the_snippet_with_the_answers() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}, {ask:Name} from {ask:City}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    type_in(&mut app, 0, "Zoë");
    type_in(&mut app, 1, "São Paulo");
    app.ask_finish(&ctx);
    assert!(!app.ask_open());
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("Hi Zoë, Zoë from São Paulo")
    );
}

#[test]
fn esc_cancels_with_nothing_pasted() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    let writes = app.clipboard.writes;
    app.use_snippet_id(&ctx, ids[0], true);
    type_in(&mut app, 0, "typed");
    press(&ctx, &mut app, Key::Escape, Modifiers::NONE);
    assert!(!app.ask_open());
    assert_eq!(app.clipboard.writes, writes);
}

#[test]
fn enter_in_the_last_field_fills_in_and_in_another_goes_on() {
    let (ctx, mut app, ids) = setup(&["{ask:A}+{ask:B}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    type_in(&mut app, 0, "1");
    type_in(&mut app, 1, "2");
    ctx.memory_mut(|m| m.request_focus(field_id(0)));
    press(&ctx, &mut app, Key::Enter, Modifiers::NONE);
    assert!(app.ask_open(), "the first field only moves on");
    assert!(ctx.memory(|m| m.has_focus(field_id(1))));
    press(&ctx, &mut app, Key::Enter, Modifiers::NONE);
    assert!(!app.ask_open());
    assert_eq!(app.clipboard.last_text.as_deref(), Some("1+2"));
}

#[test]
fn command_enter_fills_in_from_any_field() {
    let (ctx, mut app, ids) = setup(&["{ask:A}+{ask:B}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    type_in(&mut app, 0, "1");
    ctx.memory_mut(|m| m.request_focus(field_id(0)));
    press(&ctx, &mut app, Key::Enter, Modifiers::COMMAND);
    assert!(!app.ask_open());
    assert_eq!(app.clipboard.last_text.as_deref(), Some("1+"));
}

#[test]
fn several_snippets_ask_once_for_the_same_label() {
    let (ctx, mut app, ids) = setup(&[
        "Dear {ask:Name},",
        "{ask:Name} {cursor}{ask:Topic}",
        "plain",
    ]);
    app.use_snippets_joined(&ctx, &ids, How::CopyOnly);
    assert_eq!(
        app.dialogs.ask.as_ref().unwrap().labels,
        vec!["Name".to_string(), "Topic".to_string()]
    );
    type_in(&mut app, 0, "Ana");
    type_in(&mut app, 1, "rent");
    app.ask_finish(&ctx);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("Dear Ana,\nAna rent\nplain")
    );
}

/// The sheet draws, in every theme, and nothing in it is a small target.
#[test]
fn the_sheet_draws() {
    let (ctx, mut app, ids) = setup(&["{ask:Client} {ask:Project}"]);
    app.use_snippet_id(&ctx, ids[0], true);
    for _ in 0..3 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.ask_ui(ui.ctx()));
        out.textures_delta.clear();
    }
    assert!(app.ask_open());
}

/// #366: the sheet's fill-in key is the keymap's: given another key it fills in there, and
/// ⌘⏎ no longer does.
#[test]
fn a_remapped_fill_in_key_works_and_command_enter_does_not() {
    use crate::keymap::tests::{chord_press, remap};
    let _moved = remap(&[("sheet.save", "Mod+Alt+J")]);
    let (ctx, mut app, ids) = setup(&["{ask:A}+{ask:B}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    type_in(&mut app, 0, "1");
    ctx.memory_mut(|m| m.request_focus(field_id(0)));
    press(&ctx, &mut app, Key::Enter, Modifiers::COMMAND);
    assert!(app.ask_open(), "the old key does nothing");
    let (key, mods) = chord_press("Mod+Alt+J");
    press(&ctx, &mut app, key, mods);
    assert!(!app.ask_open());
    assert_eq!(app.clipboard.last_text.as_deref(), Some("1+"));
}
