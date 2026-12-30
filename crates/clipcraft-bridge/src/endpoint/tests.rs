use super::*;

#[test]
fn the_endpoint_is_in_the_data_folder() {
    let d = Path::new("/data/ClipCraft");
    assert_eq!(socket_path(d), d.join("control.sock"));
    assert_eq!(pipe_file(d), d.join("control.pipe"));
}

#[test]
fn only_a_pipe_name_with_a_full_random_part_is_one() {
    let nonce = "0123456789abcdef0123456789abcdef";
    assert!(is_pipe_name(&pipe_name(nonce)));
    for bad in [
        "",
        r"\\.\pipe\other",
        &pipe_name("0123"),
        &pipe_name("0123456789ABCDEF0123456789ABCDEF"),
        &pipe_name("0123456789abcdef0123456789abcdeg"),
        &format!("{}x", pipe_name(nonce)),
        r"\\server\pipe\clipcraft-control-0123456789abcdef0123456789abcdef",
    ] {
        assert!(!is_pipe_name(bad), "{bad:?}");
    }
}

#[test]
fn the_variable_wins_unless_it_is_empty() {
    let default = Some(PathBuf::from("/default"));
    assert_eq!(
        data_dir(Some("/tmp/x".into()), default.clone()),
        Some(PathBuf::from("/tmp/x"))
    );
    assert_eq!(data_dir(Some(OsString::new()), default.clone()), default);
    assert_eq!(data_dir(None, default.clone()), default);
    assert_eq!(data_dir(None, None), None);
}

/// A data folder whose socket path would be too long for macOS (the folder shared with the
/// Mac App Store edition, #512) gets a short socket in the home folder's caches, named after
/// the folder: under the limit, the same every time, and different for another folder. A short
/// folder keeps its socket inside.
#[test]
fn a_long_data_folder_gets_a_short_socket_on_macos() {
    let home = Path::new("/Users/someone");
    let long = home.join(
        "Library/Containers/br.com.zairon.clipcraft/Data/Library/Application Support/ClipCraft",
    );
    let short = Path::new("/tmp/d");
    assert_eq!(socket_path_in(short, Some(home)), short.join(SOCKET_FILE));
    let path = socket_path_in(&long, Some(home));
    if cfg!(target_os = "macos") {
        assert!(path.as_os_str().len() <= MACOS_SOCKET_PATH_MAX);
        assert!(path.starts_with(home.join("Library/Caches/ClipCraft")));
        assert_eq!(path, socket_path_in(&long, Some(home)));
        assert_ne!(path, socket_path_in(&long.join("x"), Some(home)));
    } else {
        assert_eq!(path, long.join(SOCKET_FILE));
    }
}
