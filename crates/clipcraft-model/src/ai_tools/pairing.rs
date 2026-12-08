//! The queue of pairing requests waiting for the person's answer (#314).
//!
//! The bridge calls [`PairingQueue::request`] when an agent host asks to connect; Settings → AI
//! tools lists what is [pending](PairingQueue::pending); the person approves it with the grants
//! they choose or denies it; the bridge reads the answer with [`PairingQueue::status`]. A request
//! the person doesn't answer is dropped after [`PENDING_TTL_SECS`], and only [`MAX_PENDING`]
//! wait at once, so a program that keeps asking can't fill the screen.

use super::{AiTools, Grant, Scope};

/// How long a request waits for an answer.
pub const PENDING_TTL_SECS: u64 = 600;
/// How many requests wait at once.
pub const MAX_PENDING: usize = 5;
/// How many answers are kept for the bridge to read.
const KEEP_OUTCOMES: usize = 16;
/// The longest client name shown (what the client sent is cut to this).
const MAX_NAME_CHARS: usize = 64;

/// A client asking to pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairingRequest {
    pub id: u64,
    /// What the client calls itself (cut to 64 characters, control characters removed).
    pub client_name: String,
    /// What it asks for, once each, in [`Scope::ALL`] order.
    pub scopes: Vec<Scope>,
    /// When it asked (seconds since 1970).
    pub requested_at: u64,
}

/// How a request ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairingOutcome {
    /// Approved: the client's id in [`AiTools::clients`].
    Approved {
        client_id: String,
    },
    Denied,
    /// Nobody answered in time.
    Expired,
}

/// Where a request is, for the bridge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairingStatus {
    Pending,
    Done(PairingOutcome),
    /// Never asked, or the answer was read long ago.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PairingError {
    #[error("AI tools are switched off")]
    Off,
    #[error("too many pairing requests are waiting")]
    Full,
    #[error("the client has no name")]
    NoName,
}

#[derive(Clone, Debug, Default)]
pub struct PairingQueue {
    next: u64,
    pending: Vec<PairingRequest>,
    done: Vec<(u64, PairingOutcome)>,
}

impl PairingQueue {
    /// A client asks to pair. Returns the request's id; asking again with the same name while
    /// that request waits returns the same id (its scopes are merged). Refused while AI tools
    /// are off: nothing is shown for a switch the person left off.
    pub fn request(
        &mut self,
        ai: &AiTools,
        client_name: &str,
        scopes: &[Scope],
        now: u64,
    ) -> Result<u64, PairingError> {
        if !ai.enabled {
            return Err(PairingError::Off);
        }
        self.expire(now);
        let name: String = client_name
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME_CHARS)
            .collect();
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(PairingError::NoName);
        }
        let wanted: Vec<Scope> = Scope::ALL
            .into_iter()
            .filter(|s| scopes.contains(s))
            .collect();
        if let Some(p) = self.pending.iter_mut().find(|p| p.client_name == name) {
            p.scopes = Scope::ALL
                .into_iter()
                .filter(|s| p.scopes.contains(s) || wanted.contains(s))
                .collect();
            return Ok(p.id);
        }
        if self.pending.len() >= MAX_PENDING {
            return Err(PairingError::Full);
        }
        self.next += 1;
        self.pending.push(PairingRequest {
            id: self.next,
            client_name: name,
            scopes: wanted,
            requested_at: now,
        });
        Ok(self.next)
    }

    /// The requests waiting, oldest first.
    pub fn pending(&self) -> &[PairingRequest] {
        &self.pending
    }

    /// Approve request `id` with `grants`: the client is added to `ai` and its id returned. None
    /// when there is no such request (answered, expired) or AI tools were switched off since.
    pub fn approve(
        &mut self,
        ai: &mut AiTools,
        id: u64,
        grants: &[(Scope, Grant)],
        now: jiff::Timestamp,
    ) -> Option<String> {
        let at = self.pending.iter().position(|p| p.id == id)?;
        if !ai.enabled {
            return None;
        }
        let req = self.pending.remove(at);
        let client_id = ai.add_client(&req.client_name, grants, now);
        self.finish(
            id,
            PairingOutcome::Approved {
                client_id: client_id.clone(),
            },
        );
        Some(client_id)
    }

    /// Deny request `id`. True if it was waiting.
    pub fn deny(&mut self, id: u64) -> bool {
        let Some(at) = self.pending.iter().position(|p| p.id == id) else {
            return false;
        };
        self.pending.remove(at);
        self.finish(id, PairingOutcome::Denied);
        true
    }

    /// Drop what waited too long (it is answered as expired), and everything while AI tools are
    /// off. Returns true if anything was dropped.
    pub fn expire(&mut self, now: u64) -> bool {
        let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|p| now.saturating_sub(p.requested_at) < PENDING_TTL_SECS);
        self.pending = keep;
        for p in &gone {
            self.finish(p.id, PairingOutcome::Expired);
        }
        !gone.is_empty()
    }

    /// Switching AI tools off ends every waiting request.
    pub fn clear(&mut self) {
        for p in std::mem::take(&mut self.pending) {
            self.finish(p.id, PairingOutcome::Denied);
        }
    }

    /// Where request `id` is.
    pub fn status(&self, id: u64) -> PairingStatus {
        if self.pending.iter().any(|p| p.id == id) {
            return PairingStatus::Pending;
        }
        match self.done.iter().find(|(i, _)| *i == id) {
            Some((_, o)) => PairingStatus::Done(o.clone()),
            None => PairingStatus::Unknown,
        }
    }

    fn finish(&mut self, id: u64, outcome: PairingOutcome) {
        self.done.push((id, outcome));
        let extra = self.done.len().saturating_sub(KEEP_OUTCOMES);
        self.done.drain(..extra);
    }
}
