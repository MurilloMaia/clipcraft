use super::*;
use crate::app::tests::{app_frame, test_app};
use crate::app::{ShelfApp, Tab};
use crate::search::Query;
use crate::store::{AppRef, ClipData, Sensitive, hash_text};
use crate::sync::LockExt;
use clipcraft_model::SearchMode;
use eframe::egui::{Event, Key, Modifiers};
use jiff::civil::date;

const WINDOW: egui::Vec2 = vec2(1100.0, 680.0);

/// Settings → Content types as they come: what counts as a colour code.
const OPTS: clipcraft_color::Options = clipcraft_color::Options {
    bare_hex: false,
    names: false,
};

fn app_named(name: &str) -> AppRef {
    AppRef {
        name: name.into(),
        id: format!("test.{name}"),
        path: String::new(),
    }
}

fn clip(id: u64, text: &str, app: Option<&str>, created: u64) -> Clip {
    let mut c = crate::synthetic::history(1, 1).remove(0);
    c.id = id;
    c.pinned = false;
    c.hash = hash_text(text);
    c.data = ClipData::Text(text.into());
    c.created = created;
    c.first_copied = created;
    c.source = app.map(app_named);
    c
}

/// The seconds of a local moment, here in UTC (the tests pin the day edges themselves).
fn at(y: i16, m: i8, d: i8, h: i8) -> u64 {
    let ts = TimeZone::UTC
        .to_timestamp(date(y, m, d).at(h, 0, 0, 0))
        .unwrap();
    u64::try_from(ts.as_second()).unwrap()
}

use jiff::tz::TimeZone;

#[test]
fn a_finished_filter_leaves_the_box_and_the_unfinished_one_stays() {
    let mut chips = Vec::new();
    let mut text = "invoice app:Safari today app:Goo".to_string();
    assert!(settle(&mut text, &mut chips));
    assert_eq!(chips, vec![Filter::App("Safari".into()), Filter::Today]);
    assert_eq!(text, "invoice app:Goo");
    // Nothing more to move: the box is left as it is.
    assert!(!settle(&mut text, &mut chips));
    assert_eq!(text, "invoice app:Goo");
    // The same filter again is one chip.
    let mut again = "today ".to_string();
    assert!(settle(&mut again, &mut chips));
    assert_eq!(chips.len(), 2);
    assert_eq!(again, "");
}

#[test]
fn the_box_and_the_chips_are_read_together() {
    let chips = vec![Filter::App("Safari".into())];
    let s = split("  report  app:Notes app:Safari ", &chips);
    assert_eq!(s.text, "report");
    assert_eq!(
        s.filters,
        vec![Filter::App("Safari".into()), Filter::App("Notes".into())]
    );
    // A word that is not finished is text until its space.
    let s = split("today", &[]);
    assert_eq!(s.text, "today");
    assert!(s.filters.is_empty());
    assert_eq!(split("", &[]), Split::default());
}

#[test]
fn an_item_passes_by_its_app_and_its_time() {
    let one = clip(1, "x", Some("Safari"), at(2026, 12, 14, 10));
    let none = clip(2, "x", None, at(2026, 12, 14, 10));
    let on = |filters: &[Filter]| {
        Active::new(
            filters,
            &TimeZone::UTC,
            i64::try_from(at(2026, 12, 14, 12)).unwrap(),
        )
    };
    let app = on(&[Filter::App("saf".into())]);
    assert!(passes(&app, &one, OPTS));
    assert!(
        !passes(&app, &none, OPTS),
        "no app: no app filter lets it through"
    );
    let day = on(&[Filter::Today]);
    assert!(passes(&day, &one, OPTS) && passes(&day, &none, OPTS));
    let old = clip(3, "x", Some("Safari"), at(2026, 12, 13, 23));
    assert!(!passes(&day, &old, OPTS));
    assert!(passes(&on(&[Filter::Yesterday]), &old, OPTS));
    assert!(passes(&on(&[]), &none, OPTS));
}

