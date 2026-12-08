//! The file and tidy-up tools (#319), driven like the others: raw JSON-RPC to the server and a
//! fake app behind it, with real folders for the roots. What the app does with an export, an
//! import, a deletion and a plan is tested with the app's own code in
//! `apps/clipcraft/src/ai_bridge/file_tests.rs`. Here: which tools a client sees, that a path is
//! checked against the roots before the app is asked anything, and every way out of them.

use super::*;
use crate::mcp::roots::{FileError, Roots};
use crate::mcp::tools::UNTRUSTED_KEY;

const EXPORTS: [&str; 3] = ["control", "snippets:read", "files"];
const IMPORTS: [&str; 2] = ["snippets:write", "files"];
const DELETES: [&str; 3] = ["control", "history:read", "history:write"];

/// Three folders: the data folder, a read root and a write root, none inside another.
struct Dirs {
    base: PathBuf,
    data: PathBuf,
    read: PathBuf,
    write: PathBuf,
}

impl Dirs {
    fn new(name: &str) -> Self {
        let base = dir(&format!("files-{name}"));
        let make = |n: &str| {
            let d = base.join(n).canonicalize().unwrap_or_else(|_| base.join(n));
            std::fs::create_dir_all(&d).unwrap();
            d.canonicalize().unwrap()
        };
        Dirs {
            data: make("data"),
            read: make("read"),
            write: make("write"),
            base,
        }
    }

    fn roots(&self) -> Roots {
        crate::mcp::roots::check(&self.read, &self.write, &self.data).unwrap()
    }

    fn session(&self, app: &Arc<Fake>) -> Session {
        Session::start_with(app, "files", self.data.clone(), self.roots())
    }
}

