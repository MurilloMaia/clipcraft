//! Tests of the folder files (#273). Every one works in a fresh folder under `target/test-tmp`,
//! never in the real data folder.

use super::*;
use crate::store::Store;
use std::cell::Cell;

thread_local! {
    /// Tests only: writes that still work before one fails (None: all work).
    pub(super) static FAIL_AFTER: Cell<Option<usize>> = const { Cell::new(None) };
}

fn test_dir(name: &str) -> PathBuf {
    crate::store::tests::test_dir(name)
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

fn store_in(dir: &Path) -> Store {
    let mut s = Store::load_from(Some(dir.to_path_buf()));
    s.vault = crate::secrets::Vault::memory(HashMap::new());
    s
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

/// How many folders there are, not counting the "No folder" holder (it is in memory, and only
/// written once it holds something).
fn real(s: &Store) -> usize {
    s.folders.iter().filter(|f| !f.loose).count()
}

fn names(s: &Store) -> Vec<String> {
    s.folders.iter().map(|f| f.name.clone()).collect()
}

/// A 0.9.0 `snippets.json`, real-shaped: a shortcut, a language, a description, a picture
/// snippet, an unused folder and accents.
const LEGACY_090: &str = r#"[
  {"id": 1, "name": "Replies", "enabled": true, "hotkey": "Ctrl+Alt+1", "snippets": [
    {"id": 2, "title": "Thanks", "content": "Thanks!", "image": null, "hotkey": "", "created": 1700000000, "uses": 4, "lang": null, "description": "a thank-you"},
    {"id": 3, "title": "Code", "content": "fn main() {}", "image": null, "hotkey": "Ctrl+Alt+2", "created": 1700000100, "uses": 0, "lang": "Rust", "description": ""}
  ]},
  {"id": 4, "name": "Respostas rápidas", "enabled": false, "hotkey": "", "snippets": [
    {"id": 5, "title": "Olá", "content": "Olá, tudo bem?", "image": null, "hotkey": "", "created": 0, "uses": 0, "lang": null, "description": ""},
    {"id": 6, "title": "Print", "content": "", "image": [2, 2], "hotkey": "", "created": 0, "uses": 0, "lang": null, "description": ""}
  ]},
  {"id": 7, "name": "Empty", "enabled": true, "hotkey": "", "snippets": []}
]"#;

/// What #229 writes: sub-folders, "No folder" with loose snippets, a folded parent.
const LEGACY_TREE: &str = r#"[
  {"id": 10, "name": "No folder", "enabled": true, "hotkey": "", "loose": true, "snippets": [
    {"id": 11, "title": "Loose", "content": "x", "image": null, "hotkey": "", "created": 0, "uses": 0, "lang": null, "description": ""}
  ]},
  {"id": 20, "name": "Python", "enabled": true, "hotkey": "", "collapsed": true, "snippets": [
    {"id": 21, "title": "Venv", "content": "python -m venv .venv", "image": null, "hotkey": "", "created": 0, "uses": 0, "lang": null, "description": ""}
  ]},
  {"id": 30, "name": "Django", "enabled": true, "hotkey": "", "parent": 20, "snippets": [
    {"id": 31, "title": "Run", "content": "manage.py runserver", "image": null, "hotkey": "", "created": 0, "uses": 0, "lang": null, "description": ""}
  ]},
  {"id": 40, "name": "Flask", "enabled": true, "hotkey": "", "parent": 20, "snippets": []},
  {"id": 50, "name": "Work", "enabled": true, "hotkey": "", "snippets": []}
]"#;

