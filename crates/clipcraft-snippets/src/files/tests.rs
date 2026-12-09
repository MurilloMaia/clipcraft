//! Tests of the folder files (#273) that need no `Store`: names, the plan and saving, the files
//! of a folder tree. (The ones that start a `Store` on a data folder, the move from
//! `snippets.json` and the crash simulations through it, are in the app, `snippet_files/tests.rs`.)
//! Every one works in a fresh folder under `target/test-tmp`, never in the real data folder.

use super::*;
use std::cell::Cell;

thread_local! {
    /// Tests only: writes that still work before one fails (None: all work).
    pub(super) static FAIL_AFTER: Cell<Option<usize>> = const { Cell::new(None) };
}

/// The app's answers, as plain as they can be: the same folders and files, no permissions, and
/// a write that fails when `FAIL_AFTER` says so.
struct TestHost;

impl Host for TestHost {
    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)
    }

    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(left) = FAIL_AFTER.get() {
            if left == 0 {
                return Err(std::io::Error::other("disk full (test)"));
            }
            FAIL_AFTER.set(Some(left - 1));
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, path)
    }

    fn read_or_set_aside(
        &self,
        dir: &Path,
        name: &str,
        parse: &mut dyn FnMut(&[u8]) -> bool,
    ) -> std::io::Result<bool> {
        let path = dir.join(name);
        let bytes = std::fs::read(&path)?;
        if parse(&bytes) {
            return Ok(true);
        }
        std::fs::rename(
            &path,
            dir.join(format!("{name}.unreadable-{}", self.now_secs())),
        )?;
        Ok(false)
    }

    fn content_hash(&self, bytes: &[u8]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut h);
        h.finish()
    }

    fn now_secs(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }
}

// The functions as the tests below call them, with the test host.
fn load(dir: &Path) -> std::io::Result<Option<Loaded>> {
    super::load(dir, &TestHost)
}

fn save(root: &Path, folders: &[Folder], state: &mut State) -> Vec<(String, std::io::Error)> {
    super::save(root, folders, state, &TestHost)
}

fn plan(root: &Path, folders: &[Folder], known: &HashMap<u64, Known>) -> Vec<Planned> {
    super::plan(root, folders, known, &TestHost)
}

/// A fresh folder (tests only: never the person's own).
fn test_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sn(id: u64, title: &str) -> Snippet {
    Snippet {
        id,
        title: title.into(),
        content: format!("text of {title}"),
        ..Default::default()
    }
}

fn folder(id: u64, name: &str, parent: Option<u64>, snippets: Vec<Snippet>) -> Folder {
    Folder {
        id,
        name: name.into(),
        enabled: true,
        snippets,
        parent,
        ..Default::default()
    }
}

