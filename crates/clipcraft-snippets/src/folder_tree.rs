//! Snippet folders as a tree (#229): folders inside folders (one extra level), and snippets
//! that live outside any folder.
//!
//! # How it is stored
//!
//! The folders are a flat list, one file each (see [`crate::files`]), as in 0.9.0's
//! `snippets.json`. Three optional fields on a [`Folder`] carry the tree, and none is written
//! while it has its default value:
//!
//! * `parent`: the id of the top-level folder this one is inside.
//! * `loose`: the one folder that holds the snippets that are in no folder ("No folder").
//! * `collapsed`: the sub-folders are folded away in the sidebar.
//!
//! In memory the list is always in tree order ([`repair`]): the "No folder" holder first, then
//! each top-level folder followed by its sub-folders. Everything that walks `Store::folders`
//! therefore sees a sensible order without knowing about the tree.
//!
//! # Older builds
//!
//! 0.9.0 reads a file with a tree without complaint (serde ignores the fields it doesn't know)
//! and shows every sub-folder as a folder of its own and the loose snippets in a folder called
//! "No folder". Nothing is dropped or duplicated. Its next save writes the flat shape, so the
//! nesting is gone from the file, but every folder and snippet is still there; this build reads
//! such a file as a flat list and nothing is lost.
//!
//! These are plain functions on a `Vec<Folder>`: a snippet is in exactly one folder before and
//! after each of them.

use clipcraft_i18n::t;
use clipcraft_model::Folder;

/// Folders nest this deep: a top-level folder and one level of sub-folders under it. Kept at 2 so
/// the menu-bar and tray menus stay short.
const MAX_DEPTH: usize = 2;

/// Why a folder can't go where it was asked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    /// The folder or the new parent isn't there.
    Missing,
    /// "No folder" holds the loose snippets: it can't move, hold folders or be deleted.
    Loose,
    /// A folder can't go inside itself.
    IntoSelf,
    /// The new parent is itself a sub-folder: that would be a third level.
    TooDeep,
    /// The folder has sub-folders of its own, so it can't become one (a third level).
    HasSubFolders,
}

impl MoveError {
    /// What to tell the person (translated).
    pub fn text(self) -> &'static str {
        match self {
            MoveError::Missing => t("That folder isn't there any more."),
            MoveError::Loose => t("“No folder” can't be moved or hold folders."),
            MoveError::IntoSelf => t("A folder can't go inside itself."),
            MoveError::TooDeep => t("Folders go one level deep: pick a top-level folder."),
            MoveError::HasSubFolders => t(
                "This folder has sub-folders: move or delete them first (folders go one level deep).",
            ),
        }
    }
}

fn is_sub(f: &Folder) -> bool {
    f.parent.is_some()
}

/// The top-level folder `id` is in (itself when it is top-level), following `parent` links.
/// None when a link points nowhere, loops, or ends at "No folder".
fn top_of(folders: &[Folder], id: u64) -> Option<u64> {
    let mut cur = id;
    for _ in 0..=folders.len() {
        let f = folders.iter().find(|f| f.id == cur)?;
        match f.parent {
            None => return (!f.loose || cur == id).then_some(cur),
            Some(p) if p == cur => return None,
            Some(p) => cur = p,
        }
    }
    None
}

