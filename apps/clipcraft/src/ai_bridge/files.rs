//! The file and tidy-up tools of an AI tool (#319, docs/dev/mcp.md): `snippets_export`,
//! `snippets_import`, `cleanup_plan` and `history_delete`.
//!
//! * **No path reaches this module.** The MCP process (`clipcraft-cli`) holds the roots, reads
//!   the file an import is about and writes the file an export makes; the app is given and gives
//!   text only. So a bug here cannot be made to open a path of the tool's choosing, and the data
//!   folder is out of reach whatever the tool sends.
//! * **Export** is ClipCraft's own snippets export (`importer::export_json`), made only of text
//!   snippets of the folders that are switched on, with no shortcut, no picture, no history, no
//!   secret's name and no setting. A snippet that is the value of a saved secret, or that looks
//!   like a password or a key, is left out and counted (`withheld`): what the history tools
//!   withhold is never in a file either. It needs `files` and `snippets:read`; nobody is asked,
//!   since `snippet_get` gives the same text.
//! * **Import** reads the file as the app's own import does (`parse_snippets`: ClipCraft's
//!   export, the snippets of a backup, Clipy's XML), keeps only its text snippets (never its
//!   history, pictures, settings or shortcuts), refuses a file with hidden characters or a saved
//!   secret's value in a snippet, and adds with `transfer::apply`: only ever additions, never a
//!   replacement. The snippets are marked as made by the tool, a safety backup is written first
//!   (as for any import), and the person is asked before anything is added (a plan is free:
//!   `dry_run`). Undo takes the snippets, and the folders made for them, out again.
//! * **`cleanup_plan`** only looks: copies of a snippet, folders with nothing in them, snippets
//!   never used. It names ids, titles and folders, never text, and changes nothing. It deletes
//!   nothing and offers no deletion itself: `snippet_delete` (`deletes.rs`) is a separate tool
//!   that asks the person.
//! * **`history_delete`** deletes only items the tool could have read (`history::shareable`, the
//!   rule of `history_get`: every other id is answered like one that does not exist), after the
//!   person has seen the items and allowed it, and only the items they saw; the window deletes
//!   them (`ShelfApp::run_control`) and offers Undo, and a deletion with no window to offer it
//!   (a `--headless` run) is refused.

use super::withheld::{Gate, Verdict};
use super::writes::{AiChange, AskKind, Draft, Fact, Who, bad, check_not_held, refuse};
use super::{TITLE_CHARS, clean, folder_ids, has_hidden, history, not_found};
use crate::importer::SnippetsFile;
use crate::store::{Store, now_secs};
use crate::sync::LockExt;
use clipcraft_bridge::files::{
    CleanupEntry, CleanupGroup, CleanupParams, CleanupReport, CleanupWhat, DEFAULT_UNUSED_DAYS,
    DeleteParams, Deleted, EntryKind, ExportParams, Exported, ImportParams, ImportReport,
    MAX_ENTRIES, MAX_FILE_BYTES, MAX_GROUPS,
};
use clipcraft_bridge::protocol::{ErrorBody, ErrorCode, Reply};
use clipcraft_bridge::write::MAX_CONTENT_CHARS;
use clipcraft_model::{Folder, Origin, Snippet};
use std::collections::HashMap;
use std::sync::Mutex;

/// A file brings at most this many snippets in one import.
pub(crate) const MAX_IMPORT_SNIPPETS: usize = 500;
/// The longest folder name an import takes, in characters (a tool's own folders: the same limit).
const FOLDER_NAME_CHARS: usize = 60;
/// What the question shows of an item to delete, in characters.
const SHOWN_ITEM_CHARS: usize = 200;

fn too_large(what: &str) -> ErrorBody {
    ErrorBody::new(
        ErrorCode::TooLarge,
        format!("{what} is longer than {MAX_FILE_BYTES} bytes, which is the most a tool can use"),
    )
}

// ---------------------------------------------------------------------------- export

/// May this snippet be written to a file? A text snippet; and not the value of a saved secret,
/// nor something that looks like a password or a key, nor a text a rule keeps from AI tools
/// (#360: `gate`).
fn exportable(s: &Store, gate: &Gate, sn: &Snippet) -> bool {
    sn.image.is_none()
        && s.find_secret(&sn.content).is_none()
        && crate::store::detect_sensitive(&sn.content).is_none()
        && gate.snippet(sn) == Verdict::Open
}

