mod pin_title;

use super::{EVICT_AFTER_HIDDEN_SECS, Media};
use std::time::{Duration, Instant};

fn media_with_textures(ctx: &egui::Context) -> Media {
    let img = || egui::ColorImage::filled([2, 2], egui::Color32::WHITE);
    let mut m = Media::default();
    m.textures.insert(
        1,
        ctx.load_texture("t-1", img(), egui::TextureOptions::LINEAR),
    );
    m.app_icons.insert(
        "/Applications/A.app".into(),
        Some(ctx.load_texture("t-icon", img(), egui::TextureOptions::LINEAR)),
    );
    m.app_icons.insert("/Applications/None.app".into(), None);
    m
}

/// A drawn pass through egui's real `run_ui`.
fn draw(ctx: &egui::Context, mut f: impl FnMut()) {
    let mut out = ctx.run_ui(egui::RawInput::default(), |_ui| f());
    out.textures_delta.clear();
}

/// A fixed start and seconds after it, so a test drives the clock.
fn at(base: Instant, secs: f64) -> Instant {
    base + Duration::from_secs_f64(secs)
}

/// #348: nothing is let go while a window is being drawn or soon after; once it has stayed
/// hidden for the timeout, every picture and icon goes, and the ids come back so the GPU
/// side can be freed too.
#[test]
fn media_is_kept_while_shown_and_let_go_after_the_hidden_timeout() {
    let ctx = egui::Context::default();
    let mut m = media_with_textures(&ctx);
    let t0 = Instant::now();
    m.note_drawn(t0);
    assert!(m.evict_if_hidden(t0).is_empty());
    assert!(
        m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS - 1.0))
            .is_empty()
    );
    assert_eq!(m.textures.len(), 1, "kept");
    assert_eq!(m.app_icons.len(), 2, "kept");

    // The first look past the timeout only marks it; the second, with no frame drawn in
    // between, lets go.
    assert!(
        m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS + 1.0))
            .is_empty()
    );
    assert!(m.eviction_pending());
    let ids = m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS + 2.0));
    assert_eq!(ids.len(), 2, "a picture and an icon");
    assert!(!m.eviction_pending());
    assert!(m.textures.is_empty() && m.app_icons.is_empty());
    assert!(
        m.evict_if_hidden(at(t0, 1000.0)).is_empty(),
        "nothing is left to free"
    );
}

/// #348: drawing again starts the wait again, and what loads after an eviction is kept.
#[test]
fn media_loads_again_after_an_eviction_and_the_wait_restarts_on_show() {
    let ctx = egui::Context::default();
    let mut m = media_with_textures(&ctx);
    let t0 = Instant::now();
    m.note_drawn(t0);
    assert!(
        m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS + 1.0))
            .is_empty()
    );
    assert!(
        !m.evict_if_hidden(at(t0, EVICT_AFTER_HIDDEN_SECS + 2.0))
            .is_empty()
    );
    // Shown again: a picture loads, and counts from the new time.
    let again = ctx.load_texture(
        "t-2",
        egui::ColorImage::filled([2, 2], egui::Color32::BLACK),
        egui::TextureOptions::LINEAR,
    );
    m.textures.insert(2, again);
    let t1 = at(t0, 500.0);
    m.note_drawn(t1);
    assert!(
        m.evict_if_hidden(at(t1, EVICT_AFTER_HIDDEN_SECS - 1.0))
            .is_empty()
    );
    assert_eq!(m.textures.len(), 1);
    assert!(
        m.evict_if_hidden(at(t1, EVICT_AFTER_HIDDEN_SECS + 1.0))
            .is_empty()
    );
    assert_eq!(
        m.evict_if_hidden(at(t1, EVICT_AFTER_HIDDEN_SECS + 2.0))
            .len(),
        1
    );
}

