//! The messages: [`Request`] (a [`Command`] from a [`ClientInfo`]) and [`Response`] (a [`Reply`]
//! or an [`ErrorBody`]), and how they are written to and read from one line of JSON.
//!
//! Reading is strict about what a request must have (`v`, `id`, `client`, `method`) and about
//! the parameters of a method (an unknown parameter is an error, so a typo is never taken for
//! the default), and lenient about the rest (a field it does not know at the top level is
//! ignored, so a later version can add one).
//!
//! A request is never parsed into a generic JSON tree: the few small top-level fields are read
//! as they come, and `client`, `auth` and `params` stay as unparsed text until the method says
//! what `params` must be, which is then read straight into that type. A line of 8 MiB therefore
//! costs about its own size once, not a dozen times over.

use crate::ai::{
    Answers, Credentials, GrantList, ListParams, PairStatus, Rendered, SnippetBody, SnippetPage,
    check_answers, claim_is_valid,
};
use crate::clipboard::{ClipboardCopy, HistoryPin, QueueLoad, SecretOpen};
use crate::files::{
    CleanupParams, CleanupReport, DeleteParams, Deleted, ExportParams, Exported, FileModeNote,
    ImportAskParams, ImportParams, ImportReport, WindowAnswer,
};
use crate::history::{DEFAULT_GET_CHARS, HistoryBody, HistoryPage, HistorySearch, check_max_chars};
use crate::write::{
    Saved, SnippetCreate, SnippetDelete, SnippetFromHistory, SnippetUpdate, SnippetsCreate,
    SnippetsDeleted, SnippetsSaved,
};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Value, json};

/// The version of the wire format in the `v` field.
pub const PROTOCOL_VERSION: u32 = 1;

/// The longest text a `copy` may carry, in bytes (what the clipboard of a person is: one piece of
/// text, not a file). The longest frame ([`crate::frame::MAX_FRAME_BYTES`]) leaves room for the
/// JSON escaping of a text this long.
pub const MAX_TEXT_BYTES: usize = 1 << 20;

/// The longest client name and version, in characters.
pub const MAX_NAME_CHARS: usize = 64;

/// Who is calling, as the caller says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientInfo {
    /// A short name: `clipcraft-cli`, or the name an MCP client gave.
    pub name: String,
    /// Its version, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl ClientInfo {
    pub fn new(name: &str, version: Option<&str>) -> Self {
        Self {
            name: name.to_string(),
            version: version.map(str::to_string),
        }
    }

    /// A name of 1 to [`MAX_NAME_CHARS`] characters and a version of at most as many, with no
    /// control character in either: what may be written to a log or shown in a sheet.
    pub fn is_valid(&self) -> bool {
        let fine =
            |s: &str| s.chars().count() <= MAX_NAME_CHARS && !s.chars().any(char::is_control);
        !self.name.trim().is_empty() && fine(&self.name) && self.version.as_deref().is_none_or(fine)
    }
}

/// What a copy does with the text besides putting it on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// It is also kept as a temporary item: hidden, and gone after the temporary time (the
    /// copy of a secret from a script). The other ways to keep a copy come with the MCP
    /// `clipboard_copy` tool; until then an unknown value is a `bad_request`.
    Temporary,
}