/// The files under `snippets/`, as `a/b.json` paths, sorted.
fn files(dir: &Path) -> Vec<String> {
    fn go(root: &Path, rel: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(root.join(rel)) else {
            return;
        };
        for e in rd.flatten() {
            let r = rel.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                go(root, &r, out);
            } else {
                out.push(r.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    go(&dir.join(DIR), Path::new(""), &mut out);
    out.sort();
    out
}

// ------------------------------------------------------------------------------ names

#[test]
fn names_keep_accents_and_spaces() {
    assert_eq!(file_stem("Respostas rápidas"), "Respostas rápidas");
    assert_eq!(file_stem("日本語 メモ"), "日本語 メモ");
    assert_eq!(file_stem("Work & play (2)"), "Work & play (2)");
}

#[test]
fn names_replace_what_a_file_system_cannot_hold() {
    assert_eq!(file_stem("a/b"), "a_b");
    assert_eq!(file_stem(r"a\b:c*d?e"), "a_b_c_d_e");
    assert_eq!(file_stem(r#"a"b<c>d|e"#), "a_b_c_d_e");
    assert_eq!(file_stem("tab\there\nnew"), "tab_here_new");
    assert_eq!(file_stem("Notes."), "Notes_");
    assert_eq!(file_stem("Notes  "), "Notes__");
    assert_eq!(file_stem("Dr. Who"), "Dr. Who");
    assert_eq!(file_stem(""), "Folder");
    // A leading dot is replaced, and a name starting with `_` is ClipCraft's own.
    assert_eq!(file_stem(".hidden"), "_hidden (folder)");
    assert_eq!(file_stem("..."), "___ (folder)");
}

#[test]
fn windows_reserved_names_get_an_underscore() {
    for n in ["CON", "nul", "Prn", "AUX", "COM1", "lpt9", "com5"] {
        let s = file_stem(n);
        assert!(s.ends_with('_'), "{n} -> {s}");
        assert!(!is_reserved(&s), "{n} -> {s}");
    }
    // The part before the first dot counts, whatever comes after.
    assert_eq!(file_stem("CON.backup"), "CON_.backup");
    // Not reserved: COM0, COM10, longer names that start the same.
    for n in ["COM0", "COM10", "CONSOLE", "Nullable", "COM"] {
        assert_eq!(file_stem(n), n);
    }
}

#[test]
fn names_starting_with_an_underscore_are_marked() {
    assert_eq!(file_stem("_drafts"), "_drafts (folder)");
    assert_eq!(file_stem("_top-level"), "_top-level (folder)");
    assert_eq!(file_stem("?top-level"), "_top-level (folder)");
    assert_ne!(file_stem("_top-level"), TOP_LEVEL);
}

#[test]
fn long_names_are_cut() {
    let long = "é".repeat(300);
    let s = file_stem(&long);
    assert!(s.chars().count() <= MAX_CHARS, "{}", s.chars().count());
    assert!(s.len() <= MAX_BYTES, "{}", s.len());
    let ascii = "a".repeat(300);
    assert_eq!(file_stem(&ascii).len(), MAX_CHARS);
    // A cut that ends in a space or dot is not left with it.
    let cut = format!("{}  tail", "b".repeat(MAX_CHARS - 1));
    assert!(!file_stem(&cut).ends_with(' '));
}

#[test]
fn variants_of_a_name_are_recognised() {
    assert!(is_variant_of("Work", "Work"));
    assert!(is_variant_of("Work (2)", "Work"));
    assert!(is_variant_of("Work (13)", "Work"));
    assert!(!is_variant_of("Work (1)", "Work"));
    assert!(!is_variant_of("Work (x)", "Work"));
    assert!(!is_variant_of("Workshop", "Work"));
}

// ------------------------------------------------------------------------------ plan and save

fn rels(plan: &[Planned]) -> Vec<String> {
    plan.iter()
        .map(|p| p.rel.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn the_tree_on_disk_matches_the_sidebar() {
    let dir = test_dir("sf-tree");
    let mut loose = folder(1, "No folder", None, vec![sn(2, "Loose")]);
    loose.loose = true;
    let folders = vec![
        loose,
        folder(3, "Python", None, vec![sn(4, "a")]),
        folder(5, "Django", Some(3), vec![]),
        folder(6, "Respostas rápidas", None, vec![]),
    ];
    let mut st = State::default();
    assert!(save(&dir.join(DIR), &folders, &mut st).is_empty());
    assert_eq!(
        files(&dir),
        [
            "Python.json",
            "Python/Django.json",
            "Respostas rápidas.json",
            "_top-level.json"
        ]
    );
    let text = std::fs::read_to_string(dir.join("snippets/Python/Django.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["id"], 5);
    assert_eq!(v["parent"], 3);
    assert_eq!(v["position"], 1);
    assert!(text.starts_with("{\n  \"position\""), "{text}");
}

#[test]
fn same_names_get_a_number_without_regard_to_case() {
    let dir = test_dir("sf-collide");
    let folders = vec![
        folder(1, "Work", None, vec![]),
        folder(2, "work", None, vec![]),
        folder(3, "WORK", None, vec![]),
        folder(4, "Sub", None, vec![]),
        folder(5, "Same", Some(4), vec![]),
        folder(6, "SAME", Some(4), vec![]),
    ];
    let p = plan(&dir, &folders, &HashMap::new());
    assert_eq!(
        rels(&p),
        [
            "Work.json",
            "work (2).json",
            "WORK (3).json",
            "Sub.json",
            "Sub/Same.json",
            "Sub/SAME (2).json"
        ]
    );
}

#[test]
fn a_name_taken_by_a_file_clipcraft_does_not_know_is_not_overwritten() {
    let dir = test_dir("sf-foreign");
    let root = dir.join(DIR);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Work.json"), b"not ours").unwrap();
    let folders = vec![folder(1, "Work", None, vec![sn(2, "a")])];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(std::fs::read(root.join("Work.json")).unwrap(), b"not ours");
    assert!(root.join("Work (2).json").is_file());
}

#[test]
fn a_folder_called_underscore_something_cannot_clash_with_the_reserved_file() {
    let dir = test_dir("sf-underscore");
    let mut loose = folder(1, "No folder", None, vec![sn(2, "x")]);
    loose.loose = true;
    let folders = vec![loose, folder(3, "_top-level", None, vec![])];
    let mut st = State::default();
    assert!(save(&dir.join(DIR), &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["_top-level (folder).json", "_top-level.json"]);
}

#[test]
fn saving_what_was_loaded_writes_nothing() {
    let dir = test_dir("sf-roundtrip");
    let folders = vec![
        folder(1, "Python", None, vec![sn(2, "a")]),
        folder(3, "Django", Some(1), vec![sn(4, "b")]),
        folder(5, "Work", None, vec![]),
    ];
    let root = dir.join(DIR);
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    let before: Vec<(String, std::time::SystemTime)> = files(&dir)
        .into_iter()
        .map(|f| {
            let t = std::fs::metadata(root.join(&f))
                .unwrap()
                .modified()
                .unwrap();
            (f, t)
        })
        .collect();

    // As a new start sees it.
    let loaded = load(&dir).unwrap().unwrap();
    assert!(loaded.aside.is_empty());
    let mut next = 100;
    let mut a = assemble(loaded.entries, &mut next);
    assert!(!a.reassigned);
    crate::folder_tree::repair(&mut a.folders);
    assert_eq!(
        a.folders.iter().map(|f| f.id).collect::<Vec<_>>(),
        [1, 3, 5]
    );
    let mut st = State { known: a.known };
    // Any write at all would fail now.
    FAIL_AFTER.set(Some(0));
    let failed = save(&root, &a.folders, &mut st);
    FAIL_AFTER.set(None);
    assert!(failed.is_empty(), "{failed:?}");
    let after: Vec<(String, std::time::SystemTime)> = files(&dir)
        .into_iter()
        .map(|f| {
            let t = std::fs::metadata(root.join(&f))
                .unwrap()
                .modified()
                .unwrap();
            (f, t)
        })
        .collect();
    assert_eq!(before, after);
}

#[test]
fn only_the_changed_folder_is_written() {
    let dir = test_dir("sf-changed");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "A", None, vec![sn(2, "a")]),
        folder(3, "B", None, vec![sn(4, "b")]),
        folder(5, "C", None, vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    folders[1].snippets.push(sn(6, "more"));
    // One write allowed: only B's file needs one.
    FAIL_AFTER.set(Some(1));
    let failed = save(&root, &folders, &mut st);
    FAIL_AFTER.set(None);
    assert!(failed.is_empty(), "{failed:?}");
    let b = std::fs::read_to_string(root.join("B.json")).unwrap();
    assert!(b.contains("more"));
}

#[test]
fn deleting_a_folder_does_not_renumber_the_others() {
    let dir = test_dir("sf-positions");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "A", None, vec![]),
        folder(2, "B", None, vec![]),
        folder(3, "C", None, vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    let c_before = std::fs::read(root.join("C.json")).unwrap();
    folders.remove(1);
    // C keeps its place number, so its file is not written again: no write may happen.
    FAIL_AFTER.set(Some(0));
    let failed = save(&root, &folders, &mut st);
    FAIL_AFTER.set(None);
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(files(&dir), ["A.json", "C.json"]);
    assert_eq!(std::fs::read(root.join("C.json")).unwrap(), c_before);
}

// ------------------------------------------------------------------------------ renames and moves

#[test]
fn renaming_a_folder_renames_its_file() {
    let dir = test_dir("sf-rename");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "Old name", None, vec![sn(2, "a")]),
        folder(3, "Other", None, vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    folders[0].name = "Nome novo é".into();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["Nome novo é.json", "Other.json"]);
    let v: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("Nome novo é.json")).unwrap()).unwrap();
    assert_eq!(v["name"], "Nome novo é");
    assert_eq!(v["id"], 1);
    // And there is no leftover of the move.
    assert!(
        !std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
    );
}

#[test]
fn renaming_to_a_taken_name_gets_a_number_and_keeps_it_while_valid() {
    let dir = test_dir("sf-rename-taken");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "Work", None, vec![]),
        folder(2, "Home", None, vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    folders[1].name = "work".into();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["Work.json", "work (2).json"]);
    // Reordering doesn't swap the names.
    folders.reverse();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["Work.json", "work (2).json"]);
    // Once the other is gone the number stays (a name that still fits is not renamed).
    folders.retain(|f| f.id == 2);
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["work (2).json"]);
}

#[test]
fn a_parent_rename_moves_its_directory_with_every_sub_folder() {
    let dir = test_dir("sf-parent-rename");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "Python", None, vec![]),
        folder(2, "Django", Some(1), vec![sn(3, "x")]),
        folder(4, "Flask", Some(1), vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    folders[0].name = "Pythön".into();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(
        files(&dir),
        ["Pythön.json", "Pythön/Django.json", "Pythön/Flask.json"]
    );
    assert!(!root.join("Python").exists(), "the old directory is gone");
}

#[test]
fn a_parent_renamed_only_in_case_renames_the_directory() {
    let dir = test_dir("sf-parent-case");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "python", None, vec![]),
        folder(2, "Django", Some(1), vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    folders[0].name = "Python".into();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["Python.json", "Python/Django.json"]);
    let names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"Python".to_string()), "{names:?}");
}

#[test]
fn moving_a_sub_folder_moves_its_file() {
    let dir = test_dir("sf-move");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "Python", None, vec![]),
        folder(2, "Rust", None, vec![]),
        folder(3, "Tips", Some(1), vec![sn(4, "t")]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(
        files(&dir),
        ["Python.json", "Python/Tips.json", "Rust.json"]
    );
    crate::folder_tree::move_folder(&mut folders, 3, Some(2)).unwrap();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["Python.json", "Rust.json", "Rust/Tips.json"]);
    assert!(!root.join("Python").exists());
    // And back to the top level.
    crate::folder_tree::move_folder(&mut folders, 3, None).unwrap();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["Python.json", "Rust.json", "Tips.json"]);
    assert!(!root.join("Rust").exists());
}

