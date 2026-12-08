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

    /// Hands out one byte per read, as a caller that never finishes its message does.
    struct Trickle(Vec<u8>);

    impl io::Read for Trickle {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() || buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self.0.remove(0);
            Ok(1)
        }
    }

    /// The deadline is for the whole frame, however the bytes come: the time-out of a stream
    /// starts again with every byte, this does not.
    #[test]
    fn a_frame_that_is_not_finished_in_time_is_given_up_whatever_the_bytes_do() {
        let mut reads = 0;
        // `BufReader` of capacity 1: one byte per `fill_buf`, as a slow caller sends them.
        let mut r = io::BufReader::with_capacity(1, Trickle(b"{\"v\":1,\"id\":1}\n".to_vec()));
        let got = read_frame_within(&mut r, 100, &mut || {
            reads += 1;
            reads > 5
        });
        assert!(
            matches!(&got, Err(FrameError::Io(e)) if e.kind() == io::ErrorKind::TimedOut),
            "{got:?}"
        );
        // The same bytes with time to spare are one frame.
        let mut r = io::BufReader::with_capacity(1, Trickle(b"{\"v\":1}\n".to_vec()));
        assert_eq!(
            read_frame_within(&mut r, 100, &mut || false).unwrap(),
            Some(b"{\"v\":1}".to_vec())
        );
    }

    #[test]
    fn a_frame_is_written_with_its_newline() {
        let mut out = Vec::new();
        write_frame(&mut out, b"{}").unwrap();
        assert_eq!(out, b"{}\n");
    }
}