/// `snippets_export`: ClipCraft's export of the text snippets in the folders that are switched
/// on (and in `p.folder`, with its sub-folders, when given).
pub(crate) fn export(store: &Mutex<Store>, p: &ExportParams) -> Result<Reply, ErrorBody> {
    let s = store.lock_or_recover();
    let wanted = match p.folder.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
        None => None,
        Some(spec) => Some(folder_ids(&s, spec)?.ok_or_else(|| not_found("folder"))?),
    };
    let mut withheld = 0u32;
    let gate = Gate::new(&s);
    let mut folders: Vec<Folder> = Vec::new();
    for f in &s.folders {
        if !f.enabled
            || !super::shared(&s, f)
            || wanted.as_ref().is_some_and(|ids| !ids.contains(&f.id))
        {
            continue;
        }
        let mut copy = f.clone();
        copy.hotkey.clear();
        copy.collapsed = false;
        copy.snippets.retain(|sn| {
            // Pictures are not offered to a tool at all (and so not counted as withheld).
            if sn.image.is_some() {
                return false;
            }
            // A snippet hidden by its title or description does not exist for a tool: it is
            // not counted either (no oracle, D7).
            if gate.snippet(sn) == Verdict::Hidden {
                return false;
            }
            let ok = exportable(&s, &gate, sn);
            if !ok {
                withheld += 1;
            }
            ok
        });
        for sn in &mut copy.snippets {
            sn.hotkey.clear();
        }
        folders.push(copy);
    }
    let on_disk = crate::folder_tree::for_disk(&folders);
    let snippets: usize = on_disk.iter().map(|f| f.snippets.len()).sum();
    let bytes = crate::importer::export_json(&s, &folders).map_err(|e| {
        ErrorBody::new(
            ErrorCode::Failed,
            format!("the export could not be made: {e}"),
        )
    })?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(too_large("the export"));
    }
    let json = String::from_utf8(bytes)
        .map_err(|_| ErrorBody::new(ErrorCode::Failed, "the export is not text"))?;
    Ok(Reply::Exported(Exported {
        json,
        snippets: u32::try_from(snippets).unwrap_or(u32::MAX),
        folders: u32::try_from(on_disk.len()).unwrap_or(u32::MAX),
        withheld,
    }))
}

// ---------------------------------------------------------------------------- cleanup

fn days_since(created: u64, now: u64) -> u32 {
    u32::try_from(now.saturating_sub(created) / 86_400).unwrap_or(u32::MAX)
}

fn snippet_entry(s: &Store, folder: &Folder, sn: &Snippet, now: u64) -> CleanupEntry {
    CleanupEntry {
        kind: EntryKind::Snippet,
        id: sn.id,
        title: clean(&sn.title, TITLE_CHARS),
        folder_path: clean(
            &clipcraft_snippets::folder_tree::path_label(&s.folders, folder.id),
            TITLE_CHARS,
        ),
        uses: sn.uses,
        age_days: if sn.created == 0 {
            0
        } else {
            days_since(sn.created, now)
        },
    }
}

