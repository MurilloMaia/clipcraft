#![no_main]
//! See `clipcraft_model::fuzz_api::file_paths` for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_model::fuzz_api::file_paths(data));
