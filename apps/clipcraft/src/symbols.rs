//! The Symbols tab of the quick pop-up (#428): emoji and symbols to search, browse and paste.
//!
//! This module is the data and the rules, with no egui: which characters there are and in
//! which category, their names and search words in the app's language and in English, the
//! search, the list of recently used ones and how an arrow key moves over the grid. The tab
//! itself is `popup/symbols.rs`.
//!
//! The data is `assets/symbols/` (made by `scripts/make-symbols-data.py` from CLDR and the
//! Unicode emoji list; docs/dev/symbols.md): `symbols.tsv` says which characters there are and
//! in which group, and `names-<language>.tsv` has one line per character, in the same order,
//! with its name and search words. Only single characters are in it. A flag, a skin tone or a
//! family is several characters joined, which needs text shaping that egui does not do, so
//! none is offered; the emoji that are drawn with U+FE0F (❤️) are pasted with it and drawn
//! without it.

use std::sync::OnceLock;

/// How many recently used characters are kept.
pub const MAX_RECENT: usize = 24;

/// A group of the picker. Emoji groups come first, then the plain symbols.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Smileys,
    Animals,
    Food,
    Travel,
    Activities,
    Objects,
    Signs,
    Arrows,
    Math,
    Currency,
    Marks,
    Shapes,
    Keys,
    Greek,
}

impl Category {
    pub const ALL: [Category; 14] = [
        Category::Smileys,
        Category::Animals,
        Category::Food,
        Category::Travel,
        Category::Activities,
        Category::Objects,
        Category::Signs,
        Category::Arrows,
        Category::Math,
        Category::Currency,
        Category::Marks,
        Category::Shapes,
        Category::Keys,
        Category::Greek,
    ];

    /// The group's name in `symbols.tsv`.
    pub fn of_tag(tag: &str) -> Option<Category> {
        Some(match tag {
            "smileys" => Category::Smileys,
            "animals" => Category::Animals,
            "food" => Category::Food,
            "travel" => Category::Travel,
            "activities" => Category::Activities,
            "objects" => Category::Objects,
            "signs" => Category::Signs,
            "arrows" => Category::Arrows,
            "math" => Category::Math,
            "currency" => Category::Currency,
            "marks" => Category::Marks,
            "shapes" => Category::Shapes,
            "keys" => Category::Keys,
            "greek" => Category::Greek,
            _ => return None,
        })
    }

    /// Is this group made of emoji (drawn in the emoji font)?
    pub fn is_emoji(self) -> bool {
        matches!(
            self,
            Category::Smileys
                | Category::Animals
                | Category::Food
                | Category::Travel
                | Category::Activities
                | Category::Objects
                | Category::Signs
        )
    }

    /// The character that stands for the group on its button.
    pub fn glyph(self) -> &'static str {
        match self {
            Category::Smileys => "😀",
            Category::Animals => "🐻",
            Category::Food => "🍔",
            Category::Travel => "🚗",
            Category::Activities => "⚽",
            Category::Objects => "💡",
            Category::Signs => "🔣",
            Category::Arrows => "→",
            Category::Math => "∑",
            Category::Currency => "€",
            Category::Marks => "©",
            Category::Shapes => "◆",
            Category::Keys => "⌘",
            Category::Greek => "Ω",
        }
    }

    /// The group's name, as the button's tooltip and the screen reader say it.
    pub fn label(self) -> &'static str {
        use crate::i18n::t;
        match self {
            Category::Smileys => t("Smileys & people"),
            Category::Animals => t("Animals & nature"),
            Category::Food => t("Food & drink"),
            Category::Travel => t("Travel & places"),
            Category::Activities => t("Activities"),
            Category::Objects => t("Objects"),
            Category::Signs => t("Signs & flags"),
            Category::Arrows => t("Arrows"),
            Category::Math => t("Math & numbers"),
            Category::Currency => t("Currency"),
            Category::Marks => t("Marks & punctuation"),
            Category::Shapes => t("Shapes"),
            Category::Keys => t("Keyboard keys"),
            Category::Greek => t("Greek letters"),
        }
    }
}

