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
                crate::i18n::t("on")
            } else {
                crate::i18n::t("off")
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

// ------------------------------------------------------------------ snippets (XML export)

fn unescape(s: &str) -> String {
    let s = s.trim();
    let s = s
        .strip_prefix("<![CDATA[")
        .and_then(|x| x.strip_suffix("]]>"))
        .unwrap_or(s);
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

// ------------------------------------------------------------------ ClipCraft's own files

/// The key a picture snippet's PNG is kept under in an export (base64), next to its `image`
/// size. Files without it (made before #120) still import; their pictures just stay behind.
const PNG_KEY: &str = "png_base64";

/// A snippets file as read: its folders, and the pictures that came with their picture snippets.
#[derive(Debug, Default)]
pub struct SnippetsFile {
    pub folders: Vec<Folder>,
    /// PNG bytes by the snippet's id in `folders`. Snippet ids are numbered from 1 as the file is
    /// read (they are file-local: `merge_folders` gives every snippet a fresh one).
    pub pictures: std::collections::HashMap<u64, Vec<u8>>,
}

impl From<Vec<Folder>> for SnippetsFile {
    fn from(folders: Vec<Folder>) -> Self {
        Self {
            folders,
            pictures: Default::default(),
        }
    }
}

/// The PNG of a picture snippet: its file in the data folder, else the decoded picture in memory.
fn snippet_png(store: &Store, id: u64) -> Option<Vec<u8>> {
    if let Some(bytes) = store.image_path(id).and_then(|p| std::fs::read(p).ok()) {
        return Some(bytes);
    }
    let img = store.images.get(&id)?;
    let buf = image::RgbaImage::from_raw(img.0 as u32, img.1 as u32, img.2.clone())?;
    let mut out = std::io::Cursor::new(Vec::new());
    buf.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// `folders` as JSON, the way an export and a backup write them: each folder with its snippets,
/// and each picture snippet with its PNG under `PNG_KEY`. (Snippets never hold secret values.)
pub fn folders_json(store: &Store, folders: &[Folder]) -> serde_json::Value {
    use base64::Engine;
    // The tree goes along (`parent`, `loose`); an unused "No folder" does not.
    let folders = &crate::folder_tree::for_disk(folders);
    let mut v =
        serde_json::to_value(folders).unwrap_or_else(|_| serde_json::Value::Array(Vec::new()));
    let Some(list) = v.as_array_mut() else {
        return v;
    };
    for (f, fv) in folders.iter().zip(list.iter_mut()) {
        let Some(snips) = fv.get_mut("snippets").and_then(|x| x.as_array_mut()) else {
            continue;
        };
        for (sn, sv) in f.snippets.iter().zip(snips.iter_mut()) {
            if sn.image.is_none() {
                continue;
            }
            if let (Some(png), Some(obj)) = (snippet_png(store, sn.id), sv.as_object_mut()) {
                obj.insert(
                    PNG_KEY.into(),
                    base64::engine::general_purpose::STANDARD.encode(png).into(),
                );
            }
        }
    }
    v
}

/// Why a snippets file couldn't be read.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The file couldn't be read (the system's words).
    #[error(transparent)]
    Read(#[from] std::io::Error),
    /// It looks like JSON but isn't valid, or isn't ClipCraft's (the parser's words).
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// Read, but there was nothing to import in it.
    #[error(
        "{}",
        crate::i18n::t("No folders or snippets were found in that file.")
    )]
    Empty,
    /// Larger than `MAX_IMPORT_BYTES` (its size in bytes).
    #[error("{}", too_large_text(*.0))]
    TooLarge(u64),
    /// Its pictures together have more than `MAX_IMPORT_PIXELS`.
    #[error("{}", too_many_pixels_text())]
    TooManyPixels,
    /// Not a file of the kind this source reads (its name).
    #[error("{}", crate::i18n::tf("That doesn't look like a {} file.", &[.0]))]
    NotFormat(&'static str),
    /// Read, but nothing in it could be imported.
    #[error("{}", crate::i18n::t("Nothing to import was found in that file."))]
    Nothing,
}

/// The largest file an import reads: 256 MB. A backup holds history as text only (no
/// pictures), plus the picture snippets as PNG: 10,000 history items of 1 KB each and 50
/// screenshot snippets of about 3 MB come to roughly 220 MB. The whole file is read and parsed
/// in memory, so without a limit any file picked would be read whole.
pub const MAX_IMPORT_BYTES: u64 = 256 * 1024 * 1024;

/// The most pixels all the pictures in one import may have together: 1 billion (each is kept
/// decoded, 4 bytes a pixel, so at most 4 GB). Set so it never refuses what fits in
/// `MAX_IMPORT_BYTES` as real pictures: screenshots compress to about 0.15 to 0.6 bytes a pixel,
/// so 256 MB of base64 PNG (192 MB of PNG) holds roughly 300 million to 1.3 billion pixels,
/// about 65 5K-screen screenshots of 14.7 million pixels at the dense end. A PNG of a plain
/// picture is tiny, so a small file with many of them could otherwise ask for tens of
/// gigabytes. Each picture is still limited to `MAX_PICTURE_PIXELS`.
pub const MAX_IMPORT_PIXELS: u64 = 1_000_000_000;

const MB: u64 = 1024 * 1024;

fn too_large_text(size: u64) -> String {
    crate::i18n::tf(
        "That file is too large to import ({} MB; the most is {} MB).",
        &[&size.div_ceil(MB), &(MAX_IMPORT_BYTES / MB)],
    )
}

fn too_many_pixels_text() -> String {
    crate::i18n::tf(
        "The pictures in that file are too large to import together (the most is {} million pixels in all).",
        &[&(MAX_IMPORT_PIXELS / 1_000_000)],
    )
}

/// ClipCraft's export of `folders` (a JSON list of folders, read back by `read_snippets_file`).
pub fn export_json(store: &Store, folders: &[Folder]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec_pretty(&folders_json(store, folders))
}

/// Folders from ClipCraft's JSON: an export (a list of folders) or the `snippets` of a backup.
/// Each snippet gets a file-local id, and the picture it carries goes to `pictures`.
pub(crate) fn folders_from_json(list: Vec<serde_json::Value>) -> Result<SnippetsFile, ImportError> {
    use base64::Engine;
    let mut out = SnippetsFile::default();
    let mut next = 1;
    let mut pixels: u64 = 0;
    for mut fv in list {
        let mut pictures = Vec::new();
        if let Some(snips) = fv.get_mut("snippets").and_then(|x| x.as_array_mut()) {
            for sv in snips.iter_mut() {
                let png = sv.as_object_mut().and_then(|o| o.remove(PNG_KEY));
                pictures.push(png.and_then(|p| {
                    p.as_str().and_then(|b| {
                        base64::engine::general_purpose::STANDARD
                            .decode(b.trim())
                            .ok()
                    })
                }));
            }
        }
        let mut f: Folder = serde_json::from_value(fv)?;
        for (sn, png) in f.snippets.iter_mut().zip(pictures) {
            sn.id = next;
            next += 1;
            if let Some(png) = png {
                // Only a picture snippet's picture is decoded (`save_picture`), and only one
                // within `MAX_PICTURE_PIXELS`: those count towards the limit for the import.
                if sn.image.is_some()
                    && let Some(px) = png_pixels(&png).filter(|px| *px <= MAX_PICTURE_PIXELS)
                {
                    pixels += px;
                    if pixels > MAX_IMPORT_PIXELS {
                        return Err(ImportError::TooManyPixels);
                    }
                }
                out.pictures.insert(sn.id, png);
            }
        }
        out.folders.push(f);
    }
    // A tree that doesn't hold together (a parent that isn't there, one level too many) is
    // put right, never dropped.
    crate::folder_tree::repair(&mut out.folders);
    Ok(out)
}

/// Read a snippets file: ClipCraft's own JSON export, the snippets of a ClipCraft backup (and
/// nothing else from it: no history, settings or secrets), or Clipy's XML export (folders →
/// snippets with title and content).
/// A file larger than `MAX_IMPORT_BYTES` is refused before it is read.
pub fn read_snippets_file(path: &Path) -> Result<SnippetsFile, ImportError> {
    parse_snippets(&read_capped(path, MAX_IMPORT_BYTES)?)
}

/// The text of the file at `path`, if it is no larger than `max` bytes.
pub(crate) fn read_capped(path: &Path, max: u64) -> Result<String, ImportError> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size > max {
        return Err(ImportError::TooLarge(size));
    }
    // Read no more than the limit even if the file grows meanwhile.
    let mut text = String::new();
    file.take(max + 1).read_to_string(&mut text)?;
    if text.len() as u64 > max {
        return Err(ImportError::TooLarge(text.len() as u64));
    }
    Ok(text)
}

/// The text of a snippets file, read as [`read_snippets_file`] does (no file system: the
/// fuzz targets in `fuzz/` call this directly).
pub fn parse_snippets(text: &str) -> Result<SnippetsFile, ImportError> {
    let start = text.trim_start();
    if start.starts_with('[') {
        let list: Vec<serde_json::Value> = serde_json::from_str(text)?;
        return folders_from_json(list);
    }
    if start.starts_with('{') {
        let mut v: serde_json::Value = serde_json::from_str(text)?;
        return match v.get_mut("snippets").map(serde_json::Value::take) {
            Some(serde_json::Value::Array(list)) => folders_from_json(list),
            _ => Err(ImportError::Empty),
        };
    }
    let mut folders = Vec::new();
    for f in blocks(text, "folder") {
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
        folders.push(Folder {
            id: 0,
            name,
            enabled: true,
            snippets,
            ..Default::default()
        });
    }
    if folders.is_empty() {
        Err(ImportError::Empty)
    } else {
        Ok(folders.into())
    }
}

/// "Added 1 folder with 3 snippets." (singular and plural right in both languages, #40).
pub fn added_message(folders: usize, snippets: usize) -> String {
    use crate::i18n::{tf, tn};
    tf(
        "Added {} with {}.",
        &[
            &tn(folders, "{} folder", "{} folders"),
            &tn(snippets, "{} snippet", "{} snippets"),
        ],
    )
}

/// What an import did (see `merge_folders`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// Folders that did not exist yet and were added.
    pub new_folders: usize,
    /// Snippets added (to new or to existing folders).
    pub snippets: usize,
    /// Snippets left out because the same one (title, text, picture) was already there.
    pub skipped: usize,
    /// Shortcuts left empty because another folder, snippet or app action already uses them.
    pub cleared_shortcuts: usize,
    /// Shortcuts removed because they may not be global shortcuts at all
    /// (`hotkeys::check_shortcut`: a plain key, or one the system relies on such as ⌘V).
    pub refused_shortcuts: usize,
    /// Shortcuts that could be used, brought in switched off: the added items have no shortcut
    /// until the person says yes (`turn_on_shortcuts`).
    pub offered: Vec<OfferedShortcut>,
    /// How many of `offered` were turned on.
    pub turned_on: usize,
}

