mod rich_backup;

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
    let b = parse_backup(r#"{"app":"ClipCraft","settings":{"max_history":3,"max_age_days":1}}"#)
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
    let b = parse_backup(r#"{"app":"ClipCraft","settings":{"hotkey_history":"Space"}}"#).unwrap();
    let (new, _) = restored_settings(&s.settings, b.settings.as_ref().unwrap(), 0, |_| 0).unwrap();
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
