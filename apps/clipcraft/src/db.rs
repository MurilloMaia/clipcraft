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
/// row can be deleted by its id. The rowid is the item's id. A deleted row's entries are only
/// marked until the segments are merged: the next scrub merges them (`optimize`), and
/// `PRAGMA secure_delete` zeroes the pages that frees, so removed text doesn't stay readable
/// there ([`HistoryDb::scrub`], `index_dirty`).
///
/// FTS5's own `secure-delete` option is not set: on a `contentless_delete` table it never had
/// an effect, and SQLite 3.55 refuses it. Indexes that earlier versions made with it recorded
/// keep working as they are (`an_index_made_with_secure_delete_keeps_working`).
const CREATE_INDEX: &str = "CREATE VIRTUAL TABLE clips_fts USING fts5(
         folded, content = '', contentless_delete = 1,
         tokenize = 'trigram case_sensitive 1', detail = column);";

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
mod tests;
