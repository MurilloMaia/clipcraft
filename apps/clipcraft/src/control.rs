//! The control channel (#233): what a script (`clipcraft-cli`, later the MCP server, docs/dev/mcp.md)
//! may ask the running app to do, over a channel only the person can open.
//!
//! * The channel is a Unix domain socket in the data folder (0700; the socket 0600) on macOS and
//!   Linux, and a named pipe for the current user on Windows (`platform::pipe`); where each is
//!   and why is in `clipcraft_bridge::endpoint`. It always runs while the app does, and never in
//!   a `--screenshot` run. It serves the local user's control commands, and the MCP commands of
//!   a paired AI tool under its grants (`ai_bridge`): both pass the one `Authorizer`
//!   ([`authorizer`]).
//! * The protocol, framing and the authorization point are the `clipcraft-bridge` crate, shared
//!   with the CLI. This file is the app's half: the listener, the server thread, and the
//!   [`Executor`] that does what the commands say.
//! * Threads. The server thread accepts, and each connection has its own short-lived thread.
//!   The commands that only change the store (`pause`, `resume`, `skip_next`, `status`) run on
//!   the connection's thread, with the store locked for a moment and never across any I/O.
//!   `show`, `clear` and `copy` need the window or the clipboard, so they are handed to the UI
//!   thread over a channel ([`Link`]), which answers them in `logic` (`ShelfApp::handle_control`);
//!   the connection waits at most [`UI_WAIT`] and then says `busy` (and the request is dropped if
//!   the UI gets to it too late).
//! * The `--headless` test run (`headless.rs`) has no window: it serves the same protocol with
//!   its own executor over the store alone.
//!
//! The control commands answer states and counts. The MCP commands (`ai_bridge`) also answer
//! snippets, and history items only under the history grant and the sharing rule of
//! `ai_bridge::history`; never a secret's value.

#![cfg_attr(
    feature = "app-store",
    allow(
        dead_code,
        reason = "the store edition serves no control channel and shows no AI tools (#475)"
    )
)]

use crate::ai_bridge;
use crate::store::{Store, hash_text, now_secs};
use crate::sync::LockExt;
use clipcraft_bridge::auth::{Authorizer, Caller, Transport};
use clipcraft_bridge::frame::write_frame;
use clipcraft_bridge::protocol::{
    Command, ErrorBody, ErrorCode, Keep, Reply, Response, Status, encode_response,
};
use clipcraft_bridge::serve::{Executor, serve_connection};
use eframe::egui;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long a connection waits for the UI thread to answer `show`, `clear` or `copy`.
const UI_WAIT: Duration = Duration::from_secs(5);
/// How long a connection waits for the person to choose a file in the window (#358): the window
/// waits for them, and `clipcraft-cli` waits a little longer than this and the question after it.
const FILE_WINDOW_WAIT: Duration = Duration::from_secs(150);
/// How many connections are served at once; one more is told `busy`.
const MAX_CONNECTIONS: usize = 40;

/// The one authorizer of the control channel (`ai_bridge::AppAuthorizer`): the local user's
/// control commands as before, and the grants of each paired AI tool for the MCP commands.
pub(crate) fn authorizer(store: &Arc<Mutex<Store>>, headless: bool) -> Arc<dyn Authorizer> {
    Arc::new(ai_bridge::AppAuthorizer::new(Arc::clone(store), headless))
}

/// A connected client, whatever the system: bytes both ways.
pub(crate) trait Conn: Read + Write + Send {}
impl<T: Read + Write + Send> Conn for T {}

/// Why there is no channel.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ListenError {
    /// Another ClipCraft (with the same data folder) already serves it.
    #[error("another ClipCraft already serves the control channel")]
    AlreadyRunning,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// What to remove when the app quits: the socket file (Unix) or `control.pipe` (Windows) this
/// process made.
static OWNED: OnceLock<PathBuf> = OnceLock::new();

/// Remove the channel's file, if this process made it. Called when the app quits; a file that is
/// left behind (a crash) is found out at the next start, which connects before it replaces it.
pub(crate) fn cleanup() {
    if let Some(path) = OWNED.get() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(unix)]
mod transport {
    use super::{Conn, ListenError, OWNED};
    use clipcraft_bridge::endpoint;
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::time::Duration;

    pub(crate) struct Listener(UnixListener);

    /// How long one read or write may wait before its connection is dropped. A whole request has
    /// its own deadline too (`serve::REQUEST_BUDGET`), since this one starts again with every
    /// byte a slow client sends.
    const IDLE: Duration = Duration::from_secs(10);

    /// Make the socket in `dir` (made owner-only if it was not), unless one is being served there.
    pub(crate) fn listen(dir: &Path) -> Result<Listener, ListenError> {
        crate::private::dir(dir)?;
        let path = endpoint::socket_path(dir);
        // A socket outside the data folder (its path would be too long, #512): its folder is
        // owner-only too.
        if let Some(parent) = path.parent()
            && parent != dir
        {
            crate::private::dir(parent)?;
        }
        if let Ok(meta) = std::fs::symlink_metadata(&path) {
            if !meta.file_type().is_socket() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    format!("{} exists and is not a socket", path.display()),
                )
                .into());
            }
            if UnixStream::connect(&path).is_ok() {
                return Err(ListenError::AlreadyRunning);
            }
            // Left by an app that was killed.
            std::fs::remove_file(&path)?;
        }
        let listener = UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        let _ = OWNED.set(path);
        Ok(Listener(listener))
    }

    impl Listener {
        pub(crate) fn accept(&mut self) -> std::io::Result<Box<dyn Conn>> {
            let (stream, _) = self.0.accept()?;
            stream.set_read_timeout(Some(IDLE))?;
            stream.set_write_timeout(Some(IDLE))?;
            Ok(Box::new(stream))
        }
    }
}

