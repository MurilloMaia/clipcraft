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
mod tests;
