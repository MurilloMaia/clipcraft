#![no_main]
//! See `fuzz_api::settings_file` in crates/clipcraft-model/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_model::fuzz_api::settings_file(data));
