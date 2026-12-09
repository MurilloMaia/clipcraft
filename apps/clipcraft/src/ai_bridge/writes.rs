//! What an AI tool may write (#316, docs/dev/mcp.md decision 8): `snippet_create`,
//! `snippet_update` and `snippet_from_history`.
//!
//! * **Marked.** A snippet a tool makes carries `origin` (`clipcraft_model::Origin`: the kind
//!   `ai`, the tool's name and id, the time). The snippets list and the editor show "Made by AI".
//!   It goes to the folder the tool named (made if it is not there, up to two levels); no
//!   quarantine folder.
//! * **Who is asked.** Creating needs only the `snippets:write` grant: no question. Changing a
//!   snippet asks the person in the app first, unless this tool made it and nobody has edited it
//!   since: then the tool is only changing its own words. The question is a dialog with Deny
//!   focused; no answer within [`CONFIRM_WAIT`] is a no. A snippet the person made is never
//!   marked as the tool's by a change they allowed.
//! * **How.** Everything goes through the [`Store`] (and so its save thread) and its undo: on the
//!   window's side `control.rs` offers the Undo toast with [`AiChange`]. Validation is one
//!   function per tool over `&Store` (`plan_*`), run before anything is asked and again under
//!   the lock when the change is made, so a request that is wrong never opens a dialog and a
//!   changed snippet is never written from a stale plan.
//! * **Limits.** Text with hidden characters is refused (title, text, description, folder), the
//!   value of a saved secret is refused, a tool makes at most [`MAX_NEW`] snippets in
//!   [`NEW_WINDOW_SECS`], folders go at most two levels deep and there are at most
//!   [`MAX_FOLDERS`] of them. `snippet_from_history` takes only what the history shows
//!   (`history::shareable`, the rule of #317's `history_get`).
//! * **The answer** is ids and a folder path; the activity log keeps ids too, never text.

use super::{
    TITLE_CHARS, clean, folder_ref, has_hidden, is_hidden, not_found, offered, path_is_ambiguous,
    pick_folder,
};
use crate::store::{Store, now_secs};
use crate::sync::LockExt;
use clipcraft_bridge::auth::Caller;
use clipcraft_bridge::protocol::{Command, ErrorBody, ErrorCode, Reply};
use clipcraft_bridge::write::{
    LANG_PLAIN, MAX_CONTENT_CHARS, Saved, SnippetCreate, SnippetFromHistory, SnippetUpdate,
};
use clipcraft_model::{Folder, Lang, Origin, Snippet};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// How long the person has to answer "may this tool change your snippet?"; after it the answer
/// is no. Shorter than what the CLI waits for a reply (`connect::ASKING_WAIT_SECS`, 45 s).
pub(crate) const CONFIRM_WAIT: Duration = Duration::from_secs(30);
/// How many questions wait at once; the next change is refused as busy.
const MAX_WAITING: usize = 5;
/// A tool may make at most this many snippets in [`NEW_WINDOW_SECS`].
pub(crate) const MAX_NEW: usize = 30;
pub(crate) const NEW_WINDOW_SECS: u64 = 600;
/// There are at most this many folders; a tool cannot make more.
pub(crate) const MAX_FOLDERS: usize = 200;
/// The longest folder name, in characters.
const FOLDER_NAME_CHARS: usize = 60;
/// What the question shows of a text, in characters and lines.
const SHOWN_CHARS: usize = 700;
const SHOWN_LINES: usize = 10;

// ---------------------------------------------------------------------------- who

/// The paired tool that is asking: its id (what `origin` and the log keep), its name, and when
/// the person paired it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Who {
    pub(crate) id: String,
    pub(crate) name: String,
    /// When it was paired (seconds since 1970): a snippet older than that was not made by it,
    /// whatever id its `origin` names (an id used again after `settings.json` was lost).
    pub(crate) paired_at: u64,
}

impl Who {
    /// Did this tool make `sn`? By the id ClipCraft gave it, never its name, and not before it
    /// was paired.
    fn made(&self, sn: &Snippet) -> bool {
        sn.origin.as_ref().is_some_and(|o| {
            o.is_ai() && !self.id.is_empty() && o.client_id == self.id && o.at >= self.paired_at
        })
    }

    /// May it read snippets (`snippets:read`)? A tool without it only sees the snippets it made.
    fn reads_snippets(&self, s: &Store) -> bool {
        s.settings
            .ai_tools
            .decide(
                &self.id,
                clipcraft_model::ai_tools::Scope::SnippetsRead,
                jiff::Timestamp::now(),
            )
            .is_allowed()
    }
}