#[cfg(windows)]
mod transport {
    use super::{Conn, ListenError, OWNED};
    use clipcraft_bridge::endpoint;
    use std::path::Path;

    pub(crate) struct Listener(crate::platform::pipe::PipeServer);

    /// Make the pipe, with a name nobody can guess, and write it to `control.pipe` in `dir`,
    /// unless a pipe named there is being served.
    pub(crate) fn listen(dir: &Path) -> Result<Listener, ListenError> {
        crate::private::dir(dir)?;
        let file = endpoint::pipe_file(dir);
        if let Ok(old) = std::fs::read_to_string(&file)
            && endpoint::is_pipe_name(old.trim())
            && std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(old.trim())
                .is_ok()
        {
            return Err(ListenError::AlreadyRunning);
        }
        let mut nonce = [0u8; endpoint::NONCE_HEX_LEN / 2];
        getrandom::fill(&mut nonce).map_err(|e| std::io::Error::other(e.to_string()))?;
        let hex: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
        let name = endpoint::pipe_name(&hex);
        let server = crate::platform::pipe::PipeServer::new(&name)?;
        crate::private::write(&file, &name)?;
        let _ = OWNED.set(file);
        Ok(Listener(server))
    }

    impl Listener {
        pub(crate) fn accept(&mut self) -> std::io::Result<Box<dyn Conn>> {
            Ok(Box::new(self.0.accept()?))
        }
    }
}

pub(crate) use transport::{Listener, listen};

/// Count of connections being served; a slot is given back when its connection ends, however.
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Serve `listener` on a thread of its own, forever (the process ending is what stops it).
pub(crate) fn spawn_server(
    mut listener: Listener,
    auth: Arc<dyn Authorizer>,
    exec: Arc<dyn Executor>,
) -> std::io::Result<()> {
    let active = Arc::new(AtomicUsize::new(0));
    std::thread::Builder::new()
        .name("control".into())
        .spawn(move || {
            let mut failures = 0u32;
            loop {
                let mut conn = match listener.accept() {
                    Ok(c) => {
                        failures = 0;
                        c
                    }
                    Err(e) => {
                        failures += 1;
                        eprintln!("the control channel could not accept a client: {e}");
                        if failures >= 50 {
                            eprintln!("the control channel is closed for this run");
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(200));
                        continue;
                    }
                };
                if active.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                    active.fetch_sub(1, Ordering::SeqCst);
                    let busy = Response::error(None, ErrorCode::Busy, "too many connections");
                    let _ = write_frame(&mut conn, &encode_response(&busy));
                    continue;
                }
                let slot = Slot(Arc::clone(&active));
                let (auth, exec) = (Arc::clone(&auth), Arc::clone(&exec));
                let spawned = std::thread::Builder::new()
                    .name("control-conn".into())
                    .spawn(move || {
                        let _slot = slot;
                        // A client that goes away or sends nonsense ends only its own connection.
                        let _ = serve_connection(conn, &*auth, &*exec, Transport::LocalSocket);
                    });
                if let Err(e) = spawned {
                    // The closure (with the slot and the connection) was dropped with the error.
                    eprintln!("the control channel could not serve a client: {e}");
                }
            }
        })
        .map(|_| ())
}

/// What the commands do to the store alone. Shared by the app and the headless run; the
/// app adds what needs the window and the clipboard.
pub(crate) mod ops {
    use super::*;

    fn state(s: &Store) -> Reply {
        Reply::State {
            saving: !s.paused,
            skip_next: s.ignore_next,
        }
    }

    pub(crate) fn set_paused(store: &Mutex<Store>, paused: bool) -> Reply {
        let mut s = store.lock_or_recover();
        s.paused = paused;
        state(&s)
    }

    /// Idempotent, unlike the tray's item, which toggles: a script asks for the state it wants.
    pub(crate) fn skip_next(store: &Mutex<Store>) -> Reply {
        let mut s = store.lock_or_recover();
        s.ignore_next = true;
        state(&s)
    }

    /// States and counts. Temporary and hidden items are not counted: not even their number is
    /// told (docs/dev/mcp.md).
    pub(crate) fn status(store: &Mutex<Store>, for_tool: bool) -> Reply {
        let s = store.lock_or_recover();
        let shown = || s.clips.iter().filter(|c| c.sensitive.is_none());
        let rules = crate::rules::RuleSet::new(&s.settings);
        // A snippet hidden from a tool by its title or description is not counted for it (D7).
        let gate = for_tool.then(|| crate::ai_bridge::withheld::Gate::new(&s));
        Reply::Status(Status {
            version: env!("CARGO_PKG_VERSION").to_string(),
            saving: !s.paused,
            skip_next: s.ignore_next,
            items: shown().count() as u64,
            pinned: shown().filter(|c| c.pinned).count() as u64,
            // The folders kept away from AI tools are not there for a tool: not their snippets,
            // and the count says only how many folders there are (#360).
            // The person's own `clipcraft-cli status` counts them all; only a tool's does not.
            snippets: s
                .folders
                .iter()
                .filter(|f| {
                    !for_tool || !clipcraft_snippets::folder_tree::kept_from_ai(&s.folders, f.id)
                })
                .map(|f| {
                    f.snippets
                        .iter()
                        .filter(|sn| {
                            gate.as_ref().is_none_or(|g| {
                                g.snippet(sn) != crate::ai_bridge::withheld::Verdict::Hidden
                            })
                        })
                        .count() as u64
                })
                .sum(),
            // A kept folder that holds no snippet, only sub-folders, is not counted: its
            // sub-folders are. So the folder a tool's deletion leaves kept away around kept
            // sub-folders (#362) changes no count, as it would not without them.
            // For a tool, a snippet hidden by its title or description is not there (D7): a kept
            // folder holding only such snippets counts as an empty one, and one that a tool's
            // deletion left kept away around them (`kept_by_deletion`) is not counted at all,
            // since for the tool it went (#368).
            kept_folders: s
                .folders
                .iter()
                .filter(|f| clipcraft_snippets::folder_tree::kept_from_ai(&s.folders, f.id))
                .filter(|f| {
                    let holds = f.snippets.iter().any(|sn| {
                        gate.as_ref().is_none_or(|g| {
                            g.snippet(sn) != crate::ai_bridge::withheld::Verdict::Hidden
                        })
                    });
                    if holds {
                        return true;
                    }
                    if for_tool && f.kept_by_deletion && !f.share_with_ai {
                        return false;
                    }
                    !s.folders.iter().any(|c| c.parent == Some(f.id))
                })
                .count() as u64,
            time_zone: clipcraft_model::dates::local_zone_name(),
            rules: rules.catalog_names(),
            own_rules: u32::try_from(rules.custom_count()).unwrap_or(u32::MAX),
        })
    }

