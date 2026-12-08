//! Two real processes (#233, docs/dev/mcp.md decision 11): `clipcraft --headless` on a throw-away
//! data folder, driven through the real `clipcraft-cli` binary, one command after the other.
//! Everything else is tested in one process, next to the code; this one proves the pieces meet:
//! the socket (or pipe), the exit statuses, the guard and what the commands say.
//!
//! Safe by construction: the app runs with `CLIPCRAFT_DATA_DIR`, `HOME`, `APPDATA`,
//! `LOCALAPPDATA` and the `XDG_*` folders in a fresh temporary folder, never touches the system
//! clipboard (a headless run has none) or the keychain (it has an in-memory vault), and is ended
//! by the test whatever happens.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "an integration test reports what went wrong by panicking; clippy.toml's allowance covers only the test functions themselves, not these helpers"
)]

use clipcraft_bridge::client::call;
use clipcraft_bridge::protocol::{Command, Reply, Request};
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, Output, Stdio};
use std::sync::Once;
use std::time::{Duration, Instant};

const CLI: &str = env!("CARGO_BIN_EXE_clipcraft-cli");

/// `<target>/<profile>/clipcraft[.exe]`, next to the CLI. Cargo builds the CLI for this test but
/// not the app, so the app is built here, once, into the same target folder and profile (a
/// no-op when it is up to date), so a test never drives an old build.
fn app_binary() -> PathBuf {
    let cli = Path::new(CLI);
    let dir = cli.parent().expect("the CLI is in a folder");
    let app = dir.join(format!("clipcraft{}", std::env::consts::EXE_SUFFIX));
    static BUILD: Once = Once::new();
    BUILD.call_once(|| {
        let profile = dir.file_name().and_then(|n| n.to_str()).unwrap_or("debug");
        // A custom profile has no flag to repeat here: use whatever app is there.
        if !matches!(profile, "debug" | "release") {
            return;
        }
        let target = dir.parent().expect("the profile is in the target folder");
        let mut cargo = Process::new(env!("CARGO"));
        cargo
            .args(["build", "--locked", "-p", "clipcraft", "--target-dir"])
            .arg(target);
        if profile == "release" {
            cargo.arg("--release");
        }
        assert!(
            cargo.status().expect("run cargo").success(),
            "could not build the app"
        );
    });
    assert!(app.exists(), "the app is not at {}", app.display());
    app
}

