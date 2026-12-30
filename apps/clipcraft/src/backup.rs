//! Backing up and restoring (#217).
//!
//! A backup is the JSON `importer::backup_json` has always written: settings, snippets (with
//! their pictures), the saved history text and the names of secrets (never their values, which
//! stay in the system vault). Backups from every older version read the same way.
//!
//! Safety, in order:
//! * A backup is written under a name that is never reused, to a `.part` file, read back and
//!   compared, and only then given its name. A backup that can't be read back is removed and
//!   reported, not kept.
//! * Restoring only ever adds (snippets, history) and, if asked, replaces the settings. Before
//!   it changes anything it saves a backup of the current state (`clipcraft-before-restore-…`),
//!   and if that can't be written it stops with nothing changed. ClipCraft never deletes backups.
//! * The shortcuts that come with snippets stay off until the person says yes, as for any import.

use crate::importer::{self, ImportError, Imported};
use crate::sources::Parsed;
use crate::store::{Settings, Store};
use crate::transfer::{self, HistoryPlan};
use serde_json::Value;
use std::path::{Path, PathBuf};

// Reading a backup is in `clipcraft-import`; writing one and restoring it need the store.
pub use clipcraft_import::backup::{Backup, parse_backup};

// ------------------------------------------------------------------ writing

/// Why a backup couldn't be made.
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error(transparent)]
    Write(#[from] std::io::Error),
    /// What was written didn't read back the same: it was removed.
    #[error(
        "{}",
        crate::i18n::t("The backup was written but couldn't be read back, so it was removed.")
    )]
    Unreadable,
    /// There is nowhere to put it (ClipCraft is running on sample data only).
    #[error("{}", crate::i18n::t("There is no folder to save the backup in."))]
    NoFolder,
}

/// The folder backups go to: the one chosen in Settings, else `backups` in the data folder
/// (None while running on sample data).
pub fn backup_dir(store: &Store) -> Option<PathBuf> {
    let st = &store.settings;
    // A folder this edition can't open (picked in the other edition, #512): the default, and
    // Settings → Data says so.
    if crate::chosen_folders::reachable(&st.backup_folder, &st.backup_folder_bookmark) {
        dir_for(store, &st.backup_folder)
    } else {
        dir_for(store, "")
    }
}

/// [`backup_dir`] for a `backup_folder` setting (empty: the default).
pub fn dir_for(store: &Store, chosen: &str) -> Option<PathBuf> {
    let chosen = chosen.trim();
    if !chosen.is_empty() {
        return Some(PathBuf::from(chosen));
    }
    store.data_dir.as_ref().map(|d| d.join("backups"))
}

/// Save a backup of how things are now, before something changes them
/// (`clipcraft-before-…-<date>.json`, in the backup folder). If it can't be written, the caller
/// must not go on.
pub fn safety_backup(store: &Store, what: &str, now: u64) -> Result<PathBuf, BackupError> {
    let dir = backup_dir(store).ok_or(BackupError::NoFolder)?;
    save_backup_text(
        &importer::backup_json(store),
        &dir,
        &format!("clipcraft-before-{what}"),
        now,
    )
}

/// "clipcraft-backup-2026-12-06-2037" from local time: sorts by date, the same in every language.
fn stamp(prefix: &str, secs: u64) -> String {
    let t = crate::store::local_time(secs).replace([' ', ':'], "-");
    format!("{prefix}-{t}")
}

/// Save `text` (a backup's JSON) as `<prefix>-<date>.json` in `dir`, never over an existing
/// file. Written to `.part`, read back and compared, then renamed. Returns the final path.
pub fn save_backup_text(
    text: &str,
    dir: &Path,
    prefix: &str,
    now: u64,
) -> Result<PathBuf, BackupError> {
    // What is about to be written must itself be a backup that reads.
    parse_backup(text).map_err(|_| BackupError::Unreadable)?;
    std::fs::create_dir_all(dir)?;
    let base = stamp(prefix, now);
    let mut n = 1;
    let (part, last) = loop {
        let name = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        let last = dir.join(format!("{name}.json"));
        let part = dir.join(format!("{name}.json.part"));
        if !last.exists() && !part.exists() {
            break (part, last);
        }
        n += 1;
    };
    let written = crate::private::write(&part, text).and_then(|()| std::fs::read(&part));
    match written {
        Ok(back) if back == text.as_bytes() => {
            if let Err(e) = std::fs::rename(&part, &last) {
                let _ = std::fs::remove_file(&part);
                return Err(e.into());
            }
            Ok(last)
        }
        Ok(_) => {
            let _ = std::fs::remove_file(&part);
            Err(BackupError::Unreadable)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e.into())
        }
    }
}

