#![no_main]
//! See `fuzz_api::tool_args` in apps/clipcraft-cli/src/fuzz_api.rs for what is read and what is checked.

libfuzzer_sys::fuzz_target!(|data: &[u8]| clipcraft_cli::fuzz_api::tool_args(data));
