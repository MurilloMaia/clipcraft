//! The app's half of MCP (#315, docs/dev/mcp.md): who may ask, and what the answers are.
//!
//! `clipcraft-cli mcp` holds no policy. Every request it sends passes [`AppAuthorizer`], which
//! is the one `Authorizer` of the control channel (`control::authorizer`):
//!
//! * A request with no credentials is the local user's: the control commands of `clipcraft-cli`
//!   run as before (#233). The commands that belong to a paired AI tool are refused to it.
//! * Pairing (`ai_pair`, `ai_pair_status`) needs no credentials, since it is how a client gets
//!   them, and only works while "Allow AI tools" is on. The request waits in Settings → AI tools
//!   for the person; the token is made when they approve, only its SHA-256 is kept
//!   (`Client::token_hash`), and the asker collects the token with the claim code it made up
//!   (`PairingQueue::status_for`).
//! * A request with credentials is checked in this order, and every refusal is written to the
//!   activity log: the switch is on, the client exists, its token hashes to the stored hash
//!   (compared in constant time; a wrong token and an unknown id answer the same), and
//!   `AiTools::decide` allows the command's scope. Removing the client in Settings is what
//!   revokes it.
//!
//! What is answered is only what the commands name: counts and states, snippets (text snippets
//! of folders that are switched on), snippets filled in, and, for a client with `history:read`,
//! the history through `history.rs` (#317), which has its own rule for what may be shared. What a
//! tool may write is `writes.rs` (#316): snippets it makes are marked, and changing one it did not
//! make asks the person. Nothing in this file reaches the secrets vault or the history: a test
//! reads its source to pin that, and another does the same for `history.rs`. Text from a snippet
//! is only ever put in `content`, `text`, `title`, `description` and `preview` fields, and what
//! reaches a preview is cleaned of control, direction and invisible characters.

mod deletes;
mod files;
pub(crate) mod window;
pub(crate) mod withheld;
mod writes;
pub(crate) use clipboard::{
    Plan as ClipboardPlan, ToolMarks, keep_all, keep_text, limits as clipboard_limits,
    note as clipboard_note, pin as pin_item, plan as clipboard_plan, prepare as prepare_clipboard,
};
pub(crate) use deletes::{apply as apply_snippet_delete, prepare as prepare_snippet_delete};
pub(crate) use files::{apply_delete, apply_import, deleted_reply, prepare_delete, prepare_import};
#[cfg(test)]
pub(crate) use history::shareable as history_shareable;
pub(crate) use writes::{
    AiChange, Allowed, AskKind, ChangeLine, ConfirmQueue, Draft, Fact, Who, apply as apply_write,
    ask_person, ask_window, check_not_held as check_held, prepare as prepare_write,
    refuse as refuse_write, run_without_window as run_write, test_confirm, who_of,
};

use crate::store::{Store, local_datetime, now_secs};
use crate::sync::LockExt;
use clipcraft_bridge::ai::{
    Answers, Credentials, GrantList, ListParams, PairState, PairStatus, Rendered, SnippetBody,
    SnippetItem, SnippetPage,
};
use clipcraft_bridge::auth::{Authorizer, Caller, Decision, LocalUser};
use clipcraft_bridge::protocol::{Command, ErrorBody, ErrorCode, Reply, Scope as WireScope};
use clipcraft_bridge::serve::Executor;
use clipcraft_model::ai_tools::{
    self, AiTools, ClaimStatus, Denied, PairingError, Scope, activity::Entry,
};
use std::sync::{Arc, Mutex};

/// The longest title, description and preview a list shows, in characters.
const TITLE_CHARS: usize = 100;
const DESCRIPTION_CHARS: usize = 200;
const PREVIEW_CHARS: usize = 160;
/// The longest clipboard text `{clipboard}` is filled from (the history's limit for one item).
const MAX_CLIPBOARD_CHARS: usize = 16_000;

// ---------------------------------------------------------------------------- tokens

