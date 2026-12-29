//! Showing and hiding the window so that keyboard focus returns to the app the
//! person was using (needed for "paste after choosing").

use eframe::egui::{self, ViewportCommand};

/// Show a folder in the system's file manager (Finder, Explorer, …). Only an existing
/// directory is opened: a file, or on macOS an app or other bundle (a directory too), would
/// be launched instead of shown. Returns false when nothing was opened.
pub fn open_folder(path: &std::path::Path) -> bool {
    if !is_plain_folder(path) {
        return false;
    }
    #[cfg(target_os = "macos")]
    return objc2::rc::autoreleasepool(|_| {
        objc2_foundation::NSURL::from_directory_path(path)
            .is_some_and(|url| objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url))
    });
    // ShellExecuteW opens a directory in Explorer without starting `explorer` from the PATH.
    #[cfg(target_os = "windows")]
    return shell_open(path.as_os_str());
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    return std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .is_ok();
}

/// What `reveal` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal {
    /// The file manager was asked to show it.
    Shown,
    /// There is no file or folder there.
    Missing,
    /// It is there, but the file manager could not be started.
    Failed,
}

/// Show a file or folder in the system's file manager, selected on macOS and inside its folder
/// elsewhere. Never opens or runs it: this is the one place a copied path is looked at, and only
/// when the person asks (#226). A link at the end of the path is not followed to check it.
pub fn reveal(path: &std::path::Path) -> Reveal {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Reveal::Missing;
    };
    #[cfg(target_os = "macos")]
    let shown = {
        let _ = &meta;
        objc2::rc::autoreleasepool(|_| {
            let Some(url) = path
                .to_str()
                .map(objc2_foundation::NSString::from_str)
                .map(|s| objc2_foundation::NSURL::fileURLWithPath(&s))
            else {
                return false;
            };
            let urls = objc2_foundation::NSArray::from_slice(&[&*url]);
            objc2_app_kit::NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&urls);
            true
        })
    };
    // The folder that holds it (or the folder itself): a file is shown by its place, never run.
    #[cfg(not(target_os = "macos"))]
    let shown = {
        let folder = if meta.is_dir() {
            Some(path)
        } else {
            path.parent()
        };
        match folder {
            None => false,
            #[cfg(target_os = "windows")]
            Some(f) => shell_open(f.as_os_str()),
            #[cfg(not(target_os = "windows"))]
            Some(f) => std::process::Command::new("xdg-open")
                .arg(f)
                .spawn()
                .is_ok(),
        }
    };
    if shown { Reveal::Shown } else { Reveal::Failed }
}

/// An existing directory that the file manager shows rather than runs.
fn is_plain_folder(path: &std::path::Path) -> bool {
    path.is_dir() && !is_package(path)
}

/// macOS: is this folder a package (an .app, a .bundle, ...) that Finder shows as one file?
/// A path that isn't UTF-8 counts as one, so it is never opened as a folder.
#[cfg(target_os = "macos")]
fn is_package(path: &std::path::Path) -> bool {
    let Some(full) = path.to_str() else {
        return true;
    };
    objc2::rc::autoreleasepool(|_| {
        objc2_app_kit::NSWorkspace::sharedWorkspace()
            .isFilePackageAtPath(&objc2_foundation::NSString::from_str(full))
    })
}

/// Elsewhere there are no packages: every folder is a plain folder.
#[cfg(not(target_os = "macos"))]
fn is_package(_path: &std::path::Path) -> bool {
    false
}

/// On macOS links and settings pages are opened in-process with NSWorkspace, never by
/// spawning `/usr/bin/open`: under the hardened runtime that child process turns into an
/// Apple Events request, which macOS refuses without the automation entitlement.
#[cfg(target_os = "macos")]
fn mac_open_url(url: &str) -> bool {
    objc2::rc::autoreleasepool(|_| {
        let Some(url) =
            objc2_foundation::NSURL::URLWithString(&objc2_foundation::NSString::from_str(url))
        else {
            return false;
        };
        objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url)
    })
}

/// Only https links are ever opened from the app.
#[cfg(any(not(feature = "app-store"), test))]
fn is_web_link(url: &str) -> bool {
    url.starts_with("https://")
}

/// What macOS calls the Privacy & Security pane that lets an app control other apps. Apple
/// renamed it in macOS 27 and again in 27.3 (support.apple.com/en-us/149699).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "used on macOS only; the tests run it everywhere")
)]
pub(crate) enum PermissionPane {
    /// macOS 26 and earlier.
    Accessibility,
    /// macOS 27.0 to 27.2.
    DeviceControl,
    /// macOS 27.3 and later.
    ProtectionOverride,
}

impl PermissionPane {
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "used on macOS only; the tests run it everywhere")
    )]
    pub(crate) fn for_macos(major: isize, minor: isize) -> Self {
        match (major, minor) {
            (..=26, _) => Self::Accessibility,
            (27, ..=2) => Self::DeviceControl,
            _ => Self::ProtectionOverride,
        }
    }

    /// The pane's English name, the key of its translation.
    pub(crate) fn english_name(self) -> &'static str {
        match self {
            Self::Accessibility => "Accessibility",
            Self::DeviceControl => "Device Control and Data Access",
            Self::ProtectionOverride => "System & App Protection Override",
        }
    }
}

/// The pane's name on this computer, in the app's language. Only macOS has one; the check
/// pictures of the other systems show the first name.
pub fn permission_pane_name() -> &'static str {
    #[cfg(target_os = "macos")]
    let pane = {
        let v = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
        PermissionPane::for_macos(v.majorVersion, v.minorVersion)
    };
    #[cfg(not(target_os = "macos"))]
    let pane = PermissionPane::Accessibility;
    crate::i18n::t(pane.english_name())
}

/// The System Settings page where the permission to paste is switched on. The anchor keeps the
/// pane's first name.
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "used on macOS only; the tests run it everywhere")
)]
const ACCESSIBILITY_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

/// Open a web page in the default browser. Only https links: nothing else is ever opened.
/// Returns false when the page could not be opened.
#[cfg(any(not(feature = "app-store"), test))]
pub fn open_url(url: &str) -> bool {
    if !is_web_link(url) {
        return false;
    }
    launch(url)
}

/// Open an AI app's own "add this server" link (#370): only one that starts with a scheme the
/// gallery's table has (`cursor://`, `lmstudio://`, `vscode:`), as one address with no space or
/// control character. Never a web page. Returns false when it was refused or couldn't be
/// opened.
pub fn open_app_link(url: &str) -> bool {
    let known = crate::ai_apps::link_schemes()
        .iter()
        .any(|s| url.starts_with(s));
    known && url.is_ascii() && !url.chars().any(|c| c.is_control() || c == ' ') && launch(url)
}

/// A link someone copied, http or https, as one address: no spaces or control characters, and no
/// user name or password in front of the host.
fn is_copied_web_link(url: &str) -> bool {
    url == url.trim() && clipcraft_text::link::parse(url).is_some()
}

/// Open a link the person copied, in the default browser (#222): http or https only, and only on
/// an explicit action (a key or a button, never Enter). It is a separate path from `open_url`,
/// which stays limited to the project's own release pages. Returns false when it was refused
/// or couldn't be opened.
pub fn open_link(url: &str) -> bool {
    is_copied_web_link(url) && launch(url)
}

/// Hand an address to the system's browser.
fn launch(url: &str) -> bool {
    #[cfg(target_os = "macos")]
    return mac_open_url(url);
    // The shell API takes the link as one string: no `cmd /C start` (which would read the & in
    // a link as a second command), no `rundll32`, no script host.
    #[cfg(target_os = "windows")]
    return shell_open(std::ffi::OsStr::new(url));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    return std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .is_ok();
}

/// The UTF-16 form Win32 wants: the text followed by one NUL. `None` when the text holds a NUL
/// of its own, which the call would read as the end of the string and so act on a shorter one.
#[cfg_attr(
    not(target_os = "windows"),
    allow(
        dead_code,
        reason = "used on Windows only; the tests run it everywhere"
    )
)]
fn wide_nul(text: &str) -> Option<Vec<u16>> {
    (!text.contains('\0')).then(|| text.encode_utf16().chain(Some(0)).collect())
}

/// Windows: the named pipe of the control channel (#233, `control.rs`). Only the person who runs
/// ClipCraft may open it (its security descriptor allows that one user's SID and nobody else),
/// remote clients are refused, and the first instance is made with `FILE_FLAG_FIRST_PIPE_INSTANCE`
/// so a program that already made a pipe of that name is noticed instead of being served.
#[cfg(target_os = "windows")]
#[allow(
    unsafe_code,
    reason = "Win32 named pipe and security calls (windows-sys)"
)]
pub(crate) mod pipe {
    use std::fs::File;
    use std::io::{self, Read, Write};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
    };

    /// The text form of the SID of the user this process runs as (`S-1-5-21-...`).
    fn current_user_sid() -> io::Result<String> {
        use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
        use windows_sys::Win32::Security::{
            GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        let mut raw: HANDLE = std::ptr::null_mut();
        // SAFETY: GetCurrentProcess is a pseudo-handle that needs no closing; OpenProcessToken
        // writes the new token handle to `raw`, which is a valid place for it.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut raw) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is a token handle just opened and owned by nobody else; the wrapper closes it.
        let token = unsafe { OwnedHandle::from_raw_handle(raw as RawHandle) };
        let token = token.as_raw_handle() as HANDLE;
        let mut len = 0u32;
        // SAFETY: a null buffer of length 0 only asks for the size, which is written to `len`.
        unsafe { GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &raw mut len) };
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        // 8-byte units: the buffer holds a TOKEN_USER, which has a pointer and so needs that alignment.
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        // SAFETY: `buf` is at least `len` bytes, as the first call said, and aligned for TOKEN_USER.
        let got = unsafe {
            GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &raw mut len)
        };
        if got == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: GetTokenInformation filled `buf` with a TOKEN_USER (and the SID it points to,
        // inside `buf`); `buf` outlives this read.
        let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        let mut wide: *mut u16 = std::ptr::null_mut();
        // SAFETY: `sid` is a valid SID in `buf`; the call allocates a NUL-terminated string at `wide`.
        if unsafe { ConvertSidToStringSidW(sid, &raw mut wide) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `wide` is the NUL-terminated string the call made; it is read up to the NUL,
        // copied, and then freed with LocalFree as the API requires.
        let text = unsafe {
            let mut n = 0;
            while *wide.add(n) != 0 {
                n += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(wide, n));
            LocalFree(wide.cast());
            text
        };
        Ok(text)
    }

    /// One more instance of the pipe, for the current user only.
    fn create_instance(name: &[u16], sddl: &[u16], first: bool) -> io::Result<OwnedHandle> {
        use windows_sys::Win32::Security::Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        };
        use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX,
        };
        use windows_sys::Win32::System::Pipes::{
            CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
            PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        };
        let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: `sddl` is a NUL-terminated UTF-16 string that outlives the call; the call
        // allocates the descriptor at `descriptor`, freed below.
        let made = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &raw mut descriptor,
                std::ptr::null_mut(),
            )
        };
        if made == 0 {
            return Err(io::Error::last_os_error());
        }
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let mut open_mode = PIPE_ACCESS_DUPLEX;
        if first {
            open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
        }
        // SAFETY: `name` is a NUL-terminated UTF-16 string and `attributes` points at the valid
        // descriptor, both alive for the call, which copies what it needs.
        let handle = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                open_mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                64 * 1024,
                64 * 1024,
                0,
                &raw const attributes,
            )
        };
        let error = io::Error::last_os_error();
        // SAFETY: `descriptor` came from the conversion above and is no longer used.
        unsafe { LocalFree(descriptor) };
        if handle == INVALID_HANDLE_VALUE {
            return Err(error);
        }
        // SAFETY: `handle` is a pipe handle just made and owned by nobody else.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle as RawHandle) })
    }

    /// Wait for a client on `instance`.
    fn connect(instance: &OwnedHandle) -> io::Result<()> {
        use windows_sys::Win32::System::Pipes::ConnectNamedPipe;
        // SAFETY: `instance` is a pipe handle in the listening state; no OVERLAPPED is used, so the
        // call waits.
        let ok =
            unsafe { ConnectNamedPipe(instance.as_raw_handle() as HANDLE, std::ptr::null_mut()) };
        if ok != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        // The client got there between the pipe's making and this call: connected all the same.
        // One that came and already left (ERROR_NO_DATA: a second ClipCraft checking whether
        // this one runs, or any program that opens and closes the pipe) is served as one that
        // sends nothing: its first read is the end. Counted as a failure, enough of them in a row
        // would close the channel for the run (`control::spawn_server`).
        let raw = error.raw_os_error();
        if raw == i32::try_from(ERROR_PIPE_CONNECTED).ok()
            || raw == i32::try_from(ERROR_NO_DATA).ok()
        {
            Ok(())
        } else {
            Err(error)
        }
    }

    /// How long one read or write on a connected client may wait before it is given up. A pipe
    /// has no time-out of its own; this is what the Unix socket's `IDLE` is (the whole request
    /// has its own deadline too, `clipcraft_bridge::serve::REQUEST_BUDGET`).
    const IO_WAIT: Duration = Duration::from_secs(10);
    /// `ERROR_OPERATION_ABORTED`: what an I/O call that `CancelIoEx` cancelled fails with.
    const ABORTED: i32 = 995;

    /// What the watchdog of a connection looks at: when the call in progress must be given up.
    struct WatchState {
        deadline: Option<Instant>,
        closed: bool,
    }

    struct Watch {
        state: Mutex<WatchState>,
        wake: Condvar,
    }

    fn locked(m: &Mutex<WatchState>) -> MutexGuard<'_, WatchState> {
        m.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Cancel the read or write of `handle` that is still going on when its deadline passes. Runs
    /// on a thread of its own per connection, until `closed`.
    fn watchdog(watch: &Watch, handle: usize) {
        use windows_sys::Win32::System::IO::CancelIoEx;
        let mut state = locked(&watch.state);
        loop {
            if state.closed {
                return;
            }
            let Some(deadline) = state.deadline else {
                state = watch
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            let now = Instant::now();
            if now < deadline {
                state = watch
                    .wake
                    .wait_timeout(state, deadline - now)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
                continue;
            }
            // Once. The lock is held through the call, so the connection cannot start another
            // call (and set another deadline) in between, and the call that is cancelled is the
            // one this deadline was set for.
            state.deadline = None;
            // SAFETY: `handle` is the pipe instance of the `PipeConn` that started this thread;
            // it joins the thread (with `closed` set) before it lets go of the handle, so the
            // handle is open here. A null OVERLAPPED cancels every I/O call on it, from any thread.
            unsafe { CancelIoEx(handle as HANDLE, std::ptr::null()) };
        }
    }

    /// A connected client. Dropping it disconnects it and makes the instance free. A read or write
    /// that waits longer than [`IO_WAIT`] fails with `TimedOut`.
    pub(crate) struct PipeConn {
        file: File,
        watch: Arc<Watch>,
        thread: Option<std::thread::JoinHandle<()>>,
        wait: Duration,
    }

    impl PipeConn {
        fn new(file: File, wait: Duration) -> io::Result<Self> {
            let watch = Arc::new(Watch {
                state: Mutex::new(WatchState {
                    deadline: None,
                    closed: false,
                }),
                wake: Condvar::new(),
            });
            let handle = file.as_raw_handle() as usize;
            let w = Arc::clone(&watch);
            let thread = std::thread::Builder::new()
                .name("control-watch".into())
                .spawn(move || watchdog(&w, handle))?;
            Ok(Self {
                file,
                watch,
                thread: Some(thread),
                wait,
            })
        }

        /// Run one I/O call under a deadline of `wait` ([`IO_WAIT`] in the app).
        fn timed<T>(&mut self, call: impl FnOnce(&mut File) -> io::Result<T>) -> io::Result<T> {
            {
                locked(&self.watch.state).deadline = Some(Instant::now() + self.wait);
                self.watch.wake.notify_all();
            }
            let result = call(&mut self.file);
            locked(&self.watch.state).deadline = None;
            result.map_err(|e| {
                if e.raw_os_error() == Some(ABORTED) {
                    io::Error::new(io::ErrorKind::TimedOut, "the client took too long")
                } else {
                    e
                }
            })
        }
    }

    impl Read for PipeConn {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.timed(|f| f.read(buf))
        }
    }

    impl Write for PipeConn {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.timed(|f| f.write(buf))
        }
        fn flush(&mut self) -> io::Result<()> {
            self.timed(std::io::Write::flush)
        }
    }

    impl Drop for PipeConn {
        fn drop(&mut self) {
            use windows_sys::Win32::System::Pipes::DisconnectNamedPipe;
            // What was written must be read before the client is cut off; on a pipe this waits
            // until the client has read it, so it gets the same deadline as any other call (a
            // client that never reads its answer must not hold the connection for ever).
            let _ = self.timed(|f| f.sync_all());
            // The watchdog stops (and is waited for) before the handle can be closed.
            locked(&self.watch.state).closed = true;
            self.watch.wake.notify_all();
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
            // SAFETY: the handle is the pipe instance this value owns, still open.
            unsafe { DisconnectNamedPipe(self.file.as_raw_handle() as HANDLE) };
        }
    }

    /// The listening side of the pipe.
    pub(crate) struct PipeServer {
        name: Vec<u16>,
        sddl: Vec<u16>,
        /// An instance already made and waiting for the next client, so the name never goes
        /// without one while a client is being served.
        next: Option<OwnedHandle>,
        /// How long one read or write of a client may wait.
        wait: Duration,
    }

    impl PipeServer {
        /// Make the pipe `name` (the first instance: an error when one of that name exists).
        pub(crate) fn new(name: &str) -> io::Result<Self> {
            let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
            let sddl = wide(&format!("D:P(A;;GA;;;{})", current_user_sid()?));
            let name = wide(name);
            let first = create_instance(&name, &sddl, true)?;
            Ok(Self {
                name,
                sddl,
                next: Some(first),
                wait: IO_WAIT,
            })
        }

        /// The same pipe with another time-out for a client's reads and writes (the tests use a
        /// short one).
        #[cfg(test)]
        pub(crate) fn with_wait(mut self, wait: Duration) -> Self {
            self.wait = wait;
            self
        }

        /// Wait for the next client.
        pub(crate) fn accept(&mut self) -> io::Result<PipeConn> {
            let instance = match self.next.take() {
                Some(i) => i,
                None => create_instance(&self.name, &self.sddl, false)?,
            };
            connect(&instance)?;
            // A failure here is tried again by the next accept.
            self.next = create_instance(&self.name, &self.sddl, false).ok();
            PipeConn::new(File::from(instance), self.wait)
        }
    }

    #[cfg(test)]
    mod tests;
}

