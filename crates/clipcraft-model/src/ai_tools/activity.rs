//! The activity log's entries (docs/dev/mcp.md decision 9): what an AI tool asked for, never what
//! it got. One entry holds the tool, the client, the time, how many items came back, their ids
//! and the search text the agent used; **never the content of an item**. Entries are kept 7
//! days. The app keeps them in `ai_activity.jsonl` in the data folder (one JSON object per line,
//! see `apps/clipcraft/src/ai_activity.rs`); this module is the form of a line and the rules.

use serde::{Deserialize, Serialize};

/// How long an entry is kept.
pub const RETENTION_SECS: u64 = 7 * 24 * 3_600;
/// The most ids one entry keeps (a list of 500 hits says "500 items" and names the first ones).
pub const MAX_IDS: usize = 50;
/// The longest search text kept, in characters.
pub const MAX_SEARCH_CHARS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// When the call was made (seconds since 1970).
    pub time: u64,
    /// The tool called (`history_search`, `snippet_get`, …).
    pub tool: String,
    /// The client's id ([`super::Client::id`]) and its name then, since it may be removed later.
    pub client_id: String,
    pub client: String,
    /// How many items the call returned or changed.
    #[serde(default)]
    pub count: u32,
    /// Their ids (history or snippet ids), the first [`MAX_IDS`].
    #[serde(default)]
    pub ids: Vec<u64>,
    /// The text the agent searched for, if the tool searches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    /// The call was refused (the grant said no): nothing was returned.
    #[serde(default, skip_serializing_if = "is_false")]
    pub refused: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Entry {
    /// An entry with its lists cut to what the log keeps.
    pub fn new(
        time: u64,
        tool: &str,
        client_id: &str,
        client: &str,
        count: u32,
        ids: &[u64],
        search: Option<&str>,
    ) -> Entry {
        Entry {
            time,
            tool: tool.to_string(),
            client_id: client_id.to_string(),
            client: client.to_string(),
            count,
            ids: ids.iter().copied().take(MAX_IDS).collect(),
            search: search
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().take(MAX_SEARCH_CHARS).collect()),
            refused: false,
        }
    }

    /// The file line: one JSON object without line breaks.
    pub fn to_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Still kept at `now`?
    pub fn is_recent(&self, now: u64) -> bool {
        now.saturating_sub(self.time) < RETENTION_SECS
    }
}

/// The entries in a file's bytes: a line that can't be read is skipped (the file is only the
/// log; nothing else depends on it).
pub fn parse(bytes: &[u8]) -> Vec<Entry> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|l| serde_json::from_str::<Entry>(l.trim()).ok())
        .collect()
}

/// The file for these entries.
pub fn to_file(entries: &[Entry]) -> String {
    entries.iter().map(|e| e.to_line() + "\n").collect()
}

/// `entries` without the ones older than the retention.
pub fn recent(entries: Vec<Entry>, now: u64) -> Vec<Entry> {
    entries.into_iter().filter(|e| e.is_recent(now)).collect()
}
