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
mod tests;