fn write_png_file(dir: &Path, id: u64) {
    std::fs::create_dir_all(dir.join("images")).unwrap();
    std::fs::write(dir.join("images").join(format!("{id}.png")), b"png bytes").unwrap();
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

#[test]
fn deleting_a_snippet_and_undoing_it_keeps_the_file_in_step() {
    let dir = test_dir("sf-undo");
    let mut s = store_in(&dir);
    s.folders = vec![folder(1, "Replies", None, vec![sn(2, "a"), sn(3, "b")])];
    s.next_id = 10;
    s.save().unwrap();
    let text = |f: &str| std::fs::read_to_string(dir.join("snippets").join(f)).unwrap();
    assert!(text("Replies.json").contains("text of a"));
    let taken = s.take_snippet(2).unwrap();
    s.save().unwrap();
    assert!(!text("Replies.json").contains("text of a"));
    assert!(text("Replies.json").contains("text of b"));
    assert!(s.restore_snippet(taken));
    s.save().unwrap();
    assert!(text("Replies.json").contains("text of a"));
    let again = store_in(&dir);
    assert_eq!(
        again
            .folders
            .iter()
            .find(|f| f.id == 1)
            .unwrap()
            .snippets
            .len(),
        2
    );
}

// ------------------------------------------------------------------------------ loading

#[test]
fn files_come_in_the_order_of_their_positions() {
    let dir = test_dir("sf-order");
    let root = dir.join(DIR);
    std::fs::create_dir_all(&root).unwrap();
    for (file, id, pos) in [("a.json", 1, 3), ("b.json", 2, 1), ("c.json", 3, 2)] {
        std::fs::write(
            root.join(file),
            format!(r#"{{"id": {id}, "name": "{file}", "enabled": true, "snippets": [], "position": {pos}}}"#),
        )
        .unwrap();
    }
    let s = store_in(&dir);
    assert_eq!(names(&s).iter().filter(|n| n.ends_with(".json")).count(), 3);
    let ids: Vec<u64> = s
        .folders
        .iter()
        .filter(|f| !f.loose)
        .map(|f| f.id)
        .collect();
    assert_eq!(ids, [2, 3, 1]);
}

#[test]
fn files_written_by_hand_load() {
    let dir = test_dir("sf-hand");
    let root = dir.join(DIR);
    std::fs::create_dir_all(root.join("Notes")).unwrap();
    // No id, no enabled, no position, no name: only snippets with the fields they must have.
    std::fs::write(
        root.join("Shared.json"),
        r#"{"snippets": [{"id": 5, "title": "t", "content": "c"}]}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("Notes/Inner.json"),
        r#"{"id": 9, "name": "Inner", "enabled": false, "snippets": []}"#,
    )
    .unwrap();
    // Files that aren't folders, and hidden ones, are not folders.
    std::fs::write(root.join(".DS_Store"), b"\0\0").unwrap();
    std::fs::write(root.join("README.txt"), b"hello").unwrap();
    let s = store_in(&dir);
    let shared = s.folders.iter().find(|f| f.name == "Shared").unwrap();
    assert!(shared.enabled && shared.id != 0);
    assert_eq!(shared.snippets[0].id, 5);
    let inner = s.folders.iter().find(|f| f.id == 9).unwrap();
    assert!(!inner.enabled);
    assert!(s.snippet_aside.is_empty());
    assert!(root.join("README.txt").is_file());
}

#[test]
fn a_broken_file_loses_only_its_own_folder() {
    let dir = test_dir("sf-broken");
    let root = dir.join(DIR);
    std::fs::create_dir_all(root.join("Python")).unwrap();
    std::fs::write(
        root.join("Good.json"),
        r#"{"id": 1, "name": "Good", "enabled": true, "snippets": [], "position": 1}"#,
    )
    .unwrap();
    std::fs::write(root.join("Bad.json"), b"{ not json").unwrap();
    std::fs::write(root.join("Python/Half.json"), b"[1, 2]").unwrap();
    std::fs::write(
        root.join("Python.json"),
        r#"{"id": 2, "name": "Python", "enabled": true, "snippets": [], "position": 2}"#,
    )
    .unwrap();
    let mut s = store_in(&dir);
    assert_eq!(names(&s), ["No folder", "Good", "Python"]);
    let mut aside: Vec<&str> = s.snippet_aside.iter().map(|(f, _)| f.as_str()).collect();
    aside.sort_unstable();
    assert_eq!(aside, ["Bad.json", "Python/Half.json"]);
    // Set aside the way snippets.json always was, and named in the notice.
    let left: Vec<String> = files(&dir);
    assert!(
        left.iter().any(|f| f.starts_with("Bad.json.unreadable-")),
        "{left:?}"
    );
    assert!(!left.contains(&"Bad.json".to_string()));
    let (msg, _) = crate::app::snippet_files_note(&s.snippet_aside).unwrap();
    assert!(
        msg.contains("Bad.json") && msg.contains("Python/Half.json"),
        "{msg}"
    );
    // Saving keeps the aside copies and the good folders.
    s.add_text_snippet(Some(1), "t", "c");
    s.save().unwrap();
    let left = files(&dir);
    assert!(left.iter().any(|f| f.starts_with("Bad.json.unreadable-")));
    assert!(left.contains(&"Good.json".to_string()));
    assert_eq!(real(&store_in(&dir)), 2);
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_left_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = test_dir("sf-denied");
    let root = dir.join(DIR);
    std::fs::create_dir_all(&root).unwrap();
    let denied = root.join("Denied.json");
    std::fs::write(&denied, r#"{"id": 1, "name": "Denied", "snippets": []}"#).unwrap();
    std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&denied).is_ok() {
        eprintln!("skipped: the file is readable while mode 000 (root?)");
        return;
    }
    let mut s = store_in(&dir);
    assert_eq!(s.snippet_aside.len(), 1);
    s.add_text_snippet(None, "t", "c");
    s.save().unwrap();
    std::fs::set_permissions(&denied, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(std::fs::read_to_string(&denied).unwrap().contains("Denied"));
    // Nothing took its name.
    assert!(!files(&dir).iter().any(|f| f.starts_with("Denied (2)")));
}

#[test]
fn two_files_with_one_folder_id_are_both_kept() {
    let dir = test_dir("sf-dup-id");
    let root = dir.join(DIR);
    std::fs::create_dir_all(&root).unwrap();
    let body = r#"{"id": 5, "name": "Work", "enabled": true, "position": 1, "snippets": [{"id": 6, "title": "t", "content": "c", "image": [1, 1]}]}"#;
    std::fs::write(root.join("Work.json"), body).unwrap();
    std::fs::write(root.join("Work copy.json"), body).unwrap();
    write_png_file(&dir, 6);
    let mut s = store_in(&dir);
    assert_eq!(real(&s), 2);
    let ids: HashSet<u64> = s
        .folders
        .iter()
        .filter(|f| !f.loose)
        .map(|f| f.id)
        .collect();
    assert_eq!(ids.len(), 2);
    let sids: HashSet<u64> = s
        .folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(|x| x.id))
        .collect();
    assert_eq!(sids.len(), 2, "the copy's snippet has its own id too");
    assert!(s.dirty, "the new ids are saved");
    // The copy's picture is its own file.
    let new_sid = *sids.iter().find(|i| **i != 6).unwrap();
    assert!(dir.join("images").join(format!("{new_sid}.png")).is_file());
    assert!(dir.join("images/6.png").is_file());
    // Both folders get their own file, and neither clobbers the other.
    s.save().unwrap();
    assert_eq!(real(&store_in(&dir)), 2);
    assert_eq!(files(&dir).len(), 2);
}

#[test]
fn a_copied_file_with_another_name_is_a_second_folder_not_a_rename() {
    let dir = test_dir("sf-copy");
    let mut s = store_in(&dir);
    s.folders = vec![folder(1, "Python", None, vec![sn(2, "a")])];
    s.next_id = 10;
    s.save().unwrap();
    std::fs::copy(
        dir.join("snippets/Python.json"),
        dir.join("snippets/Python backup.json"),
    )
    .unwrap();
    let mut s = store_in(&dir);
    assert_eq!(real(&s), 2);
    s.save().unwrap();
    // The original is untouched in name and id; the copy got what its folder name gives.
    assert!(dir.join("snippets/Python.json").is_file());
    assert_eq!(files(&dir).len(), 2);
    assert_eq!(s.folders.iter().find(|f| !f.loose).unwrap().id, 1);
}

#[test]
fn a_file_name_that_no_longer_fits_is_put_right_by_the_next_save() {
    let dir = test_dir("sf-misnamed");
    let root = dir.join(DIR);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("work-stuff.json"),
        r#"{"id": 4, "name": "Work", "enabled": true, "snippets": [], "position": 1}"#,
    )
    .unwrap();
    let mut s = store_in(&dir);
    // Just loading and saving what hasn't changed leaves hand-written formatting alone.
    FAIL_AFTER.set(Some(0));
    let r = s.save();
    FAIL_AFTER.set(None);
    // The name differs from the folder's, so the file is moved (a rename, not a write).
    assert!(r.is_ok());
    assert_eq!(files(&dir), ["Work.json"]);
}

// ------------------------------------------------------------------------------ migration

#[test]
fn a_090_file_moves_to_folder_files_and_is_kept() {
    let dir = test_dir("sf-migrate");
    std::fs::write(dir.join("snippets.json"), LEGACY_090).unwrap();
    write_png_file(&dir, 6);
    let s = store_in(&dir);
    assert!(s.snippets_in_files && s.snippet_problem.is_none());
    assert_eq!(
        files(&dir),
        ["Empty.json", "Replies.json", "Respostas rápidas.json"]
    );
    assert!(!dir.join("snippets.json").exists());
    // Kept as it was, byte for byte.
    assert_eq!(
        std::fs::read_to_string(dir.join("snippets.json.migrated")).unwrap(),
        LEGACY_090
    );
    // Nothing lost: every field of every snippet.
    let replies = s.folders.iter().find(|f| f.id == 1).unwrap();
    assert_eq!(replies.hotkey, "Ctrl+Alt+1");
    assert_eq!(replies.snippets[0].uses, 4);
    assert_eq!(replies.snippets[0].description, "a thank-you");
    assert_eq!(replies.snippets[1].hotkey, "Ctrl+Alt+2");
    assert!(replies.snippets[1].lang.is_some());
    let pt = s.folders.iter().find(|f| f.id == 4).unwrap();
    assert!(!pt.enabled);
    assert_eq!(pt.snippets[1].image, Some((2, 2)));
    // The picture stays where it was.
    assert_eq!(
        std::fs::read(dir.join("images/6.png")).unwrap(),
        b"png bytes"
    );
    // The next start reads the files, and finds the same.
    let again = store_in(&dir);
    assert_eq!(
        serde_json::to_value(&again.folders).unwrap(),
        serde_json::to_value(&s.folders).unwrap()
    );
    assert!(again.snippet_problem.is_none());
    // And it's not done twice.
    assert!(dir.join("snippets.json.migrated").is_file());
    assert!(!dir.join("snippets.migrating").exists());
}

#[test]
fn nested_folders_and_loose_snippets_survive_the_move() {
    let dir = test_dir("sf-migrate-tree");
    std::fs::write(dir.join("snippets.json"), LEGACY_TREE).unwrap();
    let s = store_in(&dir);
    assert!(s.snippets_in_files, "{:?}", s.snippet_problem);
    assert_eq!(
        files(&dir),
        [
            "Python.json",
            "Python/Django.json",
            "Python/Flask.json",
            "Work.json",
            "_top-level.json"
        ]
    );
    let list: Vec<(u64, Option<u64>, bool, bool)> = s
        .folders
        .iter()
        .map(|f| (f.id, f.parent, f.loose, f.collapsed))
        .collect();
    assert_eq!(
        list,
        [
            (10, None, true, false),
            (20, None, false, true),
            (30, Some(20), false, false),
            (40, Some(20), false, false),
            (50, None, false, false)
        ]
    );
    let again = store_in(&dir);
    assert_eq!(
        serde_json::to_value(&again.folders).unwrap(),
        serde_json::to_value(&s.folders).unwrap()
    );
    assert_eq!(
        again.folders.iter().find(|f| f.loose).unwrap().snippets[0].title,
        "Loose"
    );
}

#[test]
fn an_unused_no_folder_holder_is_not_written() {
    let dir = test_dir("sf-no-pristine");
    std::fs::write(dir.join("snippets.json"), LEGACY_090).unwrap();
    let mut s = store_in(&dir);
    assert!(s.folders.iter().any(|f| f.loose), "it is in memory");
    s.touch();
    s.save().unwrap();
    assert!(!files(&dir).contains(&"_top-level.json".to_string()));
}

#[test]
fn a_failed_move_keeps_snippets_json_and_says_so() {
    let dir = test_dir("sf-migrate-fail");
    std::fs::write(dir.join("snippets.json"), LEGACY_090).unwrap();
    // The second file can't be written: a partial result must not be left behind.
    FAIL_AFTER.set(Some(1));
    let mut s = store_in(&dir);
    FAIL_AFTER.set(None);
    assert!(!s.snippets_in_files);
    assert!(matches!(
        s.snippet_problem,
        Some(crate::store::SnippetProblem::Stayed(_))
    ));
    assert_eq!(
        std::fs::read_to_string(dir.join("snippets.json")).unwrap(),
        LEGACY_090
    );
    assert!(!dir.join("snippets").exists());
    assert!(!dir.join("snippets.migrating").exists());
    assert!(!dir.join("snippets.json.migrated").exists());
    assert_eq!(
        s.folders.len(),
        3 + usize::from(s.folders.iter().any(|f| f.loose))
    );
    // This session keeps saving to snippets.json, and only there.
    s.add_text_snippet(Some(1), "New", "still saved");
    s.save().unwrap();
    assert!(!dir.join("snippets").exists());
    assert!(
        std::fs::read_to_string(dir.join("snippets.json"))
            .unwrap()
            .contains("still saved")
    );
    // The next start tries again, and this time it works, with the new snippet too.
    let s = store_in(&dir);
    assert!(s.snippets_in_files && s.snippet_problem.is_none());
    assert!(files(&dir).contains(&"Replies.json".to_string()));
    let all: Vec<&str> = s
        .folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(|x| x.title.as_str()))
        .collect();
    assert!(all.contains(&"New"));
}

