//! The one place that decides whether a caller may do what it asks.
//!
//! Every request goes through [`Authorizer::authorize`] before it runs (`serve::respond`), and
//! nothing else decides. [`LocalUser`] is what the control commands (#233) use: they are always
//! allowed for the person who owns the socket, since only that person's programs can reach it.
//! The MCP phases (#314, #315) replace it with an authorizer that looks up the caller's grants
//! (scopes `control`, `snippets:read`, `snippets:write`, `history:read`, `clipboard:write`,
//! per client, always / never / for a limited time) and may ask the person in the app first.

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
    pub transport: Transport,
}

/// The answer to "may this caller do this?".
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Decision {
    Allow,
    /// No, and the sentence the caller shows to its user.
    Deny(String),
}

/// Decides, for every request, whether it runs. Must be quick and must not block on the
/// person: a decision that needs them is the executor's to ask for (`serve::Executor`).
pub trait Authorizer: Send + Sync {
    fn authorize(&self, caller: &Caller<'_>, command: &Command) -> Decision;
}

/// The control commands, for the local user. `shutdown` is for test runs only.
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
            _ => Decision::Allow,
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
        assert_eq!(
            LocalUser { headless: true }.authorize(&caller, &Command::Shutdown),
            Decision::Allow
        );
    }
}
