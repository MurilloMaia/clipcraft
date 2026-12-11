//! The clipboard tools (#318), driven like the others: raw JSON-RPC to the server, a fake app
//! behind it. What the app does (the history rule, the clipboard, the queue, the window) is
//! tested with the real app code in `apps/clipcraft/src/ai_bridge/tests/clipboard.rs` and
//! `ai_clipboard.rs`.

use super::*;
use crate::mcp::clipboard::{NOT_PASTED, command_for};
use clipcraft_bridge::clipboard::{
    KeepCopy, MAX_COPY_CHARS, MAX_PIN_TITLE_CHARS, MAX_QUEUE, MAX_SECRET_NAME_CHARS,
};

const CLIPBOARD: [&str; 2] = ["control", "clipboard:write"];
/// Every grant the four tools use: `history_pin` changes the history, so it needs `history:write`
/// (#319) besides `history:read`.
const CLIPBOARD_AND_HISTORY: [&str; 4] = [
    "control",
    "clipboard:write",
    "history:read",
    "history:write",
];

fn args(v: Value) -> Option<rmcp::model::JsonObject> {
    v.as_object().cloned()
}

const TOOLS: [&str; 4] = ["clipboard_copy", "queue_load", "history_pin", "secret_open"];

#[test]
fn the_clipboard_tools_are_listed_with_the_grant_and_pin_also_needs_the_history() {
    let app = Fake::new(&ALL);
    let mut s = Session::start(&app, "clip-none");
    assert!(names(&s.list()).iter().all(|n| !TOOLS.contains(n)));
    // The clipboard grant alone: everything but the pin, which names a history item.
    app.with(|a| a.grants = CLIPBOARD.to_vec());
    assert_eq!(
        names(&s.list()),
        [
            "status",
            "capture_control",
            "clipboard_copy",
            "queue_load",
            "secret_open"
        ]
    );
    // Reading the history as well is still not enough for a pin: it changes the history (#319).
    app.with(|a| a.grants = vec!["control", "clipboard:write", "history:read"]);
    assert!(!names(&s.list()).contains(&"history_pin"));
    app.with(|a| a.grants = CLIPBOARD_AND_HISTORY.to_vec());
    let listed = s.list();
    let all = names(&listed);
    assert!(TOOLS.iter().all(|t| all.contains(t)), "{all:?}");
    // The history alone gives none of them.
    app.with(|a| a.grants = vec!["history:read"]);
    assert!(names(&s.list()).iter().all(|n| !TOOLS.contains(n)));
    // Reading and changing the history gives the pin, without the clipboard grant.
    app.with(|a| a.grants = vec!["history:read", "history:write"]);
    let listed = s.list();
    let all = names(&listed);
    assert!(all.contains(&"history_pin"), "{all:?}");
    assert!(!all.contains(&"clipboard_copy"), "{all:?}");
    // A call the list did not offer is refused by the app, whatever the list said.
    app.with(|a| a.grants = vec!["control"]);
    for (tool, args) in [
        ("clipboard_copy", json!({"text": "x"})),
        ("queue_load", json!({"items": ["a", "b"]})),
        ("history_pin", json!({"id": 1, "pinned": true})),
        ("secret_open", json!({"name": "Wi-Fi"})),
    ] {
        let r = s.call(tool, args);
        assert_eq!(r["result"]["isError"], true, "{tool}: {r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        let grant = if tool == "history_pin" {
            "history:write"
        } else {
            "clipboard:write"
        };
        assert!(text.contains(grant), "{tool}: {text}");
    }
    // A copy or a queue that names an item by id needs the history grant too, and so does a pin
    // with `history:write`.
    app.with(|a| a.grants = vec!["control", "clipboard:write", "history:write"]);
    for (tool, args) in [
        ("clipboard_copy", json!({"clip_id": 4})),
        ("queue_load", json!({"ids": [4, 5]})),
        ("history_pin", json!({"id": 4, "pinned": true})),
    ] {
        let r = s.call(tool, args);
        assert_eq!(r["result"]["isError"], true, "{tool}: {r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("history:read"), "{tool}: {text}");
    }
}

#[test]
fn the_clipboard_tools_say_what_they_are_in_their_hints_and_have_strict_schemas() {
    let app = Fake::new(&CLIPBOARD_AND_HISTORY);
    let mut s = Session::start(&app, "clip-hints");
    let tools = s.list();
    for name in TOOLS {
        let t = tools.iter().find(|t| t["name"] == name).unwrap();
        assert_eq!(
            t["inputSchema"]["additionalProperties"],
            json!(false),
            "{name}"
        );
        assert_eq!(t["outputSchema"]["type"], "object", "{name}");
        let a = &t["annotations"];
        assert_eq!(a["readOnlyHint"], json!(false), "{name}");
        assert_eq!(a["openWorldHint"], json!(false), "{name}");
        // Only a copy replaces something the person had (the clipboard).
        assert_eq!(
            a["destructiveHint"],
            json!(name == "clipboard_copy"),
            "{name}"
        );
        // The descriptions say that nothing is pasted, or that no value comes back.
        let d = t["description"].as_str().unwrap();
        if name != "history_pin" {
            assert!(
                d.contains("Nothing is pasted") || d.contains("never get the secret's value"),
                "{name}: {d}"
            );
        }
    }
    let props = |name: &str| {
        tools.iter().find(|t| t["name"] == name).unwrap()["inputSchema"]["properties"].clone()
    };
    assert_eq!(props("clipboard_copy")["text"]["maxLength"], MAX_COPY_CHARS);
    assert_eq!(props("queue_load")["ids"]["maxItems"], MAX_QUEUE);
    assert_eq!(
        props("history_pin")["title"]["maxLength"],
        MAX_PIN_TITLE_CHARS
    );
    assert_eq!(
        props("secret_open")["name"]["maxLength"],
        MAX_SECRET_NAME_CHARS
    );
    let required = |name: &str| {
        tools.iter().find(|t| t["name"] == name).unwrap()["inputSchema"]["required"].clone()
    };
    assert_eq!(required("history_pin"), json!(["id", "pinned"]));
    assert_eq!(required("secret_open"), json!(["name"]));
    // No tool takes a value for a secret, and `secret_open` has no field a value could be in.
    let open = &props("secret_open");
    assert_eq!(open.as_object().unwrap().len(), 1, "{open}");
}

#[test]
fn the_clipboard_tools_answer_with_counts_and_flags_and_say_nothing_was_pasted() {
    let app = Fake::new(&CLIPBOARD_AND_HISTORY);
    let mut s = Session::start(&app, "clip-outputs");
    let tools = s.list();
    for (tool, args, want) in [
        (
            "clipboard_copy",
            json!({"text": "hello", "keep": "none"}),
            json!({"copied": true, "saved_in_history": false, "note": NOT_PASTED}),
        ),
        (
            "clipboard_copy",
            json!({"clip_id": 4}),
            json!({"copied": true, "saved_in_history": true, "note": NOT_PASTED}),
        ),
        (
            "queue_load",
            json!({"items": ["a", "b", "c"]}),
            json!({"items": 3, "note": NOT_PASTED}),
        ),
        (
            "history_pin",
            json!({"id": 4, "pinned": true, "title": "T"}),
            json!({"id": 4, "pinned": true}),
        ),
    ] {
        let r = s.call(tool, args);
        let result = &r["result"];
        assert_eq!(result["isError"], false, "{tool}: {r}");
        assert_eq!(result["structuredContent"], want, "{tool}");
        let schema = &tools.iter().find(|t| t["name"] == tool).unwrap()["outputSchema"];
        fits(schema, schema, &result["structuredContent"], tool).unwrap();
        // No text of anyone's in these answers: nothing to mark as untrusted.
        assert!(result["_meta"].is_null(), "{tool}: {result}");
    }
    // `secret_open`: opened, and nothing else (no name, no id, no value).
    let r = s.call("secret_open", json!({"name": "Wi-Fi"}));
    let out = &r["result"]["structuredContent"];
    assert_eq!(r["result"]["isError"], false, "{r}");
    assert_eq!(out["opened"], true);
    let mut keys: Vec<&str> = out
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["note", "opened"]);
    assert!(
        !r.to_string().contains("Wi-Fi"),
        "the name is not echoed: {r}"
    );
    // A name the app does not know is the model's to fix, in words.
    let r = s.call("secret_open", json!({"name": "Missing"}));
    assert_eq!(r["result"]["isError"], true, "{r}");
}

