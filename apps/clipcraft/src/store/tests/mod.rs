/// Kept formatting (#220): what is kept, what never is, and what the caps and the budget do.
mod rich;

use super::*;

/// Not a check: fills the folder named by `CLIPCRAFT_SYNTH_DIR` with a large history and
/// many snippets, to measure startup by hand (docs/dev/testing.md, "Startup time").
/// `CLIPCRAFT_SYNTH_CLIPS` (default 10000) and `CLIPCRAFT_SYNTH_FOLDERS` (default 50).
#[test]
#[ignore = "writes a large data folder for measuring startup by hand"]
fn write_synthetic_data_folder() {
    let Some(dir) = std::env::var_os("CLIPCRAFT_SYNTH_DIR") else {
        return;
    };
    let num = |k: &str, d: usize| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let (clips, folders) = (
        num("CLIPCRAFT_SYNTH_CLIPS", 10_000),
        num("CLIPCRAFT_SYNTH_FOLDERS", 50),
    );
    let mut s = Store::load_from(Some(PathBuf::from(dir)));
    s.settings.max_history = clips + 1;
    s.settings.max_age_days = 0;
    for i in 0..clips {
        s.add_text(format!(
            "Clip number {i}: {}",
            "lorem ipsum dolor sit amet ".repeat(8)
        ));
    }
    for f in 0..folders {
        let id = s.new_id();
        s.folders.push(Folder {
            id,
            name: format!("Folder {f}"),
            enabled: true,
            ..Default::default()
        });
        for n in 0..20 {
            s.add_text_snippet(
                Some(id),
                &format!("Snippet {f}.{n}"),
                &"snippet text ".repeat(20),
            );
        }
    }
    s.touch();
    assert!(s.save().is_ok());
}

/// #47: the masked length is a whole, translated word.
#[test]
fn masked_length_is_spelled_out_and_translated() {
    use crate::i18n::{Language, set_language};
    set_language(Language::English);
    assert_eq!(
        mask("hunter2-Secret", Sensitive::Password),
        "•••••••• (14 characters)"
    );
    assert_eq!(mask("x", Sensitive::Manual), "•••••••• (1 character)");
    assert_eq!(
        mask("sk-abcdefgh", Sensitive::SecretKey),
        "sk-a•••••••• (11 characters)"
    );
    set_language(Language::Portuguese);
    assert_eq!(
        mask("hunter2-Secret", Sensitive::Password),
        "•••••••• (14 caracteres)"
    );
    assert_eq!(mask("x", Sensitive::Manual), "•••••••• (1 caractere)");
    set_language(Language::English);
}

/// #235: the new languages write the same date in their own order and month names, and
/// every month has one.
#[test]
fn dates_in_spanish_german_and_french() {
    use crate::i18n::{Language, set_language};
    let at = |d: &str| jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M", d).unwrap();
    let now = at("2026-11-25 09:15");
    for (lang, today, day, sep) in [
        (Language::Spanish, "Hoy 20:37", "22 nov 2026", "4 sep 2025"),
        (
            Language::German,
            "Heute 20:37",
            "22. Nov. 2026",
            "4. Sept. 2025",
        ),
        (
            Language::French,
            "Aujourd’hui 20:37",
            "22 nov. 2026",
            "4 sept. 2025",
        ),
    ] {
        set_language(lang);
        assert_eq!(shown_date_at(at("2026-11-25 20:37"), now), today);
        assert_eq!(shown_date_at(at("2026-11-22 08:00"), now), day);
        assert_eq!(shown_date_at(at("2025-09-04 10:00"), now), sep);
        for m in MONTHS {
            assert_ne!(crate::i18n::tc("month", m), m, "{lang:?} {m}");
        }
    }
    set_language(Language::English);
}

/// #38: dates in the reader's language, with a fixed "now".
#[test]
fn dates_are_shown_in_the_current_language() {
    use crate::i18n::{Language, set_language};
    let at = |d: &str| jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M", d).unwrap();
    let now = at("2026-11-25 09:15");
    set_language(Language::English);
    assert_eq!(shown_date_at(at("2026-11-25 00:00"), now), "Today 00:00");
    assert_eq!(
        shown_date_at(at("2026-11-24 20:37"), now),
        "Yesterday 20:37"
    );
    assert_eq!(shown_date_at(at("2026-11-23 23:59"), now), "23 Nov 2026");
    assert_eq!(shown_date_at(at("2025-05-04 10:00"), now), "4 May 2025");
    // Across a month and a year.
    assert_eq!(
        shown_date_at(at("2026-12-31 18:05"), at("2027-01-01 08:00")),
        "Yesterday 18:05"
    );
    set_language(Language::Portuguese);
    assert_eq!(shown_date_at(at("2026-11-25 20:37"), now), "Hoje 20:37");
    assert_eq!(shown_date_at(at("2026-11-24 20:37"), now), "Ontem 20:37");
    assert_eq!(
        shown_date_at(at("2026-11-22 08:00"), now),
        "22 de nov. de 2026"
    );
    // Every month has its Portuguese short name.
    let months: Vec<String> = (1..=12)
        .map(|m| shown_date_at(at(&format!("2020-{m:02}-01 12:00")), now))
        .collect();
    assert_eq!(
        months,
        [
            "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.",
            "dez."
        ]
        .map(|m| format!("1 de {m} de 2020"))
    );
    set_language(Language::English);
    let months: Vec<String> = (1..=12)
        .map(|m| shown_date_at(at(&format!("2020-{m:02}-01 12:00")), now))
        .collect();
    assert_eq!(months, MONTHS.map(|m| format!("1 {m} 2020")));
}

/// #83: instants that matter for local dates: the epoch, DST changes in Berlin (2026) and
/// São Paulo (2018/19, when Brazil still had DST), a year boundary, and a later day.
const PINNED_INSTANTS: [u64; 14] = [
    0,
    1_774_745_999, // 2026-03-29 00:59:59 UTC, Berlin springs forward
    1_774_746_000,
    1_792_889_999, // 2026-10-25 00:59:59 UTC, Berlin falls back
    1_792_890_000,
    1_541_300_399, // 2018-11-04 02:59:59 UTC, São Paulo springs forward at midnight
    1_541_300_400,
    1_550_368_799, // 2019-02-17 01:59:59 UTC, São Paulo falls back at midnight
    1_550_368_800,
    1_798_757_999, // 2026-12-31 22:59:59 UTC, the new year in Berlin
    1_798_758_000,
    1_795_549_020, // 2026-11-24 19:37 UTC
    1_795_563_000, // 2026-11-24 23:30 UTC
    1_800_000_000, // 2027-01-15 08:00 UTC
];

/// (shown, seen at) pairs for "Today"/"Yesterday" across local midnights, DST and the year.
const PINNED_SEEN: [(u64, u64); 8] = [
    (1_798_757_999, 1_798_758_000), // a second apart, either side of Berlin's new year
    (1_798_757_999, 1_798_758_000 + 3_600), // and an hour later: past UTC's new year too
    (1_550_368_799, 1_550_368_800 + 3_600), // São Paulo: 23:59:59 (-02), then 00:00 (-03)
    (1_541_300_399, 1_541_300_400), // São Paulo: 23:59:59 (-03), then 01:00 (-02)
    (1_774_745_999, 1_774_746_000 + 86_400),
    (1_792_889_999, 1_792_890_000 + 82_800),
    (1_795_549_020, 1_795_563_000),
    (1_795_549_020, 1_800_000_000),
];

/// Every local date ClipCraft shows or writes, for the instants above, in the zone this
/// process runs in (set with TZ by `local_dates_are_pinned_in_every_zone`).
fn local_dates_report() -> String {
    use crate::i18n::{Language, set_language};
    let mut out = String::new();
    for &t in &PINNED_INSTANTS {
        out += &format!(
            "{t} export={} placeholders={}\n",
            local_time(t),
            expand_placeholders_at("{date} {time} {clipboard}", Some("c"), t)
        );
    }
    for lang in [Language::English, Language::Portuguese] {
        set_language(lang);
        for &t in &PINNED_INSTANTS {
            out += &format!("{t} day={}\n", shown_day(t));
        }
        for &(t, now) in &PINNED_SEEN {
            out += &format!("{t}@{now} shown={}\n", shown_date_seen_at(t, now));
        }
    }
    set_language(Language::English);
    out + &old_data_report()
}

