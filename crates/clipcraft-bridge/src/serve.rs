//! The server side of a connection: read a request, authorize it, run it, write the response.
//! Generic over the stream and the two decisions ([`Authorizer`], [`Executor`]), so the app
//! brings its own and the tests bring theirs.

use crate::auth::{Authorizer, Caller, Decision, Transport};
use crate::frame::{FrameError, MAX_FRAME_BYTES, read_frame_within, write_frame};
use crate::protocol::{
    Command, ErrorBody, ErrorCode, Reply, Response, decode_request, encode_response,
};
use std::io::{self, BufReader, Read, Write};
use std::time::{Duration, Instant};

/// How long a caller has to send one whole request, from the moment the server starts waiting
/// for it. One deadline for the line, not a time-out that starts again with every byte.
pub const REQUEST_BUDGET: Duration = Duration::from_secs(30);

/// Does what an authorized command asks. Runs on the connection's own thread, so it may wait
/// (for the window, for the person) but must say so with `busy` instead of waiting forever.
pub trait Executor: Send + Sync {
    fn execute(&self, caller: &Caller<'_>, command: Command) -> Result<Reply, ErrorBody>;
}

/// One request line in, the response out: decode, authorize, execute. Never panics on any bytes.
pub fn respond(
    auth: &dyn Authorizer,
    exec: &dyn Executor,
    transport: Transport,
    line: &[u8],
) -> Response {
    let request = match decode_request(line) {
        Ok(r) => r,
        Err(e) => return e.into_response(),
    };
    let caller = Caller {
        client: &request.client,
        credentials: request.credentials.as_ref(),
        transport,
    };
    match auth.authorize(&caller, &request.command) {
        Decision::Allow => {}
        Decision::Deny(reason) => {
            return Response::error(Some(request.id), ErrorCode::Denied, reason);
        }
        Decision::Unpaired(reason) => {
            return Response::error(Some(request.id), ErrorCode::NotPaired, reason);
        }
    }
    Response {
        id: Some(request.id),
        outcome: exec.execute(&caller, request.command),
    }
}

/// Serve one connection until the other side closes it (or the stream fails, or a request is
/// too long: that one is answered `too_large` and the connection ends, since the rest of the
/// line cannot be told from the next message).
pub fn serve_connection<S: Read + Write>(
    stream: S,
    auth: &dyn Authorizer,
    exec: &dyn Executor,
    transport: Transport,
) -> io::Result<()> {
    serve_connection_within(stream, auth, exec, transport, REQUEST_BUDGET)
}

/// [`serve_connection`] with another [`REQUEST_BUDGET`] (the tests use a short one). A request
/// not whole when the budget is over ends the connection, with no answer: it was never one.
pub fn serve_connection_within<S: Read + Write>(
    stream: S,
    auth: &dyn Authorizer,
    exec: &dyn Executor,
    transport: Transport,
    budget: Duration,
) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    loop {
        let deadline = Instant::now() + budget;
        let read = read_frame_within(&mut stream, MAX_FRAME_BYTES, &mut || {
            Instant::now() >= deadline
        });
        let line = match read {
            Ok(Some(line)) => line,
            Ok(None) => return Ok(()),
            Err(FrameError::TooLarge(max)) => {
                let response = Response::error(
                    None,
                    ErrorCode::TooLarge,
                    format!("a message is longer than {max} bytes"),
                );
                return write_frame(stream.get_mut(), &encode_response(&response));
            }
            Err(FrameError::Io(e)) => return Err(e),
        };
        if line.is_empty() {
            continue;
        }
        let response = respond(auth, exec, transport, &line);
        write_frame(stream.get_mut(), &encode_response(&response))?;
    }
}

#[cfg(test)]
pub(crate) mod tests {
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
                if caller.client.name == "t"
                    && command.scope() == Some(crate::protocol::Scope::Control)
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
}