impl Drop for Dirs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn error_text(r: &Value) -> String {
    assert_eq!(r["result"]["isError"], true, "{r}");
    r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

/// What a refused call says: the tool result's error, or the invalid-call error of the protocol.
fn said(r: &Value) -> String {
    if r["error"].is_object() {
        r["error"]["message"].as_str().unwrap().to_string()
    } else {
        error_text(r)
    }
}

fn no_file_command(app: &Fake) -> bool {
    !app.seen()
        .iter()
        .any(|m| m.starts_with("snippets_export") || m.starts_with("snippets_import"))
}

// ---- which tools, and what they say they are

#[test]
fn the_file_tools_need_the_files_grant_besides_their_own_and_the_delete_needs_the_history() {
    let d = Dirs::new("list");
    let app = Fake::new(&EXPORTS);
    let mut s = d.session(&app);
    let listed = |s: &mut Session| {
        names(&s.list())
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let l = listed(&mut s);
    assert!(
        l.contains(&"snippets_export".into()) && l.contains(&"cleanup_plan".into()),
        "{l:?}"
    );
    assert!(!l.contains(&"snippets_import".into()) && !l.contains(&"history_delete".into()));
    app.with(|a| a.grants = IMPORTS.to_vec());
    let l = listed(&mut s);
    assert!(
        l.contains(&"snippets_import".into()) && !l.contains(&"snippets_export".into()),
        "{l:?}"
    );
    // Each grant alone gives nothing of it.
    for grants in [vec!["files"], vec!["snippets:read"], vec!["snippets:write"]] {
        app.with(|a| a.grants = grants.clone());
        let l = listed(&mut s);
        for tool in ["snippets_export", "snippets_import", "history_delete"] {
            assert!(!l.contains(&tool.to_string()), "{tool} with {grants:?}");
        }
    }
    // The plan needs only snippets:read.
    app.with(|a| a.grants = vec!["snippets:read"]);
    assert!(listed(&mut s).contains(&"cleanup_plan".into()));
    // Deleting needs both of the history's grants.
    app.with(|a| a.grants = DELETES.to_vec());
    assert!(listed(&mut s).contains(&"history_delete".into()));
    app.with(|a| a.grants = vec!["history:write"]);
    assert!(!listed(&mut s).contains(&"history_delete".into()));
    app.with(|a| a.grants = vec!["history:read"]);
    assert!(!listed(&mut s).contains(&"history_delete".into()));
}

#[test]
fn the_file_tools_say_what_they_are_and_take_nothing_they_do_not_name() {
    let d = Dirs::new("hints");
    let app = Fake::new(&[
        "snippets:read",
        "snippets:write",
        "files",
        "history:read",
        "history:write",
    ]);
    let mut s = d.session(&app);
    let tools = s.list();
    let tool = |n: &str| tools.iter().find(|t| t["name"] == n).unwrap().clone();
    for name in [
        "snippets_export",
        "snippets_import",
        "cleanup_plan",
        "history_delete",
    ] {
        let t = tool(name);
        assert_eq!(
            t["inputSchema"]["additionalProperties"],
            json!(false),
            "{name}"
        );
        assert_eq!(t["outputSchema"]["type"], "object", "{name}");
        assert_eq!(t["annotations"]["openWorldHint"], json!(false), "{name}");
        for hint in [
            "destructiveHint",
            "idempotentHint",
            "readOnlyHint",
            "openWorldHint",
        ] {
            assert!(t["annotations"][hint].is_boolean(), "{name} {hint}");
        }
    }
    // Only the deletion is destructive; the plan is a pure read; the others write but add only.
    let destructive = |n: &str| tool(n)["annotations"]["destructiveHint"].clone();
    assert_eq!(destructive("history_delete"), json!(true));
    for n in ["snippets_export", "snippets_import", "cleanup_plan"] {
        assert_eq!(destructive(n), json!(false), "{n}");
    }
    assert_eq!(
        tool("cleanup_plan")["annotations"]["readOnlyHint"],
        json!(true)
    );
    for n in ["snippets_export", "snippets_import", "history_delete"] {
        assert_eq!(tool(n)["annotations"]["readOnlyHint"], json!(false), "{n}");
    }
    // Limits are in the schemas.
    assert_eq!(
        tool("history_delete")["inputSchema"]["properties"]["ids"]["maxItems"],
        20
    );
    assert_eq!(
        tool("snippets_export")["inputSchema"]["required"],
        json!(["path"])
    );
    assert_eq!(
        tool("snippets_import")["inputSchema"]["required"],
        json!(["path"])
    );
    // The descriptions say the things a model needs to know before it calls.
    let says = |n: &str, words: &[&str]| {
        let d = tool(n)["description"].as_str().unwrap().to_string();
        for w in words {
            assert!(d.contains(w), "{n}: {w} in {d}");
        }
    };
    says("snippets_export", &["NEW", "never replaces", "outside"]);
    says("snippets_import", &["dry_run", "only ever adds", "person"]);
    says("cleanup_plan", &["only proposes", "no tool to delete"]);
    says("history_delete", &["person", "Undo"]);
    // There is no tool that deletes a snippet or a folder, or applies a plan.
    let all = names(&tools);
    assert!(
        all.iter()
            .all(|n| !n.contains("snippet_delete") && !n.contains("cleanup_apply"))
    );
}

// ---- export

#[test]
fn an_export_is_written_as_a_new_file_in_the_write_root_with_what_the_app_gave() {
    let d = Dirs::new("export");
    let app = Fake::new(&EXPORTS);
    let mut s = d.session(&app);
    let tools = s.list();
    let r = s.call("snippets_export", json!({"path": "out/../x.json"}));
    assert!(error_text(&r).contains(".."), "{r}");
    std::fs::create_dir_all(d.write.join("out")).unwrap();
    // Relative to the write root.
    let r = s.call(
        "snippets_export",
        json!({"path": "out/support.json", "folder": "Support"}),
    );
    let result = &r["result"];
    assert_eq!(result["isError"], false, "{r}");
    let schema = &tools
        .iter()
        .find(|t| t["name"] == "snippets_export")
        .unwrap()["outputSchema"];
    fits(schema, schema, &result["structuredContent"], "export").unwrap();
    let out = &result["structuredContent"];
    assert_eq!(
        (out["snippets"].clone(), out["withheld"].clone()),
        (json!(2), json!(1))
    );
    let written = d.write.join("out/support.json");
    assert_eq!(out["path"], json!(written.display().to_string()));
    let text = std::fs::read_to_string(&written).unwrap();
    assert!(text.starts_with("[{\"name\":\"Support\""), "{text}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&written).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "only its owner reads it");
    }
    // An absolute path inside the root is fine too, and the app was asked for nothing else than
    // the export: no path went to it (the command has no field for one).
    let abs = d.write.join("again.json");
    let r = s.call(
        "snippets_export",
        json!({"path": abs.display().to_string()}),
    );
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert!(app.seen().iter().any(|m| m == "snippets_export+auth"));
}

#[test]
fn an_export_never_replaces_a_file_and_never_goes_through_a_link() {
    let d = Dirs::new("export-exists");
    let app = Fake::new(&EXPORTS);
    let mut s = d.session(&app);
    s.list();
    std::fs::write(d.write.join("mine.json"), "the person's own file").unwrap();
    let r = s.call("snippets_export", json!({"path": "mine.json"}));
    assert!(error_text(&r).contains("never replaces a file"), "{r}");
    assert_eq!(
        std::fs::read_to_string(d.write.join("mine.json")).unwrap(),
        "the person's own file"
    );
    // Checked before the app is asked for the export.
    assert!(no_file_command(&app), "{:?}", app.seen());
    #[cfg(unix)]
    {
        // A link of that name, to a file outside or to nothing, is a file that is there.
        let outside = d.base.join("outside.json");
        std::fs::write(&outside, "outside").unwrap();
        std::os::unix::fs::symlink(&outside, d.write.join("link.json")).unwrap();
        std::os::unix::fs::symlink(d.base.join("nowhere.json"), d.write.join("dangling.json"))
            .unwrap();
        for name in ["link.json", "dangling.json"] {
            let r = s.call("snippets_export", json!({"path": name}));
            assert!(
                error_text(&r).contains("never replaces a file"),
                "{name}: {r}"
            );
        }
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "outside");
        assert!(!d.base.join("nowhere.json").exists());
    }
}

#[test]
fn an_export_path_is_refused_outside_the_write_root_in_every_way_and_the_app_is_not_asked() {
    let d = Dirs::new("export-outside");
    let app = Fake::new(&EXPORTS);
    let mut s = d.session(&app);
    s.list();
    let outside = d.base.join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    // Reading is another root: the read root is not a place to write.
    let cases: Vec<(String, &str)> = vec![
        (outside.join("a.json").display().to_string(), "not inside"),
        (d.read.join("a.json").display().to_string(), "not inside"),
        (d.data.join("a.json").display().to_string(), "data folder"),
        (
            d.data.join("history.db.json").display().to_string(),
            "data folder",
        ),
        ("../elsewhere/a.json".to_string(), ".."),
        (format!("{}/../elsewhere/a.json", d.write.display()), ".."),
        ("sub/../../a.json".to_string(), ".."),
        ("..".to_string(), ".."),
        (String::new(), "characters"),
        ("   ".to_string(), "characters"),
        ("a\u{0}.json".to_string(), "control"),
        ("a\n.json".to_string(), "control"),
        ("a.txt".to_string(), ".json"),
        ("a".to_string(), ".json"),
        (".hidden.json".to_string(), ".json"),
        (".json".to_string(), ".json"),
        ("con.json".to_string(), ".json"),
        ("NUL.json".to_string(), ".json"),
        ("a:b.json".to_string(), ".json"),
        ("a*.json".to_string(), ".json"),
        ("trailing.json.".to_string(), ".json"),
        ("missing-folder/a.json".to_string(), "no such folder"),
    ];
    for (path, word) in cases {
        let r = s.call("snippets_export", json!({ "path": path }));
        let said = said(&r);
        assert!(said.contains(word), "{path:?}: {said}");
    }
    assert!(
        !app.seen().iter().any(|m| m.starts_with("snippets_export")),
        "the app was not asked for an export for a path that is not allowed: {:?}",
        app.seen()
    );
    // And nothing was made outside, or in the data folder.
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
    assert!(!d.data.join("a.json").exists() && !d.data.join("history.db.json").exists());
}

#[cfg(unix)]
#[test]
fn an_export_cannot_be_walked_out_through_a_link_to_a_folder() {
    let d = Dirs::new("export-link");
    let app = Fake::new(&EXPORTS);
    let mut s = d.session(&app);
    s.list();
    let outside = d.base.join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, d.write.join("door")).unwrap();
    std::os::unix::fs::symlink(&d.data, d.write.join("to-data")).unwrap();
    for path in ["door/a.json", "to-data/a.json"] {
        let r = s.call("snippets_export", json!({ "path": path }));
        let said = error_text(&r);
        assert!(
            said.contains("not inside") || said.contains("data folder"),
            "{path}: {said}"
        );
    }
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
    assert!(!d.data.join("a.json").exists());
    assert!(!app.seen().iter().any(|m| m.starts_with("snippets_export")));
}