/// Make `folders` a valid tree in tree order, whatever was read from a file or built by hand.
/// Never drops a folder or a snippet; at worst a folder moves to the top level.
///
/// * One "No folder" holder at most (a second becomes an ordinary folder); it has no parent and
///   holds no folders.
/// * A `parent` that is missing, loops, or is the holder: the folder goes to the top level.
/// * A folder deeper than [`MAX_DEPTH`] goes up to the top-level folder it hangs under (a
///   sibling of its old parent).
/// * The list is put in tree order, keeping the order folders had among their siblings.
pub fn repair(folders: &mut Vec<Folder>) {
    // Only the first "No folder" holder counts.
    let mut seen_loose = false;
    for f in folders.iter_mut() {
        if f.loose {
            if seen_loose {
                f.loose = false;
            }
            seen_loose = true;
            f.parent = None;
        }
    }
    // Where each folder really hangs, decided on the folders as they were read.
    let tops: Vec<(u64, Option<u64>)> = folders
        .iter()
        .map(|f| {
            let top = match f.parent {
                None => None,
                Some(_) => top_of(folders, f.id).filter(|t| *t != f.id),
            };
            (f.id, top)
        })
        .collect();
    for (f, (_, top)) in folders.iter_mut().zip(tops) {
        f.parent = top;
    }
    // A folder whose parent resolved to a folder that is now itself under another one (it was
    // a middle step) already points at the top: parents are top-level folders only.
    let mut ordered = Vec::with_capacity(folders.len());
    let all = std::mem::take(folders);
    let (loose, rest): (Vec<Folder>, Vec<Folder>) = all.into_iter().partition(|f| f.loose);
    ordered.extend(loose);
    let (subs, tops): (Vec<Folder>, Vec<Folder>) = rest.into_iter().partition(is_sub);
    let mut subs: Vec<Option<Folder>> = subs.into_iter().map(Some).collect();
    for top in tops {
        let id = top.id;
        ordered.push(top);
        for s in &mut subs {
            if s.as_ref().is_some_and(|s| s.parent == Some(id)) {
                ordered.extend(s.take());
            }
        }
    }
    // Sub-folders whose top-level folder isn't in the list can't happen after the pass above;
    // anything left over is kept at the top level rather than dropped.
    for mut s in subs.into_iter().flatten() {
        s.parent = None;
        ordered.push(s);
    }
    *folders = ordered;
}

/// The folder, or None.
fn find(folders: &[Folder], id: u64) -> Option<&Folder> {
    folders.iter().find(|f| f.id == id)
}

/// The "No folder" holder, if the list has one.
pub fn loose(folders: &[Folder]) -> Option<&Folder> {
    folders.iter().find(|f| f.loose)
}

/// The id of the "No folder" holder, making it (with `new_id`) if the list has none.
pub fn ensure_loose(folders: &mut Vec<Folder>, new_id: impl FnOnce() -> u64) -> u64 {
    if let Some(f) = loose(folders) {
        return f.id;
    }
    let id = new_id();
    folders.insert(
        0,
        Folder {
            id,
            name: t("No folder").into(),
            enabled: true,
            loose: true,
            ..Default::default()
        },
    );
    id
}

/// Whether `f` is the holder with nothing in it: it need not be written to disk or an export.
fn is_pristine_loose(f: &Folder) -> bool {
    f.loose && f.snippets.is_empty() && f.hotkey.trim().is_empty() && !f.collapsed
}

/// `folders` as they are written to disk: the list as it is, without an unused "No folder"
/// holder (so a file whose owner never used the tree stays as 0.9.0 wrote it).
pub fn for_disk(folders: &[Folder]) -> Vec<Folder> {
    folders
        .iter()
        .filter(|f| !is_pristine_loose(f))
        .cloned()
        .collect()
}

/// How a folder is called in lists: its name, or "No folder" for the holder (always in the
/// current language, whatever name was saved).
pub fn display_name(f: &Folder) -> String {
    if f.loose {
        t("No folder").to_string()
    } else {
        f.name.clone()
    }
}

/// "Folder › Sub-folder" for a sub-folder, the name for a top-level folder, and nothing for
/// "No folder" (a snippet in it is shown by its title alone).
pub fn path_label(folders: &[Folder], id: u64) -> String {
    let Some(f) = find(folders, id) else {
        return String::new();
    };
    if f.loose {
        return String::new();
    }
    match f.parent.and_then(|p| find(folders, p)) {
        Some(p) => format!("{} › {}", p.name, f.name),
        None => f.name.clone(),
    }
}

