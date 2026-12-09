//! Settings → Shortcuts (#366): the person's changes to the in-app shortcuts, kept in
//! `settings.json` under `keymap`.
//!
//! ```json
//! "keymap": {
//!   "macos":   { "window.pause": ["Alt+Cmd+J"], "window.clear": [] },
//!   "windows": { "window.pause": ["Ctrl+Alt+J"] }
//! }
//! ```
//!
//! One map per system (the defaults differ per system, and a backup can be restored on another
//! one). A key is an action's stable id; its value is the action's whole list of chords, `[]`
//! meaning "no key"; an action that is not there has its default, so a default that changes in
//! a later version reaches everyone who did not change it. The key is left out of the file
//! until the first change, so a file from a person who never remaps is what 0.14 writes.
//!
//! This type only holds the values as they were read: what a chord means, and what to do with
//! one that cannot be read, is `clipcraft-keymap`'s. Everything is kept as it was read (an
//! unknown system, an unknown id, a value of another shape) and written back, so a newer
//! version's entry survives this one. An older build reads `settings.json` with no
//! `deny_unknown_fields`: it ignores the key, loads the rest and does not set the file aside.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The `keymap` field: system name → (action id → value).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct KeymapFile(Map<String, Value>);

impl KeymapFile {
    /// Nothing changed (so the field is left out of the file).
    pub fn is_empty(&self) -> bool {
        self.0
            .values()
            .all(|v| v.as_object().is_some_and(Map::is_empty))
    }

    /// The saved entries of one system (`macos`, `windows`, `linux`), in file order. A system
    /// whose value is not an object has none.
    pub fn system(&self, name: &str) -> Vec<(&str, &Value)> {
        self.0
            .get(name)
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, v)| (k.as_str(), v)).collect())
            .unwrap_or_default()
    }

    /// Replace one system's entries; the other systems' stay as they are. An empty list removes
    /// the system's map. A system whose value was not an object (a later version's shape) is
    /// left alone: this build never overwrites what it cannot read.
    pub fn set_system(&mut self, name: &str, entries: Vec<(String, Value)>) {
        if self.0.get(name).is_some_and(|v| !v.is_object()) {
            return;
        }
        if entries.is_empty() {
            self.0.remove(name);
        } else {
            self.0.insert(
                name.to_string(),
                Value::Object(entries.into_iter().collect()),
            );
        }
    }
}

/// The reader of the field: anything that is not an object reads as no changes, and the rest of
/// the file still loads.
pub fn lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<KeymapFile, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(match v {
        Value::Object(m) => KeymapFile(m),
        _ => KeymapFile::default(),
    })
}

#[cfg(test)]
mod tests {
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
}
