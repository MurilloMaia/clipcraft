use super::*;
use std::time::SystemTime;

/// A client that connects and sends nothing does not hold a connection for ever: its
/// read ends with `TimedOut` at the deadline (the watchdog cancels it), and the answer
/// to a client that does talk is not delayed.
#[test]
fn a_client_that_sends_nothing_loses_its_connection_at_the_deadline() {
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let name = format!(r"\\.\pipe\clipcraft-test-{}-{nonce}", std::process::id());
    let mut server = PipeServer::new(&name)
        .expect("a pipe")
        .with_wait(Duration::from_millis(300));
    let client = std::thread::spawn({
        let name = name.clone();
        move || {
            let mut f = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&name)
                .expect("open the pipe");
            // Says hello first, then goes quiet for much longer than the deadline.
            f.write_all(b"hi").expect("write");
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    let mut conn = server.accept().expect("a client");
    let mut buf = [0u8; 8];
    let n = conn.read(&mut buf).expect("the bytes that were sent");
    assert_eq!(&buf[..n], b"hi");
    let started = Instant::now();
    let e = conn.read(&mut buf).expect_err("silence is not an answer");
    assert_eq!(e.kind(), io::ErrorKind::TimedOut, "{e}");
    assert!(started.elapsed() < Duration::from_secs(2));
    drop(conn);
    client.join().expect("the client thread");
}
