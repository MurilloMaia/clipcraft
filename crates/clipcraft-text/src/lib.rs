//! Plain text work for ClipCraft that needs no window: links (#222) and text transforms.
//!
//! Nothing here draws, reads the clipboard or reaches the network; the app (`apps/clipcraft`)
//! calls these functions and puts the results on screen.

pub mod link;
pub mod transform;
