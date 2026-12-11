//! A pasted snippet goes into the history, marked as a snippet, and using that item acts as the
//! snippet as it is now (#373). Whole-window tests: the app's own clipboard stand-in, the real
//! store, the real paste paths.

use crate::app::tests::test_app;
use crate::app::{How, Pick, ShelfApp};
use crate::store::Store;
use crate::sync::LockExt;
use clipcraft_model::rules::{RuleAction, RuleEntry, SensitiveRule};
use eframe::egui;

fn setup(contents: &[&str]) -> (egui::Context, ShelfApp, Vec<u64>) {
    let ctx = crate::theme::tests::a11y_check::context();
    let app = test_app(&ctx);
    let ids = {
        let mut s = app.store.lock_or_recover();
        s.clips.clear();
        contents
            .iter()
            .enumerate()
            .map(|(i, c)| s.add_text_snippet(None, &format!("Name {i}"), c))
            .collect()
    };
    (ctx, app, ids)
}

fn items(app: &ShelfApp) -> Vec<(String, Option<u64>)> {
    app.store
        .lock_or_recover()
        .clips
        .iter()
        .map(|c| {
            (
                c.text().unwrap_or_default().to_string(),
                c.snippet.map(clipcraft_model::SnippetRef::id),
            )
        })
        .collect()
}

fn ask(app: &mut ShelfApp, field: usize, text: &str) {
    app.dialogs.ask.as_mut().unwrap().values[field] = text.to_string();
}

#[test]
fn a_pasted_snippet_is_one_history_item_with_its_link() {
    let (ctx, mut app, ids) = setup(&["Best regards, Ana"]);
    app.use_snippet_id(&ctx, ids[0], false);
    assert_eq!(
        items(&app),
        vec![("Best regards, Ana".to_string(), Some(ids[0]))]
    );
    let s = app.store.lock_or_recover();
    assert!(s.clips[0].source.is_none(), "not from any app");
    assert_eq!(s.snippet(ids[0]).unwrap().1.content, "Best regards, Ana");
}

#[test]
fn the_setting_off_keeps_nothing() {
    let (ctx, mut app, ids) = setup(&["Best regards, Ana", "{ask:Name}"]);
    app.store.lock_or_recover().settings.keep_pasted_snippets = false;
    app.use_snippet_id(&ctx, ids[0], false);
    app.use_snippets_joined(&ctx, &ids[..1], How::CopyOnly);
    assert!(items(&app).is_empty());
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("Best regards, Ana"),
        "the paste itself is as ever"
    );
    // And off is the only thing that stops it: the default is on.
    assert!(clipcraft_model::Settings::default().keep_pasted_snippets);
    let old: clipcraft_model::Settings = serde_json::from_str("{}").unwrap();
    assert!(old.keep_pasted_snippets, "an older settings file keeps");
}

#[test]
fn the_same_snippet_pasted_twice_moves_its_item_instead_of_adding_one() {
    let (ctx, mut app, ids) = setup(&["Best regards, Ana"]);
    for _ in 0..2 {
        app.use_snippet_id(&ctx, ids[0], false);
    }
    assert_eq!(items(&app).len(), 1);
    assert_eq!(app.store.lock_or_recover().clips[0].copies, 2);
}

#[test]
fn fields_are_asked_first_and_the_item_holds_the_answers() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    assert!(app.ask_open());
    assert!(items(&app).is_empty(), "nothing is kept before the answers");
    ask(&mut app, 0, "Zoë");
    app.ask_finish(&ctx);
    assert_eq!(items(&app), vec![("Hi Zoë".to_string(), Some(ids[0]))]);
    assert_eq!(
        app.store
            .lock_or_recover()
            .snippet(ids[0])
            .unwrap()
            .1
            .content,
        "Hi {ask:Name}",
        "the snippet keeps its field"
    );
}