/// SHA-256 of `text`, as lowercase hex: what a token or a claim code is kept as.
pub(crate) fn hash_text(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A new token: 256 random bits from the system, as 64 lowercase hex digits. None if the system
/// has no random source.
pub(crate) fn new_token() -> Option<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Are the two equal? The time it takes does not depend on where they first differ (the length
/// is not a secret: both are hex digests).
pub(crate) fn same_hash(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}

/// The grants of this client, once it is approved by the person (or by a headless test): the
/// token is made here, the hash goes with the client, the token waits for the asker to collect it.
/// None when the request is gone, AI tools are off, or there is no random source.
pub(crate) fn approve_request(
    queue: &mut ai_tools::PairingQueue,
    ai: &mut AiTools,
    id: u64,
    grants: &[(Scope, ai_tools::Grant)],
    now: jiff::Timestamp,
) -> Option<String> {
    let token = new_token()?;
    queue.approve_paired(ai, id, grants, now, &hash_text(&token), &token)
}

// ---------------------------------------------------------------------------- scopes

/// The model's name for a bridge scope. An exhaustive match: a new scope on either side fails
/// to build here until the other has it (and the test below pins that the names agree).
pub(crate) fn model_scope(s: WireScope) -> Scope {
    match s {
        WireScope::Control => Scope::Control,
        WireScope::SnippetsRead => Scope::SnippetsRead,
        WireScope::SnippetsWrite => Scope::SnippetsWrite,
        WireScope::HistoryRead => Scope::HistoryRead,
        WireScope::ClipboardWrite => Scope::ClipboardWrite,
        WireScope::HistoryWrite => Scope::HistoryWrite,
        WireScope::Files => Scope::Files,
    }
}

// ---------------------------------------------------------------------------- authorizing

/// Why a request of a paired client is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    Off,
    /// No such client, or its token is not the one ClipCraft made: one answer for both.
    NotPaired,
    /// The grant for the scope is Never or ran out.
    Scope(Scope, Denied),
    /// A command that no AI tool does (`show`, `clear`, `copy`, `shutdown`).
    NotForAi,
}

impl Refusal {
    fn message(self) -> String {
        match self {
            Refusal::Off => "AI tools are turned off in ClipCraft. Turn them on in Settings → AI tools.".into(),
            Refusal::NotPaired => "This tool is not paired with ClipCraft, or it was removed. Ask it to connect again, then approve it in ClipCraft's Settings → AI tools.".into(),
            Refusal::Scope(scope, Denied::Expired) => format!("This tool's access to \"{}\" has ended. You can allow it again in ClipCraft's Settings → AI tools.", scope.id()),
            Refusal::Scope(scope, _) => format!("ClipCraft does not let this tool use \"{}\". You can change that in Settings → AI tools.", scope.id()),
            Refusal::NotForAi => "ClipCraft does not offer this to AI tools.".into(),
        }
    }
}

/// May the client named by `creds` run `command` at `now`? The client it is, if so.
fn judge<'a>(
    ai: &'a AiTools,
    creds: &Credentials,
    command: &Command,
    now: jiff::Timestamp,
) -> Result<&'a ai_tools::Client, Refusal> {
    if !ai.enabled {
        return Err(Refusal::Off);
    }
    // The hash is worked out before the lookup is looked at, so a wrong id and a wrong token
    // take the same time.
    let presented = hash_text(&creds.token);
    let client = ai
        .client(&creds.client_id)
        .filter(|c| !c.token_hash.is_empty() && same_hash(&presented, &c.token_hash));
    let client = client.ok_or(Refusal::NotPaired)?;
    match command {
        // Which tools to offer: any paired client may ask what it holds.
        Command::AiGrants | Command::AiFileMode(_) => Ok(client),
        Command::Show | Command::Clear { .. } | Command::Copy { .. } | Command::Shutdown => {
            Err(Refusal::NotForAi)
        }
        _ => {
            let Some(wire) = command.scope() else {
                return Err(Refusal::NotForAi);
            };
            let scope = model_scope(wire);
            match ai.decide(&client.id, scope, now) {
                ai_tools::Decision::Allowed => {}
                ai_tools::Decision::Denied(d) => return Err(Refusal::Scope(scope, d)),
            }
            // A command that needs a second grant (a snippet made from the history).
            if let Some(also) = command.also_needs() {
                let also = model_scope(also);
                if let ai_tools::Decision::Denied(d) = ai.decide(&client.id, also, now) {
                    return Err(Refusal::Scope(also, d));
                }
            }
            Ok(client)
        }
    }
}

/// The name an activity row says for a command that is a tool of the MCP server; None for the
/// ones that are not tools (pairing, and the control commands of a script).
fn tool_name(command: &Command) -> Option<&'static str> {
    Some(match command {
        Command::Status => "status",
        Command::Pause | Command::Resume | Command::SkipNext => "capture_control",
        Command::SnippetsList(_) => "snippets_list",
        Command::SnippetGet { .. } => "snippet_get",
        Command::SnippetRender { .. } => "snippet_render",
        Command::HistorySearch(_) => "history_search",
        Command::HistoryGet { .. } => "history_get",
        Command::HistoryRecent => "history_recent",
        Command::SnippetCreate(_) => "snippet_create",
        Command::SnippetsCreate(_) => "snippets_create",
        Command::SnippetUpdate(_) => "snippet_update",
        Command::SnippetFromHistory(_) => "snippet_from_history",
        Command::SnippetDelete(_) => "snippet_delete",
        Command::SnippetsExport(_) | Command::SnippetsExportAsk(_) => "snippets_export",
        Command::SnippetsImport(_) | Command::SnippetsImportAsk(_) => "snippets_import",
        Command::CleanupPlan(_) => "cleanup_plan",
        Command::HistoryDelete(_) => "history_delete",
        Command::ClipboardCopy(_) => "clipboard_copy",
        Command::QueueLoad(_) => "queue_load",
        Command::HistoryPin(_) => "history_pin",
        Command::SecretOpen(_) => "secret_open",
        Command::AiGrants => "tools_list",
        _ => return None,
    })
}

/// The search text of a command, for the log.
fn search_of(command: &Command) -> Option<&str> {
    match command {
        Command::SnippetsList(p) => p.query.as_deref(),
        Command::HistorySearch(p) => p.query.as_deref(),
        _ => None,
    }
}

/// The id a command is about, for the log.
fn id_of(command: &Command) -> Option<u64> {
    match command {
        Command::SnippetGet { id }
        | Command::SnippetRender { id, .. }
        | Command::HistoryGet { id, .. } => Some(*id),
        Command::SnippetUpdate(p) => Some(p.id),
        Command::SnippetFromHistory(p) => Some(p.clip_id),
        Command::HistoryPin(p) => Some(p.id),
        Command::ClipboardCopy(p) => p.clip_id,
        // Never the id of a secret: the log says a secret was asked for, not which.
        _ => None,
    }
}

/// The client id of a log row: what the caller sent, cut short (an unknown id is what it said).
fn logged_id(creds: &Credentials) -> String {
    creds.client_id.chars().take(64).collect()
}

