use super::*;
use eframe::egui::{Key, Modifiers, pos2, vec2};

/// #27: the main button is named after what Enter does.
#[cfg(any(not(feature = "app-store"), feature = "app-store-paste"))]
#[test]
fn main_button_is_what_enter_does() {
    assert_eq!(enter_label(true), "Paste");
    assert_eq!(enter_label(false), "Copy");
    assert_eq!(second_use(true), Some(("Copy only", How::CopyOnly)));
    assert_eq!(second_use(false), Some(("Paste", How::Paste)));
}

#[test]
fn shown_values_are_masked_after_ten_seconds() {
    assert!(!reveal_over(100.0, 100.0));
    assert!(!reveal_over(100.0, 109.9));
    assert!(reveal_over(100.0, 110.0));
}

/// The whole window on the sample data, as a check picture draws it (never the person's own
/// data: `--screenshot` mode keeps everything in memory and starts no watcher).
pub(crate) fn test_app(ctx: &egui::Context) -> ShelfApp {
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    ShelfApp::new(
        &cc,
        Some(std::env::temp_dir().join("clipcraft-test-never-written.png")),
        false,
    )
}

/// #166: the app the tests build never arms the --screenshot watchdog, which would end the
/// whole test process 35 s later.
#[test]
fn test_app_does_not_arm_the_watchdog() {
    let ctx = egui::Context::default();
    let app = test_app(&ctx);
    assert!(app.screenshot.is_some(), "test_app is a --screenshot app");
    assert!(!app.shot.watchdog_armed);
}

/// #222: Copy without tracking and Copy as Markdown link put the cleaned text on the
/// clipboard; a hidden item, a non-link and an address with a password get nothing.
#[test]
fn link_actions_copy_clean_text_and_skip_what_is_not_a_plain_link() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.hide_after_use = false;
    let add = |app: &mut ShelfApp, t: &str| {
        let mut s = app.store.lock_or_recover();
        s.add_text(t.to_string());
        s.clips[0].id
    };
    let link = add(
        &mut app,
        "https://example.com/a?utm_source=x&id=7&fbclid=y#top",
    );
    app.use_link(&ctx, link, LinkAction::CopyClean);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("https://example.com/a?id=7#top")
    );
    app.use_link(&ctx, link, LinkAction::CopyMarkdown);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("[example.com](https://example.com/a?utm_source=x&id=7&fbclid=y#top)")
    );
    // Not a link, a link with a password, and a hidden item: nothing is copied.
    app.clipboard.last_text = None;
    let words = add(&mut app, "see https://example.com/?utm_source=x");
    let secret = add(&mut app, "https://me:hunter2@example.com/?utm_source=x");
    let hidden = add(&mut app, "https://example.org/?utm_source=x");
    app.store
        .lock_or_recover()
        .clips
        .iter_mut()
        .find(|c| c.id == hidden)
        .unwrap()
        .sensitive = Some(store::Sensitive::Manual);
    for id in [words, secret, hidden] {
        for act in [
            LinkAction::CopyClean,
            LinkAction::CopyMarkdown,
            LinkAction::Open,
        ] {
            app.use_link(&ctx, id, act);
        }
    }
    assert_eq!(app.clipboard.last_text, None);
}