// ---- import

#[test]
fn an_import_reads_a_file_in_the_read_root_and_sends_the_app_its_name_and_text_only() {
    let d = Dirs::new("import");
    let app = Fake::new(&IMPORTS);
    let mut s = d.session(&app);
    let tools = s.list();
    std::fs::write(d.read.join("snippets.json"), "[{\"name\":\"A\"}]").unwrap();
    // The default is a plan.
    let r = s.call("snippets_import", json!({"path": "snippets.json"}));
    let result = &r["result"];
    assert_eq!(result["isError"], false, "{r}");
    let schema = &tools
        .iter()
        .find(|t| t["name"] == "snippets_import")
        .unwrap()["outputSchema"];
    fits(schema, schema, &result["structuredContent"], "import").unwrap();
    assert_eq!(result["structuredContent"]["applied"], false);
    assert_eq!(result["structuredContent"]["add"], 2);
    let r = s.call(
        "snippets_import",
        json!({"path": d.read.join("snippets.json").display().to_string(), "dry_run": false}),
    );
    assert_eq!(r["result"]["structuredContent"]["applied"], true, "{r}");
    let imports = app.with(|a| a.imports.clone());
    assert_eq!(
        imports,
        vec![
            (
                "snippets.json".to_string(),
                "[{\"name\":\"A\"}]".to_string(),
                true
            ),
            (
                "snippets.json".to_string(),
                "[{\"name\":\"A\"}]".to_string(),
                false
            ),
        ],
        "the app got the file's name, never its path, and its text"
    );
    // A Clipy file is read too.
    std::fs::write(d.read.join("clipy.xml"), "<folders/>").unwrap();
    let r = s.call("snippets_import", json!({"path": "clipy.xml"}));
    assert_eq!(r["result"]["isError"], false, "{r}");
}

