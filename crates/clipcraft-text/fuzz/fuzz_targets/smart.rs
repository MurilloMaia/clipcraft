#![no_main]
//! See `fuzz_api::smart` in crates/clipcraft-text/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_text::fuzz_api::smart(data));