    /// Clear the history, keeping pinned items. A script does not clear pinned items: that is
    /// `unsupported`, not a quiet "kept".
    pub(crate) fn clear(store: &Mutex<Store>, keep_pinned: bool) -> Result<Reply, ErrorBody> {
        if !keep_pinned {
            return Err(unsupported("clear is only done with the pinned items kept"));
        }
        let mut s = store.lock_or_recover();
        let before = s.clips.len();
        s.clear(true);
        Ok(Reply::Cleared {
            removed: before.saturating_sub(s.clips.len()) as u64,
        })
    }

    /// Keep `text` as a temporary item, and say whether it was kept.
    pub(crate) fn keep_temporary(store: &Mutex<Store>, text: &str) -> bool {
        store.lock_or_recover().add_temporary_text(text.to_string())
    }

    pub(crate) fn unsupported(message: &str) -> ErrorBody {
        ErrorBody::new(ErrorCode::Unsupported, message)
    }

    pub(crate) fn failed(message: &str) -> ErrorBody {
        ErrorBody::new(ErrorCode::Failed, message)
    }
}

fn not_paired() -> ErrorBody {
    ErrorBody::new(
        ErrorCode::NotPaired,
        "This tool is not paired with ClipCraft.",
    )
}

/// A command the UI thread has to run, and where to send what it says.
pub(crate) struct UiRequest {
    command: Command,
    reply: Sender<Result<Reply, ErrorBody>>,
    /// After this the connection has given up, so the UI must not do it any more.
    expires: Instant,
    /// A `snippet_render` of a client that holds `history:read`: the UI reads the clipboard for
    /// `{clipboard}`. Nothing else reads it.
    allow_clipboard: bool,
    /// The paired tool a snippet write is for (`snippet_create` and the others, #316): what
    /// `origin` and the question name.
    who: Option<ai_bridge::Who>,
    /// The person allowed this write in the question (`ai_bridge::apply_write` refuses a change
    /// that needs their yes without it).
    asked: bool,
    /// A request for the file window (#358): the slot it holds, and where an import's file goes.
    window: Option<ai_bridge::window::WindowAsk>,
    /// The list the person allowed this write in (#359: "Allow all"), or the trust it went
    /// through by; the changes of one are one Undo step. `trusted`: nobody was asked.
    allowed: ai_bridge::Allowed,
}

/// The UI thread's end of the channel to the server: empty when there is no server (a
/// `--screenshot` run, or a channel that could not be made).
#[derive(Default)]
pub(crate) struct Link {
    requests: Option<Receiver<UiRequest>>,
    /// When a tool last had a secret opened for the person (`secret_open`, #318): they are not
    /// opened again at once.
    pub(crate) last_open: Option<Instant>,
    /// The list (#359) whose changes the Undo toast now holds, so the next change of the same
    /// list joins it.
    undo_batch: Option<u64>,
}

impl Link {
    #[cfg(test)]
    pub(crate) fn for_test() -> (Self, Sender<UiRequest>) {
        let (tx, rx) = channel();
        (
            Self {
                requests: Some(rx),
                last_open: None,
                undo_batch: None,
            },
            tx,
        )
    }
}

/// The app's executor: the store commands here, the others through the UI thread.
struct AppExecutor {
    store: Arc<Mutex<Store>>,
    ui: Sender<UiRequest>,
    ctx: egui::Context,
    /// The file windows that are open (#358): one per tool.
    asks: ai_bridge::window::Asks,
}

