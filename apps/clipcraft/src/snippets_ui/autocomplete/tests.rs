use super::*;
use eframe::egui::accesskit::{self, Role};

// ---------------------------------------------------------------- the rules

fn open_at(brace: usize, filter: &str, selected: usize) -> Open {
    Open {
        brace,
        filter: filter.into(),
        selected,
    }
}

/// A `{` typed at the caret opens the list, wherever it is typed, with nothing filtered yet.
#[test]
fn a_typed_brace_opens_the_list() {
    let o = update(None, Some("Hi "), "Hi {", Some(4), true);
    assert_eq!(o, Some(open_at(3, "", 0)));
    // In the middle of the text, in front of a space or a closing brace too.
    assert!(update(None, Some("a b"), "a{ b", Some(2), true).is_some());
    assert!(update(None, Some("a}"), "a{}", Some(2), true).is_some());
    // After a letter or a digit: the brace is not a word of its own.
    assert!(update(None, Some("ab"), "ab{", Some(3), true).is_some());
    // The first character of the text, and letters with accents in front of it.
    assert!(update(None, Some(""), "{", Some(1), true).is_some());
    assert_eq!(
        update(None, Some("é"), "é{", Some(2), true),
        Some(open_at(1, "", 0))
    );
}

/// A brace that was already in the text does not open it, nor does one pasted whole with more
/// than itself, nor a text that was not edited.
#[test]
fn only_a_brace_typed_at_the_caret_opens_it() {
    // Not edited: the caret merely lands after a brace.
    assert_eq!(update(None, None, "Hi {", Some(4), true), None);
    // More than the brace came in.
    assert_eq!(update(None, Some("Hi "), "Hi {da", Some(6), true), None);
    // The brace is somewhere else than at the caret.
    assert_eq!(update(None, Some("a b"), "a{ b", Some(3), true), None);
    // Deleting a character is not typing one.
    assert_eq!(update(None, Some("{{"), "{", Some(1), true), None);
}

/// `{{` is a literal brace: the second one offers nothing, and closes what the first opened.
#[test]
fn a_second_brace_is_a_literal_one() {
    assert_eq!(update(None, Some("{"), "{{", Some(2), true), None);
    let first = update(None, Some(""), "{", Some(1), true);
    assert!(first.is_some());
    assert_eq!(update(first, Some("{"), "{{", Some(2), true), None);
    // Three in a row stay literal.
    assert_eq!(update(None, Some("{{"), "{{{", Some(3), true), None);
}

/// A brace typed in front of a word, where the list would have nothing to replace but the
/// front of it, does not open it.
#[test]
fn it_stays_shut_in_front_of_a_word() {
    assert_eq!(update(None, Some("abc"), "{abc", Some(1), true), None);
    assert_eq!(update(None, Some("a_b"), "{a_b", Some(1), true), None);
    // Moving the caret into the word closes it.
    let o = update(None, Some(""), "{", Some(1), true);
    assert_eq!(update(o, None, "{da te", Some(2), true), None);
}

/// What is typed after the brace is the filter; a new word puts the highlight back on top, the
/// same word keeps it.
#[test]
fn typing_filters_and_goes_on() {
    let o = open_at(3, "", 2);
    let next = update(Some(o.clone()), Some("Hi {"), "Hi {d", Some(5), true);
    assert_eq!(next, Some(open_at(3, "d", 0)));
    // The same word (the caret moved and came back): the highlight stays.
    let same = update(Some(open_at(3, "d", 2)), None, "Hi {d", Some(5), true);
    assert_eq!(same, Some(open_at(3, "d", 2)));
    // Deleting back to the brace keeps it open with nothing filtered.
    let back = update(next, Some("Hi {d"), "Hi {", Some(4), true);
    assert_eq!(back, Some(open_at(3, "", 0)));
    // Codes use ':' + and digits.
    let long = update(
        Some(open_at(0, "date", 0)),
        Some("{date"),
        "{date:l",
        Some(7),
        true,
    );
    assert_eq!(long, Some(open_at(0, "date:l", 0)));
}

