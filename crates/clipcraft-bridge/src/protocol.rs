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
mod tests {
    use super::*;
    use crate::ai::SnippetItem;
    use crate::files::{CleanupEntry, CleanupGroup};

    fn client() -> ClientInfo {
        ClientInfo::new("tests", Some("1"))
    }

    fn every_command() -> Vec<Command> {
        vec![
            Command::Pause,
            Command::Resume,
            Command::SkipNext,
            Command::Status,
            Command::Show,
            Command::Clear { keep_pinned: true },
            Command::Copy {
                text: "line one\nline \"two\" \u{1F511}".into(),
                keep: Keep::Temporary,
            },
            Command::Shutdown,
            Command::AiPair {
                scopes: vec![Scope::Control, Scope::SnippetsRead],
                claim: "claim-123".into(),
            },
            Command::AiPairStatus {
                request: 4,
                claim: "claim-123".into(),
            },
            Command::AiGrants,
            Command::ClipboardCopy(ClipboardCopy {
                text: Some("line one\n\u{1F511}".into()),
                clip_id: None,
                keep: Some(crate::clipboard::KeepCopy::Temporary),
            }),
            Command::ClipboardCopy(ClipboardCopy {
                text: None,
                clip_id: Some(9),
                keep: None,
            }),
            Command::QueueLoad(QueueLoad {
                ids: vec![3, 4, 5],
                items: vec![],
            }),
            Command::QueueLoad(QueueLoad {
                ids: vec![],
                items: vec!["a".into(), "b \u{1F511}".into()],
            }),
            Command::HistoryPin(HistoryPin {
                id: 4,
                pinned: true,
                title: Some("Deploy".into()),
            }),
            Command::SecretOpen(SecretOpen {
                name: "Wi-Fi \u{1F511}".into(),
            }),
            Command::SnippetsList(ListParams {
                folder: Some("Work/Mail".into()),
                query: Some("refund \"approved\"".into()),
                limit: 50,
                cursor: Some("s20".into()),
            }),
            Command::SnippetsList(ListParams {
                folder: None,
                query: None,
                limit: 20,
                cursor: None,
            }),
            Command::SnippetGet { id: 7 },
            Command::SnippetRender {
                id: 7,
                answers: [("Name".to_string(), "Ana \u{1F511}".to_string())].into(),
            },
            Command::HistorySearch(HistorySearch {
                query: Some("select \"x\" \u{1F511}".into()),
                mode: Some(crate::history::HistoryMode::Pattern),
                since: Some("2026-12-01".into()),
                until: Some("2026-12-08T10:00:00Z".into()),
                source_app: Some("Terminal".into()),
                pinned: Some(true),
                limit: 20,
                cursor: Some("h20".into()),
            }),
            Command::HistorySearch(HistorySearch {
                query: None,
                mode: None,
                since: None,
                until: None,
                source_app: None,
                pinned: None,
                limit: 10,
                cursor: None,
            }),
            Command::HistoryGet {
                id: 7,
                max_chars: 4_000,
            },
            Command::HistoryRecent,
            Command::SnippetsExport(ExportParams {
                folder: Some("DevOps/K8s".into()),
            }),
            Command::SnippetsExport(ExportParams { folder: None }),
            Command::SnippetsExportAsk(ExportParams {
                folder: Some("DevOps".into()),
            }),
            Command::SnippetsImportAsk(ImportAskParams { dry_run: false }),
            Command::AiFileMode(FileModeNote {
                mode: crate::files::FileMode::Window,
                refused: Some(crate::files::RootRefusal::TooBroad),
            }),
            Command::AiFileMode(FileModeNote {
                mode: crate::files::FileMode::Flags,
                refused: None,
            }),
            Command::SnippetsImport(ImportParams {
                name: "snippets \u{1F511}.json".into(),
                text: "[{\"name\":\"A \\\"q\\\"\"}]\n".into(),
                dry_run: true,
            }),
            Command::CleanupPlan(CleanupParams {
                what: crate::files::CleanupWhat::UnusedSnippets,
                days: Some(30),
            }),
            Command::CleanupPlan(CleanupParams {
                what: crate::files::CleanupWhat::EmptyFolders,
                days: None,
            }),
            Command::HistoryDelete(DeleteParams { ids: vec![3, 4] }),
            Command::SnippetCreate(SnippetCreate {
                title: "Deploy \u{1F511}".into(),
                content: "kubectl rollout \"status\"\n".into(),
                folder: Some("DevOps/K8s".into()),
                description: Some("d".into()),
                lang: Some("sh".into()),
            }),
            Command::SnippetCreate(SnippetCreate {
                title: "T".into(),
                content: "c".into(),
                folder: None,
                description: None,
                lang: None,
            }),
            Command::SnippetsCreate(SnippetsCreate {
                items: vec![
                    SnippetCreate {
                        title: "A \u{1F511}".into(),
                        content: "one\n".into(),
                        folder: Some("Prompts/Mail".into()),
                        description: None,
                        lang: Some("plain".into()),
                    },
                    SnippetCreate {
                        title: "B".into(),
                        content: "two".into(),
                        folder: None,
                        description: Some("d".into()),
                        lang: None,
                    },
                ],
            }),
            Command::SnippetUpdate(SnippetUpdate {
                id: 9,
                title: None,
                content: Some("new".into()),
                description: Some(String::new()),
                lang: Some("plain".into()),
                folder: Some("A".into()),
            }),
            Command::SnippetFromHistory(SnippetFromHistory {
                clip_id: 12,
                folder: None,
                title: Some("From history".into()),
            }),
            Command::SnippetDelete(SnippetDelete {
                ids: vec![4, 5],
                folder: None,
            }),
            Command::SnippetDelete(SnippetDelete {
                ids: Vec::new(),
                folder: Some("DevOps/Old \u{1F511}".into()),
            }),
            Command::TestApprove {
                scopes: vec![Scope::Control, Scope::HistoryRead],
            },
            Command::TestConfirm { allow: false },
        ]
    }