/// #221: using a Files item puts the files that are still there on the clipboard as a file
/// list, in order, and says how many were left out; when none is there any more, their paths
/// go as text instead. A path that no longer exists never causes an error.
#[test]
fn files_are_put_back_as_a_list_and_fall_back_to_their_paths() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.hide_after_use = false;
    let dir = crate::store::tests::test_dir("files-paste");
    let (a, b) = (dir.join("a.txt"), dir.join("b b.txt"));
    std::fs::write(&a, b"a").unwrap();
    std::fs::write(&b, b"b").unwrap();
    let gone = dir.join("gone.txt");
    let s = |p: &std::path::Path| p.to_str().unwrap().to_string();
    let add = |app: &mut ShelfApp, paths: Vec<String>| {
        let mut st = app.store.lock_or_recover();
        assert!(st.add_files(paths));
        st.clips[0].id
    };
    let mixed = add(&mut app, vec![s(&a), s(&gone), s(&b)]);
    assert!(app.put_clip(&ctx, mixed));
    assert_eq!(
        app.clipboard.last_files,
        Some(vec![s(&a), s(&b)]),
        "the files that are there, in the order copied"
    );
    assert_eq!(app.clipboard.last_text, None);
    assert_eq!(
        app.store.lock_or_recover().clips[0].uses,
        1,
        "it counts as used"
    );

    // None is there: the paths as text, one to a line.
    app.clipboard.last_files = None;
    let nothing = add(&mut app, vec![s(&gone), s(&dir.join("also gone"))]);
    assert!(app.put_clip(&ctx, nothing));
    assert_eq!(app.clipboard.last_files, None);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some(format!("{}\n{}", s(&gone), s(&dir.join("also gone"))).as_str())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// #221: "Copy path" copies the paths as text; "Check files" looks at each path once, on
/// request, and shows a missing one without an error; Reveal of files that are gone only says
/// so. Practice mode and other kinds of item do nothing.
#[test]
fn file_actions_copy_the_path_and_check_on_request() {
    use crate::files_ui::{FileAction, Found};
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.hide_after_use = false;
    let dir = crate::store::tests::test_dir("files-actions");
    let here = dir.join("here.txt");
    std::fs::write(&here, b"1234").unwrap();
    let gone = dir.join("gone.txt");
    let s = |p: &std::path::Path| p.to_str().unwrap().to_string();
    let (files, text) = {
        let mut st = app.store.lock_or_recover();
        st.add_text("just text".into());
        let text = st.clips[0].id;
        st.add_files(vec![s(&here), s(&gone)]);
        (st.clips[0].id, text)
    };

    app.use_files(&ctx, files, FileAction::CopyPath);
    assert_eq!(
        app.clipboard.last_text,
        Some(format!("{}\n{}", s(&here), s(&gone)))
    );

    // Nothing was looked at yet.
    assert!(app.history.files_checked.is_empty());
    app.use_files(&ctx, files, FileAction::Check);
    let found = &app.history.files_checked[&files];
    assert!(matches!(found[0], Found::There { size: 4, .. }));
    assert_eq!(found[1], Found::Gone);

    // Only files that are gone: Reveal opens nothing and the item stays.
    let lost = {
        let mut st = app.store.lock_or_recover();
        st.add_files(vec![s(&gone)]);
        st.clips[0].id
    };
    app.use_files(&ctx, lost, FileAction::Reveal);
    assert!(
        app.store
            .lock_or_recover()
            .clips
            .iter()
            .any(|c| c.id == lost)
    );

    // A text item has no file actions.
    app.clipboard.last_text = None;
    app.use_files(&ctx, text, FileAction::CopyPath);
    app.use_files(&ctx, text, FileAction::Check);
    assert_eq!(app.clipboard.last_text, None);
    assert!(!app.history.files_checked.contains_key(&text));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #221: copied files are found by a name, a folder or an extension in their paths, and by
/// the word "files"; the filter "Files" has exactly them; a row says the name or the count,
/// and the folder.
#[test]
fn copied_files_are_found_filtered_and_named_in_rows() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = egui::Context::default();
    let app = test_app(&ctx);
    let mut s = crate::store::Store::empty(None);
    s.add_text("plain words".into());
    s.add_files(vec!["/Users/ana/Clients/Acme/Report final.pdf".into()]);
    s.add_files(vec!["/Users/ana/a.txt".into(), "/Users/ana/b.png".into()]);
    let (two, one, text) = (&s.clips[0], &s.clips[1], &s.clips[2]);
    for (q, want) in [
        ("report", true),
        ("acme", true),
        (".pdf", true),
        ("files", true),
        ("b.png", true),
        ("nothing like it", false),
    ] {
        assert_eq!(
            app.query_match(one, q) || app.query_match(two, q),
            want,
            "{q}"
        );
    }
    assert!(!app.query_match(text, "acme"));
    assert!(!app.query_match(one, "plain"));
    let on = |f: crate::history_ui::Filter| s.clips.iter().filter(|c| f.matches(c)).count();
    assert_eq!(on(crate::history_ui::Filter::Files), 2);
    assert_eq!(on(crate::history_ui::Filter::Text), 1);

    let st = crate::store::Settings::default();
    let names = std::collections::HashMap::new();
    let row = crate::views::row_text(one, &st, false, &names);
    assert_eq!(
        (row.title.as_str(), row.tail.as_str()),
        ("Report final.pdf", " · /Users/ana/Clients/Acme")
    );
    let row = crate::views::row_text(two, &st, false, &names);
    assert_eq!(
        (row.title.as_str(), row.tail.as_str()),
        ("2 files", " · /Users/ana")
    );
}

