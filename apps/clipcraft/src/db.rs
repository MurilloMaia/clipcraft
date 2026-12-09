//! The history on disk, in SQLite (`history.db`).
//!
//! Each saved item is one row, so a new copy writes one row instead of rewriting the whole
//! history, and a crash mid-write can't corrupt it (write-ahead log). The order of the list is
//! kept with a `rank` number that only changes for items that moved, so moving an item to the
//! top rewrites just that item. Temporary and hidden items are never written.

use crate::store::Clip;
use crate::sync::LockExt;
use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub struct HistoryDb {
    conn: Connection,
    /// Where the file is (the search index opens its own read-only connection to it).
    path: std::path::PathBuf,
    /// What the full-text index holds, shared with [`crate::text_index::TextIndex`] (#234).
    index: Arc<Mutex<crate::text_index::Shared>>,
    /// The index was checked (and made again if it didn't match) since the history was known to
    /// read: done by the first `load` or `sync`, never by `open`, so a database that can't be
    /// read is left byte for byte.
    index_checked: bool,
    /// A text was taken out of the index (deleted or changed) since it was last merged: its
    /// trigrams are still in the index's segments (FTS5 only marks a deleted entry until the
    /// segments are merged), so the next scrub merges them (`optimize`). Kept in `meta` too, so a
    /// crash or a quit between the delete and the scrub doesn't forget it.
    index_dirty: bool,
    /// Step 8 freed the old index's pages in a file with rows: the first `sync` rebuilds the file
    /// once so it shrinks (kept in `meta` until done).
    shrink_pending: bool,
    /// Closing must not checkpoint a write-ahead log that was already there when it was opened
    /// (left by a crash) until the history has been read to the end: if it can't be, the file
    /// is left byte for byte. Set by `open` when there was such a log; cleared by the first
    /// full `load` or `sync`.
    guard_wal: bool,
    /// id → fingerprint of the row as last written (to write only what changed). In memory
    /// only, never saved, so `DefaultHasher` is fine here.
    saved: HashMap<u64, u64>,
    /// id → rank (bigger = higher in the list).
    ranks: HashMap<u64, i64>,
    next_rank: i64,
    saved_next_id: u64,
}

fn row_hash(json: &str, rank: i64) -> u64 {
    let mut h = DefaultHasher::new();
    json.hash(&mut h);
    rank.hash(&mut h);
    h.finish()
}

/// One schema step: the version it brings the database to, and the change. It runs inside the
/// transaction that also sets `PRAGMA user_version` to that version.
pub type Migration = (u32, fn(&Transaction) -> rusqlite::Result<()>);

/// Every schema step, in order. To change the schema, add one at the end with the next number
/// (never edit or reorder one that has shipped); see "Changing the database schema" in
/// CONTRIBUTING.md.
pub const MIGRATIONS: &[Migration] = &[
    (1, create_tables),
    (2, rehash_rows),
    (3, pin_places),
    (4, files_kind),
    (5, picture_text),
    (6, rich_formatting),
    (7, text_index),
    (8, contentless_index),
];

/// The schema version this build writes and understands (the last migration's).
#[cfg(test)]
pub const SCHEMA_VERSION: u32 = MIGRATIONS[MIGRATIONS.len() - 1].0;

/// 1: the tables, as every version so far has had them (`rank` included).
fn create_tables(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS clips (
             id   INTEGER PRIMARY KEY,
             rank INTEGER NOT NULL,
             data TEXT NOT NULL,
             text TEXT
         );
         CREATE INDEX IF NOT EXISTS clips_rank ON clips(rank);
         CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )
}

/// 3 (#228): pinned items can have a title (the item's `name`) and a place among the pins
/// (`pin_order`). Both are fields of the item's JSON that an older row simply doesn't have: it
/// loads with no title and no place (`serde(default)`), and a row nobody ordered is written
/// exactly as before, so no row is touched here. The step exists to stamp the file: a build that
/// doesn't know pins refuses a database that has them (see [`OpenError::Newer`]) instead of
/// opening it and writing the rows back without the titles and the order.
fn pin_places(_tx: &Transaction) -> rusqlite::Result<()> {
    Ok(())
}

/// 4 (#221): a new kind of item, `{"Files":{"paths":[...]}}` (copied files, by their paths). No
/// row is touched: an older row is not one of them, and a database that never gets one reads as
/// before. The step stamps the file, so a build that doesn't know the kind refuses a database
/// that may have it (see [`OpenError::Newer`]) instead of failing on the rows or dropping them.
fn files_kind(_tx: &Transaction) -> rusqlite::Result<()> {
    Ok(())
}

/// 5 (#227): a picture can carry the text read from it on this computer (the item's `ocr_text`).
/// Like step 3 it is a field of the item's JSON that an older row simply doesn't have (it loads
/// as "not read yet"), so no row is touched. The step stamps the file: a build that doesn't know
/// the field refuses a database that may have it (see [`OpenError::Newer`]) instead of opening
/// it and writing the rows back without the text, which would also start reading every picture
/// again. (It is 5 because #221's `files_kind` took 4 first; nothing else depends on the number.)
fn picture_text(_tx: &Transaction) -> rusqlite::Result<()> {
    Ok(())
}

/// 6 (#220): a text item can keep the formatting it was copied with (its `rich` field: HTML, and
/// RTF where the system gives it). Like step 3 it adds only a field of the item's JSON that an
/// older row doesn't have (it loads with none, `serde(default)`) and a row without any is written
/// as before, so no row is touched here. The step stamps the file: a build that doesn't know the
/// field refuses a database that may have it (see [`OpenError::Newer`]) instead of opening it and
/// writing every changed row back without the formatting.
fn rich_formatting(_tx: &Transaction) -> rusqlite::Result<()> {
    Ok(())
}

/// 7 (#234): the full-text index as 0.12.0 shipped it (a column `text_lc` and an external-content
/// FTS5 table over it, kept by triggers). Step 8 (#324) replaces all of it in the same
/// transaction, so nothing of this survives an open; the step stays as it was released (its code
/// is frozen in [`frozen_v7`]) because a database may be at version 6 or 7, never in between.
fn text_index(tx: &Transaction) -> rusqlite::Result<()> {
    if let Err(e) = frozen_v7::rebuild_index(tx) {
        eprintln!("the search index couldn't be made ({e}); search reads every item instead");
    }
    Ok(())
}

/// 8 (#324): the full-text index without its copy of every text. Step 7 stored each text a
/// third time, lowercased, in a column `text_lc` that fed the index through triggers: about 8 MB
/// of 42 MB at 10,000 items. Now `clips_fts` is a *contentless* FTS5 table (it keeps the trigrams
/// and no text) that the app fills itself, from [`HistoryDb::sync`], with the text folded by
/// [`fold`] (SQLite's own `lower()` knows ASCII only, so it can't do this): the column and the
/// triggers are dropped, and the table is made again from the rows. No row changes except that
/// the column goes (`id`, `rank`, `data` and `text` are as they were).
///
/// Only rows whose `text` column holds text are indexed. An item kind that keeps its words
/// elsewhere (a copied file's paths, #221) has a NULL `text` and is left out; the formatting of
/// a text item (#220) is in `data` only and never indexed; hidden and temporary items are never
/// written to `clips`, so they never reach the index.
///
/// The index is a help and never the source of truth: `clips` has everything, [`ensure_index`]
/// rebuilds the index whenever it is missing or does not match the rows, and a build that can't
/// make it (no FTS5) goes on without it. A file the old index made keeps its free pages until
/// the file is rebuilt: [`HistoryDb::open`] does that once, right after this step.
fn contentless_index(tx: &Transaction) -> rusqlite::Result<()> {
    let freed = drop_old_index(tx)?;
    if freed
        && tx.query_row("SELECT EXISTS(SELECT 1 FROM clips)", [], |r| {
            r.get::<_, bool>(0)
        })?
    {
        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('shrink_pending', '1')
             ON CONFLICT(key) DO NOTHING",
            [],
        )?;
    }
    if let Err(e) = fill_index(tx) {
        eprintln!("the search index couldn't be made ({e}); search reads every item instead");
    }
    Ok(())
}

/// What the index holds is made the way this version makes it. Changing how text is folded or
/// tokenized, or the table's shape, changes this, so every index is made again.
const INDEX_SCHEME: &str = "2";

/// The text as the index (and exact search) sees it: lowercase.
pub fn fold(text: &str) -> String {
    text.to_lowercase()
}

/// The index's table. Contentless (it keeps trigrams, not text) with `contentless_delete`, so a
/// row can be deleted by its id; `secure-delete` removes a deleted row's entries from the index's
/// own pages (and, with `PRAGMA secure_delete`, zeroes them) instead of only marking them, so
/// removed text doesn't stay readable there (see [`HistoryDb::scrub`]). The rowid is the item's
/// id.
const CREATE_INDEX: &str = "CREATE VIRTUAL TABLE clips_fts USING fts5(
         folded, content = '', contentless_delete = 1,
         tokenize = 'trigram case_sensitive 1', detail = column);
     INSERT INTO clips_fts(clips_fts, rank) VALUES ('secure-delete', 1);";

/// Remove what the earlier index (step 7) left: its triggers and table, and the column `text_lc`.
/// Returns whether that column was there.
fn drop_old_index(conn: &Connection) -> rusqlite::Result<bool> {
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS clips_fts_ai;
         DROP TRIGGER IF EXISTS clips_fts_ad;
         DROP TRIGGER IF EXISTS clips_fts_au;
         DROP TABLE IF EXISTS clips_fts;",
    )?;
    let had = has_column(conn, "text_lc")?;
    if had {
        conn.execute_batch("ALTER TABLE clips DROP COLUMN text_lc")?;
    }
    Ok(had)
}

fn has_column(conn: &Connection, name: &str) -> rusqlite::Result<bool> {
    conn.prepare("SELECT 1 FROM pragma_table_info('clips') WHERE name = ?1")?
        .exists([name])
}

/// Make the table and fill it from `clips.text`, every text folded.
fn fill_index(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("DROP TABLE IF EXISTS clips_fts;")?;
    conn.execute_batch(CREATE_INDEX)?;
    let mut ins = conn.prepare("INSERT INTO clips_fts(rowid, folded) VALUES (?1, ?2)")?;
    let mut q = conn.prepare("SELECT id, text FROM clips WHERE text IS NOT NULL")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let (id, text): (i64, String) = (r.get(0)?, r.get(1)?);
        ins.execute(params![id, fold(&text)])?;
    }
    conn.execute(
        "INSERT INTO meta (key, value) VALUES ('text_index', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![INDEX_SCHEME],
    )?;
    Ok(())
}

/// Make the index again from `clips.text`, whatever state it (or the old index) is in.
/// Everything the index needs comes from the rows, so nothing is lost by doing this at any time.
fn rebuild_index(conn: &Connection) -> rusqlite::Result<()> {
    drop_old_index(conn)?;
    // A new table: no deleted entry of the old one is left in it.
    conn.execute("DELETE FROM meta WHERE key = 'index_dirty'", [])?;
    fill_index(conn)
}

/// Is the index there, made by this version, and does it hold exactly the rows with text? (A
/// count and a join of integers: milliseconds for 100,000 rows.)
fn index_matches(conn: &Connection) -> rusqlite::Result<bool> {
    let objects: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE name IN
             ('clips_fts', 'clips_fts_ai', 'clips_fts_ad', 'clips_fts_au')",
        [],
        |r| r.get(0),
    )?;
    if objects != 1 || has_column(conn, "text_lc")? {
        return Ok(false);
    }
    let scheme: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'text_index'", [], |r| {
            r.get(0)
        })
        .ok();
    if scheme.as_deref() != Some(INDEX_SCHEME) {
        return Ok(false);
    }
    // (rows with text, rows in the index, rows in both)
    let with_text: i64 = conn.query_row(
        "SELECT COUNT(*) FROM clips WHERE text IS NOT NULL",
        [],
        |r| r.get(0),
    )?;
    let in_index: i64 =
        conn.query_row("SELECT COUNT(*) FROM clips_fts_docsize", [], |r| r.get(0))?;
    let both: i64 = conn.query_row(
        "SELECT COUNT(*) FROM clips c JOIN clips_fts_docsize d ON d.id = c.id
         WHERE c.text IS NOT NULL",
        [],
        |r| r.get(0),
    )?;
    Ok(with_text == in_index && in_index == both)
}

/// Make sure the search index is there and matches the rows, rebuilding it if it is missing or
/// not (dropped, made by another version, rows written by something that doesn't keep it).
/// Returns whether search can use it; an index that can't be made is only logged.
fn ensure_index(conn: &mut Connection) -> bool {
    if index_matches(conn).unwrap_or(false) {
        return true;
    }
    let made = conn.transaction().and_then(|tx| {
        rebuild_index(&tx)?;
        tx.commit()
    });
    match made {
        Ok(()) => true,
        Err(e) => {
            eprintln!("the search index couldn't be made ({e}); search reads every item instead");
            false
        }
    }
}

/// Step 7 as it was released (0.12.0): the column `text_lc`, the external-content table over it
/// and the triggers. Frozen: step 8 drops all of it, and a later change to the index doesn't
/// touch this.
mod frozen_v7 {
    use super::fold;
    use rusqlite::{Connection, params};

    const DROP_INDEX: &str = "DROP TRIGGER IF EXISTS clips_fts_ai;
         DROP TRIGGER IF EXISTS clips_fts_ad;
         DROP TRIGGER IF EXISTS clips_fts_au;
         DROP TABLE IF EXISTS clips_fts;";

