#![no_main]
//! See `fuzz_api::rules` in crates/clipcraft-text/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_text::fuzz_api::rules(data));