/// #219: Copy as HEX / RGB / HSL puts the colour, written that way, on the clipboard and keeps
/// the item as it is; text that is not one colour, a hidden item, and a name or a hex without
/// `#` while Settings has them off get nothing.
#[test]
fn colour_actions_copy_the_colour_in_the_asked_spelling() {
    use clipcraft_color::Format;
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.hide_after_use = false;
    let add = |app: &mut ShelfApp, t: &str| {
        let mut s = app.store.lock_or_recover();
        s.add_text(t.to_string());
        s.clips[0].id
    };
    let col = add(&mut app, "rgba(57 153 216 / 80%)");
    let copied = |app: &mut ShelfApp, id, fmt| {
        app.clipboard.last_text = None;
        app.use_color(&ctx, id, fmt, false);
        app.clipboard.last_text.clone()
    };
    assert_eq!(
        copied(&mut app, col, Format::Hex).as_deref(),
        Some("#3999D8CC")
    );
    assert_eq!(
        copied(&mut app, col, Format::Rgb).as_deref(),
        Some("rgba(57, 153, 216, 0.8)")
    );
    assert_eq!(
        copied(&mut app, col, Format::Hsl).as_deref(),
        Some("hsla(204, 67%, 54%, 0.8)")
    );
    // The item is untouched.
    let kept = app
        .store
        .lock_or_recover()
        .clips
        .iter()
        .any(|c| c.id == col && c.text() == Some("rgba(57 153 216 / 80%)"));
    assert!(kept);
    // Not a colour, hidden, or a spelling that is off.
    let words = add(&mut app, "see #3999D8");
    let name = add(&mut app, "tan");
    let bare = add(&mut app, "3999d8");
    let hidden = add(&mut app, "#3999d8cc");
    app.store
        .lock_or_recover()
        .clips
        .iter_mut()
        .find(|c| c.id == hidden)
        .unwrap()
        .sensitive = Some(store::Sensitive::Manual);
    for id in [words, name, bare, hidden] {
        assert_eq!(copied(&mut app, id, Format::Rgb), None);
    }
    {
        let mut s = app.store.lock_or_recover();
        s.settings.color_names = true;
        s.settings.color_bare_hex = true;
    }
    assert_eq!(
        copied(&mut app, name, Format::Hex).as_deref(),
        Some("#D2B48C")
    );
    assert_eq!(
        copied(&mut app, bare, Format::Rgb).as_deref(),
        Some("rgb(57, 153, 216)")
    );
}

