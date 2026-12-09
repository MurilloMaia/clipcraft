//! Import from other clipboard managers and from plain files (#217).
//!
//! Every source is one [`ImportSource`]: it says what it is called and what it brings over, which
//! files it reads, and turns the file into [`Parsed`] (folders with snippets, and history texts).
//! A parser is a plain function of the file's text (Maccy's, of a copy of its database) that
//! never panics on any input. What `Parsed` holds then goes through the same rules as
//! everything else (the app's `merge_folders` for snippets, `Store::import_text` for the
//! history), so a source never touches the store itself. To add a tool: one `impl`, one entry in
//! [`SOURCES`], a fixture test and a seed file in `fuzz/corpus/import_sources/` (next to this crate) and in
//! `fuzz/corpus/transfer_sources/` (the app's fuzz crate).
//!
//! Formats, from the tools' own sources:
//! * Clipy: Edit Snippets → Export writes `<folders><folder><title/><snippets><snippet><title/>
//!   <content/></snippet></snippets></folder></folders>` (`CPYSnippetsEditorWindowController`).
//!   Its history is in a Realm database, which can't be read, so only snippets come over.
//! * Maccy: `Storage.sqlite` in `~/Library/Application Support/Maccy/` (Maccy 2, SwiftData, so
//!   Core Data's tables): `ZHISTORYITEM` (`ZTITLE`, `ZPIN`, `ZFIRSTCOPIEDAT`, `ZLASTCOPIEDAT`,
//!   `ZNUMBEROFCOPIES`) and `ZHISTORYITEMCONTENT` (`ZITEM`, `ZTYPE`, `ZVALUE`). The text of an
//!   item is its content of type `public.utf8-plain-text`. Dates are seconds since 2001-01-01.
//!   Maccy has no export of its own.
//! * Text, CSV and JSON: see each `impl`.

use crate::ImportText;
use crate::snippets_file::{
    ImportError, MAX_IMPORT_BYTES, SnippetsFile, parse_snippets, read_capped,
};
use clipcraft_model::{Folder, Snippet};
use std::path::Path;

/// What the sources need from the app: the one thing they do on the disk that has a rule of its
/// own. The app answers it with `private::dir`.
pub trait Host {
    /// Make `dir` (and its parents) if needed, and let only its owner in: the copy of another
    /// program's database is made there.
    fn private_dir(&self, dir: &Path) -> std::io::Result<()>;
}

/// The plain answer, for the tests and the fuzz targets: a folder like any other.
pub struct PlainHost;

impl Host for PlainHost {
    fn private_dir(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)
    }
}

/// The most history texts plus snippets one file may bring: more is cut off (and counted in
/// [`Parsed::unusable`]).
pub const MAX_ITEMS: usize = 100_000;
/// The longest text or snippet taken: 1 MB. Longer ones are counted in [`Parsed::unusable`].
pub const MAX_TEXT_BYTES: usize = 1024 * 1024;
/// The largest database read (Maccy's keeps pictures too): 1 GB.
pub const MAX_DB_BYTES: u64 = 1024 * 1024 * 1024;

/// What a file brought, before any of it is added.
#[derive(Debug, Default)]
pub struct Parsed {
    pub folders: SnippetsFile,
    /// Texts for the history, the newest first as the file had them.
    pub history: Vec<ImportText>,
    /// Rows or items that couldn't be used (not text, too long, over the limit).
    pub unusable: usize,
}

impl Parsed {
    pub fn is_empty(&self) -> bool {
        self.folders.folders.iter().all(|f| f.snippets.is_empty()) && self.history.is_empty()
    }
    pub fn snippet_count(&self) -> usize {
        self.folders.folders.iter().map(|f| f.snippets.len()).sum()
    }
    fn room(&self) -> usize {
        MAX_ITEMS.saturating_sub(self.snippet_count() + self.history.len())
    }
    /// Add a history text, or count it as unusable.
    fn push_text(&mut self, item: ImportText) {
        if item.text.trim().is_empty() {
            return;
        }
        if item.text.len() > MAX_TEXT_BYTES || self.room() == 0 {
            self.unusable += 1;
        } else {
            self.history.push(item);
        }
    }
    /// Add a snippet to the folder called `folder` (made when new), or count it as unusable.
    fn push_snippet(&mut self, folder: &str, title: &str, content: String) {
        if content.trim().is_empty() {
            return;
        }
        if content.len() > MAX_TEXT_BYTES || self.room() == 0 {
            self.unusable += 1;
            return;
        }
        let title = title.trim();
        let title = if title.is_empty() {
            content
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim()
                .chars()
                .take(40)
                .collect()
        } else {
            title.chars().take(200).collect()
        };
        let next = self.snippet_count() as u64 + 1;
        let at = match self
            .folders
            .folders
            .iter()
            .position(|f| f.name.eq_ignore_ascii_case(folder))
        {
            Some(i) => i,
            None => {
                self.folders.folders.push(Folder {
                    id: 0,
                    name: folder.chars().take(200).collect(),
                    enabled: true,
                    ..Default::default()
                });
                self.folders.folders.len() - 1
            }
        };
        self.folders.folders[at].snippets.push(Snippet {
            id: next,
            title,
            content,
            ..Default::default()
        });
    }
}

/// A tool whose files can be imported.
pub trait ImportSource: Sync {
    /// A short name for the list and for hooks: "clipy".
    fn id(&self) -> &'static str;
    /// The tool's name as people know it.
    fn name(&self) -> &'static str;
    /// What it brings over, in a sentence (English; shown through `t`).
    fn brings(&self) -> &'static str;
    /// How to get the file, in a sentence (English; shown through `t`).
    fn how(&self) -> &'static str;
    /// The file types the picker offers.
    fn extensions(&self) -> &'static [&'static str];
    /// The file's text, parsed. Never panics.
    fn parse_text(&self, text: &str) -> Result<Parsed, ImportError>;
    /// The file at `path`, read (up to `MAX_IMPORT_BYTES`) and parsed. `host` is for a source that
    /// has to copy the file first (Maccy's database).
    fn parse_file(&self, path: &Path, host: &dyn Host) -> Result<Parsed, ImportError> {
        let _ = host;
        self.parse_text(&read_capped(path, MAX_IMPORT_BYTES)?)
    }
}

