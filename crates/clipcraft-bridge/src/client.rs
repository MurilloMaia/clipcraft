//! The caller's side: send one request on a stream and read its response.

use crate::frame::{FrameError, MAX_FRAME_BYTES, read_frame, write_frame};
use crate::protocol::{Request, Response, decode_response, encode_request};
use std::io::{self, BufReader, Read, Write};

/// Why a call did not get an answer.
#[derive(Debug, thiserror::Error)]
pub enum CallError {
    /// The stream failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// The other side closed the stream before it answered.
    #[error("ClipCraft closed the connection without answering")]
    Closed,
    /// What came back is not a response this version can read, or answers another request.
    #[error("ClipCraft sent an answer this version cannot read")]
    Unreadable,
}

/// Send `request` and read the response that goes with it.
pub fn call<S: Read + Write>(stream: S, request: &Request) -> Result<Response, CallError> {
    let mut stream = BufReader::new(stream);
    write_frame(stream.get_mut(), &encode_request(request))?;
    let line = match read_frame(&mut stream, MAX_FRAME_BYTES) {
        Ok(Some(line)) => line,
        Ok(None) => return Err(CallError::Closed),
        Err(FrameError::TooLarge(_)) => return Err(CallError::Unreadable),
        Err(FrameError::Io(e)) => return Err(e.into()),
    };
    let response = decode_response(&line).map_err(|_| CallError::Unreadable)?;
    // An answer with no id is the server's way of refusing a request it could not read at all.
    if response.id.is_some_and(|id| id != request.id) {
        return Err(CallError::Unreadable);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{LocalUser, Transport};
    use crate::protocol::{ClientInfo, Command, ErrorCode, Reply};
    use crate::serve::{Executor, serve_connection};

    struct Fixed;
    impl Executor for Fixed {
        fn execute(
            &self,
            _: &crate::auth::Caller<'_>,
            c: Command,
        ) -> Result<Reply, crate::protocol::ErrorBody> {
            Ok(match c {
                Command::Clear { .. } => Reply::Cleared { removed: 3 },
                _ => Reply::Done,
            })
        }
    }

    /// A caller and a server joined by buffers: the caller's whole request is what the server
    /// reads, and the server's whole answer is what the caller then reads.
    #[test]
    fn a_call_gets_the_answer_of_the_server() {
        let request = Request {
            id: 11,
            client: ClientInfo::new("t", None),
            command: Command::Clear { keep_pinned: true },
        };
        let mut sent = encode_request(&request);
        sent.push(b'\n');
        let mut server = crate::serve::tests::Pipe::new(sent);
        serve_connection(
            &mut server,
            &LocalUser::default(),
            &Fixed,
            Transport::LocalSocket,
        )
        .unwrap();
        let answer = server.output.clone();
        let both = crate::serve::tests::Pipe::new(answer);
        let got = call(both, &request).unwrap();
        assert_eq!(got.outcome, Ok(Reply::Cleared { removed: 3 }));
    }

    #[test]
    fn silence_a_mismatched_id_and_nonsense_are_errors() {
        let request = Request {
            id: 1,
            client: ClientInfo::new("t", None),
            command: Command::Pause,
        };
        let call_with =
            |answer: &[u8]| call(crate::serve::tests::Pipe::new(answer.to_vec()), &request);
        assert!(matches!(call_with(b""), Err(CallError::Closed)));
        assert!(matches!(
            call_with(b"nonsense\n"),
            Err(CallError::Unreadable)
        ));
        assert!(matches!(
            call_with(br#"{"v":1,"id":2,"ok":true,"result":{"kind":"done"}}"#),
            Err(CallError::Unreadable)
        ));
        // A refusal with no id (the request could not be read) is an answer.
        let refused = call_with(
            br#"{"v":1,"id":null,"ok":false,"error":{"code":"bad_request","message":"m"}}"#,
        )
        .unwrap();
        assert_eq!(
            refused.outcome.map_err(|e| e.code),
            Err(ErrorCode::BadRequest)
        );
    }
}
