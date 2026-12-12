//! Framing: one message is one line, ended by `\n` (a `\r` before it is dropped). A line longer
//! than the limit is refused without being kept in memory.

use std::io::{self, BufRead, Write};

/// The longest frame, without its newline: a [`crate::protocol::MAX_TEXT_BYTES`] text with every
/// character escaped as `\u00XX` fits.
pub const MAX_FRAME_BYTES: usize = 8 << 20;

/// Why a frame could not be read.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// The line is longer than the limit.
    #[error("a message is longer than {0} bytes")]
    TooLarge(usize),
    /// The stream failed (including a read time-out).
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// The next frame, without its newline; None at the end of the stream. A last line with no
/// newline (the other side went away mid-message) is returned as it is, and fails to decode.
pub fn read_frame<R: BufRead>(reader: &mut R, max: usize) -> Result<Option<Vec<u8>>, FrameError> {
    read_frame_within(reader, max, &mut || false)
}

/// Like [`read_frame`], and `expired` is asked before every read: once it says yes the frame is
/// given up as a [`io::ErrorKind::TimedOut`] error. A stream's own read time-out starts again
/// with every byte that arrives, so a caller that sends one byte at a time would hold the
/// connection for ever; this one deadline for the whole frame does not.
pub fn read_frame_within<R: BufRead>(
    reader: &mut R,
    max: usize,
    expired: &mut dyn FnMut() -> bool,
) -> Result<Option<Vec<u8>>, FrameError> {
    let mut line: Vec<u8> = Vec::new();
    loop {
        if expired() {
            return Err(
                io::Error::new(io::ErrorKind::TimedOut, "the message took too long").into(),
            );
        }
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            // The end of the stream: a half line is returned as it is, nothing is no frame.
            return Ok((!line.is_empty()).then_some(line));
        }
        let (take, found) = match buf.iter().position(|b| *b == b'\n') {
            Some(i) => (i, true),
            None => (buf.len(), false),
        };
        // A line is `max` bytes at most before its newline: a longer one is refused without
        // being kept in memory.
        if line.len() + take > max {
            return Err(FrameError::TooLarge(max));
        }
        line.extend_from_slice(&buf[..take]);
        reader.consume(take + usize::from(found));
        if found {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(Some(line));
        }
    }
}

/// Write `payload` (which has no newline: compact JSON never does) as one frame, and flush.
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> io::Result<()> {
    writer.write_all(payload)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

#[cfg(test)]
mod tests;
