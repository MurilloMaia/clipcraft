//! Files and folders only their owner may open: ClipCraft's data folder (0700 on Unix), the
//! files in it, and the exports and backups it writes (0600). On Windows each person's
//! `%APPDATA%` already keeps other accounts out, so these only make the folder or write the file.

use std::path::Path;

/// Make `dir` (and its parents) if needed, and let only its owner in (Unix: 0700 for a new
/// one; an existing folder loses what others may do, see [`owner_only`]).
pub fn dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    owner_only(dir)
}

/// Let only the owner open `path` (Unix: 0600 for an ordinary file, see [`owner_only`]). A
/// file that isn't there is fine.
pub fn file(path: &Path) -> std::io::Result<()> {
    match owner_only(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

/// Create (or empty) `path` for writing, readable by its owner only from the start (Unix:
/// 0600). An existing file keeps its own mode when opened, so others lose access to it too.
pub fn create(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let f = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let now = f.metadata()?.permissions().mode() & 0o7777;
        if now & 0o077 != 0 {
            f.set_permissions(std::fs::Permissions::from_mode(now & !0o077))?;
        }
    }
    Ok(f)
}

/// Write `bytes` to `path` (see [`create`]): an export or a backup.
pub fn write(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    create(path)?.write_all(bytes.as_ref())
}

/// At start: the data folder and its `images` folder let only their owner in, and the files
/// directly in the data folder are owner-only too (a folder made by an older ClipCraft, or one
/// set with `CLIPCRAFT_DATA_DIR`, used the default permissions). Best effort: what can't be
/// changed is left as it is.
pub fn tighten_data_dir(data: &Path) {
    if !data.is_dir() {
        return;
    }
    let _ = owner_only(data);
    let images = data.join("images");
    if images.is_dir() {
        let _ = owner_only(&images);
    }
    if let Ok(entries) = std::fs::read_dir(data) {
        for e in entries.flatten() {
            if e.file_type().is_ok_and(|t| t.is_file()) {
                let _ = file(&e.path());
            }
        }
    }
}

/// Take away from `path` what others (group and everyone) may do. Only takes away: the
/// owner's own bits are left as they are, so a file or folder the person made read-only or
/// unreadable on purpose stays so (and is left alone, as ClipCraft does with such files).
#[cfg(unix)]
fn owner_only(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let now = std::fs::metadata(path)?.permissions().mode() & 0o7777;
    if now & 0o077 == 0 {
        return Ok(());
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(now & !0o077))
}

#[cfg(not(unix))]
fn owner_only(path: &Path) -> std::io::Result<()> {
    std::fs::metadata(path).map(|_| ())
}

#[cfg(test)]
#[cfg(unix)]
pub(crate) mod tests;