/// What the grid shows when nothing is searched: the recently used characters or one group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Recent,
    Group(Category),
}

impl Shelf {
    /// The shelves in the order of their buttons.
    pub fn all() -> impl Iterator<Item = Shelf> {
        std::iter::once(Shelf::Recent).chain(Category::ALL.iter().map(|c| Shelf::Group(*c)))
    }

    /// The shelf `delta` places on, stopping at the ends.
    pub fn step(self, delta: i32) -> Shelf {
        let all: Vec<Shelf> = Shelf::all().collect();
        let at = all.iter().position(|s| *s == self).unwrap_or(0) as i64;
        let to = (at + i64::from(delta)).clamp(0, all.len() as i64 - 1);
        all[to as usize]
    }

    /// Where the tab starts: the recent characters when there are any, else the smileys.
    pub fn first(recent: &[String]) -> Shelf {
        if recent.iter().any(|t| index_of(t).is_some()) {
            Shelf::Recent
        } else {
            Shelf::Group(Category::Smileys)
        }
    }
}

/// One character of the picker.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// What is pasted (an emoji that is drawn with U+FE0F has it).
    pub text: &'static str,
    pub category: Category,
}

impl Entry {
    /// What is drawn: the text without U+FE0F, which no font has a glyph for.
    pub fn shown(&self) -> &'static str {
        self.text.trim_end_matches('\u{fe0f}')
    }
}

/// Every character of the picker, in display order.
pub fn entries() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        include_str!("../../../assets/symbols/symbols.tsv")
            .lines()
            .filter_map(|line| {
                let (text, tag) = line.split_once('\t')?;
                Some(Entry {
                    text,
                    category: Category::of_tag(tag)?,
                })
            })
            .collect()
    })
}

/// The index of the entry that pastes `text`.
pub fn index_of(text: &str) -> Option<usize> {
    entries().iter().position(|e| e.text == text)
}

/// The names of one language: one row per entry.
struct Names {
    rows: Vec<Row>,
}

struct Row {
    name: String,
    /// Lower case, without accents, a space before each word: " right pointing arrow".
    name_words: String,
    /// The same for the search words.
    other_words: String,
}

/// The codes of the languages that have names: the file's name, `Language::code`.
const LANGUAGES: [&str; 14] = [
    "en", "pt", "es", "de", "fr", "it", "nl", "pl", "tr", "sv", "uk", "ru", "ja", "zh",
];

/// The names of a language as compiled in: raw deflate (made by scripts/make-symbols-data.py),
/// about a quarter of the size of the text. Nothing reads or inflates them until the Symbols
/// tab is used.
fn source(code: &str) -> &'static [u8] {
    match code {
        "pt" => include_bytes!("../../../assets/symbols/names-pt.tsv.z"),
        "es" => include_bytes!("../../../assets/symbols/names-es.tsv.z"),
        "de" => include_bytes!("../../../assets/symbols/names-de.tsv.z"),
        "fr" => include_bytes!("../../../assets/symbols/names-fr.tsv.z"),
        "it" => include_bytes!("../../../assets/symbols/names-it.tsv.z"),
        "nl" => include_bytes!("../../../assets/symbols/names-nl.tsv.z"),
        "pl" => include_bytes!("../../../assets/symbols/names-pl.tsv.z"),
        "tr" => include_bytes!("../../../assets/symbols/names-tr.tsv.z"),
        "sv" => include_bytes!("../../../assets/symbols/names-sv.tsv.z"),
        "uk" => include_bytes!("../../../assets/symbols/names-uk.tsv.z"),
        "ru" => include_bytes!("../../../assets/symbols/names-ru.tsv.z"),
        "ja" => include_bytes!("../../../assets/symbols/names-ja.tsv.z"),
        "zh" => include_bytes!("../../../assets/symbols/names-zh.tsv.z"),
        _ => include_bytes!("../../../assets/symbols/names-en.tsv.z"),
    }
}

