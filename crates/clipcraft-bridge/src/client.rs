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
mod tests;
