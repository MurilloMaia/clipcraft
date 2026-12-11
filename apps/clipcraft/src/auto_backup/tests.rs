use super::*;
use clipcraft_model::auto_backup::{AutoBackup, BackupEvery, MAX_KEEP};

/// This install's mark in the tests.
const ID: &str = "0a1b2c3d";

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("autobackup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn put(d: &Path, name: &str) {
    std::fs::write(d.join(name), "{}").unwrap();
}

fn names(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn only_automatic_backup_names_count() {
    for ok in [
        "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json",
        "clipcraft-auto-0a1b2c3d-2026-12-08-10-30-2.json",
    ] {
        assert!(auto_stem(ok, ID).is_some(), "{ok}");
    }
    for no in [
        "clipcraft-backup-2026-12-08-10-30.json",
        "clipcraft-before-restore-2026-12-08-10-30.json",
        "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json.part",
        "clipcraft-auto-.json",
        "clipcraft-auto-0a1b2c3d-.json",
        // Another computer's, in a shared backup folder, and names from before marks.
        "clipcraft-auto-ffff0000-2026-12-08-10-30.json",
        "clipcraft-auto-2026-12-08-10-30.json",
        // Case-insensitive file systems: a name in other letters is not one we wrote.
        "CLIPCRAFT-AUTO-0a1b2c3d-2026-12-08-10-30.json",
        "clipcraft-auto-0A1B2C3D-2026-12-08-10-30.json",
        "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.JSON",
        "clipcraft-auto-0a1b2c3d-2026-12-08 10-30.json",
        "clipcraft-auto-0a1b2c3d-2026-12-08-10-30 (copy).json",
        "clipcraft-auto-mine.json",
        "clipcraft-autox-2026.json",
        "my-clipcraft-auto-0a1b2c3d-2026-12-08.json",
        "notes.txt",
    ] {
        assert!(auto_stem(no, ID).is_none(), "{no}");
    }
}

#[test]
fn rotation_removes_only_the_oldest_automatic_backups() {
    let d = dir("rotate");
    for day in 1..=7 {
        put(
            &d,
            &format!("clipcraft-auto-0a1b2c3d-2026-12-0{day}-09-00.json"),
        );
    }
    // Not ours: never removed, whatever the count.
    for other in [
        "clipcraft-backup-2026-11-01-09-00.json",
        "clipcraft-before-restore-2026-11-02-09-00.json",
        "notes.txt",
        "clipcraft-auto-0a1b2c3d-2026-12-01-09-00.json.part",
        "clipcraft-auto-mine.json",
    ] {
        put(&d, other);
    }
    std::fs::create_dir(d.join("clipcraft-auto-0a1b2c3d-2026-10-01-09-00.json")).unwrap();
    assert_eq!(rotate(&d, ID, 3, None).unwrap(), 4);
    let left = names(&d);
    for gone in 1..=4 {
        assert!(!left.contains(&format!(
            "clipcraft-auto-0a1b2c3d-2026-12-0{gone}-09-00.json"
        )));
    }
    for kept in 5..=7 {
        assert!(left.contains(&format!(
            "clipcraft-auto-0a1b2c3d-2026-12-0{kept}-09-00.json"
        )));
    }
    assert_eq!(left.len(), 3 + 5 + 1, "{left:?}");
    // Nothing to remove at or under the limit; and a limit of 0 still keeps one.
    assert_eq!(rotate(&d, ID, 3, None).unwrap(), 0);
    assert_eq!(rotate(&d, ID, 0, None).unwrap(), 2);
    assert!(names(&d).contains(&"clipcraft-auto-0a1b2c3d-2026-12-07-09-00.json".to_string()));
    let _ = std::fs::remove_dir_all(&d);
}

/// A `.part` file a backup left behind (ClipCraft quit while writing it) is removed by the
/// next rotation once it is an hour old, if it is this install's; one being written now,
/// another install's and any other file are left alone (adversarial review of 0.14.0).
#[test]
fn rotation_removes_this_installs_stale_part_files_only() {
    let d = dir("stale-part");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 3600);
    let stale = "clipcraft-auto-0a1b2c3d-2026-12-01-09-00.json.part";
    let fresh = "clipcraft-auto-0a1b2c3d-2026-12-02-09-00.json.part";
    let others = [
        "clipcraft-auto-ffff0000-2026-12-01-09-00.json.part",
        "clipcraft-backup-2026-12-01-09-00.json.part",
        "notes.json.part",
    ];
    for name in [stale, fresh].iter().chain(others.iter()) {
        put(&d, name);
    }
    for name in [stale].iter().chain(others.iter()) {
        std::fs::File::options()
            .write(true)
            .open(d.join(name))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    put(&d, "clipcraft-auto-0a1b2c3d-2026-12-03-09-00.json");
    assert_eq!(rotate(&d, ID, 3, None).unwrap(), 0, "no backup to remove");
    let left = names(&d);
    assert!(!left.contains(&stale.to_string()), "{left:?}");
    assert!(left.contains(&fresh.to_string()), "{left:?}");
    for o in others {
        assert!(left.contains(&o.to_string()), "{o}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_second_backup_in_the_same_minute_sorts_after_the_first() {
    let d = dir("same-minute");
    put(&d, "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json");
    put(&d, "clipcraft-auto-0a1b2c3d-2026-12-08-10-30-2.json");
    put(&d, "clipcraft-auto-0a1b2c3d-2026-12-08-10-29.json");
    rotate(&d, ID, 2, None).unwrap();
    assert_eq!(
        names(&d),
        [
            "clipcraft-auto-0a1b2c3d-2026-12-08-10-30-2.json",
            "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json"
        ]
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_backup_just_written_is_never_removed() {
    let d = dir("protect");
    put(&d, "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json");
    // A clock that was set back: the new one sorts first.
    put(&d, "clipcraft-auto-0a1b2c3d-2025-01-01-00-00.json");
    let new = d.join("clipcraft-auto-0a1b2c3d-2025-01-01-00-00.json");
    rotate(&d, ID, 1, Some(&new)).unwrap();
    assert_eq!(names(&d), ["clipcraft-auto-0a1b2c3d-2025-01-01-00-00.json"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[test]
fn a_link_with_an_automatic_name_is_left_alone() {
    let d = dir("link");
    let outside = d.join("precious.txt");
    std::fs::write(&outside, "keep me").unwrap();
    let auto = d.join("auto");
    std::fs::create_dir(&auto).unwrap();
    std::os::unix::fs::symlink(
        &outside,
        auto.join("clipcraft-auto-0a1b2c3d-2020-01-01-00-00.json"),
    )
    .unwrap();
    put(&auto, "clipcraft-auto-0a1b2c3d-2026-12-08-10-30.json");
    rotate(&auto, ID, 1, None).unwrap();
    assert!(outside.exists());
    assert!(
        auto.join("clipcraft-auto-0a1b2c3d-2020-01-01-00-00.json")
            .exists()
    );
    let _ = std::fs::remove_dir_all(&d);
}

fn store_in(d: &Path) -> Store {
    let mut s = Store::empty(None);
    s.settings.backup_folder = d.to_string_lossy().into_owned();
    s.add_text("alpha".into());
    s.add_text("beta".into());
    s.settings.auto_backup = AutoBackup {
        enabled: true,
        every: BackupEvery::Daily,
        keep: 2,
        ..Default::default()
    };
    s
}

/// Make the backups due at `times` with `s`, as the watcher would.
fn run_at(s: &mut Store, times: impl IntoIterator<Item = u64>) {
    for now in times {
        let job = take_job(s, now).expect("due");
        let r = job.run(now);
        finish(s, now, r);
        assert!(s.auto_run.error.is_none(), "{:?}", s.auto_run.error);
    }
}

fn own(d: &Path, id: &str) -> Vec<String> {
    names(d)
        .into_iter()
        .filter(|n| auto_stem(n, id).is_some())
        .collect()
}

#[test]
fn the_install_mark_is_made_once_and_kept() {
    let d = dir("mark");
    let mut s = store_in(&d);
    assert!(s.settings.auto_backup.id.is_empty());
    run_at(&mut s, [1_000_000]);
    let id = s.settings.auto_backup.id.clone();
    assert!(valid_id(&id), "{id}");
    run_at(&mut s, [1_000_000 + 86_400]);
    assert_eq!(s.settings.auto_backup.id, id);
    assert_eq!(own(&d.join("auto"), &id).len(), 2);
    let _ = std::fs::remove_dir_all(&d);
}

/// #368: a data folder copied by hand to another place or computer carries the mark, and the
/// two installs would remove each other's backups: the mark is made again there, and the
/// copy's old backups are left alone. A mark from before the place was kept is adopted.
#[test]
fn a_copied_data_folder_gets_a_mark_of_its_own() {
    let d = dir("copied");
    let data = dir("copied-data");
    let mut s = store_in(&d);
    s.data_dir = Some(data.clone());
    s.settings.auto_backup.id = ID.into();
    // From 0.14.0 or earlier there is no place: the mark stays, and the place is noted.
    take_job_on(&mut s, 1_000_000, &|| "mac-one")
        .expect("due")
        .run(1_000_000)
        .ok();
    s.auto_run.running = false;
    assert_eq!(s.settings.auto_backup.id, ID);
    assert!(!s.settings.auto_backup.home.is_empty());
    // The same place and computer: the same mark.
    s.settings.auto_backup.last = 0;
    take_job_on(&mut s, 1_000_100, &|| "mac-one");
    s.auto_run.running = false;
    assert_eq!(s.settings.auto_backup.id, ID);
    // Another computer (the folder was copied there): a new mark.
    s.settings.auto_backup.last = 0;
    take_job_on(&mut s, 1_000_200, &|| "mac-two");
    s.auto_run.running = false;
    assert_ne!(s.settings.auto_backup.id, ID);
    assert!(valid_id(&s.settings.auto_backup.id));
    // Another place on the same computer too.
    let before = s.settings.auto_backup.id.clone();
    s.data_dir = Some(data.join("moved"));
    s.settings.auto_backup.last = 0;
    take_job_on(&mut s, 1_000_300, &|| "mac-two");
    assert_ne!(s.settings.auto_backup.id, before);
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&data);
}

/// #368: the hardware UUID is read from what `ioreg` prints; and when the computer can't be
/// told, the mark is neither made again nor its place changed.
#[test]
fn the_computer_is_told_by_its_uuid_and_an_unknown_one_changes_nothing() {
    let out = "+-o J314sAP  <class IOPlatformExpertDevice>\n    {\n      \"IOPlatformSerialNumber\" = \"X\"\n      \"IOPlatformUUID\" = \"1234-ABCD\"\n    }\n";
    assert_eq!(platform_uuid(out).as_deref(), Some("1234-ABCD"));
    assert_eq!(platform_uuid("nothing here"), None);

    let d = dir("unknown-machine");
    let data = dir("unknown-machine-data");
    let mut s = store_in(&d);
    s.data_dir = Some(data.clone());
    s.settings.auto_backup.id = ID.into();
    s.settings.auto_backup.home = home_of(&data, "mac-one");
    let kept = s.settings.auto_backup.home.clone();
    take_job_on(&mut s, 1_000_000, &|| "");
    assert_eq!(s.settings.auto_backup.id, ID);
    assert_eq!(s.settings.auto_backup.home, kept);
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&data);
}

/// #385: a program that hangs cannot hold the caller past the deadline, and one that answers
/// in time is read.
#[cfg(unix)]
#[test]
fn a_slow_program_is_given_up_on_and_a_fast_one_is_read() {
    use std::time::{Duration, Instant};
    let mut slow = std::process::Command::new("/bin/sleep");
    slow.arg("30");
    let start = Instant::now();
    let got = stdout_within(slow, Duration::from_millis(200));
    assert_eq!(got, None);
    assert!(start.elapsed() < Duration::from_secs(10));

    let mut fast = std::process::Command::new("/bin/echo");
    fast.arg("hello");
    assert_eq!(
        stdout_within(fast, Duration::from_secs(30)).as_deref(),
        Some("hello\n")
    );

    let missing = std::process::Command::new("/nonexistent/clipcraft-test");
    assert_eq!(stdout_within(missing, Duration::from_secs(1)), None);
}

/// #368: the failure is kept as a kind, so the line follows the language in use.
#[test]
fn the_error_line_follows_the_language_it_is_shown_in() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let en = AutoError::NotSaved.message();
    crate::i18n::set_language(crate::i18n::Language::Portuguese);
    let pt = AutoError::NotSaved.message();
    crate::i18n::set_language(crate::i18n::Language::English);
    assert_ne!(en, pt);
    assert_ne!(
        AutoError::NotSaved.message(),
        AutoError::OldNotRemoved.message()
    );
}

#[test]
fn two_computers_sharing_a_backup_folder_keep_each_others_backups() {
    let d = dir("shared");
    let mut a = store_in(&d);
    let mut b = store_in(&d);
    b.settings.auto_backup.keep = 1;
    // Files from elsewhere that look automatic: never removed.
    std::fs::create_dir_all(d.join("auto")).unwrap();
    for other in [
        "clipcraft-auto-ffff0000-2020-01-01-00-00.json",
        "clipcraft-auto-2020-01-01-00-00.json",
    ] {
        put(&d.join("auto"), other);
    }
    let days = |from: u64| (from..from + 4).map(|i| 1_000_000 + i * 86_400);
    run_at(&mut a, days(0));
    run_at(&mut b, days(10));
    run_at(&mut a, days(20));
    let (ia, ib) = (
        a.settings.auto_backup.id.clone(),
        b.settings.auto_backup.id.clone(),
    );
    assert_ne!(ia, ib);
    let auto = d.join("auto");
    assert_eq!(own(&auto, &ia).len(), 2, "{:?}", names(&auto));
    assert_eq!(own(&auto, &ib).len(), 1, "{:?}", names(&auto));
    assert_eq!(names(&auto).len(), 2 + 1 + 2, "{:?}", names(&auto));
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[test]
fn an_auto_folder_that_links_to_a_shared_folder_loses_only_our_old_backups() {
    let d = dir("linked-auto");
    let shared = d.join("shared");
    std::fs::create_dir(&shared).unwrap();
    for other in [
        "notes.json",
        "clipcraft-backup-2020-01-01-00-00.json",
        "photo.png",
    ] {
        put(&shared, other);
    }
    let folder = d.join("backups");
    std::fs::create_dir(&folder).unwrap();
    std::os::unix::fs::symlink(&shared, folder.join(SUBFOLDER)).unwrap();
    let mut s = store_in(&folder);
    run_at(&mut s, (0..5).map(|i| 1_000_000 + i * 86_400));
    let id = s.settings.auto_backup.id.clone();
    assert_eq!(own(&shared, &id).len(), 2);
    assert_eq!(names(&shared).len(), 3 + 2, "{:?}", names(&shared));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn lowering_the_count_from_the_most_to_one_keeps_the_newest_only() {
    let d = dir("lower");
    let mut s = store_in(&d);
    s.settings.auto_backup.keep = MAX_KEEP;
    run_at(&mut s, (0..6).map(|i| 1_000_000 + i * 86_400));
    let id = s.settings.auto_backup.id.clone();
    let auto = d.join("auto");
    assert_eq!(own(&auto, &id).len(), 6);
    put(&d, "clipcraft-backup-2020-01-01-00-00.json");
    s.settings.auto_backup.keep = 1;
    let last = 1_000_000 + 6 * 86_400;
    run_at(&mut s, [last]);
    let left = own(&auto, &id);
    assert_eq!(left.len(), 1, "{left:?}");
    let newest = crate::store::local_time(last).replace([' ', ':'], "-");
    assert!(left[0].contains(&newest), "{left:?} {newest}");
    assert!(d.join("clipcraft-backup-2020-01-01-00-00.json").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[test]
fn a_backup_that_cannot_be_written_removes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("ro");
    let auto = d.join("auto");
    std::fs::create_dir(&auto).unwrap();
    for day in 1..=3 {
        put(
            &auto,
            &format!("clipcraft-auto-{ID}-2026-12-0{day}-09-00.json"),
        );
    }
    let mut s = store_in(&d);
    s.settings.auto_backup.id = ID.into();
    s.settings.auto_backup.keep = 1;
    std::fs::set_permissions(&auto, std::fs::Permissions::from_mode(0o555)).unwrap();
    let job = take_job(&mut s, 1_000_000).unwrap();
    let r = job.run(1_000_000);
    std::fs::set_permissions(&auto, std::fs::Permissions::from_mode(0o755)).unwrap();
    // (A test run as root can write anyway; then there is nothing to check.)
    if r.is_err() {
        finish(&mut s, 1_000_000, r);
        assert_eq!(names(&auto).len(), 3, "{:?}", names(&auto));
        assert!(s.auto_run.error.is_some());
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nothing_is_made_while_off_or_not_yet_due() {
    let d = dir("due");
    let mut s = store_in(&d);
    s.settings.auto_backup.enabled = false;
    assert!(take_job(&mut s, 1_000_000).is_none(), "off");
    s.settings.auto_backup.enabled = true;
    s.settings.auto_backup.last = 1_000_000;
    assert!(take_job(&mut s, 1_000_100).is_none(), "not a period yet");
    assert!(!d.join("auto").exists(), "nothing was written");
    let job = take_job(&mut s, 1_000_000 + 86_400).expect("due");
    assert!(s.auto_run.running);
    assert!(
        take_job(&mut s, 1_000_000 + 86_400).is_none(),
        "never two at once"
    );
    drop(job);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn on_sample_data_there_is_nowhere_to_write() {
    let mut s = Store::empty(None);
    s.settings.auto_backup.enabled = true;
    assert!(take_job(&mut s, 5).is_none() && !s.auto_run.running);
}

#[test]
fn a_backup_with_parts_left_out_still_restores() {
    let d = dir("parts");
    let mut s = store_in(&d);
    s.settings.max_history = 321;
    s.settings.auto_backup.history = false;
    s.settings.auto_backup.snippets = false;
    let job = take_job(&mut s, 1_000_000).unwrap();
    let done = job.run(1_000_000).unwrap();
    finish(&mut s, 1_000_000, Ok(done));
    assert_eq!(s.settings.auto_backup.last, 1_000_000);
    let file = std::fs::read_dir(d.join("auto"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(
        file.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("clipcraft-auto-")
    );
    let text = std::fs::read_to_string(&file).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v.get("history").is_none() && v.get("snippets").is_none());
    assert!(v.get("secret_names").is_none(), "no secrets of any kind");
    assert_eq!(v["settings"]["max_history"], 321);
    let b = backup::read_backup(&file).unwrap();
    assert!(!b.has_history && !b.has_snippets && b.settings.is_some());
    // Restoring it changes nothing but (on request) settings.
    let mut other = Store::empty(None);
    other.settings.backup_folder = d.to_string_lossy().into_owned();
    let plan = backup::plan_restore(&mut other, &b);
    assert!(plan.has_settings && plan.plan.history.total == 0);
    backup::restore(&mut other, b, true, 1_000_100).unwrap();
    assert_eq!(other.settings.max_history, 321);
    assert!(other.clips.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_full_backup_holds_the_history_and_rotation_keeps_the_count() {
    let d = dir("full");
    let mut s = store_in(&d);
    let mut made = Vec::new();
    for i in 0..4u64 {
        let now = 1_000_000 + i * 86_400;
        let job = take_job(&mut s, now).expect("due");
        let r = job.run(now);
        finish(&mut s, now, r);
        made.push(now);
    }
    assert_eq!(s.settings.auto_backup.last, made[3]);
    let left = names(&d.join("auto"));
    assert_eq!(left.len(), 2, "{left:?}");
    let b = backup::read_backup(&d.join("auto").join(&left[1])).unwrap();
    assert_eq!(b.parsed.history.len(), 2);
    assert!(b.has_history && b.has_snippets);
    assert!(s.auto_run.error.is_none());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_manual_backup_is_never_touched_or_overwritten() {
    let d = dir("manual");
    let mut s = store_in(&d);
    let manual = backup::back_up(&s, &d, 1_000_000).unwrap();
    let before = std::fs::read(&manual).unwrap();
    for i in 0..5u64 {
        let now = 1_000_000 + i * 86_400;
        let job = take_job(&mut s, now).unwrap();
        let r = job.run(now);
        finish(&mut s, now, r);
    }
    assert_eq!(std::fs::read(&manual).unwrap(), before);
    assert_eq!(names(&d.join("auto")).len(), 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_failure_is_kept_and_tried_again_later_without_moving_the_last_time() {
    let d = dir("fail");
    let blocker = d.join("file");
    std::fs::write(&blocker, "x").unwrap();
    let mut s = store_in(&d);
    s.settings.backup_folder = blocker.to_string_lossy().into_owned();
    s.settings.auto_backup.last = 5;
    let job = take_job(&mut s, 1_000_000).unwrap();
    let r = job.run(1_000_000);
    assert!(r.is_err());
    finish(&mut s, 1_000_000, r);
    assert!(!s.auto_run.running && s.auto_run.error.is_some());
    assert_eq!(s.settings.auto_backup.last, 5, "a failure is not a backup");
    assert!(take_job(&mut s, 1_000_000 + 60).is_none(), "not at once");
    assert!(take_job(&mut s, 1_000_000 + RETRY_SECS).is_some());
    // The next success clears it.
    s.settings.backup_folder = d.to_string_lossy().into_owned();
    s.auto_run.running = false;
    let job = take_job(&mut s, 1_000_000 + RETRY_SECS).unwrap();
    let r = job.run(1_000_000 + RETRY_SECS);
    finish(&mut s, 1_000_000 + RETRY_SECS, r);
    assert!(s.auto_run.error.is_none());
    let _ = std::fs::remove_dir_all(&d);
}
