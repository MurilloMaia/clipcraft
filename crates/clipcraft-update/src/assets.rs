//! Choosing the installer, its checksums and their signature among a release's assets.

use clipcraft_model::update::{Asset, Release};

/// The checksum file every release carries (`.github/workflows/release.yml`).
pub const SUMS_NAMES: &[&str] = &["SHA256SUMS.txt", "SHA256SUMS", "sha256sums.txt"];

/// The signature of the checksum file is published beside it, under its name plus this.
pub const SIG_SUFFIX: &str = ".minisig";

/// How this copy of ClipCraft was installed, so which installer replaces it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// macOS: the universal `.dmg`.
    Dmg,
    /// Windows: the NSIS per-user `…-setup.exe`.
    NsisSetup,
    /// Linux, running as an AppImage (`$APPIMAGE` is set).
    AppImage,
    /// Linux, installed from the `.deb`.
    Deb,
}

/// The processor, as asset names spell it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    X86_64,
    Aarch64,
    Other,
}

impl Arch {
    pub fn current() -> Arch {
        match std::env::consts::ARCH {
            "x86_64" => Arch::X86_64,
            "aarch64" => Arch::Aarch64,
            _ => Arch::Other,
        }
    }
}

/// What to download for this copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub kind: Kind,
    pub arch: Arch,
}

/// One row of the asset table: the file names (lowercase endings) that are this kind of
/// installer.
pub struct Rule {
    pub kind: Kind,
    pub endings: &'static [&'static str],
}

/// The asset table, in one place so the names can follow the release workflow. Today
/// (cargo-packager 0.11 and `scripts/package-macos.sh`) the names are
/// `ClipCraft_<v>_universal.dmg`, `ClipCraft_<v>_x64-setup.exe`,
/// `ClipCraft_<v>_x86_64.AppImage` and `clipcraft_<v>_amd64.deb`; any name that starts with
/// "clipcraft" (any case) and has the right ending and processor words matches.
pub const RULES: &[Rule] = &[
    Rule {
        kind: Kind::Dmg,
        endings: &[".dmg"],
    },
    Rule {
        kind: Kind::NsisSetup,
        endings: &["-setup.exe", "_setup.exe", ".setup.exe", "-installer.exe"],
    },
    Rule {
        kind: Kind::AppImage,
        endings: &[".appimage"],
    },
    Rule {
        kind: Kind::Deb,
        endings: &[".deb"],
    },
];

/// The words in a file name that say which processor it is for.
pub const ARCH_WORDS: &[(Arch, &[&str])] = &[
    (Arch::X86_64, &["x86_64", "x64", "amd64", "intel"]),
    (Arch::Aarch64, &["aarch64", "arm64", "applesilicon"]),
];

/// The word for "every processor" (macOS universal binaries).
pub const UNIVERSAL_WORDS: &[&str] = &["universal"];

/// Every asset name starts with this (any case).
pub const NAME_PREFIX: &str = "clipcraft";

/// A name we are willing to save as a file: a plain name, no folders, nothing hidden.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

/// The words of a file name: lowercase, split at `_`, `-`, `.` and spaces ("x86_64" is kept
/// whole as well).
fn words(name: &str) -> Vec<String> {
    let lower = name.to_ascii_lowercase();
    let mut out: Vec<String> = lower
        .split(['_', '-', '.', ' '])
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    if lower.contains("x86_64") {
        out.push("x86_64".into());
    }
    out
}

/// How well `name` fits `arch` (higher is better): universal 3, its own processor 2, no
/// processor named 1. Another processor: None.
fn arch_score(name: &str, arch: Arch, kind: Kind) -> Option<u8> {
    let w = words(name);
    let has = |list: &[&str]| list.iter().any(|x| w.iter().any(|y| y == x));
    if kind == Kind::Dmg && has(UNIVERSAL_WORDS) {
        return Some(3);
    }
    let own = ARCH_WORDS.iter().find(|(a, _)| *a == arch).map(|(_, l)| *l);
    if own.is_some_and(has) {
        return Some(2);
    }
    let other = ARCH_WORDS.iter().any(|(a, list)| *a != arch && has(list));
    if other || has(UNIVERSAL_WORDS) {
        return None;
    }
    Some(1)
}

/// The installer for `target` among `assets`, if there is one.
pub fn pick_asset(assets: &[Asset], target: Target) -> Option<&Asset> {
    let rule = RULES.iter().find(|r| r.kind == target.kind)?;
    let mut best: Option<(u8, &Asset)> = None;
    for a in assets {
        let lower = a.name.to_ascii_lowercase();
        if !is_plain_name(&a.name)
            || !lower.starts_with(NAME_PREFIX)
            || !rule.endings.iter().any(|e| lower.ends_with(e))
        {
            continue;
        }
        let Some(score) = arch_score(&a.name, target.arch, target.kind) else {
            continue;
        };
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, a));
        }
    }
    best.map(|(_, a)| a)
}

/// The checksum file among `assets`.
pub fn pick_sums(assets: &[Asset]) -> Option<&Asset> {
    SUMS_NAMES
        .iter()
        .find_map(|n| assets.iter().find(|a| a.name.eq_ignore_ascii_case(n)))
}

