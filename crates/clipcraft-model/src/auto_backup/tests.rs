use super::*;

fn read(json: &str) -> AutoBackup {
    #[derive(Deserialize)]
    struct W {
        #[serde(default, deserialize_with = "lenient")]
        a: AutoBackup,
    }
    serde_json::from_str::<W>(&format!(r#"{{"a":{json}}}"#))
        .unwrap()
        .a
}

#[test]
fn off_by_default_and_left_out_of_the_file() {
    let d = AutoBackup::default();
    assert!(!d.enabled && d.is_default() && d.has_content());
    assert!(!d.due(10_000_000), "off is never due");
}

#[test]
fn what_this_build_cannot_read_falls_back_part_by_part() {
    let a = read(r#"{"enabled":true,"every":"Hourly","keep":"many","snippets":3,"last":-1}"#);
    assert!(a.enabled, "the readable parts stay");
    assert_eq!(a.every, BackupEvery::Weekly);
    assert_eq!((a.keep, a.snippets, a.last), (DEFAULT_KEEP, true, 0));
    for bad in ["null", "7", r#""on""#, "[]"] {
        assert!(read(bad).is_default(), "{bad}");
    }
}

#[test]
fn the_place_of_the_mark_is_read_back_and_a_file_from_before_has_none() {
    let a = read(r#"{"enabled":true,"id":"0a1b2c3d","home":"00ff00ff00ff00ff"}"#);
    assert_eq!(a.home, "00ff00ff00ff00ff");
    assert!(read(r#"{"enabled":true,"id":"0a1b2c3d"}"#).home.is_empty());
    assert!(read(r#"{"home":"not hex"}"#).home.is_empty());
    let json = serde_json::to_string(&a).unwrap();
    assert!(json.contains("home"));
    assert!(
        !serde_json::to_string(&AutoBackup::default())
            .unwrap()
            .contains("home")
    );
}

#[test]
fn keep_is_clamped_and_nothing_ticked_reads_as_off() {
    assert_eq!(read(r#"{"keep":0}"#).keep, 1);
    assert_eq!(read(r#"{"keep":9999}"#).keep, MAX_KEEP);
    let a = read(r#"{"enabled":true,"snippets":false,"settings":false,"history":false}"#);
    assert!(!a.enabled && !a.has_content());
}

#[test]
fn due_once_when_turned_on_then_once_a_period() {
    let mut a = AutoBackup {
        enabled: true,
        every: BackupEvery::Daily,
        ..Default::default()
    };
    assert!(a.due(1_000_000), "never made one: now");
    a.last = 1_000_000;
    assert!(!a.due(1_000_000 + 86_399));
    assert!(a.due(1_000_000 + 86_400));
    // Off for months: one is due, and after it is made the next waits a whole period.
    assert!(a.due(1_000_000 + 90 * 86_400));
    a.last = 1_000_000 + 90 * 86_400;
    assert!(!a.due(a.last + 1));
    // The clock was set back: do not wait for it to catch up.
    assert!(a.due(a.last - 5));
    // Nothing ticked can't be due even if the file says on.
    a.snippets = false;
    a.settings = false;
    a.history = false;
    assert!(!a.due(u64::MAX / 2));
}

#[test]
fn only_a_well_formed_install_mark_is_kept() {
    assert_eq!(read(r#"{"id":"0a1b2c3d"}"#).id, "0a1b2c3d");
    for bad in [
        r#""0A1B2C3D""#,
        r#""0a1b2c3""#,
        r#""0a1b2c3d4""#,
        r#""../../x""#,
        "7",
    ] {
        assert!(read(&format!(r#"{{"id":{bad}}}"#)).id.is_empty(), "{bad}");
    }
    assert!(
        !serde_json::to_string(&AutoBackup::default())
            .unwrap()
            .contains("\"id\"")
    );
}

#[test]
fn periods_are_ordered() {
    let s: Vec<u64> = BackupEvery::ALL.iter().map(|e| e.secs()).collect();
    assert!(s[0] < s[1] && s[1] < s[2]);
}

#[test]
fn the_settings_file_keeps_old_files_unchanged_and_reads_newer_ones() {
    use crate::Settings;
    // A file from before the feature: off, and written back without the key.
    let old = Settings::from_file(br#"{"max_history":123}"#).unwrap();
    assert!(old.auto_backup.is_default());
    assert!(!serde_json::to_string(&old).unwrap().contains("auto_backup"));
    // On, and it survives a round trip.
    let mut s = Settings::default();
    s.auto_backup.enabled = true;
    s.auto_backup.every = BackupEvery::Monthly;
    s.auto_backup.keep = 9;
    s.auto_backup.history = false;
    s.auto_backup.id = "0a1b2c3d".into();
    let back = Settings::from_file(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(back.auto_backup, s.auto_backup);
    // A later version's period or a wrong type never sets the file aside.
    for bad in [
        r#"{"max_history":7,"auto_backup":{"enabled":true,"every":"Hourly"}}"#,
        r#"{"max_history":7,"auto_backup":"yes"}"#,
        r#"{"max_history":7,"auto_backup":{"enabled":true,"also":{"new":1}}}"#,
    ] {
        let loaded = Settings::from_file(bad.as_bytes()).expect(bad);
        assert_eq!(loaded.max_history, 7, "{bad}");
    }
}
