//! The AI tools activity log on disk (#314, docs/dev/mcp.md decision 9): `ai_activity.jsonl` in
//! the data folder, one entry per line (the form is `clipcraft_model::ai_tools::activity`).
//!
//! Why a file of its own and not a table in `history.db`: the log is not clipboard data. A table
//! would be a schema step (v9) that older builds refuse to open, would travel inside every
//! backup and export of the history, and would be cleared (or kept) with it; a file is opened
//! only by this module, is left out of backups and exports, can be deleted whole, and a build
//! that doesn't know it ignores it. It holds names, counts, ids and search text, never the content
//! of an item.
//!
//! A call is one appended line. Entries older than 7 days are dropped at start and about once an
//! hour (`Store::ai_housekeeping`), by writing the file again through a temporary file. A file
//! that is there but can't be read is never written over this session.

#![cfg_attr(
    feature = "app-store",
    allow(
        dead_code,
        reason = "the store edition serves no control channel and shows no AI tools (#475)"
    )
)]

use clipcraft_model::ai_tools::activity::{self, Entry};
use std::path::{Path, PathBuf};

/// The file in the data folder.
pub const FILE: &str = "ai_activity.jsonl";
/// The most entries kept in all: a program that calls in a loop can't grow the file without
/// bound inside the 7 days. The oldest go first.
pub const MAX_ENTRIES: usize = 20_000;
/// How often the 7-day cleanup runs while the app is open.
pub const PRUNE_EVERY_SECS: u64 = 3_600;

#[derive(Debug, Default)]
pub struct ActivityLog {
    /// The file (None: no data folder, or one that couldn't be read: memory only).
    path: Option<PathBuf>,
    entries: Vec<Entry>,
    last_prune: u64,
}

impl ActivityLog {
    /// The log in `dir` as it is at `now`: what is older than 7 days is already gone. A file
    /// that can't be read leaves an empty log that is not written.
    pub fn load(dir: Option<&Path>, now: u64) -> Self {
        let Some(dir) = dir else {
            return ActivityLog {
                last_prune: now,
                ..ActivityLog::default()
            };
        };
        let path = dir.join(FILE);
        let mut log = ActivityLog {
            path: Some(path.clone()),
            entries: Vec::new(),
            last_prune: now,
        };
        match std::fs::read(&path) {
            Ok(bytes) => log.entries = activity::parse(&bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                eprintln!("{FILE} couldn't be read ({e}); it won't be written this session");
                log.path = None;
            }
        }
        log.prune(now);
        log
    }

    /// The entries, oldest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Add an entry (one appended line).
    pub fn record(&mut self, entry: Entry) -> std::io::Result<()> {
        let line = entry.to_line() + "\n";
        self.entries.push(entry);
        if self.entries.len() > MAX_ENTRIES {
            let extra = self.entries.len() - MAX_ENTRIES + MAX_ENTRIES / 10;
            self.entries.drain(..extra.min(self.entries.len()));
            return self.rewrite();
        }
        let Some(path) = &self.path else {
            return Ok(());
        };
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.open(path)?;
        f.write_all(line.as_bytes())?;
        drop(f);
        crate::private::file(path)
    }

    /// Drop what is older than 7 days (the file is written again only if something went).
    /// True if anything went.
    pub fn prune(&mut self, now: u64) -> bool {
        self.last_prune = now;
        let before = self.entries.len();
        self.entries.retain(|e| e.is_recent(now));
        if self.entries.len() == before {
            return false;
        }
        if let Err(e) = self.rewrite() {
            eprintln!("{FILE} couldn't be cleaned up ({e})");
        }
        true
    }

    /// Is the hourly cleanup due?
    pub fn prune_due(&self, now: u64) -> bool {
        now.saturating_sub(self.last_prune) >= PRUNE_EVERY_SECS
    }

    /// Delete every entry and the file. If the file can't be deleted the entries stay, so what
    /// the window shows is what is on disk.
    pub fn clear(&mut self) -> std::io::Result<()> {
        if let Some(path) = &self.path {
            match std::fs::remove_file(path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        self.entries.clear();
        Ok(())
    }

    fn rewrite(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        crate::save::write_atomic(path, activity::to_file(&self.entries).as_bytes())
    }
}

#[cfg(test)]
mod tests;