/// Windows: open a link, folder or file with its default handler through `ShellExecuteW`, the
/// call behind Explorer's own "open". The caller has already restricted what may be opened.
/// False when it fails (a return value of 32 or less is an error code).
#[cfg(target_os = "windows")]
#[allow(unsafe_code, reason = "ShellExecuteW (windows-sys)")]
pub fn shell_open(target: &std::ffi::OsStr) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let target: Vec<u16> = target.encode_wide().chain(Some(0)).collect();
    if target[..target.len() - 1].contains(&0) {
        return false;
    }
    let verb = wide_nul("open").unwrap_or_default();
    // SAFETY: `verb` and `target` are NUL-terminated UTF-16 buffers that outlive the call; the
    // owner window, parameters and directory are null, which the API allows.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as usize > 32
}

/// Run a program with no window and no output, and wait for it on its own thread so it never
/// lingers as a zombie. False when it couldn't be started.
#[cfg_attr(
    target_os = "windows",
    allow(dead_code, reason = "Windows has its own call, no program is run")
)]
fn run_quietly(program: &str, args: &[&str]) -> bool {
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    true
}

/// A number the system bumps on every change of the clipboard, to tell whether two reads saw
/// the same copy (#327): the general pasteboard's change count on macOS,
/// `GetClipboardSequenceNumber` on Windows. None where the system offers none (X11 and
/// Wayland have no such counter).
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "a Win32 call (FFI)")
)]
pub fn clipboard_generation() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        return Some(objc2::rc::autoreleasepool(|_| {
            objc2_app_kit::NSPasteboard::generalPasteboard().changeCount() as u64
        }));
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
        // SAFETY: takes no arguments and only returns a number.
        let n = unsafe { GetClipboardSequenceNumber() };
        // Zero means the call is not allowed for this window station: no number.
        return (n != 0).then_some(u64::from(n));
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for the systems with no branch above"
    )]
    None
}

/// A short, soft sound for a saved copy (#232, off unless asked for): the system's own "Pop" on
/// a Mac, the standard beep on Windows, the desktop's "message" sound on Linux when a sound
/// player is installed. Best effort: with no sound or no player, nothing happens.
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "a Win32 call (FFI)")
)]
pub fn play_copy_sound() {
    #[cfg(target_os = "macos")]
    {
        run_quietly(
            "/usr/bin/afplay",
            &["-v", "0.4", "/System/Library/Sounds/Pop.aiff"],
        );
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
        use windows_sys::Win32::UI::WindowsAndMessaging::MB_OK;
        // SAFETY: MessageBeep takes a sound id and no pointers.
        unsafe {
            MessageBeep(MB_OK);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if !run_quietly("canberra-gtk-play", &["-i", "message", "-V", "-6"]) {
            run_quietly(
                "paplay",
                &["/usr/share/sounds/freedesktop/stereo/message.oga"],
            );
        }
    }
}

/// Step the window aside. With a tray icon it goes fully into the tray
/// (and on macOS the Dock icon goes away too when `hide_dock` is set).
pub fn hide(ctx: &egui::Context, in_tray: bool, hide_dock: bool) {
    #[cfg(target_os = "macos")]
    {
        let _ = in_tray;
        if let Some(mtm) = objc2_foundation::MainThreadMarker::new() {
            let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
            // Let the graphics surface go while nothing is shown (#348).
            drawables::let_go(&app);
            app.hide(None);
            if hide_dock {
                app.setActivationPolicy(objc2_app_kit::NSApplicationActivationPolicy::Accessory);
            }
            return;
        }
    }
    let _ = hide_dock;
    if in_tray {
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    } else {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

pub fn show(ctx: &egui::Context) {
    // Before ClipCraft comes forward: the app still in front is where `{selection}` is read.
    note_front();
    #[cfg(target_os = "macos")]
    {
        if let Some(mtm) = objc2_foundation::MainThreadMarker::new() {
            let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
            drawables::size_back(&app);
            app.setActivationPolicy(objc2_app_kit::NSApplicationActivationPolicy::Regular);
            app.unhide(None);
            #[allow(
                deprecated,
                reason = "its replacement, activate(), needs macOS 14; ClipCraft supports macOS 11"
            )]
            app.activateIgnoringOtherApps(true);
        }
    }
    // A pop-up hidden at its own size gets the full window's size back before it appears (#348).
    crate::popup::apply_pending_full_layout(ctx);
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
}

/// Each frame, before anything is drawn: when the system brought the window back by itself (a
/// click on the Dock icon, the app switcher) after [`hide`] let its graphics surface go, give the
/// surface its size back (#348). Cheap when nothing was let go. Not macOS: does nothing.
pub fn restore_surface_if_shown() {
    #[cfg(target_os = "macos")]
    if drawables::released()
        && let Some(mtm) = objc2_foundation::MainThreadMarker::new()
    {
        let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
        if !app.isHidden() {
            drawables::size_back(&app);
        }
    }
}

/// macOS: the drawables of the window's `CAMetalLayer` are let go while ClipCraft is hidden
/// (#348).
///
/// eframe keeps the wgpu surface of a hidden window, and with it the layer's pool of drawables:
/// two or three pictures of the whole window, about 16 MB on a 2x display (4 MB at 1x), held for
/// as long as the window stays hidden. Hiding sets each layer's `drawableSize` to 1 x 1 and takes
/// one drawable, which makes Core Animation rebuild the pool at that size and free the large
/// ones (often all but the last one shown: measured in docs/dev/performance.md). Setting the
/// layer's `contents` to nil as well leaves the window blank when shown again. Showing puts the size back first, so the first frame is drawn at the full size. wgpu
/// draws nothing while the window is hidden (it skips an occluded window), and when the window
/// is resized while hidden, wgpu sets the size again itself: only a layer still at 1 x 1 gets the
/// saved size back.
#[cfg(target_os = "macos")]
pub(super) mod drawables {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSSize;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use crate::sync::LockExt;

    /// Set while some layer was shrunk and not yet given its size back.
    static RELEASED: AtomicBool = AtomicBool::new(false);
    /// Each shrunk layer (by address) and the size it had.
    static SAVED: Mutex<Vec<(usize, NSSize)>> = Mutex::new(Vec::new());

    /// The size a layer shrunk to.
    pub(super) const TINY: NSSize = NSSize {
        width: 1.0,
        height: 1.0,
    };

    pub(super) fn released() -> bool {
        RELEASED.load(Ordering::Relaxed)
    }

    /// The size to put back on a layer that is now `current`: the saved one, unless the layer
    /// was given another size since it was shrunk (wgpu after a resize) or never shrunk.
    pub(super) fn size_to_restore(current: NSSize, saved: Option<NSSize>) -> Option<NSSize> {
        let saved = saved?;
        let still_tiny = current.width <= TINY.width && current.height <= TINY.height;
        (still_tiny && saved.width > TINY.width && saved.height > TINY.height).then_some(saved)
    }

    /// Shrink the drawables of every window's Metal layer.
    pub(super) fn let_go(app: &NSApplication) {
        let mut saved = SAVED.lock_or_recover();
        for layer in metal_layers(app) {
            let key = Retained::as_ptr(&layer) as usize;
            let size = drawable_size(&layer);
            if size.width > TINY.width && size.height > TINY.height {
                saved.retain(|(k, _)| *k != key);
                saved.push((key, size));
            }
            shrink(&layer);
            RELEASED.store(true, Ordering::Relaxed);
        }
    }

    /// Give every shrunk layer its size back.
    pub(super) fn size_back(app: &NSApplication) {
        if !RELEASED.swap(false, Ordering::Relaxed) {
            return;
        }
        let mut saved = SAVED.lock_or_recover();
        for layer in metal_layers(app) {
            let key = Retained::as_ptr(&layer) as usize;
            let before = saved.iter().find(|(k, _)| *k == key).map(|(_, s)| *s);
            if let Some(size) = size_to_restore(drawable_size(&layer), before) {
                set_drawable_size(&layer, size);
            }
        }
        saved.clear();
    }

    #[allow(unsafe_code, reason = "CAMetalLayer drawableSize (QuartzCore, FFI)")]
    fn drawable_size(layer: &AnyObject) -> NSSize {
        // SAFETY: `layer` is a CAMetalLayer (checked with isKindOfClass by `metal_layers`), whose
        // `drawableSize` returns a CGSize by value; called on the main thread.
        unsafe { objc2::msg_send![layer, drawableSize] }
    }

    #[allow(unsafe_code, reason = "CAMetalLayer setDrawableSize (QuartzCore, FFI)")]
    fn set_drawable_size(layer: &AnyObject, size: NSSize) {
        // SAFETY: `layer` is a CAMetalLayer; `setDrawableSize:` takes a CGSize by value and keeps
        // no pointer of ours; called on the main thread.
        unsafe { objc2::msg_send![layer, setDrawableSize: size] }
    }

    #[allow(
        unsafe_code,
        reason = "CAMetalLayer setDrawableSize and nextDrawable (QuartzCore, FFI)"
    )]
    fn shrink(layer: &AnyObject) {
        set_drawable_size(layer, TINY);
        // SAFETY: `layer` is a CAMetalLayer; `nextDrawable` returns an autoreleased drawable or
        // nil, which `Retained` takes and drops at once without presenting it. Taking one makes
        // the layer drop its pool of full-size drawables.
        let next: Option<Retained<AnyObject>> = unsafe { objc2::msg_send![layer, nextDrawable] };
        drop(next);
    }

    /// The Metal layers in the windows' views: the `CAMetalLayer` wgpu draws into is the content
    /// view's layer or one of its sublayers.
    #[allow(
        unsafe_code,
        reason = "NSWindow contentView and CALayer sublayers (AppKit, FFI)"
    )]
    fn metal_layers(app: &NSApplication) -> Vec<Retained<AnyObject>> {
        let Some(class) = AnyClass::get(c"CAMetalLayer") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for window in app.windows() {
            // SAFETY: plain getters on an NSWindow and its NSView, on the main thread (the
            // caller holds an `NSApplication`, which only the main thread gets); both may be nil.
            let layer: Option<Retained<AnyObject>> = unsafe {
                let view: Option<Retained<AnyObject>> = objc2::msg_send![&*window, contentView];
                match view {
                    Some(view) => objc2::msg_send![&*view, layer],
                    None => None,
                }
            };
            if let Some(layer) = layer {
                collect(&layer, class, 0, &mut found);
            }
        }
        found
    }

    #[allow(
        unsafe_code,
        reason = "CALayer isKindOfClass and sublayers (QuartzCore, FFI)"
    )]
    fn collect(
        layer: &AnyObject,
        class: &AnyClass,
        depth: u8,
        found: &mut Vec<Retained<AnyObject>>,
    ) {
        // SAFETY: `isKindOfClass:` and `sublayers` are plain getters on a CALayer, called on the
        // main thread; `sublayers` may be nil and holds CALayers.
        unsafe {
            let is: bool = objc2::msg_send![layer, isKindOfClass: class];
            if is {
                if let Some(me) = Retained::retain(std::ptr::from_ref(layer).cast_mut()) {
                    found.push(me);
                }
                return;
            }
            if depth >= 4 {
                return;
            }
            let subs: Option<Retained<objc2_foundation::NSArray<AnyObject>>> =
                objc2::msg_send![layer, sublayers];
            for sub in subs.iter().flat_map(|s| s.iter()) {
                collect(&sub, class, depth + 1, found);
            }
        }
    }
}

