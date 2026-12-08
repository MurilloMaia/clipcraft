#![no_main]
//! See `fuzz_api::transfer_sources` in apps/clipcraft/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft::fuzz_api::transfer_sources(data));
