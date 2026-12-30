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

/// The store edition can't open a chosen folder that has no bookmark (picked in the website
/// edition, #512); the default folder, a folder with a bookmark, and every other edition can.
#[test]
fn a_folder_without_a_bookmark_is_unreachable_only_in_the_store_edition() {
    assert!(!reachable_in(true, "/picked-in-website", ""));
    assert!(reachable_in(true, "/picked-here", "bWFyaw=="));
    assert!(reachable_in(true, "", ""));
    assert!(reachable_in(false, "/picked-in-website", ""));
}

/// Picking the same folder again in an edition that makes no bookmark keeps the store
/// edition's one; picking another folder drops it, since it names the old folder.
#[test]
fn choosing_keeps_a_bookmark_only_for_the_same_folder() {
    let none = |_: &Path| String::new();
    let mut path = "/same".to_owned();
    let mut mark = "store-mark".to_owned();
    choose_with(&mut path, &mut mark, Path::new("/same"), none);
    assert_eq!((path.as_str(), mark.as_str()), ("/same", "store-mark"));
    choose_with(&mut path, &mut mark, Path::new("/other"), none);
    assert_eq!((path.as_str(), mark.as_str()), ("/other", ""));
    // The store edition always takes the fresh bookmark it made.
    choose_with(&mut path, &mut mark, Path::new("/other"), |_| {
        "fresh".to_owned()
    });
    assert_eq!(mark, "fresh");
}
