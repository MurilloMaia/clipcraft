//! What an AI tool may write (#316, docs/dev/mcp.md decision 8): `snippet_create`,
//! `snippets_create` (#380), `snippet_update` and `snippet_from_history`. `snippet_delete` (#362) is in `deletes.rs`; it
//! shares this module's question, queue and Undo.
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
    TITLE_CHARS, clean, folder_key, folder_ref, has_hidden, is_hidden, not_found, offered,
    path_is_ambiguous, pick_folder,
};
use crate::store::{Store, now_secs};
use crate::sync::LockExt;
use clipcraft_bridge::auth::Caller;
use clipcraft_bridge::protocol::{Command, ErrorBody, ErrorCode, Reply};
use clipcraft_bridge::write::{
    LANG_PLAIN, MAX_CONTENT_CHARS, Saved, SnippetCreate, SnippetFromHistory, SnippetUpdate,
    SnippetsCreate, SnippetsSaved,
};
use clipcraft_model::ai_tools::Grant;
use clipcraft_model::{Folder, Lang, Origin, Snippet};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// How long the person has to answer "may this tool change your snippet?"; after it the answer
/// is no. The 30 s start when the question is shown (it is the first, or part of the list on
/// screen), not when it is queued behind another tool's (#368); a question never shown within
/// [`QUEUE_WAIT`] is a no too. Together shorter than what the CLI waits for a reply
/// (`connect::ASKING_WAIT_SECS`, 100 s).
pub(crate) const CONFIRM_WAIT: Duration = Duration::from_secs(30);
/// How often the connection's thread looks at the clock of its question.
const POLL: Duration = Duration::from_millis(100);
/// How long a question may wait to be shown at all, behind other tools' questions.
pub(crate) const QUEUE_WAIT: Duration = Duration::from_secs(60);
/// How many questions wait at once; the next change is refused as busy. A tool that sends its
/// calls in parallel (each is a connection of its own, `control::MAX_CONNECTIONS`) can fill one
/// list for the person to answer together (#359); it was 5 when every question had a dialog.
pub(crate) const MAX_WAITING: usize = 30;
/// How many of those one tool may fill, so another tool (and the person's own commands, which
/// share `control::MAX_CONNECTIONS`) still gets through while one tool sends a long list.
pub(crate) const MAX_WAITING_PER_TOOL: usize = 24;
/// How long "allow this tool's changes for a while" lasts (#359), in seconds. The dialog's
/// checkbox says "10 minutes"; a test keeps the two together.
pub(crate) const TRUST_SECS: u64 = 600;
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
    pub(super) fn made(&self, sn: &Snippet) -> bool {
        sn.origin.as_ref().is_some_and(|o| {
            o.is_ai() && !self.id.is_empty() && o.client_id == self.id && o.at >= self.paired_at
        })
    }

    /// May it read snippets (`snippets:read`)? A tool without it only sees the snippets it made.
    pub(super) fn reads_snippets(&self, s: &Store) -> bool {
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
    /// A tool deletes snippets, or a folder with what is in it (#362): `facts` list them and
    /// `deletes` counts them. Asked every time, whoever made the snippet.
    DeleteSnippets,
    /// A tool saves several new snippets in one call (#380): `facts` give the counts and list
    /// them (`Titles and folders`). Asked every time, as an import is.
    CreateSnippets,
}

impl AskKind {
    /// May a question of this kind be answered together with others of the same tool, as one
    /// list (#359)? Snippet changes and imports, and, in a list of their own, snippet deletions
    /// (#362). A history deletion is always asked about by itself.
    pub(crate) fn joins_batch(self) -> bool {
        matches!(
            self,
            AskKind::Change | AskKind::Import | AskKind::DeleteSnippets | AskKind::CreateSnippets
        )
    }

    /// Which list a question joins: changes and imports are one, deletions another, so an
    /// "Allow all" of changes can never allow a deletion (#362).
    fn batch_class(self) -> u8 {
        u8::from(self == AskKind::DeleteSnippets)
    }

    /// May the person's "allow this tool's changes for a while" cover it (#359)? Snippet
    /// changes only: an import, a batch of new snippets (`snippets_create`, #380),
    /// `history_delete` and `snippet_delete` are always asked (docs/dev/mcp.md decision 8). An import is not covered because what it adds is a whole
    /// file the tool wrote, and whether the person is asked must not depend on what is in it
    /// (a file holding a saved secret's value would otherwise be the one that asks: an oracle).
    pub(crate) fn trustable(self) -> bool {
        matches!(self, AskKind::Change)
    }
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
    /// The id ClipCraft gave the tool (`c1`): what a list and the trust are kept by, never the
    /// name (two tools may share one).
    pub(crate) client_id: String,
    pub(crate) title: String,
    pub(crate) folder: String,
    pub(crate) lines: Vec<ChangeLine>,
    pub(crate) facts: Vec<Fact>,
    /// For a snippet deletion: how many snippets and folders go (the list's row says it).
    pub(crate) deletes: Option<(usize, usize)>,
    /// The person is asked every time (a snippet whose text a rule keeps from AI tools, #360):
    /// "allow this tool's changes for a while" never covers it (spec §8; adversarial review of
    /// 0.14.0), or a change that changes nothing would go through silently and confirm a guess.
    pub(crate) always_ask: bool,
}

