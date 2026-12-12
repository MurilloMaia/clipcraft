use super::*;
use crate::ai::SnippetItem;
use crate::files::{CleanupEntry, CleanupGroup};

fn client() -> ClientInfo {
    ClientInfo::new("tests", Some("1"))
}

fn every_command() -> Vec<Command> {
    vec![
        Command::Pause,
        Command::Resume,
        Command::SkipNext,
        Command::Status,
        Command::Show,
        Command::Clear { keep_pinned: true },
        Command::Copy {
            text: "line one\nline \"two\" \u{1F511}".into(),
            keep: Keep::Temporary,
        },
        Command::Shutdown,
        Command::AiPair {
            scopes: vec![Scope::Control, Scope::SnippetsRead],
            claim: "claim-123".into(),
        },
        Command::AiPairStatus {
            request: 4,
            claim: "claim-123".into(),
        },
        Command::AiGrants,
        Command::ClipboardCopy(ClipboardCopy {
            text: Some("line one\n\u{1F511}".into()),
            clip_id: None,
            keep: Some(crate::clipboard::KeepCopy::Temporary),
        }),
        Command::ClipboardCopy(ClipboardCopy {
            text: None,
            clip_id: Some(9),
            keep: None,
        }),
        Command::QueueLoad(QueueLoad {
            ids: vec![3, 4, 5],
            items: vec![],
        }),
        Command::QueueLoad(QueueLoad {
            ids: vec![],
            items: vec!["a".into(), "b \u{1F511}".into()],
        }),
        Command::HistoryPin(HistoryPin {
            id: 4,
            pinned: true,
            title: Some("Deploy".into()),
        }),
        Command::SecretOpen(SecretOpen {
            name: "Wi-Fi \u{1F511}".into(),
        }),
        Command::SnippetsList(ListParams {
            folder: Some("Work/Mail".into()),
            query: Some("refund \"approved\"".into()),
            limit: 50,
            cursor: Some("s20".into()),
        }),
        Command::SnippetsList(ListParams {
            folder: None,
            query: None,
            limit: 20,
            cursor: None,
        }),
        Command::SnippetGet { id: 7 },
        Command::SnippetRender {
            id: 7,
            answers: [("Name".to_string(), "Ana \u{1F511}".to_string())].into(),
        },
        Command::HistorySearch(HistorySearch {
            query: Some("select \"x\" \u{1F511}".into()),
            mode: Some(crate::history::HistoryMode::Pattern),
            since: Some("2026-12-01".into()),
            until: Some("2026-12-08T10:00:00Z".into()),
            source_app: Some("Terminal".into()),
            pinned: Some(true),
            limit: 20,
            cursor: Some("h20".into()),
        }),
        Command::HistorySearch(HistorySearch {
            query: None,
            mode: None,
            since: None,
            until: None,
            source_app: None,
            pinned: None,
            limit: 10,
            cursor: None,
        }),
        Command::HistoryGet {
            id: 7,
            max_chars: 4_000,
        },
        Command::HistoryRecent,
        Command::SnippetsExport(ExportParams {
            folder: Some("DevOps/K8s".into()),
        }),
        Command::SnippetsExport(ExportParams { folder: None }),
        Command::SnippetsExportAsk(ExportParams {
            folder: Some("DevOps".into()),
        }),
        Command::SnippetsImportAsk(ImportAskParams { dry_run: false }),
        Command::AiFileMode(FileModeNote {
            mode: crate::files::FileMode::Window,
            refused: Some(crate::files::RootRefusal::TooBroad),
        }),
        Command::AiFileMode(FileModeNote {
            mode: crate::files::FileMode::Flags,
            refused: None,
        }),
        Command::SnippetsImport(ImportParams {
            name: "snippets \u{1F511}.json".into(),
            text: "[{\"name\":\"A \\\"q\\\"\"}]\n".into(),
            dry_run: true,
        }),
        Command::CleanupPlan(CleanupParams {
            what: crate::files::CleanupWhat::UnusedSnippets,
            days: Some(30),
        }),
        Command::CleanupPlan(CleanupParams {
            what: crate::files::CleanupWhat::EmptyFolders,
            days: None,
        }),
        Command::HistoryDelete(DeleteParams { ids: vec![3, 4] }),
        Command::SnippetCreate(SnippetCreate {
            title: "Deploy \u{1F511}".into(),
            content: "kubectl rollout \"status\"\n".into(),
            folder: Some("DevOps/K8s".into()),
            description: Some("d".into()),
            lang: Some("sh".into()),
        }),
        Command::SnippetCreate(SnippetCreate {
            title: "T".into(),
            content: "c".into(),
            folder: None,
            description: None,
            lang: None,
        }),
        Command::SnippetsCreate(SnippetsCreate {
            items: vec![
                SnippetCreate {
                    title: "A \u{1F511}".into(),
                    content: "one\n".into(),
                    folder: Some("Prompts/Mail".into()),
                    description: None,
                    lang: Some("plain".into()),
                },
                SnippetCreate {
                    title: "B".into(),
                    content: "two".into(),
                    folder: None,
                    description: Some("d".into()),
                    lang: None,
                },
            ],
        }),
        Command::SnippetUpdate(SnippetUpdate {
            id: 9,
            title: None,
            content: Some("new".into()),
            description: Some(String::new()),
            lang: Some("plain".into()),
            folder: Some("A".into()),
        }),
        Command::SnippetFromHistory(SnippetFromHistory {
            clip_id: 12,
            folder: None,
            title: Some("From history".into()),
        }),
        Command::SnippetDelete(SnippetDelete {
            ids: vec![4, 5],
            folder: None,
        }),
        Command::SnippetDelete(SnippetDelete {
            ids: Vec::new(),
            folder: Some("DevOps/Old \u{1F511}".into()),
        }),
        Command::TestApprove {
            scopes: vec![Scope::Control, Scope::HistoryRead],
        },
        Command::TestConfirm { allow: false },
    ]
}

