//! Plain text work for ClipCraft that needs no window: links (#222), text transforms, the counts
//! of a text (#426) and the smart details of common text (#226: dates, numbers, email addresses, file paths, JSON).
//!
//! Nothing here draws, reads the clipboard, touches the file system or reaches the network; the
//! app (`apps/clipcraft`) calls these functions and puts the results on screen.

pub mod counts;
pub mod link;
pub mod rules;
pub mod smart;
pub mod transform;

#[cfg(any(fuzzing, test))]
pub mod fuzz_api;