    #[test]
    fn every_command_survives_the_wire() {
        for (i, command) in every_command().into_iter().enumerate() {
            for credentials in [
                None,
                Some(Credentials {
                    client_id: "c1".into(),
                    token: "t".repeat(64),
                }),
            ] {
                let request = Request {
                    id: i as u64,
                    client: client(),
                    credentials,
                    command: command.clone(),
                };
                let line = encode_request(&request);
                assert!(!line.contains(&b'\n'), "a frame is one line");
                assert_eq!(decode_request(&line), Ok(request));
            }
        }
    }

    #[test]
    fn every_reply_survives_the_wire() {
        let replies = [
            Reply::Done,
            Reply::State {
                saving: false,
                skip_next: true,
            },
            Reply::Status(Status {
                version: "1.2.3".into(),
                saving: true,
                skip_next: false,
                items: 5,
                pinned: 1,
                snippets: 40,
                kept_folders: 2,
                time_zone: "America/Sao_Paulo".into(),
                rules: vec!["CPF".into()],
                own_rules: 2,
            }),
            Reply::Cleared { removed: 9 },
            Reply::Copied {
                clipboard: true,
                saved: false,
            },
            Reply::Bye,
            Reply::Queued { items: 3 },
            Reply::Pinned {
                id: 4,
                pinned: true,
            },
            Reply::PairRequested { request: 3 },
            Reply::Pairing(PairStatus::approved("c1".into(), "tok".into())),
            Reply::Pairing(PairStatus::of(crate::ai::PairState::Pending)),
            Reply::Grants(GrantList {
                client: "Claude Code".into(),
                scopes: vec!["control".into(), "snippets:read".into()],
            }),
            Reply::Snippets(SnippetPage {
                items: vec![SnippetItem {
                    id: 1,
                    title: "Refund".into(),
                    folder_id: 2,
                    folder_path: "Support".into(),
                    folder: vec!["Support".into()],
                    description: String::new(),
                    lang: Some("sh".into()),
                    uses: 3,
                    placeholders: vec!["Name".into()],
                    preview: "Hi {ask:Name}".into(),
                }],
                next_cursor: Some("s1".into()),
                total: 9,
            }),
            Reply::Snippet(SnippetBody {
                id: 1,
                title: "Refund".into(),
                content: "Hi {ask:Name}".into(),
                description: String::new(),
                folder_path: "Support".into(),
                folder: vec!["Support".into()],
                lang: None,
                asks: vec!["Name".into()],
                has_hidden_characters: false,
                withheld: Vec::new(),
            }),
            Reply::Rendered(Rendered {
                text: "Hi Ana".into(),
                chars_after_cursor: Some(2),
                unfilled: vec!["clipboard".into()],
                has_hidden_characters: true,
            }),
            Reply::HistoryPage(HistoryPage {
                items: vec![crate::history::HistoryItem {
                    id: 4,
                    copied_at: "2026-12-08T10:00:00Z".into(),
                    source_app: Some("Terminal".into()),
                    source_app_reason: None,
                    lang: None,
                    pinned: true,
                    pin_title: Some("Deploy".into()),
                    chars: 12,
                    preview: "kubectl \u{1F511}".into(),
                }],
                next_cursor: Some("h1".into()),
                total: 3,
                incomplete: true,
                time_zone: "America/Sao_Paulo".into(),
            }),
            Reply::HistoryItem(HistoryBody {
                id: 4,
                copied_at: "2026-12-08T10:00:00Z".into(),
                source_app: None,
                source_app_reason: Some("unknown".into()),
                lang: None,
                pinned: false,
                pin_title: None,
                chars: 9,
                text: "kubectl a".into(),
                truncated: true,
                has_hidden_characters: false,
                time_zone: "America/Sao_Paulo".into(),
            }),
            Reply::Exported(Exported {
                json: "[]\n".into(),
                snippets: 2,
                folders: 1,
                withheld: 1,
            }),
            Reply::FileWindow(WindowAnswer {
                saved: true,
                snippets: 2,
                folders: 1,
                withheld: 0,
            }),
            Reply::FileWindow(WindowAnswer::cancelled()),
            Reply::ImportPlan(ImportReport {
                applied: true,
                in_file: 3,
                add: 2,
                new_folders: 1,
                already_there: 1,
                look_secret: 0,
                history_left_out: 4,
                unusable: 0,
            }),
            Reply::Cleanup(CleanupReport {
                what: crate::files::CleanupWhat::DuplicateSnippets,
                groups: vec![CleanupGroup {
                    entries: vec![CleanupEntry {
                        kind: crate::files::EntryKind::Snippet,
                        id: 5,
                        title: "Refund".into(),
                        folder_path: "Support".into(),
                        uses: 2,
                        age_days: 40,
                    }],
                    keep: Some(5),
                }],
                total: 1,
            }),
            Reply::Deleted(Deleted { deleted: 2 }),
            Reply::SnippetsDeleted(SnippetsDeleted {
                snippets: 3,
                folders: 1,
            }),
            Reply::Saved(Saved {
                id: 7,
                folder_id: 2,
                folder_path: "DevOps/K8s".into(),
                folder: vec!["DevOps".into(), "K8s".into()],
                created_folders: 1,
            }),
            Reply::SnippetsSaved(SnippetsSaved {
                items: vec![Saved {
                    id: 8,
                    folder_id: 2,
                    folder_path: "DevOps".into(),
                    folder: vec!["DevOps".into()],
                    created_folders: 0,
                }],
                created_folders: 0,
            }),
            Reply::Approved { count: 1 },
        ];
        for reply in replies {
            let ok = Response::ok(3, reply);
            assert_eq!(decode_response(&encode_response(&ok)).ok(), Some(ok));
        }
        let err = Response::error(None, ErrorCode::TooLarge, "long");
        assert_eq!(decode_response(&encode_response(&err)).ok(), Some(err));
    }