#[test]
fn every_command_survives_the_wire() {
    for (i, command) in every_command().into_iter().enumerate() {
        for credentials in [
            None,
            Some(Credentials {
                client_id: "c1".into(),
                token: "t".repeat(64),
            }),
        ] {
            let request = Request {
                id: i as u64,
                client: client(),
                credentials,
                command: command.clone(),
            };
            let line = encode_request(&request);
            assert!(!line.contains(&b'\n'), "a frame is one line");
            assert_eq!(decode_request(&line), Ok(request));
        }
    }
}

#[test]
fn every_reply_survives_the_wire() {
    let replies = [
        Reply::Done,
        Reply::State {
            saving: false,
            skip_next: true,
        },
        Reply::Status(Status {
            version: "1.2.3".into(),
            saving: true,
            skip_next: false,
            items: 5,
            pinned: 1,
            snippets: 40,
            kept_folders: 2,
            time_zone: "America/Sao_Paulo".into(),
            rules: vec!["CPF".into()],
            own_rules: 2,
        }),
        Reply::Cleared { removed: 9 },
        Reply::Copied {
            clipboard: true,
            saved: false,
        },
        Reply::Bye,
        Reply::Queued { items: 3 },
        Reply::Pinned {
            id: 4,
            pinned: true,
        },
        Reply::PairRequested { request: 3 },
        Reply::Pairing(PairStatus::approved("c1".into(), "tok".into())),
        Reply::Pairing(PairStatus::of(crate::ai::PairState::Pending)),
        Reply::Grants(GrantList {
            client: "Claude Code".into(),
            scopes: vec!["control".into(), "snippets:read".into()],
        }),
        Reply::Snippets(SnippetPage {
            items: vec![SnippetItem {
                id: 1,
                title: "Refund".into(),
                folder_id: 2,
                folder_path: "Support".into(),
                folder: vec!["Support".into()],
                description: String::new(),
                lang: Some("sh".into()),
                uses: 3,
                placeholders: vec!["Name".into()],
                preview: "Hi {ask:Name}".into(),
            }],
            next_cursor: Some("s1".into()),
            total: 9,
        }),
        Reply::Snippet(SnippetBody {
            id: 1,
            title: "Refund".into(),
            content: "Hi {ask:Name}".into(),
            description: String::new(),
            folder_path: "Support".into(),
            folder: vec!["Support".into()],
            lang: None,
            asks: vec!["Name".into()],
            has_hidden_characters: false,
            withheld: Vec::new(),
        }),
        Reply::Rendered(Rendered {
            text: "Hi Ana".into(),
            chars_after_cursor: Some(2),
            unfilled: vec!["clipboard".into()],
            has_hidden_characters: true,
        }),
        Reply::HistoryPage(HistoryPage {
            items: vec![crate::history::HistoryItem {
                id: 4,
                copied_at: "2026-12-08T10:00:00Z".into(),
                source_app: Some("Terminal".into()),
                source_app_reason: None,
                lang: None,
                pinned: true,
                pin_title: Some("Deploy".into()),
                chars: 12,
                preview: "kubectl \u{1F511}".into(),
            }],
            next_cursor: Some("h1".into()),
            total: 3,
            incomplete: true,
            time_zone: "America/Sao_Paulo".into(),
        }),
        Reply::HistoryItem(HistoryBody {
            id: 4,
            copied_at: "2026-12-08T10:00:00Z".into(),
            source_app: None,
            source_app_reason: Some("unknown".into()),
            lang: None,
            pinned: false,
            pin_title: None,
            chars: 9,
            text: "kubectl a".into(),
            truncated: true,
            has_hidden_characters: false,
            time_zone: "America/Sao_Paulo".into(),
        }),
        Reply::Exported(Exported {
            json: "[]\n".into(),
            snippets: 2,
            folders: 1,
            withheld: 1,
        }),
        Reply::FileWindow(WindowAnswer {
            saved: true,
            snippets: 2,
            folders: 1,
            withheld: 0,
        }),
        Reply::FileWindow(WindowAnswer::cancelled()),
        Reply::ImportPlan(ImportReport {
            applied: true,
            in_file: 3,
            add: 2,
            new_folders: 1,
            already_there: 1,
            look_secret: 0,
            history_left_out: 4,
            unusable: 0,
        }),
        Reply::Cleanup(CleanupReport {
            what: crate::files::CleanupWhat::DuplicateSnippets,
            groups: vec![CleanupGroup {
                entries: vec![CleanupEntry {
                    kind: crate::files::EntryKind::Snippet,
                    id: 5,
                    title: "Refund".into(),
                    folder_path: "Support".into(),
                    uses: 2,
                    age_days: 40,
                }],
                keep: Some(5),
            }],
            total: 1,
        }),
        Reply::Deleted(Deleted { deleted: 2 }),
        Reply::SnippetsDeleted(SnippetsDeleted {
            snippets: 3,
            folders: 1,
        }),
        Reply::Saved(Saved {
            id: 7,
            folder_id: 2,
            folder_path: "DevOps/K8s".into(),
            folder: vec!["DevOps".into(), "K8s".into()],
            created_folders: 1,
        }),
        Reply::SnippetsSaved(SnippetsSaved {
            items: vec![Saved {
                id: 8,
                folder_id: 2,
                folder_path: "DevOps".into(),
                folder: vec!["DevOps".into()],
                created_folders: 0,
            }],
            created_folders: 0,
        }),
        Reply::Approved { count: 1 },
    ];
    for reply in replies {
        let ok = Response::ok(3, reply);
        assert_eq!(decode_response(&encode_response(&ok)).ok(), Some(ok));
    }
    let err = Response::error(None, ErrorCode::TooLarge, "long");
    assert_eq!(decode_response(&encode_response(&err)).ok(), Some(err));
}

