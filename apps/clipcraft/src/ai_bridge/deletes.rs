//! `snippet_delete` (#362, docs/dev/mcp.md decision 8): an AI tool deletes snippets, or a folder
//! with what is in it.
//!
//! * **It always asks.** Whoever made the snippet, whatever the tool is trusted with: the question
//!   (`AskKind::DeleteSnippets`) is put every time, is never covered by "allow this tool's changes
//!   for a while" (`AskKind::trustable`), and joins a list only with other deletions of the same
//!   tool. Deny has the focus, Esc denies, no answer is a no (`ai_confirm_ui.rs`). A `--headless`
//!   run has no window and so no Undo: it refuses (`ai_bridge::handle`).
//! * **What it may delete** is what it may see: a snippet `snippets_list` could show it
//!   (`offered`: a folder that is switched on and not kept away from AI tools, not a picture),
//!   and, without `snippets:read`, only the snippets it made. Anything else is answered like an
//!   id that does not exist, so a deletion tells a tool nothing a list would not.
//! * **A folder** goes with its snippets and sub-folders, but only when everything inside it goes:
//!   a folder that holds something the tool may not see (a picture snippet, a sub-folder kept
//!   away or switched off) stays, with that. "No folder" is never deleted. The question says how
//!   many snippets and sub-folders go with it, and names the snippets.
//! * **The person allows exactly what they saw.** Step one (`prepare`) puts the question; the
//!   window (step two, `apply`) is handed the snippets and the folder the person saw and
//!   recomputes what may go from them, so a snippet added to the folder meanwhile is never
//!   deleted, and a folder that gained one stays.
//! * **Undo** puts the folders back, then every snippet where it was (`AiChange::Deleted`), as one
//!   step, also for a list of deletions (`AiChange::Many`). While the person's own Undo is open,
//!   or a practice tour runs, nothing is deleted (`busy`): a tool never takes an Undo away.
//! * **The activity log** gets a row with the counts, never a title, a text or an id.

use super::writes::{AiChange, AskKind, Draft, Fact, Who, bad, check_not_held, refuse};
use super::{TITLE_CHARS, clean, folder_ids, not_found, offered};
use crate::store::Store;
use crate::sync::LockExt;
use clipcraft_bridge::protocol::{ErrorBody, Reply};
use clipcraft_bridge::write::{SnippetDelete, SnippetsDeleted};
use clipcraft_model::Folder;
use std::collections::HashSet;
use std::sync::Mutex;

/// One call deletes at most this many snippets (a folder with more is refused: name them).
pub(crate) const MAX_SNIPPETS: usize = 200;
/// What the question shows of a snippet's text, in characters.
const SHOWN_CHARS: usize = 160;
/// How many snippets the question names; the rest are counted.
const SHOWN_SNIPPETS: usize = 50;

/// What a deletion would take: the snippets, and the folders that go because everything in them
/// does.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Targets {
    pub(crate) snippets: Vec<u64>,
    pub(crate) folders: Vec<u64>,
}

/// May `who` delete snippet `id`? It may see it (`offered`), and either made it or may read.
fn deletable(s: &Store, who: &Who, id: u64) -> bool {
    offered(s, id).is_some_and(|(_, sn)| who.made(sn) || who.reads_snippets(s))
}

/// Does everything in folder `id` go? The folder is switched on and one the tool may see
/// (`tree`: what `folder_ids` gave), every snippet in it is in `gone`, and so is everything in
/// each of its sub-folders. A sub-folder that is not in `tree` (kept away from AI tools) is not
/// the tool's to delete, so nothing above it goes either.
fn all_goes(s: &Store, id: u64, tree: &[u64], gone: &HashSet<u64>, depth: usize) -> bool {
    let Some(f) = s.folders.iter().find(|f| f.id == id) else {
        return false;
    };
    depth < 3
        && !f.loose
        && f.enabled
        && tree.contains(&id)
        && f.snippets.iter().all(|sn| gone.contains(&sn.id))
        && s.folders
            .iter()
            .filter(|c| c.parent == Some(id))
            .all(|c| all_goes(s, c.id, tree, gone, depth + 1))
}

/// The folders of `tree` (the folder, then its sub-folders) that go when `snippets` do.
fn folders_that_go(s: &Store, tree: &[u64], snippets: &[u64]) -> Vec<u64> {
    let gone: HashSet<u64> = snippets.iter().copied().collect();
    tree.iter()
        .copied()
        .filter(|id| all_goes(s, *id, tree, &gone, 0))
        .collect()
}

