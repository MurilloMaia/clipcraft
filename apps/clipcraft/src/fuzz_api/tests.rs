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