#[test]
fn a_hidden_item_or_a_secret_is_never_let_through_by_an_app() {
    let on = Active::new(
        &[Filter::App("Safari".into())],
        &TimeZone::UTC,
        i64::try_from(at(2026, 12, 14, 12)).unwrap(),
    );
    let mut hidden = clip(1, "x", Some("Safari"), at(2026, 12, 14, 10));
    assert!(passes(&on, &hidden, OPTS));
    hidden.sensitive = Some(Sensitive::Manual);
    assert!(!passes(&on, &hidden, OPTS));
    let mut secret = clip(2, "x", Some("Safari"), at(2026, 12, 14, 10));
    secret.data = ClipData::Secret { secret_id: 7 };
    assert!(!passes(&on, &secret, OPTS));
}

fn settle_app(ctx: &egui::Context, app: &mut ShelfApp) {
    for _ in 0..3 {
        app_frame(ctx, app, WINDOW, vec![]);
    }
}

fn key(k: Key) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// History with these items, newest first, and the search box focused.
fn history_with(clips: Vec<Clip>) -> (egui::Context, ShelfApp) {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    app.tab = Tab::History;
    {
        let mut s = app.store.lock_or_recover();
        s.clips = clips;
        s.touch();
    }
    settle_app(&ctx, &mut app);
    (ctx, app)
}

fn shown(app: &ShelfApp) -> Vec<u64> {
    app.history.visible.clone()
}

fn sample() -> Vec<Clip> {
    // The pinned flag is off in `clip`; the times are all in the past, whatever today is.
    vec![
        clip(4, "chrome link", Some("Google Chrome"), 1_700_003_000),
        clip(3, "safari note", Some("Safari"), 1_700_002_000),
        clip(2, "safari link", Some("Safari"), 1_700_001_000),
        clip(1, "no app", None, 1_700_000_000),
    ]
}

#[test]
fn typing_a_filter_gives_a_chip_and_narrows_the_list_and_backspace_takes_it_away() {
    let (ctx, mut app) = history_with(sample());
    assert_eq!(shown(&app).len(), 4);
    assert!(ctx.memory(|m| m.has_focus(crate::history_ui::history_search_id())));
    // While it is being typed, the list already follows it.
    app_frame(&ctx, &mut app, WINDOW, vec![Event::Text("app:saf".into())]);
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![3, 2]);
    assert!(app.history.chips.is_empty(), "not finished: no chip yet");
    // A space finishes it: it leaves the box and sits under it.
    app_frame(&ctx, &mut app, WINDOW, vec![Event::Text(" ".into())]);
    settle_app(&ctx, &mut app);
    assert_eq!(app.history.chips, vec![Filter::App("saf".into())]);
    assert_eq!(app.history.search, "");
    assert_eq!(shown(&app), vec![3, 2]);
    // The text search narrows it further.
    app_frame(&ctx, &mut app, WINDOW, vec![Event::Text("note".into())]);
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![3]);
    // Backspace takes letters first: it is not an empty box yet.
    for _ in 0..4 {
        app_frame(&ctx, &mut app, WINDOW, vec![key(Key::Backspace)]);
    }
    settle_app(&ctx, &mut app);
    assert_eq!(app.history.search, "");
    assert_eq!(
        app.history.chips.len(),
        1,
        "the chip stays while there was text"
    );
    // On the empty box it takes the last chip.
    app_frame(&ctx, &mut app, WINDOW, vec![key(Key::Backspace)]);
    settle_app(&ctx, &mut app);
    assert!(app.history.chips.is_empty());
    assert_eq!(shown(&app).len(), 4);
}

#[test]
fn filters_combine_with_the_text_and_with_the_kind() {
    let mut clips = sample();
    let mut pic = clip(5, "x", Some("Safari"), 1_700_004_000);
    pic.data = ClipData::Image {
        width: 1,
        height: 1,
    };
    clips.insert(0, pic);
    let (ctx, mut app) = history_with(clips);
    app.history.search = "app:safari ".into();
    settle_app(&ctx, &mut app);
    assert_eq!(app.history.chips.len(), 1);
    assert_eq!(shown(&app), vec![5, 3, 2]);
    app.history.search = "link".into();
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![2], "the filter and the words");
    app.history.search.clear();
    app.history.filter = crate::history_ui::Filter::Text;
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![3, 2], "the filter and the kind");
    // A date that matches nothing of them empties the list.
    app.history.search = "since:2999-01-01 ".into();
    settle_app(&ctx, &mut app);
    assert!(shown(&app).is_empty());
}