/// The authorizer of the control channel. See the module's text.
pub(crate) struct AppAuthorizer {
    store: Arc<Mutex<Store>>,
    local: LocalUser,
}

impl AppAuthorizer {
    pub(crate) fn new(store: Arc<Mutex<Store>>, headless: bool) -> Self {
        Self {
            store,
            local: LocalUser { headless },
        }
    }

    fn pairing(&self) -> Decision {
        if self.store.lock_or_recover().settings.ai_tools.enabled {
            Decision::Allow
        } else {
            Decision::Deny(Refusal::Off.message())
        }
    }

    fn client_call(&self, caller: &Caller<'_>, creds: &Credentials, command: &Command) -> Decision {
        let now = now_secs();
        let at = jiff::Timestamp::from_second(i64::try_from(now).unwrap_or(0)).unwrap_or_default();
        let mut s = self.store.lock_or_recover();
        let Err(refusal) = judge(&s.settings.ai_tools, creds, command, at) else {
            return Decision::Allow;
        };
        // Every call is written down, a refused one too: with the name the person gave the
        // client when it is one, else the one the caller declared (never trusted for more).
        let tool = tool_name(command).unwrap_or("request");
        let name = s
            .settings
            .ai_tools
            .client(&creds.client_id)
            .map_or_else(|| caller.client.name.clone(), |c| c.name.clone());
        let mut entry = Entry::new(
            now,
            tool,
            &logged_id(creds),
            &name,
            0,
            &[],
            search_of(command),
        );
        entry.refused = true;
        s.record_ai_call(entry);
        match refusal {
            Refusal::NotPaired => Decision::Unpaired(refusal.message()),
            _ => Decision::Deny(refusal.message()),
        }
    }
}

impl Authorizer for AppAuthorizer {
    fn authorize(&self, caller: &Caller<'_>, command: &Command) -> Decision {
        match command {
            Command::AiPair { .. } | Command::AiPairStatus { .. } => return self.pairing(),
            Command::TestApprove { .. } | Command::TestConfirm { .. } => {
                return if self.local.headless {
                    Decision::Allow
                } else {
                    Decision::Deny("this is only for test runs (--headless)".to_string())
                };
            }
            _ => {}
        }
        match caller.credentials {
            Some(creds) => self.client_call(caller, creds, command),
            None => self.local.authorize(caller, command),
        }
    }
}

// ---------------------------------------------------------------------------- logging

/// Wraps an executor and writes one activity row for every call of a paired client that was
/// allowed: the tool, the client, how many items and which, and the search text; never content.
/// (A call that was refused is written by the authorizer.)
pub(crate) struct Logged<E> {
    pub(crate) inner: E,
    pub(crate) store: Arc<Mutex<Store>>,
}

impl<E: Executor> Executor for Logged<E> {
    fn execute(&self, caller: &Caller<'_>, command: Command) -> Result<Reply, ErrorBody> {
        let tool = tool_name(&command);
        let search = search_of(&command).map(str::to_string);
        let id = id_of(&command);
        // `tools/list` asks what the client holds; it is not a tool call, so it is not a row
        // (a refusal is, written by the authorizer).
        let listing = matches!(command, Command::AiGrants);
        let result = self.inner.execute(caller, command);
        if let (Some(creds), Some(tool), false) = (caller.credentials, tool, listing) {
            let (count, ids): (u32, Vec<u64>) = match &result {
                Ok(Reply::Snippets(page)) => (
                    u32::try_from(page.items.len()).unwrap_or(u32::MAX),
                    page.items.iter().map(|i| i.id).collect(),
                ),
                Ok(Reply::HistoryPage(page)) => (
                    u32::try_from(page.items.len()).unwrap_or(u32::MAX),
                    page.items.iter().map(|i| i.id).collect(),
                ),
                Ok(Reply::Snippet(_) | Reply::Rendered(_) | Reply::HistoryItem(_)) => {
                    (1, id.into_iter().collect())
                }
                // A write: the snippet it made or changed (never its text).
                Ok(Reply::Saved(saved)) => (1, vec![saved.id]),
                // A batch of new snippets (#380): one row, how many and which (never a text, a
                // title or a folder's name).
                Ok(Reply::SnippetsSaved(saved)) => (
                    u32::try_from(saved.items.len()).unwrap_or(u32::MAX),
                    saved.items.iter().map(|i| i.id).collect(),
                ),
                // The file and tidy-up tools (#319): counts only, never an id of what a request
                // named (a deletion may name ones that were withheld), a path or a text.
                Ok(Reply::Exported(e)) => (e.snippets, Vec::new()),
                // The file window (#358): how many were saved; never where.
                Ok(Reply::FileWindow(a)) => (a.snippets, Vec::new()),
                Ok(Reply::ImportPlan(r)) => (if r.applied { r.add } else { 0 }, Vec::new()),
                Ok(Reply::Cleanup(r)) => (
                    u32::try_from(r.groups.len()).unwrap_or(u32::MAX),
                    Vec::new(),
                ),
                Ok(Reply::Deleted(d)) => (d.deleted, Vec::new()),
                // A snippet deletion (#362): how many snippets, never which.
                Ok(Reply::SnippetsDeleted(d)) => (d.snippets, Vec::new()),
                // The clipboard tools: how many items, and the one a pin names (never text, and
                // never the name or id of a secret).
                Ok(Reply::Copied { .. }) => (1, id.into_iter().collect()),
                Ok(Reply::Queued { items }) => {
                    (u32::try_from(*items).unwrap_or(u32::MAX), Vec::new())
                }
                Ok(Reply::Pinned { id, .. }) => (1, vec![*id]),
                Ok(Reply::Done) if tool == "secret_open" => (1, Vec::new()),
                // A write that was refused: the id it named, so the log says which snippet.
                Err(e) if e.code == ErrorCode::Denied => (0, id.into_iter().collect()),
                _ => (0, Vec::new()),
            };
            // A write the person said no to, or a rule refused, is a refusal in the log too.
            let refused = matches!(&result, Err(e) if e.code == ErrorCode::Denied);
            let mut s = self.store.lock_or_recover();
            let name = s
                .settings
                .ai_tools
                .client(&creds.client_id)
                .map_or_else(|| caller.client.name.clone(), |c| c.name.clone());
            let mut entry = Entry::new(
                now_secs(),
                tool,
                &logged_id(creds),
                &name,
                count,
                &ids,
                search.as_deref(),
            );
            entry.refused = refused;
            s.record_ai_call(entry);
        }
        result
    }
}

