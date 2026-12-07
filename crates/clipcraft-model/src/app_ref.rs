//! An app, as a copy or an "Exclude apps" entry names it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRef {
    pub name: String,
    /// Bundle id on macOS, program path on Windows (may be empty when typed by hand).
    pub id: String,
    /// Where the app lives, for showing its icon (may be empty).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
}

impl AppRef {
    pub fn matches(&self, other: &AppRef) -> bool {
        let (a, b) = (self.id.to_lowercase(), other.id.to_lowercase());
        // Same app, or one of its helpers (e.g. "com.vendor.app" and "com.vendor.app.helper").
        let id_match = !a.is_empty()
            && !b.is_empty()
            && (a == b
                || (a.matches('.').count() >= 2 && b.starts_with(&format!("{a}.")))
                || (b.matches('.').count() >= 2 && a.starts_with(&format!("{b}."))));
        id_match || (!self.name.is_empty() && self.name.eq_ignore_ascii_case(&other.name))
    }

    /// Does a clipboard data type say the copy came from this app? Apps often add a type
    /// named after themselves (1Password: "com.agilebits.onepassword").
    pub fn owns_type(&self, ty: &str) -> bool {
        let ty = ty.to_lowercase();
        if ty.starts_with("public.")
            || ty.starts_with("com.apple.")
            || ty.starts_with("org.nspasteboard.")
            || ty.starts_with("ns")
        {
            return false;
        }
        let id = self.id.to_lowercase();
        // The vendor part of the bundle id ("com.vendor"), when it is specific enough.
        let vendor: String = id.split('.').take(2).collect::<Vec<_>>().join(".");
        let squashed: String = self
            .name
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        let mut keys: Vec<String> = Vec::new();
        if !id.is_empty() {
            keys.push(id.clone());
        }
        if vendor.matches('.').count() == 1
            && vendor.len() > 6
            && !["com.google", "com.microsoft"].contains(&vendor.as_str())
        {
            keys.push(vendor);
        }
        if squashed.len() >= 4 {
            keys.push(squashed.clone());
        }
        // Well-known password managers whose clipboard type differs from their app id.
        for (name, extra) in [
            ("1password", &["agilebits", "onepassword"][..]),
            ("bitwarden", &["bitwarden"][..]),
            ("keepassxc", &["keepassxc"][..]),
            ("keeweb", &["keeweb"][..]),
            ("lastpass", &["lastpass"][..]),
            ("dashlane", &["dashlane"][..]),
            ("enpass", &["enpass", "sinew"][..]),
            ("proton", &["proton"][..]),
        ] {
            if squashed.contains(name) || id.contains(name) {
                keys.extend(extra.iter().map(std::string::ToString::to_string));
            }
        }
        keys.iter().any(|k| ty.contains(k.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app's path is left out while empty, and an older file without it reads as empty.
    #[test]
    fn the_path_is_written_only_when_known() {
        let old: AppRef =
            serde_json::from_str(r#"{"name":"Mail","id":"com.vendor.mail"}"#).unwrap();
        assert!(old.path.is_empty());
        assert_eq!(
            serde_json::to_string(&old).unwrap(),
            r#"{"name":"Mail","id":"com.vendor.mail"}"#
        );
    }
}
