use super::*;
use crate::auth::LocalUser;
use crate::protocol::{ClientInfo, Keep, Request, decode_response, encode_request};
use std::sync::Mutex;

/// Records what ran and answers `Done`.
#[derive(Default)]
pub(crate) struct Recorder(pub(crate) Mutex<Vec<(String, Command)>>);

impl Executor for Recorder {
    fn execute(&self, caller: &Caller<'_>, command: Command) -> Result<Reply, ErrorBody> {
        if let Ok(mut seen) = self.0.lock() {
            seen.push((caller.client.name.clone(), command));
        }
        Ok(Reply::Done)
    }
}

/// A stream that reads from a script and keeps what is written.
pub(crate) struct Pipe {
    input: io::Cursor<Vec<u8>>,
    pub(crate) output: Vec<u8>,
}

impl Pipe {
    pub(crate) fn new(input: Vec<u8>) -> Self {
        Self {
            input: io::Cursor::new(input),
            output: Vec::new(),
        }
    }
}

impl Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.input.read(buf)
    }
}

impl Write for Pipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.output.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn line(id: u64, command: Command) -> Vec<u8> {
    let mut l = encode_request(&Request::new(id, ClientInfo::new("t", None), command));
    l.push(b'\n');
    l
}

fn responses(out: &[u8]) -> Vec<Response> {
    out.split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| decode_response(l).expect("a response"))
        .collect()
}

#[test]
fn requests_are_answered_in_order_with_their_ids() {
    let mut input = line(1, Command::Pause);
    input.extend(line(2, Command::Status));
    input.extend(b"\n"); // a blank line is skipped
    input.extend(line(3, Command::Resume));
    let exec = Recorder::default();
    let mut pipe = Pipe::new(input);
    serve_connection(
        &mut pipe,
        &LocalUser::default(),
        &exec,
        Transport::LocalSocket,
    )
    .unwrap();
    let got = responses(&pipe.output);
    assert_eq!(
        got.iter().map(|r| r.id).collect::<Vec<_>>(),
        [Some(1), Some(2), Some(3)]
    );
    assert!(got.iter().all(|r| r.outcome == Ok(Reply::Done)));
    let ran: Vec<Command> = exec
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|(_, c)| c.clone())
        .collect();
    assert_eq!(ran, [Command::Pause, Command::Status, Command::Resume]);
}

#[test]
fn a_broken_request_is_answered_and_the_next_one_still_runs() {
    let mut input = b"{broken\n".to_vec();
    input.extend(line(5, Command::Show));
    let exec = Recorder::default();
    let mut pipe = Pipe::new(input);
    serve_connection(
        &mut pipe,
        &LocalUser::default(),
        &exec,
        Transport::LocalSocket,
    )
    .unwrap();
    let got = responses(&pipe.output);
    assert_eq!(got.len(), 2);
    assert_eq!(
        got[0].outcome.as_ref().map_err(|e| e.code),
        Err(ErrorCode::BadRequest)
    );
    assert_eq!(got[1].id, Some(5));
    assert_eq!(exec.0.lock().unwrap().len(), 1);
}

#[test]
fn a_denied_command_never_reaches_the_executor() {
    let exec = Recorder::default();
    let mut pipe = Pipe::new(line(9, Command::Shutdown));
    serve_connection(
        &mut pipe,
        &LocalUser { headless: false },
        &exec,
        Transport::LocalSocket,
    )
    .unwrap();
    let got = responses(&pipe.output);
    assert_eq!(got[0].id, Some(9));
    assert_eq!(
        got[0].outcome.as_ref().map_err(|e| e.code),
        Err(ErrorCode::Denied)
    );
    assert!(exec.0.lock().unwrap().is_empty());
}

/// The point of the single authorization point: any `Authorizer` decides, per client and per
/// command, before anything runs.
#[test]
fn another_authorizer_can_decide_per_client_and_scope() {
    struct OnlyControl;
    impl Authorizer for OnlyControl {
        fn authorize(&self, caller: &Caller<'_>, command: &Command) -> Decision {
            if caller.client.name == "t" && command.scope() == Some(crate::protocol::Scope::Control)
            {
                Decision::Allow
            } else {
                Decision::Deny(format!(
                    "no `{}` grant",
                    command.scope().map_or("", |s| s.name())
                ))
            }
        }
    }
    let exec = Recorder::default();
    let copy = Command::Copy {
        text: "x".into(),
        keep: Keep::Temporary,
    };
    let mut input = line(1, Command::Pause);
    input.extend(line(2, copy));
    let mut pipe = Pipe::new(input);
    serve_connection(&mut pipe, &OnlyControl, &exec, Transport::LocalSocket).unwrap();
    let got = responses(&pipe.output);
    assert!(got[0].outcome.is_ok());
    assert_eq!(
        got[1].outcome.as_ref().map_err(|e| e.message.as_str()),
        Err("no `clipboard:write` grant")
    );
    assert_eq!(exec.0.lock().unwrap().len(), 1);
}

/// One byte per read, a pause between them: a caller that never finishes its request.
struct Drip {
    bytes: Vec<u8>,
    at: usize,
}

impl Read for Drip {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.bytes.len() || buf.is_empty() {
            return Ok(0);
        }
        std::thread::sleep(Duration::from_millis(15));
        buf[0] = self.bytes[self.at];
        self.at += 1;
        Ok(1)
    }
}

impl Write for Drip {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_caller_that_sends_a_byte_at_a_time_loses_the_connection_at_the_deadline() {
    let mut bytes = line(1, Command::Pause);
    // Long enough that, at 15 ms a byte, it can never be whole inside the budget.
    bytes.splice(
        1..1,
        br#""pad":"............................................................","#
            .iter()
            .copied(),
    );
    let exec = Recorder::default();
    let started = Instant::now();
    let ended = serve_connection_within(
        Drip { bytes, at: 0 },
        &LocalUser::default(),
        &exec,
        Transport::LocalSocket,
        Duration::from_millis(120),
    );
    assert!(
        matches!(&ended, Err(e) if e.kind() == io::ErrorKind::TimedOut),
        "{ended:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(exec.0.lock().unwrap().is_empty(), "nothing half-read ran");
}

#[test]
fn a_message_over_the_limit_is_refused_and_ends_the_connection() {
    let mut input = vec![b'a'; MAX_FRAME_BYTES + 10];
    input.push(b'\n');
    input.extend(line(1, Command::Pause));
    let exec = Recorder::default();
    let mut pipe = Pipe::new(input);
    serve_connection(
        &mut pipe,
        &LocalUser::default(),
        &exec,
        Transport::LocalSocket,
    )
    .unwrap();
    let got = responses(&pipe.output);
    assert_eq!(got.len(), 1);
    assert_eq!(
        got[0].outcome.as_ref().map_err(|e| e.code),
        Err(ErrorCode::TooLarge)
    );
    assert!(exec.0.lock().unwrap().is_empty());
}