/// The folder `spec` names, as the tool may see it: its tree (the folder first, then its
/// sub-folders the tool may see), or not found.
fn tree_of(s: &Store, who: &Who, spec: &str) -> Result<Vec<u64>, ErrorBody> {
    // Without `snippets:read` a tool does not see folders at all.
    if !who.reads_snippets(s) {
        return Err(not_found("folder"));
    }
    let tree = folder_ids(s, spec)?.ok_or_else(|| not_found("folder"))?;
    let root = tree
        .first()
        .and_then(|id| s.folders.iter().find(|f| f.id == *id))
        .ok_or_else(|| not_found("folder"))?;
    if !root.enabled {
        return Err(not_found("folder"));
    }
    if root.loose {
        return Err(bad(
            "\"No folder\" cannot be deleted: name the snippets in it by `ids`",
        ));
    }
    Ok(tree)
}

/// What a request from the wire would delete now.
fn targets(s: &Store, who: &Who, p: &SnippetDelete) -> Result<Targets, ErrorBody> {
    let spec = p.folder.as_deref().map(str::trim).filter(|f| !f.is_empty());
    let Some(spec) = spec else {
        let mut snippets: Vec<u64> = Vec::new();
        for id in &p.ids {
            if !snippets.contains(id) && deletable(s, who, *id) {
                snippets.push(*id);
            }
        }
        if snippets.is_empty() {
            return Err(not_found("snippet"));
        }
        return Ok(Targets {
            snippets,
            folders: Vec::new(),
        });
    };
    let tree = tree_of(s, who, spec)?;
    let snippets: Vec<u64> = tree
        .iter()
        .filter_map(|id| s.folders.iter().find(|f| f.id == *id))
        .flat_map(|f| f.snippets.iter().map(|sn| sn.id))
        .filter(|id| deletable(s, who, *id))
        .collect();
    let folders = folders_that_go(s, &tree, &snippets);
    if snippets.is_empty() && folders.is_empty() {
        return Err(not_found("folder"));
    }
    Ok(Targets { snippets, folders })
}

/// What the person allowed, as the window deletes it: `snippets` they saw, and the folder
/// (`root`) whose emptied folders went with them. Recomputed under the lock, so only what is
/// still the tool's to delete, and still inside what they saw, goes.
fn approved_targets(
    s: &Store,
    who: &Who,
    snippets: &[u64],
    root: Option<u64>,
) -> Result<Targets, ErrorBody> {
    let snippets: Vec<u64> = snippets
        .iter()
        .copied()
        .filter(|id| deletable(s, who, *id))
        .collect();
    let folders = match root {
        Some(root) => {
            let tree = tree_of(s, who, &root.to_string())?;
            folders_that_go(s, &tree, &snippets)
        }
        None => Vec::new(),
    };
    if snippets.is_empty() && folders.is_empty() {
        return Err(not_found("snippet"));
    }
    Ok(Targets { snippets, folders })
}

fn counts(snippets: usize, folders: usize) -> String {
    let mut parts = vec![crate::i18n::tn(snippets, "{} snippet", "{} snippets")];
    if folders > 0 {
        parts.push(crate::i18n::tn(folders, "{} folder", "{} folders"));
    }
    parts.join(", ")
}

/// The question for `t`: names the snippets (title, folder, a short preview), and for a folder
/// says how many snippets and sub-folders go with it.
fn draft_for(s: &Store, who: &Who, t: &Targets, folder_mode: bool) -> Draft {
    let mut facts = Vec::new();
    let top: Vec<u64> = t
        .folders
        .iter()
        .copied()
        .filter(|id| {
            s.folders
                .iter()
                .find(|f| f.id == *id)
                .is_some_and(|f| f.parent.is_none_or(|p| !t.folders.contains(&p)))
        })
        .collect();
    for id in &top {
        let below: Vec<u64> = t
            .folders
            .iter()
            .copied()
            .filter(|c| {
                s.folders
                    .iter()
                    .any(|f| f.id == *c && f.parent == Some(*id))
            })
            .collect();
        let inside = t
            .snippets
            .iter()
            .filter(|sid| {
                s.snippet(**sid)
                    .is_some_and(|(f, _)| f.id == *id || below.contains(&f.id))
            })
            .count();
        facts.push(Fact {
            what: "Folder",
            text: format!(
                "{}\n{}",
                super::writes::path_of(s, *id),
                crate::i18n::tf("With it: {}", &[&counts(inside, below.len())])
            ),
            block: true,
        });
    }
    for sid in t.snippets.iter().take(SHOWN_SNIPPETS) {
        let Some((f, sn)) = s.snippet(*sid) else {
            continue;
        };
        let place = if f.loose {
            clean(&sn.title, TITLE_CHARS)
        } else {
            format!(
                "{} › {}",
                super::writes::path_of(s, f.id),
                clean(&sn.title, TITLE_CHARS)
            )
        };
        facts.push(Fact {
            what: "Snippet",
            text: format!("{place}\n{}", clean(&sn.content, SHOWN_CHARS)),
            block: true,
        });
    }
    if t.snippets.len() > SHOWN_SNIPPETS {
        facts.push(Fact {
            what: "More",
            text: crate::i18n::tf("and {} more", &[&(t.snippets.len() - SHOWN_SNIPPETS)]),
            block: false,
        });
    }
    let (title, folder) = match (t.snippets.as_slice(), top.as_slice()) {
        ([one], []) => s.snippet(*one).map_or_else(Default::default, |(f, sn)| {
            (
                clean(&sn.title, TITLE_CHARS),
                super::writes::path_of(s, f.id),
            )
        }),
        (_, [first, ..]) if folder_mode => (super::writes::path_of(s, *first), String::new()),
        _ => (
            crate::i18n::tn(t.snippets.len(), "{} snippet", "{} snippets"),
            String::new(),
        ),
    };
    Draft {
        kind: AskKind::DeleteSnippets,
        client: clean(&who.name, TITLE_CHARS),
        client_id: who.id.clone(),
        title,
        folder,
        facts,
        deletes: Some((t.snippets.len(), t.folders.len())),
        ..Draft::default()
    }
}