#[cfg(unix)]
#[test]
fn a_read_only_data_folder_keeps_snippets_json() {
    let dir = test_dir("sf-migrate-ro");
    std::fs::write(dir.join("snippets.json"), LEGACY_090).unwrap();
    // Existing files in the folder, so loading doesn't need to make any.
    std::fs::create_dir_all(dir.join("images")).unwrap();
    if !crate::store::tests::make_read_only(&dir) {
        return;
    }
    let s = store_in(&dir);
    crate::store::tests::make_writable(&dir);
    assert!(!s.snippets_in_files);
    assert!(dir.join("snippets.json").is_file());
    assert!(!dir.join("snippets").exists() && !dir.join("snippets.migrating").exists());
    assert_eq!(s.folders.iter().filter(|f| !f.loose).count(), 3);
}

#[test]
fn a_staging_folder_from_a_cut_short_start_is_ignored_and_replaced() {
    let dir = test_dir("sf-migrate-stale");
    std::fs::write(dir.join("snippets.json"), LEGACY_090).unwrap();
    std::fs::create_dir_all(dir.join("snippets.migrating")).unwrap();
    std::fs::write(
        dir.join("snippets.migrating/Junk.json"),
        r#"{"id": 99, "name": "Junk", "snippets": []}"#,
    )
    .unwrap();
    let s = store_in(&dir);
    assert!(s.snippets_in_files);
    assert!(!dir.join("snippets.migrating").exists());
    assert!(!s.folders.iter().any(|f| f.name == "Junk"));
    assert_eq!(files(&dir).len(), 3);
}