/// What a caller asks ClipCraft to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Stop saving new copies.
    Pause,
    /// Save new copies again.
    Resume,
    /// Do not save the next copy.
    SkipNext,
    /// Saving or paused, and counts.
    Status,
    /// Open ClipCraft the way its open shortcut does.
    Show,
    /// Clear the history. Only `keep_pinned: true` is supported: a script does not clear pinned
    /// items.
    Clear { keep_pinned: bool },
    /// Put `text` on the clipboard, and keep it as `keep` says.
    Copy { text: String, keep: Keep },
    /// End a `--headless` run (test runs only; the app refuses it).
    Shutdown,
    /// An MCP client asks to be paired (#315). The name it goes by is the request's
    /// `client.name`; `scopes` is what it would like. `claim` is a code the asker makes up and
    /// keeps: only it can read the answer (the token) later, so a program that guesses a request
    /// number gets nothing.
    AiPair { scopes: Vec<Scope>, claim: String },
    /// Where pairing request `request` stands; the token comes with `approved`.
    AiPairStatus { request: u64, claim: String },
    /// The scopes the calling (paired) client holds now.
    AiGrants,
    /// List snippets.
    SnippetsList(ListParams),
    /// One snippet, whole.
    SnippetGet { id: u64 },
    /// One snippet, filled in with `answers` for its `{ask:Label}` fields.
    SnippetRender { id: u64, answers: Answers },
    /// Search the history (`history:read`, #317): previews of the items that may be shared.
    HistorySearch(HistorySearch),
    /// One history item's text, cut to `max_chars` characters (`history:read`, #317).
    HistoryGet { id: u64, max_chars: u32 },
    /// The last few items that may be shared (`history:read`, #317): the resource
    /// `clipcraft://history/recent`.
    HistoryRecent,
    /// Save a new snippet, marked as made by the calling AI tool (#316).
    SnippetCreate(SnippetCreate),
    /// Save several new snippets in one call, all or none (#380). The person is asked once for
    /// the whole batch; it is one Undo step.
    SnippetsCreate(SnippetsCreate),
    /// Change a snippet. One the calling tool did not make waits for the person's yes in the app.
    SnippetUpdate(SnippetUpdate),
    /// Save a history item's text as a snippet, marked as made by the calling AI tool. Needs
    /// `history:read` as well ([`Command::also_needs`]).
    SnippetFromHistory(SnippetFromHistory),
    /// Delete snippets, or a folder with what is in it (`snippets:write`, #362). The person is
    /// always asked, even for a snippet the tool made, and Undo brings everything back.
    SnippetDelete(SnippetDelete),
    /// Make ClipCraft's own snippets export and hand back its text (`files` and `snippets:read`,
    /// #319). The MCP process writes the file, inside its write root.
    SnippetsExport(ExportParams),
    /// Add the snippets of a file's text (`files` and `snippets:write`, #319). The MCP process
    /// read the file, inside its read root. A plan first (`dry_run`); adding asks the person.
    SnippetsImport(ImportParams),
    /// `snippets_export` with no path (#358): ClipCraft shows the system's Save window and the
    /// person chooses where the file goes. Needs `files` and `snippets:read`. The answer is only
    /// saved or cancelled, never the path.
    SnippetsExportAsk(ExportParams),
    /// `snippets_import` with no path (#358): ClipCraft shows the system's Open window, the
    /// person chooses the file and the app reads it. Needs `files` and `snippets:write`.
    SnippetsImportAsk(ImportAskParams),
    /// How this tool's file tools find their files, for Settings → AI tools to show (#358). Any
    /// paired tool may say it; it grants nothing.
    AiFileMode(FileModeNote),
    /// Look for snippets and folders worth tidying and say so; changes nothing (#319).
    CleanupPlan(CleanupParams),
    /// Delete history items the tool could read (`history:write` and `history:read`, #319). The
    /// person is asked, and Undo brings them back.
    HistoryDelete(DeleteParams),
    /// Put text, or a history item the tool may read, on the clipboard (`clipboard:write`, #318).
    /// It never presses the paste key.
    ClipboardCopy(ClipboardCopy),
    /// Load the paste queue with history items or texts (`clipboard:write`, #318). The person
    /// advances it; nothing is pasted.
    QueueLoad(QueueLoad),
    /// Pin or unpin a history item the tool may read (`history:write` and `history:read`, #318).
    HistoryPin(HistoryPin),
    /// Show a saved secret's entry in the app (`clipboard:write`, #318). Never its value.
    SecretOpen(SecretOpen),
    /// Approve every waiting pairing request with these scopes, always (test runs only: the
    /// app refuses it, and so does the authorizer outside `--headless`).
    TestApprove { scopes: Vec<Scope> },
    /// Answer every waiting question a tool's change asks the person (a snippet change, an
    /// import, a deletion), yes or no (test runs only, like `TestApprove`).
    TestConfirm { allow: bool },
}

/// What a command needs the caller to be allowed to do (docs/dev/mcp.md, "Scopes"). The names
/// are the same as `clipcraft_model::ai_tools::Scope`'s (`id`); the app has a test that says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    /// Pause, resume, skip, status, show, clear.
    Control,
    /// Find, read and fill snippets.
    SnippetsRead,
    /// Save and change snippets.
    SnippetsWrite,
    /// Search and read the history.
    HistoryRead,
    /// Put text on the clipboard.
    ClipboardWrite,
    /// Pin and delete history items.
    HistoryWrite,
    /// Export and import snippets as files, inside the MCP client's roots.
    Files,
}

