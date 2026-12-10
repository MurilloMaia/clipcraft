//! The entry point of the `tool_args` fuzz target (`apps/clipcraft-cli/fuzz/`, see `fuzz/README.md`
//! at the top of the repository): the arguments of an MCP tool call, as an AI tool sends them, and
//! what must hold for any input. Built only for `cargo fuzz` (`cfg(fuzzing)`) and for the tests,
//! which run every seed of the corpus through the same function.
//!
//! The JSON-RPC around a call is `rmcp`'s to read; what is ours is turning the `arguments` of a
//! call into a bridge command, so that is what is fuzzed.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the program"
)]

use crate::mcp::files;
use crate::mcp::tools::{ArgsError, catalog, command_for};
use clipcraft_bridge::protocol::{ClientInfo, Command, Request, decode_request, encode_request};

/// `data` is a tool name, a newline, and the arguments as JSON (or anything else). Whatever it
/// is: no panic; a tool that does not exist is `UnknownTool` and nothing else; and a call that is
/// accepted is a command the bridge reads back as the same command, within the limits the app
/// enforces again.
pub fn tool_args(data: &[u8]) {
    let (name, rest) = match data.iter().position(|b| *b == b'\n') {
        Some(i) => (&data[..i], &data[i + 1..]),
        None => (data, &data[data.len()..]),
    };
    let Ok(name) = std::str::from_utf8(name) else {
        return;
    };
    let args: Option<serde_json::Map<String, serde_json::Value>> =
        match serde_json::from_slice::<serde_json::Value>(rest) {
            Ok(serde_json::Value::Object(o)) => Some(o),
            Ok(_) => return,
            Err(_) => None,
        };
    let known = catalog().iter().any(|s| s.tool.name == name);
    // The two file tools are no bridge command: the CLI reads or plans the file first (#319).
    // Their arguments go through their own reader, with the same rules.
    if files::is_file_tool(name) {
        assert!(known, "a file tool is in the catalogue");
        match files::file_call(name, args) {
            Ok(files::FileCall::Export { path, .. } | files::FileCall::Import { path, .. }) => {
                assert!(path.is_none_or(|p| !p.trim().is_empty()));
            }
            Err(ArgsError::UnknownTool(_)) => panic!("a file tool was called unknown"),
            Err(ArgsError::Invalid(message)) => assert!(!message.is_empty()),
        }
        return;
    }
    match command_for(name, args) {
        Ok(command) => {
            assert!(known, "an unknown tool was accepted");
            let request = Request::new(1, ClientInfo::new("fuzz", None), command.clone());
            let line = encode_request(&request);
            assert_eq!(
                decode_request(&line).map(|r| r.command),
                Ok(command.clone())
            );
            match &command {
                Command::SnippetsList(p) => assert!(p.check().is_ok()),
                // The history tools: what the app checks again is already true (#317).
                Command::HistorySearch(p) => assert!(p.check().is_ok()),
                Command::HistoryGet { max_chars, .. } => {
                    assert!(clipcraft_bridge::history::check_max_chars(*max_chars).is_ok());
                }
                // The writes of #316: within the limits, and an update says what to change.
                Command::SnippetCreate(p) => assert!(p.check().is_ok()),
                Command::SnippetsCreate(p) => assert!(p.check().is_ok()),
                Command::SnippetUpdate(p) => assert!(p.check().is_ok()),
                Command::SnippetFromHistory(p) => assert!(p.check().is_ok()),
                Command::SnippetDelete(p) => assert!(p.check().is_ok()),
                // The clipboard tools of #318.
                Command::ClipboardCopy(p) => assert!(p.check().is_ok()),
                Command::QueueLoad(p) => assert!(p.check().is_ok()),
                Command::HistoryPin(p) => assert!(p.check().is_ok()),
                Command::SecretOpen(p) => assert!(p.check().is_ok()),
                _ => {}
            }
        }
        Err(ArgsError::UnknownTool(_)) => assert!(!known, "a known tool was called unknown"),
        Err(ArgsError::Invalid(message)) => {
            assert!(known);
            assert!(!message.is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    /// Every seed of the corpus, and a few inputs that are never in one.
    #[test]
    fn the_seed_corpus_passes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/tool_args");
        let mut seeds = 0;
        for entry in std::fs::read_dir(&dir).expect("the seed corpus") {
            let bytes = std::fs::read(entry.expect("a seed").path()).expect("a readable seed");
            super::tool_args(&bytes);
            seeds += 1;
        }
        assert!(seeds >= 24, "{seeds} seeds");
        super::tool_args(b"");
        super::tool_args(b"\n");
        super::tool_args(&[0xff; 64]);
        super::tool_args(b"status\n[]");
        super::tool_args(format!("snippet_get\n{{\"id\":{}}}", u128::MAX).as_bytes());
        super::tool_args(format!("snippet_update\n{{\"id\":{}}}", u128::MAX).as_bytes());
        let huge = "\u{1F511}".repeat(60_000);
        super::tool_args(
            format!("snippet_create\n{{\"title\":\"t\",\"content\":\"{huge}\"}}").as_bytes(),
        );
    }
}