/// What a tool is told about the snippets and folders. Only what `snippets_list` already shows
/// (text snippets of folders that are switched on), and never a text.
fn report(s: &Store, p: &CleanupParams, now: u64) -> CleanupReport {
    let gate = Gate::new(s);
    let mut groups: Vec<CleanupGroup> = Vec::new();
    match p.what {
        CleanupWhat::DuplicateSnippets => {
            // The same text (blanks at the ends aside), whichever title and folder.
            let mut by_text: HashMap<&str, Vec<(&Folder, &Snippet)>> = HashMap::new();
            let mut order: Vec<&str> = Vec::new();
            for f in s
                .folders
                .iter()
                .filter(|f| f.enabled && super::shared(s, f))
            {
                // A text a rule keeps from tools is never the key of a group (no oracle, D7):
                // a tool could otherwise make a snippet of a guess and see it grouped.
                for sn in f
                    .snippets
                    .iter()
                    .filter(|sn| sn.image.is_none() && gate.snippet(sn) == Verdict::Open)
                {
                    let key = sn.content.trim();
                    if key.is_empty() {
                        continue;
                    }
                    let list = by_text.entry(key).or_default();
                    if list.is_empty() {
                        order.push(key);
                    }
                    list.push((f, sn));
                }
            }
            for key in order {
                let Some(copies) = by_text.get(key).filter(|c| c.len() > 1) else {
                    continue;
                };
                // The one to keep: used most, then the oldest, then the first.
                let keep = copies
                    .iter()
                    .min_by_key(|(_, sn)| (std::cmp::Reverse(sn.uses), sn.created, sn.id))
                    .map(|(_, sn)| sn.id);
                groups.push(CleanupGroup {
                    entries: copies
                        .iter()
                        .take(MAX_ENTRIES)
                        .map(|(f, sn)| snippet_entry(s, f, sn, now))
                        .collect(),
                    keep,
                });
            }
        }
        CleanupWhat::EmptyFolders => {
            for f in s
                .folders
                .iter()
                .filter(|f| f.enabled && !f.loose && super::shared(s, f))
            {
                // A sub-folder kept away does not count: for the tool it is not there. Nor does
                // a snippet hidden by its title or description (D7).
                if f.snippets
                    .iter()
                    .all(|sn| gate.snippet(sn) == Verdict::Hidden)
                    && !clipcraft_snippets::folder_tree::children(&s.folders, f.id)
                        .iter()
                        .any(|c| super::shared(s, c))
                {
                    groups.push(CleanupGroup {
                        entries: vec![CleanupEntry {
                            kind: EntryKind::Folder,
                            id: f.id,
                            title: clean(&f.name, TITLE_CHARS),
                            folder_path: clean(
                                &clipcraft_snippets::folder_tree::path_label(&s.folders, f.id),
                                TITLE_CHARS,
                            ),
                            uses: 0,
                            age_days: 0,
                        }],
                        keep: None,
                    });
                }
            }
        }
        CleanupWhat::UnusedSnippets => {
            let days = u64::from(p.days.unwrap_or(DEFAULT_UNUSED_DAYS));
            let mut found: Vec<(u64, CleanupEntry)> = Vec::new();
            for f in s
                .folders
                .iter()
                .filter(|f| f.enabled && super::shared(s, f))
            {
                for sn in &f.snippets {
                    // A snippet with no date has no age; one with a shortcut is used by it.
                    if sn.image.is_some()
                        || gate.snippet(sn) == Verdict::Hidden
                        || sn.uses > 0
                        || sn.created == 0
                        || !sn.hotkey.trim().is_empty()
                        || now.saturating_sub(sn.created) < days * 86_400
                    {
                        continue;
                    }
                    found.push((sn.created, snippet_entry(s, f, sn, now)));
                }
            }
            found.sort_by_key(|(created, e)| (*created, e.id));
            groups.extend(found.into_iter().map(|(_, e)| CleanupGroup {
                entries: vec![e],
                keep: None,
            }));
        }
    }
    let total = groups.len() as u64;
    groups.truncate(MAX_GROUPS);
    CleanupReport {
        what: p.what,
        groups,
        total,
    }
}

/// `cleanup_plan`: a report, and nothing changed.
pub(crate) fn cleanup(store: &Mutex<Store>, p: &CleanupParams) -> Result<Reply, ErrorBody> {
    let s = store.lock_or_recover();
    Ok(Reply::Cleanup(report(&s, p, now_secs())))
}

// ---------------------------------------------------------------------------- import

/// A file read and checked: what it would add, ready to be added.
struct ImportPlan {
    file: SnippetsFile,
    report: ImportReport,
}

/// Why a file could not be read, for the tool. The JSON parser's own words can quote a value of
/// the file (`invalid type: string "…"`), and the file may be one the person picked in the Open
/// window, which the tool never saw: so only the line is told, never what is on it.
fn unreadable_file(e: &clipcraft_import::snippets_file::ImportError) -> String {
    match e {
        clipcraft_import::snippets_file::ImportError::Json(j) => format!(
            "that file is not a ClipCraft or Clipy snippets file (line {})",
            j.line()
        ),
        clipcraft_import::snippets_file::ImportError::Read(_) => {
            "that file could not be read".to_string()
        }
        _ => "that file is not a ClipCraft or Clipy snippets file, or has no snippets".to_string(),
    }
}