/// Like [`path_label`], but "No folder" is named (for pickers and menus, where it is a choice).
pub fn pick_label(folders: &[Folder], id: u64) -> String {
    match find(folders, id) {
        Some(f) if f.loose => display_name(f),
        Some(_) => path_label(folders, id),
        None => String::new(),
    }
}

/// How deep `id` is: 0 for a top-level folder (and "No folder"), 1 for a sub-folder.
#[cfg(test)]
pub fn depth(folders: &[Folder], id: u64) -> usize {
    find(folders, id).map_or(0, |f| usize::from(is_sub(f)))
}

/// Is folder `id` kept away from AI tools (#360): marked itself, or inside a folder that is?
/// The "No folder" folder never is (it holds what is in no folder; there is nothing to keep
/// as a whole). An id that is not there is not kept.
pub fn kept_from_ai(folders: &[Folder], id: u64) -> bool {
    let mut at = folders.iter().find(|f| f.id == id);
    // The tree is two levels deep; the bound only guards a file with a loop.
    for _ in 0..=folders.len() {
        let Some(f) = at else { return false };
        if !f.loose && !f.share_with_ai {
            return true;
        }
        at = f.parent.and_then(|p| folders.iter().find(|x| x.id == p));
    }
    false
}

/// The folders an AI tool may know about: every one that is not kept away from it.
pub fn shared_with_ai(folders: &[Folder]) -> impl Iterator<Item = &Folder> {
    folders.iter().filter(|f| !kept_from_ai(folders, f.id))
}

