#![no_main]
//! See `fuzz_api::import_snippets` in crates/clipcraft-import/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_import::fuzz_api::import_snippets(data));