/// Step one, on the connection's thread: what the request would delete, as the question that
/// shows it, and the command the window is to carry out if the person allows it: the snippets
/// they saw and, for a folder, its id.
pub(crate) fn prepare(
    store: &Mutex<Store>,
    who: &Who,
    p: &SnippetDelete,
) -> Result<(Draft, SnippetDelete), ErrorBody> {
    let s = store.lock_or_recover();
    check_not_held(&s)?;
    let t = targets(&s, who, p)?;
    if t.snippets.len() > MAX_SNIPPETS {
        return Err(bad(format!(
            "that would delete more than {MAX_SNIPPETS} snippets at once: name fewer"
        )));
    }
    let folder_mode = p.folder.is_some();
    let draft = draft_for(&s, who, &t, folder_mode);
    let root = if folder_mode {
        // Re-read the folder the way the window will, by its id.
        let spec = p.folder.as_deref().unwrap_or_default();
        folder_ids(&s, spec.trim())?.and_then(|ids| ids.first().copied())
    } else {
        None
    };
    let approved = SnippetDelete {
        ids: t.snippets,
        folder: root.map(|id| id.to_string()),
    };
    Ok((draft, approved))
}

/// Step two, on the window's thread: delete what the person saw that is still the tool's to
/// delete, and hand back what Undo needs. `asked`: the person's yes; without it nothing is
/// deleted, whatever else is true. `p` is what [`prepare`] gave, never the wire's request.
pub(crate) fn apply(
    store: &Mutex<Store>,
    who: &Who,
    p: &SnippetDelete,
    asked: bool,
) -> Result<(Reply, AiChange), ErrorBody> {
    if !asked {
        return Err(refuse(
            "Deleting snippets needs the person's yes in ClipCraft, and it was not asked.",
        ));
    }
    let mut s = store.lock_or_recover();
    check_not_held(&s)?;
    let root = p
        .folder
        .as_deref()
        .and_then(|f| f.trim().parse::<u64>().ok());
    let t = approved_targets(&s, who, &p.ids, root)?;
    Ok(commit(&mut s, &t))
}

/// Delete `t`: the snippets, then the folders (their places kept for Undo).
fn commit(s: &mut Store, t: &Targets) -> (Reply, AiChange) {
    // Where each folder was, before anything moves (the folders are saved without snippets: the
    // snippets come back through their own record).
    let places: Vec<(usize, Folder)> = s
        .folders
        .iter()
        .enumerate()
        .filter(|(_, f)| t.folders.contains(&f.id))
        .map(|(at, f)| {
            (
                at,
                Folder {
                    snippets: Vec::new(),
                    ..f.clone()
                },
            )
        })
        .collect();
    let snippets = s.take_snippets(&t.snippets);
    s.folders.retain(|f| !t.folders.contains(&f.id));
    s.touch();
    let reply = Reply::SnippetsDeleted(SnippetsDeleted {
        snippets: u32::try_from(snippets.len()).unwrap_or(u32::MAX),
        folders: u32::try_from(places.len()).unwrap_or(u32::MAX),
    });
    (
        reply,
        AiChange::Deleted {
            snippets,
            folders: places,
        },
    )
}
