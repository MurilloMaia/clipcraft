//! Running an app's own add command (#370), after the person confirmed the exact program and
//! arguments. It is the real program started with an argument list: no shell, no script host
//! (AGENTS.md, "Starting other programs"), never elevated, with its input closed. It runs on a
//! thread of its own, so the page stays live; it has a time limit and can be stopped. What it
//! printed is cleaned of control characters and shown as it is, never logged or kept.

use std::ffi::OsString;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a program may run before it is ended.
pub(crate) const LIMIT: Duration = Duration::from_secs(20);

/// The most characters of its output that are shown.
pub(crate) const SHOWN_MAX: usize = 2000;

/// How much of its output is kept at all; the rest is read and dropped so it never blocks.
const KEPT_BYTES: usize = 64 * 1024;

/// What to start.
pub(crate) struct Spec {
    /// The full path that was found, never a bare name.
    pub program: PathBuf,
    /// One argument each, exactly as shown in the confirmation.
    pub args: Vec<String>,
    /// The `PATH` the program gets (a program installed with npm needs to find `node`).
    pub path: Option<OsString>,
    /// The working folder: the home folder, so no project folder is touched by chance.
    pub home: Option<PathBuf>,
    pub limit: Duration,
}

/// How it ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum End {
    /// Exit code 0: the only success.
    Ok,
    /// Any other exit (`None`: ended by a signal).
    Code(Option<i32>),
    /// It could not be started: the system's message.
    NotStarted(String),
    /// It did not finish in this many seconds and was ended.
    Timeout(u64),
    /// The person stopped it.
    Stopped,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Finished {
    pub end: End,
    /// Its output (standard output, then standard error), cleaned, at most [`SHOWN_MAX`] long.
    pub said: String,
    /// Some of it was left out.
    pub cut: bool,
}

/// A program that is running.
pub(crate) struct Running {
    result: Arc<Mutex<Option<Finished>>>,
    stop: Arc<AtomicBool>,
}

impl Running {
    /// Start it on its own thread. `wake` is called when it ends (a repaint).
    pub(crate) fn start(spec: Spec, wake: impl Fn() + Send + 'static) -> Running {
        let result = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (r, s) = (Arc::clone(&result), Arc::clone(&stop));
        std::thread::spawn(move || {
            let done = run(&spec, &s);
            if let Ok(mut slot) = r.lock() {
                *slot = Some(done);
            }
            wake();
        });
        Running { result, stop }
    }

    /// End it now.
    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// How it ended, once it has.
    pub(crate) fn poll(&self) -> Option<Finished> {
        self.result.lock().ok().and_then(|r| r.clone())
    }
}

/// Spawn, retrying a few times when the system says the file is still being written ("text
/// file busy": a program made a moment ago, as a test does).
fn spawn(spec: &Spec) -> std::io::Result<std::process::Child> {
    // Windows starts a `.cmd` or `.bat` file through `cmd.exe`: never here, whatever the caller
    // found (the gallery already offers no button for one).
    if cfg!(windows) && is_windows_script(&spec.program) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "a .cmd or .bat file is not started",
        ));
    }
    let mut tries = 0;
    loop {
        let mut cmd = std::process::Command::new(&spec.program);
        cmd.args(&spec.args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        if let Some(path) = &spec.path {
            cmd.env("PATH", path);
        }
        if let Some(home) = spec.home.as_ref().filter(|h| h.is_dir()) {
            cmd.current_dir(home);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // CREATE_NO_WINDOW: no console window flashes for a console program.
            cmd.creation_flags(0x0800_0000);
        }
        match cmd.spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(30));
            }
            other => return other,
        }
    }
}

/// A Windows script file, which Windows would hand to `cmd.exe`.
fn is_windows_script(program: &std::path::Path) -> bool {
    program
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}

/// A pipe being read: what it has given so far, and the thread reading it.
type Reader = (Arc<Mutex<Vec<u8>>>, std::thread::JoinHandle<()>);

