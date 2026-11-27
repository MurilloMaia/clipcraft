//! The history on disk, in SQLite (`history.db`).
//!
//! Each saved item is one row, so a new copy writes one row instead of rewriting the whole
//! history, and a crash mid-write can't corrupt it (write-ahead log). The order of the list is
//! kept with a `rank` number that only changes for items that moved, so moving an item to the
//! top rewrites just that item. Temporary and hidden items are never written.

use crate::store::Clip;
use rusqlite::{Connection, params};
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

impl HistoryDb {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS clips (
                 id   INTEGER PRIMARY KEY,
                 rank INTEGER NOT NULL,
                 data TEXT NOT NULL,
                 text TEXT
             );
             CREATE INDEX IF NOT EXISTS clips_rank ON clips(rank);
             CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )?;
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
            let bad = |e: Box<dyn std::error::Error + Send + Sync>| {
                rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, e)
            };
            let c = serde_json::from_str::<Clip>(&data).map_err(|e| bad(e.into()))?;
            if c.id != id as u64 {
                // Written as one, keyed as another: saving would put it in a second row and
                // delete this one.
                return Err(bad(format!("row {id} holds item {}", c.id).into()));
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

    /// The scheme of the content hashes in the rows (`meta.hash_scheme`, see
    /// [`crate::store::HASH_SCHEME`]); 0 for a database written by 0.6.0 or earlier.
    pub fn hash_scheme(&self) -> u32 {
        self.conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'hash_scheme'",
                [],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    }

    /// Record that every row's hash is in `scheme`.
    pub fn set_hash_scheme(&mut self, scheme: u32) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES ('hash_scheme', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![scheme.to_string()],
        )?;
        Ok(())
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
}
