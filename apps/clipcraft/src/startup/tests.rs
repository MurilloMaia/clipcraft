use super::*;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("clipcraft-startup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The update leaves the marker; the next start reads it once and it is gone.
#[test]
fn the_update_marker_is_read_once() {
    let dir = temp_dir("once");
    assert!(!take_update_relaunch(&dir, 1000), "no marker, no relaunch");
    note_update_relaunch(&dir, 1000).unwrap();
    assert!(take_update_relaunch(&dir, 1000 + 5));
    assert!(!dir.join(UPDATE_MARKER).exists(), "it is removed");
    assert!(
        !take_update_relaunch(&dir, 1000 + 6),
        "and counts only once"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A marker from an update that never relaunched (the person quit instead) is not a
/// relaunch later on, and still goes.
#[test]
fn an_old_or_unreadable_marker_is_not_a_relaunch_but_goes() {
    let dir = temp_dir("old");
    note_update_relaunch(&dir, 1000).unwrap();
    assert!(!take_update_relaunch(
        &dir,
        1000 + UPDATE_MARKER_MAX_AGE_SECS + 1
    ));
    assert!(!dir.join(UPDATE_MARKER).exists());
    std::fs::write(dir.join(UPDATE_MARKER), "not a number").unwrap();
    assert!(!take_update_relaunch(&dir, 1000));
    assert!(!dir.join(UPDATE_MARKER).exists());
    // Exactly at the limit still counts.
    note_update_relaunch(&dir, 1000).unwrap();
    assert!(take_update_relaunch(
        &dir,
        1000 + UPDATE_MARKER_MAX_AGE_SECS
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_clock_counts_from_start() {
    start();
    let a = elapsed_ms();
    assert!(elapsed_ms() >= a);
}
