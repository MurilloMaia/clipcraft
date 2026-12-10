//! `--headless`: a test-only run of the app (docs/dev/mcp.md decision 11, docs/dev/testing.md).
//!
//! It has no window, no clipboard watcher, no tray, no hotkeys and no system vault (the secrets
//! are in memory), and it never saves: it loads the data in `CLIPCRAFT_DATA_DIR`, serves the
//! control channel on it (`control.rs`) and waits. A test starts it, drives it with
//! `clipcraft-cli`, and ends it with a `shutdown` request, which only a headless run accepts
//! (`clipcraft_bridge::auth::LocalUser`), or lets its timeout end it.
//!
//! The guard (`guard.rs`) refuses it without `CLIPCRAFT_DATA_DIR`, or on the real data folder,
//! in every build, before anything here runs. It never touches the real clipboard: a `copy`
//! only keeps its temporary item, and says so (`clipboard: false`).
//!
//! Exit status: 0 told to stop, 1 the channel could not be made, 3 the timeout ended it.

use crate::ai_bridge;
use crate::control::{self, ListenError, ops};
use crate::store::Store;
use clipcraft_bridge::auth::Caller;
use clipcraft_bridge::protocol::{Command, ErrorBody, Keep, Reply};
use clipcraft_bridge::serve::Executor;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a headless run lasts when no one ends it, in seconds.
const DEFAULT_TIMEOUT_SECS: u64 = 60;
/// The longest a run may be asked to last.
const MAX_TIMEOUT_SECS: u64 = 600;
/// After a `shutdown` the run waits a moment so the answer reaches the caller.
const FAREWELL: Duration = Duration::from_millis(300);

/// The store commands of the app, and the others without a window: `show` says it is done, and
/// `copy` keeps the temporary item without touching the clipboard.
pub(crate) struct HeadlessExecutor {
    pub(crate) store: Arc<Mutex<Store>>,
    pub(crate) done: Arc<AtomicBool>,
}

impl Executor for HeadlessExecutor {
    fn execute(&self, caller: &Caller<'_>, command: Command) -> Result<Reply, ErrorBody> {
        // The MCP commands first. Here `test_approve` works (the authorizer lets it through
        // only in this run), and `{clipboard}` is never filled: there is no clipboard.
        if let Some(result) = ai_bridge::handle(&self.store, caller, &command, true) {
            return result;
        }
        match command {
            Command::Pause => Ok(ops::set_paused(&self.store, true)),
            Command::Resume => Ok(ops::set_paused(&self.store, false)),
            Command::SkipNext => Ok(ops::skip_next(&self.store)),
            Command::Status => Ok(ops::status(&self.store, caller.credentials.is_some())),
            Command::Show => Ok(Reply::Done),
            Command::Clear { keep_pinned } => ops::clear(&self.store, keep_pinned),
            Command::Copy {
                text,
                keep: Keep::Temporary,
            } => Ok(Reply::Copied {
                clipboard: false,
                saved: ops::keep_temporary(&self.store, &text),
            }),
            Command::Shutdown => {
                self.done.store(true, Ordering::SeqCst);
                Ok(Reply::Bye)
            }
            // `ai_bridge::handle` answered these above.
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
            | Command::TestConfirm { .. } => Err(ops::unsupported("not for this run")),
        }
    }
}

/// Run until told to stop; the exit status. `timeout_secs`: `--headless-timeout`.
pub(crate) fn run(timeout_secs: Option<u64>) -> i32 {
    // The guard has checked this before `main` got here.
    let Some(dir) = std::env::var_os("CLIPCRAFT_DATA_DIR").map(PathBuf::from) else {
        eprintln!("ClipCraft: --headless needs CLIPCRAFT_DATA_DIR");
        return 1;
    };
    let mut store = Store::load_from(Some(dir.clone()));
    // Never the system's vault: a test must not reach the keychain.
    store.vault = crate::secrets::Vault::memory(HashMap::new());
    let store = Arc::new(Mutex::new(store));
    let done = Arc::new(AtomicBool::new(false));
    let exec = Arc::new(ai_bridge::Logged {
        inner: HeadlessExecutor {
            store: Arc::clone(&store),
            done: Arc::clone(&done),
        },
        store: Arc::clone(&store),
    });
    let served = control::listen(&dir).and_then(|l| {
        control::spawn_server(l, control::authorizer(&store, true), exec).map_err(ListenError::from)
    });
    if let Err(e) = served {
        eprintln!("ClipCraft: the control channel could not be made: {e}");
        return 1;
    }
    let limit = Duration::from_secs(
        timeout_secs
            .unwrap_or(DEFAULT_TIMEOUT_SECS)
            .min(MAX_TIMEOUT_SECS),
    );
    let started = Instant::now();
    let status = loop {
        if done.load(Ordering::SeqCst) {
            std::thread::sleep(FAREWELL);
            break 0;
        }
        if started.elapsed() >= limit {
            break 3;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    control::cleanup();
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipcraft_bridge::auth::Transport;
    use clipcraft_bridge::protocol::{ClientInfo, ErrorCode};

    fn exec() -> HeadlessExecutor {
        HeadlessExecutor {
            store: Arc::new(Mutex::new(Store::empty(None))),
            done: Arc::new(AtomicBool::new(false)),
        }
    }

    fn run_command(e: &HeadlessExecutor, c: Command) -> Result<Reply, ErrorBody> {
        let client = ClientInfo::new("t", None);
        e.execute(
            &Caller {
                client: &client,
                credentials: None,
                transport: Transport::LocalSocket,
            },
            c,
        )
    }

    #[test]
    fn the_commands_work_on_the_store_alone() {
        let e = exec();
        assert_eq!(run_command(&e, Command::Show), Ok(Reply::Done));
        assert_eq!(
            run_command(&e, Command::Pause),
            Ok(Reply::State {
                saving: false,
                skip_next: false
            })
        );
        // Paused: the copy is not kept, and it never reaches a clipboard.
        let copy = Command::Copy {
            text: "token".into(),
            keep: Keep::Temporary,
        };
        assert_eq!(
            run_command(&e, copy.clone()),
            Ok(Reply::Copied {
                clipboard: false,
                saved: false
            })
        );
        run_command(&e, Command::Resume).unwrap();
        assert_eq!(
            run_command(&e, copy),
            Ok(Reply::Copied {
                clipboard: false,
                saved: true
            })
        );
        assert_eq!(
            run_command(&e, Command::Clear { keep_pinned: false }).map_err(|x| x.code),
            Err(ErrorCode::Unsupported)
        );
        assert!(!e.done.load(Ordering::SeqCst));
        assert_eq!(run_command(&e, Command::Shutdown), Ok(Reply::Bye));
        assert!(e.done.load(Ordering::SeqCst));
    }
}
