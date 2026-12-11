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
    let request = Request::new(
        11,
        ClientInfo::new("t", None),
        Command::Clear { keep_pinned: true },
    );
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
    let request = Request::new(1, ClientInfo::new("t", None), Command::Pause);
    let call_with = |answer: &[u8]| call(crate::serve::tests::Pipe::new(answer.to_vec()), &request);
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
    let refused =
        call_with(br#"{"v":1,"id":null,"ok":false,"error":{"code":"bad_request","message":"m"}}"#)
            .unwrap();
    assert_eq!(
        refused.outcome.map_err(|e| e.code),
        Err(ErrorCode::BadRequest)
    );
}
