//! The messages: [`Request`] (a [`Command`] from a [`ClientInfo`]) and [`Response`] (a [`Reply`]
//! or an [`ErrorBody`]), and how they are written to and read from one line of JSON.
//!
//! Reading is strict about what a request must have (`v`, `id`, `client`, `method`) and about
//! the parameters of a method (an unknown parameter is an error, so a typo is never taken for
//! the default), and lenient about the rest (a field it does not know at the top level is
//! ignored, so a later version can add one).

use serde::{Deserialize, Serialize};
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
    /// A short name: `clipcraft-cli`, later the name an MCP client gave.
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
}

/// What a command needs the caller to be allowed to do (docs/dev/mcp.md, "Scopes").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    /// Pause, resume, skip, status, show, clear.
    Control,
    /// Put text on the clipboard.
    ClipboardWrite,
}

impl Scope {
    /// The name in grants and logs.
    pub fn name(self) -> &'static str {
        match self {
            Scope::Control => "control",
            Scope::ClipboardWrite => "clipboard:write",
        }
    }
}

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
        }
    }

    /// What this command needs.
    pub fn scope(&self) -> Scope {
        match self {
            Command::Copy { .. } => Scope::ClipboardWrite,
            _ => Scope::Control,
        }
    }

    /// The `params` of the wire.
    pub fn params(&self) -> Value {
        match self {
            Command::Clear { keep_pinned } => json!({ "keep_pinned": keep_pinned }),
            Command::Copy { text, keep } => json!({ "text": text, "keep": keep }),
            _ => json!({}),
        }
    }

    /// The command a `method` and its `params` name. A method that takes no parameters accepts
    /// none (`null` or `{}`).
    fn from_wire(method: &str, params: Value) -> Result<Self, (ErrorCode, String)> {
        let none = |params: &Value, command: Command| match params {
            Value::Null => Ok(command),
            Value::Object(m) if m.is_empty() => Ok(command),
            _ => Err((
                ErrorCode::BadRequest,
                format!("`{method}` takes no parameters"),
            )),
        };
        let bad = |e: serde_json::Error| (ErrorCode::BadRequest, format!("`{method}`: {e}"));
        match method {
            "pause" => none(&params, Command::Pause),
            "resume" => none(&params, Command::Resume),
            "skip_next" => none(&params, Command::SkipNext),
            "status" => none(&params, Command::Status),
            "show" => none(&params, Command::Show),
            "shutdown" => none(&params, Command::Shutdown),
            "clear" => {
                let p: ClearParams = serde_json::from_value(params).map_err(bad)?;
                Ok(Command::Clear {
                    keep_pinned: p.keep_pinned,
                })
            }
            "copy" => {
                let p: CopyParams = serde_json::from_value(params).map_err(bad)?;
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
            _ => Err((ErrorCode::UnknownMethod, "unknown method".to_string())),
        }
    }
}

/// A request: one command, from one caller, with the caller's number for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: u64,
    pub client: ClientInfo,
    pub command: Command,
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
    /// Snippets, in all folders.
    pub snippets: u64,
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

#[derive(Serialize, Deserialize)]
struct WireRequest {
    v: u32,
    id: u64,
    client: ClientInfo,
    method: String,
    #[serde(default)]
    params: Value,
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
    let wire = WireRequest {
        v: PROTOCOL_VERSION,
        id: request.id,
        client: request.client.clone(),
        method: request.command.method().to_string(),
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
    let value: Value = serde_json::from_slice(line)
        .map_err(|_| RequestError::new(None, ErrorCode::BadRequest, "not a JSON message"))?;
    let Value::Object(mut obj) = value else {
        return Err(RequestError::new(
            None,
            ErrorCode::BadRequest,
            "a request is a JSON object",
        ));
    };
    let id = obj.get("id").and_then(Value::as_u64);
    let bad = |message: &str| RequestError::new(id, ErrorCode::BadRequest, message);
    let Some(id) = id else {
        return Err(bad("`id` must be a non-negative whole number"));
    };
    match obj.get("v").and_then(Value::as_u64) {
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
    let client: ClientInfo = obj
        .remove("client")
        .and_then(|c| serde_json::from_value(c).ok())
        .filter(ClientInfo::is_valid)
        .ok_or_else(|| {
            bad("`client` needs a `name` (1 to 64 characters, no control characters)")
        })?;
    let Some(Value::String(method)) = obj.remove("method") else {
        return Err(bad("`method` must be a string"));
    };
    let params = obj.remove("params").unwrap_or(Value::Null);
    let command = Command::from_wire(&method, params)
        .map_err(|(code, message)| RequestError::new(Some(id), code, message))?;
    Ok(Request {
        id,
        client,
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
        ]
    }

    #[test]
    fn every_command_survives_the_wire() {
        for (i, command) in every_command().into_iter().enumerate() {
            let request = Request {
                id: i as u64,
                client: client(),
                command,
            };
            let line = encode_request(&request);
            assert!(!line.contains(&b'\n'), "a frame is one line");
            assert_eq!(decode_request(&line), Ok(request));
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
            }),
            Reply::Cleared { removed: 9 },
            Reply::Copied {
                clipboard: true,
                saved: false,
            },
            Reply::Bye,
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
        let line = encode_request(&Request {
            id: 7,
            client: ClientInfo::new("clipcraft-cli", Some("0.13.0")),
            command: Command::Clear { keep_pinned: true },
        });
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
            encode_request(&Request {
                id: 1,
                client: client(),
                command: Command::Copy {
                    text: "a".repeat(n),
                    keep: Keep::Temporary,
                },
            })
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
            let want = if matches!(c, Command::Copy { .. }) {
                Scope::ClipboardWrite
            } else {
                Scope::Control
            };
            assert_eq!(c.scope(), want, "{}", c.method());
        }
        assert_eq!(Scope::Control.name(), "control");
        assert_eq!(Scope::ClipboardWrite.name(), "clipboard:write");
    }
}