/// #226: the parts of a smart detail and "Copy minified" put exactly that text on the
/// clipboard; a hidden item and a text that is not JSON get nothing.
#[test]
fn smart_copies_put_the_part_on_the_clipboard_and_skip_hidden_items() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.store.lock_or_recover().settings.hide_after_use = false;
    let add = |app: &mut ShelfApp, t: &str| {
        let mut s = app.store.lock_or_recover();
        s.add_text(t.to_string());
        s.clips[0].id
    };
    app.copy_smart(&ctx, "2026-12-07T14:30:05Z");
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some("2026-12-07T14:30:05Z")
    );
    let json = add(&mut app, "{ \"a\": [1, 2.0],\n  \"b\": \" x \" }");
    app.copy_minified(&ctx, json);
    assert_eq!(
        app.clipboard.last_text.as_deref(),
        Some(r#"{"a":[1,2.0],"b":" x "}"#)
    );
    app.clipboard.last_text = None;
    let plain = add(&mut app, "just words");
    let hidden = add(&mut app, "{ \"token\": 1 }");
    app.store
        .lock_or_recover()
        .clips
        .iter_mut()
        .find(|c| c.id == hidden)
        .unwrap()
        .sensitive = Some(store::Sensitive::Manual);
    for id in [plain, hidden] {
        app.copy_minified(&ctx, id);
    }
    assert_eq!(app.clipboard.last_text, None);
}

/// #280: a watcher that cannot start is said in an error toast with the system's words.
#[test]
fn a_clipboard_watcher_that_cannot_start_is_said() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let err = std::io::Error::other("Resource temporarily unavailable");
    app.clipboard_watcher_failed(&ctx, &err);
    let toast = app.toasts.current.take().unwrap();
    assert_eq!(toast.kind, crate::toast::ToastKind::Error);
    assert_eq!(
        toast.msg,
        crate::i18n::t(
            "Couldn't start watching the clipboard. New copies won't be saved until you restart ClipCraft."
        )
    );
    assert_eq!(
        toast.detail.as_deref(),
        Some("Resource temporarily unavailable")
    );
}

/// #128: a failed save is said once, in an error toast with the system's words, and again
/// only after a save worked in between.
#[test]
fn a_failed_save_is_said_once() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.note_save_error(&ctx);
    assert!(app.toasts.current.is_none(), "nothing failed");
    app.store.lock_or_recover().save_error = Some("settings.json: Permission denied".into());
    app.note_save_error(&ctx);
    let toast = app.toasts.current.take().unwrap();
    assert_eq!(toast.kind, crate::toast::ToastKind::Error);
    assert_eq!(
        toast.msg,
        crate::i18n::t("Couldn't save your changes. ClipCraft will keep trying.")
    );
    assert_eq!(
        toast.detail.as_deref(),
        Some("settings.json: Permission denied")
    );
    app.note_save_error(&ctx);
    assert!(
        app.toasts.current.is_none(),
        "not again while it keeps failing"
    );
    app.store.lock_or_recover().save_error = None;
    app.note_save_error(&ctx);
    app.store.lock_or_recover().save_error = Some("snippets.json: No space left".into());
    app.note_save_error(&ctx);
    assert!(
        app.toasts.current.take().is_some(),
        "a new failure after a save worked"
    );
}

