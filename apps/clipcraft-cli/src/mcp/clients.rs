//! The tokens of the AI tools paired through `clipcraft-cli mcp`: `mcp-clients.json`, a small
//! file this program owns, in ClipCraft's data folder.
//!
//! Why there: the app only knows a hash of each token (it made the token at approval, and keeps
//! `Client::token_hash` in its settings, which this program must not read); the program that
//! proves itself with the token needs the token, so it keeps it. The data folder is the right
//! place because it is the one place that already is the person's alone (0700 on macOS and
//! Linux, the user's profile on Windows), because a token is only good for the ClipCraft whose
//! folder it is in (`CLIPCRAFT_DATA_DIR` isolates a test run completely, with no change to the
//! person's own folders), and because the program already needs that folder to find the socket.
//! The file is 0600, written whole through a temporary file, never read by the app, and left
//! out of its backups (they name the files they keep). Deleting it only makes the tools pair
//! again.
//!
//! A pairing that waits for the person's answer is kept here too (`pending`), so the next
//! session of the same tool picks it up instead of asking again.

use clipcraft_bridge::ai::Credentials;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The file in the data folder.
pub const FILE: &str = "mcp-clients.json";

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    /// Paired tools, by the name they gave.
    #[serde(default)]
    clients: BTreeMap<String, Paired>,
    /// Requests that wait for the person, by the name they gave.
    #[serde(default)]
    pending: BTreeMap<String, Pending>,
}

#[derive(Serialize, Deserialize)]
struct Paired {
    client_id: String,
    token: String,
}

/// A request that waits: its number, and the claim code only this program holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    pub request: u64,
    pub claim: String,
}

/// The file of one data folder.
#[derive(Clone, Debug)]
pub struct Clients {
    path: PathBuf,
}

impl Clients {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(FILE),
        }
    }

    /// What is in the file. A file that cannot be read is set aside (`.unreadable`) and counts
    /// as empty: the tools pair again, which costs one approval.
    fn load(&self) -> Stored {
        let Ok(bytes) = std::fs::read(&self.path) else {
            return Stored::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            let mut aside = self.path.clone().into_os_string();
            aside.push(".unreadable");
            let _ = std::fs::rename(&self.path, aside);
            Stored::default()
        })
    }

    fn store(&self, stored: &Stored) -> io::Result<()> {
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(&serde_json::to_vec_pretty(stored).map_err(io::Error::other)?)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, &self.path)
    }

    /// The credentials of the tool named `name`, if it was paired.
    pub fn get(&self, name: &str) -> Option<Credentials> {
        self.load().clients.remove(name).map(|p| Credentials {
            client_id: p.client_id,
            token: p.token,
        })
    }

    /// Keep the credentials of `name` (and forget its waiting request).
    pub fn save(&self, name: &str, creds: &Credentials) -> io::Result<()> {
        let mut s = self.load();
        s.pending.remove(name);
        s.clients.insert(
            name.to_string(),
            Paired {
                client_id: creds.client_id.clone(),
                token: creds.token.clone(),
            },
        );
        self.store(&s)
    }

    /// Forget the credentials of `name` (ClipCraft does not know them any more).
    pub fn forget(&self, name: &str) -> io::Result<()> {
        let mut s = self.load();
        if s.clients.remove(name).is_none() {
            return Ok(());
        }
        self.store(&s)
    }

    /// The request of `name` that waits for the person, if there is one.
    pub fn pending(&self, name: &str) -> Option<Pending> {
        self.load().pending.remove(name)
    }

    pub fn set_pending(&self, name: &str, pending: Pending) -> io::Result<()> {
        let mut s = self.load();
        s.pending.insert(name.to_string(), pending);
        self.store(&s)
    }

    pub fn clear_pending(&self, name: &str) -> io::Result<()> {
        let mut s = self.load();
        if s.pending.remove(name).is_none() {
            return Ok(());
        }
        self.store(&s)
    }
}

#[cfg(test)]
mod tests;
