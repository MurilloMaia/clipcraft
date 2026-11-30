#![no_main]
//! See `fuzz_api::import_snippets` in src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft::fuzz_api::import_snippets(data));
