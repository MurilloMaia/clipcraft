//! The file tools with no flags (#358): the client's roots, and the system's file window, driven
//! like the others (raw JSON-RPC and a fake app). What the app does when a window is asked for is
//! tested with the app's own code (`apps/clipcraft/src/control.rs`).

use super::*;
use clipcraft_bridge::files::{FileMode, FileModeNote, RootRefusal};

const FILES: [&str; 4] = ["control", "snippets:read", "snippets:write", "files"];

/// A data folder, a home folder and a project in it, none inside the data folder.
struct World {
    base: PathBuf,
    data: PathBuf,
    home: PathBuf,
    project: PathBuf,
}

impl World {
    fn new(name: &str) -> Self {
        let base = dir(&format!("window-{name}")).canonicalize().unwrap();
        let (data, home) = (base.join("data"), base.join("home"));
        let project = home.join("project");
        for d in [&data, &project] {
            std::fs::create_dir_all(d).unwrap();
        }
        World {
            base,
            data,
            home,
            project,
        }
    }

    fn session(&self, app: &Arc<Fake>) -> Session {
        Session::start_auto(app, self.data.clone(), Some(self.home.clone()))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// A `file:` URI as an MCP client writes it: `file:///a/b`, or `file:///C:/a/b` on Windows.
fn uri(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    if cfg!(windows) {
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/");
        format!("file:///{s}")
    } else {
        format!("file://{s}")
    }
}

fn roots_answer(uris: &[String]) -> Value {
    json!({"roots": {"roots": uris.iter().map(|u| json!({"uri": u})).collect::<Vec<_>>()}})
}

fn out(r: &Value) -> &Value {
    assert_eq!(r["result"]["isError"], false, "{r}");
    &r["result"]["structuredContent"]
}

fn asked(app: &Fake, method: &str) -> usize {
    app.seen().iter().filter(|m| m.starts_with(method)).count()
}

// ---- no path: the window

#[test]
fn an_export_with_no_path_asks_the_app_for_the_window_and_is_told_no_path() {
    let w = World::new("export");
    let app = Fake::new(&FILES);
    let mut s = w.session(&app);
    let r = s.call("snippets_export", json!({"folder": "Support"}));
    let o = out(&r);
    assert_eq!(
        (o["snippets"].clone(), o["folders"].clone()),
        (json!(2), json!(1))
    );
    assert!(o.get("path").is_none(), "{o}");
    assert!(o["note"].as_str().unwrap().contains("not told where"));
    assert_eq!(asked(&app, "snippets_export_ask"), 1);
    // The window's commands only: nothing was read or written here, and nothing sent a path.
    assert_eq!(asked(&app, "snippets_export+"), 0, "{:?}", app.seen());
    assert_eq!(std::fs::read_dir(&w.project).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(&w.home).unwrap().count(), 1);
    // The tool is not told the roots were not used: it did not give a path.
    assert_eq!(
        app.with(|a| a.modes.clone()),
        vec![FileModeNote {
            mode: FileMode::Window,
            refused: None
        }]
    );
}

#[test]
fn an_import_with_no_path_asks_for_the_window_and_the_plan_comes_back() {
    let w = World::new("import");
    let app = Fake::new(&FILES);
    let mut s = w.session(&app);
    let r = s.call("snippets_import", json!({}));
    let o = out(&r);
    assert_eq!(
        (o["applied"].clone(), o["add"].clone()),
        (json!(false), json!(2))
    );
    let r = s.call("snippets_import", json!({"dry_run": false}));
    assert_eq!(out(&r)["applied"], true);
    assert_eq!(asked(&app, "snippets_import_ask"), 2);
    // The file was the person's to choose: the app got no text from here.
    assert!(app.with(|a| a.imports.is_empty()));
}

#[test]
fn cancelling_the_window_is_a_result_not_an_error_and_says_nothing_was_done() {
    let w = World::new("cancel");
    let app = Fake::new(&FILES);
    app.with(|a| a.window_saves = false);
    let mut s = w.session(&app);
    let r = s.call("snippets_export", json!({}));
    assert_eq!(out(&r)["cancelled"], true);
    assert_eq!(out(&r)["snippets"], 0);
    let r = s.call("snippets_import", json!({}));
    assert_eq!(out(&r)["cancelled"], true);
    assert_eq!(out(&r)["applied"], false);
}

#[test]
fn busy_and_no_window_are_the_apps_words_to_the_tool() {
    let w = World::new("busy");
    let app = Fake::new(&FILES);
    let mut s = w.session(&app);
    for code in [ErrorCode::Busy, ErrorCode::Unsupported] {
        app.with(|a| a.window_error = Some(code));
        for tool in ["snippets_export", "snippets_import"] {
            let r = s.call(tool, json!({}));
            assert_eq!(r["result"]["isError"], true, "{r}");
            let text = r["result"]["content"][0]["text"].as_str().unwrap();
            assert!(text.contains("the app says no"), "{text}");
        }
    }
}

// ---- the schemas

#[test]
fn with_no_flags_the_path_is_optional_and_with_flags_it_is_required() {
    let w = World::new("schema");
    let app = Fake::new(&FILES);
    let mut s = w.session(&app);
    let tools = s.list();
    let tool = |n: &str| tools.iter().find(|t| t["name"] == n).unwrap().clone();
    for n in ["snippets_export", "snippets_import"] {
        assert!(tool(n)["inputSchema"].get("required").is_none(), "{n}");
        assert!(tool(n)["description"].as_str().unwrap().contains("window"));
        assert!(tool(n)["inputSchema"]["properties"]["path"].is_object());
    }
    // With the flags, as before.
    let d = Session::start_in(&app, "flags", dir("window-flags"));
    drop(d);
    let mut f = Session::start_in(&app, "flags-2", w.data.clone());
    let tools = f.list();
    for n in ["snippets_export", "snippets_import"] {
        let t = tools.iter().find(|t| t["name"] == n).unwrap();
        assert_eq!(t["inputSchema"]["required"], json!(["path"]), "{n}");
    }
    // And a call with none is not valid.
    let r = f.call("snippets_export", json!({}));
    assert!(r["error"].is_object(), "{r}");
    assert_eq!(asked(&app, "snippets_export"), 0);
}

#[test]
fn the_flags_mode_is_told_to_the_app_when_the_tools_are_listed() {
    let w = World::new("flags-mode");
    let app = Fake::new(&FILES);
    let mut s = Session::start_in(&app, "flags-mode", w.data.clone());
    s.list();
    assert_eq!(
        app.with(|a| a.modes.clone()),
        vec![FileModeNote {
            mode: FileMode::Flags,
            refused: None
        }]
    );
    // Once, not at every listing.
    s.list();
    assert_eq!(app.with(|a| a.modes.len()), 1);
}

// ---- the client's roots

/// The client offers roots and the call names a path: ask for the roots (a multi round-trip
/// result), and use them when the client calls again with the answer.
#[test]
fn a_path_with_roots_is_asked_for_and_used_inside_the_client_s_root() {
    let w = World::new("roots");
    let app = Fake::new(&FILES);
    let mut s = w.session(&app).with_roots();
    let first = s.call("snippets_export", json!({"path": "out.json"}));
    assert_eq!(first["result"]["resultType"], "input_required", "{first}");
    assert_eq!(
        first["result"]["inputRequests"]["roots"]["method"],
        "roots/list"
    );
    assert_eq!(asked(&app, "snippets_export"), 0, "nobody was asked yet");
    let second = s.request(
        "tools/call",
        json!({
            "name": "snippets_export",
            "arguments": {"path": "out.json"},
            "inputResponses": roots_answer(&[uri(&w.project)])
        }),
    );
    let o = out(&second);
    assert_eq!(
        o["path"],
        json!(w.project.join("out.json").display().to_string())
    );
    assert!(w.project.join("out.json").is_file());
    assert_eq!(
        app.with(|a| a.modes.clone()),
        vec![FileModeNote {
            mode: FileMode::Roots,
            refused: None
        }]
    );
    // The same rules as the flags: never over a file, never outside, never `..`.
    let again = |s: &mut Session, path: &str| {
        s.request(
            "tools/call",
            json!({
                "name": "snippets_export",
                "arguments": {"path": path},
                "inputResponses": roots_answer(&[uri(&w.project)])
            }),
        )
    };
    for path in [
        "out.json",
        "../x.json",
        &w.home.join("x.json").display().to_string(),
    ] {
        let r = again(&mut s, path);
        assert_eq!(r["result"]["isError"], true, "{path}: {r}");
    }
    assert!(!w.home.join("x.json").exists());
}

/// A root that is too broad (or the data folder, or not a `file://` folder) is not used: the
/// window is, the refusal is told to the app, and nothing is written at the path.
#[test]
fn roots_that_cannot_be_used_fall_back_to_the_window_and_say_why() {
    let w = World::new("refused");
    let app = Fake::new(&FILES);
    let cases: Vec<(String, RootRefusal)> = vec![
        (uri(&w.home), RootRefusal::TooBroad),
        (uri(&w.base), RootRefusal::TooBroad),
        // The top of the file system: `/`, or a drive on Windows (where a bare `/` is no local
        // path at all).
        if cfg!(windows) {
            ("file:///C:/".into(), RootRefusal::TooBroad)
        } else {
            ("file:///".into(), RootRefusal::TooBroad)
        },
        (uri(&w.data), RootRefusal::OverlapsData),
        ("https://example.com/project".into(), RootRefusal::NotLocal),
        (uri(&w.project.join("missing")), RootRefusal::NotAFolder),
    ];
    for (root, why) in cases {
        // A new session each: what was told once is not told again.
        let mut s = w.session(&app).with_roots();
        app.with(|a| a.modes.clear());
        let r = s.request(
            "tools/call",
            json!({
                "name": "snippets_export",
                "arguments": {"path": "out.json"},
                "inputResponses": roots_answer(std::slice::from_ref(&root))
            }),
        );
        let o = out(&r);
        assert!(o.get("path").is_none(), "{root}: {o}");
        assert!(o["note"].as_str().unwrap().contains("was not used"), "{o}");
        assert_eq!(
            app.with(|a| a.modes.clone()),
            vec![FileModeNote {
                mode: FileMode::Window,
                refused: Some(why)
            }],
            "{root}"
        );
    }
    assert!(!w.project.join("out.json").exists());
    assert!(!w.home.join("out.json").exists());
    assert_eq!(asked(&app, "snippets_export_ask"), 6);
    // An answer with no roots at all is the window too.
    let mut s = w.session(&app).with_roots();
    let r = s.request(
        "tools/call",
        json!({"name": "snippets_import", "arguments": {"path": "a.json"}, "inputResponses": {"roots": {"roots": []}}}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(asked(&app, "snippets_import_ask"), 1);
}

#[test]
fn a_call_with_no_path_never_asks_for_roots_and_a_client_with_none_never_is() {
    let w = World::new("noroots");
    let app = Fake::new(&FILES);
    let mut s = w.session(&app).with_roots();
    let r = s.call("snippets_export", json!({}));
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(r["result"].get("resultType").is_none() || r["result"]["resultType"] == "complete");
    // A client with no roots capability and a path: the window, the path is not used.
    let mut plain = w.session(&app);
    let r = plain.call("snippets_export", json!({"path": "out.json"}));
    assert!(
        out(&r)["note"].as_str().unwrap().contains("not used"),
        "{r}"
    );
    assert!(!w.project.join("out.json").exists());
}

// ---- tools/list while the person has not approved

/// A client that lists its tools gives up after a few seconds: while the pairing waits, the list
/// is answered at once with `status` alone, and the client is told when the full list is there.
#[test]
fn tools_list_does_not_wait_for_the_pairing_and_the_full_list_follows_the_approval() {
    let w = World::new("pairing");
    let app = Fake::new(&FILES);
    app.with(|a| a.approve_after = None);
    let mut s = Session::start_in(&app, "pairing-list", w.data.clone());
    let started = std::time::Instant::now();
    let tools = s.list();
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(names(&tools), vec!["status"]);
    assert!(
        tools[0]["description"]
            .as_str()
            .unwrap()
            .contains("waiting for the person"),
        "{tools:?}"
    );
    // Listing again does not ask again (one request, one watcher).
    s.list();
    assert_eq!(
        app.seen().iter().filter(|m| *m == "ai_pair").count(),
        1,
        "{:?}",
        app.seen()
    );
    // The person approves: the client is told, and the whole list is there.
    app.with(|a| a.approve_after = Some(0));
    let note = s.next_line(Duration::from_secs(5)).expect("a notification");
    assert_eq!(note["method"], "notifications/tools/list_changed", "{note}");
    let tools = s.list();
    assert!(names(&tools).len() > 1, "{:?}", names(&tools));
}