    const CREATE_INDEX: &str = "CREATE VIRTUAL TABLE clips_fts USING fts5(
             text_lc, content = 'clips', content_rowid = 'id',
             tokenize = 'trigram case_sensitive 1', detail = column);
         INSERT INTO clips_fts(clips_fts, rank) VALUES ('secure-delete', 1);
         CREATE TRIGGER clips_fts_ai AFTER INSERT ON clips WHEN new.text_lc IS NOT NULL BEGIN
             INSERT INTO clips_fts(rowid, text_lc) VALUES (new.id, new.text_lc);
         END;
         CREATE TRIGGER clips_fts_ad AFTER DELETE ON clips WHEN old.text_lc IS NOT NULL BEGIN
             INSERT INTO clips_fts(clips_fts, rowid, text_lc)
                 VALUES ('delete', old.id, old.text_lc);
         END;
         CREATE TRIGGER clips_fts_au AFTER UPDATE OF text_lc ON clips
         WHEN old.text_lc IS NOT new.text_lc BEGIN
             INSERT INTO clips_fts(clips_fts, rowid, text_lc)
                 SELECT 'delete', old.id, old.text_lc WHERE old.text_lc IS NOT NULL;
             INSERT INTO clips_fts(rowid, text_lc)
                 SELECT new.id, new.text_lc WHERE new.text_lc IS NOT NULL;
         END;";

    pub fn rebuild_index(conn: &Connection) -> rusqlite::Result<()> {
        let has_column = conn
            .prepare("SELECT 1 FROM pragma_table_info('clips') WHERE name = 'text_lc'")?
            .exists([])?;
        if !has_column {
            conn.execute_batch("ALTER TABLE clips ADD COLUMN text_lc TEXT")?;
        }
        conn.execute_batch(DROP_INDEX)?;
        let rows: Vec<(i64, String)> = {
            let mut q = conn.prepare("SELECT id, text FROM clips WHERE text IS NOT NULL")?;
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?
        };
        let mut up = conn.prepare("UPDATE clips SET text_lc = ?2 WHERE id = ?1")?;
        for (id, text) in rows {
            up.execute(params![id, fold(&text)])?;
        }
        conn.execute("UPDATE clips SET text_lc = NULL WHERE text IS NULL", [])?;
        conn.execute_batch(CREATE_INDEX)?;
        conn.execute(
            "INSERT INTO clips_fts(rowid, text_lc)
                 SELECT id, text_lc FROM clips WHERE text_lc IS NOT NULL",
            [],
        )?;
        conn.execute(
            "INSERT INTO meta (key, value) VALUES ('text_index', '1')
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [],
        )?;
        Ok(())
    }
}

/// 2 (#127): every text and secret item's saved hash in the fixed scheme
/// ([`crate::store::HASH_SCHEME`]). A row that isn't an item as 0.6.0 wrote it fails the step
/// (and so the open).
///
/// Rows are read as [`frozen_v2::Row`], the fields this step needs as ClipCraft 0.6.0 wrote
/// them, frozen here, not as today's [`Clip`]: a later change to `Clip` can't break upgrading
/// a 0.6.0 database. Only `hash` is rewritten; every other field is kept as it was.
fn rehash_rows(tx: &Transaction) -> rusqlite::Result<()> {
    let rows: Vec<(i64, String)> = {
        let mut q = tx.prepare("SELECT id, data FROM clips")?;
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut up = tx.prepare("UPDATE clips SET data = ?2 WHERE id = ?1")?;
    for (id, data) in rows {
        if let Some(json) = frozen_v2::rehash(&data).map_err(bad_row)? {
            up.execute(params![id, json])?;
        }
    }
    Ok(())
}

/// What step 2 reads of a row, frozen as ClipCraft 0.6.0 wrote it. Never change this to follow
/// [`Clip`]: it describes rows on disk before step 2, which no later build writes.
mod frozen_v2 {
    use serde::Deserialize;

    /// The fields 0.6.0 required in every row (the others had defaults, and are kept as they
    /// are without being read).
    #[derive(Deserialize)]
    pub struct Row {
        #[serde(rename = "id")]
        pub _id: u64,
        pub data: Data,
        pub hash: u64,
        #[serde(rename = "created")]
        pub _created: u64,
    }

    /// 0.6.0's `ClipData`, as serde wrote it.
    #[derive(Deserialize)]
    pub enum Data {
        Text(String),
        Image {
            #[serde(rename = "width")]
            _width: usize,
            #[serde(rename = "height")]
            _height: usize,
        },
        Secret {
            secret_id: u64,
        },
    }

    pub type Error = Box<dyn std::error::Error + Send + Sync>;

    /// The row's JSON with its hash in the fixed scheme, or None if it has it already (or
    /// isn't hashed by its content here: a picture). Err: not an item as 0.6.0 wrote it.
    pub fn rehash(json: &str) -> Result<Option<String>, Error> {
        let mut value: serde_json::Value = serde_json::from_str(json)?;
        let row = Row::deserialize(&value)?;
        // The scheme-2 hashes (`HASH_SCHEME`): they never change without a new scheme, and so
        // a new step.
        let h = match &row.data {
            Data::Text(t) => crate::store::hash_text(t),
            Data::Secret { secret_id } => crate::store::secret_hash(*secret_id),
            Data::Image { .. } => return Ok(None),
        };
        if row.hash == h {
            return Ok(None);
        }
        // An object, or `Row` couldn't have been read from it. Every other field (and the
        // order of the fields) stays.
        value["hash"] = h.into();
        Ok(Some(serde_json::to_string(&value)?))
    }
}

fn bad_row(e: Box<dyn std::error::Error + Send + Sync>) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, e)
}

/// `path` with `suffix` added to its name: SQLite's `-wal` and `-shm` files beside it.
pub fn sidecar(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Why [`HistoryDb::open`] failed.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// SQLite couldn't open, read or migrate it (nothing was changed).
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    /// Saved by a newer ClipCraft (schema `found`, this build knows up to `known`): it is
    /// neither migrated down nor written.
    #[error("history.db has schema version {found}; this build knows up to {known}")]
    Newer { found: u32, known: u32 },
}

/// The schema version of a database: `PRAGMA user_version`; for one made before versions were
/// recorded (0.6.x, where it is 0), the version its tables show.
fn current_version(conn: &Connection) -> rusqlite::Result<u32> {
    let v: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if v != 0 {
        return Ok(v);
    }
    let has_clips: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'clips'",
        [],
        |r| r.get(0),
    )?;
    if !has_clips {
        return Ok(0);
    }
    // 0.6.x after #134 marked rehashed rows in `meta`; 0.6.0 didn't.
    let scheme: Option<u32> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'hash_scheme'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .and_then(|v| v.parse().ok());
    Ok(if scheme.unwrap_or(0) >= 2 { 2 } else { 1 })
}

/// Every row of `clips`, top of the list first, as (id, rank, data, item), read the way
/// [`HistoryDb::load`] needs it: an SQLite error, a value of the wrong type, JSON that isn't an
/// item, or a row keyed by another id than its item's fails the whole read.
fn read_rows(conn: &Connection) -> rusqlite::Result<Vec<(i64, i64, String, Clip)>> {
    let mut stmt = conn.prepare("SELECT id, rank, data FROM clips ORDER BY rank DESC")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (id, rank, data) = row?;
        let c = serde_json::from_str::<Clip>(&data).map_err(|e| bad_row(e.into()))?;
        if c.id != id as u64 {
            // Written as one, keyed as another: saving would put it in a second row and
            // delete this one.
            return Err(bad_row(format!("row {id} holds item {}", c.id).into()));
        }
        out.push((id, rank, data, c));
    }
    Ok(out)
}

/// Bring the database to the last of `migrations`. Every missing step runs once, in order, and
/// all of them in one transaction with the new `user_version`, which commits only once every
/// row then reads as [`HistoryDb::load`] reads it ([`read_rows`]). So a step that fails, or
/// rows that wouldn't load after the steps, roll everything back and leave the file as it was:
/// an open that fails never changes it. A database newer than `migrations` knows is left alone.
/// (The check reads rows as today's `Clip`, as `load` does right after; the steps themselves
/// read them through types frozen when they shipped.)
fn migrate(conn: &mut Connection, migrations: &[Migration]) -> Result<(), OpenError> {
    let known = migrations.last().map_or(0, |m| m.0);
    let found = current_version(conn)?;
    if found > known {
        return Err(OpenError::Newer { found, known });
    }
    let recorded: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let todo: Vec<&Migration> = migrations.iter().filter(|m| m.0 > found).collect();
    if todo.is_empty() && recorded == found {
        return Ok(());
    }
    let tx = conn.transaction()?;
    if todo.is_empty() {
        // A 0.6.x database already at the latest schema: record it.
        tx.pragma_update(None, "user_version", found)?;
    }
    for (version, step) in todo {
        step(&tx)?;
        tx.pragma_update(None, "user_version", version)?;
    }
    read_rows(&tx)?;
    tx.commit()?;
    Ok(())
}

