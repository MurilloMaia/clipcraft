//! Bringing things over from Clipy (settings and exported snippets), and backups.
//!
//! Clipy keeps its settings in the macOS preferences file `com.clipy-app.Clipy.plist`; the
//! keys are recognized loosely by name, so small differences between versions still match.
//! Its history lives in its own database, which can't be read, so history isn't imported.
//! Snippets come from Clipy's "Export" (Edit Snippets → Export), an XML file.

use crate::store::{Folder, Settings, Snippet, SortBy, Store};
use std::path::{Path, PathBuf};

/// Where Clipy's settings file would be, if Clipy was ever used on this computer.
pub fn clipy_prefs_path() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let p = dirs::home_dir()?.join("Library/Preferences/com.clipy-app.Clipy.plist");
    p.exists().then_some(p)
}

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
    for (k, v) in dict.iter() {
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
        } else if has("storetypes") {
            if let Some(types) = v.as_dictionary() {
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
    }
    Some(p)
}

impl ClipyPrefs {
    /// (what, value) lines to show before importing.
    pub fn describe(&self) -> Vec<(&'static str, String)> {
        let yes = |b: bool| if b { crate::i18n::t("on") } else { crate::i18n::t("off") }.to_string();
        let mut out = Vec::new();
        let mut push = |what: &'static str, v: Option<String>| {
            if let Some(v) = v {
                out.push((what, v));
            }
        };
        push("Items to remember", self.max_history.map(|n| n.to_string()));
        push("Items shown at the top level", self.inline_items.map(|n| n.to_string()));
        push("Items per folder", self.folder_items.map(|n| n.to_string()));
        push("Maximum text length", self.title_length.map(|n| n.to_string()));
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

// ------------------------------------------------------------------ snippets (XML export)

fn unescape(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(s);
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#10;", "\n")
        .replace("&#13;", "\r")
        .replace("&amp;", "&")
}

/// The text of the first `<tag>…</tag>` in `s`.
fn first(s: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let a = s.find(&open)? + open.len();
    let b = s[a..].find(&close)? + a;
    Some(unescape(&s[a..b]))
}

/// Every `<tag>…</tag>` block in `s`.
fn blocks<'a>(s: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = s[from..].find(&open) {
        let a = from + i + open.len();
        let Some(j) = s[a..].find(&close) else { break };
        out.push(&s[a..a + j]);
        from = a + j + close.len();
    }
    out
}

/// Read a snippets file exported from Clipy (folders → snippets with title and content).
/// Also accepts ClipCraft's own JSON export.
pub fn read_snippets_file(path: &Path) -> Result<Vec<Folder>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    if text.trim_start().starts_with('[') {
        return serde_json::from_str::<Vec<Folder>>(&text).map_err(|e| e.to_string());
    }
    let mut folders = Vec::new();
    for f in blocks(&text, "folder") {
        // The folder's own title comes before its <snippets> list.
        let head = f.split("<snippets>").next().unwrap_or(f);
        let name = first(head, "title").unwrap_or_else(|| "Imported".into());
        let snippets = blocks(f, "snippet")
            .into_iter()
            .map(|sn| Snippet {
                id: 0,
                title: first(sn, "title").unwrap_or_else(|| "Snippet".into()),
                content: first(sn, "content").unwrap_or_default(),
                ..Default::default()
            })
            .collect();
        folders.push(Folder { id: 0, name, enabled: true, snippets, ..Default::default() });
    }
    if folders.is_empty() {
        Err(crate::i18n::t("No folders or snippets were found in that file.").to_string())
    } else {
        Ok(folders)
    }
}

/// "Added 1 folder with 3 snippets." (singular and plural right in both languages, #40).
pub fn added_message(folders: usize, snippets: usize) -> String {
    use crate::i18n::{tf, tn};
    tf("Added {} with {}.", &[&tn(folders, "{} folder", "{} folders"), &tn(snippets, "{} snippet", "{} snippets")])
}

/// What an import did (see `merge_folders`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// Folders that did not exist yet and were added.
    pub new_folders: usize,
    /// Snippets added (to new or to existing folders).
    pub snippets: usize,
    /// Snippets left out because the same one (title, text, picture) was already there.
    pub skipped: usize,
    /// Shortcuts left empty because another folder, snippet or app action already uses them.
    pub cleared_shortcuts: usize,
}