/// #128: "Export history…" into a folder that can't be written says so (it used to look
/// like it worked); into one that can, it writes the export.
#[cfg(unix)]
#[test]
fn a_failed_history_export_is_said() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("export-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("history.json");
    if crate::store::tests::make_read_only(&dir) {
        let done = crate::settings_ui::export_history(&app.store, &path);
        assert!(done.is_err());
        app.history_exported(&ctx, done);
        let toast = app.toasts.current.take().unwrap();
        assert_eq!(toast.kind, crate::toast::ToastKind::Error);
        assert_eq!(
            toast.msg,
            crate::i18n::t("Couldn't export the history. Try another folder.")
        );
        assert!(toast.detail.is_some(), "with the system's words");
        assert!(!path.exists());
        crate::store::tests::make_writable(&dir);
    }
    let done = crate::settings_ui::export_history(&app.store, &path);
    assert!(done.is_ok());
    app.history_exported(&ctx, done);
    assert!(app.toasts.current.is_none());
    let back: Vec<(String, String, bool)> =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert!(!back.is_empty(), "the sample history's text items");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An AccessKit node as the checks compare it: its role and name.
type Node = (egui::accesskit::Role, String);

/// One frame of the window at `size`; returns every node of the tree and the one with the
/// keyboard focus, as (role, name).
pub(crate) fn app_frame(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> (Vec<Node>, Option<Node>) {
    let mut frame = eframe::Frame::_new_kittest();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), size)),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
    out.textures_delta.clear();
    let Some(u) = out.platform_output.accesskit_update.take() else {
        return (Vec::new(), None);
    };
    let focus = u.focus;
    let mut focused = None;
    let nodes = u
        .nodes
        .into_iter()
        .map(|(id, n)| {
            let named = (n.role(), n.label().unwrap_or_default().to_string());
            if id == focus {
                focused = Some(named.clone());
            }
            named
        })
        .collect();
    (nodes, focused)
}

/// One frame of the window at `size` points; returns every node with bounds as (role, name,
/// value, bounds).
pub(crate) fn app_frame_bounds(
    ctx: &egui::Context,
    app: &mut ShelfApp,
    size: egui::Vec2,
) -> Vec<(egui::accesskit::Role, String, String, egui::Rect)> {
    let mut frame = eframe::Frame::_new_kittest();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), size)),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
    out.textures_delta.clear();
    let Some(u) = out.platform_output.accesskit_update.take() else {
        return Vec::new();
    };
    u.nodes
        .into_iter()
        .filter_map(|(_, n)| {
            let b = n.bounds()?;
            let r = egui::Rect::from_min_max(
                pos2(b.x0 as f32, b.y0 as f32),
                pos2(b.x1 as f32, b.y1 as f32),
            );
            Some((
                n.role(),
                n.label().unwrap_or_default().to_string(),
                n.value().unwrap_or_default().to_string(),
                r,
            ))
        })
        .collect()
}