impl Imported {
    /// How many shortcuts came with the added folders and snippets.
    pub fn file_shortcuts(&self) -> usize {
        self.cleared_shortcuts + self.refused_shortcuts + self.offered.len()
    }
}

/// A shortcut that came with an imported folder or snippet and could be used, waiting for the
/// person's yes before it is set on the item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedShortcut {
    /// The added folder, or the one that holds the added snippet.
    pub folder: u64,
    /// The added snippet (None: the folder's own shortcut).
    pub snippet: Option<u64>,
    /// The folder's name or the snippet's title, for the question.
    pub label: String,
    /// The shortcut as it was in the file.
    pub hotkey: String,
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
    let actions = [
        &s.hotkey_history,
        &s.hotkey_snippets,
        &s.hotkey_secrets,
        &s.hotkey_clear,
        &s.hotkey_settings,
        &s.hotkey_queue,
    ];
    let mut used: std::collections::HashSet<String> =
        actions.iter().filter_map(|h| shortcut_key(h)).collect();
    for f in &store.folders {
        used.extend(shortcut_key(&f.hotkey));
        used.extend(f.snippets.iter().filter_map(|sn| shortcut_key(&sn.hotkey)));
    }
    used
}

/// An imported item's shortcut never takes effect on its own: it is always emptied here. One
/// that may be a global shortcut (`hotkeys::check_shortcut`) and that nothing uses yet is
/// marked used and offered (set again by `turn_on_shortcuts` after the person's yes); one the
/// rule refuses, or one already in use, is only counted.
fn claim_shortcut(
    hotkey: &mut String,
    label: &str,
    (folder, snippet): (u64, Option<u64>),
    used: &mut std::collections::HashSet<String>,
    out: &mut Imported,
) {
    let text = std::mem::take(hotkey).trim().to_string();
    let Some(k) = shortcut_key(&text) else {
        return;
    };
    if crate::hotkeys::check_shortcut(&text).is_err() {
        out.refused_shortcuts += 1;
    } else if !used.insert(k) {
        out.cleared_shortcuts += 1;
    } else {
        out.offered.push(OfferedShortcut {
            folder,
            snippet,
            label: label.to_string(),
            hotkey: text,
        });
    }
}