/// macOS: is `exe` the program of an `.app` bundle, that is `Foo.app/Contents/MacOS/foo`? A pure
/// test of the path, so it is checked without a bundle (#348).
#[cfg(target_os = "macos")]
fn is_app_bundle_exe(exe: &std::path::Path) -> bool {
    let mut up = exe.ancestors().skip(1);
    let is = |dir: Option<&std::path::Path>, name: &str| {
        dir.and_then(std::path::Path::file_name)
            .is_some_and(|n| n == name)
    };
    let macos = up.next();
    let contents = up.next();
    let app = up.next();
    is(macos, "MacOS")
        && is(contents, "Contents")
        && app
            .and_then(std::path::Path::extension)
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

/// macOS, inside an `.app` bundle only: give the Dock icon back to AppKit, once (#348).
///
/// eframe sets the Dock icon at run time from the bitmap given to `with_icon`
/// (`setApplicationIconImage`, in its first frame, before the app's `logic`), which keeps that
/// bitmap (about 2 MB) and more in memory for as long as the app runs. A `nil` image makes
/// AppKit serve the Dock from the bundle's own icon (`CFBundleIconFile`) again, which it keeps
/// outside our footprint. eframe sets the icon once and never again (its status is `Set`), so
/// nothing undoes this. Outside a bundle there is no icon to go back to and the Dock would show
/// the generic one, so nothing is done. Call it from the main thread, after the first frame;
/// anywhere else it does nothing and may be called again. Returns whether the icon was handed
/// back. Not macOS: does nothing.
#[cfg(target_os = "macos")]
#[allow(unsafe_code, reason = "setApplicationIconImage with nil (AppKit, FFI)")]
pub fn hand_dock_icon_to_bundle() -> bool {
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) {
        return false;
    }
    let in_bundle = std::env::current_exe().is_ok_and(|exe| is_app_bundle_exe(&exe));
    let Some(mtm) = objc2_foundation::MainThreadMarker::new() else {
        return false;
    };
    DONE.store(true, Ordering::Relaxed);
    if !in_bundle {
        return false;
    }
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    // SAFETY: `mtm` proves the main thread, which AppKit requires; AppKit documents a nil
    // image as "use the bundle's icon again", and holds no pointer of ours.
    unsafe { app.setApplicationIconImage(None) };
    true
}

/// Not macOS: nothing to hand back.
#[cfg(not(target_os = "macos"))]
pub fn hand_dock_icon_to_bundle() -> bool {
    false
}

/// How a shortcut such as "CmdOrCtrl+Shift+V" reads on this computer.
pub fn pretty_hotkey(s: &str) -> String {
    pretty_hotkey_on(s, crate::keymap::os())
}

/// The name of the key that is ⌘ on a Mac: "Win" on Windows, "Super" on Linux (Q8 of
/// docs/specs/shortcuts.md; the keymap says the same).
pub fn super_key_word(os: clipcraft_keymap::Os) -> &'static str {
    match os {
        clipcraft_keymap::Os::Mac => "⌘",
        clipcraft_keymap::Os::Windows => "Win",
        clipcraft_keymap::Os::Linux => "Super",
    }
}

/// `pretty_hotkey` for a Mac or not (spec §5.2, `10-05`): the modifiers always come in the
/// system's order, whatever order the stored text has: Apple's ⌃ ⌥ ⇧ ⌘ on a Mac,
/// Ctrl+Alt+Shift+Win elsewhere, then the key. ("CmdOrCtrl+Shift+V" reads "⇧⌘V", not "⌘⇧V".)
#[cfg(test)]
pub fn pretty_hotkey_for(s: &str, mac: bool) -> String {
    pretty_hotkey_on(
        s,
        if mac {
            clipcraft_keymap::Os::Mac
        } else {
            clipcraft_keymap::Os::Windows
        },
    )
}

/// `pretty_hotkey` for a system: the same, with the Super key named as that system names it.
pub fn pretty_hotkey_on(s: &str, os: clipcraft_keymap::Os) -> String {
    let mac = os == clipcraft_keymap::Os::Mac;
    // Slots in display order: 0 ⌃ / Ctrl, 1 ⌥ / Alt, 2 ⇧ / Shift, 3 ⌘ / Win.
    let mut slots: [Option<&str>; 4] = [None; 4];
    let mut keys: Vec<String> = Vec::new();
    for p in s.split('+') {
        match p.trim().to_ascii_lowercase().as_str() {
            "cmdorctrl" | "commandorcontrol" | "cmdorcontrol" | "commandorctrl" => {
                if mac {
                    slots[3] = Some("⌘");
                } else {
                    slots[0] = Some("Ctrl");
                }
            }
            "cmd" | "command" | "super" | "meta" => {
                slots[3] = Some(super_key_word(os));
            }
            "ctrl" | "control" => slots[0] = Some(if mac { "⌃" } else { "Ctrl" }),
            "shift" => slots[2] = Some(if mac { "⇧" } else { "Shift" }),
            "alt" | "option" => slots[1] = Some(if mac { "⌥" } else { "Alt" }),
            "" => {}
            _ => keys.push(key_label_for(p.trim(), mac)),
        }
    }
    let parts: Vec<String> = slots
        .into_iter()
        .flatten()
        .map(str::to_string)
        .chain(keys)
        .collect();
    parts.join(if mac { "" } else { "+" })
}

/// A key as people read it (#49): "←" for "ArrowLeft", "[" for "BracketLeft", ";" for
/// "Semicolon". Takes the global-shortcut library's name; letters come out in capitals.
pub fn key_label(name: &str) -> String {
    key_label_for(name, cfg!(target_os = "macos"))
}

/// `key_label` for a Mac or not: Return reads "⏎" on a Mac (as in `theme::sc`), "Enter" elsewhere.
pub fn key_label_for(name: &str, mac: bool) -> String {
    let lower = name.to_ascii_lowercase();
    let bare = lower
        .strip_prefix("key")
        .or_else(|| lower.strip_prefix("digit"))
        .filter(|r| r.len() == 1)
        .unwrap_or(&lower);
    match bare {
        "arrowleft" | "left" => "←".into(),
        "arrowright" | "right" => "→".into(),
        "arrowup" | "up" => "↑".into(),
        "arrowdown" | "down" => "↓".into(),
        "bracketleft" => "[".into(),
        "bracketright" => "]".into(),
        "semicolon" => ";".into(),
        "comma" => ",".into(),
        "period" => ".".into(),
        "slash" => "/".into(),
        "backslash" => "\\".into(),
        "quote" => "'".into(),
        "backquote" => "`".into(),
        "minus" => "-".into(),
        "equal" => "=".into(),
        "space" => crate::i18n::t("Space").into(),
        "enter" | "return" => {
            if mac {
                "⏎".into()
            } else {
                "Enter".into()
            }
        }
        "tab" => {
            if mac {
                "⇥".into()
            } else {
                "Tab".into()
            }
        }
        "backspace" => {
            if mac {
                "⌫".into()
            } else {
                "Backspace".into()
            }
        }
        "delete" => {
            if mac {
                "⌦".into()
            } else {
                "Delete".into()
            }
        }
        "escape" => "Esc".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        other => other.to_ascii_uppercase(),
    }
}

/// Check pictures only (`--screenshot` with CLIPCRAFT_PASTE_BLOCKED=1): act as if macOS has
/// not allowed pasting, so the "Not allowed to paste yet" texts can be rendered.
static FORCE_NO_PASTE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn force_paste_blocked() {
    FORCE_NO_PASTE.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether this edition presses keys in other apps at all. Only the Mac App Store edition
/// built without `app-store-paste` does not (#475): there, choosing an item copies it.
pub const PASTES: bool = cfg!(any(not(feature = "app-store"), feature = "app-store-paste"));

/// Whether this app may press keys in other apps (macOS: Accessibility permission; in the
/// Mac App Store edition, the permission to post key events).
#[allow(unsafe_code, reason = "calls the macOS permission APIs (FFI)")]
pub fn can_paste() -> bool {
    if !PASTES || FORCE_NO_PASTE.load(std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    #[cfg(all(target_os = "macos", not(feature = "app-store")))]
    {
        // SAFETY: AXIsProcessTrusted takes no arguments and only reads the process's trust.
        unsafe { AXIsProcessTrusted() }
    }
    #[cfg(all(target_os = "macos", feature = "app-store-paste"))]
    {
        // SAFETY: CGPreflightPostEventAccess takes no arguments and only reads the permission.
        unsafe { CGPreflightPostEventAccess() }
    }
    #[cfg(all(
        target_os = "macos",
        feature = "app-store",
        not(feature = "app-store-paste")
    ))]
    {
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Ask macOS to show its "allow this app to control your computer" prompt.
#[allow(unsafe_code, reason = "calls the macOS permission APIs (FFI)")]
pub fn ask_paste_permission() {
    #[cfg(all(target_os = "macos", feature = "app-store-paste"))]
    {
        // SAFETY: CGRequestPostEventAccess takes no arguments; it shows the system prompt
        // once and returns the permission as it is now.
        unsafe {
            CGRequestPostEventAccess();
        }
    }
    #[cfg(all(target_os = "macos", not(feature = "app-store")))]
    {
        use core_foundation::base::TCFType;
        use core_foundation::boolean::CFBoolean;
        use core_foundation::dictionary::CFDictionary;
        use core_foundation::string::CFString;
        let opts = CFDictionary::from_CFType_pairs(&[(
            CFString::new("AXTrustedCheckOptionPrompt"),
            CFBoolean::true_value(),
        )]);
        // SAFETY: `opts` is a valid CFDictionary that outlives the call, which only reads it.
        unsafe {
            AXIsProcessTrustedWithOptions(opts.as_concrete_TypeRef().cast());
        }
    }
}

/// Open the system page where the permission is switched on. Returns false when System
/// Settings could not be opened (always true where there is no such page).
pub fn open_paste_permission_settings() -> bool {
    #[cfg(target_os = "macos")]
    return mac_open_url(ACCESSIBILITY_SETTINGS_URL);
    #[cfg(not(target_os = "macos"))]
    true
}

#[cfg(all(target_os = "macos", feature = "app-store-paste"))]
#[link(name = "CoreGraphics", kind = "framework")]
#[allow(
    unsafe_code,
    reason = "declares the two post-event permission functions from CoreGraphics"
)]
unsafe extern "C" {
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
}

#[cfg(all(target_os = "macos", not(feature = "app-store")))]
#[link(name = "ApplicationServices", kind = "framework")]
#[allow(
    unsafe_code,
    reason = "declares the two Accessibility functions from ApplicationServices"
)]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const std::ffi::c_void) -> bool;
}

/// The app macOS asks permission for. When another app (for example a launcher) started us,
/// macOS holds that app responsible, so it is the one to switch on in Accessibility.
pub fn permission_app_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        // The sandbox does not run `ps`, and the store's copy is started by the system.
        #[cfg(all(unix, not(feature = "app-store")))]
        {
            let ppid = std::os::unix::process::parent_id();
            if ppid > 1
                && let Ok(out) = std::process::Command::new("ps")
                    .args(["-o", "comm=", "-p", &ppid.to_string()])
                    .output()
            {
                let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if let Some(i) = path.find(".app/") {
                    let app = &path[..i];
                    if let Some(name) = app.rsplit('/').next()
                        && !name.is_empty()
                    {
                        return name.to_string();
                    }
                }
            }
        }
        "ClipCraft".to_string()
    })
    .clone()
}

/// An app that was in front, with what reading its selection needs (#375): its process id on
/// macOS, its window on Windows, nothing on Linux (the selection there is the system's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontTarget {
    pub app: crate::store::AppRef,
    pub handle: u64,
}