#[test]
fn a_move_never_overwrites_a_file_it_does_not_know() {
    let dir = test_dir("sf-move-foreign");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "A", None, vec![]),
        folder(2, "B", None, vec![]),
        folder(3, "Tips", Some(1), vec![sn(4, "t")]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    std::fs::create_dir_all(root.join("B")).unwrap();
    std::fs::write(root.join("B/Tips.json"), b"someone's").unwrap();
    crate::folder_tree::move_folder(&mut folders, 3, Some(2)).unwrap();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(
        std::fs::read(root.join("B/Tips.json")).unwrap(),
        b"someone's"
    );
    assert!(root.join("B/Tips (2).json").is_file());
}

#[test]
fn swapped_names_do_not_overwrite_each_other() {
    let dir = test_dir("sf-swap");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "X", None, vec![sn(2, "one")]),
        folder(3, "Y", None, vec![sn(4, "two")]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    folders[0].name = "Y".into();
    folders[1].name = "X".into();
    assert!(save(&root, &folders, &mut st).is_empty());
    // Both folders are on disk, whatever the names ended up as.
    let loaded = load(&dir).unwrap().unwrap();
    let mut ids: Vec<u64> = loaded.entries.iter().map(|e| e.folder.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [1, 3]);
    for e in &loaded.entries {
        assert_eq!(e.folder.snippets.len(), 1);
    }
}