impl Scope {
    /// Every scope, in the order of Settings.
    pub const ALL: [Scope; 7] = [
        Scope::Control,
        Scope::SnippetsRead,
        Scope::SnippetsWrite,
        Scope::HistoryRead,
        Scope::ClipboardWrite,
        Scope::HistoryWrite,
        Scope::Files,
    ];

    /// The name in grants and logs.
    pub fn name(self) -> &'static str {
        match self {
            Scope::Control => "control",
            Scope::SnippetsRead => "snippets:read",
            Scope::SnippetsWrite => "snippets:write",
            Scope::HistoryRead => "history:read",
            Scope::ClipboardWrite => "clipboard:write",
            Scope::HistoryWrite => "history:write",
            Scope::Files => "files",
        }
    }

    /// The scope with this name.
    pub fn from_name(name: &str) -> Option<Scope> {
        Scope::ALL.into_iter().find(|s| s.name() == name)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoParams {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClearParams {
    keep_pinned: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CopyParams {
    text: String,
    keep: Keep,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairParams {
    scopes: Vec<String>,
    claim: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairStatusParams {
    request: u64,
    claim: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IdParams {
    id: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryGetParams {
    id: u64,
    #[serde(default = "default_get_chars")]
    max_chars: u32,
}

fn default_get_chars() -> u32 {
    DEFAULT_GET_CHARS
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderParams {
    id: u64,
    #[serde(default)]
    answers: Answers,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfirmParams {
    allow: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScopesParams {
    scopes: Vec<String>,
}

type WireError = (ErrorCode, String);

/// The scopes named by `names`, each once, in [`Scope::ALL`] order; an unknown name is an error.
fn scopes_from(names: &[String]) -> Result<Vec<Scope>, WireError> {
    if names.len() > Scope::ALL.len() * 2 {
        return Err((ErrorCode::BadRequest, "too many scopes".to_string()));
    }
    let mut wanted = Vec::new();
    for n in names {
        let Some(s) = Scope::from_name(n) else {
            return Err((ErrorCode::BadRequest, "an unknown scope".to_string()));
        };
        wanted.push(s);
    }
    Ok(Scope::ALL
        .into_iter()
        .filter(|s| wanted.contains(s))
        .collect())
}

fn scope_names(scopes: &[Scope]) -> Vec<&'static str> {
    scopes.iter().map(|s| s.name()).collect()
}

impl Command {
    /// The `method` of the wire.
    pub fn method(&self) -> &'static str {
        match self {
            Command::Pause => "pause",
            Command::Resume => "resume",
            Command::SkipNext => "skip_next",
            Command::Status => "status",
            Command::Show => "show",
            Command::Clear { .. } => "clear",
            Command::Copy { .. } => "copy",
            Command::Shutdown => "shutdown",
            Command::AiPair { .. } => "ai_pair",
            Command::AiPairStatus { .. } => "ai_pair_status",
            Command::AiGrants => "ai_grants",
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
            Command::SnippetsExport(_) => "snippets_export",
            Command::SnippetsImport(_) => "snippets_import",
            Command::SnippetsExportAsk(_) => "snippets_export_ask",
            Command::SnippetsImportAsk(_) => "snippets_import_ask",
            Command::AiFileMode(_) => "ai_file_mode",
            Command::CleanupPlan(_) => "cleanup_plan",
            Command::HistoryDelete(_) => "history_delete",
            Command::ClipboardCopy(_) => "clipboard_copy",
            Command::QueueLoad(_) => "queue_load",
            Command::HistoryPin(_) => "history_pin",
            Command::SecretOpen(_) => "secret_open",
            Command::TestApprove { .. } => "test_approve",
            Command::TestConfirm { .. } => "test_confirm",
        }
    }

    /// What this command needs; none for the ones that ask to be paired or about grants (they
    /// are answered by who the caller is, not by a scope).
    pub fn scope(&self) -> Option<Scope> {
        match self {
            Command::Copy { .. }
            | Command::ClipboardCopy(_)
            | Command::QueueLoad(_)
            | Command::SecretOpen(_) => Some(Scope::ClipboardWrite),
            Command::SnippetsList(_)
            | Command::SnippetGet { .. }
            | Command::SnippetRender { .. } => Some(Scope::SnippetsRead),
            Command::HistorySearch(_) | Command::HistoryGet { .. } | Command::HistoryRecent => {
                Some(Scope::HistoryRead)
            }
            Command::SnippetCreate(_)
            | Command::SnippetsCreate(_)
            | Command::SnippetUpdate(_)
            | Command::SnippetFromHistory(_)
            | Command::SnippetDelete(_)
            | Command::SnippetsImport(_)
            | Command::SnippetsImportAsk(_) => Some(Scope::SnippetsWrite),
            Command::SnippetsExport(_)
            | Command::SnippetsExportAsk(_)
            | Command::CleanupPlan(_) => Some(Scope::SnippetsRead),
            // A pin changes the history, as a deletion does (#318 had it under `clipboard:write`
            // while `history:write` did not exist yet).
            Command::HistoryDelete(_) | Command::HistoryPin(_) => Some(Scope::HistoryWrite),
            Command::AiPair { .. }
            | Command::AiPairStatus { .. }
            | Command::AiGrants
            | Command::AiFileMode(_)
            | Command::TestApprove { .. }
            | Command::TestConfirm { .. } => None,
            Command::Pause
            | Command::Resume
            | Command::SkipNext
            | Command::Status
            | Command::Show
            | Command::Clear { .. }
            | Command::Shutdown => Some(Scope::Control),
        }
    }

    /// A second scope the command needs besides [`Command::scope`]: both must be granted.
    /// `snippet_from_history` reads the history, so it needs `history:read` too; so does
    /// `history_delete` (it deletes only what the tool could read), and anything that names a
    /// history item by its id (`history_pin`, `clipboard_copy` with a `clip_id`, `queue_load`
    /// with `ids`): an id is only the tool's to use if it may read the history. The two file
    /// commands need `files`.
    pub fn also_needs(&self) -> Option<Scope> {
        match self {
            Command::SnippetFromHistory(_) | Command::HistoryDelete(_) | Command::HistoryPin(_) => {
                Some(Scope::HistoryRead)
            }
            Command::ClipboardCopy(p) if p.clip_id.is_some() => Some(Scope::HistoryRead),
            Command::QueueLoad(p) if !p.ids.is_empty() => Some(Scope::HistoryRead),
            Command::SnippetsExport(_)
            | Command::SnippetsImport(_)
            | Command::SnippetsExportAsk(_)
            | Command::SnippetsImportAsk(_) => Some(Scope::Files),
            _ => None,
        }
    }

    /// The `params` of the wire.
    pub fn params(&self) -> Value {
        match self {
            Command::Clear { keep_pinned } => json!({ "keep_pinned": keep_pinned }),
            Command::Copy { text, keep } => json!({ "text": text, "keep": keep }),
            Command::AiPair { scopes, claim } => {
                json!({ "scopes": scope_names(scopes), "claim": claim })
            }
            Command::AiPairStatus { request, claim } => {
                json!({ "request": request, "claim": claim })
            }
            Command::SnippetsList(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetGet { id } => json!({ "id": id }),
            Command::SnippetRender { id, answers } => json!({ "id": id, "answers": answers }),
            Command::HistorySearch(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::HistoryGet { id, max_chars } => json!({ "id": id, "max_chars": max_chars }),
            Command::SnippetCreate(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetsCreate(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetUpdate(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetFromHistory(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetDelete(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetsExport(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetsImport(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetsExportAsk(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SnippetsImportAsk(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::AiFileMode(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::CleanupPlan(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::HistoryDelete(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::ClipboardCopy(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::QueueLoad(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::HistoryPin(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::SecretOpen(p) => serde_json::to_value(p).unwrap_or_else(|_| json!({})),
            Command::TestApprove { scopes } => json!({ "scopes": scope_names(scopes) }),
            Command::TestConfirm { allow } => json!({ "allow": allow }),
            _ => json!({}),
        }
    }

    /// The command a `method` and its `params` (still as written) name. A method that takes no
    /// parameters accepts none (absent, `null` or `{}`).
    fn from_wire(method: &str, params: Option<&RawValue>) -> Result<Self, WireError> {
        let text = params.map_or("null", RawValue::get);
        let none = |command: Command| {
            if text.trim() == "null" || serde_json::from_str::<NoParams>(text).is_ok() {
                Ok(command)
            } else {
                Err((
                    ErrorCode::BadRequest,
                    format!("`{method}` takes no parameters"),
                ))
            }
        };
        fn parse<'a, T: Deserialize<'a>>(method: &str, text: &'a str) -> Result<T, WireError> {
            serde_json::from_str(text)
                .map_err(|e| (ErrorCode::BadRequest, format!("`{method}`: {e}")))
        }
        match method {
            "pause" => none(Command::Pause),
            "resume" => none(Command::Resume),
            "skip_next" => none(Command::SkipNext),
            "status" => none(Command::Status),
            "show" => none(Command::Show),
            "shutdown" => none(Command::Shutdown),
            "ai_grants" => none(Command::AiGrants),
            "clear" => {
                let p: ClearParams = parse(method, text)?;
                Ok(Command::Clear {
                    keep_pinned: p.keep_pinned,
                })
            }
            "copy" => {
                let p: CopyParams = parse(method, text)?;
                if p.text.len() > MAX_TEXT_BYTES {
                    return Err((
                        ErrorCode::TooLarge,
                        format!("`copy` takes at most {MAX_TEXT_BYTES} bytes of text"),
                    ));
                }
                Ok(Command::Copy {
                    text: p.text,
                    keep: p.keep,
                })
            }
            "ai_pair" => {
                let p: PairParams = parse(method, text)?;
                if !claim_is_valid(&p.claim) {
                    return Err((ErrorCode::BadRequest, "`claim` is not valid".to_string()));
                }
                Ok(Command::AiPair {
                    scopes: scopes_from(&p.scopes)?,
                    claim: p.claim,
                })
            }
            "ai_pair_status" => {
                let p: PairStatusParams = parse(method, text)?;
                if !claim_is_valid(&p.claim) {
                    return Err((ErrorCode::BadRequest, "`claim` is not valid".to_string()));
                }
                Ok(Command::AiPairStatus {
                    request: p.request,
                    claim: p.claim,
                })
            }
            "snippets_list" => {
                let p: ListParams = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetsList(p))
            }
            "snippet_get" => {
                let p: IdParams = parse(method, text)?;
                Ok(Command::SnippetGet { id: p.id })
            }
            "snippet_render" => {
                let p: RenderParams = parse(method, text)?;
                check_answers(&p.answers).map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetRender {
                    id: p.id,
                    answers: p.answers,
                })
            }
            "history_search" => {
                let p: HistorySearch = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::HistorySearch(p))
            }
            "history_get" => {
                let p: HistoryGetParams = parse(method, text)?;
                check_max_chars(p.max_chars).map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::HistoryGet {
                    id: p.id,
                    max_chars: p.max_chars,
                })
            }
            "history_recent" => none(Command::HistoryRecent),
            "snippet_create" => {
                let p: SnippetCreate = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetCreate(p))
            }
            "snippets_create" => {
                let p: SnippetsCreate = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetsCreate(p))
            }
            "snippet_update" => {
                let p: SnippetUpdate = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetUpdate(p))
            }
            "snippet_from_history" => {
                let p: SnippetFromHistory = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetFromHistory(p))
            }
            "snippet_delete" => {
                let p: SnippetDelete = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetDelete(p))
            }
            "snippets_export" => {
                let p: ExportParams = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetsExport(p))
            }
            "snippets_import" => {
                let p: ImportParams = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetsImport(p))
            }
            "snippets_export_ask" => {
                let p: ExportParams = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SnippetsExportAsk(p))
            }
            "snippets_import_ask" => Ok(Command::SnippetsImportAsk(parse(method, text)?)),
            "ai_file_mode" => Ok(Command::AiFileMode(parse(method, text)?)),
            "cleanup_plan" => {
                let p: CleanupParams = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::CleanupPlan(p))
            }
            "history_delete" => {
                let p: DeleteParams = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::HistoryDelete(p))
            }
            "clipboard_copy" => {
                let p: ClipboardCopy = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::ClipboardCopy(p))
            }
            "queue_load" => {
                let p: QueueLoad = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::QueueLoad(p))
            }
            "history_pin" => {
                let p: HistoryPin = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::HistoryPin(p))
            }
            "secret_open" => {
                let p: SecretOpen = parse(method, text)?;
                p.check()
                    .map_err(|e| (ErrorCode::BadRequest, e.to_string()))?;
                Ok(Command::SecretOpen(p))
            }
            "test_confirm" => {
                let p: ConfirmParams = parse(method, text)?;
                Ok(Command::TestConfirm { allow: p.allow })
            }
            "test_approve" => {
                let p: ScopesParams = parse(method, text)?;
                Ok(Command::TestApprove {
                    scopes: scopes_from(&p.scopes)?,
                })
            }
            _ => Err((ErrorCode::UnknownMethod, "unknown method".to_string())),
        }
    }
}

/// A request: one command, from one caller, with the caller's number for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: u64,
    pub client: ClientInfo,
    /// What a paired MCP client proves itself with; the control commands of a script send none.
    pub credentials: Option<Credentials>,
    pub command: Command,
}

impl Request {
    /// A request with no credentials: what `clipcraft-cli`'s own commands send.
    pub fn new(id: u64, client: ClientInfo, command: Command) -> Self {
        Self {
            id,
            client,
            credentials: None,
            command,
        }
    }
}

/// What went wrong with a request before it could run, as the response says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestError {
    /// The request's `id`, if it could be read.
    pub id: Option<u64>,
    pub code: ErrorCode,
    pub message: String,
}

impl RequestError {
    fn new(id: Option<u64>, code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            id,
            code,
            message: message.into(),
        }
    }

    /// The response that says it.
    pub fn into_response(self) -> Response {
        Response::error(self.id, self.code, self.message)
    }
}

impl std::fmt::Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code.name(), self.message)
    }
}

impl std::error::Error for RequestError {}

/// The counts and state `status` gives. Counts only: no text, no names. Temporary and hidden
/// items are not counted (docs/dev/mcp.md, "never exposed").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// ClipCraft's version.
    pub version: String,
    /// False while saving is paused.
    pub saving: bool,
    /// The next copy will not be saved.
    pub skip_next: bool,
    /// Items in the history.
    pub items: u64,
    /// Of those, the pinned ones.
    pub pinned: u64,
    /// Snippets, in all folders an AI tool may know about (not the ones the person keeps away
    /// from AI tools, #360).
    pub snippets: u64,
    /// How many snippet folders the person keeps away from AI tools (#360), not counting one
    /// that holds only sub-folders (#362). Only the number: never a name, a count of their
    /// snippets, or which. Missing in an answer of an older ClipCraft: none.
    #[serde(default)]
    pub kept_folders: u64,
    /// The person's time zone (IANA name, or an offset like "+02:00" when the system names none):
    /// the one to show the UTC times of the history in, and the one `since` and `until` dates
    /// are read in. Empty from an app that does not tell it.
    #[serde(default)]
    pub time_zone: String,
    /// The catalogue rules that are on (#360), by their English names ("CPF"): text they match
    /// is kept from AI tools, a snippet's included. A "Don't save" preset is listed when the
    /// person set it in the list (it then keeps a matching snippet's text back too); one brought
    /// over from the old "Don't save text like this" list is not. Names only, never what they
    /// match.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    /// How many rules of the person's own are on: told as a number, never by name or pattern
    /// (a "Don't save" one only when the person set it in the list, as for `rules`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub own_rules: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// What a command gave back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reply {
    /// Done, nothing to say (`show`).
    Done,
    /// Where saving stands after `pause`, `resume` or `skip_next`.
    State { saving: bool, skip_next: bool },
    /// The answer to `status`.
    Status(Status),
    /// `clear` removed this many items.
    Cleared { removed: u64 },
    /// `copy` is done: `clipboard` says the text is on the clipboard, `saved` that it is also in
    /// the history as a temporary item (it is not while saving is paused, or when a setting
    /// leaves such text out).
    Copied { clipboard: bool, saved: bool },
    /// A headless run is ending.
    Bye,
    /// `ai_pair`: the request waits for the person's answer in Settings → AI tools.
    PairRequested { request: u64 },
    /// `ai_pair_status`.
    Pairing(PairStatus),
    /// `ai_grants`.
    Grants(GrantList),
    /// `snippets_list`.
    Snippets(SnippetPage),
    /// `snippet_get`.
    Snippet(SnippetBody),
    /// `snippet_render`.
    Rendered(Rendered),
    /// `history_search` and `history_recent`.
    HistoryPage(HistoryPage),
    /// `history_get`.
    HistoryItem(HistoryBody),
    /// `snippet_create`, `snippet_update` and `snippet_from_history`: which snippet, and where.
    Saved(Saved),
    /// `snippets_create` (#380): which snippets, and where, in the order given.
    SnippetsSaved(SnippetsSaved),
    /// `snippets_export`: the file's text and what it holds.
    Exported(Exported),
    /// `snippets_import`: the plan, or what was added.
    ImportPlan(ImportReport),
    /// `snippets_export_ask` and `snippets_import_ask`: what the person did in the file window
    /// (saved, or cancelled).
    FileWindow(WindowAnswer),
    /// `cleanup_plan`.
    Cleanup(CleanupReport),
    /// `history_delete`.
    Deleted(Deleted),
    /// `snippet_delete`: how many snippets and folders went.
    SnippetsDeleted(SnippetsDeleted),
    /// `queue_load`: how many items the paste queue holds now.
    Queued { items: u64 },
    /// `history_pin`: the item, and whether it is pinned now.
    Pinned { id: u64, pinned: bool },
    /// `test_approve`: how many requests were approved.
    Approved { count: u64 },
}

/// Why a request was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Not a request: broken JSON, a missing or wrong field, a parameter that is not allowed.
    BadRequest,
    /// `v` is not a version this side speaks.
    UnsupportedVersion,
    /// The method is not one this side knows.
    UnknownMethod,
    /// The frame or the text in it is longer than allowed.
    TooLarge,
    /// The caller may not do this ([`crate::auth::Authorizer`]).
    Denied,
    /// This side knows the request but does not do it (yet, or here).
    Unsupported,
    /// Too many callers, or the app did not answer in time.
    Busy,
    /// It was tried and failed (the clipboard would not take the text, ...).
    Failed,
    /// What was asked for is not there (a snippet id, a folder), or is not for this caller to see.
    NotFound,
    /// The credentials are not ones the app knows (never paired, removed, or a wrong token): the
    /// caller pairs again.
    NotPaired,
    /// A code a newer version added.
    #[serde(other)]
    Other,
}