/// The process id of a running app (-1 when it has none), for reading its selection.
#[cfg(target_os = "macos")]
#[allow(
    unsafe_code,
    reason = "sends one AppKit message objc2 only offers with its libc feature"
)]
fn process_id(app: &objc2_app_kit::NSRunningApplication) -> i32 {
    // SAFETY: `processIdentifier` takes no arguments and returns a pid_t (an i32).
    unsafe { objc2::msg_send![app, processIdentifier] }
}

/// The app in front right now (name and bundle id / program path, and what reading its
/// selection needs), if it can be told.
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "Win32 calls (FFI)")
)]
pub fn frontmost_target() -> Option<FrontTarget> {
    #[cfg(target_os = "macos")]
    {
        // Called from the watcher thread, so give the system objects a pool to be freed in.
        return objc2::rc::autoreleasepool(|_| {
            let ws = objc2_app_kit::NSWorkspace::sharedWorkspace();
            let app = ws.frontmostApplication()?;
            let name = app
                .localizedName()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let id = app
                .bundleIdentifier()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let path = app
                .bundleURL()
                .and_then(|u| u.path())
                .map(|s| s.to_string())
                .unwrap_or_default();
            Some(FrontTarget {
                handle: u64::try_from(process_id(&app)).unwrap_or(0),
                app: crate::store::AppRef { name, id, path },
            })
        });
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        // SAFETY: plain Win32 calls. `pid`, `buf` and `len` are live locals the calls write
        // into, `len` holds `buf`'s size, and the process handle is closed before returning.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd as usize == 0 {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &raw mut pid);
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h as usize == 0 {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok =
                QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &raw mut len);
            CloseHandle(h);
            if ok == 0 {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let name = std::path::Path::new(&path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            return Some(FrontTarget {
                handle: hwnd as usize as u64,
                app: crate::store::AppRef {
                    name,
                    id: path.clone(),
                    path,
                },
            });
        }
    }
    #[cfg(target_os = "linux")]
    {
        if front_app_support() != FrontAppSupport::Available {
            return None;
        }
        return crate::x11_front::frontmost().map(|app| FrontTarget { app, handle: 0 });
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    None
}

/// The app that was in front before ClipCraft's own window: what `{selection}` is read from
/// (#375). The watcher refreshes it on every pass and [`show`] takes it just before ClipCraft
/// comes forward, so it is the app the person was in when the window or pop-up was opened.
static REMEMBERED_FRONT: std::sync::Mutex<Option<FrontTarget>> = std::sync::Mutex::new(None);

/// Remember `target` as the app that was in front (ClipCraft itself is never remembered).
pub fn remember_front(target: FrontTarget) {
    if !is_self(&target.app) {
        *crate::sync::LockExt::lock_or_recover(&REMEMBERED_FRONT) = Some(target);
    }
}

/// Look at the app in front now and remember it, unless it is ClipCraft.
pub fn note_front() {
    if let Some(t) = frontmost_target() {
        remember_front(t);
    }
}

/// The app that was in front before ClipCraft, if one was seen.
pub fn remembered_front() -> Option<FrontTarget> {
    crate::sync::LockExt::lock_or_recover(&REMEMBERED_FRONT).clone()
}

/// The app `{selection}` is read from, and checked against Exclusions (#387). On macOS and
/// Windows it is the app remembered from before ClipCraft. On Linux the primary selection
/// belongs to the system, so the check must be about the app in front at this moment: a fresh
/// look (`fresh`), and when the system cannot tell (`None`) no app at all, never the one
/// remembered from earlier, which may not be in front any more. When ClipCraft itself is in
/// front (its pop-up or window) the app before it is the one meant, on every system.
pub(crate) fn selection_target(
    linux: bool,
    fresh: impl FnOnce() -> Option<FrontTarget>,
    remembered: Option<FrontTarget>,
) -> Option<FrontTarget> {
    if !linux {
        return remembered;
    }
    match fresh() {
        Some(t) if is_self(&t.app) => remembered,
        other => other,
    }
}

/// What reading the selection of the app in front found (#375).
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(
    all(target_os = "macos", feature = "app-store"),
    allow(dead_code, reason = "the store edition reads no selection (#475)")
)]
pub enum SelectionRead {
    /// The selected text (never empty).
    Text(String),
    /// Nothing is selected, or the app shows no selection to the system.
    Nothing,
    /// The focused field is a password field: its selection is never read.
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "windows")),
        allow(
            dead_code,
            reason = "the primary selection on Linux has no password fields"
        )
    )]
    Secure,
    /// macOS: ClipCraft may not use Accessibility yet.
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "only macOS asks for a permission to read")
    )]
    NoPermission,
    /// Linux: the app in front is not known (Wayland, or no window information), so it can't be
    /// checked against Exclusions and the PRIMARY selection is not read (#387).
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "only Linux reads a selection the system owns")
    )]
    UnknownApp,
}

/// The PRIMARY selection on Linux, read only for an app that is known (#387). The selection
/// belongs to the system, not to an app, so what was selected in an app listed in Exclusions
/// could otherwise reach a snippet; the caller has already checked `target` against Exclusions,
/// and without a target that check is impossible, so nothing is read. `primary` is asked only
/// for a known app.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn primary_selection_read(
    target: Option<&FrontTarget>,
    primary: impl FnOnce() -> Option<String>,
) -> SelectionRead {
    if target.is_none() {
        return SelectionRead::UnknownApp;
    }
    match primary() {
        Some(t) if !t.is_empty() => SelectionRead::Text(t),
        _ => SelectionRead::Nothing,
    }
}

/// The text selected in `target`, through the system's accessibility reading: no key is pressed
/// and the clipboard is not touched.
/// * macOS: `AXSelectedText` of the app's focused element (Accessibility).
/// * Windows: the UI Automation text selection of the focused element.
/// * Linux: the PRIMARY selection, which holds what was last selected, read only when the app
///   in front is known (X11 with window information), so Exclusions can be applied to it. On
///   Wayland the app is not known and nothing is read (#387).
///
/// Slow or stuck apps are why callers read on their own thread (`selection.rs`).
pub fn read_selected_text(target: Option<&FrontTarget>) -> SelectionRead {
    // The store edition has no Accessibility API to read with: nothing is found.
    #[cfg(all(target_os = "macos", not(feature = "app-store")))]
    {
        return mac_selection::read(target);
    }
    #[cfg(target_os = "windows")]
    {
        return win_selection::read(target);
    }
    #[cfg(target_os = "linux")]
    {
        return primary_selection_read(target, crate::linux_clip::primary_text);
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above"
    )]
    {
        let _ = target;
        SelectionRead::Nothing
    }
}

#[cfg(all(target_os = "macos", not(feature = "app-store")))]
#[allow(
    unsafe_code,
    reason = "reads the focused element's selected text through the Accessibility API (FFI)"
)]
mod mac_selection {
    use super::{FrontTarget, SelectionRead};
    use core_foundation::base::{CFType, CFTypeRef, TCFType};
    use core_foundation::string::{CFString, CFStringRef};

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
        fn AXUIElementCopyAttributeValue(
            element: CFTypeRef,
            attribute: CFStringRef,
            value: *mut CFTypeRef,
        ) -> i32;
        fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
    }

    /// kAXErrorAPIDisabled: Accessibility is not allowed for this process.
    const API_DISABLED: i32 = -25211;
    /// How long an app that does not answer is waited for, per call.
    const TIMEOUT_SECS: f32 = 0.5;

    /// One attribute of an element: the error code and the value, if there is one.
    fn attribute(element: &CFType, name: &str) -> (i32, Option<CFType>) {
        let key = CFString::new(name);
        let mut out: CFTypeRef = std::ptr::null();
        // SAFETY: `element` and `key` are live CF objects for the whole call, and `out` is a
        // valid place for the one pointer the call writes.
        let err = unsafe {
            AXUIElementCopyAttributeValue(
                element.as_CFTypeRef(),
                key.as_concrete_TypeRef(),
                &raw mut out,
            )
        };
        if err != 0 || out.is_null() {
            return (err, None);
        }
        // SAFETY: "Copy" returned a +1 reference that nothing else owns; the wrapper releases it.
        (err, Some(unsafe { CFType::wrap_under_create_rule(out) }))
    }

    fn string(value: Option<CFType>) -> Option<String> {
        value
            .and_then(CFType::downcast_into::<CFString>)
            .map(|s| s.to_string())
    }

    pub fn read(target: Option<&FrontTarget>) -> SelectionRead {
        if !super::can_paste() {
            return SelectionRead::NoPermission;
        }
        let Some(pid) = target
            .map(|t| t.handle)
            .filter(|h| *h > 0)
            .and_then(|h| i32::try_from(h).ok())
        else {
            return SelectionRead::Nothing;
        };
        // SAFETY: takes a process id and returns a new reference (or null), owned below.
        let raw = unsafe { AXUIElementCreateApplication(pid) };
        if raw.is_null() {
            return SelectionRead::Nothing;
        }
        // SAFETY: "Create" returned a +1 reference that nothing else owns.
        let app = unsafe { CFType::wrap_under_create_rule(raw) };
        // SAFETY: `app` is a live element; the call only sets its timeout.
        unsafe { AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), TIMEOUT_SECS) };
        let (err, focused) = attribute(&app, "AXFocusedUIElement");
        if err == API_DISABLED {
            return SelectionRead::NoPermission;
        }
        let Some(focused) = focused else {
            return SelectionRead::Nothing;
        };
        // SAFETY: as above, for the focused element.
        unsafe { AXUIElementSetMessagingTimeout(focused.as_CFTypeRef(), TIMEOUT_SECS) };
        if string(attribute(&focused, "AXSubrole").1).as_deref() == Some("AXSecureTextField") {
            return SelectionRead::Secure;
        }
        match string(attribute(&focused, "AXSelectedText").1) {
            Some(t) if !t.is_empty() => SelectionRead::Text(t),
            _ => SelectionRead::Nothing,
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(
    unsafe_code,
    reason = "reads the selection through UI Automation (COM) and finds the focused window (FFI)"
)]
mod win_selection {
    use super::{FrontTarget, SelectionRead};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId,
    };

    /// The most of a selection that is read.
    const MAX_CHARS: i32 = 1_000_000;

    /// The window inside `top` that has the keyboard focus (a control, a browser's page), or
    /// `top` itself.
    fn focus_window(top: usize) -> usize {
        // SAFETY: `info` is a live local with `cbSize` set, as the call requires; the other
        // call takes a window handle and a null process-id pointer.
        unsafe {
            let thread = GetWindowThreadProcessId(top as _, std::ptr::null_mut());
            let mut info: GUITHREADINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            if thread != 0 && GetGUIThreadInfo(thread, &raw mut info) != 0 {
                let focus = info.hwndFocus as usize;
                if focus != 0 {
                    return focus;
                }
            }
        }
        top
    }

    fn selection_of(hwnd: usize) -> windows::core::Result<SelectionRead> {
        // SAFETY: COM calls on interfaces created here and dropped before this returns; the
        // window handle is only passed on to UI Automation, which validates it.
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let element = uia.ElementFromHandle(HWND(hwnd as *mut _))?;
            if element
                .CurrentIsPassword()
                .is_ok_and(windows::core::BOOL::as_bool)
            {
                return Ok(SelectionRead::Secure);
            }
            let pattern: IUIAutomationTextPattern =
                element.GetCurrentPatternAs(UIA_TextPatternId)?;
            let ranges = pattern.GetSelection()?;
            let mut text = String::new();
            for i in 0..ranges.Length()? {
                let range = ranges.GetElement(i)?;
                // The window's element is a whole page in a browser: the field the selection is
                // in is asked too, and a password field there is not read either.
                if range
                    .GetEnclosingElement()
                    .and_then(|e| e.CurrentIsPassword())
                    .is_ok_and(windows::core::BOOL::as_bool)
                {
                    return Ok(SelectionRead::Secure);
                }
                text.push_str(&range.GetText(MAX_CHARS)?.display().to_string());
            }
            Ok(if text.is_empty() {
                SelectionRead::Nothing
            } else {
                SelectionRead::Text(text)
            })
        }
    }

    pub fn read(target: Option<&FrontTarget>) -> SelectionRead {
        let Some(top) = target.map(|t| t.handle).filter(|h| *h != 0) else {
            return SelectionRead::Nothing;
        };
        // SAFETY: initialises COM for this thread; undone below when it succeeded.
        let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let found = selection_of(focus_window(top as usize)).unwrap_or(SelectionRead::Nothing);
        if init.is_ok() {
            // SAFETY: pairs the successful `CoInitializeEx` above; every interface is dropped.
            unsafe { CoUninitialize() };
        }
        found
    }
}

/// Whether the system asks apps to cut down on motion (#42), when this computer says.
/// * macOS: System Settings → Accessibility → Display → Reduce motion.
/// * Windows: Settings → Accessibility → Visual effects → Animation effects (off = reduce).
/// * Linux: GNOME's "enable-animations" (off = reduce), or KDE's animation speed set to
///   instant. Other desktops have no setting to read, so the answer is None there.
///
/// Neither eframe nor winit exposes this setting, so each system is asked directly. Read once
/// (on first run and on a factory reset), not watched.
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "a Win32 call (FFI)")
)]
pub fn system_reduces_motion() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        let ws = objc2_app_kit::NSWorkspace::sharedWorkspace();
        return Some(ws.accessibilityDisplayShouldReduceMotion());
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
        };
        let mut on: i32 = 1;
        // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the pointer given.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0)
        };
        return if ok != 0 { Some(on == 0) } else { None };
    }
    #[cfg(target_os = "linux")]
    {
        let mut cmd = std::process::Command::new("gsettings");
        cmd.args(["get", "org.gnome.desktop.interface", "enable-animations"]);
        // This runs on the UI thread (factory reset), so don't wait long for an answer.
        let gnome = output_within(&mut cmd, std::time::Duration::from_millis(500))
            .filter(|o| o.status.success())
            .and_then(|o| gnome_animations_reduce(&String::from_utf8_lossy(&o.stdout)));
        let kde = || {
            let path = dirs::config_dir()?.join("kdeglobals");
            kde_animations_reduce(&std::fs::read_to_string(path).ok()?)
        };
        return gnome.or_else(kde);
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    None
}