// ------------------------------------------------------------------------------ deleting

#[test]
fn a_deleted_folder_loses_its_file_and_an_empty_directory() {
    let dir = test_dir("sf-delete");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "Python", None, vec![]),
        folder(2, "Django", Some(1), vec![sn(3, "x")]),
        folder(4, "Keep", None, vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    crate::folder_tree::remove_tree(&mut folders, 1);
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["Keep.json"]);
    assert!(!root.join("Python").exists());
    assert!(st.known.contains_key(&4) && st.known.len() == 1);
}

#[test]
fn a_file_is_removed_only_after_every_write_of_the_save_worked() {
    let dir = test_dir("sf-delete-after");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "Gone", None, vec![sn(2, "keep me")]),
        folder(3, "Stays", None, vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    folders.remove(0);
    folders[0].snippets.push(sn(9, "new"));
    FAIL_AFTER.set(Some(0));
    let failed = save(&root, &folders, &mut st);
    FAIL_AFTER.set(None);
    assert_eq!(failed.len(), 1);
    assert!(failed[0].0.starts_with("snippets/"), "{failed:?}");
    assert!(
        root.join("Gone.json").is_file(),
        "not removed after a failure"
    );
    // The next save works, and then it goes.
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(files(&dir), ["Stays.json"]);
}