impl ErrorCode {
    /// The code as written on the wire.
    pub fn name(self) -> &'static str {
        match self {
            ErrorCode::BadRequest => "bad_request",
            ErrorCode::UnsupportedVersion => "unsupported_version",
            ErrorCode::UnknownMethod => "unknown_method",
            ErrorCode::TooLarge => "too_large",
            ErrorCode::Denied => "denied",
            ErrorCode::Unsupported => "unsupported",
            ErrorCode::Busy => "busy",
            ErrorCode::Failed => "failed",
            ErrorCode::NotFound => "not_found",
            ErrorCode::NotPaired => "not_paired",
            ErrorCode::Other => "other",
        }
    }
}

/// A refusal or a failure, with a sentence for the person reading the caller's output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: ErrorCode,
    pub message: String,
}

impl ErrorBody {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ErrorBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.code.name())
    }
}

impl std::error::Error for ErrorBody {}

/// The answer to one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    /// The request's `id`; None when the request had none that could be read.
    pub id: Option<u64>,
    pub outcome: Result<Reply, ErrorBody>,
}

impl Response {
    pub fn ok(id: u64, reply: Reply) -> Self {
        Self {
            id: Some(id),
            outcome: Ok(reply),
        }
    }

    pub fn error(id: Option<u64>, code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            id,
            outcome: Err(ErrorBody::new(code, message)),
        }
    }
}