/// Run `cmd` and collect its (short) output, or give up and stop it after `limit`. None when the
/// command is missing, fails to start or takes too long.
#[cfg(target_os = "linux")]
fn output_within(
    cmd: &mut std::process::Command,
    limit: std::time::Duration,
) -> Option<std::process::Output> {
    use std::process::Stdio;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = std::time::Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().ok(),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// `gsettings get org.gnome.desktop.interface enable-animations` prints "true" or "false".
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "used on Linux only; the tests run it everywhere")
)]
fn gnome_animations_reduce(out: &str) -> Option<bool> {
    match out.trim() {
        "false" => Some(true),
        "true" => Some(false),
        _ => None,
    }
}

/// KDE keeps `AnimationDurationFactor` in the `[KDE]` group of kdeglobals; 0 means "instant".
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "used on Linux only; the tests run it everywhere")
)]
fn kde_animations_reduce(kdeglobals: &str) -> Option<bool> {
    let mut in_kde = false;
    for line in kdeglobals.lines().map(str::trim) {
        if line.starts_with('[') {
            in_kde = line == "[KDE]";
        } else if in_kde && let Some(v) = line.strip_prefix("AnimationDurationFactor=") {
            return v.trim().parse::<f32>().ok().map(|f| f <= 0.0);
        }
    }
    None
}

#[cfg(test)]
mod tests;

/// Can ClipCraft's windows be kept out of screen sharing and recordings on this system (#230)?
/// macOS (the window's sharing type) and Windows (its display affinity) can. On Linux, X11 and
/// Wayland give every program that captures the screen what is on it, and a window has no way
/// to opt out.
pub fn capture_hiding_available() -> bool {
    cfg!(any(target_os = "macos", target_os = "windows"))
}

/// What `EnumThreadWindows` is given: the wish, and how many windows took it.
#[cfg(target_os = "windows")]
struct CaptureJob {
    hide: bool,
    done: usize,
}

/// One top-level window of this thread: exclude it from capture (or put it back).
#[cfg(target_os = "windows")]
#[allow(unsafe_code, reason = "a Win32 enumeration callback (FFI)")]
unsafe extern "system" fn set_window_affinity(
    hwnd: windows_sys::Win32::Foundation::HWND,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_MONITOR, WDA_NONE,
    };
    // SAFETY: `lparam` is the `&mut CaptureJob` that `set_hidden_from_capture` passed to
    // EnumThreadWindows, which calls this on the same thread while that borrow is alive.
    let job = unsafe { &mut *(lparam as *mut CaptureJob) };
    // SAFETY: `hwnd` is a live window handle EnumThreadWindows has just given; the call fails
    // harmlessly for a window it can't change.
    let ok = unsafe {
        if job.hide {
            // Windows 10 2004 and later leave the window out of the capture altogether; older
            // ones only know WDA_MONITOR (the window shows as a black box).
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) != 0
                || SetWindowDisplayAffinity(hwnd, WDA_MONITOR) != 0
        } else {
            SetWindowDisplayAffinity(hwnd, WDA_NONE) != 0
        }
    };
    job.done += usize::from(ok);
    1 // keep going
}

/// Hide ClipCraft's windows from screen sharing and recordings (`hide`), or show them to
/// capture again. True when at least one window took the change; false when there is no window
/// yet, or this system can't do it (call again later when there was no window).
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "Win32 calls (FFI)")
)]
pub fn set_hidden_from_capture(hide: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSWindowSharingType;
        let Some(mtm) = objc2_foundation::MainThreadMarker::new() else {
            return false;
        };
        let windows = objc2_app_kit::NSApplication::sharedApplication(mtm).windows();
        let sharing = if hide {
            NSWindowSharingType::None
        } else {
            NSWindowSharingType::ReadOnly
        };
        for w in &windows {
            w.setSharingType(sharing);
        }
        return !windows.is_empty();
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;
        let mut job = CaptureJob { hide, done: 0 };
        // SAFETY: the callback only reads `job` through the pointer, during this call.
        unsafe {
            EnumThreadWindows(
                GetCurrentThreadId(),
                Some(set_window_affinity),
                (&raw mut job) as isize,
            );
        }
        return job.done > 0;
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    {
        let _ = hide;
        false
    }
}

/// Whether this computer can tell which app is in front (for Exclusions and "copied from").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "used on Linux only; the tests run it everywhere")
)]
pub enum FrontAppSupport {
    Available,
    /// A Wayland session: other apps' windows are private there.
    Wayland,
    /// X11 without a window manager that says which window is active.
    Unavailable,
}

pub fn front_app_support() -> FrontAppSupport {
    #[cfg(target_os = "linux")]
    {
        static SUPPORT: std::sync::OnceLock<FrontAppSupport> = std::sync::OnceLock::new();
        return *SUPPORT.get_or_init(|| {
            let session = std::env::var("XDG_SESSION_TYPE").ok();
            let wayland = std::env::var("WAYLAND_DISPLAY").ok();
            if session_is_wayland(session.as_deref(), wayland.as_deref()) {
                FrontAppSupport::Wayland
            } else if crate::x11_front::available() {
                FrontAppSupport::Available
            } else {
                FrontAppSupport::Unavailable
            }
        });
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    FrontAppSupport::Available
}

/// Is this an X11 session (Linux outside Wayland)? There winit writes the "dark" theme hint for
/// a window handed back to the system theme, so the title bar is given the resolved base instead
/// (spec §5.2).
pub fn x11_session() -> bool {
    #[cfg(target_os = "linux")]
    {
        let session = std::env::var("XDG_SESSION_TYPE").ok();
        let wayland = std::env::var("WAYLAND_DISPLAY").ok();
        return !session_is_wayland(session.as_deref(), wayland.as_deref());
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    false
}

/// Is this a Wayland session (Linux only)? There an app cannot take keys from other apps, so
/// the shortcuts that work from any app are not available (Settings → Shortcuts says so).
pub fn wayland_session() -> bool {
    cfg!(target_os = "linux") && !x11_session()
}

/// A Wayland session, from `XDG_SESSION_TYPE` and `WAYLAND_DISPLAY`. Under Wayland the X11
/// answer would only cover the older apps that run through XWayland, so it is not used at all.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "used on Linux only; the tests run it everywhere")
)]
fn session_is_wayland(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    match session_type.map(str::trim) {
        Some(t) if t.eq_ignore_ascii_case("wayland") => true,
        Some(t) if t.eq_ignore_ascii_case("x11") => false,
        _ => wayland_display.is_some_and(|d| !d.trim().is_empty()),
    }
}

/// The app behind an X11 window: named by its class (the second part of `WM_CLASS`,
/// "instance\0Class\0"), identified by its program path, like on Windows.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "used on Linux only; the tests run it everywhere")
)]
pub fn linux_app_ref(
    wm_class: &[u8],
    exe: Option<&std::path::Path>,
    comm: Option<&str>,
) -> Option<crate::store::AppRef> {
    let mut parts = wm_class
        .split(|b| *b == 0)
        .map(|p| String::from_utf8_lossy(p).trim().to_string());
    let instance = parts.next().unwrap_or_default();
    let class = parts.next().unwrap_or_default();
    let path = exe
        .map(|p| {
            p.to_string_lossy()
                .trim_end_matches(" (deleted)")
                .to_string()
        })
        .unwrap_or_default();
    let stem = std::path::Path::new(&path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = [class, instance, comm.unwrap_or("").trim().to_string(), stem]
        .into_iter()
        .find(|n| !n.is_empty())?;
    Some(crate::store::AppRef {
        name,
        id: path.clone(),
        path,
    })
}

/// Name and program of a Linux .desktop file, unless it is hidden from menus.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "used on Linux only; the tests run it everywhere")
)]
pub fn desktop_entry(text: &str) -> Option<(String, Option<String>)> {
    let (mut name, mut exec, mut in_entry) = (None, None, false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=") {
            name.get_or_insert_with(|| v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Exec=") {
            // The program is the first word; "env FOO=1 prog" and field codes like %U are skipped.
            exec = v
                .split_whitespace()
                .find(|w| *w != "env" && !w.contains('=') && !w.starts_with('%'))
                .map(|w| w.trim_matches('"').to_string());
        } else if line == "NoDisplay=true" || line == "Hidden=true" {
            return None;
        }
    }
    name.filter(|n| !n.is_empty()).map(|n| (n, exec))
}

/// Whether the app in front is ClipCraft itself.
pub fn is_self(app: &crate::store::AppRef) -> bool {
    app.name.eq_ignore_ascii_case("clipcraft")
        || std::env::current_exe()
            .ok()
            .is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&app.id))
}

/// What other apps put on the copied content, besides the content itself.
#[derive(Default, Clone, Debug)]
pub struct Marks {
    /// Password managers mark passwords as confidential.
    pub confidential: bool,
    /// Short-lived (one-time codes and the like): never saved.
    pub transient: bool,
    /// Copied on another Apple device.
    pub remote: bool,
    /// Every kind of data on the clipboard. Some apps add their own (1Password adds
    /// "com.agilebits.onepassword"), which tells where the copy came from even when the app
    /// wasn't in front.
    pub types: Vec<String>,
}

/// Windows: "leave this copy alone" for every clipboard monitor (password managers set it).
const WIN_EXCLUDE: &str = "ExcludeClipboardContentFromMonitorProcessing";
/// Windows: a DWORD; 0 keeps the copy out of Win+V history.
const WIN_HISTORY: &str = "CanIncludeInClipboardHistory";
/// Windows: a DWORD; 0 keeps the copy out of the cloud clipboard.
const WIN_CLOUD: &str = "CanUploadToCloudClipboard";
/// Linux (KDE's convention, also used by KeePassXC): the value `secret` marks a password.
const KDE_PASSWORD_HINT: &str = "x-kde-passwordManagerHint";

/// The marks a clipboard carries, from its list of data types on any system, and the data of
/// the few marker types whose value matters (`data` is asked only for those). macOS names its
/// marks `org.nspasteboard.*`, Windows uses registered clipboard formats, Linux a MIME type.
pub fn marks_from_types(
    types: Vec<String>,
    mut data: impl FnMut(&str) -> Option<Vec<u8>>,
) -> Marks {
    let mut m = Marks::default();
    for t in &types {
        match t.as_str() {
            "org.nspasteboard.ConcealedType" => m.confidential = true,
            "org.nspasteboard.TransientType" | "org.nspasteboard.AutoGeneratedType" => {
                m.transient = true;
            }
            "com.apple.is-remote-clipboard" => m.remote = true,
            // Any data in this format means "don't record it": never saved, like short-lived.
            WIN_EXCLUDE => m.transient = true,
            // A DWORD of 0 keeps the copy out of history or sync: a password. A value that
            // can't be read counts as 0, since apps add these formats to hide a copy.
            WIN_HISTORY | WIN_CLOUD => {
                let allowed = data(t)
                    .and_then(|d| {
                        d.get(..4)
                            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    })
                    .is_some_and(|v| v != 0);
                m.confidential |= !allowed;
            }
            KDE_PASSWORD_HINT => {
                m.confidential |= data(t).is_some_and(|d| d.trim_ascii() == b"secret");
            }
            _ => {}
        }
    }
    m.types = types;
    m
}