/// Words for matching: folded (lower case, no accents) and every run of letters and digits
/// preceded by one space.
fn spaced(text: &str) -> String {
    let mut out = String::new();
    for word in crate::i18n::fold(text).split(|c: char| !c.is_alphanumeric()) {
        if !word.is_empty() {
            out.push(' ');
            out.push_str(word);
        }
    }
    out
}

/// Inflate and read one language's names. None when the bytes are not valid deflate, not
/// UTF-8, or not one line for each of `count` entries.
fn decode(bytes: &[u8], count: usize) -> Option<Names> {
    let raw = miniz_oxide::inflate::decompress_to_vec(bytes).ok()?;
    let text = String::from_utf8(raw).ok()?;
    let rows: Vec<Row> = text
        .lines()
        .map(|line| {
            let (name, words) = line.split_once('\t').unwrap_or((line, ""));
            Row {
                name: name.to_string(),
                name_words: spaced(name),
                other_words: spaced(&words.replace('|', " ")),
            }
        })
        .collect();
    (rows.len() == count).then_some(Names { rows })
}

/// The names of language `code`, inflated on first use and kept. None when they cannot be
/// read: the tab then says so (`available`).
fn names(code: &str) -> Option<&'static Names> {
    static TABLES: [OnceLock<Option<Names>>; LANGUAGES.len()] =
        [const { OnceLock::new() }; LANGUAGES.len()];
    let at = LANGUAGES.iter().position(|c| *c == code).unwrap_or(0);
    TABLES[at]
        .get_or_init(|| decode(source(LANGUAGES[at]), entries().len()))
        .as_ref()
}

#[cfg(test)]
thread_local! {
    /// A test that wants the names unreadable sets this on its own thread.
    static BROKEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// For a test of another module: make the names unreadable on this thread, or readable again.
#[cfg(test)]
pub fn set_broken_for_tests(on: bool) {
    BROKEN.with(|b| b.set(on));
}

/// Can the names be read? English is the one every language falls back on, so without it the
/// tab has nothing to search and says so instead of showing a grid it cannot name.
pub fn available() -> bool {
    #[cfg(test)]
    if BROKEN.with(std::cell::Cell::get) {
        return false;
    }
    names("en").is_some()
}

/// The name of entry `i` in language `code` ("de"), or in English when that language has none
/// for it (the keys and the Greek letters are named in English only). Empty for no name at all.
pub fn name(i: usize, code: &str) -> &'static str {
    if !available() {
        return "";
    }
    let own = names(code)
        .and_then(|n| n.rows.get(i))
        .map_or("", |r| r.name.as_str());
    if own.is_empty() {
        names("en")
            .and_then(|n| n.rows.get(i))
            .map_or("", |r| r.name.as_str())
    } else {
        own
    }
}

/// How well a row matches one typed word: 0 the start of a word of the name, 1 the start of a
/// search word, 2 inside the name or a search word (German compounds: "augen" in "Herzaugen"),
/// none for no match.
fn word_score(row: &Row, word: &str) -> Option<u8> {
    let at_start = format!(" {word}");
    if row.name_words.contains(&at_start) {
        Some(0)
    } else if row.other_words.contains(&at_start) {
        Some(1)
    } else if row.name_words.contains(word) || row.other_words.contains(word) {
        Some(2)
    } else {
        None
    }
}