/// A data file that is there but isn't valid JSON (a crash mid-write by an older version, a
/// bad hand edit) is kept aside, never overwritten by the next save; the others still load.
#[test]
fn unreadable_files_are_kept_aside_not_overwritten() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("unreadable-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let broken = br#"[{"id": 3, "name": "Replies", "snippets": [{"id": 4, "#;
    std::fs::write(dir.join("snippets.json"), broken).unwrap();
    std::fs::write(dir.join("secrets.json"), "not json").unwrap();
    std::fs::write(dir.join("settings.json"), r#"{"max_history": 321}"#).unwrap();

    let mut s = Store::load_from(Some(dir.clone()));
    assert_eq!(s.settings.max_history, 321, "a valid file still loads");
    assert!(s.folders.is_empty() && s.secrets.is_empty());
    s.touch();
    s.save().unwrap();

    let aside = |name: &str| -> Vec<Vec<u8>> {
        let prefix = format!("{name}.unreadable-");
        let mut v: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
            .map(|e| std::fs::read(e.path()).unwrap())
            .collect();
        v.sort();
        v
    };
    assert_eq!(
        aside("snippets.json"),
        vec![broken.to_vec()],
        "kept byte for byte"
    );
    assert_eq!(aside("secrets.json"), vec![b"not json".to_vec()]);
    assert!(
        aside("settings.json").is_empty(),
        "nothing set aside for a valid file"
    );
    // A missing file is not "unreadable": a new install still gets the starter snippets.
    let fresh = dir.join("fresh");
    std::fs::create_dir_all(&fresh).unwrap();
    assert!(!Store::load_from(Some(fresh)).folders.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// #367: an old settings.json with "Don't save text like this" loads as rules, is saved with
/// both the rules and the old `ignore_patterns` key, and loads again as the same rules; the
/// key alone (what an older build keeps) still holds every pattern.
#[test]
fn the_old_ignore_patterns_are_saved_as_rules_and_as_the_old_key() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("dont-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("settings.json"),
        r#"{"max_history": 321, "ignore_patterns": ["^\\d{6}$", "(?i)password"]}"#,
    )
    .unwrap();
    let mut s = Store::load_from(Some(dir.clone()));
    assert_eq!(s.settings.max_history, 321);
    assert!(!s.add_text("482913".into()) && !s.add_text("My Password".into()));
    s.touch();
    s.save().unwrap();
    let file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(
        file["ignore_patterns"],
        serde_json::json!(["^\\d{6}$", "(?i)password"]),
        "an older build still has them"
    );
    assert_eq!(file["sensitive_rules"][0]["id"], "six_digits");
    assert_eq!(file["sensitive_rules"][0]["action"], "dont_save");
    assert_eq!(file["sensitive_rules"][1]["pattern"], "(?i)password");
    // Loaded again: the same two rules, not four.
    let mut back = Store::load_from(Some(dir.clone()));
    assert_eq!(back.settings.sensitive_rules, s.settings.sensitive_rules);
    assert!(!back.add_text("482913".into()));
    // The person takes the code rule away in this version: the old key follows.
    back.settings.sensitive_rules.0.remove(0);
    back.touch();
    back.save().unwrap();
    let file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
    assert_eq!(file["ignore_patterns"], serde_json::json!(["(?i)password"]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #229, #273: a snippets.json from before folders in folders loads as it was and moves to
/// one file per folder (kept as snippets.json.migrated); a change that doesn't use the tree
/// writes the files without any of the tree's fields.
#[test]
fn an_old_snippets_file_loads_unchanged_and_is_saved_without_the_tree() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("nested-old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let old = r#"[
  {"id": 1, "name": "Replies", "enabled": true, "snippets": [
    {"id": 2, "title": "Thanks", "content": "Thank you", "image": null, "hotkey": "", "created": 5, "uses": 3, "lang": null, "description": ""}
  ], "hotkey": "Ctrl+Alt+R"},
  {"id": 3, "name": "Code", "enabled": false, "snippets": [
    {"id": 4, "title": "Hello", "content": "println!()", "image": null, "hotkey": "", "created": 6, "uses": 0, "lang": null, "description": ""}
  ], "hotkey": ""}
]"#;
    std::fs::write(dir.join("snippets.json"), old).unwrap();
    let mut s = Store::load_from(Some(dir.clone()));
    // The same folders and snippets, plus the (empty) place for snippets in no folder.
    let real: Vec<&Folder> = s.folders.iter().filter(|f| !f.loose).collect();
    assert_eq!(real.len(), 2);
    assert_eq!(real[0].name, "Replies");
    assert_eq!(real[0].hotkey, "Ctrl+Alt+R");
    assert_eq!(real[1].snippets[0].content, "println!()");
    assert!(real.iter().all(|f| f.parent.is_none() && !f.collapsed));
    assert!(s.folders[0].loose && s.folders[0].snippets.is_empty());
    // Moved to one file per folder; the old file is kept as it was.
    assert!(!dir.join("snippets.json").exists());
    assert_eq!(
        std::fs::read(dir.join("snippets.json.migrated")).unwrap(),
        old.as_bytes()
    );
    assert!(dir.join("snippets/Replies.json").is_file());
    assert!(dir.join("snippets/Code.json").is_file());
    assert!(!dir.join("snippets/_top-level.json").exists());
    // Something changes that has nothing to do with the tree: the file is written, with the
    // same folders and none of the new fields.
    let added = s.add_text_snippet(Some(3), "Another", "text");
    s.save().unwrap();
    let text = std::fs::read_to_string(dir.join("snippets/Code.json")).unwrap();
    for key in ["parent", "loose", "collapsed", "No folder"] {
        assert!(!text.contains(key), "{key} in {text}");
    }
    let back = Store::load_from(Some(dir.clone()));
    assert_eq!(back.snippet(4).map(|(f, _)| f.id), Some(3));
    assert_eq!(back.snippet(added).map(|(f, _)| f.id), Some(3));
    // Using the tree writes it, and it comes back whole.
    let mut s = back;
    let sub = s.new_id();
    crate::folder_tree::add_folder(
        &mut s.folders,
        Folder {
            id: sub,
            name: "Greetings".into(),
            enabled: true,
            ..Default::default()
        },
        Some(1),
    );
    let loose = s.ensure_loose();
    let kept = s.add_text_snippet(Some(loose), "Loose", "no folder");
    let deep = s.add_text_snippet(Some(sub), "Deep", "in a sub-folder");
    s.save().unwrap();
    let back = Store::load_from(Some(dir.clone()));
    assert_eq!(
        back.snippet(kept).map(|(f, _)| (f.loose, f.id)),
        Some((true, loose))
    );
    let (f, _) = back.snippet(deep).unwrap();
    assert_eq!((f.id, f.parent), (sub, Some(1)));
    assert_eq!(
        crate::folder_tree::snippet_count(&back.folders),
        crate::folder_tree::snippet_count(&s.folders)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A fresh data folder (tests only: never the person's own).
pub(crate) fn test_dir(name: &str) -> std::path::PathBuf {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A history.db as 0.6.0 wrote it: the schema frozen by hand, no `hash_scheme` in `meta`,
/// and the rows given (id, JSON) from the top of the list down.
fn write_0_6_0_history(dir: &std::path::Path, rows: &[(i64, &str)]) {
    let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
             CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
             CREATE INDEX clips_rank ON clips(rank);
             CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta (key, value) VALUES ('next_id', '60');",
    )
    .unwrap();
    for (i, (id, json)) in rows.iter().enumerate() {
        conn.execute(
            "INSERT INTO clips (id, rank, data) VALUES (?1, ?2, ?3)",
            rusqlite::params![id, 100 - i as i64, json],
        )
        .unwrap();
    }
}

/// #127: a data folder written by 0.6.0 (old hashes in history.db, old fingerprints in
/// secrets.json, values literal here) keeps working after the upgrade. Copies already in
/// the history are still found (text, picture), copies of saved secrets are still shown by
/// name, and what is saved afterwards is in the new schemes, with their version markers.
/// The vault is the in-memory one: the system's is never opened.
#[test]
fn data_from_0_6_0_keeps_working_after_the_upgrade() {
    let dir = test_dir("from-0.6.0");
    std::fs::write(
        dir.join("fingerprint.key"),
        "0123456789abcdef-fedcba9876543210",
    )
    .unwrap();
    // Fingerprints as 0.6.0 saved them (DefaultHasher; see secrets.rs's pinned values).
    std::fs::write(
        dir.join("secrets.json"),
        r#"[
  {"id": 40, "name": "Wi-Fi", "created": 1790000000, "last_used": 0, "uses": 0, "fp": 12294673658374257908},
  {"id": 41, "name": "Router", "created": 1790000001, "last_used": 0, "uses": 0, "fp": 893591495573735227}
]"#,
    )
    .unwrap();
    std::fs::write(dir.join("settings.json"), r#"{"settings_rev": 2}"#).unwrap();
    std::fs::create_dir_all(dir.join("images")).unwrap();
    write_0_6_0_history(
        &dir,
        &[
            // 0.6.0's hash of "meeting notes".
            (
                52,
                r#"{"id":52,"data":{"Text":"meeting notes"},"hash":644727850420431080,"created":1790000100}"#,
            ),
            // A hash that doesn't match its text (made by some other build): made again.
            (
                51,
                r#"{"id":51,"data":{"Text":"old note"},"hash":1,"created":1790000050}"#,
            ),
            // A picture: its pixels aren't loaded, so its saved hash must stay as it was.
            (
                50,
                r#"{"id":50,"data":{"Image":{"width":3,"height":2}},"hash":11774531605988737272,"created":1790000000}"#,
            ),
        ],
    );

    let mut s = Store::load_from(Some(dir.clone()));
    // Never the system's vault in a test.
    s.vault = crate::secrets::Vault::memory(HashMap::from([
        (40, "correct horse".to_string()),
        (41, "router-pass".to_string()),
    ]));
    assert_eq!(s.clips.len(), 3);
    assert_eq!(s.clips[1].hash, hash_text("old note"), "remade on load");
    assert_eq!(s.clips[2].hash, 11_774_531_605_988_737_272, "kept");
    assert!(
        s.secrets
            .iter()
            .all(|x| x.fp.is_some() && x.fp_mac.is_none()),
        "starting up reads no secret value"
    );

    // Duplicates are still found: nothing new is added, the copy moves to the top.
    s.add_text("old note".into());
    s.add_text("meeting notes".into());
    let px: Vec<u8> = (0..24).collect();
    s.add_image(3, 2, px.clone(), hash_image(3, 2, &px));
    assert_eq!(s.clips.len(), 3, "no duplicates");
    assert!(s.clips[0].is_image());
    assert_eq!(s.clips[1].text(), Some("meeting notes"));

    // A plain copy of a saved secret is still recognized (by its 0.6.0 fingerprint),
    // shown by name, and that secret now has the new fingerprint.
    s.add_text("  correct horse\n".into());
    assert_eq!(s.clips[0].secret_id(), Some(40));
    assert!(
        s.clips
            .iter()
            .all(|c| c.text() != Some("  correct horse\n"))
    );
    let wifi = s.secrets.iter().find(|x| x.id == 40).unwrap();
    assert_eq!(wifi.fp, None);
    assert_eq!(
        wifi.fp_mac.as_deref(),
        Some("v2:e1a21ebb3a9f2f8f653bf27fde6796fd")
    );
    // A secret not copied or used keeps its 0.6.0 fingerprint, and still matches with it.
    let router = s.secrets.iter().find(|x| x.id == 41).unwrap();
    assert!(router.fp.is_some() && router.fp_mac.is_none());
    assert_eq!(s.secret_for_text("router-pass"), Some(41));
    s.save().unwrap();

    // Saved: the new schemes, with their markers; the old fingerprint only where the value
    // hasn't been seen yet.
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("secrets.json")).unwrap()).unwrap();
    assert_eq!(
        saved[0]["fp_mac"],
        serde_json::json!("v2:e1a21ebb3a9f2f8f653bf27fde6796fd")
    );
    assert!(saved[0].get("fp").is_none());
    assert_eq!(saved[1]["fp"], serde_json::json!(893591495573735227u64));
    assert!(saved[1].get("fp_mac").is_none());
    let db = crate::db::HistoryDb::open(&dir.join("history.db")).unwrap();
    assert_eq!(db.schema_version().unwrap(), crate::db::SCHEMA_VERSION);
    drop(db);
    drop(s);

    // After a restart: everything still recognized, and using the other secret upgrades it.
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::from([
        (40, "correct horse".to_string()),
        (41, "router-pass".to_string()),
    ]));
    assert_eq!(s.secret_for_text("correct horse"), Some(40));
    assert_eq!(s.secret_for_text("router-pass"), Some(41));
    assert_eq!(s.secret_for_text("something else"), None);
    s.read_secret(41).unwrap();
    let router = s.secrets.iter().find(|x| x.id == 41).unwrap();
    assert!(router.fp.is_none());
    assert!(
        router
            .fp_mac
            .as_deref()
            .is_some_and(|m| m.starts_with("v2:"))
    );
    assert_eq!(s.secret_for_text("router-pass"), Some(41));
    let n = s.clips.len();
    s.add_text("meeting notes".into());
    assert_eq!(s.clips.len(), n, "still no duplicate after a restart");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A new data folder is saved in the new schemes from the start.
#[test]
fn a_new_data_folder_is_saved_in_the_new_schemes() {
    let dir = test_dir("new-schemes");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    s.add_text("hello".into());
    s.add_secret("PIN", "1234").unwrap();
    s.save().unwrap();
    let db = crate::db::HistoryDb::open(&dir.join("history.db")).unwrap();
    assert_eq!(db.schema_version().unwrap(), crate::db::SCHEMA_VERSION);
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("secrets.json")).unwrap()).unwrap();
    assert!(
        saved[0]["fp_mac"]
            .as_str()
            .is_some_and(|m| m.starts_with("v2:"))
    );
    assert!(saved[0].get("fp").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `fingerprint.key` that is there but can't be read (here: mode 000, and write-only) is
/// never replaced, and the fingerprints made with it are kept: the session uses a key of
/// its own, saves no fingerprint made with it, and says the file couldn't be read. Once the
/// file is readable again, every secret is recognized as before.
#[cfg(unix)]
#[test]
fn an_unreadable_fingerprint_key_is_kept_with_its_fingerprints() {
    use std::os::unix::fs::PermissionsExt;
    for mode in [0o000, 0o200] {
        let dir = test_dir(&format!("fp-key-{mode:o}"));
        let key_text = "0123456789abcdef-fedcba9876543210";
        let key = [0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210];
        let path = dir.join("fingerprint.key");
        std::fs::write(&path, key_text).unwrap();
        let mac = crate::secrets::fingerprint(&key, "correct horse");
        std::fs::write(
            dir.join("secrets.json"),
            format!(
                r#"[{{"id": 40, "name": "Wi-Fi", "created": 1, "fp_mac": "{mac}"}},
                        {{"id": 41, "name": "Router", "created": 2, "fp": 893591495573735227}}]"#
            ),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        if std::fs::read(&path).is_ok() {
            eprintln!("skipped for mode {mode:o}: readable by this user (root?)");
            let _ = std::fs::remove_dir_all(&dir);
            continue;
        }

        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::from([
            (40, "correct horse".to_string()),
            (41, "router-pass".to_string()),
        ]));
        assert!(
            s.unreadable.iter().any(|(f, _)| *f == "fingerprint.key"),
            "said once, in the start-up toast"
        );
        assert_eq!(s.secrets[0].fp_mac.as_deref(), Some(mac.as_str()), "kept");
        assert_eq!(s.secrets[1].fp, Some(893_591_495_573_735_227), "kept");
        // Using a secret, adding one and changing one save no fingerprint made with the
        // session's key.
        s.read_secret(41).unwrap();
        let id = s.add_secret("New", "new value").unwrap();
        s.change_secret_value(40, "correct horse").unwrap();
        assert_eq!(s.secrets[1].fp, Some(893_591_495_573_735_227));
        let new = s.secrets.iter().find(|x| x.id == id).unwrap();
        assert!(!new.has_fingerprint());
        s.save().unwrap();

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            key_text,
            "key untouched"
        );
        // Readable again: the saved fingerprints still match.
        let mut s = Store::load_from(Some(dir.clone()));
        assert!(s.unreadable.is_empty());
        assert_eq!(s.secret_for_text("router-pass"), Some(41));
        s.vault = crate::secrets::Vault::memory(HashMap::from([
            (40, "correct horse".to_string()),
            (id, "new value".to_string()),
        ]));
        assert_eq!(
            s.secret_for_text("correct horse"),
            None,
            "value changed: refilled on use"
        );
        s.read_secret(40).unwrap();
        s.read_secret(id).unwrap();
        assert_eq!(s.secret_for_text("correct horse"), Some(40));
        assert_eq!(s.secret_for_text("new value"), Some(id));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A data file that is there but can't be read (here: mode 000) is never written over: the
/// session uses the defaults, says so, and the file is left byte for byte (#H5 follow-up).
#[cfg(unix)]
#[test]
fn unreadable_data_files_are_never_written() {
    use std::os::unix::fs::PermissionsExt;
    for file in ["snippets.json", "secrets.json", "settings.json"] {
        let dir = test_dir(&format!("mode-000-{file}"));
        let content: &[u8] = match file {
            "snippets.json" => br#"[{"id": 3, "name": "Mine", "enabled": true, "snippets": []}]"#,
            "secrets.json" => br#"[{"id": 9, "name": "Wi-Fi", "created": 1}]"#,
            _ => br#"{"max_history": 321, "settings_rev": 2}"#,
        };
        let path = dir.join(file);
        std::fs::write(&path, content).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&path).is_ok() {
            // Running as root (as in a container): mode 000 doesn't stop reading.
            eprintln!("skipped for {file}: mode 000 is readable by this user");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            continue;
        }

        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        assert_eq!(s.unreadable.len(), 1, "{file}");
        assert_eq!(s.unreadable[0].0, file);
        assert!(!s.may_write(file));
        if file == "settings.json" {
            assert!(
                !s.first_run,
                "the file is there, so it is not a new install"
            );
        }
        assert!(
            crate::app::unreadable_note(&s.unreadable, None).is_some_and(|(m, _)| m.contains(file))
        );
        if file == "secrets.json" {
            assert!(
                s.add_secret("New", "value").is_err(),
                "could reuse a saved id"
            );
        }
        // Change everything and save, twice.
        s.add_text("a new copy".into());
        s.settings.max_history = 77;
        s.folders.clear();
        s.touch();
        s.save().unwrap();
        s.save().unwrap();

        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), content, "{file} untouched");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(
            !names
                .iter()
                .any(|n| n.contains("unreadable") || n == &format!("{file}.tmp")),
            "{file}: nothing set aside or left half-written: {names:?}"
        );
        // The other files are saved as usual.
        for other in ["snippets.json", "secrets.json", "settings.json"] {
            if other != file {
                // The snippets are one file per folder in `snippets/` (#273).
                let saved = if other == "snippets.json" {
                    dir.join("snippets").is_dir()
                } else {
                    dir.join(other).exists()
                };
                assert!(saved, "{other} saved");
            }
        }
        // An unreadable snippets.json is never hidden by a `snippets` folder.
        assert_eq!(dir.join("snippets").exists(), file != "snippets.json");
        // Readable again: the next start loads it.
        let s = Store::load_from(Some(dir.clone()));
        assert!(s.unreadable.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A data folder with a history.db of `n` saved text items ("saved 0" … at the bottom),
/// written the way the app writes it; the connection is closed again.
fn history_db_with(name: &str, n: usize, text_len: usize) -> std::path::PathBuf {
    let dir = test_dir(name);
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    s.settings.max_history = 10_000;
    for i in 0..n {
        s.add_text(format!("saved {i} {}", "x".repeat(text_len)));
    }
    s.touch();
    s.save().unwrap();
    assert!(s.unreadable.is_empty());
    drop(s);
    dir
}

/// Load `dir` (whose history.db holds `content` and can't be fully read), make changes and
/// save twice: the session says history.db couldn't be read, keeps history in memory, and
/// leaves the file byte for byte, with nothing written in its place (#135).
fn assert_history_db_left_alone(dir: &std::path::Path, content: &[u8], what: &str) {
    let before: std::collections::BTreeSet<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    let mut s = Store::load_from(Some(dir.to_path_buf()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    assert!(
        s.unreadable.iter().any(|(f, _)| *f == "history.db"),
        "{what}: {:?}",
        s.unreadable
    );
    assert!(!s.has_history_db(), "{what}: no database to write to");
    assert!(
        crate::app::unreadable_note(&s.unreadable, None)
            .is_some_and(|(m, _)| m.contains("history.db")),
        "{what}: the toast names history.db"
    );
    // History works in memory for the session.
    s.add_text("a new copy".into());
    s.add_text("another".into());
    assert_eq!(s.clips[0].text(), Some("another"), "{what}");
    let ids: std::collections::HashSet<u64> = s.clips.iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), s.clips.len(), "{what}: ids are unique");
    s.touch();
    s.save().unwrap();
    s.save().unwrap();
    drop(s);

    let mode = |m| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(
                dir.join("history.db"),
                std::fs::Permissions::from_mode(m),
            );
        }
        let _ = m;
    };
    mode(0o644);
    assert_eq!(
        std::fs::read(dir.join("history.db")).unwrap(),
        content,
        "{what}: history.db untouched"
    );
    let after: std::collections::BTreeSet<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(!after.contains("history.json"), "{what}: {after:?}");
    let new: Vec<&String> = after
        .difference(&before)
        .filter(|n| n.starts_with("history"))
        .collect();
    assert!(new.is_empty(), "{what}: nothing new next to it: {new:?}");
}

/// #135, case 1: a history.db that is there but can't be opened (mode 000).
#[cfg(unix)]
#[test]
fn a_history_db_without_permission_is_left_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = history_db_with("history-db-mode-000", 5, 0);
    let path = dir.join("history.db");
    let content = std::fs::read(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        // Running as root (as in a container): mode 000 doesn't stop reading.
        eprintln!("skipped: mode 000 is readable by this user (root?)");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    assert_history_db_left_alone(&dir, &content, "mode 000");
    // Readable again: the next start has every saved item, and none of that session's.
    let s = Store::load_from(Some(dir.clone()));
    assert!(s.unreadable.is_empty());
    assert!(s.has_history_db());
    let texts: Vec<&str> = s.clips.iter().filter_map(|c| c.text()).collect();
    assert_eq!(texts.len(), 5);
    assert!(texts.iter().all(|t| t.starts_with("saved ")), "{texts:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #135, case 1: a history.db of random bytes (not a database) is neither replaced nor
/// set aside.
#[test]
fn a_corrupt_history_db_is_left_alone() {
    let dir = test_dir("history-db-corrupt");
    // Fixed "random" bytes (an LCG), so a failure can be run again.
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let content: Vec<u8> = (0..16_384)
        .map(|_| {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (x >> 33) as u8
        })
        .collect();
    assert!(!content.starts_with(b"SQLite format 3\0"));
    std::fs::write(dir.join("history.db"), &content).unwrap();
    assert_history_db_left_alone(&dir, &content, "random bytes");
    // Still unreadable on the next start, and still said.
    let s = Store::load_from(Some(dir.clone()));
    assert!(s.unreadable.iter().any(|(f, _)| *f == "history.db"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #135, case 2: a history.db that opens, but a row can't be read part way down the list
/// (here: a picture of the wrong type in `data`, which only a foreign writer could put
/// there). Nothing is written to it, so no new item can take a stored row's id.
#[test]
fn a_history_db_that_fails_mid_read_is_never_written() {
    let dir = history_db_with("history-db-bad-row", 6, 0);
    {
        let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
        let mid: i64 = conn
            .query_row(
                "SELECT rank FROM clips ORDER BY rank DESC LIMIT 1 OFFSET 3",
                [],
                |r| r.get(0),
            )
            .unwrap();
        // Shift the bottom rows down to make room in the middle of the list.
        conn.execute("UPDATE clips SET rank = rank - 10 WHERE rank < ?1", [mid])
            .unwrap();
        conn.execute(
            "INSERT INTO clips (id, rank, data) VALUES (900, ?1, x'00ff00ff')",
            [mid - 5],
        )
        .unwrap();
    }
    let content = std::fs::read(dir.join("history.db")).unwrap();
    assert_history_db_left_alone(&dir, &content, "a bad row");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #135, case 2: a history.db that opens, but whose pages past the first are damaged (as a
/// disk error would leave them): the rows can't all be read, so nothing is written.
#[test]
fn a_history_db_with_damaged_pages_is_never_written() {
    let dir = history_db_with("history-db-damaged", 200, 600);
    let path = dir.join("history.db");
    let mut content = std::fs::read(&path).unwrap();
    let page = u16::from_be_bytes([content[16], content[17]]) as usize;
    let page = if page == 1 { 65_536 } else { page };
    assert!(content.len() > page * 8, "several pages: {}", content.len());
    // Keep the header and the schema (page 1); scribble over every other page.
    for (i, b) in content[page..].iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(31) ^ 0xa5;
    }
    std::fs::write(&path, &content).unwrap();
    assert_history_db_left_alone(&dir, &content, "damaged pages");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #135, case 2: a row whose JSON isn't an item is a read failure too (not skipped), so the
/// database is left byte for byte.
#[test]
fn a_history_db_with_a_row_that_isnt_an_item_is_never_written() {
    let dir = history_db_with("history-db-bad-json", 3, 0);
    {
        let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
        conn.execute(
            "INSERT INTO clips (id, rank, data) VALUES (500, 0, '{\"not\": \"an item\"}')",
            [],
        )
        .unwrap();
    }
    let content = std::fs::read(dir.join("history.db")).unwrap();
    assert_history_db_left_alone(&dir, &content, "a row that isn't an item");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #135, case 2: a row keyed by another id than its item's (saving would duplicate it into
/// a second row and delete this one) is a read failure: left byte for byte.
#[test]
fn a_history_db_with_a_mismatched_row_key_is_never_written() {
    let dir = history_db_with("history-db-bad-key", 3, 0);
    {
        let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
        conn.execute(
            "UPDATE clips SET id = id + 400 WHERE rank = (SELECT MIN(rank) FROM clips)",
            [],
        )
        .unwrap();
    }
    let content = std::fs::read(dir.join("history.db")).unwrap();
    assert_history_db_left_alone(&dir, &content, "a mismatched row key");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The next id is above every stored id even when `meta.next_id` is missing or too low, so
/// a new item never takes a stored row's id and overwrites it (#135).
#[test]
fn new_ids_stay_above_every_stored_row() {
    let dir = history_db_with("history-db-next-id", 3, 0);
    let stored: Vec<(i64, String)> = {
        let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
        conn.execute("UPDATE meta SET value = '1' WHERE key = 'next_id'", [])
            .unwrap();
        let mut q = conn.prepare("SELECT id, data FROM clips").unwrap();
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let max = stored.iter().map(|(id, _)| *id).max().unwrap() as u64;
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
    assert!(s.next_id > max, "next id {} vs {max}", s.next_id);
    for i in 0..5 {
        s.add_text(format!("new {i}"));
    }
    s.touch();
    s.save().unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
    for (id, data) in &stored {
        let now: String = conn
            .query_row("SELECT data FROM clips WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert_eq!(&now, data, "row {id} kept as it was");
    }
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 3 + 5);
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A history.db saved by a newer ClipCraft (a higher schema version) is neither migrated
/// down nor written: history is kept in memory, the toast says why, in both languages.
#[test]
fn a_history_db_from_a_newer_clipcraft_is_never_written() {
    let dir = history_db_with("history-db-newer", 4, 0);
    let path = dir.join("history.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", crate::db::SCHEMA_VERSION + 1)
        .unwrap();
    let content = std::fs::read(&path).unwrap();
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    assert!(!s.has_history_db());
    assert!(s.clips.is_empty());
    assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
    let why = s.newer_history.clone().expect("noted");
    let (msg, detail) = crate::app::unreadable_note(&s.unreadable, Some(&why)).unwrap();
    assert!(msg.contains("newer ClipCraft"), "{msg}");
    assert!(detail.contains("schema version"), "{detail}");
    crate::i18n::set_language(crate::i18n::Language::Portuguese);
    let (pt, _) = crate::app::unreadable_note(&s.unreadable, Some(&why)).unwrap();
    crate::i18n::set_language(crate::i18n::Language::English);
    assert!(pt.contains("ClipCraft mais novo"), "{pt}");
    s.add_text("a new copy".into());
    s.touch();
    s.save().unwrap();
    s.save().unwrap();
    drop(s);
    assert_eq!(std::fs::read(&path).unwrap(), content, "untouched");
    assert!(!dir.join("history.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// #137: a history.db whose `-wal` holds a row from before (a crash) that can't be read:
/// the session never folds the log into the file, so both are left byte for byte.
#[test]
fn a_history_db_with_a_leftover_wal_is_left_alone() {
    let dir = history_db_with("history-db-leftover-wal", 4, 0);
    let path = dir.join("history.db");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.set_db_config(
            rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            true,
        )
        .unwrap();
        conn.execute(
            "UPDATE clips SET id = id + 400 WHERE rank = (SELECT MIN(rank) FROM clips)",
            [],
        )
        .unwrap();
    }
    let wal = dir.join("history.db-wal");
    let content = std::fs::read(&path).unwrap();
    let log = std::fs::read(&wal).unwrap();
    assert!(!log.is_empty(), "the change is only in the log");
    assert_history_db_left_alone(&dir, &content, "a bad row in a leftover log");
    assert_eq!(
        std::fs::read(&wal).unwrap(),
        log,
        "history.db-wal untouched"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A 0.6.0 history.db (step 2 pending) with a row step 2 accepts but loading doesn't (keyed
/// 5, it says it is item 9), with and without a log left from before: the session doesn't
/// keep the migration, so history.db, its log and its version stay as they were.
#[test]
fn a_0_6_0_history_db_that_wont_load_is_not_migrated() {
    for leftover_wal in [false, true] {
        let what = format!("0.6.0, row keyed 5 holding item 9, leftover log: {leftover_wal}");
        let dir = test_dir(&format!("history-db-0.6.0-wont-load-{leftover_wal}"));
        write_0_6_0_history(
            &dir,
            &[(
                7,
                r#"{"id":7,"data":{"Text":"top"},"hash":1,"created":100}"#,
            )],
        );
        {
            let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
            if leftover_wal {
                conn.set_db_config(
                    rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
                    true,
                )
                .unwrap();
            }
            conn.execute(
                "INSERT INTO clips (id, rank, data) VALUES (5, 1, ?1)",
                [r#"{"id":9,"data":{"Text":"misfiled"},"hash":2,"created":90}"#],
            )
            .unwrap();
        }
        let wal = dir.join("history.db-wal");
        let read_wal = || std::fs::read(&wal).unwrap_or_default();
        let log = read_wal();
        assert_eq!(!log.is_empty(), leftover_wal, "{what}");
        let content = std::fs::read(dir.join("history.db")).unwrap();
        assert_history_db_left_alone(&dir, &content, &what);
        assert_eq!(read_wal(), log, "{what}: history.db-wal untouched");
        let version: u32 = rusqlite::Connection::open(dir.join("history.db"))
            .unwrap()
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 0, "{what}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The names in `dir`, sorted.
fn names_in(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v
}

/// #137: "Set the old history aside and start fresh…" on a history.db that can't be read
/// renames it with its `-wal` and `-shm` (the database and log byte for byte), deletes nothing, and makes a new
/// history.db holding this session's items; the next start reads it with no notice.
#[test]
fn an_unreadable_history_db_is_set_aside_and_a_fresh_one_made() {
    let dir = test_dir("history-db-set-aside");
    let files: [(&str, &[u8]); 3] = [
        ("history.db", b"not a database, but maybe recoverable"),
        ("history.db-wal", b"an old log"),
        ("history.db-shm", b"an old index"),
    ];
    for (f, b) in files {
        std::fs::write(dir.join(f), b).unwrap();
    }
    // A picture of the old history: no new item may take its id.
    std::fs::create_dir_all(dir.join("images")).unwrap();
    std::fs::write(dir.join("images").join("500.png"), b"old picture").unwrap();

    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    assert!(s.history_can_be_set_aside());
    assert!(
        s.next_id > 500,
        "next id {} is past images/500.png",
        s.next_id
    );
    s.add_text("copied this session".into());
    s.add_text("and this".into());
    s.touch();
    s.save().unwrap();

    let name = s.set_history_aside(1_234).unwrap();
    assert_eq!(name, "history.db.unreadable-1234");
    assert_eq!(name, Store::history_aside_name(1_234));
    for (f, b) in files {
        let moved = dir.join(f.replace("history.db", &name));
        let now = std::fs::read(&moved).unwrap();
        if f.ends_with("-shm") {
            // SQLite's shared-memory index: rebuilt from the log by every open (it holds
            // no data), so only that it moved along is checked.
            assert!(!now.is_empty(), "{f} kept as {moved:?}");
        } else {
            assert_eq!(now, b, "{f} kept as {moved:?}");
        }
    }
    assert_eq!(
        std::fs::read(dir.join("images").join("500.png")).unwrap(),
        b"old picture"
    );
    assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
    assert!(s.has_history_db());
    assert!(
        !s.history_can_be_set_aside(),
        "offered only while it can't be used"
    );
    assert!(crate::app::unreadable_note(&s.unreadable, None).is_none());
    // New copies are saved from now on.
    s.add_text("after starting fresh".into());
    s.touch();
    s.save().unwrap();
    drop(s);

    let s = Store::load_from(Some(dir.clone()));
    assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
    let texts: Vec<&str> = s.clips.iter().filter_map(|c| c.text()).collect();
    assert_eq!(
        texts,
        ["after starting fresh", "and this", "copied this session"]
    );
    drop(s);
    // Nothing was deleted: the three old files, the new database, and the picture.
    let names = names_in(&dir);
    for f in [
        "history.db",
        "history.db.unreadable-1234",
        "history.db.unreadable-1234-wal",
        "history.db.unreadable-1234-shm",
        "images",
    ] {
        assert!(names.iter().any(|n| n == f), "{f} in {names:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #137: a history.db from a newer ClipCraft can be set aside too: it keeps its version
/// under the new name (for that ClipCraft to use again), and a new one is made.
#[test]
fn a_newer_history_db_can_be_set_aside() {
    let dir = history_db_with("history-db-set-aside-newer", 3, 0);
    let path = dir.join("history.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", crate::db::SCHEMA_VERSION + 1)
        .unwrap();
    let content = std::fs::read(&path).unwrap();
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    assert!(s.newer_history.is_some());
    assert!(s.history_can_be_set_aside());
    s.add_text("this session".into());
    let name = s.set_history_aside(99).unwrap();
    assert!(s.newer_history.is_none());
    assert_eq!(std::fs::read(dir.join(&name)).unwrap(), content);
    drop(s);
    let s = Store::load_from(Some(dir.clone()));
    assert!(s.newer_history.is_none());
    assert_eq!(s.clips.len(), 1);
    assert_eq!(s.clips[0].text(), Some("this session"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #137: never offered, and refused, for a history that works; refused without touching
/// anything when the new name is taken.
#[test]
fn setting_history_aside_is_refused_when_not_needed_or_the_name_is_taken() {
    let dir = history_db_with("history-db-set-aside-refused", 3, 0);
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    assert!(!s.history_can_be_set_aside());
    let before = names_in(&dir);
    assert!(s.set_history_aside(5).is_err());
    assert!(s.has_history_db(), "the working database stays open");
    assert_eq!(names_in(&dir), before);
    drop(s);

    let dir = test_dir("history-db-set-aside-taken");
    std::fs::write(dir.join("history.db"), b"broken").unwrap();
    std::fs::write(dir.join("history.db-wal"), b"log").unwrap();
    std::fs::write(dir.join("history.db.unreadable-7-wal"), b"someone else's").unwrap();
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    let before = names_in(&dir);
    assert!(s.set_history_aside(7).is_err());
    assert_eq!(names_in(&dir), before, "nothing moved");
    assert_eq!(std::fs::read(dir.join("history.db")).unwrap(), b"broken");
    assert!(s.history_can_be_set_aside(), "still offered");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #137: the start-up toast for an unreadable history.db points to "Start fresh…" instead
/// of a restart (which doesn't help a damaged file), in both languages; other files keep
/// their sentence.
#[test]
fn the_unreadable_history_toast_points_to_start_fresh() {
    let unreadable = vec![
        ("history.db", "file is not a database".to_string()),
        ("settings.json", "Permission denied".to_string()),
    ];
    let (msg, detail) = crate::app::unreadable_note(&unreadable, None).unwrap();
    assert!(msg.contains("“Start fresh…” in History"), "{msg}");
    assert!(msg.contains("Couldn't read settings.json."), "{msg}");
    assert!(!msg.contains("history.db, settings.json"), "{msg}");
    assert_eq!(detail, "file is not a database");
    let (newer, _) = crate::app::unreadable_note(&[], Some("v9")).unwrap();
    assert!(newer.contains("“Start fresh…”"), "{newer}");
    crate::i18n::set_language(crate::i18n::Language::Portuguese);
    let (pt, _) = crate::app::unreadable_note(&unreadable[..1], None).unwrap();
    crate::i18n::set_language(crate::i18n::Language::English);
    assert!(pt.contains("“Recomeçar…” no Histórico"), "{pt}");
    assert!(!pt.contains("reiniciar"), "{pt}");
}

/// Make `dir` read-only (Unix 0500). False, with the mode put back, when it can still be
/// written to (running as root, as in a container): the caller skips its test then.
#[cfg(unix)]
pub(crate) fn make_read_only(dir: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let probe = dir.join("write-probe");
    if std::fs::write(&probe, b"x").is_ok() {
        eprintln!(
            "skipped: {} is writable while read-only (root?)",
            dir.display()
        );
        let _ = std::fs::remove_file(&probe);
        make_writable(dir);
        return false;
    }
    true
}

#[cfg(unix)]
pub(crate) fn make_writable(dir: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// #128: a save into a folder that can't be written (a read-only folder; a full disk is
/// the same) fails without a word lost: it says what failed, the files are as they were,
/// the store stays dirty, no save is due again for `SAVE_RETRY_SECS`, and the next save
/// once the folder can be written writes it all. A file that couldn't be read at start is
/// still never written.
#[cfg(unix)]
#[test]
fn a_failed_save_keeps_the_changes_and_tries_again() {
    use std::os::unix::fs::PermissionsExt;
    let dir = test_dir("save-read-only");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    s.save().unwrap();
    // secrets.json can't be read this session: it must never be written.
    let secrets = dir.join("secrets.json");
    std::fs::write(&secrets, b"[]").unwrap();
    std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o000)).unwrap();
    s.unreadable
        .push(("secrets.json", "Permission denied".into()));
    let settings_before = std::fs::read(dir.join("settings.json")).unwrap();
    // One file per folder (#273): the folder of files can't be written either.
    let snippets_dir = dir.join("snippets");
    let snippet_files = |d: &std::path::Path| -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<(String, Vec<u8>)> = std::fs::read_dir(d)
            .unwrap()
            .flatten()
            .map(|e| {
                (
                    e.file_name().to_string_lossy().into_owned(),
                    std::fs::read(e.path()).unwrap(),
                )
            })
            .collect();
        v.sort();
        v
    };
    let snippets_before = snippet_files(&snippets_dir);
    assert!(!snippets_before.is_empty());
    if !make_read_only(&dir) || !make_read_only(&snippets_dir) {
        make_writable(&dir);
        std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o644)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }

    s.settings.max_history = 321;
    s.add_text_snippet(None, "New", "a new snippet");
    let e = s.save().unwrap_err();
    let failed: Vec<String> =
        e.0.iter()
            .filter_map(|f| match f {
                SaveFailure::File { file, source } => {
                    assert_eq!(source.kind(), std::io::ErrorKind::PermissionDenied);
                    Some((*file).to_string())
                }
                SaveFailure::Snippet { path, source } => {
                    assert_eq!(source.kind(), std::io::ErrorKind::PermissionDenied);
                    Some(path.clone())
                }
                _ => None,
            })
            .collect();
    assert_eq!(failed.len(), 2, "{e}");
    assert!(failed.iter().any(|f| f.starts_with("snippets/")), "{e}");
    assert!(failed.iter().any(|f| f == "settings.json"), "{e}");
    assert!(s.dirty, "still to be saved");
    let said = s.save_error.clone().unwrap();
    assert!(
        said.contains("settings.json") && said.contains("snippets/"),
        "{said}"
    );
    assert!(!s.save_due(now_secs()), "not again at once");
    assert!(s.save_due(now_secs() + SAVE_RETRY_SECS));
    assert_eq!(
        std::fs::read(dir.join("settings.json")).unwrap(),
        settings_before
    );
    assert_eq!(snippet_files(&snippets_dir), snippets_before);

    make_writable(&dir);
    make_writable(&snippets_dir);
    s.save().unwrap();
    assert!(!s.dirty);
    assert_eq!(s.save_error, None);
    assert!(!dir.join("settings.tmp").exists());
    assert!(
        snippet_files(&snippets_dir)
            .iter()
            .all(|(n, _)| !n.ends_with(".tmp"))
    );
    let again = Store::load_from(Some(dir.clone()));
    assert_eq!(again.settings.max_history, 321);
    assert!(
        again
            .folders
            .iter()
            .flat_map(|f| &f.snippets)
            .any(|sn| sn.content == "a new snippet")
    );
    std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(std::fs::read(&secrets).unwrap(), b"[]", "never written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #128: history.db refusing a write (here a full disk, made by a trigger) leaves the
/// store dirty, and the next save writes every change the failed one should have.
#[test]
fn a_failed_history_write_is_saved_by_the_next_save() {
    let dir = test_dir("save-history-full");
    let mut s = Store::load_from(Some(dir.clone()));
    s.add_text("first".into());
    s.save().unwrap();
    s.disk
        .lock()
        .unwrap()
        .db
        .as_ref()
        .unwrap()
        .fail_writes(true);
    s.add_text("second".into());
    let e = s.save().unwrap_err();
    assert!(matches!(e.0.as_slice(), [SaveFailure::History(_)]), "{e:?}");
    assert!(s.dirty);
    assert!(s.save_error.as_deref().unwrap().starts_with("history.db: "));
    s.disk
        .lock()
        .unwrap()
        .db
        .as_ref()
        .unwrap()
        .fail_writes(false);
    s.save().unwrap();
    drop(s);
    let s = Store::load_from(Some(dir.clone()));
    let texts: Vec<&str> = s.clips.iter().filter_map(|c| c.text()).collect();
    assert_eq!(texts, ["second", "first"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// #128: a picture whose file can't be written (copied, made a snippet, restored by Undo
/// or imported) stays in memory and is written by the next save that can.
#[cfg(unix)]
#[test]
fn a_picture_that_cant_be_written_is_written_later() {
    let dir = test_dir("save-images-read-only");
    let mut s = Store::load_from(Some(dir.clone()));
    s.save().unwrap();
    let images = dir.join("images");
    if !make_read_only(&images) {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let rgba = vec![200u8; 2 * 3 * 4];
    assert!(s.add_image(2, 3, rgba.clone(), hash_image(2, 3, &rgba)));
    let id = s.clips[0].id;
    let snip = s.add_snippet_from_clip(id, None).unwrap();
    assert!(s.image(id).is_some(), "kept in memory");
    let e = s.save().unwrap_err();
    let ids: Vec<u64> =
        e.0.iter()
            .filter_map(|f| match f {
                SaveFailure::Image { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
    assert_eq!(ids, [id, snip], "{e}");
    assert!(s.dirty);

    make_writable(&images);
    s.save().unwrap();
    for n in [id, snip] {
        let img = image::open(images.join(format!("{n}.png")))
            .unwrap()
            .to_rgba8();
        assert_eq!(img.into_raw(), rgba, "picture {n}");
    }
    // A picture deleted before it could be written isn't written afterwards.
    make_read_only(&images);
    let rgba2 = vec![9u8; 4];
    s.add_image(1, 1, rgba2.clone(), hash_image(1, 1, &rgba2));
    let gone = s.clips[0].id;
    s.remove(gone);
    make_writable(&images);
    s.save().unwrap();
    assert!(!images.join(format!("{gone}.png")).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// #128: a fingerprint key that can't be written at start is said like a failed save; no
/// fingerprint made with it is saved until it is written, which the next save does.
#[cfg(unix)]
#[test]
fn a_fingerprint_key_that_cant_be_written_is_written_later() {
    let dir = test_dir("save-key-read-only");
    if !make_read_only(&dir) {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    assert!(
        s.save_error
            .as_deref()
            .is_some_and(|e| e.starts_with("fingerprint.key: ")),
        "{:?}",
        s.save_error
    );
    assert!(
        s.unreadable.is_empty(),
        "nothing unreadable: it isn't there"
    );
    let id = s.add_secret("PIN", "1234").unwrap();
    assert!(
        !s.secrets[0].has_fingerprint(),
        "not saved with a key the next start wouldn't have"
    );
    let e = s.save().unwrap_err();
    assert!(e.0.iter().any(|f| matches!(f, SaveFailure::Key(_))), "{e}");

    make_writable(&dir);
    s.save().unwrap();
    assert_eq!(s.save_error, None);
    let key = s.fp_key.unwrap();
    assert_eq!(
        crate::secrets::local_fingerprint_key(Some(&dir)),
        (key, crate::secrets::KeyOrigin::Saved),
        "written"
    );
    // Lasting now: the fingerprint comes on the next use and is saved.
    s.read_secret(id).unwrap();
    assert!(s.secrets[0].has_fingerprint());
    let _ = std::fs::remove_dir_all(&dir);
}

/// PR #142 review follow-up: two saves both carry a key that couldn't be written at start
/// (`save_now` taking a snapshot while the save thread writes). The older one writes the
/// key; the newer one then finds it there, and its result is recorded first. The key is on
/// disk, so it counts as written: fingerprints made with it are saved from here on, not
/// kept for this session only.
#[test]
fn a_key_written_by_an_older_save_recorded_late_still_counts_as_written() {
    let dir = test_dir("save-key-two-jobs");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    let key = s.fp_key.unwrap();
    // The state a key that couldn't be written at start leaves (as in the test above,
    // without needing a read-only folder, so it runs as root too).
    std::fs::remove_file(dir.join("fingerprint.key")).unwrap();
    s.unsaved_key = true;
    s.fp_key_session_only = true;
    let older = s.begin_save().unwrap();
    let newer = s.begin_save().unwrap();
    assert_eq!((older.key, newer.key), (Some(key), Some(key)));
    let older = older.run();
    let newer = newer.run();
    assert!(!newer.superseded);
    s.finish_save(newer).unwrap();
    s.finish_save(older).unwrap();
    assert_eq!(
        crate::secrets::local_fingerprint_key(Some(&dir)),
        (key, crate::secrets::KeyOrigin::Saved),
        "the key is on disk"
    );
    assert!(!s.unsaved_key);
    assert_eq!(s.lasting_fp_key(), Some(key), "not this session's only");
    let id = s.add_secret("PIN", "1234").unwrap();
    s.read_secret(id).unwrap();
    assert!(s.secrets[0].has_fingerprint(), "saved with the key");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A history.db that isn't there is made new, as on a first start, with no notice (#135).
#[test]
fn a_missing_history_db_is_made_new() {
    let dir = test_dir("history-db-missing");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    assert!(s.unreadable.is_empty(), "{:?}", s.unreadable);
    assert!(s.has_history_db());
    assert!(dir.join("history.db").exists());
    s.add_text("first".into());
    s.touch();
    s.save().unwrap();
    assert!(!dir.join("history.json").exists());
    let s = Store::load_from(Some(dir.clone()));
    assert_eq!(s.clips[0].text(), Some("first"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A data folder as ClipCraft 0.4.3 wrote it (files frozen here by hand), loaded the way the
/// app loads it (`Store::load_from`), with every stored time and every date made from it.
/// Run only in the one-zone process.
fn old_data_report() -> String {
    let zone = std::env::var("CLIPCRAFT_TEST_ZONE")
        .unwrap()
        .replace('/', "-");
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("old-dates-{zone}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("settings.json"),
        r#"{"max_history":500,"settings_rev":2,"language":"English","check_updates":true,"update_last_check":1792889999}"#,
    )
    .unwrap();
    std::fs::write(dir.join("secrets.json"), r#"[{"id":40,"name":"Wi-Fi","created":1541300399,"last_used":1550368800,"uses":4,"fp":null}]"#)
        .unwrap();
    let clips = [
        r#"{"id":7,"data":{"Text":"newest"},"hash":1,"created":1798757999,"last_used":1798758000,"uses":2,"pinned":true,"sensitive":null,"expires_at":null,"name":null,"first_copied":1774745999,"copies":3,"source":null,"lang":null}"#,
        r#"{"id":6,"data":{"Text":"older"},"hash":2,"created":1550368800,"last_used":0,"uses":0,"pinned":false,"sensitive":null,"expires_at":null,"name":null,"first_copied":0,"copies":1,"source":null,"lang":null}"#,
        r#"{"id":5,"data":{"Image":{"width":3,"height":2}},"hash":3,"created":1795563000}"#,
    ];
    {
        let conn = rusqlite::Connection::open(dir.join("history.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE clips (id INTEGER PRIMARY KEY, rank INTEGER NOT NULL, data TEXT NOT NULL, text TEXT);
                 CREATE INDEX clips_rank ON clips(rank);
                 CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta (key, value) VALUES ('next_id', '50');",
        )
        .unwrap();
        for (i, c) in clips.iter().enumerate() {
            conn.execute(
                "INSERT INTO clips (id, rank, data) VALUES (?1, ?2, ?3)",
                rusqlite::params![7 - i as i64, 10 - i as i64, c],
            )
            .unwrap();
        }
    }
    let s = Store::load_from(Some(dir.clone()));
    let _ = std::fs::remove_dir_all(&dir);

    let now = 1_798_761_600; // 2027-01-01 00:00 UTC
    let mut out = String::from("old data:\n");
    let st = &s.settings;
    out += &format!(
        "update_last_check={} shown={}\n",
        st.update_last_check,
        shown_date_seen_at(st.update_last_check, now)
    );
    // The store edition has no update check, so no such line (see `pinned_dates`).
    #[cfg(not(feature = "app-store"))]
    {
        out += &format!(
            "update due at {now}: {}\n",
            crate::update::due(st.check_updates, st.update_last_check, now)
        );
    }
    for x in &s.secrets {
        out += &format!(
            "secret {} created={} last_used={} shown={}\n",
            x.id,
            x.created,
            x.last_used,
            shown_date_seen_at(x.created, now)
        );
    }
    for c in &s.clips {
        out += &format!(
            "clip {} created={} first_copied={} last_used={} expires_at={:?} shown={} first={} day={} older than 30 days: {}\n",
            c.id,
            c.created,
            c.first_copied,
            c.last_used,
            c.expires_at,
            shown_date_seen_at(c.created, now),
            shown_date_seen_at(c.first_copied, now),
            shown_day(c.created),
            too_old(c, 30, now),
        );
    }
    out += &format!(
        "export: {}\n",
        String::from_utf8(s.history_export().unwrap())
            .unwrap()
            .replace('\n', " ")
    );
    let backup: serde_json::Value =
        serde_json::from_str(&crate::importer::backup_json(&s)).unwrap();
    out += &format!("backup: {}\n", backup["history"]);
    out
}

/// Run alone by `local_dates_are_pinned_in_every_zone`, with TZ set.
#[test]
#[ignore = "run by local_dates_are_pinned_in_every_zone with TZ set"]
fn local_dates_in_one_zone() {
    let zone =
        std::env::var("CLIPCRAFT_TEST_ZONE").expect("run by local_dates_are_pinned_in_every_zone");
    let got = local_dates_report();
    if std::env::var_os("CLIPCRAFT_TEST_PRINT").is_some() {
        println!("=== {zone}\n{got}===");
    }
    if zone != UNPINNED {
        assert_eq!(got, pinned_dates(&zone), "local dates in {zone}");
    }
}

/// For `local_dates_in_one_zone`: print only, compare nothing.
const UNPINNED: &str = "unpinned";

/// Runs `local_dates_in_one_zone` in its own process, with TZ set to `tz` (or unset), and
/// returns the dates it printed. The local zone is read once per process, hence the process.
fn dates_in_process(tz: Option<&str>, zone: &str) -> String {
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args([
        "--exact",
        "store::tests::local_dates_in_one_zone",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ])
    .env("CLIPCRAFT_TEST_ZONE", zone)
    .env("CLIPCRAFT_TEST_PRINT", "1");
    match tz {
        Some(tz) => cmd.env("TZ", tz),
        None => cmd.env_remove("TZ"),
    };
    let out = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    assert!(
        out.status.success() && text.contains("1 passed"),
        "TZ={tz:?}:\n{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let start = format!("=== {zone}\n");
    let i = text.find(&start).expect("dates printed") + start.len();
    text[i..i + text[i..].find("===\n").unwrap()].to_string()
}

/// #83: local dates (exports, {date}/{time}, "Today 20:37", "24 Nov 2026") and the dates
/// of a 0.4.3 data folder are the same as with chrono, in each zone, read from TZ the way
/// the app reads it.
#[test]
fn local_dates_are_pinned_in_every_zone() {
    for zone in PINNED_ZONES {
        assert!(!pinned_dates(zone).is_empty(), "{zone} is pinned");
        assert_eq!(dates_in_process(Some(zone), zone), pinned_dates(zone));
    }
}

/// #83: an empty TZ means UTC, and an invalid one falls back to the computer's own zone
/// (as with chrono) without a panic. Other spellings chrono accepted still work.
#[test]
fn local_zone_falls_back_like_chrono() {
    assert_eq!(dates_in_process(Some(""), UNPINNED), pinned_dates("UTC"));
    assert_eq!(
        dates_in_process(Some(":Europe/Berlin"), UNPINNED),
        pinned_dates("Europe/Berlin")
    );
    let own = dates_in_process(None, UNPINNED);
    for bad in ["Invalid/Zone", "garbage!!"] {
        let got = dates_in_process(Some(bad), UNPINNED);
        // Unix reads /etc/localtime again; Windows falls back to UTC (chrono ignored TZ there).
        if cfg!(unix) {
            assert_eq!(got, own, "TZ={bad}");
        } else {
            assert_eq!(got, pinned_dates("UTC"), "TZ={bad}");
        }
    }
}

/// #83: a corrupt time far outside any real one shows nothing rather than panicking. (chrono
/// showed years past 9999; jiff stops there.) Above i64::MAX wraps as it did with chrono.
#[test]
fn impossible_times_show_nothing() {
    let far = 300_000_000_000; // the year 11476
    assert_eq!(local_time(far), "");
    assert_eq!(shown_day(far), "");
    assert_eq!(shown_date_seen_at(far, 1_800_000_000), "");
    assert_eq!(shown_date_seen_at(1_800_000_000, far), "");
    assert_eq!(
        expand_placeholders_at("{date} {time} {clipboard}", Some("c"), far),
        "{date} {time} c"
    );
    let wrapped = local_time(u64::MAX); // -1 s: the last second of 1969 in UTC
    assert!(
        wrapped.starts_with("1969-12-31 ") || wrapped.starts_with("1970-01-01 "),
        "{wrapped}"
    );
}

const PINNED_ZONES: [&str; 4] = ["UTC", "Europe/Berlin", "America/Sao_Paulo", "Asia/Kolkata"];

/// The section of apps/clipcraft/src/testdata/local_dates.txt for `zone`.
fn pinned_dates(zone: &str) -> String {
    let all = include_str!("../../testdata/local_dates.txt").replace("\r\n", "\n");
    let start = format!("=== {zone}\n");
    let Some(i) = all.find(&start) else {
        return String::new();
    };
    let rest = &all[i + start.len()..];
    let text = rest[..rest.find("===\n").unwrap_or(rest.len())].to_string();
    #[cfg(feature = "app-store")]
    let text: String = text
        .split_inclusive('\n')
        .filter(|l| !l.starts_with("update due at "))
        .collect();
    text
}

#[test]
fn text_becomes_code_and_is_formatted() {
    let mut s = Store::empty(None);
    s.add_text("select a from t where b = 1".into());
    let id = s.clips[0].id;
    assert_eq!(s.clips[0].lang, None);
    // Turning it into code changes how it is shown, not the text.
    s.set_clip_lang(id, Some(crate::code::Lang::Sql));
    assert_eq!(s.clips[0].text(), Some("select a from t where b = 1"));
    assert!(s.format_clip(id).unwrap());
    assert_eq!(s.clips[0].text(), Some("SELECT a\nFROM t\nWHERE b = 1"));
    assert_eq!(s.clips[0].hash, hash_text("SELECT a\nFROM t\nWHERE b = 1"));
    assert!(!s.format_clip(id).unwrap()); // already tidy
    // Broken JSON is reported and the text is kept.
    s.add_text("{broken".into());
    let bad = s.clips[0].id;
    s.set_clip_lang(bad, Some(crate::code::Lang::Json));
    assert!(s.format_clip(bad).is_err());
    assert_eq!(s.clips[0].text(), Some("{broken"));
    // A snippet made from a code item keeps its language, and formats the same way.
    let sid = s.add_snippet_from_clip(id, None).unwrap();
    assert_eq!(s.snippet(sid).unwrap().1.lang, Some(crate::code::Lang::Sql));
    s.set_snippet_lang(sid, None);
    assert!(!s.format_snippet(sid).unwrap()); // plain text is never formatted
    // "Format when turning into code" and "mark copies as code".
    s.settings.code_format_on_convert = true;
    s.settings.code_auto_detect = true;
    s.add_text("{\"a\":1}".into());
    assert_eq!(s.clips[0].lang, Some(crate::code::Lang::Json));
    s.add_text("update t set a = 1".into());
    let u = s.clips[0].id;
    s.clips[0].lang = None;
    s.set_clip_lang(u, Some(crate::code::Lang::Sql));
    assert_eq!(s.clips[0].text(), Some("UPDATE t\nSET a = 1"));
    // Plain sentences and temporary items are left alone.
    s.add_text("Remember to water the plants".into());
    assert_eq!(s.clips[0].lang, None);
    // Items saved before this feature existed still load.
    let old: Clip =
        serde_json::from_str(r#"{"id":1,"data":{"Text":"x"},"hash":1,"created":1}"#).unwrap();
    assert_eq!(old.lang, None);
}

#[test]
fn detects_cards() {
    assert_eq!(
        detect_sensitive("4111 1111 1111 1111"),
        Some(Sensitive::Card)
    );
    assert_eq!(detect_sensitive("4111-1111-1111-1112"), None);
    assert_eq!(detect_sensitive("1234"), None);
}

#[test]
fn detects_passwords_and_keys() {
    assert_eq!(detect_sensitive("Tr0ub4dor&3x"), Some(Sensitive::Password));
    assert_eq!(detect_sensitive("hello world"), None);
    assert_eq!(detect_sensitive("https://example.com/a?b=C1"), None);
    assert_eq!(
        detect_sensitive("ghp_abcdefghijklmnop1234"),
        Some(Sensitive::SecretKey)
    );
    assert_eq!(detect_sensitive("someone@example.com"), None);
    assert_eq!(detect_sensitive("Vec::<u8>::new()"), None);
}

/// #219: a colour code mixes letters, digits and symbols like a password, and must not be
/// hidden as one; a password that merely starts like one still is.
#[test]
fn colour_codes_are_not_passwords() {
    for t in [
        "#3999d8cc",
        "#3999D8CC",
        "#4078FF80",
        "rgb(57,153,216)",
        "rgba(57,153,216,0.8)",
        "hsl(204,67%,54%)",
        "hsla(204,67%,54%,0.8)",
        "RGB(57 153 216 / 80%)",
    ] {
        assert_eq!(detect_sensitive(t), None, "{t}");
    }
    assert_eq!(detect_sensitive("#3999d8cc!"), Some(Sensitive::Password));
    assert_eq!(detect_sensitive("Tr0ub4dor&3x"), Some(Sensitive::Password));
}

/// Made-up values, built at run time so no secret scanner mistakes them for real ones.
fn fake(prefix: &str, unit: &str, n: usize) -> String {
    format!("{prefix}{}", unit.repeat(n))
}

#[test]
fn detects_more_secret_shapes() {
    let key = |t: &str| detect_sensitive(t) == Some(Sensitive::SecretKey);
    // Long hex: API keys, a wallet's private key.
    assert!(key(&fake("", "9F86D081", 6)), "48 capital hex");
    assert!(key(&fake("0x", "a1b2c3d4", 4)), "0x and 32 hex");
    assert!(key(&fake("0x", "9f86d081", 8)), "0x and 64 hex");
    // The same lengths (and 40) with a word that names a secret in front.
    for h in [
        fake("", "a1b2c3d4", 4),
        fake("", "a1b2c3d4", 5),
        fake("", "9f86d081", 8),
    ] {
        for t in [
            format!("key={h}"),
            format!("api_key={h}"),
            format!("SECRET: {h}"),
            format!("token {h}"),
            format!("client_secret=\"{h}\""),
            format!("name: x\npassword: {h}\n"),
        ] {
            assert!(key(&t), "{t}");
        }
    }
    // More token prefixes, also longer than 64 characters.
    for t in [
        fake("ghu_", "aB3d", 9),
        fake("ghr_", "aB3d", 9),
        fake("sk_test_", "aB3d", 6),
        fake("rk_test_", "aB3d", 6),
        fake("npm_", "aB3d", 9),
        fake("hf_", "aB3d", 9),
        fake("shpat_", "a1b2", 8),
        fake("xapp-1-", "A0B1-", 6),
        fake("xoxs-", "1234-", 6),
        fake("pypi-", "AgEIcHlwaS5vcmc_", 5),
        fake("SG.", "aB3d-", 4) + &fake(".", "aB3d", 11),
        fake("ASIA", "Q7X2", 4),
        fake("sk_test_", "aB3d", 30),
    ] {
        assert!(key(&t), "{t}");
    }
    // Passwords in links.
    assert!(key("postgres://app:Hunter2pw@db.internal:5432/app"));
    assert!(key("redis://:s3cretpw@localhost:6379"));
    assert!(key(
        "DATABASE_URL is mysql://root:pw123456@10.0.0.2/x, use it"
    ));
    // Headers and .env blocks.
    let bearer = fake("Bearer ", "aB3d", 8);
    assert!(key(&bearer));
    assert!(key(&format!("curl -H 'Authorization: {bearer}' https://x")));
    assert!(key("Authorization: Basic dXNlcjpwYXNzd29yZA=="));
    assert!(key("Authorization: Custom a1b2c3d4e5f6g7h8i9"));
    assert!(key("authorization: Token abcd1234"));
    assert!(key(&format!(
        "DEBUG=true\nPORT=8080\nSTRIPE_SECRET={}\n",
        fake("", "aB3d", 6)
    )));
    assert!(key("export GITHUB_TOKEN=\"abc123def456ghi\""));
    assert!(key("DB_PASSWORD = correct-horse-battery"));
    // A private key whatever the size, also inside other text.
    let pem = format!(
        "-----BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----",
        fake("", "MIIJKAIBAAKCAgEA", 400)
    );
    assert!(pem.len() > 4096);
    assert!(key(&pem));
    assert!(key(&format!(
        "apiVersion: v1\nclient-key-data: x\n{pem}\nusers: []"
    )));
    assert!(key(&format!(
        "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n{pem}"
    )));
}

#[test]
fn leaves_ordinary_text_alone() {
    let none = |t: &str| detect_sensitive(t).is_none();
    // A git commit (40 hex) is copied all the time and is not secret; short ones neither.
    assert!(none("e251072b5d1c0e7a8f3b9c2d4e6f8a0b1c3d5e7f"));
    assert!(none("e251072"));
    assert!(none(
        "Reverts e251072b5d1c0e7a8f3b9c2d4e6f8a0b1c3d5e7f, which broke the build"
    ));
    // MD5 and SHA-256 checksums, bare or as `shasum` prints them, in either case.
    let md5 = fake("", "d41d8cd9", 4);
    let sha = fake("", "9f86d081", 8);
    assert!(none(&md5));
    assert!(none(&sha));
    assert!(none(&sha.to_uppercase()));
    assert!(none(&format!("{sha}  clipcraft-0.9.0.dmg")));
    assert!(none(&format!("SHA-256: {sha}")));
    assert!(none(&format!("MD5 (file.zip) = {md5}")));
    assert!(none(&format!("{sha}  public-key.asc")));
    // False positives from the header and .env rules.
    assert!(none("Authorization: Missing credentials"));
    assert!(none("Authorization: Invalid credentials provided"));
    assert!(none("SECRET_NAME=my-app-secret"));
    assert!(none("export DB_PASSWORD_FILE=secrets/db-password-v2"));
    assert!(none("AWS_SECRET_ID=prod-db-credentials"));
    // UUIDs, numbers, words that only look like prefixes.
    assert!(none("123e4567-e89b-12d3-a456-426614174000"));
    assert!(none("12345678901234567890123456789012"));
    assert!(none("abcdefabcdefabcdefabcdefabcdefab"));
    assert!(none("hf_model_name_for_the_checkpoint"));
    assert!(none("ASIAN_FOOD_MARKET_LIST"));
    assert!(none("sk_test_helpers_module"));
    // Links without a password.
    assert!(none("https://github.com/MurilloMaia/clipcraft/pull/12"));
    assert!(none("ssh://git@github.com/MurilloMaia/clipcraft.git"));
    assert!(none("https://user@example.com/x"));
    assert!(none("https://example.com/a:b@c"));
    assert!(none("http://localhost:8080/login?next=/a@b"));
    // Prose and code that mention these words.
    assert!(none("The bearer of this letter is my friend."));
    assert!(none("Send the Authorization: header with your token."));
    assert!(none(
        "curl -H \"Authorization: Bearer $GITHUB_TOKEN\" https://x"
    ));
    assert!(none("Authorization: Bearer <token>"));
    assert!(none("let token = std::env::var(\"API_TOKEN\")?;"));
    // .env lines that are not secrets.
    assert!(none(
        "PATH=/usr/local/bin:/usr/bin\nDEBUG=true\nHOME=/home/me"
    ));
    assert!(none("API_TOKEN=${API_TOKEN}"));
    assert!(none("TOKEN_TTL=3600"));
    assert!(none("GOOGLE_APPLICATION_CREDENTIALS=/etc/app/creds.json"));
    assert!(none("TOKEN_URL=https://example.com/oauth/token"));
    assert!(none("SECRET=short"));
    // A certificate or public key is not a private key.
    assert!(none(
        "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----"
    ));
    assert!(none(
        "-----BEGIN PUBLIC KEY-----\nMIIB\n-----END PUBLIC KEY-----"
    ));
    assert!(none(
        &"Notes about PRIVATE KEY handling.\nAnd about -----BEGIN markers.\n".repeat(100)
    ));
}

/// Hiding from screen sharing is off by default and settings files from before it load.
#[test]
fn hide_from_capture_is_off_unless_chosen() {
    assert!(!Settings::default().hide_from_capture);
    let old: Settings = serde_json::from_str(r#"{"max_history":300}"#).expect("loads");
    assert!(!old.hide_from_capture);
    let on: Settings = serde_json::from_str(r#"{"hide_from_capture":true}"#).expect("loads");
    assert!(on.hide_from_capture);
}

/// The splash screen is on by default (owner's decision, #294): a new install and a
/// settings file from before it get it; one that turned it off keeps it off.
#[test]
fn show_splash_is_on_unless_turned_off() {
    assert!(Settings::default().show_splash);
    assert!(Settings::first_install(false).show_splash);
    let old: Settings = serde_json::from_str(r#"{"max_history":300}"#).expect("loads");
    assert!(old.show_splash);
    let off: Settings = serde_json::from_str(r#"{"show_splash":false}"#).expect("loads");
    assert!(!off.show_splash);
    let again = serde_json::to_string(&off).expect("saves");
    let back: Settings = serde_json::from_str(&again).expect("loads");
    assert!(!back.show_splash);
}

#[test]
fn expiry_removes_sensitive() {
    let mut s = Store::empty(None);
    s.settings.sensitive_ttl_secs = 0;
    assert!(s.add_text("4111 1111 1111 1111".into()));
    assert!(s.add_text("plain note".into()));
    assert!(s.expire(now_secs() + 1));
    assert_eq!(s.clips.len(), 1);
    assert_eq!(s.expired_hashes.len(), 1);
}

#[test]
fn trim_keeps_pinned() {
    let mut s = Store::empty(None);
    s.settings.max_history = 2;
    s.add_text("one".into());
    s.clips[0].pinned = true;
    s.add_text("two".into());
    s.add_text("three".into());
    s.add_text("four".into());
    assert_eq!(s.clips.len(), 3);
    assert!(s.clips.iter().any(|c| c.text() == Some("one")));
}

#[test]
fn trim_count_matches_trim() {
    let mut s = Store::empty(None);
    s.settings.max_history = 100;
    for i in 0..40 {
        s.add_text(format!("item {i}"));
    }
    s.clips[5].pinned = true;
    // 39 unpinned items: raising the limit, or keeping it, removes nothing.
    assert_eq!(s.trim_count(500), 0);
    assert_eq!(s.trim_count(39), 0);
    assert_eq!(s.trim_count(10), 29);
    // A limit of 0 is treated as 1, like `trim` does.
    assert_eq!(s.trim_count(0), 38);
    // Asking doesn't remove anything.
    assert_eq!(s.clips.len(), 40);
    s.settings.max_history = 10;
    s.trim();
    assert_eq!(s.clips.len(), 11); // 10 unpinned + the pinned one
    assert!(s.clips.iter().any(|c| c.pinned));
    assert_eq!(s.clips[0].text(), Some("item 39")); // the newest stay
    assert_eq!(s.trim_count(10), 0);
}

#[test]
fn age_count_matches_expire() {
    let mut s = Store::empty(None);
    let now = now_secs();
    for (i, days_ago) in [40u64, 10, 5, 2, 0].iter().enumerate() {
        s.add_text(format!("item {i}"));
        s.clips[0].created = now - days_ago * 86_400 - 60;
    }
    s.clips
        .iter_mut()
        .find(|c| c.text() == Some("item 0"))
        .unwrap()
        .pinned = true;
    assert_eq!(s.age_count(0, now), 0); // 0 days: keep everything
    assert_eq!(s.age_count(30, now), 0); // only the pinned one is that old
    assert_eq!(s.age_count(3, now), 2);
    assert_eq!(s.age_count(1, now), 3);
    assert_eq!(s.clips.len(), 5);
    s.settings.max_age_days = 3;
    assert!(s.expire(now));
    assert_eq!(s.clips.len(), 3);
    assert_eq!(s.age_count(3, now), 0);
}

#[test]
fn delete_gestures_are_off_for_new_settings_only() {
    // New settings, and settings files without these fields, have them off.
    let d = Settings::default();
    assert!(!d.alt_deletes);
    assert!(!d.shift_paste_deletes);
    let missing: Settings = serde_json::from_str(r#"{"max_history": 80}"#).unwrap();
    assert_eq!(missing.max_history, 80);
    assert!(!missing.alt_deletes);
    assert!(!missing.shift_paste_deletes);
    // A saved choice is kept.
    let on: Settings =
        serde_json::from_str(r#"{"alt_deletes": true, "shift_paste_deletes": true}"#).unwrap();
    assert!(on.alt_deletes && on.shift_paste_deletes);
    // A whole file saved by an older version (both on, the old default) loads with them on.
    let mut old = serde_json::to_value(Settings::default()).unwrap();
    old["alt_deletes"] = true.into();
    old["shift_paste_deletes"] = true.into();
    let old: Settings = serde_json::from_value(old).unwrap();
    assert!(old.alt_deletes && old.shift_paste_deletes);
    // And "off" round-trips.
    let back: Settings = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
    assert!(!back.alt_deletes && !back.shift_paste_deletes);
}

/// Found with the `settings_file` fuzz target's round-trip check: a number too large for
/// an f32 read as infinity, was saved as `null`, and the next start could read nothing of
/// settings.json (it was set aside, and every setting went back to its default).
#[test]
fn a_number_too_large_gets_its_default_and_the_file_saves_readable() {
    let st = Settings::from_file(
        br#"{"ui_scale": 1e39, "glow": -1e39, "glass": 0.5, "popup_last_pos": [1e39, 2.0],
                "max_history": 77}"#,
    )
    .unwrap();
    let d = Settings::default();
    assert_eq!((st.ui_scale, st.glow, st.glass), (d.ui_scale, d.glow, 0.5));
    assert_eq!(st.popup_last_pos, None);
    assert_eq!(st.max_history, 77, "the rest of the file is kept");
    let saved = serde_json::to_vec_pretty(&st).unwrap();
    let back = Settings::from_file(&saved).expect("what is saved reads back");
    assert_eq!(back.max_history, 77);
    let kept = Settings::from_file(br#"{"popup_last_pos": [10.5, 2.0]}"#).unwrap();
    assert_eq!(kept.popup_last_pos, Some((10.5, 2.0)));
}

/// #366: the person's in-app shortcut changes are one optional field, `keymap`. A file with
/// changes still reads in 0.4.4's `Settings` (which ignores the field: the file is not set
/// aside and every other setting loads); this build reads it back as it was written; a file
/// from before it has none, and one written with no changes has none either; a value of
/// another shape reads as no changes and does not set the file aside.
#[test]
fn a_keymap_in_settings_json_reads_in_older_and_newer_builds() {
    let mut st = Settings {
        max_history: 123,
        ..Settings::default()
    };
    let mut km = crate::keymap::build(&st);
    let os = crate::keymap::os();
    let pause = clipcraft_keymap::Chord::parse("Ctrl+Alt+J", os).unwrap();
    let change = km.set("window.pause", vec![pause]);
    crate::settings_ui::keymap_page::write_back(&mut st, &km, &change);
    let file = serde_json::to_vec_pretty(&st).unwrap();
    assert!(String::from_utf8_lossy(&file).contains("\"keymap\""));
    // Version 0.4.4 (and every build since, until this one) reads it, and its own fields
    // come out as they were.
    let old: Settings044 = serde_json::from_slice(&file).expect("an older build reads it");
    assert_eq!(old.max_history, 123);
    // This build reads it back and writes the same.
    let loaded = Settings::from_file(&file).expect("this build reads it");
    assert_eq!(loaded.keymap, st.keymap);
    assert_eq!(
        crate::keymap::build(&loaded).chords("window.pause"),
        [pause]
    );
    // A file from before it, and one with no changes: no `keymap` key.
    let before = Settings::from_file(br#"{"max_history": 5}"#).unwrap();
    assert!(before.keymap.is_empty());
    assert!(!String::from_utf8_lossy(&serde_json::to_vec(&before).unwrap()).contains("keymap"));
    assert!(
        !String::from_utf8_lossy(&serde_json::to_vec(&Settings::default()).unwrap())
            .contains("keymap")
    );
    // Another shape is no changes, and the file still loads.
    for odd in ["null", "3", "\"x\"", "[1, 2]", "{}"] {
        let text = format!(r#"{{"max_history": 5, "keymap": {odd}}}"#);
        let st = Settings::from_file(text.as_bytes()).expect("not set aside");
        assert_eq!(st.max_history, 5);
        assert!(st.keymap.is_empty(), "{odd}");
    }
}

/// A `settings.json` as ClipCraft 0.14.0 itself wrote it (its `Store::save`, run from the
/// 0.14.0 source: a history size of 124, four rules of the catalogue, and the tray mark
/// "ClipboardLines", which 0.15.0 no longer offers), opened by this build: nothing is set
/// aside, what the person chose is kept, every setting added since has its default (a pasted
/// snippet is kept in the history, the copy key is not pressed for `{selection}`, no key is
/// remapped), and the removed mark reads as the ClipCraft mark. What this build then writes
/// keeps the keys 0.14.0 reads, with the values it would read back.
#[test]
fn a_settings_file_written_by_0_14_0_loads_and_is_written_back_for_it() {
    const SETTINGS_0_14_0: &str = include_str!("../../testdata/settings-0.14.0.json");
    let dir = test_dir("settings-0.14.0");
    std::fs::write(dir.join("settings.json"), SETTINGS_0_14_0).unwrap();
    let mut s = Store::load_from(Some(dir.clone()));
    let aside = |dir: &std::path::Path| {
        std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains("unreadable"))
            .count()
    };
    assert_eq!(aside(&dir), 0, "nothing was set aside");
    assert_eq!(s.settings.max_history, 124);
    assert_eq!(s.settings.sensitive_rules.0.len(), 4);
    assert_eq!(s.settings.auto_backup.id, "0a1b2c3d");
    assert!(s.settings.auto_backup.home.is_empty(), "a 0.14.0 mark");
    assert!(s.settings.keep_pasted_snippets);
    assert!(!s.settings.snippet_selection_copy);
    assert!(s.settings.keymap.is_empty());
    assert_eq!(s.settings.tray_icon_mark, Some(TrayIconMark::AppMark));
    // This build saves; the keys 0.14.0 wrote are all still there, with its values for the
    // ones this build did not have to change.
    s.settings.max_history = 125;
    s.touch();
    s.save().unwrap();
    assert_eq!(aside(&dir), 0);
    let old: serde_json::Value = serde_json::from_str(SETTINGS_0_14_0).unwrap();
    let new: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
    for (key, was) in old.as_object().unwrap() {
        let now = new.get(key).unwrap_or_else(|| panic!("{key} is gone"));
        if !matches!(key.as_str(), "max_history" | "tray_icon_mark" | "tours") {
            assert_eq!(now, was, "{key}");
        }
    }
    assert_eq!(
        new["tray_icon_style"], "Clipboard",
        "what 0.14.0 falls back to"
    );
    assert!(
        new.get("keymap").is_none(),
        "left out until a key is changed"
    );
}

/// #366: a file with a keymap on disk is read by the store, not set aside, and what it holds
/// is what the keys answer to.
#[test]
fn a_settings_file_with_a_keymap_is_not_set_aside() {
    let dir = test_dir("keymap-file");
    let os = crate::keymap::os().storage_name();
    let text = format!(
        r#"{{"max_history": 77, "keymap": {{"{os}": {{"window.pause": ["Ctrl+Alt+J"], "later.action": ["F9"]}}}}}}"#
    );
    std::fs::write(dir.join("settings.json"), text).unwrap();
    let s = Store::load_from(Some(dir.clone()));
    assert_eq!(s.settings.max_history, 77);
    assert!(!s.settings.keymap.is_empty());
    let aside: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("unreadable"))
        .collect();
    assert!(aside.is_empty(), "nothing was set aside");
    // An entry of a later version stays in the file when this build saves.
    let km = crate::keymap::build(&s.settings);
    let written = km.to_file(&s.settings.keymap);
    assert!(
        serde_json::to_string(&written)
            .unwrap()
            .contains("later.action")
    );
}

/// #364: the notice defaults to the system's, an older file reads as the default, a choice
/// this build doesn't know (a later version's) reads as the default too and doesn't set the
/// file aside, and the default is left out of the file so an older build sees nothing new.
#[test]
fn the_temporary_notice_setting_reads_leniently_and_defaults_to_the_system() {
    use clipcraft_model::TemporaryNotice as N;
    assert_eq!(Settings::default().temporary_notice, N::System);
    let old = Settings::from_file(br#"{"max_history": 77}"#).unwrap();
    assert_eq!(old.temporary_notice, N::System, "a file from before it");
    for (stored, want) in [("Off", N::Off), ("InApp", N::InApp), ("System", N::System)] {
        let file = format!(r#"{{"temporary_notice":"{stored}","max_history":9}}"#);
        let st = Settings::from_file(file.as_bytes()).unwrap();
        assert_eq!((st.temporary_notice, st.max_history), (want, 9));
    }
    for odd in [r#""Banner""#, "7", "null", r#"{"a":1}"#] {
        let file = format!(r#"{{"temporary_notice":{odd},"max_history":9}}"#);
        let st = Settings::from_file(file.as_bytes()).expect("not set aside");
        assert_eq!((st.temporary_notice, st.max_history), (N::System, 9));
    }
    let text = |n: N| {
        let st = Settings {
            temporary_notice: n,
            ..Settings::default()
        };
        String::from_utf8(serde_json::to_vec(&st).unwrap()).unwrap()
    };
    assert!(
        !text(N::System).contains("temporary_notice"),
        "left out at its default"
    );
    assert!(text(N::Off).contains(r#""temporary_notice":"Off""#));
}

#[test]
fn secrets_round_trip_in_memory() {
    let mut s = Store::empty(None);
    let id = s.add_secret("  Wi-Fi  ", "hunter2!").unwrap();
    assert_eq!(s.secrets[0].name, "Wi-Fi");
    assert_eq!(s.use_secret(id).unwrap(), "hunter2!");
    assert_eq!(s.secrets[0].uses, 1);
    s.delete_secret(id).unwrap();
    assert!(s.secrets.is_empty());
    assert!(s.vault.get(id).is_err());
}

#[test]
fn change_secret_value_keeps_name_pin_and_history_entry() {
    let mut s = Store::empty(None);
    let id = s.add_secret("Wi-Fi at home", "old-pass-1").unwrap();
    s.use_secret(id).unwrap();
    s.set_secret_pinned(id, true);
    let (created, uses) = (s.secrets[0].created, s.secrets[0].uses);
    let entry = s
        .clips
        .iter()
        .find(|c| c.secret_id() == Some(id))
        .map(|c| c.id);
    let old_fp = s.secrets[0].fp_mac.clone();

    s.change_secret_value(id, "new-pass-2").unwrap();
    assert_eq!(s.vault.get(id).unwrap(), "new-pass-2");
    assert_eq!(s.secrets.len(), 1);
    assert_eq!(s.secrets[0].id, id);
    assert_eq!(s.secrets[0].name, "Wi-Fi at home");
    assert_eq!((s.secrets[0].created, s.secrets[0].uses), (created, uses));
    assert_ne!(
        s.secrets[0].fp_mac, old_fp,
        "the fingerprint follows the new value"
    );
    assert!(s.secret_pinned(id), "the pin in the history stays");
    assert_eq!(
        s.clips
            .iter()
            .find(|c| c.secret_id() == Some(id))
            .map(|c| c.id),
        entry,
        "same history entry"
    );
    // Copies of the new value are recognized as this secret; the old value no longer is.
    assert_eq!(s.secret_for_text("new-pass-2"), Some(id));
    assert_eq!(s.secret_for_text("old-pass-1"), None);
}

#[test]
fn change_secret_value_absorbs_plain_copies_of_the_new_value() {
    let mut s = Store::empty(None);
    let id = s.add_secret("Token", "first").unwrap();
    s.add_text("ghp_second_value_123".into());
    s.change_secret_value(id, "ghp_second_value_123").unwrap();
    assert!(
        s.clips
            .iter()
            .all(|c| c.text() != Some("ghp_second_value_123"))
    );
    assert_eq!(
        s.clips.iter().filter(|c| c.secret_id() == Some(id)).count(),
        1
    );
}

#[test]
fn change_secret_value_refuses_unknown_or_empty() {
    let mut s = Store::empty(None);
    let id = s.add_secret("PIN", "1234").unwrap();
    assert!(s.change_secret_value(id + 100, "x").is_err());
    assert!(
        s.vault.get(id + 100).is_err(),
        "nothing written for an unknown id"
    );
    assert!(s.change_secret_value(id, "").is_err());
    assert_eq!(s.vault.get(id).unwrap(), "1234");
}

#[test]
fn secrets_show_in_history_by_reference() {
    let mut s = Store::empty(None);
    s.add_text("Tr0ub4dor&3x!".into());
    let clip = s.clips[0].id;
    let id = s.add_secret("Email", "Tr0ub4dor&3x!").unwrap();
    s.convert_to_secret_ref(clip, id);
    assert_eq!(s.clips[0].secret_id(), Some(id));
    assert!(s.clips[0].text().is_none());
    s.add_text("note".into());
    s.use_secret(id).unwrap();
    assert_eq!(
        s.clips[0].secret_id(),
        Some(id),
        "used secret moves to the top"
    );
    assert_eq!(
        s.clips.iter().filter(|c| c.secret_id().is_some()).count(),
        1
    );
    s.delete_secret(id).unwrap();
    assert!(s.clips.iter().all(|c| c.secret_id().is_none()));
}

#[test]
fn copies_of_a_secret_show_as_its_name() {
    let mut s = Store::empty(None);
    s.add_text("26091137965285410555964300000003316560000037000".into());
    s.add_text("note".into());
    let id = s
        .add_secret("boleto", "26091137965285410555964300000003316560000037000")
        .unwrap();
    // The plain copy was replaced in place by the name-only entry.
    assert!(
        s.clips
            .iter()
            .all(|c| c.text() != Some("26091137965285410555964300000003316560000037000"))
    );
    assert_eq!(
        s.clips.iter().filter(|c| c.secret_id() == Some(id)).count(),
        1
    );
    // Copying it again later moves the padlock entry to the top instead of adding plain text.
    s.add_text(" 26091137965285410555964300000003316560000037000\n".into());
    assert_eq!(s.clips[0].secret_id(), Some(id));
    assert!(
        s.clips
            .iter()
            .all(|c| c.text().is_none_or(|t| !t.contains("2609113796")))
    );
}

#[test]
fn older_secrets_get_fingerprints_and_tidy_history() {
    let mut s = Store::empty(None);
    let id = s.add_secret("boleto", "12345 67890").unwrap();
    // Simulate a secret saved by an older version (no fingerprint) and a plain copy.
    s.secrets[0].clear_fingerprint();
    s.clips.clear();
    s.add_text("12345 67890".into());
    // Starting up doesn't read the vault, so the plain copy stays until the secret is used…
    s.init_fingerprints();
    assert!(s.clips[0].text().is_some());
    // …and the first use fills the fingerprint and tidies the history.
    s.read_secret(id).unwrap();
    assert_eq!(s.clips.len(), 1);
    assert_eq!(s.clips[0].secret_id(), Some(id));
}

#[test]
fn pin_secret_and_name_picture() {
    let mut s = Store::empty(None);
    let id = s.add_secret("boleto", "123").unwrap();
    for i in 0..5 {
        s.add_text(format!("note {i}"));
    }
    s.settings.max_history = 2;
    s.set_secret_pinned(id, true);
    s.add_text("more".into());
    s.trim();
    assert!(s.secret_pinned(id), "pinned secret survives trimming");
    s.add_image(2, 1, vec![0; 8], 99);
    let pic = s.clips[0].id;
    assert_eq!(s.clips[0].display_name().unwrap(), "Picture 2 × 1");
    s.rename_clip(pic, "  Logo  ");
    assert_eq!(s.clips[0].display_name().unwrap(), "Logo");
    s.rename_clip(pic, "");
    assert_eq!(s.clips[0].display_name().unwrap(), "Picture 2 × 1");
}

#[test]
fn duplicates_sorting_and_confidential() {
    let mut s = Store::empty(None);
    s.add_text("a".into());
    s.add_text("b".into());
    s.settings.save_duplicates = false;
    assert!(!s.add_text("a".into()));
    assert_eq!(s.clips[0].text(), Some("b"));
    s.settings.save_duplicates = true;
    s.settings.replace_duplicate = true;
    s.add_text("a".into());
    assert_eq!(s.clips[0].text(), Some("a"));
    s.clips[1].uses = 5;
    s.settings.sort_by = SortBy::MostUsed;
    assert_eq!(s.ordered()[0].text(), Some("b"));
    // Text marked confidential by its app becomes temporary.
    assert!(s.add_text_marked("plain words".into(), true));
    assert!(s.clips[0].expires_at.is_some());
    s.settings.confidential = ConfidentialAction::Ignore;
    assert!(!s.add_text_marked("other words".into(), true));
}

/// #233: a script's `copy --temporary` is kept hidden and temporary whatever "Confidential
/// copies" says, and left out when saving is paused or the text is excluded.
#[test]
fn a_temporary_text_is_hidden_and_expires_whatever_confidential_copies_says() {
    for action in [
        ConfidentialAction::Temporary,
        ConfidentialAction::Ignore,
        ConfidentialAction::Record,
    ] {
        let mut s = Store::empty(None);
        s.settings.confidential = action;
        s.settings.sensitive_ttl_secs = 60;
        assert!(
            s.add_temporary_text("hunter2 for the build".into()),
            "{action:?}"
        );
        let c = &s.clips[0];
        assert!(c.sensitive.is_some(), "{action:?}: hidden");
        assert!(
            c.expires_at.is_some_and(|t| t > now_secs()),
            "{action:?}: temporary"
        );
        assert!(!c.pinned);
    }
    let mut s = Store::empty(None);
    s.paused = true;
    assert!(!s.add_temporary_text("not while paused".into()));
    s.paused = false;
    s.settings.save_text = false;
    assert!(!s.add_temporary_text("text is off".into()));
    s.settings.save_text = true;
    s.settings.add_dont_save_pattern("^private ");
    assert!(!s.add_temporary_text("private thing".into()));
    assert!(!s.add_temporary_text("   ".into()));
    assert!(s.clips.is_empty());
}

#[test]
fn a_temporary_text_that_is_already_there_is_refreshed_or_left_alone() {
    let mut s = Store::empty(None);
    s.add_text("plain words".into());
    // An ordinary item stays ordinary: it is not hidden behind the person's back.
    assert!(!s.add_temporary_text("plain words".into()));
    assert!(s.clips[0].sensitive.is_none() && s.clips.len() == 1);
    assert!(s.add_temporary_text("a token".into()));
    s.add_text("newer words".into());
    s.clips
        .iter_mut()
        .find(|c| c.text() == Some("a token"))
        .unwrap()
        .expires_at = Some(1);
    assert!(s.add_temporary_text("a token".into()));
    assert_eq!(s.clips.len(), 3);
    assert_eq!(s.clips[0].text(), Some("a token"));
    assert!(s.clips[0].expires_at.is_some_and(|t| t > now_secs()));
}

#[test]
fn periodic_clear_keeps_pinned() {
    let mut s = Store::empty(None);
    s.settings.clear_every = ClearEvery::Hour;
    s.add_text("keep".into());
    s.clips[0].pinned = true;
    s.add_text("drop".into());
    assert!(!s.auto_clear_due(1000));
    assert!(s.auto_clear_due(1000 + 3600));
    assert_eq!(s.clips.len(), 1);
    assert!(s.clips[0].pinned);
}

#[test]
fn excluded_apps_match_by_id_or_name() {
    let mut s = Store::empty(None);
    s.settings.excluded_apps.push(AppRef {
        name: "Tor Browser".into(),
        ..Default::default()
    });
    assert!(s.is_excluded(&AppRef {
        name: "tor browser".into(),
        id: "org.x".into(),
        ..Default::default()
    }));
    assert!(!s.is_excluded(&AppRef {
        name: "Safari".into(),
        id: "com.apple.Safari".into(),
        ..Default::default()
    }));
}

#[test]
fn ignore_rules_and_copy_counts() {
    let mut s = Store::empty(None);
    s.settings.add_dont_save_pattern(r"^\d{6}$");
    assert!(!s.add_text("123456".into()), "six-digit code is ignored");
    assert!(s.add_text("1234567".into()));
    s.add_text("hello".into());
    s.add_text("hello".into());
    let c = s.clips.iter().find(|c| c.text() == Some("hello")).unwrap();
    assert_eq!(c.copies, 2);
    // Allow-list mode: only listed apps count as "not excluded".
    let notes = AppRef {
        name: "Notes".into(),
        ..Default::default()
    };
    let other = AppRef {
        name: "Other".into(),
        ..Default::default()
    };
    s.settings.excluded_apps.push(notes.clone());
    assert!(s.is_excluded(&notes) && !s.is_excluded(&other));
    s.settings.exclude_all_except = true;
    assert!(!s.is_excluded(&notes) && s.is_excluded(&other));
}

#[test]
fn excluded_apps_caught_even_when_not_in_front() {
    let mut s = Store::empty(None);
    let onepw = AppRef {
        name: "1Password".into(),
        id: "com.1password.1password".into(),
        ..Default::default()
    };
    s.settings.excluded_apps.push(onepw.clone());
    let safari = AppRef {
        name: "Safari".into(),
        id: "com.apple.Safari".into(),
        ..Default::default()
    };
    let types = |v: &[&str]| {
        v.iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
    };
    // In front: ignored.
    assert!(s.excluded_copy(Some(&onepw), None, &[]).is_some());
    // Copied from its quick-access panel while Safari stayed in front: caught by its clipboard type.
    assert!(
        s.excluded_copy(
            Some(&safari),
            None,
            &types(&["public.utf8-plain-text", "com.agilebits.onepassword"])
        )
        .is_some()
    );
    // Switched to Safari right after copying: caught by the app in front just before.
    assert!(s.excluded_copy(Some(&safari), Some(&onepw), &[]).is_some());
    // A helper process of the app.
    let helper = AppRef {
        name: "1Password Helper".into(),
        id: "com.1password.1password.helper".into(),
        ..Default::default()
    };
    assert!(s.excluded_copy(Some(&helper), None, &[]).is_some());
    // Ordinary copy in Safari: saved.
    assert!(
        s.excluded_copy(
            Some(&safari),
            Some(&safari),
            &types(&["public.utf8-plain-text", "public.html"])
        )
        .is_none()
    );
    // Allow-list mode flips it.
    s.settings.exclude_all_except = true;
    assert!(s.excluded_copy(Some(&safari), Some(&safari), &[]).is_some());
    assert!(s.excluded_copy(Some(&onepw), None, &[]).is_none());
}

#[test]
fn history_items_become_snippets() {
    let mut s = Store::empty(None);
    s.add_text("Hello there\nsecond line".into());
    let text_clip = s.clips[0].id;
    s.add_image(2, 1, vec![9; 8], 77);
    let img_clip = s.clips[0].id;
    s.add_text("4111 1111 1111 1111".into());
    let card = s.clips[0].id;
    // No folder yet: one is made.
    let a = s.add_snippet_from_clip(text_clip, None).unwrap();
    assert_eq!(s.folders.len(), 1);
    let folder = s.folders[0].id;
    let b = s.add_snippet_from_clip(img_clip, Some(folder)).unwrap();
    assert!(
        s.add_snippet_from_clip(card, Some(folder)).is_none(),
        "temporary items can't be snippets"
    );
    let (_, sa) = s.snippet(a).unwrap();
    assert_eq!(sa.title, "Hello there");
    assert_eq!(sa.content, "Hello there\nsecond line");
    let (_, sb) = s.snippet(b).unwrap();
    assert_eq!(sb.image, Some((2, 1)));
    // The picture belongs to the snippet now, even if the history item goes away.
    s.remove(img_clip);
    assert!(s.image(b).is_some());
    s.remove_snippet(b);
    assert!(s.snippet(b).is_none());
    assert_eq!(s.folders[0].snippets.len(), 1);
}

/// The `Settings` of ClipCraft 0.4.4 (a65950a, the release before Slate), field by field and
/// with its serde attributes: the shape an older build reads a new settings.json into.
#[derive(serde::Deserialize)]
#[allow(dead_code, reason = "only deserialized: the fields are never read")]
struct Settings044 {
    pub max_history: usize,
    pub group_size: usize,
    pub title_length: usize,
    pub reorder_after_use: bool,
    pub hide_after_use: bool,
    pub auto_paste: bool,
    pub save_text: bool,
    pub save_images: bool,
    pub max_age_days: u32,
    pub max_age_days_last: u32,
    pub detect_sensitive: bool,
    pub sensitive_action: SensitiveAction,
    pub sensitive_ttl_secs: u32,
    pub clear_clipboard_on_expire: bool,
    pub mask_sensitive: bool,
    pub theme: ThemeChoice,
    pub hotkey_history: String,
    pub hotkey_snippets: String,
    pub show_numbers: bool,
    #[serde(default)] // missing in old files -> 0, so they get upgraded
    pub settings_rev: u32,
    pub show_tray: bool,
    pub close_to_tray: bool,
    pub start_in_tray: bool,
    pub hide_dock_in_tray: bool,
    pub close_hint_shown: bool,
    pub tray_inline: usize,
    pub tray_show_snippets: bool,
    pub launch_at_login: bool,
    pub sort_by: SortBy,
    pub clear_on_quit: bool,
    pub clear_every: ClearEvery,
    pub last_auto_clear: u64,
    pub tray_icon_style: TrayIconStyle,
    pub save_duplicates: bool,
    pub replace_duplicate: bool,
    pub tray_show_icons: bool,
    pub numbers_from_zero: bool,
    pub tray_number_shortcuts: bool,
    pub snippets_above_history: bool,
    pub tray_clear_item: bool,
    pub confirm_clear: bool,
    pub tray_show_images: bool,
    pub tray_image_w: u32,
    pub tray_image_h: u32,
    pub tray_color_preview: bool,
    pub confidential: ConfidentialAction,
    pub ignore_remote: bool,
    pub excluded_apps: Vec<AppRef>,
    pub hotkey_secrets: String,
    pub hotkey_clear: String,
    pub hotkey_settings: String,
    pub alt_deletes: bool,
    pub shift_paste_deletes: bool,
    pub reduce_motion: bool,
    pub open_mode: OpenMode,
    pub popup_position: PopupPosition,
    pub popup_last_pos: Option<(f32, f32)>,
    pub search_mode: SearchMode,
    pub highlight: Highlight,
    pub popup_preview: bool,
    pub popup_show_search: bool,
    pub popup_show_footer: bool,
    pub popup_app_icons: bool,
    pub popup_color_swatch: bool,
    pub popup_image_height: u32,
    pub exclude_all_except: bool,
    pub ignore_patterns: Vec<String>,
    pub clear_system_clipboard: bool,
    pub accent: crate::theme::Accent,
    pub glow: f32,
    pub glass: f32,
    pub backdrop: crate::theme::Backdrop,
    pub density: crate::theme::Density,
    pub ui_scale: f32,
    pub emoji_icons: bool,
    pub tab_icons: bool,
    pub mono_previews: bool,
    pub language: crate::i18n::Language,
    pub shortcut_badges: bool,
    pub shortcut_card: bool,
    pub code_auto_detect: bool,
    pub code_default_lang: Option<crate::code::Lang>,
    pub code_indent: usize,
    pub code_format_on_convert: bool,
    pub popup_desc_secs: u32,
    pub check_updates: bool,
    pub update_last_check: u64,
    pub update_known: Option<clipcraft_model::update::Release>,
}

/// Slate §3.5 test 5: a settings.json written by this version (with `color_theme`, here for
/// each theme card) reads without error in 0.4.4, which ignores the unknown field, and its
/// `theme` is the card's base, so the older build shows the matching Light or Dark look.
#[test]
fn older_builds_can_read_a_new_file() {
    use crate::settings_ui::ThemeCard;
    for card in ThemeCard::ALL {
        let mut st = Settings::default();
        card.apply(&mut st);
        let file = serde_json::to_vec_pretty(&st).unwrap();
        assert!(String::from_utf8_lossy(&file).contains("\"color_theme\""));
        let old: Settings044 = serde_json::from_slice(&file)
            .unwrap_or_else(|e| panic!("{card:?}: 0.4.4 can't read it: {e}"));
        match card.fields().1.base_dark() {
            Some(true) => assert_eq!(old.theme, ThemeChoice::Dark, "{card:?}"),
            Some(false) => assert_eq!(old.theme, ThemeChoice::Light, "{card:?}"),
            None => assert_eq!(old.theme, st.theme, "{card:?}"),
        }
        assert_eq!((old.accent, old.max_history), (st.accent, st.max_history));
    }
}

/// The two system defaults the app passes: the monochrome ClipCraft mark on macOS, the
/// colour icon on Windows and Linux. The model takes either, so both are tested here
/// whichever system runs the tests.
const DEFAULTS: [TrayIconMark; 2] = [TrayIconMark::AppMark, TrayIconMark::AppIcon];

/// New icon marks are stored in an optional extension field. A previous release ignores that
/// key and still sees one of the three historical values in `tray_icon_style`, whichever
/// system default wrote the file.
#[test]
fn older_builds_can_read_every_new_tray_mark() {
    for default in DEFAULTS {
        for mark in TrayIconMark::ALL {
            let mut settings = Settings::default();
            settings.set_tray_icon_mark(mark, default);
            let file = serde_json::to_vec_pretty(&settings).unwrap();
            let old: Settings044 = serde_json::from_slice(&file).unwrap_or_else(|error| {
                panic!("{mark:?}: previous release can't read it: {error}")
            });
            assert_eq!(
                old.tray_icon_style,
                mark.legacy_style(),
                "previous release sees a known style for {mark:?}"
            );
            assert_eq!(old.max_history, settings.max_history);
            let loaded = Settings::from_file(&file)
                .unwrap_or_else(|| panic!("{mark:?}: this build could not reopen its settings"));
            // The same system reads back what it wrote.
            assert_eq!(
                loaded.effective_tray_icon_mark(default),
                mark,
                "{default:?}"
            );
        }
    }
}

/// The default follows the system: a fresh `Settings`, and a file from before the colour
/// icon that only says `"tray_icon_style": "Clipboard"` (or nothing), show the mark the
/// app passes. Nothing is stored for it.
#[test]
fn the_default_tray_mark_follows_the_system() {
    for default in DEFAULTS {
        assert_eq!(
            Settings::default().effective_tray_icon_mark(default),
            default
        );
        for file in [
            r#"{"max_history":321,"tray_icon_style":"Clipboard"}"#,
            r#"{"max_history":321}"#,
        ] {
            let settings = Settings::from_file(file.as_bytes()).unwrap();
            assert_eq!(settings.effective_tray_icon_mark(default), default);
        }
        // A file that chose another style keeps it on every system.
        let file = r#"{"max_history":321,"tray_icon_style":"Stack"}"#;
        let settings = Settings::from_file(file.as_bytes()).unwrap();
        assert_eq!(
            settings.effective_tray_icon_mark(default),
            TrayIconMark::Stack
        );
    }
    assert_eq!(Settings::default().tray_icon_mark, None, "nothing stored");
    // Both ClipCraft icons come first in the picker: colour, then monochrome.
    assert_eq!(
        &TrayIconMark::ALL[..2],
        &[TrayIconMark::AppIcon, TrayIconMark::AppMark]
    );
    assert_eq!(
        TrayIconMark::AppMark.legacy_style(),
        TrayIconStyle::Clipboard
    );
    // The app passes the right one for this system.
    assert_eq!(
        crate::tray::default_mark(),
        if cfg!(target_os = "macos") {
            TrayIconMark::AppMark
        } else {
            TrayIconMark::AppIcon
        }
    );
}

/// A choice that differs from the system default is stored explicitly, so it survives a
/// save and a load on that system; the default itself and the two styles older releases
/// know (Stack, Bookmark) need no extension. Storing the colour icon on macOS and the
/// monochrome mark elsewhere round-trips, and an older release reads `Clipboard`.
#[test]
fn a_choice_other_than_the_system_default_is_stored_and_kept() {
    for (default, other) in [
        (TrayIconMark::AppMark, TrayIconMark::AppIcon),
        (TrayIconMark::AppIcon, TrayIconMark::AppMark),
    ] {
        for mark in [other, TrayIconMark::AppMarkTile] {
            let mut settings = Settings::default();
            settings.set_tray_icon_mark(mark, default);
            assert_eq!(
                settings.tray_icon_mark,
                Some(mark),
                "{mark:?} on {default:?}"
            );
            let file = serde_json::to_vec_pretty(&settings).unwrap();
            let loaded = Settings::from_file(&file).unwrap();
            assert_eq!(loaded.effective_tray_icon_mark(default), mark);
            let old: Settings044 = serde_json::from_slice(&file).unwrap();
            assert_eq!(old.tray_icon_style, TrayIconStyle::Clipboard);

            // A previous release that saves the file again drops the key it does not
            // know; the file then reads as the system default, never as unreadable.
            let mut value: serde_json::Value = serde_json::from_slice(&file).unwrap();
            assert!(
                value
                    .as_object_mut()
                    .unwrap()
                    .remove("tray_icon_mark")
                    .is_some()
            );
            let again = Settings::from_file(&serde_json::to_vec(&value).unwrap()).unwrap();
            assert_eq!(again.effective_tray_icon_mark(default), default);

            // Choosing the default again drops the extension.
            let mut back = loaded;
            back.set_tray_icon_mark(default, default);
            assert_eq!(back.tray_icon_mark, None);
            let file = serde_json::to_vec(&back).unwrap();
            assert_eq!(
                Settings::from_file(&file)
                    .unwrap()
                    .effective_tray_icon_mark(default),
                default
            );
        }
        for mark in [TrayIconMark::Stack, TrayIconMark::Bookmark] {
            let mut settings = Settings::default();
            settings.set_tray_icon_mark(mark, default);
            assert_eq!(settings.tray_icon_mark, None, "{mark:?} needs no extension");
        }
    }
}

/// A file written on one system opens on the other: the choice that was the default where
/// it was saved (nothing stored) becomes the other system's default, and an explicit
/// choice is kept. Nothing makes the file unreadable either way.
#[test]
fn a_settings_file_moves_between_systems() {
    let (mac, other) = (TrayIconMark::AppMark, TrayIconMark::AppIcon);
    // Saved on macOS with its default, opened elsewhere: the default there.
    let mut on_mac = Settings::default();
    on_mac.set_tray_icon_mark(mac, mac);
    let file = serde_json::to_vec(&on_mac).unwrap();
    let opened = Settings::from_file(&file).unwrap();
    assert_eq!(opened.effective_tray_icon_mark(other), other);
    // Saved on macOS with the colour icon chosen: kept elsewhere (the default there).
    on_mac.set_tray_icon_mark(TrayIconMark::AppIcon, mac);
    let file = serde_json::to_vec(&on_mac).unwrap();
    assert_eq!(
        Settings::from_file(&file)
            .unwrap()
            .effective_tray_icon_mark(other),
        TrayIconMark::AppIcon
    );
    // Saved elsewhere with the monochrome mark chosen: kept on macOS.
    let mut elsewhere = Settings::default();
    elsewhere.set_tray_icon_mark(TrayIconMark::AppMark, other);
    let file = serde_json::to_vec(&elsewhere).unwrap();
    assert_eq!(
        Settings::from_file(&file)
            .unwrap()
            .effective_tray_icon_mark(mac),
        TrayIconMark::AppMark
    );
    let old: Settings044 = serde_json::from_slice(&file).unwrap();
    assert_eq!(old.tray_icon_style, TrayIconStyle::Clipboard);
}

/// A file written by a previous release keeps the user's choice: its three styles open as
/// themselves, and `Clipboard` (the old default) as the system's default now.
#[test]
fn a_previous_releases_tray_choice_is_kept() {
    for default in DEFAULTS {
        for (style, want) in [
            ("Stack", TrayIconMark::Stack),
            ("Bookmark", TrayIconMark::Bookmark),
            ("Clipboard", default),
        ] {
            let file = format!(r#"{{"max_history":321,"tray_icon_style":"{style}"}}"#);
            let settings = Settings::from_file(file.as_bytes()).unwrap();
            assert_eq!(settings.effective_tray_icon_mark(default), want, "{style}");
            // Saved again by this build, a previous release still reads the same style.
            let saved = serde_json::to_vec(&settings).unwrap();
            let old: Settings044 = serde_json::from_slice(&saved).unwrap();
            assert_eq!(old.tray_icon_style, want.legacy_style(), "{style}");
        }
    }
}

#[test]
fn unknown_tray_marks_fall_back_without_dropping_other_settings() {
    for default in DEFAULTS {
        for bad in [r#""Ocean""#, "3", "null", r#"{"name":"Ocean"}"#] {
            let file = format!(r#"{{"max_history":321,"tray_icon_style":{bad}}}"#);
            let settings = Settings::from_file(file.as_bytes())
                .unwrap_or_else(|| panic!("unknown legacy mark {bad} dropped the settings file"));
            assert_eq!(settings.tray_icon_style, TrayIconStyle::Clipboard);
            assert_eq!(settings.effective_tray_icon_mark(default), default);
            assert_eq!(settings.max_history, 321);
        }

        // A later version's mark that this build does not know: the legacy style it wrote
        // beside it (its nearest known style) is kept and shown, and the rest of the file too.
        for (style, mark) in [
            ("Clipboard", default),
            ("Stack", TrayIconMark::Stack),
            ("Bookmark", TrayIconMark::Bookmark),
        ] {
            for unknown in [r#""Ocean""#, "7", r#"{"name":"Ocean"}"#, "null"] {
                let file = format!(
                    r#"{{"max_history":321,"tray_icon_style":"{style}","tray_icon_mark":{unknown}}}"#
                );
                let settings = Settings::from_file(file.as_bytes())
                    .unwrap_or_else(|| panic!("unknown mark {unknown} dropped the settings file"));
                assert_eq!(settings.tray_icon_mark, None, "{style} + {unknown}");
                assert_eq!(settings.tray_icon_style, mark.legacy_style());
                assert_eq!(
                    settings.effective_tray_icon_mark(default),
                    mark,
                    "{style} + {unknown}"
                );
                assert_eq!(settings.max_history, 321);
                // Saved again, it stays readable by a previous release.
                let saved = serde_json::to_vec(&settings).unwrap();
                let old: Settings044 = serde_json::from_slice(&saved).unwrap();
                assert_eq!(old.tray_icon_style, mark.legacy_style());
            }
        }
    }
}

/// Slate §3.5 test 4: an unknown colour theme (a later version's "Ocean") or a value of the
/// wrong type reads as Default and keeps the rest of the file, where it used to reset all.
#[test]
fn unknown_color_theme_keeps_the_other_settings() {
    use crate::theme::{Accent, ColorTheme};
    for bad in [
        r#""Ocean""#,
        "5",
        "null",
        r#"{"name":"Ocean"}"#,
        r#"["Sepia"]"#,
    ] {
        let file = format!(
            r#"{{"max_history":300,"theme":"Light","accent":"Rose","glow":1.5,"color_theme":{bad}}}"#
        );
        let st = Settings::from_file(file.as_bytes())
            .unwrap_or_else(|| panic!("{bad}: the whole file was dropped"));
        assert_eq!(st.color_theme, ColorTheme::Default, "{bad}");
        assert_eq!(
            (st.max_history, st.theme, st.accent, st.glow),
            (300, ThemeChoice::Light, Accent::Rose, 1.5),
            "{bad}"
        );
    }
    // Each known name reads as itself and is written back under the same name.
    for (name, want) in [
        ("Default", ColorTheme::Default),
        ("Midnight", ColorTheme::Midnight),
        ("Sepia", ColorTheme::Sepia),
        ("Forest", ColorTheme::Forest),
        ("HighContrast", ColorTheme::HighContrast),
    ] {
        let st = Settings::from_file(format!(r#"{{"color_theme":"{name}"}}"#).as_bytes()).unwrap();
        assert_eq!(st.color_theme, want);
        assert_eq!(serde_json::to_value(&st).unwrap()["color_theme"], name);
    }
    // A file that isn't settings at all still falls back to the defaults, as before.
    assert!(Settings::from_file(b"not json").is_none());
}

/// Slate §3.5 test 6: a new install gets the calm Slate look; a 0.4 file (which always holds
/// these fields) keeps its own: Cyan, Normal glow, half glass, the moving grid, mono previews.
#[test]
fn new_install_defaults() {
    use crate::theme::{Accent, Backdrop, ColorTheme};
    let d = Settings::default();
    assert_eq!(
        (
            d.accent,
            d.glow,
            d.glass,
            d.backdrop,
            d.mono_previews,
            d.color_theme
        ),
        (
            Accent::Coral,
            0.0,
            0.0,
            Backdrop::Plain,
            false,
            ColorTheme::Default
        )
    );
    // The owner's earlier decisions stay.
    assert!(d.check_updates && d.confirm_clear && d.auto_paste);
    assert_eq!(d.theme, ThemeChoice::System);
    let old = Settings::from_file(br#"{"accent":"Cyan","glow":1.0,"glass":0.5,"backdrop":"Animated","mono_previews":true,"settings_rev":2}"#).unwrap();
    assert_eq!(
        (
            old.accent,
            old.glow,
            old.glass,
            old.backdrop,
            old.mono_previews
        ),
        (Accent::Cyan, 1.0, 0.5, Backdrop::Animated, true)
    );
    assert_eq!(old.color_theme, ColorTheme::Default);
    // The first-install path builds on the same defaults.
    let first = first_install_settings();
    assert_eq!(
        (first.accent, first.glow, first.backdrop),
        (Accent::Coral, 0.0, Backdrop::Plain)
    );
}

/// Every byte of history.db and its log, to look for text that should be gone.
fn history_bytes(dir: &std::path::Path) -> Vec<u8> {
    let mut all = Vec::new();
    for f in ["history.db", "history.db-wal"] {
        if let Ok(b) = std::fs::read(dir.join(f)) {
            all.extend(b);
        }
    }
    all
}

fn hits(hay: &[u8], needle: &str) -> usize {
    hay.windows(needle.len())
        .filter(|w| *w == needle.as_bytes())
        .count()
}

/// Security review (M2): text deleted by "Clear history", or saved to Secrets, can't be read
/// back from history.db or its log, neither while ClipCraft runs nor after it closed.
#[test]
fn cleared_and_secret_text_is_gone_from_the_history_files() {
    const MARK: &str = "scrub-marker-qzx";
    const SECRET: &str = "plain-secret-zq7-hunter";
    let dir = test_dir("scrub-history");
    {
        let mut s = Store::load_from(Some(dir.clone()));
        s.vault = crate::secrets::Vault::memory(HashMap::new());
        s.settings.max_history = 1000;
        s.settings.detect_sensitive = false;
        for i in 0..40 {
            s.add_text(format!("{MARK} {i:02} some note text"));
        }
        s.add_text(SECRET.into());
        s.save().unwrap();
    }
    // Closed and opened again: the rows are in the database file itself now.
    assert!(hits(&history_bytes(&dir), MARK) >= 40);
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    let id = s
        .clips
        .iter()
        .find(|c| c.text() == Some(SECRET))
        .unwrap()
        .id;

    // Save to Secrets: the plain text goes from the files with the next save.
    s.convert_to_secret_ref(id, 9_999);
    assert_eq!(s.pending_scrub(), crate::db::Scrub::Checkpoint);
    s.save().unwrap();
    assert_eq!(
        s.pending_scrub(),
        crate::db::Scrub::None,
        "done by the save"
    );
    assert_eq!(hits(&history_bytes(&dir), SECRET), 0, "the secret's text");

    // Clear history: nothing of what was cleared is left in either file.
    s.clear(false);
    assert_eq!(s.pending_scrub(), crate::db::Scrub::Vacuum);
    s.save().unwrap();
    let open = history_bytes(&dir);
    assert_eq!(hits(&open, MARK), 0, "cleared text, while open");
    assert_eq!(hits(&open, SECRET), 0);
    drop(s);
    let closed = history_bytes(&dir);
    assert_eq!(hits(&closed, MARK), 0, "cleared text, after closing");
    assert_eq!(hits(&closed, SECRET), 0);
    // And what is there still loads.
    let s = Store::load_from(Some(dir.clone()));
    assert!(
        s.clips
            .iter()
            .all(|c| c.text().is_none_or(|t| !t.contains(MARK)))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A newer scrub request outlives the result of a save taken before it.
#[test]
fn a_scrub_request_stays_until_a_save_did_it() {
    let dir = test_dir("scrub-pending");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    s.add_text("one".into());
    s.request_scrub(crate::db::Scrub::Checkpoint);
    let job = s.begin_save().unwrap();
    // Asked again (stronger) while that save is written: its result doesn't drop it.
    s.clear(false);
    let out = job.run();
    assert!(out.scrubbed.is_some());
    s.finish_save(out).unwrap();
    assert_eq!(s.pending_scrub(), crate::db::Scrub::Vacuum);
    s.save().unwrap();
    assert_eq!(s.pending_scrub(), crate::db::Scrub::None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Security review (L2): the data folder lets only its owner in, and every file ClipCraft
/// writes there (the history and its log, pictures, the JSON files) is owner-only.
#[cfg(unix)]
#[test]
fn data_files_are_owner_only() {
    use crate::private::tests::mode;
    let dir = test_dir("owner-only");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    s.add_text("note".into());
    s.add_image(2, 1, vec![9; 8], 77);
    s.save().unwrap();
    let img = s.clips.iter().find(|c| c.is_image()).unwrap().id;
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&dir.join("images")), 0o700);
    for f in [
        "history.db".to_string(),
        "history.db-wal".to_string(),
        "history.db-shm".to_string(),
        "settings.json".to_string(),
        "secrets.json".to_string(),
        format!("images/{img}.png"),
    ] {
        assert_eq!(mode(&dir.join(&f)), 0o600, "{f}");
    }
    // One file per folder (#273): the folder and each file in it are the owner's alone.
    assert_eq!(mode(&dir.join("snippets")), 0o700);
    let in_snippets: Vec<_> = std::fs::read_dir(dir.join("snippets"))
        .unwrap()
        .flatten()
        .collect();
    assert!(!in_snippets.is_empty());
    for e in in_snippets {
        assert_eq!(mode(&e.path()), 0o600, "{:?}", e.path());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Security review (L3): what quitting must wipe from the clipboard: secrets waiting to be
/// wiped, items that just expired and, with "Also wipe them from the clipboard", temporary
/// items.
#[test]
fn quitting_wipes_pending_clipboard_values() {
    let mut s = Store::empty(None);
    s.settings.clear_clipboard_on_expire = true;
    s.clipboard_wipes
        .push((hash_text("secret value"), now_secs() + 60));
    s.expired_hashes.push(hash_text("just expired"));
    s.add_text_marked("from a password manager".into(), true);
    s.add_text("ordinary".into());
    let wipes = s.quit_wipes();
    for t in ["secret value", "just expired", "from a password manager"] {
        assert!(wipes.contains(&hash_text(t)), "{t}");
    }
    assert!(!wipes.contains(&hash_text("ordinary")));
    assert!(s.clipboard_wipes.is_empty() && s.expired_hashes.is_empty());

    // Off: temporary items stay on the clipboard, as they would when they expire.
    s.settings.clear_clipboard_on_expire = false;
    assert!(s.quit_wipes().is_empty());
}