/// A space, a `}`, another `{`, the caret leaving the word, a selection, a box that lost the
/// keys and a snippet shown as code all close it.
#[test]
fn it_closes_when_the_word_ends() {
    let o = open_at(3, "da", 1);
    let go = |text: &str, caret: Option<usize>, plain: bool| {
        update(Some(o.clone()), Some("Hi {da"), text, caret, plain)
    };
    assert!(go("Hi {da", Some(6), true).is_some(), "the control case");
    assert_eq!(go("Hi {da ", Some(7), true), None, "a space");
    assert_eq!(go("Hi {da\n", Some(7), true), None, "a line break");
    assert_eq!(go("Hi {da}", Some(7), true), None, "a closing brace");
    // A `{` typed after the word starts a list of its own, at that brace.
    assert_eq!(
        go("Hi {da{", Some(7), true).map(|x| x.brace),
        Some(6),
        "another opening brace"
    );
    // One that was not typed (the text only changed) is not a new list.
    assert_eq!(
        update(Some(o.clone()), None, "Hi {da{", Some(7), true),
        None
    );
    assert_eq!(
        go("Hi {da", Some(3), true),
        None,
        "the caret before the brace"
    );
    assert_eq!(
        go("Hi {da", Some(4), true),
        None,
        "the caret back inside the word"
    );
    assert_eq!(go("Hi {da", None, true), None, "a selection or no focus");
    assert_eq!(go("Hi {da", Some(6), false), None, "a code snippet");
    // The brace was edited away.
    assert_eq!(go("Hi da", Some(5), true), None);
    // The caret moved to the right, past the end of the text.
    assert_eq!(go("Hi {da", Some(9), true), None);
}

/// `{{`, then more: the literal brace in front of a placeholder stays literal.
#[test]
fn a_literal_brace_before_a_placeholder_stays_shut() {
    // "{{date}": typing the first `{` opens, the second closes, and the word after it is
    // only text.
    let a = update(None, Some(""), "{", Some(1), true);
    let b = update(a, Some("{"), "{{", Some(2), true);
    assert_eq!(b, None);
    assert_eq!(update(b, Some("{{"), "{{d", Some(3), true), None);
}

fn entries() -> Vec<Entry> {
    insert::all_entries()
}

fn codes(list: &[Entry]) -> Vec<&'static str> {
    list.iter().map(|e| e.code).collect()
}

/// The list has what the picker has: the six dates and times, the clipboard, the selection,
/// the question and the cursor, with the picker's own names, sentences and codes.
#[test]
fn the_list_is_the_pickers_entries() {
    let all = entries();
    assert_eq!(
        codes(&all),
        [
            "{date}",
            "{date:short}",
            "{date:long}",
            "{date:iso}",
            "{time}",
            "{time:long}",
            "{clipboard}",
            // The store edition reads no selection, so it does not offer it.
            #[cfg(not(feature = "app-store"))]
            "{selection}",
            "{ask:Name}",
            "{cursor}",
        ]
    );
    let picker: Vec<Entry> = insert::when_entries()
        .into_iter()
        .chain(insert::computer_entries())
        .chain([insert::ask_entry(), insert::cursor_entry()])
        .collect();
    for (a, b) in all.iter().zip(&picker) {
        assert_eq!((a.code, a.title, a.what), (b.code, b.title, b.what));
    }
    // The ask entry is the one the label default writes.
    assert_eq!(insert::ask_entry().code, insert::ask_code(""));
    // Nothing is offered that a paste would not fill in.
    for e in &all {
        let text = crate::placeholders::expand(
            e.code,
            &crate::placeholders::Env {
                clipboard: Some("c"),
                selection: Some("s"),
                now: crate::store::local_datetime(crate::hooks::PINNED_NOW),
                answers: &[("Name".to_string(), "n".to_string())],
            },
        )
        .text;
        assert_ne!(text, e.code, "{} is not a placeholder", e.code);
    }
}

/// Typing narrows the list to the codes that start with it, in any case, or the names; what is
/// no placeholder leaves it empty.
#[test]
fn filtering_keeps_the_entries_that_start_with_what_was_typed() {
    let all = entries();
    assert_eq!(matching("", &all).len(), all.len());
    assert_eq!(
        codes(&matching("da", &all)),
        ["{date}", "{date:short}", "{date:long}", "{date:iso}"]
    );
    assert_eq!(codes(&matching("DATE:L", &all)), ["{date:long}"]);
    assert_eq!(codes(&matching("ti", &all)), ["{time}", "{time:long}"]);
    assert_eq!(codes(&matching("c", &all)), ["{clipboard}", "{cursor}"]);
    let selection: &[&str] = if cfg!(feature = "app-store") {
        &[]
    } else {
        &["{selection}"]
    };
    assert_eq!(codes(&matching("sel", &all)), selection);
    assert_eq!(codes(&matching("ask", &all)), ["{ask:Name}"]);
    assert_eq!(codes(&matching("ask:", &all)), ["{ask:Name}"]);
    // The name, in the language of the app, finds it too.
    assert!(codes(&matching("put the", &all)).contains(&"{cursor}"));
    // Other braces (`{name}`, `${HOME}`, a date with an offset) match nothing.
    assert!(matching("name", &all).is_empty());
    assert!(matching("home", &all).is_empty());
    assert!(matching("date+7d", &all).is_empty());
}

