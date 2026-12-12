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
