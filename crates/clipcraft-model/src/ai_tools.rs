//! Settings → AI tools (MCP), the part that is plain data (#314, docs/dev/mcp.md decisions 1, 7, 9
//! and 12): whether AI tools may connect at all, which clients are paired, what each may do
//! (a [`Grant`] per [`Scope`]: always, never, or until a time), the queue of pairing requests
//! waiting for the person's answer, and the activity log's entries.
//!
//! Nothing here opens a socket or draws a window. The bridge that will answer an agent's call
//! asks [`AiTools::decide`] (or [`Client::allowed`]) and must do what it says; the Settings
//! section edits the same values. `settings.json` carries [`AiTools`] (only once it differs
//! from the default, so a file written before this feature is written back unchanged); the
//! activity log is a file of its own (`ai_activity.jsonl`, see [`activity`]), never part of
//! `history.db`, a backup or an export.
//!
//! Failing closed is the rule for everything read from a file: a value this build can't read
//! (a grant, a scope or a client of a later version) never grants anything.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod activity;
mod pairing;

pub use pairing::{
    ClaimStatus, MAX_PENDING, PENDING_TTL_SECS, PairingError, PairingOutcome, PairingQueue,
    PairingRequest, PairingStatus, TOKEN_TTL_SECS,
};

/// What a client can be allowed to do. The names are the scopes of docs/dev/mcp.md.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Scope {
    /// Status, pause and resume.
    #[serde(rename = "control")]
    Control,
    /// Find, read and fill snippets (the names of secrets, never their values).
    #[serde(rename = "snippets:read")]
    SnippetsRead,
    /// Save and change snippets.
    #[serde(rename = "snippets:write")]
    SnippetsWrite,
    /// Search and read the clipboard history.
    #[serde(rename = "history:read")]
    HistoryRead,
    /// Put text on the clipboard or in the paste queue.
    #[serde(rename = "clipboard:write")]
    ClipboardWrite,
    /// Pin and unpin history items, and delete them (each deletion asks the person, and Undo
    /// brings it back).
    #[serde(rename = "history:write")]
    HistoryWrite,
    /// Export snippets to a file and import them from one, only inside the folders the AI
    /// tool was started with (#319).
    #[serde(rename = "files")]
    Files,
}

impl Scope {
    /// Every scope, in the order Settings shows them.
    pub const ALL: [Scope; 7] = [
        Scope::Control,
        Scope::SnippetsRead,
        Scope::SnippetsWrite,
        Scope::HistoryRead,
        Scope::ClipboardWrite,
        Scope::HistoryWrite,
        Scope::Files,
    ];

    /// The scope's name in files and in the protocol (`snippets:read`).
    pub fn id(self) -> &'static str {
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

    /// The scope named `id`, if there is one.
    pub fn from_id(id: &str) -> Option<Scope> {
        Scope::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// The lengths "For a limited time" offers (decision 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limited {
    Hour,
    Day,
    Week,
}

impl Limited {
    pub const ALL: [Limited; 3] = [Limited::Hour, Limited::Day, Limited::Week];

    pub fn secs(self) -> u64 {
        match self {
            Limited::Hour => 3_600,
            Limited::Day => 86_400,
            Limited::Week => 604_800,
        }
    }
}

/// What one client may do with one scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Grant {
    /// Until the person changes it.
    Always,
    /// No. This is also what a scope with no entry means.
    Never,
    /// Until this moment (seconds since 1970); after it the grant counts as [`Grant::Never`].
    Until(u64),
}

impl Grant {
    /// "For a limited time": `length` from `now`.
    pub fn limited(now: jiff::Timestamp, length: Limited) -> Grant {
        Grant::Until(
            u64::try_from(now.as_second())
                .unwrap_or(0)
                .saturating_add(length.secs()),
        )
    }

    /// Does this grant allow the scope at `now`?
    pub fn is_open(self, now: jiff::Timestamp) -> bool {
        match self {
            Grant::Always => true,
            Grant::Never => false,
            Grant::Until(t) => i64::try_from(t).is_ok_and(|t| now.as_second() < t),
        }
    }

    /// Seconds left of a time-limited grant (None for the others, and for one that ran out).
    pub fn remaining_secs(self, now: jiff::Timestamp) -> Option<u64> {
        match self {
            Grant::Until(t) => u64::try_from(now.as_second())
                .ok()
                .and_then(|n| t.checked_sub(n))
                .filter(|left| *left > 0),
            _ => None,
        }
    }
}

/// A grant as a file holds it: `"always"`, `"never"` or `{"until": 1795555000}`. Anything else
/// (a grant a later version added) reads as `never`: a value this build can't read grants nothing.
impl<'de> Deserialize<'de> for Grant {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(match &v {
            serde_json::Value::String(s) if s == "always" => Grant::Always,
            serde_json::Value::Object(o) if o.len() == 1 => o
                .get("until")
                .and_then(serde_json::Value::as_u64)
                .map_or(Grant::Never, Grant::Until),
            _ => Grant::Never,
        })
    }
}

/// Why a call is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// "AI tools" is off in Settings.
    Off,
    /// No such paired client (never paired, or removed).
    NotPaired,
    /// The scope is Never, or has no grant.
    Never,
    /// A time-limited grant that ran out.
    Expired,
}

