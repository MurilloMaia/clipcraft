#[cfg(target_os = "linux")]
use super::super::imp::find_in_path;
#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;

#[cfg(target_os = "linux")]
#[test]
fn tesseract_is_found_only_as_an_executable_file_in_the_path() {
    let dir = std::env::temp_dir().join(format!("clipcraft-ocr-path-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("tesseract");
    std::fs::write(&file, "#!/bin/sh\n").unwrap();
    let path = std::env::join_paths([&dir]).unwrap();
    assert_eq!(
        find_in_path("tesseract", Some(&path)),
        None,
        "not executable yet"
    );
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(find_in_path("tesseract", Some(&path)), Some(file));
    assert_eq!(find_in_path("tesseract", None), None);
    let _ = std::fs::remove_dir_all(&dir);
}
