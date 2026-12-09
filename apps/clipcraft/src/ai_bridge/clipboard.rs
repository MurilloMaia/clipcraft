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
//! * **Limits that protect the history.** Every item a tool adds pushes the oldest unpinned one
//!   out once the history is full, so a tool adds at most [`MAX_ADDS`] items in
//!   [`ADDS_WINDOW_SECS`] ([`limits`]); and it unpins only what it pinned itself in this run of
//!   ClipCraft, never a pin of the person's, which an unpin would expose to that trimming.
//! * **No oracle.** Whether text a tool gives was "kept" is decided by the app's capture rules
//!   before the history is looked at ([`left_out`]), so the answer never says whether a hidden
//!   item with that text is already there.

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

/// A tool adds at most this many items to the history in [`ADDS_WINDOW_SECS`]: with the default
/// history of 50 items, more would push the person's own copies out faster than they notice.
pub(crate) use clipcraft_bridge::clipboard::{ADDS_WINDOW_SECS, MAX_HISTORY_ADDS as MAX_ADDS};

/// What the clipboard tools did that a later call depends on; in memory only (not saved).
#[derive(Debug, Default)]
pub(crate) struct ToolMarks {
    /// Each item a tool asked to add to the history: (client id, when).
    adds: Vec<(String, u64)>,
    /// Each item a tool pinned: (client id, item id). It may unpin these, and only these.
    pins: Vec<(String, u64)>,
}

#[cfg(test)]
impl ToolMarks {
    pub(crate) fn adds_mut(&mut self) -> &mut Vec<(String, u64)> {
        &mut self.adds
    }
}

/// How many items `plan` asks to add to the history.
fn adds_of(plan: &Plan) -> usize {
    match plan {
        Plan::Copy {
            item: None, keep, ..
        } if *keep != KeepCopy::None => 1,
        Plan::QueueTexts { texts } => texts.len(),
        _ => 0,
    }
}

/// May the tool `who` (its client id) do `plan` now? The history-protecting limits; the data
/// rules are [`plan`]'s.
pub(crate) fn limits(s: &Store, who: &str, plan: &Plan, now: u64) -> Result<(), ErrorBody> {
    let adds = adds_of(plan);
    if adds > 0 {
        let recent = s
            .ai_marks
            .adds
            .iter()
            .filter(|(c, at)| c == who && at.saturating_add(ADDS_WINDOW_SECS) > now)
            .count();
        if recent + adds > MAX_ADDS {
            return Err(ErrorBody::new(
                ErrorCode::Busy,
                format!(
                    "This tool has added {recent} items to the history in the last {} minutes, and a tool adds at most {MAX_ADDS}. Wait a while, or use `keep: none`.",
                    ADDS_WINDOW_SECS / 60
                ),
            ));
        }
    }
    if let Plan::Pin {
        id, pinned: false, ..
    } = plan
    {
        let pinned_now = s.clips.iter().any(|c| c.id == *id && c.pinned);
        let its_own = s.ai_marks.pins.iter().any(|(c, p)| c == who && p == id);
        if pinned_now && !its_own {
            return Err(refuse(
                "A tool unpins only an item it pinned itself. Ask the person to unpin this one.",
            ));
        }
    }
    Ok(())
}

/// Note what `plan` did, once it was done: the items it added, and a pin it made or took away.
pub(crate) fn note(s: &mut Store, who: &str, plan: &Plan, pinned_changed: bool, now: u64) {
    let m = &mut s.ai_marks;
    m.adds
        .retain(|(_, at)| at.saturating_add(ADDS_WINDOW_SECS) > now);
    for _ in 0..adds_of(plan) {
        m.adds.push((who.to_string(), now));
    }
    match plan {
        Plan::Pin {
            id, pinned: true, ..
        } if pinned_changed => m.pins.push((who.to_string(), *id)),
        Plan::Pin {
            id, pinned: false, ..
        } => m.pins.retain(|(c, p)| !(c == who && p == id)),
        _ => {}
    }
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
    let who = who_of(store, caller)
        .ok_or_else(|| ErrorBody::new(ErrorCode::NotPaired, super::Refusal::NotPaired.message()))?;
    let s = store.lock_or_recover();
    check_not_held(&s)?;
    let p = plan(&s, command)?;
    limits(&s, &who.id, &p, now_secs())
}

/// Would ClipCraft's own capture rules leave `text` out of the history: empty, text copies off,
/// an "Ignore text matching" pattern, or a detected password or key while "Sensitive copies" is
/// "Don't save" (a saved secret's value is kept as its entry, as a copy of it is)? Decided before
/// the history is looked at, so what a tool is told never depends on whether a hidden item with
/// that text is there already.
fn left_out(s: &mut Store, text: &str) -> bool {
    text.trim().is_empty()
        || !s.settings.save_text
        || s.ignored_by_pattern(text)
        || (s.find_secret(text).is_none()
            && s.settings.sensitive_action == clipcraft_model::SensitiveAction::Ignore
            && s.sensitive_for(text).is_some())
}