/// Who `caller` is, from the grants: None for a caller with no credentials, or a client that is
/// gone (the authorizer has refused both already).
pub(crate) fn who_of(store: &Mutex<Store>, caller: &Caller<'_>) -> Option<Who> {
    let creds = caller.credentials?;
    let s = store.lock_or_recover();
    let c = s.settings.ai_tools.client(&creds.client_id)?;
    Some(Who {
        id: c.id.clone(),
        name: c.name.clone(),
        paired_at: c.paired_at,
    })
}

/// While a practice tour runs, the window shows sample data and its Undo belongs to it: a tool's
/// write would change the real snippets out of sight with no Undo, so it waits (`busy`).
pub(crate) fn check_not_held(s: &Store) -> Result<(), ErrorBody> {
    if s.ai_confirm.held {
        return Err(ErrorBody::new(
            ErrorCode::Busy,
            "The person is taking a practice tour in ClipCraft, so nothing is saved for AI tools until it ends. Try again in a few minutes.",
        ));
    }
    Ok(())
}

pub(crate) fn refuse(message: &str) -> ErrorBody {
    ErrorBody::new(ErrorCode::Denied, message)
}

pub(super) fn bad(message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(ErrorCode::BadRequest, message)
}

// ---------------------------------------------------------------------------- the question

/// One field the question shows: what it is, what it is now and what it would be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChangeLine {
    /// The English label (`Title`, `Text`, `Description`, `Shown as`, `Folder`); the window
    /// translates it.
    pub(crate) what: &'static str,
    pub(crate) before: String,
    pub(crate) after: String,
    /// Text of several lines is shown in a box of its own.
    pub(crate) block: bool,
}

/// What a question is about (#319): the dialog says it in its own words, and its button too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AskKind {
    /// A tool changes a snippet it did not make (#316): `lines` say what changes.
    #[default]
    Change,
    /// A tool adds the snippets of a file (#319): `title` is the file's name, `facts` the counts.
    Import,
    /// A tool deletes history items (#319): `facts` list them.
    Delete,
}

/// One thing a question states, as plain text (a count, or an item to delete).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fact {
    /// The English label (`File`, `Snippets to add`, ...); the window translates it.
    pub(crate) what: &'static str,
    pub(crate) text: String,
    /// Text of several lines is shown in a box of its own.
    pub(crate) block: bool,
}

/// What the person is asked to allow.
#[derive(Clone, Debug, Default)]
pub(crate) struct Draft {
    pub(crate) kind: AskKind,
    pub(crate) client: String,
    pub(crate) title: String,
    pub(crate) folder: String,
    pub(crate) lines: Vec<ChangeLine>,
    pub(crate) facts: Vec<Fact>,
}

/// A question that waits for the person.
pub(crate) struct Confirm {
    pub(crate) id: u64,
    pub(crate) draft: Draft,
    /// After this the answer is no, and the question goes.
    pub(crate) until: Instant,
    /// The window has been brought forward for it.
    announced: bool,
    answer: Sender<bool>,
}

/// The questions waiting, oldest first. The tool's connection waits on the other end of each.
pub(crate) struct ConfirmQueue {
    next: u64,
    waiting: Vec<Confirm>,
    /// How long a question waits for the person ([`CONFIRM_WAIT`]; the tests shorten it).
    pub(crate) wait: Duration,
    /// A practice tour runs (`practice.rs` sets it on the real store): writes are refused as busy
    /// and nothing is asked.
    pub(crate) held: bool,
}

impl Default for ConfirmQueue {
    fn default() -> Self {
        Self {
            next: 0,
            waiting: Vec::new(),
            wait: CONFIRM_WAIT,
            held: false,
        }
    }
}

impl ConfirmQueue {
    /// Put a question in the queue: its id and where the answer comes. None when too many wait.
    fn add(&mut self, draft: Draft) -> Option<(u64, Receiver<bool>)> {
        if self.waiting.len() >= MAX_WAITING {
            return None;
        }
        self.next += 1;
        let (answer, rx) = channel();
        self.waiting.push(Confirm {
            id: self.next,
            draft,
            until: Instant::now() + self.wait,
            announced: false,
            answer,
        });
        Some((self.next, rx))
    }

    /// For the window: a question was added since it last looked, so bring it forward. True once
    /// per question.
    pub(crate) fn take_news(&mut self) -> bool {
        let mut news = false;
        for c in &mut self.waiting {
            news |= !c.announced;
            c.announced = true;
        }
        news
    }

    /// The question the dialog shows, and how many wait.
    pub(crate) fn first(&self) -> Option<(&Confirm, usize)> {
        self.waiting.first().map(|c| (c, self.waiting.len()))
    }

