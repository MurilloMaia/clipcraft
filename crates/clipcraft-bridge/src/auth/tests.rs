use super::*;
use crate::protocol::Keep;

#[test]
fn the_local_user_may_run_every_command_but_a_shutdown_outside_a_test_run() {
    let client = ClientInfo::new("t", None);
    let caller = Caller {
        client: &client,
        credentials: None,
        transport: Transport::LocalSocket,
    };
    let commands = [
        Command::Pause,
        Command::Resume,
        Command::SkipNext,
        Command::Status,
        Command::Show,
        Command::Clear { keep_pinned: true },
        Command::Copy {
            text: "x".into(),
            keep: Keep::Temporary,
        },
    ];
    for headless in [false, true] {
        let auth = LocalUser { headless };
        for c in &commands {
            assert_eq!(
                auth.authorize(&caller, c),
                Decision::Allow,
                "{}",
                c.method()
            );
        }
    }
    assert!(matches!(
        LocalUser { headless: false }.authorize(&caller, &Command::Shutdown),
        Decision::Deny(_)
    ));
    // What belongs to a paired AI tool is not the local user's, headless or not.
    for c in [
        Command::AiGrants,
        Command::SnippetGet { id: 1 },
        Command::HistoryRecent,
        Command::HistoryGet {
            id: 1,
            max_chars: 10,
        },
        Command::TestApprove { scopes: vec![] },
        Command::TestConfirm { allow: true },
        Command::SnippetsExport(crate::files::ExportParams { folder: None }),
        Command::HistoryDelete(crate::files::DeleteParams { ids: vec![1] }),
        Command::SnippetDelete(crate::write::SnippetDelete {
            ids: vec![1],
            folder: None,
        }),
        Command::SecretOpen(crate::clipboard::SecretOpen { name: "n".into() }),
        Command::HistoryPin(crate::clipboard::HistoryPin {
            id: 1,
            pinned: true,
            title: None,
        }),
        Command::QueueLoad(crate::clipboard::QueueLoad {
            ids: vec![1, 2],
            items: vec![],
        }),
        Command::ClipboardCopy(crate::clipboard::ClipboardCopy {
            text: Some("x".into()),
            clip_id: None,
            keep: None,
        }),
        Command::SnippetCreate(crate::write::SnippetCreate {
            title: "t".into(),
            content: "c".into(),
            folder: None,
            description: None,
            lang: None,
        }),
        Command::SnippetsCreate(crate::write::SnippetsCreate { items: Vec::new() }),
    ] {
        assert!(matches!(
            LocalUser { headless: true }.authorize(&caller, &c),
            Decision::Deny(_)
        ));
    }
    assert_eq!(
        LocalUser { headless: true }.authorize(&caller, &Command::Shutdown),
        Decision::Allow
    );
}