/// Read the marks on the current clipboard (see `marks_from_types`).
pub fn clipboard_marks() -> Marks {
    #[cfg(target_os = "macos")]
    {
        return objc2::rc::autoreleasepool(|_| {
            let pb = objc2_app_kit::NSPasteboard::generalPasteboard();
            let mut types = Vec::new();
            if let Some(list) = pb.types() {
                for i in 0..list.count() {
                    types.push(list.objectAtIndex(i).to_string());
                }
            }
            // No macOS mark needs its data.
            marks_from_types(types, |_| None)
        });
    }
    #[cfg(target_os = "windows")]
    {
        let (types, data) = windows_marker_formats();
        return marks_from_types(types, |t| {
            data.iter().find(|(n, _)| n == t).map(|(_, d)| d.clone())
        });
    }
    #[cfg(target_os = "linux")]
    {
        let (types, hint) = crate::linux_clip::marker_types();
        return marks_from_types(types, |t| {
            if t == KDE_PASSWORD_HINT {
                hint.clone()
            } else {
                None
            }
        });
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    Marks::default()
}

/// Windows: which of the marker formats are on the clipboard, and the data of the DWORD ones.
/// Other formats are left out: Windows apps name no source in them, as some macOS apps do.
#[cfg(target_os = "windows")]
#[allow(unsafe_code, reason = "Win32 clipboard calls (FFI)")]
fn windows_marker_formats() -> (Vec<String>, Vec<(String, Vec<u8>)>) {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    let mut present = Vec::new();
    for name in [WIN_EXCLUDE, WIN_HISTORY, WIN_CLOUD] {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call.
        let format = unsafe { RegisterClipboardFormatW(wide.as_ptr()) };
        // SAFETY: takes a format number only, and needs no open clipboard.
        if format != 0 && unsafe { IsClipboardFormatAvailable(format) } != 0 {
            present.push((name, format));
        }
    }
    let mut data = Vec::new();
    if present.iter().any(|(n, _)| *n != WIN_EXCLUDE) {
        // Another program may hold the clipboard for a moment.
        let open = (0..5).any(|i| {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            // SAFETY: a null owner window is allowed; the clipboard is closed below.
            unsafe { OpenClipboard(std::ptr::null_mut()) != 0 }
        });
        if open {
            for (name, format) in &present {
                // SAFETY: the clipboard is open, and the handle it gives is only read between
                // GlobalLock and GlobalUnlock, within the size GlobalSize reports.
                unsafe {
                    let h = GetClipboardData(*format);
                    if h.is_null() {
                        continue;
                    }
                    let p = GlobalLock(h);
                    if p.is_null() {
                        continue;
                    }
                    let len = GlobalSize(h).min(16);
                    let bytes = std::slice::from_raw_parts(p.cast::<u8>(), len).to_vec();
                    GlobalUnlock(h);
                    data.push(((*name).to_string(), bytes));
                }
            }
            // SAFETY: closes the clipboard opened above.
            unsafe { CloseClipboard() };
        }
    }
    let types = present.iter().map(|(n, _)| (*n).to_string()).collect();
    (types, data)
}

/// Put `text` on the clipboard marked so that other clipboard managers, the system's clipboard
/// history and clipboard sync leave it alone (for secrets and sensitive items). macOS: the
/// `org.nspasteboard.ConcealedType` mark, and kept off Universal Clipboard. Windows: the three
/// formats password managers set. Linux: KDE's password hint. True when it worked.
pub fn set_concealed_text(cb: &mut arboard::Clipboard, text: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = cb;
        return objc2::rc::autoreleasepool(|_| {
            use objc2_app_kit::{NSPasteboard, NSPasteboardContentsOptions};
            use objc2_foundation::NSString;
            let pb = NSPasteboard::generalPasteboard();
            // Clears the clipboard, and keeps the next contents on this Mac only.
            pb.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
            pb.setString_forType(
                &NSString::from_str(text),
                &NSString::from_str("public.utf8-plain-text"),
            ) && pb.setString_forType(
                &NSString::from_str(""),
                &NSString::from_str("org.nspasteboard.ConcealedType"),
            )
        });
    }
    #[cfg(target_os = "windows")]
    {
        use arboard::SetExtWindows;
        return cb
            .set()
            .exclude_from_monitoring()
            .exclude_from_history()
            .exclude_from_cloud()
            .text(text)
            .is_ok();
    }
    #[cfg(target_os = "linux")]
    {
        use arboard::SetExtLinux;
        return cb.set().exclude_from_history().text(text).is_ok();
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    cb.set_text(text).is_ok()
}

/// Why "start when I log in" couldn't be changed (the system's words).
#[derive(Debug, thiserror::Error)]
pub enum LaunchAtLoginError {
    /// Where ClipCraft's program is couldn't be found.
    #[error(transparent)]
    Exe(#[from] std::io::Error),
    /// The system refused to add or remove the login item.
    #[error(transparent)]
    System(#[from] auto_launch::Error),
}

/// Turn "start when I log in" on or off.
pub fn set_launch_at_login(on: bool) -> Result<(), LaunchAtLoginError> {
    let exe = std::env::current_exe()?;
    // Inside an AppImage the program runs from a temporary mount that changes every start;
    // the AppImage file itself is the thing to start at login (only ClipCraft's own: see
    // `own_appimage_from`).
    #[cfg(all(target_os = "linux", not(feature = "app-store")))]
    let exe = crate::update_install::own_appimage().unwrap_or(exe);
    // A sandboxed app cannot write a LaunchAgent: the store edition registers itself with
    // SMAppService (macOS 13 or later, the edition's minimum).
    let mode = if cfg!(feature = "app-store") {
        auto_launch::MacOSLaunchMode::SMAppService
    } else {
        auto_launch::MacOSLaunchMode::LaunchAgent
    };
    let launcher = auto_launch::AutoLaunchBuilder::new()
        .set_app_name("ClipCraft")
        .set_app_path(&exe.to_string_lossy())
        .set_macos_launch_mode(mode)
        .set_args(&["--hidden"])
        .build()?;
    if on {
        launcher.enable()?;
    } else {
        launcher.disable()?;
    }
    Ok(())
}

/// A security-scoped bookmark of a folder the person picked in the open panel: what lets the
/// sandboxed edition reach it again after a restart. None when macOS refuses.
#[cfg(all(target_os = "macos", feature = "app-store"))]
pub fn folder_bookmark(folder: &std::path::Path) -> Option<Vec<u8>> {
    use objc2_foundation::{NSString, NSURL, NSURLBookmarkCreationOptions};
    let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(folder.to_str()?), true);
    url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
        NSURLBookmarkCreationOptions::WithSecurityScope,
        None,
        None,
    )
    .ok()
    .map(|d| d.to_vec())
}

/// Open the folder of a bookmark and start using it, for as long as the app runs. Returns
/// where it is now and, when the bookmark is out of date (the folder moved), that it should be
/// made again. None when the folder is gone or macOS refuses.
#[cfg(all(target_os = "macos", feature = "app-store"))]
#[allow(
    unsafe_code,
    reason = "resolves a security-scoped bookmark (Foundation)"
)]
pub fn open_folder_bookmark(data: &[u8]) -> Option<(std::path::PathBuf, bool)> {
    use objc2::runtime::Bool;
    use objc2_foundation::{NSData, NSURL, NSURLBookmarkResolutionOptions};
    let mut stale = Bool::NO;
    // SAFETY: `stale` is a valid pointer for the call, which only writes it.
    let url = unsafe {
        NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
            &NSData::with_bytes(data),
            NSURLBookmarkResolutionOptions::WithSecurityScope,
            None,
            &raw mut stale,
        )
    }
    .ok()?;
    // SAFETY: the URL came from a security-scoped bookmark. Access is never stopped: the
    // app uses the folder for as long as it runs.
    if !unsafe { url.startAccessingSecurityScopedResource() } {
        return None;
    }
    let path = url.path()?.to_string();
    Some((std::path::PathBuf::from(path), stale.as_bool()))
}

/// Did macOS start this run because the person logged in? A login item gets no `--hidden`
/// argument, so the store edition asks the event that launched it.
#[cfg(all(target_os = "macos", feature = "app-store"))]
#[allow(
    unsafe_code,
    reason = "reads the launch Apple event (Objective-C messages)"
)]
pub fn launched_at_login() -> bool {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    const OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");
    const PROPERTY_DATA: u32 = u32::from_be_bytes(*b"prdt");
    const LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");
    // SAFETY: `sharedAppleEventManager` returns a shared object; `currentAppleEvent` and
    // `paramDescriptorForKeyword:` return an object or nil, held as an `Option`; `eventID` and
    // `enumCodeValue` return a FourCharCode. Called on the main thread while launching.
    unsafe {
        let manager: Retained<AnyObject> =
            msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        let event: Option<Retained<AnyObject>> = msg_send![&manager, currentAppleEvent];
        let Some(event) = event else {
            return false;
        };
        let id: u32 = msg_send![&event, eventID];
        let param: Option<Retained<AnyObject>> =
            msg_send![&event, paramDescriptorForKeyword: PROPERTY_DATA];
        let Some(param) = param else {
            return false;
        };
        let code: u32 = msg_send![&param, enumCodeValue];
        id == OPEN_APPLICATION && code == LOGIN_ITEM
    }
}

/// Ask the person to pick apps (macOS: from Applications; Windows: programs), for the Exclude list.
pub fn pick_apps() -> Vec<crate::store::AppRef> {
    let dialog = rfd::FileDialog::new().set_title("Choose apps to exclude");
    #[cfg(target_os = "macos")]
    let dialog = dialog
        .set_directory("/Applications")
        .add_filter("Applications", &["app"]);
    #[cfg(target_os = "windows")]
    let dialog = dialog.add_filter("Programs", &["exe"]);
    dialog
        .pick_files()
        .unwrap_or_default()
        .iter()
        .map(|p| app_from_path(p))
        .collect()
}

/// Name and id of an app file: bundle id on macOS, the program path on Windows.
pub fn app_from_path(path: &std::path::Path) -> crate::store::AppRef {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSBundle, NSString};
        return objc2::rc::autoreleasepool(|_| {
            let ns_path = NSString::from_str(&path.to_string_lossy());
            let Some(bundle) = NSBundle::bundleWithPath(&ns_path) else {
                return crate::store::AppRef {
                    name: stem.clone(),
                    id: String::new(),
                    path: path.to_string_lossy().to_string(),
                };
            };
            let id = bundle
                .bundleIdentifier()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let read = |key: &str| {
                bundle
                    .objectForInfoDictionaryKey(&NSString::from_str(key))
                    .and_then(|o| o.downcast::<NSString>().ok())
                    .map(|s| s.to_string())
                    .filter(|s| !s.trim().is_empty())
            };
            let name = read("CFBundleDisplayName")
                .or_else(|| read("CFBundleName"))
                .unwrap_or(stem.clone());
            crate::store::AppRef {
                name,
                id,
                path: path.to_string_lossy().to_string(),
            }
        });
    }
    #[cfg(target_os = "windows")]
    {
        return crate::store::AppRef {
            name: stem,
            id: path.to_string_lossy().to_string(),
            path: path.to_string_lossy().to_string(),
        };
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    crate::store::AppRef {
        name: stem,
        id: String::new(),
        path: path.to_string_lossy().to_string(),
    }
}

/// An app's icon as RGBA pixels (about 64×64), if this system can give one.
#[cfg_attr(
    target_os = "macos",
    allow(unsafe_code, reason = "two AppKit methods objc2 marks unsafe")
)]
pub fn app_icon_rgba(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    if path.is_empty() {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        use objc2::AnyThread;
        use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
        use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
        let png = objc2::rc::autoreleasepool(|_| {
            let icon = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
            let mut rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(64.0, 64.0));
            // SAFETY: `rect` is a live local; no context or hints are passed.
            let cg =
                unsafe { icon.CGImageForProposedRect_context_hints(&raw mut rect, None, None) }?;
            let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg);
            let props = NSDictionary::new();
            // SAFETY: `rep` was just made from a valid CGImage, and `props` is an empty dictionary.
            let data = unsafe {
                rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props)
            }?;
            Some(data.to_vec())
        })?;
        let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
            .ok()?
            .to_rgba8();
        let img = if img.width() > 64 {
            image::imageops::thumbnail(&img, 64, 64)
        } else {
            img
        };
        return Some((img.width() as usize, img.height() as usize, img.into_raw()));
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    None
}

/// Why the system drew no PDF page (#461).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PdfError {
    /// No PDF renderer on this system (Linux).
    #[error("no PDF renderer on this system")]
    Unavailable,
    /// The system couldn't open or draw it (damaged, password-protected): what it said.
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "windows")),
        allow(dead_code, reason = "Linux has no renderer, so nothing it can say")
    )]
    #[error("{0}")]
    System(String),
}

/// The first page of the PDF at `path`, drawn at most `max_side` pixels across, as PNG bytes
/// (#461). The system's own renderer: AppKit on macOS (an `NSImage` opens a PDF's first page),
/// `Windows.Data.Pdf` on Windows; [`PdfError::Unavailable`] where there is none (Linux).
/// Called on the preview's own thread.
#[cfg_attr(
    target_os = "macos",
    allow(unsafe_code, reason = "AppKit calls that objc2 marks unsafe")
)]
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "RoInitialize has no safe wrapper")
)]
pub fn pdf_first_page_png(path: &str, max_side: u32) -> Result<Vec<u8>, PdfError> {
    #[cfg(target_os = "macos")]
    {
        use objc2::AnyThread;
        use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
        use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
        let png = objc2::rc::autoreleasepool(|_| {
            let img = NSImage::initWithContentsOfFile(NSImage::alloc(), &NSString::from_str(path))?;
            let size = img.size();
            let usable = |v: f64| v.is_finite() && v > 0.0;
            if !usable(size.width) || !usable(size.height) {
                return None;
            }
            let scale = f64::from(max_side) / size.width.max(size.height);
            let mut rect = NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(
                    (size.width * scale).round().max(1.0),
                    (size.height * scale).round().max(1.0),
                ),
            );
            // SAFETY: `rect` is a live local; no context or hints are passed.
            let cg =
                unsafe { img.CGImageForProposedRect_context_hints(&raw mut rect, None, None) }?;
            let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg);
            let props = NSDictionary::new();
            // SAFETY: `rep` was just made from a valid CGImage, and `props` is an empty dictionary.
            let data = unsafe {
                rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props)
            }?;
            Some(data.to_vec())
        });
        return png.ok_or_else(|| PdfError::System("AppKit couldn't draw the page".into()));
    }
    #[cfg(target_os = "windows")]
    {
        use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
        use windows::Graphics::Imaging::BitmapEncoder;
        use windows::Storage::StorageFile;
        use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
        use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
        // SAFETY: a valid apartment type, from the thread that makes the WinRT calls below;
        // nothing is passed by pointer. A second call on the same thread is answered with an
        // error code that is fine to ignore.
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        // `StorageFile` takes only a full path in Windows' own form, with backslashes.
        let path = path.replace('/', "\\");
        let render = || -> windows::core::Result<Vec<u8>> {
            let file =
                StorageFile::GetFileFromPathAsync(&windows::core::HSTRING::from(&path))?.join()?;
            let doc = PdfDocument::LoadFromFileAsync(&file)?.join()?;
            if doc.PageCount()? == 0 {
                return Err(windows::core::Error::empty());
            }
            let page = doc.GetPage(0)?;
            let size = page.Size()?;
            let longest = size.Width.max(size.Height);
            if !longest.is_finite() || longest <= 0.0 {
                return Err(windows::core::Error::empty());
            }
            let scale = max_side as f32 / longest;
            let options = PdfPageRenderOptions::new()?;
            options.SetDestinationWidth(((size.Width * scale).round() as u32).max(1))?;
            options.SetDestinationHeight(((size.Height * scale).round() as u32).max(1))?;
            options.SetBitmapEncoderId(BitmapEncoder::PngEncoderId()?)?;
            let stream = InMemoryRandomAccessStream::new()?;
            page.RenderWithOptionsToStreamAsync(&stream, &options)?
                .join()?;
            let len = u32::try_from(stream.Size()?).map_err(|_| windows::core::Error::empty())?;
            let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
            reader.LoadAsync(len)?.join()?;
            let mut png = vec![0u8; len as usize];
            reader.ReadBytes(&mut png)?;
            Ok(png)
        };
        return render().map_err(|e| PdfError::System(format!("{:?}: {}", e.code(), e.message())));
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    {
        let _ = (path, max_side);
        Err(PdfError::Unavailable)
    }
}

