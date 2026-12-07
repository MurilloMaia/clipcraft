//! Rebuild when a translation file changes: `rust_i18n::i18n!` reads `locales/` while the crate
//! compiles, and Cargo does not know those files are inputs unless told.

fn main() {
    println!("cargo:rerun-if-changed=../../locales");
    println!("cargo:rerun-if-changed=build.rs");
}