/// A question that waits for the person.
pub(crate) struct Confirm {
    pub(crate) id: u64,
    pub(crate) draft: Draft,
    /// After this the answer is no, and the question goes. It runs from the moment the question
    /// is shown (`started`); before that it is only an estimate.
    pub(crate) until: Instant,
    /// The question has been shown, so `until` counts.
    started: bool,
    /// When it was queued: one never shown within [`ConfirmQueue::queue_wait`] is a no.
    queued: Instant,
    /// The window has been brought forward for it.
    announced: bool,
    answer: Sender<Verdict>,
}

/// What the person said to one question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    No,
    /// Yes. `batch`: the list it was answered in, so the changes of one "Allow all" are one
    /// Undo step on the window's side (#359).
    Yes {
        batch: Option<u64>,
    },
}

/// The questions waiting, oldest first. The tool's connection waits on the other end of each.
pub(crate) struct ConfirmQueue {
    pub(super) next: u64,
    waiting: Vec<Confirm>,
    /// How long a question waits for the person ([`CONFIRM_WAIT`]; the tests shorten it).
    pub(crate) wait: Duration,
    /// How long a question may wait to be shown at all ([`QUEUE_WAIT`]; the tests shorten it).
    pub(crate) queue_wait: Duration,
    /// A practice tour runs (`practice.rs` sets it on the real store): writes are refused as busy
    /// and nothing is asked.
    pub(crate) held: bool,
    next_batch: u64,
    /// The list being answered (the tool's id and the batch its allowed rows share), while the
    /// tool still has questions waiting.
    open_batch: Option<(String, u64)>,
    /// The tools whose changes are allowed for a while (#359), by the tool's id: a time-limited
    /// [`Grant`] like the ones in Settings → AI tools, but only in memory, so it ends when the
    /// app quits, and never in a `--headless` run (nothing there offers it or reads it). With it,
    /// the batch the trusted changes share, so they are one Undo step while the toast is open.
    /// It covers only questions put after it was given: what already waits stays on screen.
    trusted: Vec<(String, Grant, u64)>,
    /// How many times each tool (by id) was told in this run that the text it sent is a saved
    /// secret's value; at [`SECRET_GUESSES`] its snippet writes stop for the run.
    secret_refusals: HashMap<String, u32>,
    /// The tools whose snippet writes just stopped, by name, for the window to say (once).
    stopped: Vec<String>,
}

/// After this many "that text is a saved secret's value" answers to one tool, ClipCraft takes no
/// more snippet writes from it until it quits (adversarial review of 0.14.0): such an answer
/// confirms a guess at a secret, so a tool cannot keep guessing, and the person is told.
pub(crate) const SECRET_GUESSES: u32 = 3;

/// What a tool's snippet write gets once its writes stopped: the same for every request, so it
/// says nothing about what the request held.
pub(crate) const WRITES_STOPPED: &str =
    "ClipCraft is not taking snippet changes from this tool until it is restarted. Ask the person.";

/// What a tool is told when the text it sent is a saved secret's value.
const SECRET_VALUE: &str =
    "That text is the value of a secret saved in ClipCraft, which is never kept as a snippet.";

impl Default for ConfirmQueue {
    fn default() -> Self {
        Self {
            next: 0,
            waiting: Vec::new(),
            wait: CONFIRM_WAIT,
            queue_wait: QUEUE_WAIT,
            held: false,
            next_batch: 0,
            open_batch: None,
            trusted: Vec::new(),
            secret_refusals: HashMap::new(),
            stopped: Vec::new(),
        }
    }
}

impl ConfirmQueue {
    /// Has this tool's snippet writing stopped for the run (see [`SECRET_GUESSES`])?
    pub(crate) fn writes_stopped(&self, client_id: &str) -> bool {
        self.secret_refusals
            .get(client_id)
            .is_some_and(|n| *n >= SECRET_GUESSES)
    }

    /// The tool `who` was told that its text is a saved secret's value: count it, and stop its
    /// writes at [`SECRET_GUESSES`] (the window then tells the person, never the text).
    pub(crate) fn note_secret_refusal(&mut self, who: &Who) {
        let n = self.secret_refusals.entry(who.id.clone()).or_insert(0);
        *n = n.saturating_add(1);
        if *n == SECRET_GUESSES {
            self.stopped.push(who.name.clone());
        }
    }

    /// For the window: the tools whose snippet writes stopped since it last looked, by name.
    pub(crate) fn take_stopped(&mut self) -> Vec<String> {
        std::mem::take(&mut self.stopped)
    }
}