impl HistoryDb {
    /// Open (or make) the database and bring its schema up to date ([`MIGRATIONS`]).
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        Self::open_with(path, MIGRATIONS)
    }

    fn open_with(path: &Path, migrations: &[Migration]) -> Result<Self, OpenError> {
        // A file that is there is first looked at read-only: one that can't be read, or that a
        // newer ClipCraft saved, is refused without a connection that could write to it.
        if path.try_exists().unwrap_or(true) {
            let ro = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?;
            let known = migrations.last().map_or(0, |m| m.0);
            let found = current_version(&ro)?;
            ro.close().map_err(|(_, e)| e)?;
            if found > known {
                return Err(OpenError::Newer { found, known });
            }
        }
        // A log left from before (a crash): closing must not fold it into the file before
        // everything has been read (see `guard_wal`).
        let guard_wal = std::fs::metadata(sidecar(path, "-wal")).is_ok_and(|m| m.len() > 0);
        let mut conn = Connection::open(path)?;
        if guard_wal {
            conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
        }
        migrate(&mut conn, migrations)?;
        // Only after the schema is known to be good, so a refused or failed open changes
        // nothing. The journal mode is kept in the file, outside any transaction.
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        // Deleted rows are overwritten with zeros, not just marked free, so text that was
        // removed (or saved to Secrets) can't be read back from the file (see `scrub`). Set on
        // each connection: it isn't kept in the file.
        conn.execute_batch("PRAGMA secure_delete = ON;")?;
        // Only the owner may read the history (Unix: 0600). SQLite gives the log files it makes
        // later the database file's own permissions.
        for f in [
            path.to_path_buf(),
            sidecar(path, "-wal"),
            sidecar(path, "-shm"),
        ] {
            let _ = crate::private::file(&f);
        }
        Ok(Self {
            conn,
            path: path.to_path_buf(),
            index: Arc::new(Mutex::new(crate::text_index::Shared::new(false))),
            index_checked: false,
            index_dirty: false,
            shrink_pending: false,
            guard_wal,
            saved: HashMap::new(),
            ranks: HashMap::new(),
            next_rank: 1,
            saved_next_id: 0,
        })
    }

    /// After an upgrade that dropped the old index (step 8, #324), rebuild the file once so the
    /// freed pages go (and no old copy of any text stays in them). Done by the first save, on the
    /// save thread, not by `open`, which runs before the first window. Best effort: if it fails
    /// the file is as big as before and fully usable, and the next start tries again.
    fn shrink_once(&mut self) {
        if !self.shrink_pending {
            return;
        }
        let done = self
            .conn
            .execute_batch("VACUUM;")
            .and_then(|()| {
                self.conn
                    .execute("DELETE FROM meta WHERE key = 'shrink_pending'", [])
                    .map(|_| ())
            })
            .and_then(|()| {
                self.conn
                    .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            });
        match done {
            Ok(()) => self.shrink_pending = false,
            Err(e) => eprintln!("history.db couldn't be shrunk after the upgrade ({e}); later"),
        }
    }

    /// The history was read to the end (or is being written): closing may checkpoint again.
    fn trust(&mut self) -> rusqlite::Result<()> {
        if self.guard_wal {
            self.conn
                .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, false)?;
            self.guard_wal = false;
        }
        if !self.index_checked {
            self.index_checked = true;
            let usable = ensure_index(&mut self.conn);
            self.index.lock_or_recover().usable = usable;
            let flag = |key: &str| -> bool {
                self.conn
                    .query_row("SELECT 1 FROM meta WHERE key = ?1", [key], |_| Ok(()))
                    .is_ok()
            };
            self.index_dirty = usable && flag("index_dirty");
            self.shrink_pending = flag("shrink_pending");
        }
        Ok(())
    }

    /// Whether the table has no rows. An error is an error, never "empty": an empty database
    /// takes in an old `history.json`, which must not happen to one that couldn't be read.
    pub fn is_empty(&self) -> rusqlite::Result<bool> {
        self.conn
            .query_row("SELECT COUNT(*) FROM clips", [], |r| r.get::<_, i64>(0))
            .map(|n| n == 0)
    }

    /// All saved items, top of the list first, and the next id to use (above every stored id
    /// and `meta.next_id`), so a new item never takes a stored row's id. Every row must read:
    /// an SQLite error, a value of the wrong type, JSON that isn't an item, or a row keyed by
    /// another id than its item's fails the whole load, and the caller must then not write to
    /// this database (see `Store::load_history`).
    pub fn load(&mut self) -> rusqlite::Result<(Vec<Clip>, u64)> {
        let mut clips = Vec::new();
        let mut indexed = HashMap::new();
        for (id, rank, data, c) in read_rows(&self.conn)? {
            self.saved.insert(id as u64, row_hash(&data, rank));
            self.ranks.insert(id as u64, rank);
            self.next_rank = self.next_rank.max(rank + 1);
            if c.text().is_some() {
                indexed.insert(id as u64, c.hash);
            }
            clips.push(c);
        }
        self.index.lock_or_recover().indexed = indexed;
        let next_id: u64 = self
            .conn
            .query_row("SELECT value FROM meta WHERE key = 'next_id'", [], |r| {
                r.get::<_, String>(0)
            })
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        self.saved_next_id = next_id;
        // Above every stored id, whatever `meta.next_id` says: every row was loaded, and each
        // row's key is its item's id (checked above).
        let next_id = clips.iter().map(|c| c.id + 1).fold(next_id, u64::max);
        self.trust()?;
        Ok((clips, next_id))
    }

    /// The schema version recorded in the file (`PRAGMA user_version`).
    #[cfg(test)]
    pub fn schema_version(&self) -> rusqlite::Result<u32> {
        self.conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
    }

    /// Write what changed since the last call. Returns how many rows were written or removed.
    /// What is known to be on disk is updated only once the transaction is committed: after
    /// a failure the next call writes all of it again.
    pub fn sync(&mut self, clips: &[Clip], next_id: u64) -> rusqlite::Result<usize> {
        self.trust()?;
        self.shrink_once();
        // Only items that may go to disk.
        let keep: Vec<&Clip> = clips.iter().filter(|c| c.sensitive.is_none()).collect();
        // Ranks must fall from top to bottom; walk up from the bottom and give a new (higher)
        // rank only to items that are now above something ranked higher than them.
        let mut floor = i64::MIN;
        for c in keep.iter().rev() {
            let r = match self.ranks.get(&c.id) {
                Some(&r) if r > floor => r,
                _ => {
                    let r = self.next_rank.max(floor.saturating_add(1));
                    self.next_rank = r + 1;
                    self.ranks.insert(c.id, r);
                    r
                }
            };
            floor = r;
        }
        // The index is kept in step here, with the folded text (see `contentless_index`). One that
        // couldn't be made, or that fails a write, is left alone: the rows are what matters.
        let mut index_ok = self.index.lock_or_recover().usable;
        let mut took_out = false;
        let tx = self.conn.transaction()?;
        let mut changes = 0;
        let mut written: Vec<(u64, u64)> = Vec::new();
        // (id, the item's `hash`) of the texts written, for what the index is known to hold.
        let mut text_written: Vec<(u64, u64)> = Vec::new();
        let mut removed: Vec<u64> = Vec::new();
        {
            let mut upsert = tx.prepare_cached(
                "INSERT INTO clips (id, rank, data, text) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET rank = excluded.rank, data = excluded.data,
                     text = excluded.text",
            )?;
            let mut old_text = tx.prepare_cached("SELECT text FROM clips WHERE id = ?1")?;
            for c in &keep {
                let rank = self.ranks[&c.id];
                let data = serde_json::to_string(c).unwrap_or_default();
                let h = row_hash(&data, rank);
                if self.saved.get(&c.id) != Some(&h) {
                    // Only a changed text touches the index: a moved or used item costs none.
                    let before: Option<String> = old_text
                        .query_row(params![c.id as i64], |r| r.get(0))
                        .optional()?
                        .flatten();
                    upsert.execute(params![c.id as i64, rank, data, c.text()])?;
                    if index_ok && before.as_deref() != c.text() {
                        took_out |= before.is_some();
                        index_ok = index_text(&tx, c.id, before.is_some(), c.text());
                    }
                    written.push((c.id, h));
                    if c.text().is_some() {
                        text_written.push((c.id, c.hash));
                    }
                    changes += 1;
                }
            }
            let present: HashSet<u64> = keep.iter().map(|c| c.id).collect();
            let gone: Vec<u64> = self
                .saved
                .keys()
                .filter(|id| !present.contains(id))
                .copied()
                .collect();
            let mut del = tx.prepare_cached("DELETE FROM clips WHERE id = ?1")?;
            for id in gone {
                let had_text = old_text
                    .query_row(params![id as i64], |r| r.get::<_, Option<String>>(0))
                    .optional()?
                    .flatten()
                    .is_some();
                del.execute(params![id as i64])?;
                if index_ok && had_text {
                    took_out = true;
                    index_ok = index_text(&tx, id, true, None);
                }
                removed.push(id);
                changes += 1;
            }
            if next_id != self.saved_next_id {
                tx.execute(
                    "INSERT INTO meta (key, value) VALUES ('next_id', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![next_id.to_string()],
                )?;
            }
            if took_out && !self.index_dirty {
                tx.execute(
                    "INSERT INTO meta (key, value) VALUES ('index_dirty', '1')
                     ON CONFLICT(key) DO NOTHING",
                    [],
                )?;
            }
            if !index_ok && self.index.lock_or_recover().usable {
                // The next open makes the index again from the rows.
                tx.execute("DELETE FROM meta WHERE key = 'text_index'", [])?;
            }
        }
        // The index's lock is held across the commit, so a search never sees the rows and
        // `indexed` disagree (see `TextIndex::candidates`).
        let index = self.index.clone();
        let mut known = index.lock_or_recover();
        tx.commit()?;
        self.index_dirty |= took_out;
        if index_ok {
            known.indexed.extend(text_written);
            for id in &removed {
                known.indexed.remove(id);
            }
        } else {
            // Search reads every item until the index is made again.
            known.usable = false;
            known.indexed.clear();
        }
        drop(known);
        self.saved.extend(written);
        for id in removed {
            self.saved.remove(&id);
            self.ranks.remove(&id);
        }
        self.saved_next_id = next_id;
        Ok(changes)
    }
}

/// Put an item's text in the index in place of the one it had (`had_text`): the old entry goes,
/// the new one (folded) comes. Returns false, after logging it, when the index couldn't be
/// written, which leaves it not matching the rows.
fn index_text(tx: &Transaction, id: u64, had_text: bool, text: Option<&str>) -> bool {
    let done = (|| -> rusqlite::Result<()> {
        if had_text {
            tx.prepare_cached("DELETE FROM clips_fts WHERE rowid = ?1")?
                .execute(params![id as i64])?;
        }
        if let Some(t) = text {
            tx.prepare_cached("INSERT INTO clips_fts(rowid, folded) VALUES (?1, ?2)")?
                .execute(params![id as i64, fold(t)])?;
        }
        Ok(())
    })();
    if let Err(e) = &done {
        eprintln!("the search index couldn't be updated ({e}); search reads every item instead");
    }
    done.is_ok()
}

/// How thoroughly [`HistoryDb::scrub`] removes what was deleted from the files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scrub {
    #[default]
    None,
    /// Fold the write-ahead log into the database and empty it: the old copies of changed or
    /// deleted rows that the log still holds are gone ("Save to Secrets", "Make temporary",
    /// quitting).
    Checkpoint,
    /// Also rebuild the database file, so nothing deleted is left anywhere in it, then
    /// checkpoint ("Clear history").
    Vacuum,
}

impl HistoryDb {
    /// Remove what was deleted from the files on disk (see [`Scrub`]). `PRAGMA secure_delete`
    /// already zeroes deleted rows in the database file; until the log is checkpointed and
    /// emptied, though, it keeps whole old pages. Returns false when the log couldn't be
    /// emptied yet (another connection is reading it): the caller tries again later.
    pub fn scrub(&mut self, how: Scrub) -> rusqlite::Result<bool> {
        if how == Scrub::None {
            return Ok(true);
        }
        self.trust()?;
        self.shrink_once();
        if self.index_dirty {
            // A deleted text's trigrams stay in the index until its segments are merged;
            // `secure_delete` then zeroes the pages the merge frees.
            self.conn
                .execute_batch("INSERT INTO clips_fts(clips_fts) VALUES ('optimize');")?;
            self.conn
                .execute("DELETE FROM meta WHERE key = 'index_dirty'", [])?;
            self.index_dirty = false;
        }
        if how == Scrub::Vacuum {
            self.conn.execute_batch("VACUUM;")?;
        }
        // (busy, log frames, frames checkpointed); busy = 1 when it couldn't finish.
        let busy: i64 = self
            .conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
        Ok(busy == 0)
    }
}

impl HistoryDb {
    /// A way to ask the full-text index (see [`crate::text_index`]), with a connection of its
    /// own.
    pub fn text_index(&self) -> crate::text_index::TextIndex {
        crate::text_index::TextIndex::new(self.path.clone(), self.index.clone())
    }

    /// Whether the full-text index exists and matches the rows (false: search reads every item).
    #[cfg(test)]
    pub fn index_usable(&self) -> bool {
        self.index.lock_or_recover().usable
    }

    /// How many bytes of the database file the full-text index takes, 0 if that can't be told.
    pub fn index_bytes(&self) -> u64 {
        self.conn
            .query_row(
                "SELECT COALESCE(SUM(pgsize), 0) FROM dbstat WHERE name LIKE 'clips_fts%'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map_or(0, |n| n.max(0) as u64)
    }
}

impl HistoryDb {
    /// Tests only: make every write to the history fail (as a full disk would), or work again.
    #[cfg(test)]
    pub fn fail_writes(&self, on: bool) {
        let sql = if on {
            "CREATE TEMP TRIGGER IF NOT EXISTS fail_insert BEFORE INSERT ON clips
                 BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;
             CREATE TEMP TRIGGER IF NOT EXISTS fail_update BEFORE UPDATE ON clips
                 BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;
             CREATE TEMP TRIGGER IF NOT EXISTS fail_delete BEFORE DELETE ON clips
                 BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;"
        } else {
            "DROP TRIGGER IF EXISTS temp.fail_insert;
             DROP TRIGGER IF EXISTS temp.fail_update;
             DROP TRIGGER IF EXISTS temp.fail_delete;"
        };
        self.conn.execute_batch(sql).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    /// Drop the index's table (never `clips`).
    const DROP_INDEX: &str = "DROP TABLE IF EXISTS clips_fts;";

    /// #128: a sync that fails (a full disk) changes nothing on disk, and the next one writes
    /// everything the failed one should have: new and changed rows, and rows removed.
    #[test]
    fn a_failed_sync_is_written_by_the_next_one() {
        let p = fresh_db("sync-retry");
        let mut db = HistoryDb::open(&p).unwrap();
        let mut s = Store::empty(None);
        s.add_text("one".into());
        s.add_text("two".into());
        db.sync(&s.clips, s.next_id).unwrap();

        // Only the delete fails: the new row was written before it, then rolled back.
        db.conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_delete BEFORE DELETE ON clips
                 BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;",
            )
            .unwrap();
        s.add_text("three".into());
        let gone = s.clips.iter().find(|c| c.text() == Some("one")).unwrap().id;
        s.remove(gone);
        assert!(db.sync(&s.clips, s.next_id).is_err());
        db.fail_writes(false);
        // Read beside it: `load` would refill what `db` knows to be on disk.
        let texts = |p: &std::path::Path| -> Vec<String> {
            let c = Connection::open(p).unwrap();
            let mut q = c
                .prepare("SELECT text FROM clips ORDER BY rank DESC")
                .unwrap();
            q.query_map([], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        assert_eq!(texts(&p), ["two", "one"], "the failed sync changed nothing");

        db.sync(&s.clips, s.next_id).unwrap();
        assert_eq!(texts(&p), ["three", "two"]);
        drop(db);
        let mut db = HistoryDb::open(&p).unwrap();
        let (on_disk, next_id) = db.load().unwrap();
        let texts: Vec<&str> = on_disk.iter().filter_map(|c| c.text()).collect();
        assert_eq!(texts, ["three", "two"], "written by the next sync");
        assert_eq!(next_id, s.next_id);
    }

    fn fresh_db(name: &str) -> std::path::PathBuf {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join(format!("{name}-{}.db", std::process::id()));
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{ext}", p.display()));
        }
        p
    }

    #[test]
    fn saves_only_what_changed_and_keeps_order() {
        let path = fresh_db("history");
        let mut s = Store::empty(None);
        s.settings.max_history = 1000;
        for i in 0..50 {
            s.add_text(format!("note {i}"));
        }
        s.add_text("4111 1111 1111 1111".into()); // temporary: never written
        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.sync(&s.clips, s.next_id).unwrap(), 50);
        // Nothing changed: nothing written.
        assert_eq!(db.sync(&s.clips, s.next_id).unwrap(), 0);
        // A new copy writes one row.
        s.add_text("fresh".into());
        assert_eq!(db.sync(&s.clips, s.next_id).unwrap(), 1);
        // Copying an old item again moves it to the top: only that row changes.
        s.add_text("note 3".into());
        assert_eq!(db.sync(&s.clips, s.next_id).unwrap(), 1);
        // Deleting removes its row.
        let id = s
            .clips
            .iter()
            .find(|c| c.text() == Some("note 10"))
            .unwrap()
            .id;
        s.remove(id);
        assert_eq!(db.sync(&s.clips, s.next_id).unwrap(), 1);
        drop(db);

        // Reopen: same items in the same order, without the temporary one.
        let mut db = HistoryDb::open(&path).unwrap();
        let (loaded, next_id) = db.load().unwrap();
        let expected: Vec<&str> = s
            .clips
            .iter()
            .filter(|c| c.sensitive.is_none())
            .filter_map(|c| c.text())
            .collect();
        let got: Vec<&str> = loaded.iter().filter_map(|c| c.text()).collect();
        assert_eq!(got, expected);
        assert_eq!(got[0], "note 3");
        assert_eq!(next_id, s.next_id);
        assert!(loaded.iter().all(|c| c.sensitive.is_none()));
    }