#[test]
fn clipboard_arguments_that_do_not_fit_are_invalid_params_and_reach_nobody() {
    let app = Fake::new(&CLIPBOARD_AND_HISTORY);
    let mut s = Session::start(&app, "clip-args");
    s.list();
    let before = app.seen().len();
    let long = |n: usize| "x".repeat(n);
    for (tool, args) in [
        ("clipboard_copy", json!({})),
        ("clipboard_copy", json!({"text": ""})),
        ("clipboard_copy", json!({"text": " \n"})),
        ("clipboard_copy", json!({"text": "a", "clip_id": 1})),
        ("clipboard_copy", json!({"clip_id": 1, "keep": "history"})),
        ("clipboard_copy", json!({"text": "a", "keep": "forever"})),
        ("clipboard_copy", json!({"text": "a", "paste": true})),
        ("clipboard_copy", json!({"text": long(MAX_COPY_CHARS + 1)})),
        ("clipboard_copy", json!({"clip_id": "1"})),
        ("queue_load", json!({})),
        ("queue_load", json!({"ids": [1]})),
        ("queue_load", json!({"items": ["only one"]})),
        ("queue_load", json!({"ids": [1, 2], "items": ["a", "b"]})),
        ("queue_load", json!({"ids": (1..=21).collect::<Vec<u64>>()})),
        ("queue_load", json!({"items": ["a", " "]})),
        ("queue_load", json!({"items": ["a", "b"], "paste": true})),
        ("history_pin", json!({"id": 1})),
        ("history_pin", json!({"pinned": true})),
        (
            "history_pin",
            json!({"id": 1, "pinned": false, "title": "t"}),
        ),
        ("history_pin", json!({"id": 1, "pinned": true, "title": ""})),
        (
            "history_pin",
            json!({"id": 1, "pinned": true, "title": long(MAX_PIN_TITLE_CHARS + 1)}),
        ),
        ("secret_open", json!({})),
        ("secret_open", json!({"name": " "})),
        ("secret_open", json!({"name": "Wi-Fi", "value": "hunter2"})),
        (
            "secret_open",
            json!({"name": long(MAX_SECRET_NAME_CHARS + 1)}),
        ),
        ("secret_open", json!({"name": 4})),
    ] {
        let r = s.call(tool, args.clone());
        assert_eq!(r["error"]["code"], -32602, "{tool} {args}: {r}");
    }
    assert_eq!(
        app.seen().len(),
        before,
        "a call that does not fit reaches nobody"
    );
}