/// ↑ and ↓ wrap round; Enter and Esc say what they are for.
#[test]
fn the_keys_move_the_highlight_and_end_the_list() {
    let mut o = open_at(0, "", 0);
    assert_eq!(press(&mut o, Press::Up, 4), Outcome::Moved);
    assert_eq!(o.selected, 3, "up from the top goes to the bottom");
    assert_eq!(press(&mut o, Press::Down, 4), Outcome::Moved);
    assert_eq!(o.selected, 0);
    press(&mut o, Press::Down, 4);
    assert_eq!(press(&mut o, Press::Accept, 4), Outcome::Accept(1));
    assert_eq!(press(&mut o, Press::Close, 4), Outcome::Close);
    // A highlight left past the end by a shorter list lands on the last one.
    let mut far = open_at(0, "", 9);
    assert_eq!(press(&mut far, Press::Accept, 2), Outcome::Accept(1));
}

/// The code replaces the brace and what was typed after it, and the rest of the text stays.
#[test]
fn accepting_puts_the_code_where_the_brace_was() {
    let mut text = "Hi {da there".to_string();
    let o = open_at(3, "da", 0);
    let done = accept(&mut text, &o, 6, "{date}");
    assert_eq!(text, "Hi {date} there");
    assert_eq!(done.map(|d| (d.from, d.to)), Some((9, 9)));
    // Only up to the caret: what follows it is not eaten.
    let mut text = "x{ y".to_string();
    accept(&mut text, &open_at(1, "", 0), 2, "{time}");
    assert_eq!(text, "x{time} y");
    // Characters, not bytes.
    let mut text = "é {d".to_string();
    let done = accept(&mut text, &open_at(2, "d", 0), 4, "{date:iso}");
    assert_eq!(text, "é {date:iso}");
    assert_eq!(done.map(|d| d.to), Some(12));
}

/// An `{ask:}` leaves its label selected, ready to be typed over.
#[test]
fn accepting_an_ask_selects_the_label() {
    let mut text = "Dear {as".to_string();
    let done = accept(&mut text, &open_at(5, "as", 0), 8, insert::ask_entry().code);
    assert_eq!(text, "Dear {ask:Name}");
    let done = done.map(|d| (d.from, d.to));
    assert_eq!(done, Some((10, 14)));
    let (from, to) = done.unwrap_or_default();
    let picked: String = text.chars().skip(from).take(to - from).collect();
    assert_eq!(picked, "Name");
}

/// Text that is no longer what the list was opened on is not touched.
#[test]
fn accepting_leaves_changed_text_alone() {
    let mut text = "Hi da".to_string();
    assert!(accept(&mut text, &open_at(3, "da", 0), 5, "{date}").is_none());
    assert_eq!(text, "Hi da");
    let mut text = "Hi {d a".to_string();
    assert!(accept(&mut text, &open_at(3, "d", 0), 7, "{date}").is_none());
    assert_eq!(text, "Hi {d a");
}

fn screen() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))
}

fn line(x: f32, y: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(1.0, 20.0))
}

/// The list goes under the caret's line, and above it when it does not fit below and there is
/// more room above; always inside the window.
#[test]
fn the_list_goes_under_the_caret_or_flips_above_it() {
    let size = vec2(300.0, 200.0);
    let under = place(line(100.0, 100.0), size, screen());
    assert!(under.min.y > 120.0, "under the line");
    assert_eq!(under.min.x, 100.0, "its left edge is at the caret");
    assert_eq!(under.size(), size, "it is as tall as it asked when it fits");
    let low = place(line(100.0, 520.0), size, screen());
    assert!(low.max.y <= 520.0, "above the line: it ends before it");
    // Near the right edge it moves left to fit; near the left, it stays in.
    let right = place(line(790.0, 100.0), size, screen());
    assert_eq!(right.min.x, 800.0 - 8.0 - 300.0);
    let left = place(line(-30.0, 100.0), size, screen());
    assert_eq!(left.min.x, 8.0);
}