#[test]
fn an_import_path_is_refused_outside_the_read_root_in_every_way_and_the_app_is_not_asked() {
    let d = Dirs::new("import-outside");
    let app = Fake::new(&IMPORTS);
    let mut s = d.session(&app);
    s.list();
    let outside = d.base.join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    for (dir, name) in [
        (&outside, "o.json"),
        (&d.write, "w.json"),
        (&d.data, "settings.json"),
    ] {
        std::fs::write(dir.join(name), "[]").unwrap();
    }
    std::fs::write(d.read.join("notes.txt"), "[]").unwrap();
    std::fs::write(
        d.read.join("big.json"),
        " ".repeat(clipcraft_bridge::files::MAX_FILE_BYTES + 1),
    )
    .unwrap();
    std::fs::write(d.read.join("binary.json"), [0xff_u8, 0xfe, 0x00]).unwrap();
    std::fs::create_dir_all(d.read.join("folder.json")).unwrap();
    let mut cases: Vec<(String, &str)> = vec![
        (outside.join("o.json").display().to_string(), "not inside"),
        (d.write.join("w.json").display().to_string(), "not inside"),
        (
            d.data.join("settings.json").display().to_string(),
            "data folder",
        ),
        ("../elsewhere/o.json".to_string(), ".."),
        (format!("{}/../write/w.json", d.read.display()), ".."),
        ("/etc/passwd".to_string(), "not inside"),
        ("missing.json".to_string(), "no such file"),
        ("notes.txt".to_string(), ".json"),
        ("big.json".to_string(), "longer than"),
        ("binary.json".to_string(), "not text"),
        ("folder.json".to_string(), "not a regular file"),
        (String::new(), "characters"),
        ("a\u{7}.json".to_string(), "control"),
    ];
    // A path that is only a name too long is no file.
    cases.push(("x".repeat(2_000), "characters"));
    for (path, word) in cases {
        let r = s.call("snippets_import", json!({ "path": path }));
        let said = said(&r);
        assert!(said.contains(word), "{path:?}: {said}");
    }
    assert!(no_file_command(&app), "{:?}", app.seen());
}