/// Back up `store` to `dir` (see [`save_backup_text`]).
#[cfg(test)]
pub fn back_up(store: &Store, dir: &Path, now: u64) -> Result<PathBuf, BackupError> {
    save_backup_text(&importer::backup_json(store), dir, "clipcraft-backup", now)
}

/// Read the backup at `path` (at most `MAX_IMPORT_BYTES`).
pub fn read_backup(path: &Path) -> Result<Backup, ImportError> {
    parse_backup(&importer::read_capped(path, importer::MAX_IMPORT_BYTES)?)
}

// ------------------------------------------------------------------ restoring

/// Settings that belong to this computer or this install, never carried over by a restore.
const KEEP_HERE: &[&str] = &[
    "backup_folder",
    "backup_folder_bookmark",
    "screenshot_folder",
    "screenshot_folder_bookmark",
    "last_backup",
    // Whether this computer makes automatic backups, how, and when the last one was made (#328):
    // a backup never switches them on or off (the default is not written, so the key may be
    // missing here).
    "auto_backup",
    "tours",
    "launch_at_login",
    "popup_last_pos",
    "settings_rev",
    // Who may use AI tools is decided on this computer (#314): a backup never switches them on
    // or pairs a tool. (A file with no such key leaves this install's as it is, and the default
    // is not written at all, so the key may be missing here.)
    "ai_tools",
];

/// The settings a restore would use: the backup's, read as a settings file is read, with this
/// computer's own kept (`KEEP_HERE`), a shortcut the rules refuse kept as it is here, and the
/// history limits never set below what is already saved (so nothing is trimmed or aged out by
/// the restore itself). `kept_limit` says whether the history limits were kept.
pub fn restored_settings(
    current: &Settings,
    backup: &Value,
    unpinned: usize,
    oldest_days: impl Fn(u32) -> usize,
) -> Option<(Settings, bool)> {
    // The backup's settings laid over this computer's: a setting an older backup doesn't have
    // (it was added later) stays as it is here instead of going back to its default.
    // With the old `ignore_patterns` key made from the "Don't save" rules as they are now
    // (#367), so a stale copy of it can't bring back a rule removed since the file was read.
    let mut current = current.clone();
    current.sync_ignore_patterns();
    let now = serde_json::to_value(&current).ok()?;
    let mut merged = now.clone();
    if let (Some(m), Some(b)) = (merged.as_object_mut(), backup.as_object()) {
        for (k, v) in b {
            // The keymap is per system (#366): each system's map in the backup replaces this
            // computer's map for that system, and a system the backup has none for keeps its
            // own, so a backup from a Windows PC leaves this Mac's keys as they are.
            if k == "keymap"
                && let (Some(here), Some(theirs)) =
                    (now.get("keymap").and_then(Value::as_object), v.as_object())
            {
                let mut both = here.clone();
                for (system, map) in theirs {
                    both.insert(system.clone(), map.clone());
                }
                m.insert(k.clone(), Value::Object(both));
                continue;
            }
            m.insert(k.clone(), v.clone());
        }
    }
    let mut new = Settings::from_file(&serde_json::to_vec(&merged).ok()?)?;
    let mut incoming = serde_json::to_value(&new).ok()?;
    if let (Some(n), Some(c)) = (incoming.as_object_mut(), now.as_object()) {
        for k in KEEP_HERE {
            match c.get(*k) {
                Some(v) => {
                    n.insert((*k).into(), v.clone());
                }
                // Not written while it is the default (`ai_tools`): the backup's is dropped.
                None => {
                    n.remove(*k);
                }
            }
        }
        for (k, v) in c {
            let is_key = k.starts_with("hotkey_");
            let refused = n
                .get(k)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty() && crate::hotkeys::check_shortcut(s).is_err());
            if is_key && refused {
                n.insert(k.clone(), v.clone());
            }
        }
    }
    new = serde_json::from_value(incoming).ok()?;
    let mut kept_limit = false;
    if new.max_history < unpinned {
        new.max_history = current.max_history.max(unpinned);
        kept_limit = true;
    }
    if new.max_age_days != 0 && oldest_days(new.max_age_days) > 0 {
        new.max_age_days = current.max_age_days;
        kept_limit = true;
    }
    Some((new, kept_limit))
}