#[test]
fn using_the_item_asks_the_fields_again() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    ask(&mut app, 0, "Zoë");
    app.ask_finish(&ctx);
    let item = app.store.lock_or_recover().clips[0].id;
    let writes = app.clipboard.writes;

    app.pick(&ctx, Pick::Clip(item), How::CopyOnly);
    assert!(app.ask_open(), "the item acts as the snippet");
    assert_eq!(app.dialogs.ask.as_ref().unwrap().labels, ["Name"]);
    assert_eq!(app.clipboard.writes, writes, "nothing is copied yet");
    ask(&mut app, 0, "Ana");
    app.ask_finish(&ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Ana"));
    // The old item stays; the new answers are an item of their own, on top, with the link.
    assert_eq!(
        items(&app),
        vec![
            ("Hi Ana".to_string(), Some(ids[0])),
            ("Hi Zoë".to_string(), Some(ids[0]))
        ]
    );
}

#[test]
fn an_edited_snippet_is_what_the_item_pastes() {
    let (ctx, mut app, ids) = setup(&["Old text {date}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    let item = app.store.lock_or_recover().clips[0].id;
    {
        let mut s = app.store.lock_or_recover();
        s.snippet_mut(ids[0]).unwrap().content = "New text".into();
    }
    app.pick(&ctx, Pick::Clip(item), How::CopyOnly);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("New text"));
    // The placeholders are filled now, not when the item was made.
    let old = items(&app).pop().unwrap().0;
    assert!(
        old.starts_with("Old text 20") && !old.contains('{'),
        "{old}"
    );
    // The "as plain text" forms are about the stored text.
    app.pick_as(
        &ctx,
        Pick::Clip(item),
        How::CopyOnly,
        crate::app::Format::Plain,
    );
    assert_eq!(app.clipboard.last_text.as_deref(), Some(old.as_str()));
}

#[test]
fn a_deleted_snippet_leaves_plain_text_that_says_so() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}", "other"]);
    app.use_snippet_id(&ctx, ids[0], false);
    ask(&mut app, 0, "Zoë");
    app.ask_finish(&ctx);
    let item = app.store.lock_or_recover().clips[0].id;
    let names = |app: &ShelfApp| {
        let mut n = std::collections::HashMap::new();
        n.extend(app.store.lock_or_recover().linked_snippet_titles());
        n
    };
    {
        let n = names(&app);
        let s = app.store.lock_or_recover();
        let c = &s.clips[0];
        assert_eq!(crate::views::snippet_title(c, &n), Some("Name 0"));
        let st = s.settings.clone();
        let row = crate::views::row_text(c, &st, false, &n);
        assert_eq!(row.title, "Name 0", "called by the snippet's name");
        assert_eq!(row.tail, " · Hi Zoë");
    }
    app.store.lock_or_recover().remove_snippet(ids[0]);

    let n = names(&app);
    {
        let s = app.store.lock_or_recover();
        let c = &s.clips[0];
        assert!(s.linked_snippet(c).is_none());
        assert_eq!(crate::views::snippet_title(c, &n), None, "the mark is gone");
        let st = s.settings.clone();
        assert_eq!(crate::views::row_text(c, &st, false, &n).title, "Hi Zoë");
    }
    app.pick(&ctx, Pick::Clip(item), How::CopyOnly);
    assert!(!app.ask_open(), "plain text asks nothing");
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Zoë"));
    assert_eq!(
        items(&app).len(),
        1,
        "using plain text does not make a snippet item"
    );
}

#[test]
fn several_snippets_pasted_together_make_one_item_each() {
    let (ctx, mut app, ids) = setup(&["one", "two", "{ask:X}!"]);
    app.use_snippets_joined(&ctx, &ids, How::CopyOnly);
    ask(&mut app, 0, "three");
    app.ask_finish(&ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("one\ntwo\nthree!"));
    // The list reads in the order of the paste.
    assert_eq!(
        items(&app),
        vec![
            ("one".to_string(), Some(ids[0])),
            ("two".to_string(), Some(ids[1])),
            ("three!".to_string(), Some(ids[2])),
        ]
    );
}

