//! The entry points of the fuzz targets in `fuzz/` (see `fuzz/README.md`): one function per
//! parser of a file or answer that comes from outside, taking raw bytes and checking what must
//! hold for any input. A panic here is a bug in the parser.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpora (`fuzz/corpus/<target>/`) through the same functions, so
//! a crash input saved there stays fixed.
//!
//! A target of a parser that lives in a crate is next to that crate instead (`color`:
//! `crates/clipcraft-color/fuzz`, `settings_file`: `crates/clipcraft-model/fuzz`, each with its
//! own entry point and corpus test).

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::importer;
use crate::store::{Settings, Store};
use crate::update::{self, Outcome};
use crate::update_install::{self, Arch, Kind, Target};

/// What a fuzz target runs on each input.
pub type Entry = fn(&[u8]);

/// The fuzz targets, by name (the file names in `fuzz/fuzz_targets/`).
pub const TARGETS: &[(&str, Entry)] = &[
    ("merge_snippets", merge_snippets),
    ("release_json", release_json),
    ("sha256sums", sha256sums),
    ("minisig", minisig),
    ("transfer_sources", transfer_sources),
    ("history_search", history_search),
];

/// A snippets file someone picks (Edit Snippets → Import, or the welcome): ClipCraft's JSON
/// export, a ClipCraft backup, or Clipy's XML export. Read (the reading itself is the
/// `import_snippets` target of `clipcraft-import`), merged into an empty store, then exported and
/// read back in: that adds nothing (an export never makes copies of itself). This half needs the
/// store and the shortcut rule, so its target stays here.
pub fn merge_snippets(data: &[u8]) {
    // `read_snippets_file` reads the file as UTF-8 text; anything else is refused there.
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(file) = importer::parse_snippets(text) else {
        return;
    };
    let mut store = Store::empty(None);
    let mut first = importer::merge_folders(&mut store, file, None);
    // Said yes to the shortcuts it came with: only ones the rule allows are ever set.
    first.turned_on = importer::turn_on_shortcuts(&mut store, &first.offered);
    let _ = importer::imported_message(&first, None);
    for f in &store.folders {
        // A file never makes a snippet the own of a tool paired here (#316).
        for sn in &f.snippets {
            assert!(
                sn.origin.as_ref().is_none_or(|o| o.client_id.is_empty()),
                "an imported snippet carries the id of a paired tool"
            );
        }
        for hk in std::iter::once(&f.hotkey).chain(f.snippets.iter().map(|s| &s.hotkey)) {
            assert!(
                hk.is_empty() || crate::hotkeys::check_shortcut(hk).is_ok(),
                "an imported shortcut the rule refuses was set: {hk}"
            );
        }
    }

    let export = importer::export_json(&store, &store.folders).expect("an export is written");
    let export = std::str::from_utf8(&export).expect("an export is UTF-8");
    let again = importer::parse_snippets(export);
    if store.folders.is_empty() {
        return;
    }
    let again = again.expect("an export reads back");
    let before = (store.folders.len(), snippet_count(&store));
    let r = importer::merge_folders(&mut store, again, None);
    assert_eq!(
        (r.new_folders, r.snippets),
        (0, 0),
        "an export read back into its own store adds nothing"
    );
    assert_eq!(before, (store.folders.len(), snippet_count(&store)));
}

fn snippet_count(store: &Store) -> usize {
    store.folders.iter().map(|f| f.snippets.len()).sum()
}