/// The modifier keys held down right now (also while another app has the keyboard), for "paste
/// when I let go of the shortcut keys" (#231). None where the system doesn't tell (Wayland):
/// the setting then never pastes.
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "Win32 calls (FFI)")
)]
pub fn modifiers_held() -> Option<crate::shortcuts::Mods> {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSEvent, NSEventModifierFlags};
        let f = NSEvent::modifierFlags_class();
        return Some(crate::shortcuts::Mods {
            ctrl: f.contains(NSEventModifierFlags::Control),
            alt: f.contains(NSEventModifierFlags::Option),
            shift: f.contains(NSEventModifierFlags::Shift),
            cmd: f.contains(NSEventModifierFlags::Command),
        });
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        };
        // SAFETY: GetAsyncKeyState only reads the keyboard state for a virtual-key code.
        let down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
        return Some(crate::shortcuts::Mods {
            ctrl: down(VK_CONTROL),
            alt: down(VK_MENU),
            shift: down(VK_SHIFT),
            cmd: down(VK_LWIN) || down(VK_RWIN),
        });
    }
    #[cfg(target_os = "linux")]
    {
        let (shift, ctrl, alt, sup) = crate::x11_front::modifiers_held()?;
        return Some(crate::shortcuts::Mods {
            ctrl,
            alt,
            shift,
            cmd: sup,
        });
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    None
}

/// Where the mouse pointer is on screen, in points from the top-left of the main display.
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "a Win32 call (FFI)")
)]
pub fn cursor_position(pixels_per_point: f32) -> Option<eframe::egui::Pos2> {
    #[cfg(target_os = "macos")]
    {
        let _ = pixels_per_point;
        let mtm = objc2_foundation::MainThreadMarker::new()?;
        let p = objc2_app_kit::NSEvent::mouseLocation();
        // macOS counts from the bottom-left of the main display.
        let screens = objc2_app_kit::NSScreen::screens(mtm);
        let main_h = if screens.count() > 0 {
            screens.objectAtIndex(0).frame().size.height
        } else {
            0.0
        };
        return Some(eframe::egui::pos2(p.x as f32, (main_h - p.y) as f32));
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT { x: 0, y: 0 };
        // SAFETY: GetCursorPos writes one POINT into the live local `pt`.
        if unsafe { GetCursorPos(&raw mut pt) } == 0 {
            return None;
        }
        let k = pixels_per_point.max(0.5);
        return Some(eframe::egui::pos2(pt.x as f32 / k, pt.y as f32 / k));
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    {
        let _ = pixels_per_point;
        None
    }
}

/// The usable area (without menu bar / Dock / taskbar) of the screen the pointer is on,
/// in the same top-left, points-based coordinates as `cursor_position`.
#[cfg_attr(
    target_os = "windows",
    allow(unsafe_code, reason = "Win32 calls (FFI)")
)]
pub fn screen_under_cursor(pixels_per_point: f32) -> Option<eframe::egui::Rect> {
    #[cfg(target_os = "macos")]
    {
        let _ = pixels_per_point;
        let mtm = objc2_foundation::MainThreadMarker::new()?;
        let p = objc2_app_kit::NSEvent::mouseLocation();
        let screens = objc2_app_kit::NSScreen::screens(mtm);
        if screens.count() == 0 {
            return None;
        }
        let main_h = screens.objectAtIndex(0).frame().size.height;
        for i in 0..screens.count() {
            let sc = screens.objectAtIndex(i);
            let f = sc.frame();
            let inside = p.x >= f.origin.x
                && p.x <= f.origin.x + f.size.width
                && p.y >= f.origin.y
                && p.y <= f.origin.y + f.size.height;
            if inside {
                // Flip from macOS's bottom-left origin to top-left.
                let v = sc.visibleFrame();
                let top = main_h - (v.origin.y + v.size.height);
                return Some(eframe::egui::Rect::from_min_size(
                    eframe::egui::pos2(v.origin.x as f32, top as f32),
                    eframe::egui::vec2(v.size.width as f32, v.size.height as f32),
                ));
            }
        }
        return None;
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        // SAFETY: plain Win32 calls writing into live locals. MONITORINFO is plain data, so
        // all-zero is a valid value, and cbSize is set before GetMonitorInfoW reads it.
        unsafe {
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&raw mut pt) == 0 {
                return None;
            }
            let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(mon, &raw mut info) == 0 {
                return None;
            }
            let k = pixels_per_point.max(0.5);
            let r = info.rcWork;
            return Some(eframe::egui::Rect::from_min_max(
                eframe::egui::pos2(r.left as f32 / k, r.top as f32 / k),
                eframe::egui::pos2(r.right as f32 / k, r.bottom as f32 / k),
            ));
        }
    }
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    {
        let _ = pixels_per_point;
        None
    }
}

/// Where to put a box of `size` next to the pointer, kept inside `screen`.
pub fn place_near(
    cursor: eframe::egui::Pos2,
    size: eframe::egui::Vec2,
    screen: Option<eframe::egui::Rect>,
) -> eframe::egui::Pos2 {
    let mut x = cursor.x + 6.0;
    let mut y = cursor.y + 6.0;
    if let Some(s) = screen {
        let margin = 8.0;
        // Not enough room to the right / below: open to the left / above the pointer instead.
        if x + size.x > s.right() - margin {
            x = cursor.x - size.x - 6.0;
        }
        if y + size.y > s.bottom() - margin {
            y = cursor.y - size.y - 6.0;
        }
        x = x.clamp(
            s.left() + margin,
            (s.right() - size.x - margin).max(s.left() + margin),
        );
        y = y.clamp(
            s.top() + margin,
            (s.bottom() - size.y - margin).max(s.top() + margin),
        );
    }
    eframe::egui::pos2(x, y)
}

// ---- System notification of a copy that became temporary (#364) -----------------------------
//
// One notification with the kind and the time left, and the buttons "Keep it", "Delete now" and
// "Save to Secrets…" where the system has buttons; a click opens ClipCraft on the item. The
// buttons come back through `temp_notice::post` from the system's own thread. The text is only
// what `temp_notice::compose` says: never the copied text.

/// The app's identity for the notification service (the macOS bundle id, the Windows
/// AppUserModelID, the Linux icon name base).
#[cfg(any(target_os = "windows", target_os = "linux"))]
const NOTICE_APP_ID: &str = "io.github.murillomaia.clipcraft";

/// What the system's notifications can do for ClipCraft right now.
#[cfg_attr(
    not(target_os = "macos"),
    allow(
        dead_code,
        reason = "only macOS can say no to a notification or run without being installed"
    )
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeSupport {
    /// A notification can be sent (macOS: or the system will ask the first time).
    Ready,
    /// macOS only: a build that runs from a build folder, not as the installed app, can't send
    /// notifications. The message in the window is used instead.
    NeedsInstalledApp,
    /// The person said no in the system's settings. The message in the window is used instead.
    Denied,
}

/// What the system's notifications can do for ClipCraft right now.
pub fn system_notice_support() -> NoticeSupport {
    #[cfg(target_os = "macos")]
    return mac_notice::support();
    #[cfg(not(target_os = "macos"))]
    NoticeSupport::Ready
}

/// Ask the system for the permission to notify (macOS shows its question the first time; the
/// other systems need none). Called when the person chooses "System notification", and again
/// before the first notice, never at launch.
pub fn ask_notice_permission() {
    #[cfg(target_os = "macos")]
    mac_notice::ask();
}

/// Look up, without asking, whether the system lets ClipCraft notify (the answer comes back for
/// `system_notice_support`).
pub fn refresh_notice_support() {
    #[cfg(target_os = "macos")]
    mac_notice::refresh();
}

/// Send the notification for item `item`, which goes in `left_secs` (Windows and Linux take
/// the notification away by themselves then, even if ClipCraft has quit). With `buttons`, the
/// notification has "Keep it", "Delete now" and "Save to Secrets…"; without (a burst of items,
/// which the buttons could not all act on), only a click that opens ClipCraft. False when the
/// system can't show it (the caller then says it in the window instead); true when it was
/// handed over, also when macOS is asking for permission first. A system that fails after that
/// (no notification service, or the permission refused) says so with `Action::NotShown`, and
/// the window says it instead (#368).
pub fn notify_temporary(title: &str, body: &str, item: u64, left_secs: u64, buttons: bool) -> bool {
    #[cfg(target_os = "macos")]
    return {
        let _ = left_secs;
        mac_notice::notify(title, body, item, buttons)
    };
    #[cfg(target_os = "linux")]
    return linux_notice::notify(title, body, item, left_secs, buttons);
    #[cfg(target_os = "windows")]
    return win_notice::notify(title, body, item, left_secs, buttons);
    #[allow(
        unreachable_code,
        reason = "the fallback for systems with no branch above; unreachable on the others"
    )]
    {
        let _ = (title, body, item, left_secs, buttons);
        false
    }
}

/// Take back the notification of item `item`, which was kept, deleted, saved to Secrets or has
/// gone (where the system can).
pub fn withdraw_notice(item: u64) {
    #[cfg(target_os = "macos")]
    mac_notice::withdraw(item);
    #[cfg(target_os = "windows")]
    win_notice::withdraw(item);
    #[cfg(target_os = "linux")]
    linux_notice::withdraw(item);
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let _ = item;
}

/// A number that differs in every run of ClipCraft. Item ids are reused from one run to the
/// next (temporary items are not saved), so a banner left in the notification centre by an
/// earlier run could name another item now: the run's number is part of the identifier, and
/// what carries another run's is not acted on (#368).
#[cfg(target_os = "macos")]
fn run_nonce() -> u64 {
    static NONCE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *NONCE.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        // The low bits of the clock and the process number: different even for two starts in
        // one second.
        (nanos as u64) ^ (u64::from(std::process::id()) << 40)
    })
}

/// The identifier of item `item`'s notification in the run numbered `nonce`.
#[cfg(target_os = "macos")]
fn notice_id(nonce: u64, item: u64) -> String {
    format!("clipcraft.temp.{nonce:x}.{item}")
}

/// What a notification identifier is about, for the run numbered `nonce`.
#[cfg(target_os = "macos")]
#[derive(Debug, PartialEq, Eq)]
enum NoticeOf {
    /// An item of this run.
    Item(u64),
    /// ClipCraft's, from an earlier run (or an older version): its item may be another one now.
    Stale,
    /// Not ClipCraft's temporary notice at all.
    Other,
}

#[cfg(target_os = "macos")]
fn notice_of(identifier: &str, nonce: u64) -> NoticeOf {
    let Some(rest) = identifier.strip_prefix("clipcraft.temp.") else {
        return NoticeOf::Other;
    };
    match rest.split_once('.') {
        Some((n, item)) if u64::from_str_radix(n, 16).ok() == Some(nonce) => {
            item.parse().map_or(NoticeOf::Other, NoticeOf::Item)
        }
        _ => NoticeOf::Stale,
    }
}