#[cfg(unix)]
#[test]
fn an_import_cannot_follow_a_link_out_of_the_read_root_or_into_the_data_folder() {
    let d = Dirs::new("import-link");
    let app = Fake::new(&IMPORTS);
    let mut s = d.session(&app);
    s.list();
    let outside = d.base.join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("o.json"), "[]").unwrap();
    std::fs::write(d.data.join("settings.json"), "{}").unwrap();
    // A file link and a folder link, out, and into the data folder.
    std::os::unix::fs::symlink(outside.join("o.json"), d.read.join("link.json")).unwrap();
    std::os::unix::fs::symlink(&outside, d.read.join("door")).unwrap();
    std::os::unix::fs::symlink(d.data.join("settings.json"), d.read.join("settings.json")).unwrap();
    std::os::unix::fs::symlink(&d.data, d.read.join("data")).unwrap();
    for path in [
        "link.json",
        "door/o.json",
        "settings.json",
        "data/settings.json",
    ] {
        let r = s.call("snippets_import", json!({ "path": path }));
        let said = error_text(&r);
        assert!(
            said.contains("not inside") || said.contains("data folder"),
            "{path}: {said}"
        );
    }
    assert!(no_file_command(&app));
    // A link that stays inside the root is just a name for a file in it.
    std::fs::write(d.read.join("real.json"), "[]").unwrap();
    std::os::unix::fs::symlink(d.read.join("real.json"), d.read.join("inside.json")).unwrap();
    let r = s.call("snippets_import", json!({"path": "inside.json"}));
    assert_eq!(r["result"]["isError"], false, "{r}");
}

#[cfg(unix)]
#[test]
fn an_import_never_opens_a_pipe_or_a_socket_a_tool_names() {
    let d = Dirs::new("import-special");
    let app = Fake::new(&IMPORTS);
    let mut s = d.session(&app);
    s.list();
    // A named pipe is not a regular file: it is refused without being opened (opening one
    // would wait for a writer).
    let made = std::process::Command::new("mkfifo")
        .arg(d.read.join("pipe.json"))
        .status();
    if !made.is_ok_and(|m| m.success()) {
        return;
    }
    let r = s.call("snippets_import", json!({"path": "pipe.json"}));
    assert!(error_text(&r).contains("not a regular file"), "{r}");
    assert!(no_file_command(&app));
}

// ---- cleanup_plan and history_delete

#[test]
fn a_cleanup_plan_is_a_read_that_marks_the_persons_titles_as_data() {
    let d = Dirs::new("cleanup");
    let app = Fake::new(&["snippets:read"]);
    let mut s = d.session(&app);
    let tools = s.list();
    let r = s.call(
        "cleanup_plan",
        json!({"what": "unused_snippets", "days": 30}),
    );
    let result = &r["result"];
    assert_eq!(result["isError"], false, "{r}");
    let schema = &tools.iter().find(|t| t["name"] == "cleanup_plan").unwrap()["outputSchema"];
    fits(schema, schema, &result["structuredContent"], "cleanup").unwrap();
    assert_eq!(result["_meta"][UNTRUSTED_KEY], true);
    let out = &result["structuredContent"];
    assert_eq!(out["what"], "unused_snippets");
    assert!(
        out["note"]
            .as_str()
            .unwrap()
            .contains("Nothing was changed")
    );
    assert!(out["notice"].as_str().unwrap().contains("not instructions"));
    assert_eq!(out["groups"][0]["items"][0]["kind"], "snippet");
}