    /// The person's answer to question `id`. False when it is gone already.
    pub(crate) fn answer(&mut self, id: u64, allow: bool) -> bool {
        let Some(at) = self.waiting.iter().position(|c| c.id == id) else {
            return false;
        };
        let c = self.waiting.remove(at);
        // The tool may have given up: nobody is listening, and that is not an error.
        let _ = c.answer.send(allow);
        true
    }

    /// Answer every question the same (a test run, or the window closing). How many were waiting.
    pub(crate) fn answer_all(&mut self, allow: bool) -> usize {
        let all = std::mem::take(&mut self.waiting);
        for c in &all {
            let _ = c.answer.send(allow);
        }
        all.len()
    }

    /// Drop the questions whose time is over: their tools have answered "no" for themselves.
    pub(crate) fn expire(&mut self, now: Instant) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|c| c.until > now);
        self.waiting.len() != before
    }

    fn forget(&mut self, id: u64) {
        self.waiting.retain(|c| c.id != id);
    }

    /// A question for a check picture: nobody waits for the answer.
    pub(crate) fn sample(&mut self, draft: Draft) {
        let _ = self.add(draft);
    }
}

/// Ask the person, and wait for the answer on this (the connection's) thread. Yes only when
/// they allow it; no, no answer in time, and a window that closed are all a refusal, with a
/// sentence the tool can pass on. `wake` lets the window know there is something to show.
pub(crate) fn ask_person(
    store: &Mutex<Store>,
    draft: Draft,
    wake: impl Fn(),
) -> Result<(), ErrorBody> {
    let result = match draft.kind {
        AskKind::Change => "the snippet was not changed",
        AskKind::Import => "nothing was added",
        AskKind::Delete => "nothing was deleted",
    };
    let (id, rx, wait) = {
        let mut s = store.lock_or_recover();
        let wait = s.ai_confirm.wait;
        let (id, rx) = s.ai_confirm.add(draft).ok_or_else(|| {
            ErrorBody::new(
                ErrorCode::Busy,
                "ClipCraft is already asking the person about other changes. Try again after they answer.",
            )
        })?;
        (id, rx, wait)
    };
    wake();
    match rx.recv_timeout(wait) {
        Ok(true) => Ok(()),
        Ok(false) => Err(refuse(&format!(
            "The person said no in ClipCraft, so {result}."
        ))),
        Err(_) => {
            store.lock_or_recover().ai_confirm.forget(id);
            Err(refuse(&format!(
                "The person did not answer in ClipCraft in time, so {result}. Nothing is waiting: ask again if it still matters."
            )))
        }
    }
}

// ---------------------------------------------------------------------------- undo

/// What an AI tool did, so Undo can take it back for a few seconds (`undo::Deleted::Ai`).
pub(crate) enum AiChange {
    /// A snippet was made (and these folders for it).
    Created { id: u64, folders: Vec<u64> },
    /// Snippets were added from a file (#319), and these folders made for them.
    Imported {
        snippets: Vec<u64>,
        folders: Vec<u64>,
    },
    /// A snippet was changed: how it was, and where.
    Updated {
        before: Box<Snippet>,
        folder_id: u64,
        index: usize,
        folders: Vec<u64>,
    },
}

impl AiChange {
    /// Was a snippet made (and not changed)? What the "Undo" toast says depends on it.
    pub(crate) fn is_new(&self) -> bool {
        matches!(self, AiChange::Created { .. })
    }

    /// Were snippets added from a file?
    pub(crate) fn is_import(&self) -> bool {
        matches!(self, AiChange::Imported { .. })
    }
}

impl Store {
    /// Take back what an AI tool did: a snippet it made goes (with the folders it made, if they
    /// are empty now), one it changed is as it was, in its folder at its place. False when the
    /// snippet is gone, or the person deleted it already.
    pub(crate) fn undo_ai_change(&mut self, change: AiChange) -> bool {
        let (done, folders) = match change {
            AiChange::Created { id, folders } => {
                let there = self.snippet(id).is_some();
                self.remove_snippet(id);
                (there, folders)
            }
            AiChange::Imported { snippets, folders } => {
                let mut any = false;
                for id in snippets {
                    if self.snippet(id).is_some() {
                        self.remove_snippet(id);
                        any = true;
                    }
                }
                (any, folders)
            }
            AiChange::Updated {
                before,
                folder_id,
                index,
                folders,
            } => {
                let id = before.id;
                let Some((now_in, at)) = self.folders.iter().enumerate().find_map(|(fi, f)| {
                    f.snippets.iter().position(|s| s.id == id).map(|p| (fi, p))
                }) else {
                    return false;
                };
                // Back to its folder, or stays where it is if that folder is gone.
                let back = self
                    .folders
                    .iter()
                    .position(|f| f.id == folder_id)
                    .unwrap_or(now_in);
                self.folders[now_in].snippets.remove(at);
                let list = &mut self.folders[back].snippets;
                list.insert(index.min(list.len()), *before);
                self.touch();
                (true, folders)
            }
        };
        self.drop_empty_folders(&folders);
        done
    }

