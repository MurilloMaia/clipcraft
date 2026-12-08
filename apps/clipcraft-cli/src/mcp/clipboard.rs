//! The clipboard tools (#318): `clipboard_copy`, `queue_load`, `history_pin` and `secret_open`.
//! They need the `clipboard:write` grant, except `history_pin`, which changes the history and so
//! needs `history:write` (#319); it and anything that names a history item by its id also need
//! `history:read`. The app decides that again on every call.
//!
//! None of them presses the paste key, sends a key or types into another program: ClipCraft only
//! *loads* the clipboard or the paste queue, and the person pastes. `secret_open` only asks
//! ClipCraft to show a saved secret's entry to the person; no tool here takes or returns a
//! secret's value, and the answers hold counts, ids and a few fixed words, never text.

use super::tools::{ArgsError, Spec, hints, invalid, parse, result, spec};
use clipcraft_bridge::clipboard::{ClipboardCopy, HistoryPin, KeepCopy, QueueLoad, SecretOpen};
use clipcraft_bridge::protocol::{Command, Reply, Scope};
use rmcp::model::{CallToolResult, JsonObject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Said in every answer: what these tools never do.
pub const NOT_PASTED: &str = "Nothing was pasted or typed: ClipCraft never presses a key for a tool. The person pastes it themselves.";

// ---------------------------------------------------------------------------- inputs

/// What `clipboard_copy` does besides putting the text on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// Also keep it in the history, as any copy is (the default).
    History,
    /// Keep it as a hidden temporary item and wipe the clipboard after the temporary time.
    Temporary,
    /// Do not keep it: the clipboard only.
    None,
}

/// `clipboard_copy`'s arguments: `text` or `clip_id`, one of them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClipboardCopyInput {
    /// The text to put on the clipboard, up to 50000 characters. Text with hidden or control
    /// characters is refused.
    #[schemars(length(min = 1, max = 50000))]
    pub text: Option<String>,
    /// Or the `id` of a history item (from `history_search`; needs the Read history grant).
    /// Only an item `history_get` would give you can be copied.
    pub clip_id: Option<u64>,
    /// With `text` only: `history` (default), `temporary` or `none`.
    pub keep: Option<Keep>,
}

/// `queue_load`'s arguments: `ids` or `items`, one of them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QueueLoadInput {
    /// 2 to 20 history item `id`s, in the order to paste them (needs the Read history grant).
    /// Only items `history_get` would give you can be queued.
    #[schemars(length(max = 20))]
    pub ids: Option<Vec<u64>>,
    /// Or 2 to 20 texts, in the order to paste them; ClipCraft keeps each in the history.
    #[schemars(length(max = 20))]
    pub items: Option<Vec<String>>,
}

/// `history_pin`'s arguments.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HistoryPinInput {
    /// The history item's `id` from `history_search`.
    pub id: u64,
    /// True to pin it, false to unpin it.
    pub pinned: bool,
    /// A title for a new pin, up to 100 characters. It never replaces a title the person gave.
    #[schemars(length(min = 1, max = 100))]
    pub title: Option<String>,
}

/// `secret_open`'s arguments.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SecretOpenInput {
    /// The name of a saved secret, as the person named it in ClipCraft.
    #[schemars(length(min = 1, max = 100))]
    pub name: String,
}

// ---------------------------------------------------------------------------- outputs

/// `clipboard_copy`'s result.
#[derive(Serialize, JsonSchema)]
pub struct ClipboardCopyOutput {
    /// The text is on the clipboard.
    pub copied: bool,
    /// ClipCraft also kept it in the history. False when `keep` was `none`, saving is paused or
    /// a setting leaves such text out.
    pub saved_in_history: bool,
    pub note: String,
}

/// `queue_load`'s result.
#[derive(Serialize, JsonSchema)]
pub struct QueueLoadOutput {
    /// How many items the paste queue holds. The first is on the clipboard now.
    pub items: u64,
    pub note: String,
}

/// `history_pin`'s result.
#[derive(Serialize, JsonSchema)]
pub struct HistoryPinOutput {
    pub id: u64,
    /// Whether the item is pinned now.
    pub pinned: bool,
}

/// `secret_open`'s result.
#[derive(Serialize, JsonSchema)]
pub struct SecretOpenOutput {
    /// ClipCraft showed the secret's entry to the person.
    pub opened: bool,
    pub note: String,
}

// ---------------------------------------------------------------------------- the catalogue

