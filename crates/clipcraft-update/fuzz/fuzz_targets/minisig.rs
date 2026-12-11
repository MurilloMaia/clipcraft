#![no_main]
//! See `fuzz_api::minisig` in crates/clipcraft-update/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_update::fuzz_api::minisig(data));
