use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("clipcraft-cli-guard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_debug_build_needs_a_folder_that_is_not_the_real_one() {
    let real = temp("real");
    let other = temp("other");
    let g = |data: Option<&Path>, allow: Option<&str>| {
        data_guard(
            true,
            data.map(Path::as_os_str),
            allow.map(OsStr::new),
            Some(&real),
        )
    };
    assert_eq!(g(None, None), Err(GuardError::NoDataDir));
    assert_eq!(
        data_guard(true, Some(OsStr::new("")), None, Some(&real)),
        Err(GuardError::NoDataDir)
    );
    assert!(matches!(
        g(Some(&real), None),
        Err(GuardError::RealDataDir(_))
    ));
    assert!(matches!(
        g(Some(&real.join("inside")), None),
        Err(GuardError::RealDataDir(_))
    ));
    assert!(matches!(
        g(Some(&real.join("x").join("..")), None),
        Err(GuardError::RealDataDir(_))
    ));
    assert_eq!(g(Some(&other), None), Ok(()));
    // Only the owner's own "1" opens the real one.
    assert_eq!(g(None, Some("1")), Ok(()));
    assert!(g(None, Some("true")).is_err());
    let _ = std::fs::remove_dir_all(&real);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn a_release_build_always_passes() {
    assert_eq!(
        data_guard(false, None, None, Some(Path::new("/real"))),
        Ok(())
    );
}

#[cfg(unix)]
#[test]
fn a_link_to_the_real_folder_is_the_real_folder() {
    let real = temp("real-link");
    let link = std::env::temp_dir().join(format!("clipcraft-cli-guard-ln-{}", std::process::id()));
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let r = data_guard(true, Some(link.as_os_str()), None, Some(&real));
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_dir_all(&real);
    assert!(matches!(r, Err(GuardError::RealDataDir(_))));
}