#[test]
fn a_date_filter_is_the_days_of_the_clock() {
    let now = crate::store::now_secs();
    let day = 86_400;
    let mut clips = vec![
        clip(3, "now", Some("Safari"), now),
        clip(2, "a few days", Some("Safari"), now - 3 * day),
        clip(1, "long ago", Some("Safari"), now - 400 * day),
    ];
    clips[0].created = now;
    let (ctx, mut app) = history_with(clips);
    app.history.search = "30d ".into();
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![3, 2]);
    app.history.chips.clear();
    app.history.search = "today ".into();
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![3]);
}

#[test]
fn hidden_items_and_secrets_stay_out_of_an_app_filter_and_are_not_found_by_it() {
    let mut hidden = clip(5, "hunter2 from the vault", Some("Safari"), 1_700_005_000);
    hidden.sensitive = Some(Sensitive::Manual);
    let mut clips = sample();
    clips.insert(0, hidden);
    let (ctx, mut app) = history_with(clips);
    app.history.search = "app:Safari ".into();
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![3, 2], "the hidden one is not among them");
    // A filter in the box gives no way to find its text either.
    app.history.chips.clear();
    app.history.search = "hunter2 app:Safari ".into();
    settle_app(&ctx, &mut app);
    assert!(shown(&app).is_empty());
    // A date alone does what the list always did with it.
    app.history.chips.clear();
    app.history.search = "since:2000-01-01 ".into();
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![5, 4, 3, 2, 1]);
}

#[test]
fn escape_clears_the_text_then_the_chips() {
    let (ctx, mut app) = history_with(sample());
    app.history.search = "app:Safari link".into();
    app_frame(&ctx, &mut app, WINDOW, vec![]);
    app.history.search = "app:Safari ".into();
    settle_app(&ctx, &mut app);
    app.history.search = "zz".into();
    app_frame(&ctx, &mut app, WINDOW, vec![key(Key::Escape)]);
    assert_eq!(app.history.search, "");
    assert_eq!(app.history.chips.len(), 1);
    app_frame(&ctx, &mut app, WINDOW, vec![key(Key::Escape)]);
    assert!(app.history.chips.is_empty());
}

#[test]
fn nothing_found_says_so_and_clear_filters_gets_the_list_back() {
    let (ctx, mut app) = history_with(sample());
    ctx.enable_accesskit();
    app.history.search = "app:nothing-like-this ".into();
    settle_app(&ctx, &mut app);
    assert!(shown(&app).is_empty());
    let (nodes, _) = app_frame(&ctx, &mut app, WINDOW, vec![]);
    assert!(
        nodes.iter().any(|(_, name)| name == "Clear filters"),
        "{nodes:?}"
    );
    app.history.clear_search();
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app).len(), 4);
}

/// The chip is a button: Tab reaches it and Enter takes its filter away.
#[test]
fn a_chip_is_removed_from_the_keyboard() {
    let ctx = egui::Context::default();
    let chips = vec![Filter::Today, Filter::App("Safari".into())];
    let run = |events: Vec<Event>| {
        let mut removed = None;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                vec2(400.0, 200.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            removed = chip_row(ui, &chips);
        });
        out.textures_delta.clear();
        removed
    };
    assert_eq!(run(vec![]), None);
    // Tab, then Tab again: the second chip. Enter presses it.
    run(vec![key(Key::Tab)]);
    run(vec![key(Key::Tab)]);
    let pressed = run(vec![
        key(Key::Enter),
        Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
    ]);
    assert_eq!(pressed, Some(1));
}

#[test]
fn every_filter_has_words_for_its_chip() {
    for f in [
        Filter::App("Safari".into()),
        Filter::Today,
        Filter::Yesterday,
        Filter::LastDays(1),
        Filter::LastDays(7),
        Filter::Since(date(2026, 12, 1)),
        Filter::Until(date(2026, 12, 31)),
        Filter::Is(Kind::Link),
        Filter::Is(Kind::Color),
        Filter::Is(Kind::Code),
    ] {
        let words = label(&f);
        assert!(!words.is_empty() && !words.contains("{}"), "{f:?}: {words}");
    }
    assert!(label(&Filter::LastDays(7)).contains('7'));
    assert!(label(&Filter::Since(date(2026, 12, 1))).contains("2026-12-01"));
}