/// The text snippets of `text`, checked, and what adding them would do (nothing is changed).
fn plan_import(s: &mut Store, p: &ImportParams) -> Result<ImportPlan, ErrorBody> {
    check_not_held(s)?;
    if p.text.len() > MAX_FILE_BYTES {
        return Err(too_large("the file"));
    }
    let mut file = clipcraft_import::snippets_file::parse_snippets(&p.text)
        .map_err(|e| ErrorBody::new(ErrorCode::BadRequest, unreadable_file(&e)))?;
    // What an AI tool never adds: pictures (no tool is given the pixels either), and so anything
    // that is not text.
    let mut unusable = 0usize;
    for f in &mut file.folders {
        // A folder a tool brings is one the tool may see: a mark a file carries is not taken.
        f.share_with_ai = true;
        f.origin = None;
        let before = f.snippets.len();
        f.snippets.retain(|sn| sn.image.is_none());
        unusable += before - f.snippets.len();
    }
    file.pictures.clear();
    let in_file: usize = file.folders.iter().map(|f| f.snippets.len()).sum();
    if in_file == 0 {
        return Err(bad("the file has no text snippets to add"));
    }
    if in_file > MAX_IMPORT_SNIPPETS {
        return Err(bad(format!(
            "the file has {in_file} snippets: a tool adds at most {MAX_IMPORT_SNIPPETS} at a time"
        )));
    }
    for f in &file.folders {
        let name = f.name.trim();
        if name.chars().count() > FOLDER_NAME_CHARS || has_hidden(name) {
            return Err(bad(
                "a folder in the file has a name that is too long or has hidden or control characters",
            ));
        }
        for sn in &f.snippets {
            if has_hidden(&sn.title) || has_hidden(&sn.content) || has_hidden(&sn.description) {
                return Err(bad(
                    "a snippet in the file has hidden or control characters (zero-width, direction or escape codes); remove them",
                ));
            }
            if sn.content.chars().count() > MAX_CONTENT_CHARS {
                return Err(bad(format!(
                    "a snippet in the file is longer than {MAX_CONTENT_CHARS} characters"
                )));
            }
        }
    }
    // The history a backup brings is never added by a tool: only counted, to say so.
    let history_left_out = if p.text.trim_start().starts_with('{') {
        clipcraft_import::backup::parse_backup(&p.text)
            .map(|b| b.parsed.history.len())
            .unwrap_or(0)
    } else {
        0
    };
    let parsed = crate::sources::Parsed {
        folders: SnippetsFile {
            folders: file.folders.clone(),
            pictures: HashMap::new(),
        },
        history: Vec::new(),
        unusable,
    };
    // A match against a snippet whose text a rule keeps from tools is not a match: what the plan
    // says, and what is added after the person's yes, never depends on that text (D7).
    let gate = Gate::new(s);
    let plan = crate::transfer::preview_for_ai(s, &parsed, &|sn| gate.snippet(sn) != Verdict::Open);
    // The folders kept away from AI tools are not counted: for a tool they are not there.
    let known = crate::folder_tree::shared_with_ai(&s.folders).count();
    if known + plan.snippets.new_folders > super::writes::MAX_FOLDERS {
        return Err(bad(format!(
            "ClipCraft has {} folders already and the file would make more than {} in all",
            known,
            super::writes::MAX_FOLDERS
        )));
    }
    let n = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
    Ok(ImportPlan {
        file: parsed.folders,
        report: ImportReport {
            applied: false,
            in_file: n(in_file),
            add: n(plan.snippets.snippets),
            new_folders: n(plan.snippets.new_folders),
            already_there: n(plan.snippets.skipped),
            look_secret: n(plan.snippets_look_secret),
            history_left_out: n(history_left_out),
            unusable: n(unusable),
        },
    })
}

fn import_draft(who: &Who, p: &ImportParams, r: &ImportReport) -> Draft {
    let count = |what: &'static str, n: u32| Fact {
        what,
        text: n.to_string(),
        block: false,
    };
    let mut facts = vec![
        Fact {
            what: "File",
            text: clean(&p.name, TITLE_CHARS),
            block: false,
        },
        count("Snippets to add", r.add),
        count("New folders", r.new_folders),
        count("Already in ClipCraft", r.already_there),
    ];
    if r.look_secret > 0 {
        facts.push(count("Look like passwords or keys", r.look_secret));
    }
    Draft {
        kind: AskKind::Import,
        client: clean(&who.name, TITLE_CHARS),
        client_id: who.id.clone(),
        title: clean(&p.name, TITLE_CHARS),
        facts,
        ..Draft::default()
    }
}

/// A snippet of the file that is the value of a saved secret is never added. This is checked only
/// after the person's yes (`apply_import`): a plan, or a refusal before anyone is asked, would
/// let a tool try hundreds of guesses at a secret's value per call, with nobody seeing it.
fn holds_secret_values(s: &Store, file: &SnippetsFile) -> bool {
    file.folders
        .iter()
        .flat_map(|f| &f.snippets)
        .any(|sn| s.find_secret(&sn.content).is_some())
}