#[test]
fn a_picture_snippet_follows_what_the_history_does_for_pictures() {
    let (ctx, mut app, _) = setup(&[]);
    let id = {
        let mut s = app.store.lock_or_recover();
        let id = s.new_id();
        s.put_image(id, std::sync::Arc::new((2, 2, vec![9u8; 16])));
        s.add_text_snippet(None, "Seed", "seed");
        s.folders[0].snippets.push(clipcraft_model::Snippet {
            id,
            title: "Logo".into(),
            image: Some((2, 2)),
            ..Default::default()
        });
        id
    };
    app.store.lock_or_recover().settings.save_images = false;
    app.use_snippet_id(&ctx, id, false);
    assert!(app.store.lock_or_recover().clips.is_empty(), "pictures off");
    app.store.lock_or_recover().settings.save_images = true;
    app.use_snippet_id(&ctx, id, false);
    app.use_snippet_id(&ctx, id, false);
    let s = app.store.lock_or_recover();
    assert_eq!(s.clips.len(), 1, "the same picture is one item");
    assert_eq!(
        s.clips[0].snippet.map(clipcraft_model::SnippetRef::id),
        Some(id)
    );
}

// ---- What a copy of the same text would get ----

fn store_with_snippet(text: &str) -> (Store, u64) {
    let mut s = Store::empty(None);
    let id = s.add_text_snippet(None, "Name", text);
    (s, id)
}

#[test]
fn the_rules_hold_a_pasted_snippet_as_they_hold_a_copy() {
    const CPF: &str = "529.982.247-25";
    let rule = |a| vec![RuleEntry::Rule(SensitiveRule::catalog("cpf", a))];
    // "Don't save": nothing is kept.
    let (mut s, id) = store_with_snippet(CPF);
    s.settings.sensitive_rules.0 = rule(RuleAction::DontSave);
    assert!(!s.record_snippet_paste(id, CPF.into()));
    assert!(s.clips.is_empty());
    // "Sensitive": the hidden or temporary item a copy makes, and no link.
    let (mut s, id) = store_with_snippet(CPF);
    s.settings.sensitive_rules.0 = rule(RuleAction::Sensitive);
    assert!(s.record_snippet_paste(id, CPF.into()));
    assert!(s.clips[0].sensitive.is_some() && s.clips[0].snippet.is_none());
    // "AI only": kept, and kept from tools by the rule, as for a copy.
    let (mut s, id) = store_with_snippet(CPF);
    s.settings.sensitive_rules.0 = rule(RuleAction::AiOnly);
    assert!(s.record_snippet_paste(id, CPF.into()));
    assert!(s.clips[0].snippet.is_some() && s.clips[0].sensitive.is_none());
    assert!(crate::ai_bridge::history_shareable(&s, s.clips[0].id).is_none());
}

#[test]
fn what_a_copy_would_not_keep_a_paste_does_not_keep() {
    let key = format!("{}_{}", "ghp", "a".repeat(24));
    let (mut s, id) = store_with_snippet("x");
    // Sensitive by its shape: hidden, no link.
    assert!(s.record_snippet_paste(id, key.clone()));
    assert!(s.clips[0].sensitive.is_some() && s.clips[0].snippet.is_none());
    // Paused, "Text" off, blank, a saved secret's value, an unknown snippet.
    let (mut s, id) = store_with_snippet("x");
    s.paused = true;
    assert!(!s.record_snippet_paste(id, "plain".into()));
    s.paused = false;
    s.settings.save_text = false;
    assert!(!s.record_snippet_paste(id, "plain".into()));
    s.settings.save_text = true;
    assert!(!s.record_snippet_paste(id, "  \n".into()));
    assert!(!s.record_snippet_paste(id + 1000, "plain".into()));
    s.add_secret("Key", "hunter-two-words").unwrap();
    assert!(!s.record_snippet_paste(id, "hunter-two-words".into()));
    assert!(
        s.clips.iter().all(|c| c.text().is_none()),
        "no text item, and no link, was made"
    );
}

