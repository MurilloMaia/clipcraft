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
pub(crate) mod tests;