#[derive(Serialize)]
struct WireRequestOut<'a> {
    v: u32,
    id: u64,
    client: &'a ClientInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    auth: Option<&'a Credentials>,
    method: &'static str,
    params: Value,
}

/// A request as it is read: every field stays as the text it was written as, and is read into
/// its own type once it is known what it must be. No field is ever read into a general JSON tree
/// (which costs many times the size of a list of numbers), and a field the request has no use
/// for is skipped without being kept.
#[derive(Deserialize)]
struct WireRequestIn<'a> {
    #[serde(default, borrow)]
    v: Option<&'a RawValue>,
    #[serde(default, borrow)]
    id: Option<&'a RawValue>,
    #[serde(default, borrow)]
    client: Option<&'a RawValue>,
    #[serde(default, borrow)]
    auth: Option<&'a RawValue>,
    #[serde(default, borrow)]
    method: Option<&'a RawValue>,
    #[serde(default, borrow)]
    params: Option<&'a RawValue>,
}

/// A field read as `T`; None if it is absent, `null` or not a `T`.
fn field<'a, T: Deserialize<'a>>(raw: Option<&'a RawValue>) -> Option<T> {
    raw.and_then(|r| serde_json::from_str(r.get()).ok())
}

#[derive(Serialize, Deserialize)]
struct WireResponse {
    v: u32,
    id: Option<u64>,
    ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    result: Option<Reply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<ErrorBody>,
}

