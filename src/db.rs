//! The history on disk, in SQLite (`history.db`).
//!
//! Each saved item is one row, so a new copy writes one row instead of rewriting the whole
//! history, and a crash mid-write can't corrupt it (write-ahead log). The order of the list is
//! kept with a `rank` number that only changes for items that moved, so moving an item to the
//! top rewrites just that item. Temporary and hidden items are never written.

use crate::store::Clip;
use rusqlite::{Connection, Transaction, params};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;

pub struct HistoryDb {
    conn: Connection,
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
pub const MIGRATIONS: &[Migration] = &[(1, create_tables), (2, rehash_rows)];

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

/// 2 (#127): every text and secret item's saved hash in the fixed scheme
/// ([`crate::store::HASH_SCHEME`]). A row that isn't an item fails the step (and so the open).
fn rehash_rows(tx: &Transaction) -> rusqlite::Result<()> {
    let rows: Vec<(i64, String)> = {
        let mut q = tx.prepare("SELECT id, data FROM clips")?;
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut up = tx.prepare("UPDATE clips SET data = ?2 WHERE id = ?1")?;
    for (id, data) in rows {
        let mut c = [serde_json::from_str::<Clip>(&data).map_err(|e| bad_row(e.into()))?];
        if crate::store::rehash_clips(&mut c) > 0 {
            let json = serde_json::to_string(&c[0]).map_err(|e| bad_row(e.into()))?;
            up.execute(params![id, json])?;
        }
    }
    Ok(())
}

fn bad_row(e: Box<dyn std::error::Error + Send + Sync>) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, e)
}

/// Why [`HistoryDb::open`] failed.
#[derive(Debug)]
pub enum OpenError {
    /// SQLite couldn't open, read or migrate it (nothing was changed).
    Sqlite(rusqlite::Error),
    /// Saved by a newer ClipCraft (schema `found`, this build knows up to `known`): it is
    /// neither migrated down nor written.
    Newer { found: u32, known: u32 },
}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sqlite(e)
    }
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sqlite(e) => e.fmt(f),
            Self::Newer { found, known } => write!(
                f,
                "history.db has schema version {found}; this build knows up to {known}"
            ),
        }
    }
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

/// Bring the database to the last of `migrations`: each missing step runs once, in order, in
/// its own transaction with the new `user_version`, so a failure rolls back that step and
/// leaves the file as it was. A database newer than `migrations` knows is left alone.
fn migrate(conn: &mut Connection, migrations: &[Migration]) -> Result<(), OpenError> {
    let known = migrations.last().map_or(0, |m| m.0);
    let found = current_version(conn)?;
    if found > known {
        return Err(OpenError::Newer { found, known });
    }
    let recorded: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let todo: Vec<&Migration> = migrations.iter().filter(|m| m.0 > found).collect();
    if todo.is_empty() && recorded != found {
        // A 0.6.x database already at the latest schema: record it.
        let tx = conn.transaction()?;
        tx.pragma_update(None, "user_version", found)?;
        tx.commit()?;
    }
    for (version, step) in todo {
        let tx = conn.transaction()?;
        step(&tx)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

impl HistoryDb {
    /// Open (or make) the database and bring its schema up to date ([`MIGRATIONS`]).
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        Self::open_with(path, MIGRATIONS)
    }

    fn open_with(path: &Path, migrations: &[Migration]) -> Result<Self, OpenError> {
        let mut conn = Connection::open(path)?;
        migrate(&mut conn, migrations)?;
        // Only after the schema is known to be good, so a refused or failed open changes
        // nothing. The journal mode is kept in the file, outside any transaction.
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        Ok(Self {
            conn,
            saved: HashMap::new(),
            ranks: HashMap::new(),
            next_rank: 1,
            saved_next_id: 0,
        })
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
        let mut stmt = self
            .conn
            .prepare("SELECT id, rank, data FROM clips ORDER BY rank DESC")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut clips = Vec::new();
        for row in rows {
            let (id, rank, data) = row?;
            let c = serde_json::from_str::<Clip>(&data).map_err(|e| bad_row(e.into()))?;
            if c.id != id as u64 {
                // Written as one, keyed as another: saving would put it in a second row and
                // delete this one.
                return Err(bad_row(format!("row {id} holds item {}", c.id).into()));
            }
            self.saved.insert(id as u64, row_hash(&data, rank));
            self.ranks.insert(id as u64, rank);
            self.next_rank = self.next_rank.max(rank + 1);
            clips.push(c);
        }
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
        Ok((clips, next_id))
    }

    /// The schema version recorded in the file (`PRAGMA user_version`).
    #[cfg(test)]
    pub fn schema_version(&self) -> rusqlite::Result<u32> {
        self.conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
    }

    /// Write what changed since the last call. Returns how many rows were written or removed.
    pub fn sync(&mut self, clips: &[Clip], next_id: u64) -> rusqlite::Result<usize> {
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
        let tx = self.conn.transaction()?;
        let mut changes = 0;
        {
            let mut upsert = tx.prepare_cached(
                "INSERT INTO clips (id, rank, data, text) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET rank = excluded.rank, data = excluded.data, text = excluded.text",
            )?;
            for c in &keep {
                let rank = self.ranks[&c.id];
                let data = serde_json::to_string(c).unwrap_or_default();
                let h = row_hash(&data, rank);
                if self.saved.get(&c.id) != Some(&h) {
                    upsert.execute(params![c.id as i64, rank, data, c.text()])?;
                    self.saved.insert(c.id, h);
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
                del.execute(params![id as i64])?;
                self.saved.remove(&id);
                self.ranks.remove(&id);
                changes += 1;
            }
            if next_id != self.saved_next_id {
                tx.execute(
                    "INSERT INTO meta (key, value) VALUES ('next_id', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![next_id.to_string()],
                )?;
                self.saved_next_id = next_id;
            }
        }
        tx.commit()?;
        Ok(changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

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
        let path = fresh_db(name);
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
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
}
