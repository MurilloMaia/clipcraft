//! The entry points of the fuzz targets in `crates/clipcraft-update/fuzz/` (see `fuzz/README.md`
//! at the top of the repository): raw bytes in, and a check of what must hold for any input. A
//! panic here is a bug in a check that decides what the app downloads and installs.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpora (`fuzz/corpus/<target>/`) through the same functions, so a
//! crash input saved there stays fixed.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::assets::is_plain_name;
use crate::{
    Arch, Kind, Net, Outcome, SIGNING_KEYS, Target, allowed_url, decide, expected_sum, installable,
    is_newer, is_release_download, is_release_page, parse_sums, pick_asset, pick_sums, verify_sums,
};
use clipcraft_model::update::Release;

/// What a fuzz target runs on each input.
pub type Entry = fn(&[u8]);

/// The fuzz targets, by name (the file names in `fuzz_targets/`).
pub const TARGETS: &[(&str, Entry)] = &[
    ("release_json", release_json),
    ("sha256sums", sha256sums),
    ("minisig", minisig),
];

/// Every installer kind and processor a running copy can be.
const TARGETS_TO_PICK: [Target; 8] = {
    let mut out = [Target {
        kind: Kind::Dmg,
        arch: Arch::X86_64,
    }; 8];
    let kinds = [Kind::Dmg, Kind::NsisSetup, Kind::AppImage, Kind::Deb];
    let mut i = 0;
    while i < 8 {
        out[i] = Target {
            kind: kinds[i / 2],
            arch: if i % 2 == 0 {
                Arch::X86_64
            } else {
                Arch::Aarch64
            },
        };
        i += 1;
    }
    out
};

/// GitHub's answer for `releases/latest`, as the update check reads it, and the asset choice
/// "Download and install" makes from it. Only this repository's links ever come out, and the
/// file picked is one we are willing to save under its own name.
pub fn release_json(data: &[u8]) {
    for current in ["0.0.1", "0.8.0", "1.0.0-rc.1"] {
        let Outcome::Available(release) = decide(data, current) else {
            continue;
        };
        assert!(is_newer(&release.version, current));
        assert!(release.url.is_empty() || is_release_page(&release.url));
        for a in &release.assets {
            assert!(is_release_download(&a.url), "{a:?}");
        }
        for target in TARGETS_TO_PICK {
            if let Some(a) = pick_asset(&release.assets, target) {
                assert!(is_plain_name(&a.name), "{a:?}");
            }
            let _ = installable(&release, Some(target));
        }
        let _ = pick_sums(&release.assets);
        // Kept in settings.json until it is installed: it reads back the same.
        let json = serde_json::to_string(&release).expect("a release is written");
        let back: Release = serde_json::from_str(&json).expect("a release reads back");
        assert_eq!(back, release);
    }
    // The link checks, on any text (a redirect's Location, a hand-edited settings.json).
    let text = String::from_utf8_lossy(data);
    let _ = is_release_page(&text);
    let _ = is_release_download(&text);
    let _ = allowed_url(&text, &Net::REAL);
}

/// A release's `SHA256SUMS.txt`, as "Download and install" reads it (as lossy UTF-8). Every
/// name kept is a plain file name, and is found again by its own name.
pub fn sha256sums(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let Ok(sums) = parse_sums(&text) else {
        return;
    };
    for (name, sum) in &sums {
        assert!(!name.is_empty() && name.trim() == name, "{name:?}");
        assert!(!name.contains(['/', '\\']), "{name:?}");
        assert_eq!(expected_sum(&sums, name), Some(*sum));
    }
    for name in ["ClipCraft_0.8.0_universal.dmg", "SHA256SUMS.txt"] {
        let _ = expected_sum(&sums, name);
        let _ = expected_sum(&sums, &name.to_uppercase());
    }
}

/// A release's `SHA256SUMS.txt.minisig`, as "Download and install" reads it (as lossy UTF-8),
/// checked against the keys built into the app. Nobody fuzzing holds a release key, so nothing
/// may ever pass: not as the signature of a fixed file, nor of the input itself.
pub fn minisig(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let keys = SIGNING_KEYS;
    for sums in [
        b"".as_slice(),
        b"0000  ClipCraft_0.8.0_universal.dmg\n",
        data,
    ] {
        assert!(verify_sums(sums, &text, keys, "SHA256SUMS.txt", "0.8.0").is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every seed and every saved crash input still goes through its target without a panic.
    #[test]
    fn the_fuzz_corpora_still_pass() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus");
        for (name, target) in TARGETS {
            let dir = root.join(name);
            let mut files: Vec<_> = std::fs::read_dir(&dir)
                .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
                .map(|e| e.unwrap().path())
                .collect();
            files.sort();
            assert!(!files.is_empty(), "{name}: no seeds");
            for f in files {
                let data = std::fs::read(&f).unwrap();
                let run = std::panic::catch_unwind(|| target(&data));
                assert!(run.is_ok(), "{name}: {} fails", f.display());
            }
        }
    }
}