/// Every source, in the order the list shows them.
pub const SOURCES: &[&dyn ImportSource] = &[&Clipy, &Maccy, &TextLines, &Csv, &Json];

/// The source called `id`.
#[cfg(test)]
pub fn source(id: &str) -> Option<&'static dyn ImportSource> {
    SOURCES.iter().copied().find(|s| s.id() == id)
}

/// What a picked file is, decided from its content (the name's extension only breaks a tie).
#[derive(Clone, Copy)]
pub enum Detected {
    /// One source reads it.
    Source(&'static dyn ImportSource),
    /// A ClipCraft backup: it goes to Restore, not to a source.
    Backup,
    /// Nothing here reads it.
    Unrecognized,
}

impl std::fmt::Debug for Detected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Detected::Source(s) => write!(f, "Source({})", s.id()),
            Detected::Backup => f.write_str("Backup"),
            Detected::Unrecognized => f.write_str("Unrecognized"),
        }
    }
}

/// The answer of [`detect`]: what the file most likely is, and the other sources that could also
/// read the same file (the person picks between them; ClipCraft never guesses silently).
#[derive(Debug)]
pub struct Detection {
    pub found: Detected,
    pub also: Vec<&'static dyn ImportSource>,
}

impl Detection {
    fn only(found: Detected) -> Self {
        Detection {
            found,
            also: Vec::new(),
        }
    }
}

impl std::fmt::Debug for dyn ImportSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
}

/// A SQLite file's first bytes.
const SQLITE_MAGIC: &[u8] = b"SQLite format 3\0";
/// How much of a database is looked at: its schema is on the first page (at most 64 KB).
const SQLITE_SCHEMA_BYTES: usize = 64 * 1024;

/// Which source reads a file, from its `name` and its `bytes` (the whole file; for a SQLite
/// file the first 64 KB are enough). In this order:
/// 1. SQLite with Maccy's tables is Maccy; any other SQLite file is not recognised.
/// 2. Valid JSON: a ClipCraft backup is [`Detected::Backup`], any other JSON is the JSON source.
/// 3. XML in Clipy's export shape is Clipy (other XML is not recognised).
/// 4. A `.csv` or `.tsv` name whose content reads as CSV is CSV (and text lines could read it).
/// 5. Any other UTF-8 text is text lines (and CSV could read it, when it has columns).
/// 6. Anything else is not recognised.
///
/// Never panics, whatever the bytes.
pub fn detect(name: &str, bytes: &[u8]) -> Detection {
    if bytes.starts_with(SQLITE_MAGIC) {
        let schema = &bytes[..bytes.len().min(SQLITE_SCHEMA_BYTES)];
        let at = |needle: &'static [u8]| {
            schema
                .windows(needle.len())
                .enumerate()
                .filter(move |(_, w)| *w == needle)
                .map(|(i, _)| i)
        };
        // Both tables: `ZHISTORYITEM` on its own, not only as the start of the other's name.
        let item = at(b"ZHISTORYITEM")
            .any(|i| !schema[i + b"ZHISTORYITEM".len()..].starts_with(b"CONTENT"));
        return Detection::only(if item && at(b"ZHISTORYITEMCONTENT").next().is_some() {
            Detected::Source(&Maccy)
        } else {
            Detected::Unrecognized
        });
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Detection::only(Detected::Unrecognized);
    };
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() || text.contains('\0') {
        return Detection::only(Detected::Unrecognized);
    }
    if matches!(
        serde_json::from_str::<Value>(text),
        Ok(Value::Array(_) | Value::Object(_))
    ) {
        return Detection::only(if crate::backup::parse_backup(text).is_ok() {
            Detected::Backup
        } else {
            Detected::Source(&Json)
        });
    }
    let first = text.trim_start();
    // Markup starts with `<` and a name, `?` or `!`; a line like "<3 thanks" is plain text.
    let markup = first.strip_prefix('<').is_some_and(|rest| {
        rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '?' || c == '!')
    });
    if markup {
        let clipy = first.contains("<folders") && first.contains("<snippet");
        return Detection::only(if clipy && Clipy.parse_text(text).is_ok() {
            Detected::Source(&Clipy)
        } else {
            Detected::Unrecognized
        });
    }
    let delimiter = csv_delimiter(text);
    let columns = text.lines().any(|l| l.contains(delimiter));
    let csv_ok = Csv.parse_text(text).is_ok();
    if matches!(ext_of(name).as_str(), "csv" | "tsv") && csv_ok {
        return Detection {
            found: Detected::Source(&Csv),
            also: vec![&TextLines],
        };
    }
    Detection {
        found: Detected::Source(&TextLines),
        also: if csv_ok && columns {
            vec![&Csv]
        } else {
            Vec::new()
        },
    }
}

fn ext_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

// ------------------------------------------------------------------ Clipy

/// Clipy's snippets export (XML).
pub struct Clipy;

impl ImportSource for Clipy {
    fn id(&self) -> &'static str {
        "clipy"
    }
    fn name(&self) -> &'static str {
        "Clipy"
    }
    fn brings(&self) -> &'static str {
        "Folders and snippets. Clipy keeps its history in its own database, which can't be read."
    }
    fn how(&self) -> &'static str {
        "In Clipy, open Edit Snippets and choose Export. Pick that XML file."
    }
    fn extensions(&self) -> &'static [&'static str] {
        &["xml"]
    }
    fn parse_text(&self, text: &str) -> Result<Parsed, ImportError> {
        if !text
            .trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with('<')
        {
            return Err(ImportError::NotFormat(self.name()));
        }
        let file = parse_snippets(text).map_err(|e| match e {
            ImportError::Empty => ImportError::NotFormat(self.name()),
            e => e,
        })?;
        Ok(Parsed {
            folders: file,
            ..Default::default()
        })
    }
}