/// Phase 8 (spec §5.3, §9 P8 "done when"): every screen at the narrow sizes, in both
/// languages and at the larger interface sizes, has no control or text partly over another
/// and none outside the window. Sizes: the 760 × 480 minimum (rail), 859 (still the rail),
/// 860 (sidebar, detail 300), 900 (detail 340), and 760 × 380, the height "Larger" leaves on a
/// 1366 × 768 laptop at 125 % (`min_window_fits_a_small_laptop_at_larger`).
///
/// Nodes are the AccessKit tree's (every control, label and row). Two nodes clash when they
/// intersect and neither holds the other (a row holds its pin and bin). What scrolls under the
/// status bar or out of a panel is clipped there, so only nodes wholly inside the content
/// band (above the status bar) are compared with each other.
#[test]
fn narrow_screens_have_no_overlap() {
    use crate::settings_ui::Section;
    use egui::accesskit::Role;
    let controls = [
        Role::Button,
        Role::CheckBox,
        Role::RadioButton,
        Role::ComboBox,
        Role::SpinButton,
        Role::TextInput,
        Role::MultilineTextInput,
        Role::Switch,
        Role::Tab,
        Role::ListItem,
        Role::Label,
        Role::Slider,
    ];
    let mut screens: Vec<(Tab, Option<Section>)> = vec![
        (Tab::History, None),
        (Tab::Snippets, None),
        (Tab::Secrets, None),
    ];
    screens.extend(Section::ALL.iter().map(|s| (Tab::Settings, Some(*s))));
    let mut bad = Vec::new();
    let mut checked = 0;
    for lang in crate::i18n::Language::CONCRETE.iter().copied() {
        for zoom in [1.0f32, 1.15, 1.3] {
            for (w, h) in [
                (760.0, 480.0),
                (859.0, 520.0),
                (860.0, 560.0),
                (900.0, 600.0),
                (760.0, 380.0),
            ] {
                if h < 480.0 && zoom < 1.3 {
                    continue;
                }
                let ctx = crate::theme::tests::a11y_check::context();
                let mut app = test_app(&ctx);
                {
                    let mut s = app.store.lock_or_recover();
                    s.settings.language = lang;
                    s.settings.ui_scale = zoom;
                }
                for &(tab, section) in &screens {
                    app.tab = tab;
                    if let Some(sec) = section {
                        app.settings.section = sec;
                    }
                    let size = vec2(w, h);
                    let mut nodes = Vec::new();
                    for _ in 0..4 {
                        nodes = app_frame_bounds(&ctx, &mut app, size);
                    }
                    let band = egui::Rect::from_min_max(
                        pos2(0.0, 0.0),
                        pos2(w, h - crate::theme::tok::STATUS_H),
                    );
                    let window = egui::Rect::from_min_size(pos2(0.0, 0.0), size);
                    let tag = format!("{lang:?} zoom {zoom} {w}x{h} {tab:?} {section:?}");
                    let shown: Vec<_> = nodes
                        .iter()
                        .filter(|n| controls.contains(&n.0) && n.3.is_positive())
                        .collect();
                    for n in &shown {
                        // Nothing sticks out of the window sideways (scrolled content may run
                        // past the bottom, clipped by its scroll area).
                        if n.3.left() < window.left() - 0.5 || n.3.right() > window.right() + 0.5 {
                            bad.push(format!(
                                "{tag}: {:?} {:?} {:?} sticks out at {:?}",
                                n.0, n.1, n.2, n.3
                            ));
                        }
                    }
                    let inside: Vec<_> = shown.iter().filter(|n| band.contains_rect(n.3)).collect();
                    // The sidebar's items scroll above its pinned Saving row and are clipped
                    // there (`shell_parts_never_overlap` checks what shows of them).
                    let sidebar_w = app.shell.content_left;
                    let saving_row = |n: &&&(Role, String, String, egui::Rect)| {
                        n.0 == Role::Switch && n.3.right() <= sidebar_w + 0.5
                    };
                    for (i, a) in inside.iter().enumerate() {
                        for b in &inside[i + 1..] {
                            if (saving_row(a) || saving_row(b))
                                && a.3.right() <= sidebar_w + 0.5
                                && b.3.right() <= sidebar_w + 0.5
                            {
                                continue;
                            }
                            let (ra, rb) = (a.3.shrink(0.5), b.3.shrink(0.5));
                            if ra.intersects(rb)
                                && !a.3.expand(0.5).contains_rect(b.3)
                                && !b.3.expand(0.5).contains_rect(a.3)
                            {
                                bad.push(format!(
                                    "{tag}: {:?} {:?} {:?} at {:?} overlaps {:?} {:?} {:?} at {:?}",
                                    a.0, a.1, a.2, a.3, b.0, b.1, b.2, b.3
                                ));
                            }
                        }
                    }
                    assert!(
                        inside.len() >= 8,
                        "{tag}: only {} nodes to compare",
                        inside.len()
                    );
                    checked += 1;
                }
            }
        }
    }
    crate::i18n::set_language(crate::i18n::Language::English);
    bad.dedup();
    assert!(
        bad.is_empty(),
        "{} overlaps:\n{}",
        bad.len(),
        bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n")
    );
    assert!(checked >= 13 * 2 * 9, "screens checked: {checked}");
}

pub(crate) fn tab_key(shift: bool) -> egui::Event {
    egui::Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        },
    }
}

