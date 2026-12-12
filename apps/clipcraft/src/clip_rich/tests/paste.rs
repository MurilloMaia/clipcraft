use crate::app::tests::test_app;
use crate::app::{Format, How, Pick};
use crate::sync::LockExt as _;
use clipcraft_model::Rich;
use eframe::egui;

fn setup(paste_formatting: bool) -> (egui::Context, crate::app::ShelfApp, u64) {
    let ctx = egui::Context::default();
    let app = test_app(&ctx);
    let id = {
        let mut s = app.store.lock_or_recover();
        s.settings.paste_formatting = paste_formatting;
        s.settings.hide_after_use = false;
        s.add_text_rich(
            "Hello world".into(),
            false,
            Rich::new(
                Some("<b>Hello</b> world".into()),
                Some("{\\rtf1 {\\b Hello} world}".into()),
            ),
        );
        s.clips[0].id
    };
    (ctx, app, id)
}

fn put(app: &mut crate::app::ShelfApp, ctx: &egui::Context, id: u64, f: Format) -> (String, bool) {
    app.clipboard.last_text = None;
    app.clipboard.last_rich = None;
    app.pick_as(ctx, Pick::Clip(id), How::CopyOnly, f);
    (
        app.clipboard.last_text.clone().unwrap_or_default(),
        app.clipboard.last_rich.is_some(),
    )
}

/// Enter follows the setting; "Paste as plain text" and "Paste with formatting" do not.
#[test]
fn the_setting_decides_enter_and_the_choices_decide_themselves() {
    let (ctx, mut app, id) = setup(true);
    assert_eq!(
        put(&mut app, &ctx, id, Format::Default),
        ("Hello world".into(), true)
    );
    assert_eq!(
        put(&mut app, &ctx, id, Format::Plain),
        ("Hello world".into(), false)
    );
    assert_eq!(
        put(&mut app, &ctx, id, Format::Formatted),
        ("Hello world".into(), true)
    );
    // Both forms go together.
    let r = app.clipboard.last_rich.clone().unwrap();
    assert!(r.html.is_some() && r.rtf.is_some());

    app.store.lock_or_recover().settings.paste_formatting = false;
    assert_eq!(
        put(&mut app, &ctx, id, Format::Default),
        ("Hello world".into(), false)
    );
    assert_eq!(
        put(&mut app, &ctx, id, Format::Plain),
        ("Hello world".into(), false)
    );
    assert_eq!(
        put(&mut app, &ctx, id, Format::Formatted),
        ("Hello world".into(), true)
    );
    // The item itself is as it was.
    assert!(app.store.lock_or_recover().clips[0].is_formatted());
}

/// An item with nothing kept, and a hidden one, paste as plain text whatever is asked; so do
/// several items joined.
#[test]
fn items_without_formatting_and_hidden_ones_paste_plain() {
    let (ctx, mut app, id) = setup(true);
    let (plain, hidden) = {
        let mut s = app.store.lock_or_recover();
        s.add_text("just text".into());
        let plain = s.clips[0].id;
        s.add_text_rich(
            "secret words".into(),
            false,
            Rich::new(Some("<b>s</b>".into()), None),
        );
        let hidden = s.clips[0].id;
        // Formatting that was somehow still in memory when the item was hidden.
        s.set_clip_temporary(hidden, true);
        s.clips[0].rich = Rich::new(Some("<b>s</b>".into()), None);
        (plain, hidden)
    };
    assert_eq!(
        put(&mut app, &ctx, plain, Format::Formatted),
        ("just text".into(), false)
    );
    assert_eq!(
        put(&mut app, &ctx, hidden, Format::Formatted),
        ("secret words".into(), false)
    );
    assert_eq!(
        put(&mut app, &ctx, hidden, Format::Default),
        ("secret words".into(), false)
    );
    app.clipboard.last_rich = None;
    app.use_clips_joined(&ctx, &[id, plain], How::CopyOnly);
    assert!(
        app.clipboard
            .last_text
            .as_deref()
            .is_some_and(|t| t.contains("Hello world"))
    );
    assert!(app.clipboard.last_rich.is_none(), "joined items are text");
}

/// Using the item counts as a use, as before, whichever form.
#[test]
fn a_plain_paste_is_still_a_use() {
    let (ctx, mut app, id) = setup(true);
    put(&mut app, &ctx, id, Format::Plain);
    assert_eq!(app.store.lock_or_recover().clips[0].uses, 1);
}

/// What `Format` says, without an app.
#[test]
fn the_format_rule() {
    let mut s = crate::store::Store::empty(None);
    s.add_text_rich("a".into(), false, Rich::new(Some("<i>a</i>".into()), None));
    let c = s.clips[0].clone();
    for (f, setting, want) in [
        (Format::Default, true, true),
        (Format::Default, false, false),
        (Format::Plain, true, false),
        (Format::Formatted, false, true),
    ] {
        assert_eq!(f.rich_for(&c, setting).is_some(), want, "{f:?} {setting}");
    }
}