/// The names of the settings the backup would change, as a person can read them ("max history").
pub fn settings_changes(current: &Settings, restored: &Settings) -> Vec<String> {
    // The old `ignore_patterns` key as it would be written on both sides (#367).
    let synced = |s: &Settings| {
        let mut s = s.clone();
        s.sync_ignore_patterns();
        serde_json::to_value(&s)
    };
    let (Ok(Value::Object(a)), Ok(Value::Object(b))) = (synced(current), synced(restored)) else {
        return Vec::new();
    };
    b.iter()
        .filter(|(k, v)| a.get(*k) != Some(*v))
        .map(|(k, _)| k.replace('_', " "))
        .collect()
}

/// What restoring a backup would do. Changes nothing.
#[derive(Clone, Debug, Default)]
pub struct RestorePlan {
    pub plan: transfer::Plan,
    /// Names of the settings that would change (empty: none, or the backup has none).
    pub settings_changed: Vec<String>,
    pub has_settings: bool,
    /// The history limits were kept so nothing is removed.
    pub kept_limit: bool,
    /// Secrets the backup lists that this computer doesn't have: their values can't come back.
    pub secrets_missing: Vec<String>,
}

pub fn plan_restore(store: &mut Store, b: &Backup) -> RestorePlan {
    let plan = transfer::preview(store, &b.parsed);
    let (changed, kept) = match &b.settings {
        Some(raw) => {
            let unpinned = store.clips.iter().filter(|c| !c.pinned).count() + plan.history.add;
            let now = crate::store::now_secs();
            restored_settings(&store.settings, raw, unpinned, |d| store.age_count(d, now))
                .map(|(s, kept)| (settings_changes(&store.settings, &s), kept))
                .unwrap_or_default()
        }
        None => Default::default(),
    };
    let secrets_missing = b
        .secret_names
        .iter()
        .filter(|n| !store.secrets.iter().any(|s| &s.name == *n))
        .cloned()
        .collect();
    RestorePlan {
        plan,
        settings_changed: changed,
        has_settings: b.settings.is_some(),
        kept_limit: kept,
        secrets_missing,
    }
}

/// What a restore did.
#[derive(Debug)]
pub struct Restored {
    pub snippets: Imported,
    pub history: HistoryPlan,
    pub settings_changed: usize,
    /// The backup of how things were just before.
    pub safety: PathBuf,
}

/// Restore `b` into `store`. First a backup of the current state is saved in the backup folder;
/// if that fails nothing is changed. Then the snippets and history are added, and with
/// `with_settings` the settings are replaced (see [`restored_settings`]).
pub fn restore(
    store: &mut Store,
    b: Backup,
    with_settings: bool,
    now: u64,
) -> Result<Restored, BackupError> {
    let safety = safety_backup(store, "restore", now)?;
    let Backup {
        parsed, settings, ..
    } = b;
    let done = transfer::apply(store, parsed);
    let mut changed = 0;
    if with_settings && let Some(raw) = settings {
        let unpinned = store.clips.iter().filter(|c| !c.pinned).count();
        let t = crate::store::now_secs();
        if let Some((new, _)) =
            restored_settings(&store.settings, &raw, unpinned, |d| store.age_count(d, t))
        {
            changed = settings_changes(&store.settings, &new).len();
            store.settings = new;
        }
    }
    store.touch();
    Ok(Restored {
        snippets: done.snippets,
        history: done.history,
        settings_changed: changed,
        safety,
    })
}

/// Add what another tool's file brought (see [`transfer::apply`]), after a backup of how things
/// are now. Nothing is replaced or removed.
pub fn import(
    store: &mut Store,
    parsed: Parsed,
    now: u64,
) -> Result<(transfer::Done, PathBuf), BackupError> {
    let safety = safety_backup(store, "import", now)?;
    Ok((transfer::apply(store, parsed), safety))
}

#[cfg(test)]
mod tests;