// ---------------------------------------------------------------------------- the commands

/// What `{clipboard}` may be filled from in a render.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Clip<'a> {
    /// The client has no `history:read`: the placeholder stays as written.
    Off,
    /// It has: the clipboard's text now, if there is some the app could read.
    On(Option<&'a str>),
}

/// Does this client hold `history:read` now (so a render may look at the clipboard)?
pub(crate) fn may_read_clipboard(store: &Mutex<Store>, caller: &Caller<'_>) -> bool {
    let Some(creds) = caller.credentials else {
        return false;
    };
    let at =
        jiff::Timestamp::from_second(i64::try_from(now_secs()).unwrap_or(0)).unwrap_or_default();
    store
        .lock_or_recover()
        .settings
        .ai_tools
        .decide(&creds.client_id, Scope::HistoryRead, at)
        .is_allowed()
}

/// The paired tool that is asking, or the refusal for a caller that is gone.
fn paired(store: &Mutex<Store>, caller: &Caller<'_>) -> Result<Who, ErrorBody> {
    who_of(store, caller)
        .ok_or_else(|| ErrorBody::new(ErrorCode::NotPaired, Refusal::NotPaired.message()))
}

fn not_found(what: &str) -> ErrorBody {
    ErrorBody::new(ErrorCode::NotFound, format!("there is no such {what}"))
}

/// A client asks to be paired (`ai_pair`). The reply, and whether this is a request that was not
/// waiting yet (the app then brings its Settings page forward).
pub(crate) fn pair_request(
    store: &Mutex<Store>,
    caller: &Caller<'_>,
    scopes: &[WireScope],
    claim: &str,
) -> (Result<Reply, ErrorBody>, bool) {
    let wanted: Vec<Scope> = scopes.iter().map(|s| model_scope(*s)).collect();
    let mut s = store.lock_or_recover();
    let known: Vec<u64> = s.ai_pairing.pending().iter().map(|p| p.id).collect();
    match s.request_ai_pairing(&caller.client.name, &wanted, now_secs()) {
        Ok(id) => {
            s.ai_pairing.add_claim(id, &hash_text(claim));
            (
                Ok(Reply::PairRequested { request: id }),
                !known.contains(&id),
            )
        }
        Err(PairingError::Off) => (
            Err(ErrorBody::new(ErrorCode::Denied, Refusal::Off.message())),
            false,
        ),
        Err(PairingError::Full) => (
            Err(ErrorBody::new(
                ErrorCode::Busy,
                "Too many AI tools are waiting to be paired. Answer them in ClipCraft's Settings → AI tools.",
            )),
            false,
        ),
        Err(PairingError::NoName) => (
            Err(ErrorBody::new(
                ErrorCode::BadRequest,
                "the client needs a name",
            )),
            false,
        ),
    }
}

fn pair_status(store: &Mutex<Store>, request: u64, claim: &str) -> Reply {
    let now = now_secs();
    let mut s = store.lock_or_recover();
    s.ai_pairing.expire(now);
    let status = match s.ai_pairing.status_for(request, &hash_text(claim), now) {
        ClaimStatus::Pending => PairStatus::of(PairState::Pending),
        // The window commits the new client with the frame that approved it: until the settings
        // hold it, a token would be refused, so the answer is still "waiting".
        ClaimStatus::Approved { client_id, .. }
            if s.settings.ai_tools.client(&client_id).is_none() =>
        {
            PairStatus::of(PairState::Pending)
        }
        ClaimStatus::Approved {
            client_id,
            token: Some(token),
        } => PairStatus::approved(client_id, token),
        // Approved, but the token waited too long and is gone: it has to ask again.
        ClaimStatus::Approved { token: None, .. } | ClaimStatus::Expired => {
            PairStatus::of(PairState::Expired)
        }
        ClaimStatus::Denied => PairStatus::of(PairState::Denied),
        ClaimStatus::Unknown => PairStatus::of(PairState::Unknown),
    };
    Reply::Pairing(status)
}

fn grants(store: &Mutex<Store>, caller: &Caller<'_>) -> Result<Reply, ErrorBody> {
    let Some(creds) = caller.credentials else {
        return Err(ErrorBody::new(
            ErrorCode::NotPaired,
            Refusal::NotPaired.message(),
        ));
    };
    let at =
        jiff::Timestamp::from_second(i64::try_from(now_secs()).unwrap_or(0)).unwrap_or_default();
    let s = store.lock_or_recover();
    let ai = &s.settings.ai_tools;
    let Some(client) = ai.client(&creds.client_id) else {
        return Err(ErrorBody::new(
            ErrorCode::NotPaired,
            Refusal::NotPaired.message(),
        ));
    };
    let scopes = WireScope::ALL
        .into_iter()
        .filter(|w| ai.decide(&client.id, model_scope(*w), at).is_allowed())
        .map(|w| w.name().to_string())
        .collect();
    Ok(Reply::Grants(GrantList {
        client: client.name.clone(),
        scopes,
    }))
}

