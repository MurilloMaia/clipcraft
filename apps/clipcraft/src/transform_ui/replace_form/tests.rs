use super::*;
use crate::app::tests::test_app;
use crate::toast::ToastKind;
use eframe::egui::{Key, Modifiers};

fn add(app: &mut ShelfApp, text: &str) -> u64 {
    let mut s = app.store.lock_or_recover();
    s.add_text(text.to_string());
    s.clips[0].id
}

fn press(app: &mut ShelfApp, ctx: &egui::Context, k: Key, modifiers: Modifiers) {
    let input = egui::RawInput {
        events: vec![egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    };
    run(app, ctx, input);
}

/// One frame through the key handlers.
fn run(app: &mut ShelfApp, ctx: &egui::Context, input: egui::RawInput) {
    let mut out = ctx.run_ui(input, |ui| {
        app.transform_keys(ui.ctx());
        app.replace_keys(ui.ctx());
    });
    out.textures_delta.clear();
}

fn set(app: &mut ShelfApp, find: &str, with: &str, regex: bool) {
    let Some(form) = app.dialogs.replace.as_mut() else {
        panic!("the form is not open");
    };
    form.spec = Replace {
        find: find.into(),
        with: with.into(),
        regex,
    };
}

/// Choosing "Search and replace…" asks first: nothing is pasted until the form is answered.
#[test]
fn choosing_it_opens_the_form_and_pastes_nothing_yet() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "a,b,c");
    app.clipboard.last_text = None;
    app.use_transformed(&ctx, &Target::Clips(vec![id]), Transform::SearchReplace);
    assert!(app.dialogs.replace.is_some());
    assert_eq!(app.clipboard.last_text, None);
    // The window's own keys and the pop-up's are left alone while it is open.
    assert!(app.ask_open());
}

/// The chooser's letter does the same, and the form takes the chooser's place.
#[test]
fn the_letter_r_opens_the_form_from_the_chooser() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "a,b,c");
    app.dialogs.transform = Some(Target::Clips(vec![id]));
    press(&mut app, &ctx, Key::R, Modifiers::NONE);
    assert_eq!(app.dialogs.transform, None);
    assert!(app.dialogs.replace.is_some());
}

/// Enter pastes the replaced text, the item stays as it was, and the pair is kept.
#[test]
fn enter_pastes_the_replaced_text_and_remembers_the_pair() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "a,b,c");
    app.open_replace_form(Target::Clips(vec![id]));
    set(&mut app, ",", " | ", false);
    // Enter counts in a field only: draw the form, which puts the caret in "Find".
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.replace_form_ui(ui.ctx());
        });
        out.textures_delta.clear();
    }
    assert!(ctx.memory(|m| m.has_focus(find_id())));
    app.clipboard.last_text = None;
    press(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert!(app.dialogs.replace.is_none());
    assert_eq!(app.clipboard.last_text.as_deref(), Some("a | b | c"));
    let s = app.store.lock_or_recover();
    assert_eq!(s.clips[0].text(), Some("a,b,c"));
    assert_eq!(s.settings.last_transform, Some(Transform::SearchReplace));
    drop(s);
    let kept = app.dialogs.last_replace.clone().unwrap();
    assert_eq!((kept.find.as_str(), kept.with.as_str()), (",", " | "));
    // Session only: nothing of the pair is in what is written to settings.json.
    let saved = serde_json::to_string(&app.store.lock_or_recover().settings).unwrap();
    assert!(
        !saved.contains("last_replace") && !saved.contains(" | "),
        "{saved}"
    );
}

/// The pair used last is in the form the next time (within the session).
#[test]
fn the_form_opens_with_the_last_pair() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "x");
    app.dialogs.last_replace = Some(Replace {
        find: "(a)".into(),
        with: "$1$1".into(),
        regex: true,
    });
    app.open_replace_form(Target::Clips(vec![id]));
    let form = app.dialogs.replace.as_ref().unwrap();
    assert_eq!(form.spec.find, "(a)");
    assert!(form.spec.regex);
}

/// Esc closes it with nothing pasted and nothing remembered.
#[test]
fn esc_cancels() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "a,b");
    app.open_replace_form(Target::Clips(vec![id]));
    set(&mut app, ",", ";", false);
    app.clipboard.last_text = None;
    press(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(app.dialogs.replace.is_none());
    assert_eq!(app.clipboard.last_text, None);
    assert_eq!(app.dialogs.last_replace, None);
}

/// Several items are joined, then the pair acts on the whole text (a regex too, with a group).
#[test]
fn several_items_are_joined_before_the_replacement() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let a = add(&mut app, "name: Ana");
    let b = add(&mut app, "name: Rui");
    app.open_replace_form(Target::Clips(vec![a, b]));
    set(&mut app, r"name: (\w+)", "$1 is here", true);
    app.clipboard.last_text = None;
    press(&mut app, &ctx, Key::Enter, Modifiers::COMMAND);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("Ana is here\nRui is here")
    );
}