#[test]
fn both_snippets_json_and_the_folder_present_uses_the_files() {
    // A start cut short between putting the folder in place and renaming snippets.json.
    let dir = test_dir("sf-migrate-both");
    std::fs::write(dir.join("snippets.json"), LEGACY_090).unwrap();
    let first = store_in(&dir);
    std::fs::rename(
        dir.join("snippets.json.migrated"),
        dir.join("snippets.json"),
    )
    .unwrap();
    let again = store_in(&dir);
    assert_eq!(
        serde_json::to_value(&again.folders).unwrap(),
        serde_json::to_value(&first.folders).unwrap()
    );
    assert!(dir.join("snippets.json").is_file(), "never touched");
}

#[test]
fn an_unreadable_snippets_json_is_never_replaced_by_files() {
    let dir = test_dir("sf-unreadable-legacy");
    // A folder where the file should be: it can't be read, and isn't JSON either.
    std::fs::create_dir_all(dir.join("snippets.json")).unwrap();
    let mut s = store_in(&dir);
    assert!(!s.may_write("snippets.json"));
    assert!(!s.snippets_in_files);
    s.add_text_snippet(None, "t", "c");
    s.save().unwrap();
    assert!(
        !dir.join("snippets").exists(),
        "no folder would hide it later"
    );
}