// ------------------------------------------------------------------ Maccy

/// Maccy's `Storage.sqlite`.
pub struct Maccy;

/// Seconds between 1970-01-01 and 2001-01-01, the zero of Core Data dates.
const CORE_DATA_EPOCH: f64 = 978_307_200.0;

fn core_data_date(v: Option<f64>) -> Option<u64> {
    let secs = v? + CORE_DATA_EPOCH;
    (secs.is_finite() && (1.0..1e12).contains(&secs)).then_some(secs as u64)
}

impl ImportSource for Maccy {
    fn id(&self) -> &'static str {
        "maccy"
    }
    fn name(&self) -> &'static str {
        "Maccy"
    }
    fn brings(&self) -> &'static str {
        "The text history, with when each item was copied. Pinned items stay pinned. Pictures and files are left out."
    }
    fn how(&self) -> &'static str {
        "Quit Maccy, then pick Storage.sqlite from its folder: Library/Application Support/Maccy. ClipCraft only reads a copy and never changes the original."
    }
    fn extensions(&self) -> &'static [&'static str] {
        &["sqlite", "db"]
    }
    fn parse_text(&self, _text: &str) -> Result<Parsed, ImportError> {
        // A database is binary: it is read from its file (`parse_file`), never as text.
        Err(ImportError::NotFormat(self.name()))
    }
    fn parse_file(&self, path: &Path, host: &dyn Host) -> Result<Parsed, ImportError> {
        parse_maccy_db(path, host)
    }
}

/// A copy of a database (and its write-ahead log, which holds the newest copies) in a folder of
/// its own, removed afterwards: the original is never opened, so it can't be changed.
struct DbCopy {
    dir: std::path::PathBuf,
    db: std::path::PathBuf,
}

impl DbCopy {
    fn new(path: &Path, host: &dyn Host, base: &Path) -> Result<Self, ImportError> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let size = std::fs::metadata(path)?.len();
        if size > MAX_DB_BYTES {
            return Err(ImportError::TooLarge(size));
        }
        let dir = base.join(format!(
            "clipcraft-import-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        host.private_dir(&dir)?;
        let copy = Self {
            db: dir.join("source.sqlite"),
            dir,
        };
        std::fs::copy(path, &copy.db)?;
        for suffix in ["-wal", "-shm"] {
            let mut side = path.as_os_str().to_owned();
            side.push(suffix);
            let side = std::path::PathBuf::from(side);
            if side.is_file() {
                let mut to = copy.db.as_os_str().to_owned();
                to.push(suffix);
                let _ = std::fs::copy(&side, std::path::PathBuf::from(to));
            }
        }
        Ok(copy)
    }
}

impl Drop for DbCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Maccy's history from its database file (a copy of it is read). `NotFormat` when it isn't a
/// SQLite file or hasn't Maccy's tables.
pub fn parse_maccy_db(path: &Path, host: &dyn Host) -> Result<Parsed, ImportError> {
    parse_maccy_db_in(path, host, &std::env::temp_dir())
}

/// [`parse_maccy_db`] with the folder that holds the temporary copy chosen by the caller (a
/// test gives it a folder of its own, so it can prove the copy is gone).
fn parse_maccy_db_in(path: &Path, host: &dyn Host, base: &Path) -> Result<Parsed, ImportError> {
    let copy = DbCopy::new(path, host, base)?;
    let not_maccy = |_: rusqlite::Error| ImportError::NotFormat("Maccy");
    let conn = rusqlite::Connection::open_with_flags(
        &copy.db,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(not_maccy)?;
    // A file from outside is data, not a program: no triggers or views from it run, and
    // nothing in it is trusted.
    use rusqlite::config::DbConfig;
    let _ = conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true);
    let _ = conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false);
    let _ = conn.pragma_update(None, "query_only", true);
    // A value over the text limit is not read into memory at all (pictures can be large); the
    // item then counts as unusable.
    let sql = format!(
        "SELECT i.Z_PK, i.ZPIN, i.ZLASTCOPIEDAT, i.ZFIRSTCOPIEDAT, i.ZNUMBEROFCOPIES, \
                c.ZTYPE, CASE WHEN length(CAST(c.ZVALUE AS BLOB)) > {MAX_TEXT_BYTES} \
                              THEN NULL ELSE c.ZVALUE END \
         FROM ZHISTORYITEM i LEFT JOIN ZHISTORYITEMCONTENT c ON c.ZITEM = i.Z_PK \
         ORDER BY i.ZLASTCOPIEDAT DESC, i.Z_PK DESC, c.Z_PK"
    );
    let mut q = conn.prepare(&sql).map_err(not_maccy)?;
    let rows = q
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1).unwrap_or(None),
                r.get::<_, Option<f64>>(2).unwrap_or(None),
                r.get::<_, Option<f64>>(3).unwrap_or(None),
                r.get::<_, Option<i64>>(4).unwrap_or(None),
                r.get::<_, Option<String>>(5).unwrap_or(None),
                r.get::<_, Option<Vec<u8>>>(6).unwrap_or(None),
            ))
        })
        .map_err(not_maccy)?;
    let mut out = Parsed::default();
    // Rows come one per content of an item: the item's text is the one content of the text
    // type; an item with none (a picture, a file) is counted once.
    let mut current: Option<(i64, Option<ImportText>)> = None;
    let finish = |out: &mut Parsed, cur: Option<(i64, Option<ImportText>)>| {
        if let Some((_, item)) = cur {
            match item {
                Some(i) => out.push_text(i),
                None => out.unusable += 1,
            }
        }
    };
    for row in rows {
        let Ok((pk, pin, last, first, copies, kind, value)) = row else {
            out.unusable += 1;
            continue;
        };
        if current.as_ref().map(|c| c.0) != Some(pk) {
            let done = current.take();
            finish(&mut out, done);
            current = Some((pk, None));
        }
        if kind.as_deref() == Some("public.utf8-plain-text")
            && let Some(text) = value.and_then(|v| String::from_utf8(v).ok())
            && let Some(slot) = current.as_mut()
            && slot.1.is_none()
        {
            let copied = core_data_date(last);
            slot.1 = Some(ImportText {
                text,
                copied,
                first_copied: core_data_date(first),
                copies: copies.unwrap_or(1).clamp(1, 1_000_000) as u32,
                pinned: pin.as_deref().is_some_and(|p| !p.is_empty()),
                // Maccy's pin key, held here until the places are worked out below.
                title: pin.filter(|p| !p.is_empty()),
                pin_order: 0,
                rich: None,
                files: None,
            });
        }
    }
    finish(&mut out, current.take());
    // Maccy's pins are keys (b, c, …) shown in key order: that order is kept as their places.
    let mut keyed: Vec<(String, usize)> = out
        .history
        .iter()
        .enumerate()
        .filter_map(|(i, h)| h.title.clone().map(|k| (k, i)))
        .collect();
    keyed.sort();
    for (place, (_, i)) in keyed.into_iter().enumerate() {
        out.history[i].pin_order = place as u32 + 1;
    }
    for h in &mut out.history {
        h.title = None;
    }
    if out.history.is_empty() && out.unusable == 0 {
        return Err(ImportError::Nothing);
    }
    Ok(out)
}