#[test]
fn an_item_from_a_kept_folder_stays_kept_from_tools_after_the_snippet_is_deleted() {
    let (mut s, id) = store_with_snippet("gate code {ask:Code} then ring");
    s.folders[0].share_with_ai = false;
    assert!(s.record_snippet_paste(id, "gate code 4521 then ring".into()));
    let item = s.clips[0].id;
    assert!(s.clips[0].snippet.unwrap().kept());
    assert!(crate::ai_bridge::history_shareable(&s, item).is_none());
    // The person shares the folder: the item follows the snippet.
    s.folders[0].share_with_ai = true;
    s.touch();
    assert!(!s.clips[0].snippet.unwrap().kept());
    assert!(crate::ai_bridge::history_shareable(&s, item).is_some());
    // Kept again, then the snippet is deleted: the plain-text item is still kept.
    s.folders[0].share_with_ai = false;
    s.touch();
    s.remove_snippet(id);
    assert!(s.linked_snippet(&s.clips[0].clone()).is_none());
    assert!(crate::ai_bridge::history_shareable(&s, item).is_none());
    assert_eq!(s.clips[0].text(), Some("gate code 4521 then ring"));
}

/// "Paste and delete" (⇧⏎, #326) on a snippet's item pastes the snippet as it is now and leaves
/// no item for it: not the old one, and no new one for that paste, also when the fields are
/// asked first and when every paste would add an item.
#[test]
fn paste_and_delete_on_a_snippets_item_leaves_none() {
    let (ctx, mut app, ids) = setup(&["Best regards, Ana", "Hi {ask:Name}"]);
    {
        let mut s = app.store.lock_or_recover();
        s.settings.shift_paste_deletes = true;
        s.settings.save_duplicates = true;
        s.settings.replace_duplicate = false;
    }
    app.use_snippet_id(&ctx, ids[0], false);
    let item = app.store.lock_or_recover().clips[0].id;
    assert!(app.modified_use(&ctx, item, false, true));
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("Best regards, Ana")
    );
    assert!(items(&app).is_empty(), "{:?}", items(&app));

    app.use_snippet_id(&ctx, ids[1], false);
    ask(&mut app, 0, "Zoë");
    app.ask_finish(&ctx);
    let item = app.store.lock_or_recover().clips[0].id;
    assert!(app.modified_use(&ctx, item, false, true));
    assert!(app.ask_open(), "the fields are asked again");
    ask(&mut app, 0, "Ana");
    app.ask_finish(&ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Ana"));
    assert!(items(&app).is_empty(), "{:?}", items(&app));
    // And the next ordinary paste is kept again.
    app.use_snippet_id(&ctx, ids[0], false);
    assert_eq!(items(&app).len(), 1);
}

/// A kept mark is never stale at a deletion: a snippet moved into a kept folder with no other
/// change, then deleted (either way a snippet goes), leaves its item kept from AI tools (#373).
#[test]
fn a_snippet_moved_into_a_kept_folder_then_deleted_leaves_a_kept_item() {
    for take in [false, true] {
        let (mut s, id) = store_with_snippet("gate {ask:Code}");
        assert!(s.record_snippet_paste(id, "gate 4521".into()));
        let item = s.clips[0].id;
        assert!(!s.clips[0].snippet.unwrap().kept());
        let mut private = s.folders[0].clone();
        private.id = s.new_id();
        private.snippets.clear();
        private.share_with_ai = false;
        private.loose = false;
        private.name = "Private".into();
        // Moved by hand, with no `touch`, then deleted.
        private.snippets.push(s.folders[0].snippets.remove(0));
        s.folders.push(private);
        if take {
            assert!(s.take_snippet(id).is_some());
        } else {
            s.remove_snippet(id);
        }
        assert!(s.linked_snippet(&s.clips[0].clone()).is_none());
        assert!(s.clips[0].snippet.unwrap().kept(), "take: {take}");
        assert!(crate::ai_bridge::history_shareable(&s, item).is_none());
    }
}