/// #348: a window left open and idle draws nothing for a while too. When a frame comes
/// (a copy arrives), `logic` runs before the frame is drawn: that look must not take the
/// pictures of a window that is on screen.
#[test]
fn an_idle_window_on_screen_keeps_its_pictures() {
    let ctx = egui::Context::default();
    let mut m = media_with_textures(&ctx);
    let t0 = Instant::now();
    m.note_drawn(t0);
    // Idle for a minute, then a frame: `logic` looks first, then the frame is drawn.
    assert!(m.evict_if_hidden(at(t0, 60.0)).is_empty());
    m.note_drawn(at(t0, 60.0));
    // The confirming look a second later finds a window that was drawn.
    assert!(m.evict_if_hidden(at(t0, 61.0)).is_empty());
    assert!(!m.eviction_pending());
    assert_eq!(m.textures.len(), 1);
    assert_eq!(m.app_icons.len(), 2);
    // The same after another long idle spell.
    assert!(m.evict_if_hidden(at(t0, 200.0)).is_empty());
    m.note_drawn(at(t0, 200.0));
    assert!(m.evict_if_hidden(at(t0, 201.0)).is_empty());
    assert_eq!(m.textures.len(), 1);
}

/// #348, through egui's real calls: a hidden window gets `Context::run_logic` only, which
/// does not move egui's input time, so the eviction must run on a real clock. A drawn pass
/// (`run_ui`) is followed by hidden `run_logic` calls with the clock past the timeout.
#[test]
fn a_hidden_window_that_only_runs_logic_is_evicted_on_the_real_clock() {
    let ctx = egui::Context::default();
    let mut m = media_with_textures(&ctx);
    let t0 = Instant::now();
    draw(&ctx, || m.note_drawn(t0));
    let mut freed = 0;
    for secs in [10.0, 31.0, 32.0, 33.0] {
        let now = at(t0, secs);
        let _ = ctx.run_logic(&egui::RawInput::default(), |_| {
            freed += m.evict_if_hidden(now).len();
        });
    }
    assert_eq!(freed, 2, "the picture and the icon went");
    assert!(m.textures.is_empty() && m.app_icons.is_empty());
}

/// #348, through egui's real calls: an idle window that is on screen runs `logic` and then
/// `ui` in the same pass; it keeps its pictures however long it sat idle.
#[test]
fn a_visible_idle_window_running_logic_then_ui_keeps_its_pictures() {
    let ctx = egui::Context::default();
    let mut m = media_with_textures(&ctx);
    let t0 = Instant::now();
    draw(&ctx, || m.note_drawn(t0));
    for secs in [40.0, 41.0, 100.0, 101.0] {
        let now = at(t0, secs);
        let _ = ctx.run_logic(&egui::RawInput::default(), |_| {
            assert!(m.evict_if_hidden(now).is_empty());
        });
        draw(&ctx, || m.note_drawn(now));
    }
    assert_eq!(m.textures.len(), 1);
    assert_eq!(m.app_icons.len(), 2);
}

/// The row's time slot, short and in the person's language (spec §4.3): "now", "32 s",
/// "2 min", "3 h", "1 d", the number and its unit held together by a no-break space.
#[test]
fn row_times_are_short_in_both_languages() {
    use crate::i18n::{Language, set_language};
    let now = crate::store::now_secs();
    set_language(Language::English);
    assert_eq!(super::short_ago(now), "now");
    assert_eq!(super::short_ago(now - 32), "32\u{a0}s");
    assert_eq!(super::short_ago(now - 150), "2\u{a0}min");
    assert_eq!(super::short_ago(now - 3 * 3600 - 5), "3\u{a0}h");
    assert_eq!(super::short_ago(now - 86_400 - 5), "1\u{a0}d");
    set_language(Language::Portuguese);
    assert_eq!(super::short_ago(now), "agora");
    assert_eq!(super::short_ago(now - 32), "32\u{a0}s");
    assert_eq!(super::short_ago(now - 3 * 86_400 - 5), "3\u{a0}d");
    set_language(Language::English);
}
use eframe::egui;