/// Set the shortcuts `merge_folders` offered, after the person said yes: each goes back on its
/// folder or snippet, if that item is still there without a shortcut, the shortcut still passes
/// `hotkeys::check_shortcut`, and nothing took it meanwhile. How many were set.
pub fn turn_on_shortcuts(store: &mut Store, offered: &[OfferedShortcut]) -> usize {
    let mut used = shortcuts_in_use(store);
    let mut set = 0;
    for o in offered {
        let Some(k) = shortcut_key(&o.hotkey) else {
            continue;
        };
        if crate::hotkeys::check_shortcut(&o.hotkey).is_err() || used.contains(&k) {
            continue;
        }
        let Some(f) = store.folders.iter_mut().find(|f| f.id == o.folder) else {
            continue;
        };
        let slot = match o.snippet {
            None => &mut f.hotkey,
            Some(id) => match f.snippets.iter_mut().find(|s| s.id == id) {
                Some(sn) => &mut sn.hotkey,
                None => continue,
            },
        };
        if slot.trim().is_empty() {
            *slot = o.hotkey.clone();
            used.insert(k);
            set += 1;
        }
    }
    if set > 0 {
        store.touch();
    }
    set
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
/// Either way a snippet that is already in the target folder is skipped and every new item gets
/// a fresh id. No shortcut from the file is set here (a shared file could otherwise take over
/// keys in every app): each one is refused, left empty because something already uses it, or
/// offered in `Imported::offered` for `turn_on_shortcuts` once the person says yes.
pub fn merge_folders(store: &mut Store, file: SnippetsFile, into: Option<u64>) -> Imported {
    let SnippetsFile {
        folders,
        mut pictures,
    } = file;
    let mut out = Imported::default();
    let mut used = shortcuts_in_use(store);
    let into = into.filter(|id| store.folders.iter().any(|f| f.id == *id));
    // The file's folder ids -> the folders they became here, so a sub-folder lands in the
    // folder its file put it in (a file's ids mean nothing here).
    let mut placed: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
    for mut f in folders {
        let (file_id, file_parent, was_loose) = (f.id, f.parent.take(), f.loose);
        f.loose = false;
        let parent = file_parent.and_then(|p| placed.get(&p).copied());
        let target = into
            .or_else(|| was_loose.then(|| store.ensure_loose()))
            .or_else(|| {
                // A folder with the name of one beside it (any capitals) is merged into it.
                let name = f.name.trim().to_lowercase();
                store
                    .folders
                    .iter()
                    .find(|x| {
                        !x.loose && x.parent == parent && x.name.trim().to_lowercase() == name
                    })
                    .map(|x| x.id)
            });
        let snippets = std::mem::take(&mut f.snippets);
        let target = match target {
            Some(id) => id,
            None => {
                f.id = store.new_id();
                let name = f.name.clone();
                claim_shortcut(&mut f.hotkey, &name, (f.id, None), &mut used, &mut out);
                let id = f.id;
                // Collapsed state is the person's own choice here, not the file's.
                f.collapsed = false;
                crate::folder_tree::add_folder(&mut store.folders, f, parent);
                out.new_folders += 1;
                id
            }
        };
        placed.insert(file_id, target);
        for mut sn in snippets {
            // Duplicates inside the file itself are skipped too.
            let Some(ti) = store.folders.iter().position(|x| x.id == target) else {
                break;
            };
            if store.folders[ti]
                .snippets
                .iter()
                .any(|x| same_snippet(x, &sn))
            {
                out.skipped += 1;
                continue;
            }
            let png = pictures.remove(&sn.id);
            sn.id = store.new_id();
            save_picture(store, &mut sn, png);
            let at = (target, Some(sn.id));
            let title = sn.title.clone();
            claim_shortcut(&mut sn.hotkey, &title, at, &mut used, &mut out);
            if let Some(ti) = store.folders.iter().position(|x| x.id == target) {
                store.folders[ti].snippets.push(sn);
                out.snippets += 1;
            }
        }
    }
    store.touch();
    out
}

/// Save the picture that came with an imported picture snippet as `images/<its new id>.png`
/// (and keep it decoded, like a picture just added; a file that can't be written now is
/// written by the next save, see `Store::put_image`). A picture that isn't a readable PNG is
/// dropped: the snippet comes in with its size only, as from a file made before #120.
fn save_picture(store: &mut Store, sn: &mut Snippet, png: Option<Vec<u8>>) {
    let Some(png) = png.filter(|_| sn.image.is_some()) else {
        return;
    };
    let Some(img) = decode_picture(&png) else {
        return;
    };
    let (w, h) = (img.width() as usize, img.height() as usize);
    sn.image = Some((w, h));
    store.put_image(sn.id, std::sync::Arc::new((w, h, img.into_raw())));
}

/// The most pixels an imported picture may have (an 8K screen has 33 million). A PNG compresses
/// a plain picture to almost nothing, so without this a small file could ask for gigabytes.
const MAX_PICTURE_PIXELS: u64 = 50_000_000;

/// An imported PNG as RGBA, if it is one and not larger than `MAX_PICTURE_PIXELS`. The size is
/// read from the header first, so an oversized picture is never decoded.
fn decode_picture(png: &[u8]) -> Option<image::RgbaImage> {
    if png_pixels(png)? > MAX_PICTURE_PIXELS {
        return None;
    }
    Some(png_reader(png).decode().ok()?.to_rgba8())
}

fn png_reader(png: &[u8]) -> image::ImageReader<std::io::Cursor<&[u8]>> {
    image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png)
}

