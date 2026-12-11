use super::*;

fn asset(name: &str) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://github.com/MurilloMaia/clipcraft/releases/download/v0.8.0/{name}"),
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