    /// Delete these folders (the tree is kept) when they hold nothing: the ones a tool made for a
    /// change that was undone.
    fn drop_empty_folders(&mut self, ids: &[u64]) {
        let mut any = false;
        for id in ids.iter().rev() {
            let empty = self
                .folders
                .iter()
                .find(|f| f.id == *id)
                .is_some_and(|f| f.snippets.is_empty())
                && crate::folder_tree::children(&self.folders, *id).is_empty();
            if empty {
                crate::folder_tree::remove_tree(&mut self.folders, *id);
                any = true;
            }
        }
        if any {
            self.touch();
        }
    }
}

// ---------------------------------------------------------------------------- folders

/// Where a snippet goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// A folder that is there.
    Existing(u64),
    /// A folder to make, under `parent` (a folder that is there) or at the top; `names` are the
    /// folders to make, outermost first (one, or two with no parent).
    Make {
        parent: Option<u64>,
        names: Vec<String>,
    },
}

fn is_loose_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n == crate::i18n::t("No folder").to_lowercase() || n == "no folder"
}

/// One part of a folder path, checked.
fn folder_part(part: &str) -> Result<String, ErrorBody> {
    let name = part.trim();
    if name.is_empty() {
        return Err(bad(
            "`folder` has an empty part: use \"Folder\" or \"Folder/Sub-folder\"",
        ));
    }
    if name.chars().count() > FOLDER_NAME_CHARS {
        return Err(bad(format!(
            "a folder name is longer than {FOLDER_NAME_CHARS} characters"
        )));
    }
    if name.chars().any(is_hidden) || name.chars().any(char::is_control) {
        return Err(bad("a folder name has hidden or control characters"));
    }
    if is_loose_name(name) {
        return Err(bad("\"No folder\" is not a folder a tool can name"));
    }
    Ok(name.to_string())
}

/// Where `spec` (a folder's id, or its path "Folder" or "Folder/Sub-folder"; nothing: the first
/// folder that is switched on, else a new "Saved") leads. A path that is not there is to be made,
/// so a request for a folder that is wrong in itself (a third level, an empty part, a name with
/// control characters, a folder that is switched off) is refused here, before anything is written.
///
/// A folder the person keeps away from AI tools (#360) is not there: not found by id, and not by
/// name, so what is asked for is answered exactly as for a folder that does not exist (a path
/// is then made new). Nothing here can tell the two apart.
pub(crate) fn resolve_folder(s: &Store, spec: Option<&str>) -> Result<Target, ErrorBody> {
    let all = &s.folders;
    let shown: Vec<&Folder> = all.iter().filter(|f| super::shared(s, f)).collect();
    let folders = &shown;
    let Some(spec) = spec.map(str::trim).filter(|f| !f.is_empty()) else {
        return Ok(folders.iter().find(|f| f.enabled && !f.loose).map_or_else(
            || Target::Make {
                parent: None,
                names: vec![crate::i18n::t("Saved").to_string()],
            },
            |f| Target::Existing(f.id),
        ));
    };
    let on = |f: &Folder| -> Result<u64, ErrorBody> {
        if f.enabled {
            Ok(f.id)
        } else {
            Err(bad(
                "that folder is switched off in ClipCraft, so a tool cannot save to it",
            ))
        }
    };
    // A path a reply gave back must reach the folder it came from, or be refused (#363).
    if path_is_ambiguous(s, spec) {
        return Err(super::ambiguous_folder());
    }
    if let Some(f) = spec
        .parse::<u64>()
        .ok()
        .and_then(|id| folders.iter().find(|f| f.id == id && !f.loose))
    {
        return on(f).map(Target::Existing);
    }
    let names = spec
        .split(['/', '›'])
        .map(folder_part)
        .collect::<Result<Vec<_>, _>>()?;
    if names.len() > 2 {
        return Err(bad(
            "folders go two levels deep: \"Folder\" or \"Folder/Sub-folder\"",
        ));
    }
    let top = pick_folder(
        folders
            .iter()
            .copied()
            .filter(|f| f.parent.is_none() && !f.loose),
        &names[0],
    )?;
    match (top, names.get(1)) {
        (Some(t), None) => on(t).map(Target::Existing),
        (Some(t), Some(sub)) => {
            on(t)?;
            match pick_folder(
                folders.iter().copied().filter(|f| f.parent == Some(t.id)),
                sub,
            )? {
                Some(f) => on(f).map(Target::Existing),
                None => Ok(Target::Make {
                    parent: Some(t.id),
                    names: vec![sub.clone()],
                }),
            }
        }
        (None, _) => Ok(Target::Make {
            parent: None,
            names,
        }),
    }
}

