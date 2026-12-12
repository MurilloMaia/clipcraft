use super::super::spawn_with;
use crate::store::Store;
use std::sync::{Arc, Mutex};

/// A thread the system refuses to start is an error for the caller, not a panic.
#[test]
fn a_thread_that_cannot_start_is_an_error() {
    let store = Arc::new(Mutex::new(Store::empty(None)));
    // A stack of this size cannot be reserved on any system.
    let builder = std::thread::Builder::new().stack_size(usize::MAX / 2);
    let result = spawn_with(builder, store, eframe::egui::Context::default());
    assert!(result.is_err());
}