/// #373 with `{clipboard}`: a snippet that takes in the clipboard must not turn what ClipCraft
/// does not keep in plain sight into an ordinary history item. A password copied from a
/// password manager (a confidential copy: a hidden, temporary item), a copy from an excluded
/// app or one a "Don't save" rule stopped (no item at all) went, wrapped in the snippet's
/// text, into `history.db` for good, where the detector no longer saw it. The paste itself is
/// as ever; only the history item is not made. The control: a clipboard text that is an
/// ordinary item of the history is kept with the snippet's link, alone and pasted together.
#[test]
fn a_snippet_that_takes_in_a_clipboard_clipcraft_does_not_keep_is_not_kept_either() {
    const SECRET: &str = "correct horse battery staple";
    let (ctx, mut app, ids) = setup(&["Login: ana / {clipboard}", "plain"]);
    let filled = format!("Login: ana / {SECRET}");
    // Never saved: an excluded app's copy, or one a rule stopped.
    app.clipboard.holds = Some(SECRET.into());
    app.use_snippet_id(&ctx, ids[0], false);
    assert_eq!(app.clipboard.last_text.as_deref(), Some(filled.as_str()));
    assert!(items(&app).is_empty(), "{:?}", items(&app));
    // A confidential copy: its own item is hidden and temporary.
    assert!(
        app.store
            .lock_or_recover()
            .add_text_marked(SECRET.into(), true)
    );
    {
        let s = app.store.lock_or_recover();
        let own = s.clips.iter().find(|c| c.text() == Some(SECRET)).unwrap();
        assert!(own.sensitive.is_some() || own.expires_at.is_some());
    }
    app.clipboard.holds = Some(SECRET.into());
    app.use_snippet_id(&ctx, ids[0], false);
    app.use_snippets_joined(&ctx, &ids, How::CopyOnly);
    let kept = items(&app);
    assert!(
        kept.iter()
            .all(|(text, _)| text == SECRET || !text.contains(SECRET)),
        "only the copy's own temporary item holds it: {kept:?}"
    );
    assert!(
        kept.contains(&("plain".to_string(), Some(ids[1]))),
        "the snippet beside it is kept as ever: {kept:?}"
    );
    // The control: what the clipboard holds is an ordinary item of the history.
    app.store.lock_or_recover().clips.clear();
    assert!(app.store.lock_or_recover().add_text("room 12".into()));
    app.clipboard.holds = Some("room 12".into());
    app.use_snippet_id(&ctx, ids[0], false);
    assert!(
        items(&app).contains(&("Login: ana / room 12".to_string(), Some(ids[0]))),
        "{:?}",
        items(&app)
    );
    // And a snippet with no `{clipboard}` never depends on what the clipboard holds.
    app.clipboard.holds = Some(SECRET.into());
    app.use_snippet_id(&ctx, ids[1], false);
    assert!(items(&app).contains(&("plain".to_string(), Some(ids[1]))));
}

/// #384: the names the lists show are rebuilt only after the store changed, and a rename or a
/// delete still shows the next time they are asked for.
#[test]
fn linked_titles_are_rebuilt_only_after_a_change() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    app.use_snippet_id(&ctx, ids[0], false);
    ask(&mut app, 0, "Zoë");
    app.ask_finish(&ctx);
    let owner = std::sync::Arc::as_ptr(&app.store) as usize;
    let refresh = |app: &mut ShelfApp| {
        let store = app.store.clone();
        let s = store.lock_or_recover();
        app.secrets.refresh_names(owner, &s);
    };
    refresh(&mut app);
    let first = app.secrets.names_builds;
    assert_eq!(
        app.secrets.names.get(&ids[0]).map(String::as_str),
        Some("Name 0")
    );
    for _ in 0..5 {
        refresh(&mut app);
    }
    assert_eq!(
        app.secrets.names_builds, first,
        "nothing changed: no rebuild"
    );

    {
        let mut s = app.store.lock_or_recover();
        if let Some(sn) = s.snippet_mut(ids[0]) {
            sn.title = "Renamed".into();
        }
        s.touch();
    }
    refresh(&mut app);
    assert!(app.secrets.names_builds > first, "a change rebuilds");
    assert_eq!(
        app.secrets.names.get(&ids[0]).map(String::as_str),
        Some("Renamed")
    );

    let built = app.secrets.names_builds;
    app.store.lock_or_recover().remove_snippet(ids[0]);
    refresh(&mut app);
    assert!(app.secrets.names_builds > built);
    assert!(
        !app.secrets.names.contains_key(&ids[0]),
        "a deleted one is gone"
    );
}