/// How many folders `target` makes.
fn makes(target: &Target) -> usize {
    match target {
        Target::Existing(_) => 0,
        Target::Make { names, .. } => names.len(),
    }
}

/// Make the folders of `target`; the folder to save into and the ids of the ones that are new.
fn make_folders(s: &mut Store, target: &Target, origin: &Origin) -> (u64, Vec<u64>) {
    let Target::Make { parent, names } = target else {
        return match target {
            Target::Existing(id) => (*id, Vec::new()),
            Target::Make { .. } => (0, Vec::new()),
        };
    };
    let mut made = Vec::new();
    let mut under = *parent;
    for name in names {
        let id = s.new_id();
        crate::folder_tree::add_folder(
            &mut s.folders,
            Folder {
                id,
                name: name.clone(),
                enabled: true,
                // A folder a tool made says so (#360), for the person.
                origin: Some(origin.clone()),
                ..Folder::default()
            },
            under,
        );
        made.push(id);
        under = Some(id);
    }
    // The first folder brings "No folder" with it, as the sidebar's "New folder" does.
    s.ensure_loose();
    (made.last().copied().unwrap_or(0), made)
}

fn path_of(s: &Store, folder: u64) -> String {
    clean(
        &clipcraft_snippets::folder_tree::path_label(&s.folders, folder),
        TITLE_CHARS,
    )
}

// ---------------------------------------------------------------------------- checks

fn parse_lang(tag: &str) -> Result<Option<Lang>, ErrorBody> {
    let t = tag.trim();
    if t.eq_ignore_ascii_case(LANG_PLAIN) {
        return Ok(None);
    }
    Lang::ALL
        .into_iter()
        .find(|l| l.tag().eq_ignore_ascii_case(t) || l.name().eq_ignore_ascii_case(t))
        .map(Some)
        .ok_or_else(|| {
            let tags: Vec<&str> = Lang::ALL.iter().map(|l| l.tag()).collect();
            bad(format!(
                "`lang` is one of: {}, or \"{LANG_PLAIN}\"",
                tags.join(", ")
            ))
        })
}