/// Keep how this tool's file tools find their files, for Settings → AI tools to show (#358). Held
/// in memory only: the tool says it again at its next call.
fn file_mode(
    store: &Mutex<Store>,
    caller: &Caller<'_>,
    note: clipcraft_bridge::files::FileModeNote,
) {
    if let Some(creds) = caller.credentials {
        store
            .lock_or_recover()
            .ai_file_modes
            .insert(creds.client_id.clone(), note);
    }
}

/// Approve every request waiting, with these scopes always (a `--headless` test only: the
/// authorizer refuses it anywhere else, and so does the app's executor).
fn test_approve(store: &Mutex<Store>, scopes: &[WireScope]) -> Result<Reply, ErrorBody> {
    let mut s = store.lock_or_recover();
    let grants: Vec<(Scope, ai_tools::Grant)> = scopes
        .iter()
        .map(|w| (model_scope(*w), ai_tools::Grant::Always))
        .collect();
    let at =
        jiff::Timestamp::from_second(i64::try_from(now_secs()).unwrap_or(0)).unwrap_or_default();
    let ids: Vec<u64> = s.ai_pairing.pending().iter().map(|p| p.id).collect();
    let Store {
        settings,
        ai_pairing,
        ..
    } = &mut *s;
    let count = ids
        .into_iter()
        .filter(|id| {
            approve_request(ai_pairing, &mut settings.ai_tools, *id, &grants, at).is_some()
        })
        .count();
    Ok(Reply::Approved {
        count: count as u64,
    })
}