// ---- Paste together and one by one expand a linked item at its turn (#386) ----

/// The History item that points to snippet `sid` (the newest one).
fn item_of(app: &ShelfApp, sid: u64) -> u64 {
    let s = app.store.lock_or_recover();
    s.clips
        .iter()
        .find(|c| c.snippet.is_some_and(|r| r.id() == sid))
        .map(|c| c.id)
        .unwrap()
}

/// A plain History item.
fn plain_item(app: &ShelfApp, text: &str) -> u64 {
    let mut s = app.store.lock_or_recover();
    s.add_text(text.to_string());
    s.clips.iter().find(|c| c.text() == Some(text)).unwrap().id
}

/// Paste snippet `sid` once (answering `answer` for its one field, if it has one), so that
/// History holds an item that points to it.
fn paste_once(ctx: &egui::Context, app: &mut ShelfApp, sid: u64, answer: &str) -> u64 {
    app.use_snippet_id(ctx, sid, false);
    if app.ask_open() {
        ask(app, 0, answer);
        app.ask_finish(ctx);
    }
    item_of(app, sid)
}

#[test]
fn one_by_one_asks_a_linked_item_for_its_field_at_its_turn() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    let linked = paste_once(&ctx, &mut app, ids[0], "Zoë");
    let plain = plain_item(&app, "plain");
    let uses = |app: &ShelfApp| app.store.lock_or_recover().snippet(ids[0]).unwrap().1.uses;
    let before = uses(&app);

    // The linked item comes first: it asks before anything is on the clipboard.
    let writes = app.clipboard.writes;
    app.start_queue(&ctx, &[linked, plain]);
    assert!(app.ask_open(), "its field is asked when its turn comes");
    assert_eq!(app.clipboard.writes, writes, "nothing is copied before");
    assert!(
        !app.hotkeys.queue_active,
        "the queue starts after the answer"
    );
    ask(&mut app, 0, "Ana");
    app.ask_finish(&ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Ana"));
    assert!(app.hotkeys.queue_active);

    app.queue_next(&ctx, false);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("plain"));
    assert_eq!(uses(&app), before + 1, "it counts as a use of the snippet");
    assert_eq!(
        items(&app).iter().filter(|(t, _)| t == "Hi Ana").count(),
        0,
        "the queue keeps nothing in the history"
    );
}

#[test]
fn a_linked_item_later_in_the_queue_is_asked_when_it_is_reached() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    let linked = paste_once(&ctx, &mut app, ids[0], "Zoë");
    let plain = plain_item(&app, "plain");
    app.start_queue(&ctx, &[plain, linked]);
    assert!(!app.ask_open(), "not at the start");
    assert_eq!(app.clipboard.last_text.as_deref(), Some("plain"));
    app.queue_next(&ctx, false);
    assert!(app.ask_open(), "at its turn");
    ask(&mut app, 0, "Ana");
    app.ask_finish(&ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Ana"));
}

#[test]
fn closing_the_sheet_leaves_a_running_queue_and_drops_one_not_started() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    let linked = paste_once(&ctx, &mut app, ids[0], "Zoë");
    let plain = plain_item(&app, "plain");
    app.start_queue(&ctx, &[plain, linked]);
    app.queue_next(&ctx, false);
    assert!(app.ask_open());
    app.dialogs.ask = None; // Esc
    run_frame(&ctx, &mut app);
    assert!(app.queue.active(), "a running queue stays");
    app.stop_queue(&ctx, false);

    app.start_queue(&ctx, &[linked, plain]);
    assert!(app.ask_open());
    app.dialogs.ask = None; // Esc
    run_frame(&ctx, &mut app);
    assert!(
        !app.queue.active(),
        "a queue that had not started is dropped"
    );
    assert!(!app.hotkeys.queue_active);
}