impl Executor for AppExecutor {
    fn execute(&self, caller: &Caller<'_>, command: Command) -> Result<Reply, ErrorBody> {
        let reply = match command {
            Command::AiPair { scopes, claim } => {
                let (result, fresh) = ai_bridge::pair_request(&self.store, caller, &scopes, &claim);
                if fresh {
                    // A request that was not waiting yet: the window comes to Settings → AI tools,
                    // where the person answers. Nobody waits for this answer.
                    let notice = UiRequest {
                        command: Command::AiPair {
                            scopes: Vec::new(),
                            claim: String::new(),
                        },
                        reply: channel().0,
                        expires: Instant::now() + UI_WAIT,
                        allow_clipboard: false,
                        who: None,
                        asked: false,
                        window: None,
                        allowed: ai_bridge::Allowed::default(),
                    };
                    let _ = self.ui.send(notice);
                }
                self.ctx.request_repaint();
                return result;
            }
            Command::SnippetRender { .. } if ai_bridge::may_read_clipboard(&self.store, caller) => {
                return self.through_the_ui(command, true);
            }
            // A write: checked first, so a request that is wrong asks no one; the person is asked
            // when the snippet is not the tool's own; the change itself is made by the window's
            // thread, which offers Undo.
            Command::SnippetCreate(_)
            | Command::SnippetsCreate(_)
            | Command::SnippetUpdate(_)
            | Command::SnippetFromHistory(_) => {
                let (asked, allowed) =
                    match ai_bridge::prepare_write(&self.store, caller, &command)? {
                        Some(draft) => {
                            let ctx = self.ctx.clone();
                            let allowed = ai_bridge::ask_window(&self.store, draft, move || {
                                ctx.request_repaint();
                            })?;
                            (true, allowed)
                        }
                        None => (false, ai_bridge::Allowed::default()),
                    };
                let who = ai_bridge::who_of(&self.store, caller).ok_or_else(|| {
                    ErrorBody::new(
                        ErrorCode::NotPaired,
                        "This tool is not paired with ClipCraft.",
                    )
                })?;
                return self.hand_to_the_ui(command, false, Some(who), asked, allowed);
            }
            // Deleting snippets or a folder (#362): always asked, whoever made them; the person
            // allows what they saw, and the window deletes exactly that and offers Undo.
            Command::SnippetDelete(ref p) => {
                let who = ai_bridge::who_of(&self.store, caller).ok_or_else(not_paired)?;
                let (draft, approved) = ai_bridge::prepare_snippet_delete(&self.store, &who, p)?;
                let ctx = self.ctx.clone();
                let allowed = ai_bridge::ask_window(&self.store, draft, move || {
                    ctx.request_repaint();
                })?;
                return self.hand_to_the_ui(
                    Command::SnippetDelete(approved),
                    false,
                    Some(who),
                    true,
                    allowed,
                );
            }
            // Adding the snippets of a file (#319): a plan is answered here; adding asks the
            // person (what they see is what the file would add), then the window does it.
            Command::SnippetsImport(ref p) if !p.dry_run => {
                let who = ai_bridge::who_of(&self.store, caller).ok_or_else(not_paired)?;
                let (_, draft) = ai_bridge::prepare_import(&self.store, &who, p)?;
                let (asked, allowed) = match draft {
                    Some(draft) => {
                        let ctx = self.ctx.clone();
                        let allowed = ai_bridge::ask_window(&self.store, draft, move || {
                            ctx.request_repaint();
                        })?;
                        (true, allowed)
                    }
                    None => (false, ai_bridge::Allowed::default()),
                };
                return self.hand_to_the_ui(command, false, Some(who), asked, allowed);
            }
            // Export or import with no path (#358): the person chooses the file in the system's
            // window. The window's thread shows it; this connection waits for them.
            Command::SnippetsExportAsk(_) => {
                let tool = ai_bridge::who_of(&self.store, caller)
                    .map(|w| w.id)
                    .unwrap_or_default();
                self.asks.check_cooldown(&tool)?;
                let slot = self.asks.take(ai_bridge::window::Which::Export)?;
                let ask = ai_bridge::window::WindowAsk {
                    _slot: slot,
                    picked: Arc::default(),
                };
                let answer = self.hand_over(
                    command,
                    (false, None, false),
                    Some(ask),
                    ai_bridge::Allowed::default(),
                    FILE_WINDOW_WAIT,
                );
                if matches!(&answer, Ok(Reply::FileWindow(a)) if !a.saved) {
                    self.asks.note_cancel(&tool);
                }
                return answer;
            }
            Command::SnippetsImportAsk(p) => {
                let who = ai_bridge::who_of(&self.store, caller).ok_or_else(not_paired)?;
                self.asks.check_cooldown(&who.id)?;
                let slot = self.asks.take(ai_bridge::window::Which::Import)?;
                let picked = Arc::new(Mutex::new(None));
                let ask = ai_bridge::window::WindowAsk {
                    _slot: Arc::clone(&slot),
                    picked: Arc::clone(&picked),
                };
                let answer = self.hand_over(
                    Command::SnippetsImportAsk(p),
                    (false, None, false),
                    Some(ask),
                    ai_bridge::Allowed::default(),
                    FILE_WINDOW_WAIT,
                )?;
                // Cancelled (or refused, above): the window's answer is the answer.
                let Reply::FileWindow(_) = answer else {
                    return Err(ops::failed("the file window gave no file"));
                };
                let file = picked.lock_or_recover().take();
                let Some(mut file) = file else {
                    self.asks.note_cancel(&who.id);
                    return Ok(answer);
                };
                // What the person chose is read like any import: a plan, or the question first.
                file.dry_run = p.dry_run;
                let (_, draft) = ai_bridge::prepare_import(&self.store, &who, &file)?;
                let asked = match draft {
                    Some(draft) => {
                        let ctx = self.ctx.clone();
                        ai_bridge::ask_person(&self.store, draft, move || ctx.request_repaint())?;
                        true
                    }
                    None => false,
                };
                let outcome =
                    self.through_the_ui_as(Command::SnippetsImport(file), Some(who), asked);
                drop(slot);
                return outcome;
            }
            // Deleting history items (#319): only the ones the tool could read, shown to the
            // person, who allows exactly those; the window deletes them and offers Undo.
            Command::HistoryDelete(ref p) => {
                let who = ai_bridge::who_of(&self.store, caller).ok_or_else(not_paired)?;
                let (draft, ids) = ai_bridge::prepare_delete(&self.store, &who, p)?;
                let ctx = self.ctx.clone();
                ai_bridge::ask_person(&self.store, draft, move || ctx.request_repaint())?;
                let approved =
                    Command::HistoryDelete(clipcraft_bridge::files::DeleteParams { ids });
                return self.through_the_ui_as(approved, Some(who), true);
            }
            // The clipboard tools (#318): checked first, so a wrong request never wakes the
            // window; then the window loads the clipboard or the queue, pins, or shows the
            // secret's entry. None of them pastes.
            Command::ClipboardCopy(_)
            | Command::QueueLoad(_)
            | Command::HistoryPin(_)
            | Command::SecretOpen(_) => {
                ai_bridge::prepare_clipboard(&self.store, caller, &command)?;
                let who = ai_bridge::who_of(&self.store, caller).ok_or_else(|| {
                    ErrorBody::new(
                        ErrorCode::NotPaired,
                        "This tool is not paired with ClipCraft.",
                    )
                })?;
                return self.through_the_ui_as(command, Some(who), false);
            }
            Command::AiPairStatus { .. }
            | Command::AiGrants
            | Command::AiFileMode(_)
            | Command::SnippetsExport(_)
            | Command::SnippetsImport(_)
            | Command::CleanupPlan(_)
            | Command::SnippetsList(_)
            | Command::SnippetGet { .. }
            | Command::SnippetRender { .. }
            | Command::HistorySearch(_)
            | Command::HistoryGet { .. }
            | Command::HistoryRecent
            | Command::TestApprove { .. }
            | Command::TestConfirm { .. } => {
                return ai_bridge::handle(&self.store, caller, &command, false)
                    .unwrap_or_else(|| Err(ops::unsupported("not for an AI tool")));
            }
            Command::Pause => ops::set_paused(&self.store, true),
            Command::Resume => ops::set_paused(&self.store, false),
            Command::SkipNext => ops::skip_next(&self.store),
            Command::Status => return Ok(ops::status(&self.store, caller.credentials.is_some())),
            Command::Show | Command::Clear { .. } | Command::Copy { .. } => {
                return self.through_the_ui(command, false);
            }
            Command::Shutdown => {
                return Err(ops::unsupported("only a --headless run ends this way"));
            }
        };
        // The tray and the sidebar show the change now, not at the next copy.
        self.ctx.request_repaint();
        Ok(reply)
    }
}