fn check_no_secret_values(s: &Store, file: &SnippetsFile) -> Result<(), ErrorBody> {
    if holds_secret_values(s, file) {
        return Err(refuse(
            "A snippet in the file is the value of a secret saved in ClipCraft, which is never kept as a snippet. Nothing was added.",
        ));
    }
    Ok(())
}

/// Step one of an import, on the connection's thread: read the file's text, say what it would
/// add, and say whether the person must be asked (a `Draft`) before it is: not for a plan, and
/// not when there is nothing to add.
pub(crate) fn prepare_import(
    store: &Mutex<Store>,
    who: &Who,
    p: &ImportParams,
) -> Result<(ImportReport, Option<Draft>), ErrorBody> {
    let mut s = store.lock_or_recover();
    stopped(&s, who, p)?;
    let plan = plan_import(&mut s, p)?;
    let adds = plan.report.add > 0 || plan.report.new_folders > 0;
    // Every import is put to the person, trust or no trust (`AskKind::trustable`), so whether
    // they are asked never depends on what the file holds; a saved secret's value in it is
    // refused only after their yes (re-check of the 0.14.0 fixes).
    let draft = (!p.dry_run && adds).then(|| import_draft(who, p, &plan.report));
    Ok((plan.report, draft))
}

/// A tool whose snippet writes stopped (it kept sending saved secrets' values,
/// `writes::SECRET_GUESSES`) adds nothing from a file either; a plan is still a plan.
fn stopped(s: &Store, who: &Who, p: &ImportParams) -> Result<(), ErrorBody> {
    if !p.dry_run && s.ai_confirm.writes_stopped(&who.id) {
        return Err(refuse(super::writes::WRITES_STOPPED));
    }
    Ok(())
}

/// Step two: add the snippets (the window's thread, so that it can offer Undo; a `--headless`
/// run's connection). Checked again under the lock. `asked`: the person allowed it. A plan and
/// a file with nothing to add change nothing.
pub(crate) fn apply_import(
    store: &Mutex<Store>,
    who: &Who,
    p: &ImportParams,
    asked: bool,
) -> Result<(Reply, Option<AiChange>), ErrorBody> {
    let mut s = store.lock_or_recover();
    stopped(&s, who, p)?;
    let plan = plan_import(&mut s, p)?;
    let adds = plan.report.add > 0 || plan.report.new_folders > 0;
    if p.dry_run || !adds {
        return Ok((Reply::ImportPlan(plan.report), None));
    }
    if !asked {
        return Err(refuse(
            "Adding snippets from a file needs the person's yes in ClipCraft, and it was not asked.",
        ));
    }
    // One strike for the tool per import refused this way (`writes::SECRET_GUESSES`).
    if let Err(e) = check_no_secret_values(&s, &plan.file) {
        s.ai_confirm.note_secret_refusal(who);
        return Err(e);
    }
    let now = now_secs();
    // A safety backup first, as for any import. A store with no folder (sample data) has no
    // place for it and nothing to lose.
    match crate::backup::safety_backup(&s, "ai-import", now) {
        Ok(_) | Err(crate::backup::BackupError::NoFolder) => {}
        Err(e) => {
            return Err(ErrorBody::new(
                ErrorCode::Failed,
                format!(
                    "nothing was added, because a safety backup could not be written first ({e})"
                ),
            ));
        }
    }
    let first_new = s.next_id;
    let parsed = crate::sources::Parsed {
        folders: plan.file,
        history: Vec::new(),
        unusable: 0,
    };
    let gate = Gate::new(&s);
    let done =
        crate::transfer::apply_for_ai(&mut s, parsed, &|sn| gate.snippet(sn) != Verdict::Open);
    // What was added: everything with an id from this moment on. It is marked as the tool's
    // (never as the person's), so the list shows "Made by AI", and Undo knows what to take out.
    let mut snippets = Vec::new();
    for f in &mut s.folders {
        for sn in &mut f.snippets {
            if sn.id >= first_new {
                sn.origin = Some(Origin::ai(&who.name, &who.id, now));
                snippets.push(sn.id);
            }
        }
    }
    // The folders the import made say so, for the person (#360).
    for f in s.folders.iter_mut().filter(|f| f.id >= first_new) {
        f.origin = Some(Origin::ai(&who.name, &who.id, now));
    }
    let folders: Vec<u64> = s
        .folders
        .iter()
        .filter(|f| f.id >= first_new)
        .map(|f| f.id)
        .collect();
    s.touch();
    let mut report = plan.report;
    report.applied = true;
    report.add = u32::try_from(done.snippets.snippets).unwrap_or(u32::MAX);
    report.new_folders = u32::try_from(done.snippets.new_folders).unwrap_or(u32::MAX);
    Ok((
        Reply::ImportPlan(report),
        Some(AiChange::Imported { snippets, folders }),
    ))
}