/// #383: both lists (pop-up and History) ask for a source-app icon through the same call:
/// only with the setting on, never for a secret, and only for an item with a known source.
#[test]
fn source_icon_is_asked_for_only_when_on_known_and_not_a_secret() {
    let mut s = crate::store::Store::empty(None);
    s.add_text("from an app".into());
    s.add_text("from nowhere".into());
    s.add_secret_ref(77);
    let app = crate::store::AppRef {
        name: "Notes".into(),
        id: "com.example.notes".into(),
        path: "/Applications/Notes.app".into(),
    };
    let mut clips = s.clips.clone();
    for c in &mut clips {
        if c.text() != Some("from nowhere") {
            c.source = Some(app.clone());
        }
    }
    let by = |f: &dyn Fn(&crate::store::Clip) -> bool| clips.iter().find(|c| f(c)).unwrap();
    let known = by(&|c| c.text() == Some("from an app"));
    let unknown = by(&|c| c.text() == Some("from nowhere"));
    let secret = by(&|c| c.secret_id().is_some());
    assert_eq!(
        super::source_icon_path(true, known),
        Some(app.path.as_str())
    );
    assert_eq!(super::source_icon_path(false, known), None, "setting off");
    assert_eq!(super::source_icon_path(true, unknown), None, "no source");
    assert_eq!(
        super::source_icon_path(true, secret),
        None,
        "a secret never shows an app"
    );
}

/// #41: a screen reader hears a row's title, "Hidden item" for a masked one (not even its
/// masked form) and only the name of a secret.
#[test]
fn rows_are_read_by_title_and_never_by_secret_value() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let mut s = crate::store::Store::empty(None);
    s.add_text("4111 1111 1111 1111".into());
    s.add_text("Meeting notes\nsecond line".into());
    s.add_secret_ref(77);
    let names = std::collections::HashMap::from([(77, "Bank card".to_string())]);
    let st = s.settings.clone();
    let find = |p: &dyn Fn(&crate::store::Clip) -> bool| s.clips.iter().find(|c| p(c)).unwrap();
    let card = find(&|c| c.sensitive.is_some());
    assert_eq!(super::spoken_title(card, &st, false, &names), "Hidden item");
    assert_eq!(
        super::spoken_title(card, &st, true, &names),
        "4111 1111 1111 1111"
    );
    let note = find(&|c| c.text().is_some_and(|t| t.starts_with("Meeting")));
    assert_eq!(
        super::spoken_title(note, &st, false, &names),
        "Meeting notes…"
    );
    let secret = find(&|c| c.secret_id().is_some());
    assert_eq!(super::spoken_title(secret, &st, false, &names), "Bank card");
}

/// #41: section headers are read as words ("Pinned", not letter by letter); a folding one
/// says if it is open. (The saving pill's switch is now the sidebar's Saving row:
/// `shell::tests::sidebar_and_rail_items_are_named`.)
#[test]
fn headers_are_named() {
    use crate::theme::tests::a11y_check::{context, frame, input, named};
    use eframe::egui::accesskit::{Role, Toggled};
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = context();
    let draw = |ui: &mut egui::Ui| {
        crate::widgets::section_header(ui, "Pinned");
        super::fold_section(ui, "fold", "Details", None, true, |_| ());
    };
    frame(&ctx, input(vec![]), draw);
    let (nodes, _) = frame(&ctx, input(vec![]), draw);
    assert_eq!(named(&nodes, "Pinned").role, Role::Heading);
    let fold = named(&nodes, "Details");
    assert_eq!(
        (fold.role, fold.toggled),
        (Role::DisclosureTriangle, Some(Toggled::True))
    );
}

/// #39: the time beside a temporary item's ring, up to the hour the setting allows.
#[test]
fn time_left_is_short_and_readable() {
    use super::time_left;
    assert_eq!(time_left(0), "0 s");
    assert_eq!(time_left(40), "40 s");
    assert_eq!(time_left(59), "59 s");
    assert_eq!(time_left(60), "1 min");
    assert_eq!(time_left(12 * 60 + 30), "12 min");
    assert_eq!(time_left(3600), "1 h");
}

/// The shortcut as keys: modifiers one by one, a longer key name kept whole.
#[test]
fn shortcut_keys_split_like_this_computer_names_them() {
    let keys = super::hotkey_keys("CmdOrCtrl+Shift+V");
    let f5 = super::hotkey_keys("CmdOrCtrl+F5");
    if cfg!(target_os = "macos") {
        assert_eq!(keys, ["⇧", "⌘", "V"], "Apple order (10-05)");
        assert_eq!(f5, ["⌘", "F5"]);
    } else {
        assert_eq!(keys, ["Ctrl", "Shift", "V"]);
        assert_eq!(f5, ["Ctrl", "F5"]);
    }
    assert!(super::hotkey_keys("").is_empty());
}