// ------------------------------------------------------------------ Text lines

/// A plain text file: each line is one history item.
pub struct TextLines;

impl ImportSource for TextLines {
    fn id(&self) -> &'static str {
        "text"
    }
    fn name(&self) -> &'static str {
        "Text file"
    }
    fn brings(&self) -> &'static str {
        "Each line becomes one history item, the first line at the top. Blank lines are skipped."
    }
    fn how(&self) -> &'static str {
        "Any plain text file with one thing to keep per line."
    }
    fn extensions(&self) -> &'static [&'static str] {
        &["txt", "text"]
    }
    fn parse_text(&self, text: &str) -> Result<Parsed, ImportError> {
        let mut out = Parsed::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            out.push_text(ImportText {
                text: line.to_string(),
                copies: 1,
                ..Default::default()
            });
        }
        if out.history.is_empty() && out.unusable == 0 {
            return Err(ImportError::Nothing);
        }
        Ok(out)
    }
}

// ------------------------------------------------------------------ CSV

/// A CSV file: with a title and a text column, snippets; with one column, history items.
pub struct Csv;

/// The records of a CSV text (RFC 4180 style: quotes, doubled quotes, line breaks inside quotes;
/// a quote that never closes runs to the end). At most `max` records.
pub fn csv_records(text: &str, delim: char, max: usize) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut was_quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() && !was_quoted => {
                quoted = true;
                was_quoted = true;
            }
            c if c == delim => {
                row.push(std::mem::take(&mut field));
                was_quoted = false;
            }
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                was_quoted = false;
                if row.iter().any(|f| !f.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
                if rows.len() >= max {
                    return rows;
                }
            }
            c => field.push(c),
        }
    }
    row.push(field);
    if row.iter().any(|f| !f.is_empty()) && rows.len() < max {
        rows.push(row);
    }
    rows
}

/// `,`, `;` or a tab: whichever the first line has most of outside quotes.
fn csv_delimiter(text: &str) -> char {
    let first = text
        .trim_start_matches('\u{feff}')
        .lines()
        .next()
        .unwrap_or("");
    let mut quoted = false;
    let mut counts = [0usize; 3];
    for c in first.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => counts[0] += 1,
            ';' if !quoted => counts[1] += 1,
            '\t' if !quoted => counts[2] += 1,
            _ => {}
        }
    }
    let best = (0..3)
        .max_by_key(|i| (counts[*i], std::cmp::Reverse(*i)))
        .unwrap_or(0);
    if counts[best] == 0 {
        ','
    } else {
        [',', ';', '\t'][best]
    }
}

const TITLE_KEYS: &[&str] = &[
    "title",
    "name",
    "label",
    "abbreviation",
    "trigger",
    "shortcut",
];
const CONTENT_KEYS: &[&str] = &[
    "content",
    "text",
    "body",
    "snippet",
    "expansion",
    "replace",
    "phrase",
    "value",
];
const FOLDER_KEYS: &[&str] = &["folder", "group", "category", "collection"];

fn column(header: &[String], keys: &[&str]) -> Option<usize> {
    keys.iter()
        .find_map(|k| header.iter().position(|h| h.trim().eq_ignore_ascii_case(k)))
}