/// A pattern that is not valid pastes nothing and keeps the form open for the fix.
#[test]
fn an_invalid_pattern_pastes_nothing() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "a(b");
    app.open_replace_form(Target::Clips(vec![id]));
    set(&mut app, "(", "x", true);
    app.clipboard.last_text = None;
    press(&mut app, &ctx, Key::Enter, Modifiers::COMMAND);
    assert!(app.dialogs.replace.is_some());
    assert_eq!(app.clipboard.last_text, None);
    assert_eq!(app.dialogs.last_replace, None);
    // The preview says why, and the same text is fine as a plain search.
    let form = app.dialogs.replace.as_mut().unwrap();
    assert!(matches!(
        form.result(),
        Err(TransformError::InvalidPattern { .. })
    ));
    form.spec.regex = false;
    assert_eq!(form.result().as_deref(), Ok("axb"));
}

/// Hidden items are left out of what is replaced, as for every transform.
#[test]
fn hidden_items_are_not_in_the_preview_or_the_paste() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let a = add(&mut app, "public a");
    let b = add(&mut app, "hidden a");
    app.store.lock_or_recover().set_clip_temporary(b, true);
    app.open_replace_form(Target::Clips(vec![a, b]));
    assert_eq!(app.dialogs.replace.as_ref().unwrap().source, "public a");
    set(&mut app, "a", "X", false);
    app.clipboard.last_text = None;
    press(&mut app, &ctx, Key::Enter, Modifiers::COMMAND);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("public X"));
}

/// The preview follows the pair and is made again only when the pair changes.
#[test]
fn the_preview_is_the_result_for_the_current_pair() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "one two\nthree");
    app.open_replace_form(Target::Clips(vec![id]));
    let form = app.dialogs.replace.as_mut().unwrap();
    // Nothing to find: the text as it is.
    assert_eq!(form.result().as_deref(), Ok("one two\nthree"));
    form.spec.find = "t".into();
    form.spec.with = "T".into();
    assert_eq!(form.result().as_deref(), Ok("one Two\nThree"));
}

/// A decode of what is not encoded pastes nothing, says so, and does not become "last used".
#[test]
fn a_failed_decode_pastes_nothing_and_says_so() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "this is not base64!");
    app.store.lock_or_recover().settings.last_transform = Some(Transform::Upper);
    app.clipboard.last_text = Some("before".into());
    app.use_transformed(&ctx, &Target::Clips(vec![id]), Transform::Base64Decode);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("before"));
    let toast = app.toasts.current.clone().unwrap();
    assert_eq!(toast.kind, ToastKind::Error);
    assert!(toast.msg.contains("Base64"), "{}", toast.msg);
    assert_eq!(
        app.store.lock_or_recover().settings.last_transform,
        Some(Transform::Upper)
    );
}

/// The same for a URL decode and for bytes that are not text.
#[test]
fn a_decode_that_gives_no_text_pastes_nothing() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    for (text, tr) in [
        ("100% sure", Transform::UrlDecode),
        ("%FF%FE", Transform::UrlDecode),
        ("//4=", Transform::Base64Decode),
    ] {
        let id = add(&mut app, text);
        app.clipboard.last_text = Some("before".into());
        app.toasts.current = None;
        app.use_transformed(&ctx, &Target::Clips(vec![id]), tr);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("before"), "{text}");
        assert!(app.toasts.current.is_some(), "{text}");
    }
}

/// The converters paste, several items joined first.
#[test]
fn a_converter_pastes_the_converted_text() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "Olá mundo");
    app.use_transformed(&ctx, &Target::Clips(vec![id]), Transform::UrlEncode);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Ol%C3%A1%20mundo"));
    app.use_transformed(&ctx, &Target::Clips(vec![id]), Transform::Base64Encode);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("T2zDoSBtdW5kbw=="));
    assert_eq!(
        app.store.lock_or_recover().settings.last_transform,
        Some(Transform::Base64Encode)
    );
}

/// The preview is a few lines of the result, cut with "…", and never empty.
#[test]
fn the_preview_shows_the_first_lines_only() {
    assert_eq!(preview_text("a\nb"), "a\nb");
    assert_eq!(preview_text(""), " ");
    let many = (1..=9)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(preview_text(&many), "1\n2\n3\n4\n5…");
    let long = "x".repeat(PREVIEW_CHARS_SHOWN * 2);
    let shown = preview_text(&long);
    assert_eq!(shown.chars().count(), PREVIEW_CHARS_SHOWN + 1);
    assert!(shown.ends_with('…'));
    // Exactly as long as it may be: nothing is cut.
    let exact = "y".repeat(PREVIEW_CHARS_SHOWN);
    assert_eq!(preview_text(&exact), exact);
}