#[test]
fn the_wire_looks_as_documented() {
    let line = encode_request(&Request::new(
        7,
        ClientInfo::new("clipcraft-cli", Some("0.13.0")),
        Command::Clear { keep_pinned: true },
    ));
    assert_eq!(
        String::from_utf8_lossy(&line),
        r#"{"v":1,"id":7,"client":{"name":"clipcraft-cli","version":"0.13.0"},"method":"clear","params":{"keep_pinned":true}}"#
    );
    let line = encode_response(&Response::ok(7, Reply::Cleared { removed: 12 }));
    assert_eq!(
        String::from_utf8_lossy(&line),
        r#"{"v":1,"id":7,"ok":true,"result":{"kind":"cleared","removed":12}}"#
    );
}

fn code_of(line: &str) -> (Option<u64>, ErrorCode) {
    let e = decode_request(line.as_bytes()).expect_err("must be refused");
    (e.id, e.code)
}

#[test]
fn what_is_wrong_is_told_with_the_id_when_there_is_one() {
    use ErrorCode::*;
    let c = r#""client":{"name":"t"}"#;
    assert_eq!(code_of("not json"), (None, BadRequest));
    assert_eq!(code_of("[1]"), (None, BadRequest));
    assert_eq!(
        code_of(&format!(r#"{{"v":1,{c},"method":"pause"}}"#)),
        (None, BadRequest)
    );
    assert_eq!(
        code_of(&format!(r#"{{"v":1,"id":-1,{c},"method":"pause"}}"#)),
        (None, BadRequest)
    );
    assert_eq!(
        code_of(&format!(r#"{{"id":4,{c},"method":"pause"}}"#)),
        (Some(4), BadRequest)
    );
    assert_eq!(
        code_of(&format!(r#"{{"v":2,"id":4,{c},"method":"pause"}}"#)),
        (Some(4), UnsupportedVersion)
    );
    assert_eq!(
        code_of(r#"{"v":1,"id":4,"method":"pause"}"#),
        (Some(4), BadRequest)
    );
    assert_eq!(
        code_of(r#"{"v":1,"id":4,"client":{"name":""},"method":"pause"}"#),
        (Some(4), BadRequest)
    );
    assert_eq!(
        code_of(r#"{"v":1,"id":4,"client":{"name":"a\nb"},"method":"pause"}"#),
        (Some(4), BadRequest)
    );
    assert_eq!(
        code_of(&format!(r#"{{"v":1,"id":4,{c}}}"#)),
        (Some(4), BadRequest)
    );
    assert_eq!(
        code_of(&format!(r#"{{"v":1,"id":4,{c},"method":"history"}}"#)),
        (Some(4), UnknownMethod)
    );
}

#[test]
fn parameters_are_strict() {
    use ErrorCode::*;
    let c = r#""client":{"name":"t"}"#;
    let with = |method: &str, params: &str| {
        code_of(&format!(
            r#"{{"v":1,"id":1,{c},"method":"{method}","params":{params}}}"#
        ))
    };
    // A method with no parameters takes none.
    assert_eq!(with("pause", r#"{"x":1}"#), (Some(1), BadRequest));
    assert_eq!(with("status", "5"), (Some(1), BadRequest));
    // Missing, unknown, mistyped.
    assert_eq!(with("clear", "{}"), (Some(1), BadRequest));
    assert_eq!(
        with("clear", r#"{"keep_pinned":"yes"}"#),
        (Some(1), BadRequest)
    );
    assert_eq!(
        with("clear", r#"{"keep_pinned":true,"all":true}"#),
        (Some(1), BadRequest)
    );
    assert_eq!(with("copy", r#"{"text":"x"}"#), (Some(1), BadRequest));
    assert_eq!(
        with("copy", r#"{"text":"x","keep":"history"}"#),
        (Some(1), BadRequest)
    );
    // No `params` at all is fine for a method without any, and not for one with.
    assert!(decode_request(format!(r#"{{"v":1,"id":1,{c},"method":"pause"}}"#).as_bytes()).is_ok());
    assert!(
        decode_request(
            format!(r#"{{"v":1,"id":1,{c},"method":"pause","params":null}}"#).as_bytes()
        )
        .is_ok()
    );
    assert_eq!(
        code_of(&format!(r#"{{"v":1,"id":1,{c},"method":"clear"}}"#)),
        (Some(1), BadRequest)
    );
}

#[test]
fn a_text_over_the_limit_is_too_large_and_one_at_it_is_not() {
    let line = |n: usize| {
        encode_request(&Request::new(
            1,
            client(),
            Command::Copy {
                text: "a".repeat(n),
                keep: Keep::Temporary,
            },
        ))
    };
    assert!(decode_request(&line(MAX_TEXT_BYTES)).is_ok());
    let e = decode_request(&line(MAX_TEXT_BYTES + 1)).expect_err("too long");
    assert_eq!((e.id, e.code), (Some(1), ErrorCode::TooLarge));
}

#[test]
fn fields_a_later_version_adds_are_ignored_at_the_top_level() {
    let line = r#"{"v":1,"id":2,"client":{"name":"t","extra":1},"method":"pause","later":true}"#;
    assert_eq!(
        decode_request(line.as_bytes()).map(|r| r.command),
        Ok(Command::Pause)
    );
}

#[test]
fn a_response_needs_its_result_or_its_error() {
    assert!(decode_response(br#"{"v":1,"id":1,"ok":true}"#).is_err());
    assert!(decode_response(br#"{"v":1,"id":1,"ok":false}"#).is_err());
    let r = decode_response(
        br#"{"v":1,"id":1,"ok":false,"error":{"code":"from_the_future","message":"m"}}"#,
    );
    assert_eq!(
        r.ok().map(|r| r.outcome.map_err(|e| e.code)),
        Some(Err(ErrorCode::Other))
    );
}

#[test]
fn each_command_names_what_it_needs() {
    for c in every_command() {
        let want = match c {
            Command::Copy { .. }
            | Command::ClipboardCopy(_)
            | Command::QueueLoad(_)
            | Command::SecretOpen(_) => Some(Scope::ClipboardWrite),
            Command::SnippetsList(_)
            | Command::SnippetGet { .. }
            | Command::SnippetRender { .. } => Some(Scope::SnippetsRead),
            Command::HistorySearch(_) | Command::HistoryGet { .. } | Command::HistoryRecent => {
                Some(Scope::HistoryRead)
            }
            Command::SnippetCreate(_)
            | Command::SnippetsCreate(_)
            | Command::SnippetUpdate(_)
            | Command::SnippetFromHistory(_)
            | Command::SnippetDelete(_)
            | Command::SnippetsImport(_)
            | Command::SnippetsImportAsk(_) => Some(Scope::SnippetsWrite),
            Command::SnippetsExport(_)
            | Command::SnippetsExportAsk(_)
            | Command::CleanupPlan(_) => Some(Scope::SnippetsRead),
            Command::HistoryDelete(_) | Command::HistoryPin(_) => Some(Scope::HistoryWrite),
            Command::AiPair { .. }
            | Command::AiPairStatus { .. }
            | Command::AiGrants
            | Command::AiFileMode(_)
            | Command::TestApprove { .. }
            | Command::TestConfirm { .. } => None,
            _ => Some(Scope::Control),
        };
        assert_eq!(c.scope(), want, "{}", c.method());
        // A second scope: whatever names a history item, and the file tools.
        let also = match &c {
            Command::SnippetFromHistory(_) | Command::HistoryDelete(_) | Command::HistoryPin(_) => {
                Some(Scope::HistoryRead)
            }
            // Naming a history item by its id needs `history:read`; a text does not.
            Command::ClipboardCopy(p) => p.clip_id.map(|_| Scope::HistoryRead),
            Command::QueueLoad(p) => (!p.ids.is_empty()).then_some(Scope::HistoryRead),
            Command::SnippetsExport(_)
            | Command::SnippetsImport(_)
            | Command::SnippetsExportAsk(_)
            | Command::SnippetsImportAsk(_) => Some(Scope::Files),
            _ => None,
        };
        assert_eq!(c.also_needs(), also, "{}", c.method());
    }
    assert_eq!(Scope::Control.name(), "control");
    assert_eq!(Scope::ClipboardWrite.name(), "clipboard:write");
    for s in Scope::ALL {
        assert_eq!(Scope::from_name(s.name()), Some(s));
    }
    assert_eq!(Scope::from_name("history:write"), Some(Scope::HistoryWrite));
    assert_eq!(Scope::from_name("files"), Some(Scope::Files));
    assert_eq!(Scope::from_name("later:scope"), None);
}

fn params_error(method: &str, params: &str) -> (Option<u64>, ErrorCode) {
    code_of(&format!(
        r#"{{"v":1,"id":1,"client":{{"name":"t"}},"method":"{method}","params":{params}}}"#
    ))
}

/// #358: the file window's commands carry no path either: the person picks the file in the
/// system's window, so a request that names one is not a request, and no answer holds one.
#[test]
fn the_file_window_requests_take_no_path() {
    use ErrorCode::*;
    let bad = (Some(1), BadRequest);
    for params in [
        r#"{"path":"/etc/passwd"}"#,
        r#"{"folder":"A","path":"/tmp/x.json"}"#,
    ] {
        assert_eq!(params_error("snippets_export_ask", params), bad, "{params}");
    }
    for params in [
        r#"{"dry_run":true,"path":"/x"}"#,
        r#"{"path":"/x"}"#,
        "{}",
        r#"{"dry_run":1}"#,
    ] {
        assert_eq!(params_error("snippets_import_ask", params), bad, "{params}");
    }
    // The note about a tool's files says a reason, not a folder.
    assert_eq!(
        params_error(
            "ai_file_mode",
            r#"{"mode":"roots","refused":"too_broad","path":"/"}"#
        ),
        bad
    );
    let answer = serde_json::to_string(&Reply::FileWindow(WindowAnswer {
        saved: true,
        snippets: 1,
        folders: 1,
        withheld: 0,
    }))
    .unwrap_or_default();
    assert!(!answer.contains("path"), "{answer}");
}

/// #319: the app never takes a path from an AI tool (the MCP process holds the roots and
/// does the file work), so a request that names one is not a request.
#[test]
fn the_file_and_tidy_up_requests_take_no_path_and_keep_their_limits() {
    use ErrorCode::*;
    let bad = (Some(1), BadRequest);
    for params in [
        r#"{"path":"/etc/passwd"}"#,
        r#"{"folder":"A","path":"/tmp/x.json"}"#,
        r#"{"file":"x.json"}"#,
    ] {
        assert_eq!(params_error("snippets_export", params), bad, "{params}");
    }
    for params in [
        r#"{"name":"a.json","text":"[]"}"#,
        r#"{"name":"a.json","text":"[]","dry_run":true,"path":"/x"}"#,
        r#"{"path":"/x","text":"[]","dry_run":true}"#,
        r#"{"name":"","text":"[]","dry_run":true}"#,
        r#"{"name":"a.json","text":"","dry_run":true}"#,
        r#"{"name":"a.json","text":"[]","dry_run":"yes"}"#,
    ] {
        assert_eq!(params_error("snippets_import", params), bad, "{params}");
    }
    let huge = "x".repeat(crate::files::MAX_FILE_BYTES + 1);
    assert_eq!(
        params_error(
            "snippets_import",
            &format!(r#"{{"name":"a.json","text":"{huge}","dry_run":true}}"#)
        ),
        bad
    );
    for params in [
        r"{}",
        r#"{"what":"everything"}"#,
        r#"{"what":"empty_folders","days":5}"#,
        r#"{"what":"unused_snippets","days":0}"#,
        r#"{"what":"unused_snippets","days":99999}"#,
    ] {
        assert_eq!(params_error("cleanup_plan", params), bad, "{params}");
    }
    let ids21 = format!("[{}]", vec!["1"; 21].join(","));
    for params in [
        r"{}",
        r#"{"ids":[]}"#,
        r#"{"ids":["1"]}"#,
        r#"{"ids":[1],"all":true}"#,
        &format!(r#"{{"ids":{ids21}}}"#),
    ] {
        assert_eq!(params_error("history_delete", params), bad, "{params}");
    }
    // `snippet_delete` names ids or a folder, never both and never nothing.
    let ids51 = format!("[{}]", vec!["1"; 51].join(","));
    for params in [
        r"{}",
        r#"{"ids":[]}"#,
        r#"{"folder":" "}"#,
        r#"{"ids":["1"]}"#,
        r#"{"ids":[1],"folder":"A"}"#,
        r#"{"ids":[1],"all":true}"#,
        &format!(r#"{{"ids":{ids51}}}"#),
    ] {
        assert_eq!(params_error("snippet_delete", params), bad, "{params}");
    }
    for (method, params) in [
        ("snippet_delete", r#"{"ids":[1,2]}"#),
        ("snippet_delete", r#"{"folder":"A/B"}"#),
        ("snippets_export", r"{}"),
        ("snippets_export", r#"{"folder":"A/B"}"#),
        (
            "snippets_import",
            r#"{"name":"a.json","text":"[]","dry_run":false}"#,
        ),
        ("cleanup_plan", r#"{"what":"unused_snippets","days":30}"#),
        ("history_delete", r#"{"ids":[1,2]}"#),
    ] {
        let line = format!(
            r#"{{"v":1,"id":1,"client":{{"name":"t"}},"method":"{method}","params":{params}}}"#
        );
        assert!(decode_request(line.as_bytes()).is_ok(), "{method} {params}");
    }
}

#[test]
fn the_mcp_parameters_are_strict_too() {
    use ErrorCode::*;
    let bad = (Some(1), BadRequest);
    // Pairing: a claim code and known scopes only.
    assert_eq!(params_error("ai_pair", r#"{"scopes":["control"]}"#), bad);
    assert_eq!(
        params_error("ai_pair", r#"{"scopes":["root"],"claim":"c"}"#),
        bad
    );
    assert_eq!(
        params_error("ai_pair", r#"{"scopes":[],"claim":"has space"}"#),
        bad
    );
    assert_eq!(
        params_error("ai_pair", r#"{"scopes":[],"claim":"c","x":1}"#),
        bad
    );
    assert_eq!(params_error("ai_pair_status", r#"{"request":1}"#), bad);
    assert_eq!(params_error("ai_grants", r#"{"x":1}"#), bad);
    // A list: limits, unknown names, a wrong type.
    assert_eq!(params_error("snippets_list", r#"{"limit":0}"#), bad);
    assert_eq!(params_error("snippets_list", r#"{"limit":51}"#), bad);
    assert_eq!(params_error("snippets_list", r#"{"limit":"5"}"#), bad);
    assert_eq!(params_error("snippets_list", r#"{"all":true}"#), bad);
    assert_eq!(params_error("snippet_get", r#"{"id":"1"}"#), bad);
    assert_eq!(params_error("snippet_get", r#"{"id":1,"x":1}"#), bad);
    assert_eq!(
        params_error("snippet_render", r#"{"id":1,"answers":{"a":1}}"#),
        bad
    );
    assert_eq!(params_error("test_approve", r#"{"scopes":["x"]}"#), bad);
    // Writes: the fields are required where they are, limited, and nothing else is taken.
    assert_eq!(params_error("snippet_create", r#"{"title":"t"}"#), bad);
    assert_eq!(
        params_error("snippet_create", r#"{"title":"","content":"c"}"#),
        bad
    );
    assert_eq!(
        params_error("snippet_create", r#"{"title":"t","content":"c","id":1}"#),
        bad
    );
    // `snippets_create`: a list of 1 to 50 items, each as `snippet_create` wants it.
    let item = r#"{"title":"t","content":"c"}"#;
    let items51 = format!("[{}]", vec![item; 51].join(","));
    for params in [
        r"{}",
        r#"{"items":[]}"#,
        r#"{"items":[{"title":"t"}]}"#,
        r#"{"items":[{"title":"","content":"c"}]}"#,
        r#"{"items":[{"title":"t","content":"c","id":1}]}"#,
        r#"{"items":[{"title":"t","content":"c"}],"all":true}"#,
        &format!(r#"{{"items":{items51}}}"#),
    ] {
        assert_eq!(params_error("snippets_create", params), bad, "{params}");
    }
    assert_eq!(params_error("snippet_update", r#"{"id":1}"#), bad);
    assert_eq!(params_error("snippet_update", r#"{"title":"t"}"#), bad);
    assert_eq!(
        params_error("snippet_update", r#"{"id":1,"hotkey":"Ctrl+A"}"#),
        bad
    );
    assert_eq!(params_error("snippet_from_history", r#"{"id":1}"#), bad);
    assert_eq!(params_error("test_confirm", "{}"), bad);
    // And what is right reads: `limit` and `answers` may be left out.
    let ok = |method: &str, params: &str| {
        decode_request(
            format!(
                r#"{{"v":1,"id":1,"client":{{"name":"t"}},"method":"{method}","params":{params}}}"#
            )
            .as_bytes(),
        )
        .map(|r| r.command)
    };
    assert_eq!(
        ok("snippets_list", "{}"),
        Ok(Command::SnippetsList(ListParams {
            folder: None,
            query: None,
            limit: crate::ai::DEFAULT_LIST_LIMIT,
            cursor: None
        }))
    );
    assert_eq!(
        ok("snippet_render", r#"{"id":3}"#),
        Ok(Command::SnippetRender {
            id: 3,
            answers: Answers::new()
        })
    );
    // Scopes come back each once, in the order of Settings.
    assert_eq!(
        ok(
            "test_approve",
            r#"{"scopes":["snippets:read","control","control"]}"#
        ),
        Ok(Command::TestApprove {
            scopes: vec![Scope::Control, Scope::SnippetsRead]
        })
    );
}

#[test]
fn credentials_must_be_whole_and_plain() {
    let line = |auth: &str| {
        format!(r#"{{"v":1,"id":3,"client":{{"name":"t"}},"auth":{auth},"method":"ai_grants"}}"#)
    };
    let got = decode_request(line(r#"{"client_id":"c1","token":"abc"}"#).as_bytes()).unwrap();
    assert_eq!(
        got.credentials,
        Some(Credentials {
            client_id: "c1".into(),
            token: "abc".into()
        })
    );
    for bad in [
        r#"{"client_id":"c1"}"#,
        r#"{"client_id":"c1","token":""}"#,
        r#"{"client_id":"c 1","token":"x"}"#,
        r#""just a string""#,
    ] {
        assert_eq!(
            decode_request(line(bad).as_bytes()).map_err(|e| (e.id, e.code)),
            Err((Some(3), ErrorCode::BadRequest)),
            "{bad}"
        );
    }
    // `null` is no credentials at all.
    let none = decode_request(line("null").as_bytes()).unwrap();
    assert_eq!(none.credentials, None);
}

/// A request is read into its own types and never into a general JSON tree first: a big
/// line of nothing but numbers in a field nobody reads is skipped as text.
#[test]
fn a_large_request_is_read_without_building_a_tree() {
    let filler = format!("[{}]", "1,".repeat(2_000_000) + "1");
    let line =
        format!(r#"{{"v":1,"id":9,"client":{{"name":"t"}},"method":"pause","filler":{filler}}}"#);
    assert_eq!(
        decode_request(line.as_bytes()).map(|r| r.command),
        Ok(Command::Pause)
    );
    // Too deep to be read at all: refused, not a stack overflow.
    let deep = format!(
        r#"{{"v":1,"id":9,"client":{{"name":"t"}},"method":"pause","params":{}{}}}"#,
        "[".repeat(5000),
        "]".repeat(5000)
    );
    assert!(decode_request(deep.as_bytes()).is_err());
}