/// A shortcut in a form two spellings of the same keys share ("CmdOrCtrl+Shift+V" and
/// "shift+cmdorctrl+v"): the hot key's id when it parses, else the trimmed lowercase text.
fn shortcut_key(hotkey: &str) -> Option<String> {
    let text = hotkey.trim();
    if text.is_empty() {
        return None;
    }
    use std::str::FromStr;
    Some(match global_hotkey::hotkey::HotKey::from_str(text) {
        Ok(h) => format!("#{}", h.id()),
        Err(_) => text.to_lowercase(),
    })
}

/// Every shortcut in use: the app's own actions, every folder's and every snippet's.
fn shortcuts_in_use(store: &Store) -> std::collections::HashSet<String> {
    let s = &store.settings;
    let actions = [&s.hotkey_history, &s.hotkey_snippets, &s.hotkey_secrets, &s.hotkey_clear, &s.hotkey_settings];
    let mut used: std::collections::HashSet<String> = actions.iter().filter_map(|h| shortcut_key(h)).collect();
    for f in &store.folders {
        used.extend(shortcut_key(&f.hotkey));
        used.extend(f.snippets.iter().filter_map(|sn| shortcut_key(&sn.hotkey)));
    }
    used
}

/// Keeps `hotkey` if nothing uses it yet (and marks it used); empties it otherwise.
fn claim_shortcut(hotkey: &mut String, used: &mut std::collections::HashSet<String>, cleared: &mut usize) {
    if let Some(k) = shortcut_key(hotkey) {
        if !used.insert(k) {
            hotkey.clear();
            *cleared += 1;
        }
    }
}

/// The same snippet: title, text and picture size alike.
fn same_snippet(a: &Snippet, b: &Snippet) -> bool {
    a.title == b.title && a.content == b.content && a.image == b.image
}

/// Bring imported folders in without making copies of what is already here.
///
/// - `into: Some(id)`: from a folder's own pop-over. Every imported snippet goes into that
///   folder; the folder keeps its name and its shortcut.
/// - `into: None`: from All snippets, the empty Snippets screen or the welcome. A folder whose
///   name matches an existing one (any capitals) is merged into it; the others are added.
///
/// Either way a snippet that is already in the target folder is skipped, every new item gets a
/// fresh id, and a shortcut that something else already uses is left empty, so an export read
/// back in never makes two folders or snippets answer the same keys.
pub fn merge_folders(store: &mut Store, folders: Vec<Folder>, into: Option<u64>) -> Imported {
    let mut out = Imported::default();
    let mut used = shortcuts_in_use(store);
    let into = into.filter(|id| store.folders.iter().any(|f| f.id == *id));
    for mut f in folders {
        let target = into.or_else(|| {
            let name = f.name.trim().to_lowercase();
            store.folders.iter().find(|x| x.name.trim().to_lowercase() == name).map(|x| x.id)
        });
        let ti = match target.and_then(|id| store.folders.iter().position(|x| x.id == id)) {
            Some(i) => i,
            None => {
                f.id = store.new_id();
                claim_shortcut(&mut f.hotkey, &mut used, &mut out.cleared_shortcuts);
                let snippets = std::mem::take(&mut f.snippets);
                store.folders.push(f);
                out.new_folders += 1;
                for mut sn in snippets {
                    // Duplicates inside the file itself are skipped too.
                    if store.folders.last().unwrap().snippets.iter().any(|x| same_snippet(x, &sn)) {
                        out.skipped += 1;
                        continue;
                    }
                    sn.id = store.new_id();
                    claim_shortcut(&mut sn.hotkey, &mut used, &mut out.cleared_shortcuts);
                    store.folders.last_mut().unwrap().snippets.push(sn);
                    out.snippets += 1;
                }
                continue;
            }
        };
        for mut sn in f.snippets {
            if store.folders[ti].snippets.iter().any(|x| same_snippet(x, &sn)) {
                out.skipped += 1;
                continue;
            }
            sn.id = store.new_id();
            claim_shortcut(&mut sn.hotkey, &mut used, &mut out.cleared_shortcuts);
            store.folders[ti].snippets.push(sn);
            out.snippets += 1;
        }
    }
    store.touch();
    out
}