/// The clipboard tools, in the order `tools/list` gives them.
pub fn specs() -> Vec<Spec> {
    vec![
        spec::<ClipboardCopyInput, ClipboardCopyOutput>(
            "clipboard_copy",
            "Put text on the clipboard",
            "Put some text, or a history item you may read, on the person's clipboard. It replaces what the clipboard held (ClipCraft shows the person a notice that you did it). Nothing is pasted or typed: the person pastes it themselves. `keep` says whether ClipCraft also keeps a copy of `text` in its history (default), as a hidden temporary item, or not at all. Giving a `clip_id` also needs the Read history grant, and only an item `history_get` would give you can be copied. A tool adds at most 30 items to the history in 10 minutes (copies it keeps and queued texts together); `keep: none` does not count.",
            Scope::ClipboardWrite,
            hints(false, true, true),
        ),
        spec::<QueueLoadInput, QueueLoadOutput>(
            "queue_load",
            "Load the paste queue",
            "Load ClipCraft's paste queue with 2 to 20 history items (`ids`, which needs the Read history grant) or texts (`items`, which ClipCraft keeps in its history and count toward the limit of 30 added items in 10 minutes), in the order to paste them. The first goes on the clipboard and the person pastes each one in turn and moves on with their own shortcut. Nothing is pasted or typed by ClipCraft for you. It is refused while the person has a queue running.",
            Scope::ClipboardWrite,
            hints(false, false, false),
        ),
        spec::<HistoryPinInput, HistoryPinOutput>(
            "history_pin",
            "Pin or unpin a copied item",
            "Pin a history item (so it stays and shows in the person's pinned list) or unpin it, by its id from history_search. Only an item `history_get` would give you can be pinned; any other id is answered like one that does not exist. An optional title never replaces one the person gave. You can unpin only an item you pinned yourself since ClipCraft started, never one the person pinned. Needs both the Pin and delete history items and Read history grants.",
            Scope::HistoryWrite,
            hints(false, false, true),
        )
        .and(Scope::HistoryRead),
        spec::<SecretOpenInput, SecretOpenOutput>(
            "secret_open",
            "Show a secret to the person",
            "Ask ClipCraft to open one saved secret, by the name the person gave it, in its window so that the person can use it themselves. You never get the secret's value: it does not go through these tools, and ClipCraft keeps it hidden until the person chooses to show or copy it. Use it when you need a password or a key: say what you need, call this, and ask the person to continue.",
            Scope::ClipboardWrite,
            hints(false, false, true),
        ),
    ]
}

// ---------------------------------------------------------------------------- calls

/// The command of a clipboard tool call; None when `name` is not one of them.
pub fn command_for(name: &str, args: Option<JsonObject>) -> Option<Result<Command, ArgsError>> {
    match name {
        "clipboard_copy" => Some(copy_command(args)),
        "queue_load" => Some(queue_command(args)),
        "history_pin" => Some(pin_command(args)),
        "secret_open" => Some(open_command(args)),
        _ => None,
    }
}

fn copy_command(args: Option<JsonObject>) -> Result<Command, ArgsError> {
    let i: ClipboardCopyInput = parse(args)?;
    let p = ClipboardCopy {
        text: i.text,
        clip_id: i.clip_id,
        keep: i.keep.map(|k| match k {
            Keep::History => KeepCopy::History,
            Keep::Temporary => KeepCopy::Temporary,
            Keep::None => KeepCopy::None,
        }),
    };
    p.check().map_err(invalid)?;
    Ok(Command::ClipboardCopy(p))
}

fn queue_command(args: Option<JsonObject>) -> Result<Command, ArgsError> {
    let i: QueueLoadInput = parse(args)?;
    let p = QueueLoad {
        ids: i.ids.unwrap_or_default(),
        items: i.items.unwrap_or_default(),
    };
    p.check().map_err(invalid)?;
    Ok(Command::QueueLoad(p))
}

fn pin_command(args: Option<JsonObject>) -> Result<Command, ArgsError> {
    let i: HistoryPinInput = parse(args)?;
    let p = HistoryPin {
        id: i.id,
        pinned: i.pinned,
        title: i.title,
    };
    p.check().map_err(invalid)?;
    Ok(Command::HistoryPin(p))
}

fn open_command(args: Option<JsonObject>) -> Result<Command, ArgsError> {
    let i: SecretOpenInput = parse(args)?;
    let p = SecretOpen { name: i.name };
    p.check().map_err(invalid)?;
    Ok(Command::SecretOpen(p))
}

/// The tool result for the app's answer to one of these tools; None when it is not one this tool
/// gets.
pub fn output(name: &str, reply: Reply) -> Option<CallToolResult> {
    match (name, reply) {
        ("clipboard_copy", Reply::Copied { clipboard, saved }) => result(
            &ClipboardCopyOutput {
                copied: clipboard,
                saved_in_history: saved,
                note: NOT_PASTED.to_string(),
            },
            false,
        ),
        ("queue_load", Reply::Queued { items }) => result(
            &QueueLoadOutput {
                items,
                note: NOT_PASTED.to_string(),
            },
            false,
        ),
        ("history_pin", Reply::Pinned { id, pinned }) => {
            result(&HistoryPinOutput { id, pinned }, false)
        }
        ("secret_open", Reply::Done) => result(
            &SecretOpenOutput {
                opened: true,
                note: "ClipCraft showed that secret to the person. Its value is not available to you: ask the person to continue.".to_string(),
            },
            false,
        ),
        _ => None,
    }
}
