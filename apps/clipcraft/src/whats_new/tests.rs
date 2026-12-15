use super::*;

const SAMPLE: &str = "# Changelog\n\
\n\
## [Unreleased]\n\
\n\
### Added\n\
- Not out yet.\n\
\n\
## [0.2.0] - 2026-02-03\n\
\n\
### Added\n\
- **Bold** start, with a [link](https://example.com/x) and `code`.\n\
- A line that goes on\n  over a second line.\n\
\n\
### Fixed\n\
- A fix.\n\
\n\
## [0.1.0] - 2026-01-02\n\
\n\
- A line with no group.\n";

#[test]
fn versions_come_newest_first_without_unreleased() {
    let v = parse(SAMPLE);
    let names: Vec<&str> = v.iter().map(|v| v.version.as_str()).collect();
    assert_eq!(names, ["0.2.0", "0.1.0"]);
    assert_eq!(v[0].date, "2026-02-03");
    let groups: Vec<&str> = v[0].groups.iter().map(|(g, _)| g.as_str()).collect();
    assert_eq!(groups, ["Added", "Fixed"]);
    assert_eq!(
        v[0].groups[0].1[1],
        "A line that goes on over a second line."
    );
    // A line before any group heading still shows.
    assert_eq!(
        v[1].groups,
        [(String::new(), vec!["A line with no group.".to_string()])]
    );
}

#[test]
fn a_line_is_shown_as_plain_text() {
    assert_eq!(
        plain("**Bold** start, with a [link](https://example.com/x) and `code`."),
        "Bold start, with a link and code."
    );
    // A bracket that is no link stays.
    assert_eq!(plain("a [b] c (d)"), "a [b] c (d)");
    assert_eq!(plain("[unfinished](x"), "[unfinished](x");
    // Brackets that are key names, before a real link, stay as written (#445).
    assert_eq!(
        plain("⌘[ ⌘] change group (see [the doc](docs/x.md))."),
        "⌘[ ⌘] change group (see the doc)."
    );
}

/// The changelog compiled in is the real one, and every released version reads from it: a
/// heading or list style the parser misses would drop a version or its lines.
#[test]
fn the_bundled_changelog_reads_completely() {
    let headings = CHANGELOG
        .lines()
        .filter(|l| l.starts_with("## [") && !l.starts_with("## [Unreleased]"))
        .count();
    let all = versions();
    assert_eq!(all.len(), headings);
    assert!(all.len() > 20, "{} versions", all.len());
    for v in all {
        assert!(
            jiff::civil::Date::strptime("%Y-%m-%d", &v.date).is_ok(),
            "{}: date {:?}",
            v.version,
            v.date
        );
        assert!(!v.groups.is_empty(), "{} has no lines", v.version);
        for (_, lines) in &v.groups {
            for line in lines {
                let shown = plain(line);
                assert!(!shown.contains("](") && !shown.contains("**"), "{shown}");
            }
        }
    }
    // Newest first, and this build's own version is among them.
    let semver = |s: &str| -> Vec<u32> { s.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    assert!(
        all.windows(2)
            .all(|w| semver(&w[0].version) > semver(&w[1].version))
    );
    assert!(all.iter().any(|v| v.version == env!("CARGO_PKG_VERSION")));
}

#[test]
fn the_notice_comes_once_after_an_update_and_never_on_a_new_install() {
    // A new install: nothing to compare with.
    assert!(!notice_due(None, "0.22.0", true));
    // A settings file from before 0.22.0: updated from an older version.
    assert!(notice_due(None, "0.22.0", false));
    assert!(notice_due(Some("0.21.0"), "0.22.0", false));
    // Already said for this version.
    assert!(!notice_due(Some("0.22.0"), "0.22.0", false));
}

/// `whats_new_seen` is new in 0.22.0: an older settings file reads with none (so its person is
/// told once), the file leaves it out until it is set, and a set one is kept.
#[test]
fn the_seen_version_is_kept_and_older_files_still_load() {
    let old: clipcraft_model::Settings =
        serde_json::from_str(include_str!("../testdata/settings-0.14.0.json")).unwrap();
    assert_eq!(old.whats_new_seen, None);
    let mut st = clipcraft_model::Settings::default();
    let file = serde_json::to_string(&st).unwrap();
    assert!(!file.contains("whats_new_seen"), "left out while unset");
    st.whats_new_seen = Some("0.22.0".to_string());
    let back: clipcraft_model::Settings =
        serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
    assert_eq!(back.whats_new_seen.as_deref(), Some("0.22.0"));
}