/// The message after an import: what was added, then what was skipped or left without its
/// shortcut. `folder`: the folder it was imported into (from its own pop-over).
pub fn imported_message(r: Imported, folder: Option<&str>) -> String {
    use crate::i18n::{t, tf, tn};
    let mut parts = vec![if r.snippets == 0 && r.new_folders == 0 {
        t("Nothing new: those snippets are already here.").to_string()
    } else if let Some(name) = folder {
        tf("Added to “{}”: {}.", &[&name, &tn(r.snippets, "{} snippet", "{} snippets")])
    } else if r.new_folders == 0 {
        tf("Added {}.", &[&tn(r.snippets, "{} snippet", "{} snippets")])
    } else {
        added_message(r.new_folders, r.snippets)
    }];
    if r.skipped > 0 && (r.snippets > 0 || r.new_folders > 0) {
        parts.push(tn(r.skipped, "{} was already there and was skipped.", "{} were already there and were skipped."));
    }
    if r.cleared_shortcuts > 0 {
        parts.push(tn(r.cleared_shortcuts, "{} shortcut was already in use and was left empty.", "{} shortcuts were already in use and were left empty."));
    }
    parts.join(" ")
}

// ------------------------------------------------------------------ backup

/// Everything worth keeping, as JSON: settings, snippets, saved history text and secret
/// names (never secret values, which stay in the system vault).
pub fn backup_json(store: &Store) -> String {
    let history: Vec<serde_json::Value> = store
        .clips
        .iter()
        .filter(|c| c.sensitive.is_none())
        .filter_map(|c| {
            c.text().map(|t| {
                serde_json::json!({
                    "text": t,
                    "copied": crate::store::local_time(c.created),
                    "pinned": c.pinned,
                })
            })
        })
        .collect();
    let secrets: Vec<&str> = store.secrets.iter().map(|s| s.name.as_str()).collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "app": "ClipCraft",
        "version": env!("CARGO_PKG_VERSION"),
        "settings": store.settings,
        "snippets": store.folders,
        "history": history,
        "secret_names": secrets,
    }))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_message_counts_in_both_languages() {
        use crate::i18n::{Language, set_language};
        set_language(Language::English);
        assert_eq!(added_message(1, 1), "Added 1 folder with 1 snippet.");
        assert_eq!(added_message(2, 5), "Added 2 folders with 5 snippets.");
        set_language(Language::Portuguese);
        assert_eq!(added_message(1, 3), "1 pasta e 3 snippets adicionados.");
        set_language(Language::English);
    }

    #[test]
    fn reads_clipy_snippet_export() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<folders>
  <folder>
    <title>python</title>
    <snippets>
      <snippet><title>main</title><content>if __name__ == "__main__":&#10;    main()</content></snippet>
      <snippet><title>a &amp; b</title><content>&lt;b&gt;</content></snippet>
    </snippets>
  </folder>
  <folder><title>personal-information</title><snippets></snippets></folder>
</folders>"#;
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("snippets.xml");
        std::fs::write(&p, xml).unwrap();
        let f = read_snippets_file(&p).unwrap();
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].name, "python");
        assert_eq!(f[0].snippets.len(), 2);
        assert_eq!(f[0].snippets[0].content, "if __name__ == \"__main__\":\n    main()");
        assert_eq!(f[0].snippets[1].title, "a & b");
        assert_eq!(f[1].name, "personal-information");
    }

    #[test]
    fn reads_clipy_settings_by_name() {
        let mut d = plist::Dictionary::new();
        d.insert("kCPYPrefMaxHistorySizeKey".into(), plist::Value::Integer(3000.into()));
        d.insert("kCPYPrefNumberOfItemsPlaceInlineKey".into(), plist::Value::Integer(0.into()));
        d.insert("kCPYPrefNumberOfItemsPlaceInsideFolderKey".into(), plist::Value::Integer(30.into()));
        d.insert("kCPYPrefInputPasteCommandKey".into(), plist::Value::Boolean(true));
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
