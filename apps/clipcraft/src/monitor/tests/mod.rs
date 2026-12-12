mod file;
/// The decision to skip a pass (#346), driven with invented counters and clocks: no clipboard.
mod gate;
mod image;
#[cfg(target_os = "macos")]
mod macos;
mod mark;
mod rich_copy;
mod spawn;
