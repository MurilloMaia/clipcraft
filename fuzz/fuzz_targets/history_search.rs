#![no_main]
//! See `fuzz_api::history_search` in apps/clipcraft/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft::fuzz_api::history_search(data));