/// The words of a language work beside the English ones, and a filter written in either ends up
/// as the same chip.
#[test]
fn a_language_adds_its_words_and_english_still_works() {
    let old = crate::i18n::current_language();
    crate::i18n::set_language(crate::i18n::Language::German);
    let mut chips = Vec::new();
    let mut text = "heute 7t seit:2026-12-01 yesterday bis:2026-12-31 ".to_string();
    settle(&mut text, &mut chips);
    crate::i18n::set_language(old);
    assert_eq!(
        chips,
        vec![
            Filter::Today,
            Filter::LastDays(7),
            Filter::Since(date(2026, 12, 1)),
            Filter::Yesterday,
            Filter::Until(date(2026, 12, 31)),
        ]
    );
}

/// 10,000 items through the history's own database and text index: the text goes to the index,
/// the filters are tested on each item, and the answer is what testing every item with both gives.
#[test]
fn a_large_history_is_filtered_beside_the_index() {
    use crate::db::HistoryDb;
    use crate::text_index::HitsCache;
    let mut clips = crate::synthetic::history(10_000, 7);
    let names = ["Safari", "Google Chrome", "Notes", "Terminal", "Mail"];
    let first = 1_700_000_000;
    for (i, c) in clips.iter_mut().enumerate() {
        // Oldest last: the list's order. Every third item has no app.
        let age = i as u64 * 600;
        c.created = first + 600 * 10_000 - age;
        c.source = (i % 3 != 0).then(|| app_named(names[i % names.len()]));
    }
    // A hidden item that says the same words as the search and comes from the app asked for.
    let mut hidden = clip(
        99_999,
        "https://hidden.example/the",
        Some("Safari"),
        first + 600 * 10_000,
    );
    hidden.sensitive = Some(Sensitive::Manual);
    clips.insert(0, hidden);
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("filters-large-{}.db", std::process::id()));
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{ext}", path.display()));
    }
    let mut db = HistoryDb::open(&path).unwrap();
    db.sync(&clips, 1_000_000).unwrap();
    let index = db.text_index();

    let now = i64::try_from(first + 600 * 10_000).unwrap();
    let filters = [Filter::App("saf".into()), Filter::LastDays(60)];
    let active = Active::new(&filters, &crate::store::local_zone(), now);
    let mode = SearchMode::Exact;
    let mut cache = HitsCache::default();
    cache.refresh(Some(&index), &clips, 1, "https", mode);
    let hits = cache
        .for_query("https", mode)
        .expect("a long history keeps its hits");
    let through_index: Vec<u64> = clips
        .iter()
        .filter(|c| passes(&active, c, OPTS) && hits.contains(&c.id))
        .map(|c| c.id)
        .collect();
    let q = Query::new("https", mode);
    let by_scan: Vec<u64> = clips
        .iter()
        .filter(|c| {
            passes(&active, c, OPTS)
                && c.sensitive.is_none()
                && c.text().is_some_and(|t| q.matches(t))
        })
        .map(|c| c.id)
        .collect();
    assert_eq!(through_index, by_scan);
    assert!(!through_index.is_empty(), "the search finds something");
    assert!(!through_index.contains(&99_999), "the hidden one never");
    let without_filters = hits.len();
    assert!(
        through_index.len() < without_filters,
        "the filters narrow it"
    );
    // What the filters alone let through is by app and time only.
    let only_filters = clips.iter().filter(|c| passes(&active, c, OPTS)).count();
    assert!(only_filters > 0 && only_filters < clips.len());
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{ext}", path.display()));
    }
}

// ------------------------------------------------------------------ is: (#462)

/// A link, a colour, code, plain text, a hidden link and a picture, newest first.
fn kinds_sample() -> Vec<Clip> {
    let mut code = clip(5, "fn main() {}", Some("Terminal"), 1_700_005_000);
    code.lang = Some(clipcraft_model::Lang::Rust);
    let mut hidden = clip(6, "https://hidden.example/", Some("Safari"), 1_700_006_000);
    hidden.sensitive = Some(Sensitive::Manual);
    let mut pic = clip(7, "x", Some("Safari"), 1_700_007_000);
    pic.data = ClipData::Image {
        width: 1,
        height: 1,
    };
    vec![
        pic,
        hidden,
        code,
        clip(4, "#4078FF", Some("Figma"), 1_700_004_000),
        clip(3, "https://example.com/a", Some("Safari"), 1_700_003_000),
        clip(
            2,
            "see https://example.com/a for more",
            Some("Safari"),
            1_700_002_000,
        ),
        clip(1, "plain words", None, 1_700_001_000),
    ]
}

