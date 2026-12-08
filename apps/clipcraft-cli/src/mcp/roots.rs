//! `--automation-read-root` and `--automation-write-root` (docs/dev/mcp.md decision 5): the two
//! folders an AI tool's file access is limited to. They are required from the first version so
//! that file tools added later (exporting and importing snippets) are scoped from day one; they
//! gate nothing in this version, since no tool touches a file yet. Neither may overlap
//! ClipCraft's data folder, in either direction: a root that is the data folder, inside it, or
//! holds it, would make the history, the settings and the control socket reachable as files.

use std::path::{Path, PathBuf};

/// The two folders, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roots {
    pub read: PathBuf,
    pub write: PathBuf,
}

/// Why a root is refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RootError {
    #[error("{flag} {path:?} is not an existing folder")]
    NotAFolder { flag: &'static str, path: PathBuf },
    #[error(
        "{flag} {path:?} overlaps ClipCraft's data folder {data:?}: use a folder of its own, one that is neither inside it nor holds it"
    )]
    OverlapsData {
        flag: &'static str,
        path: PathBuf,
        data: PathBuf,
    },
}

/// A path as the file system names it (links resolved), as far as it exists: the part that does
/// not exist yet is added back as written, so a data folder that is about to be made still counts.
fn resolved(path: &Path) -> PathBuf {
    if let Ok(p) = path.canonicalize() {
        return p;
    }
    let mut tail = Vec::new();
    let mut at = path;
    while let Some(parent) = at.parent() {
        if let Some(name) = at.file_name() {
            tail.push(name.to_owned());
        }
        if let Ok(mut base) = parent.canonicalize() {
            base.extend(tail.iter().rev());
            return base;
        }
        at = parent;
    }
    path.to_path_buf()
}

/// Does one of `a`, `b` contain the other (or are they the same folder)?
fn overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

fn check_one(flag: &'static str, root: &Path, data: &Path) -> Result<PathBuf, RootError> {
    let Ok(resolved_root) = root.canonicalize() else {
        return Err(RootError::NotAFolder {
            flag,
            path: root.to_path_buf(),
        });
    };
    if !resolved_root.is_dir() {
        return Err(RootError::NotAFolder {
            flag,
            path: root.to_path_buf(),
        });
    }
    if overlap(&resolved_root, data) {
        return Err(RootError::OverlapsData {
            flag,
            path: root.to_path_buf(),
            data: data.to_path_buf(),
        });
    }
    Ok(resolved_root)
}

/// Check both roots against the data folder; the roots as the file system names them.
pub fn check(read: &Path, write: &Path, data_dir: &Path) -> Result<Roots, RootError> {
    let data = resolved(data_dir);
    Ok(Roots {
        read: check_one("--automation-read-root", read, &data)?,
        write: check_one("--automation-write-root", write, &data)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cc-roots-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn folders_of_their_own_are_fine() {
        let base = scratch("fine");
        let (data, read, write) = (base.join("data"), base.join("read"), base.join("write"));
        for d in [&data, &read, &write] {
            std::fs::create_dir_all(d).unwrap();
        }
        let roots = check(&read, &write, &data).unwrap();
        assert_eq!(roots.read, read.canonicalize().unwrap());
        // The same folder may be both roots.
        assert!(check(&read, &read, &data).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_root_that_overlaps_the_data_folder_is_refused_in_either_direction() {
        let base = scratch("overlap");
        let data = base.join("data");
        let inside = data.join("exports");
        let other = base.join("other");
        for d in [&data, &inside, &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        // The data folder itself, inside it, and a folder that holds it.
        for bad in [&data, &inside, &base] {
            let e = check(bad, &other, &data).unwrap_err();
            assert!(
                matches!(
                    e,
                    RootError::OverlapsData {
                        flag: "--automation-read-root",
                        ..
                    }
                ),
                "{bad:?}: {e}"
            );
            let e = check(&other, bad, &data).unwrap_err();
            assert!(
                matches!(
                    e,
                    RootError::OverlapsData {
                        flag: "--automation-write-root",
                        ..
                    }
                ),
                "{bad:?}: {e}"
            );
        }
        // A name that only starts like the data folder's is another folder.
        let sibling = base.join("data-exports");
        std::fs::create_dir_all(&sibling).unwrap();
        assert!(check(&sibling, &other, &data).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_into_the_data_folder_does_not_hide_the_overlap() {
        let base = scratch("link");
        let data = base.join("data");
        let other = base.join("other");
        for d in [&data, &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        let link = base.join("looks-harmless");
        std::os::unix::fs::symlink(&data, &link).unwrap();
        assert!(matches!(
            check(&link, &other, &data),
            Err(RootError::OverlapsData { .. })
        ));
        // And a data folder reached through a link is the same folder.
        let via = base.join("data-link");
        std::os::unix::fs::symlink(&data, &via).unwrap();
        assert!(matches!(
            check(&data, &other, &via),
            Err(RootError::OverlapsData { .. })
        ));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_root_that_is_not_a_folder_is_refused() {
        let base = scratch("missing");
        let data = base.join("data");
        std::fs::create_dir_all(&data).unwrap();
        let file = base.join("a-file");
        std::fs::write(&file, b"x").unwrap();
        for bad in [base.join("nope"), file] {
            assert!(matches!(
                check(&bad, &base.join("data-ok"), &data),
                Err(RootError::NotAFolder { .. })
            ));
        }
        // A data folder that does not exist yet still counts.
        let later = base.join("later");
        assert!(matches!(
            check(&base, &base, &later),
            Err(RootError::OverlapsData { .. })
        ));
        let _ = std::fs::remove_dir_all(&base);
    }
}