#[test]
fn a_new_install_starts_with_files() {
    let dir = test_dir("sf-new");
    let mut s = store_in(&dir);
    assert!(s.snippets_in_files && !s.folders.is_empty());
    s.save().unwrap();
    assert!(!dir.join("snippets.json").exists());
    assert_eq!(files(&dir).len(), 2, "{:?}", files(&dir));
    assert_eq!(store_in(&dir).folders.len(), s.folders.len());
}

#[test]
fn a_broken_snippets_json_is_set_aside_as_before() {
    let dir = test_dir("sf-legacy-broken");
    std::fs::write(dir.join("snippets.json"), b"{ not json").unwrap();
    let s = store_in(&dir);
    assert!(s.folders.is_empty());
    let aside = std::fs::read_dir(&dir).unwrap().flatten().any(|e| {
        e.file_name()
            .to_string_lossy()
            .starts_with("snippets.json.unreadable-")
    });
    assert!(aside);
}

// ------------------------------------------------------------------------------ crashes

/// A rename is one step. A save cut short right after it (before the new content was written)
/// leaves one file, under the new name, with the old content.
#[test]
fn a_crash_after_the_rename_leaves_one_file_not_two() {
    let dir = test_dir("sf-crash-rename");
    let root = dir.join(DIR);
    let mut folders = vec![folder(1, "Before", None, vec![sn(2, "a")])];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    // The rename of a save that was cut short: the process died before writing the content.
    std::fs::rename(root.join("Before.json"), root.join("After.json")).unwrap();
    let s = store_in(&dir);
    assert_eq!(real(&s), 1);
    assert_eq!(s.folders.iter().find(|f| !f.loose).unwrap().name, "Before");
    // The next save, with the name changed, finishes the job.
    folders[0].name = "After".into();
    let mut s = s;
    s.folders.iter_mut().find(|f| !f.loose).unwrap().name = "After".into();
    s.save().unwrap();
    assert_eq!(files(&dir), ["After.json"]);
    assert!(
        std::fs::read_to_string(root.join("After.json"))
            .unwrap()
            .contains("\"name\": \"After\"")
    );
}

