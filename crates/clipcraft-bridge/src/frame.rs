//! Framing: one message is one line, ended by `\n` (a `\r` before it is dropped). A line longer
//! than the limit is refused without being kept in memory.

use std::io::{self, BufRead, Read, Write};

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
    let mut line = Vec::new();
    // One byte more than allowed, so a line that is too long is told from one that ends at the limit.
    let read = reader
        .by_ref()
        .take(max as u64 + 1)
        .read_until(b'\n', &mut line)?;
    if read == 0 {
        return Ok(None);
    }
    if line.last() == Some(&b'\n') {
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        return Ok(Some(line));
    }
    if line.len() > max {
        return Err(FrameError::TooLarge(max));
    }
    Ok(Some(line))
}

/// Write `payload` (which has no newline: compact JSON never does) as one frame, and flush.
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> io::Result<()> {
    writer.write_all(payload)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// The frames read before the end, and whether the end was a refusal for length.
    fn frames(input: &[u8], max: usize) -> (Vec<Vec<u8>>, bool) {
        let mut r = Cursor::new(input.to_vec());
        let mut out = Vec::new();
        loop {
            match read_frame(&mut r, max) {
                Ok(Some(frame)) => out.push(frame),
                Ok(None) => return (out, false),
                Err(e) => return (out, matches!(e, FrameError::TooLarge(_))),
            }
        }
    }

    #[test]
    fn lines_come_out_one_by_one() {
        let (got, refused) = frames(b"one\ntwo\r\n\nlast", 100);
        let want: Vec<Vec<u8>> = vec![
            b"one".to_vec(),
            b"two".to_vec(),
            b"".to_vec(),
            b"last".to_vec(),
        ];
        assert_eq!((got, refused), (want, false));
    }

    #[test]
    fn a_line_at_the_limit_is_fine_and_one_over_is_refused() {
        let at = [vec![b'a'; 10], b"\n".to_vec()].concat();
        assert_eq!(frames(&at, 10), (vec![vec![b'a'; 10]], false));
        let over = [vec![b'a'; 11], b"\n".to_vec()].concat();
        assert_eq!(frames(&over, 10), (vec![], true));
        // Nor is a long line with no newline read on to its end.
        assert_eq!(frames(&vec![b'a'; 1000], 10), (vec![], true));
    }

    #[test]
    fn a_frame_is_written_with_its_newline() {
        let mut out = Vec::new();
        write_frame(&mut out, b"{}").unwrap();
        assert_eq!(out, b"{}\n");
    }
}