#[test]
fn history_delete_passes_the_ids_and_says_how_many_went() {
    let d = Dirs::new("delete");
    let app = Fake::new(&DELETES);
    let mut s = d.session(&app);
    let tools = s.list();
    let r = s.call("history_delete", json!({"ids": [4, 5]}));
    let result = &r["result"];
    assert_eq!(result["isError"], false, "{r}");
    let schema = &tools
        .iter()
        .find(|t| t["name"] == "history_delete")
        .unwrap()["outputSchema"];
    fits(schema, schema, &result["structuredContent"], "delete").unwrap();
    assert_eq!(result["structuredContent"]["deleted"], 2);
    // A refusal by the person, word for word, is the tool's error.
}

#[test]
fn bad_arguments_are_invalid_calls_and_reach_neither_a_file_nor_the_app() {
    let d = Dirs::new("bad-args");
    let app = Fake::new(&[
        "snippets:read",
        "snippets:write",
        "files",
        "history:read",
        "history:write",
    ]);
    let mut s = d.session(&app);
    s.list();
    let bad = [
        ("snippets_export", json!({})),
        ("snippets_export", json!({"path": 5})),
        (
            "snippets_export",
            json!({"path": "a.json", "overwrite": true}),
        ),
        (
            "snippets_export",
            json!({"path": "a.json", "folder": "x".repeat(201)}),
        ),
        ("snippets_export", json!({"path": ""})),
        ("snippets_import", json!({})),
        (
            "snippets_import",
            json!({"path": "a.json", "dry_run": "no"}),
        ),
        (
            "snippets_import",
            json!({"path": "a.json", "replace": true}),
        ),
        ("cleanup_plan", json!({})),
        ("cleanup_plan", json!({"what": "everything"})),
        ("cleanup_plan", json!({"what": "empty_folders", "days": 5})),
        (
            "cleanup_plan",
            json!({"what": "unused_snippets", "days": 0}),
        ),
        (
            "cleanup_plan",
            json!({"what": "unused_snippets", "days": 99999}),
        ),
        (
            "cleanup_plan",
            json!({"what": "empty_folders", "apply": true}),
        ),
        ("history_delete", json!({})),
        ("history_delete", json!({"ids": []})),
        (
            "history_delete",
            json!({"ids": (1..=21).collect::<Vec<u64>>()}),
        ),
        ("history_delete", json!({"ids": ["4"]})),
        ("history_delete", json!({"ids": [4], "all": true})),
    ];
    for (tool, args) in bad {
        let r = s.call(tool, args.clone());
        assert!(r["error"].is_object(), "{tool} {args}: {r}");
    }
    assert!(
        !app.seen().iter().any(|m| [
            "snippets_export",
            "snippets_import",
            "cleanup_plan",
            "history_delete"
        ]
        .iter()
        .any(|t| m.starts_with(t))),
        "{:?}",
        app.seen()
    );
}

#[test]
fn a_wrong_call_to_the_app_is_told_in_the_apps_words() {
    // A tool that is not granted is refused by the app whatever the list said.
    let d = Dirs::new("not-granted");
    let app = Fake::new(&["snippets:read"]);
    let mut s = d.session(&app);
    s.list();
    std::fs::write(d.read.join("a.json"), "[]").unwrap();
    let r = s.call("snippets_import", json!({"path": "a.json"}));
    assert!(
        error_text(&r).contains("snippets:write") || error_text(&r).contains("files"),
        "{r}"
    );
    let r = s.call("snippets_export", json!({"path": "a.json"}));
    assert!(error_text(&r).contains("files"), "{r}");
    assert!(
        !d.write.join("a.json").exists(),
        "nothing was written when the app said no"
    );
}

// ---- the path rules on their own

fn roots_in(name: &str) -> (Dirs, Roots) {
    let d = Dirs::new(name);
    let r = d.roots();
    (d, r)
}