/// The folders an AI tool created whose name is the one of a folder kept away from AI tools, at
/// the same level (same parent; capitals, blanks at the ends and runs of blanks aside, so a name
/// that only looks the same is caught too): a tool that named a path that "was not there" made a
/// second folder beside the kept one (#360). For the person to see and decide on; never for a
/// tool. Ids, in list order.
pub fn tool_folders_named_like_kept(folders: &[Folder]) -> Vec<u64> {
    let key = |f: &Folder| {
        f.name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    folders
        .iter()
        .filter(|f| f.made_by_ai() && !f.loose && !kept_from_ai(folders, f.id))
        .filter(|f| {
            folders.iter().any(|k| {
                k.id != f.id
                    && k.parent == f.parent
                    && !k.loose
                    && kept_from_ai(folders, k.id)
                    && key(k) == key(f)
            })
        })
        .map(|f| f.id)
        .collect()
}

/// The sub-folders of `id`, in order.
pub fn children(folders: &[Folder], id: u64) -> Vec<&Folder> {
    folders.iter().filter(|f| f.parent == Some(id)).collect()
}

/// `id` and its sub-folders' ids (`id` first).
pub fn with_children(folders: &[Folder], id: u64) -> Vec<u64> {
    let mut out = vec![id];
    out.extend(children(folders, id).iter().map(|f| f.id));
    out
}

/// The folders shown in lists, in order: those whose top-level folder is folded away leave out.
pub fn visible(folders: &[Folder]) -> Vec<&Folder> {
    folders
        .iter()
        .filter(|f| {
            f.parent
                .and_then(|p| find(folders, p))
                .is_none_or(|p| !p.collapsed)
        })
        .collect()
}

/// Every snippet in the tree (what must stay the same through any move).
pub fn snippet_count(folders: &[Folder]) -> usize {
    folders.iter().map(|f| f.snippets.len()).sum()
}

/// Folders that can be picked as the parent of `id`: the top-level folders except itself, and
/// none at all when it has sub-folders (it would go three deep).
pub fn parent_choices(folders: &[Folder], id: u64) -> Vec<u64> {
    if !children(folders, id).is_empty() || find(folders, id).is_none_or(|f| f.loose) {
        return Vec::new();
    }
    folders
        .iter()
        .filter(|f| f.id != id && !f.loose && !is_sub(f))
        .map(|f| f.id)
        .collect()
}

/// Whether `id` may go under `parent` (None: to the top level).
fn can_move(folders: &[Folder], id: u64, parent: Option<u64>) -> Result<(), MoveError> {
    let f = find(folders, id).ok_or(MoveError::Missing)?;
    if f.loose {
        return Err(MoveError::Loose);
    }
    let Some(p) = parent else {
        return Ok(());
    };
    if p == id {
        return Err(MoveError::IntoSelf);
    }
    let target = find(folders, p).ok_or(MoveError::Missing)?;
    if target.loose {
        return Err(MoveError::Loose);
    }
    // The folder would sit one level below the target.
    if usize::from(is_sub(target)) + 1 >= MAX_DEPTH {
        return Err(MoveError::TooDeep);
    }
    if !children(folders, id).is_empty() {
        return Err(MoveError::HasSubFolders);
    }
    Ok(())
}

/// Put folder `id` under `parent` (None: at the top level), at the end of that level. Returns
/// whether anything changed. Its snippets and shortcut go with it.
pub fn move_folder(
    folders: &mut Vec<Folder>,
    id: u64,
    parent: Option<u64>,
) -> Result<bool, MoveError> {
    can_move(folders, id, parent)?;
    let at = folders
        .iter()
        .position(|f| f.id == id)
        .ok_or(MoveError::Missing)?;
    if folders[at].parent == parent {
        return Ok(false);
    }
    let mut f = folders.remove(at);
    f.parent = parent;
    folders.push(f);
    // Put in tree order: the moved folder is last among its new siblings.
    repair(folders);
    Ok(true)
}

/// Add a new folder under `parent` (None: at the top level), at the end of that level.
pub fn add_folder(folders: &mut Vec<Folder>, mut folder: Folder, parent: Option<u64>) {
    folder.parent = parent.filter(|p| find(folders, *p).is_some_and(|f| !f.loose && !is_sub(f)));
    folder.loose = false;
    folders.push(folder);
    repair(folders);
}

/// Take the folder `id` out together with its sub-folders (the folder first). Their snippets go
/// with them, for the caller to delete (or to put back on an undo). Not "No folder".
pub fn remove_tree(folders: &mut Vec<Folder>, id: u64) -> Vec<Folder> {
    if find(folders, id).is_none_or(|f| f.loose) {
        return Vec::new();
    }
    let ids = with_children(folders, id);
    let (gone, kept): (Vec<Folder>, Vec<Folder>) = std::mem::take(folders)
        .into_iter()
        .partition(|f| ids.contains(&f.id));
    *folders = kept;
    gone
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipcraft_model::Snippet;

    fn sn(id: u64) -> Snippet {
        Snippet {
            id,
            title: format!("S{id}"),
            ..Default::default()
        }
    }

    fn folder(id: u64, name: &str, parent: Option<u64>, snippets: &[u64]) -> Folder {
        Folder {
            id,
            name: name.into(),
            enabled: true,
            snippets: snippets.iter().map(|i| sn(*i)).collect(),
            parent,
            ..Default::default()
        }
    }

    fn ids(folders: &[Folder]) -> Vec<u64> {
        folders.iter().map(|f| f.id).collect()
    }

    fn all_snippets(folders: &[Folder]) -> Vec<u64> {
        let mut v: Vec<u64> = folders
            .iter()
            .flat_map(|f| f.snippets.iter().map(|s| s.id))
            .collect();
        v.sort_unstable();
        v
    }

    /// What 0.9.0 writes: a list of folders with no tree fields.
    const OLD_FILE: &str = r#"[
  {"id": 1, "name": "Replies", "enabled": true, "snippets": [
    {"id": 2, "title": "Thanks", "content": "Thank you", "image": null, "hotkey": "", "created": 5, "uses": 3, "lang": null, "description": ""}
  ], "hotkey": "Ctrl+Alt+R"},
  {"id": 3, "name": "Code", "enabled": false, "snippets": []}
]"#;

    #[test]
    fn an_old_file_loads_unchanged_and_is_written_back_the_same_way() {
        let mut folders: Vec<Folder> = serde_json::from_str(OLD_FILE).unwrap();
        repair(&mut folders);
        assert_eq!(ids(&folders), [1, 3]);
        assert!(
            folders
                .iter()
                .all(|f| f.parent.is_none() && !f.loose && !f.collapsed)
        );
        assert_eq!(all_snippets(&folders), [2]);
        // Written back: the same keys as before, none of the new ones.
        let written = serde_json::to_value(for_disk(&folders)).unwrap();
        let text = written.to_string();
        for key in ["parent", "loose", "collapsed"] {
            assert!(!text.contains(key), "{key} must not appear in {text}");
        }
        let old: serde_json::Value = serde_json::from_str(OLD_FILE).unwrap();
        let strip = |mut v: serde_json::Value| {
            // Fields 0.9.0 always wrote and the old fixture omitted for brevity.
            for f in v.as_array_mut().unwrap() {
                f.as_object_mut().unwrap().remove("hotkey");
                for s in f["snippets"].as_array_mut().unwrap() {
                    s.as_object_mut().unwrap().remove("image");
                }
            }
            v
        };
        let (a, b) = (strip(old), strip(written));
        assert_eq!(a, b);
    }

    #[test]
    fn a_tree_round_trips_through_the_file() {
        let mut folders = vec![
            folder(1, "Work", None, &[10]),
            folder(2, "Replies", Some(1), &[11, 12]),
            folder(3, "Home", None, &[]),
        ];
        let root = ensure_loose(&mut folders, || 9);
        folders[0].snippets.push(sn(13));
        assert_eq!(root, 9);
        assert_eq!(ids(&folders), [9, 1, 2, 3]);
        let text = serde_json::to_string_pretty(&for_disk(&folders)).unwrap();
        let mut back: Vec<Folder> = serde_json::from_str(&text).unwrap();
        repair(&mut back);
        assert_eq!(ids(&back), ids(&folders));
        assert!(back[0].loose);
        assert_eq!(back[2].parent, Some(1));
        assert_eq!(all_snippets(&back), all_snippets(&folders));
    }

    #[test]
    fn an_older_build_reads_the_new_file_as_a_flat_list_without_losing_anything() {
        // What 0.9.0's `Folder` knows: no parent, loose or collapsed.
        #[derive(serde::Deserialize, serde::Serialize)]
        struct Old {
            id: u64,
            name: String,
            enabled: bool,
            snippets: Vec<Snippet>,
            #[serde(default)]
            hotkey: String,
        }
        let mut folders = vec![
            folder(1, "Work", None, &[10]),
            folder(2, "Replies", Some(1), &[11]),
        ];
        ensure_loose(&mut folders, || 9);
        folders[0].snippets.push(sn(13));
        let text = serde_json::to_string(&for_disk(&folders)).unwrap();
        let old: Vec<Old> = serde_json::from_str(&text).unwrap();
        assert_eq!(old.len(), 3, "every folder is still a folder");
        let mut count: Vec<u64> = old
            .iter()
            .flat_map(|f| f.snippets.iter().map(|s| s.id))
            .collect();
        count.sort_unstable();
        assert_eq!(count, [10, 11, 13], "every snippet is still there");
        // And what it would save back reads fine here: a flat list.
        let flat = serde_json::to_string(&old).unwrap();
        let mut again: Vec<Folder> = serde_json::from_str(&flat).unwrap();
        repair(&mut again);
        assert_eq!(all_snippets(&again), [10, 11, 13]);
        assert!(again.iter().all(|f| f.parent.is_none() && !f.loose));
    }

    #[test]
    fn repair_puts_the_list_in_tree_order() {
        let mut v = vec![
            folder(2, "Sub of A", Some(1), &[]),
            folder(1, "A", None, &[]),
            folder(4, "Sub of B", Some(3), &[]),
            folder(3, "B", None, &[]),
            folder(5, "Another of A", Some(1), &[]),
        ];
        repair(&mut v);
        assert_eq!(ids(&v), [1, 2, 5, 3, 4]);
    }

    #[test]
    fn repair_never_drops_a_folder_or_a_snippet() {
        // Missing parent, itself, a loop, three levels, and a parent that is "No folder".
        let mut v = vec![
            folder(1, "Orphan", Some(99), &[1]),
            folder(2, "Self", Some(2), &[2]),
            folder(3, "Loop a", Some(4), &[3]),
            folder(4, "Loop b", Some(3), &[4]),
            folder(5, "Top", None, &[5]),
            folder(6, "Mid", Some(5), &[6]),
            folder(7, "Deep", Some(6), &[7]),
            Folder {
                loose: true,
                ..folder(8, "No folder", Some(5), &[8])
            },
            folder(9, "Under loose", Some(8), &[9]),
        ];
        repair(&mut v);
        assert_eq!(all_snippets(&v), (1..=9).collect::<Vec<_>>());
        assert_eq!(v.len(), 9);
        assert_eq!(v[0].id, 8, "No folder first");
        assert_eq!(v[0].parent, None);
        // Orphans and loops are top-level; the deep one is a sibling of its old parent.
        let parent = |id| find(&v, id).unwrap().parent;
        assert_eq!(parent(1), None);
        assert_eq!(parent(2), None);
        assert_eq!(parent(3), None);
        assert_eq!(parent(4), None);
        assert_eq!(parent(6), Some(5));
        assert_eq!(parent(7), Some(5));
        assert_eq!(parent(9), None);
        // No folder is deeper than a sub-folder.
        assert!(v.iter().all(|f| depth(&v, f.id) < MAX_DEPTH));
        // Running it again changes nothing.
        let before = ids(&v);
        repair(&mut v);
        assert_eq!(ids(&v), before);
    }

    #[test]
    fn a_second_holder_of_loose_snippets_is_an_ordinary_folder() {
        let mut v = vec![
            Folder {
                loose: true,
                ..folder(1, "No folder", None, &[1])
            },
            Folder {
                loose: true,
                ..folder(2, "No folder", None, &[2])
            },
        ];
        repair(&mut v);
        assert_eq!(v.iter().filter(|f| f.loose).count(), 1);
        assert_eq!(all_snippets(&v), [1, 2]);
    }

    #[test]
    fn moving_folders_in_and_out_respects_the_depth_limit() {
        let mut v = vec![
            folder(1, "A", None, &[1]),
            folder(2, "B", None, &[2]),
            folder(3, "C", None, &[3]),
        ];
        assert_eq!(move_folder(&mut v, 2, Some(1)), Ok(true));
        assert_eq!(ids(&v), [1, 2, 3]);
        assert_eq!(find(&v, 2).unwrap().parent, Some(1));
        // C can't go under B (B is a sub-folder) nor A under B.
        assert_eq!(move_folder(&mut v, 3, Some(2)), Err(MoveError::TooDeep));
        assert_eq!(
            move_folder(&mut v, 1, Some(3)),
            Err(MoveError::HasSubFolders)
        );
        assert_eq!(move_folder(&mut v, 1, Some(1)), Err(MoveError::IntoSelf));
        assert_eq!(move_folder(&mut v, 9, None), Err(MoveError::Missing));
        // Moving it back to the top level puts it last.
        assert_eq!(move_folder(&mut v, 2, None), Ok(true));
        assert_eq!(ids(&v), [1, 3, 2]);
        assert_eq!(move_folder(&mut v, 2, None), Ok(false));
        assert_eq!(all_snippets(&v), [1, 2, 3]);
    }

    #[test]
    fn no_folder_stays_put_and_holds_no_folders() {
        let mut v = vec![folder(1, "A", None, &[])];
        ensure_loose(&mut v, || 5);
        assert_eq!(move_folder(&mut v, 5, Some(1)), Err(MoveError::Loose));
        assert_eq!(move_folder(&mut v, 1, Some(5)), Err(MoveError::Loose));
        assert!(remove_tree(&mut v, 5).is_empty());
        assert_eq!(ids(&v), [5, 1]);
        // Asked twice, there is still one.
        assert_eq!(ensure_loose(&mut v, || 6), 5);
    }

    #[test]
    fn the_parent_choices_are_top_level_folders_only() {
        let mut v = vec![
            folder(1, "A", None, &[]),
            folder(2, "B", Some(1), &[]),
            folder(3, "C", None, &[]),
            folder(4, "D", None, &[]),
        ];
        ensure_loose(&mut v, || 9);
        assert_eq!(parent_choices(&v, 3), [1, 4]);
        assert_eq!(parent_choices(&v, 2), [1, 3, 4]);
        // A has a sub-folder: it can't become one.
        assert!(parent_choices(&v, 1).is_empty());
        assert!(parent_choices(&v, 9).is_empty());
    }

    #[test]
    fn removing_a_folder_takes_its_sub_folders_and_gives_them_back() {
        let mut v = vec![
            folder(1, "A", None, &[1]),
            folder(2, "A1", Some(1), &[2]),
            folder(3, "A2", Some(1), &[3]),
            folder(4, "B", None, &[4]),
        ];
        let gone = remove_tree(&mut v, 1);
        assert_eq!(ids(&gone), [1, 2, 3]);
        assert_eq!(ids(&v), [4]);
        // Removing a sub-folder takes only it.
        let mut w = vec![folder(1, "A", None, &[]), folder(2, "A1", Some(1), &[7])];
        assert_eq!(ids(&remove_tree(&mut w, 2)), [2]);
        assert_eq!(ids(&w), [1]);
    }

    #[test]
    fn folded_folders_hide_their_sub_folders() {
        let mut v = vec![
            folder(1, "A", None, &[]),
            folder(2, "A1", Some(1), &[]),
            folder(3, "B", None, &[]),
            folder(4, "B1", Some(3), &[]),
        ];
        v[0].collapsed = true;
        let shown: Vec<u64> = visible(&v).iter().map(|f| f.id).collect();
        assert_eq!(shown, [1, 3, 4]);
    }

    #[test]
    fn labels_name_the_path() {
        let mut v = vec![
            folder(1, "Work", None, &[]),
            folder(2, "Replies", Some(1), &[]),
        ];
        ensure_loose(&mut v, || 9);
        assert_eq!(path_label(&v, 2), "Work › Replies");
        assert_eq!(path_label(&v, 1), "Work");
        assert_eq!(path_label(&v, 9), "");
        assert_eq!(pick_label(&v, 9), "No folder");
        assert_eq!(path_label(&v, 77), "");
    }

    #[test]
    fn an_unused_holder_is_not_written() {
        let mut v = vec![folder(1, "A", None, &[1])];
        ensure_loose(&mut v, || 5);
        assert_eq!(for_disk(&v).len(), 1);
        v[0].snippets.push(sn(2));
        assert_eq!(for_disk(&v).len(), 2);
        v[0].snippets.clear();
        v[0].hotkey = "Ctrl+Alt+N".into();
        assert_eq!(for_disk(&v).len(), 2, "its shortcut is kept");
    }

    /// Any run of moves, adds and removes of folders keeps every snippet, once.
    #[test]
    fn no_sequence_of_moves_loses_or_duplicates_a_snippet() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut v: Vec<Folder> = (1..=6)
            .map(|i| folder(i, &format!("F{i}"), None, &[i * 10, i * 10 + 1]))
            .collect();
        ensure_loose(&mut v, || 100);
        v[0].snippets.push(sn(1000));
        let expected = all_snippets(&v);
        for _ in 0..500 {
            let id = (next() % 7) + 1;
            let id = if id == 7 { 100 } else { id };
            let to = match next() % 3 {
                0 => None,
                _ => Some((next() % 6) + 1),
            };
            let before = ids(&v).len();
            let _ = move_folder(&mut v, id, to);
            assert_eq!(ids(&v).len(), before);
            assert_eq!(all_snippets(&v), expected);
            assert!(v.iter().all(|f| depth(&v, f.id) < MAX_DEPTH));
            // Always in tree order: repairing again changes nothing.
            let order = ids(&v);
            let mut again = v.clone();
            repair(&mut again);
            assert_eq!(ids(&again), order);
        }
    }

    /// #360: a folder is kept away from AI tools by its own mark or its parent's, never the
    /// "No folder" folder, and an unknown id is not kept.
    #[test]
    fn a_folder_is_kept_from_ai_tools_by_its_mark_or_its_parents() {
        let mut v: Vec<Folder> = (1..=3)
            .map(|i| folder(i, &format!("F{i}"), None, &[i * 10]))
            .collect();
        add_folder(&mut v, folder(4, "Sub", None, &[40]), Some(1));
        add_folder(&mut v, folder(5, "Other sub", None, &[50]), Some(2));
        ensure_loose(&mut v, || 100);
        let kept = |v: &[Folder]| -> Vec<u64> {
            let mut ids: Vec<u64> = v
                .iter()
                .filter(|f| kept_from_ai(v, f.id))
                .map(|f| f.id)
                .collect();
            ids.sort_unstable();
            ids
        };
        assert!(kept(&v).is_empty());
        v.iter_mut().find(|f| f.id == 1).unwrap().share_with_ai = false;
        assert_eq!(kept(&v), [1, 4]);
        // A sub-folder on its own leaves its parent shared.
        v.iter_mut().find(|f| f.id == 5).unwrap().share_with_ai = false;
        assert_eq!(kept(&v), [1, 4, 5]);
        // The loose folder is never kept, whatever its flag says.
        v.iter_mut().find(|f| f.id == 100).unwrap().share_with_ai = false;
        assert!(!kept_from_ai(&v, 100));
        assert!(!kept_from_ai(&v, 999));
        assert_eq!(shared_with_ai(&v).count(), v.len() - 3);
    }

    /// A file with a loop in its parents cannot hang the check.
    #[test]
    fn the_kept_check_ends_on_a_loop() {
        let mut a = folder(1, "A", Some(2), &[]);
        let b = folder(2, "B", Some(1), &[]);
        a.share_with_ai = true;
        assert!(!kept_from_ai(&[a, b], 1));
    }

    /// #360: only a folder an AI tool made, beside a kept folder of the same name, is named.
    #[test]
    fn a_tool_folder_beside_a_kept_one_of_the_same_name_is_found() {
        let mut v: Vec<Folder> = vec![
            folder(1, "Personal", None, &[]),
            folder(2, "personal ", None, &[]),
            folder(3, "Other", None, &[]),
            folder(4, "Personal", Some(3), &[]),
        ];
        v[0].share_with_ai = false;
        let ai = |v: &mut Vec<Folder>, id: u64| {
            v.iter_mut().find(|f| f.id == id).unwrap().origin =
                Some(clipcraft_model::Origin::ai("Tool", "c1", 5));
        };
        assert!(
            tool_folders_named_like_kept(&v).is_empty(),
            "made by the person"
        );
        ai(&mut v, 2);
        assert_eq!(tool_folders_named_like_kept(&v), [2]);
        // A name that differs only in its runs of blanks looks the same, so it counts too.
        v[0].name = "My  Personal".into();
        v[1].name = " my personal".into();
        assert_eq!(tool_folders_named_like_kept(&v), [2]);
        v[0].name = "Personal".into();
        v[1].name = "personal ".into();
        // Another level, another name, or the person's own rename (no origin) do not count.
        ai(&mut v, 4);
        ai(&mut v, 3);
        assert_eq!(tool_folders_named_like_kept(&v), [2]);
        v[1].origin = None;
        assert!(tool_folders_named_like_kept(&v).is_empty());
    }
}