    /// A history.db as written by earlier versions (rusqlite 0.42, schema below frozen as it
    /// was) must still open with every item, in order, and keep accepting changes.
    #[test]
    fn opens_a_database_from_an_earlier_version() {
        let path = fresh_db("earlier-version");
        let mut s = Store::empty(None);
        s.settings.max_history = 1000;
        for i in 0..20 {
            s.add_text(format!("old note {i}"));
        }
        s.add_text("ünïcödé ✓ and 'quotes'".into());
        {
            // Written by hand with the original schema, not through HistoryDb, so a later change
            // to HistoryDb::open can't hide an incompatibility.
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
                 CREATE INDEX clips_rank ON clips(rank);
                 CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
            )
            .unwrap();
            let n = s.clips.len() as i64;
            for (i, c) in s.clips.iter().enumerate() {
                conn.execute(
                    "INSERT INTO clips (id, rank, data, text) VALUES (?1, ?2, ?3, ?4)",
                    params![
                        c.id as i64,
                        n - i as i64,
                        serde_json::to_string(c).unwrap(),
                        c.text()
                    ],
                )
                .unwrap();
            }
            conn.execute(
                "INSERT INTO meta (key, value) VALUES ('next_id', ?1)",
                params![s.next_id.to_string()],
            )
            .unwrap();
        }

        let mut db = HistoryDb::open(&path).unwrap();
        assert!(!db.is_empty().unwrap());
        let (loaded, next_id) = db.load().unwrap();
        let want: Vec<&str> = s.clips.iter().filter_map(|c| c.text()).collect();
        let got: Vec<&str> = loaded.iter().filter_map(|c| c.text()).collect();
        assert_eq!(got, want);
        assert_eq!(got[0], "ünïcödé ✓ and 'quotes'");
        assert_eq!(next_id, s.next_id);
        // Nothing to rewrite after loading, and a new copy writes just one row.
        assert_eq!(db.sync(&loaded, next_id).unwrap(), 0);
        let mut s2 = s;
        s2.add_text("new after upgrade".into());
        assert_eq!(db.sync(&s2.clips, s2.next_id).unwrap(), 1);
        drop(db);
        let mut db = HistoryDb::open(&path).unwrap();
        let (again, _) = db.load().unwrap();
        assert_eq!(again.len(), 22);
        assert_eq!(again[0].text(), Some("new after upgrade"));
    }

    #[test]
    fn old_history_json_moves_into_the_database() {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("migrate-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for f in [
            "history.db",
            "history.db-wal",
            "history.db-shm",
            "history.json.migrated",
        ] {
            let _ = std::fs::remove_file(dir.join(f));
        }
        // An older version's history file.
        let mut old = Store::empty(None);
        old.add_text("first".into());
        old.add_text("second".into());
        let json = serde_json::json!({ "next_id": old.next_id, "clips": old.clips });
        std::fs::write(dir.join("history.json"), json.to_string()).unwrap();

        // Loaded from the folder directly: setting CLIPCRAFT_DATA_DIR here would race with the
        // other tests that read the environment in this process.
        let s = Store::load_from(Some(dir.clone()));

        let texts: Vec<&str> = s.clips.iter().filter_map(|c| c.text()).collect();
        assert_eq!(texts, vec!["second", "first"]);
        assert!(dir.join("history.db").exists());
        assert!(!dir.join("history.json").exists());
        assert!(dir.join("history.json.migrated").exists());
        let mut db = HistoryDb::open(&dir.join("history.db")).unwrap();
        assert_eq!(db.load().unwrap().0.len(), 2);
    }

    // ---- Schema versions (`MIGRATIONS`) ----

