//! Clipy's settings (its macOS preferences file) read as what ClipCraft has a counterpart for.
//! The keys are recognized loosely by name, so small differences between versions still match.

use clipcraft_model::{Settings, SortBy};
use std::path::Path;

/// Settings found in Clipy that have a ClipCraft counterpart.
#[derive(Default, Clone, Debug)]
pub struct ClipyPrefs {
    pub max_history: Option<usize>,
    pub inline_items: Option<usize>,
    pub folder_items: Option<usize>,
    pub title_length: Option<usize>,
    pub reorder: Option<bool>,
    pub paste: Option<bool>,
    pub numbers: Option<bool>,
    pub numbers_from_zero: Option<bool>,
    pub images_in_menu: Option<bool>,
    pub clear_item: Option<bool>,
    pub confirm_clear: Option<bool>,
    pub color_preview: Option<bool>,
    pub replace_same: Option<bool>,
    pub save_same: Option<bool>,
    pub icons_in_menu: Option<bool>,
    pub show_icon: Option<bool>,
    pub save_text: Option<bool>,
    pub save_images: Option<bool>,
}

fn num(v: &plist::Value) -> Option<i64> {
    v.as_signed_integer()
        .or_else(|| v.as_unsigned_integer().map(|u| u as i64))
        .or_else(|| v.as_real().map(|r| r as i64))
        .or_else(|| v.as_boolean().map(|b| b as i64))
        .or_else(|| v.as_string().and_then(|s| s.trim().parse().ok()))
}

fn flag(v: &plist::Value) -> Option<bool> {
    v.as_boolean().or_else(|| num(v).map(|n| n != 0))
}

pub fn read_clipy_prefs(path: &Path) -> Option<ClipyPrefs> {
    let value = plist::Value::from_file(path).ok()?;
    let dict = value.as_dictionary()?;
    let mut p = ClipyPrefs::default();
    for (k, v) in dict {
        let key = k.to_lowercase();
        let has = |s: &str| key.contains(s);
        if has("maxhistorysize") {
            p.max_history = num(v).map(|n| n.max(1) as usize);
        } else if has("placeinline") {
            p.inline_items = num(v).map(|n| n.max(0) as usize);
        } else if has("placeinsidefolder") {
            p.folder_items = num(v).map(|n| n.max(1) as usize);
        } else if has("titlelength") {
            p.title_length = num(v).map(|n| n.max(10) as usize);
        } else if has("reorderclips") {
            p.reorder = flag(v);
        } else if has("inputpastecommand") || has("pasteafter") {
            p.paste = flag(v);
        } else if has("startwithzero") || has("numberingfromzero") || has("startnumberingatzero") {
            p.numbers_from_zero = flag(v);
        } else if has("markedwithnumbers") {
            p.numbers = flag(v);
        } else if has("showimageinthemenu") || has("showimage") {
            p.images_in_menu = flag(v);
        } else if has("addclearhistorymenuitem") {
            p.clear_item = flag(v);
        } else if has("alertbeforeclearhistory") {
            p.confirm_clear = flag(v);
        } else if has("colorpreview") {
            p.color_preview = flag(v);
        } else if has("overwritesamehist") {
            p.replace_same = flag(v);
        } else if has("copysamehist") {
            p.save_same = flag(v);
        } else if has("showiconinthemenu") {
            p.icons_in_menu = flag(v);
        } else if has("showstatusitem") {
            p.show_icon = flag(v);
        } else if has("storetypes")
            && let Some(types) = v.as_dictionary()
        {
            let on = |names: &[&str]| {
                types
                    .iter()
                    .filter(|(t, _)| names.iter().any(|n| t.to_lowercase().contains(n)))
                    .any(|(_, v)| flag(v).unwrap_or(false))
            };
            p.save_text = Some(on(&["string", "rtf", "url", "html"]));
            p.save_images = Some(on(&["tiff", "png", "pdf", "image"]));
        }
    }
    Some(p)
}

impl ClipyPrefs {
    /// (what, value) lines to show before importing.
    pub fn describe(&self) -> Vec<(&'static str, String)> {
        let yes = |b: bool| {
            if b {
                clipcraft_i18n::t("on")
            } else {
                clipcraft_i18n::t("off")
            }
            .to_string()
        };
        let mut out = Vec::new();
        let mut push = |what: &'static str, v: Option<String>| {
            if let Some(v) = v {
                out.push((what, v));
            }
        };
        push("Items to remember", self.max_history.map(|n| n.to_string()));
        push(
            "Items shown at the top level",
            self.inline_items.map(|n| n.to_string()),
        );
        push("Items per folder", self.folder_items.map(|n| n.to_string()));
        push(
            "Maximum text length",
            self.title_length.map(|n| n.to_string()),
        );
        push("Move used items to the top", self.reorder.map(yes));
        push("Paste automatically", self.paste.map(yes));
        push("Number the items", self.numbers.map(yes));
        push("Start numbering at 0", self.numbers_from_zero.map(yes));
        push("Show pictures in the menu", self.images_in_menu.map(yes));
        push("Clear history menu item", self.clear_item.map(yes));
        push("Ask before clearing", self.confirm_clear.map(yes));
        push("Color swatches", self.color_preview.map(yes));
        push("Replace the previous entry", self.replace_same.map(yes));
        push("Save repeated copies", self.save_same.map(yes));
        push("Icons in the menu", self.icons_in_menu.map(yes));
        push("Show the menu-bar icon", self.show_icon.map(yes));
        push("Remember copied text", self.save_text.map(yes));
        push("Remember copied pictures", self.save_images.map(yes));
        out
    }

    pub fn apply(&self, st: &mut Settings) {
        if let Some(v) = self.max_history {
            st.max_history = v.clamp(5, 10_000);
        }
        if let Some(v) = self.inline_items {
            st.tray_inline = v.min(50);
        }
        if let Some(v) = self.folder_items {
            st.group_size = v.clamp(5, 100);
        }
        if let Some(v) = self.title_length {
            st.title_length = v.clamp(10, 200);
        }
        if let Some(v) = self.reorder {
            st.sort_by = if v { SortBy::LastUsed } else { SortBy::Copied };
        }
        if let Some(v) = self.paste {
            st.auto_paste = v;
        }
        if let Some(v) = self.numbers {
            st.show_numbers = v;
        }
        if let Some(v) = self.numbers_from_zero {
            st.numbers_from_zero = v;
        }
        if let Some(v) = self.images_in_menu {
            st.tray_show_images = v;
        }
        if let Some(v) = self.clear_item {
            st.tray_clear_item = v;
        }
        if let Some(v) = self.confirm_clear {
            st.confirm_clear = v;
        }
        if let Some(v) = self.color_preview {
            st.tray_color_preview = v;
        }
        if let Some(v) = self.replace_same {
            st.replace_duplicate = v;
        }
        if let Some(v) = self.save_same {
            st.save_duplicates = v;
        }
        if let Some(v) = self.icons_in_menu {
            st.tray_show_icons = v;
        }
        if let Some(v) = self.show_icon {
            st.show_tray = v;
        }
        if let Some(v) = self.save_text {
            st.save_text = v;
        }
        if let Some(v) = self.save_images {
            st.save_images = v;
        }
    }
}

#[cfg(test)]
mod tests {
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
}