/// A scratch folder, short enough for a socket path, with the folders an app might read or write
/// under, all inside it.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("cc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in [
            "data", "home", "appdata", "local", "cfg", "share", "cache", "state",
        ] {
            std::fs::create_dir_all(root.join(sub)).expect("make the sandbox");
        }
        Self { root }
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn envs(&self, process: &mut Process) {
        process
            .env("CLIPCRAFT_DATA_DIR", self.data())
            .env("HOME", self.root.join("home"))
            .env("USERPROFILE", self.root.join("home"))
            .env("APPDATA", self.root.join("appdata"))
            .env("LOCALAPPDATA", self.root.join("local"))
            .env("XDG_CONFIG_HOME", self.root.join("cfg"))
            .env("XDG_DATA_HOME", self.root.join("share"))
            .env("XDG_CACHE_HOME", self.root.join("cache"))
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env_remove("CLIPCRAFT_ALLOW_REAL_DATA");
    }

    fn cli(&self, args: &[&str], stdin: Option<&str>) -> Output {
        let mut p = Process::new(CLI);
        self.envs(&mut p);
        p.args(args)
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = p.spawn().expect("start clipcraft-cli");
        if let Some(text) = stdin {
            use std::io::Write;
            let mut pipe = child.stdin.take().expect("a stdin pipe");
            pipe.write_all(text.as_bytes()).expect("write stdin");
        }
        child.wait_with_output().expect("wait for clipcraft-cli")
    }

    fn start_app(&self) -> App {
        let mut p = Process::new(app_binary());
        self.envs(&mut p);
        p.args(["--headless", "--headless-timeout", "120"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        App(Some(p.spawn().expect("start the app")))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The app this test started, ended when the test is over, whatever happens to it. (Only the
/// child this test made: nothing is looked up by name.)
struct App(Option<Child>);

impl App {
    /// Wait for the app to end by itself, up to `secs`; its exit status.
    fn wait(&mut self, secs: u64) -> Option<i32> {
        let child = self.0.as_mut()?;
        let until = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < until {
            if let Ok(Some(status)) = child.try_wait() {
                return status.code();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

fn code(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

#[test]
fn every_command_works_against_a_headless_app() {
    let sandbox = Sandbox::new("e2e");

    // Nothing runs yet: exit 2 and a clear message, and `copy` does not wait for its input.
    let out = sandbox.cli(&["status"], None);
    assert_eq!(code(&out), 2, "{}", text(&out.stderr));
    assert!(
        text(&out.stderr).contains("ClipCraft is not running"),
        "{}",
        text(&out.stderr)
    );
    let out = sandbox.cli(&["copy", "--temporary"], Some("never read\n"));
    assert_eq!(code(&out), 2);

    let mut app = sandbox.start_app();
    // Debug builds start slowly; wait for the channel rather than for a fixed time.
    let until = Instant::now() + Duration::from_secs(60);
    let status = loop {
        let out = sandbox.cli(&["status"], None);
        if code(&out) == 0 {
            break out;
        }
        assert!(
            Instant::now() < until,
            "the app never answered: {}",
            text(&out.stderr)
        );
        assert_eq!(code(&out), 2, "{}", text(&out.stderr));
        std::thread::sleep(Duration::from_millis(100));
    };
    let status = text(&status.stdout);
    assert!(
        status.contains("saving: on") && status.contains("items: 0"),
        "{status}"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).expect("exists").permissions().mode() & 0o777;
        assert_eq!(mode(&sandbox.data()), 0o700, "the folder is the owner's");
        assert_eq!(
            mode(&sandbox.data().join("control.sock")),
            0o600,
            "so is the socket"
        );
    }

    // pause / resume / skip-next change what `status` says.
    let out = sandbox.cli(&["pause"], None);
    assert_eq!(
        (code(&out), text(&out.stdout)),
        (0, "Saving is paused.".to_string())
    );
    assert!(text(&sandbox.cli(&["status"], None).stdout).contains("saving: paused"));
    let out = sandbox.cli(&["resume"], None);
    assert_eq!(
        (code(&out), text(&out.stdout)),
        (0, "Saving is on.".to_string())
    );
    let out = sandbox.cli(&["skip-next"], None);
    assert_eq!(code(&out), 0, "{}", text(&out.stderr));
    let json = sandbox.cli(&["status", "--json"], None);
    let json = text(&json.stdout);
    assert!(
        json.contains(r#""saving":true"#) && json.contains(r#""skip_next":true"#),
        "{json}"
    );

    // copy --temporary: kept as a temporary item, never printed, and not even counted.
    let secret = "correct-horse-battery-staple";
    let out = sandbox.cli(&["copy", "--temporary"], Some(&format!("{secret}\n")));
    assert_eq!(code(&out), 0, "{}", text(&out.stderr));
    assert!(!text(&out.stdout).contains(secret) && !text(&out.stderr).contains(secret));
    assert!(text(&sandbox.cli(&["status"], None).stdout).contains("items: 0"));

    // show only has to be accepted here (a headless app has no window).
    let out = sandbox.cli(&["show"], None);
    assert_eq!(
        (code(&out), text(&out.stdout)),
        (0, "Opened ClipCraft.".to_string())
    );

    // clear --keep-pinned removes the temporary item; `clear` alone is a usage error.
    let out = sandbox.cli(&["clear", "--keep-pinned"], None);
    assert_eq!(code(&out), 0, "{}", text(&out.stderr));
    assert!(
        text(&out.stdout).contains("Cleared 1 item(s)"),
        "{}",
        text(&out.stdout)
    );
    assert_eq!(code(&sandbox.cli(&["clear"], None)), 64);
    assert_eq!(code(&sandbox.cli(&["history"], None)), 64);

    // Debug builds of the CLI refuse to reach a real app: no folder, no connection.
    if cfg!(debug_assertions) {
        let mut p = Process::new(CLI);
        sandbox.envs(&mut p);
        let out = p
            .env_remove("CLIPCRAFT_DATA_DIR")
            .arg("status")
            .output()
            .expect("run the CLI");
        assert_eq!(code(&out), 1);
        assert!(
            text(&out.stderr).contains("CLIPCRAFT_DATA_DIR"),
            "{}",
            text(&out.stderr)
        );
    }

    // The app is ended only by a `shutdown`, which the CLI does not offer: send it as a program
    // would. Another request that is not a shutdown must never end it (the app refuses
    // `shutdown` outside a headless run: covered where the authorizer is).
    let stream = clipcraft_cli::connect::connect(&sandbox.data()).expect("connect");
    let bye = call(
        stream,
        &Request {
            id: 9,
            client: clipcraft_cli::run::client(),
            command: Command::Shutdown,
        },
    )
    .expect("an answer");
    assert_eq!(bye.outcome, Ok(Reply::Bye));
    assert_eq!(app.wait(30), Some(0), "the app ends when told to");

    // Gone: exit 2 again, and the channel's file went with it.
    let out = sandbox.cli(&["status"], None);
    assert_eq!(code(&out), 2, "{}", text(&out.stderr));
    #[cfg(unix)]
    assert!(!sandbox.data().join("control.sock").exists());
}

#[test]
fn a_headless_app_needs_its_own_folder_and_ends_on_its_timeout() {
    let sandbox = Sandbox::new("guard");
    // Without CLIPCRAFT_DATA_DIR it refuses, in every build.
    let mut p = Process::new(app_binary());
    sandbox.envs(&mut p);
    let out = p
        .env_remove("CLIPCRAFT_DATA_DIR")
        .arg("--headless")
        .output()
        .expect("run the app");
    assert_eq!(code(&out), 2);
    assert!(
        text(&out.stderr).contains("CLIPCRAFT_DATA_DIR"),
        "{}",
        text(&out.stderr)
    );
    // With one, and nobody to end it, it ends by itself (status 3).
    let mut p = Process::new(app_binary());
    sandbox.envs(&mut p);
    p.args(["--headless", "--headless-timeout", "1"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut app = App(Some(p.spawn().expect("start the app")));
    assert_eq!(app.wait(60), Some(3));
}