/// How many pixels a PNG has, read from its header only (None: not a readable PNG).
fn png_pixels(png: &[u8]) -> Option<u64> {
    let (w, h) = png_reader(png).into_dimensions().ok()?;
    Some(u64::from(w) * u64::from(h))
}

/// The message after an import: what was added, then what was skipped, then how many shortcuts
/// came with the file and what became of each. `folder`: the folder it was imported into (from
/// its own pop-over).
pub fn imported_message(r: &Imported, folder: Option<&str>) -> String {
    use crate::i18n::{t, tf, tn};
    let mut parts = vec![if r.snippets == 0 && r.new_folders == 0 {
        t("Nothing new: those snippets are already here.").to_string()
    } else if let Some(name) = folder {
        tf(
            "Added to “{}”: {}.",
            &[&name, &tn(r.snippets, "{} snippet", "{} snippets")],
        )
    } else if r.new_folders == 0 {
        tf("Added {}.", &[&tn(r.snippets, "{} snippet", "{} snippets")])
    } else {
        added_message(r.new_folders, r.snippets)
    }];
    if r.skipped > 0 && (r.snippets > 0 || r.new_folders > 0) {
        parts.push(tn(
            r.skipped,
            "{} was already there and was skipped.",
            "{} were already there and were skipped.",
        ));
    }
    if r.file_shortcuts() > 0 {
        parts.push(tn(
            r.file_shortcuts(),
            "The file came with {} shortcut.",
            "The file came with {} shortcuts.",
        ));
    }
    if r.turned_on > 0 {
        parts.push(tn(r.turned_on, "{} was turned on.", "{} were turned on."));
    }
    let left_off = r.offered.len() - r.turned_on.min(r.offered.len());
    if left_off > 0 {
        parts.push(tn(
            left_off,
            "{} was left off: set it on the Snippets screen if you want it.",
            "{} were left off: set them on the Snippets screen if you want them.",
        ));
    }
    if r.refused_shortcuts > 0 {
        parts.push(tn(
            r.refused_shortcuts,
            "{} wasn't allowed (a plain key or one the system uses, like copy or paste) and was removed.",
            "{} weren't allowed (plain keys or ones the system uses, like copy or paste) and were removed.",
        ));
    }
    if r.cleared_shortcuts > 0 {
        parts.push(tn(
            r.cleared_shortcuts,
            "{} shortcut was already in use and was left empty.",
            "{} shortcuts were already in use and were left empty.",
        ));
    }
    parts.join(" ")
}

// ------------------------------------------------------------------ backup