#[cfg(target_os = "macos")]
#[allow(
    unsafe_code,
    reason = "defines the notification centre's delegate class (objc2's define_class!) and calls its completion blocks"
)]
mod mac_notice {
    use super::{NoticeOf, NoticeSupport, notice_id, notice_of, run_nonce};
    use crate::i18n::t;
    use crate::sync::LockExt;
    use crate::temp_notice::{Action, post};
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, ProtocolObject};
    use objc2::{AnyThread, define_class, msg_send};
    use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSObjectProtocol, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent,
        UNNotification, UNNotificationAction, UNNotificationActionOptions, UNNotificationCategory,
        UNNotificationCategoryOptions, UNNotificationPresentationOptions, UNNotificationRequest,
        UNNotificationResponse, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// The person said no in System Settings (learnt from the system's own answers).
    static DENIED: AtomicBool = AtomicBool::new(false);

    /// The items whose notice was handed over and not taken back. The first notice waits for
    /// the person's answer to the system's question; if the item went meanwhile, it isn't sent.
    static LIVE: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

    fn live(item: u64) -> bool {
        LIVE.lock_or_recover()
            .as_ref()
            .is_some_and(|l| l.contains(&item))
    }

    const CATEGORY: &str = "clipcraft.temp";
    const KEEP: &str = "clipcraft.keep";
    const DELETE: &str = "clipcraft.delete";
    const SECRET: &str = "clipcraft.secret";
    const DEFAULT_ACTION: &str = "com.apple.UNNotificationDefaultActionIdentifier";

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "ClipCraftNoticeDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            // Show the banner even while ClipCraft is the front app.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                done: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                done.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                done: &block2::DynBlock<dyn Fn()>,
            ) {
                let identifier = response.notification().request().identifier().to_string();
                let action = response.actionIdentifier().to_string();
                match notice_of(&identifier, run_nonce()) {
                    NoticeOf::Item(item) => match action.as_str() {
                        KEEP => post(Action::Keep, item),
                        DELETE => post(Action::Delete, item),
                        SECRET => post(Action::SaveToSecrets, item),
                        DEFAULT_ACTION => post(Action::Open, item),
                        _ => {}
                    },
                    // A banner of an earlier run: its item may be another one now, so a button
                    // does nothing; a click only opens ClipCraft, on no item (id 0 is never one).
                    NoticeOf::Stale if action == DEFAULT_ACTION => post(Action::Open, 0),
                    NoticeOf::Stale | NoticeOf::Other => {}
                }
                done.call(());
            }
        }
    );

    impl Delegate {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(());
            // SAFETY: `init` of NSObject, called once on the freshly allocated object.
            unsafe { msg_send![super(this), init] }
        }
    }

    thread_local! {
        /// The centre keeps its delegate weakly: this is the one that holds it.
        static DELEGATE: RefCell<Option<Retained<Delegate>>> = const { RefCell::new(None) };
    }

    /// The notification centre, only for an app that is a bundle with an identifier: asking
    /// for it from a bare executable raises an exception.
    fn center() -> Option<Retained<UNUserNotificationCenter>> {
        NSBundle::mainBundle().bundleIdentifier()?;
        let c = UNUserNotificationCenter::currentNotificationCenter();
        DELEGATE.with(|d| {
            let mut d = d.borrow_mut();
            let delegate = d.get_or_insert_with(Delegate::new);
            c.setDelegate(Some(ProtocolObject::from_ref(&**delegate)));
        });
        Some(c)
    }

    pub fn support() -> NoticeSupport {
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            NoticeSupport::NeedsInstalledApp
        } else if DENIED.load(Ordering::Relaxed) {
            NoticeSupport::Denied
        } else {
            NoticeSupport::Ready
        }
    }

    pub fn refresh() {
        let Some(c) = center() else { return };
        let block = RcBlock::new(
            |settings: std::ptr::NonNull<objc2_user_notifications::UNNotificationSettings>| {
                // SAFETY: the system hands over a valid settings object for the call.
                let status = unsafe { settings.as_ref() }.authorizationStatus();
                DENIED.store(status == UNAuthorizationStatus::Denied, Ordering::Relaxed);
            },
        );
        c.getNotificationSettingsWithCompletionHandler(&block);
    }

    pub fn ask() {
        let Some(c) = center() else { return };
        let block = RcBlock::new(|granted: Bool, _error: *mut NSError| {
            DENIED.store(!granted.as_bool(), Ordering::Relaxed);
        });
        c.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &block);
    }

    /// The three buttons, in the language in use.
    fn categories(c: &UNUserNotificationCenter) {
        let action = |id: &str, title: &str, options: UNNotificationActionOptions| {
            UNNotificationAction::actionWithIdentifier_title_options(
                &NSString::from_str(id),
                &NSString::from_str(title),
                options,
            )
        };
        let actions = NSArray::from_retained_slice(&[
            action(KEEP, t("Keep it"), UNNotificationActionOptions::empty()),
            action(
                DELETE,
                t("Delete now"),
                UNNotificationActionOptions::empty(),
            ),
            action(
                SECRET,
                t("Save to Secrets…"),
                UNNotificationActionOptions::Foreground,
            ),
        ]);
        let category =
            UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                &NSString::from_str(CATEGORY),
                &actions,
                &NSArray::new(),
                UNNotificationCategoryOptions::empty(),
            );
        c.setNotificationCategories(&objc2_foundation::NSSet::from_retained_slice(&[category]));
    }

    pub fn notify(title: &str, body: &str, item: u64, buttons: bool) -> bool {
        let Some(c) = center() else { return false };
        if DENIED.load(Ordering::Relaxed) {
            return false;
        }
        categories(&c);
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        // No buttons for a burst: they would act on the newest item only.
        if buttons {
            content.setCategoryIdentifier(&NSString::from_str(CATEGORY));
        }
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&notice_id(run_nonce(), item)),
            &content,
            None,
        );
        LIVE.lock_or_recover()
            .get_or_insert_with(HashSet::new)
            .insert(item);
        // Asking is a no-op once the person has answered; the first time it shows the system's
        // question, and the notice goes out when it is granted, if the item is still there.
        let block = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            DENIED.store(!granted.as_bool(), Ordering::Relaxed);
            if granted.as_bool() && live(item) {
                let added = RcBlock::new(move |error: *mut NSError| {
                    if !error.is_null() {
                        post(Action::NotShown, item);
                    }
                });
                UNUserNotificationCenter::currentNotificationCenter()
                    .addNotificationRequest_withCompletionHandler(&request, Some(&*added));
            } else if !granted.as_bool() && live(item) {
                // The person said no to the system's question: the first notice would be lost.
                post(Action::NotShown, item);
            }
        });
        c.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &block);
        true
    }

    pub fn withdraw(item: u64) {
        if let Some(l) = LIVE.lock_or_recover().as_mut() {
            l.remove(&item);
        }
        let Some(c) = center() else { return };
        let ids =
            NSArray::from_retained_slice(&[NSString::from_str(&notice_id(run_nonce(), item))]);
        c.removePendingNotificationRequestsWithIdentifiers(&ids);
        c.removeDeliveredNotificationsWithIdentifiers(&ids);
    }
}

#[cfg(target_os = "linux")]
mod linux_notice {
    use super::NOTICE_APP_ID;
    use crate::i18n::t;
    use crate::sync::LockExt;
    use crate::temp_notice::{Action, post};
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use zbus::zvariant::Value;

    const DEST: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    /// Notifications whose buttons are being listened to; more than this are sent without.
    static LISTENING: AtomicUsize = AtomicUsize::new(0);
    const MAX_LISTENING: usize = 8;

    /// The service's id of each item's notification, so it can be taken back.
    static SHOWN: Mutex<Option<HashMap<u64, u32>>> = Mutex::new(None);

    /// Gives the listening slot back however the thread ends.
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            LISTENING.fetch_sub(1, Ordering::Relaxed);
        }
    }

    /// Send it from a thread of its own (the call goes over D-Bus): true when the thread could
    /// be started. A desktop with no notification service fails there quietly.
    pub fn notify(title: &str, body: &str, item: u64, left_secs: u64, buttons: bool) -> bool {
        let (title, body) = (title.to_string(), body.to_string());
        let (keep, delete, secret) = (
            t("Keep it").to_string(),
            t("Delete now").to_string(),
            t("Save to Secrets…").to_string(),
        );
        // The service closes it when the item goes (those that honour the time).
        let timeout = i32::try_from(left_secs.max(1).saturating_mul(1000)).unwrap_or(i32::MAX);
        std::thread::Builder::new()
            .name("notice".into())
            .spawn(move || {
                let mut shown = false;
                if let Err(e) = run(
                    &title,
                    &body,
                    item,
                    timeout,
                    [keep, delete, secret],
                    buttons,
                    &mut shown,
                ) {
                    eprintln!("notification not sent: {e}");
                    // No notification service (or it refused): the window says it (#368). Not
                    // when it was shown and only listening for its buttons failed later.
                    if !shown {
                        post(Action::NotShown, item);
                    }
                }
            })
            .is_ok()
    }

    /// Take back the notification of `item`, from a thread of its own; its listener ends with it.
    pub fn withdraw(item: u64) {
        let Some(id) = SHOWN
            .lock_or_recover()
            .as_mut()
            .and_then(|m| m.remove(&item))
        else {
            return;
        };
        let _ = std::thread::Builder::new()
            .name("notice-close".into())
            .spawn(move || {
                let close = || -> zbus::Result<()> {
                    let conn = zbus::blocking::Connection::session()?;
                    let proxy = zbus::blocking::Proxy::new(&conn, DEST, PATH, DEST)?;
                    proxy.call::<_, _, ()>("CloseNotification", &(id,))
                };
                if let Err(e) = close() {
                    eprintln!("notification not taken back: {e}");
                }
            });
    }

    fn run(
        title: &str,
        body: &str,
        item: u64,
        timeout: i32,
        labels: [String; 3],
        buttons: bool,
        shown: &mut bool,
    ) -> zbus::Result<()> {
        let conn = zbus::blocking::Connection::session()?;
        let proxy = zbus::blocking::Proxy::new(&conn, DEST, PATH, DEST)?;
        let slot = (LISTENING.fetch_add(1, Ordering::Relaxed) < MAX_LISTENING).then_some(Slot);
        if slot.is_none() {
            LISTENING.fetch_sub(1, Ordering::Relaxed);
        }
        // Listen before sending, so a quick click isn't missed.
        let signals = match slot {
            Some(_) => {
                let rule = zbus::MatchRule::builder()
                    .msg_type(zbus::message::Type::Signal)
                    .interface(DEST)?
                    .path(PATH)?
                    .build();
                Some(zbus::blocking::MessageIterator::for_match_rule(
                    rule, &conn, None,
                )?)
            }
            None => None,
        };
        let [keep, delete, secret] = &labels;
        let actions: Vec<&str> = if signals.is_some() && buttons {
            vec![
                "default", "", "keep", keep, "delete", delete, "secret", secret,
            ]
        } else if signals.is_some() {
            // A burst: a click opens ClipCraft, and there are no buttons to act on one item.
            vec!["default", ""]
        } else {
            Vec::new()
        };
        let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
        // Not kept in the notification history of the desktop: the item goes in a minute.
        hints.insert("transient", Value::from(true));
        hints.insert("category", Value::from("transfer"));
        let id: u32 = proxy.call(
            "Notify",
            &(
                "ClipCraft",
                0u32,
                NOTICE_APP_ID,
                title,
                body,
                actions,
                hints,
                timeout,
            ),
        )?;
        *shown = true;
        SHOWN
            .lock_or_recover()
            .get_or_insert_with(HashMap::new)
            .insert(item, id);
        let result = match signals {
            Some(signals) => wait_for_buttons(signals, id, item),
            None => Ok(()),
        };
        drop(slot);
        result
    }

    /// Pass on the button pressed on notification `id` until it is closed (by the person, the
    /// service's timeout, or `withdraw`).
    fn wait_for_buttons(
        signals: zbus::blocking::MessageIterator,
        id: u32,
        item: u64,
    ) -> zbus::Result<()> {
        for msg in signals {
            let msg = msg?;
            let header = msg.header();
            let Some(member) = header.member() else {
                continue;
            };
            match member.as_str() {
                "ActionInvoked" => {
                    let (nid, key): (u32, String) = msg.body().deserialize()?;
                    if nid == id {
                        match key.as_str() {
                            "default" => post(Action::Open, item),
                            "keep" => post(Action::Keep, item),
                            "delete" => post(Action::Delete, item),
                            "secret" => post(Action::SaveToSecrets, item),
                            _ => {}
                        }
                    }
                }
                "NotificationClosed" => {
                    let (nid, _reason): (u32, u32) = msg.body().deserialize()?;
                    if nid == id {
                        if let Some(m) = SHOWN.lock_or_recover().as_mut()
                            && m.get(&item) == Some(&id)
                        {
                            m.remove(&item);
                        }
                        break;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
#[allow(
    unsafe_code,
    reason = "one registry call (windows-sys) to give the toasts the app's name"
)]
mod win_notice {
    use super::{NOTICE_APP_ID, wide_nul};
    use crate::i18n::t;
    use crate::temp_notice::{Action, post};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{
        ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
    };
    use windows::core::{HSTRING, IInspectable, Interface};

    /// Toasts of apps that aren't installed with a shortcut need the app's name registered for
    /// the user: `HKCU\Software\Classes\AppUserModelId\<id>\DisplayName`. Done once.
    fn register_name() {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let (Some(key), Some(value), Some(name)) = (
                wide_nul(&format!(
                    "Software\\Classes\\AppUserModelId\\{NOTICE_APP_ID}"
                )),
                wide_nul("DisplayName"),
                wide_nul("ClipCraft"),
            ) else {
                return;
            };
            // SAFETY: the three buffers are NUL-terminated UTF-16 that outlive the call; the size
            // is that of `name` in bytes, NUL included, as REG_SZ wants.
            let _ = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    value.as_ptr(),
                    REG_SZ,
                    name.as_ptr().cast(),
                    (name.len() * 2) as u32,
                )
            };
        });
    }

    fn escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    /// The group of every toast ClipCraft sends, so one can be taken back by its tag.
    const GROUP: &str = "clipcraft.temp";

    pub fn notify(title: &str, body: &str, item: u64, left_secs: u64, buttons: bool) -> bool {
        register_name();
        build(title, body, item, left_secs, buttons).is_ok()
    }

    /// The moment the item goes, as Windows counts time (100 ns since 1601), for the toast to
    /// leave the notification centre then by itself, also if ClipCraft has quit.
    fn expiry(left_secs: u64) -> Option<windows::Foundation::DateTime> {
        const FROM_1601: u64 = 11_644_473_600;
        let unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs();
        let secs = unix.checked_add(FROM_1601)?.checked_add(left_secs.max(1))?;
        let ticks = i64::try_from(secs.checked_mul(10_000_000)?).ok()?;
        Some(windows::Foundation::DateTime {
            universal_time: ticks,
        })
    }

    fn build(
        title: &str,
        body: &str,
        item: u64,
        left_secs: u64,
        buttons: bool,
    ) -> windows::core::Result<()> {
        // A burst has no buttons (they would act on one item only): a click opens ClipCraft.
        let actions = if buttons {
            format!(
                "<actions><action content=\"{}\" arguments=\"keep\" activationType=\"foreground\"/><action content=\"{}\" arguments=\"delete\" activationType=\"foreground\"/><action content=\"{}\" arguments=\"secret\" activationType=\"foreground\"/></actions>",
                escape(t("Keep it")),
                escape(t("Delete now")),
                escape(t("Save to Secrets…")),
            )
        } else {
            String::new()
        };
        let xml = format!(
            "<toast launch=\"open\" activationType=\"foreground\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual>{actions}</toast>",
            escape(title),
            escape(body),
        );
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(xml))?;
        let toast = ToastNotification::CreateToastNotification(&doc)?;
        toast.SetTag(&HSTRING::from(item.to_string()))?;
        toast.SetGroup(&HSTRING::from(GROUP))?;
        if let Some(at) = expiry(left_secs) {
            let at: windows::Foundation::IReference<windows::Foundation::DateTime> =
                windows::Foundation::PropertyValue::CreateDateTime(at)?.cast()?;
            toast.SetExpirationTime(&at)?;
        }
        toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_, args| {
                let arguments = args
                    .as_ref()
                    .and_then(|a| a.cast::<ToastActivatedEventArgs>().ok())
                    .and_then(|a| a.Arguments().ok())
                    .map(|a| a.display().to_string())
                    .unwrap_or_default();
                match arguments.as_str() {
                    "keep" => post(Action::Keep, item),
                    "delete" => post(Action::Delete, item),
                    "secret" => post(Action::SaveToSecrets, item),
                    _ => post(Action::Open, item),
                }
                Ok(())
            },
        ))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(NOTICE_APP_ID))?
            .Show(&toast)
    }

    pub fn withdraw(item: u64) {
        if let Ok(history) = ToastNotificationManager::History() {
            let _ = history.RemoveGroupedTagWithId(
                &HSTRING::from(item.to_string()),
                &HSTRING::from(GROUP),
                &HSTRING::from(NOTICE_APP_ID),
            );
        }
    }
}
