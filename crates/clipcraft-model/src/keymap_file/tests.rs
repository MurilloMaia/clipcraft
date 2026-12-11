use super::*;

fn read(json: &str) -> KeymapFile {
    lenient(&mut serde_json::Deserializer::from_str(json)).unwrap()
}

#[test]
fn an_object_is_kept_as_read() {
    let json = r#"{"macos":{"window.pause":["Alt+Cmd+J"],"x.later":{"a":1}},"plan9":{"y":[]}}"#;
    let file = read(json);
    assert!(!file.is_empty());
    assert_eq!(serde_json::to_string(&file).unwrap(), json);
    assert_eq!(file.system("macos").len(), 2);
    assert!(file.system("windows").is_empty());
}

#[test]
fn anything_else_reads_as_no_changes() {
    for json in ["null", "3", "\"x\"", "[1]", "true", "{}"] {
        assert!(read(json).is_empty(), "{json}");
    }
    // A system map that is not an object is kept and written back (a later version's), and
    // reads as having no entries.
    let file = read(r#"{"macos":[1,2]}"#);
    assert!(!file.is_empty(), "it is not dropped from the file");
    assert!(file.system("macos").is_empty());
}

#[test]
fn setting_one_system_leaves_the_others() {
    let mut file = read(r#"{"windows":{"a":["Ctrl+J"]},"later":{"z":1}}"#);
    file.set_system("macos", vec![("b".into(), serde_json::json!([]))]);
    assert_eq!(
        serde_json::to_string(&file).unwrap(),
        r#"{"windows":{"a":["Ctrl+J"]},"later":{"z":1},"macos":{"b":[]}}"#
    );
    file.set_system("macos", vec![]);
    file.set_system("windows", vec![]);
    assert_eq!(
        serde_json::to_string(&file).unwrap(),
        r#"{"later":{"z":1}}"#
    );
}

#[test]
fn a_system_of_another_shape_is_never_overwritten() {
    let mut file = read(r#"{"macos":"later shape"}"#);
    file.set_system("macos", vec![("a".into(), serde_json::json!(["F2"]))]);
    assert_eq!(
        serde_json::to_string(&file).unwrap(),
        r#"{"macos":"later shape"}"#
    );
}