#[test]
fn one_by_one_fills_placeholders_at_the_turn_not_at_the_start() {
    let (ctx, mut app, ids) = setup(&["got {clipboard}"]);
    app.clipboard.holds = Some("first".into());
    // A paste that took in a clipboard ClipCraft does not keep is not kept either.
    plain_item(&app, "first");
    let linked = paste_once(&ctx, &mut app, ids[0], "");
    let plain = plain_item(&app, "plain");
    app.start_queue(&ctx, &[plain, linked]);
    // Copied after the queue was started, before its turn.
    app.clipboard.holds = Some("second".into());
    app.queue_next(&ctx, false);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("got second"));
}

/// #386 (review of 0.16.0): a linked item without fields is filled in when it is pasted, not
/// when it was put on the clipboard, so what was copied in between is what `{clipboard}` is.
#[test]
fn the_paste_shortcut_fills_a_linked_item_when_it_is_pasted() {
    let (ctx, mut app, ids) = setup(&["got {clipboard}"]);
    app.clipboard.holds = Some("first".into());
    plain_item(&app, "first");
    let linked = paste_once(&ctx, &mut app, ids[0], "");
    let plain = plain_item(&app, "plain");
    app.start_queue(&ctx, &[plain, linked]);
    app.queue_next(&ctx, false);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("got first"));
    // Copied after the item was loaded, before it is pasted.
    app.clipboard.holds = Some("second".into());
    app.queue_next(&ctx, true);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("got second"));
}

/// #386: `{clipboard}` is what the person last copied themselves, also when the clipboard holds
/// what the queue put there by the time of the paste.
#[test]
fn clipboard_in_a_queue_is_what_the_person_copied_not_what_the_queue_put() {
    let (ctx, mut app, ids) = setup(&["got {clipboard}"]);
    app.clipboard.holds = Some("first".into());
    plain_item(&app, "first");
    let linked = paste_once(&ctx, &mut app, ids[0], "");
    let plain = plain_item(&app, "plain");
    app.clipboard.holds = Some("mine".into());
    app.start_queue(&ctx, &[plain, linked]);
    // The queue's own put now holds the clipboard's place.
    app.clipboard.holds = app.clipboard.last_text.clone();
    app.queue_next(&ctx, false);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("got mine"));
    app.clipboard.holds = app.clipboard.last_text.clone();
    app.queue_next(&ctx, true);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("got mine"),
        "the queue's own text is not what {{clipboard}} reads"
    );
}

/// #386: a queue's hotkey or start while another snippet's sheet is open does not replace that
/// sheet with its own; the press is ignored and the first sheet still answers its own snippet.
#[test]
fn an_open_sheet_is_not_replaced_by_the_queue() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}", "Bye {ask:Town}"]);
    let linked = paste_once(&ctx, &mut app, ids[0], "Zoë");
    let other = paste_once(&ctx, &mut app, ids[1], "Rio");
    let plain = plain_item(&app, "plain");
    app.start_queue(&ctx, &[plain, linked, other]);
    assert!(app.queue.active());
    // A sheet of another snippet opens (its pick), then the queue is pressed to step on.
    app.use_snippet_id(&ctx, ids[1], false);
    assert!(app.ask_open());
    let labels = app.dialogs.ask.as_ref().unwrap().labels.clone();
    app.queue_next(&ctx, false);
    app.queue_next(&ctx, true);
    assert!(app.ask_open());
    assert_eq!(app.dialogs.ask.as_ref().unwrap().labels, labels);
    assert_eq!(
        app.queue
            .queue
            .as_ref()
            .map(crate::queue::PasteQueue::place),
        Some((1, 3)),
        "the queue did not move"
    );
    // Starting another one is ignored too.
    app.stop_queue(&ctx, false);
    app.start_queue(&ctx, &[linked, other]);
    assert!(!app.queue.active());
    assert_eq!(app.dialogs.ask.as_ref().unwrap().labels, labels);
}