/// The signature of the checksum file `sums` among `assets` (`SHA256SUMS.txt.minisig`).
pub fn pick_sig<'a>(assets: &'a [Asset], sums: &Asset) -> Option<&'a Asset> {
    let want = format!("{}{SIG_SUFFIX}", sums.name);
    assets.iter().find(|a| a.name.eq_ignore_ascii_case(&want))
}

/// Can this release be installed from here (an installer, its checksums and their signature
/// are published)? Without them, About points to the release page instead.
pub fn installable(release: &Release, target: Option<Target>) -> bool {
    target.is_some_and(|t| pick_asset(&release.assets, t).is_some())
        && pick_sums(&release.assets).is_some_and(|s| pick_sig(&release.assets, s).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.into(),
            url: format!(
                "https://github.com/MurilloMaia/clipcraft/releases/download/v0.8.0/{name}"
            ),
            size: 10,
        }
    }

    fn names(list: &[&str]) -> Vec<Asset> {
        list.iter().map(|n| asset(n)).collect()
    }

    /// Today's names, as cargo-packager and package-macos.sh write them.
    const TODAY: &[&str] = &[
        "ClipCraft_0.8.0_universal.dmg",
        "ClipCraft_0.8.0_x64-setup.exe",
        "ClipCraft_0.8.0_x86_64.AppImage",
        "clipcraft_0.8.0_amd64.deb",
        "SHA256SUMS.txt",
        "SHA256SUMS.txt.minisig",
    ];

    fn pick(list: &[&str], kind: Kind, arch: Arch) -> Option<String> {
        pick_asset(&names(list), Target { kind, arch }).map(|a| a.name.clone())
    }

    #[test]
    fn picks_todays_asset_names() {
        let t = |k, a| pick(TODAY, k, a);
        assert_eq!(
            t(Kind::Dmg, Arch::Aarch64).as_deref(),
            Some("ClipCraft_0.8.0_universal.dmg")
        );
        assert_eq!(
            t(Kind::Dmg, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0_universal.dmg")
        );
        assert_eq!(
            t(Kind::NsisSetup, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0_x64-setup.exe")
        );
        assert_eq!(
            t(Kind::AppImage, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0_x86_64.AppImage")
        );
        assert_eq!(
            t(Kind::Deb, Arch::X86_64).as_deref(),
            Some("clipcraft_0.8.0_amd64.deb")
        );
        // No ARM build is published: nothing, never the Intel one.
        assert_eq!(t(Kind::NsisSetup, Arch::Aarch64), None);
        assert_eq!(t(Kind::AppImage, Arch::Aarch64), None);
        assert_eq!(t(Kind::Deb, Arch::Aarch64), None);
        assert_eq!(
            pick_sums(&names(TODAY)).map(|a| a.name.as_str()),
            Some("SHA256SUMS.txt")
        );
        let all = names(TODAY);
        assert_eq!(
            pick_sig(&all, pick_sums(&all).unwrap()).map(|a| a.name.as_str()),
            Some("SHA256SUMS.txt.minisig")
        );
    }

    /// A release also carries the installers under names without the version, for the
    /// website's `releases/latest/download/` links (scripts/release-assets.sh). No copy of the
    /// app may take one of those: it still picks the versioned file, on every system.
    #[test]
    fn the_website_copies_are_never_picked() {
        const COPIES: &[&str] = &[
            "Install-ClipCraft-macOS.dmg",
            "Install-ClipCraft-Windows-x64.exe",
            "Install-ClipCraft-Linux-x86_64.AppImage",
            "Install-ClipCraft-Linux-amd64.deb",
        ];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read_to_string(root.join("scripts/release-assets.sh")).unwrap();
        for copy in COPIES {
            assert!(
                script.contains(&format!("\"{copy}\"")),
                "{copy} in release-assets.sh"
            );
        }
        for kind in [Kind::Dmg, Kind::NsisSetup, Kind::AppImage, Kind::Deb] {
            for arch in [Arch::X86_64, Arch::Aarch64, Arch::Other] {
                assert_eq!(pick(COPIES, kind, arch), None);
                // Copies listed first or last: the versioned file wins either way.
                let first: Vec<&str> = COPIES.iter().chain(TODAY).copied().collect();
                let last: Vec<&str> = TODAY.iter().chain(COPIES).copied().collect();
                assert_eq!(pick(&first, kind, arch), pick(TODAY, kind, arch));
                assert_eq!(pick(&last, kind, arch), pick(TODAY, kind, arch));
            }
        }
    }

    /// Copies that don't know about signatures (0.8.0, 0.8.1: the same `pick_asset` and
    /// `pick_sums` as here) never take `SHA256SUMS.txt.minisig` for an installer or for the
    /// checksums, so a signed release still installs there as before.
    #[test]
    fn the_signature_is_never_taken_for_another_file() {
        let sig = ["SHA256SUMS.txt.minisig"];
        for kind in [Kind::Dmg, Kind::NsisSetup, Kind::AppImage, Kind::Deb] {
            for arch in [Arch::X86_64, Arch::Aarch64, Arch::Other] {
                assert_eq!(pick(&sig, kind, arch), None);
            }
        }
        assert_eq!(pick_sums(&names(&sig)), None);
        // The signature of another file isn't this one's.
        let other = names(&["SHA256SUMS.txt", "SHA256SUMS.minisig", "sums.txt.minisig"]);
        assert_eq!(pick_sig(&other, &other[0]), None);
    }

    #[test]
    fn asset_names_are_matched_tolerantly() {
        // Per-processor disk images, other spellings and cases.
        let list = [
            "ClipCraft_0.8.0_aarch64.dmg",
            "ClipCraft_0.8.0_x86_64.dmg",
            "clipcraft-0.8.0-arm64-setup.exe",
            "CLIPCRAFT_0.8.0_X64_SETUP.EXE",
            "clipcraft-0.8.0-arm64.AppImage",
            "clipcraft_0.8.0_arm64.deb",
        ];
        assert_eq!(
            pick(&list, Kind::Dmg, Arch::Aarch64).as_deref(),
            Some("ClipCraft_0.8.0_aarch64.dmg")
        );
        assert_eq!(
            pick(&list, Kind::Dmg, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0_x86_64.dmg")
        );
        assert_eq!(
            pick(&list, Kind::NsisSetup, Arch::Aarch64).as_deref(),
            Some("clipcraft-0.8.0-arm64-setup.exe")
        );
        assert_eq!(
            pick(&list, Kind::NsisSetup, Arch::X86_64).as_deref(),
            Some("CLIPCRAFT_0.8.0_X64_SETUP.EXE")
        );
        assert_eq!(
            pick(&list, Kind::AppImage, Arch::Aarch64).as_deref(),
            Some("clipcraft-0.8.0-arm64.AppImage")
        );
        assert_eq!(
            pick(&list, Kind::Deb, Arch::Aarch64).as_deref(),
            Some("clipcraft_0.8.0_arm64.deb")
        );
        // The universal image beats a per-processor one; one with no processor word is the last
        // choice.
        let list = [
            "ClipCraft_0.8.0.dmg",
            "ClipCraft_0.8.0_aarch64.dmg",
            "ClipCraft_0.8.0_universal.dmg",
        ];
        assert_eq!(
            pick(&list, Kind::Dmg, Arch::Aarch64).as_deref(),
            Some("ClipCraft_0.8.0_universal.dmg")
        );
        assert_eq!(
            pick(&list[..2], Kind::Dmg, Arch::Aarch64).as_deref(),
            Some("ClipCraft_0.8.0_aarch64.dmg")
        );
        assert_eq!(
            pick(&list[..2], Kind::Dmg, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0.dmg")
        );
        assert_eq!(
            pick(&["ClipCraft_0.8.0.AppImage"], Kind::AppImage, Arch::X86_64).as_deref(),
            Some("ClipCraft_0.8.0.AppImage")
        );
    }

    #[test]
    fn odd_asset_names_are_never_picked() {
        for bad in [
            "Other_0.8.0_universal.dmg",
            "ClipCraft_0.8.0_universal.dmg.sig",
            "ClipCraft_0.8.0_x64.exe.zip",
            "ClipCraft_0.8.0_x64.msi",
            "../ClipCraft_0.8.0_universal.dmg",
            "ClipCraft/../x_universal.dmg",
            ".ClipCraft_universal.dmg",
            "ClipCraft 0.8.0 universal.dmg",
            "ClipCraft_0.8.0_universal.dmg\u{0}",
        ] {
            assert_eq!(pick(&[bad], Kind::Dmg, Arch::Aarch64), None, "{bad}");
            assert_eq!(pick(&[bad], Kind::NsisSetup, Arch::X86_64), None, "{bad}");
        }
        // A universal AppImage or .deb doesn't exist: never taken as "this processor".
        assert_eq!(
            pick(
                &["ClipCraft_universal.AppImage"],
                Kind::AppImage,
                Arch::X86_64
            ),
            None
        );
        assert!(
            !installable(
                &Release {
                    version: "0.8.0".into(),
                    url: String::new(),
                    notes: String::new(),
                    assets: names(&TODAY[..4])
                },
                Some(Target {
                    kind: Kind::Dmg,
                    arch: Arch::Aarch64
                })
            ),
            "no checksums, no install"
        );
        assert!(
            !installable(
                &Release {
                    version: "0.8.0".into(),
                    url: String::new(),
                    notes: String::new(),
                    assets: names(&TODAY[..5])
                },
                Some(Target {
                    kind: Kind::Dmg,
                    arch: Arch::Aarch64
                })
            ),
            "checksums without a signature, no install"
        );
        assert!(installable(
            &Release {
                version: "0.8.0".into(),
                url: String::new(),
                notes: String::new(),
                assets: names(TODAY)
            },
            Some(Target {
                kind: Kind::Dmg,
                arch: Arch::Aarch64
            })
        ));
        assert!(
            !installable(
                &Release {
                    version: "0.8.0".into(),
                    url: String::new(),
                    notes: String::new(),
                    assets: names(TODAY)
                },
                None
            ),
            "built from source"
        );
    }
}
