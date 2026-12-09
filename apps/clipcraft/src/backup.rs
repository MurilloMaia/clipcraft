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
    dir_for(store, &store.settings.backup_folder)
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
mod tests {
    use super::*;
    use crate::store::{Folder, Snippet};

    fn dir(name: &str) -> PathBuf {
        let d = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("backup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample() -> Store {
        let mut s = Store::empty(None);
        s.folders.push(Folder {
            id: 5,
            name: "Replies".into(),
            enabled: true,
            snippets: vec![Snippet {
                id: 6,
                title: "Thanks".into(),
                content: "Thank you!".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        s.next_id = 20;
        s.add_text("alpha".into());
        s.add_text("beta".into());
        s.clips[0].pinned = true;
        s.settings.max_history = 321;
        s.settings.hotkey_clear = "CmdOrCtrl+Alt+K".into();
        s
    }

    /// A backup as 0.8 wrote it (no title, no pin order, no last_backup in its settings).
    const OLD_BACKUP: &str = r#"{
      "app": "ClipCraft", "version": "0.8.2",
      "settings": {"max_history": 77, "title_length": 30},
      "snippets": [{"id": 1, "name": "Old", "enabled": true, "snippets": [
          {"id": 1, "title": "t", "content": "c"}]}],
      "history": [{"text": "from the past", "copied": "2026-11-24 20:37", "pinned": true},
                  {"text": "second", "copied": "2026-11-24 20:30", "pinned": false}],
      "secret_names": ["GitHub token"]
    }"#;

    #[test]
    fn a_backup_from_an_older_version_still_reads() {
        let b = parse_backup(OLD_BACKUP).unwrap();
        assert_eq!(b.app_version.as_deref(), Some("0.8.2"));
        assert_eq!(b.parsed.snippet_count(), 1);
        assert_eq!(b.parsed.history.len(), 2);
        assert!(b.parsed.history[0].pinned && b.parsed.history[0].copied.is_some());
        assert_eq!(b.secret_names, ["GitHub token"]);
        assert_eq!(b.settings.as_ref().unwrap()["max_history"], 77);
        // A title and a place from a newer one are read too, and unknown keys are fine.
        let newer = r#"{"app":"ClipCraft","history":[{"text":"x","copied":"","pinned":true,"title":"Name","pin_order":2,"future":1}],"future":{}}"#;
        let b = parse_backup(newer).unwrap();
        assert_eq!(b.parsed.history[0].title.as_deref(), Some("Name"));
        assert!(b.parsed.history[0].copied.is_none());
    }

    #[test]
    fn what_is_not_a_backup_is_refused() {
        for text in [
            "[]",
            r#"[{"id":1,"name":"F","snippets":[]}]"#,
            "<folders/>",
            "{}",
            r#"{"app":"Other","settings":{}}"#,
            "null",
            "",
            "{",
        ] {
            assert!(parse_backup(text).is_err(), "{text}");
        }
        // Empty but a backup: fine.
        assert!(parse_backup(r#"{"app":"ClipCraft","history":[],"snippets":[]}"#).is_ok());
    }

    #[test]
    fn a_backup_is_saved_read_back_and_never_overwritten() {
        let d = dir("save");
        let s = sample();
        let a = back_up(&s, &d, 1_700_000_000).unwrap();
        let b = back_up(&s, &d, 1_700_000_000).unwrap();
        assert_ne!(a, b, "the same minute never reuses a name");
        assert!(
            a.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("clipcraft-backup-20")
        );
        assert!(b.to_string_lossy().ends_with("-2.json"));
        let read = read_backup(&a).unwrap();
        assert_eq!(read.parsed.snippet_count(), 1);
        assert_eq!(read.parsed.history.len(), 2);
        assert!(
            std::fs::read_dir(&d)
                .unwrap()
                .flatten()
                .all(|e| !e.file_name().to_string_lossy().ends_with(".part")),
            "no half-written file is left"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&a).unwrap().permissions().mode() & 0o077,
                0
            );
        }
        // A folder that can't be made is an error, not a panic.
        let blocker = d.join("file");
        std::fs::write(&blocker, "x").unwrap();
        assert!(back_up(&s, &blocker.join("sub"), 1).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn restoring_saves_a_backup_first_and_only_adds() {
        let d = dir("restore");
        let mut s = sample();
        s.settings.backup_folder = d.to_string_lossy().into_owned();
        s.settings.last_backup = 123;
        let before_clips: Vec<String> = s
            .clips
            .iter()
            .filter_map(|c| c.text().map(str::to_string))
            .collect();
        let b = parse_backup(OLD_BACKUP).unwrap();
        let mut plan_store = Store::empty(None);
        plan_store.settings = s.settings.clone();
        plan_store.folders = s.folders.clone();
        plan_store.clips = s.clips.clone();
        let plan = plan_restore(&mut plan_store, &b);
        assert_eq!(plan.plan.snippets.snippets, 1);
        assert_eq!(plan.plan.history.add, 2);
        assert!(plan.settings_changed.iter().any(|n| n == "max history"));
        assert_eq!(plan.secrets_missing, ["GitHub token"]);

        let r = restore(&mut s, b, true, 1_700_000_000).unwrap();
        // The safety backup holds how things were, and reads.
        let safety = read_backup(&r.safety).unwrap();
        assert!(
            r.safety
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("clipcraft-before-restore-")
        );
        assert_eq!(
            safety
                .parsed
                .history
                .iter()
                .map(|h| h.text.clone())
                .collect::<Vec<_>>(),
            before_clips
        );
        assert_eq!(safety.settings.unwrap()["max_history"], 321);
        // Everything that was here is still here, and the file's things came in.
        let texts: Vec<_> = s.clips.iter().filter_map(|c| c.text()).collect();
        for t in ["alpha", "beta", "from the past", "second"] {
            assert!(texts.contains(&t), "{t}");
        }
        assert_eq!(s.folders.len(), 2);
        assert_eq!(r.snippets.snippets, 1);
        // Settings: the backup's, but this computer's own are kept, and the folder stays.
        assert_eq!(s.settings.max_history, 77);
        assert_eq!(s.settings.title_length, 30);
        assert_eq!(s.settings.backup_folder, d.to_string_lossy());
        assert_eq!(s.settings.last_backup, 123);
        assert_eq!(r.settings_changed, plan.settings_changed.len());
        let _ = std::fs::remove_dir_all(&d);
    }

    fn nested_source() -> Store {
        let mut a = Store::empty(None);
        let work = a.new_id();
        crate::folder_tree::add_folder(
            &mut a.folders,
            Folder {
                id: work,
                name: "Work".into(),
                enabled: true,
                ..Default::default()
            },
            None,
        );
        let replies = a.new_id();
        crate::folder_tree::add_folder(
            &mut a.folders,
            Folder {
                id: replies,
                name: "Replies".into(),
                enabled: true,
                ..Default::default()
            },
            Some(work),
        );
        a.add_text_snippet(Some(work), "Standup", "yesterday, today");
        a.add_text_snippet(Some(replies), "Thanks", "Thank you!");
        let loose = a.ensure_loose();
        a.add_text_snippet(Some(loose), "Link", "https://example.com");
        a
    }

    fn where_is(s: &Store, title: &str) -> Option<String> {
        s.folders
            .iter()
            .find(|f| f.snippets.iter().any(|sn| sn.title == title))
            .map(|f| crate::folder_tree::pick_label(&s.folders, f.id))
    }

    /// #229: a backup of a tree restores as a tree, into a fresh store and into one that already
    /// has a folder of the same name; a backup from before folders in folders restores flat; the
    /// preview counts are what the restore adds, and the preview changes nothing.
    #[test]
    fn a_nested_backup_restores_nested_and_the_preview_matches() {
        let d = dir("nested");
        let b = parse_backup(&importer::backup_json(&nested_source())).unwrap();
        // A fresh computer.
        let mut fresh = Store::empty(None);
        fresh.settings.backup_folder = d.to_string_lossy().into_owned();
        let plan = plan_restore(&mut fresh, &b);
        assert!(fresh.folders.is_empty(), "a preview changes nothing");
        let r = restore(&mut fresh, b, false, 1_700_000_000).unwrap();
        assert_eq!(
            (plan.plan.snippets.new_folders, plan.plan.snippets.snippets),
            (r.snippets.new_folders, r.snippets.snippets)
        );
        assert_eq!((r.snippets.new_folders, r.snippets.snippets), (2, 3));
        assert_eq!(where_is(&fresh, "Standup").as_deref(), Some("Work"));
        assert_eq!(
            where_is(&fresh, "Thanks").as_deref(),
            Some("Work › Replies")
        );
        assert_eq!(where_is(&fresh, "Link").as_deref(), Some("No folder"));
        // A computer with its own Work folder, a sub-folder of that name and loose snippets:
        // what is there stays, only what is missing is added, and the preview said so.
        let mut mine = Store::empty(None);
        mine.settings.backup_folder = d.to_string_lossy().into_owned();
        let work = mine.new_id();
        mine.folders.push(Folder {
            id: work,
            name: "Work".into(),
            enabled: true,
            ..Default::default()
        });
        mine.add_text_snippet(Some(work), "Standup", "yesterday, today");
        let loose = mine.ensure_loose();
        mine.add_text_snippet(Some(loose), "Mine", "mine");
        let before: Vec<(u64, usize)> = mine
            .folders
            .iter()
            .map(|f| (f.id, f.snippets.len()))
            .collect();
        let b = parse_backup(&importer::backup_json(&nested_source())).unwrap();
        let plan = plan_restore(&mut mine, &b);
        assert_eq!(
            mine.folders
                .iter()
                .map(|f| (f.id, f.snippets.len()))
                .collect::<Vec<_>>(),
            before
        );
        let r = restore(&mut mine, b, false, 1_700_000_001).unwrap();
        assert_eq!(
            (
                plan.plan.snippets.new_folders,
                plan.plan.snippets.snippets,
                plan.plan.snippets.skipped
            ),
            (
                r.snippets.new_folders,
                r.snippets.snippets,
                r.snippets.skipped
            )
        );
        assert_eq!(
            (
                r.snippets.new_folders,
                r.snippets.snippets,
                r.snippets.skipped
            ),
            (1, 2, 1)
        );
        assert_eq!(where_is(&mine, "Thanks").as_deref(), Some("Work › Replies"));
        assert_eq!(where_is(&mine, "Mine").as_deref(), Some("No folder"));
        assert_eq!(where_is(&mine, "Link").as_deref(), Some("No folder"));
        assert!(
            mine.folders.iter().filter(|f| f.name == "Work").count() == 1,
            "no second Work folder"
        );
        // An older, flat backup restores flat: no sub-folder and no "No folder" is made.
        let mut flat = Store::empty(None);
        flat.settings.backup_folder = d.to_string_lossy().into_owned();
        let b = parse_backup(OLD_BACKUP).unwrap();
        restore(&mut flat, b, false, 1_700_000_002).unwrap();
        assert!(!flat.folders.is_empty());
        assert!(flat.folders.iter().all(|f| f.parent.is_none() && !f.loose));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn restoring_without_the_settings_leaves_them_alone() {
        let d = dir("nosettings");
        let mut s = sample();
        s.settings.backup_folder = d.to_string_lossy().into_owned();
        let r = restore(&mut s, parse_backup(OLD_BACKUP).unwrap(), false, 1).unwrap();
        assert_eq!(s.settings.max_history, 321);
        assert_eq!(r.settings_changed, 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// If the backup of the current state can't be written, nothing changes.
    #[test]
    fn no_safety_backup_means_no_restore() {
        let d = dir("blocked");
        let blocker = d.join("file");
        std::fs::write(&blocker, "x").unwrap();
        let mut s = sample();
        s.settings.backup_folder = blocker.join("sub").to_string_lossy().into_owned();
        let clips = s.clips.len();
        assert!(restore(&mut s, parse_backup(OLD_BACKUP).unwrap(), true, 1).is_err());
        assert_eq!(
            (s.clips.len(), s.folders.len(), s.settings.max_history),
            (clips, 1, 321)
        );
        // No place at all (sample data only).
        let mut mem = sample();
        assert!(matches!(
            restore(&mut mem, parse_backup(OLD_BACKUP).unwrap(), true, 1),
            Err(BackupError::NoFolder)
        ));
        assert_eq!(mem.folders.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A backup with a lower history limit never trims what is saved.
    #[test]
    fn a_lower_history_limit_in_the_backup_does_not_trim() {
        let d = dir("limit");
        let mut s = Store::empty(None);
        s.settings.backup_folder = d.to_string_lossy().into_owned();
        for i in 0..10 {
            s.add_text(format!("item {i}"));
        }
        let b =
            parse_backup(r#"{"app":"ClipCraft","settings":{"max_history":3,"max_age_days":1}}"#)
                .unwrap();
        let p = plan_restore(&mut s, &b);
        assert!(p.kept_limit);
        restore(&mut s, b, true, 1).unwrap();
        assert!(
            s.settings.max_history >= 10,
            "the limit was kept, not lowered to 3"
        );
        s.trim();
        assert_eq!(s.clips.len(), 10);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A backup never pairs a tool or switches AI tools on (#314), and never takes away what
    /// this install has.
    #[test]
    fn a_restore_leaves_ai_tools_as_they_are_here() {
        let backup = parse_backup(
            r#"{"app":"ClipCraft","settings":{"max_history":99,"ai_tools":{"enabled":true,
            "clients":[{"id":"c1","name":"X","paired_at":1,"grants":{"history:read":"always"}}]}}}"#,
        )
        .unwrap();
        let raw = backup.settings.as_ref().unwrap();
        // Here: off, nobody paired (the key is not even in this install's file).
        let s = Store::empty(None);
        let (new, _) = restored_settings(&s.settings, raw, 0, |_| 0).unwrap();
        assert_eq!(new.max_history, 99, "the other settings do come over");
        assert!(new.ai_tools.is_default());
        // Here: on, with its own client.
        let mut s = Store::empty(None);
        s.settings.ai_tools.enabled = true;
        s.settings
            .ai_tools
            .add_client("Mine", &[], jiff::Timestamp::UNIX_EPOCH);
        let (new, _) = restored_settings(&s.settings, raw, 0, |_| 0).unwrap();
        assert_eq!(new.ai_tools, s.settings.ai_tools);
    }

    #[test]
    fn a_refused_shortcut_in_a_backup_is_not_set() {
        let mut s = Store::empty(None);
        let before = s.settings.hotkey_history.clone();
        let b =
            parse_backup(r#"{"app":"ClipCraft","settings":{"hotkey_history":"Space"}}"#).unwrap();
        let (new, _) =
            restored_settings(&s.settings, b.settings.as_ref().unwrap(), 0, |_| 0).unwrap();
        assert_eq!(new.hotkey_history, before);
        s.settings = new;
    }

    /// Pins keep their title and order through a backup and a restore, and restored pins go
    /// after the pins that are already there, which keep their order (#228).
    #[test]
    fn pin_titles_and_order_survive_a_backup_and_restore() {
        let d = dir("pins");
        let mut a = Store::empty(None);
        a.settings.backup_folder = d.to_string_lossy().into_owned();
        for t in ["one", "two", "three", "plain"] {
            a.add_text(t.into());
        }
        let id = |s: &Store, t: &str| s.clips.iter().find(|c| c.text() == Some(t)).unwrap().id;
        let (one, two, three) = (id(&a, "one"), id(&a, "two"), id(&a, "three"));
        for (i, t) in [one, two, three].into_iter().enumerate() {
            let c = a.clips.iter_mut().find(|c| c.id == t).unwrap();
            c.set_pinned(true);
            c.name = Some(format!("Title {i}"));
        }
        // Put them in a hand-made order: one, three, two (newest copies are shown first).
        a.move_pins(&[one], crate::reorder::MoveTo::Top).unwrap();
        let shown = |s: &Store| -> Vec<String> {
            s.pin_ids()
                .iter()
                .map(|i| {
                    s.clips
                        .iter()
                        .find(|c| c.id == *i)
                        .unwrap()
                        .text()
                        .unwrap()
                        .to_string()
                })
                .collect()
        };
        assert_eq!(shown(&a), ["one", "three", "two"]);
        let path = back_up(&a, &d, 1_700_000_000).unwrap();
        let b = read_backup(&path).unwrap();
        let pins: Vec<_> = b.parsed.history.iter().filter(|h| h.pinned).collect();
        assert_eq!(pins.len(), 3);
        assert!(pins.iter().all(|h| h.title.is_some() && h.pin_order > 0));

        // Into an empty store: the same pins, titles and order.
        let mut fresh = Store::empty(None);
        fresh.settings.backup_folder = d.to_string_lossy().into_owned();
        let b = read_backup(&path).unwrap();
        restore(&mut fresh, b, false, 1_700_000_001).unwrap();
        assert_eq!(shown(&fresh), ["one", "three", "two"]);
        let titled = |s: &Store, t: &str| {
            s.clips
                .iter()
                .find(|c| c.text() == Some(t))
                .unwrap()
                .pin_title()
                .map(str::to_string)
        };
        assert_eq!(titled(&fresh, "three").as_deref(), Some("Title 2"));
        assert_eq!(titled(&fresh, "one").as_deref(), Some("Title 0"));
        assert!(
            fresh
                .clips
                .iter()
                .any(|c| c.text() == Some("plain") && !c.pinned)
        );

        // Into a store that has a pin of its own: that one stays first.
        let mut mine = Store::empty(None);
        mine.settings.backup_folder = d.to_string_lossy().into_owned();
        mine.add_text("mine".into());
        mine.clips[0].set_pinned(true);
        restore(&mut mine, read_backup(&path).unwrap(), false, 1_700_000_002).unwrap();
        assert_eq!(shown(&mine), ["mine", "one", "three", "two"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dates_in_backups_read_back() {
        let t = crate::store::parse_local_time("2026-11-24 20:37").unwrap();
        assert_eq!(crate::store::local_time(t), "2026-11-24 20:37");
        assert!(crate::store::parse_local_time("2026-13-40 99:99").is_none());
        assert!(crate::store::parse_local_time("hello").is_none());
        assert!(crate::store::parse_local_time("").is_none());
    }
}

#[cfg(test)]
mod rich_backup_tests {
    use super::*;
    use crate::store::Store;
    use clipcraft_model::Rich;

    /// A backup carries the formatting as `html` and `rtf`, reads it back, and an older backup
    /// (and an older build reading a new one) is unaffected: the keys are optional.
    #[test]
    fn a_backup_keeps_and_restores_formatting() {
        let mut s = Store::empty(None);
        s.add_text_rich(
            "formatted words".into(),
            false,
            Rich::new(
                Some("<b>formatted</b> words".into()),
                Some("{\\rtf1 {\\b formatted} words}".into()),
            ),
        );
        s.add_text("plain words".into());
        let json = crate::importer::backup_json(&s);
        let b = parse_backup(&json).unwrap();
        let by_text = |t: &str| b.parsed.history.iter().find(|h| h.text == t).unwrap();
        let r = by_text("formatted words").rich.clone().unwrap();
        assert_eq!(r.html.as_deref(), Some("<b>formatted</b> words"));
        assert!(r.rtf.is_some());
        assert!(by_text("plain words").rich.is_none());
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let plain = v["history"]
            .as_array()
            .unwrap()
            .iter()
            .find(|h| h["text"] == "plain words")
            .unwrap();
        assert!(
            plain.get("html").is_none(),
            "a plain item writes nothing new"
        );

        // Restored into another history: the formatting is on the item.
        let mut t = Store::empty(None);
        let mut room = t.import_room();
        for item in &b.parsed.history {
            t.import_text(item, &mut room, true);
        }
        let got = t
            .clips
            .iter()
            .find(|c| c.text() == Some("formatted words"))
            .unwrap();
        assert!(got.is_formatted());
    }

    /// What a backup says is checked like a copy: a form over the size cap is dropped (the text
    /// is still imported), a hidden item has no formatting however the file says, and a backup
    /// from before has none.
    #[test]
    fn a_backup_is_checked_like_a_copy() {
        let big = "x".repeat(clipcraft_model::rich::MAX_FORM_BYTES + 1);
        let text = format!(
            r#"{{"app":"ClipCraft","history":[
                {{"text":"big one","copied":"","pinned":false,"html":"{big}"}},
                {{"text":"4111 1111 1111 1111","copied":"","pinned":false,"html":"<b>4111</b>"}},
                {{"text":"old one","copied":"","pinned":false}},
                {{"text":"typed","copied":"","pinned":false,"html":5,"rtf":"not rtf"}}]}}"#
        );
        let b = parse_backup(&text).unwrap();
        assert_eq!(b.parsed.history.len(), 4);
        assert!(
            b.parsed
                .history
                .iter()
                .all(|h| h.rich.as_ref().is_none_or(|r| {
                    r.html
                        .as_deref()
                        .is_none_or(|h| h.len() <= clipcraft_model::rich::MAX_FORM_BYTES)
                }))
        );
        assert!(
            b.parsed.history[0].rich.is_none(),
            "over the cap: the text alone"
        );
        let mut s = Store::empty(None);
        let mut room = s.import_room();
        for item in &b.parsed.history {
            s.import_text(item, &mut room, true);
        }
        let card = s
            .clips
            .iter()
            .find(|c| c.text() == Some("4111 1111 1111 1111"));
        assert!(card.is_some_and(|c| c.sensitive.is_some() && c.rich.is_none()));
        assert!(s.clips.iter().any(|c| c.text() == Some("big one")));
        assert!(s.clips.iter().filter(|c| c.rich.is_some()).count() == 0);
    }

    /// #366: the keymap travels with a backup, per system: a backup made on another system
    /// brings that system's map along without touching this system's keys, and a restore on the
    /// same system brings the keys back.
    #[test]
    fn a_backup_carries_the_keymap_per_system() {
        let os = crate::keymap::os();
        let other = if os == clipcraft_keymap::Os::Mac {
            clipcraft_keymap::Os::Windows
        } else {
            clipcraft_keymap::Os::Mac
        };
        let mut s = Store::empty(None);
        let mut km = crate::keymap::build(&s.settings);
        let key = clipcraft_keymap::Chord::parse("Ctrl+Alt+J", os).unwrap();
        let change = km.set("window.pause", vec![key]);
        crate::settings_ui::keymap_page::write_back(&mut s.settings, &km, &change);
        let b = parse_backup(&crate::importer::backup_json(&s)).unwrap();
        let raw = b.settings.as_ref().unwrap();
        assert!(raw["keymap"][os.storage_name()]["window.pause"].is_array());
        // Restored on a fresh install of the same system: the key comes with it.
        let (new, _) = restored_settings(&Settings::default(), raw, 0, |_| 0).unwrap();
        assert_eq!(crate::keymap::build(&new).chords("window.pause"), [key]);
        // A backup from another system: this system's keys are what they were, the other
        // system's map is kept for the day it is restored there.
        let mut foreign = serde_json::to_value(&s.settings).unwrap();
        foreign["keymap"] = serde_json::json!({
            other.storage_name(): { "window.pause": ["Ctrl+Alt+K"] }
        });
        let (new, _) = restored_settings(&Settings::default(), &foreign, 0, |_| 0).unwrap();
        assert_eq!(
            crate::keymap::build(&new).chords("window.pause"),
            crate::keymap::build(&Settings::default()).chords("window.pause"),
            "the other system's keys do not apply here"
        );
        assert!(
            serde_json::to_string(&new.keymap)
                .unwrap()
                .contains(other.storage_name()),
            "and are kept"
        );
        // Restored over a computer whose own keys were changed: they stay, and the backup's map
        // for the other system is added beside them.
        let (new, _) = restored_settings(&s.settings, &foreign, 0, |_| 0).unwrap();
        assert_eq!(crate::keymap::build(&new).chords("window.pause"), [key]);
        assert!(
            serde_json::to_string(&new.keymap)
                .unwrap()
                .contains(other.storage_name())
        );
    }

    /// #367: a "Don't save" rule removed in Settings after the file was read is not written to a
    /// backup's old `ignore_patterns` key (an older build restoring it would block it again, and
    /// this build would bring the rule back), and a stale key in memory brings nothing back on a
    /// restore either.
    #[test]
    fn a_backup_writes_the_old_key_from_the_dont_save_rules_as_they_are_now() {
        let mut s = Store::empty(None);
        s.settings =
            Settings::from_file(br#"{"ignore_patterns":["(?i)drop me","^keep$"]}"#).expect("reads");
        // Settings removes the first rule; the in-memory key is only synced on write.
        s.settings.sensitive_rules.0.remove(0);
        let added = s.settings.sensitive_rules.add_dont_save("^new$");
        assert!(added);
        let b = parse_backup(&crate::importer::backup_json(&s)).unwrap();
        let raw = b.settings.as_ref().unwrap();
        assert_eq!(
            raw["ignore_patterns"],
            serde_json::json!(["^keep$", "^new$"]),
            "what an older build restoring it would block"
        );
        let (new, _) = restored_settings(&s.settings, raw, 0, |_| 0).unwrap();
        assert_eq!(new.sensitive_rules, s.settings.sensitive_rules);
        // A backup with no settings key for the patterns: the stale copy in memory adds nothing.
        let (new, _) = restored_settings(
            &s.settings,
            &serde_json::json!({"max_history": 9}),
            0,
            |_| 0,
        )
        .unwrap();
        assert_eq!(new.sensitive_rules, s.settings.sensitive_rules);
        assert!(settings_changes(&s.settings, &new) == ["max history"]);
    }
}
