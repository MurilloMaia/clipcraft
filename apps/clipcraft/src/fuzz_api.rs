//! The entry points of the fuzz targets in `fuzz/` (see `fuzz/README.md`): one function per
//! parser of a file or answer that comes from outside, taking raw bytes and checking what must
//! hold for any input. A panic here is a bug in the parser.
//!
//! Built only for the fuzz crate (`cfg(fuzzing)`, set by `cargo fuzz`) and for the tests, which
//! run every file of the seed corpora (`fuzz/corpus/<target>/`) through the same functions, so
//! a crash input saved there stays fixed.
//!
//! A target of a parser that lives in a crate is next to that crate instead (`color`:
//! `crates/clipcraft-color/fuzz`, `settings_file`: `crates/clipcraft-model/fuzz`,
//! `release_json`, `sha256sums` and `minisig`: `crates/clipcraft-update/fuzz`, each with its own
//! entry point and corpus test).

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a fuzz entry point reports a broken invariant by panicking: that is how the fuzzer (and the corpus test) see a bug; it is not built into the app"
)]

use crate::importer;
use crate::store::{Settings, Store};

/// What a fuzz target runs on each input.
pub type Entry = fn(&[u8]);

/// The fuzz targets, by name (the file names in `fuzz/fuzz_targets/`).
pub const TARGETS: &[(&str, Entry)] = &[
    ("merge_snippets", merge_snippets),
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

#[cfg(test)]
mod tests;
