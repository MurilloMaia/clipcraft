//! What an AI tool may do with the clipboard and the history's pins (#318, docs/dev/mcp.md):
//! `clipboard_copy`, `queue_load`, `history_pin` and `secret_open`.
//!
//! * **Load, never paste.** These put text on the clipboard or load the paste queue; the person
//!   pastes. Nothing here, and nothing the window does for these commands (`ai_clipboard.rs`),
//!   presses the paste key, sends a key or types into another program: a test reads the source
//!   and follows the calls to prove it.
//! * **The history rule.** A history item is named only by an id that [`history::shareable`]
//!   accepts, the rule of `history_get`, so none of these is a way round what `history_get`
//!   withholds (hidden and temporary items, saved secrets, copies from excluded apps, text a
//!   detector flags, pictures and files): any other id is answered `not_found`, word for word
//!   like an id nobody has. Text the tool gives itself is its own, and goes on the clipboard as
//!   it is (hidden and control characters are refused).
//! * **A secret's value never comes here.** `secret_open` finds a saved secret by *name* (names
//!   are allowed, decision 7) and the window shows its entry; the value stays in the vault until
//!   the person asks for it in the window. This module never touches the vault, and the answer
//!   and the activity log hold no name and no id of the secret.
//! * **Checked twice.** [`plan`] works over `&Store` and is run on the connection's thread
//!   ([`prepare`], so a wrong request never wakes the window) and again under the lock where the
//!   change is made. During a practice tour these wait (`busy`), as the snippet writes do; and
//!   while the person's own paste queue runs, a tool cannot take the clipboard from it.

use super::history::shareable;
use super::writes::{check_not_held, who_of};
use super::{has_hidden, not_found};
use crate::store::{Store, now_secs};
use crate::sync::LockExt;
use clipcraft_bridge::auth::Caller;
use clipcraft_bridge::clipboard::KeepCopy;
use clipcraft_bridge::protocol::{Command, ErrorBody, ErrorCode, Reply};
use std::sync::Mutex;

fn bad(message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(ErrorCode::BadRequest, message)
}

fn refuse(message: &str) -> ErrorBody {
    ErrorBody::new(ErrorCode::Denied, message)
}

/// What a request comes to, once it has been checked against the data as it is now.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Plan {
    /// Put `text` on the clipboard. `item` is the history item it is the text of, if it came
    /// from one (already kept, so `keep` does not apply).
    Copy {
        text: String,
        keep: KeepCopy,
        item: Option<u64>,
    },
    /// Load the queue with these history items (all of them shareable), at least two.
    Queue { ids: Vec<u64> },
    /// Keep these texts in the history, then load the queue with them.
    QueueTexts { texts: Vec<String> },
    /// Pin or unpin an item; `title` names a new pin that has no title yet.
    Pin {
        id: u64,
        pinned: bool,
        title: Option<String>,
    },
    /// Show the entry of the saved secret with this id.
    Open { secret: u64 },
}