/// The list is never outside the usable rectangle (the window above the status bar), wherever
/// the caret is and however tall the list asks to be: when neither side of the line has room
/// for it, it is cut short on the side with more room, and does not cross the line (#410).
#[test]
fn the_list_stays_inside_the_usable_rectangle() {
    // A window 480 tall with a 32-point status bar: the usable part ends at 448.
    let usable = Rect::from_min_max(pos2(0.0, 0.0), pos2(760.0, 448.0));
    for height in [60.0, 200.0, 392.0, 600.0] {
        for y in [0.0, 40.0, 150.0, 224.0, 300.0, 400.0, 428.0, 440.0] {
            for x in [-20.0, 0.0, 300.0, 700.0, 759.0] {
                let caret = line(x, y);
                let size = vec2(360.0, height);
                let at = place(caret, size, usable);
                let what = format!("caret ({x}, {y}), asked {height}: {at:?}");
                assert!(
                    at.min.x >= 8.0
                        && at.max.x <= usable.right() - 8.0
                        && at.min.y >= 8.0
                        && at.max.y <= usable.bottom() - 8.0,
                    "inside the usable rectangle: {what}"
                );
                assert!(at.height() <= height, "never taller than asked: {what}");
                assert!(
                    at.max.y <= caret.top() || at.min.y >= caret.bottom(),
                    "does not cover the caret's line: {what}"
                );
            }
        }
    }
    // Under the line when there is room under it, above it when only there is.
    let under = place(line(100.0, 100.0), vec2(300.0, 200.0), usable);
    assert!(under.min.y >= 120.0);
    let above = place(line(100.0, 400.0), vec2(300.0, 200.0), usable);
    assert!(above.max.y <= 400.0);
}

// ---------------------------------------------------------------- the box

const BOX: &str = "autocomplete-test-box";

struct Harness {
    ctx: egui::Context,
    text: String,
    time: f64,
    nodes: Vec<(accesskit::NodeId, accesskit::Node)>,
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn typed(text: &str) -> egui::Event {
    egui::Event::Text(text.into())
}

impl Harness {
    fn new(text: &str) -> Harness {
        let ctx = crate::theme::tests::a11y_check::context();
        let mut h = Harness {
            ctx,
            text: text.into(),
            time: 1.0,
            nodes: Vec::new(),
        };
        h.ctx.memory_mut(|m| m.request_focus(egui::Id::unique(BOX)));
        h.frame(vec![], None);
        h.frame(vec![], None);
        h
    }

    fn id() -> egui::Id {
        egui::Id::unique(BOX)
    }

    fn frame(&mut self, events: Vec<egui::Event>, lang: Option<crate::code::Lang>) -> Edit {
        self.time += 0.1;
        let mut input = crate::theme::tests::a11y_check::input(events);
        input.time = Some(self.time);
        let mut result = None;
        let text = &mut self.text;
        let mut out = self.ctx.run_ui(input, |ui| {
            result = Some(editor(ui, Self::id(), text, lang, 200.0));
        });
        self.nodes = out
            .platform_output
            .accesskit_update
            .take()
            .map(|u| u.nodes)
            .unwrap_or_default();
        out.textures_delta.clear();
        result.expect("the frame drew the box")
    }

    /// Type `s` a character at a time, a frame each, as the keyboard does.
    fn type_in(&mut self, s: &str) -> Edit {
        let mut last = None;
        for c in s.chars() {
            last = Some(self.frame(vec![typed(&c.to_string())], None));
        }
        last.expect("something was typed")
    }

    fn press(&mut self, k: egui::Key) -> Edit {
        self.frame(vec![key(k)], None)
    }

    fn open(&self) -> bool {
        is_open(&self.ctx)
    }

    fn caret(&self) -> Option<usize> {
        egui::TextEdit::load_state(&self.ctx, Self::id())
            .and_then(|s| s.cursor.char_range())
            .map(|r| r.primary.index.0)
    }

    fn selection(&self) -> Option<(usize, usize)> {
        egui::TextEdit::load_state(&self.ctx, Self::id())
            .and_then(|s| s.cursor.char_range())
            .map(|r| {
                let [a, b] = r.sorted_cursors();
                (a.index.0, b.index.0)
            })
    }

    fn options(&self) -> Vec<(accesskit::NodeId, accesskit::Node)> {
        self.nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::ListBoxOption)
            .cloned()
            .collect()
    }
}

