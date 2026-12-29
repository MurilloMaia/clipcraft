//! Bringing things over from Clipy (settings and exported snippets), and backups.
//!
//! Clipy keeps its settings in the macOS preferences file `com.clipy-app.Clipy.plist`; the
//! keys are recognized loosely by name, so small differences between versions still match.
//! Its history lives in its own database, which can't be read, so history isn't imported.
//! Snippets come from Clipy's "Export" (Edit Snippets → Export), an XML file.

use crate::store::{Folder, Snippet, Store};
use std::path::PathBuf;

// Reading a snippets file, Clipy's preferences and the report of an import are in
// `clipcraft-import` (no store, no window); what is added to the store, the shortcut rule and the
// export are here.
pub use clipcraft_import::clipy::{ClipyPrefs, read_clipy_prefs};
pub use clipcraft_import::imported::{Imported, OfferedShortcut, imported_message};
pub use clipcraft_import::snippets_file::{
    ImportError, MAX_IMPORT_BYTES, PNG_KEY, SnippetsFile, decode_picture, read_capped,
    read_snippets_file,
};
// Read from text: the fuzz targets and the tests call these directly.
#[cfg(any(fuzzing, test))]
pub use clipcraft_import::snippets_file::parse_snippets;

/// Where Clipy's settings file would be, if Clipy was ever used on this computer.
pub fn clipy_prefs_path() -> Option<PathBuf> {
    // The sandbox does not let the store edition read another app's preferences (#475).
    if !cfg!(target_os = "macos") || cfg!(feature = "app-store") {
        return None;
    }
    let p = dirs::home_dir()?.join("Library/Preferences/com.clipy-app.Clipy.plist");
    p.exists().then_some(p)
}

// ------------------------------------------------------------------ ClipCraft's own files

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

/// ClipCraft's export of `folders` (a JSON list of folders, read back by `read_snippets_file`).
pub fn export_json(store: &Store, folders: &[Folder]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec_pretty(&folders_json(store, folders))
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
    merge_folders_as(store, file, into, false, &|_| false)
}

/// [`merge_folders`], for what an AI tool adds (#360): the folders the person keeps away from AI
/// tools are not there, so a folder of the file is never merged into one (it is made new, as it
/// would be if the folder did not exist), and a snippet is never counted as a copy of one in
/// them. The plan and the result then say nothing about those folders. A snippet for which
/// `hidden` says so (its text is one a rule keeps from tools) is not there for the duplicate
/// check either: an incoming copy is added, not skipped, so that what is added never depends on
/// that text (decision D7).
pub fn merge_folders_for_ai(
    store: &mut Store,
    file: SnippetsFile,
    hidden: &dyn Fn(&Snippet) -> bool,
) -> Imported {
    merge_folders_as(store, file, None, true, hidden)
}

