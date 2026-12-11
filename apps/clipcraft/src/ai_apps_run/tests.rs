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
