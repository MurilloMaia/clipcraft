#![no_main]
//! See `fuzz_api::color` in crates/clipcraft-color/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_color::fuzz_api::color(data));