/// Typing `{` in a plain text snippet opens the list, and picking an entry with Enter puts it in
/// at the caret, with no line break.
#[test]
fn typing_a_brace_offers_the_list_and_enter_inserts() {
    let mut h = Harness::new("");
    h.type_in("Hi ");
    assert!(!h.open(), "ordinary typing offers nothing");
    let e = h.type_in("{");
    assert!(h.open());
    assert_eq!(h.text, "Hi {");
    assert!(e.changed && !e.inserted);
    h.type_in("ti");
    assert!(h.open());
    let e = h.press(egui::Key::Enter);
    assert_eq!(h.text, "Hi {time}", "the first match, and no line break");
    assert!(e.changed && e.inserted);
    assert!(!h.open());
    assert_eq!(h.caret(), Some(9));
}

/// ↓ moves the highlight, Tab puts the highlighted entry in.
#[test]
fn arrows_move_and_tab_inserts() {
    let mut h = Harness::new("");
    h.type_in("{da");
    h.press(egui::Key::ArrowDown);
    h.press(egui::Key::ArrowDown);
    h.press(egui::Key::ArrowUp);
    assert_eq!(
        h.text, "{da",
        "the arrows did not touch the text or the caret"
    );
    assert_eq!(h.caret(), Some(3));
    let e = h.press(egui::Key::Tab);
    assert_eq!(h.text, "{date:short}");
    assert!(e.inserted);
    assert!(
        h.ctx.memory(|m| m.has_focus(Harness::id())),
        "Tab did not take the focus away"
    );
}

/// `{ask:` puts `{ask:Name}` in with the label selected.
#[test]
fn an_ask_selects_its_label() {
    let mut h = Harness::new("Dear ");
    h.type_in("{ask");
    h.press(egui::Key::Enter);
    assert_eq!(h.text, "Dear {ask:Name}");
    assert_eq!(h.selection(), Some((10, 14)));
    // Typing over the label replaces it.
    h.type_in("Who");
    assert_eq!(h.text, "Dear {ask:Who}");
    assert!(!h.open());
}

/// Esc closes the list and leaves the `{` as typed; the keys are the box's again.
#[test]
fn escape_closes_and_leaves_the_brace() {
    let mut h = Harness::new("");
    h.type_in("{da");
    assert!(h.open());
    let e = h.press(egui::Key::Escape);
    assert!(!h.open());
    assert_eq!(h.text, "{da");
    assert!(!e.changed);
    assert!(
        h.ctx.memory(|m| m.has_focus(Harness::id())),
        "Esc closed the list, not the box"
    );
    // Typing on does not bring it back, and Enter is a line break again.
    h.type_in("t");
    assert!(!h.open());
    h.press(egui::Key::Enter);
    assert_eq!(h.text, "{dat\n");
    // A new brace offers it again.
    h.type_in("{");
    assert!(h.open());
}

/// A space, a `}` and an entry nothing matches all leave the text as typed and the keys free.
#[test]
fn it_closes_and_hands_the_keys_back() {
    let mut h = Harness::new("");
    h.type_in("{da");
    h.type_in(" ");
    assert!(!h.open());
    h.press(egui::Key::Enter);
    assert_eq!(h.text, "{da \n");

    let mut h = Harness::new("");
    h.type_in("{date}");
    assert!(!h.open());
    assert_eq!(h.text, "{date}");

    // Nothing matches `{name`: no list, and Enter is a line break.
    let mut h = Harness::new("");
    h.type_in("{nam");
    assert!(!h.open(), "an empty list is not shown");
    h.press(egui::Key::Enter);
    assert_eq!(h.text, "{nam\n");
}

/// `{{` is a literal brace: no list, the text exactly as typed.
#[test]
fn two_braces_stay_text() {
    let mut h = Harness::new("");
    h.type_in("{");
    assert!(h.open());
    h.type_in("{");
    assert!(!h.open());
    h.type_in("date}");
    assert_eq!(h.text, "{{date}");
    h.press(egui::Key::Enter);
    assert_eq!(h.text, "{{date}\n");
}

/// A snippet shown as code never offers it: `{` is code there.
#[test]
fn a_code_snippet_offers_nothing() {
    let mut h = Harness::new("");
    let lang = Some(crate::code::Lang::Markdown);
    h.frame(vec![typed("fn x() ")], lang);
    h.frame(vec![typed("{")], lang);
    assert!(!h.open());
    h.frame(vec![key(egui::Key::Enter)], lang);
    assert_eq!(h.text, "fn x() {\n", "Enter is a line break in code");
}