/// A request as one line of JSON (without the newline).
pub fn encode_request(request: &Request) -> Vec<u8> {
    let wire = WireRequestOut {
        v: PROTOCOL_VERSION,
        id: request.id,
        client: &request.client,
        auth: request.credentials.as_ref(),
        method: request.command.method(),
        params: request.command.params(),
    };
    // A struct of strings, numbers and a `Value` always serializes; if it somehow did not, the
    // other side answers `bad_request` to the empty line.
    serde_json::to_vec(&wire).unwrap_or_default()
}

/// A response as one line of JSON (without the newline).
pub fn encode_response(response: &Response) -> Vec<u8> {
    let wire = match &response.outcome {
        Ok(reply) => WireResponse {
            v: PROTOCOL_VERSION,
            id: response.id,
            ok: true,
            result: Some(reply.clone()),
            error: None,
        },
        Err(e) => WireResponse {
            v: PROTOCOL_VERSION,
            id: response.id,
            ok: false,
            result: None,
            error: Some(e.clone()),
        },
    };
    serde_json::to_vec(&wire).unwrap_or_default()
}

/// Read one request. The error says what to answer, with the request's `id` when it was there.
pub fn decode_request(line: &[u8]) -> Result<Request, RequestError> {
    let not_json = || RequestError::new(None, ErrorCode::BadRequest, "not a JSON message");
    let text = std::str::from_utf8(line).map_err(|_| not_json())?;
    let wire: WireRequestIn<'_> = serde_json::from_str(text).map_err(|e| {
        if e.is_data() {
            RequestError::new(None, ErrorCode::BadRequest, "a request is a JSON object")
        } else {
            not_json()
        }
    })?;
    let id = field::<u64>(wire.id);
    let bad = |message: &str| RequestError::new(id, ErrorCode::BadRequest, message);
    let Some(id) = id else {
        return Err(bad("`id` must be a non-negative whole number"));
    };
    match field::<u64>(wire.v) {
        Some(v) if v == u64::from(PROTOCOL_VERSION) => {}
        Some(v) => {
            return Err(RequestError::new(
                Some(id),
                ErrorCode::UnsupportedVersion,
                format!("this ClipCraft speaks protocol {PROTOCOL_VERSION}, not {v}"),
            ));
        }
        None => return Err(bad("`v` must be a whole number")),
    }
    let client: ClientInfo = field::<ClientInfo>(wire.client)
        .filter(ClientInfo::is_valid)
        .ok_or_else(|| {
            bad("`client` needs a `name` (1 to 64 characters, no control characters)")
        })?;
    let credentials = match wire.auth {
        None => None,
        Some(raw) => Some(
            serde_json::from_str::<Credentials>(raw.get())
                .ok()
                .filter(Credentials::is_valid)
                .ok_or_else(|| bad("`auth` needs a `client_id` and a `token`"))?,
        ),
    };
    let Some(method) = field::<String>(wire.method) else {
        return Err(bad("`method` must be a string"));
    };
    let command = Command::from_wire(&method, wire.params)
        .map_err(|(code, message)| RequestError::new(Some(id), code, message))?;
    Ok(Request {
        id,
        client,
        credentials,
        command,
    })
}

/// Read one response (the caller's side).
pub fn decode_response(line: &[u8]) -> Result<Response, serde_json::Error> {
    let wire: WireResponse = serde_json::from_slice(line)?;
    let outcome = match (wire.ok, wire.result, wire.error) {
        (true, Some(reply), _) => Ok(reply),
        (false, _, Some(error)) => Err(error),
        _ => {
            return Err(serde::de::Error::custom(
                "a response has a `result` when `ok`, an `error` when not",
            ));
        }
    };
    Ok(Response {
        id: wire.id,
        outcome,
    })
}

#[cfg(test)]
mod tests;
