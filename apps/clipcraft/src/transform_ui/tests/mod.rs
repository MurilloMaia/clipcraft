mod rich;

use super::*;
use crate::app::tests::test_app;

fn key(k: Key, modifiers: Modifiers) -> egui::RawInput {
    egui::RawInput {
        events: vec![egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    }
}

fn add(app: &mut ShelfApp, text: &str) -> u64 {
    let mut s = app.store.lock_or_recover();
    s.add_text(text.to_string());
    s.clips[0].id
}

/// Run one frame with `input` through the key handler.
fn frame(app: &mut ShelfApp, ctx: &egui::Context, input: egui::RawInput) {
    let mut out = ctx.run_ui(input, |ui| app.transform_keys(ui.ctx()));
    out.textures_delta.clear();
}

/// The text goes to the clipboard changed and the item is as it was.
#[test]
fn a_transformed_paste_leaves_the_item_alone() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "  Olá\n\nmundo  ");
    app.clipboard.last_text = None;
    app.use_transformed(&ctx, &Target::Clips(vec![id]), Transform::OneLine);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Olá mundo"));
    let s = app.store.lock_or_recover();
    assert_eq!(s.clips[0].text(), Some("  Olá\n\nmundo  "));
    assert_eq!(s.settings.last_transform, Some(Transform::OneLine));
}

/// Several items are joined first, and the transform acts on the joined text.
#[test]
fn several_items_are_joined_before_the_transform() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let a = add(&mut app, "primeira");
    let b = add(&mut app, "segunda");
    app.clipboard.last_text = None;
    app.use_transformed(&ctx, &Target::Clips(vec![a, b]), Transform::Quoted);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("> primeira\n> segunda")
    );
}

/// A hidden item is left out; when nothing is left nothing is pasted.
#[test]
fn hidden_items_are_not_pasted_as_anything() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "segredo");
    app.store.lock_or_recover().set_clip_temporary(id, true);
    assert!(!app.can_paste_as(&Target::Clips(vec![id])));
    app.clipboard.last_text = None;
    app.use_transformed(&ctx, &Target::Clips(vec![id]), Transform::Upper);
    assert_eq!(app.clipboard.last_text, None);
    app.open_transform_chooser(&ctx, Target::Clips(vec![id]));
    assert_eq!(app.dialogs.transform, None);
}

/// Snippets: the text is changed and the snippet is as it was.
#[test]
fn a_snippet_is_pasted_as_another_text() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = {
        let mut s = app.store.lock_or_recover();
        let fid = s.new_id();
        let sid = s.new_id();
        s.folders.push(crate::store::Folder {
            id: fid,
            name: "F".into(),
            enabled: true,
            snippets: vec![crate::store::Snippet {
                id: sid,
                title: "t".into(),
                content: "straße\nmaria".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        sid
    };
    assert!(app.can_paste_as(&Target::Snippets(vec![id])));
    app.clipboard.last_text = None;
    app.use_transformed(&ctx, &Target::Snippets(vec![id]), Transform::Upper);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("STRASSE\nMARIA"));
    let s = app.store.lock_or_recover();
    assert_eq!(s.snippet(id).unwrap().1.content, "straße\nmaria");
}

/// With the chooser open a letter chooses, Enter takes the first (the last one used), and Esc
/// closes; the keys never get through to anything else.
#[test]
fn the_chooser_is_driven_by_letters() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "Hello World");
    let target = Target::Clips(vec![id]);

    app.dialogs.transform = Some(target.clone());
    app.clipboard.last_text = None;
    frame(&mut app, &ctx, key(Key::U, Modifiers::NONE));
    assert_eq!(app.dialogs.transform, None);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("HELLO WORLD"));

    // Upper was used last: it is first now, and Enter takes it.
    app.dialogs.transform = Some(target.clone());
    app.clipboard.last_text = None;
    frame(&mut app, &ctx, key(Key::Enter, Modifiers::NONE));
    assert_eq!(app.clipboard.last_text.as_deref(), Some("HELLO WORLD"));

    app.dialogs.transform = Some(target.clone());
    app.clipboard.last_text = None;
    frame(&mut app, &ctx, key(Key::Escape, Modifiers::NONE));
    assert_eq!(app.dialogs.transform, None);
    assert_eq!(app.clipboard.last_text, None);

    // A letter that is not a transform leaves it open.
    app.dialogs.transform = Some(target);
    frame(&mut app, &ctx, key(Key::Z, Modifiers::NONE));
    assert!(app.dialogs.transform.is_some());
}

/// ⇧⌘A opens the chooser for the selected History item.
#[test]
fn the_key_opens_the_chooser_for_the_selection() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let id = add(&mut app, "abc");
    app.tab = crate::app::Tab::History;
    app.history.selected = Some(id);
    let both = Modifiers::SHIFT | Modifiers::COMMAND;
    frame(&mut app, &ctx, key(Key::A, both));
    assert_eq!(app.dialogs.transform, Some(Target::Clips(vec![id])));
}

#[test]
fn letters_are_one_per_transform_and_are_keys() {
    let mut seen = std::collections::HashSet::new();
    for t in Transform::ALL {
        assert!(seen.insert(t.letter()), "{t:?} shares its letter");
        // Each letter is a key egui knows by name.
        assert!(egui::Key::from_name(&t.letter().to_string()).is_some());
    }
}
