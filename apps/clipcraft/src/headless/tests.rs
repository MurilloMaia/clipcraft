use super::*;
use clipcraft_bridge::auth::Transport;
use clipcraft_bridge::protocol::{ClientInfo, ErrorCode};

fn exec() -> HeadlessExecutor {
    HeadlessExecutor {
        store: Arc::new(Mutex::new(Store::empty(None))),
        done: Arc::new(AtomicBool::new(false)),
    }
}

fn run_command(e: &HeadlessExecutor, c: Command) -> Result<Reply, ErrorBody> {
    let client = ClientInfo::new("t", None);
    e.execute(
        &Caller {
            client: &client,
            credentials: None,
            transport: Transport::LocalSocket,
        },
        c,
    )
}

#[test]
fn the_commands_work_on_the_store_alone() {
    let e = exec();
    assert_eq!(run_command(&e, Command::Show), Ok(Reply::Done));
    assert_eq!(
        run_command(&e, Command::Pause),
        Ok(Reply::State {
            saving: false,
            skip_next: false
        })
    );
    // Paused: the copy is not kept, and it never reaches a clipboard.
    let copy = Command::Copy {
        text: "token".into(),
        keep: Keep::Temporary,
    };
    assert_eq!(
        run_command(&e, copy.clone()),
        Ok(Reply::Copied {
            clipboard: false,
            saved: false
        })
    );
    run_command(&e, Command::Resume).unwrap();
    assert_eq!(
        run_command(&e, copy),
        Ok(Reply::Copied {
            clipboard: false,
            saved: true
        })
    );
    assert_eq!(
        run_command(&e, Command::Clear { keep_pinned: false }).map_err(|x| x.code),
        Err(ErrorCode::Unsupported)
    );
    assert!(!e.done.load(Ordering::SeqCst));
    assert_eq!(run_command(&e, Command::Shutdown), Ok(Reply::Bye));
    assert!(e.done.load(Ordering::SeqCst));
}
