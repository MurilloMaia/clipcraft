use super::*;

fn settings(path: &str, mark: &[u8]) -> Settings {
    Settings {
        backup_folder: path.to_owned(),
        backup_folder_bookmark: STANDARD.encode(mark),
        ..Settings::default()
    }
}

#[test]
fn a_folder_that_moved_keeps_being_used_where_it_is() {
    let mut s = settings("/old", b"mark");
    let changed = reopen_with(
        &mut s,
        |_| Some((PathBuf::from("/new"), true)),
        |_| "fresh".to_owned(),
    );
    assert!(changed);
    assert_eq!(s.backup_folder, "/new");
    assert_eq!(s.backup_folder_bookmark, "fresh");
}

#[test]
fn a_folder_that_cannot_be_opened_is_kept_for_the_next_start() {
    let mut s = settings("/away", b"mark");
    assert!(!reopen_with(&mut s, |_| None, |_| String::new()));
    assert_eq!(s.backup_folder, "/away");
    assert_eq!(s.backup_folder_bookmark, STANDARD.encode(b"mark"));
}

#[test]
fn a_folder_without_a_bookmark_is_left_alone() {
    let mut s = Settings {
        backup_folder: "/picked-elsewhere".to_owned(),
        ..Settings::default()
    };
    assert!(!reopen_with(
        &mut s,
        |_| Some((PathBuf::from("/other"), false)),
        |_| String::new()
    ));
    assert_eq!(s.backup_folder, "/picked-elsewhere");
}