#[test]
fn the_kind_is_what_the_rows_tile_shows() {
    let settings = crate::store::Settings::default();
    for c in kinds_sample() {
        let tile = match crate::detail::text_tile(&c, &settings) {
            crate::detail::Tile::Icon(crate::icons::Icon::Link, _) => Some(Kind::Link),
            crate::detail::Tile::Icon(crate::icons::Icon::Code, _) => Some(Kind::Code),
            crate::detail::Tile::Swatch(_) => Some(Kind::Color),
            _ => None,
        };
        // A picture has a picture tile in the list, not a text tile: no kind either way.
        let expected = if c.is_image() { None } else { tile };
        assert_eq!(
            kind_of(&c, settings.color_options()),
            expected,
            "item {}",
            c.id
        );
    }
}

#[test]
fn a_colour_follows_settings_content_types() {
    let named = clip(1, "rebeccapurple", None, 1_700_000_000);
    assert_eq!(kind_of(&named, OPTS), None);
    let with_names = clipcraft_color::Options {
        bare_hex: false,
        names: true,
    };
    assert_eq!(kind_of(&named, with_names), Some(Kind::Color));
}

#[test]
fn is_filters_narrow_the_list_and_any_of_several_passes() {
    let (ctx, mut app) = history_with(kinds_sample());
    app.history.search = "is:link ".into();
    settle_app(&ctx, &mut app);
    assert_eq!(app.history.chips, vec![Filter::Is(Kind::Link)]);
    assert_eq!(
        shown(&app),
        vec![3],
        "one address alone; the sentence with one is text"
    );
    app.history.search = "is:code ".into();
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![5, 3], "a link or code");
    // With an app, the app and one of the kinds must hold: Figma's item is a colour.
    app.history.search = "app:figma".into();
    settle_app(&ctx, &mut app);
    assert!(shown(&app).is_empty(), "not a link or code");
    app.history.search = "app:figma is:color".into();
    settle_app(&ctx, &mut app);
    assert_eq!(shown(&app), vec![4]);
}

#[test]
fn a_hidden_item_is_never_found_by_its_kind() {
    let (ctx, mut app) = history_with(kinds_sample());
    app.history.search = "is:link ".into();
    settle_app(&ctx, &mut app);
    assert!(!shown(&app).contains(&6));
}

/// The words of a language for `is:` work beside the English ones.
#[test]
fn a_language_adds_its_kind_words() {
    let old = crate::i18n::current_language();
    crate::i18n::set_language(crate::i18n::Language::German);
    let mut chips = Vec::new();
    let mut text = format!(
        "{}:{} is:code ",
        t("search word: is, before the kind in is:link"),
        t("search word: color")
    );
    settle(&mut text, &mut chips);
    crate::i18n::set_language(old);
    assert_eq!(chips, vec![Filter::Is(Kind::Color), Filter::Is(Kind::Code)]);
}

/// 10,000 items with an `is:` filter: every item's kind is worked out from its text, and the
/// links and only those come through. (No time limit: a timed assertion fails on a loaded
/// machine; the kind is asked only after the date and app tests, see clipcraft-search.)
#[test]
fn a_large_history_is_filtered_by_kind() {
    let mut clips = crate::synthetic::history(10_000, 11);
    for (i, c) in clips.iter_mut().enumerate() {
        c.sensitive = None;
        if i % 7 == 0 {
            c.data = ClipData::Text(format!("https://example.com/{i}"));
        }
    }
    let filters = [Filter::Is(Kind::Link), Filter::Is(Kind::Color)];
    let active = Active::new(&filters, &crate::store::local_zone(), 1_700_000_000);
    let through: Vec<&Clip> = clips.iter().filter(|c| passes(&active, c, OPTS)).collect();
    assert!(through.len() >= 10_000 / 7, "the links are found");
    assert!(through.len() < clips.len(), "and only those");
    assert!(
        through
            .iter()
            .all(|c| matches!(kind_of(c, OPTS), Some(Kind::Link | Kind::Color))),
        "everything let through is one of the kinds asked for"
    );
}