/// The commands that are for a paired AI tool, run on the store (`{clipboard}` is not filled
/// here: that is `render`'s, with the UI thread's clipboard). None for the others. `headless`
/// lets `test_approve` through.
pub(crate) fn handle(
    store: &Mutex<Store>,
    caller: &Caller<'_>,
    command: &Command,
    headless: bool,
) -> Option<Result<Reply, ErrorBody>> {
    Some(match command {
        Command::AiPair { scopes, claim } => pair_request(store, caller, scopes, claim).0,
        Command::AiPairStatus { request, claim } => Ok(pair_status(store, *request, claim)),
        Command::AiGrants => grants(store, caller),
        Command::AiFileMode(note) => {
            file_mode(store, caller, *note);
            Ok(Reply::Done)
        }
        // In the app these go through the window (`control.rs`); a run with none cannot show one.
        Command::SnippetsExportAsk(_) | Command::SnippetsImportAsk(_) => Err(ErrorBody::new(
            ErrorCode::Unsupported,
            "ClipCraft is running without a window, so it cannot show a file window",
        )),
        Command::SnippetsList(p) => list(&store.lock_or_recover(), p),
        Command::SnippetGet { id } => get(&store.lock_or_recover(), *id),
        Command::SnippetRender { id, answers } => render(store, *id, answers, Clip::Off),
        Command::HistorySearch(p) => history::search(store, p),
        Command::HistoryGet { id, max_chars } => history::get(store, *id, *max_chars),
        Command::HistoryRecent => history::recent(store),
        Command::SnippetsExport(p) => files::export(store, p),
        Command::CleanupPlan(p) => files::cleanup(store, p),
        // A plan changes nothing and asks no one; adding (below) goes through the window.
        Command::SnippetsImport(p) if p.dry_run => paired(store, caller).and_then(|who| {
            files::prepare_import(store, &who, p).map(|(r, _)| Reply::ImportPlan(r))
        }),
        Command::TestApprove { scopes } if headless => test_approve(store, scopes),
        // A run with no window asks no one: a test answers (`test_confirm`) or the question
        // times out.
        Command::SnippetCreate(_)
        | Command::SnippetsCreate(_)
        | Command::SnippetUpdate(_)
        | Command::SnippetFromHistory(_)
            if headless =>
        {
            run_write(store, caller, command)
        }
        // A run with no window asks through the same queue, but cannot offer Undo: adding
        // snippets still can be done and taken back by hand; a deletion cannot, so it is not.
        Command::SnippetsImport(p) if headless => {
            paired(store, caller).and_then(|who| files::run_import_without_window(store, &who, p))
        }
        Command::SnippetsImport(_) => Err(ErrorBody::new(
            ErrorCode::Unsupported,
            "this is done in ClipCraft's window",
        )),
        Command::HistoryDelete(_) | Command::SnippetDelete(_) => Err(ErrorBody::new(
            ErrorCode::Unsupported,
            "a deletion needs ClipCraft's window, where Undo is offered",
        )),
        // No window and no clipboard in a headless run: the checks and the store's part only.
        Command::ClipboardCopy(_)
        | Command::QueueLoad(_)
        | Command::HistoryPin(_)
        | Command::SecretOpen(_)
            if headless =>
        {
            clipboard::run_without_window(store, caller, command)
        }
        Command::TestConfirm { allow } if headless => Ok(test_confirm(store, *allow)),
        Command::TestApprove { .. } | Command::TestConfirm { .. } => Err(ErrorBody::new(
            ErrorCode::Unsupported,
            "only a --headless run does this",
        )),
        // In the app these go through the window (the clipboard, the queue, the toast):
        // `control.rs`.
        Command::ClipboardCopy(_)
        | Command::QueueLoad(_)
        | Command::HistoryPin(_)
        | Command::SecretOpen(_) => Err(ErrorBody::new(
            ErrorCode::Unsupported,
            "this is done in ClipCraft's window",
        )),
        // In the app a write goes through the window (its Undo): `control.rs`.
        Command::SnippetCreate(_)
        | Command::SnippetsCreate(_)
        | Command::SnippetUpdate(_)
        | Command::SnippetFromHistory(_) => Err(ErrorBody::new(
            ErrorCode::Unsupported,
            "this is done in ClipCraft's window",
        )),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------- snippets

/// Is `c` a character that shows nothing, or changes how text around it reads, or is a control
/// code (an ANSI escape, a bidirectional override, a zero-width or tag character)? Line breaks
/// and tabs are not.
fn is_hidden(c: char) -> bool {
    // Code points, not characters: nothing here is ever drawn (the font test reads every
    // character a source file spells out).
    (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        || matches!(
            u32::from(c),
            0x00AD // soft hyphen
                | 0x061C // Arabic letter mark
                | 0x180E // Mongolian vowel separator
                | 0x200B..=0x200F // zero-width space and joiners, left-to-right and right-to-left marks
                | 0x202A..=0x202E // embeddings and overrides
                | 0x2060..=0x2064 // word joiner and invisible operators
                | 0x2066..=0x206F // isolates and deprecated format characters
                | 0xFEFF // zero-width no-break space
                | 0xFFF9..=0xFFFB // interlinear annotations
                | 0xE0000..=0xE007F // tag characters
        )
}

/// Where folder `id` is, as the tools take a folder (#363): the path `"Folder/Sub-folder"` and the
/// same as a list of names, which stays unambiguous for a name that has a "/" in it (the person
/// can make one in ClipCraft; a tool cannot, and names such a folder by its id). "No folder" is
/// an empty path and an empty list. The `›` of the screen is for the screen only.
fn folder_ref(s: &Store, id: u64) -> (String, Vec<String>) {
    let mut names = Vec::new();
    if let Some(f) = s.folders.iter().find(|f| f.id == id).filter(|f| !f.loose) {
        if let Some(p) = f.parent.and_then(|p| s.folders.iter().find(|x| x.id == p)) {
            names.push(clean(&p.name, TITLE_CHARS));
        }
        names.push(clean(&f.name, TITLE_CHARS));
    }
    (names.join("/"), names)
}

/// A folder name as a tool sees it and compares it: as replies show it (hidden characters out,
/// runs of spaces made one), case aside.
fn folder_key(name: &str) -> String {
    clean(name, TITLE_CHARS).to_lowercase()
}

/// The one folder among `candidates` called `name` (#363): the only one whose name matches with
/// case aside, else the only one of those that matches case and all. `Err` when two cannot be
/// told apart, so a path never picks one of them silently.
fn pick_folder<'a>(
    candidates: impl Iterator<Item = &'a clipcraft_model::Folder>,
    name: &str,
) -> Result<Option<&'a clipcraft_model::Folder>, ErrorBody> {
    let key = folder_key(name);
    let same: Vec<&clipcraft_model::Folder> =
        candidates.filter(|f| folder_key(&f.name) == key).collect();
    if same.len() <= 1 {
        return Ok(same.first().copied());
    }
    let exact = clean(name, TITLE_CHARS);
    let mut cased = same.iter().filter(|f| clean(&f.name, TITLE_CHARS) == exact);
    match (cased.next(), cased.next()) {
        (Some(f), None) => Ok(Some(*f)),
        _ => Err(ambiguous_folder()),
    }
}

fn ambiguous_folder() -> ErrorBody {
    ErrorBody::new(
        ErrorCode::BadRequest,
        "that path fits more than one folder (a name with a \"/\" in it, two names that differ \
         only in case, or a name that is also a folder id): give the folder's `folder_id`",
    )
}

/// Can `spec`, read as a path, not say which folder it means (#363)? It does when a folder's
/// own name holds a "/" or "›" and its path, split at those, is the same as `spec` split at them:
/// `"Ops/Prod"` is then both the folder "Ops/Prod" and "Prod" in "Ops", or a new "Ops". A
/// numeric `spec` that is one folder's id and another folder's name is the same.
fn path_is_ambiguous(s: &Store, spec: &str) -> bool {
    let levels = |names: &[String]| -> Vec<String> {
        names
            .iter()
            .flat_map(|n| n.split(['/', '›']))
            .map(folder_key)
            .collect()
    };
    let wanted = levels(&[spec.to_string()]);
    let slashed = s
        .folders
        .iter()
        .filter(|f| !f.loose && shared(s, f))
        .any(|f| {
            let (_, names) = folder_ref(s, f.id);
            names.iter().any(|n| n.contains(['/', '›'])) && levels(&names) == wanted
        });
    let by_id = spec.trim().parse::<u64>().ok().and_then(|id| {
        s.folders
            .iter()
            .find(|f| f.id == id && !f.loose && shared(s, f))
            .map(|f| f.id)
    });
    let id_and_name = by_id.is_some_and(|id| {
        s.folders.iter().any(|f| {
            f.parent.is_none()
                && !f.loose
                && shared(s, f)
                && f.id != id
                && folder_key(&f.name) == folder_key(spec)
        })
    });
    slashed || id_and_name
}

fn has_hidden(text: &str) -> bool {
    text.chars().any(is_hidden)
}

/// `text` for a title, a description or a preview: ANSI escape sequences, hidden characters and
/// control codes dropped, white space (line breaks too) as single spaces, cut to `max`
/// characters with an ellipsis.
fn clean(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // An escape sequence: `ESC [` up to its final byte, or the one character after it.
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            } else {
                chars.next();
            }
            continue;
        }
        if is_hidden(c) {
            continue;
        }
        if c.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            continue;
        }
        out.push(c);
    }
    let out = out.trim_end().to_string();
    if out.chars().count() > max {
        let cut: String = out.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", cut.trim_end())
    } else {
        out
    }
}