impl AppExecutor {
    fn through_the_ui(&self, command: Command, allow_clipboard: bool) -> Result<Reply, ErrorBody> {
        self.hand_to_the_ui(
            command,
            allow_clipboard,
            None,
            false,
            ai_bridge::Allowed::default(),
        )
    }

    fn through_the_ui_as(
        &self,
        command: Command,
        who: Option<ai_bridge::Who>,
        asked: bool,
    ) -> Result<Reply, ErrorBody> {
        self.hand_to_the_ui(command, false, who, asked, ai_bridge::Allowed::default())
    }

    fn hand_to_the_ui(
        &self,
        command: Command,
        allow_clipboard: bool,
        who: Option<ai_bridge::Who>,
        asked: bool,
        allowed: ai_bridge::Allowed,
    ) -> Result<Reply, ErrorBody> {
        self.hand_over(
            command,
            (allow_clipboard, who, asked),
            None,
            allowed,
            UI_WAIT,
        )
    }

    /// [`Self::hand_to_the_ui`], waiting `wait` for the window (a file window waits for a person).
    /// `(allow_clipboard, who, asked)` as for [`Self::hand_to_the_ui`].
    fn hand_over(
        &self,
        command: Command,
        (allow_clipboard, who, asked): (bool, Option<ai_bridge::Who>, bool),
        window: Option<ai_bridge::window::WindowAsk>,
        allowed: ai_bridge::Allowed,
        wait: Duration,
    ) -> Result<Reply, ErrorBody> {
        let (reply, answer) = channel();
        let request = UiRequest {
            command,
            reply,
            expires: Instant::now() + wait,
            allow_clipboard,
            who,
            asked,
            window,
            allowed,
        };
        self.ui
            .send(request)
            .map_err(|_| ops::failed("ClipCraft is closing"))?;
        self.ctx.request_repaint();
        answer
            .recv_timeout(wait)
            .map_err(|_| ErrorBody::new(ErrorCode::Busy, "ClipCraft did not answer in time"))?
    }
}

/// Start the control channel of the running app. The result is the UI's end of it, and, when
/// the channel could not be made, the reason (the app tells the person: scripts would say
/// "not running" otherwise). Another ClipCraft already serving the folder is not an error: it
/// keeps the channel.
pub(crate) fn start(
    store: &Arc<Mutex<Store>>,
    ctx: &egui::Context,
) -> (Link, Option<std::io::Error>) {
    let Some(dir) = store.lock_or_recover().data_dir.clone() else {
        return (Link::default(), None);
    };
    match start_in(&dir, store, ctx) {
        Ok(link) => (link, None),
        Err(ListenError::AlreadyRunning) => {
            eprintln!("another ClipCraft already serves the control channel; this one has none");
            (Link::default(), None)
        }
        Err(ListenError::Io(e)) => {
            eprintln!("the control channel could not be made: {e}");
            (Link::default(), Some(e))
        }
    }
}

