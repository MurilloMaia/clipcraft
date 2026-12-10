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
            self.history.search.clear();
            self.history.selected = None;
            self.history.focus_search = true;
            self.show_full(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{ClipData, OpenMode};
    use clipcraft_bridge::protocol::ClientInfo;

    fn store() -> Arc<Mutex<Store>> {
        Arc::new(Mutex::new(Store::empty(None)))
    }

    fn state_of(reply: &Reply) -> (bool, bool) {
        match reply {
            Reply::State { saving, skip_next } => (*saving, *skip_next),
            other => panic!("not a state: {other:?}"),
        }
    }

    #[test]
    fn pause_resume_and_skip_next_set_the_state_they_name() {
        let s = store();
        assert_eq!(state_of(&ops::set_paused(&s, true)), (false, false));
        assert!(s.lock_or_recover().paused);
        assert_eq!(state_of(&ops::skip_next(&s)), (false, true));
        // Asking twice leaves it as it is: the tray's item toggles, a script's command does not.
        assert_eq!(state_of(&ops::skip_next(&s)), (false, true));
        assert_eq!(state_of(&ops::set_paused(&s, false)), (true, true));
        assert!(!s.lock_or_recover().paused);
    }

    /// Counts and states only; temporary and hidden items are not even counted.
    #[test]
    fn status_counts_what_is_shown_and_nothing_else() {
        let s = store();
        {
            let mut st = s.lock_or_recover();
            st.add_text("qx-first-copy".into());
            st.add_text("qx-second-copy".into());
            st.add_temporary_text("qx-hidden-token".into());
            let id = st
                .clips
                .iter()
                .find(|c| c.text() == Some("qx-first-copy"))
                .map(|c| c.id)
                .unwrap();
            st.clips.iter_mut().find(|c| c.id == id).unwrap().pinned = true;
            st.paused = true;
        }
        let Reply::Status(status) = ops::status(&s, false) else {
            panic!("not a status")
        };
        assert_eq!((status.items, status.pinned), (2, 1));
        assert!(!status.saving && !status.skip_next);
        assert_eq!(status.version, env!("CARGO_PKG_VERSION"));
        let wire = String::from_utf8(clipcraft_bridge::protocol::encode_response(&Response::ok(
            1,
            Reply::Status(status),
        )))
        .unwrap();
        // Texts no field name or value could hold by chance, so any part of one would show.
        assert!(!wire.contains("qx-") && !wire.contains("copy"), "{wire}");
        assert!(
            !wire.contains("hidden") && !wire.contains("token"),
            "{wire}"
        );
    }

    #[test]
    fn clear_removes_the_unpinned_and_refuses_to_remove_the_pinned() {
        let s = store();
        {
            let mut st = s.lock_or_recover();
            for t in ["a", "b", "c"] {
                st.add_text(t.into());
            }
            st.clips[0].pinned = true;
        }
        assert_eq!(
            ops::clear(&s, false).map_err(|e| e.code),
            Err(ErrorCode::Unsupported)
        );
        assert_eq!(
            s.lock_or_recover().clips.len(),
            3,
            "a refusal changes nothing"
        );
        assert_eq!(ops::clear(&s, true), Ok(Reply::Cleared { removed: 2 }));
        let st = s.lock_or_recover();
        assert_eq!(st.clips.len(), 1);
        assert!(st.clips[0].pinned);
    }

    #[test]
    fn a_command_that_the_app_cannot_run_through_the_store_is_not_run_there() {
        let s = store();
        let (ui, _requests) = channel();
        let exec = AppExecutor {
            store: s,
            ui,
            ctx: egui::Context::default(),
            asks: ai_bridge::window::Asks::default(),
        };
        let client = ClientInfo::new("t", None);
        let caller = Caller {
            client: &client,
            credentials: None,
            transport: Transport::LocalSocket,
        };
        // The app never ends on a request, and `shutdown` is refused before it gets here too.
        let e = exec.execute(&caller, Command::Shutdown).unwrap_err();
        assert_eq!(e.code, ErrorCode::Unsupported);
    }

    /// Nobody answers the window's side: the connection says `busy` instead of waiting forever,
    /// and the request is not left to run later.
    #[test]
    fn a_window_command_with_no_window_answer_is_busy() {
        let (ui, requests) = channel();
        let exec = AppExecutor {
            store: store(),
            ui,
            ctx: egui::Context::default(),
            asks: ai_bridge::window::Asks::default(),
        };
        // The wait is long; the test checks the request instead of waiting it out.
        exec.ui
            .send(UiRequest {
                command: Command::Show,
                reply: channel().0,
                expires: Instant::now() - Duration::from_secs(1),
                allow_clipboard: false,
                who: None,
                asked: false,
                window: None,
                allowed: ai_bridge::Allowed::default(),
            })
            .unwrap();
        let request = requests.try_recv().unwrap();
        assert!(Instant::now() > request.expires);
        // And a closed window end is an error, not a hang.
        drop(requests);
        let e = exec.through_the_ui(Command::Show, false).unwrap_err();
        assert_eq!(e.code, ErrorCode::Failed);
    }

    fn app_with_link() -> (crate::app::ShelfApp, Sender<UiRequest>, egui::Context) {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::test_app(&ctx);
        let (link, tx) = Link::for_test();
        app.control = link;
        (app, tx, ctx)
    }

    fn ask(
        app: &mut crate::app::ShelfApp,
        ctx: &egui::Context,
        tx: &Sender<UiRequest>,
        command: Command,
    ) -> Result<Reply, ErrorBody> {
        ask_with(app, ctx, tx, command, false)
    }

    fn ask_with(
        app: &mut crate::app::ShelfApp,
        ctx: &egui::Context,
        tx: &Sender<UiRequest>,
        command: Command,
        allow_clipboard: bool,
    ) -> Result<Reply, ErrorBody> {
        let (reply, answer) = channel();
        tx.send(UiRequest {
            command,
            reply,
            expires: Instant::now() + Duration::from_secs(5),
            allow_clipboard,
            who: None,
            asked: false,
            window: None,
            allowed: ai_bridge::Allowed::default(),
        })
        .unwrap();
        app.handle_control(ctx);
        answer
            .try_recv()
            .expect("the UI answered in the same frame")
    }

    fn ask_as(
        app: &mut crate::app::ShelfApp,
        ctx: &egui::Context,
        tx: &Sender<UiRequest>,
        command: Command,
        who: Option<ai_bridge::Who>,
    ) -> Result<Reply, ErrorBody> {
        let (reply, answer) = channel();
        tx.send(UiRequest {
            command,
            reply,
            expires: Instant::now() + Duration::from_secs(5),
            allow_clipboard: false,
            who,
            asked: false,
            window: None,
            allowed: ai_bridge::Allowed::default(),
        })
        .unwrap();
        app.handle_control(ctx);
        answer
            .try_recv()
            .expect("the UI answered in the same frame")
    }

    fn who() -> ai_bridge::Who {
        ai_bridge::Who {
            id: "c1".into(),
            name: "Claude Desktop".into(),
            paired_at: 0,
        }
    }

    /// #316: a snippet an AI tool makes is written by the window's thread, which offers the
    /// toast's Undo; Undo takes it back, and takes the folder it made back too.
    #[test]
    fn a_snippet_a_tool_makes_offers_undo_in_the_window() {
        use clipcraft_bridge::write::SnippetCreate;
        let (mut app, tx, ctx) = app_with_link();
        let count = |app: &crate::app::ShelfApp| {
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .map(|f| f.snippets.len())
                .sum::<usize>()
        };
        let (snippets, folders) = (
            count(&app),
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .filter(|f| !f.loose)
                .count(),
        );
        let command = Command::SnippetCreate(SnippetCreate {
            title: "From a tool".into(),
            content: "text".into(),
            folder: Some("Made for it".into()),
            description: None,
            lang: None,
        });
        let Ok(Reply::Saved(saved)) = ask_as(&mut app, &ctx, &tx, command, Some(who())) else {
            panic!("not saved");
        };
        assert_eq!(count(&app), snippets + 1);
        {
            let s = app.store.lock_or_recover();
            let (folder, sn) = s.snippet(saved.id).unwrap();
            assert_eq!(folder.name, "Made for it");
            assert!(sn.made_by_ai());
        }
        assert!(app.undo_open(&ctx), "the Undo toast is offered");
        assert!(
            app.toasts
                .undo
                .as_ref()
                .unwrap()
                .deleted
                .label()
                .contains("AI tool"),
            "it says what it undoes"
        );
        app.undo_delete(&ctx);
        assert_eq!(count(&app), snippets);
        assert_eq!(
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .filter(|f| !f.loose)
                .count(),
            folders
        );
        // A write with no tool to write for is refused, and nothing is offered.
        let e = ask_as(
            &mut app,
            &ctx,
            &tx,
            Command::SnippetCreate(SnippetCreate {
                title: "t".into(),
                content: "c".into(),
                folder: None,
                description: None,
                lang: None,
            }),
            None,
        )
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::Failed);
    }

    /// A request from a tool that the person has allowed (`asked`), as the executor hands it to
    /// the window after the question.
    fn ask_allowed(
        app: &mut crate::app::ShelfApp,
        ctx: &egui::Context,
        tx: &Sender<UiRequest>,
        command: Command,
    ) -> Result<Reply, ErrorBody> {
        let (reply, answer) = channel();
        tx.send(UiRequest {
            command,
            reply,
            expires: Instant::now() + Duration::from_secs(5),
            allow_clipboard: false,
            who: Some(who()),
            asked: true,
            window: None,
            allowed: ai_bridge::Allowed::default(),
        })
        .unwrap();
        app.handle_control(ctx);
        answer
            .try_recv()
            .expect("the UI answered in the same frame")
    }

    /// #380: a batch of snippets a tool makes (after the person allowed it) is written by the
    /// window's thread as one change: one Undo toast that says how many, and one Undo takes every
    /// snippet and the folders made for them out. A batch nobody allowed is refused.
    #[test]
    fn a_batch_a_tool_makes_is_one_undo_step_in_the_window() {
        use clipcraft_bridge::write::{SnippetCreate, SnippetsCreate};
        let (mut app, tx, ctx) = app_with_link();
        let state = |app: &crate::app::ShelfApp| {
            let s = app.store.lock_or_recover();
            (
                s.folders.iter().map(|f| f.snippets.len()).sum::<usize>(),
                s.folders.iter().filter(|f| !f.loose).count(),
            )
        };
        let before = state(&app);
        let item = |title: &str, folder: &str| SnippetCreate {
            title: title.into(),
            content: format!("text of {title}"),
            folder: Some(folder.into()),
            description: None,
            lang: None,
        };
        let command = Command::SnippetsCreate(SnippetsCreate {
            items: vec![
                item("One", "Batch"),
                item("Two", "Batch/Inner"),
                item("Three", "Batch"),
            ],
        });
        // Nobody was asked: refused, nothing made, no toast.
        let e = ask_as(&mut app, &ctx, &tx, command.clone(), Some(who())).unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        assert_eq!(state(&app), before);
        assert!(!app.undo_open(&ctx));
        // Allowed: all three, in order, with one Undo.
        let Ok(Reply::SnippetsSaved(saved)) = ask_allowed(&mut app, &ctx, &tx, command) else {
            panic!("not saved");
        };
        assert_eq!(saved.items.len(), 3);
        assert_eq!(saved.created_folders, 2);
        assert_eq!(state(&app).0, before.0 + 3);
        assert!(app.undo_open(&ctx), "the Undo toast is offered");
        let label = app.toasts.undo.as_ref().unwrap().deleted.label();
        assert!(label.contains('3') && label.contains("AI tool"), "{label}");
        app.undo_delete(&ctx);
        assert_eq!(
            state(&app),
            before,
            "every snippet and both folders are gone"
        );
        assert!(!app.undo_open(&ctx), "one step took it all");
    }

    /// #359: the changes the person allowed together ("Allow all") are one Undo step; a change
    /// of another list, or one with no list, is a step of its own and replaces the Undo.
    #[test]
    fn what_one_list_allowed_is_one_undo_step() {
        let (mut app, tx, ctx) = app_with_link();
        let ids: Vec<u64> = {
            let mut s = app.store.lock_or_recover();
            // The tool may read snippets, so it sees the person's own.
            s.settings.ai_tools.enabled = true;
            s.settings.ai_tools.add_client(
                "Claude Desktop",
                &[(
                    clipcraft_model::ai_tools::Scope::SnippetsRead,
                    clipcraft_model::ai_tools::Grant::Always,
                )],
                jiff::Timestamp::now(),
            );
            (0..3)
                .map(|n| s.add_text_snippet(None, &format!("Mine {n}"), "text"))
                .collect()
        };
        let change = |id: u64, batch: Option<u64>| {
            let (reply, answer) = channel();
            tx.send(UiRequest {
                command: Command::SnippetUpdate(clipcraft_bridge::write::SnippetUpdate {
                    id,
                    title: Some(format!("Renamed {id}")),
                    content: None,
                    description: None,
                    lang: None,
                    folder: None,
                }),
                reply,
                expires: Instant::now() + Duration::from_secs(5),
                allow_clipboard: false,
                who: Some(who()),
                asked: true,
                window: None,
                allowed: ai_bridge::Allowed {
                    batch,
                    trusted: false,
                },
            })
            .unwrap();
            answer
        };
        let (a, b, c) = (
            change(ids[0], Some(7)),
            change(ids[1], Some(7)),
            change(ids[2], Some(7)),
        );
        app.handle_control(&ctx);
        for r in [a, b, c] {
            let r = r.try_recv().unwrap();
            assert!(r.is_ok(), "{r:?}");
        }
        let title = |app: &crate::app::ShelfApp, id: u64| {
            app.store
                .lock_or_recover()
                .snippet(id)
                .map(|(_, s)| s.title.clone())
        };
        assert_eq!(
            title(&app, ids[2]).as_deref(),
            Some(&*format!("Renamed {}", ids[2]))
        );
        assert!(app.undo_open(&ctx));
        // One Undo: all three are as they were.
        app.undo_delete(&ctx);
        for (n, id) in ids.iter().enumerate() {
            assert_eq!(title(&app, *id), Some(format!("Mine {n}")));
        }
        // Another list does not join the one before it.
        let first = change(ids[0], Some(8));
        app.handle_control(&ctx);
        first.try_recv().unwrap().unwrap();
        let second = change(ids[1], Some(9));
        app.handle_control(&ctx);
        second.try_recv().unwrap().unwrap();
        app.undo_delete(&ctx);
        assert_eq!(title(&app, ids[1]), Some("Mine 1".into()));
        assert_eq!(title(&app, ids[0]), Some(format!("Renamed {}", ids[0])));
    }

    fn delete_command(ids: &[u64]) -> Command {
        Command::HistoryDelete(clipcraft_bridge::files::DeleteParams { ids: ids.to_vec() })
    }

    /// #319: a deletion a tool asks for is made by the window after the person said yes, and
    /// Undo brings the item back; without the yes, nothing is deleted whatever else is true.
    #[test]
    fn a_history_deletion_by_a_tool_is_made_by_the_window_and_undo_brings_it_back() {
        let (mut app, tx, ctx) = app_with_link();
        let id = {
            let mut s = app.store.lock_or_recover();
            s.add_text("an item a tool may delete".into());
            s.clips[0].id
        };
        let has = |app: &crate::app::ShelfApp| {
            app.store.lock_or_recover().clips.iter().any(|c| c.id == id)
        };
        // Not asked: refused, nothing deleted, no Undo offered.
        let e = ask_as(&mut app, &ctx, &tx, delete_command(&[id]), Some(who())).unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        assert!(has(&app) && !app.undo_open(&ctx));
        // Allowed: deleted, and the toast's Undo is offered.
        let r = ask_allowed(&mut app, &ctx, &tx, delete_command(&[id]));
        assert!(
            matches!(r, Ok(Reply::Deleted(d)) if d.deleted == 1),
            "{r:?}"
        );
        assert!(!has(&app));
        assert!(
            app.undo_open(&ctx),
            "Undo is offered for what a tool deleted"
        );
        app.undo_delete(&ctx);
        assert!(has(&app), "it is back");
        // Something that may not be shared is not deleted even when asked and allowed.
        let hidden = {
            let mut s = app.store.lock_or_recover();
            s.add_text("hidden by hand".into());
            s.clips[0].sensitive = Some(crate::store::Sensitive::Manual);
            s.clips[0].id
        };
        let e = ask_allowed(&mut app, &ctx, &tx, delete_command(&[hidden])).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        assert!(
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .any(|c| c.id == hidden)
        );
    }

    /// #319: a deletion that could not be undone is not made: while the person's own Undo is
    /// open the tool is told to try again, and nothing is deleted.
    #[test]
    fn a_tools_deletion_waits_while_the_persons_own_undo_is_open() {
        let (mut app, tx, ctx) = app_with_link();
        let (clip, snippet) = {
            let mut s = app.store.lock_or_recover();
            s.add_text("another item".into());
            let clip = s.clips[0].id;
            (
                clip,
                s.add_text_snippet(None, "Mine", "the person wrote this"),
            )
        };
        app.delete_snippet(&ctx, snippet);
        assert!(app.undo_open(&ctx));
        let e = ask_allowed(&mut app, &ctx, &tx, delete_command(&[clip])).unwrap_err();
        assert_eq!(e.code, ErrorCode::Busy);
        assert!(
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .any(|c| c.id == clip)
        );
        // The person's own Undo is still theirs.
        app.undo_delete(&ctx);
        assert!(app.store.lock_or_recover().snippet(snippet).is_some());
    }

    /// An app with a paired tool that may read and write snippets, and a folder `Old` (900) with
    /// two snippets (901, 902) and a sub-folder `Sub` (910) with one (903).
    fn app_with_a_folder() -> (crate::app::ShelfApp, Sender<UiRequest>, egui::Context) {
        let (app, tx, ctx) = app_with_link();
        {
            use clipcraft_model::ai_tools::{Grant, Scope};
            let mut s = app.store.lock_or_recover();
            s.settings.ai_tools.enabled = true;
            s.settings.ai_tools.add_client(
                "Claude Desktop",
                &[
                    (Scope::SnippetsRead, Grant::Always),
                    (Scope::SnippetsWrite, Grant::Always),
                ],
                jiff::Timestamp::now(),
            );
            let sn = |id: u64, title: &str| clipcraft_model::Snippet {
                id,
                title: title.into(),
                content: format!("text of {title}"),
                ..clipcraft_model::Snippet::default()
            };
            let folder =
                |id: u64, name: &str, parent: Option<u64>, snippets| clipcraft_model::Folder {
                    id,
                    name: name.into(),
                    enabled: true,
                    parent,
                    snippets,
                    ..clipcraft_model::Folder::default()
                };
            s.folders = vec![
                folder(900, "Old", None, vec![sn(901, "One"), sn(902, "Two")]),
                folder(910, "Sub", Some(900), vec![sn(903, "Three")]),
                folder(920, "Keep", None, vec![sn(904, "Four")]),
            ];
        }
        (app, tx, ctx)
    }

    /// What `prepare` hands the window to carry out, for a request from the wire.
    fn approved(app: &crate::app::ShelfApp, p: clipcraft_bridge::write::SnippetDelete) -> Command {
        let (_, approved) = ai_bridge::prepare_snippet_delete(&app.store, &who(), &p).unwrap();
        Command::SnippetDelete(approved)
    }

    fn snippets_of(app: &crate::app::ShelfApp) -> Vec<u64> {
        let s = app.store.lock_or_recover();
        let mut all: Vec<u64> = s
            .folders
            .iter()
            .flat_map(|f| f.snippets.iter().map(|x| x.id))
            .collect();
        all.sort_unstable();
        all
    }

    fn by_ids(ids: &[u64]) -> clipcraft_bridge::write::SnippetDelete {
        clipcraft_bridge::write::SnippetDelete {
            ids: ids.to_vec(),
            folder: None,
        }
    }

    fn by_folder(f: &str) -> clipcraft_bridge::write::SnippetDelete {
        clipcraft_bridge::write::SnippetDelete {
            ids: Vec::new(),
            folder: Some(f.into()),
        }
    }

    /// #362: a deletion the person allowed is made by the window, which offers Undo; without the
    /// yes nothing is deleted whatever else is true.
    #[test]
    fn a_snippet_deletion_by_a_tool_is_made_by_the_window_and_undo_brings_it_back() {
        let (mut app, tx, ctx) = app_with_a_folder();
        let all = snippets_of(&app);
        let command = approved(&app, by_ids(&[901, 904]));
        // Not asked: refused, nothing deleted, no Undo.
        let e = ask_as(&mut app, &ctx, &tx, command.clone(), Some(who())).unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        assert_eq!(snippets_of(&app), all);
        assert!(!app.undo_open(&ctx));
        // Allowed: deleted, and the toast's Undo is offered, in words.
        let r = ask_allowed(&mut app, &ctx, &tx, command);
        assert!(
            matches!(&r, Ok(Reply::SnippetsDeleted(d)) if d.snippets == 2 && d.folders == 0),
            "{r:?}"
        );
        assert_eq!(snippets_of(&app), [902, 903]);
        assert_eq!(
            app.toasts.undo.as_ref().map(|u| u.deleted.label()),
            Some("2 snippets deleted".to_string())
        );
        app.undo_delete(&ctx);
        assert_eq!(snippets_of(&app), all, "they are back");
        let s = app.store.lock_or_recover();
        assert_eq!(s.folders[0].snippets[0].id, 901, "in their places");
        assert_eq!(s.folders[2].snippets[0].id, 904);
    }

    #[test]
    fn a_folder_deleted_by_a_tool_comes_back_with_its_snippets_and_sub_folder_in_one_undo() {
        let (mut app, tx, ctx) = app_with_a_folder();
        let before = serde_json::to_string(&app.store.lock_or_recover().folders).unwrap();
        app.snippets.sel_folder = Some(910);
        let command = approved(&app, by_folder("Old"));
        let r = ask_allowed(&mut app, &ctx, &tx, command);
        assert!(
            matches!(&r, Ok(Reply::SnippetsDeleted(d)) if d.snippets == 3 && d.folders == 2),
            "{r:?}"
        );
        let names: Vec<String> = app
            .store
            .lock_or_recover()
            .folders
            .iter()
            .map(|f| f.name.clone())
            .collect();
        assert_eq!(names, ["Keep"]);
        assert_eq!(
            app.snippets.sel_folder, None,
            "the sidebar does not show a folder that is gone"
        );
        app.undo_delete(&ctx);
        assert_eq!(
            serde_json::to_string(&app.store.lock_or_recover().folders).unwrap(),
            before
        );
    }

    /// #362 and #359: what one list of deletions allowed is one Undo step, and a list that came
    /// before does not join it.
    #[test]
    fn the_deletions_of_one_list_are_one_undo_step() {
        let (mut app, tx, ctx) = app_with_a_folder();
        let all = snippets_of(&app);
        let send = |app: &mut crate::app::ShelfApp, command: Command, batch: Option<u64>| {
            let (reply, answer) = channel();
            tx.send(UiRequest {
                command,
                reply,
                expires: Instant::now() + Duration::from_secs(5),
                allow_clipboard: false,
                who: Some(who()),
                asked: true,
                window: None,
                allowed: ai_bridge::Allowed {
                    batch,
                    trusted: false,
                },
            })
            .unwrap();
            app.handle_control(&ctx);
            answer.try_recv().expect("answered in the same frame")
        };
        let (a, b, c) = (
            approved(&app, by_ids(&[901])),
            approved(&app, by_ids(&[902])),
            approved(&app, by_folder("Keep")),
        );
        send(&mut app, a, Some(5)).unwrap();
        send(&mut app, b, Some(5)).unwrap();
        send(&mut app, c, Some(5)).unwrap();
        assert_eq!(snippets_of(&app), [903]);
        assert_eq!(
            app.toasts.undo.as_ref().map(|u| u.deleted.label()),
            Some("3 changes by an AI tool".to_string())
        );
        app.undo_delete(&ctx);
        assert_eq!(snippets_of(&app), all);
        // Another list is a step of its own.
        let (a, b) = (
            approved(&app, by_ids(&[901])),
            approved(&app, by_ids(&[902])),
        );
        send(&mut app, a, Some(6)).unwrap();
        send(&mut app, b, Some(7)).unwrap();
        app.undo_delete(&ctx);
        assert_eq!(snippets_of(&app), [902, 903, 904]);
    }

    /// #362: a deletion that could not be undone is not made: while the person's own Undo is open
    /// or a practice tour runs, the tool is told to try again.
    #[test]
    fn a_snippet_deletion_waits_for_the_persons_undo_and_for_a_practice_tour() {
        let (mut app, tx, ctx) = app_with_a_folder();
        let all = snippets_of(&app);
        let command = approved(&app, by_ids(&[901]));
        let mine =
            app.store
                .lock_or_recover()
                .add_text_snippet(None, "Mine", "the person wrote this");
        app.delete_snippet(&ctx, mine);
        assert!(app.undo_open(&ctx));
        let e = ask_allowed(&mut app, &ctx, &tx, command.clone()).unwrap_err();
        assert_eq!(e.code, ErrorCode::Busy);
        assert_eq!(snippets_of(&app), all);
        // Their Undo is still theirs.
        app.undo_delete(&ctx);
        assert!(app.store.lock_or_recover().snippet(mine).is_some());
        app.store.lock_or_recover().remove_snippet(mine);
        // A tool's own earlier deletion does not stand in the way of the next one.
        ask_allowed(&mut app, &ctx, &tx, command).unwrap();
        let next = approved(&app, by_ids(&[902]));
        ask_allowed(&mut app, &ctx, &tx, next).unwrap();
        assert_eq!(snippets_of(&app), [903, 904]);
        app.undo_delete(&ctx);
        // A practice tour: the window shows sample data and its Undo is the tour's.
        let again = approved(&app, by_ids(&[903]));
        app.enter_practice(&ctx, None);
        assert!(app.practising());
        let e = ask_allowed(&mut app, &ctx, &tx, again).unwrap_err();
        assert_eq!(e.code, ErrorCode::Busy);
    }

    /// #362: the whole path through the executor the sockets use: the question waits in the store
    /// with nothing deleted, a no deletes nothing, a yes deletes through the window, the log row
    /// has counts and no text.
    #[test]
    fn a_deletion_waits_for_the_person_then_goes_through_the_window() {
        use clipcraft_bridge::auth::{Caller, Transport};
        let (mut app, tx, ctx) = app_with_a_folder();
        let client = app.store.lock_or_recover().settings.ai_tools.clients[0]
            .id
            .clone();
        let creds = clipcraft_bridge::ai::Credentials {
            client_id: client,
            token: "t".into(),
        };
        let exec = Arc::new(ai_bridge::Logged {
            inner: AppExecutor {
                store: Arc::clone(&app.store),
                ui: tx,
                ctx: ctx.clone(),
                asks: ai_bridge::window::Asks::default(),
            },
            store: Arc::clone(&app.store),
        });
        let store = Arc::clone(&app.store);
        let all = snippets_of(&app);
        let call = |command: Command| {
            let (exec, creds) = (Arc::clone(&exec), creds.clone());
            std::thread::spawn(move || {
                let client = ClientInfo::new("t", None);
                let caller = Caller {
                    client: &client,
                    credentials: Some(&creds),
                    transport: Transport::LocalSocket,
                };
                exec.execute(&caller, command)
            })
        };
        let wait_for_the_question = || {
            for _ in 0..400 {
                if store.lock_or_recover().ai_confirm.first().is_some() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("the person was not asked");
        };
        // The snippet is the tool's own, and still it asks.
        store.lock_or_recover().folders[0].snippets[0].origin = Some(clipcraft_model::Origin::ai(
            "Claude Desktop",
            "c1",
            crate::store::now_secs(),
        ));
        // No: nothing deleted.
        let no = call(Command::SnippetDelete(by_ids(&[901])));
        wait_for_the_question();
        assert_eq!(snippets_of(&app), all, "nothing is deleted while it waits");
        assert!(
            store.lock_or_recover().ai_confirm.take_news(),
            "the window comes forward"
        );
        store.lock_or_recover().ai_confirm.answer_all(false);
        let e = no.join().unwrap().unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        assert_eq!(snippets_of(&app), all);
        // Yes: the window deletes.
        let yes = call(Command::SnippetDelete(by_folder("Old")));
        wait_for_the_question();
        store.lock_or_recover().ai_confirm.answer_all(true);
        let mut reply = None;
        for _ in 0..400 {
            app.handle_control(&ctx);
            if yes.is_finished() {
                reply = Some(yes.join().unwrap());
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            matches!(&reply, Some(Ok(Reply::SnippetsDeleted(d))) if d.snippets == 3 && d.folders == 2),
            "{reply:?}"
        );
        assert_eq!(snippets_of(&app), [904]);
        app.undo_delete(&ctx);
        assert_eq!(snippets_of(&app), all);
        // The log: the tool, a count, a refusal for the no, and no text or id.
        let log = store.lock_or_recover().ai_activity.entries().to_vec();
        let rows: Vec<_> = log.iter().filter(|e| e.tool == "snippet_delete").collect();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].refused && rows[0].count == 0);
        assert!(!rows[1].refused && rows[1].count == 3);
        assert!(rows.iter().all(|e| e.ids.is_empty()));
        let wire = serde_json::to_string(&log).unwrap();
        for never in ["One", "Two", "Three", "text of", "Old"] {
            assert!(!wire.contains(never), "{never} is in the log: {wire}");
        }
    }

    /// #359 review: a change that went through by trust promised Undo. While the person's own
    /// Undo is open it is not made (busy, as an import), and after Revoke it is refused; with
    /// the trust held it is made and offers Undo, and the trusted changes share one Undo step.
    #[test]
    fn a_trusted_change_is_made_only_with_undo_and_only_while_the_trust_holds() {
        let (mut app, tx, ctx) = app_with_link();
        let (mine, other) = {
            let mut s = app.store.lock_or_recover();
            s.settings.ai_tools.enabled = true;
            s.settings.ai_tools.add_client(
                "Claude Desktop",
                &[(
                    clipcraft_model::ai_tools::Scope::SnippetsRead,
                    clipcraft_model::ai_tools::Grant::Always,
                )],
                jiff::Timestamp::now(),
            );
            s.ai_confirm.trust("c1", crate::store::now_secs());
            (
                s.add_text_snippet(None, "Mine", "text"),
                s.add_text_snippet(None, "Other", "text"),
            )
        };
        let send = |app: &mut crate::app::ShelfApp, id: u64, title: &str| {
            let (reply, answer) = channel();
            tx.send(UiRequest {
                command: Command::SnippetUpdate(clipcraft_bridge::write::SnippetUpdate {
                    id,
                    title: Some(title.into()),
                    content: None,
                    description: None,
                    lang: None,
                    folder: None,
                }),
                reply,
                expires: Instant::now() + Duration::from_secs(5),
                allow_clipboard: false,
                who: Some(who()),
                asked: true,
                window: None,
                allowed: ai_bridge::Allowed {
                    batch: Some(99),
                    trusted: true,
                },
            })
            .unwrap();
            app.handle_control(&ctx);
            answer.try_recv().expect("answered in the same frame")
        };
        let title = |app: &crate::app::ShelfApp, id: u64| {
            app.store
                .lock_or_recover()
                .snippet(id)
                .map(|(_, s)| s.title.clone())
        };
        // The person's own Undo is open: the trusted change waits, and their Undo stays.
        let gone = app
            .store
            .lock_or_recover()
            .add_text_snippet(None, "Bin", "x");
        app.delete_snippet(&ctx, gone);
        let e = send(&mut app, mine, "Renamed").unwrap_err();
        assert_eq!(e.code, ErrorCode::Busy);
        assert_eq!(title(&app, mine).as_deref(), Some("Mine"));
        app.undo_delete(&ctx);
        assert!(app.store.lock_or_recover().snippet(gone).is_some());
        // Now it is made, with Undo, and the next trusted change joins that Undo.
        send(&mut app, mine, "Renamed").unwrap();
        send(&mut app, other, "Renamed too").unwrap();
        assert!(app.undo_open(&ctx));
        app.undo_delete(&ctx);
        assert_eq!(title(&app, mine).as_deref(), Some("Mine"));
        assert_eq!(title(&app, other).as_deref(), Some("Other"));
        // Revoked since it was checked: refused, nothing changed.
        app.real_store().lock_or_recover().ai_confirm.revoke("c1");
        let e = send(&mut app, mine, "Late").unwrap_err();
        assert_eq!(e.code, ErrorCode::Denied);
        assert_eq!(title(&app, mine).as_deref(), Some("Mine"));
    }

    /// #319: the snippets a tool imports are added by the window, marked, and Undo takes them
    /// out again with the folder that was made for them.
    #[test]
    fn imported_snippets_offer_undo_and_undo_takes_them_and_their_folder_out() {
        let (mut app, tx, ctx) = app_with_link();
        let text = serde_json::json!([{"id": 1, "name": "Imported for the test", "enabled": true,
            "snippets": [{"id": 2, "title": "One", "content": "one", "uses": 0}]}])
        .to_string();
        let command = Command::SnippetsImport(clipcraft_bridge::files::ImportParams {
            name: "a.json".into(),
            text,
            dry_run: false,
        });
        let r = ask_allowed(&mut app, &ctx, &tx, command);
        assert!(
            matches!(&r, Ok(Reply::ImportPlan(p)) if p.applied && p.add == 1),
            "{r:?}"
        );
        let here = |app: &crate::app::ShelfApp| {
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .any(|f| f.name == "Imported for the test")
        };
        assert!(here(&app));
        assert!(app.undo_open(&ctx));
        assert!(
            app.toasts
                .undo
                .as_ref()
                .unwrap()
                .deleted
                .label()
                .contains("imported"),
            "it says what it undoes"
        );
        app.undo_delete(&ctx);
        assert!(!here(&app), "the folder made for it went too");
    }

    /// The import question promises Undo; while the person's own Undo is open (a tool must not
    /// take it away) the import is not made, and the person's Undo still works.
    #[test]
    fn an_import_waits_while_the_persons_own_undo_is_open() {
        let (mut app, tx, ctx) = app_with_link();
        let mine =
            app.store
                .lock_or_recover()
                .add_text_snippet(None, "Mine", "the person wrote this");
        app.delete_snippet(&ctx, mine);
        assert!(app.undo_open(&ctx));
        let text = serde_json::json!([{"id": 1, "name": "Imported while busy", "enabled": true,
            "snippets": [{"id": 2, "title": "One", "content": "one", "uses": 0}]}])
        .to_string();
        let command = Command::SnippetsImport(clipcraft_bridge::files::ImportParams {
            name: "a.json".into(),
            text,
            dry_run: false,
        });
        let r = ask_allowed(&mut app, &ctx, &tx, command);
        assert!(matches!(&r, Err(e) if e.code == ErrorCode::Busy), "{r:?}");
        assert!(
            !app.store
                .lock_or_recover()
                .folders
                .iter()
                .any(|f| f.name == "Imported while busy"),
            "nothing was added"
        );
        app.undo_delete(&ctx);
        assert!(app.store.lock_or_recover().snippet(mine).is_some());
    }

    /// Review of #316: a tool's write never takes away the Undo of something the person did
    /// (here a deletion they may still want back); with no Undo of theirs open, it offers its own.
    #[test]
    fn a_tools_write_keeps_the_persons_own_undo() {
        use clipcraft_bridge::write::SnippetCreate;
        let (mut app, tx, ctx) = app_with_link();
        let id =
            app.store
                .lock_or_recover()
                .add_text_snippet(None, "Mine", "the person wrote this");
        app.delete_snippet(&ctx, id);
        assert!(app.undo_open(&ctx));
        let command = Command::SnippetCreate(SnippetCreate {
            title: "From a tool".into(),
            content: "text".into(),
            folder: None,
            description: None,
            lang: None,
        });
        assert!(matches!(
            ask_as(&mut app, &ctx, &tx, command, Some(who())),
            Ok(Reply::Saved(_))
        ));
        assert!(matches!(
            app.toasts.undo.as_ref().map(|u| &u.deleted),
            Some(crate::undo::Deleted::Snippet(_))
        ));
        app.undo_delete(&ctx);
        assert!(
            app.store.lock_or_recover().snippet(id).is_some(),
            "it came back"
        );
    }

    /// #316: the whole path of a change to a snippet the tool did not make: checked, the window
    /// brought forward and the question shown, the answer, then the change by the window.
    #[test]
    fn a_change_to_a_snippet_waits_for_the_person_then_goes_through_the_window() {
        use clipcraft_bridge::auth::{Caller, Transport};
        use clipcraft_bridge::write::SnippetUpdate;
        let (mut app, tx, ctx) = app_with_link();
        let (id, creds) = {
            let mut s = app.store.lock_or_recover();
            s.settings.ai_tools.enabled = true;
            let client = s.settings.ai_tools.add_client(
                "Claude Desktop",
                &[
                    (
                        clipcraft_model::ai_tools::Scope::SnippetsRead,
                        clipcraft_model::ai_tools::Grant::Always,
                    ),
                    (
                        clipcraft_model::ai_tools::Scope::SnippetsWrite,
                        clipcraft_model::ai_tools::Grant::Always,
                    ),
                ],
                jiff::Timestamp::from_second(1_000).unwrap(),
            );
            let id = s.add_text_snippet(None, "Mine", "the person wrote this");
            (
                id,
                clipcraft_bridge::ai::Credentials {
                    client_id: client,
                    token: "t".into(),
                },
            )
        };
        let exec = AppExecutor {
            store: Arc::clone(&app.store),
            ui: tx,
            ctx: ctx.clone(),
            asks: ai_bridge::window::Asks::default(),
        };
        let store = Arc::clone(&app.store);
        let answer = std::thread::spawn(move || {
            let client = ClientInfo::new("t", None);
            let caller = Caller {
                client: &client,
                credentials: Some(&creds),
                transport: Transport::LocalSocket,
            };
            exec.execute(
                &caller,
                Command::SnippetUpdate(SnippetUpdate {
                    id,
                    title: None,
                    content: Some("rewritten".into()),
                    description: None,
                    lang: None,
                    folder: None,
                }),
            )
        });
        // The question waits in the store; nothing has changed while it does.
        let mut asked = false;
        for _ in 0..400 {
            if store.lock_or_recover().ai_confirm.first().is_some() {
                asked = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(asked, "the person was asked");
        assert_eq!(
            store.lock_or_recover().snippet(id).unwrap().1.content,
            "the person wrote this"
        );
        // The window comes forward for it (the frame that sees a new question).
        assert!(store.lock_or_recover().ai_confirm.take_news());
        assert!(!store.lock_or_recover().ai_confirm.take_news(), "once");
        store.lock_or_recover().ai_confirm.answer_all(true);
        let mut reply = None;
        for _ in 0..400 {
            app.handle_control(&ctx);
            if answer.is_finished() {
                reply = Some(answer.join().unwrap());
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(reply, Some(Ok(Reply::Saved(_)))), "{reply:?}");
        assert_eq!(
            store.lock_or_recover().snippet(id).unwrap().1.content,
            "rewritten"
        );
        // Undo brings the person's words back.
        assert!(app.undo_open(&ctx));
        app.undo_delete(&ctx);
        assert_eq!(
            store.lock_or_recover().snippet(id).unwrap().1.content,
            "the person wrote this"
        );
    }

    #[test]
    fn the_window_clears_copies_and_shows_what_a_script_asked_for() {
        let (mut app, tx, ctx) = app_with_link();
        // Sample data: a few items, some pinned.
        let (before, pinned) = {
            let s = app.store.lock_or_recover();
            (s.clips.len(), s.clips.iter().filter(|c| c.pinned).count())
        };
        assert!(before > pinned && pinned > 0, "the sample has both");
        app.store.lock_or_recover().settings.confirm_clear = true;
        let cleared = ask(&mut app, &ctx, &tx, Command::Clear { keep_pinned: true });
        assert_eq!(
            cleared,
            Ok(Reply::Cleared {
                removed: (before - pinned) as u64
            })
        );
        assert_eq!(app.store.lock_or_recover().clips.len(), pinned);
        assert!(
            !app.dialogs.confirm_clear,
            "a script is never asked to confirm"
        );
        assert_eq!(
            ask(&mut app, &ctx, &tx, Command::Clear { keep_pinned: false }).map_err(|e| e.code),
            Err(ErrorCode::Unsupported)
        );

        let copied = ask(
            &mut app,
            &ctx,
            &tx,
            Command::Copy {
                text: "a script's secret".into(),
                keep: Keep::Temporary,
            },
        );
        assert_eq!(
            copied,
            Ok(Reply::Copied {
                clipboard: true,
                saved: true
            })
        );
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("a script's secret")
        );
        let s = app.store.lock_or_recover();
        let kept = s
            .clips
            .iter()
            .find(|c| matches!(&c.data, ClipData::Text(t) if t == "a script's secret"));
        assert!(kept.is_some_and(|c| c.sensitive.is_some() && c.expires_at.is_some()));
        assert!(
            s.clipboard_wipes
                .iter()
                .any(|(h, _)| *h == hash_text("a script's secret"))
                || !s.settings.clear_clipboard_on_expire
        );
    }

    /// A new pairing request brings the page where the person answers it forward.
    #[test]
    fn a_pairing_request_brings_settings_ai_tools_forward() {
        let (mut app, tx, ctx) = app_with_link();
        app.tab = crate::app::Tab::History;
        let r = ask(
            &mut app,
            &ctx,
            &tx,
            Command::AiPair {
                scopes: Vec::new(),
                claim: String::new(),
            },
        );
        assert_eq!(r, Ok(Reply::Done));
        assert_eq!(app.tab, crate::app::Tab::Settings);
        assert_eq!(app.settings.section, crate::settings_ui::Section::AiTools);
    }

    /// What an AI tool asks reads the real data and does not end a tour's practice mode; the
    /// clipboard is read only when the request says the client may.
    #[test]
    fn a_render_for_an_ai_tool_leaves_practice_alone_and_reads_the_clipboard_only_when_allowed() {
        let (mut app, tx, ctx) = app_with_link();
        let id = {
            let mut s = app.store.lock_or_recover();
            s.folders = vec![clipcraft_model::Folder {
                id: 1,
                name: "F".into(),
                enabled: true,
                snippets: vec![clipcraft_model::Snippet {
                    id: 5,
                    title: "T".into(),
                    content: "Clip: {clipboard}".into(),
                    ..clipcraft_model::Snippet::default()
                }],
                ..clipcraft_model::Folder::default()
            }];
            5
        };
        let render = |app: &mut crate::app::ShelfApp, allow: bool| {
            ask_with(
                app,
                &ctx,
                &tx,
                Command::SnippetRender {
                    id,
                    answers: Default::default(),
                },
                allow,
            )
        };
        for allow in [false, true] {
            let Ok(Reply::Rendered(r)) = render(&mut app, allow) else {
                panic!("not a render")
            };
            // The test app has no system clipboard: with or without the grant, `{clipboard}` is
            // left as written (the grant is what lets a real one be read).
            assert_eq!(r.text, "Clip: {clipboard}");
            assert_eq!(r.unfilled, ["clipboard"]);
        }
        assert!(!app.practising());
    }

    #[test]
    fn show_opens_the_popup_or_the_window_as_settings_say() {
        let (mut app, tx, ctx) = app_with_link();
        app.store.lock_or_recover().settings.open_mode = OpenMode::Popup;
        assert_eq!(ask(&mut app, &ctx, &tx, Command::Show), Ok(Reply::Done));
        assert!(app.popup.open.is_some());
        let (mut app, tx, ctx) = app_with_link();
        app.store.lock_or_recover().settings.open_mode = OpenMode::Window;
        app.tab = crate::app::Tab::Settings;
        assert_eq!(ask(&mut app, &ctx, &tx, Command::Show), Ok(Reply::Done));
        assert!(app.popup.open.is_none());
        assert_eq!(app.tab, crate::app::Tab::History);
    }

    #[test]
    fn a_request_the_connection_gave_up_on_is_not_run() {
        let (mut app, tx, ctx) = app_with_link();
        let (reply, answer) = channel();
        tx.send(UiRequest {
            command: Command::Clear { keep_pinned: true },
            reply,
            expires: Instant::now() - Duration::from_secs(1),
            allow_clipboard: false,
            who: None,
            asked: false,
            window: None,
            allowed: ai_bridge::Allowed::default(),
        })
        .unwrap();
        let before = app.store.lock_or_recover().clips.len();
        app.handle_control(&ctx);
        assert_eq!(
            answer.try_recv().unwrap().map_err(|e| e.code),
            Err(ErrorCode::Busy)
        );
        assert_eq!(app.store.lock_or_recover().clips.len(), before);
    }

    // ---- the real socket ------------------------------------------------------------

    #[cfg(unix)]
    mod socket {
        use super::*;
        use clipcraft_bridge::client::call;
        use clipcraft_bridge::endpoint;
        use clipcraft_bridge::protocol::Request;
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::UnixStream;

        /// A short folder: a socket's path has a limit of about 100 bytes.
        fn dir(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("cc-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            d
        }

        fn mode(p: &Path) -> u32 {
            std::fs::metadata(p).unwrap().permissions().mode() & 0o777
        }

        /// Answers each window command on its own thread, as the UI would, with no window.
        fn serve_ui(requests: Receiver<UiRequest>) {
            std::thread::spawn(move || {
                while let Ok(r) = requests.recv() {
                    let _ = r.reply.send(Ok(Reply::Done));
                }
            });
        }

        #[test]
        fn only_the_owner_can_open_the_socket_and_the_folder() {
            let d = dir("modes");
            let s = store();
            let (ui, requests) = channel();
            serve_ui(requests);
            let exec = Arc::new(AppExecutor {
                store: Arc::clone(&s),
                ui,
                ctx: egui::Context::default(),
                asks: ai_bridge::window::Asks::default(),
            });
            let l = listen(&d).unwrap();
            spawn_server(l, authorizer(&s, false), exec).unwrap();
            assert_eq!(mode(&d), 0o700);
            assert_eq!(mode(&endpoint::socket_path(&d)), 0o600);
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn the_commands_run_over_a_real_socket_and_the_store_changes() {
            let d = dir("run");
            let s = store();
            let (ui, requests) = channel();
            serve_ui(requests);
            let exec = Arc::new(AppExecutor {
                store: Arc::clone(&s),
                ui,
                ctx: egui::Context::default(),
                asks: ai_bridge::window::Asks::default(),
            });
            spawn_server(listen(&d).unwrap(), authorizer(&s, false), exec).unwrap();
            let send = |command: Command| {
                let stream = UnixStream::connect(endpoint::socket_path(&d)).unwrap();
                call(
                    stream,
                    &Request::new(7, ClientInfo::new("tests", None), command),
                )
                .unwrap()
            };
            assert_eq!(
                send(Command::Pause).outcome,
                Ok(Reply::State {
                    saving: false,
                    skip_next: false
                })
            );
            assert!(s.lock_or_recover().paused);
            assert_eq!(
                send(Command::SkipNext).outcome,
                Ok(Reply::State {
                    saving: false,
                    skip_next: true
                })
            );
            assert_eq!(
                send(Command::Resume).outcome,
                Ok(Reply::State {
                    saving: true,
                    skip_next: true
                })
            );
            // Through the UI link.
            assert_eq!(send(Command::Show).outcome, Ok(Reply::Done));
            // The app is never ended from outside.
            assert_eq!(
                send(Command::Shutdown).outcome.map_err(|e| e.code),
                Err(ErrorCode::Denied)
            );
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_second_listener_is_refused_and_a_stale_socket_is_replaced() {
            let d = dir("twice");
            let first = listen(&d).unwrap();
            assert!(matches!(listen(&d), Err(ListenError::AlreadyRunning)));
            drop(first);
            // Nobody listens any more, but the file is still there: an app that was killed.
            assert!(endpoint::socket_path(&d).exists());
            assert!(UnixStream::connect(endpoint::socket_path(&d)).is_err());
            assert!(listen(&d).is_ok());
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn something_that_is_not_a_socket_is_left_alone() {
            let d = dir("file");
            std::fs::create_dir_all(&d).unwrap();
            let path = endpoint::socket_path(&d);
            std::fs::write(&path, b"mine").unwrap();
            assert!(matches!(listen(&d), Err(ListenError::Io(_))));
            assert_eq!(std::fs::read(&path).unwrap(), b"mine");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_client_that_hangs_up_or_sends_nonsense_does_not_stop_the_server() {
            use std::io::Write;
            let d = dir("junk");
            let (ui, requests) = channel();
            serve_ui(requests);
            let s = store();
            let exec = Arc::new(AppExecutor {
                store: Arc::clone(&s),
                ui,
                ctx: egui::Context::default(),
                asks: ai_bridge::window::Asks::default(),
            });
            spawn_server(listen(&d).unwrap(), authorizer(&s, false), exec).unwrap();
            let path = endpoint::socket_path(&d);
            drop(UnixStream::connect(&path).unwrap());
            let mut junk = UnixStream::connect(&path).unwrap();
            junk.write_all(b"\xff\xfe not json at all\n").unwrap();
            drop(junk);
            let stream = UnixStream::connect(&path).unwrap();
            let reply = call(
                stream,
                &Request::new(1, ClientInfo::new("tests", None), Command::Status),
            )
            .unwrap();
            assert!(matches!(reply.outcome, Ok(Reply::Status(_))));
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    // ---- the file window (#358)

    use ai_bridge::window::{self, FilePicker, Which, WindowAsk};
    use std::cell::Cell;
    use std::rc::Rc;

    /// A picker of the test's own: no real window. It says what the person "chose" and counts
    /// how many windows were shown.
    struct Fake {
        save: Option<PathBuf>,
        open: Option<PathBuf>,
        shown: Rc<Cell<u32>>,
    }

    impl FilePicker for Fake {
        fn save(&self, suggested: &str) -> Option<PathBuf> {
            self.shown.set(self.shown.get() + 1);
            assert!(suggested.starts_with("clipcraft-snippets-") && suggested.ends_with(".json"));
            self.save.clone()
        }
        fn open(&self) -> Option<PathBuf> {
            self.shown.set(self.shown.get() + 1);
            self.open.clone()
        }
    }

    fn pick(save: Option<&Path>, open: Option<&Path>) -> Rc<Cell<u32>> {
        let shown = Rc::new(Cell::new(0));
        window::use_picker(Fake {
            save: save.map(Path::to_path_buf),
            open: open.map(Path::to_path_buf),
            shown: Rc::clone(&shown),
        });
        shown
    }

    fn ask_window() -> WindowAsk {
        WindowAsk {
            _slot: Asks::default().take(Which::Export).unwrap(),
            picked: Arc::default(),
        }
    }

    use ai_bridge::window::Asks;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cc-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn export_ask() -> Command {
        Command::SnippetsExportAsk(clipcraft_bridge::files::ExportParams { folder: None })
    }

    fn import_ask(dry_run: bool) -> Command {
        Command::SnippetsImportAsk(clipcraft_bridge::files::ImportAskParams { dry_run })
    }

    fn in_a_second() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    /// The person chooses where the export goes; ClipCraft writes that file and the tool is told
    /// only that it was saved, with counts, never where.
    #[test]
    fn an_export_through_the_window_is_written_where_the_person_chose_and_no_path_is_told() {
        let (mut app, _tx, ctx) = app_with_link();
        let dir = scratch("export");
        let target = dir.join("mine.json");
        let shown = pick(Some(&target), None);
        let r = app
            .run_file_window(&ctx, &export_ask(), &ask_window(), in_a_second())
            .unwrap();
        assert_eq!(shown.get(), 1);
        assert!(matches!(r, Reply::FileWindow(a) if a.saved), "{r:?}");
        let text = std::fs::read_to_string(&target).unwrap();
        assert!(
            serde_json::from_str::<serde_json::Value>(&text).is_ok(),
            "{text}"
        );
        // No path on the wire, and no temporary file left beside the result.
        let wire = String::from_utf8(clipcraft_bridge::protocol::encode_response(&Response::ok(
            1, r,
        )))
        .unwrap();
        assert!(
            !wire.contains("mine") && !wire.contains(dir.to_str().unwrap()),
            "{wire}"
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // The system's window asked about replacing; if the person said yes, the file is replaced
        // whole.
        std::fs::write(&target, "old").unwrap();
        let r = app
            .run_file_window(&ctx, &export_ask(), &ask_window(), in_a_second())
            .unwrap();
        assert!(matches!(r, Reply::FileWindow(a) if a.saved));
        assert_ne!(std::fs::read_to_string(&target).unwrap(), "old");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelling_the_window_writes_nothing_and_says_so() {
        let (mut app, _tx, ctx) = app_with_link();
        let shown = pick(None, None);
        let r = app
            .run_file_window(&ctx, &export_ask(), &ask_window(), in_a_second())
            .unwrap();
        assert_eq!(
            r,
            Reply::FileWindow(clipcraft_bridge::files::WindowAnswer::cancelled())
        );
        let r = app
            .run_file_window(&ctx, &import_ask(true), &ask_window(), in_a_second())
            .unwrap();
        assert!(matches!(r, Reply::FileWindow(a) if !a.saved));
        assert_eq!(shown.get(), 2);
    }

    /// No window opens while ClipCraft is busy: a practice tour, another dialog, the person's own
    /// Undo (for an import, which promises Undo). The picker is never asked.
    #[test]
    fn no_file_window_opens_while_clipcraft_is_busy() {
        let (mut app, _tx, ctx) = app_with_link();
        let dir = scratch("busy");
        let file = dir.join("a.json");
        let shown = pick(Some(&file), Some(&file));
        let busy = |app: &mut crate::app::ShelfApp, c: &Command| {
            app.run_file_window(&ctx, c, &ask_window(), in_a_second())
                .unwrap_err()
                .code
        };
        // Another dialog.
        app.dialogs.confirm_clear = true;
        assert_eq!(busy(&mut app, &export_ask()), ErrorCode::Busy);
        assert_eq!(busy(&mut app, &import_ask(true)), ErrorCode::Busy);
        app.dialogs.confirm_clear = false;
        // A practice tour.
        app.enter_practice(&ctx, None);
        assert!(app.practising());
        assert_eq!(busy(&mut app, &export_ask()), ErrorCode::Busy);
        assert_eq!(busy(&mut app, &import_ask(false)), ErrorCode::Busy);
        assert_eq!(shown.get(), 0, "no window was shown");
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One window per tool: a call while one is open is `busy`, and the slot is free again when
    /// the call and its request are gone.
    #[test]
    fn a_second_window_of_a_tool_is_busy_until_the_first_is_gone() {
        let asks = Asks::default();
        let first = asks.take(Which::Export).unwrap();
        assert_eq!(asks.take(Which::Export).unwrap_err().code, ErrorCode::Busy);
        // The other tool has its own.
        let other = asks.take(Which::Import).unwrap();
        // The request still holds it after the call let go.
        let held = Arc::clone(&first);
        drop(first);
        assert!(asks.take(Which::Export).is_err());
        drop(held);
        assert!(asks.take(Which::Export).is_ok());
        drop(other);
        assert!(asks.take(Which::Import).is_ok());
    }

    /// A tool whose window the person cancelled waits before it asks again; others do not (#368).
    #[test]
    fn a_tool_whose_window_was_cancelled_waits_before_asking_again() {
        let asks = Asks::default();
        assert!(asks.check_cooldown("c1").is_ok());
        asks.note_cancel("c1");
        assert_eq!(asks.check_cooldown("c1").unwrap_err().code, ErrorCode::Busy);
        assert!(asks.check_cooldown("c2").is_ok());
    }

    #[test]
    fn an_import_through_the_window_reads_the_chosen_file_and_leaves_it_for_the_question() {
        let (mut app, _tx, ctx) = app_with_link();
        let dir = scratch("import");
        let file = dir.join("snippets.json");
        std::fs::write(
            &file,
            r#"[{"name":"F","snippets":[{"title":"t","content":"c"}]}]"#,
        )
        .unwrap();
        pick(None, Some(&file));
        let window = ask_window();
        let r = app
            .run_file_window(&ctx, &import_ask(true), &window, in_a_second())
            .unwrap();
        assert!(matches!(r, Reply::FileWindow(a) if a.saved));
        let got = window.picked.lock_or_recover().take().unwrap();
        assert_eq!(got.name, "snippets.json");
        assert!(got.text.contains("\"content\""));
        // A file that is not a snippets file, one that is too long and one that is not text are
        // refused before anything is asked.
        let txt = dir.join("a.txt");
        std::fs::write(&txt, "x").unwrap();
        let big = dir.join("big.json");
        std::fs::write(
            &big,
            vec![b'a'; clipcraft_bridge::files::MAX_FILE_BYTES + 1],
        )
        .unwrap();
        let bin = dir.join("bin.json");
        std::fs::write(&bin, [0xff, 0xfe, 0x00]).unwrap();
        for (bad, code) in [
            (&txt, ErrorCode::BadRequest),
            (&big, ErrorCode::TooLarge),
            (&bin, ErrorCode::BadRequest),
            (&dir, ErrorCode::BadRequest),
        ] {
            pick(None, Some(bad));
            let w = ask_window();
            let e = app
                .run_file_window(&ctx, &import_ask(true), &w, in_a_second())
                .unwrap_err();
            assert_eq!(e.code, code, "{bad:?}");
            assert!(w.picked.lock_or_recover().is_none());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A person who took longer than the tool waited is not acted on (the tool was told it
    /// failed): an import reads nothing, an export writes nothing, and the person is told.
    #[test]
    fn a_window_left_open_past_the_tools_wait_reads_and_writes_nothing() {
        let (mut app, _tx, ctx) = app_with_link();
        let dir = scratch("late");
        let file = dir.join("s.json");
        std::fs::write(&file, "[]").unwrap();
        let target = dir.join("new.json");
        pick(Some(&target), Some(&file));
        let w = ask_window();
        let late = Instant::now() - Duration::from_secs(1);
        let e = app
            .run_file_window(&ctx, &import_ask(true), &w, late)
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Busy);
        assert!(w.picked.lock_or_recover().is_none());
        assert!(app.toasts.current.is_some(), "the person is told");
        app.toasts.current = None;
        let e = app
            .run_file_window(&ctx, &export_ask(), &ask_window(), late)
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Busy);
        assert!(
            !target.exists(),
            "nothing is written after the tool gave up"
        );
        assert!(app.toasts.current.is_some(), "the person is told");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ClipCraft's own data folder is never written for a tool, even if the person points there.
    #[test]
    fn an_export_is_never_written_into_the_data_folder() {
        let dir = scratch("data");
        let s = Arc::new(Mutex::new(Store::empty(Some(dir.clone()))));
        let p = clipcraft_bridge::files::ExportParams { folder: None };
        let e = window::write_export(&s, &p, &dir.join("x.json")).unwrap_err();
        assert_eq!(e.code, ErrorCode::Failed);
        assert!(!dir.join("x.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With no window (`--headless`) a call for one is `unsupported`.
    #[test]
    fn a_run_with_no_window_cannot_show_a_file_window() {
        let s = store();
        let client = ClientInfo::new("t", None);
        let caller = Caller {
            client: &client,
            credentials: None,
            transport: Transport::LocalSocket,
        };
        for c in [export_ask(), import_ask(true)] {
            let r = ai_bridge::handle(&s, &caller, &c, true).unwrap();
            assert_eq!(r.unwrap_err().code, ErrorCode::Unsupported);
        }
    }
}