/// The ids of the folder `spec` names and of its sub-folders: `spec` is a folder's id, or its
/// name, "Folder" or "Folder/Sub-folder" (case does not matter; "›" works for "/"). `Ok(None)`:
/// no such folder; `Err`: a path that fits more than one (#363).
///
/// A folder kept away from AI tools (#360) is not there: it is not found by id or by name, it
/// takes no part in whether a path is ambiguous, and its sub-folders are not part of any answer.
fn folder_ids(s: &Store, spec: &str) -> Result<Option<Vec<u64>>, ErrorBody> {
    if path_is_ambiguous(s, spec) {
        return Err(ambiguous_folder());
    }
    let folders = &s.folders;
    let visible =
        |f: &clipcraft_model::Folder| !clipcraft_snippets::folder_tree::kept_from_ai(folders, f.id);
    let by_id = spec
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|id| folders.iter().any(|f| f.id == *id && visible(f)));
    let id = match by_id {
        Some(id) => Some(id),
        None => {
            let parts: Vec<&str> = spec.split(['/', '›']).collect();
            match parts.as_slice() {
                [one] => pick_folder(
                    folders
                        .iter()
                        .filter(|f| f.parent.is_none() && !f.loose && visible(f)),
                    one,
                )?
                .map(|f| f.id),
                [top, sub] => {
                    match pick_folder(
                        folders
                            .iter()
                            .filter(|f| f.parent.is_none() && !f.loose && visible(f)),
                        top,
                    )? {
                        Some(t) => pick_folder(
                            folders
                                .iter()
                                .filter(|f| f.parent == Some(t.id) && visible(f)),
                            sub,
                        )?
                        .map(|f| f.id),
                        None => None,
                    }
                }
                _ => None,
            }
        }
    };
    // A sub-folder kept away on its own is not part of its parent's answer.
    Ok(id.map(|id| {
        clipcraft_snippets::folder_tree::with_children(folders, id)
            .into_iter()
            .filter(|c| !clipcraft_snippets::folder_tree::kept_from_ai(folders, *c))
            .collect()
    }))
}

/// May an AI tool know of folder `f` at all? A folder the person keeps away from AI tools (#360),
/// or one inside such a folder, does not exist for it: not its snippets, not its name, and not
/// as a count. Every path of the MCP server that reads folders goes through this.
pub(crate) fn shared(s: &Store, f: &clipcraft_model::Folder) -> bool {
    !clipcraft_snippets::folder_tree::kept_from_ai(&s.folders, f.id)
}

/// A text snippet that exists for an AI tool: in a folder that is switched on and not kept away
/// from AI tools, not a picture, and not hidden by a rule (its title or description matches one,
/// #360). What a tool may see of its text is a separate question, `withheld::Gate::snippet`.
fn offered<'a>(
    s: &'a Store,
    gate: &withheld::Gate,
    id: u64,
) -> Option<(&'a clipcraft_model::Folder, &'a clipcraft_model::Snippet)> {
    s.snippet(id)
        .filter(|(f, sn)| f.enabled && shared(s, f) && sn.image.is_none())
        .filter(|(_, sn)| gate.snippet(sn) != withheld::Verdict::Hidden)
}

fn cursor_offset(cursor: Option<&str>) -> Result<usize, ErrorBody> {
    match cursor {
        None => Ok(0),
        Some(c) => c
            .strip_prefix('s')
            .and_then(|n| n.parse::<usize>().ok())
            .ok_or_else(|| {
                ErrorBody::new(
                    ErrorCode::BadRequest,
                    "`cursor` is not one this ClipCraft gave",
                )
            }),
    }
}

/// `snippets_list`.
pub(crate) fn list(s: &Store, p: &ListParams) -> Result<Reply, ErrorBody> {
    let in_folders = match p.folder.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
        None => None,
        Some(spec) => Some(folder_ids(s, spec)?.ok_or_else(|| not_found("folder"))?),
    };
    let query = p
        .query
        .as_deref()
        .filter(|q| !q.trim().is_empty())
        .map(|q| clipcraft_search::Query::new(q, clipcraft_model::SearchMode::Exact));
    // What a rule keeps back is never searched (no oracle, D7): a query that matches only a
    // withheld text finds nothing, and a snippet whose title or description a rule matches is
    // not there at all.
    let gate = withheld::Gate::new(s);
    let matching: Vec<(
        &clipcraft_model::Folder,
        &clipcraft_model::Snippet,
        withheld::Verdict,
    )> = s
        .folders
        .iter()
        .filter(|f| {
            f.enabled && shared(s, f) && in_folders.as_ref().is_none_or(|ids| ids.contains(&f.id))
        })
        .flat_map(|f| f.snippets.iter().map(move |sn| (f, sn)))
        .filter(|(_, sn)| sn.image.is_none())
        .map(|(f, sn)| (f, sn, gate.snippet(sn)))
        .filter(|(_, _, v)| *v != withheld::Verdict::Hidden)
        .filter(|(_, sn, v)| {
            query.as_ref().is_none_or(|q| {
                q.matches(&sn.title)
                    || q.matches(&sn.description)
                    || (*v == withheld::Verdict::Open && q.matches(&sn.content))
            })
        })
        .collect();
    let offset = cursor_offset(p.cursor.as_deref())?;
    let limit = p.limit as usize;
    let items: Vec<SnippetItem> = matching
        .iter()
        .skip(offset)
        .take(limit)
        .map(|(f, sn, v)| SnippetItem {
            id: sn.id,
            title: clean(&sn.title, TITLE_CHARS),
            folder_id: f.id,
            folder_path: folder_ref(s, f.id).0,
            folder: folder_ref(s, f.id).1,
            description: clean(&sn.description, DESCRIPTION_CHARS),
            lang: sn.lang.map(|l| l.tag().to_string()),
            uses: sn.uses,
            placeholders: match v {
                withheld::Verdict::Withheld(_) => Vec::new(),
                _ => crate::placeholders::asks(&sn.content),
            },
            preview: match v {
                withheld::Verdict::Withheld(names) => withheld::marker(names),
                _ => clean(&sn.content, PREVIEW_CHARS),
            },
        })
        .collect();
    let next = offset.saturating_add(limit);
    Ok(Reply::Snippets(SnippetPage {
        items,
        next_cursor: (next < matching.len()).then(|| format!("s{next}")),
        total: matching.len() as u64,
    }))
}

