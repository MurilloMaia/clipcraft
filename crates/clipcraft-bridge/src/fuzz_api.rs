//! The entry point of the `decode` fuzz target in `crates/clipcraft-bridge/fuzz/` (see
//! `fuzz/README.md` at the top of the repository): raw bytes in, and a check of what must hold
//! for any input. A panic here is a bug in the decoder.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpus (`fuzz/corpus/decode/`) through the same function, so a
//! crash input saved there stays fixed.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::auth::{Caller, LocalUser, Transport};
use crate::frame::read_frame;
use crate::protocol::{
    Command, ErrorBody, Reply, decode_request, decode_response, encode_request, encode_response,
};
use crate::serve::{Executor, respond, serve_connection};

/// Answers `Done` to everything.
struct Echo;

impl Executor for Echo {
    fn execute(&self, _caller: &Caller<'_>, _command: Command) -> Result<Reply, ErrorBody> {
        Ok(Reply::Done)
    }
}

/// What reaches the socket from any program of the user: as one line, as a stream of lines and
/// as a response. A request that reads is written back and reads as the same request; every
/// answer to bytes is one line that reads; no input panics or reads past the frame limit.
pub fn decode(data: &[u8]) {
    if let Ok(request) = decode_request(data) {
        // What a decoded request holds is within its limits, whatever the input said.
        match &request.command {
            Command::SnippetsList(p) => assert!(p.check().is_ok()),
            Command::SnippetRender { answers, .. } => {
                assert!(crate::ai::check_answers(answers).is_ok());
            }
            Command::SnippetCreate(p) => assert!(p.check().is_ok()),
            Command::SnippetsCreate(p) => assert!(p.check().is_ok()),
            Command::SnippetUpdate(p) => assert!(p.check().is_ok()),
            Command::SnippetFromHistory(p) => assert!(p.check().is_ok()),
            Command::SnippetDelete(p) => assert!(p.check().is_ok()),
            Command::SnippetsExport(p) => assert!(p.check().is_ok()),
            Command::SnippetsImport(p) => assert!(p.check().is_ok()),
            Command::CleanupPlan(p) => assert!(p.check().is_ok()),
            Command::HistoryDelete(p) => assert!(p.check().is_ok()),
            Command::ClipboardCopy(p) => assert!(p.check().is_ok()),
            Command::QueueLoad(p) => assert!(p.check().is_ok()),
            Command::HistoryPin(p) => assert!(p.check().is_ok()),
            Command::SecretOpen(p) => assert!(p.check().is_ok()),
            Command::AiPair { claim, .. } | Command::AiPairStatus { claim, .. } => {
                assert!(crate::ai::claim_is_valid(claim));
            }
            _ => {}
        }
        if let Some(c) = &request.credentials {
            assert!(c.is_valid());
        }
        let again = encode_request(&request);
        assert!(!again.contains(&b'\n'));
        assert_eq!(decode_request(&again), Ok(request));
    }
    let response = respond(
        &LocalUser { headless: true },
        &Echo,
        Transport::LocalSocket,
        data,
    );
    let line = encode_response(&response);
    assert!(!line.contains(&b'\n'));
    assert_eq!(decode_response(&line).ok(), Some(response));
    let _ = decode_response(data);

    // The whole input as a connection, and again with a frame limit of a few bytes.
    let mut out = Vec::new();
    let stream = Duplex {
        input: std::io::Cursor::new(data),
        output: &mut out,
    };
    let _ = serve_connection(stream, &LocalUser::default(), &Echo, Transport::LocalSocket);
    assert!(out.is_empty() || out.ends_with(b"\n"));
    for max in [1, 7, 64] {
        let mut reader = std::io::Cursor::new(data);
        while let Ok(Some(frame)) = read_frame(&mut reader, max) {
            assert!(frame.len() <= max);
        }
    }
}

struct Duplex<'a> {
    input: std::io::Cursor<&'a [u8]>,
    output: &'a mut Vec<u8>,
}

impl std::io::Read for Duplex<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.input.read(buf)
    }
}

impl std::io::Write for Duplex<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.output.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    /// Every seed of the corpus, and a few inputs that are never in one.
    #[test]
    fn the_seed_corpus_passes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/decode");
        let mut seeds = 0;
        for entry in std::fs::read_dir(&dir).expect("the seed corpus") {
            let bytes = std::fs::read(entry.expect("a seed").path()).expect("a readable seed");
            super::decode(&bytes);
            seeds += 1;
        }
        assert!(seeds >= 25, "{seeds} seeds");
        super::decode(b"");
        super::decode(&[0xff; 64]);
        super::decode(&vec![b'['; 5000]);
    }
}