/// With the list closed, the box's own keys are untouched: ↑ moves the caret, Enter breaks the
/// line, Tab and Esc are egui's.
#[test]
fn the_boxs_keys_are_untouched_while_the_list_is_closed() {
    let mut h = Harness::new("one\ntwo");
    h.type_in("!");
    assert_eq!(h.text, "one\ntwo!");
    let before = h.caret();
    assert!(!h.open());
    h.press(egui::Key::ArrowUp);
    assert!(h.caret() < before, "↑ moved the caret up a line");
    let at = h.caret();
    h.press(egui::Key::ArrowDown);
    assert!(h.caret() > at, "↓ moved it back down");
    h.press(egui::Key::Enter);
    assert_eq!(h.text.matches('\n').count(), 2, "Enter broke the line");
    assert!(!h.open());
    // Esc is not taken: the box gives up the keys, as any text box does.
    h.press(egui::Key::Escape);
    assert!(
        !h.ctx.memory(|m| m.has_focus(Harness::id())),
        "Esc reached the box"
    );
}

/// While the list shows, its keys are taken out of the frame's input; with it closed they stay.
#[test]
fn the_lists_keys_leave_the_input_only_while_it_shows() {
    let mut h = Harness::new("");
    let probe = |h: &mut Harness| {
        let mut left = Vec::new();
        let mut input = crate::theme::tests::a11y_check::input(vec![
            key(egui::Key::ArrowUp),
            key(egui::Key::ArrowDown),
        ]);
        h.time += 0.1;
        input.time = Some(h.time);
        let text = &mut h.text;
        let mut out = h.ctx.run_ui(input, |ui| {
            let _ = editor(ui, Harness::id(), text, None, 200.0);
            left = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Key { key, .. } => Some(*key),
                        _ => None,
                    })
                    .collect()
            });
        });
        out.textures_delta.clear();
        left
    };
    let closed = probe(&mut h);
    assert!(closed.contains(&egui::Key::ArrowUp) && closed.contains(&egui::Key::ArrowDown));
    h.type_in("{");
    assert!(h.open());
    let showing = probe(&mut h);
    assert!(showing.is_empty(), "the list took its keys: {showing:?}");
    // Keys it does not use are left alone, with a modifier too.
    let shifted = egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::SHIFT,
    };
    h.frame(vec![shifted], None);
    assert!(
        !h.text.contains("{date}"),
        "Shift+Enter is not the list's Enter"
    );
}

/// A screen reader finds a named list box, one option per entry with the highlighted one
/// selected and named by its title and sentence, and the text box points at it.
#[test]
fn the_list_is_named_and_the_highlight_is_spoken() {
    let mut h = Harness::new("");
    h.type_in("{");
    // The list is measured in its first frame and has its content in the next.
    h.frame(vec![], None);
    let list: Vec<_> = h
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == Role::ListBox)
        .collect();
    assert_eq!(
        list.len(),
        1,
        "one list box: {:?}",
        h.nodes
            .iter()
            .map(|(_, n)| (n.role(), n.label().map(str::to_string)))
            .collect::<Vec<_>>()
    );
    assert_eq!(list[0].1.label(), Some(t("Placeholders")));
    let options = h.options();
    assert_eq!(options.len(), entries().len());
    let name_of = |n: &accesskit::Node| n.label().unwrap_or_default().to_string();
    let first = insert::when_entries()[0];
    let named = format!("{}. {}", first.title, first.what);
    assert!(options.iter().any(|(_, n)| name_of(n) == named));
    let selected: Vec<_> = options
        .iter()
        .filter(|(_, n)| n.is_selected() == Some(true))
        .collect();
    assert_eq!(selected.len(), 1, "exactly one highlighted");
    let described = |h: &Harness| {
        h.nodes
            .iter()
            .find(|(id, _)| id.0 == Harness::id().value())
            .and_then(|(_, n)| n.active_descendant())
    };
    assert_eq!(described(&h), Some(selected[0].0));
    // ↓ moves what is highlighted and what the box points at.
    h.press(egui::Key::ArrowDown);
    h.frame(vec![], None);
    let options = h.options();
    let now: Vec<_> = options
        .iter()
        .filter(|(_, n)| n.is_selected() == Some(true))
        .collect();
    assert_eq!(now.len(), 1);
    assert_ne!(now[0].0, selected[0].0);
    assert_eq!(described(&h), Some(now[0].0));
    // Closed, the list and the pointer are gone.
    h.press(egui::Key::Escape);
    h.frame(vec![], None);
    assert!(h.options().is_empty());
    assert_eq!(described(&h), None);
}