/// Settings at the default height (1100 x 680): the section list is longer than the window is
/// high, so every section must still be reachable (#412). Opening a section (a key, a link) scrolls
/// its row into the sidebar's visible band, above the pinned Saving row. The sidebar is searched
/// by the sections' names, in two languages.
#[test]
fn every_settings_section_is_reachable_at_the_default_height() {
    use crate::settings_ui::Section;
    let size = vec2(1100.0, 680.0);
    for lang in [
        crate::i18n::Language::English,
        crate::i18n::Language::German,
    ] {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.language = lang;
        app.tab = Tab::Settings;
        for section in Section::ALL {
            app.settings.section = section;
            let mut nodes = Vec::new();
            for _ in 0..40 {
                nodes = app_frame_bounds(&ctx, &mut app, size);
            }
            let sidebar_w = app.shell.content_left;
            // The list's band ends at the Saving row.
            let saving = nodes
                .iter()
                .filter(|n| n.0 == egui::accesskit::Role::Switch && n.3.right() <= sidebar_w)
                .map(|n| n.3.top())
                .fold(f32::MAX, f32::min);
            let row = nodes
                .iter()
                .find(|n| n.3.right() <= sidebar_w && n.1.contains(section.title()))
                .unwrap_or_else(|| panic!("{lang:?}: no row for {section:?}"));
            assert!(
                row.3.top() >= 0.0 && row.3.bottom() <= saving,
                "{lang:?}: {section:?} at {:?} is outside the list (it ends at {saving})",
                row.3
            );
        }
    }
    crate::i18n::set_language(crate::i18n::Language::English);
}

/// At the minimum size the section menu is the page's title: the section is named once (#413),
/// by the menu, and the first setting starts close to the top in every section and two
/// languages. The accessible name of the menu still says which page this is.
#[test]
fn the_narrow_settings_page_names_its_section_once() {
    use crate::settings_ui::Section;
    use egui::accesskit::Role;
    let size = vec2(760.0, 480.0);
    for lang in [
        crate::i18n::Language::English,
        crate::i18n::Language::German,
    ] {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut app = test_app(&ctx);
        app.store.lock_or_recover().settings.language = lang;
        app.tab = Tab::Settings;
        for section in Section::ALL {
            app.settings.section = section;
            let mut nodes = Vec::new();
            for _ in 0..4 {
                nodes = app_frame_bounds(&ctx, &mut app, size);
            }
            let content_left = app.shell.content_left;
            let tag = format!("{lang:?} {section:?}");
            let title = section.title();
            let menu = nodes
                .iter()
                .find(|n| {
                    n.3.left() >= content_left
                        && n.1.starts_with(crate::i18n::t("Settings section"))
                })
                .unwrap_or_else(|| panic!("{tag}: no section menu"));
            assert!(
                menu.1.contains(title),
                "{tag}: the menu is named {:?}",
                menu.1
            );
            let drawn_as_text = nodes
                .iter()
                .filter(|n| n.0 == Role::Label && n.1 == title && n.3.left() >= content_left)
                .count();
            assert_eq!(drawn_as_text, 0, "{tag}: the title is drawn under the menu");
            // The first thing under the menu starts above 120 points from the top.
            let first = nodes
                .iter()
                .filter(|n| {
                    n.3.left() >= content_left && n.3.top() > menu.3.bottom() && n.3.is_positive()
                })
                .map(|n| n.3.top())
                .fold(f32::MAX, f32::min);
            assert!(first < 120.0, "{tag}: the page starts at {first}");
        }
    }
    crate::i18n::set_language(crate::i18n::Language::English);
}

#[cfg(all(feature = "app-store", not(feature = "app-store-paste")))]
#[test]
fn an_edition_that_cannot_paste_offers_only_copy() {
    assert_eq!(second_use(true), None);
    assert_eq!(second_use(false), None);
    assert!(!pastes_on_choosing(true));
    assert!(!crate::platform::can_paste());
    assert!(
        !crate::onboarding::WelcomePage::all(true).contains(&crate::onboarding::WelcomePage::Paste)
    );
}