/// A file someone picks in Settings → Backup & data (#217): a backup, or what any source reads
/// (Clipy's XML, text, CSV, JSON, and Maccy's database; the reading itself is the
/// `import_sources` target of `clipcraft-import`). Whatever reads is added to a store that
/// already has items: nothing that was there changes, and adding the same file again adds
/// nothing. This half needs the store, so its target stays here.
pub fn transfer_sources(data: &[u8]) {
    use crate::sources::ImportSource;
    let mut parsed = Vec::new();
    if let Ok(text) = std::str::from_utf8(data) {
        for s in crate::sources::SOURCES {
            if let Ok(p) = s.parse_text(text) {
                parsed.push(p);
            }
        }
        if let Ok(b) = crate::backup::parse_backup(text) {
            let _ = crate::backup::settings_changes(
                &Settings::default(),
                &b.settings
                    .as_ref()
                    .and_then(|v| {
                        crate::backup::restored_settings(&Settings::default(), v, 0, |_| 0)
                    })
                    .map(|(s, _)| s)
                    .unwrap_or_default(),
            );
            parsed.push(b.parsed);
        }
    } else if data.starts_with(b"SQLite format 3\0") {
        let dir = std::env::temp_dir().join(format!("clipcraft-fuzz-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("Storage.sqlite");
        if std::fs::write(&file, data).is_ok()
            && let Ok(p) = crate::sources::Maccy.parse_file(&file, &crate::sources::AppHost)
        {
            parsed.push(p);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    for p in parsed {
        let mut store = Store::empty(None);
        store.add_text("already here".into());
        let mine = store.clips[0].clone();
        let again = crate::sources::Parsed {
            folders: crate::importer::SnippetsFile {
                folders: p.folders.folders.clone(),
                pictures: Default::default(),
            },
            history: p.history.clone(),
            unusable: 0,
        };
        let plan = crate::transfer::preview(&mut store, &p);
        let done = crate::transfer::apply(&mut store, p);
        assert_eq!(done.history, plan.history, "the preview says what is done");
        assert_eq!(done.snippets.snippets, plan.snippets.snippets);
        let kept = store.clips.iter().find(|c| c.id == mine.id).expect("kept");
        assert_eq!((kept.created, kept.pinned), (mine.created, mine.pinned));
        let second = crate::transfer::apply(&mut store, again);
        assert_eq!(second.history.add, 0, "the same file adds no history twice");
        assert_eq!(second.snippets.snippets, 0, "nor snippets");
    }
}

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
        let Outcome::Available(release) = update::decide(data, current) else {
            continue;
        };
        assert!(update::is_newer(&release.version, current));
        assert!(release.url.is_empty() || update::is_release_page(&release.url));
        for a in &release.assets {
            assert!(update::is_release_download(&a.url), "{a:?}");
        }
        for target in TARGETS_TO_PICK {
            if let Some(a) = update_install::pick_asset(&release.assets, target) {
                assert!(update_install::is_plain_name(&a.name), "{a:?}");
            }
            let _ = update_install::installable(&release, Some(target));
        }
        let _ = update_install::pick_sums(&release.assets);
        // Kept in settings.json until it is installed: it reads back the same.
        let json = serde_json::to_string(&release).expect("a release is written");
        let back: update::Release = serde_json::from_str(&json).expect("a release reads back");
        assert_eq!(back, release);
    }
    // The link checks, on any text (a redirect's Location, a hand-edited settings.json).
    let text = String::from_utf8_lossy(data);
    let _ = update::is_release_page(&text);
    let _ = update::is_release_download(&text);
    let _ = update_install::allowed_url(&text, &update_install::Net::REAL);
}

/// A release's `SHA256SUMS.txt`, as "Download and install" reads it (as lossy UTF-8). Every
/// name kept is a plain file name, and is found again by its own name.
pub fn sha256sums(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let Ok(sums) = update_install::parse_sums(&text) else {
        return;
    };
    for (name, sum) in &sums {
        assert!(!name.is_empty() && name.trim() == name, "{name:?}");
        assert!(!name.contains(['/', '\\']), "{name:?}");
        assert_eq!(update_install::expected_sum(&sums, name), Some(*sum));
    }
    for name in ["ClipCraft_0.8.0_universal.dmg", "SHA256SUMS.txt"] {
        let _ = update_install::expected_sum(&sums, name);
        let _ = update_install::expected_sum(&sums, &name.to_uppercase());
    }
}

/// What an AI tool with a history grant types as a search (#317): the first byte picks the mode
/// and a filter, the rest is the search text (as lossy UTF-8, cut to the length the bridge
/// allows), which may be a pattern written to be slow or huge. Run against a history that holds
/// items that may be shared and one of each kind that may not. Whatever the text is: no panic,
/// nothing is listed, counted or found by id that may not be shared, and a page is within its
/// limit.
pub fn history_search(data: &[u8]) {
    use crate::ai_bridge::history;
    use clipcraft_bridge::ai::MAX_QUERY_CHARS;
    use clipcraft_bridge::history::{HistoryMode, HistorySearch};
    use clipcraft_bridge::protocol::{ErrorCode, Reply};
    use clipcraft_model::{Clip, ClipData, Sensitive};

    let Some((flags, rest)) = data.split_first() else {
        return;
    };
    let query: String = String::from_utf8_lossy(rest)
        .chars()
        .take(MAX_QUERY_CHARS)
        .collect();
    let clip = |id: u64, text: &str| Clip {
        id,
        data: ClipData::Text(text.into()),
        hash: id,
        created: 1_000 + id,
        last_used: 0,
        uses: 0,
        pinned: false,
        sensitive: None,
        expires_at: None,
        name: None,
        first_copied: 0,
        copies: 1,
        source: None,
        lang: None,
        pin_order: 0,
        rich: None,
        ocr_text: None,
        ocr_failed: None,
        snippet: None,
    };
    let mut hidden = clip(3, "sensitive hunter2 password");
    hidden.sensitive = Some(Sensitive::Password);
    let mut temporary = clip(4, "temporary hunter2 text");
    temporary.expires_at = Some(u64::MAX);
    let mut picture = clip(5, "");
    picture.data = ClipData::Image {
        width: 1,
        height: 1,
    };
    picture.ocr_text = Some("hunter2 in a picture".into());
    let mut store = Store::empty(None);
    store.clips = vec![
        clip(1, "meeting notes for Monday, plain words"),
        clip(2, "select * from users where id = 7"),
        hidden,
        temporary,
        picture,
        clip(6, "4111 1111 1111 1111"),
        clip(7, "ghp_abcdefghijklmnop1234"),
    ];
    let store = std::sync::Mutex::new(store);

    let p = HistorySearch {
        query: Some(query),
        mode: match flags % 4 {
            0 => None,
            1 => Some(HistoryMode::Exact),
            2 => Some(HistoryMode::Fuzzy),
            _ => Some(HistoryMode::Pattern),
        },
        since: None,
        until: None,
        source_app: None,
        pinned: (flags & 0b100 != 0).then_some(flags & 0b1000 != 0),
        limit: 1 + u32::from(*flags >> 4),
        cursor: None,
    };
    if p.check().is_err() {
        return;
    }
    match history::search(&store, &p) {
        Ok(Reply::HistoryPage(page)) => {
            assert!(page.items.len() <= p.limit as usize);
            assert!(page.total <= 2, "only two items may be shared");
            for it in &page.items {
                assert!(
                    matches!(it.id, 1 | 2),
                    "an item that may not be shared: {}",
                    it.id
                );
                assert!(!it.preview.contains("hunter2"));
            }
        }
        Ok(other) => panic!("not a page: {other:?}"),
        Err(e) => assert_eq!(e.code, ErrorCode::BadRequest),
    }
    for id in 3..=7 {
        let e = history::get(&store, id, 100).expect_err("an item that may not be shared");
        assert_eq!(e.code, ErrorCode::NotFound);
    }
}

/// A release's `SHA256SUMS.txt.minisig`, as "Download and install" reads it (as lossy UTF-8),
/// checked against the keys built into the app. Nobody fuzzing holds a release key, so nothing
/// may ever pass: not as the signature of a fixed file, nor of the input itself.
pub fn minisig(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let keys = update_install::SIGNING_KEYS;
    for sums in [
        b"".as_slice(),
        b"0000  ClipCraft_0.8.0_universal.dmg\n",
        data,
    ] {
        assert!(update_install::verify_sums(sums, &text, keys, "SHA256SUMS.txt", "0.8.0").is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every seed and every saved crash input still goes through its target without a panic.
    #[test]
    fn the_fuzz_corpora_still_pass() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/corpus");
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

    /// Every fuzz target, in `fuzz/` or next to a crate (`crates/<name>/fuzz`, `apps/<name>/fuzz`), is a line of the
    /// workflow's list of targets (its matrix is made from it) with the folder it is in, so none goes unrun; and each crate's own fuzz
    /// crate is kept out of the workspace.
    #[test]
    fn every_fuzz_target_runs_in_the_workflow() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let workflow = std::fs::read_to_string(root.join(".github/workflows/fuzz.yml")).unwrap();
        let mut fuzz_dirs = vec!["fuzz".to_string()];
        for parent in ["apps", "crates"] {
            for entry in std::fs::read_dir(root.join(parent)).unwrap() {
                let name = entry.unwrap().file_name().to_string_lossy().into_owned();
                if root
                    .join(format!("{parent}/{name}/fuzz/Cargo.toml"))
                    .is_file()
                {
                    fuzz_dirs.push(format!("{parent}/{name}/fuzz"));
                }
            }
        }
        let mut targets = 0;
        for dir in fuzz_dirs {
            for file in std::fs::read_dir(root.join(&dir).join("fuzz_targets")).unwrap() {
                let file = file.unwrap().path();
                let name = file.file_stem().unwrap().to_string_lossy().into_owned();
                let line = format!("{{ target: {name}, dir: {dir} }}");
                assert!(workflow.contains(&line), "fuzz.yml has no `{line}`");
                targets += 1;
            }
        }
        assert_eq!(workflow.matches("{ target: ").count(), targets);
        let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
        assert!(manifest.contains(r#"exclude = ["crates/*/fuzz"]"#));
    }

    #[derive(Debug, PartialEq, Eq, serde::Deserialize)]
    struct Dependency {
        name: String,
        rename: Option<String>,
        target: Option<String>,
        kind: Option<String>,
        req: String,
        uses_default_features: bool,
        features: std::collections::BTreeSet<String>,
    }

    fn dependencies(directory: &std::path::Path, package: &str) -> Vec<Dependency> {
        let output = std::process::Command::new(env!("CARGO"))
            .current_dir(directory)
            .args([
                "metadata",
                "--offline",
                "--no-deps",
                "--format-version",
                "1",
            ])
            .output()
            .expect("run cargo metadata");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mut metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        // A workspace lists every member; the app is one of them.
        let package = metadata["packages"]
            .as_array_mut()
            .and_then(|all| all.iter_mut().find(|p| p["name"] == package))
            .unwrap_or_else(|| panic!("no package {package} in {}", directory.display()));
        serde_json::from_value(package["dependencies"].take()).unwrap()
    }

    /// The fuzz crate builds the app's source with the same dependency versions and features.
    #[test]
    fn the_fuzz_crate_matches_the_app() {
        let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let root = app.join("../..");
        let fuzz = std::fs::read_to_string(root.join("fuzz/Cargo.toml")).unwrap();
        for (name, _) in TARGETS {
            assert!(root.join(format!("fuzz/fuzz_targets/{name}.rs")).is_file());
            assert!(fuzz.contains(&format!("name = \"{name}\"")), "{name}");
        }
        let fuzz_deps = dependencies(&root.join("fuzz"), "clipcraft-fuzz");
        for dep in dependencies(app, "clipcraft")
            .into_iter()
            .filter(|d| d.kind.as_deref() != Some("dev"))
        {
            let matching = fuzz_deps
                .iter()
                .find(|d| {
                    d.name == dep.name
                        && d.rename == dep.rename
                        && d.target == dep.target
                        && d.kind == dep.kind
                })
                .unwrap_or_else(|| panic!("missing dependency in fuzz/Cargo.toml: {dep:?}"));
            assert_eq!(
                &dep, matching,
                "{} differs between apps/clipcraft/Cargo.toml and fuzz/Cargo.toml",
                dep.name
            );
        }
    }
}
