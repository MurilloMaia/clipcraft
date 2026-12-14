#![no_main]
//! See `fuzz_api::filter` in crates/clipcraft-search/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_search::fuzz_api::filter(data));
