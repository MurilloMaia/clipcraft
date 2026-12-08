#![no_main]
//! See `fuzz_api::decode` in crates/clipcraft-bridge/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_bridge::fuzz_api::decode(data));
