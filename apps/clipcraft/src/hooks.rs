//! The review hooks: `CLIPCRAFT_*` environment variables that choose what a check picture
//! (`--screenshot`) shows, listed in docs/dev/testing.md (#129).
//!
//! Every hook is read through [`var`] or [`is_set`], which answer nothing unless `main` opened
//! the gate for a `--screenshot` run. So a variable left in the environment can't change a
//! normal session: open another screen, force a language, or make the shortcut self-test
//! (`CLIPCRAFT_TEST_RECORD`) quit the app on the next key press.
//!
//! The only variables read in every run are the real options in [`OPTIONS`]. The test below
//! scans the source, so a new `CLIPCRAFT_*` read can't bypass the gate.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Real options, documented in docs/dev/testing.md and read directly in every run (the list the
/// test below checks against).
#[cfg(test)]
pub const OPTIONS: &[&str] = &[
    // Another data folder (tests and check pictures always point it at a fresh folder).
    "CLIPCRAFT_DATA_DIR",
    // A debug build opens the real data folder only with this set to 1 (guard.rs, #288).
    "CLIPCRAFT_ALLOW_REAL_DATA",
    // Prints the start's timing to stderr (startup.rs, #294); changes nothing.
    "CLIPCRAFT_STARTUP_TIMING",
];

/// Open only in a `--screenshot` run (set once by `main`).
static SCREENSHOT: AtomicBool = AtomicBool::new(false);

/// The clock of a `--screenshot` run, in Unix seconds (0: the real clock).
static NOW: AtomicU64 = AtomicU64::new(0);

/// The time a `--screenshot` run shows by default: 24 Nov 2026 20:37 UTC. With the clock
/// pinned, the sample data's "32 s ago", the temporary item's countdown and "Today 20:37" come
/// out the same in every run, so two pictures of the same screen can be compared byte for byte
/// (#131).
pub const PINNED_NOW: u64 = 1_795_552_620;

/// Called once by `main`: open the gate for a `--screenshot` run, and pin its clock
/// (`CLIPCRAFT_NOW`).
pub fn enable(screenshot: bool) {
    SCREENSHOT.store(screenshot, Ordering::Relaxed);
    let pin = if screenshot {
        pinned_clock(var("CLIPCRAFT_NOW").as_deref())
    } else {
        0
    };
    NOW.store(pin, Ordering::Relaxed);
}

/// The clock a `--screenshot` run uses for `CLIPCRAFT_NOW=value`: unset gives [`PINNED_NOW`],
/// Unix seconds give that time, `real` (or anything else) the real clock (0).
fn pinned_clock(value: Option<&str>) -> u64 {
    match value.map(str::trim) {
        None | Some("") => PINNED_NOW,
        Some(v) => v.parse().unwrap_or(0),
    }
}

/// The pinned time of a `--screenshot` run (`store::now_secs` answers it); None in every other
/// run, and in tests.
pub fn now() -> Option<u64> {
    match NOW.load(Ordering::Relaxed) {
        0 => None,
        t => Some(t),
    }
}

/// The value of hook `name` (None outside `--screenshot` runs, unset, or not UTF-8).
pub fn var(name: &str) -> Option<String> {
    if !SCREENSHOT.load(Ordering::Relaxed) {
        return None;
    }
    std::env::var(name).ok()
}