/// Everything worth keeping, as JSON: settings, snippets, saved history text and secret
/// names (never secret values, which stay in the system vault).
pub fn backup_json(store: &Store) -> String {
    let history: Vec<serde_json::Value> = store
        .clips_pins_in_order()
        .into_iter()
        .filter(|c| c.sensitive.is_none())
        .filter_map(|c| {
            c.text().map(|t| {
                // A pin's title and place are kept: the order of the pinned items is the order they
                // are shown in, and `pin_title` is what the person called it (#228).
                let mut item = serde_json::json!({
                    "text": t,
                    "copied": crate::store::local_time(c.created),
                    "pinned": c.pinned,
                });
                if let Some(title) = c.pin_title() {
                    item["title"] = serde_json::Value::String(title.to_string());
                }
                if c.pinned && c.pin_order > 0 {
                    item["pin_order"] = serde_json::json!(c.pin_order);
                }
                // The formatting (#220), as plain strings (an older build ignores the keys).
                if let Some(r) = &c.rich {
                    if let Some(h) = &r.html {
                        item["html"] = serde_json::Value::String(h.to_string());
                    }
                    if let Some(x) = &r.rtf {
                        item["rtf"] = serde_json::Value::String(x.to_string());
                    }
                }
                item
            })
        })
        .collect();
    let secrets: Vec<&str> = store.secrets.iter().map(|s| s.name.as_str()).collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "app": "ClipCraft",
        "version": env!("CARGO_PKG_VERSION"),
        "settings": store.settings,
        // With each picture snippet's PNG, so a backup's snippets import whole (#120).
        "snippets": folders_json(store, &store.folders),
        "history": history,
        "secret_names": secrets,
    }))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Security review: a shared snippets file must not take over keys in every app. Its
    /// shortcuts are never set by the import itself; ones that are plain keys or that the
    /// system relies on are removed; usable ones wait for a yes; the message counts them all.
    #[test]
    fn imported_shortcuts_never_take_effect_on_their_own() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let file = parse_snippets(
            r#"[{"id": 9, "name": "Pack", "enabled": true, "hotkey": "Enter", "snippets": [
                {"id": 1, "title": "paste", "content": "a", "hotkey": "CmdOrCtrl+V"},
                {"id": 2, "title": "space", "content": "b", "hotkey": "Space"},
                {"id": 3, "title": "fine", "content": "c", "hotkey": "CmdOrCtrl+Alt+K"},
                {"id": 4, "title": "taken", "content": "d", "hotkey": "CmdOrCtrl+Shift+V"}
            ]}]"#,
        )
        .unwrap();
        let mut s = Store::empty(None);
        assert_eq!(s.settings.hotkey_history, "CmdOrCtrl+Shift+V");
        let mut r = merge_folders(&mut s, file, None);
        assert_eq!((r.new_folders, r.snippets), (1, 4));
        assert_eq!(r.refused_shortcuts, 3, "Enter, CmdOrCtrl+V, Space");
        assert_eq!(r.cleared_shortcuts, 1, "already the history shortcut");
        assert_eq!(r.offered.len(), 1);
        assert_eq!(r.offered[0].hotkey, "CmdOrCtrl+Alt+K");
        assert_eq!(r.offered[0].label, "fine");
        assert_eq!(r.file_shortcuts(), 5);
        let f = &s.folders[0];
        assert!(
            f.hotkey.is_empty() && f.snippets.iter().all(|sn| sn.hotkey.is_empty()),
            "nothing is set before a yes"
        );
        assert_eq!(
            imported_message(&r, None),
            "Added 1 folder with 4 snippets. The file came with 5 shortcuts. 1 was left off: set \
             it on the Snippets screen if you want it. 3 weren't allowed (plain keys or ones the \
             system uses, like copy or paste) and were removed. 1 shortcut was already in use and \
             was left empty."
        );

        // A yes sets the usable one, once.
        r.turned_on = turn_on_shortcuts(&mut s, &r.offered);
        assert_eq!(r.turned_on, 1);
        let fine = &s.folders[0].snippets[2];
        assert_eq!(
            (fine.title.as_str(), fine.hotkey.as_str()),
            ("fine", "CmdOrCtrl+Alt+K")
        );
        assert_eq!(turn_on_shortcuts(&mut s, &r.offered), 0, "already set");
        assert!(
            imported_message(&r, None)
                .contains("The file came with 5 shortcuts. 1 was turned on. 3 weren't allowed")
        );
    }

    /// Restoring one's own backup on a fresh install: every shortcut comes back with one yes.
    #[test]
    fn a_backups_shortcuts_come_back_with_one_yes() {
        let mut a = Store::empty(None);
        a.folders.push(Folder {
            id: 7,
            name: "Replies".into(),
            enabled: true,
            hotkey: "CmdOrCtrl+Alt+R".into(),
            snippets: vec![Snippet {
                id: 8,
                title: "Thanks".into(),
                content: "Thank you!".into(),
                hotkey: "CmdOrCtrl+Alt+T".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut fresh = Store::empty(None);
        let r = merge_folders(&mut fresh, parse_snippets(&backup_json(&a)).unwrap(), None);
        assert_eq!((r.refused_shortcuts, r.cleared_shortcuts), (0, 0));
        assert_eq!(turn_on_shortcuts(&mut fresh, &r.offered), 2);
        let f = &fresh.folders[0];
        assert_eq!(f.hotkey, "CmdOrCtrl+Alt+R");
        assert_eq!(f.snippets[0].hotkey, "CmdOrCtrl+Alt+T");
    }

    /// Security review: an import file larger than the limit is refused before it is read.
    #[test]
    fn an_oversized_import_file_is_refused() {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("import-size-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("big.json");
        std::fs::write(&p, format!("[{}]", " ".repeat(100))).unwrap();
        assert!(matches!(
            read_capped(&p, 50),
            Err(ImportError::TooLarge(102))
        ));
        assert_eq!(read_capped(&p, 102).unwrap().len(), 102);
        crate::i18n::set_language(crate::i18n::Language::English);
        assert_eq!(
            ImportError::TooLarge(300 * 1024 * 1024).to_string(),
            "That file is too large to import (300 MB; the most is 256 MB)."
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A PNG that is only a header claiming `w`×`h` pixels (enough for the size check).
    fn png_header(w: u32, h: u32) -> Vec<u8> {
        fn crc(bytes: &[u8]) -> u32 {
            let mut c = 0xFFFF_FFFFu32;
            for b in bytes {
                c ^= u32::from(*b);
                for _ in 0..8 {
                    c = if c & 1 == 1 {
                        0xEDB8_8320 ^ (c >> 1)
                    } else {
                        c >> 1
                    };
                }
            }
            !c
        }
        fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let mut body = kind.to_vec();
            body.extend(data);
            out.extend(&body);
            out.extend(crc(&body).to_be_bytes());
        }
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = w.to_be_bytes().to_vec();
        ihdr.extend(h.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &[0x78, 0x9c]);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    /// Security review: many pictures that are each within the limit, but together would ask
    /// for many gigabytes, make the import fail with a clear message (nothing is decoded).
    #[test]
    fn too_many_pixels_in_one_import_are_refused() {
        use base64::Engine;
        let side = 7000; // 49 million pixels: within MAX_PICTURE_PIXELS
        assert_eq!(png_pixels(&png_header(side, side)), Some(49_000_000));
        let file = |n: usize| {
            let png = base64::engine::general_purpose::STANDARD.encode(png_header(side, side));
            let snippets: Vec<serde_json::Value> = (0..n)
                .map(|i| {
                    serde_json::json!({"id": i, "title": format!("p{i}"), "content": "",
                        "image": [side, side], PNG_KEY: png})
                })
                .collect();
            serde_json::json!([{"id": 1, "name": "Big", "enabled": true, "snippets": snippets}])
                .to_string()
        };
        // 20 × 49 = 980 million: fits. 21 × 49 = 1,029 million: refused.
        assert_eq!(parse_snippets(&file(20)).unwrap().pictures.len(), 20);
        let err = parse_snippets(&file(21)).unwrap_err();
        assert!(matches!(err, ImportError::TooManyPixels));
        crate::i18n::set_language(crate::i18n::Language::English);
        assert_eq!(
            err.to_string(),
            "The pictures in that file are too large to import together (the most is 1000 \
             million pixels in all)."
        );
    }

    /// #128: an imported picture whose file can't be written is kept, not dropped: it stays
    /// in memory and the next save that can writes it.
    #[cfg(unix)]
    #[test]
    fn an_imported_picture_that_cant_be_written_is_written_later() {
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("import-images-read-only-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let images = dir.join("images");
        std::fs::create_dir_all(&images).unwrap();
        let rgba = vec![120u8; 2 * 2 * 4];
        let mut png = Vec::new();
        image::RgbaImage::from_raw(2, 2, rgba.clone())
            .unwrap()
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let file = SnippetsFile {
            folders: vec![Folder {
                id: 0,
                name: "Pictures".into(),
                enabled: true,
                snippets: vec![Snippet {
                    id: 1,
                    title: "Logo".into(),
                    image: Some((2, 2)),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            pictures: std::collections::HashMap::from([(1, png)]),
        };
        if !crate::store::tests::make_read_only(&images) {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        let mut s = Store::empty(Some(dir.clone()));
        let r = merge_folders(&mut s, file, None);
        assert_eq!(r.snippets, 1);
        let sn = s.folders[0].snippets[0].clone();
        assert_eq!(sn.image, Some((2, 2)));
        assert!(s.image(sn.id).is_some(), "kept in memory");
        assert!(s.save().is_err(), "the picture couldn't be written yet");
        crate::store::tests::make_writable(&images);
        s.save().unwrap();
        let back = image::open(images.join(format!("{}.png", sn.id)))
            .unwrap()
            .to_rgba8();
        assert_eq!(back.into_raw(), rgba);
        let _ = std::fs::remove_dir_all(&dir);
    }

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
        let f = read_snippets_file(&p).unwrap().folders;
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].name, "python");
        assert_eq!(f[0].snippets.len(), 2);
        assert_eq!(
            f[0].snippets[0].content,
            "if __name__ == \"__main__\":\n    main()"
        );
        assert_eq!(f[0].snippets[1].title, "a & b");
        assert_eq!(f[1].name, "personal-information");
    }

    /// #120: run `picture_snippets_in_one_data_dir` in a process of its own, with
    /// CLIPCRAFT_DATA_DIR set to a fresh temporary folder (setting it here would race the other
    /// tests).
    #[test]
    fn picture_snippets_survive_export_import_and_backups() {
        let dir =
            std::env::temp_dir().join(format!("clipcraft-snippet-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "importer::tests::picture_snippets_in_one_data_dir",
                "--ignored",
                "--test-threads=1",
            ])
            .env("CLIPCRAFT_DATA_DIR", &dir)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            out.status.success() && text.contains("1 passed"),
            "{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Run by `picture_snippets_survive_export_import_and_backups`, with CLIPCRAFT_DATA_DIR set.
    #[test]
    #[ignore = "run by picture_snippets_survive_export_import_and_backups with CLIPCRAFT_DATA_DIR set"]
    fn picture_snippets_in_one_data_dir() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("CLIPCRAFT_DATA_DIR")
                .expect("run by picture_snippets_survive_export_import_and_backups"),
        );
        assert_eq!(
            Store::default_dir().as_deref(),
            Some(dir.as_path()),
            "the store uses the temporary folder"
        );
        // A store on that folder (with secrets in memory: no system vault is touched).
        let open = |sub: &str| {
            let d = if sub.is_empty() {
                dir.clone()
            } else {
                dir.join(sub)
            };
            std::fs::create_dir_all(d.join("images")).unwrap(); // as Store::load does
            Store::empty(Some(d))
        };
        // Pictures are written (and deleted) by a save, so each look at the folder saves first.
        let files = |s: &mut Store| {
            s.save().unwrap();
            std::fs::read_dir(s.data_dir.as_ref().unwrap().join("images"))
                .unwrap()
                .count()
        };
        let pixels = |s: &mut Store, id: u64| {
            s.save().unwrap();
            image::open(s.image_path(id).unwrap()).unwrap().to_rgba8()
        };
        let picture_of = |f: &Folder| {
            f.snippets
                .iter()
                .find(|sn| sn.image.is_some())
                .unwrap()
                .clone()
        };
        let write = |name: &str, bytes: &[u8]| {
            let p = dir.join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };

        // A folder with a picture snippet (3 × 2, every pixel different, some see-through) and a
        // text snippet with a shortcut; and some history and a secret's name besides.
        let mut a = Store::empty(Store::default_dir());
        std::fs::create_dir_all(dir.join("images")).unwrap();
        let rgba: Vec<u8> = (0..3 * 2 * 4).map(|i| (i * 37 % 256) as u8).collect();
        assert!(a.add_image(3, 2, rgba.clone(), 7));
        let fid = a.new_id();
        a.folders.push(Folder {
            id: fid,
            name: "Pictures".into(),
            enabled: true,
            hotkey: "CmdOrCtrl+Alt+P".into(),
            ..Default::default()
        });
        let pic = a.add_snippet_from_clip(a.clips[0].id, Some(fid)).unwrap();
        let text = a.add_text_snippet(Some(fid), "Hello", "Hello there");
        a.snippet_mut(text).unwrap().hotkey = "CmdOrCtrl+Alt+H".into();
        a.add_text("some history".into());
        a.secrets.push(crate::secrets::SecretMeta {
            id: 99,
            name: "Wi-Fi".into(),
            created: 1,
            last_used: 0,
            uses: 0,
            fp: None,
            fp_mac: None,
        });
        let original = pixels(&mut a, pic);
        assert_eq!(original.as_raw(), &rgba);

        // Export, delete the folder (its picture file goes too), import: the picture comes back
        // under the snippet's new id, pixel for pixel.
        let export = write("pictures.json", &export_json(&a, &a.folders).unwrap());
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&export).unwrap()).unwrap();
        assert!(
            json[0]["snippets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s[PNG_KEY].is_string()),
            "the export carries the picture"
        );
        a.remove_snippet(pic);
        a.remove_snippet(text);
        a.folders.retain(|f| f.id != fid);
        let before = files(&mut a);
        let r = merge_folders(&mut a, read_snippets_file(&export).unwrap(), None);
        assert_eq!(
            (r.new_folders, r.snippets, r.skipped, r.cleared_shortcuts),
            (1, 2, 0, 0)
        );
        assert_eq!(r.refused_shortcuts, 0);
        assert!(!r.offered.is_empty(), "its shortcuts are offered");
        assert!(
            a.folders.last().unwrap().hotkey.is_empty(),
            "but not set before a yes"
        );
        assert_eq!(turn_on_shortcuts(&mut a, &r.offered), r.offered.len());
        let back = picture_of(a.folders.last().unwrap());
        assert_ne!(back.id, pic, "a fresh id");
        assert_eq!(back.image, Some((3, 2)));
        a.save().unwrap();
        assert!(
            a.image_path(back.id).unwrap().exists(),
            "images/<new id>.png is written"
        );
        assert_eq!(pixels(&mut a, back.id), original, "the same pixels");
        assert_eq!(
            a.image(back.id).unwrap().2,
            rgba,
            "and the same picture in memory"
        );
        assert_eq!(files(&mut a), before + 1);
        assert_eq!(
            a.folders.last().unwrap().hotkey,
            "CmdOrCtrl+Alt+P",
            "the shortcuts come along"
        );

        // Export → import twice more: nothing doubles, no picture file is left behind.
        let snippets = |s: &Store| s.folders.iter().map(|f| f.snippets.len()).sum::<usize>();
        let (folders_now, snippets_now, files_now) = (a.folders.len(), snippets(&a), files(&mut a));
        for _ in 0..2 {
            let again = write("again.json", &export_json(&a, &a.folders).unwrap());
            let r = merge_folders(&mut a, read_snippets_file(&again).unwrap(), None);
            assert_eq!((r.new_folders, r.snippets, r.cleared_shortcuts), (0, 0, 0));
            assert_eq!(
                (a.folders.len(), snippets(&a), files(&mut a)),
                (folders_now, snippets_now, files_now)
            );
        }

        // An export made before #120 (a plain list of folders, no picture data) still imports:
        // the picture snippet comes with its size only, as it always did.
        let mut old_folder = a.folders.last().unwrap().clone();
        old_folder.name = "Old pictures".into();
        let old = write(
            "old.json",
            &serde_json::to_vec_pretty(&[old_folder]).unwrap(),
        );
        let read = read_snippets_file(&old).unwrap();
        assert!(read.pictures.is_empty());
        let r = merge_folders(&mut a, read, None);
        assert_eq!((r.new_folders, r.snippets), (1, 2));
        assert_eq!(picture_of(a.folders.last().unwrap()).image, Some((3, 2)));
        assert_eq!(files(&mut a), files_now, "no picture to write");

        // A full backup: its snippets (and folders) come in, with their pictures, and nothing
        // else: no history, settings or secret names.
        let backup = write("backup.json", backup_json(&a).as_bytes());
        let mut c = open("restored");
        c.settings.max_history = 123;
        let r = merge_folders(&mut c, read_snippets_file(&backup).unwrap(), None);
        assert_eq!((r.new_folders, r.snippets), (a.folders.len(), snippets(&a)));
        assert!(
            c.clips.is_empty() && c.secrets.is_empty() && c.settings.max_history == 123,
            "snippets only"
        );
        let restored = picture_of(c.folders.iter().find(|f| f.name == "Pictures").unwrap());
        assert_eq!(pixels(&mut c, restored.id), original);
        assert_eq!(files(&mut c), 1, "the one picture that had its data");
        // The backup again, with the folder's name in other capitals: no duplicates.
        c.folders
            .iter_mut()
            .for_each(|f| f.name = f.name.to_uppercase());
        let r = merge_folders(&mut c, read_snippets_file(&backup).unwrap(), None);
        assert_eq!((r.new_folders, r.snippets), (0, 0));
        assert_eq!(files(&mut c), 1);
        // And into the store it came from: all already there.
        let r = merge_folders(&mut a, read_snippets_file(&backup).unwrap(), None);
        assert_eq!((r.new_folders, r.snippets), (0, 0));

        // A backup without snippets, or any other JSON object, says so.
        let empty = write("not-a-backup.json", br#"{"app":"ClipCraft","history":[]}"#);
        assert_eq!(
            read_snippets_file(&empty).unwrap_err().to_string(),
            "No folders or snippets were found in that file."
        );
    }

    /// An imported picture larger than `MAX_PICTURE_PIXELS` is dropped from its header alone, so
    /// a small file can't make an import decode (and keep in memory) a huge picture.
    #[test]
    fn oversized_imported_pictures_are_dropped() {
        let png = |w: u32, h: u32| {
            let mut out = Vec::new();
            image::RgbaImage::new(1, 1)
                .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
                .unwrap();
            // Give the 1 × 1 picture a larger size in its header (IHDR, after the 8-byte
            // signature and the chunk's length), with that chunk's checksum fixed to match.
            out[16..20].copy_from_slice(&w.to_be_bytes());
            out[20..24].copy_from_slice(&h.to_be_bytes());
            let crc = out[12..29].iter().fold(!0u32, |mut c, &b| {
                c ^= u32::from(b);
                for _ in 0..8 {
                    c = if c & 1 != 0 {
                        (c >> 1) ^ 0xEDB8_8320
                    } else {
                        c >> 1
                    };
                }
                c
            });
            out[29..33].copy_from_slice(&(!crc).to_be_bytes());
            out
        };
        assert!(
            decode_picture(&png(1, 1)).is_some(),
            "an ordinary picture is read"
        );
        assert!(decode_picture(b"not a png").is_none());
        let huge = png(20_000, 20_000);
        assert_eq!(
            image::ImageReader::with_format(std::io::Cursor::new(&huge), image::ImageFormat::Png)
                .into_dimensions()
                .unwrap(),
            (20_000, 20_000)
        );
        assert!(
            decode_picture(&huge).is_none(),
            "400 million pixels is too many"
        );

        let mut store = Store::empty(None);
        let mut sn = Snippet {
            id: store.new_id(),
            image: Some((20_000, 20_000)),
            ..Default::default()
        };
        save_picture(&mut store, &mut sn, Some(huge));
        assert!(
            store.images.is_empty(),
            "nothing kept for the oversized picture"
        );
        assert_eq!(
            sn.image,
            Some((20_000, 20_000)),
            "the snippet comes in as from an older file"
        );
    }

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

    fn nested_store() -> Store {
        let mut a = Store::empty(None);
        let work = a.new_id();
        crate::folder_tree::add_folder(
            &mut a.folders,
            Folder {
                id: work,
                name: "Work".into(),
                enabled: true,
                ..Default::default()
            },
            None,
        );
        let replies = a.new_id();
        crate::folder_tree::add_folder(
            &mut a.folders,
            Folder {
                id: replies,
                name: "Replies".into(),
                enabled: true,
                hotkey: "CmdOrCtrl+Alt+R".into(),
                collapsed: true,
                ..Default::default()
            },
            Some(work),
        );
        a.add_text_snippet(Some(work), "Standup", "yesterday, today");
        a.add_text_snippet(Some(replies), "Thanks", "Thank you!");
        let loose = a.ensure_loose();
        a.add_text_snippet(Some(loose), "Link", "https://example.com");
        a
    }

    fn path_of(s: &Store, title: &str) -> String {
        let (f, _) = s
            .folders
            .iter()
            .flat_map(|f| f.snippets.iter().map(move |sn| (f, sn)))
            .find(|(_, sn)| sn.title == title)
            .unwrap();
        crate::folder_tree::pick_label(&s.folders, f.id)
    }

    /// #229: an export of a tree, imported into a fresh store, puts every sub-folder back in
    /// its folder and the snippets that were in no folder in "No folder"; importing it again
    /// adds nothing.
    #[test]
    fn a_nested_export_imports_with_its_tree_and_never_duplicates() {
        let a = nested_store();
        let bytes = export_json(&a, &a.folders).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("\"parent\"") && text.contains("\"loose\""));
        let mut b = Store::empty(None);
        let r = merge_folders(&mut b, parse_snippets(&text).unwrap(), None);
        assert_eq!((r.new_folders, r.snippets, r.skipped), (2, 3, 0));
        assert_eq!(path_of(&b, "Standup"), "Work");
        assert_eq!(path_of(&b, "Thanks"), "Work › Replies");
        assert_eq!(path_of(&b, "Link"), "No folder");
        assert!(b.folders[0].loose, "No folder is first");
        // The folded state is the person's own, not the file's; the shortcut waits for a yes.
        assert!(b.folders.iter().all(|f| !f.collapsed));
        assert!(b.folders.iter().all(|f| f.hotkey.is_empty()));
        assert_eq!(r.offered.len(), 1);
        // Again: nothing new, nothing doubled.
        let before = crate::folder_tree::snippet_count(&b.folders);
        let n = b.folders.len();
        let r = merge_folders(&mut b, parse_snippets(&text).unwrap(), None);
        assert_eq!((r.new_folders, r.snippets, r.skipped), (0, 0, 3));
        assert_eq!(crate::folder_tree::snippet_count(&b.folders), before);
        assert_eq!(b.folders.len(), n);
    }

    /// A backup carries the tree too, and a tree with a parent that isn't in the file still
    /// imports every snippet.
    #[test]
    fn a_backup_carries_the_tree_and_a_broken_tree_loses_nothing() {
        let a = nested_store();
        let mut b = Store::empty(None);
        merge_folders(&mut b, parse_snippets(&backup_json(&a)).unwrap(), None);
        assert_eq!(path_of(&b, "Thanks"), "Work › Replies");
        let broken = r#"[
          {"id": 5, "name": "Orphan", "enabled": true, "parent": 99, "snippets": [
            {"id": 1, "title": "Kept", "content": "still here"}]},
          {"id": 6, "name": "Loop", "enabled": true, "parent": 6, "snippets": [
            {"id": 2, "title": "Also kept", "content": "me too"}]}
        ]"#;
        let mut c = Store::empty(None);
        let r = merge_folders(&mut c, parse_snippets(broken).unwrap(), None);
        assert_eq!((r.new_folders, r.snippets), (2, 2));
        assert_eq!(path_of(&c, "Kept"), "Orphan");
        assert_eq!(path_of(&c, "Also kept"), "Loop");
    }

    /// Importing from a folder's own pop-over still puts everything in that folder, a sub-folder
    /// too; a flat file merges into the top-level folder of the same name.
    #[test]
    fn importing_into_a_folder_stays_flat_and_flat_files_match_top_level_names() {
        let a = nested_store();
        let text = String::from_utf8(export_json(&a, &a.folders).unwrap()).unwrap();
        let mut b = Store::empty(None);
        let dest = b.new_id();
        b.folders.push(Folder {
            id: dest,
            name: "Inbox".into(),
            enabled: true,
            ..Default::default()
        });
        let r = merge_folders(&mut b, parse_snippets(&text).unwrap(), Some(dest));
        assert_eq!((r.new_folders, r.snippets), (0, 3));
        assert_eq!(b.folders.len(), 1);
        assert_eq!(b.folders[0].snippets.len(), 3);
        // Clipy-style flat file: "Work" matches the top-level Work, not the sub-folder.
        let mut c = nested_store();
        let n = c.folders.len();
        let flat = "<folders><folder><title>work</title><snippets><snippet><title>New one</title><content>x</content></snippet></snippets></folder></folders>";
        let r = merge_folders(&mut c, parse_snippets(flat).unwrap(), None);
        assert_eq!((r.new_folders, r.snippets), (0, 1));
        assert_eq!(c.folders.len(), n);
        assert_eq!(path_of(&c, "New one"), "Work");
    }
}