/// #49: keys by their symbol, not the library's name.
#[test]
fn keys_are_shown_by_their_symbol() {
    use crate::platform::key_label;
    assert_eq!(key_label("ArrowLeft"), "←");
    assert_eq!(key_label("ArrowDown"), "↓");
    assert_eq!(key_label("BracketLeft"), "[");
    assert_eq!(key_label("Semicolon"), ";");
    assert_eq!(key_label("Backslash"), "\\");
    assert_eq!(key_label("KeyA"), "A");
    assert_eq!(key_label("Digit5"), "5");
    assert_eq!(key_label("v"), "V");
    assert_eq!(key_label("F5"), "F5");
    assert_eq!(key_label("PageUp"), "Page Up");
    // Every key the by-hand builder offers has a short, readable name.
    for k in crate::shortcuts::manual_keys() {
        let l = key_label(&k);
        assert!(!l.is_empty() && l.chars().count() <= 9, "{k} -> {l}");
        assert!(!l.contains("Arrow") && !l.contains("Bracket"), "{k} -> {l}");
    }
    let left = super::hotkey_keys("CmdOrCtrl+Shift+ArrowLeft");
    if cfg!(target_os = "macos") {
        assert_eq!(left, ["⇧", "⌘", "←"]);
    } else {
        assert_eq!(left, ["Ctrl", "Shift", "←"]);
    }
}

/// One frame of "Clear history?" as `clear_dialog` draws it. Returns what was pressed and
/// the name of the button that has the keyboard focus.
fn clear_frame(
    ctx: &egui::Context,
    input: egui::RawInput,
) -> (Option<super::ClearChoice>, Option<String>) {
    let id = egui::Id::unique("test-clear-dialog");
    let mut choice = None;
    let mut out = ctx.run_ui(input, |ui| {
        egui::Modal::new(id).show(ui.ctx(), |ui| {
            choice = super::clear_dialog_body(ui, true, id);
        });
    });
    out.textures_delta.clear();
    let focused = out.platform_output.accesskit_update.take().and_then(|u| {
        let focus = u.focus;
        u.nodes
            .into_iter()
            .find(|(nid, _)| *nid == focus)
            .and_then(|(_, n)| n.label().map(str::to_string))
    });
    (choice, focused)
}

fn key(k: egui::Key, modifiers: egui::Modifiers) -> egui::RawInput {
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

/// Cancel is the safe default: Enter presses it, and nothing else, whichever side of the
/// confirm this system puts it.
#[test]
fn enter_in_a_dialog_presses_cancel() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    clear_frame(&ctx, egui::RawInput::default());
    let (choice, focused) = clear_frame(&ctx, egui::RawInput::default());
    assert_eq!(choice, None);
    assert_eq!(focused.as_deref(), Some("Cancel"));
    let (choice, _) = clear_frame(&ctx, key(egui::Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        choice,
        Some(super::ClearChoice::Cancel),
        "Enter presses only Cancel"
    );
}

/// Tab from the focused Cancel goes to "Keep pinned, clear the rest", then "Clear everything",
/// then back to Cancel; Shift-Tab walks back. Before, the buttons were made left to right, so
/// Tab from Cancel (on macOS) wrapped round to "Clear everything", the most destructive one.
#[test]
fn clear_dialog_tab_order_is_safe() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let ctx = crate::theme::tests::a11y_check::context();
    clear_frame(&ctx, egui::RawInput::default());
    assert_eq!(
        clear_frame(&ctx, egui::RawInput::default()).1.as_deref(),
        Some("Cancel")
    );
    let mut order = Vec::new();
    for _ in 0..3 {
        clear_frame(&ctx, key(egui::Key::Tab, egui::Modifiers::NONE));
        let (choice, focused) = clear_frame(&ctx, egui::RawInput::default());
        assert_eq!(choice, None, "Tab presses nothing");
        order.push(focused.unwrap_or_default());
    }
    assert_eq!(
        order,
        ["Keep pinned, clear the rest", "Clear everything", "Cancel"]
    );
    clear_frame(&ctx, key(egui::Key::Tab, egui::Modifiers::SHIFT));
    assert_eq!(
        clear_frame(&ctx, egui::RawInput::default()).1.as_deref(),
        Some("Clear everything"),
        "Shift-Tab from Cancel reaches it last of all, not first"
    );
}