#[test]
fn the_paste_shortcut_asks_first_and_pastes_when_answered() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    let linked = paste_once(&ctx, &mut app, ids[0], "Zoë");
    let plain = plain_item(&app, "plain");
    app.start_queue(&ctx, &[linked, plain]);
    ask(&mut app, 0, "Ana");
    app.ask_finish(&ctx);
    app.queue_next(&ctx, true);
    assert!(!app.ask_open(), "its answers are used, not asked again");
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Ana"));
    assert_eq!(
        app.queue
            .queue
            .as_ref()
            .map(crate::queue::PasteQueue::place),
        Some((2, 2))
    );
}

#[test]
fn a_queue_an_ai_tool_started_puts_the_stored_text() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    let linked = paste_once(&ctx, &mut app, ids[0], "Zoë");
    let plain = plain_item(&app, "plain");
    app.start_queue_stored(&ctx, &[linked, plain]);
    assert!(!app.ask_open(), "nothing is asked on a tool's behalf");
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Zoë"));
}

#[test]
fn a_deleted_snippets_item_goes_as_stored_in_a_queue_and_together() {
    let (ctx, mut app, ids) = setup(&["Hi {ask:Name}"]);
    let linked = paste_once(&ctx, &mut app, ids[0], "Zoë");
    let plain = plain_item(&app, "plain");
    app.store.lock_or_recover().remove_snippet(ids[0]);
    app.start_queue(&ctx, &[linked, plain]);
    assert!(!app.ask_open());
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Zoë"));
    app.stop_queue(&ctx, false);
    app.use_clips_joined(&ctx, &[linked, plain], How::CopyOnly);
    assert!(!app.ask_open());
    assert_eq!(app.clipboard.last_text.as_deref(), Some("Hi Zoë\nplain"));
}

#[test]
fn together_expands_each_linked_item_in_order_and_asks_once() {
    let (ctx, mut app, ids) = setup(&["A {ask:Name}", "B {ask:Name} {ask:Town}"]);
    let a = paste_once(&ctx, &mut app, ids[0], "x");
    app.use_snippet_id(&ctx, ids[1], false);
    ask(&mut app, 0, "y");
    ask(&mut app, 1, "z");
    app.ask_finish(&ctx);
    let b = item_of(&app, ids[1]);
    let plain = plain_item(&app, "mid");

    app.use_clips_joined(&ctx, &[a, plain, b], How::CopyOnly);
    let labels = app.dialogs.ask.as_ref().unwrap().labels.clone();
    assert_eq!(labels, ["Name", "Town"], "one sheet, each field once");
    ask(&mut app, 0, "Ana");
    ask(&mut app, 1, "Rio");
    app.ask_finish(&ctx);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("A Ana\nmid\nB Ana Rio"),
        "in the order picked, plain items as they are"
    );
}

#[test]
fn cancelling_the_sheet_pastes_nothing_together() {
    let (ctx, mut app, ids) = setup(&["A {ask:Name}"]);
    let a = paste_once(&ctx, &mut app, ids[0], "x");
    let plain = plain_item(&app, "mid");
    let writes = app.clipboard.writes;
    app.use_clips_joined(&ctx, &[plain, a], How::Paste);
    assert!(app.ask_open());
    app.dialogs.ask = None; // Esc
    assert_eq!(app.clipboard.writes, writes, "nothing was copied or pasted");
}

#[test]
fn together_without_a_linked_item_is_as_before() {
    let (ctx, mut app, _) = setup(&["unused"]);
    let one = plain_item(&app, "one");
    let two = plain_item(&app, "two");
    app.use_clips_joined(&ctx, &[one, two], How::CopyOnly);
    assert!(!app.ask_open());
    assert_eq!(app.clipboard.last_text.as_deref(), Some("one\ntwo"));
}

/// One frame, with the queue's own per-frame work.
fn run_frame(ctx: &egui::Context, app: &mut ShelfApp) {
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.queue_frame(ui.ctx()));
    out.textures_delta.clear();
}