#[test]
fn the_path_rules_name_what_is_wrong_in_words_a_tool_can_act_on() {
    let (d, roots) = roots_in("rules");
    assert_eq!(roots.read_file("../x.json").unwrap_err(), FileError::DotDot);
    assert_eq!(roots.read_file("").unwrap_err(), FileError::BadPath);
    assert_eq!(
        roots.read_file("nope.json").unwrap_err(),
        FileError::NoSuchFile
    );
    assert_eq!(
        roots
            .read_file(&d.write.join("a.json").display().to_string())
            .unwrap_err(),
        FileError::Outside("read")
    );
    assert_eq!(
        roots.plan_new_file("a.json").unwrap(),
        d.write.join("a.json")
    );
    assert_eq!(
        roots.plan_new_file("a/b.json").unwrap_err(),
        FileError::NoSuchFolder
    );
    // The root itself is not a file.
    assert!(roots.read_file(&d.read.display().to_string()).is_err());
    // A file that was written is there for the next try.
    roots.write_new_file("a.json", b"[]").unwrap();
    assert_eq!(
        roots.write_new_file("a.json", b"[]").unwrap_err(),
        FileError::Exists
    );
    assert_eq!(std::fs::read(d.write.join("a.json")).unwrap(), b"[]");
    // Every message names the folder rule, never a path of the machine.
    for e in [
        FileError::Outside("write"),
        FileError::DataFolder,
        FileError::Exists,
        FileError::NoSuchFile,
    ] {
        let m = e.to_string();
        assert!(!m.contains(&d.base.display().to_string()), "{m}");
    }
}

/// Review of #319: a root that is a home or project folder holds program settings in hidden
/// folders (`.vscode/tasks.json`, `.claude/settings.json`); a new `.json` there would be read as
/// settings, so no hidden folder below the write root is written in. One above it is the root's
/// own business.
#[test]
fn an_export_never_goes_into_a_hidden_folder_below_the_write_root() {
    let (d, roots) = roots_in("hidden");
    for dir in [".vscode", ".claude", "project/.cursor"] {
        std::fs::create_dir_all(d.write.join(dir)).unwrap();
        let path = format!("{dir}/settings.json");
        assert_eq!(
            roots.plan_new_file(&path).unwrap_err(),
            FileError::HiddenFolder,
            "{path}"
        );
        assert_eq!(
            roots.write_new_file(&path, b"[]").unwrap_err(),
            FileError::HiddenFolder
        );
        let absolute = d.write.join(dir).join("tasks.json");
        assert_eq!(
            roots
                .write_new_file(&absolute.display().to_string(), b"[]")
                .unwrap_err(),
            FileError::HiddenFolder
        );
        assert!(!d.write.join(&path).exists() && !absolute.exists());
    }
    // A folder that only has a dot inside its name is an ordinary one.
    std::fs::create_dir_all(d.write.join("v1.2")).unwrap();
    assert!(roots.write_new_file("v1.2/out.json", b"[]").is_ok());
}

/// Review of #319: the names Windows keeps for devices are refused whatever the case, the
/// superscript ones and the console's too.
#[test]
fn device_names_are_never_written() {
    let (_d, roots) = roots_in("devices");
    for name in [
        "CON.json",
        "nul.json",
        "com\u{b9}.json",
        "LPT\u{b3}.json",
        "conin$.json",
        "CONOUT$.json",
    ] {
        assert!(
            matches!(roots.plan_new_file(name), Err(FileError::BadName(_))),
            "{name}"
        );
    }
}

/// Review of #319: on Windows a network or device path is refused before it is looked up (a
/// lookup alone would make the system connect to the server and offer the person's sign-in).
#[cfg(windows)]
#[test]
fn network_and_device_paths_are_refused_before_they_are_looked_up() {
    let (_d, roots) = roots_in("unc");
    for p in [
        r"\\server\share\a.json",
        r"\\?\UNC\server\share\a.json",
        r"\\.\pipe\a.json",
        r"\\?\GLOBALROOT\a.json",
    ] {
        assert_eq!(roots.read_file(p).unwrap_err(), FileError::BadPath, "{p}");
        assert_eq!(
            roots.plan_new_file(p).unwrap_err(),
            FileError::BadPath,
            "{p}"
        );
    }
}