/// `snippet_get`.
pub(crate) fn get(s: &Store, id: u64) -> Result<Reply, ErrorBody> {
    let gate = withheld::Gate::new(s);
    let (folder, sn) = offered(s, &gate, id).ok_or_else(|| not_found("snippet"))?;
    // A text a rule keeps back is replaced by a marker, and names the rules (#360).
    let (content, asks, hidden, names) = match gate.snippet(sn) {
        withheld::Verdict::Withheld(names) => (withheld::marker(&names), Vec::new(), false, names),
        _ => (
            sn.content.clone(),
            crate::placeholders::asks(&sn.content),
            has_hidden(&sn.content),
            Vec::new(),
        ),
    };
    Ok(Reply::Snippet(SnippetBody {
        id: sn.id,
        title: clean(&sn.title, TITLE_CHARS),
        content,
        description: clean(&sn.description, DESCRIPTION_CHARS),
        folder_path: folder_ref(s, folder.id).0,
        folder: folder_ref(s, folder.id).1,
        lang: sn.lang.map(|l| l.tag().to_string()),
        asks,
        has_hidden_characters: hidden,
        withheld: names,
    }))
}

/// `snippet_render`: the snippet filled in with `answers`. `{clipboard}` is filled only when
/// `clip` says the client may read it and there is text that is fit to hand over (an item the
/// history shows, so not from an excluded app, not marked confidential or short-lived, not hidden
/// or temporary; not a saved secret, not one a detector knows, not long); otherwise it stays as
/// written and is
/// listed in `unfilled`, as is every `{ask:Label}` with no answer.
pub(crate) fn render(
    store: &Mutex<Store>,
    id: u64,
    answers: &Answers,
    clip: Clip<'_>,
) -> Result<Reply, ErrorBody> {
    let s = store.lock_or_recover();
    let gate = withheld::Gate::new(&s);
    let (_, sn) = offered(&s, &gate, id).ok_or_else(|| not_found("snippet"))?;
    // A snippet whose text a rule keeps back is not filled in: that would hand the text over.
    if let withheld::Verdict::Withheld(names) = gate.snippet(sn) {
        return Err(ErrorBody::new(
            ErrorCode::Denied,
            format!(
                "that snippet's text is not shared with AI tools ({})",
                names.join(", ")
            ),
        ));
    }
    // The clipboard is filled in only if the history would hand it over too: not a detector's
    // find, not a saved secret, nothing a pattern of Exclusions or a rule keeps back. A text an
    // AI tool gave ClipCraft itself in this run is the tool's own: it already knows it, so it is
    // filled in by what the text is alone (its length, the detector, the rules), never by what
    // the person has (their items, their secrets, their kept snippets), or the answer would tell
    // the tool about those (no oracle, D7; re-check of the 0.14.0 fixes).
    let clipboard = match clip {
        Clip::On(Some(text))
            if text.chars().count() <= MAX_CLIPBOARD_CHARS
                && crate::store::detect_sensitive(text).is_none()
                && !history::flagged(text)
                && !gate.rule_blocked(text)
                && (s.tool_texts.contains(text)
                    || (!gate.is_kept(text)
                        && s.find_secret(text).is_none()
                        && s.shows_text(text))) =>
        {
            Some(text)
        }
        _ => None,
    };
    let pairs: Vec<(String, String)> = answers
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    // `{selection}` is the person's own text from the app in front: an AI tool never reads it
    // (#375), so it is empty here.
    let env = crate::placeholders::Env {
        clipboard,
        selection: None,
        now: local_datetime(now_secs()),
        answers: &pairs,
    };
    let report = crate::placeholders::expand_reporting(&sn.content, &env);
    let mut unfilled = report.unanswered;
    if report.clipboard_left {
        unfilled.push("clipboard".to_string());
    }
    Ok(Reply::Rendered(Rendered {
        has_hidden_characters: has_hidden(&report.expanded.text),
        chars_after_cursor: report.expanded.back.map(|b| b as u64),
        text: report.expanded.text,
        unfilled,
    }))
}

pub(crate) mod clipboard;
pub(crate) mod history;

#[cfg(test)]
mod clipboard_tests;
#[cfg(test)]
mod delete_tests;
#[cfg(test)]
mod file_tests;
#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod write_tests;
