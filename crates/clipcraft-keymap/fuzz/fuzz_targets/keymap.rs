#![no_main]
//! See `fuzz_api::keymap` in crates/clipcraft-keymap/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_keymap::fuzz_api::keymap(data));