/// P5's two-button dialogs ("Replace value", "Save new value") and in-place confirms ("Delete
/// secret", "Delete folder", "Delete snippet") with `dialog_buttons`' placement: Cancel has the
/// focus, Tab goes to the confirm, then back round to Cancel; Enter on Cancel cancels.
#[test]
fn two_button_dialogs_tab_cancel_then_confirm() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let focused_after =
        |ctx: &egui::Context, input: egui::RawInput, draw: &mut dyn FnMut(&mut egui::Ui)| {
            let mut out = ctx.run_ui(input, |ui| draw(ui));
            out.textures_delta.clear();
            out.platform_output.accesskit_update.take().and_then(|u| {
                let focus = u.focus;
                u.nodes
                    .into_iter()
                    .find(|(nid, _)| *nid == focus)
                    .and_then(|(_, n)| n.label().map(str::to_string))
            })
        };
    // A modal like "Replace the value saved in …?".
    for (confirm, kind) in [
        ("Replace value", crate::widgets::Kind::DangerFill),
        ("Save new value", crate::widgets::Kind::Primary),
    ] {
        let ctx = crate::theme::tests::a11y_check::context();
        let id = egui::Id::unique(("test-two-button", confirm));
        let mut pressed = None;
        let mut draw = |ui: &mut egui::Ui| {
            egui::Modal::new(id).show(ui.ctx(), |ui| {
                let b = crate::widgets::dialog_buttons(ui, "Cancel", confirm, kind, None);
                super::focus_once(ui, id, &b.cancel);
                if b.cancel.clicked() {
                    pressed = Some("Cancel");
                } else if b.confirm.clicked() {
                    pressed = Some(confirm);
                }
            });
        };
        focused_after(&ctx, egui::RawInput::default(), &mut draw);
        assert_eq!(
            focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
            Some("Cancel")
        );
        focused_after(&ctx, key(egui::Key::Tab, egui::Modifiers::NONE), &mut draw);
        assert_eq!(
            focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
            Some(confirm),
            "Tab from Cancel"
        );
        focused_after(&ctx, key(egui::Key::Tab, egui::Modifiers::NONE), &mut draw);
        assert_eq!(
            focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
            Some("Cancel"),
            "and round again"
        );
        focused_after(
            &ctx,
            key(egui::Key::Enter, egui::Modifiers::NONE),
            &mut draw,
        );
        assert_eq!(pressed, Some("Cancel"), "Enter presses Cancel only");
    }
    // The in-place confirm of the Snippets and Secrets screens.
    let ctx = crate::theme::tests::a11y_check::context();
    let id = egui::Id::unique("test-in-place");
    let mut draw = |ui: &mut egui::Ui| {
        let _ = crate::snippets_ui::confirm_in_place(
            ui,
            id,
            "Delete this secret? You can't undo this.",
            "Delete secret",
        );
    };
    focused_after(&ctx, egui::RawInput::default(), &mut draw);
    assert_eq!(
        focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
        Some("Cancel")
    );
    focused_after(&ctx, key(egui::Key::Tab, egui::Modifiers::NONE), &mut draw);
    assert_eq!(
        focused_after(&ctx, egui::RawInput::default(), &mut draw).as_deref(),
        Some("Delete secret")
    );
}