/// The answer to "may this client do this?".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allowed,
    Denied(Denied),
}

impl Decision {
    pub fn is_allowed(self) -> bool {
        self == Decision::Allowed
    }
}

/// A paired client: an agent host that connects through `clipcraft-cli mcp`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Client {
    /// ClipCraft's own name for it (`c1`, `c2`, …), never reused after the client is removed.
    pub id: String,
    /// What the client called itself when it asked to pair. Shown, never trusted.
    pub name: String,
    /// When it was approved (seconds since 1970).
    pub paired_at: u64,
    /// What it may do, by scope name ([`Scope::id`]). A scope with no entry is Never. Names this
    /// build doesn't know are kept as they are and never allow anything.
    #[serde(default, deserialize_with = "lenient_grants")]
    pub grants: BTreeMap<String, Grant>,
    /// SHA-256 of the token the client proves itself with (#315), in lowercase hex. The token
    /// itself is made at approval, handed to the program that asked and never kept here. A
    /// client with none (paired before the bridge existed, or a file written by hand) can't
    /// prove itself, so it can do nothing. Removing the client removes the hash: that is how
    /// a client is revoked.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub token_hash: String,
}

impl Client {
    /// The grant for `scope` (Never when there is none).
    pub fn grant(&self, scope: Scope) -> Grant {
        self.grants.get(scope.id()).copied().unwrap_or(Grant::Never)
    }

    pub fn set_grant(&mut self, scope: Scope, grant: Grant) {
        self.grants.insert(scope.id().to_string(), grant);
    }

    /// May this client use `scope` at `now`? (The switch in Settings and whether the client
    /// exists are [`AiTools::decide`]'s.)
    pub fn allowed(&self, scope: Scope, now: jiff::Timestamp) -> Decision {
        match self.grant(scope) {
            g if g.is_open(now) => Decision::Allowed,
            Grant::Until(_) => Decision::Denied(Denied::Expired),
            _ => Decision::Denied(Denied::Never),
        }
    }
}

/// A `grants` object read one entry at a time, so one bad value is Never and not a lost file.
fn lenient_grants<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, Grant>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let Some(o) = v.as_object() else {
        return Ok(BTreeMap::new());
    };
    Ok(o.iter()
        .map(|(k, v)| {
            (
                k.clone(),
                serde_json::from_value(v.clone()).unwrap_or(Grant::Never),
            )
        })
        .collect())
}

/// The clients read one at a time: one that can't be read is left out (it grants nothing).
fn lenient_clients<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Client>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let Some(a) = v.as_array() else {
        return Ok(Vec::new());
    };
    Ok(a.iter()
        .filter_map(|c| serde_json::from_value::<Client>(c.clone()).ok())
        .collect())
}

/// `settings.json`'s `ai_tools`: off until the person turns it on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiTools {
    /// The switch. Off: nothing is allowed to anyone, whatever the grants say.
    pub enabled: bool,
    #[serde(deserialize_with = "lenient_clients")]
    pub clients: Vec<Client>,
    /// The number the next client's id is made from.
    pub next_client: u64,
}

/// `AiTools` as a `settings.json` field is read leniently: a value that is not an object reads
/// as the default (off, nobody paired).
pub fn lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AiTools, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(if v.is_object() {
        serde_json::from_value(v).unwrap_or_default()
    } else {
        AiTools::default()
    })
}

impl AiTools {
    /// Still what a settings file from before this feature gives (so it is left out when written).
    pub fn is_default(&self) -> bool {
        *self == AiTools::default()
    }

    pub fn client(&self, id: &str) -> Option<&Client> {
        self.clients.iter().find(|c| c.id == id)
    }

    /// The one question the bridge asks before it does anything for a client.
    pub fn decide(&self, client_id: &str, scope: Scope, now: jiff::Timestamp) -> Decision {
        if !self.enabled {
            return Decision::Denied(Denied::Off);
        }
        match self.client(client_id) {
            None => Decision::Denied(Denied::NotPaired),
            Some(c) => c.allowed(scope, now),
        }
    }

    /// Add a client with these grants; returns its id.
    pub fn add_client(
        &mut self,
        name: &str,
        grants: &[(Scope, Grant)],
        now: jiff::Timestamp,
    ) -> String {
        let taken = |n: u64| self.clients.iter().any(|c| c.id == format!("c{n}"));
        let mut n = self.next_client.max(1);
        while taken(n) {
            n += 1;
        }
        self.next_client = n + 1;
        let mut client = Client {
            id: format!("c{n}"),
            name: name.trim().to_string(),
            paired_at: u64::try_from(now.as_second()).unwrap_or(0),
            grants: BTreeMap::new(),
            token_hash: String::new(),
        };
        for (s, g) in grants {
            client.set_grant(*s, *g);
        }
        let id = client.id.clone();
        self.clients.push(client);
        id
    }

    /// Remove a client (its pairing ends; asking again starts from a request). True if it was there.
    pub fn remove_client(&mut self, id: &str) -> bool {
        let before = self.clients.len();
        self.clients.retain(|c| c.id != id);
        self.clients.len() != before
    }
}

#[cfg(test)]
mod tests;
