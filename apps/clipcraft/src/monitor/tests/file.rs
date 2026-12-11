use super::super::*;
use crate::platform::Marks;
use crate::store::ClipData;
use std::path::PathBuf;

fn list(p: &[&str]) -> Vec<PathBuf> {
    p.iter().map(PathBuf::from).collect()
}

fn app(name: &str, id: &str) -> AppRef {
    AppRef {
        name: name.into(),
        id: id.into(),
        path: String::new(),
    }
}

fn copy(s: &mut Store, paths: &[&str]) -> bool {
    note_files_copy(s, &list(paths), &Marks::default(), None, None, false, false)
}

/// A copy of files becomes one Files item with its paths in order, and the app it came from.
#[test]
fn copied_files_are_saved_as_their_paths() {
    let mut s = Store::empty(None);
    let finder = app("Finder", "com.apple.finder");
    assert!(note_files_copy(
        &mut s,
        &list(&["/Users/a/My File.pdf", "/Users/a/b.txt"]),
        &Marks::default(),
        Some(&finder),
        None,
        false,
        false
    ));
    assert_eq!(s.clips.len(), 1);
    let c = &s.clips[0];
    assert_eq!(
        c.files().unwrap(),
        ["/Users/a/My File.pdf", "/Users/a/b.txt"]
    );
    assert_eq!(c.source.as_ref().map(|a| a.name.as_str()), Some("Finder"));
    assert_eq!(c.hash, hash_files(c.files().unwrap()));
    // The watcher knows it as seen, so the next pass leaves it alone.
    assert_eq!(
        s.last_seen,
        files_hash(&list(&["/Users/a/My File.pdf", "/Users/a/b.txt"]))
    );
    assert!(s.last_copy.saved);
    // The same files again are not added twice.
    copy(&mut s, &["/Users/a/My File.pdf", "/Users/a/b.txt"]);
    assert_eq!(s.clips.len(), 1);
}

/// An app on the Exclude list, a pause, "Ignore next copy" and the Files switch each keep
/// the paths out; so does a copy that is not a clean list (never saved in part).
#[test]
fn files_follow_the_rules_of_text() {
    let mut s = Store::empty(None);
    s.settings
        .excluded_apps
        .push(app("Secret Notes", "com.x.notes"));
    let notes = app("Secret Notes", "com.x.notes");
    assert!(!note_files_copy(
        &mut s,
        &list(&["/a/b"]),
        &Marks::default(),
        Some(&notes),
        None,
        false,
        false
    ));
    assert!(s.clips.is_empty(), "from an excluded app");
    assert_eq!(s.last_copy.reason, "excluded app");
    // Switched away right after copying: the app that was in front before counts too.
    assert!(!note_files_copy(
        &mut s,
        &list(&["/a/c"]),
        &Marks::default(),
        None,
        Some(&notes),
        false,
        false
    ));
    assert!(s.clips.is_empty());

    assert!(!note_files_copy(
        &mut s,
        &list(&["/a/d"]),
        &Marks::default(),
        None,
        None,
        true,
        false
    ));
    assert!(s.clips.is_empty(), "paused");

    s.ignore_next = true;
    copy(&mut s, &["/a/e"]);
    assert!(s.clips.is_empty(), "ignore next copy");
    assert!(!s.ignore_next);

    s.settings.save_files = false;
    copy(&mut s, &["/a/f"]);
    assert!(s.clips.is_empty(), "Files switched off");
    s.settings.save_files = true;

    // Short-lived (one-time) copies are never saved.
    let marks = Marks {
        transient: true,
        ..Default::default()
    };
    note_files_copy(&mut s, &list(&["/a/g"]), &marks, None, None, false, false);
    assert!(s.clips.is_empty());

    // Not paths: relative, with a line break, or too many. Nothing is kept in part.
    copy(&mut s, &["/a/ok", "relative/x"]);
    copy(&mut s, &["/a/ok", "/a/line\nbreak"]);
    let many: Vec<String> = (0..=clipcraft_model::files::MAX_FILES)
        .map(|i| format!("/many/{i}"))
        .collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    copy(&mut s, &many);
    assert!(s.clips.is_empty());
    assert_eq!(s.last_seen, files_hash(&list(&many)), "noticed once");

    copy(&mut s, &["/a/ok"]);
    assert_eq!(s.clips.len(), 1);
}

/// "Don't save text like this" patterns apply to each path, as to text.
#[test]
fn ignore_patterns_apply_to_paths() {
    let mut s = Store::empty(None);
    s.settings.add_dont_save_pattern("(?i)password");
    copy(&mut s, &["/a/ok.txt", "/a/My Passwords.csv"]);
    assert!(s.clips.is_empty());
    copy(&mut s, &["/a/ok.txt"]);
    assert_eq!(s.clips.len(), 1);
}

/// What was on the clipboard when ClipCraft started is not a new copy; a different one is.
#[test]
fn the_first_pass_does_not_repeat_the_newest_item() {
    let mut s = Store::empty(None);
    copy(&mut s, &["/a/1"]);
    let id = s.clips[0].id;
    let again = |s: &mut Store, p: &[&str]| {
        note_files_copy(s, &list(p), &Marks::default(), None, None, false, true)
    };
    assert!(!again(&mut s, &["/a/1"]) && s.clips.len() == 1 && s.clips[0].id == id);
    assert!(again(&mut s, &["/a/2"]));
    assert!(matches!(&s.clips[0].data, ClipData::Files { paths } if paths == &["/a/2"]));
}

/// Windows and Linux paths are kept as they are written.
#[test]
fn paths_of_other_systems_are_kept_as_written() {
    let mut s = Store::empty(None);
    copy(
        &mut s,
        &["C:\\Users\\Ana\\a b.txt", "\\\\srv\\share\\c.txt"],
    );
    copy(&mut s, &["/home/ana/ü.txt"]);
    assert_eq!(s.clips.len(), 2);
    assert_eq!(s.clips[1].files().unwrap()[0], "C:\\Users\\Ana\\a b.txt");
    assert_eq!(s.clips[0].files().unwrap()[0], "/home/ana/ü.txt");
}