#[test]
fn a_file_someone_replaced_is_not_removed_with_the_folder() {
    let dir = test_dir("sf-delete-replaced");
    let root = dir.join(DIR);
    let mut folders = vec![
        folder(1, "Mine", None, vec![]),
        folder(2, "B", None, vec![]),
    ];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    // Mine.json now holds another folder (a sync tool, a hand edit).
    std::fs::write(
        root.join("Mine.json"),
        br#"{"id": 77, "name": "Other", "snippets": []}"#,
    )
    .unwrap();
    folders.remove(0);
    assert!(save(&root, &folders, &mut st).is_empty());
    assert!(root.join("Mine.json").is_file());
}

/// The texts About shows when the move to files stops (#281): the same words the `String`
/// errors had, for every way it can stop.
#[test]
fn migrate_errors_read_as_the_strings_they_replaced() {
    let io = || std::io::Error::other("boom");
    assert_eq!(
        MigrateError::TargetExists.to_string(),
        "snippets is already there"
    );
    assert_eq!(
        MigrateError::Write {
            file: "A.json".into(),
            source: io()
        }
        .to_string(),
        "A.json: boom"
    );
    assert_eq!(
        MigrateError::ReadBack(io()).to_string(),
        "reading back: boom"
    );
    assert_eq!(
        MigrateError::Unreadable("A.json".into()).to_string(),
        "A.json couldn't be read back"
    );
    assert_eq!(
        MigrateError::NothingWritten.to_string(),
        "nothing was written"
    );
    assert_eq!(
        MigrateError::Mismatch.to_string(),
        "what was read back isn't what was written"
    );
    assert_eq!(MigrateError::Rename(io()).to_string(), "snippets: boom");
}

#[test]
fn migrate_stops_with_the_error_for_what_went_wrong() {
    let folders = vec![
        folder(1, "A", None, vec![sn(1, "x")]),
        folder(2, "B", None, vec![sn(2, "y")]),
    ];
    // The target is there already.
    let dir = test_dir("migrate-target");
    std::fs::create_dir_all(dir.join(DIR)).unwrap();
    let err = migrate(&dir, &folders, &TestHost).err().unwrap();
    assert_eq!(err.to_string(), format!("{DIR} is already there"));
    // A write fails: the file's name and the reason, and no staging folder is left.
    let dir = test_dir("migrate-write");
    FAIL_AFTER.set(Some(0));
    let err = migrate(&dir, &folders, &TestHost).err();
    FAIL_AFTER.set(None);
    let err = err.unwrap();
    assert!(matches!(err, MigrateError::Write { .. }), "{err}");
    assert!(err.to_string().ends_with(": disk full (test)"), "{err}");
    assert!(!dir.join(STAGING).exists());
}

// ---- the `origin` of a snippet an AI tool made (#316)

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/files/testdata")
            .join(name),
    )
    .unwrap()
}

/// What a new start makes of the one file `Replies.json` with `text` in a fresh folder: the
/// folders, and whether saving them again writes anything (any write fails here).
fn open_file(name: &str, text: &str) -> (Vec<Folder>, bool, PathBuf) {
    let dir = test_dir(name);
    let root = dir.join(DIR);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Replies.json"), text).unwrap();
    let loaded = load(&dir).unwrap().unwrap();
    assert!(loaded.aside.is_empty(), "set aside: {:?}", loaded.aside);
    let mut next = 100;
    let a = assemble(loaded.entries, &mut next);
    assert!(!a.reassigned);
    let mut st = State { known: a.known };
    FAIL_AFTER.set(Some(0));
    let failed = save(&root, &a.folders, &mut st);
    FAIL_AFTER.set(None);
    (a.folders, failed.is_empty(), root.join("Replies.json"))
}