fn start_in(
    dir: &Path,
    store: &Arc<Mutex<Store>>,
    ctx: &egui::Context,
) -> Result<Link, ListenError> {
    let listener = listen(dir)?;
    let (ui, requests) = channel();
    let exec = Arc::new(ai_bridge::Logged {
        inner: AppExecutor {
            store: Arc::clone(store),
            ui,
            ctx: ctx.clone(),
            asks: ai_bridge::window::Asks::default(),
        },
        store: Arc::clone(store),
    });
    spawn_server(listener, authorizer(store, false), exec)?;
    Ok(Link {
        requests: Some(requests),
        last_open: None,
        undo_batch: None,
    })
}

impl crate::app::ShelfApp {
    /// Run what the server handed over, once a frame (`logic`).
    pub(crate) fn handle_control(&mut self, ctx: &egui::Context) {
        let Some(requests) = &self.control.requests else {
            return;
        };
        let pending: Vec<UiRequest> = requests.try_iter().collect();
        for request in pending {
            let outcome = if Instant::now() > request.expires {
                Err(ErrorBody::new(
                    ErrorCode::Busy,
                    "ClipCraft did not answer in time",
                ))
            } else if let Some(window) = &request.window {
                self.run_file_window(ctx, &request.command, window, request.expires)
            } else {
                self.run_control(
                    ctx,
                    request.command,
                    request.allow_clipboard,
                    request.who,
                    request.asked,
                    request.allowed,
                )
            };
            let _ = request.reply.send(outcome);
        }
        // A tool asks to change a snippet: the window comes forward, where the question is.
        if self.real_store().lock_or_recover().ai_confirm.take_news() {
            self.show_full(ctx);
        }
        // A tool kept sending the value of a saved secret as a snippet's text: its snippet writes
        // stopped. Said once, by the tool's name, never with the text.
        let stopped = self
            .real_store()
            .lock_or_recover()
            .ai_confirm
            .take_stopped();
        for name in stopped {
            self.toasts.error(
                ctx,
                crate::i18n::tf(
                    "{} kept sending the value of one of your Secrets as a snippet's text. ClipCraft takes no more snippet changes from it until ClipCraft restarts.",
                    &[&name],
                ),
                None,
            );
        }
    }

    /// The commands that need the window or the clipboard. A tour's practice mode is left first,
    /// as the tray's items do: what a script asks is about the real data.
    fn run_control(
        &mut self,
        ctx: &egui::Context,
        command: Command,
        allow_clipboard: bool,
        who: Option<ai_bridge::Who>,
        asked: bool,
        allowed: ai_bridge::Allowed,
    ) -> Result<Reply, ErrorBody> {
        // What an AI tool asks does not end a practice tour: it reads the real data, which the
        // tour keeps aside (`real_store`), or only brings Settings forward.
        match command {
            Command::AiPair { .. } => {
                self.tab = crate::app::Tab::Settings;
                self.settings.section = crate::settings_ui::Section::AiTools;
                self.show_full(ctx);
                Ok(Reply::Done)
            }
            Command::SnippetRender { id, answers } => {
                let text = if allow_clipboard {
                    self.clipboard
                        .system
                        .as_mut()
                        .and_then(|c| c.get_text().ok())
                } else {
                    None
                };
                let clip = if allow_clipboard {
                    ai_bridge::Clip::On(text.as_deref())
                } else {
                    ai_bridge::Clip::Off
                };
                ai_bridge::render(self.real_store(), id, &answers, clip)
            }
            Command::SnippetCreate(_)
            | Command::SnippetsCreate(_)
            | Command::SnippetUpdate(_)
            | Command::SnippetFromHistory(_) => {
                let who = who.ok_or_else(|| ops::failed("no tool to write for"))?;
                self.check_trust(ctx, &who, allowed)?;
                let (reply, change) =
                    ai_bridge::apply_write(self.real_store(), &who, &command, asked)?;
                // Undo for a few seconds, as for a deletion. Their snippet list still shows what
                // the tool did when none is offered.
                self.offer_ai_undo(ctx, change, allowed.batch);
                Ok(reply)
            }
            Command::SnippetsImport(p) => {
                let who = who.ok_or_else(|| ops::failed("no tool to write for"))?;
                self.check_trust(ctx, &who, allowed)?;
                // The question promised Undo: an import that could not offer it is not made
                // (in a practice tour, or while the person's own Undo is open).
                if !p.dry_run && (self.practising() || self.persons_undo_open(ctx)) {
                    return Err(ErrorBody::new(
                        ErrorCode::Busy,
                        "ClipCraft cannot import right now without a way to undo it. Nothing was added: try again in a few seconds.",
                    ));
                }
                let (reply, change) = ai_bridge::apply_import(self.real_store(), &who, &p, asked)?;
                self.offer_ai_undo(ctx, change, allowed.batch);
                Ok(reply)
            }
            Command::HistoryDelete(p) => self.delete_for_ai(ctx, &p, asked),
            Command::SnippetDelete(p) => {
                let who = who.ok_or_else(|| ops::failed("no tool to delete for"))?;
                self.delete_snippets_for_ai(ctx, &who, &p, asked, allowed)
            }
            Command::ClipboardCopy(_)
            | Command::QueueLoad(_)
            | Command::HistoryPin(_)
            | Command::SecretOpen(_) => {
                let who = who.ok_or_else(|| ops::failed("no tool to act for"))?;
                self.run_ai_clipboard(ctx, &who, &command)
            }
            command => self.run_window_control(ctx, command),
        }
    }

