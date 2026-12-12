use super::*;

/// The app's path is left out while empty, and an older file without it reads as empty.
#[test]
fn the_path_is_written_only_when_known() {
    let old: AppRef = serde_json::from_str(r#"{"name":"Mail","id":"com.vendor.mail"}"#).unwrap();
    assert!(old.path.is_empty());
    assert_eq!(
        serde_json::to_string(&old).unwrap(),
        r#"{"name":"Mail","id":"com.vendor.mail"}"#
    );
}
