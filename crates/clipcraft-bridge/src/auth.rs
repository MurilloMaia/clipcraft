//! The one place that decides whether a caller may do what it asks.
//!
//! Every request goes through [`Authorizer::authorize`] before it runs (`serve::respond`), and
//! nothing else decides. [`LocalUser`] is what the control commands (#233) use: they are always
//! allowed for the person who owns the socket, since only that person's programs can reach it.
//! The app's own authorizer (`apps/clipcraft/src/ai_bridge.rs`, #315) wraps it: a request that
//! carries [`Credentials`] is checked against the paired client's grants (scopes `control`,
//! `snippets:read`, `snippets:write`, `history:read`, `history:write`, `files`, `clipboard:write`, always / never / for a
//! limited time), and one that does not is the local user's.

use crate::ai::Credentials;
pub use crate::protocol::Scope;
use crate::protocol::{ClientInfo, Command};

/// How the request arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Transport {
    /// The user-only socket or named pipe of the data folder.
    LocalSocket,
}

/// Who is asking: what the caller declared, and how it got here.
#[derive(Clone, Copy, Debug)]
pub struct Caller<'a> {
    /// Self-declared: for a log and a sheet, not a proof.
    pub client: &'a ClientInfo,
    /// What a paired MCP client sends with every request. The authorizer checks it; the
    /// executor may read the client id from it only for a request that was allowed.
    pub credentials: Option<&'a Credentials>,
    pub transport: Transport,
}

/// The answer to "may this caller do this?".
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Decision {
    Allow,
    /// No, and the sentence the caller shows to its user.
    Deny(String),
    /// No: the credentials are not ones the app knows (the caller pairs again), with the sentence.
    Unpaired(String),
}

/// Decides, for every request, whether it runs. Must be quick and must not block on the
/// person: a decision that needs them is the executor's to ask for (`serve::Executor`).
pub trait Authorizer: Send + Sync {
    fn authorize(&self, caller: &Caller<'_>, command: &Command) -> Decision;
}

/// The control commands, for the local user (they send no credentials). `shutdown` is for test
/// runs only. The commands for paired MCP clients are not the local user's: they are refused
/// here, and answered by the app's authorizer.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalUser {
    /// This is a `--headless` run, where `shutdown` is how a test ends it.
    pub headless: bool,
}

impl Authorizer for LocalUser {
    fn authorize(&self, _caller: &Caller<'_>, command: &Command) -> Decision {
        match command {
            Command::Shutdown if !self.headless => {
                Decision::Deny("shutdown is only for test runs (--headless)".to_string())
            }
            Command::Pause
            | Command::Resume
            | Command::SkipNext
            | Command::Status
            | Command::Show
            | Command::Clear { .. }
            | Command::Copy { .. }
            | Command::Shutdown => Decision::Allow,
            Command::AiPair { .. }
            | Command::AiPairStatus { .. }
            | Command::AiGrants
            | Command::SnippetsList(_)
            | Command::SnippetGet { .. }
            | Command::SnippetRender { .. }
            | Command::HistorySearch(_)
            | Command::HistoryGet { .. }
            | Command::HistoryRecent
            | Command::SnippetCreate(_)
            | Command::SnippetsCreate(_)
            | Command::SnippetUpdate(_)
            | Command::SnippetFromHistory(_)
            | Command::SnippetDelete(_)
            | Command::SnippetsExport(_)
            | Command::SnippetsImport(_)
            | Command::SnippetsExportAsk(_)
            | Command::SnippetsImportAsk(_)
            | Command::AiFileMode(_)
            | Command::CleanupPlan(_)
            | Command::HistoryDelete(_)
            | Command::ClipboardCopy(_)
            | Command::QueueLoad(_)
            | Command::HistoryPin(_)
            | Command::SecretOpen(_)
            | Command::TestApprove { .. }
            | Command::TestConfirm { .. } => {
                Decision::Deny("this is for a paired AI tool".to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Keep;

    #[test]
    fn the_local_user_may_run_every_command_but_a_shutdown_outside_a_test_run() {
        let client = ClientInfo::new("t", None);
        let caller = Caller {
            client: &client,
            credentials: None,
            transport: Transport::LocalSocket,
        };
        let commands = [
            Command::Pause,
            Command::Resume,
            Command::SkipNext,
            Command::Status,
            Command::Show,
            Command::Clear { keep_pinned: true },
            Command::Copy {
                text: "x".into(),
                keep: Keep::Temporary,
            },
        ];
        for headless in [false, true] {
            let auth = LocalUser { headless };
            for c in &commands {
                assert_eq!(
                    auth.authorize(&caller, c),
                    Decision::Allow,
                    "{}",
                    c.method()
                );
            }
        }
        assert!(matches!(
            LocalUser { headless: false }.authorize(&caller, &Command::Shutdown),
            Decision::Deny(_)
        ));
        // What belongs to a paired AI tool is not the local user's, headless or not.
        for c in [
            Command::AiGrants,
            Command::SnippetGet { id: 1 },
            Command::HistoryRecent,
            Command::HistoryGet {
                id: 1,
                max_chars: 10,
            },
            Command::TestApprove { scopes: vec![] },
            Command::TestConfirm { allow: true },
            Command::SnippetsExport(crate::files::ExportParams { folder: None }),
            Command::HistoryDelete(crate::files::DeleteParams { ids: vec![1] }),
            Command::SnippetDelete(crate::write::SnippetDelete {
                ids: vec![1],
                folder: None,
            }),
            Command::SecretOpen(crate::clipboard::SecretOpen { name: "n".into() }),
            Command::HistoryPin(crate::clipboard::HistoryPin {
                id: 1,
                pinned: true,
                title: None,
            }),
            Command::QueueLoad(crate::clipboard::QueueLoad {
                ids: vec![1, 2],
                items: vec![],
            }),
            Command::ClipboardCopy(crate::clipboard::ClipboardCopy {
                text: Some("x".into()),
                clip_id: None,
                keep: None,
            }),
            Command::SnippetCreate(crate::write::SnippetCreate {
                title: "t".into(),
                content: "c".into(),
                folder: None,
                description: None,
                lang: None,
            }),
            Command::SnippetsCreate(crate::write::SnippetsCreate { items: Vec::new() }),
        ] {
            assert!(matches!(
                LocalUser { headless: true }.authorize(&caller, &c),
                Decision::Deny(_)
            ));
        }
        assert_eq!(
            LocalUser { headless: true }.authorize(&caller, &Command::Shutdown),
            Decision::Allow
        );
    }
}