/// Check `command` against `s`. No change is made.
pub(crate) fn plan(s: &Store, command: &Command) -> Result<Plan, ErrorBody> {
    match command {
        Command::ClipboardCopy(p) => match (&p.text, p.clip_id) {
            (Some(text), None) => {
                if has_hidden(text) {
                    return Err(bad(
                        "`text` has hidden or control characters, which are not put on the clipboard",
                    ));
                }
                Ok(Plan::Copy {
                    text: text.clone(),
                    keep: p.keep.unwrap_or(KeepCopy::History),
                    item: None,
                })
            }
            (None, Some(id)) => {
                let (text, _) = shareable(s, id).ok_or_else(|| not_found("history item"))?;
                if text.chars().count() > clipcraft_bridge::clipboard::MAX_COPY_CHARS {
                    return Err(bad("that item is too long to put on the clipboard"));
                }
                Ok(Plan::Copy {
                    text: text.to_string(),
                    keep: KeepCopy::History,
                    item: Some(id),
                })
            }
            _ => Err(bad("give `text` or `clip_id`")),
        },
        Command::QueueLoad(p) if !p.ids.is_empty() => {
            let mut ids: Vec<u64> = Vec::with_capacity(p.ids.len());
            for id in &p.ids {
                shareable(s, *id).ok_or_else(|| not_found("history item"))?;
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
            if ids.len() < clipcraft_bridge::clipboard::MIN_QUEUE {
                return Err(bad("a paste queue has at least two different items"));
            }
            Ok(Plan::Queue { ids })
        }
        Command::QueueLoad(p) => {
            let mut texts: Vec<String> = Vec::with_capacity(p.items.len());
            for t in &p.items {
                if has_hidden(t) {
                    return Err(bad(
                        "an item has hidden or control characters, which are not put on the clipboard",
                    ));
                }
                if !texts.contains(t) {
                    texts.push(t.clone());
                }
            }
            if texts.len() < clipcraft_bridge::clipboard::MIN_QUEUE {
                return Err(bad("a paste queue has at least two different items"));
            }
            Ok(Plan::QueueTexts { texts })
        }
        Command::HistoryPin(p) => {
            // The same rule as `history_get`, and a pinned item's title is judged by it too.
            shareable(s, p.id).ok_or_else(|| not_found("history item"))?;
            if let Some(title) = &p.title {
                if has_hidden(title) {
                    return Err(bad("`title` has hidden or control characters"));
                }
                let has_one = s
                    .clips
                    .iter()
                    .find(|c| c.id == p.id)
                    .and_then(|c| c.name.as_deref())
                    .is_some_and(|n| !n.trim().is_empty() && n.trim() != title.trim());
                if has_one {
                    return Err(refuse(
                        "That item already has a title the person gave it, and a tool does not replace it. Pin it without a title.",
                    ));
                }
            }
            Ok(Plan::Pin {
                id: p.id,
                pinned: p.pinned,
                title: p.title.clone(),
            })
        }
        Command::SecretOpen(p) => {
            if has_hidden(&p.name) {
                return Err(bad("`name` has hidden or control characters"));
            }
            let want = p.name.trim().to_lowercase();
            let mut named = s
                .secrets
                .iter()
                .filter(|x| x.name.trim().to_lowercase() == want);
            let first = named.next().ok_or_else(|| not_found("secret"))?;
            if named.next().is_some() {
                return Err(bad(
                    "more than one secret has that name: ask the person which one",
                ));
            }
            Ok(Plan::Open { secret: first.id })
        }
        _ => Err(ErrorBody::new(
            ErrorCode::Unsupported,
            "not a clipboard tool",
        )),
    }
}

/// Step one, on the connection's thread: is the request fine as things are? Nothing is changed.
pub(crate) fn prepare(
    store: &Mutex<Store>,
    caller: &Caller<'_>,
    command: &Command,
) -> Result<(), ErrorBody> {
    who_of(store, caller)
        .ok_or_else(|| ErrorBody::new(ErrorCode::NotPaired, super::Refusal::NotPaired.message()))?;
    let s = store.lock_or_recover();
    check_not_held(&s)?;
    plan(&s, command).map(|_| ())
}

/// Keep what a copy put on the clipboard in the history, as `keep` says; true when it is there
/// as a result. "Pause saving" is respected: a paused ClipCraft keeps nothing new.
pub(crate) fn keep_text(s: &mut Store, text: &str, keep: KeepCopy) -> bool {
    match keep {
        KeepCopy::None => false,
        KeepCopy::History => !s.paused && s.add_text_marked(text.to_string(), false),
        KeepCopy::Temporary => {
            let saved = s.add_temporary_text(text.to_string());
            // As for a copied password: the clipboard is wiped after the temporary time,
            // whether or not the history keeps the item.
            if s.settings.clear_clipboard_on_expire {
                let at = now_secs() + u64::from(s.settings.sensitive_ttl_secs);
                s.clipboard_wipes.push((crate::store::hash_text(text), at));
            }
            saved
        }
    }
}

/// Keep `texts` in the history, as copies, and give the ids of the items they are now (a text
/// that is a saved secret's value is its entry; the same text twice is one item). An error when
/// ClipCraft is not saving copies, or fewer than two of them could be kept.
pub(crate) fn keep_all(s: &mut Store, texts: &[String]) -> Result<Vec<u64>, ErrorBody> {
    if s.paused || !s.settings.save_text {
        return Err(ErrorBody::new(
            ErrorCode::Failed,
            "ClipCraft is not saving copies right now (saving is paused, or text copies are turned off), so these texts cannot be queued. Ask the person.",
        ));
    }
    let mut ids: Vec<u64> = Vec::new();
    for text in texts {
        s.add_text_marked(text.clone(), false);
        let hash = crate::store::hash_text(text);
        let by_text = s.clips.iter().find(|c| c.hash == hash).map(|c| c.id);
        let id = by_text.or_else(|| {
            let sid = s.find_secret(text).map(|(i, _)| s.secrets[i].id)?;
            s.clips
                .iter()
                .find(|c| c.secret_id() == Some(sid))
                .map(|c| c.id)
        });
        if let Some(id) = id
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    if ids.len() < clipcraft_bridge::clipboard::MIN_QUEUE {
        return Err(ErrorBody::new(
            ErrorCode::Failed,
            "ClipCraft could not keep at least two of these texts in its history (a setting leaves such text out), so there is no queue.",
        ));
    }
    Ok(ids)
}

/// Pin or unpin item `id`, naming a new pin that has no title. True when something changed.
pub(crate) fn pin(s: &mut Store, id: u64, pinned: bool, title: Option<&str>) -> bool {
    let Some(c) = s.clips.iter_mut().find(|c| c.id == id) else {
        return false;
    };
    let mut changed = c.set_pinned(pinned);
    if pinned
        && let Some(t) = title
        && c.name.as_deref().is_none_or(|n| n.trim().is_empty())
    {
        c.name = Some(t.trim().to_string());
        changed = true;
    }
    if changed {
        s.touch();
    }
    changed
}

/// A whole request for a run with no window (`--headless`, and the tests). There is no
/// clipboard and no paste queue there: a copy is kept in the history as `keep` says and says the
/// clipboard was not touched, and a queue only checks and keeps its items. Pins are real.
pub(crate) fn run_without_window(
    store: &Mutex<Store>,
    caller: &Caller<'_>,
    command: &Command,
) -> Result<Reply, ErrorBody> {
    who_of(store, caller)
        .ok_or_else(|| ErrorBody::new(ErrorCode::NotPaired, super::Refusal::NotPaired.message()))?;
    let mut s = store.lock_or_recover();
    check_not_held(&s)?;
    match plan(&s, command)? {
        Plan::Copy { text, keep, item } => {
            let saved = item.is_some() || keep_text(&mut s, &text, keep);
            Ok(Reply::Copied {
                clipboard: false,
                saved,
            })
        }
        Plan::Queue { ids } => Ok(Reply::Queued {
            items: ids.len() as u64,
        }),
        Plan::QueueTexts { texts } => {
            let ids = keep_all(&mut s, &texts)?;
            Ok(Reply::Queued {
                items: ids.len() as u64,
            })
        }
        Plan::Pin { id, pinned, title } => {
            pin(&mut s, id, pinned, title.as_deref());
            Ok(Reply::Pinned { id, pinned })
        }
        Plan::Open { .. } => Ok(Reply::Done),
    }
}
