use super::super::*;
use crate::app::tests::test_app;
use clipcraft_model::Rich;

fn press(app: &mut ShelfApp, ctx: &egui::Context, k: Key) {
    let input = egui::RawInput {
        events: vec![egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| app.transform_keys(ui.ctx()));
    out.textures_delta.clear();
}

/// In "Paste as", P pastes the text only and F with its formatting, for the one item that
/// kept some; the keys do nothing for an item without, and Enter still takes a transform.
#[test]
fn the_chooser_offers_plain_text_and_formatting_for_a_formatted_item() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let (rich, plain) = {
        let mut s = app.store.lock_or_recover();
        s.add_text("no formatting".into());
        let plain = s.clips[0].id;
        s.add_text_rich(
            "Hi there".into(),
            false,
            Rich::new(Some("<b>Hi</b> there".into()), None),
        );
        (s.clips[0].id, plain)
    };
    assert_eq!(
        app.formatted_clip_of(&Target::Clips(vec![rich])),
        Some(rich)
    );
    assert_eq!(app.formatted_clip_of(&Target::Clips(vec![plain])), None);
    assert_eq!(
        app.formatted_clip_of(&Target::Clips(vec![rich, plain])),
        None
    );
    assert_eq!(app.formatted_clip_of(&Target::Snippets(vec![rich])), None);

    app.dialogs.transform = Some(Target::Clips(vec![rich]));
    app.clipboard.last_text = None;
    app.clipboard.last_rich = None;
    press(&mut app, &ctx, Key::P);
    assert_eq!(app.dialogs.transform, None);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi there"));
    assert!(app.clipboard.last_rich.is_none());

    app.dialogs.transform = Some(Target::Clips(vec![rich]));
    press(&mut app, &ctx, Key::F);
    assert!(app.clipboard.last_rich.is_some());

    // Not offered: the letters do nothing and the chooser stays open.
    app.dialogs.transform = Some(Target::Clips(vec![plain]));
    app.clipboard.last_text = None;
    press(&mut app, &ctx, Key::F);
    assert_eq!(app.clipboard.last_text, None);
    assert!(app.dialogs.transform.is_some());
}
