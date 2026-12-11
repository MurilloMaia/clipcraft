use super::*;
use clipcraft_bridge::protocol::Status;

fn status() -> Status {
    Status {
        version: "1.2.3".into(),
        saving: false,
        skip_next: true,
        items: 12,
        pinned: 2,
        snippets: 40,
        kept_folders: 0,
        time_zone: "America/Sao_Paulo".into(),
        rules: Vec::new(),
        own_rules: 0,
    }
}

#[test]
fn each_task_sends_the_command_it_names() {
    assert_eq!(command(Task::Pause, None), Command::Pause);
    assert_eq!(
        command(Task::Clear, None),
        Command::Clear { keep_pinned: true }
    );
    assert_eq!(
        command(Task::CopyTemporary, Some("s".into())),
        Command::Copy {
            text: "s".into(),
            keep: Keep::Temporary
        }
    );
    assert_eq!(command(Task::Status { json: true }, None), Command::Status);
}

#[test]
fn the_output_says_what_happened_and_never_the_text() {
    let line = |task, reply: Reply| render(task, &reply).expect("an answer to the task");
    assert_eq!(
        line(
            Task::Pause,
            Reply::State {
                saving: false,
                skip_next: false
            }
        ),
        "Saving is paused."
    );
    assert_eq!(
        line(
            Task::Resume,
            Reply::State {
                saving: true,
                skip_next: false
            }
        ),
        "Saving is on."
    );
    let text = line(Task::Status { json: false }, Reply::Status(status()));
    assert!(
        text.contains("saving: paused") && text.contains("items: 12"),
        "{text}"
    );
    let json = line(Task::Status { json: true }, Reply::Status(status()));
    assert!(
        json.starts_with('{') && json.contains(r#""items":12"#),
        "{json}"
    );
    assert!(line(Task::Clear, Reply::Cleared { removed: 3 }).contains("3 item(s)"));
    assert!(
        line(
            Task::CopyTemporary,
            Reply::Copied {
                clipboard: true,
                saved: false
            }
        )
        .contains("did not keep it")
    );
}

#[test]
fn an_answer_that_is_not_for_the_task_is_not_trusted() {
    assert_eq!(render(Task::Show, &Reply::Cleared { removed: 1 }), None);
    // "Pause" must not claim success when the app says saving is on.
    assert_eq!(
        render(
            Task::SkipNext,
            &Reply::State {
                saving: true,
                skip_next: false
            }
        ),
        None
    );
}

#[test]
fn the_text_of_a_copy_loses_one_trailing_newline_and_nothing_else() {
    let read = |b: &[u8]| read_text(b).ok();
    assert_eq!(read(b"secret\n").as_deref(), Some("secret"));
    assert_eq!(read(b"secret\r\n").as_deref(), Some("secret"));
    assert_eq!(read(b"  two\n\n").as_deref(), Some("  two\n"));
    assert_eq!(read(b"a b").as_deref(), Some("a b"));
    assert!(read_text(&b"\n"[..]).is_err());
    assert!(read_text(&b""[..]).is_err());
    assert!(read_text(&[0xff, 0xfe][..]).is_err());
    let long = vec![b'a'; MAX_TEXT_BYTES + 1];
    assert!(read_text(&long[..]).is_err());
    assert!(read_text(&long[..MAX_TEXT_BYTES]).is_ok());
}