/// An import in a run with no window (`--headless`, and the tests): prepare, ask when the rules
/// say so, apply. Not undoable there.
pub(crate) fn run_import_without_window(
    store: &Mutex<Store>,
    who: &Who,
    p: &ImportParams,
) -> Result<Reply, ErrorBody> {
    let (_, draft) = prepare_import(store, who, p)?;
    let asked = match draft {
        Some(d) => {
            super::ask_person(store, d, || {})?;
            true
        }
        None => false,
    };
    apply_import(store, who, p, asked).map(|(reply, _)| reply)
}

// ---------------------------------------------------------------------------- delete

/// What the question shows of one item.
fn shown_item(s: &Store, id: u64) -> Option<Fact> {
    let (text, _) = history::shareable(s, id)?;
    let c = s.clips.iter().find(|c| c.id == id)?;
    let app = c
        .source
        .as_ref()
        .map(|a| clean(&a.name, 60))
        .filter(|n| !n.is_empty());
    let mut head = crate::store::local_time(c.created);
    if let Some(app) = app {
        head = format!("{head} · {app}");
    }
    if c.pinned {
        head = format!("{head} · {}", crate::i18n::t("Pinned"));
    }
    Some(Fact {
        what: "Item",
        text: format!("{head}\n{}", clean(text, SHOWN_ITEM_CHARS)),
        block: true,
    })
}

/// The ids of `p` that a tool may delete: items it could read (`history::shareable`), each once,
/// in the order given. Anything else is not in the list, which tells the tool nothing about it.
fn deletable(s: &Store, p: &DeleteParams) -> Vec<u64> {
    let mut seen = Vec::new();
    for id in &p.ids {
        if !seen.contains(id) && history::shareable(s, *id).is_some() {
            seen.push(*id);
        }
    }
    seen
}

/// Step one of `history_delete`, on the connection's thread: the items the tool may delete, and
/// the question that shows them. Nothing to delete is "no such item", the one answer for an id
/// that is not there and one that may not be shared.
pub(crate) fn prepare_delete(
    store: &Mutex<Store>,
    who: &Who,
    p: &DeleteParams,
) -> Result<(Draft, Vec<u64>), ErrorBody> {
    let s = store.lock_or_recover();
    check_not_held(&s)?;
    let ids = deletable(&s, p);
    if ids.is_empty() {
        return Err(not_found("history item that can be shared"));
    }
    let facts = ids.iter().filter_map(|id| shown_item(&s, *id)).collect();
    let draft = Draft {
        kind: AskKind::Delete,
        client: clean(&who.name, TITLE_CHARS),
        client_id: who.id.clone(),
        facts,
        ..Draft::default()
    };
    Ok((draft, ids))
}

/// Step two, on the window's thread: delete the items the person saw (`p.ids` is only that
/// list, see `control.rs`) that may still be shared, and hand them back so Undo can restore
/// them. `asked` is the person's yes; without it nothing is deleted, whatever else is true.
pub(crate) fn apply_delete(
    store: &Mutex<Store>,
    p: &DeleteParams,
    asked: bool,
) -> Result<Vec<crate::undo::DeletedClip>, ErrorBody> {
    if !asked {
        return Err(refuse(
            "Deleting history items needs the person's yes in ClipCraft, and it was not asked.",
        ));
    }
    let mut s = store.lock_or_recover();
    check_not_held(&s)?;
    let ids = deletable(&s, p);
    let taken = s.take_clips(&ids);
    if taken.is_empty() {
        return Err(not_found("history item that can be shared"));
    }
    Ok(taken)
}

/// The reply to a deletion of `n` items.
pub(crate) fn deleted_reply(n: usize) -> Reply {
    Reply::Deleted(Deleted {
        deleted: u32::try_from(n).unwrap_or(u32::MAX),
    })
}