/// Is hook `name` set (to anything)? Always false outside `--screenshot` runs.
pub fn is_set(name: &str) -> bool {
    SCREENSHOT.load(Ordering::Relaxed) && std::env::var_os(name).is_some()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    /// Read only by `cargo test` code (`#[cfg(test)]`), never by the app itself.
    const TEST_ONLY: &[&str] = &[
        // store.rs: the local-dates test runs itself in a subprocess per time zone.
        "CLIPCRAFT_TEST_ZONE",
        "CLIPCRAFT_TEST_PRINT",
        // x11_front.rs: the X11 front-window test, run by CI under Xvfb.
        "CLIPCRAFT_TEST_X11_FRONT",
        // store.rs: the ignored test that fills a data folder to measure startup by hand.
        "CLIPCRAFT_SYNTH_DIR",
        "CLIPCRAFT_SYNTH_CLIPS",
        "CLIPCRAFT_SYNTH_FOLDERS",
        // text_index.rs: how many items the large-history benchmark makes (#234).
        "CLIPCRAFT_BENCH_ITEMS",
    ];

    /// Environment reads whose name isn't a literal, outside this file: (file, argument).
    /// None of them can name a `CLIPCRAFT_*` variable.
    const NON_LITERAL_READS: &[(&str, &str)] = &[
        // Windows: "ProgramFiles", "ProgramFiles(x86)" and "LOCALAPPDATA".
        ("app_picker.rs", "v"),
    ];

    fn sources() -> Vec<(String, String)> {
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        // `settings_ui/` is one module per Settings section.
        let mut files: Vec<_> = [dir.to_path_buf(), dir.join("settings_ui")]
            .iter()
            .flat_map(|d| std::fs::read_dir(d).unwrap())
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "rs"))
            .collect();
        files.sort();
        files
            .into_iter()
            .map(|p| {
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                (name, std::fs::read_to_string(&p).unwrap())
            })
            .collect()
    }

    /// Every `"CLIPCRAFT_…"` string literal in `code`.
    fn names(code: &str) -> BTreeSet<String> {
        regex::Regex::new(r#""(CLIPCRAFT_[A-Z0-9_]+)""#)
            .unwrap()
            .captures_iter(code)
            .map(|c| c[1].to_string())
            .collect()
    }

    /// The argument of every `env::var(…)`, `env::var_os(…)` in `code`, as written.
    fn env_reads(code: &str) -> Vec<String> {
        regex::Regex::new(r"env::var(?:_os)?\s*\(\s*([^()]*?)\s*\)")
            .unwrap()
            .captures_iter(code)
            .map(|c| c[1].to_string())
            .collect()
    }

    /// The app (test code left out) reads a `CLIPCRAFT_*` variable from the environment only
    /// through the `--screenshot` gate, or when it is a real option in `OPTIONS`; and every one
    /// is documented in docs/dev/testing.md.
    #[test]
    fn every_clipcraft_variable_is_an_option_or_behind_the_screenshot_gate() {
        let docs = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/dev/testing.md"
        ))
        .unwrap();
        let mut hooks = BTreeSet::new();
        let mut everywhere = BTreeSet::new();
        let mut problems = Vec::new();
        for (file, src) in sources() {
            if file == "hooks.rs" {
                // The gate itself (and this test, with its made-up names).
                continue;
            }
            everywhere.extend(names(&src));
            let code = crate::i18n::coverage::code_only(&src);
            for arg in env_reads(&code) {
                let lit = arg.strip_prefix('"').and_then(|a| a.strip_suffix('"'));
                match lit {
                    Some(name) if name.starts_with("CLIPCRAFT_") => {
                        if !super::OPTIONS.contains(&name) {
                            problems.push(format!(
                                "{file}: reads {name} directly; use crate::hooks::var / is_set, \
                                 or add it to OPTIONS if it is a real option"
                            ));
                        }
                    }
                    Some(_) => {}
                    None if NON_LITERAL_READS.contains(&(file.as_str(), arg.as_str())) => {}
                    None => problems.push(format!(
                        "{file}: env::var({arg}) with a name that isn't a literal; read hooks \
                         through crate::hooks::var"
                    )),
                }
            }
            hooks.extend(
                names(&code)
                    .into_iter()
                    .filter(|n| !super::OPTIONS.contains(&n.as_str())),
            );
        }
        for name in super::OPTIONS
            .iter()
            .copied()
            .chain(hooks.iter().map(String::as_str))
        {
            if !docs.contains(&format!("`{name}")) {
                problems.push(format!("{name} isn't documented in docs/dev/testing.md"));
            }
        }
        // What only test code reads must be in TEST_ONLY (and documented there too).
        for name in &everywhere {
            if !super::OPTIONS.contains(&name.as_str())
                && !hooks.contains(name)
                && !TEST_ONLY.contains(&name.as_str())
            {
                problems.push(format!("{name} is read only by tests; add it to TEST_ONLY"));
            }
        }
        for name in TEST_ONLY {
            if !docs.contains(&format!("`{name}")) {
                problems.push(format!("{name} isn't documented in docs/dev/testing.md"));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
        // The scan does find the hooks (it would pass vacuously otherwise).
        for name in [
            "CLIPCRAFT_TEST_RECORD",
            "CLIPCRAFT_START_TAB",
            "CLIPCRAFT_LANG",
        ] {
            assert!(hooks.contains(name), "{name} not found by the scan");
        }
    }

    /// The scan's own pieces, on made-up source.
    #[test]
    fn the_scan_sees_direct_reads() {
        let code = r#"let a = std::env::var("CLIPCRAFT_X").ok(); let b = std::env::var_os( k );"#;
        assert_eq!(env_reads(code), vec![r#""CLIPCRAFT_X""#, "k"]);
        assert_eq!(
            names(code).into_iter().collect::<Vec<_>>(),
            vec!["CLIPCRAFT_X".to_string()]
        );
    }

    /// Outside a `--screenshot` run (as in every test: none opens the gate) a hook reads as
    /// unset even when the variable is there (`PATH` always is).
    #[test]
    fn hooks_are_unset_without_screenshot() {
        assert!(std::env::var_os("PATH").is_some());
        assert_eq!(super::var("PATH"), None);
        assert!(!super::is_set("PATH"));
    }

    /// The clock is pinned only in a `--screenshot` run: never in tests (none opens the gate),
    /// so `now_secs` is the real clock there, as in a normal session.
    #[test]
    fn the_clock_is_real_without_screenshot() {
        assert_eq!(super::now(), None);
        let real = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert!(crate::store::now_secs().abs_diff(real) <= 5);
    }

    /// `CLIPCRAFT_NOW`: unset pins the default time, Unix seconds pin that time, `real` keeps
    /// the real clock.
    #[test]
    fn clipcraft_now_values() {
        assert_eq!(super::pinned_clock(None), super::PINNED_NOW);
        assert_eq!(super::pinned_clock(Some("")), super::PINNED_NOW);
        assert_eq!(super::pinned_clock(Some(" 1700000000 ")), 1_700_000_000);
        assert_eq!(super::pinned_clock(Some("real")), 0);
        assert_eq!(super::pinned_clock(Some("0")), 0);
    }
}