/// A file written before `origin` existed is read, saved again with nothing to write, and what a
/// save writes for it is the same bytes: no `origin` appears on the person's own snippets.
#[test]
fn a_file_from_before_origin_loads_and_is_written_back_byte_for_byte() {
    let text = fixture("folder-before-origin.json");
    let (folders, untouched, _) = open_file("sf-before-origin", &text);
    assert!(untouched, "saving what was loaded wrote something");
    assert!(folders[0].snippets.iter().all(|s| s.origin.is_none()));
    // Written from scratch (a new folder with these snippets) it is the same file.
    let dir = test_dir("sf-before-origin-fresh");
    let root = dir.join(DIR);
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(
        std::fs::read_to_string(root.join("Replies.json")).unwrap(),
        text
    );
    assert!(!text.contains("origin"));
}

/// An AI tool's snippet keeps its origin through a save and a load, the person's snippet beside
/// it has none, and the file is stable from then on.
#[test]
fn an_origin_survives_a_save_and_a_load() {
    let text = fixture("folder-with-origin.json");
    let (folders, untouched, _) = open_file("sf-with-origin", &text);
    assert!(untouched, "saving what was loaded wrote something");
    let o = folders[0].snippets[0].origin.clone().unwrap();
    assert!(o.is_ai() && o.edited);
    assert_eq!(
        (o.client.as_str(), o.client_id.as_str(), o.at),
        ("Claude Desktop", "c2", 1_765_000_000)
    );
    assert!(folders[0].snippets[1].origin.is_none());
    let dir = test_dir("sf-with-origin-fresh");
    let root = dir.join(DIR);
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(
        std::fs::read_to_string(root.join("Replies.json")).unwrap(),
        text
    );
    // Only the tool's snippet has the field.
    assert_eq!(text.matches("origin").count(), 1);
}

/// An `origin` this build cannot read never sets the file aside or loses a snippet: the snippet
/// is the person's, as far as this build can tell.
#[test]
fn an_unreadable_origin_never_costs_a_snippet_or_a_file() {
    let (folders, _, path) = open_file("sf-bad-origin", &fixture("folder-unreadable-origin.json"));
    assert_eq!(folders[0].snippets.len(), 2);
    assert_eq!(folders[0].snippets[0].title, "Thanks");
    assert!(folders[0].snippets[0].origin.is_none());
    assert!(path.exists());
}

// ---- a folder kept away from AI tools (#360)

/// A folder the person keeps away from AI tools writes `share_with_ai: false` and reads it back,
/// the file is stable, and a newer build's value that is not a boolean never costs the folder
/// (it reads as kept away, the safe side).
#[test]
fn a_folder_kept_from_ai_tools_survives_a_save_and_a_load() {
    let text = fixture("folder-before-origin.json");
    let (mut folders, _, _) = open_file("sf-kept-before", &text);
    assert!(folders[0].share_with_ai, "a file from before shares");
    folders[0].share_with_ai = false;
    let dir = test_dir("sf-kept-fresh");
    let root = dir.join(DIR);
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    let written = std::fs::read_to_string(root.join("Replies.json")).unwrap();
    assert_eq!(written.matches("share_with_ai").count(), 1);
    assert!(written.contains("\"share_with_ai\": false"));
    let (back, untouched, _) = open_file("sf-kept-back", &written);
    assert!(untouched, "saving what was loaded wrote something");
    assert!(!back[0].share_with_ai);

    // A newer build's richer value: the folder loads, kept away.
    let richer = written.replace(
        "\"share_with_ai\": false",
        "\"share_with_ai\": {\"mode\": \"x\"}",
    );
    let (back, _, _) = open_file("sf-kept-richer", &richer);
    assert_eq!(back[0].snippets.len(), folders[0].snippets.len());
    assert!(!back[0].share_with_ai);
}

/// Sharing again drops the field: the file is the one from before, byte for byte.
#[test]
fn sharing_again_writes_the_file_from_before_byte_for_byte() {
    let text = fixture("folder-before-origin.json");
    let (mut folders, _, _) = open_file("sf-kept-undo", &text);
    folders[0].share_with_ai = false;
    folders[0].share_with_ai = true;
    let dir = test_dir("sf-kept-undo-fresh");
    let root = dir.join(DIR);
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    assert_eq!(
        std::fs::read_to_string(root.join("Replies.json")).unwrap(),
        text
    );
}