/// Read a pipe to its end, keeping the first [`KEPT_BYTES`].
fn drain(mut pipe: impl Read + Send + 'static) -> Reader {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let k = Arc::clone(&kept);
    let handle = std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            if let Ok(mut v) = k.lock() {
                let room = KEPT_BYTES.saturating_sub(v.len());
                v.extend_from_slice(&buf[..n.min(room)]);
            }
        }
    });
    (kept, handle)
}

fn run(spec: &Spec, stop: &AtomicBool) -> Finished {
    let mut child = match spawn(spec) {
        Ok(c) => c,
        Err(e) => {
            return Finished {
                end: End::NotStarted(e.to_string()),
                said: String::new(),
                cut: false,
            };
        }
    };
    let out = child.stdout.take().map(drain);
    let err = child.stderr.take().map(drain);
    let started = Instant::now();
    let end = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                break if status.success() {
                    End::Ok
                } else {
                    End::Code(status.code())
                };
            }
            Ok(None) => {}
            Err(e) => {
                // Its state could not be read: end it rather than leave it running unwatched.
                let _ = child.kill();
                let _ = child.wait();
                break End::NotStarted(e.to_string());
            }
        }
        if stop.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            break End::Stopped;
        }
        if started.elapsed() >= spec.limit {
            let _ = child.kill();
            let _ = child.wait();
            break End::Timeout(spec.limit.as_secs());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // The pipes close when the program ends. Something it started may hold one open, so give
    // the readers a moment and then take what they have.
    let grace = Instant::now();
    for (_, h) in out.iter().chain(err.iter()) {
        while !h.is_finished() && grace.elapsed() < Duration::from_millis(500) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let text = |p: &Option<Reader>| {
        p.as_ref()
            .and_then(|(k, _)| {
                k.lock()
                    .ok()
                    .map(|v| String::from_utf8_lossy(&v).into_owned())
            })
            .unwrap_or_default()
    };
    let (said, cut) = tidy(&[&text(&out), &text(&err)]);
    Finished { end, said, cut }
}

/// Is this a character that changes how text reads without being text: a control character
/// (other than a line break or a tab) or a bidirectional override?
fn is_hidden(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t')
        || ('\u{202A}'..='\u{202E}').contains(&c)
        || ('\u{2066}'..='\u{2069}').contains(&c)
        || ('\u{200B}'..='\u{200F}').contains(&c)
        || c == '\u{FEFF}'
}

/// `text` without terminal escape sequences (colours, cursor moves, window titles) and control
/// characters; a lone carriage return (a progress line redrawn) becomes a line break.
fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                // CSI: parameters, then one final byte 0x40..=0x7E.
                Some('[') => {
                    for n in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&n) {
                            break;
                        }
                    }
                }
                // OSC: up to BEL or ESC \.
                Some(']') => {
                    while let Some(n) = chars.next() {
                        if n == '\u{7}' {
                            break;
                        }
                        if n == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => {
                if chars.peek() != Some(&'\n') {
                    out.push('\n');
                }
            }
            c if is_hidden(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// The parts of a program's output, cleaned and joined, at most [`SHOWN_MAX`] characters;
/// whether something was left out.
pub(crate) fn tidy(parts: &[&str]) -> (String, bool) {
    let cleaned: Vec<String> = parts
        .iter()
        .map(|p| clean(p).trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    let all = cleaned.join("\n");
    if all.chars().count() <= SHOWN_MAX {
        return (all, false);
    }
    (all.chars().take(SHOWN_MAX).collect::<String>(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_cleaned_of_escapes_and_controls() {
        assert_eq!(clean("\u{1b}[32mok\u{1b}[0m done"), "ok done");
        assert_eq!(clean("a\u{1b}]0;title\u{7}b"), "ab");
        assert_eq!(clean("a\u{1b}]0;title\u{1b}\\b"), "ab");
        assert_eq!(clean("x\u{0}y\u{8}z\u{7f}"), "xyz");
        assert_eq!(
            clean("line one\r\nline two\n\tindented"),
            "line one\nline two\n\tindented"
        );
        assert_eq!(clean("10%\r50%\r100%"), "10%\n50%\n100%");
        // A bidirectional override cannot reorder what is read.
        assert_eq!(clean("a\u{202E}b\u{2066}c"), "abc");
        assert_eq!(clean("caf\u{e9} \u{1f600}"), "caf\u{e9} \u{1f600}");
        // A lone escape at the end is dropped, not a panic.
        assert_eq!(clean("end\u{1b}"), "end");
        assert_eq!(clean("end\u{1b}[31"), "end");
    }

    #[test]
    fn windows_script_files_are_recognised() {
        use std::path::Path;
        assert!(is_windows_script(Path::new("C:\\npm\\claude.cmd")));
        assert!(is_windows_script(Path::new("C:\\x\\CODE.BAT")));
        assert!(!is_windows_script(Path::new("C:\\x\\claude.exe")));
        assert!(!is_windows_script(Path::new("/usr/local/bin/claude")));
    }

    /// On Windows a script file is refused before anything is started.
    #[cfg(windows)]
    #[test]
    fn a_windows_script_is_never_started() {
        let spec = Spec {
            program: PathBuf::from("C:\\nowhere\\claude.cmd"),
            args: vec![],
            path: None,
            home: None,
            limit: Duration::from_secs(1),
        };
        assert!(matches!(
            run(&spec, &AtomicBool::new(false)).end,
            End::NotStarted(_)
        ));
    }

    #[test]
    fn output_is_cut_at_the_limit_and_empty_parts_vanish() {
        assert_eq!(tidy(&["", "  \n"]), (String::new(), false));
        assert_eq!(tidy(&["out", "", "err"]), ("out\nerr".to_string(), false));
        let long = "é".repeat(SHOWN_MAX + 10);
        let (text, cut) = tidy(&[&long]);
        assert!(cut);
        assert_eq!(text.chars().count(), SHOWN_MAX);
        let exact = "a".repeat(SHOWN_MAX);
        assert_eq!(tidy(&[&exact]), (exact, false));
    }

    #[cfg(unix)]
    mod fake {
        use super::*;
        use std::os::unix::fs::PermissionsExt;
        use std::sync::atomic::AtomicUsize;

        pub(super) fn dir(tag: &str) -> PathBuf {
            static N: AtomicUsize = AtomicUsize::new(0);
            let d = std::env::temp_dir().join(format!(
                "clipcraft-ai-run-{}-{tag}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        /// A fake program: a script in a temporary folder. Never a real CLI.
        pub(super) fn program(dir: &std::path::Path, name: &str, body: &str) -> PathBuf {
            let p = dir.join(name);
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        }

        pub(super) fn spec(program: PathBuf, args: &[&str]) -> Spec {
            Spec {
                program,
                args: args.iter().map(|a| (*a).to_string()).collect(),
                path: None,
                home: None,
                limit: Duration::from_secs(10),
            }
        }

        pub(super) fn wait(r: &Running) -> Finished {
            let t = Instant::now();
            loop {
                if let Some(f) = r.poll() {
                    return f;
                }
                assert!(t.elapsed() < Duration::from_secs(20), "never finished");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    /// The program gets exactly the arguments it was shown with, one string each: a space or a
    /// quote in one does not split or join anything, and nothing is read by a shell.
    #[cfg(unix)]
    #[test]
    fn the_program_gets_the_exact_arguments() {
        let d = fake::dir("args");
        let prog = fake::program(&d, "claude", "for a in \"$@\"; do echo \"[$a]\"; done");
        let args = [
            "mcp",
            "add",
            "--",
            "/Users/a b/it's/$HOME/`x`/clipcraft-cli",
            "",
            "mcp",
        ];
        let r = Running::start(fake::spec(prog, &args), || {});
        let done = fake::wait(&r);
        assert_eq!(done.end, End::Ok);
        let expected: Vec<String> = args.iter().map(|a| format!("[{a}]")).collect();
        assert_eq!(done.said.lines().collect::<Vec<_>>(), expected);
        assert!(!done.cut);
        let _ = std::fs::remove_dir_all(d);
    }

    /// A non-zero exit is an error that shows the program's own message; its input is closed
    /// (a program that reads it does not wait), and what it wrote to both streams is kept.
    #[cfg(unix)]
    #[test]
    fn an_error_shows_the_programs_own_words() {
        let d = fake::dir("err");
        let prog = fake::program(
            &d,
            "claude",
            "cat; echo 'before'; echo 'MCP server clipcraft already exists' >&2; exit 3",
        );
        let r = Running::start(fake::spec(prog, &[]), || {});
        let done = fake::wait(&r);
        assert_eq!(done.end, End::Code(Some(3)));
        assert_eq!(done.said, "before\nMCP server clipcraft already exists");
        let _ = std::fs::remove_dir_all(d);
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_program_says_why_and_a_signal_has_no_code() {
        let d = fake::dir("missing");
        let r = Running::start(fake::spec(d.join("nope"), &[]), || {});
        assert!(matches!(fake::wait(&r).end, End::NotStarted(m) if !m.is_empty()));
        let prog = fake::program(&d, "dies", "kill -9 $$");
        let r = Running::start(fake::spec(prog, &[]), || {});
        assert_eq!(fake::wait(&r).end, End::Code(None));
        let _ = std::fs::remove_dir_all(d);
    }

    /// The `PATH` and the working folder are the ones given.
    #[cfg(unix)]
    #[test]
    fn the_path_and_the_folder_are_the_ones_given() {
        let d = fake::dir("env");
        let home = fake::dir("env-home");
        let prog = fake::program(&d, "show", "echo \"$PATH\"; pwd -P");
        let mut spec = fake::spec(prog, &[]);
        spec.path = Some(OsString::from("/clipcraft-test/one:/clipcraft-test/two"));
        spec.home = Some(home.clone());
        let done = fake::wait(&Running::start(spec, || {}));
        let lines: Vec<_> = done.said.lines().collect();
        assert_eq!(lines[0], "/clipcraft-test/one:/clipcraft-test/two");
        assert_eq!(
            std::fs::canonicalize(lines[1]).unwrap(),
            std::fs::canonicalize(&home).unwrap()
        );
        let _ = std::fs::remove_dir_all(d);
        let _ = std::fs::remove_dir_all(home);
    }

    /// A program that does not finish is ended at the limit, and the person can end it sooner.
    #[cfg(unix)]
    #[test]
    fn a_slow_program_is_ended_at_the_limit_or_when_stopped() {
        let d = fake::dir("slow");
        let prog = fake::program(&d, "slow", "echo started; exec sleep 30");
        let mut spec = fake::spec(prog.clone(), &[]);
        spec.limit = Duration::from_millis(300);
        let t = Instant::now();
        let done = fake::wait(&Running::start(spec, || {}));
        assert_eq!(done.end, End::Timeout(0));
        assert!(t.elapsed() < Duration::from_secs(10));
        assert_eq!(done.said, "started");

        let r = Running::start(fake::spec(prog, &[]), || {});
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(r.poll(), None);
        r.stop();
        assert_eq!(fake::wait(&r).end, End::Stopped);
        let _ = std::fs::remove_dir_all(d);
    }

    /// The page is woken when the program ends.
    #[cfg(unix)]
    #[test]
    fn the_page_is_woken_when_it_ends() {
        let d = fake::dir("wake");
        let prog = fake::program(&d, "quick", "true");
        let woke = Arc::new(AtomicBool::new(false));
        let w = Arc::clone(&woke);
        let r = Running::start(fake::spec(prog, &[]), move || {
            w.store(true, Ordering::SeqCst);
        });
        fake::wait(&r);
        let t = Instant::now();
        while !woke.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(woke.load(Ordering::SeqCst));
        let _ = std::fs::remove_dir_all(d);
    }
}