/// Spec §7.4 `dialog_buttons_fit`: "Clear history?"'s three buttons fit its row in English
/// and in Portuguese (`07-11`, the tightest dialog), at 480 points.
#[test]
fn dialog_buttons_fit() {
    use crate::i18n::{Language, set_language};
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::apply_style(&ctx);
    for lang in Language::CONCRETE.iter().copied() {
        set_language(lang);
        let mut got = (0.0, 0.0);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let (c, f, e) = super::CLEAR_BUTTONS;
            got = (
                crate::widgets::dialog_buttons_width(ui, c, f, Some(e)),
                super::clear_dialog_width(ui),
            );
        });
        out.textures_delta.clear();
        let (buttons, width) = got;
        assert_eq!(
            width,
            crate::theme::tok::DIALOG_W_FORM,
            "{lang:?}: the dialog keeps its 480 points"
        );
        assert!(
            buttons <= width - 40.0,
            "{lang:?}: {buttons} points of buttons in {width}"
        );
    }
    set_language(Language::English);
}

/// #36: one header for every section, 24 points high (Slate), and a folding part that shows its
/// body only when open (and opens on a click on its header).
#[test]
fn section_header_and_fold() {
    let ctx = egui::Context::default();
    let run = |ctx: &egui::Context, input: egui::RawInput| {
        let mut out = (0.0, None, None, egui::Rect::NOTHING);
        let mut full = ctx.run_ui(input, |ui| {
            out.0 = crate::widgets::section_header(ui, "Pinned").rect.height();
            let top = ui.cursor().top();
            out.1 = super::fold_section(ui, "closed", "Code", None, false, |_| 1);
            out.2 = super::fold_section(ui, "open", "Details", None, true, |_| 2);
            out.3 = egui::Rect::from_min_size(
                egui::pos2(ui.max_rect().left(), top),
                egui::vec2(ui.available_width(), crate::theme::tok::SECTION_HEADER_H),
            );
        });
        full.textures_delta.clear();
        out
    };
    let (h, closed, open, header) = run(&ctx, egui::RawInput::default());
    assert_eq!(h, crate::theme::tok::SECTION_HEADER_H);
    assert_eq!(closed, None);
    assert_eq!(open, Some(2));
    // A click on the closed part's header opens it.
    let at = header.center();
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    run(
        &ctx,
        egui::RawInput {
            events: vec![egui::Event::PointerMoved(at)],
            ..Default::default()
        },
    );
    run(
        &ctx,
        egui::RawInput {
            events: vec![click(true)],
            ..Default::default()
        },
    );
    run(
        &ctx,
        egui::RawInput {
            events: vec![click(false)],
            ..Default::default()
        },
    );
    let (_, closed, _, _) = run(&ctx, egui::RawInput::default());
    assert_eq!(closed, Some(1));
}

/// #222, #232: a link's row is its host and the start of its path; with the setting on, the
/// blanks at the ends of a text are marked, but never on a hidden item.
#[test]
fn rows_show_a_links_host_and_the_marks_when_asked() {
    use super::{RowText, row_text};
    use crate::store::{self, Store};
    let names = std::collections::HashMap::new();
    let mut s = Store::empty(None);
    for t in [
        "https://github.com/MurilloMaia/clipcraft?tab=x",
        "  indented text\n",
        "plain",
    ] {
        s.add_text(t.to_string());
    }
    let row = |s: &Store, i: usize| row_text(&s.clips[i], &s.settings, false, &names);
    // Newest first: plain, indented, link.
    let link = row(&s, 2);
    assert_eq!(link.title, "github.com");
    assert_eq!(link.tail, " · /MurilloMaia/clipcraft…");
    assert_eq!((link.before.as_str(), link.after.as_str()), ("", ""));
    assert_eq!(row(&s, 1).title, "indented text");
    assert_eq!(row(&s, 1).before, "");
    s.settings.show_marks = true;
    let ind = row(&s, 1);
    assert_eq!((ind.before.as_str(), ind.after.as_str()), ("␣␣", "↵"));
    assert_eq!(
        row(&s, 0),
        RowText {
            title: "plain".into(),
            ..Default::default()
        }
    );
    // A hidden item keeps its masked title and no marks.
    s.clips[1].sensitive = Some(store::Sensitive::Manual);
    let hidden = row(&s, 1);
    assert_eq!(
        (
            hidden.before.as_str(),
            hidden.after.as_str(),
            hidden.tail.as_str()
        ),
        ("", "", "")
    );
}