    /// A tool asked for the file window (#358): show the system's Save or Open window, once, if
    /// nothing else of ClipCraft is in the way. Export: the file the person chose is written, and
    /// the answer is saved or cancelled. Import: the file they chose is read and left for the
    /// connection's thread, which asks the question and adds. The window thread waits for the
    /// person, as the manual export and import do. A person who took longer than the tool waited
    /// is not acted on (the tool was told it failed): nothing is written or read, and the person
    /// is told so.
    fn run_file_window(
        &mut self,
        ctx: &egui::Context,
        command: &Command,
        window: &ai_bridge::window::WindowAsk,
        expires: Instant,
    ) -> Result<Reply, ErrorBody> {
        use ai_bridge::window as win;
        let import = matches!(command, Command::SnippetsImportAsk(_));
        if self.practising() || self.tours.acting {
            return Err(win::busy(
                "The person is taking a practice tour in ClipCraft, so no file window is shown now. Try again in a few minutes.",
            ));
        }
        if self.dialog_open() {
            return Err(win::busy(
                "Another window of ClipCraft is open, so no file window is shown now. Try again in a moment.",
            ));
        }
        if import && self.persons_undo_open(ctx) {
            return Err(win::busy(
                "ClipCraft cannot import right now without a way to undo it. Try again in a few seconds.",
            ));
        }
        self.show_full(ctx);
        // The tool was told it failed when its wait ran out: what the person chose after that is
        // not used, and they are told why nothing happened.
        let too_late = |app: &mut Self| {
            app.toasts.info(
                ctx,
                crate::i18n::t(
                    "An AI tool stopped waiting for the file window, so nothing was saved or read.",
                ),
            );
            win::busy(
                "The file window was left open longer than this tool waited, so nothing was done.",
            )
        };
        match command {
            Command::SnippetsExportAsk(p) => match win::with_picker(win::pick_export) {
                None => Ok(Reply::FileWindow(
                    clipcraft_bridge::files::WindowAnswer::cancelled(),
                )),
                Some(_) if Instant::now() > expires => Err(too_late(self)),
                Some(path) => win::write_export(self.real_store(), p, &path),
            },
            Command::SnippetsImportAsk(_) => {
                let picked = win::with_picker(win::pick_import);
                if Instant::now() > expires && !matches!(picked, Ok(None)) {
                    return Err(too_late(self));
                }
                match picked? {
                    None => Ok(Reply::FileWindow(
                        clipcraft_bridge::files::WindowAnswer::cancelled(),
                    )),
                    Some(file) => {
                        *window.picked.lock_or_recover() = Some(file);
                        Ok(Reply::FileWindow(clipcraft_bridge::files::WindowAnswer {
                            saved: true,
                            snippets: 0,
                            folders: 0,
                            withheld: 0,
                        }))
                    }
                }
            }
            _ => Err(ops::unsupported("not a file window")),
        }
    }

    /// Offer Undo for what an AI tool added: not in a practice tour (its Undo belongs to the
    /// sample data; writes wait there anyway), and never in place of an Undo the person can still
    /// use for something they did: a tool must not take that away.
    ///
    /// The changes of one list the person allowed together (`batch`, #359) are one Undo step: a
    /// change joins the Undo of the same list while it is still open.
    fn offer_ai_undo(
        &mut self,
        ctx: &egui::Context,
        change: Option<ai_bridge::AiChange>,
        batch: Option<u64>,
    ) {
        let persons_undo = self.persons_undo_open(ctx);
        if let (Some(mut change), false, false) = (change, self.practising(), persons_undo) {
            if let Some(b) = batch
                && self.control.undo_batch == Some(b)
                && self.undo_open(ctx)
                && let Some(crate::undo::Undo {
                    deleted: crate::undo::Deleted::Ai(earlier),
                    ..
                }) = self.toasts.undo.take()
            {
                change = earlier.then(change);
            }
            self.control.undo_batch = batch;
            let deleted = crate::undo::Deleted::Ai(change);
            crate::widgets::announce(ctx, deleted.label());
            self.offer_undo(ctx, deleted);
        }
    }

    /// A change that went through because the person trusts the tool for a while (#359) is made
    /// only while that trust still holds (Revoke may have come since it was checked) and only
    /// when it can offer Undo: the trust promises every such change can be taken back, so while
    /// the person's own Undo is open (a tool must not take it away) the tool is told to wait, as
    /// an import is.
    fn check_trust(
        &self,
        ctx: &egui::Context,
        who: &ai_bridge::Who,
        allowed: ai_bridge::Allowed,
    ) -> Result<(), ErrorBody> {
        if !allowed.trusted {
            return Ok(());
        }
        let holds = {
            let s = self.real_store().lock_or_recover();
            !s.ai_confirm.held && s.trusted_for(&who.id, crate::store::now_secs()).is_some()
        };
        if !holds {
            return Err(ai_bridge::refuse_write(
                "The person no longer allows this tool's changes without asking, so nothing was changed. Ask again if it still matters.",
            ));
        }
        if self.practising() || self.persons_undo_open(ctx) {
            return Err(ErrorBody::new(
                ErrorCode::Busy,
                "ClipCraft cannot make this change right now without a way to undo it. Nothing was changed: try again in a few seconds.",
            ));
        }
        Ok(())
    }

    /// An Undo is open for something the person did (not for a tool's own earlier change).
    fn persons_undo_open(&self, ctx: &egui::Context) -> bool {
        self.undo_open(ctx)
            && !matches!(
                self.toasts.undo.as_ref().map(|u| &u.deleted),
                Some(crate::undo::Deleted::Ai(_))
            )
    }

