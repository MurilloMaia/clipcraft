use super::*;

/// The permission bits of `path`.
pub(crate) fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).expect("there").permissions().mode() & 0o777
}

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("private-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn folders_and_files_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let d = scratch("modes");
    dir(&d).unwrap();
    assert_eq!(mode(&d), 0o700);
    let f = d.join("export.json");
    // An existing file that anyone could read is tightened when written over.
    std::fs::write(&f, b"old").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
    write(&f, b"new").unwrap();
    assert_eq!(mode(&f), 0o600);
    assert_eq!(std::fs::read(&f).unwrap(), b"new");
    let fresh = d.join("backup.json");
    write(&fresh, b"x").unwrap();
    assert_eq!(mode(&fresh), 0o600);
    // A missing file is fine.
    file(&d.join("missing")).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_existing_data_folder_is_tightened_at_start() {
    use std::os::unix::fs::PermissionsExt;
    let d = scratch("tighten");
    std::fs::create_dir_all(d.join("images")).unwrap();
    for f in ["history.db", "settings.json"] {
        std::fs::write(d.join(f), b"x").unwrap();
        std::fs::set_permissions(d.join(f), std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(d.join("images"), std::fs::Permissions::from_mode(0o755)).unwrap();
    tighten_data_dir(&d);
    assert_eq!(mode(&d), 0o700);
    assert_eq!(mode(&d.join("images")), 0o700);
    assert_eq!(mode(&d.join("history.db")), 0o600);
    assert_eq!(mode(&d.join("settings.json")), 0o600);
    // Only taken away, never given: an unreadable file stays unreadable.
    std::fs::set_permissions(d.join("history.db"), std::fs::Permissions::from_mode(0o044)).unwrap();
    tighten_data_dir(&d);
    assert_eq!(mode(&d.join("history.db")), 0o000);
    let _ = std::fs::remove_dir_all(&d);
}