/// The history item `text` is now: its own, or the entry of the saved secret it is the value of.
fn item_of(s: &Store, text: &str) -> Option<u64> {
    let hash = crate::store::hash_text(text);
    let by_text = s.clips.iter().find(|c| c.hash == hash).map(|c| c.id);
    by_text.or_else(|| {
        let sid = s.find_secret(text).map(|(i, _)| s.secrets[i].id)?;
        s.clips
            .iter()
            .find(|c| c.secret_id() == Some(sid))
            .map(|c| c.id)
    })
}

/// Keep a tool's `text` in the history as a copy (the capture rules are checked already), and
/// give the item it is now. Where it came from decides what a tool is told about it (#360, D7):
/// an item the copy makes is the tool's; and when the person's own item with that text is one a
/// kept snippet holds (withheld from tools), the copy does not land on it but makes an item of
/// its own, as it would in a world with no kept folder and no such item. Otherwise the person's
/// item would show up the moment a tool copied a guess at a kept text.
fn land(s: &mut Store, text: &str) -> Option<u64> {
    let hash = crate::store::hash_text(text);
    let persons = s
        .clips
        .iter()
        .find(|c| c.hash == hash && c.text().is_some())
        .map(|c| c.id)
        .filter(|id| !s.tool_texts.made_item(*id));
    let fresh = if persons.is_some() && super::withheld::Gate::new(s).is_kept(text) {
        s.add_text_apart(text.to_string())
    } else {
        let before = item_of(s, text);
        s.add_text_marked(text.to_string(), false);
        let now = item_of(s, text);
        now.filter(|id| before != Some(*id))
    };
    if let Some(id) = fresh {
        s.tool_texts.note_item(id);
        let live: std::collections::HashSet<u64> = s.clips.iter().map(|c| c.id).collect();
        s.tool_texts.forget_gone(|id| live.contains(&id));
        return Some(id);
    }
    item_of(s, text)
}

/// Keep what a copy put on the clipboard in the history, as `keep` says; true when it is there
/// as a result. "Pause saving" is respected: a paused ClipCraft keeps nothing new. Whether the
/// text was there before does not change the answer (see [`left_out`]).
pub(crate) fn keep_text(s: &mut Store, text: &str, keep: KeepCopy) -> bool {
    // The tool's own text, on the clipboard whatever `keep` says (#360): never withheld for
    // being a kept snippet's text, or the answer would confirm a guess at one.
    s.tool_texts.note(text);
    match keep {
        KeepCopy::None => false,
        KeepCopy::History => {
            if s.paused || left_out(s, text) {
                return false;
            }
            land(s, text).is_some()
        }
        KeepCopy::Temporary => {
            // As for a copied password: the clipboard is wiped after the temporary time,
            // whether or not the history keeps the item.
            if s.settings.clear_clipboard_on_expire {
                let at = now_secs() + u64::from(s.settings.sensitive_ttl_secs);
                s.clipboard_wipes.push((crate::store::hash_text(text), at));
            }
            // `add_temporary_text`'s own rules, checked first for the same reason.
            if s.paused
                || text.trim().is_empty()
                || !s.settings.save_text
                || s.ignored_by_pattern(text)
            {
                return false;
            }
            s.add_temporary_text(text.to_string());
            item_of(s, text).is_some()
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
        // A text the capture rules leave out is not queued, even if the history holds it
        // already: otherwise the answer would say whether a hidden item has that text.
        // The tool's own text (#360): never withheld for being a kept snippet's text.
        s.tool_texts.note(text);
        if left_out(s, text) {
            continue;
        }
        if let Some(id) = land(s, text)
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
        // A title the tool chose is its own text (#360): see `keep_text`.
        s.tool_texts.note(t);
        s.tool_texts.note_title(id, t.trim());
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
    let who = who_of(store, caller)
        .ok_or_else(|| ErrorBody::new(ErrorCode::NotPaired, super::Refusal::NotPaired.message()))?;
    let mut s = store.lock_or_recover();
    check_not_held(&s)?;
    let p = plan(&s, command)?;
    let now = now_secs();
    limits(&s, &who.id, &p, now)?;
    let mut changed = false;
    let reply = match &p {
        Plan::Copy { text, keep, item } => {
            let saved = item.is_some() || keep_text(&mut s, text, *keep);
            Reply::Copied {
                clipboard: false,
                saved,
            }
        }
        Plan::Queue { ids } => Reply::Queued {
            items: ids.len() as u64,
        },
        Plan::QueueTexts { texts } => {
            let ids = keep_all(&mut s, texts)?;
            Reply::Queued {
                items: ids.len() as u64,
            }
        }
        Plan::Pin { id, pinned, title } => {
            changed = pin(&mut s, *id, *pinned, title.as_deref());
            Reply::Pinned {
                id: *id,
                pinned: *pinned,
            }
        }
        Plan::Open { .. } => Reply::Done,
    };
    note(&mut s, &who.id, &p, changed, now);
    Ok(reply)
}