    /// The rows of `path`, as (id, rank, data, text), by id.
    fn rows(path: &Path) -> Vec<(i64, i64, String, Option<String>)> {
        let conn = Connection::open(path).unwrap();
        let mut q = conn
            .prepare("SELECT id, rank, data, text FROM clips ORDER BY id")
            .unwrap();
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    fn user_version(path: &Path) -> u32 {
        Connection::open(path)
            .unwrap()
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    }

    /// A database at an older schema, made with raw SQL: the tables every version has had,
    /// `user_version` and an optional `meta.hash_scheme` as given, and three rows with old
    /// (wrong) hashes: two texts and a picture.
    fn older_db(name: &str, user_version: u32, hash_scheme: Option<&str>) -> std::path::PathBuf {
        older_db_in(name, user_version, hash_scheme, "wal")
    }

    /// [`older_db`] in the given journal mode (`wal`, or `delete` for SQLite's rollback journal).
    fn older_db_in(
        name: &str,
        user_version: u32,
        hash_scheme: Option<&str>,
        journal_mode: &str,
    ) -> std::path::PathBuf {
        let path = fresh_db(name);
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA journal_mode = {journal_mode};"))
            .unwrap();
        conn.execute_batch(
            "CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
             CREATE INDEX clips_rank ON clips(rank);
             CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta (key, value) VALUES ('next_id', '40');",
        )
        .unwrap();
        conn.pragma_update(None, "user_version", user_version)
            .unwrap();
        if let Some(v) = hash_scheme {
            conn.execute(
                "INSERT INTO meta (key, value) VALUES ('hash_scheme', ?1)",
                [v],
            )
            .unwrap();
        }
        for (id, rank, data, text) in [
            (
                7,
                30,
                r#"{"id":7,"data":{"Text":"meeting notes"},"hash":1,"created":100}"#,
                Some("meeting notes"),
            ),
            (
                6,
                20,
                r#"{"id":6,"data":{"Text":"old note"},"hash":2,"created":90}"#,
                Some("old note"),
            ),
            (
                5,
                10,
                r#"{"id":5,"data":{"Image":{"width":3,"height":2}},"hash":3,"created":80}"#,
                None,
            ),
        ] {
            conn.execute(
                "INSERT INTO clips (id, rank, data, text) VALUES (?1, ?2, ?3, ?4)",
                params![id, rank, data, text],
            )
            .unwrap();
        }
        path
    }

    #[test]
    fn a_fresh_database_gets_every_migration() {
        let path = fresh_db("schema-fresh");
        let db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        assert!(db.is_empty().unwrap());
        drop(db);
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        let mode: String = Connection::open(&path)
            .unwrap()
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    /// Each older schema is found at its version and gets only the missing steps, with every
    /// row kept: 0.6.0 (no version, old hashes), 0.6.x after #134 (no version, hashes marked
    /// in `meta`), and a database stamped at version 1.
    #[test]
    fn every_older_version_migrates_with_its_data() {
        use crate::store::hash_text;
        for (name, uv, scheme, rehashed) in [
            ("schema-0.6.0", 0, None, true),
            ("schema-0.6-marked", 0, Some("2"), false),
            ("schema-v1", 1, None, true),
            ("schema-v2", 2, None, false),
        ] {
            let path = older_db(name, uv, scheme);
            let before = rows(&path);
            let mut db = HistoryDb::open(&path).unwrap();
            assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION, "{name}");
            let (clips, next_id) = db.load().unwrap();
            assert_eq!(next_id, 40, "{name}");
            let ids: Vec<u64> = clips.iter().map(|c| c.id).collect();
            assert_eq!(ids, [7, 6, 5], "{name}: every row, in order");
            let hashes: Vec<u64> = clips.iter().map(|c| c.hash).collect();
            if rehashed {
                assert_eq!(
                    hashes,
                    [hash_text("meeting notes"), hash_text("old note"), 3],
                    "{name}: texts rehashed, the picture keeps its hash"
                );
            } else {
                assert_eq!(hashes, [1, 2, 3], "{name}: already marked, not rehashed");
            }
            drop(db);
            let after = rows(&path);
            assert_eq!(after.len(), before.len());
            for (b, a) in before.iter().zip(&after) {
                assert_eq!(
                    (b.0, b.1, &b.3),
                    (a.0, a.1, &a.3),
                    "{name}: id, rank, text kept"
                );
                let (vb, va): (serde_json::Value, serde_json::Value) = (
                    serde_json::from_str(&b.2).unwrap(),
                    serde_json::from_str(&a.2).unwrap(),
                );
                assert_eq!(vb["data"], va["data"], "{name}: content kept");
                assert_eq!(vb["created"], va["created"], "{name}");
            }
            assert_eq!(user_version(&path), SCHEMA_VERSION);
        }
    }

    /// A database a 0.9 build wrote (schema 2: pinned items, no titles, no places) opens at
    /// the current schema with every row as it was; nothing is rewritten by the upgrade or by the first
    /// save; and a title and an order given later are kept across a restart (#228).
    #[test]
    fn a_0_9_database_gets_pin_places_and_keeps_them() {
        use crate::store::{Clip, ClipData};
        let clip = |id: u64, text: &str, pinned: bool| Clip {
            id,
            data: ClipData::Text(text.into()),
            hash: crate::store::hash_text(text),
            created: 100 + id,
            last_used: 0,
            uses: 0,
            pinned,
            sensitive: None,
            expires_at: None,
            name: None,
            first_copied: 100 + id,
            copies: 1,
            source: None,
            lang: None,
            pin_order: 0,
            rich: None,
            ocr_text: None,
            ocr_failed: None,
            snippet: None,
        };
        let path = fresh_db("schema-v2-pins");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = wal;
                 CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
                 CREATE INDEX clips_rank ON clips(rank);
                 CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta (key, value) VALUES ('next_id', '10');
                 INSERT INTO meta (key, value) VALUES ('hash_scheme', '2');",
            )
            .unwrap();
            conn.pragma_update(None, "user_version", 2).unwrap();
            for (id, rank, text, pinned) in [
                (3u64, 30i64, "third", false),
                (2, 20, "second", true),
                (1, 10, "first", true),
            ] {
                // The row as a 0.9 build serialised it: no `pin_order` at all.
                let json = serde_json::to_string(&clip(id, text, pinned)).unwrap();
                assert!(!json.contains("pin_order"));
                conn.execute(
                    "INSERT INTO clips (id, rank, data, text) VALUES (?1, ?2, ?3, ?4)",
                    params![id as i64, rank, json, text],
                )
                .unwrap();
            }
        }
        let before = rows(&path);
        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        let (mut clips, next_id) = db.load().unwrap();
        assert_eq!(clips.iter().map(|c| c.id).collect::<Vec<_>>(), [3, 2, 1]);
        assert!(clips.iter().all(|c| c.pin_order == 0 && c.name.is_none()));
        assert_eq!(db.sync(&clips, next_id).unwrap(), 0, "nothing is rewritten");
        assert_eq!(rows(&path), before, "every row is as it was");
        // A title and a place, saved and read again.
        clips[1].name = Some("Greeting".into());
        clips[1].pin_order = 2;
        clips[2].pin_order = 1;
        assert_eq!(db.sync(&clips, next_id).unwrap(), 2);
        drop(db);
        let mut db = HistoryDb::open(&path).unwrap();
        let (back, _) = db.load().unwrap();
        let by_id = |id: u64| back.iter().find(|c| c.id == id).unwrap();
        assert_eq!((by_id(2).pin_order, by_id(1).pin_order), (2, 1));
        assert_eq!(by_id(2).pin_title(), Some("Greeting"));
        assert_eq!(
            by_id(3).pin_order,
            0,
            "the item nobody ordered is untouched"
        );
        // A build that doesn't know pins would refuse this file, not rewrite it.
        assert_eq!(user_version(&path), SCHEMA_VERSION);
    }

    /// A database a 0.11 build wrote (schema 3, text only) opens at the current schema with
    /// every row as it was; copied files (#221) are then saved, read back with their paths in
    /// order, and a build that knows only schema 3 refuses the file instead of failing on the
    /// rows or dropping the files.
    #[test]
    fn a_0_11_database_gets_the_files_kind_and_older_builds_refuse_it() {
        use crate::store::{Clip, ClipData};
        let path = fresh_db("schema-v3-files");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = wal;
                 CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
                 CREATE INDEX clips_rank ON clips(rank);
                 CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta (key, value) VALUES ('next_id', '5');
                 INSERT INTO meta (key, value) VALUES ('hash_scheme', '2');",
            )
            .unwrap();
            conn.pragma_update(None, "user_version", 3).unwrap();
            let text = "plain";
            let json = format!(
                r#"{{"id":1,"data":{{"Text":"{text}"}},"hash":{},"created":100}}"#,
                crate::store::hash_text(text)
            );
            conn.execute(
                "INSERT INTO clips (id, rank, data, text) VALUES (1, 10, ?1, ?2)",
                params![json, text],
            )
            .unwrap();
        }
        let before = rows(&path);
        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(rows(&path), before, "the upgrade touches no row");

        let (mut clips, next_id) = db.load().unwrap();
        let paths = vec![
            "/Users/a/My File.txt".to_string(),
            "C:\\x\\y.txt".to_string(),
        ];
        clips.insert(
            0,
            Clip {
                id: 2,
                data: ClipData::Files {
                    paths: paths.clone(),
                },
                hash: crate::store::hash_files(&paths),
                created: 200,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive: None,
                expires_at: None,
                name: None,
                first_copied: 200,
                copies: 1,
                source: None,
                lang: None,
                pin_order: 0,
                rich: None,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        // The new item, and the hand-written text row in today's form (its JSON has no defaults).
        assert_eq!(db.sync(&clips, next_id.max(3)).unwrap(), 2);
        drop(db);
        let mut db = HistoryDb::open(&path).unwrap();
        let (back, _) = db.load().unwrap();
        assert_eq!(back.iter().map(|c| c.id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(back[0].files(), Some(paths.as_slice()));
        assert_eq!(back[0].hash, crate::store::hash_files(&paths));
        assert_eq!(back[1].text(), Some("plain"));
        drop(db);

        // A build whose last step is 3 knows nothing of the kind: it refuses.
        match HistoryDb::open_with(&path, &MIGRATIONS[..3]) {
            Err(OpenError::Newer { found, known }) => {
                assert_eq!((found, known), (SCHEMA_VERSION, 3));
            }
            Err(e) => panic!("{e}"),
            Ok(_) => panic!("opened"),
        }
    }

    /// A database a 0.11 build wrote (schema 3: no picture text) opens at schema 5 with every
    /// row as it was; nothing is rewritten by the upgrade or by the first save; and the text read
    /// from a picture is saved and read again, and goes with the picture (#227).
    #[test]
    fn a_0_11_database_gets_picture_text_and_keeps_it() {
        let path = older_db("schema-v3-picture-text", 3, Some("2"));
        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        const { assert!(SCHEMA_VERSION >= 5) };
        let (mut clips, next_id) = db.load().unwrap();
        assert!(clips.iter().all(|c| c.ocr_text.is_none()));
        db.sync(&clips, next_id).unwrap(); // (the fixture rows are not written as today's are)
        // The text read from the picture, saved and read again.
        let pic = clips.iter_mut().find(|c| c.is_image()).unwrap();
        pic.ocr_text = Some("Invoice 42".into());
        let pic_id = pic.id;
        assert_eq!(db.sync(&clips, next_id).unwrap(), 1);
        drop(db);
        let mut db = HistoryDb::open(&path).unwrap();
        let (back, _) = db.load().unwrap();
        let pic = back.iter().find(|c| c.id == pic_id).unwrap();
        assert_eq!(pic.picture_text(), Some("Invoice 42"));
        assert_eq!(back.iter().filter(|c| c.ocr_text.is_some()).count(), 1);
        // "Looked at, nothing kept" is kept too, so the picture is not read again.
        let mut again = back;
        again.iter_mut().find(|c| c.id == pic_id).unwrap().ocr_text = Some(String::new());
        assert_eq!(db.sync(&again, next_id).unwrap(), 1);
        drop(db);
        let mut db = HistoryDb::open(&path).unwrap();
        let (back, _) = db.load().unwrap();
        let pic = back.iter().find(|c| c.id == pic_id).unwrap();
        assert_eq!(pic.ocr_text.as_deref(), Some(""));
        assert_eq!(pic.picture_text(), None);
        // Removing the picture removes its row, and the text with it.
        let rest: Vec<_> = back.into_iter().filter(|c| c.id != pic_id).collect();
        assert_eq!(db.sync(&rest, next_id).unwrap(), 1);
        drop(db);
        assert!(rows(&path).iter().all(|r| !r.2.contains("ocr_text")));
    }

    /// A database of the build with copied files (schema 4, #221) opens at schema 5 (picture
    /// text, #227) with no row touched, and a build that knows only schema 4 refuses it (#227).
    /// (Opened with the first five steps: what the newest step adds is tested below.)
    #[test]
    fn a_schema_4_database_opens_at_5_and_a_build_of_4_refuses_it() {
        let path = older_db("schema-v4-to-v5", 3, Some("2"));
        drop(HistoryDb::open_with(&path, &MIGRATIONS[..4]).unwrap());
        assert_eq!(user_version(&path), 4);
        let before = rows(&path);
        // (Opened with the steps up to 5: later steps have their own tests.)
        let db = HistoryDb::open_with(&path, &MIGRATIONS[..5]).unwrap();
        assert_eq!(db.schema_version().unwrap(), 5);
        assert_eq!(MIGRATIONS[4].0, 5);
        drop(db);
        assert_eq!(rows(&path), before, "the upgrade touches no row");
        match HistoryDb::open_with(&path, &MIGRATIONS[..4]) {
            Err(OpenError::Newer { found, known }) => assert_eq!((found, known), (5, 4)),
            Err(e) => panic!("{e}"),
            Ok(_) => panic!("opened"),
        }
    }

    /// A database of the build with picture text (schema 5, #227) opens at schema 6 (kept
    /// formatting, #220) with no row touched: the step only stamps the file.
    #[test]
    fn a_schema_5_database_opens_at_6_untouched() {
        let path = older_db("schema-v5-to-v6", 3, Some("2"));
        drop(HistoryDb::open_with(&path, &MIGRATIONS[..5]).unwrap());
        assert_eq!(user_version(&path), 5);
        let before = rows(&path);
        // (Opened with the steps up to 6: the index, step 7, has its own tests below.)
        let db = HistoryDb::open_with(&path, &MIGRATIONS[..6]).unwrap();
        assert_eq!(db.schema_version().unwrap(), 6);
        assert_eq!(MIGRATIONS[5].0, 6);
        drop(db);
        assert_eq!(rows(&path), before, "the upgrade touches no row");
    }

    /// A schema 6 database (kept formatting, #220) opens at the newest schema with the search
    /// index (#234, #324), every row as it was, and a build that knows only schema 6 refuses it.
    #[test]
    fn a_schema_6_database_gets_the_index_and_a_build_of_6_refuses_it() {
        let path = older_db("schema-v6-to-v7", 3, Some("2"));
        drop(HistoryDb::open_with(&path, &MIGRATIONS[..6]).unwrap());
        assert_eq!(user_version(&path), 6);
        let before = rows(&path);
        let mut db = HistoryDb::open(&path).unwrap();
        db.load().unwrap();
        assert!(
            db.shrink_pending,
            "6 to 8 frees the pages of step 7's index too"
        );
        assert_eq!(db.schema_version().unwrap(), 8);
        assert_eq!(SCHEMA_VERSION, 8);
        assert!(db.index_usable());
        drop(db);
        assert_eq!(rows(&path), before, "the upgrade touches no row");
        match HistoryDb::open_with(&path, &MIGRATIONS[..6]) {
            Err(OpenError::Newer { found, known }) => assert_eq!((found, known), (8, 6)),
            Err(e) => panic!("{e}"),
            Ok(_) => panic!("opened"),
        }
    }

    /// Opening an up-to-date database again changes nothing, byte for byte.
    #[test]
    fn migrations_run_once() {
        let path = older_db("schema-twice", 0, None);
        drop(HistoryDb::open(&path).unwrap());
        let once = std::fs::read(&path).unwrap();
        let first = rows(&path);
        drop(HistoryDb::open(&path).unwrap());
        assert_eq!(
            std::fs::read(&path).unwrap(),
            once,
            "second open wrote nothing"
        );
        assert_eq!(rows(&path), first);
    }

    fn fails(tx: &Transaction) -> rusqlite::Result<()> {
        // Writes first, then fails: the writes must roll back.
        tx.execute_batch("CREATE TABLE half_done (x); UPDATE clips SET data = 'gone';")?;
        Err(rusqlite::Error::InvalidQuery)
    }

    /// A step that fails rolls back with its version: the file is left byte for byte, and the
    /// next open (without the failing step) finds it as it was.
    #[test]
    fn a_failing_migration_leaves_the_file_as_it_was() {
        // From the latest version, a new step that fails.
        let path = older_db("schema-fail-new", 0, None);
        drop(HistoryDb::open(&path).unwrap());
        let before = std::fs::read(&path).unwrap();
        let mut steps = MIGRATIONS.to_vec();
        steps.push((SCHEMA_VERSION + 1, fails));
        assert!(matches!(
            HistoryDb::open_with(&path, &steps),
            Err(OpenError::Sqlite(_))
        ));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.load().unwrap().0.len(), 3);
        drop(db);

        // A real step failing: 0.6.0 rows to rehash, one of which isn't an item.
        let path = older_db("schema-fail-rehash", 0, None);
        Connection::open(&path)
            .unwrap()
            .execute(
                "INSERT INTO clips (id, rank, data) VALUES (9, 5, 'not json')",
                [],
            )
            .unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(HistoryDb::open(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(user_version(&path), 0);
    }

    fn journal_mode(path: &Path) -> String {
        Connection::open(path)
            .unwrap()
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap()
    }

    /// The versions in `MIGRATIONS` are 1, 2, … N: each exactly one more than the one before,
    /// so none is skipped, repeated or out of order.
    #[test]
    fn migration_versions_count_up_from_one() {
        let versions: Vec<u32> = MIGRATIONS.iter().map(|m| m.0).collect();
        let want: Vec<u32> = (1..=MIGRATIONS.len() as u32).collect();
        assert_eq!(versions, want);
        assert_eq!(SCHEMA_VERSION, MIGRATIONS.len() as u32);
    }

    /// WAL is turned on after the migrations, and only when they all worked: a database in
    /// SQLite's rollback-journal mode stays in it, byte for byte, when a step fails, and is in
    /// WAL once a later open succeeds. (Turned on before the migrations, the failed open would
    /// already have changed the file's header.)
    #[test]
    fn wal_is_turned_on_after_the_migrations() {
        let path = older_db_in("schema-wal-after", SCHEMA_VERSION, None, "delete");
        assert_eq!(journal_mode(&path), "delete");
        let before = std::fs::read(&path).unwrap();
        let mut steps = MIGRATIONS.to_vec();
        steps.push((SCHEMA_VERSION + 1, fails));
        assert!(HistoryDb::open_with(&path, &steps).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before, "a failed open wrote");
        assert_eq!(journal_mode(&path), "delete", "still the rollback journal");

        // From version 0 (0.6.0) in the rollback journal, every step runs, then WAL.
        let path = older_db_in("schema-wal-0.6.0", 0, None, "delete");
        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.load().unwrap().0.len(), 3);
        drop(db);
        assert_eq!(user_version(&path), SCHEMA_VERSION);
        assert_eq!(journal_mode(&path), "wal");
    }

    /// Step 2 reads rows as 0.6.0 wrote them (`frozen_v2`), not as today's `Clip`: rows pinned
    /// here exactly as 0.6.0 wrote them, every field set, keep upgrading and loading. Only the
    /// hash changes; every other field is kept as written.
    #[test]
    fn rows_written_by_0_6_0_keep_upgrading() {
        use crate::store::{hash_text, secret_hash};
        // As 0.6.0's serde wrote them (from `ebf42ac`, the 0.6.0 release).
        let pinned = [
            (
                9,
                r#"{"id":9,"data":{"Text":"fn main() {}"},"hash":17,"created":1795000000,"last_used":1795000100,"uses":3,"pinned":true,"sensitive":null,"expires_at":null,"name":null,"first_copied":1794000000,"copies":2,"source":{"name":"Terminal","id":"com.apple.Terminal","path":"/System/Applications/Utilities/Terminal.app"},"lang":"Rust"}"#,
            ),
            (
                8,
                r#"{"id":8,"data":{"Secret":{"secret_id":40}},"hash":18,"created":1795000000,"last_used":0,"uses":0,"pinned":false,"sensitive":null,"expires_at":null,"name":null,"first_copied":0,"copies":1,"source":null,"lang":null}"#,
            ),
            (
                7,
                r#"{"id":7,"data":{"Image":{"width":3,"height":2}},"hash":19,"created":1795000000,"last_used":0,"uses":0,"pinned":false,"sensitive":null,"expires_at":null,"name":"Logo","first_copied":0,"copies":1,"source":null,"lang":null}"#,
            ),
            // The fewest fields 0.6.0 read.
            (
                6,
                r#"{"id":6,"data":{"Text":"short"},"hash":20,"created":1795000000}"#,
            ),
        ];
        let path = fresh_db("schema-pinned-0.6.0");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
                 CREATE INDEX clips_rank ON clips(rank);
                 CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta (key, value) VALUES ('next_id', '41');",
            )
            .unwrap();
            for (id, json) in pinned {
                conn.execute(
                    "INSERT INTO clips (id, rank, data) VALUES (?1, ?1, ?2)",
                    params![id, json],
                )
                .unwrap();
            }
        }
        let mut db = HistoryDb::open(&path).unwrap();
        let (clips, next_id) = db.load().unwrap();
        assert_eq!(next_id, 41);
        let hashes: Vec<(u64, u64)> = clips.iter().map(|c| (c.id, c.hash)).collect();
        assert_eq!(
            hashes,
            [
                (9, hash_text("fn main() {}")),
                (8, secret_hash(40)),
                (7, 19),
                (6, hash_text("short")),
            ]
        );
        let code = &clips[0];
        assert!(code.pinned);
        assert_eq!((code.uses, code.copies), (3, 2));
        assert_eq!(code.lang, Some(crate::code::Lang::Rust));
        assert_eq!(code.source.as_ref().unwrap().id, "com.apple.Terminal");
        assert_eq!(clips[2].name.as_deref(), Some("Logo"));
        drop(db);
        // On disk: each row as written, but for the hash (fields in their order).
        for ((id, json), (rid, _, now, _)) in pinned.iter().rev().zip(rows(&path)) {
            assert_eq!(*id, rid);
            let mut want: serde_json::Value = serde_json::from_str(json).unwrap();
            let got: serde_json::Value = serde_json::from_str(&now).unwrap();
            want["hash"] = got["hash"].clone();
            assert_eq!(serde_json::to_string(&want).unwrap(), now, "row {id}");
        }
    }

    /// A database whose `-wal` holds changes from before (a crash) and that fails to open: the
    /// connection is closed without folding the log into history.db, so both files are left
    /// byte for byte. (By default, SQLite checkpoints the log into the file as it closes.)
    #[test]
    fn a_failed_open_leaves_a_leftover_wal_alone() {
        let path = older_db("schema-leftover-wal", 1, None);
        {
            // Closing this one without a checkpoint leaves the row only in the log.
            let conn = Connection::open(&path).unwrap();
            conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
                .unwrap();
            conn.execute(
                "INSERT INTO clips (id, rank, data) VALUES (9, 5, 'not json')",
                [],
            )
            .unwrap();
        }
        let wal = sidecar(&path, "-wal");
        let (db_before, wal_before) = (std::fs::read(&path).unwrap(), std::fs::read(&wal).unwrap());
        assert!(!wal_before.is_empty(), "the row is in the log");
        assert!(HistoryDb::open(&path).is_err(), "step 2 can't read the row");
        assert_eq!(std::fs::read(&path).unwrap(), db_before, "history.db");
        assert_eq!(std::fs::read(&wal).unwrap(), wal_before, "history.db-wal");
        assert_eq!(user_version(&path), 1);

        // A newer database with a log: refused by the read-only look alone.
        let path = older_db("schema-leftover-wal-newer", SCHEMA_VERSION, None);
        {
            let conn = Connection::open(&path).unwrap();
            conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
                .unwrap();
            conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
                .unwrap();
        }
        let wal = sidecar(&path, "-wal");
        let (db_before, wal_before) = (std::fs::read(&path).unwrap(), std::fs::read(&wal).unwrap());
        assert!(matches!(
            HistoryDb::open(&path),
            Err(OpenError::Newer { .. })
        ));
        assert_eq!(std::fs::read(&path).unwrap(), db_before, "history.db");
        assert_eq!(std::fs::read(&wal).unwrap(), wal_before, "history.db-wal");
    }

    /// A good database with a log from before opens with what is in the log, and closing it
    /// afterwards folds the log in as usual.
    #[test]
    fn a_leftover_wal_is_read_and_then_checkpointed() {
        let path = older_db("schema-leftover-wal-good", SCHEMA_VERSION, None);
        {
            let conn = Connection::open(&path).unwrap();
            conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
                .unwrap();
            conn.execute(
                "INSERT INTO clips (id, rank, data) VALUES (9, 50, ?1)",
                [r#"{"id":9,"data":{"Text":"only in the log"},"hash":0,"created":1}"#],
            )
            .unwrap();
        }
        let mut db = HistoryDb::open(&path).unwrap();
        let (clips, _) = db.load().unwrap();
        assert_eq!(clips[0].text(), Some("only in the log"));
        drop(db);
        assert!(
            std::fs::metadata(sidecar(&path, "-wal")).map_or(true, |m| m.len() == 0),
            "checkpointed on close"
        );
        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.load().unwrap().0.len(), 4);
    }

    /// A row step 2 accepts (a 0.6.0 item with a stale hash) but `load` doesn't (keyed 12, it
    /// says it is item 9): the pending step must not be kept. The open fails, and history.db
    /// (and a log left from before, when there is one) stays byte for byte, at version 0.
    #[test]
    fn a_migration_is_not_kept_when_the_rows_wont_load() {
        const ROW: &str = r#"{"id":9,"data":{"Text":"filed under 12"},"hash":4,"created":70}"#;
        for leftover_wal in [false, true] {
            let name = format!("schema-wont-load-{leftover_wal}");
            let path = older_db(&name, 0, None);
            {
                let conn = Connection::open(&path).unwrap();
                if leftover_wal {
                    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
                        .unwrap();
                }
                conn.execute(
                    "INSERT INTO clips (id, rank, data) VALUES (12, 1, ?1)",
                    [ROW],
                )
                .unwrap();
            }
            assert!(
                frozen_v2::rehash(ROW).unwrap().is_some(),
                "step 2 accepts it"
            );
            let wal = sidecar(&path, "-wal");
            let read_wal = || std::fs::read(&wal).unwrap_or_default();
            let (db_before, wal_before) = (std::fs::read(&path).unwrap(), read_wal());
            assert_eq!(!wal_before.is_empty(), leftover_wal, "{name}");
            match HistoryDb::open(&path) {
                Err(OpenError::Sqlite(e)) => {
                    assert!(e.to_string().contains("row 12 holds item 9"), "{name}: {e}");
                }
                Err(e) => panic!("{name}: {e}"),
                Ok(_) => panic!("{name}: opened"),
            }
            assert_eq!(
                std::fs::read(&path).unwrap(),
                db_before,
                "{name}: history.db"
            );
            assert_eq!(read_wal(), wal_before, "{name}: history.db-wal");
            assert_eq!(user_version(&path), 0, "{name}");
            let data: String = Connection::open(&path)
                .unwrap()
                .query_row("SELECT data FROM clips WHERE id = 7", [], |r| r.get(0))
                .unwrap();
            assert!(data.contains(r#""hash":1"#), "{name}: not rehashed: {data}");
        }
    }

    /// The first look is read-only: a newer database, with an empty log and an index left
    /// beside it, is refused with every file kept as it was, the log included. (A read-write
    /// connection deletes an empty log as it closes.)
    #[test]
    fn a_refused_open_only_reads() {
        let path = older_db("schema-read-only-look", SCHEMA_VERSION + 1, None);
        let wal = sidecar(&path, "-wal");
        std::fs::write(&wal, b"").unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(matches!(
            HistoryDb::open(&path),
            Err(OpenError::Newer { .. })
        ));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(wal.exists(), "the empty log is still there");
    }

    /// A database from a newer ClipCraft is refused before anything is written.
    #[test]
    fn a_newer_database_is_refused() {
        let path = older_db("schema-newer", SCHEMA_VERSION + 5, None);
        let before = std::fs::read(&path).unwrap();
        match HistoryDb::open(&path) {
            Err(OpenError::Newer { found, known }) => {
                assert_eq!((found, known), (SCHEMA_VERSION + 5, SCHEMA_VERSION));
            }
            Err(e) => panic!("{e}"),
            Ok(_) => panic!("opened"),
        }
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    // ---- Kept formatting (#220) ----

    fn rich_clip(id: u64, text: &str, html: &str) -> Clip {
        use crate::store::ClipData;
        Clip {
            id,
            data: ClipData::Text(text.into()),
            hash: crate::store::hash_text(text),
            created: 100 + id,
            last_used: 0,
            uses: 0,
            pinned: false,
            sensitive: None,
            expires_at: None,
            name: None,
            first_copied: 100 + id,
            copies: 1,
            source: None,
            lang: None,
            pin_order: 0,
            rich: clipcraft_model::Rich::new(Some(html.into()), None),
            ocr_text: None,
            ocr_failed: None,
            snippet: None,
        }
    }

    /// A database at schema 3 as a 0.11 build left it: three items, serialised as that build did
    /// (no `rich` key at all).
    fn db_at_0_11(name: &str) -> std::path::PathBuf {
        let path = fresh_db(name);
        let mut clips = vec![
            rich_clip(7, "meeting notes", "x"),
            rich_clip(6, "old note", "x"),
            rich_clip(5, "third", "x"),
        ];
        for c in &mut clips {
            c.rich = None;
        }
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode = wal;
             CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
             CREATE INDEX clips_rank ON clips(rank);
             CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta (key, value) VALUES ('next_id', '40');
             INSERT INTO meta (key, value) VALUES ('hash_scheme', '2');",
        )
        .unwrap();
        conn.pragma_update(None, "user_version", 3).unwrap();
        for (i, c) in clips.iter().enumerate() {
            let json = serde_json::to_string(c).unwrap();
            assert!(!json.contains("rich"));
            conn.execute(
                "INSERT INTO clips (id, rank, data, text) VALUES (?1, ?2, ?3, ?4)",
                params![c.id as i64, 30 - 10 * i as i64, json, c.text()],
            )
            .unwrap();
        }
        path
    }

    /// A database a 0.11 build wrote (schema 3, no formatting anywhere) opens at the newest
    /// schema with every row as it was; nothing is rewritten by the upgrade or by the first save;
    /// and formatting added later, small and packed, survives a restart.
    #[test]
    fn a_0_11_database_gets_formatting_and_keeps_it() {
        let path = db_at_0_11("schema-v3-rich");
        let before = rows(&path);
        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        let (mut clips, next_id) = db.load().unwrap();
        assert_eq!(clips.iter().map(|c| c.id).collect::<Vec<_>>(), [7, 6, 5]);
        assert!(clips.iter().all(|c| c.rich.is_none()));
        assert_eq!(db.sync(&clips, next_id).unwrap(), 0, "nothing is rewritten");
        assert_eq!(rows(&path), before, "every row is as it was");

        let big = format!("<p>{}</p>", "formatted words ".repeat(2000));
        let rtf = "{\\rtf1\\ansi old {\\b note}}";
        clips[0].rich = clipcraft_model::Rich::new(Some("<b>meeting</b> notes".into()), None);
        clips[1].rich = clipcraft_model::Rich::new(Some(big.clone()), Some(rtf.into()));
        assert_eq!(db.sync(&clips, next_id).unwrap(), 2);
        drop(db);
        let after = rows(&path);
        // `rows` is by id: 5, 6, 7.
        assert!(
            after[2]
                .2
                .contains(r#""rich":{"html":"<b>meeting</b> notes"}"#)
        );
        assert!(
            after[1].2.contains(r#""z":"#) && after[1].2.len() < big.len() / 4,
            "a large one is stored deflated"
        );
        assert_eq!(after[0], before[0], "the third item's row is untouched");

        let mut db = HistoryDb::open(&path).unwrap();
        let (back, _) = db.load().unwrap();
        let rich = |id: u64| back.iter().find(|c| c.id == id).unwrap().rich.clone();
        assert_eq!(
            rich(7).and_then(|r| r.html).as_deref(),
            Some("<b>meeting</b> notes")
        );
        let r6 = rich(6).unwrap();
        assert_eq!(r6.html.as_deref(), Some(big.as_str()));
        assert_eq!(r6.rtf.as_deref(), Some(rtf));
        assert_eq!(rich(5), None);
        assert_eq!(
            db.sync(&back, 40).unwrap(),
            0,
            "read back, nothing to write"
        );
    }

    /// A build that doesn't know the formatting (steps 1 to 5: the build with picture text) refuses
    /// a database that has the new step, with the file untouched, instead of opening it and writing every
    /// row it changes back without the formatting.
    #[test]
    fn an_older_build_refuses_a_database_with_formatting() {
        let path = fresh_db("rich-older-build");
        let mut db = HistoryDb::open(&path).unwrap();
        let clips = vec![rich_clip(1, "styled", "<b>styled</b>")];
        db.sync(&clips, 2).unwrap();
        drop(db);
        let before = std::fs::read(&path).unwrap();
        match HistoryDb::open_with(&path, &MIGRATIONS[..5]) {
            Err(OpenError::Newer { found, known }) => {
                assert_eq!((found, known), (SCHEMA_VERSION, 5));
                assert_eq!(MIGRATIONS[5].0, 6, "the formatting is step 6");
            }
            Err(e) => panic!("{e}"),
            Ok(_) => panic!("an older build opened it"),
        }
        assert_eq!(std::fs::read(&path).unwrap(), before, "not changed");
        // And this build still reads it all.
        let mut db = HistoryDb::open(&path).unwrap();
        assert!(db.load().unwrap().0[0].is_formatted());
    }

    /// A damaged `rich` value never fails the load: the item and its text come back, without
    /// formatting, and the next save writes the row without the damaged value.
    #[test]
    fn a_damaged_formatting_value_keeps_the_text() {
        let path = db_at_0_11("schema-damaged-rich");
        let good = rows(&path)[1].2.clone();
        let damaged = format!(r#"{},"rich":{{"z":"%%%"}}}}"#, &good[..good.len() - 1]);
        Connection::open(&path)
            .unwrap()
            .execute("UPDATE clips SET data = ?1 WHERE id = 6", [&damaged])
            .unwrap();
        let mut db = HistoryDb::open(&path).unwrap();
        let (clips, next_id) = db.load().unwrap();
        assert_eq!(clips.len(), 3, "every item loads");
        let c = clips.iter().find(|c| c.id == 6).unwrap();
        assert_eq!(c.text(), Some("old note"));
        assert!(c.rich.is_none());
        assert_eq!(db.sync(&clips, next_id).unwrap(), 1);
        assert_eq!(
            rows(&path)[1].2,
            good,
            "written as any item without formatting"
        );
    }

    // ---- The link of an item pasted from a snippet (#373) ----

    /// The link is one more key of the row's JSON and no schema step, so a 0.14.0 build (or a
    /// 0.15.0 one from before the link) opens the file as it always did and reads the item as
    /// plain text; an item without a link is written exactly as before; an older file loads with
    /// no links; and a key this build does not know loads too.
    #[test]
    fn a_snippet_link_is_one_more_key_and_no_new_schema() {
        use clipcraft_model::SnippetRef;
        // The newest step is the one 0.14.0 shipped: what an older build refuses is only a step
        // it does not know.
        assert_eq!(SCHEMA_VERSION, 8);
        let path = fresh_db("snippet-link");
        let mut db = HistoryDb::open(&path).unwrap();
        let mut linked = rich_clip(2, "Hi Zoë", "x");
        linked.rich = None;
        linked.snippet = SnippetRef::new(42, false);
        let mut kept = rich_clip(3, "gate 4521", "x");
        kept.rich = None;
        kept.snippet = SnippetRef::new(43, true);
        let mut plain = rich_clip(1, "plain", "x");
        plain.rich = None;
        let clips = vec![kept, linked, plain];
        db.sync(&clips, 10).unwrap();
        drop(db);
        let rows = rows(&path);
        assert!(!rows[0].2.contains("snippet"), "{}", rows[0].2);
        assert!(
            rows[1].2.ends_with(r#","snippet":{"id":42}}"#),
            "{}",
            rows[1].2
        );
        assert!(
            rows[2].2.ends_with(r#","snippet":{"id":43,"kept":true}}"#),
            "{}",
            rows[2].2
        );
        // What an older build reads: the same row without the key.
        let stripped = rows[1].2.replace(r#","snippet":{"id":42}"#, "");
        let c: Clip = serde_json::from_str(&stripped).unwrap();
        assert!(c.snippet.is_none() && c.text() == Some("Hi Zoë"));
        // And an unknown key (a later build's) does not stop an item loading.
        let later = rows[1].2.replace(r#""snippet""#, r#""future":1,"snippet""#);
        let c: Clip = serde_json::from_str(&later).unwrap();
        assert_eq!(c.snippet.map(clipcraft_model::SnippetRef::id), Some(42));

        let mut db = HistoryDb::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), 8);
        let (back, next) = db.load().unwrap();
        let link = |id: u64| back.iter().find(|c| c.id == id).unwrap().snippet;
        assert_eq!(link(2), SnippetRef::new(42, false));
        assert_eq!(link(3), SnippetRef::new(43, true));
        assert_eq!(link(1), None);
        assert_eq!(
            db.sync(&back, next).unwrap(),
            0,
            "read back, nothing to write"
        );
    }

    /// A round trip through an older build (0.14.0, or 0.15.0 from before the link): it knows
    /// every schema step this build wrote, so it opens the file; it reads a linked item as plain
    /// text (its `Clip` has no such key), and its first save writes those rows back without the
    /// key, because they differ from what it read. So the link, and the kept mark with it, can be
    /// lost on the way, but never changed into another one, and nothing else is: every item, its
    /// text and its place stay, an item without a link is not even rewritten, and this build
    /// reads the file again as plain items.
    #[test]
    fn an_older_build_opens_a_database_with_links_and_loses_only_the_links() {
        use clipcraft_model::SnippetRef;
        let path = fresh_db("snippet-link-older-build");
        let mut db = HistoryDb::open(&path).unwrap();
        let mut clips = Vec::new();
        for (id, text, link) in [
            (3, "gate 4521", SnippetRef::new(43, true)),
            (2, "Hi Zoë", SnippetRef::new(42, false)),
            (1, "plain", None),
        ] {
            let mut c = rich_clip(id, text, "x");
            c.rich = None;
            c.snippet = link;
            clips.push(c);
        }
        db.sync(&clips, 10).unwrap();
        drop(db);
        let before = rows(&path);

        // The older build: the same steps, so it opens; it holds no links.
        let mut old = HistoryDb::open_with(&path, MIGRATIONS).expect("an older build opens it");
        assert_eq!(old.schema_version().unwrap(), SCHEMA_VERSION);
        let (mut held, next) = old.load().unwrap();
        for c in &mut held {
            c.snippet = None;
        }
        assert_eq!(old.sync(&held, next).unwrap(), 2, "the two linked rows");
        drop(old);
        let after = rows(&path);
        assert_eq!(after.len(), before.len(), "no row is deleted");
        for (b, a) in before.iter().zip(&after) {
            assert_eq!(
                (a.0, a.1, &a.3),
                (b.0, b.1, &b.3),
                "id, place and text stay"
            );
        }
        assert_eq!(
            after[0].2, before[0].2,
            "an item without a link is untouched"
        );
        assert!(after.iter().all(|r| !r.2.contains("snippet")));

        // This build again: plain items, and nothing more to write.
        let mut db = HistoryDb::open(&path).unwrap();
        let (back, next) = db.load().unwrap();
        assert_eq!(back.len(), 3);
        assert!(back.iter().all(|c| c.snippet.is_none()));
        assert_eq!(db.sync(&back, next).unwrap(), 0);
    }

    /// A damaged link never stops a row, or the history, loading: the item comes back as plain
    /// text, and the next save writes it as one.
    #[test]
    fn a_damaged_snippet_link_keeps_the_item() {
        let path = db_at_0_11("snippet-link-damaged");
        let good = rows(&path)[1].2.clone();
        let damaged = format!(
            r#"{},"snippet":{{"id":0,"kept":true}}}}"#,
            &good[..good.len() - 1]
        );
        Connection::open(&path)
            .unwrap()
            .execute("UPDATE clips SET data = ?1 WHERE id = 6", [&damaged])
            .unwrap();
        let mut db = HistoryDb::open(&path).unwrap();
        let (clips, next_id) = db.load().unwrap();
        assert_eq!(clips.len(), 3, "every item loads");
        let c = clips.iter().find(|c| c.id == 6).unwrap();
        assert_eq!(c.text(), Some("old note"));
        assert!(c.snippet.is_none());
        assert_eq!(db.sync(&clips, next_id).unwrap(), 1);
        assert_eq!(rows(&path)[1].2, good);
    }

    /// A database from before the link loads with no links and is not rewritten.
    #[test]
    fn an_older_database_has_no_snippet_links() {
        let path = db_at_0_11("snippet-link-old");
        let before = rows(&path);
        let mut db = HistoryDb::open(&path).unwrap();
        let (clips, next_id) = db.load().unwrap();
        assert!(clips.iter().all(|c| c.snippet.is_none()));
        assert_eq!(db.sync(&clips, next_id).unwrap(), 0);
        assert_eq!(rows(&path), before);
    }

    /// Formatting is part of the row, so everything that removes a row removes it too: a deleted
    /// item, and "Remove formatting" once the log is emptied; and a hidden item never has a row.
    #[test]
    fn removed_formatting_does_not_stay_in_the_files() {
        const MARK: &str = "QXZ-MARK-7731";
        let on_disk = |path: &Path| -> bool {
            [path.to_path_buf(), sidecar(path, "-wal")].iter().any(|f| {
                std::fs::read(f).is_ok_and(|b| b.windows(MARK.len()).any(|w| w == MARK.as_bytes()))
            })
        };
        let path = fresh_db("rich-scrub");
        let mut db = HistoryDb::open(&path).unwrap();
        let mut clips = vec![
            rich_clip(1, "kept", &format!("<b>{MARK}</b>")),
            rich_clip(2, "hidden", &format!("<b>{MARK}</b>")),
        ];
        clips[1].sensitive = Some(crate::store::Sensitive::Manual);
        db.sync(&clips, 3).unwrap();
        assert!(on_disk(&path), "the formatting is in the row (sanity)");
        assert_eq!(rows(&path).len(), 1, "the hidden item has no row");

        // "Remove formatting": the row is rewritten, and the old one is gone after the scrub.
        clips[0].rich = None;
        db.sync(&clips, 3).unwrap();
        assert!(db.scrub(Scrub::Checkpoint).unwrap());
        assert!(
            !on_disk(&path),
            "removed formatting is not left in the files"
        );

        // "Clear history": the item and its formatting are overwritten.
        clips[0].rich = clipcraft_model::Rich::new(Some(format!("<i>{MARK}</i>")), None);
        db.sync(&clips, 3).unwrap();
        assert!(on_disk(&path));
        db.sync(&[], 3).unwrap();
        assert!(db.scrub(Scrub::Vacuum).unwrap());
        assert!(!on_disk(&path), "a cleared history leaves nothing");
    }

    // ---- The full-text index (#234) ----

    /// The ids the index finds for `needle` (folded), read beside the writer, in ascending order.
    fn indexed_ids(path: &Path, needle: &str) -> Vec<i64> {
        let conn = Connection::open(path).unwrap();
        let expr = crate::text_index::match_expr(needle).unwrap();
        let mut q = conn
            .prepare("SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?1 ORDER BY rowid")
            .unwrap();
        q.query_map([expr], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    fn id_of(s: &Store, text: &str) -> i64 {
        s.clips.iter().find(|c| c.text() == Some(text)).unwrap().id as i64
    }

    /// The index follows every write: a new item, a changed text, a moved item (no re-index), and
    /// a removed one; and it is the same after reopening.
    #[test]
    fn the_index_follows_inserts_edits_and_deletes() {
        let path = fresh_db("index-sync");
        let mut db = HistoryDb::open(&path).unwrap();
        let mut s = Store::empty(None);
        s.settings.max_history = 1000;
        for t in ["Meeting NOTES for Thursday", "shopping list", "notebook"] {
            s.add_text(t.into());
        }
        db.sync(&s.clips, s.next_id).unwrap();
        let (notes, list, book) = (
            id_of(&s, "Meeting NOTES for Thursday"),
            id_of(&s, "shopping list"),
            id_of(&s, "notebook"),
        );
        assert_eq!(
            indexed_ids(&path, "notes"),
            vec![notes],
            "folded, so any case"
        );
        assert_eq!(indexed_ids(&path, "note"), vec![notes, book]);
        assert_eq!(indexed_ids(&path, "ing l"), vec![list], "across a space");

        // Edited text: the old words go, the new ones come.
        let c = s.clips.iter_mut().find(|c| c.id as i64 == list).unwrap();
        c.data = crate::store::ClipData::Text("grocery list".into());
        c.hash = crate::store::hash_text("grocery list");
        db.sync(&s.clips, s.next_id).unwrap();
        assert!(indexed_ids(&path, "shopping").is_empty());
        assert_eq!(indexed_ids(&path, "grocery"), vec![list]);

        // Moved to the top (only its rank changes): still found, once.
        s.add_text("notebook".into());
        assert_eq!(db.sync(&s.clips, s.next_id).unwrap(), 1);
        assert_eq!(indexed_ids(&path, "notebook"), vec![book]);

        // Deleted.
        s.remove(notes as u64);
        db.sync(&s.clips, s.next_id).unwrap();
        assert_eq!(indexed_ids(&path, "note"), vec![book]);
        drop(db);
        let mut db = HistoryDb::open(&path).unwrap();
        db.load().unwrap();
        assert!(db.index_usable());
        assert_eq!(indexed_ids(&path, "note"), vec![book]);
    }

    /// A database from before the index (schema 3) gets it, with every text found, and keeps
    /// every row as it was.
    #[test]
    fn an_older_database_is_indexed_when_it_opens() {
        let path = older_db("index-migrate", 3, None);
        let before = rows(&path);
        let mut db = HistoryDb::open(&path).unwrap();
        db.load().unwrap();
        assert!(db.index_usable());
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(indexed_ids(&path, "note"), vec![6, 7]);
        assert_eq!(indexed_ids(&path, "meeting"), vec![7]);
        assert_eq!(
            rows(&path),
            before,
            "every row (data, rank and text) is as it was"
        );
        let (loaded, _) = db.load().unwrap();
        assert_eq!(loaded.len(), 3, "the picture has no text and is kept");
    }

    /// The index is rebuilt from the rows when it is missing, made by another version, or does not
    /// match them, and the rows are never touched.
    #[test]
    fn the_index_is_rebuilt_when_missing_or_out_of_date() {
        let make = |name: &str| {
            let path = fresh_db(name);
            let mut db = HistoryDb::open(&path).unwrap();
            let mut s = Store::empty(None);
            s.settings.max_history = 1000;
            for t in ["alpha beta gamma", "delta epsilon", "zeta"] {
                s.add_text(t.into());
            }
            db.sync(&s.clips, s.next_id).unwrap();
            (path, s)
        };
        let check = |path: &Path, s: &Store, what: &str| {
            let mut db = HistoryDb::open(path).unwrap();
            db.load().unwrap();
            assert!(db.index_usable(), "{what}");
            assert_eq!(
                indexed_ids(path, "epsilon"),
                vec![id_of(s, "delta epsilon")],
                "{what}"
            );
            assert_eq!(
                indexed_ids(path, "gamma"),
                vec![id_of(s, "alpha beta gamma")]
            );
            assert!(db.index_bytes() > 0, "{what}: the index has a size to show");
        };

        // Dropped.
        let (path, s) = make("index-dropped");
        let before = rows(&path);
        Connection::open(&path)
            .unwrap()
            .execute_batch(DROP_INDEX)
            .unwrap();
        check(&path, &s, "dropped");
        assert_eq!(rows(&path), before);

        // Rows written by something that doesn't keep the index: a text it lost, and a text it
        // never saw.
        let (path, s) = make("index-stale");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute(
                "DELETE FROM clips_fts WHERE rowid = ?1",
                [id_of(&s, "zeta")],
            )
            .unwrap();
            conn.execute_batch(
                "INSERT INTO clips (id, rank, data, text)
                     VALUES (900, 900,
                         '{\"id\":900,\"data\":{\"Text\":\"unseen words\"},\"hash\":1,\"created\":1}',
                         'unseen words');",
            )
            .unwrap();
        }
        assert!(indexed_ids(&path, "zeta").is_empty());
        assert!(indexed_ids(&path, "unseen").is_empty());
        let mut db = HistoryDb::open(&path).unwrap();
        db.load().unwrap();
        assert!(db.index_usable());
        assert_eq!(indexed_ids(&path, "unseen"), vec![900]);
        assert_eq!(indexed_ids(&path, "zeta"), vec![id_of(&s, "zeta")]);

        // Made by another version of the index.
        let (path, s) = make("index-scheme");
        Connection::open(&path)
            .unwrap()
            .execute("UPDATE meta SET value = '0' WHERE key = 'text_index'", [])
            .unwrap();
        check(&path, &s, "other scheme");
        let scheme: String = Connection::open(&path)
            .unwrap()
            .query_row("SELECT value FROM meta WHERE key = 'text_index'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(scheme, INDEX_SCHEME);
    }

    /// Hidden and temporary items are never written, so their text can't be in the index, in the
    /// table or anywhere in the file.
    #[test]
    fn hidden_text_never_enters_the_index() {
        let path = fresh_db("index-hidden");
        let mut db = HistoryDb::open(&path).unwrap();
        let mut s = Store::empty(None);
        s.settings.max_history = 1000;
        s.add_text("an ordinary xylophone note".into());
        let card = "4111 1111 1111 1111";
        s.add_text(card.into());
        s.add_text("quixotic by hand".into());
        s.clips[0].sensitive = Some(crate::store::Sensitive::Manual);
        assert!(
            s.clips
                .iter()
                .any(|c| c.text() == Some(card) && c.sensitive.is_some()),
            "the card number is hidden"
        );
        db.sync(&s.clips, s.next_id).unwrap();
        assert!(indexed_ids(&path, "quixotic").is_empty());
        assert!(indexed_ids(&path, "4111 1111").is_empty());
        assert_eq!(indexed_ids(&path, "xylophone").len(), 1);
        db.scrub(Scrub::Vacuum).unwrap();
        drop(db);
        for ext in ["", "-wal"] {
            let bytes = std::fs::read(format!("{}{ext}", path.display())).unwrap_or_default();
            assert!(
                !bytes.windows(7).any(|w| w == b"quixoti"),
                "hidden text isn't in the file{ext}"
            );
        }

        // An item that turns hidden after it was saved (Save to Secrets, Make temporary) leaves
        // the index with its row.
        let mut db = HistoryDb::open(&path).unwrap();
        db.load().unwrap();
        let id = id_of(&s, "an ordinary xylophone note");
        s.clips
            .iter_mut()
            .find(|c| c.id as i64 == id)
            .unwrap()
            .sensitive = Some(crate::store::Sensitive::Password);
        db.sync(&s.clips, s.next_id).unwrap();
        assert!(indexed_ids(&path, "xylophone").is_empty());
    }

    /// An item that keeps its formatting (#220) is indexed by its plain text only: the HTML and RTF
    /// it carries are in the row's JSON and nowhere in the index or the folded text.
    #[test]
    fn formatting_never_enters_the_index() {
        let path = fresh_db("index-rich");
        let mut db = HistoryDb::open(&path).unwrap();
        let mut c = rich_clip(1, "plain words here", "x");
        c.rich = clipcraft_model::Rich::new(
            Some("<b class=\"zqhtmlmark\">plain</b> words".into()),
            Some("{\\rtf1 zqrtfmark plain words}".into()),
        );
        assert!(c.rich.is_some());
        db.sync(&[c], 2).unwrap();
        assert_eq!(indexed_ids(&path, "plain wor"), vec![1]);
        for mark in ["zqhtmlmark", "zqrtfmark", "rtf1", "class"] {
            assert!(indexed_ids(&path, mark).is_empty(), "{mark} is not indexed");
        }
        // The index is contentless: it holds no text at all, formatted or not.
        let conn = Connection::open(&path).unwrap();
        assert!(!has_column(&conn, "text_lc").unwrap());
        let text: String = conn
            .query_row("SELECT text FROM clips WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(text, "plain words here");
        let kept: Option<String> = conn
            .query_row("SELECT folded FROM clips_fts WHERE rowid = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(kept, None, "a contentless index gives no text back");
    }

    /// A database as 0.12.0 left it (schema 7): the rows of [`older_db`] and more, the column
    /// `text_lc`, the triggers and the external-content table, written by raw SQL and the frozen
    /// step 7, the way that build's saves did. `extra` rows of `text <n>` are added.
    fn db_at_0_12(name: &str, extra: u64) -> std::path::PathBuf {
        let path = older_db(name, 3, Some("2"));
        drop(HistoryDb::open_with(&path, &MIGRATIONS[..7]).unwrap());
        let conn = Connection::open(&path).unwrap();
        let mut ins = conn
            .prepare(
                "INSERT INTO clips (id, rank, data, text, text_lc) VALUES (?1, ?1, ?2, ?3, ?4)",
            )
            .unwrap();
        for id in 100..100 + extra {
            let text = format!("Entry {id} of İstanbul, STRASSE and the usual words");
            let data = format!(
                r#"{{"id":{id},"data":{{"Text":{}}},"hash":{id},"created":{id}}}"#,
                serde_json::to_string(&text).unwrap()
            );
            ins.execute(params![id as i64, data, text, fold(&text)])
                .unwrap();
        }
        drop(ins);
        drop(conn);
        path
    }

    /// A schema 7 database (the index with its copy of every text, #234) opens at 8 (#324): the
    /// column and triggers are gone, every row is as it was, the same searches find the same items
    /// in the new index, the file shrinks, and a build that knows only schema 7 refuses it.
    #[test]
    fn a_schema_7_database_loses_the_copy_and_keeps_every_row() {
        let path = db_at_0_12("schema-v7-to-v8", 1500);
        assert_eq!(user_version(&path), 7);
        let conn = Connection::open(&path).unwrap();
        assert!(has_column(&conn, "text_lc").unwrap());
        let before = rows(&path);
        let found = |needle: &str| -> Vec<i64> {
            let expr = crate::text_index::match_expr(needle).unwrap();
            let mut q = conn
                .prepare("SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?1 ORDER BY rowid")
                .unwrap();
            q.query_map([expr], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let needles = ["note", "meeting", "entry 12", "i̇stanbul", "strasse", "zzzq"];
        let old_answers: Vec<_> = needles.iter().map(|n| found(n)).collect();
        assert_eq!(old_answers[0], vec![6, 7]);
        drop(conn);
        let bytes_before = std::fs::metadata(&path).unwrap().len();

        let mut db = HistoryDb::open(&path).unwrap();
        let (loaded, next_id) = db.load().unwrap();
        assert_eq!(loaded.len(), 3 + 1500);
        assert_eq!(db.schema_version().unwrap(), 8);
        assert!(db.index_usable());
        assert!(
            db.shrink_pending,
            "the file is rebuilt by the first save, not by open"
        );
        assert_eq!(
            std::fs::metadata(&path).unwrap().len(),
            bytes_before,
            "open does not rebuild the file"
        );
        // The first scrub (as the first save does) rebuilds it; rows aren't written for that.
        let _ = (&loaded, next_id);
        db.scrub(Scrub::Checkpoint).unwrap();
        assert!(!db.shrink_pending);
        drop(db);
        assert_eq!(
            rows(&path),
            before,
            "every row (data, rank, text) is as it was"
        );
        let conn = Connection::open(&path).unwrap();
        assert!(!has_column(&conn, "text_lc").unwrap(), "the copy is gone");
        let objects: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name LIKE 'clips_fts_a%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(objects, 0, "no triggers keep the index: the app does");
        drop(conn);
        let conn = Connection::open(&path).unwrap();
        let found_now = |needle: &str| -> Vec<i64> {
            let expr = crate::text_index::match_expr(needle).unwrap();
            let mut q = conn
                .prepare("SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?1 ORDER BY rowid")
                .unwrap();
            q.query_map([expr], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let new_answers: Vec<_> = needles.iter().map(|n| found_now(n)).collect();
        assert_eq!(
            new_answers, old_answers,
            "the new index answers as the old one did"
        );
        drop(conn);
        assert!(
            std::fs::metadata(&path).unwrap().len() < bytes_before,
            "the file was rebuilt, so it is smaller"
        );
        match HistoryDb::open_with(&path, &MIGRATIONS[..7]) {
            Err(OpenError::Newer { found, known }) => assert_eq!((found, known), (8, 7)),
            Err(e) => panic!("{e}"),
            Ok(_) => panic!("opened"),
        }
        assert_eq!(rows(&path), before, "a refused open changes nothing");
    }

    /// An index that can't be written never stops the history from being saved: the rows are
    /// written, search goes back to reading every item, and the next open makes the index again.
    #[test]
    fn a_broken_index_never_blocks_saving() {
        let path = fresh_db("index-broken");
        let mut db = HistoryDb::open(&path).unwrap();
        let mut s = Store::empty(None);
        s.settings.max_history = 1000;
        s.add_text("first words".into());
        db.sync(&s.clips, s.next_id).unwrap();
        assert!(db.index_usable());
        // Something takes the index's table away under the running writer.
        Connection::open(&path)
            .unwrap()
            .execute_batch(DROP_INDEX)
            .unwrap();
        s.add_text("second words".into());
        assert_eq!(db.sync(&s.clips, s.next_id).unwrap(), 1);
        assert!(!db.index_usable(), "search reads every item now");
        assert_eq!(rows(&path).len(), 2, "both texts are saved");
        drop(db);
        let mut db = HistoryDb::open(&path).unwrap();
        db.load().unwrap();
        assert!(db.index_usable());
        assert_eq!(indexed_ids(&path, "second").len(), 1);
        assert_eq!(indexed_ids(&path, "words").len(), 2);
    }

    /// A history with many saves behind it, as a long run of copying leaves: every save put its
    /// entries in a segment of the index of its own.
    fn many_saves(name: &str) -> (std::path::PathBuf, HistoryDb, Store) {
        let path = fresh_db(name);
        let mut db = HistoryDb::open(&path).unwrap();
        let mut s = Store::empty(None);
        s.settings.max_history = 100_000;
        for i in 0..1200 {
            s.add_text(format!("note {i} about {}", i * 7919 % 10_007));
            db.sync(&s.clips, s.next_id).unwrap();
        }
        (path, db, s)
    }

    fn file_has(path: &Path, ext: &str, needle: &[u8]) -> bool {
        let bytes = std::fs::read(format!("{}{ext}", path.display())).unwrap_or_default();
        bytes.windows(needle.len()).any(|w| w == needle)
    }

    const SECRET_PIECES: [&[u8]; 6] = [b"zqxjvk", b"qxj", b"xjv", b"jvk", b"unmistakable", b"unm"];

    /// Deleted text doesn't stay readable in the index. FTS5 only marks a deleted entry until its
    /// segments are merged, so the scrub merges them: after the delete and the scrub the file
    /// and its log hold none of the words, not even their trigrams, however many saves came
    /// before and with no save after the delete to merge anything by luck.
    #[test]
    fn deleted_text_is_overwritten_in_the_index_too() {
        let (path, mut db, mut s) = many_saves("index-scrub");
        s.add_text("an unmistakable zqxjvk phrase".into());
        db.sync(&s.clips, s.next_id).unwrap();
        db.scrub(Scrub::Checkpoint).unwrap();
        for needle in SECRET_PIECES {
            assert!(file_has(&path, "", needle), "{needle:?} is in the file");
        }
        let id = id_of(&s, "an unmistakable zqxjvk phrase") as u64;
        s.remove(id);
        db.sync(&s.clips, s.next_id).unwrap();
        db.scrub(Scrub::Checkpoint).unwrap();
        drop(db);
        for needle in SECRET_PIECES {
            assert!(
                !file_has(&path, "", needle) && !file_has(&path, "-wal", needle),
                "{} is gone from the file and its log",
                String::from_utf8_lossy(needle)
            );
        }
    }

    /// The same for a text that is edited (its old words go) and for one that is hidden (Save to
    /// Secrets, Make temporary: the row is deleted by the next save).
    #[test]
    fn edited_and_hidden_text_leave_the_index_too() {
        let (path, mut db, mut s) = many_saves("index-scrub-edit");
        s.add_text("an unmistakable zqxjvk phrase".into());
        db.sync(&s.clips, s.next_id).unwrap();
        db.scrub(Scrub::Checkpoint).unwrap();
        let id = id_of(&s, "an unmistakable zqxjvk phrase") as u64;
        s.clips.iter_mut().find(|c| c.id == id).unwrap().sensitive =
            Some(crate::store::Sensitive::Manual);
        db.sync(&s.clips, s.next_id).unwrap();
        db.scrub(Scrub::Checkpoint).unwrap();
        for needle in SECRET_PIECES {
            assert!(!file_has(&path, "", needle), "hidden: {needle:?}");
            assert!(!file_has(&path, "-wal", needle), "hidden, log: {needle:?}");
        }

        s.add_text("other wqzpfh words".into());
        db.sync(&s.clips, s.next_id).unwrap();
        db.scrub(Scrub::Checkpoint).unwrap();
        assert!(file_has(&path, "", b"wqzpfh"));
        let id = id_of(&s, "other wqzpfh words");
        let c = s.clips.iter_mut().find(|c| c.id as i64 == id).unwrap();
        c.data = crate::store::ClipData::Text("other plain words".into());
        c.hash = crate::store::hash_text("other plain words");
        db.sync(&s.clips, s.next_id).unwrap();
        db.scrub(Scrub::Checkpoint).unwrap();
        for needle in [&b"wqzpfh"[..], b"wqz", b"qzp", b"zpf", b"pfh"] {
            assert!(!file_has(&path, "", needle), "edited: {needle:?}");
            assert!(!file_has(&path, "-wal", needle), "edited, log: {needle:?}");
        }
    }

    /// Clear history (a VACUUM scrub) leaves none of it either.
    #[test]
    fn a_cleared_history_leaves_nothing_in_the_index() {
        let (path, mut db, mut s) = many_saves("index-scrub-clear");
        s.add_text("an unmistakable zqxjvk phrase".into());
        db.sync(&s.clips, s.next_id).unwrap();
        s.clear(false);
        db.sync(&s.clips, s.next_id).unwrap();
        db.scrub(Scrub::Vacuum).unwrap();
        drop(db);
        for needle in SECRET_PIECES {
            assert!(!file_has(&path, "", needle), "{needle:?}");
            assert!(!file_has(&path, "-wal", needle), "{needle:?} in the log");
        }
    }

    /// The need to merge survives a restart between the delete and the scrub, and a scrub with
    /// nothing taken out of the index merges nothing.
    #[test]
    fn the_merge_is_remembered_and_only_made_when_needed() {
        let (path, mut db, mut s) = many_saves("index-scrub-flag");
        db.scrub(Scrub::Checkpoint).unwrap();
        assert!(!db.index_dirty, "nothing was taken out: nothing to merge");
        s.add_text("an unmistakable zqxjvk phrase".into());
        db.sync(&s.clips, s.next_id).unwrap();
        db.scrub(Scrub::Checkpoint).unwrap();
        let id = id_of(&s, "an unmistakable zqxjvk phrase") as u64;
        s.remove(id);
        db.sync(&s.clips, s.next_id).unwrap();
        assert!(db.index_dirty);
        drop(db);
        // A start that never got to scrub.
        let mut db = HistoryDb::open(&path).unwrap();
        db.load().unwrap();
        assert!(db.index_dirty, "remembered in the file");
        db.scrub(Scrub::Checkpoint).unwrap();
        assert!(!db.index_dirty);
        drop(db);
        for needle in SECRET_PIECES {
            assert!(!file_has(&path, "", needle), "{needle:?}");
        }
        let kept: i64 = Connection::open(&path)
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM meta WHERE key = 'index_dirty'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kept, 0);
    }
}
