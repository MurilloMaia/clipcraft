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
mod tests {
    use super::*;
    use clipcraft_model::ai_tools::activity::RETENTION_SECS;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "clipcraft-ai-activity-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn entry(time: u64) -> Entry {
        Entry::new(
            time,
            "history_search",
            "c1",
            "Claude",
            2,
            &[7, 9],
            Some("ssh key"),
        )
    }

    const NOW: u64 = 5_000_000;

    #[test]
    fn entries_are_kept_across_a_restart() {
        let d = temp_dir("restart");
        let mut log = ActivityLog::load(Some(&d), NOW);
        log.record(entry(NOW - 10)).unwrap();
        log.record(entry(NOW - 5)).unwrap();
        let again = ActivityLog::load(Some(&d), NOW);
        assert_eq!(again.entries().len(), 2);
        assert_eq!(again.entries()[0].search.as_deref(), Some("ssh key"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_week_old_entry_is_removed_from_memory_and_from_disk() {
        let d = temp_dir("week");
        let mut log = ActivityLog::load(Some(&d), NOW);
        log.record(entry(NOW - RETENTION_SECS - 1)).unwrap();
        log.record(entry(NOW - RETENTION_SECS + 60)).unwrap();
        log.record(entry(NOW)).unwrap();
        assert!(log.prune(NOW));
        let times: Vec<u64> = log.entries().iter().map(|e| e.time).collect();
        assert_eq!(times, vec![NOW - RETENTION_SECS + 60, NOW]);
        let on_disk = ActivityLog::load(Some(&d), NOW);
        assert_eq!(on_disk.entries().len(), 2);
        // Nothing to drop: nothing is written.
        assert!(!log.prune(NOW));
        // Time passes: the first of the two goes at the 7-day mark.
        assert!(log.prune(NOW + 61));
        assert_eq!(log.entries().len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn start_drops_old_entries_already() {
        let d = temp_dir("start");
        std::fs::write(
            d.join(FILE),
            activity::to_file(&[entry(NOW - RETENTION_SECS - 5), entry(NOW - 1)]),
        )
        .unwrap();
        let log = ActivityLog::load(Some(&d), NOW);
        assert_eq!(log.entries().len(), 1);
        assert_eq!(
            activity::parse(&std::fs::read(d.join(FILE)).unwrap()).len(),
            1
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn clear_deletes_every_entry_and_the_file() {
        let d = temp_dir("clear");
        let mut log = ActivityLog::load(Some(&d), NOW);
        log.record(entry(NOW)).unwrap();
        assert!(d.join(FILE).exists());
        log.clear().unwrap();
        assert!(log.entries().is_empty());
        assert!(!d.join(FILE).exists());
        // Nothing to delete is fine, and the log keeps working.
        log.clear().unwrap();
        log.record(entry(NOW)).unwrap();
        assert_eq!(ActivityLog::load(Some(&d), NOW).entries().len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn clearing_touches_nothing_else_in_the_folder() {
        let d = temp_dir("others");
        for f in ["history.db", "settings.json", "secrets.json"] {
            std::fs::write(d.join(f), f).unwrap();
        }
        let mut log = ActivityLog::load(Some(&d), NOW);
        log.record(entry(NOW - RETENTION_SECS - 1)).unwrap();
        log.record(entry(NOW)).unwrap();
        log.prune(NOW);
        log.clear().unwrap();
        for f in ["history.db", "settings.json", "secrets.json"] {
            assert_eq!(std::fs::read_to_string(d.join(f)).unwrap(), f);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_written_over() {
        let d = temp_dir("unreadable");
        // A folder where the file should be: reading it fails with something but NotFound.
        std::fs::create_dir(d.join(FILE)).unwrap();
        let mut log = ActivityLog::load(Some(&d), NOW);
        assert!(log.entries().is_empty());
        log.record(entry(NOW)).unwrap();
        assert!(d.join(FILE).is_dir());
        assert!(log.clear().is_ok() && d.join(FILE).is_dir());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_damaged_line_is_skipped() {
        let d = temp_dir("damaged");
        let good = entry(NOW - 3).to_line();
        std::fs::write(d.join(FILE), format!("garbage\n{good}\n{{\"time\":\n")).unwrap();
        let log = ActivityLog::load(Some(&d), NOW);
        assert_eq!(log.entries().len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_log_cannot_grow_without_bound() {
        let mut log = ActivityLog::default();
        for i in 0..(MAX_ENTRIES as u64 + 5) {
            log.record(entry(NOW + i)).unwrap();
        }
        assert!(log.entries().len() <= MAX_ENTRIES);
        // The newest is kept.
        assert_eq!(
            log.entries().last().map(|e| e.time),
            Some(NOW + MAX_ENTRIES as u64 + 4)
        );
    }

    #[test]
    fn the_cleanup_is_due_about_once_an_hour() {
        let log = ActivityLog::load(None, NOW);
        assert!(!log.prune_due(NOW + PRUNE_EVERY_SECS - 1));
        assert!(log.prune_due(NOW + PRUNE_EVERY_SECS));
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_for_its_owner_only() {
        let d = temp_dir("mode");
        let mut log = ActivityLog::load(Some(&d), NOW);
        log.record(entry(NOW)).unwrap();
        assert_eq!(crate::private::tests::mode(&d.join(FILE)) & 0o077, 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