fn merge_folders_as(
    store: &mut Store,
    file: SnippetsFile,
    into: Option<u64>,
    for_ai: bool,
    hidden: &dyn Fn(&Snippet) -> bool,
) -> Imported {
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
        let file_kept = !f.share_with_ai;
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
                        !x.loose
                            && x.parent == parent
                            && x.name.trim().to_lowercase() == name
                            && !(for_ai
                                && clipcraft_snippets::folder_tree::kept_from_ai(
                                    &store.folders,
                                    x.id,
                                ))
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
                // As for a snippet: the id of a tool means nothing here (#316, #360).
                if let Some(o) = f.origin.as_mut() {
                    o.client_id.clear();
                }
                // The person's own import makes the folder theirs: it is not "a folder a tool
                // created", which would raise the same-name warning (#368).
                if !for_ai {
                    f.origin = None;
                } else {
                    // A mark a tool's file carries is not taken (#368).
                    f.kept_by_deletion = false;
                }
                crate::folder_tree::add_folder(&mut store.folders, f, parent);
                out.new_folders += 1;
                id
            }
        };
        // The person's own merge (a restore, their own import): a folder of the file they kept
        // away from AI tools keeps its snippets away from them in the folder it lands in, so
        // that folder is kept away too, and the result says so. Never for an AI tool's import:
        // a mark a tool's file carries is not taken.
        if !for_ai
            && file_kept
            && !clipcraft_snippets::folder_tree::kept_from_ai(&store.folders, target)
            && let Some(t) = store
                .folders
                .iter_mut()
                .find(|x| x.id == target && !x.loose)
        {
            t.share_with_ai = false;
            out.kept_now += 1;
        }
        placed.insert(file_id, target);
        for mut sn in snippets {
            // Duplicates inside the file itself are skipped too.
            let Some(ti) = store.folders.iter().position(|x| x.id == target) else {
                break;
            };
            if store.folders[ti]
                .snippets
                .iter()
                .any(|x| !hidden(x) && same_snippet(x, &sn))
            {
                out.skipped += 1;
                continue;
            }
            let png = pictures.remove(&sn.id);
            sn.id = store.new_id();
            // A snippet an AI tool made keeps its mark (where it came from is still true), but
            // the id of the tool means nothing here: it could be the id of another tool paired
            // with this ClipCraft, which would then count the snippet as its own (#316).
            if let Some(o) = sn.origin.as_mut() {
                o.client_id.clear();
            }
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

// ------------------------------------------------------------------ backup

/// Everything worth keeping, as JSON: settings, snippets, saved history text and secret
/// names (never secret values, which stay in the system vault).
pub fn backup_json(store: &Store) -> String {
    backup_json_parts(store, true, true, true, true)
}

/// [`backup_json`] with parts left out (#328, the automatic backups): a part left out has no key
/// at all, which `parse_backup` and every older build read as "this backup has none". The names
/// of secrets are a part of their own (`secret_names`): an automatic backup leaves them out.
pub fn backup_json_parts(
    store: &Store,
    settings: bool,
    snippets: bool,
    history: bool,
    secret_names: bool,
) -> String {
    let history_on = history;
    let history: Vec<serde_json::Value> = store
        .clips_pins_in_order()
        .into_iter()
        .filter(|c| history_on && c.sensitive.is_none())
        .filter_map(|c| {
            // Text, or copied files by their paths (#221): "files" in place of "text". A build
            // before 0.12 counts such an entry as unusable and skips it.
            let mut item = if let Some(t) = c.text() {
                serde_json::json!({
                    "text": t,
                    "copied": crate::store::local_time(c.created),
                    "pinned": c.pinned,
                })
            } else {
                serde_json::json!({
                    "files": c.files()?,
                    "copied": crate::store::local_time(c.created),
                    "pinned": c.pinned,
                })
            };
            // A pin's title and place are kept: the order of the pinned items is the order they
            // are shown in, and `pin_title` is what the person called it (#228).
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
            Some(item)
        })
        .collect();
    let secrets: Vec<&str> = store.secrets.iter().map(|s| s.name.as_str()).collect();
    let mut out = serde_json::json!({
        "app": "ClipCraft",
        "version": env!("CARGO_PKG_VERSION"),
    });
    if settings {
        // The old `ignore_patterns` key made from the "Don't save" rules as they are now, as
        // `settings.json` is written (#367): what is in memory is only made so when read.
        let mut st = store.settings.clone();
        st.sync_ignore_patterns();
        out["settings"] = serde_json::json!(st);
    }
    if snippets {
        // With each picture snippet's PNG, so a backup's snippets import whole (#120).
        out["snippets"] = serde_json::json!(folders_json(store, &store.folders));
    }
    if history_on {
        out["history"] = serde_json::json!(history);
    }
    if secret_names {
        out["secret_names"] = serde_json::json!(secrets);
    }
    serde_json::to_string_pretty(&out).unwrap_or_default()
}

#[cfg(test)]
mod tests;
