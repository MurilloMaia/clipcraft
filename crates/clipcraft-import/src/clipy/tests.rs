use super::*;

#[test]
fn reads_clipy_settings_by_name() {
    let mut d = plist::Dictionary::new();
    d.insert(
        "kCPYPrefMaxHistorySizeKey".into(),
        plist::Value::Integer(3000.into()),
    );
    d.insert(
        "kCPYPrefNumberOfItemsPlaceInlineKey".into(),
        plist::Value::Integer(0.into()),
    );
    d.insert(
        "kCPYPrefNumberOfItemsPlaceInsideFolderKey".into(),
        plist::Value::Integer(30.into()),
    );
    d.insert(
        "kCPYPrefInputPasteCommandKey".into(),
        plist::Value::Boolean(true),
    );
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"));
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("prefs.plist");
    plist::Value::Dictionary(d).to_file_xml(&p).unwrap();
    let prefs = read_clipy_prefs(&p).unwrap();
    let mut st = Settings::default();
    prefs.apply(&mut st);
    assert_eq!(st.max_history, 3000);
    assert_eq!(st.tray_inline, 0);
    assert_eq!(st.group_size, 30);
    assert!(st.auto_paste);
}