/// A temporary file left by a write that was cut short is not a folder, and the real file is
/// whole.
#[test]
fn a_crash_while_writing_leaves_the_old_file_whole() {
    let dir = test_dir("sf-crash-write");
    let root = dir.join(DIR);
    let folders = vec![folder(1, "Work", None, vec![sn(2, "a")])];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    std::fs::write(root.join("Work.tmp"), b"{\"id\": 1, \"na").unwrap();
    let s = store_in(&dir);
    assert!(s.snippet_aside.is_empty());
    assert_eq!(real(&s), 1);
    assert_eq!(
        s.folders.iter().find(|f| !f.loose).unwrap().snippets.len(),
        1
    );
}

/// Both files there (an older copy was never removed): both folders are kept, nothing is lost.
#[test]
fn a_leftover_old_copy_is_kept_as_a_second_folder() {
    let dir = test_dir("sf-crash-old-copy");
    let root = dir.join(DIR);
    let folders = vec![folder(1, "Old", None, vec![sn(2, "a")])];
    let mut st = State::default();
    assert!(save(&root, &folders, &mut st).is_empty());
    std::fs::copy(root.join("Old.json"), root.join("New.json")).unwrap();
    let mut s = store_in(&dir);
    assert_eq!(real(&s), 2);
    s.save().unwrap();
    assert_eq!(real(&store_in(&dir)), 2);
}

// ------------------------------------------------------------------------------ errors

#[cfg(unix)]
#[test]
fn a_save_that_cannot_write_says_which_file() {
    let dir = test_dir("sf-save-error");
    let mut s = store_in(&dir);
    s.folders = vec![folder(1, "Work", None, vec![])];
    s.next_id = 10;
    s.save().unwrap();
    let root = dir.join(DIR);
    if !crate::store::tests::make_read_only(&root) {
        return;
    }
    s.add_text_snippet(Some(1), "t", "c");
    let e = s.save().unwrap_err();
    crate::store::tests::make_writable(&root);
    let said = e.to_string();
    assert!(said.contains("snippets/Work.json"), "{said}");
    assert!(s.dirty && s.save_error.is_some());
    // Once it can be written, the next save writes it all.
    s.save().unwrap();
    assert!(s.save_error.is_none());
    assert!(
        std::fs::read_to_string(root.join("Work.json"))
            .unwrap()
            .contains("\"c\"")
            || std::fs::read_to_string(root.join("Work.json"))
                .unwrap()
                .contains("content")
    );
}

// ------------------------------------------------------------------------------ backups

#[test]
fn restoring_a_backup_writes_folder_files() {
    use crate::importer;
    let dir = test_dir("sf-backup");
    let mut s = store_in(&dir);
    s.folders = vec![folder(1, "Mine", None, vec![sn(2, "m")])];
    s.next_id = 10;
    s.save().unwrap();
    let export = importer::export_json(&s, &s.folders).unwrap();
    let text = String::from_utf8(export).unwrap();
    // The export is still one list of folders (the format didn't change).
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v.as_array().is_some_and(|a| a.len() == 1));
    let file = importer::parse_snippets(&text).unwrap();
    let other = test_dir("sf-backup-other");
    let mut t = store_in(&other);
    t.folders = vec![folder(100, "Theirs", None, vec![sn(101, "t")])];
    t.next_id = 200;
    importer::merge_folders(&mut t, file, None);
    t.save().unwrap();
    let names: Vec<String> = files(&other);
    assert!(names.contains(&"Mine.json".to_string()), "{names:?}");
    assert!(names.contains(&"Theirs.json".to_string()), "{names:?}");
    assert!(!other.join("snippets.json").exists());
}