/// The entries that match `query`, best first: every typed word must match in the app's
/// language (`code`) or in English. A name that is exactly what was typed comes first, then a
/// word that starts a word of the name before one that starts a search word before one found
/// inside; among equals the recently used (`recent`, most recent first) go first, then the
/// shorter names ("right arrow" before "right arrow curving left"), then the display order. A typed emoji or symbol finds itself. Nothing for a blank query.
pub fn search(query: &str, code: &str, recent: &[String]) -> Vec<usize> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let words: Vec<String> = crate::i18n::fold(query)
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let typed = format!(" {}", words.join(" "));
    if !available() {
        return Vec::new();
    }
    let own = names(code);
    let english = names("en");
    let all = entries();
    // (not exact, score, place among the recent, words in the name, display order)
    let mut found: Vec<(bool, u32, usize, usize, usize)> = Vec::new();
    for (i, entry) in all.iter().enumerate() {
        // The typed character itself.
        let literal = entry.text.trim_end_matches('\u{fe0f}') == query.trim_end_matches('\u{fe0f}')
            || (query.chars().count() == 1 && !query.is_ascii() && entry.text.contains(query));
        let rows: Vec<&Row> = [own, english]
            .into_iter()
            .flatten()
            .filter_map(|n| n.rows.get(i))
            .collect();
        let mut total = 0u32;
        let mut hit = !words.is_empty();
        for w in &words {
            match rows.iter().filter_map(|row| word_score(row, w)).min() {
                Some(s) => total += u32::from(s),
                None => {
                    hit = false;
                    break;
                }
            }
        }
        if literal {
            found.push((false, 0, 0, 0, i));
        } else if hit {
            let exact = rows.iter().any(|row| row.name_words == typed);
            let rank = recent
                .iter()
                .position(|t| t == entry.text)
                .unwrap_or(usize::MAX);
            let length = rows
                .iter()
                .find(|row| !row.name_words.is_empty())
                .map_or(0, |row| row.name_words.matches(' ').count());
            found.push((!exact, total, rank, length, i));
        }
    }
    found.sort_unstable();
    found.into_iter().map(|(_, _, _, _, i)| i).collect()
}

/// The entries of one group, in display order.
pub fn in_category(category: Category) -> Vec<usize> {
    entries()
        .iter()
        .enumerate()
        .filter(|(_, e)| e.category == category)
        .map(|(i, _)| i)
        .collect()
}

/// The entries of the recently used characters, most recent first. A character this version
/// does not know (from a later one) is skipped, not forgotten.
pub fn recent_entries(recent: &[String]) -> Vec<usize> {
    recent.iter().filter_map(|t| index_of(t)).collect()
}

/// What the grid shows: the search's matches, or else the chosen shelf.
pub fn shown(query: &str, shelf: Shelf, code: &str, recent: &[String]) -> Vec<usize> {
    if !available() {
        return Vec::new();
    }
    if !query.trim().is_empty() {
        return search(query, code, recent);
    }
    match shelf {
        Shelf::Recent => recent_entries(recent),
        Shelf::Group(c) => in_category(c),
    }
}

/// `text` goes to the front of the recently used list: once, at most [`MAX_RECENT`] kept.
pub fn remember(recent: &mut Vec<String>, text: &str) {
    recent.retain(|t| t != text);
    recent.insert(0, text.to_string());
    recent.truncate(MAX_RECENT);
}

/// A few recently used characters for a check picture (`CLIPCRAFT_SYMBOLS=recent`).
pub fn sample_recent() -> Vec<String> {
    ["→", "😀", "€", "©", "❤\u{fe0f}", "∑", "✓", "🎉"]
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// A move over the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
}

/// Where the cursor goes from `at` in a grid of `count` cells, `columns` to a row: left and
/// right go one cell and carry over to the next row, up and down one row; at an edge the cursor
/// stays, and down from a row above a short last row lands on its last cell.
pub fn step(at: usize, count: usize, columns: usize, how: Move) -> usize {
    if count == 0 {
        return 0;
    }
    let at = at.min(count - 1);
    let columns = columns.max(1);
    match how {
        Move::Left => at.saturating_sub(1),
        Move::Right => (at + 1).min(count - 1),
        Move::Up => {
            if at >= columns {
                at - columns
            } else {
                at
            }
        }
        Move::Down => {
            if at + columns < count {
                at + columns
            } else if at / columns < (count - 1) / columns {
                count - 1
            } else {
                at
            }
        }
    }
}

#[cfg(test)]
mod tests;