    #[test]
    fn the_wire_looks_as_documented() {
        let line = encode_request(&Request::new(
            7,
            ClientInfo::new("clipcraft-cli", Some("0.13.0")),
            Command::Clear { keep_pinned: true },
        ));
        assert_eq!(
            String::from_utf8_lossy(&line),
            r#"{"v":1,"id":7,"client":{"name":"clipcraft-cli","version":"0.13.0"},"method":"clear","params":{"keep_pinned":true}}"#
        );
        let line = encode_response(&Response::ok(7, Reply::Cleared { removed: 12 }));
        assert_eq!(
            String::from_utf8_lossy(&line),
            r#"{"v":1,"id":7,"ok":true,"result":{"kind":"cleared","removed":12}}"#
        );
    }

    fn code_of(line: &str) -> (Option<u64>, ErrorCode) {
        let e = decode_request(line.as_bytes()).expect_err("must be refused");
        (e.id, e.code)
    }

    #[test]
    fn what_is_wrong_is_told_with_the_id_when_there_is_one() {
        use ErrorCode::*;
        let c = r#""client":{"name":"t"}"#;
        assert_eq!(code_of("not json"), (None, BadRequest));
        assert_eq!(code_of("[1]"), (None, BadRequest));
        assert_eq!(
            code_of(&format!(r#"{{"v":1,{c},"method":"pause"}}"#)),
            (None, BadRequest)
        );
        assert_eq!(
            code_of(&format!(r#"{{"v":1,"id":-1,{c},"method":"pause"}}"#)),
            (None, BadRequest)
        );
        assert_eq!(
            code_of(&format!(r#"{{"id":4,{c},"method":"pause"}}"#)),
            (Some(4), BadRequest)
        );
        assert_eq!(
            code_of(&format!(r#"{{"v":2,"id":4,{c},"method":"pause"}}"#)),
            (Some(4), UnsupportedVersion)
        );
        assert_eq!(
            code_of(r#"{"v":1,"id":4,"method":"pause"}"#),
            (Some(4), BadRequest)
        );
        assert_eq!(
            code_of(r#"{"v":1,"id":4,"client":{"name":""},"method":"pause"}"#),
            (Some(4), BadRequest)
        );
        assert_eq!(
            code_of(r#"{"v":1,"id":4,"client":{"name":"a\nb"},"method":"pause"}"#),
            (Some(4), BadRequest)
        );
        assert_eq!(
            code_of(&format!(r#"{{"v":1,"id":4,{c}}}"#)),
            (Some(4), BadRequest)
        );
        assert_eq!(
            code_of(&format!(r#"{{"v":1,"id":4,{c},"method":"history"}}"#)),
            (Some(4), UnknownMethod)
        );
    }

    #[test]
    fn parameters_are_strict() {
        use ErrorCode::*;
        let c = r#""client":{"name":"t"}"#;
        let with = |method: &str, params: &str| {
            code_of(&format!(
                r#"{{"v":1,"id":1,{c},"method":"{method}","params":{params}}}"#
            ))
        };
        // A method with no parameters takes none.
        assert_eq!(with("pause", r#"{"x":1}"#), (Some(1), BadRequest));
        assert_eq!(with("status", "5"), (Some(1), BadRequest));
        // Missing, unknown, mistyped.
        assert_eq!(with("clear", "{}"), (Some(1), BadRequest));
        assert_eq!(
            with("clear", r#"{"keep_pinned":"yes"}"#),
            (Some(1), BadRequest)
        );
        assert_eq!(
            with("clear", r#"{"keep_pinned":true,"all":true}"#),
            (Some(1), BadRequest)
        );
        assert_eq!(with("copy", r#"{"text":"x"}"#), (Some(1), BadRequest));
        assert_eq!(
            with("copy", r#"{"text":"x","keep":"history"}"#),
            (Some(1), BadRequest)
        );
        // No `params` at all is fine for a method without any, and not for one with.
        assert!(
            decode_request(format!(r#"{{"v":1,"id":1,{c},"method":"pause"}}"#).as_bytes()).is_ok()
        );
        assert!(
            decode_request(
                format!(r#"{{"v":1,"id":1,{c},"method":"pause","params":null}}"#).as_bytes()
            )
            .is_ok()
        );
        assert_eq!(
            code_of(&format!(r#"{{"v":1,"id":1,{c},"method":"clear"}}"#)),
            (Some(1), BadRequest)
        );
    }

    #[test]
    fn a_text_over_the_limit_is_too_large_and_one_at_it_is_not() {
        let line = |n: usize| {
            encode_request(&Request::new(
                1,
                client(),
                Command::Copy {
                    text: "a".repeat(n),
                    keep: Keep::Temporary,
                },
            ))
        };
        assert!(decode_request(&line(MAX_TEXT_BYTES)).is_ok());
        let e = decode_request(&line(MAX_TEXT_BYTES + 1)).expect_err("too long");
        assert_eq!((e.id, e.code), (Some(1), ErrorCode::TooLarge));
    }

    #[test]
    fn fields_a_later_version_adds_are_ignored_at_the_top_level() {
        let line =
            r#"{"v":1,"id":2,"client":{"name":"t","extra":1},"method":"pause","later":true}"#;
        assert_eq!(
            decode_request(line.as_bytes()).map(|r| r.command),
            Ok(Command::Pause)
        );
    }

    #[test]
    fn a_response_needs_its_result_or_its_error() {
        assert!(decode_response(br#"{"v":1,"id":1,"ok":true}"#).is_err());
        assert!(decode_response(br#"{"v":1,"id":1,"ok":false}"#).is_err());
        let r = decode_response(
            br#"{"v":1,"id":1,"ok":false,"error":{"code":"from_the_future","message":"m"}}"#,
        );
        assert_eq!(
            r.ok().map(|r| r.outcome.map_err(|e| e.code)),
            Some(Err(ErrorCode::Other))
        );
    }

    #[test]
    fn each_command_names_what_it_needs() {
        for c in every_command() {
            let want = match c {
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
                Command::HistoryDelete(_) | Command::HistoryPin(_) => Some(Scope::HistoryWrite),
                Command::AiPair { .. }
                | Command::AiPairStatus { .. }
                | Command::AiGrants
                | Command::AiFileMode(_)
                | Command::TestApprove { .. }
                | Command::TestConfirm { .. } => None,
                _ => Some(Scope::Control),
            };
            assert_eq!(c.scope(), want, "{}", c.method());
            // A second scope: whatever names a history item, and the file tools.
            let also = match &c {
                Command::SnippetFromHistory(_)
                | Command::HistoryDelete(_)
                | Command::HistoryPin(_) => Some(Scope::HistoryRead),
                // Naming a history item by its id needs `history:read`; a text does not.
                Command::ClipboardCopy(p) => p.clip_id.map(|_| Scope::HistoryRead),
                Command::QueueLoad(p) => (!p.ids.is_empty()).then_some(Scope::HistoryRead),
                Command::SnippetsExport(_)
                | Command::SnippetsImport(_)
                | Command::SnippetsExportAsk(_)
                | Command::SnippetsImportAsk(_) => Some(Scope::Files),
                _ => None,
            };
            assert_eq!(c.also_needs(), also, "{}", c.method());
        }
        assert_eq!(Scope::Control.name(), "control");
        assert_eq!(Scope::ClipboardWrite.name(), "clipboard:write");
        for s in Scope::ALL {
            assert_eq!(Scope::from_name(s.name()), Some(s));
        }
        assert_eq!(Scope::from_name("history:write"), Some(Scope::HistoryWrite));
        assert_eq!(Scope::from_name("files"), Some(Scope::Files));
        assert_eq!(Scope::from_name("later:scope"), None);
    }

    fn params_error(method: &str, params: &str) -> (Option<u64>, ErrorCode) {
        code_of(&format!(
            r#"{{"v":1,"id":1,"client":{{"name":"t"}},"method":"{method}","params":{params}}}"#
        ))
    }

    /// #358: the file window's commands carry no path either: the person picks the file in the
    /// system's window, so a request that names one is not a request, and no answer holds one.
    #[test]
    fn the_file_window_requests_take_no_path() {
        use ErrorCode::*;
        let bad = (Some(1), BadRequest);
        for params in [
            r#"{"path":"/etc/passwd"}"#,
            r#"{"folder":"A","path":"/tmp/x.json"}"#,
        ] {
            assert_eq!(params_error("snippets_export_ask", params), bad, "{params}");
        }
        for params in [
            r#"{"dry_run":true,"path":"/x"}"#,
            r#"{"path":"/x"}"#,
            "{}",
            r#"{"dry_run":1}"#,
        ] {
            assert_eq!(params_error("snippets_import_ask", params), bad, "{params}");
        }
        // The note about a tool's files says a reason, not a folder.
        assert_eq!(
            params_error(
                "ai_file_mode",
                r#"{"mode":"roots","refused":"too_broad","path":"/"}"#
            ),
            bad
        );
        let answer = serde_json::to_string(&Reply::FileWindow(WindowAnswer {
            saved: true,
            snippets: 1,
            folders: 1,
            withheld: 0,
        }))
        .unwrap_or_default();
        assert!(!answer.contains("path"), "{answer}");
    }

    /// #319: the app never takes a path from an AI tool (the MCP process holds the roots and
    /// does the file work), so a request that names one is not a request.
    #[test]
    fn the_file_and_tidy_up_requests_take_no_path_and_keep_their_limits() {
        use ErrorCode::*;
        let bad = (Some(1), BadRequest);
        for params in [
            r#"{"path":"/etc/passwd"}"#,
            r#"{"folder":"A","path":"/tmp/x.json"}"#,
            r#"{"file":"x.json"}"#,
        ] {
            assert_eq!(params_error("snippets_export", params), bad, "{params}");
        }
        for params in [
            r#"{"name":"a.json","text":"[]"}"#,
            r#"{"name":"a.json","text":"[]","dry_run":true,"path":"/x"}"#,
            r#"{"path":"/x","text":"[]","dry_run":true}"#,
            r#"{"name":"","text":"[]","dry_run":true}"#,
            r#"{"name":"a.json","text":"","dry_run":true}"#,
            r#"{"name":"a.json","text":"[]","dry_run":"yes"}"#,
        ] {
            assert_eq!(params_error("snippets_import", params), bad, "{params}");
        }
        let huge = "x".repeat(crate::files::MAX_FILE_BYTES + 1);
        assert_eq!(
            params_error(
                "snippets_import",
                &format!(r#"{{"name":"a.json","text":"{huge}","dry_run":true}}"#)
            ),
            bad
        );
        for params in [
            r"{}",
            r#"{"what":"everything"}"#,
            r#"{"what":"empty_folders","days":5}"#,
            r#"{"what":"unused_snippets","days":0}"#,
            r#"{"what":"unused_snippets","days":99999}"#,
        ] {
            assert_eq!(params_error("cleanup_plan", params), bad, "{params}");
        }
        let ids21 = format!("[{}]", vec!["1"; 21].join(","));
        for params in [
            r"{}",
            r#"{"ids":[]}"#,
            r#"{"ids":["1"]}"#,
            r#"{"ids":[1],"all":true}"#,
            &format!(r#"{{"ids":{ids21}}}"#),
        ] {
            assert_eq!(params_error("history_delete", params), bad, "{params}");
        }
        // `snippet_delete` names ids or a folder, never both and never nothing.
        let ids51 = format!("[{}]", vec!["1"; 51].join(","));
        for params in [
            r"{}",
            r#"{"ids":[]}"#,
            r#"{"folder":" "}"#,
            r#"{"ids":["1"]}"#,
            r#"{"ids":[1],"folder":"A"}"#,
            r#"{"ids":[1],"all":true}"#,
            &format!(r#"{{"ids":{ids51}}}"#),
        ] {
            assert_eq!(params_error("snippet_delete", params), bad, "{params}");
        }
        for (method, params) in [
            ("snippet_delete", r#"{"ids":[1,2]}"#),
            ("snippet_delete", r#"{"folder":"A/B"}"#),
            ("snippets_export", r"{}"),
            ("snippets_export", r#"{"folder":"A/B"}"#),
            (
                "snippets_import",
                r#"{"name":"a.json","text":"[]","dry_run":false}"#,
            ),
            ("cleanup_plan", r#"{"what":"unused_snippets","days":30}"#),
            ("history_delete", r#"{"ids":[1,2]}"#),
        ] {
            let line = format!(
                r#"{{"v":1,"id":1,"client":{{"name":"t"}},"method":"{method}","params":{params}}}"#
            );
            assert!(decode_request(line.as_bytes()).is_ok(), "{method} {params}");
        }
    }

    #[test]
    fn the_mcp_parameters_are_strict_too() {
        use ErrorCode::*;
        let bad = (Some(1), BadRequest);
        // Pairing: a claim code and known scopes only.
        assert_eq!(params_error("ai_pair", r#"{"scopes":["control"]}"#), bad);
        assert_eq!(
            params_error("ai_pair", r#"{"scopes":["root"],"claim":"c"}"#),
            bad
        );
        assert_eq!(
            params_error("ai_pair", r#"{"scopes":[],"claim":"has space"}"#),
            bad
        );
        assert_eq!(
            params_error("ai_pair", r#"{"scopes":[],"claim":"c","x":1}"#),
            bad
        );
        assert_eq!(params_error("ai_pair_status", r#"{"request":1}"#), bad);
        assert_eq!(params_error("ai_grants", r#"{"x":1}"#), bad);
        // A list: limits, unknown names, a wrong type.
        assert_eq!(params_error("snippets_list", r#"{"limit":0}"#), bad);
        assert_eq!(params_error("snippets_list", r#"{"limit":51}"#), bad);
        assert_eq!(params_error("snippets_list", r#"{"limit":"5"}"#), bad);
        assert_eq!(params_error("snippets_list", r#"{"all":true}"#), bad);
        assert_eq!(params_error("snippet_get", r#"{"id":"1"}"#), bad);
        assert_eq!(params_error("snippet_get", r#"{"id":1,"x":1}"#), bad);
        assert_eq!(
            params_error("snippet_render", r#"{"id":1,"answers":{"a":1}}"#),
            bad
        );
        assert_eq!(params_error("test_approve", r#"{"scopes":["x"]}"#), bad);
        // Writes: the fields are required where they are, limited, and nothing else is taken.
        assert_eq!(params_error("snippet_create", r#"{"title":"t"}"#), bad);
        assert_eq!(
            params_error("snippet_create", r#"{"title":"","content":"c"}"#),
            bad
        );
        assert_eq!(
            params_error("snippet_create", r#"{"title":"t","content":"c","id":1}"#),
            bad
        );
        // `snippets_create`: a list of 1 to 50 items, each as `snippet_create` wants it.
        let item = r#"{"title":"t","content":"c"}"#;
        let items51 = format!("[{}]", vec![item; 51].join(","));
        for params in [
            r"{}",
            r#"{"items":[]}"#,
            r#"{"items":[{"title":"t"}]}"#,
            r#"{"items":[{"title":"","content":"c"}]}"#,
            r#"{"items":[{"title":"t","content":"c","id":1}]}"#,
            r#"{"items":[{"title":"t","content":"c"}],"all":true}"#,
            &format!(r#"{{"items":{items51}}}"#),
        ] {
            assert_eq!(params_error("snippets_create", params), bad, "{params}");
        }
        assert_eq!(params_error("snippet_update", r#"{"id":1}"#), bad);
        assert_eq!(params_error("snippet_update", r#"{"title":"t"}"#), bad);
        assert_eq!(
            params_error("snippet_update", r#"{"id":1,"hotkey":"Ctrl+A"}"#),
            bad
        );
        assert_eq!(params_error("snippet_from_history", r#"{"id":1}"#), bad);
        assert_eq!(params_error("test_confirm", "{}"), bad);
        // And what is right reads: `limit` and `answers` may be left out.
        let ok = |method: &str, params: &str| {
            decode_request(
                format!(
                    r#"{{"v":1,"id":1,"client":{{"name":"t"}},"method":"{method}","params":{params}}}"#
                )
                .as_bytes(),
            )
            .map(|r| r.command)
        };
        assert_eq!(
            ok("snippets_list", "{}"),
            Ok(Command::SnippetsList(ListParams {
                folder: None,
                query: None,
                limit: crate::ai::DEFAULT_LIST_LIMIT,
                cursor: None
            }))
        );
        assert_eq!(
            ok("snippet_render", r#"{"id":3}"#),
            Ok(Command::SnippetRender {
                id: 3,
                answers: Answers::new()
            })
        );
        // Scopes come back each once, in the order of Settings.
        assert_eq!(
            ok(
                "test_approve",
                r#"{"scopes":["snippets:read","control","control"]}"#
            ),
            Ok(Command::TestApprove {
                scopes: vec![Scope::Control, Scope::SnippetsRead]
            })
        );
    }

    #[test]
    fn credentials_must_be_whole_and_plain() {
        let line = |auth: &str| {
            format!(
                r#"{{"v":1,"id":3,"client":{{"name":"t"}},"auth":{auth},"method":"ai_grants"}}"#
            )
        };
        let got = decode_request(line(r#"{"client_id":"c1","token":"abc"}"#).as_bytes()).unwrap();
        assert_eq!(
            got.credentials,
            Some(Credentials {
                client_id: "c1".into(),
                token: "abc".into()
            })
        );
        for bad in [
            r#"{"client_id":"c1"}"#,
            r#"{"client_id":"c1","token":""}"#,
            r#"{"client_id":"c 1","token":"x"}"#,
            r#""just a string""#,
        ] {
            assert_eq!(
                decode_request(line(bad).as_bytes()).map_err(|e| (e.id, e.code)),
                Err((Some(3), ErrorCode::BadRequest)),
                "{bad}"
            );
        }
        // `null` is no credentials at all.
        let none = decode_request(line("null").as_bytes()).unwrap();
        assert_eq!(none.credentials, None);
    }

    /// A request is read into its own types and never into a general JSON tree first: a big
    /// line of nothing but numbers in a field nobody reads is skipped as text.
    #[test]
    fn a_large_request_is_read_without_building_a_tree() {
        let filler = format!("[{}]", "1,".repeat(2_000_000) + "1");
        let line = format!(
            r#"{{"v":1,"id":9,"client":{{"name":"t"}},"method":"pause","filler":{filler}}}"#
        );
        assert_eq!(
            decode_request(line.as_bytes()).map(|r| r.command),
            Ok(Command::Pause)
        );
        // Too deep to be read at all: refused, not a stack overflow.
        let deep = format!(
            r#"{{"v":1,"id":9,"client":{{"name":"t"}},"method":"pause","params":{}{}}}"#,
            "[".repeat(5000),
            "]".repeat(5000)
        );
        assert!(decode_request(deep.as_bytes()).is_err());
    }
}