#[test]
fn the_arguments_become_the_commands_the_app_reads() {
    let c = command_for(
        "clipboard_copy",
        args(json!({"text": "t", "keep": "temporary"})),
    )
    .unwrap()
    .unwrap();
    let Command::ClipboardCopy(p) = c else {
        panic!()
    };
    assert_eq!(
        (p.text.as_deref(), p.clip_id, p.keep),
        (Some("t"), None, Some(KeepCopy::Temporary))
    );
    let c = command_for("queue_load", args(json!({"ids": [3, 4]})))
        .unwrap()
        .unwrap();
    assert!(matches!(&c, Command::QueueLoad(p) if p.ids == [3, 4] && p.items.is_empty()));
    assert_eq!(c.scope(), Some(Scope::ClipboardWrite));
    assert_eq!(c.also_needs(), Some(Scope::HistoryRead));
    let c = command_for("queue_load", args(json!({"items": ["a", "b"]})))
        .unwrap()
        .unwrap();
    assert_eq!(c.also_needs(), None);
    assert!(command_for("snippet_get", args(json!({"id": 1}))).is_none());
    for tool in TOOLS {
        let want = if tool == "history_pin" {
            Scope::HistoryWrite
        } else {
            Scope::ClipboardWrite
        };
        assert_eq!(c_scope(tool), Some(want), "{tool}");
    }
}

/// The server's instructions and the tool descriptions say the tools only load: no key is
/// pressed, and a secret's value does not come through.
#[test]
fn the_words_the_model_reads_say_nothing_is_pasted_and_no_secret_comes_back() {
    let tools = crate::mcp::tools::catalog();
    let text = |name: &str| {
        tools
            .iter()
            .find(|s| s.tool.name == name)
            .unwrap()
            .tool
            .description
            .as_deref()
            .unwrap()
            .to_string()
    };
    assert!(text("clipboard_copy").contains("Nothing is pasted or typed"));
    assert!(text("queue_load").contains("Nothing is pasted or typed"));
    assert!(text("secret_open").contains("never get the secret's value"));
    assert!(crate::mcp::tools::INSTRUCTIONS.contains("never presses a key"));
}

/// The descriptions state the app's limit on what a tool adds to the history, with its numbers.
#[test]
fn the_descriptions_say_the_limit_the_app_keeps() {
    use clipcraft_bridge::clipboard::{ADDS_WINDOW_SECS, MAX_HISTORY_ADDS};
    let said = format!(
        "at most {MAX_HISTORY_ADDS} items to the history in {} minutes",
        ADDS_WINDOW_SECS / 60
    );
    let copy = crate::mcp::clipboard::specs()
        .into_iter()
        .find(|s| s.tool.name == "clipboard_copy")
        .and_then(|s| s.tool.description.map(|d| d.to_string()))
        .unwrap_or_default();
    assert!(copy.contains(&said), "{copy}");
}