impl ImportSource for Csv {
    fn id(&self) -> &'static str {
        "csv"
    }
    fn name(&self) -> &'static str {
        "CSV file"
    }
    fn brings(&self) -> &'static str {
        "A header row with title and content columns (and optionally folder) gives snippets in folders. Without a header, two columns are a title and a text, and one column is history items."
    }
    fn how(&self) -> &'static str {
        "Save the table as CSV from a spreadsheet or another tool. Commas, semicolons and tabs all work."
    }
    fn extensions(&self) -> &'static [&'static str] {
        &["csv", "tsv"]
    }
    fn parse_text(&self, text: &str) -> Result<Parsed, ImportError> {
        let rows = csv_records(text, csv_delimiter(text), MAX_ITEMS + 1);
        let mut out = Parsed::default();
        let Some(first) = rows.first() else {
            return Err(ImportError::Nothing);
        };
        let (t, c, f) = (
            column(first, TITLE_KEYS),
            column(first, CONTENT_KEYS),
            column(first, FOLDER_KEYS),
        );
        let get =
            |r: &[String], i: Option<usize>| i.and_then(|i| r.get(i)).cloned().unwrap_or_default();
        if let Some(c) = c.filter(|c| Some(*c) != t) {
            for r in &rows[1..] {
                let folder = get(r, f);
                let folder = if folder.trim().is_empty() {
                    "Imported"
                } else {
                    folder.trim()
                };
                out.push_snippet(folder, &get(r, t), get(r, Some(c)));
            }
        } else {
            let two = rows.iter().any(|r| r.len() >= 2);
            for r in &rows {
                if two {
                    out.push_snippet(
                        "Imported",
                        r.first().map_or("", String::as_str),
                        r.get(1).cloned().unwrap_or_default(),
                    );
                } else {
                    out.push_text(ImportText {
                        text: r[0].trim().to_string(),
                        copies: 1,
                        ..Default::default()
                    });
                }
            }
        }
        if out.is_empty() && out.unusable == 0 {
            return Err(ImportError::Nothing);
        }
        Ok(out)
    }
}

// ------------------------------------------------------------------ JSON

/// A JSON file: a list of texts, a list of objects (snippets or history items), ClipCraft's own
/// history export, or a ClipCraft backup.
pub struct Json;

use serde_json::{Map, Value};

fn field<'a>(o: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|k| {
        o.iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(k))
            .map(|(_, v)| v)
    })
}

fn field_str(o: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    field(o, keys).and_then(Value::as_str).map(str::to_string)
}

/// A date in a file: Unix seconds or milliseconds, or text `parse_local_time` reads.
fn when(v: &Value) -> Option<u64> {
    match v {
        Value::Number(n) => {
            let x = n.as_f64()?;
            let secs = if x > 1e11 { x / 1000.0 } else { x };
            (secs.is_finite() && (1.0..1e12).contains(&secs)).then_some(secs as u64)
        }
        Value::String(s) => clipcraft_model::dates::parse_local_time(s).or_else(|| {
            s.trim()
                .parse::<f64>()
                .ok()
                .and_then(|x| when(&serde_json::json!(x)))
        }),
        _ => None,
    }
}

const HISTORY_KEYS: &[&str] = &[
    "copied",
    "date",
    "time",
    "created",
    "createdat",
    "lastcopiedat",
    "timestamp",
    "pinned",
    "pin",
];

impl ImportSource for Json {
    fn id(&self) -> &'static str {
        "json"
    }
    fn name(&self) -> &'static str {
        "JSON file"
    }
    fn brings(&self) -> &'static str {
        "A list of texts gives history items. A list of objects with a title and a text (and optionally a folder) gives snippets; with a date or pinned, history items. ClipCraft's history export works too."
    }
    fn how(&self) -> &'static str {
        "Any JSON file shaped like that: text, content, title, name, folder, copied, pinned."
    }
    fn extensions(&self) -> &'static [&'static str] {
        &["json"]
    }
    fn parse_text(&self, text: &str) -> Result<Parsed, ImportError> {
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        let mut out = Parsed::default();
        match v {
            Value::Object(o) if o.contains_key("snippets") || o.contains_key("history") => {
                // A ClipCraft backup: its snippets and history (settings are for Restore).
                return crate::backup::parse_backup(text)
                    .map(|b| b.parsed)
                    .map_err(|_| ImportError::NotFormat(self.name()));
            }
            Value::Array(list) => {
                // A ClipCraft folder export: a list of folders with snippets.
                if list
                    .iter()
                    .any(|x| x.get("snippets").is_some_and(Value::is_array))
                {
                    return parse_snippets(text).map(|file| Parsed {
                        folders: file,
                        ..Default::default()
                    });
                }
                for item in list {
                    json_item(&mut out, item);
                }
            }
            Value::Object(o) => json_item(&mut out, Value::Object(o)),
            _ => return Err(ImportError::NotFormat(self.name())),
        }
        if out.is_empty() && out.unusable == 0 {
            return Err(ImportError::Nothing);
        }
        Ok(out)
    }
}

/// One entry of a JSON list: a text, a history row `[copied, text, pinned, title?]`, or an object.
fn json_item(out: &mut Parsed, item: Value) {
    match item {
        Value::String(s) => out.push_text(ImportText {
            text: s,
            copies: 1,
            ..Default::default()
        }),
        Value::Array(a) => {
            // ClipCraft's "Export history": [copied, text, pinned] and a title after a pin.
            let text = a.get(1).and_then(Value::as_str).map(str::to_string);
            if let Some(text) = text {
                out.push_text(ImportText {
                    text,
                    copied: a.first().and_then(when),
                    copies: 1,
                    pinned: a.get(2).and_then(Value::as_bool).unwrap_or(false),
                    title: a.get(3).and_then(Value::as_str).map(str::to_string),
                    ..Default::default()
                });
            } else {
                out.unusable += 1;
            }
        }
        Value::Object(o) => {
            let Some(content) = field_str(&o, CONTENT_KEYS) else {
                out.unusable += 1;
                return;
            };
            let title = field_str(&o, TITLE_KEYS);
            let is_history = HISTORY_KEYS.iter().any(|k| field(&o, &[k]).is_some());
            if let Some(title) = title.filter(|_| !is_history) {
                let folder = field_str(&o, FOLDER_KEYS).unwrap_or_default();
                let folder = if folder.trim().is_empty() {
                    "Imported"
                } else {
                    folder.trim()
                };
                out.push_snippet(folder, &title, content);
            } else {
                let pinned = field(&o, &["pinned", "pin"]).is_some_and(|v| match v {
                    Value::Bool(b) => *b,
                    Value::String(s) => !s.is_empty(),
                    _ => false,
                });
                out.push_text(ImportText {
                    text: content,
                    copied: field(
                        &o,
                        &[
                            "copied",
                            "date",
                            "time",
                            "created",
                            "createdat",
                            "lastcopiedat",
                            "timestamp",
                        ],
                    )
                    .and_then(when),
                    copies: 1,
                    pinned,
                    title: field_str(&o, TITLE_KEYS),
                    ..Default::default()
                });
            }
        }
        _ => out.unusable += 1,
    }
}

