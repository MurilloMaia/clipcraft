use super::*;

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("clipcraft-guard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn guard(
    debug: bool,
    a: &[&str],
    data: Option<&Path>,
    allow: Option<&str>,
    real: &Path,
) -> Result<(), GuardError> {
    data_guard(
        debug,
        &args(a),
        data.map(Path::as_os_str),
        allow.map(OsStr::new),
        Some(real),
    )
}

fn refused(r: &Result<(), GuardError>) -> bool {
    matches!(r, Err(GuardError::RealDataDir(_)))
}

#[test]
fn debug_without_data_dir_refuses() {
    let real = temp("real-a");
    assert_eq!(
        guard(true, &["clipcraft"], None, None, &real),
        Err(GuardError::NoDataDir)
    );
    assert_eq!(
        guard(true, &["clipcraft", "--hidden"], None, None, &real),
        Err(GuardError::NoDataDir)
    );
    let _ = std::fs::remove_dir_all(&real);
}

#[test]
fn debug_with_the_real_folder_refuses() {
    let real = temp("real-b");
    let a = ["clipcraft"];
    assert!(refused(&guard(true, &a, Some(&real), None, &real)));
    // A dotted spelling of the same folder.
    let dotted = real.join("x").join("..");
    assert!(refused(&guard(true, &a, Some(&dotted), None, &real)));
    // Inside the real folder, also when it doesn't exist yet.
    let inside = real.join("not-there-yet");
    assert!(refused(&guard(true, &a, Some(&inside), None, &real)));
    // --screenshot doesn't make the real folder acceptable.
    let shot = ["clipcraft", "--screenshot", "a.png"];
    assert!(refused(&guard(true, &shot, Some(&real), None, &real)));
    let _ = std::fs::remove_dir_all(&real);
}

#[cfg(unix)]
#[test]
fn debug_with_a_symlink_to_the_real_folder_refuses() {
    let real = temp("real-c");
    let link = std::env::temp_dir().join(format!("clipcraft-guard-link-{}", std::process::id()));
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let a = ["clipcraft"];
    let direct = guard(true, &a, Some(&link), None, &real);
    // Through the link, to a folder that doesn't exist yet.
    let below = guard(true, &a, Some(&link.join("new")), None, &real);
    // The default folder is the link, the data dir the target.
    let reversed = guard(true, &a, Some(&real), None, &link);
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_dir_all(&real);
    assert!(refused(&direct) && refused(&below) && refused(&reversed));
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
fn the_real_folder_is_compared_without_case() {
    let real = temp("real-d");
    let shouted = PathBuf::from(real.to_string_lossy().to_uppercase());
    let r = guard(true, &["clipcraft"], Some(&shouted), None, &real);
    let _ = std::fs::remove_dir_all(&real);
    assert!(refused(&r), "{r:?}");
}

#[test]
fn debug_with_a_temporary_folder_passes() {
    let real = temp("real-e");
    let other = temp("other-e");
    let a = ["clipcraft"];
    assert_eq!(guard(true, &a, Some(&other), None, &real), Ok(()));
    // A folder that only shares a name prefix with the real one is another folder.
    let sibling = PathBuf::from(format!("{}-2", real.display()));
    assert_eq!(guard(true, &a, Some(&sibling), None, &real), Ok(()));
    let _ = std::fs::remove_dir_all(&real);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn debug_screenshot_passes_without_a_data_dir() {
    let real = temp("real-f");
    let a = ["clipcraft", "--screenshot", "a.png"];
    assert_eq!(guard(true, &a, None, None, &real), Ok(()));
    let _ = std::fs::remove_dir_all(&real);
}

#[test]
fn allow_real_data_lets_a_debug_build_through_only_when_it_is_1() {
    let real = temp("real-g");
    let a = ["clipcraft"];
    assert_eq!(guard(true, &a, None, Some("1"), &real), Ok(()));
    assert_eq!(guard(true, &a, Some(&real), Some("1"), &real), Ok(()));
    for v in ["", "0", "true", "yes"] {
        assert!(guard(true, &a, None, Some(v), &real).is_err(), "{v:?}");
    }
    let _ = std::fs::remove_dir_all(&real);
}

#[test]
fn a_release_build_always_passes() {
    let real = temp("real-h");
    let a = ["clipcraft"];
    assert_eq!(guard(false, &a, None, None, &real), Ok(()));
    assert_eq!(guard(false, &a, Some(&real), None, &real), Ok(()));
    let _ = std::fs::remove_dir_all(&real);
}

#[test]
fn no_default_folder_still_needs_a_data_dir() {
    let a = args(&["clipcraft"]);
    assert_eq!(
        data_guard(true, &a, None, None, None),
        Err(GuardError::NoDataDir)
    );
    assert_eq!(
        data_guard(true, &a, Some(OsStr::new("x")), None, None),
        Ok(())
    );
}

#[cfg(unix)]
#[test]
fn a_non_unicode_argument_is_not_a_screenshot_and_does_not_panic() {
    use std::os::unix::ffi::OsStrExt;
    let real = temp("real-i");
    let mut a = args(&["clipcraft"]);
    a.push(OsStr::from_bytes(b"\xff").to_os_string());
    assert_eq!(
        data_guard(true, &a, None, None, Some(&real)),
        Err(GuardError::NoDataDir)
    );
    a.push(OsString::from("--screenshot"));
    assert_eq!(data_guard(true, &a, None, None, Some(&real)), Ok(()));
    let _ = std::fs::remove_dir_all(&real);
}

#[test]
fn headless_needs_its_own_folder_in_every_build() {
    let real = temp("real-j");
    let other = temp("other-j");
    let a = ["clipcraft", "--headless"];
    for debug in [true, false] {
        // No folder, or the real one: refused even in a release build, and even with the
        // owner's switch.
        for allow in [None, Some("1")] {
            assert_eq!(
                guard(debug, &a, None, allow, &real),
                Err(GuardError::HeadlessWithoutFolder)
            );
            let r = guard(debug, &a, Some(&real), allow, &real);
            assert!(
                matches!(r, Err(GuardError::HeadlessOnRealFolder(_))),
                "{r:?}"
            );
            let inside = real.join("not-there-yet");
            let r = guard(debug, &a, Some(&inside), allow, &real);
            assert!(
                matches!(r, Err(GuardError::HeadlessOnRealFolder(_))),
                "{r:?}"
            );
        }
        assert_eq!(guard(debug, &a, Some(&other), None, &real), Ok(()));
    }
    // --screenshot with it makes no difference.
    let both = ["clipcraft", "--headless", "--screenshot", "a.png"];
    assert_eq!(
        guard(false, &both, None, None, &real),
        Err(GuardError::HeadlessWithoutFolder)
    );
    let _ = std::fs::remove_dir_all(&real);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn the_message_names_the_safe_command() {
    let text = GuardError::NoDataDir.to_string();
    assert!(text.contains("CLIPCRAFT_DATA_DIR=$(mktemp -d) cargo run -p clipcraft"));
}