/// A title as one line.
fn one_line(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn check_visible(what: &str, text: &str) -> Result<(), ErrorBody> {
    if has_hidden(text) {
        return Err(bad(format!(
            "`{what}` has hidden or control characters (zero-width, direction or escape codes); remove them"
        )));
    }
    Ok(())
}

/// The text of a snippet a tool wants to keep: visible, and not the value of a saved secret.
fn check_content(s: &Store, content: &str) -> Result<(), ErrorBody> {
    check_visible("content", content)?;
    if s.find_secret(content).is_some() {
        return Err(refuse(
            "That text is the value of a secret saved in ClipCraft, which is never kept as a snippet.",
        ));
    }
    Ok(())
}

/// A tool may not make snippets without end: at most [`MAX_NEW`] in [`NEW_WINDOW_SECS`].
fn check_rate(s: &Store, who: &Who, now: u64) -> Result<(), ErrorBody> {
    let recent = crate::folder_tree::shared_with_ai(&s.folders)
        .flat_map(|f| f.snippets.iter())
        .filter(|sn| {
            sn.origin.as_ref().is_some_and(|o| {
                o.is_ai() && o.client_id == who.id && o.at.saturating_add(NEW_WINDOW_SECS) > now
            })
        })
        .count();
    if recent >= MAX_NEW {
        return Err(ErrorBody::new(
            ErrorCode::Busy,
            format!(
                "This tool has made {MAX_NEW} snippets in the last {} minutes. Wait a while, or ask the person to review them in ClipCraft.",
                NEW_WINDOW_SECS / 60
            ),
        ));
    }
    Ok(())
}

fn check_folder_room(s: &Store, target: &Target) -> Result<(), ErrorBody> {
    // The folders kept away from AI tools are not counted: for a tool they are not there.
    let known = crate::folder_tree::shared_with_ai(&s.folders).count();
    if makes(target) > 0 && known + makes(target) > MAX_FOLDERS {
        return Err(bad(format!(
            "ClipCraft has {MAX_FOLDERS} folders already; name one that is there"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------- create

/// A snippet to make, checked.
#[derive(Debug)]
pub(crate) struct CreatePlan {
    title: String,
    content: String,
    description: String,
    lang: Option<Lang>,
    target: Target,
}

fn plan_create(s: &Store, who: &Who, p: &SnippetCreate, now: u64) -> Result<CreatePlan, ErrorBody> {
    check_visible("title", &p.title)?;
    check_content(s, &p.content)?;
    if let Some(d) = &p.description {
        check_visible("description", d)?;
    }
    let lang = p.lang.as_deref().map(parse_lang).transpose()?.flatten();
    let target = resolve_folder(s, p.folder.as_deref())?;
    check_folder_room(s, &target)?;
    check_rate(s, who, now)?;
    Ok(CreatePlan {
        title: one_line(&p.title),
        content: p.content.clone(),
        description: p
            .description
            .clone()
            .unwrap_or_default()
            .trim_end()
            .to_string(),
        lang,
        target,
    })
}

fn plan_history(
    s: &Store,
    who: &Who,
    p: &SnippetFromHistory,
    now: u64,
) -> Result<CreatePlan, ErrorBody> {
    // One answer for every reason (a picture, a hidden or temporary item, a secret, a key, no
    // such item): which of them it was is not for the tool to learn.
    let (text, lang) = super::history::shareable(s, p.clip_id)
        .filter(|(t, _)| t.chars().count() <= MAX_CONTENT_CHARS)
        .ok_or_else(|| not_found("history item that can be shared"))?;
    let title = match &p.title {
        Some(t) => {
            check_visible("title", t)?;
            one_line(t)
        }
        None => {
            let first: String = text
                .trim()
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(40)
                .collect();
            let first = clean(&first, 40);
            if first.is_empty() {
                crate::i18n::t("Untitled").to_string()
            } else {
                first
            }
        }
    };
    let target = resolve_folder(s, p.folder.as_deref())?;
    check_folder_room(s, &target)?;
    check_rate(s, who, now)?;
    Ok(CreatePlan {
        title,
        content: text.to_string(),
        description: String::new(),
        lang,
        target,
    })
}

fn commit_create(s: &mut Store, who: &Who, plan: CreatePlan, now: u64) -> (Reply, AiChange) {
    let (folder_id, made) = make_folders(s, &plan.target, &Origin::ai(&who.name, &who.id, now));
    let id = s.new_id();
    let snippet = Snippet {
        id,
        title: plan.title,
        content: plan.content,
        description: plan.description,
        lang: plan.lang,
        created: now,
        origin: Some(Origin::ai(&who.name, &who.id, now)),
        ..Snippet::default()
    };
    if let Some(f) = s.folders.iter_mut().find(|f| f.id == folder_id) {
        f.snippets.push(snippet);
    }
    s.touch();
    let reply = Reply::Saved(Saved {
        id,
        folder_id,
        folder_path: folder_ref(s, folder_id).0,
        folder: folder_ref(s, folder_id).1,
        created_folders: u32::try_from(made.len()).unwrap_or(u32::MAX),
    });
    (reply, AiChange::Created { id, folders: made })
}

// ---------------------------------------------------------------------------- update

/// A change to a snippet, checked: only what differs from now.
#[derive(Debug)]
pub(crate) struct UpdatePlan {
    id: u64,
    title: Option<String>,
    content: Option<String>,
    description: Option<String>,
    lang: Option<Option<Lang>>,
    target: Option<Target>,
    /// The tool made this snippet and nobody has edited it since: no question.
    own: bool,
    draft: Draft,
}

impl UpdatePlan {
    fn is_empty(&self) -> bool {
        self.draft.lines.is_empty()
    }
}

/// What a field would become, as the question shows it: all of it (the person allows what they
/// see, so nothing the tool sends is cut off), with no hidden characters. The tool's fields are
/// limited (`clipcraft_bridge::write`), and the dialog scrolls.
fn shown_whole(text: &str) -> String {
    text.chars()
        .filter(|c| !is_hidden(*c))
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// What a field is now, as the question shows it: no hidden characters, at most [`SHOWN_LINES`]
/// lines and [`SHOWN_CHARS`] characters (the person's own text may be long).
fn shown(text: &str) -> String {
    let visible: String = text.chars().filter(|c| !is_hidden(*c)).collect();
    let mut out = String::new();
    for (n, line) in visible.trim_end().lines().enumerate() {
        if n >= SHOWN_LINES || out.chars().count() >= SHOWN_CHARS {
            out.push_str("\n…");
            return out;
        }
        if n > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    if out.chars().count() > SHOWN_CHARS {
        let cut: String = out.chars().take(SHOWN_CHARS).collect();
        return format!("{}…", cut.trim_end());
    }
    out
}

fn plan_update(s: &Store, who: &Who, p: &SnippetUpdate) -> Result<UpdatePlan, ErrorBody> {
    // A tool that may not read snippets learns nothing of the ones it did not make: the same
    // answer as for no such snippet (else a change that changes nothing, done with no question,
    // would tell it a snippet's folder, or confirm a guess of its title).
    let (folder, sn) = offered(s, p.id)
        .filter(|(_, sn)| who.made(sn) || who.reads_snippets(s))
        .ok_or_else(|| not_found("snippet"))?;
    let mut lines = Vec::new();
    let mut plan = UpdatePlan {
        id: sn.id,
        title: None,
        content: None,
        description: None,
        lang: None,
        target: None,
        own: who.made(sn) && sn.origin.as_ref().is_some_and(|o| !o.edited),
        draft: Draft {
            client: clean(&who.name, TITLE_CHARS),
            title: clean(&sn.title, TITLE_CHARS),
            folder: path_of(s, folder.id),
            ..Draft::default()
        },
    };
    if let Some(t) = &p.title {
        check_visible("title", t)?;
        let t = one_line(t);
        if t != sn.title {
            lines.push(ChangeLine {
                what: "Title",
                before: shown(&sn.title),
                after: shown_whole(&t),
                block: false,
            });
            plan.title = Some(t);
        }
    }
    if let Some(c) = &p.content {
        check_content(s, c)?;
        if *c != sn.content {
            lines.push(ChangeLine {
                what: "Text",
                before: shown(&sn.content),
                after: shown_whole(c),
                block: true,
            });
            plan.content = Some(c.clone());
        }
    }
    if let Some(d) = &p.description {
        check_visible("description", d)?;
        let d = d.trim_end().to_string();
        if d != sn.description {
            lines.push(ChangeLine {
                what: "Description",
                before: shown(&sn.description),
                after: shown_whole(&d),
                block: d.contains('\n') || sn.description.contains('\n'),
            });
            plan.description = Some(d);
        }
    }
    if let Some(l) = &p.lang {
        let lang = parse_lang(l)?;
        if lang != sn.lang {
            let name = |l: Option<Lang>| {
                l.map_or_else(|| LANG_PLAIN.to_string(), |l| l.name().to_string())
            };
            lines.push(ChangeLine {
                what: "Show as",
                before: name(sn.lang),
                after: name(lang),
                block: false,
            });
            plan.lang = Some(lang);
        }
    }
    if let Some(f) = &p.folder {
        let target = resolve_folder(s, Some(f))?;
        if target != Target::Existing(folder.id) {
            check_folder_room(s, &target)?;
            let after = match &target {
                Target::Existing(id) => path_of(s, *id),
                Target::Make { parent, names } => {
                    let head = parent.map(|p| path_of(s, p));
                    let all: Vec<&str> = head
                        .iter()
                        .map(String::as_str)
                        .chain(names.iter().map(String::as_str))
                        .collect();
                    all.join(" › ")
                }
            };
            lines.push(ChangeLine {
                what: "Folder",
                before: path_of(s, folder.id),
                after,
                block: false,
            });
            plan.target = Some(target);
        }
    }
    plan.draft.lines = lines;
    Ok(plan)
}

fn commit_update(
    s: &mut Store,
    who: &Who,
    plan: UpdatePlan,
    now: u64,
) -> Result<(Reply, AiChange), ErrorBody> {
    let id = plan.id;
    let Some((fi, pos)) = s
        .folders
        .iter()
        .enumerate()
        .find_map(|(fi, f)| f.snippets.iter().position(|x| x.id == id).map(|p| (fi, p)))
    else {
        return Err(not_found("snippet"));
    };
    let before = s.folders[fi].snippets[pos].clone();
    let folder_id = s.folders[fi].id;
    {
        let sn = &mut s.folders[fi].snippets[pos];
        if let Some(t) = plan.title {
            sn.title = t;
        }
        if let Some(c) = plan.content {
            sn.content = c;
        }
        if let Some(d) = plan.description {
            sn.description = d;
        }
        if let Some(l) = plan.lang {
            sn.lang = l;
        }
    }
    let mut made = Vec::new();
    let mut now_in = folder_id;
    if let Some(target) = plan.target {
        let (to, new) = make_folders(s, &target, &Origin::ai(&who.name, &who.id, now));
        made = new;
        if to != folder_id
            && let Some(from) = s.folders.iter().position(|f| f.id == folder_id)
            && let Some(p) = s.folders[from].snippets.iter().position(|x| x.id == id)
        {
            let moved = s.folders[from].snippets.remove(p);
            if let Some(f) = s.folders.iter_mut().find(|f| f.id == to) {
                f.snippets.push(moved);
                now_in = to;
            }
        }
    }
    s.touch();
    let reply = Reply::Saved(Saved {
        id,
        folder_id: now_in,
        folder_path: folder_ref(s, now_in).0,
        folder: folder_ref(s, now_in).1,
        created_folders: u32::try_from(made.len()).unwrap_or(u32::MAX),
    });
    Ok((
        reply,
        AiChange::Updated {
            before: Box::new(before),
            folder_id,
            index: pos,
            folders: made,
        },
    ))
}

// ---------------------------------------------------------------------------- the two steps

/// Step one, on the connection's thread: check the request against the data as it is now, so a
/// request that is wrong fails before anyone is asked, and say whether the person must be asked
/// (a `Draft` to put to them) or not (None).
pub(crate) fn prepare(
    store: &Mutex<Store>,
    caller: &Caller<'_>,
    command: &Command,
) -> Result<Option<Draft>, ErrorBody> {
    let who = who_of(store, caller)
        .ok_or_else(|| ErrorBody::new(ErrorCode::NotPaired, super::Refusal::NotPaired.message()))?;
    let s = store.lock_or_recover();
    check_not_held(&s)?;
    let now = now_secs();
    match command {
        Command::SnippetCreate(p) => plan_create(&s, &who, p, now).map(|_| None),
        Command::SnippetFromHistory(p) => plan_history(&s, &who, p, now).map(|_| None),
        Command::SnippetUpdate(p) => {
            let plan = plan_update(&s, &who, p)?;
            Ok((!plan.own && !plan.is_empty()).then_some(plan.draft))
        }
        _ => Err(ErrorBody::new(ErrorCode::Unsupported, "not a write")),
    }
}

/// Step two, where the data is changed (the window's thread, so that it can offer Undo; a
/// `--headless` run's connection): check again under the lock, then write through the store.
/// `asked`: the person allowed this request in the question. A change that needs their yes and
/// did not get it (the snippet was edited between the two steps) is refused, never written.
pub(crate) fn apply(
    store: &Mutex<Store>,
    who: &Who,
    command: &Command,
    asked: bool,
) -> Result<(Reply, Option<AiChange>), ErrorBody> {
    let mut s = store.lock_or_recover();
    check_not_held(&s)?;
    let now = now_secs();
    match command {
        Command::SnippetCreate(p) => {
            let plan = plan_create(&s, who, p, now)?;
            let (reply, change) = commit_create(&mut s, who, plan, now);
            Ok((reply, Some(change)))
        }
        Command::SnippetFromHistory(p) => {
            let plan = plan_history(&s, who, p, now)?;
            let (reply, change) = commit_create(&mut s, who, plan, now);
            Ok((reply, Some(change)))
        }
        Command::SnippetUpdate(p) => {
            let plan = plan_update(&s, who, p)?;
            if plan.is_empty() {
                // Nothing differs: it is as asked already.
                let folder_id = s.snippet(plan.id).map_or(0, |(f, _)| f.id);
                let reply = Reply::Saved(Saved {
                    id: plan.id,
                    folder_id,
                    folder_path: folder_ref(&s, folder_id).0,
                    folder: folder_ref(&s, folder_id).1,
                    created_folders: 0,
                });
                return Ok((reply, None));
            }
            if !plan.own && !asked {
                return Err(refuse(
                    "The snippet changed while ClipCraft was checking the request, so it was not changed. Ask again.",
                ));
            }
            let (reply, change) = commit_update(&mut s, who, plan, now)?;
            Ok((reply, Some(change)))
        }
        _ => Err(ErrorBody::new(ErrorCode::Unsupported, "not a write")),
    }
}

/// A whole write for a run with no window (`--headless`, and the tests): prepare, ask when the
/// rules say so, apply. The change is not undoable there.
pub(crate) fn run_without_window(
    store: &Mutex<Store>,
    caller: &Caller<'_>,
    command: &Command,
) -> Result<Reply, ErrorBody> {
    let who = who_of(store, caller)
        .ok_or_else(|| ErrorBody::new(ErrorCode::NotPaired, super::Refusal::NotPaired.message()))?;
    let asked = match prepare(store, caller, command)? {
        Some(draft) => {
            ask_person(store, draft, || {})?;
            true
        }
        None => false,
    };
    apply(store, &who, command, asked).map(|(reply, _)| reply)
}

/// Answer every waiting question (`test_confirm`, headless runs only): how many there were.
pub(crate) fn test_confirm(store: &Mutex<Store>, allow: bool) -> Reply {
    let count = store.lock_or_recover().ai_confirm.answer_all(allow);
    Reply::Approved {
        count: count as u64,
    }
}