/// What the tests run on a file's text: every text source on it.
#[cfg(test)]
fn parse_any(text: &str) -> usize {
    SOURCES
        .iter()
        .filter_map(|s| s.parse_text(text).ok())
        .map(|p| p.snippet_count() + p.history.len())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(p: &Parsed) -> Vec<&str> {
        p.history.iter().map(|h| h.text.as_str()).collect()
    }

    /// Clipy's export, as `CPYSnippetsEditorWindowController` writes it (AEXML, indented).
    const CLIPY: &str = r#"<?xml version="1.0" encoding="utf-8" standalone="no"?>
<folders>
    <folder>
        <title>Work</title>
        <snippets>
            <snippet>
                <title>Greeting</title>
                <content>Hello &amp; welcome</content>
            </snippet>
        </snippets>
    </folder>
    <folder>
        <title>Home</title>
        <snippets/>
    </folder>
</folders>"#;

    #[test]
    fn clipys_export_comes_through_the_generic_importer() {
        let p = Clipy.parse_text(CLIPY).unwrap();
        assert_eq!(p.folders.folders.len(), 2);
        assert_eq!(p.folders.folders[0].name, "Work");
        assert_eq!(p.folders.folders[0].snippets[0].title, "Greeting");
        assert_eq!(p.folders.folders[0].snippets[0].content, "Hello & welcome");
        assert!(p.history.is_empty());
        assert!(matches!(
            Clipy.parse_text("not xml"),
            Err(ImportError::NotFormat("Clipy"))
        ));
        assert!(matches!(
            Clipy.parse_text("<other/>"),
            Err(ImportError::NotFormat("Clipy"))
        ));
    }

    #[test]
    fn text_lines_become_history_in_file_order() {
        let p = TextLines
            .parse_text("\u{feff}first\n\n  second  \r\nthird")
            .unwrap();
        assert_eq!(texts(&p), ["first", "second", "third"]);
        assert!(matches!(
            TextLines.parse_text(" \n\n"),
            Err(ImportError::Nothing)
        ));
        let long = "x".repeat(MAX_TEXT_BYTES + 1);
        let p = TextLines.parse_text(&format!("ok\n{long}")).unwrap();
        assert_eq!((p.history.len(), p.unusable), (1, 1));
    }

    #[test]
    fn csv_with_a_header_gives_snippets_in_folders() {
        let text =
            "Folder;Title;Content\nWork;Sign-off;\"Best,\nMe\"\nWork;Hi;Hello\n;Loose;Text\n";
        let p = Csv.parse_text(text).unwrap();
        let f = &p.folders.folders;
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].name, "Work");
        assert_eq!(f[0].snippets[0].content, "Best,\nMe");
        assert_eq!(f[0].snippets.len(), 2);
        assert_eq!(f[1].name, "Imported");
        // Names of columns in any case, and a name column with a body column.
        let p = Csv.parse_text("NAME,BODY\na,b\n").unwrap();
        assert_eq!(p.folders.folders[0].snippets[0].title, "a");
        assert_eq!(p.folders.folders[0].snippets[0].content, "b");
    }

    #[test]
    fn csv_without_a_header() {
        let p = Csv.parse_text("one\ntwo\n\"three, four\"\n").unwrap();
        assert_eq!(texts(&p), ["one", "two", "three, four"]);
        let p = Csv.parse_text("addr\t12 Main St\nmail\ta@b.c\n").unwrap();
        assert_eq!(p.folders.folders[0].snippets[1].title, "mail");
        assert_eq!(p.folders.folders[0].snippets[1].content, "a@b.c");
        assert!(matches!(Csv.parse_text(""), Err(ImportError::Nothing)));
        // A quote that never closes doesn't loop or panic.
        let p = Csv.parse_text("a,\"b\nc").unwrap();
        assert_eq!(p.folders.folders[0].snippets[0].content, "b\nc");
    }

    #[test]
    fn json_in_its_shapes() {
        let p = Json.parse_text(r#"["a", "b", 3, "  "]"#).unwrap();
        assert_eq!(texts(&p), ["a", "b"]);
        assert_eq!(p.unusable, 1, "the number");

        let p = Json
            .parse_text(r#"[{"title":"Sig","content":"Thanks","folder":"Mail"},{"text":"clip","copied":"2026-11-24 20:37","pinned":true,"title":"Mine"}]"#)
            .unwrap();
        assert_eq!(p.folders.folders[0].name, "Mail");
        assert_eq!(p.folders.folders[0].snippets[0].title, "Sig");
        assert_eq!(p.history.len(), 1);
        assert!(p.history[0].pinned && p.history[0].copied.is_some());
        assert_eq!(p.history[0].title.as_deref(), Some("Mine"));

        // ClipCraft's "Export history": [copied, text, pinned] with a title only on a pin.
        let p = Json
            .parse_text(
                r#"[["2026-11-24 20:37","old",false],["2026-11-24 20:38","pin",true,"Name"]]"#,
            )
            .unwrap();
        assert_eq!(texts(&p), ["old", "pin"]);
        assert_eq!(p.history[1].title.as_deref(), Some("Name"));
        assert!(p.history[1].pinned);

        // Milliseconds, seconds and RFC 3339.
        assert_eq!(
            when(&serde_json::json!(1_700_000_000_000u64)),
            Some(1_700_000_000)
        );
        assert_eq!(when(&serde_json::json!(1_700_000_000)), Some(1_700_000_000));
        assert_eq!(
            when(&serde_json::json!("2023-11-14T22:13:20Z")),
            Some(1_700_000_000)
        );
        assert_eq!(when(&serde_json::json!("nope")), None);

        assert!(Json.parse_text("{").is_err());
        assert!(matches!(Json.parse_text("[]"), Err(ImportError::Nothing)));
        assert!(Json.parse_text("42").is_err());
    }

    fn unique_dir(name: &str) -> std::path::PathBuf {
        let d = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A database built by hand with Maccy 2's Core Data tables, as its SwiftData store makes them.
    fn maccy_fixture(path: &Path) {
        let c = rusqlite::Connection::open(path).unwrap();
        c.execute_batch(
            "CREATE TABLE ZHISTORYITEM (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, \
                ZNUMBEROFCOPIES INTEGER, ZFIRSTCOPIEDAT TIMESTAMP, ZLASTCOPIEDAT TIMESTAMP, \
                ZAPPLICATION VARCHAR, ZPIN VARCHAR, ZTITLE VARCHAR);
             CREATE TABLE ZHISTORYITEMCONTENT (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, \
                ZITEM INTEGER, ZTYPE VARCHAR, ZVALUE BLOB);
             INSERT INTO ZHISTORYITEM VALUES (1,1,1,3,785000000.0,786000000.0,'com.apple.Terminal','b','alpha');
             INSERT INTO ZHISTORYITEM VALUES (2,1,1,1,787000000.0,787000000.0,NULL,NULL,'beta');
             INSERT INTO ZHISTORYITEM VALUES (3,1,1,1,788000000.0,788000000.0,NULL,NULL,'(image)');
             INSERT INTO ZHISTORYITEM VALUES (4,1,1,1,NULL,NULL,NULL,NULL,'none');
             INSERT INTO ZHISTORYITEMCONTENT VALUES (1,2,1,1,'public.utf8-plain-text',CAST('alpha text' AS BLOB));
             INSERT INTO ZHISTORYITEMCONTENT VALUES (2,2,1,1,'public.html',CAST('<b>alpha</b>' AS BLOB));
             INSERT INTO ZHISTORYITEMCONTENT VALUES (3,2,1,2,'public.utf8-plain-text',CAST('beta text' AS BLOB));
             INSERT INTO ZHISTORYITEMCONTENT VALUES (4,2,1,3,'public.png',x'89504e47');
             INSERT INTO ZHISTORYITEMCONTENT VALUES (5,2,1,4,'public.utf8-plain-text',x'fffe');",
        )
        .unwrap();
    }

    #[test]
    fn maccys_database_is_read_from_a_copy() {
        let dir = unique_dir("maccy");
        let db = dir.join("Storage.sqlite");
        maccy_fixture(&db);
        let before = std::fs::read(&db).unwrap();
        assert_eq!(found_id("Storage.sqlite", &before), Some("maccy"));
        let p = Maccy.parse_file(&db, &PlainHost).unwrap();
        // Newest first: beta (787000000), then alpha (786000000); the picture and the item
        // whose text isn't UTF-8 are counted, not imported.
        assert_eq!(texts(&p), ["beta text", "alpha text"]);
        assert_eq!(p.unusable, 2);
        let alpha = &p.history[1];
        assert!(alpha.pinned);
        assert_eq!((alpha.pin_order, alpha.title.as_deref()), (1, None));
        assert_eq!(p.history[0].pin_order, 0);
        assert_eq!(alpha.copied, Some(786_000_000 + 978_307_200));
        assert_eq!(alpha.first_copied, Some(785_000_000 + 978_307_200));
        assert_eq!(alpha.copies, 3);
        assert!(!p.history[0].pinned);
        assert_eq!(
            std::fs::read(&db).unwrap(),
            before,
            "the original is untouched"
        );
        // The copies go to a folder of this test alone, so another test's copy can't be mistaken
        // for it; once the read is over, nothing is left in that folder.
        let tmp = dir.join("copies");
        std::fs::create_dir_all(&tmp).unwrap();
        let again = parse_maccy_db_in(&db, &PlainHost, &tmp).unwrap();
        assert_eq!(texts(&again), ["beta text", "alpha text"]);
        assert_eq!(
            std::fs::read_dir(&tmp).unwrap().count(),
            0,
            "the copy is removed"
        );
        // Not a database, and a database that isn't Maccy's.
        let junk = dir.join("junk.sqlite");
        std::fs::write(&junk, b"this is not sqlite").unwrap();
        assert!(matches!(
            Maccy.parse_file(&junk, &PlainHost),
            Err(ImportError::NotFormat("Maccy"))
        ));
        let other = dir.join("other.sqlite");
        rusqlite::Connection::open(&other)
            .unwrap()
            .execute_batch("CREATE TABLE t (x);")
            .unwrap();
        assert_eq!(
            found_id("other.sqlite", &std::fs::read(&other).unwrap()),
            None,
            "a SQLite file with another schema is not recognised"
        );
        assert!(matches!(
            Maccy.parse_file(&other, &PlainHost),
            Err(ImportError::NotFormat("Maccy"))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The id of the source `detect` picks; `None` for not recognised and for a backup.
    fn found_id(name: &str, bytes: &[u8]) -> Option<&'static str> {
        match detect(name, bytes).found {
            Detected::Source(s) => Some(s.id()),
            _ => None,
        }
    }

    fn also_ids(name: &str, bytes: &[u8]) -> Vec<&'static str> {
        detect(name, bytes).also.iter().map(|s| s.id()).collect()
    }

    /// Each rule of `detect`, in its order, and the ties (#342).
    #[test]
    fn detection_follows_the_rules_in_order() {
        // 2. JSON: a backup goes to Restore, other JSON to the JSON source, by content not name.
        let backup = br#"{"app":"ClipCraft","version":"0.8.2","settings":{"max_history":9}}"#;
        assert!(matches!(detect("x.txt", backup).found, Detected::Backup));
        assert_eq!(found_id("export.txt", br#"["a","b"]"#), Some("json"));
        assert_eq!(
            found_id("no-extension", br#"{"title":"t","text":"x"}"#),
            Some("json")
        );
        // A JSON file named .csv is still JSON.
        assert_eq!(found_id("a.csv", br#"[{"text":"x"}]"#), Some("json"));
        // A bare number is text, not JSON.
        assert_eq!(found_id("n.json", b"42"), Some("text"));
        // 3. Clipy's XML, whatever the name; other XML is not recognised.
        assert_eq!(found_id("snippets.txt", CLIPY.as_bytes()), Some("clipy"));
        assert!(also_ids("snippets.xml", CLIPY.as_bytes()).is_empty());
        assert!(matches!(
            detect("a.xml", b"<other/>").found,
            Detected::Unrecognized
        ));
        assert!(matches!(
            detect("a.xml", b"<folders><folder></folders>").found,
            Detected::Unrecognized
        ));
        // 4. CSV by extension and content; text lines could read it too.
        let csv = b"title,text\nHi,Hello\n";
        assert_eq!(found_id("a.csv", csv), Some("csv"));
        assert_eq!(also_ids("a.csv", csv), ["text"]);
        assert_eq!(found_id("a.tsv", b"title\ttext\nHi\tHello\n"), Some("csv"));
        // 5. Other text is text lines; with columns, CSV is offered, never chosen silently.
        assert_eq!(found_id("a.txt", b"one\ntwo\n"), Some("text"));
        assert!(also_ids("a.txt", b"one\ntwo\n").is_empty());
        assert_eq!(found_id("a.txt", csv), Some("text"));
        assert_eq!(also_ids("a.txt", csv), ["csv"]);
        assert_eq!(found_id("notes", b"hello"), Some("text"));
        assert_eq!(found_id("a.csv", b"just one line\nanother\n"), Some("csv"));
        // 6. Not recognised: binary, not UTF-8, empty, another SQLite schema.
        for (name, bytes) in [
            ("a.bin", &b"\xff\xfe\x00\x01"[..]),
            ("a.txt", &b""[..]),
            ("a.txt", &b"  \n "[..]),
            ("a.txt", &b"ab\0cd"[..]),
            ("a.sqlite", &b"SQLite format 3\0 and nothing else"[..]),
            ("a.png", &b"\x89PNG\r\n\x1a\n"[..]),
        ] {
            assert!(
                matches!(detect(name, bytes).found, Detected::Unrecognized),
                "{name}"
            );
        }
        // 1. SQLite with Maccy's tables, and only then.
        let mut db = b"SQLite format 3\0".to_vec();
        db.extend_from_slice(
            b"CREATE TABLE ZHISTORYITEM (a); CREATE TABLE ZHISTORYITEMCONTENT (b);",
        );
        assert_eq!(found_id("whatever", &db), Some("maccy"));
        db.truncate(16);
        db.extend_from_slice(b"CREATE TABLE ZHISTORYITEM (a);");
        assert_eq!(found_id("Storage.sqlite", &db), None);
        db.truncate(16);
        db.extend_from_slice(b"CREATE TABLE ZHISTORYITEMCONTENT (b);");
        assert_eq!(
            found_id("Storage.sqlite", &db),
            None,
            "the content table alone is not Maccy"
        );
        // Maccy's table names in a text, JSON or CSV file never make it Maccy (SQLite first).
        let words = b"ZHISTORYITEM ZHISTORYITEMCONTENT\nsecond line\n";
        assert_eq!(found_id("Storage.sqlite", words), Some("text"));
        assert_eq!(
            found_id("a.json", br#"["ZHISTORYITEM","ZHISTORYITEMCONTENT"]"#),
            Some("json")
        );
        // Text that starts with `<` but is not markup is text lines.
        assert_eq!(found_id("a.txt", b"<3 thanks\nsee you\n"), Some("text"));
        assert!(matches!(
            detect("a.txt", b"<?xml version=\"1.0\"?><a/>").found,
            Detected::Unrecognized
        ));
        // A byte order mark does not hide the format.
        assert_eq!(found_id("a.txt", b"\xef\xbb\xbf[\"x\"]"), Some("json"));
    }

    #[test]
    fn detection_never_panics() {
        for bytes in [
            &b""[..],
            b"\xef\xbb",
            b"[",
            b"<",
            b"SQLite format 3",
            &[0xff; 70_000],
        ] {
            let _ = detect("x", bytes);
            let _ = detect("", bytes);
        }
    }

    #[test]
    fn nothing_panics_on_odd_input() {
        for text in [
            "",
            "\0",
            "[",
            "{\"snippets\":5}",
            "[[1]]",
            "[{}]",
            "<folders><folder></folders>",
            "\"\"\"\"",
            ",,,\n,,,",
            "[[null,null]]",
            "{\"history\":[{}]}",
            &"[".repeat(500),
            &"<folder>".repeat(500),
        ] {
            let _ = parse_any(text);
        }
    }

    #[test]
    fn the_list_is_complete() {
        for s in SOURCES {
            assert!(!s.name().is_empty() && !s.brings().is_empty() && !s.how().is_empty());
            assert!(!s.extensions().is_empty());
            assert_eq!(source(s.id()).unwrap().id(), s.id());
        }
        let mut ids: Vec<_> = SOURCES.iter().map(|s| s.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SOURCES.len());
    }
}
