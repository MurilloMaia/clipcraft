//! Opening the control channel of the running app: the Unix domain socket in its data folder
//! (macOS, Linux), or the named pipe whose name the app wrote to `control.pipe` there (Windows).
//! Where each one is, and why, is in `clipcraft_bridge::endpoint`.

use clipcraft_bridge::endpoint;
use std::io;
use std::path::Path;

/// Why there is no channel.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// Nothing is listening: ClipCraft is not running (or not this copy of it).
    #[error("ClipCraft is not running")]
    NotRunning,
    /// Something else is wrong with the channel (permissions, a path that is too long, ...).
    #[error("could not reach ClipCraft: {0}")]
    Io(#[from] io::Error),
}

/// The stream to the app.
#[cfg(unix)]
pub type Stream = std::os::unix::net::UnixStream;

/// How long a call waits for the app, in seconds (its window may be busy; the app itself
/// gives up on the window after 5).
#[cfg(unix)]
const WAIT_SECS: u64 = 10;

/// How long a call waits when the person may be asked first (`snippet_update` on a snippet the
/// tool did not make): the app waits up to 60 s for the question to be shown (behind other
/// tools' questions), then 30 s for the answer (#368): 90 s at most, and a margin.
pub const ASKING_WAIT_SECS: u64 = 100;

/// How long a call waits when the person chooses a file in a window ClipCraft shows (#358): the
/// app waits 150 s for the window, then up to 90 s for the question that follows an import (as
/// [`ASKING_WAIT_SECS`]), and a margin.
pub const FILE_WINDOW_WAIT_SECS: u64 = 260;

#[cfg(unix)]
pub fn connect(data_dir: &Path) -> Result<Stream, ConnectError> {
    connect_waiting(data_dir, WAIT_SECS)
}

/// [`connect`], with a read and write time-out of `wait_secs`. (A Windows pipe has none.)
#[cfg(unix)]
pub fn connect_waiting(data_dir: &Path, wait_secs: u64) -> Result<Stream, ConnectError> {
    use std::time::Duration;
    let stream = Stream::connect(endpoint::socket_path(data_dir)).map_err(|e| match e.kind() {
        // No file, or a file nobody listens on any more (the app was killed).
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => ConnectError::NotRunning,
        _ => ConnectError::Io(e),
    })?;
    stream.set_read_timeout(Some(Duration::from_secs(wait_secs)))?;
    stream.set_write_timeout(Some(Duration::from_secs(wait_secs)))?;
    Ok(stream)
}

/// The stream to the app.
#[cfg(windows)]
pub type Stream = std::fs::File;

#[cfg(windows)]
pub fn connect(data_dir: &Path) -> Result<Stream, ConnectError> {
    connect_waiting(data_dir, 0)
}

/// [`connect`]; a pipe has no time-out of its own, so `_wait_secs` is for the caller to apply.
#[cfg(windows)]
pub fn connect_waiting(data_dir: &Path, _wait_secs: u64) -> Result<Stream, ConnectError> {
    /// ERROR_PIPE_BUSY: every instance is serving someone; the app makes the next one at once.
    const PIPE_BUSY: i32 = 231;
    let name = match std::fs::read_to_string(endpoint::pipe_file(data_dir)) {
        Ok(n) => n.trim().to_string(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(ConnectError::NotRunning),
        Err(e) => return Err(e.into()),
    };
    // Only a name the app could have made: the file is in the person's own folder, but a pipe
    // is never opened because a file says so.
    if !endpoint::is_pipe_name(&name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "control.pipe does not name a ClipCraft pipe",
        )
        .into());
    }
    let mut tries = 0;
    loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&name)
        {
            Ok(f) => return Ok(f),
            // The app that wrote the file is gone.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(ConnectError::NotRunning),
            Err(e) if e.raw_os_error() == Some(PIPE_BUSY) && tries < 40 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => return Err(e.into()),
        }
    }
}