impl ConfirmQueue {
    /// Put a question in the queue: its id and where the answer comes. None when too many wait.
    pub(super) fn add(&mut self, draft: Draft) -> Option<(u64, Receiver<Verdict>)> {
        let of_tool = self
            .waiting
            .iter()
            .filter(|c| c.draft.client_id == draft.client_id)
            .count();
        if self.waiting.len() >= MAX_WAITING || of_tool >= MAX_WAITING_PER_TOOL {
            return None;
        }
        self.next += 1;
        let (answer, rx) = channel();
        self.waiting.push(Confirm {
            id: self.next,
            draft,
            until: Instant::now() + self.wait,
            started: false,
            queued: Instant::now(),
            announced: false,
            answer,
        });
        // Shown at once when nothing else is on screen.
        self.expire(Instant::now());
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

    /// The questions the dialog shows together, oldest first: the first one, and, when its kind
    /// joins a list, every other waiting question of the same tool (by id, never by name) that
    /// joins the same list. One tool per list, always, and deletions never share one with
    /// changes.
    pub(crate) fn group(&self) -> Vec<&Confirm> {
        let Some(first) = self.waiting.first() else {
            return Vec::new();
        };
        if !first.draft.kind.joins_batch() || first.draft.client_id.is_empty() {
            return vec![first];
        }
        let class = first.draft.kind.batch_class();
        self.waiting
            .iter()
            .filter(|c| {
                c.draft.kind.joins_batch()
                    && c.draft.kind.batch_class() == class
                    && c.draft.client_id == first.draft.client_id
            })
            .collect()
    }

    /// The person's answer to question `id`. False when it is gone already.
    pub(crate) fn answer(&mut self, id: u64, allow: bool) -> bool {
        let Some(at) = self.waiting.iter().position(|c| c.id == id) else {
            return false;
        };
        let c = self.waiting.remove(at);
        // The tool may have given up: nobody is listening, and that is not an error.
        let _ = c.answer.send(if allow {
            Verdict::Yes { batch: None }
        } else {
            Verdict::No
        });
        true
    }

    /// The person's answer to several questions of one list (#359): Allow all, Deny all, or a
    /// row. Only questions that wait, that join a list, and that belong to the same tool as the
    /// first of `ids` are answered, so no answer reaches another tool's question. Everything
    /// allowed from one list shares a batch, whichever row was answered first. How many were
    /// answered.
    pub(crate) fn answer_group(&mut self, ids: &[u64], allow: bool) -> usize {
        let first = ids
            .iter()
            .find_map(|id| self.waiting.iter().find(|c| c.id == *id))
            .filter(|c| c.draft.kind.joins_batch())
            .map(|c| (c.draft.client_id.clone(), c.draft.kind.batch_class()));
        let Some((tool, class)) = first else {
            return 0;
        };
        // A list left over from a tool that has nothing waiting any more is not this one.
        if self.open_batch.as_ref().is_some_and(|(t, _)| {
            *t == tool && !self.waiting.iter().any(|c| c.draft.client_id == tool)
        }) {
            self.open_batch = None;
        }
        let batch = match &self.open_batch {
            Some((t, b)) if *t == tool => *b,
            _ => {
                self.next_batch += 1;
                self.next_batch
            }
        };
        let mut n = 0;
        let mut at = 0;
        while at < self.waiting.len() {
            let c = &self.waiting[at];
            if ids.contains(&c.id)
                && c.draft.kind.joins_batch()
                && c.draft.kind.batch_class() == class
                && c.draft.client_id == tool
            {
                let c = self.waiting.remove(at);
                let _ = c.answer.send(if allow {
                    Verdict::Yes { batch: Some(batch) }
                } else {
                    Verdict::No
                });
                n += 1;
            } else {
                at += 1;
            }
        }
        // The list stays open for the rest of its rows (a denied row does not close it).
        let more = self.waiting.iter().any(|c| c.draft.client_id == tool);
        let was_open = matches!(&self.open_batch, Some((t, _)) if *t == tool);
        self.open_batch = (more && (allow || was_open)).then_some((tool, batch));
        n
    }

    /// Answer every question the same (a test run, or the window closing). How many were waiting.
    pub(crate) fn answer_all(&mut self, allow: bool) -> usize {
        let all = std::mem::take(&mut self.waiting);
        for c in &all {
            let _ = c.answer.send(if allow {
                Verdict::Yes { batch: None }
            } else {
                Verdict::No
            });
        }
        self.open_batch = None;
        all.len()
    }

    /// Allow the tool's changes without asking until [`TRUST_SECS`] from `now` (seconds since
    /// 1970); the person giving it again starts the time over (a tool cannot: only the dialog
    /// calls this). It covers the questions the tool puts from now on: the ones already waiting
    /// are still the person's to answer, so ticking the box while a list is on screen never lets
    /// the rows they did not allow through.
    pub(crate) fn trust(&mut self, client_id: &str, now: u64) {
        self.trusted.retain(|(id, _, _)| id != client_id);
        self.next_batch += 1;
        self.trusted.push((
            client_id.to_string(),
            Grant::Until(now.saturating_add(TRUST_SECS)),
            self.next_batch,
        ));
    }

    /// The batch the tool's trusted changes share (one Undo step), while the trust lasts.
    fn trust_batch(&self, client_id: &str, now: u64) -> Option<u64> {
        self.trust_left(client_id, now)?;
        self.trusted
            .iter()
            .find(|(id, _, _)| id == client_id)
            .map(|(_, _, b)| *b)
    }

    /// Seconds left of the trust given to a tool (None: none, or it ran out). A grant that is
    /// further away than [`TRUST_SECS`] can only come from a clock set back, so it counts as over.
    pub(crate) fn trust_left(&self, client_id: &str, now: u64) -> Option<u64> {
        let at = jiff::Timestamp::from_second(i64::try_from(now).ok()?).ok()?;
        self.trusted
            .iter()
            .find(|(id, _, _)| id == client_id)
            .and_then(|(_, g, _)| g.remaining_secs(at))
            .filter(|left| *left <= TRUST_SECS)
    }

    /// The tool's trust, and when it ends (seconds since 1970), for Settings.
    pub(crate) fn trust_until(&self, client_id: &str, now: u64) -> Option<u64> {
        self.trust_left(client_id, now).map(|left| now + left)
    }

    /// End the trust given to one tool (Revoke, unpairing). True if there was one.
    pub(crate) fn revoke(&mut self, client_id: &str) -> bool {
        let before = self.trusted.len();
        self.trusted.retain(|(id, _, _)| id != client_id);
        self.trusted.len() != before
    }

    /// End every trust (AI tools switched off).
    pub(crate) fn revoke_all(&mut self) {
        self.trusted.clear();
    }

    /// Drop the questions whose time is over: their tools have answered "no" for themselves.
    /// The clock of a question starts when it is shown: the first one and, for a list, the others
    /// of the same tool on screen with it (`group`), so one that waits behind another tool's
    /// questions cannot lapse before the person has seen it (#368).
    pub(crate) fn expire(&mut self, now: Instant) -> bool {
        self.start_shown(now);
        let before = self.waiting.len();
        // One never shown lapses too, after `queue_wait`: so a question is shown within it and
        // then has its whole `wait`, and the tool's wait has a bound (`connect::ASKING_WAIT_SECS`).
        let queue_wait = self.queue_wait;
        self.waiting.retain(|c| {
            if c.started {
                c.until > now
            } else {
                c.queued + queue_wait > now
            }
        });
        // What was behind the questions that lapsed is on screen now.
        self.start_shown(now);
        self.waiting.len() != before
    }

    fn start_shown(&mut self, now: Instant) {
        let shown: Vec<u64> = self.group().iter().map(|c| c.id).collect();
        for c in &mut self.waiting {
            if !c.started && shown.contains(&c.id) {
                c.started = true;
                c.until = now + self.wait;
            }
        }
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
/// Never trusts: a `--headless` run and the tests of the question itself ask through this.
pub(crate) fn ask_person(
    store: &Mutex<Store>,
    draft: Draft,
    wake: impl Fn(),
) -> Result<(), ErrorBody> {
    ask(store, draft, wake).map(|_| ())
}

/// How the person's yes came, for the window that makes the change (#359).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Allowed {
    /// The list the yes was given in, or the trust the change went through by: the changes of
    /// one are one Undo step.
    pub(crate) batch: Option<u64>,
    /// Nobody was asked: the tool is trusted for a while. The window makes such a change only
    /// while the trust still holds and it can offer Undo for it.
    pub(crate) trusted: bool,
}

/// [`ask_person`] for the app with a window (#359): a tool the person trusts for a while, and
/// whose question is a change or an import, is not asked (the change still logs a row and
/// offers Undo). Otherwise the same question. On yes: the list the answer came in, if any, so
/// the window can make one Undo step of it.
pub(crate) fn ask_window(
    store: &Mutex<Store>,
    draft: Draft,
    wake: impl Fn(),
) -> Result<Allowed, ErrorBody> {
    if draft.kind.trustable() && !draft.always_ask {
        let batch = {
            let s = store.lock_or_recover();
            let now = now_secs();
            if !s.ai_confirm.held && s.trusted_for(&draft.client_id, now).is_some() {
                s.ai_confirm.trust_batch(&draft.client_id, now)
            } else {
                None
            }
        };
        if batch.is_some() {
            return Ok(Allowed {
                batch,
                trusted: true,
            });
        }
    }
    ask(store, draft, wake).map(|batch| Allowed {
        batch,
        trusted: false,
    })
}

fn ask(store: &Mutex<Store>, draft: Draft, wake: impl Fn()) -> Result<Option<u64>, ErrorBody> {
    let result = match draft.kind {
        AskKind::Change => "the snippet was not changed",
        AskKind::Import => "nothing was added",
        AskKind::CreateSnippets => "nothing was saved",
        AskKind::Delete | AskKind::DeleteSnippets => "nothing was deleted",
    };
    let (id, rx, wait, queue_wait) = {
        let mut s = store.lock_or_recover();
        let (wait, queue_wait) = (s.ai_confirm.wait, s.ai_confirm.queue_wait);
        let (id, rx) = s.ai_confirm.add(draft).ok_or_else(|| {
            ErrorBody::new(
                ErrorCode::Busy,
                "ClipCraft is already asking the person about other changes. Try again after they answer.",
            )
        })?;
        (id, rx, wait, queue_wait)
    };
    wake();
    // The question's clock starts when it is shown (`ConfirmQueue::expire`), which the window
    // does every frame and this thread does too, so a `--headless` run ends as well. A question
    // that is never shown is dropped after `queue_wait`, one shown after its `wait`; either ends
    // this wait (the channel closes). `give_up` is only a backstop past both.
    let give_up = Instant::now() + queue_wait + wait + POLL * 10;
    loop {
        match rx.recv_timeout(POLL.min(wait)) {
            Ok(Verdict::Yes { batch }) => return Ok(batch),
            Ok(Verdict::No) => {
                return Err(refuse(&format!(
                    "The person said no in ClipCraft, so {result}."
                )));
            }
            Err(RecvTimeoutError::Timeout) => {
                // An expired question is dropped here, which ends the wait: the next receive
                // reports the closed channel (after any answer that was already sent).
                store.lock_or_recover().ai_confirm.expire(Instant::now());
                if Instant::now() > give_up {
                    break;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    store.lock_or_recover().ai_confirm.forget(id);
    Err(refuse(&format!(
        "The person did not answer in ClipCraft in time, so {result}. Nothing is waiting: ask again if it still matters."
    )))
}

impl Store {
    /// Seconds left of the trust the person gave this tool (#359), when it still counts: AI
    /// tools are on, the tool is still paired (unpairing ends it), and the time is not over.
    pub(crate) fn trusted_for(&self, client_id: &str, now: u64) -> Option<u64> {
        let tools = &self.settings.ai_tools;
        if !tools.enabled || client_id.is_empty() || tools.client(client_id).is_none() {
            return None;
        }
        self.ai_confirm.trust_left(client_id, now)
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
    /// Several snippets were made in one call (`snippets_create`, #380), and these folders for
    /// them. One Undo step takes all of them out.
    Added {
        snippets: Vec<u64>,
        folders: Vec<u64>,
    },
    /// Snippets were deleted by a tool (#362), and the folders that went with them (each with
    /// the place it had in the list of folders, outermost first). Undo puts the folders back,
    /// then the snippets, each where it was. `hidden`: the folders that stayed for a sub-folder
    /// kept away from AI tools and were kept away with it; Undo shares them again.
    Deleted {
        snippets: Vec<crate::undo::DeletedSnippet>,
        folders: Vec<(usize, Folder)>,
        hidden: Vec<u64>,
    },
    /// Several changes made together (#359: "Allow all"): Undo takes them all back, the last one
    /// first.
    Many(Vec<AiChange>),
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

    /// Were several snippets made in one call (`snippets_create`)?
    pub(crate) fn added(&self) -> Option<usize> {
        match self {
            AiChange::Added { snippets, .. } => Some(snippets.len()),
            _ => None,
        }
    }

    /// Were snippets added from a file?
    pub(crate) fn is_import(&self) -> bool {
        matches!(self, AiChange::Imported { .. })
    }

    /// Was something deleted (and nothing else)?
    pub(crate) fn is_delete(&self) -> bool {
        matches!(self, AiChange::Deleted { .. })
    }

    /// How many snippets deletions in it took away.
    pub(crate) fn deleted_snippets(&self) -> usize {
        match self {
            AiChange::Deleted { snippets, .. } => snippets.len(),
            AiChange::Many(all) => all.iter().map(AiChange::deleted_snippets).sum(),
            _ => 0,
        }
    }

    /// Did a deletion take away a snippet or a folder with a global shortcut? (The shortcuts are registered
    /// again after the deletion and after its Undo.)
    pub(crate) fn has_hotkey(&self) -> bool {
        match self {
            AiChange::Deleted {
                snippets, folders, ..
            } => {
                snippets.iter().any(crate::undo::DeletedSnippet::has_hotkey)
                    || folders.iter().any(|(_, f)| !f.hotkey.trim().is_empty())
            }
            AiChange::Many(all) => all.iter().any(AiChange::has_hotkey),
            _ => false,
        }
    }

    /// How many changes it holds (one for anything but [`AiChange::Many`]).
    pub(crate) fn count(&self) -> usize {
        match self {
            AiChange::Many(all) => all.iter().map(AiChange::count).sum(),
            _ => 1,
        }
    }

    /// This change and then `next`, as one that Undo takes back together.
    pub(crate) fn then(self, next: AiChange) -> AiChange {
        let mut all = match self {
            AiChange::Many(all) => all,
            one => vec![one],
        };
        match next {
            AiChange::Many(more) => all.extend(more),
            one => all.push(one),
        }
        AiChange::Many(all)
    }
}

impl Store {
    /// Take back what an AI tool did: a snippet it made goes (with the folders it made, if they
    /// are empty now), one it changed is as it was, in its folder at its place. False when the
    /// snippet is gone, or the person deleted it already.
    pub(crate) fn undo_ai_change(&mut self, change: AiChange) -> bool {
        let (done, folders) = match change {
            AiChange::Many(all) => {
                // The last change first, so each one finds the data as it left it.
                let mut any = false;
                for one in all.into_iter().rev() {
                    any |= self.undo_ai_change(one);
                }
                return any;
            }
            AiChange::Created { id, folders } => {
                let there = self.snippet(id).is_some();
                self.remove_snippet(id);
                (there, folders)
            }
            AiChange::Imported { snippets, folders } | AiChange::Added { snippets, folders } => {
                let mut any = false;
                for id in snippets {
                    if self.snippet(id).is_some() {
                        self.remove_snippet(id);
                        any = true;
                    }
                }
                (any, folders)
            }
            AiChange::Deleted {
                snippets,
                folders,
                hidden,
            } => {
                // The folders first, each at the place it had (the list is now the one they were
                // taken out of, so putting them back in order restores every place), then the
                // snippets into them. What the person made again meanwhile is left alone.
                let mut any = false;
                for (at, folder) in folders {
                    if self.folders.iter().all(|f| f.id != folder.id) {
                        self.folders.insert(at.min(self.folders.len()), folder);
                        any = true;
                    }
                }
                crate::folder_tree::repair(&mut self.folders);
                any |= self.restore_snippets(snippets) > 0;
                for f in &mut self.folders {
                    if hidden.contains(&f.id) && !f.share_with_ai {
                        f.share_with_ai = true;
                        f.kept_by_deletion = false;
                        any = true;
                    }
                }
                self.touch();
                (any, Vec::new())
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

    /// Take back what AI tools put in folder `id` (#360, the notice about a tool folder named
    /// like a kept one): the snippets a tool made there and the person never edited go, and then
    /// the folders a tool made there, if they hold nothing. Nothing of the person's is touched:
    /// a snippet they added or edited, or a folder they made, stays (and so does the folder
    /// around it). Returns whether the folder is gone, and the change for Undo (#368: as for a
    /// deletion by a tool, so it can be taken back), if anything went.
    pub(crate) fn take_back_tool_folder(&mut self, id: u64) -> (bool, Option<AiChange>) {
        if !self.folders.iter().any(|f| f.id == id && f.made_by_ai()) {
            return (false, None);
        }
        let tree = crate::folder_tree::with_children(&self.folders, id);
        let snippets: Vec<u64> = self
            .folders
            .iter()
            .filter(|f| tree.contains(&f.id))
            .flat_map(|f| f.snippets.iter())
            .filter(|sn| sn.origin.as_ref().is_some_and(|o| o.is_ai() && !o.edited))
            .map(|sn| sn.id)
            .collect();
        let candidates: Vec<u64> = tree
            .iter()
            .copied()
            .filter(|t| self.folders.iter().any(|f| f.id == *t && f.made_by_ai()))
            .collect();
        let taken = self.take_snippets(&snippets);
        // The folders a tool made that now hold nothing, the innermost first.
        let mut gone: Vec<u64> = Vec::new();
        for fid in candidates.iter().rev() {
            let empty = self
                .folders
                .iter()
                .find(|f| f.id == *fid)
                .is_some_and(|f| f.snippets.is_empty())
                && self
                    .folders
                    .iter()
                    .all(|c| c.parent != Some(*fid) || gone.contains(&c.id));
            if empty {
                gone.push(*fid);
            }
        }
        // Where each folder was, for Undo (saved without snippets, as `snippet_delete` does).
        let places: Vec<(usize, Folder)> = self
            .folders
            .iter()
            .enumerate()
            .filter(|(_, f)| gone.contains(&f.id))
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
        self.folders.retain(|f| !gone.contains(&f.id));
        let change = (!taken.is_empty() || !places.is_empty()).then(|| {
            self.touch();
            AiChange::Deleted {
                snippets: taken,
                folders: places,
                hidden: Vec::new(),
            }
        });
        (!self.folders.iter().any(|f| f.id == id), change)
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

pub(super) fn path_of(s: &Store, folder: u64) -> String {
    clean(
        &clipcraft_snippets::folder_tree::path_label(&s.folders, folder),
        TITLE_CHARS,
    )
}

// ---------------------------------------------------------------------------- checks

/// A language tag (or name, in any case) as a language. `plain`, and a tag ClipCraft does not
/// know, are plain text (None): a tool that names a language this build lacks still saves its
/// snippet, and the snippet reads as plain text, as an unknown stored language does.
fn parse_lang(tag: &str) -> Option<Lang> {
    let t = tag.trim();
    Lang::ALL
        .into_iter()
        .find(|l| l.tag().eq_ignore_ascii_case(t) || l.name().eq_ignore_ascii_case(t))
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
        return Err(refuse(SECRET_VALUE));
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
    /// The folder as the tool named it, for a batch: it is resolved again as each snippet is
    /// made, so a folder an earlier item made is the one a later item finds.
    spec: Option<String>,
}

fn plan_create(s: &Store, who: &Who, p: &SnippetCreate, now: u64) -> Result<CreatePlan, ErrorBody> {
    check_visible("title", &p.title)?;
    check_content(s, &p.content)?;
    if let Some(d) = &p.description {
        check_visible("description", d)?;
    }
    let lang = p.lang.as_deref().and_then(parse_lang);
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
        spec: p.folder.clone(),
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
        spec: None,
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

// ---------------------------------------------------------------------------- create, several

/// How `target` reads in the question: "Folder" or "Folder › Sub-folder".
fn target_label(s: &Store, target: &Target) -> String {
    match target {
        Target::Existing(id) => path_of(s, *id),
        Target::Make { parent, names } => {
            let mut parts: Vec<String> = parent
                .map(|p| path_of(s, p))
                .filter(|p| !p.is_empty())
                .into_iter()
                .collect();
            parts.extend(names.iter().map(|n| clean(n, TITLE_CHARS)));
            parts.join(" › ")
        }
    }
}

/// Every folder `target` would make, as a key: the same folder named by two items is one folder.
fn folders_made(target: &Target) -> Vec<(Option<u64>, Vec<String>)> {
    match target {
        Target::Existing(_) => Vec::new(),
        Target::Make { parent, names } => (1..=names.len())
            .map(|n| (*parent, names[..n].iter().map(|x| folder_key(x)).collect()))
            .collect(),
    }
}

/// The folders a whole batch makes, each once.
fn batch_folders(plans: &[CreatePlan]) -> Vec<(Option<u64>, Vec<String>)> {
    let mut made: Vec<(Option<u64>, Vec<String>)> = Vec::new();
    for plan in plans {
        for key in folders_made(&plan.target) {
            if !made.contains(&key) {
                made.push(key);
            }
        }
    }
    made
}

/// The items of `snippets_create`, all checked, or the refusal of every item that is wrong (by
/// its index, counting from 0) in one answer: a batch is saved whole or not at all. The checks
/// are the ones of `snippet_create`, item by item.
///
/// The limit of [`MAX_NEW`] snippets in [`NEW_WINDOW_SECS`] stops a tool that has made that many
/// already, but a batch itself may go past it: the person is asked about the whole batch, and
/// sees every title.
fn plan_batch(
    s: &Store,
    who: &Who,
    p: &SnippetsCreate,
    now: u64,
) -> Result<Vec<CreatePlan>, ErrorBody> {
    // The limits the wire checked, once more where the data is changed.
    p.check().map_err(|e| bad(e.to_string()))?;
    // A text that is a saved secret's value is the answer, before anything else is looked at and
    // whatever else is wrong with the batch: the first one stops the checking, and the reply is
    // that refusal alone, naming no item and saying nothing of the others. The call counts as
    // one guess (`prepare`), so a batch cannot test many values for one strike, nor hide a
    // secret among invalid items to get an answer without one.
    if p.items.iter().any(|i| s.find_secret(&i.content).is_some()) {
        return Err(refuse(SECRET_VALUE));
    }
    let mut plans = Vec::with_capacity(p.items.len());
    let mut refused: Vec<(usize, ErrorBody)> = Vec::new();
    for (i, item) in p.items.iter().enumerate() {
        let checked = check_visible("title", &item.title)
            .and_then(|()| check_content(s, &item.content))
            .and_then(|()| {
                item.description
                    .as_deref()
                    .map_or(Ok(()), |d| check_visible("description", d))
            })
            .and_then(|()| {
                // An unknown language is plain text, as for `snippet_create` (#381).
                let lang = item.lang.as_deref().and_then(parse_lang);
                resolve_folder(s, item.folder.as_deref()).map(|target| (lang, target))
            });
        match checked {
            Ok((lang, target)) => plans.push(CreatePlan {
                title: one_line(&item.title),
                content: item.content.clone(),
                description: item
                    .description
                    .clone()
                    .unwrap_or_default()
                    .trim_end()
                    .to_string(),
                lang,
                target,
                spec: item.folder.clone(),
            }),
            Err(e) => refused.push((i, e)),
        }
    }
    if let Some((_, first)) = refused.first() {
        let message = refused
            .iter()
            .map(|(i, e)| format!("items[{i}]: {}", e.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(ErrorBody::new(
            first.code,
            format!("{message}. Nothing was saved: fix the items named and send the batch again."),
        ));
    }
    // The folders the batch makes, each counted once, must fit.
    let made = batch_folders(&plans).len();
    let known = crate::folder_tree::shared_with_ai(&s.folders).count();
    if made > 0 && known + made > MAX_FOLDERS {
        return Err(bad(format!(
            "ClipCraft has {MAX_FOLDERS} folders already, and the batch would make {made} more; name folders that are there. Nothing was saved."
        )));
    }
    check_rate(s, who, now)?;
    Ok(plans)
}

/// What the person is asked: how many snippets and folders, and each snippet's folder and title.
fn batch_draft(s: &Store, who: &Who, plans: &[CreatePlan]) -> Draft {
    let list = plans
        .iter()
        .map(|plan| {
            let place = target_label(s, &plan.target);
            let title = clean(&plan.title, TITLE_CHARS);
            if place.is_empty() {
                title
            } else {
                format!("{place} › {title}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let count = |what: &'static str, n: usize| Fact {
        what,
        text: n.to_string(),
        block: false,
    };
    Draft {
        kind: AskKind::CreateSnippets,
        client: clean(&who.name, TITLE_CHARS),
        client_id: who.id.clone(),
        title: crate::i18n::tn(plans.len(), "{} snippet", "{} snippets"),
        facts: vec![
            count("Snippets to add", plans.len()),
            count("New folders", batch_folders(plans).len()),
            Fact {
                what: "Titles and folders",
                text: list,
                block: true,
            },
        ],
        always_ask: true,
        ..Draft::default()
    }
}

/// Make every snippet of a batch, in order, and answer with where each went. The plans were
/// checked under this lock; if anything still goes wrong half way, what was made is taken back
/// and the batch is refused, so it is never left half done.
fn commit_batch(
    s: &mut Store,
    who: &Who,
    plans: Vec<CreatePlan>,
    now: u64,
) -> Result<(Reply, AiChange), ErrorBody> {
    let mut items: Vec<Saved> = Vec::with_capacity(plans.len());
    let mut snippets: Vec<u64> = Vec::new();
    let mut folders: Vec<u64> = Vec::new();
    for mut plan in plans {
        // A folder an earlier item made is there now.
        let resolved = resolve_folder(s, plan.spec.as_deref()).and_then(|t| {
            check_folder_room(s, &t)?;
            Ok(t)
        });
        match resolved {
            Ok(target) => plan.target = target,
            Err(e) => {
                s.undo_ai_change(AiChange::Added { snippets, folders });
                return Err(e);
            }
        }
        let (reply, change) = commit_create(s, who, plan, now);
        if let (Reply::Saved(saved), AiChange::Created { id, folders: made }) = (reply, change) {
            snippets.push(id);
            folders.extend(made);
            items.push(saved);
        }
    }
    let created_folders = u32::try_from(folders.len()).unwrap_or(u32::MAX);
    Ok((
        Reply::SnippetsSaved(SnippetsSaved {
            items,
            created_folders,
        }),
        AiChange::Added { snippets, folders },
    ))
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
    /// The snippet's text is one a rule keeps from AI tools (#360): the person is asked about
    /// any request that names it, even one that changes nothing, so a tool cannot learn from the
    /// silence that its guess at the text was right.
    always_ask: bool,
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
    let gate = super::withheld::Gate::new(s);
    let (folder, sn) = offered(s, &gate, p.id)
        .filter(|(_, sn)| who.made(sn) || who.reads_snippets(s))
        .ok_or_else(|| not_found("snippet"))?;
    // A snippet whose text a rule keeps back is always asked about, even when nothing would
    // change: a change that changes nothing and asks no one would confirm a guess at the text.
    let withheld = matches!(gate.snippet(sn), super::withheld::Verdict::Withheld(_));
    let mut lines = Vec::new();
    let mut plan = UpdatePlan {
        id: sn.id,
        title: None,
        content: None,
        description: None,
        lang: None,
        target: None,
        own: who.made(sn) && sn.origin.as_ref().is_some_and(|o| !o.edited),
        always_ask: withheld,
        draft: Draft {
            client: clean(&who.name, TITLE_CHARS),
            client_id: who.id.clone(),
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
        let lang = parse_lang(l);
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
    let mut s = store.lock_or_recover();
    check_not_held(&s)?;
    let prepared = prepare_locked(&s, &who, command);
    // A text that is a saved secret's value is refused, which tells the tool its guess was
    // right: counted, and a tool that keeps guessing gets no more writes (`SECRET_GUESSES`).
    // (A batch is answered with that refusal alone, whichever items matched: one strike.)
    if matches!(&prepared, Err(e) if e.message.contains(SECRET_VALUE)) {
        s.ai_confirm.note_secret_refusal(&who);
    }
    prepared
}

fn prepare_locked(s: &Store, who: &Who, command: &Command) -> Result<Option<Draft>, ErrorBody> {
    if s.ai_confirm.writes_stopped(&who.id) {
        return Err(refuse(WRITES_STOPPED));
    }
    let now = now_secs();
    match command {
        Command::SnippetCreate(p) => plan_create(s, who, p, now).map(|_| None),
        Command::SnippetFromHistory(p) => plan_history(s, who, p, now).map(|_| None),
        // The one question for the whole batch: every snippet is new, but the person sees them
        // all and allows them together (#380).
        Command::SnippetsCreate(p) => {
            let plans = plan_batch(s, who, p, now)?;
            Ok(Some(batch_draft(s, who, &plans)))
        }
        Command::SnippetUpdate(p) => {
            let plan = plan_update(s, who, p)?;
            let asks = !plan.own && (!plan.is_empty() || plan.always_ask);
            let mut draft = plan.draft;
            draft.always_ask = plan.always_ask;
            if asks && draft.lines.is_empty() {
                // Nothing differs, and the person is asked all the same (the text is one a rule
                // keeps from AI tools): the question says what the tool sent.
                if let Some((_, sn)) = s.snippet(plan.id) {
                    draft.lines.push(ChangeLine {
                        what: "Text",
                        before: shown(&sn.content),
                        after: shown_whole(&sn.content),
                        block: true,
                    });
                }
            }
            Ok(asks.then_some(draft))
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
    if s.ai_confirm.writes_stopped(&who.id) {
        return Err(refuse(WRITES_STOPPED));
    }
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
        Command::SnippetsCreate(p) => {
            if !asked {
                return Err(refuse(
                    "Saving several snippets needs the person's yes in ClipCraft, and it was not asked.",
                ));
            }
            let plans = plan_batch(&s, who, p, now)?;
            let (reply, change) = commit_batch(&mut s, who, plans, now)?;
            Ok((reply, Some(change)))
        }
        Command::SnippetUpdate(p) => {
            let plan = plan_update(&s, who, p)?;
            if plan.is_empty() {
                if plan.always_ask && !plan.own && !asked {
                    // The person is asked about a snippet like this even when nothing differs.
                    return Err(refuse(
                        "The snippet changed while ClipCraft was checking the request, so it was not changed. Ask again.",
                    ));
                }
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

/// What `prepare_locked` says about `command`, for the tests that read the question.
#[cfg(test)]
pub(super) fn prepare_for_test(
    s: &Store,
    who: &Who,
    command: &Command,
) -> Result<Option<Draft>, ErrorBody> {
    prepare_locked(s, who, command)
}

/// Commit a batch whose items name `specs` as their folders, as if each had been checked: for the
/// test that a batch which fails half way leaves nothing behind.
#[cfg(test)]
pub(super) fn commit_batch_for_test(
    s: &mut Store,
    who: &Who,
    specs: &[&str],
) -> Result<(Reply, AiChange), ErrorBody> {
    let plans = specs
        .iter()
        .map(|spec| CreatePlan {
            title: "t".into(),
            content: "c".into(),
            description: String::new(),
            lang: None,
            target: Target::Existing(0),
            spec: Some((*spec).to_string()),
        })
        .collect();
    commit_batch(s, who, plans, now_secs())
}
