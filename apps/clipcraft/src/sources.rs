//! Import from other clipboard managers and from plain files (#217): the readers are in
//! `clipcraft-import` (`sources`), and this module re-exports them, so `crate::sources::…` is what
//! it always was. What the app adds is the answer to `Host`: the private folder Maccy's database is
//! copied into is made by `private::dir`, which lets only its owner in.

pub use clipcraft_import::sources::*;

/// What the readers ask of the app (see [`Host`]).
pub struct AppHost;

impl Host for AppHost {
    fn private_dir(&self, dir: &std::path::Path) -> std::io::Result<()> {
        crate::private::dir(dir)
    }
}