    /// `history_delete`, after the person allowed it: delete the items and offer Undo. A deletion
    /// that cannot be undone is not made: while the person's own Undo is still open (it would be
    /// taken away) or a practice tour runs, the tool is told to try again.
    fn delete_for_ai(
        &mut self,
        ctx: &egui::Context,
        p: &clipcraft_bridge::files::DeleteParams,
        asked: bool,
    ) -> Result<Reply, ErrorBody> {
        if !asked {
            return Err(ai_bridge::refuse_write(
                "Deleting history items needs the person's yes in ClipCraft, and it was not asked.",
            ));
        }
        if self.practising() || self.undo_open(ctx) {
            return Err(ErrorBody::new(
                ErrorCode::Busy,
                "ClipCraft cannot delete right now without a way to undo it. Nothing was deleted: try again in a few seconds.",
            ));
        }
        let mut taken = ai_bridge::apply_delete(self.real_store(), p, asked)?;
        for id in &p.ids {
            self.history.reveal.remove(id);
        }
        self.history.picks.clear();
        self.history.announced.clear();
        let n = taken.len();
        let deleted = match taken.pop() {
            Some(one) if n == 1 => crate::undo::Deleted::Clip(one),
            Some(last) => {
                taken.push(last);
                crate::undo::Deleted::Clips(taken)
            }
            None => return Err(ops::failed("nothing was deleted")),
        };
        crate::widgets::announce(ctx, deleted.label());
        self.offer_undo(ctx, deleted);
        Ok(ai_bridge::deleted_reply(n))
    }

    /// `snippet_delete`, after the person allowed it (#362): delete what they saw and offer Undo,
    /// as one step with the other deletions of the list they allowed together. A deletion that
    /// could not be undone is not made: while the person's own Undo is open, or a practice tour
    /// runs, the tool is told to try again.
    fn delete_snippets_for_ai(
        &mut self,
        ctx: &egui::Context,
        who: &ai_bridge::Who,
        p: &clipcraft_bridge::write::SnippetDelete,
        asked: bool,
        allowed: ai_bridge::Allowed,
    ) -> Result<Reply, ErrorBody> {
        if !asked {
            return Err(ai_bridge::refuse_write(
                "Deleting snippets needs the person's yes in ClipCraft, and it was not asked.",
            ));
        }
        if self.practising() || self.persons_undo_open(ctx) {
            return Err(ErrorBody::new(
                ErrorCode::Busy,
                "ClipCraft cannot delete right now without a way to undo it. Nothing was deleted: try again in a few seconds.",
            ));
        }
        let (reply, change) = ai_bridge::apply_snippet_delete(self.real_store(), who, p, asked)?;
        // What the window still shows of what is gone.
        let gone: Vec<u64> = self
            .real_store()
            .lock_or_recover()
            .folders
            .iter()
            .map(|f| f.id)
            .collect();
        if self.snippets.sel_folder.is_some_and(|f| !gone.contains(&f)) {
            self.snippets.sel_folder = None;
        }
        self.snippets.picks.clear();
        self.snippets.confirm_delete_snippet = None;
        self.snippets.confirm_delete_multi = false;
        if change.has_hotkey() {
            self.apply_hotkeys();
        }
        self.offer_ai_undo(ctx, Some(change), allowed.batch);
        Ok(reply)
    }

    fn run_window_control(
        &mut self,
        ctx: &egui::Context,
        command: Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            self.leave_practice_keeping_place();
        }
        match command {
            Command::Show => {
                self.show_for_control(ctx);
                Ok(Reply::Done)
            }
            Command::Clear { keep_pinned } => {
                if !keep_pinned {
                    return Err(ops::unsupported(
                        "clear is only done with the pinned items kept",
                    ));
                }
                // No question first, whatever Settings → "Ask before clearing" says: the script
                // asked on purpose, and nobody is at the window to answer.
                let before = self.store.lock_or_recover().clips.len();
                self.clear_history(true);
                let removed = before.saturating_sub(self.store.lock_or_recover().clips.len());
                self.toasts
                    .success(ctx, crate::i18n::t("History cleared (pinned items kept)"));
                Ok(Reply::Cleared {
                    removed: removed as u64,
                })
            }
            Command::Copy {
                text,
                keep: Keep::Temporary,
            } => {
                if !self.set_clipboard_text(&text, true) {
                    self.toasts.clipboard_error(ctx);
                    return Err(ops::failed("the clipboard did not take the text"));
                }
                let mut s = self.store.lock_or_recover();
                let saved = s.add_temporary_text(text.clone());
                // As a saved secret is: the clipboard is wiped again after the temporary time
                // (when Settings say so), whether or not the history keeps the item.
                if s.settings.clear_clipboard_on_expire {
                    let at = now_secs() + u64::from(s.settings.sensitive_ttl_secs);
                    s.clipboard_wipes.push((hash_text(&text), at));
                }
                Ok(Reply::Copied {
                    clipboard: true,
                    saved,
                })
            }
            // The store commands never come here.
            Command::Pause
            | Command::Resume
            | Command::SkipNext
            | Command::Status
            | Command::Shutdown
            | Command::AiPair { .. }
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
            | Command::TestConfirm { .. } => Err(ops::unsupported("not a window command")),
        }
    }

    /// `show`: what the open shortcut does: the pop-up when Settings open it that way, else the
    /// window on History.
    fn show_for_control(&mut self, ctx: &egui::Context) {
        let popup =
            self.store.lock_or_recover().settings.open_mode == crate::store::OpenMode::Popup;
        if popup {
            self.open_popup(ctx, crate::popup::PopupTab::History);
        } else {
            self.tab = crate::app::Tab::History;
            self.history.clear_search();
            self.history.selected = None;
            self.history.focus_search = true;
            self.show_full(ctx);
        }
    }
}

#[cfg(test)]
mod tests;
