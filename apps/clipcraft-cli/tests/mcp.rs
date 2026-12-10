//! Two real processes for MCP (#315, docs/dev/mcp.md decisions 10 and 11): `clipcraft --headless`
//! on a throw-away data folder, and the real `clipcraft-cli mcp` on standard input and output,
//! driven with raw JSON-RPC lines the way an AI tool does. Most of this is tested in one process
//! next to the code; this proves the pieces meet: the pairing handshake through the socket, the
//! token file, the grants, the activity log, and that standard output holds nothing but the
//! protocol.
//!
//! Safe by construction, like `headless.rs`: a fresh folder for the data, `HOME`, `APPDATA` and the
//! `XDG_*` folders; no system clipboard (a headless run has none), no keychain.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "an integration test reports what went wrong by panicking; clippy.toml's allowance covers only the test functions themselves, not these helpers"
)]

use clipcraft_bridge::client::call;
use clipcraft_bridge::protocol::{ClientInfo, Command, Reply, Request, Scope};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command as Process, Output, Stdio};
use std::sync::Once;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const CLI: &str = env!("CARGO_BIN_EXE_clipcraft-cli");

/// The app next to the CLI, built here once (see `headless.rs`).
fn app_binary() -> PathBuf {
    let cli = Path::new(CLI);
    let dir = cli.parent().expect("the CLI is in a folder");
    let app = dir.join(format!("clipcraft{}", std::env::consts::EXE_SUFFIX));
    static BUILD: Once = Once::new();
    BUILD.call_once(|| {
        let profile = dir.file_name().and_then(|n| n.to_str()).unwrap_or("debug");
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

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("cc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in [
            "data",
            "home",
            "appdata",
            "local",
            "cfg",
            "share",
            "cache",
            "state",
            "roots/read",
            "roots/write",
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

    /// AI tools on, and one folder with two snippets, written before the app starts (a
    /// headless run reads its data folder and never saves it).
    fn seed(&self) {
        std::fs::write(
            self.data().join("settings.json"),
            r#"{"ai_tools":{"enabled":true}}"#,
        )
        .expect("write settings");
        std::fs::create_dir_all(self.data().join("snippets")).expect("snippets folder");
        let folder = json!({
            "id": 1, "name": "Support", "enabled": true, "position": 0,
            "snippets": [
                {"id": 10, "title": "Refund approved",
                 "content": "Hi {ask:Name}, order {ask:Order} is refunded.{cursor} Clip: {clipboard}",
                 "description": "Tell the customer"},
                {"id": 11, "title": "Thanks", "content": "Thank you!"}
            ]
        });
        std::fs::write(
            self.data().join("snippets").join("Support.json"),
            folder.to_string(),
        )
        .expect("write snippets");
    }

    /// What the history holds, for the history tests: written as the `history.json` an older
    /// ClipCraft left (the app takes it into its database when it starts), so the test needs no
    /// database of its own. Ids 1 and 2 may be shared; every other id is something that must
    /// never reach an AI tool, each in its own way (see the test).
    fn seed_history(&self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("the clock")
            .as_secs();
        let text = |id: u64, text: &str| {
            json!({"id": id, "data": {"Text": text}, "hash": id, "created": now - id,
                   "first_copied": now - id, "copies": 1})
        };
        let mut hidden = text(3, "needle hidden at copy time: hunter2");
        hidden["sensitive"] = json!("Password");
        let mut temporary = text(4, "needle temporary");
        temporary["sensitive"] = json!("Manual");
        temporary["expires_at"] = json!(now + 86_400);
        let mut excluded = text(7, "needle from the bank app");
        excluded["source"] = json!({"name": "Bank App", "id": "com.bank.app"});
        let mut picture = json!({"id": 8, "data": {"Image": {"width": 10, "height": 10}},
            "hash": 8, "created": now - 8, "first_copied": now - 8, "copies": 1});
        picture["ocr_text"] = json!("needle read from a screenshot");
        let mut first = text(1, "needle: kubectl rollout restart deploy/api");
        first["source"] = json!({"name": "Terminal", "id": "com.apple.Terminal"});
        first["pinned"] = json!(true);
        first["name"] = json!("Restart the API");
        let clips = json!([
            first,
            text(2, "needle: meeting notes for Monday"),
            hidden,
            temporary,
            // Kept although a detector knows them (detection was off, or "Keep it").
            text(5, "4111 1111 1111 1111"),
            text(6, "ghp_abcdefghijklmnop1234"),
            excluded,
            picture,
        ]);
        std::fs::write(
            self.data().join("history.json"),
            json!({"next_id": 100, "clips": clips, "hash_scheme": 0}).to_string(),
        )
        .expect("write the history");
        std::fs::write(
            self.data().join("settings.json"),
            json!({"ai_tools": {"enabled": true},
                   "excluded_apps": [{"name": "Bank App", "id": "com.bank.app"}]})
            .to_string(),
        )
        .expect("write settings");
    }

    fn mcp_args<'a>(&'a self, read: &'a str, write: &'a str) -> Vec<String> {
        vec![
            "mcp".into(),
            "--automation-read-root".into(),
            self.root.join(read).display().to_string(),
            "--automation-write-root".into(),
            self.root.join(write).display().to_string(),
        ]
    }

    fn cli(&self, args: &[&str]) -> Output {
        let mut p = Process::new(CLI);
        self.envs(&mut p);
        p.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        p.spawn().expect("start").wait_with_output().expect("wait")
    }

    fn start_app(&self) -> App {
        let mut p = Process::new(app_binary());
        self.envs(&mut p);
        p.args(["--headless", "--headless-timeout", "180"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let app = App(Some(p.spawn().expect("start the app")));
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if self.cli(&["status"]).status.code() == Some(0) {
                return app;
            }
            assert!(Instant::now() < until, "the app never answered");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn start_mcp(&self) -> Mcp {
        self.start_mcp_with(self.mcp_args("roots/read", "roots/write"))
    }

    /// `clipcraft-cli mcp` with these arguments (none: #358).
    fn start_mcp_with(&self, args: Vec<String>) -> Mcp {
        let mut p = Process::new(CLI);
        self.envs(&mut p);
        p.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = p.spawn().expect("start clipcraft-cli mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Mcp {
            child,
            stdin: Some(stdin),
            lines: rx,
            next: 1,
            seen: Vec::new(),
        }
    }

    /// A request on the control socket, as the test (the person at the keyboard, in effect).
    fn bridge(&self, command: Command) -> Reply {
        let stream = clipcraft_cli::connect::connect(&self.data()).expect("connect");
        call(
            stream,
            &Request::new(1, ClientInfo::new("the test", None), command),
        )
        .expect("an answer")
        .outcome
        .expect("not refused")
    }

    /// Approve every pairing request that shows up, for `secs`, as the person would in
    /// Settings → AI tools. How many were approved.
    fn approve_when_asked(&self, scopes: &[Scope]) -> u64 {
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            let Reply::Approved { count } = self.bridge(Command::TestApprove {
                scopes: scopes.to_vec(),
            }) else {
                panic!("not an approval")
            };
            if count > 0 {
                return count;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        0
    }
}

impl Sandbox {
    /// Answer the question "may this tool change your snippet?" that shows up, for `secs`, as
    /// the person would in ClipCraft's window (a headless run has none; `test_confirm` stands in
    /// for it). How many questions were answered.
    fn answer_when_asked(&self, allow: bool) -> u64 {
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            let Reply::Approved { count } = self.bridge(Command::TestConfirm { allow }) else {
                panic!("not an answer")
            };
            if count > 0 {
                return count;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        0
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

struct App(Option<Child>);

impl Drop for App {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// `clipcraft-cli mcp` with JSON-RPC lines in and out.
struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    next: u64,
    /// Every line read from standard output: all of them must be JSON-RPC.
    seen: Vec<String>,
}

impl Mcp {
    fn send(&mut self, method: &str, params: Value, client: &str) -> u64 {
        let id = self.next;
        self.next += 1;
        let mut params = params;
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": client, "version": "1.0"},
            "io.modelcontextprotocol/clientCapabilities": {}
        });
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.write(&line.to_string());
        id
    }

    fn write(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("standard input is still open");
        writeln!(stdin, "{line}").expect("write to the MCP server");
    }

    fn read(&mut self, id: u64) -> Value {
        loop {
            let line = self
                .lines
                .recv_timeout(Duration::from_secs(60))
                .expect("an answer from the MCP server");
            self.seen.push(line.clone());
            let v: Value = serde_json::from_str(&line).unwrap_or_else(|_| {
                panic!("standard output holds a line that is not JSON: {line}")
            });
            assert_eq!(v["jsonrpc"], "2.0", "{line}");
            if v["id"] == json!(id) {
                return v;
            }
        }
    }

    /// The tool list of a tool that was approved just now. `id` is its first `tools/list`, sent
    /// before the person answered: it is answered with `status` alone while the pairing waits,
    /// and the server says when the whole list is there (`notifications/tools/list_changed`,
    /// #358). The list the client then asks for is returned. On a loaded machine the approval
    /// can land before that first answer is made; the first list is then already whole, and is
    /// returned as it is.
    fn full_list(&mut self, id: u64, name: &str) -> Value {
        let first = self.read(id);
        let count = first["result"]["tools"].as_array().map(Vec::len);
        assert!(count.is_some_and(|n| n >= 1), "{first}");
        if count != Some(1) {
            return first;
        }
        let told = |line: &str| line.contains("notifications/tools/list_changed");
        if !self.seen.iter().any(|l| told(l)) {
            loop {
                let line = self
                    .lines
                    .recv_timeout(Duration::from_secs(30))
                    .expect("a tools/list_changed notification");
                self.seen.push(line.clone());
                if told(&line) {
                    break;
                }
            }
        }
        let again = self.send("tools/list", json!({}), name);
        self.read(again)
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params, "Test Agent");
        self.read(id)
    }

    fn call_tool(&mut self, tool: &str, args: Value) -> Value {
        self.request("tools/call", json!({"name": tool, "arguments": args}))
    }

    /// The MCP client goes away: standard input is closed, and the server ends.
    fn finish(mut self) -> Output {
        drop(self.stdin.take());
        self.child.wait_with_output().expect("wait for the server")
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

const ASKED: [Scope; 2] = [Scope::Control, Scope::SnippetsRead];

#[test]
fn an_ai_tool_pairs_lists_reads_and_fills_snippets_through_a_real_app() {
    let sandbox = Sandbox::new("mcp");
    sandbox.seed();

    // No app yet: the server starts, discovers, and says what to do.
    let mut closed = sandbox.start_mcp();
    let r = closed.request("server/discover", json!({}));
    assert_eq!(
        r["result"]["supportedVersions"],
        json!(["2026-07-28"]),
        "{r}"
    );
    let r = closed.request("tools/list", json!({}));
    assert!(
        r["error"]["message"]
            .as_str()
            .unwrap_or("")
            .starts_with("Open ClipCraft"),
        "{r}"
    );
    let r = closed.call_tool("status", json!({}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("Open ClipCraft")
    );
    drop(closed.finish());

    let _app = sandbox.start_app();
    let mut mcp = sandbox.start_mcp();

    // The first request asks to pair; the person approves; the same request then goes through.
    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&ASKED), 1);
    let r = mcp.full_list(id, "Test Agent");
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "status",
            "snippets_list",
            "snippet_get",
            "snippet_render",
            "capture_control",
            "cleanup_plan"
        ]
    );

    // `status` tells the person's zone, for the UTC times that history results give.
    let r = mcp.call_tool("status", json!({}));
    assert!(
        r["result"]["structuredContent"]["time_zone"]
            .as_str()
            .is_some_and(|z| !z.is_empty()),
        "{r}"
    );

    // The token is in a file of the tool's own, in the data folder, for its owner only.
    let file = sandbox.data().join("mcp-clients.json");
    let stored: Value =
        serde_json::from_slice(&std::fs::read(&file).expect("the token file")).unwrap();
    assert_eq!(stored["clients"]["Test Agent"]["client_id"], "c1");
    assert_eq!(
        stored["clients"]["Test Agent"]["token"]
            .as_str()
            .unwrap()
            .len(),
        64
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    // Status, with what this tool may do.
    let r = mcp.call_tool("status", json!({}));
    let st = &r["result"]["structuredContent"];
    assert_eq!(
        st["granted_scopes"],
        json!(["control", "snippets:read"]),
        "{r}"
    );
    assert_eq!(st["snippets"], 2);
    assert_eq!(st["saving"], true);

    // List, read, fill in.
    let r = mcp.call_tool("snippets_list", json!({"query": "refund"}));
    let list = &r["result"]["structuredContent"];
    assert_eq!(list["total"], 1, "{r}");
    assert_eq!(list["snippets"][0]["id"], 10);
    assert_eq!(
        list["snippets"][0]["placeholders"],
        json!(["Name", "Order"])
    );
    assert_eq!(
        r["result"]["_meta"]["io.github.murillomaia.clipcraft/untrusted-content"],
        true
    );
    let r = mcp.call_tool("snippet_get", json!({"id": 10}));
    assert!(
        r["result"]["structuredContent"]["snippet"]["content"]
            .as_str()
            .unwrap()
            .contains("{clipboard}")
    );
    let r = mcp.call_tool(
        "snippet_render",
        json!({"id": 10, "answers": {"Name": "Ana", "Order": "4411"}}),
    );
    let out = &r["result"]["structuredContent"];
    assert_eq!(
        out["text"], "Hi Ana, order 4411 is refunded. Clip: {clipboard}",
        "{r}"
    );
    assert_eq!(out["unfilled"], json!(["clipboard"]), "{r}");
    let r = mcp.call_tool(
        "snippet_render",
        json!({"id": 10, "answers": {"Name": "Ana"}}),
    );
    assert_eq!(
        r["result"]["structuredContent"]["unfilled"],
        json!(["Order", "clipboard"])
    );
    let r = mcp.call_tool("snippet_get", json!({"id": 999}));
    assert_eq!(r["result"]["isError"], true);

    // Capture control reaches the app: its own CLI sees the change.
    let r = mcp.call_tool("capture_control", json!({"action": "pause"}));
    assert_eq!(r["result"]["structuredContent"]["saving"], false, "{r}");
    assert!(text(&sandbox.cli(&["status"]).stdout).contains("saving: paused"));
    mcp.call_tool("capture_control", json!({"action": "resume"}));
    assert!(text(&sandbox.cli(&["status"]).stdout).contains("saving: on"));

    // What the tool asked for is in the activity log, and what it got is not.
    let log = std::fs::read_to_string(sandbox.data().join("ai_activity.jsonl")).expect("the log");
    for tool in [
        "status",
        "snippets_list",
        "snippet_get",
        "snippet_render",
        "capture_control",
    ] {
        assert!(
            log.contains(&format!("\"tool\":\"{tool}\"")),
            "{tool} missing: {log}"
        );
    }
    assert!(log.contains("\"search\":\"refund\""));
    for content in [
        "Thank you",
        "is refunded",
        "Tell the customer",
        "Ana",
        "4411",
    ] {
        assert!(!log.contains(content), "{content} is in the log: {log}");
    }

    // A token ClipCraft does not know (the person removed the tool, say) is dropped, and the
    // tool pairs again.
    let mut stored = stored;
    stored["clients"]["Test Agent"]["token"] = json!("f".repeat(64));
    std::fs::write(&file, serde_json::to_vec(&stored).unwrap()).unwrap();
    let id = mcp.send(
        "tools/call",
        json!({"name": "status", "arguments": {}}),
        "Test Agent",
    );
    assert_eq!(sandbox.approve_when_asked(&ASKED), 1);
    let r = mcp.read(id);
    assert_eq!(r["result"]["isError"], false, "{r}");
    let renewed: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_ne!(
        renewed["clients"]["Test Agent"]["token"],
        json!("f".repeat(64))
    );

    // Standard output was the protocol and nothing else (every line parsed above), and a closed
    // input ends the server cleanly.
    assert!(!mcp.seen.is_empty());
    let out = mcp.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}

#[test]
fn a_tool_with_no_grant_for_a_scope_is_refused_and_logged_and_an_old_revision_is_turned_away() {
    let sandbox = Sandbox::new("mcp-grants");
    sandbox.seed();
    let _app = sandbox.start_app();
    let mut mcp = sandbox.start_mcp();
    // Approved for status and pause only.
    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&[Scope::Control]), 1);
    let names: Vec<String> = mcp.full_list(id, "Test Agent")["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["status", "capture_control"]);
    // The snippet tools are not listed, and calling one is refused with the reason.
    let r = mcp.call_tool("snippets_list", json!({}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    let message = r["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        message.contains("snippets:read") && message.contains("Settings → AI tools"),
        "{message}"
    );
    let log = std::fs::read_to_string(sandbox.data().join("ai_activity.jsonl")).expect("the log");
    assert!(
        log.contains("\"tool\":\"snippets_list\"") && log.contains("\"refused\":true"),
        "{log}"
    );
    drop(mcp.finish());

    // A client that opens with `initialize` (any revision before 2026-07-28) is told so and the
    // server ends.
    let mut old = sandbox.start_mcp();
    old.write(
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "old", "version": "1"}}})
        .to_string(),
    );
    let r = old.read(1);
    assert!(r["error"].is_object(), "{r}");
    let out = old.finish();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("2026-07-28"),
        "{}",
        text(&out.stderr)
    );
}

#[test]
fn the_flags_come_in_pairs_and_their_folders_must_stay_out_of_the_data_folder() {
    let sandbox = Sandbox::new("mcp-roots");
    let args = |extra: &[&str]| -> Output {
        let list: Vec<&str> = extra.to_vec();
        sandbox.cli(&list)
    };
    // One alone: a usage error, and nothing on standard output (with neither, #358, the server
    // starts: the client's roots or a file window are used).
    for one in [
        &["mcp", "--automation-read-root", "/x"][..],
        &["mcp", "--automation-write-root", "/x"],
    ] {
        let out = args(one);
        assert_eq!(out.status.code(), Some(64), "{}", text(&out.stderr));
        assert!(out.stdout.is_empty());
    }
    // A root that is the data folder, inside it, or holds it.
    std::fs::create_dir_all(sandbox.data().join("inside")).unwrap();
    let (data, inside, root) = (
        sandbox.data().display().to_string(),
        sandbox.data().join("inside").display().to_string(),
        sandbox.root.display().to_string(),
    );
    let ok = sandbox.root.join("roots/read").display().to_string();
    for bad in [&data, &inside, &root] {
        for (read, write) in [(bad, &ok), (&ok, bad)] {
            let out = args(&[
                "mcp",
                "--automation-read-root",
                read,
                "--automation-write-root",
                write,
            ]);
            assert_eq!(
                out.status.code(),
                Some(1),
                "{read} {write}: {}",
                text(&out.stderr)
            );
            assert!(
                text(&out.stderr).contains("overlaps ClipCraft's data folder"),
                "{}",
                text(&out.stderr)
            );
            assert!(
                out.stdout.is_empty(),
                "nothing but the protocol on standard output"
            );
        }
    }
}

const HISTORY_ASKED: [Scope; 3] = [Scope::Control, Scope::SnippetsRead, Scope::HistoryRead];

/// The ids of a search result, in order.
fn ids(result: &Value) -> Vec<u64> {
    result["result"]["structuredContent"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|i| i["id"].as_u64().expect("an id"))
        .collect()
}

#[test]
fn an_ai_tool_reads_the_history_only_with_the_grant_and_never_what_is_hidden() {
    let sandbox = Sandbox::new("mcp-history");
    sandbox.seed_history();
    let _app = sandbox.start_app();

    // One tool with the history grant, one without.
    let mut limited = sandbox.start_mcp();
    let id = limited.send("tools/list", json!({}), "Limited Agent");
    assert_eq!(sandbox.approve_when_asked(&[Scope::Control]), 1);
    let r = limited.full_list(id, "Limited Agent");
    assert!(
        !r["result"]["tools"].to_string().contains("history_"),
        "{r}"
    );
    let id = limited.send(
        "tools/call",
        json!({"name": "history_search", "arguments": {"query": "needle"}}),
        "Limited Agent",
    );
    let r = limited.read(id);
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("history:read"),
        "{r}"
    );
    let id = limited.send("resources/list", json!({}), "Limited Agent");
    let r = limited.read(id);
    assert_eq!(r["result"]["resources"], json!([]), "{r}");
    drop(limited.finish());

    let mut mcp = sandbox.start_mcp();
    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&HISTORY_ASKED), 1);
    let r = mcp.full_list(id, "Test Agent");
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "status",
            "snippets_list",
            "snippet_get",
            "snippet_render",
            "history_search",
            "history_get",
            "capture_control",
            "cleanup_plan"
        ]
    );

    // Saving paused: reads go on (decision 6).
    let r = mcp.call_tool("capture_control", json!({"action": "pause"}));
    assert_eq!(r["result"]["structuredContent"]["saving"], false, "{r}");

    // Of everything with the word, only the two items that may be shared; the count says two.
    let r = mcp.call_tool(
        "history_search",
        json!({"query": "needle", "mode": "exact"}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(ids(&r), [1, 2], "{r}");
    let out = &r["result"]["structuredContent"];
    assert_eq!(out["total"], 2);
    assert_eq!(out["incomplete"], false);
    assert!(out.get("next_cursor").is_none());
    assert_eq!(out["items"][0]["pin_title"], "Restart the API");
    assert_eq!(out["items"][0]["source_app"], "Terminal");
    // The zone is there once; the times stay UTC. An item with no app says why.
    assert!(
        out["time_zone"].as_str().is_some_and(|z| !z.is_empty()),
        "{out}"
    );
    assert!(
        out["items"][0]["copied_at"]
            .as_str()
            .unwrap()
            .ends_with('Z')
    );
    assert!(
        out["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| { i["source_app"].is_string() || i["source_app_reason"].is_string() })
    );
    assert_eq!(out["items"][0]["pinned"], true);
    assert_eq!(
        r["result"]["_meta"]["io.github.murillomaia.clipcraft/untrusted-content"],
        true
    );
    // Without a query: the same two, not ten with eight blanks.
    let r = mcp.call_tool("history_search", json!({}));
    assert_eq!(ids(&r), [1, 2], "{r}");
    assert_eq!(r["result"]["structuredContent"]["total"], 2);
    // Paging over them leaks nothing either.
    let r = mcp.call_tool("history_search", json!({"limit": 1}));
    assert_eq!(ids(&r), [1]);
    let next = r["result"]["structuredContent"]["next_cursor"].clone();
    assert!(next.is_string(), "{r}");
    let r = mcp.call_tool("history_search", json!({"limit": 1, "cursor": next}));
    assert_eq!(ids(&r), [2]);
    assert!(
        r["result"]["structuredContent"]
            .get("next_cursor")
            .is_none()
    );
    // What is hidden is not found by what it holds, in any mode.
    for (q, mode) in [
        ("hunter2", "exact"),
        ("temporary", "exact"),
        ("4111", "exact"),
        ("ghp_", "exact"),
        ("bank app", "exact"),
        ("screenshot", "exact"),
        ("n.*dle.*(hidden|temporary|bank|screenshot)", "pattern"),
        ("hnt", "fuzzy"),
    ] {
        let r = mcp.call_tool("history_search", json!({"query": q, "mode": mode}));
        assert_eq!(r["result"]["structuredContent"]["total"], 0, "{q}: {r}");
    }

    // By id: an item that may not be shared answers like one that is not there.
    let missing = mcp.call_tool("history_get", json!({"id": 999}));
    assert_eq!(missing["result"]["isError"], true);
    for hidden in 3..=8 {
        let r = mcp.call_tool("history_get", json!({"id": hidden}));
        assert_eq!(r["result"], missing["result"], "item {hidden}: {r}");
    }
    let r = mcp.call_tool("history_get", json!({"id": 1, "max_chars": 14}));
    let item = &r["result"]["structuredContent"]["item"];
    assert_eq!(item["text"], "needle: kubect", "{r}");
    assert_eq!(item["truncated"], true);
    assert_eq!(item["chars"], 42);

    // The recent items, as a resource.
    let r = mcp.request("resources/list", json!({}));
    assert_eq!(
        r["result"]["resources"][0]["uri"], "clipcraft://history/recent",
        "{r}"
    );
    let r = mcp.request(
        "resources/read",
        json!({"uri": "clipcraft://history/recent"}),
    );
    let body: Value =
        serde_json::from_str(r["result"]["contents"][0]["text"].as_str().expect("text")).unwrap();
    assert_eq!(body["total"], 2, "{r}");

    // The log has what was asked and the ids, and none of the text.
    let log = std::fs::read_to_string(sandbox.data().join("ai_activity.jsonl")).expect("the log");
    for tool in ["history_search", "history_get"] {
        assert!(
            log.contains(&format!("\"tool\":\"{tool}\"")),
            "{tool}: {log}"
        );
    }
    assert!(log.contains("\"search\":\"needle\""), "{log}");
    assert!(log.contains("\"refused\":true"), "the refused call: {log}");
    // (The words that were searched for are in it: that is the log's job, decision 9.)
    for content in [
        "kubectl",
        "meeting notes",
        "hidden at copy time",
        "4111 1111",
        "ghp_abcdefghijklmnop1234",
        "Restart the API",
        "Terminal",
    ] {
        assert!(!log.contains(content), "{content} is in the log: {log}");
    }
    let out = mcp.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}

const WRITING: [Scope; 4] = [
    Scope::Control,
    Scope::SnippetsRead,
    Scope::SnippetsWrite,
    Scope::HistoryRead,
];

#[test]
fn an_ai_tool_saves_and_changes_snippets_through_a_real_app_and_the_person_answers_for_the_rest() {
    let sandbox = Sandbox::new("mcp-writes");
    sandbox.seed();
    let _app = sandbox.start_app();
    let mut mcp = sandbox.start_mcp();

    // Paired with the write grants: the three write tools are listed.
    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&WRITING), 1);
    let r = mcp.full_list(id, "Test Agent");
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for tool in ["snippet_create", "snippet_update", "snippet_from_history"] {
        assert!(names.contains(&tool), "{tool} in {names:?}");
    }

    // A new snippet in a folder that is not there: no question, the folders are made.
    let r = mcp.call_tool(
        "snippet_create",
        json!({"title": "Rollout status", "content": "kubectl rollout status deploy/api",
               "folder": "DevOps/K8s", "lang": "sh", "description": "Check a rollout"}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let made = &r["result"]["structuredContent"];
    assert_eq!(made["created_folders"], 2, "{r}");
    // The path comes back in the form the tools take, so it can be passed back as it is.
    assert_eq!(made["folder_path"], "DevOps/K8s");
    assert_eq!(made["folder"], json!(["DevOps", "K8s"]));
    let new_id = made["id"].as_u64().expect("an id");
    // The answer holds ids and a path, not the text.
    assert!(!r.to_string().contains("kubectl"), "{r}");
    let r = mcp.call_tool("snippets_list", json!({"folder": "DevOps/K8s"}));
    let list = &r["result"]["structuredContent"];
    assert_eq!(list["total"], 1, "{r}");
    assert_eq!(list["snippets"][0]["id"], new_id);

    // Changing its own snippet needs no answer.
    let r = mcp.call_tool(
        "snippet_update",
        json!({"id": new_id, "content": "kubectl rollout status deploy/web"}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let r = mcp.call_tool("snippet_get", json!({"id": new_id}));
    assert_eq!(
        r["result"]["structuredContent"]["snippet"]["content"],
        "kubectl rollout status deploy/web"
    );

    // A snippet the person wrote waits for the person. They say no: nothing changes.
    let id = mcp.send(
        "tools/call",
        json!({"name": "snippet_update", "arguments": {"id": 11, "content": "Hijacked"}}),
        "Test Agent",
    );
    assert_eq!(sandbox.answer_when_asked(false), 1);
    let r = mcp.read(id);
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("said no"),
        "{r}"
    );
    let r = mcp.call_tool("snippet_get", json!({"id": 11}));
    assert_eq!(
        r["result"]["structuredContent"]["snippet"]["content"],
        "Thank you!"
    );
    // They say yes: it changes.
    let id = mcp.send(
        "tools/call",
        json!({"name": "snippet_update", "arguments": {"id": 11, "content": "Thanks a lot!"}}),
        "Test Agent",
    );
    assert_eq!(sandbox.answer_when_asked(true), 1);
    let r = mcp.read(id);
    assert_eq!(r["result"]["isError"], false, "{r}");
    let r = mcp.call_tool("snippet_get", json!({"id": 11}));
    assert_eq!(
        r["result"]["structuredContent"]["snippet"]["content"],
        "Thanks a lot!"
    );

    // From the history: nothing is there to share (and a missing item reads the same).
    let r = mcp.call_tool("snippet_from_history", json!({"clip_id": 424_242}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("no such history item"),
        "{r}"
    );
    // Hidden characters and wrong folders are refused with the reason.
    let r = mcp.call_tool(
        "snippet_create",
        json!({"title": "x", "content": "a\u{200b}b"}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");
    let r = mcp.call_tool(
        "snippet_create",
        json!({"title": "x", "content": "y", "folder": "A/B/C"}),
    );
    assert_eq!(r["result"]["isError"], true, "{r}");

    // The log has a row per call, with ids; the refused one says so; no text is in it.
    let log = std::fs::read_to_string(sandbox.data().join("ai_activity.jsonl")).expect("the log");
    for tool in ["snippet_create", "snippet_update", "snippet_from_history"] {
        assert!(
            log.contains(&format!("\"tool\":\"{tool}\"")),
            "{tool}: {log}"
        );
    }
    assert!(log.contains("\"refused\":true"), "{log}");
    for content in [
        "kubectl",
        "Rollout status",
        "Hijacked",
        "Thanks a lot",
        "DevOps",
    ] {
        assert!(!log.contains(content), "{content} is in the log: {log}");
    }

    // Nothing but the protocol was on standard output.
    assert!(!mcp.seen.is_empty());
    let out = mcp.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}

/// #380: `snippets_create` through the real processes. It is listed with the write grant; a batch
/// with a bad item saves nothing, asks no one and names the item; the person's no saves nothing;
/// their yes saves all of it in one call, in the order given, and the log has one row with no text.
#[test]
fn an_ai_tool_saves_a_batch_of_snippets_after_one_answer_and_a_bad_item_saves_none() {
    let sandbox = Sandbox::new("mcp-snippets-create");
    sandbox.seed();
    let _app = sandbox.start_app();
    let mut mcp = sandbox.start_mcp();

    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&WRITING), 1);
    let r = mcp.full_list(id, "Test Agent");
    let tools = r["result"]["tools"].as_array().expect("tools");
    let tool = tools
        .iter()
        .find(|t| t["name"] == "snippets_create")
        .expect("snippets_create is listed for a tool that may write snippets");
    assert_eq!(tool["inputSchema"]["additionalProperties"], json!(false));
    assert_eq!(tool["inputSchema"]["properties"]["items"]["maxItems"], 50);
    assert_eq!(tool["annotations"]["destructiveHint"], json!(false));
    // `snippet_create` is still there, unchanged.
    assert!(tools.iter().any(|t| t["name"] == "snippet_create"));

    let items = json!([
        {"title": "Review a pull request", "content": "Review this diff: {cursor}", "folder": "Prompts"},
        {"title": "Explain this error", "content": "Explain: {clipboard}", "folder": "Prompts/Errors", "lang": "md"},
        {"title": "Reply to a refund", "content": "Your refund is on its way.", "folder": "Support"},
    ]);

    // One bad item (a hidden character): nothing is saved, nobody is asked, the item is named.
    let mut bad = items.clone();
    bad[1]["content"] = json!("Explain:\u{200b} it");
    let r = mcp.call_tool("snippets_create", json!({"items": bad}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    let said = r["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        said.contains("items[1]") && said.contains("Nothing was saved"),
        "{r}"
    );
    let Reply::Approved { count } = sandbox.bridge(Command::TestConfirm { allow: true }) else {
        panic!("not an answer")
    };
    assert_eq!(count, 0, "a batch that is wrong asks no one");
    let r = mcp.call_tool("snippets_list", json!({"folder": "Prompts"}));
    assert_eq!(r["result"]["isError"], true, "the folder was not made: {r}");

    // A batch that does not fit is invalid parameters and never reaches the app.
    for args in [
        json!({}),
        json!({"items": []}),
        json!({"items": vec![json!({"title": "t", "content": "c"}); 51]}),
    ] {
        let r = mcp.call_tool("snippets_create", args.clone());
        assert_eq!(r["error"]["code"], -32602, "{args}: {r}");
    }

    // The person says no: nothing is saved.
    let id = mcp.send(
        "tools/call",
        json!({"name": "snippets_create", "arguments": {"items": items}}),
        "Test Agent",
    );
    assert_eq!(sandbox.answer_when_asked(false), 1);
    let r = mcp.read(id);
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("said no"),
        "{r}"
    );
    let r = mcp.call_tool("snippets_list", json!({"folder": "Prompts"}));
    assert_eq!(r["result"]["isError"], true, "the folder was not made: {r}");

    // They say yes, once for the three: all are saved, in the order given.
    let id = mcp.send(
        "tools/call",
        json!({"name": "snippets_create", "arguments": {"items": items}}),
        "Test Agent",
    );
    assert_eq!(sandbox.answer_when_asked(true), 1);
    let r = mcp.read(id);
    assert_eq!(r["result"]["isError"], false, "{r}");
    let out = &r["result"]["structuredContent"];
    let saved = out["items"].as_array().expect("one entry per item");
    assert_eq!(saved.len(), 3, "{r}");
    assert_eq!(out["created_folders"], 2, "Prompts and Prompts/Errors: {r}");
    let paths: Vec<&str> = saved
        .iter()
        .map(|i| i["folder_path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["Prompts", "Prompts/Errors", "Support"]);
    // The answer holds ids and paths, not the text.
    assert!(!r.to_string().contains("refund"), "{r}");
    let r = mcp.call_tool("snippets_list", json!({"folder": "Prompts"}));
    assert_eq!(r["result"]["structuredContent"]["total"], 2, "{r}");
    let r = mcp.call_tool("snippet_get", json!({"id": saved[2]["id"]}));
    assert_eq!(
        r["result"]["structuredContent"]["snippet"]["content"],
        "Your refund is on its way."
    );

    // One row for the saved call and no text in the log.
    let log = std::fs::read_to_string(sandbox.data().join("ai_activity.jsonl")).expect("the log");
    let rows: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("\"tool\":\"snippets_create\"") && l.contains("\"count\":3"))
        .collect();
    assert_eq!(rows.len(), 1, "{log}");
    assert!(rows[0].contains("\"count\":3"), "{log}");
    for never in ["Review a pull request", "refund", "Explain", "Prompts"] {
        assert!(!log.contains(never), "{never} is in the log: {log}");
    }
    let out = mcp.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}

const FILING: [Scope; 5] = [
    Scope::SnippetsRead,
    Scope::SnippetsWrite,
    Scope::Files,
    Scope::HistoryRead,
    Scope::HistoryWrite,
];

#[test]
fn an_ai_tool_exports_and_imports_snippets_only_inside_its_roots_through_a_real_app() {
    let sandbox = Sandbox::new("mcp-files");
    sandbox.seed();
    let _app = sandbox.start_app();
    let mut mcp = sandbox.start_mcp();
    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&FILING), 1);
    let r = mcp.full_list(id, "Test Agent");
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for tool in [
        "snippets_export",
        "snippets_import",
        "cleanup_plan",
        "history_delete",
    ] {
        assert!(names.contains(&tool), "{tool} in {names:?}");
    }

    // Export: a new file in the write root, ClipCraft's own format.
    let r = mcp.call_tool("snippets_export", json!({"path": "support.json"}));
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(r["result"]["structuredContent"]["snippets"], 2, "{r}");
    let exported = sandbox.root.join("roots/write/support.json");
    let text_of_file = std::fs::read_to_string(&exported).expect("the export");
    assert!(text_of_file.contains("Refund approved") && text_of_file.contains("Thanks"));
    // Never over a file; never outside; never in the data folder.
    let data_file = sandbox.data().join("x.json").display().to_string();
    let outside = sandbox.root.join("home/x.json").display().to_string();
    for path in [
        "support.json",
        "../x.json",
        data_file.as_str(),
        outside.as_str(),
    ] {
        let r = mcp.call_tool("snippets_export", json!({ "path": path }));
        assert_eq!(r["result"]["isError"], true, "{path}: {r}");
    }
    assert!(!sandbox.data().join("x.json").exists());
    assert!(!sandbox.root.join("home/x.json").exists());

    // Import: the file goes in the read root, with one snippet more. A plan first.
    let mut folders: Value = serde_json::from_str(&text_of_file).expect("json");
    folders[0]["snippets"]
        .as_array_mut()
        .expect("snippets")
        .push(
            json!({"id": 9_001, "title": "From a file", "content": "added from a file", "uses": 0}),
        );
    std::fs::write(
        sandbox.root.join("roots/read/more.json"),
        folders.to_string(),
    )
    .expect("write the file to import");
    let r = mcp.call_tool("snippets_import", json!({"path": "more.json"}));
    let plan = &r["result"]["structuredContent"];
    assert_eq!(
        (
            plan["applied"].clone(),
            plan["add"].clone(),
            plan["already_there"].clone()
        ),
        (json!(false), json!(1), json!(2)),
        "{r}"
    );
    let r = mcp.call_tool("snippets_list", json!({"query": "added from a file"}));
    assert_eq!(
        r["result"]["structuredContent"]["total"], 0,
        "a plan adds nothing"
    );
    // Adding asks the person: no first, then yes.
    let id = mcp.send(
        "tools/call",
        json!({"name": "snippets_import", "arguments": {"path": "more.json", "dry_run": false}}),
        "Test Agent",
    );
    assert_eq!(sandbox.answer_when_asked(false), 1);
    let r = mcp.read(id);
    assert_eq!(r["result"]["isError"], true, "{r}");
    let id = mcp.send(
        "tools/call",
        json!({"name": "snippets_import", "arguments": {"path": "more.json", "dry_run": false}}),
        "Test Agent",
    );
    assert_eq!(sandbox.answer_when_asked(true), 1);
    let r = mcp.read(id);
    assert_eq!(r["result"]["structuredContent"]["applied"], true, "{r}");
    let r = mcp.call_tool("snippets_list", json!({"query": "added from a file"}));
    assert_eq!(r["result"]["structuredContent"]["total"], 1);
    // The paths outside the read root, and the data folder, are refused.
    let settings = sandbox.data().join("settings.json").display().to_string();
    let write_file = exported.display().to_string();
    for path in [
        "../write/support.json",
        settings.as_str(),
        write_file.as_str(),
    ] {
        let r = mcp.call_tool("snippets_import", json!({ "path": path }));
        assert_eq!(r["result"]["isError"], true, "{path}: {r}");
    }

    // A deletion needs the window's Undo, which a headless run has not: nothing is deleted.
    let r = mcp.call_tool("history_delete", json!({"ids": [1]}));
    assert_eq!(r["result"]["isError"], true, "{r}");

    // The log: counts, no path, no text.
    let log = std::fs::read_to_string(sandbox.data().join("ai_activity.jsonl")).expect("the log");
    for tool in ["snippets_export", "snippets_import"] {
        assert!(
            log.contains(&format!("\"tool\":\"{tool}\"")),
            "{tool}: {log}"
        );
    }
    for never in [
        "support.json",
        "more.json",
        "Refund approved",
        "From a file",
    ] {
        assert!(!log.contains(never), "{never} is in the log: {log}");
    }
    let out = mcp.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}

/// #362: `snippet_delete` through the real processes. It is listed and says it is destructive;
/// a call that does not fit never reaches the app; and a headless app, which has no window to ask
/// in and so no Undo, deletes nothing, not even a snippet the tool made itself, and asks no one.
/// What the question, the answers, Undo and a folder do needs the window and is tested in the
/// app (`control.rs`, `ai_bridge/delete_tests.rs`).
#[test]
fn an_ai_tool_cannot_delete_a_snippet_in_a_headless_app_and_nothing_is_asked() {
    let sandbox = Sandbox::new("mcp-snippet-delete");
    sandbox.seed();
    let _app = sandbox.start_app();
    let mut mcp = sandbox.start_mcp();

    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&WRITING), 1);
    let r = mcp.full_list(id, "Test Agent");
    let tools = r["result"]["tools"].as_array().expect("tools");
    let tool = tools
        .iter()
        .find(|t| t["name"] == "snippet_delete")
        .expect("snippet_delete is listed for a tool that may write snippets");
    assert_eq!(tool["annotations"]["destructiveHint"], json!(true));
    assert_eq!(tool["inputSchema"]["additionalProperties"], json!(false));
    assert!(
        tool["description"].as_str().unwrap().contains("ALWAYS"),
        "it says it always asks"
    );

    // A snippet the tool made itself, and one the person made.
    let r = mcp.call_tool(
        "snippet_create",
        json!({"title": "Mine", "content": "made by the tool", "folder": "Support"}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    let own = r["result"]["structuredContent"]["id"].as_u64().expect("id");
    for args in [
        json!({"ids": [own]}),
        json!({"ids": [11]}),
        json!({"folder": "Support"}),
        json!({"ids": [999_999]}),
    ] {
        let r = mcp.call_tool("snippet_delete", args.clone());
        assert_eq!(r["result"]["isError"], true, "{args}: {r}");
        let said = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(!said.is_empty());
    }
    // Arguments that do not fit are invalid parameters, and never reach the app.
    for args in [
        json!({}),
        json!({"ids": []}),
        json!({"ids": [1], "folder": "Support"}),
        json!({"ids": ["1"]}),
        json!({"folder": "Support", "all": true}),
    ] {
        let r = mcp.call_tool("snippet_delete", args.clone());
        assert_eq!(r["error"]["code"], -32602, "{args}: {r}");
    }
    // Nothing was deleted, and the person was not asked: no question waits.
    let r = mcp.call_tool("snippets_list", json!({"folder": "Support"}));
    assert_eq!(r["result"]["structuredContent"]["total"], 3, "{r}");
    let Reply::Approved { count } = sandbox.bridge(Command::TestConfirm { allow: true }) else {
        panic!("not an answer")
    };
    assert_eq!(count, 0, "a refused deletion asks no one");

    // The log has a row for each call and no text or id in it.
    let log = std::fs::read_to_string(sandbox.data().join("ai_activity.jsonl")).expect("the log");
    assert!(log.contains("\"tool\":\"snippet_delete\""), "{log}");
    for never in ["made by the tool", "Refund approved", "Thanks", "999999"] {
        assert!(!log.contains(never), "{never} is in the log: {log}");
    }
    let out = mcp.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}

const CLIPBOARDING: [Scope; 4] = [
    Scope::Control,
    Scope::ClipboardWrite,
    Scope::HistoryRead,
    // `history_pin` changes the history (#319).
    Scope::HistoryWrite,
];

/// #318 with two processes: the clipboard tools come with their grant, name a history item only
/// if `history_get` would give it (the same answer for a hidden, a temporary and a missing one),
/// and the log holds ids and counts, never the text. A headless app has no clipboard and no
/// window, so what is checked is the part that is the store's; the window's part is tested in
/// `apps/clipcraft/src/ai_clipboard.rs`.
#[test]
fn an_ai_tool_loads_pins_and_opens_through_a_real_app_without_pasting_or_leaking() {
    let sandbox = Sandbox::new("mcp-clipboard");
    sandbox.seed_history();
    let _app = sandbox.start_app();
    let mut mcp = sandbox.start_mcp();
    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&CLIPBOARDING), 1);
    let r = mcp.full_list(id, "Test Agent");
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for tool in ["clipboard_copy", "queue_load", "history_pin", "secret_open"] {
        assert!(names.contains(&tool), "{tool} in {names:?}");
    }

    // A shareable item may be pinned and queued; the reply is ids and counts.
    let r = mcp.call_tool("history_pin", json!({"id": 2, "pinned": true}));
    assert_eq!(
        r["result"]["structuredContent"],
        json!({"id": 2, "pinned": true}),
        "{r}"
    );
    let r = mcp.call_tool("queue_load", json!({"ids": [1, 2]}));
    assert_eq!(r["result"]["structuredContent"]["items"], 2, "{r}");
    let r = mcp.call_tool(
        "clipboard_copy",
        json!({"text": "from the tool", "keep": "none"}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(
        r["result"]["structuredContent"]["note"]
            .as_str()
            .unwrap()
            .contains("Nothing was pasted")
    );

    // Hidden, temporary, a picture and a missing item all read alike, in every tool.
    let mut answers = Vec::new();
    for id in [3u64, 4, 8, 424_242] {
        for (tool, args) in [
            ("history_pin", json!({"id": id, "pinned": true})),
            ("clipboard_copy", json!({"clip_id": id})),
            ("queue_load", json!({"ids": [1, id]})),
        ] {
            let r = mcp.call_tool(tool, args);
            assert_eq!(r["result"]["isError"], true, "{tool} {id}: {r}");
            answers.push(
                r["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .to_string(),
            );
        }
    }
    answers.dedup();
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert!(answers[0].contains("no such history item"), "{answers:?}");

    // A secret that is not there is the model's to fix; nothing was opened.
    let r = mcp.call_tool("secret_open", json!({"name": "No such secret"}));
    assert_eq!(r["result"]["isError"], true, "{r}");

    // The log: a row per call, ids and counts; no text, no title, not a hidden item's words.
    let log = std::fs::read_to_string(sandbox.data().join("ai_activity.jsonl")).expect("the log");
    for tool in ["history_pin", "queue_load", "clipboard_copy", "secret_open"] {
        assert!(
            log.contains(&format!("\"tool\":\"{tool}\"")),
            "{tool}: {log}"
        );
    }
    for content in [
        "from the tool",
        "hunter2",
        "needle",
        "kubectl",
        "No such secret",
    ] {
        assert!(!log.contains(content), "{content} is in the log: {log}");
    }
    let out = mcp.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}

/// #358: `clipcraft-cli mcp` with no options starts and pairs, and a file tool with no path asks
/// the app for a file window, which a run with no window cannot show.
#[test]
fn mcp_with_no_options_works_and_the_file_window_is_unsupported_without_a_window() {
    let sandbox = Sandbox::new("mcp-noflags");
    sandbox.seed();
    let _app = sandbox.start_app();
    let mut mcp = sandbox.start_mcp_with(vec!["mcp".to_string()]);
    let id = mcp.send("tools/list", json!({}), "Test Agent");
    assert_eq!(sandbox.approve_when_asked(&FILING), 1);
    let r = mcp.full_list(id, "Test Agent");
    let tool = |n: &str| {
        r["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .find(|t| t["name"] == n)
            .cloned()
            .expect("the tool is listed")
    };
    assert!(
        tool("snippets_export")["inputSchema"]
            .get("required")
            .is_none()
    );
    for tool in ["snippets_export", "snippets_import"] {
        let r = mcp.call_tool(tool, json!({}));
        assert_eq!(r["result"]["isError"], true, "{r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("without a window"), "{text}");
    }
    let out = mcp.finish();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
}
