mod generation;
#[cfg(target_os = "macos")]
mod macos;
/// Which form is put on the clipboard (#220): Settings decides what Enter does, and the two
/// explicit choices do what they say; a hidden item and a plain one never have any.
mod paste;
