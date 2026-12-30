//! `--screenshot` runs (check pictures): the sample data, the review-only `CLIPCRAFT_*` hooks
//! that choose the screen, the dialog or the state to draw, and taking the picture.
//!
//! Every hook is read through `crate::hooks::var` / `is_set`, which give nothing outside a
//! `--screenshot` run (#129); docs/dev/testing.md lists them.

use crate::app::{ShelfApp, Tab};
use crate::history_ui::Filter;
use crate::hotkeys::HotAction;
use crate::platform;
use crate::shortcuts::RecKey;
use crate::store::Store;
use crate::sync::LockExt;
use eframe::egui;
use std::sync::Arc;
#[cfg(not(feature = "app-store"))]
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// A `--screenshot` run's progress, and the hooks it keeps applying.
pub(crate) struct CheckRun {
    /// Frames run so far (the picture is first asked for at frame 120).
    pub(crate) frames: u32,
    /// Asking egui for the picture, again if it doesn't come, and giving up (#150).
    pub(crate) wait: ShotWait,
    /// Which of "a picture arrived" and "the deadline passed" ends the run.
    pub(crate) finish: Arc<Finish>,
    /// Whether the watchdog thread was started (only `main` starts it, #166).
    pub(crate) watchdog_armed: bool,
    /// Check pictures only: CLIPCRAFT_GALLERY=1 draws the components gallery instead of the app.
    pub(crate) gallery: bool,
    /// Check pictures only: CLIPCRAFT_TOAST=success|info|error|temporary|undo keeps that toast showing.
    pub(crate) demo_toast: Option<String>,
}

impl CheckRun {
    pub(crate) fn new(gallery: bool, demo_toast: Option<String>) -> Self {
        Self {
            frames: 0,
            wait: ShotWait::new(Instant::now()),
            finish: Arc::new(Finish::default()),
            watchdog_armed: false,
            gallery,
            demo_toast,
        }
    }
}

/// The frame the picture is first asked for, once the window has settled.
const FIRST_REQUEST_FRAME: u32 = 120;
/// Ask again when no picture came this many frames after asking…
const RETRY_FRAMES: u32 = 60;
/// …or this long after asking, whichever comes first.
const RETRY_AFTER: Duration = Duration::from_secs(2);
/// A run with no picture by then fails instead of hanging (#150).
const DEADLINE: Duration = Duration::from_secs(30);
/// The watchdog thread's margin over [`DEADLINE`], for when frames stop coming altogether.
const WATCHDOG_GRACE: Duration = Duration::from_secs(5);
/// The exit status of a run that timed out (1 is a picture that couldn't be saved).
const TIMED_OUT: i32 = 2;

/// What a frame of a `--screenshot` run does about the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShotStep {
    /// Nothing yet: the window is settling, or a request is still in flight.
    Wait,
    /// Ask egui for the picture (the first time, or again).
    Request,
    /// No picture came in time: fail the run.
    GiveUp,
}

/// When to ask egui for the picture, and when to stop waiting for it.
///
/// egui 0.37 can lose a request without a word. The frame that carries it may never be
/// painted: a window that doesn't get its redraws (an inactive one behind other windows, or
/// one starved under load) gets only logic passes, which leave the request queued. The
/// renderer drops it with only a log line when it has no surface or render state, the surface
/// is zero-sized or can't be recreated, its format can't be read back, or mapping the
/// read-back buffer fails. And the read-back completes only on a later GPU poll, which only
/// the next painted frame makes. So the request is sent again after a while, and the run
/// fails after [`DEADLINE`] instead of hanging (#150). Kept apart from the window, so the
/// timing is tested without one.
#[derive(Debug)]
pub(crate) struct ShotWait {
    started: Instant,
    /// The frame and time of the last request, if any.
    last: Option<(u32, Instant)>,
    /// Requests sent so far.
    pub(crate) requests: u32,
}

impl ShotWait {
    pub(crate) fn new(started: Instant) -> Self {
        Self {
            started,
            last: None,
            requests: 0,
        }
    }

    /// The step for frame `frame` (counted from 1) at `now`.
    pub(crate) fn step(&mut self, frame: u32, now: Instant) -> ShotStep {
        if now.saturating_duration_since(self.started) >= DEADLINE {
            return ShotStep::GiveUp;
        }
        let due = match self.last {
            None => frame >= FIRST_REQUEST_FRAME,
            Some((at_frame, at)) => {
                frame.saturating_sub(at_frame) >= RETRY_FRAMES
                    || now.saturating_duration_since(at) >= RETRY_AFTER
            }
        };
        if !due {
            return ShotStep::Wait;
        }
        self.last = Some((frame, now));
        self.requests += 1;
        ShotStep::Request
    }
}

/// Lets exactly one of "a picture arrived" and "the deadline passed" end the run: a second
/// picture (from a request sent again) is ignored, and the deadline never cuts a save short.
#[derive(Debug, Default)]
pub(crate) struct Finish(AtomicU8);

impl Finish {
    const WAITING: u8 = 0;
    const SAVING: u8 = 1;
    const TIMED_OUT: u8 = 2;

    /// A picture arrived: true if it is the one to save.
    pub(crate) fn claim_save(&self) -> bool {
        self.claim(Self::SAVING)
    }

    /// The deadline passed: true if the run should fail now (no picture is being saved).
    pub(crate) fn claim_timeout(&self) -> bool {
        self.claim(Self::TIMED_OUT)
    }

    fn claim(&self, to: u8) -> bool {
        self.0
            .compare_exchange(Self::WAITING, to, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
}

/// The message of a run that timed out, with the requests sent when a frame noticed it.
fn timeout_message(requests: Option<u32>) -> String {
    let detail = match requests {
        Some(n) => format!("{n} request(s) sent to the renderer"),
        None => "no frame ran to notice".to_owned(),
    };
    format!(
        "screenshot timed out: no picture after {} s ({detail})",
        DEADLINE.as_secs()
    )
}

/// Fails the run from its own thread a little after [`DEADLINE`], for when no frame runs at
/// all to notice it (for example, the event loop is stuck waiting on the window system).
pub(crate) fn start_watchdog(finish: Arc<Finish>) {
    let spawned = std::thread::Builder::new()
        .name("screenshot-watchdog".into())
        .spawn(move || {
            std::thread::sleep(DEADLINE + WATCHDOG_GRACE);
            if finish.claim_timeout() {
                eprintln!("{}", timeout_message(None));
                std::process::exit(TIMED_OUT);
            }
        });
    if let Err(e) = spawned {
        eprintln!("could not start the screenshot watchdog: {e}");
    }
}

/// The error the CLIPCRAFT_BANNER check pictures show.
const SAMPLE_ERROR: &str = "sample error";

/// What `CLIPCRAFT_RULES=on|all` sets up (see docs/dev/testing.md).
fn sample_rules(s: &mut Store, mode: &str) {
    use clipcraft_model::rules::{RuleAction, RuleEntry, SensitiveRule};
    if !matches!(mode, "on" | "all") {
        return;
    }
    let r = &mut s.settings.sensitive_rules;
    r.set_builtin("password", false);
    r.0.push(RuleEntry::Rule(SensitiveRule::catalog(
        "cpf",
        RuleAction::AiOnly,
    )));
    r.0.push(RuleEntry::Rule(SensitiveRule::catalog(
        "iban",
        RuleAction::AiOnly,
    )));
    r.0.push(RuleEntry::Rule(SensitiveRule::custom(
        "u-1".into(),
        "Order IDs",
        "Our order numbers",
        r"ACME-\d{6}",
        RuleAction::Sensitive,
    )));
    if mode == "all" {
        r.0.push(RuleEntry::Rule(SensitiveRule::custom(
            "u-2".into(),
            "Broken",
            "",
            "ACME-(",
            RuleAction::Sensitive,
        )));
        r.0.push(RuleEntry::Unread(
            serde_json::json!({"id": "ssn", "kind": "smart"}),
        ));
    }
    // What the old "Don't save text like this" list held: a preset, a word and a pattern.
    for p in [r"^\d{6}$", "(?i)password", r"\bINTERNAL-\d+"] {
        s.settings.add_dont_save_pattern(p);
    }
    if mode == "all" {
        s.settings.add_dont_save_pattern("(");
    }
}

/// What `CLIPCRAFT_AI_TOOLS=on|empty|trust` sets up (see docs/dev/testing.md).
fn sample_ai_tools(s: &mut Store, mode: &str) {
    use clipcraft_model::ai_tools::{Grant, Scope, activity::Entry};
    if !matches!(mode, "on" | "empty" | "trust") {
        return;
    }
    let now = crate::store::now_secs();
    let ts = jiff::Timestamp::from_second(i64::try_from(now).unwrap_or(0)).unwrap_or_default();
    s.settings.ai_tools.enabled = true;
    if mode == "empty" {
        return;
    }
    let ai = &mut s.settings.ai_tools;
    ai.add_client(
        "Claude Desktop",
        &[
            (Scope::Control, Grant::Always),
            (Scope::SnippetsRead, Grant::Always),
            (Scope::SnippetsWrite, Grant::Never),
            // 1 day, 2 hours, 5 minutes left.
            (Scope::HistoryRead, Grant::Until(now + 26 * 3_600 + 5 * 60)),
        ],
        ts,
    );
    ai.add_client(
        "Cursor",
        &[(Scope::SnippetsRead, Grant::Until(now + 40 * 60))],
        ts,
    );
    // How their file tools find their files (#358): one asks with the window after a refused
    // folder, the other works in its app's folders.
    {
        use clipcraft_bridge::files::{FileMode, FileModeNote, RootRefusal};
        let ids: Vec<(String, String)> = ai
            .clients
            .iter()
            .map(|c| (c.name.clone(), c.id.clone()))
            .collect();
        for (name, id) in ids {
            let note = if name == "Cursor" {
                FileModeNote {
                    mode: FileMode::Roots,
                    refused: None,
                }
            } else {
                FileModeNote {
                    mode: FileMode::Window,
                    refused: Some(RootRefusal::TooBroad),
                }
            };
            s.ai_file_modes.insert(id, note);
        }
    }
    if mode == "trust" {
        // "Claude Desktop" may save snippets, and the person allowed its changes for ten minutes
        // (#359).
        if let Some(c) = s
            .settings
            .ai_tools
            .clients
            .iter_mut()
            .find(|c| c.id == "c1")
        {
            c.set_grant(Scope::SnippetsWrite, Grant::Always);
        }
        s.ai_confirm.trust("c1", now);
        // No waiting request and no activity, so that the card is on the first screen.
        return;
    }
    let _ = s.request_ai_pairing(
        "Claude Code",
        &[
            Scope::SnippetsRead,
            Scope::HistoryRead,
            Scope::ClipboardWrite,
        ],
        now,
    );
    for (ago, tool, client, count, ids, search) in [
        (7_200, "snippet_render", "c1", 1, &[3u64][..], None),
        (
            3_700,
            "snippets_list",
            "c1",
            2,
            &[41, 38][..],
            Some("kubectl rollout"),
        ),
        (600, "snippets_list", "c2", 12, &[1, 2, 3, 4][..], None),
        (95, "snippets_list", "c1", 0, &[][..], Some("invoice 4411")),
    ] {
        let name = if client == "c1" {
            "Claude Desktop"
        } else {
            "Cursor"
        };
        s.record_ai_call(Entry::new(
            now - ago,
            tool,
            client,
            name,
            count,
            ids,
            search,
        ));
    }
}

/// What `CLIPCRAFT_AI_SNIPPETS=1` sets up (#316): the first sample snippets are marked as made
/// by AI tools, one of them edited by the person since, and the second folder gets a sub-folder
/// an AI tool made.
fn sample_ai_snippets(s: &mut Store) {
    let now = crate::store::now_secs();
    let marks = [
        ("Claude Desktop", "c1", now - 7_200, false),
        ("Cursor", "c2", now - 90_000, true),
    ];
    let mut marked = 0;
    for f in &mut s.folders {
        for sn in f.snippets.iter_mut().filter(|sn| sn.image.is_none()) {
            let Some((client, id, at, edited)) = marks.get(marked) else {
                return;
            };
            let mut origin = clipcraft_model::Origin::ai(client, id, *at);
            origin.edited = *edited;
            sn.origin = Some(origin);
            marked += 1;
        }
    }
}

/// What `CLIPCRAFT_AI_CONFIRM` sets up (#316, #319): the question an AI tool puts to the person.
/// `1` (or anything else) is a change of a snippet, with a text that changes and a move to
/// another folder; `import` is the snippets of a file; `delete` is history items; `batch` is
/// four changes from one tool as one list. `snippets` (#362) is the deletion of two snippets,
/// `folder` the deletion of a folder with its snippets and sub-folder, `deletions` three deletions
/// from one tool as one list. `create` (#380) is a batch of new snippets from `snippets_create`.
fn sample_ai_confirm(s: &mut Store, what: &str) {
    use crate::ai_bridge::{AskKind, ChangeLine, Draft, Fact};
    let draft = match what.trim() {
        // Several changes from one tool, as one list (#359).
        "batch" => {
            let rows = [
                ("Parse CSV", "python/io", "Text", 3, 4),
                ("Read JSON", "python/io", "Folder", 0, 0),
                ("Write file", "python/io", "Folder", 0, 0),
                ("Retry helper", "python/net", "Text", 12, 14),
            ];
            for (title, folder, what, before, after) in rows {
                let lines = if what == "Folder" {
                    vec![ChangeLine {
                        what: "Folder",
                        before: "Python".into(),
                        after: folder.replace('/', " › "),
                        block: false,
                    }]
                } else {
                    let text = |n: usize| (1..=n).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
                    vec![ChangeLine {
                        what: "Text",
                        before: text(before),
                        after: text(after),
                        block: true,
                    }]
                };
                s.ai_confirm.sample(Draft {
                    client: "Claude Desktop".into(),
                    client_id: "c1".into(),
                    title: title.into(),
                    folder: "Python".into(),
                    lines,
                    ..Draft::default()
                });
            }
            return;
        }
        "import" => Draft {
            kind: AskKind::Import,
            client: "Claude Desktop".into(),
            title: "snippets.json".into(),
            facts: [
                ("File", "snippets.json"),
                ("Snippets to add", "12"),
                ("New folders", "2"),
                ("Already in ClipCraft", "3"),
                ("Look like passwords or keys", "1"),
            ]
            .map(|(what, text)| Fact {
                what,
                text: text.into(),
                block: false,
            })
            .into(),
            ..Draft::default()
        },
        "create" => Draft {
            kind: AskKind::CreateSnippets,
            client: "Claude Desktop".into(),
            client_id: "c1".into(),
            title: "5 snippets".into(),
            facts: vec![
                Fact {
                    what: "Snippets to add",
                    text: "5".into(),
                    block: false,
                },
                Fact {
                    what: "New folders",
                    text: "1".into(),
                    block: false,
                },
                Fact {
                    what: "Titles and folders",
                    text: [
                        "Prompts › Review a pull request",
                        "Prompts › Explain this error",
                        "Prompts › Write release notes",
                        "Prompts › Summarise a thread",
                        "Python › Parse CSV",
                    ]
                    .join("\n"),
                    block: true,
                },
            ],
            always_ask: true,
            ..Draft::default()
        },
        "snippets" => delete_snippets_draft("Parse CSV", "Python › io", 2),
        "folder" => {
            let counts = format!(
                "{}, {}",
                crate::i18n::tn(3, "{} snippet", "{} snippets"),
                crate::i18n::tn(1, "{} folder", "{} folders")
            );
            let texts = [
                ("Folder", format!("Python › Old imports\n{}", crate::i18n::tf("With it: {}", &[&counts]))),
                ("Snippet", "Python › Old imports › Imports A\nimport csv\nimport json".to_string()),
                ("Snippet", "Python › Old imports › Imports B\nimport os\nimport sys".to_string()),
                ("Snippet", "Python › Old imports › Imports C\nfrom pathlib import Path".to_string()),
            ];
            Draft {
                kind: AskKind::DeleteSnippets,
                client: "Claude Desktop".into(),
                client_id: "c1".into(),
                title: "Python › Old imports".into(),
                facts: texts
                    .into_iter()
                    .map(|(what, text)| Fact {
                        what,
                        text,
                        block: true,
                    })
                    .collect(),
                deletes: Some((3, 2)),
                ..Draft::default()
            }
        }
        "deletions" => {
            for (title, folder) in [
                ("Imports A", "Python › Old imports"),
                ("Imports B", "Python › Old imports"),
                ("Imports C", "Python › Old imports"),
            ] {
                s.ai_confirm.sample(delete_snippets_draft(title, folder, 1));
            }
            return;
        }
        "delete" => Draft {
            kind: AskKind::Delete,
            client: "Claude Desktop".into(),
            facts: [
                "2026-12-08 09:41 · Safari\nhttps://example.com/pricing?plan=team",
                "2026-12-08 09:12 · Notes\nMeeting notes: move the review to Thursday and send the agenda to the whole team.",
                "2026-12-07 17:30 · Terminal\ngit commit -m \"Fix the export\"",
            ]
            .map(|text| Fact {
                what: "Item",
                text: text.into(),
                block: true,
            })
            .into(),
            ..Draft::default()
        },
        _ => Draft {
            client: "Claude Desktop".into(),
            title: "Refund approved".into(),
            folder: "Support".into(),
            lines: vec![
                ChangeLine {
                    what: "Text",
                    before: "Hi {ask:Name}, order {ask:Order} is refunded.".into(),
                    after: "Hi {ask:Name},\n\nyour refund for order {ask:Order} was approved and will reach you in 3 to 5 days.\n\nBest,\nSupport".into(),
                    block: true,
                },
                ChangeLine {
                    what: "Folder",
                    before: "Support".into(),
                    after: "Support › Mail".into(),
                    block: false,
                },
            ],
            ..Draft::default()
        },
    };
    s.ai_confirm.sample(draft);
}

/// The question for deleting `n` snippets, the first called `title`, in `folder` (#362).
fn delete_snippets_draft(title: &str, folder: &str, n: usize) -> crate::ai_bridge::Draft {
    use crate::ai_bridge::{AskKind, Draft, Fact};
    let facts = (0..n)
        .map(|i| Fact {
            what: "Snippet",
            text: format!(
                "{folder} › {}\n{}",
                if i == 0 { title.to_string() } else { format!("{title} {}", i + 1) },
                "import csv\nimport json\n\ndef parse(path):\n    return list(csv.reader(open(path)))"
                    .lines()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            block: true,
        })
        .collect();
    Draft {
        kind: AskKind::DeleteSnippets,
        client: "Claude Desktop".into(),
        client_id: "c1".into(),
        title: if n == 1 {
            title.to_string()
        } else {
            crate::i18n::tn(n, "{} snippet", "{} snippets")
        },
        folder: if n == 1 {
            folder.to_string()
        } else {
            String::new()
        },
        facts,
        deletes: Some((n, 0)),
        ..Draft::default()
    }
}

/// The store a check picture draws: sample data, never the person's own, with the hooks that
/// change it applied.
pub(crate) fn check_store() -> Store {
    // Pictures for checks use sample data, never the person's real clipboard
    // (CLIPCRAFT_EMPTY=1: no data at all, for the empty states).
    let mut s = if crate::hooks::is_set("CLIPCRAFT_EMPTY") {
        crate::views::empty_demo_store()
    } else {
        crate::views::demo_store()
    };
    // Review-only hooks for check pictures: theme, accent, effects, density and
    // interface size.
    crate::settings_ui::apply_look_hooks(&mut s.settings, crate::hooks::var);
    if let Some(v) = crate::hooks::var("CLIPCRAFT_SCALE").and_then(|v| v.parse::<f32>().ok()) {
        s.settings.ui_scale = v;
    }
    // The backup and screenshot folders as if picked in the website edition: a path with no
    // bookmark, which the Mac App Store edition can't open until it is picked there (#512).
    if crate::hooks::is_set("CLIPCRAFT_FOLDERS_ELSEWHERE") {
        s.settings.backup_folder = "/Users/sample/Documents/ClipCraft Backups".to_owned();
        s.settings.backup_folder_bookmark.clear();
        s.settings.screenshot_folder = "/Users/sample/Pictures/Screenshots".to_owned();
        s.settings.screenshot_folder_bookmark.clear();
        s.settings.watch_screenshots = true;
    }
    // History as if history.db couldn't be read, or was saved by a newer ClipCraft: the
    // banner, the toast, Settings → Backup & data and "Set the old history aside…" (#137).
    match crate::hooks::var("CLIPCRAFT_HISTORY").as_deref() {
        Some("unreadable") => s
            .unreadable
            .push(("history.db", "file is not a database".into())),
        Some("newer") => {
            s.newer_history = Some(format!(
                "history.db has schema version {}; this build knows up to {}",
                crate::db::MIGRATIONS.len() + 1,
                crate::db::MIGRATIONS.len()
            ));
        }
        _ => {}
    }
    // Saving paused, as the sidebar's Saving row (or ⌥⌘P) would leave it.
    if crate::hooks::is_set("CLIPCRAFT_PAUSED") {
        s.paused = true;
    }
    // Settings → Shortcuts (#366): `CLIPCRAFT_KEYMAP` with any value starts with a few shortcuts
    // changed (the page's own states are `state_hooks`).
    if crate::hooks::var("CLIPCRAFT_KEYMAP").is_some() {
        crate::settings_ui::keymap_page::sample_changes(&mut s.settings);
    }
    // Settings → Shortcuts "Hold ⇧ Shift to paste it and then delete it" on, so ⇧⏎'s help says "Paste and delete" (#326).
    if crate::hooks::is_set("CLIPCRAFT_SHIFT_DELETES") {
        s.settings.shift_paste_deletes = true;
    }
    // Settings → Privacy & secrets → Text rules (#360, #367): `on` has a catalogue rule, a rule of
    // the person's own and a switched-off built-in check, and three "Don't save" rules; `all` adds a rule this build can't read and a pattern that does
    // not compile. Without the hook the lists show their defaults.
    if let Some(mode) = crate::hooks::var("CLIPCRAFT_RULES") {
        sample_rules(&mut s, mode.trim());
    }
    // Settings → AI tools (#314): `on` has two paired clients, a request waiting and some
    // activity; `empty` is on with nobody paired; anything else leaves it off.
    if let Some(mode) = crate::hooks::var("CLIPCRAFT_AI_TOOLS") {
        sample_ai_tools(&mut s, mode.trim());
    }
    // Settings → Backup & data → Automatic backups (#328): `on` is on (weekly, keep 5, all three
    // parts) with a last backup two days ago; `failed` is the same with the last one failed;
    // anything else leaves it off.
    if let Some(mode) = crate::hooks::var("CLIPCRAFT_AUTO_BACKUP") {
        let now = crate::store::now_secs();
        let a = &mut s.settings.auto_backup;
        if matches!(mode.trim(), "on" | "failed") {
            a.enabled = true;
            a.last = now.saturating_sub(2 * 86_400);
        }
        if mode.trim() == "failed" {
            s.auto_run.error = Some(crate::auto_backup::AutoError::NotSaved);
        }
    }
    // Snippets an AI tool made show their badge (#316); the question for a change of one.
    if crate::hooks::is_set("CLIPCRAFT_AI_SNIPPETS") {
        sample_ai_snippets(&mut s);
    }
    // The first folder is kept away from AI tools (#360): the sidebar's crossed-out eye, the
    // checkbox in its options (`CLIPCRAFT_OPEN_POPOVER=folder`), Settings → AI tools.
    if crate::hooks::is_set("CLIPCRAFT_KEPT_FROM_AI")
        && let Some(f) = s.folders.iter_mut().find(|f| !f.loose)
    {
        f.share_with_ai = false;
    }
    // `=duplicate`: and an AI tool made a folder with the same name beside it (#360), which the
    // person is warned about under the folder's header.
    if crate::hooks::var("CLIPCRAFT_KEPT_FROM_AI").as_deref() == Some("duplicate")
        && let Some((name, parent)) = s
            .folders
            .iter()
            .find(|f| !f.loose && !f.share_with_ai)
            .map(|f| (f.name.clone(), f.parent))
    {
        let id = s.new_id();
        crate::folder_tree::add_folder(
            &mut s.folders,
            clipcraft_model::Folder {
                id,
                name,
                enabled: true,
                origin: Some(clipcraft_model::Origin::ai(
                    "Claude Desktop",
                    "c1",
                    crate::store::now_secs(),
                )),
                ..clipcraft_model::Folder::default()
            },
            parent,
        );
    }
    if let Some(what) = crate::hooks::var("CLIPCRAFT_AI_CONFIRM") {
        // The sample questions hold text a tool's question builds in the app's language, so
        // the language the picture is drawn in is set first (the window sets it again).
        if let Some(lang) = crate::hooks::var("CLIPCRAFT_LANG")
            .and_then(|code| crate::i18n::Language::from_code(&code))
        {
            crate::i18n::set_language(lang);
        }
        sample_ai_confirm(&mut s, &what);
    }
    // The pop-up without its preview panel (380 × 480), as Settings → Pop-up can leave it.
    if crate::hooks::var("CLIPCRAFT_POPUP_PREVIEW").as_deref() == Some("off") {
        s.settings.popup_preview = false;
    }
    // Marks for the blanks at the ends of a text (#232): the setting on, and items that have
    // them, newest first, with a link that carries tracking parameters (#222).
    if crate::hooks::is_set("CLIPCRAFT_MARKS") {
        s.settings.show_marks = true;
        for t in [
            "https://github.com/MurilloMaia/clipcraft/issues?utm_source=newsletter&fbclid=abc",
            "\tcolumn one\tcolumn two\n\n",
            "  echo hello  \n",
        ] {
            s.add_text(t.to_string());
        }
    }
    // Japanese, Chinese and Korean text (#266), newest first, drawn with the system's own fonts:
    // ClipCraft ships none for these scripts.
    if crate::hooks::is_set("CLIPCRAFT_CJK") {
        for t in [
            "회의는 내일 오전 10시에 시작합니다.",
            "會議明天上午十點開始，請準時出席。",
            "会议明天上午十点开始，请准时参加。",
            "会議は明日の午前10時に始まります。資料を確認してください。",
        ] {
            s.add_text(t.to_string());
        }
    }
    // Colours (#219): one of each spelling, with and without opacity, newest first, and the two
    // spellings that are off by default switched on. `CLIPCRAFT_SELECT=color` selects the first.
    if crate::hooks::is_set("CLIPCRAFT_COLORS") {
        s.settings.color_bare_hex = true;
        s.settings.color_names = true;
        for t in [
            "#fa0",
            "rebeccapurple",
            "3999d8",
            "hsl(204, 67%, 54%)",
            "rgba(57 153 216 / 80%)",
            "#3999D8CC",
        ] {
            s.add_text(t.to_string());
        }
    }
    // Smart details (#226): a Unix time, an ISO date, a number, an email address, a file path
    // and a JSON text, newest first. `CLIPCRAFT_SELECT=time|number|email|path|json` selects the
    // first of a kind.
    if crate::hooks::is_set("CLIPCRAFT_SMART") {
        for t in [
            "{\n  \"name\": \"ClipCraft\",\n  \"tags\": [\"a\", \"b\"],\n  \"n\": 1.50\n}",
            "/Users/ana/Documents/Reports/Q3 summary.pdf",
            "Ana Silva <ana.silva@example.com>",
            "1,234,567.89",
            "2026-11-24T20:37:05+02:00",
            "1795289820",
        ] {
            s.add_text(t.to_string());
        }
        // Shown as JSON code, as "Show as code" leaves it.
        if let Some(c) = s
            .clips
            .iter_mut()
            .find(|c| c.text().is_some_and(|t| t.starts_with("{\n  \"name\"")))
        {
            c.lang = Some(crate::code::Lang::Json);
        }
    }
    // XML shown as code (#381): a prompt written in custom tags, as an AI tool is given one.
    // `CLIPCRAFT_SELECT=xml` selects it.
    if crate::hooks::is_set("CLIPCRAFT_XML") {
        s.add_text(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- Review prompt -->\n<prompt id=\"7\" lang='en'>\n  <role>You are a careful reviewer.</role>\n  <task priority=\"high\">Check the diff &amp; list the risks.</task>\n  <code><![CDATA[if a < b && c { run(); }]]></code>\n  <constraints/>\n</prompt>"
                .to_string(),
        );
        if let Some(c) = s.clips.first_mut() {
            c.lang = Some(crate::code::Lang::Xml);
        }
    }
    // Copied files (#221): one file and a copy of three, newest first (nothing is read from
    // them). `CLIPCRAFT_SELECT=files` selects the first.
    if crate::hooks::is_set("CLIPCRAFT_FILES") {
        s.add_files(vec![
            "/Users/ana/Documents/Reports/Q3 summary.pdf".to_string(),
        ]);
        s.add_files(vec![
            "/Users/ana/Pictures/Trip/IMG_0412.jpg".to_string(),
            "/Users/ana/Pictures/Trip/IMG_0413.jpg".to_string(),
            "/Users/ana/Pictures/Trip/notes.txt".to_string(),
        ]);
    }
    // A copied picture file and a PDF (#461), newest first: both are written into the run's data
    // folder (a fresh temporary one), so Show preview has real files to read.
    // `CLIPCRAFT_SELECT=files` selects the picture (`CLIPCRAFT_SELECT=pdf` the PDF), and
    // `CLIPCRAFT_FILE_PREVIEW=1` shows its preview.
    if crate::hooks::is_set("CLIPCRAFT_FILE_PREVIEW") {
        let dir = crate::hooks::var("CLIPCRAFT_DATA_DIR")
            .map_or_else(std::env::temp_dir, std::path::PathBuf::from);
        let pic = dir.join("Harbour at dusk.png");
        let img = image::RgbaImage::from_fn(960, 600, |x, y| {
            let sky = y < 380;
            let t = |a: u32, b: u32| u8::try_from(a * (600 - y) / 600 + b * y / 600).unwrap_or(255);
            if sky {
                image::Rgba([t(255, 70), t(140, 60), t(90, 120), 255])
            } else {
                let wave = u8::try_from((x / 12 + y / 6) % 2 * 18).unwrap_or(0);
                image::Rgba([30 + wave, 60 + wave, 110 + wave, 255])
            }
        });
        let pdf = dir.join("Q3 summary.pdf");
        if std::fs::write(&pdf, crate::file_preview::sample_pdf(420, 595)).is_ok() {
            s.add_files(vec![pdf.to_string_lossy().into_owned()]);
        }
        if img.save(&pic).is_ok() {
            s.add_files(vec![pic.to_string_lossy().into_owned()]);
        }
    }
    // Kept formatting (#220): a text copied with HTML and RTF and one with HTML only, newest
    // first. `CLIPCRAFT_SELECT=rich` selects the first.
    if crate::hooks::is_set("CLIPCRAFT_RICH") {
        s.add_text_rich(
            "Meeting notes: ship on Friday".to_string(),
            false,
            clipcraft_model::Rich::new(
                Some("<p>Meeting notes: <b>ship</b> on Friday</p>".to_string()),
                None,
            ),
        );
        s.add_text_rich(
            "Release checklist".to_string(),
            false,
            clipcraft_model::Rich::new(
                Some("<h1>Release checklist</h1>".to_string()),
                Some("{\\rtf1\\ansi {\\b Release checklist}}".to_string()),
            ),
        );
    }
    // Pasted snippets (#373): the first two text snippets as they are pasted, newest first, and
    // under them an item whose snippet no longer exists. `CLIPCRAFT_SELECT=snippet` selects the
    // first of the pasted ones, `snippet-gone` the plain one.
    if crate::hooks::is_set("CLIPCRAFT_SNIPPET_ITEMS") {
        let env = crate::placeholders::Env {
            clipboard: None,
            selection: None,
            now: crate::store::local_datetime(crate::store::now_secs()),
            answers: &[],
        };
        let picks: Vec<(u64, String)> = s
            .folders
            .iter()
            .flat_map(|f| &f.snippets)
            .filter(|sn| sn.image.is_none() && !sn.content.trim().is_empty())
            .take(2)
            .map(|sn| (sn.id, crate::placeholders::expand(&sn.content, &env).text))
            .collect();
        if s.add_text("Meeting moved to Thursday, 10:00, room 4".to_string()) {
            s.clips[0].snippet = clipcraft_model::SnippetRef::new(999_999, false);
        }
        for (id, text) in picks.into_iter().rev() {
            s.record_snippet_paste(id, text);
        }
    }
    // Pins you can name and order (#228): five more pins, three of them with a title, put in the
    // order Build, Order, Thanks, Home address, SELECT.
    if crate::hooks::is_set("CLIPCRAFT_PINS") {
        let order = [
            "cargo build",
            "Order #48213",
            "Thanks for the update",
            "221B Example",
            "SELECT name",
        ];
        for (prefix, title) in [
            ("Thanks for the update", Some("Thanks")),
            ("cargo build", Some("Build")),
            ("221B Example", Some("Home address")),
            ("SELECT name", None),
        ] {
            if let Some(c) = s
                .clips
                .iter_mut()
                .find(|c| c.text().is_some_and(|t| t.starts_with(prefix)))
            {
                c.set_pinned(true);
                c.name = title.map(str::to_string);
            }
        }
        for (n, prefix) in order.iter().enumerate() {
            if let Some(c) = s
                .clips
                .iter_mut()
                .find(|c| c.pinned && c.text().is_some_and(|t| t.starts_with(prefix)))
            {
                c.pin_order = n as u32 + 1;
            }
        }
    }
    // A long history, to check that History stays quick (#65).
    if let Some(n) = crate::hooks::var("CLIPCRAFT_DEMO_ITEMS").and_then(|v| v.parse::<usize>().ok())
    {
        crate::views::add_demo_items(&mut s, n.min(100_000));
    }
    s
}

impl ShelfApp {
    /// The hooks that choose the screen and History's filter.
    pub(crate) fn screen_hooks(&mut self) {
        // Lets a check picture open on a given screen.
        self.tab = match crate::hooks::var("CLIPCRAFT_START_TAB").as_deref() {
            Some("snippets") => Tab::Snippets,
            Some("secrets") => Tab::Secrets,
            Some(t) if t.starts_with("settings") => Tab::Settings,
            _ => Tab::History,
        };
        // Check pictures only: the Snippets and Secrets hooks open their screen (spec §8.2).
        if let Some(tab) = self
            .screenshot
            .as_ref()
            .and_then(|_| crate::snippets_ui::hook_tab(crate::hooks::var))
        {
            self.tab = tab;
        }
        // Check pictures only: CLIPCRAFT_FILTER=all|text|images|pinned|temporary|secrets opens
        // History on that filter.
        if let Some(f) = self
            .screenshot
            .as_ref()
            .and_then(|_| crate::hooks::var("CLIPCRAFT_FILTER"))
            .as_deref()
            .and_then(Filter::from_name)
        {
            self.history.filter = f;
        }
    }

    /// The hooks that set a state: recording a shortcut, the pop-up, the app picker, a search,
    /// a banner, pasting blocked, and the Settings section.
    pub(crate) fn state_hooks(&mut self, ctx: &egui::Context) {
        if crate::hooks::is_set("CLIPCRAFT_TEST_RECORD") {
            self.recorder.key = Some(RecKey::Action(HotAction::Secrets));
            self.recorder.alive = true;
        }
        if let Some(mode) = crate::hooks::var("CLIPCRAFT_KEYMAP") {
            self.keymap_hook(mode.trim());
        }
        if crate::hooks::is_set("CLIPCRAFT_OPEN_POPUP") {
            // CLIPCRAFT_OPEN_POPUP=snippets opens it on the Snippets tab, =symbols on the
            // Symbols tab (#428).
            let tab = match crate::hooks::var("CLIPCRAFT_OPEN_POPUP").as_deref() {
                Some("snippets") => crate::popup::PopupTab::Snippets,
                Some("symbols") => crate::popup::PopupTab::Symbols,
                _ => crate::popup::PopupTab::History,
            };
            self.open_popup(ctx, tab);
        }
        if crate::hooks::is_set("CLIPCRAFT_OPEN_PICKER") {
            self.settings.open_app_picker();
        }
        // Check pictures only: CLIPCRAFT_SEARCH=text types it into History's search field (for
        // `01-08`); CLIPCRAFT_BANNER=shortcuts|tray shows the "global shortcuts unavailable" or
        // "tray icon couldn't be created" banner.
        if self.screenshot.is_some() {
            if let Some(q) = crate::hooks::var("CLIPCRAFT_SEARCH") {
                self.history.search = q;
            }
            match crate::hooks::var("CLIPCRAFT_BANNER").as_deref() {
                Some("shortcuts") => {
                    self.hotkeys.error = Some(crate::i18n::tf(
                        "Global shortcuts are unavailable here: {}",
                        &[&SAMPLE_ERROR],
                    ));
                }
                Some("tray") => {
                    self.window.tray_error = Some(crate::i18n::tf(
                        "The tray icon couldn't be created: {}",
                        &[&SAMPLE_ERROR],
                    ));
                }
                _ => {}
            }
        }
        // Check pictures only: CLIPCRAFT_QUEUE=1 starts "Paste one by one" with the first five
        // History items and moves to the second ("2 of 5").
        if self.screenshot.is_some() && crate::hooks::is_set("CLIPCRAFT_QUEUE") {
            let ids: Vec<u64> = self
                .store
                .lock_or_recover()
                .clips
                .iter()
                .take(5)
                .map(|c| c.id)
                .collect();
            self.start_queue(ctx, &ids);
            self.queue_next(ctx, false);
            // The picture is about the indicator, not the toast that said it started.
            self.toasts.current = None;
        }
        // Check pictures only: pasting blocked by macOS, as after choosing an item without the
        // Accessibility permission (the History banner, Settings → Pasting and About).
        if self.screenshot.is_some() && crate::hooks::is_set("CLIPCRAFT_PASTE_BLOCKED") {
            platform::force_paste_blocked();
            self.clipboard.paste_blocked = true;
        }
        self.settings.section = crate::settings_ui::Section::from_name(
            crate::hooks::var("CLIPCRAFT_START_TAB")
                .as_deref()
                .and_then(|t| t.strip_prefix("settings:"))
                .unwrap_or(""),
        );
    }

    /// The hooks that choose the selected item (`s` is the store, locked by the caller).
    pub(crate) fn select_hooks(&mut self, s: &Store) {
        // For check pictures: start on the first item shown as code.
        if self.screenshot.is_some() && crate::hooks::is_set("CLIPCRAFT_SELECT_CODE") {
            if let Some(c) = s.clips.iter().find(|c| c.lang.is_some()) {
                self.history.selected = Some(c.id);
            }
            if let Some(sn) = s
                .folders
                .iter()
                .flat_map(|f| f.snippets.iter())
                .find(|sn| sn.lang.is_some())
            {
                self.snippets.sel_snippet = Some(sn.id);
            }
        }
        // Or on the first item of a kind: CLIPCRAFT_SELECT=text, image, temp, secret, color or link
        // (check pictures only: read with --screenshot alone).
        let kind = self
            .screenshot
            .as_ref()
            .and_then(|_| crate::hooks::var("CLIPCRAFT_SELECT"))
            .unwrap_or_default();
        let found = s.clips.iter().find(|c| match kind.as_str() {
            "text" => c.text().is_some() && c.sensitive.is_none() && c.lang.is_none(),
            "image" => c.is_image(),
            "temp" => c.expires_at.is_some(),
            "secret" => c.secret_id().is_some(),
            "color" => {
                c.sensitive.is_none()
                    && c.text().is_some_and(|t| {
                        clipcraft_color::parse(t, s.settings.color_options()).is_some()
                    })
            }
            "link" => c.sensitive.is_none() && c.text().is_some_and(crate::detail::is_link),
            "time" | "number" | "email" | "path" => {
                c.sensitive.is_none()
                    && c.text().is_some_and(|t| {
                        let d = clipcraft_text::smart::recognise(
                            t,
                            &crate::store::local_zone(),
                            '.',
                            s.settings.smart_enabled(),
                        );
                        match kind.as_str() {
                            "time" => d.time.is_some(),
                            "number" => d.number.is_some() && d.time.is_none(),
                            "email" => d.email.is_some(),
                            _ => d.path.is_some(),
                        }
                    })
            }
            "snippet" => c.snippet.is_some_and(|r| s.snippet(r.id()).is_some()),
            "snippet-gone" => c.snippet.is_some_and(|r| s.snippet(r.id()).is_none()),
            "files" => c.files().is_some(),
            "pdf" => c.files().is_some_and(|p| {
                p.iter().any(|p| {
                    clipcraft_model::files::kind(p) == clipcraft_model::files::FileKind::Pdf
                })
            }),
            "rich" => c.is_formatted(),
            "json" => c.sensitive.is_none() && c.lang == Some(crate::code::Lang::Json),
            "xml" => c.sensitive.is_none() && c.lang == Some(crate::code::Lang::Xml),
            "marks" => {
                c.sensitive.is_none() && c.text().is_some_and(|t| crate::marks::split(t).any())
            }
            _ => false,
        });
        if let Some(c) = found {
            self.history.selected = Some(c.id);
            if crate::hooks::is_set("CLIPCRAFT_FILE_PREVIEW")
                && let Some(p) = c.files().and_then(|p| crate::file_preview::previewable(p))
            {
                self.history.file_previews.request_now(c.id, p);
            }
        }
        // CLIPCRAFT_DRAG_PIN=3,1: the 3rd pinned row is held in a drag, with the drop line before
        // the 1st (the second number is optional: the end of the pins) (#228).
        if let Some(v) = self
            .screenshot
            .as_ref()
            .and_then(|_| crate::hooks::var("CLIPCRAFT_DRAG_PIN"))
        {
            let mut n = v.split(',').filter_map(|n| n.trim().parse::<usize>().ok());
            let pins: Vec<u64> = s
                .ordered()
                .iter()
                .filter(|c| c.pinned)
                .map(|c| c.id)
                .collect();
            if let Some(id) = n
                .next()
                .and_then(|n| n.checked_sub(1))
                .and_then(|i| pins.get(i))
            {
                self.history.selected = Some(*id);
                self.history.dnd.drag = Some(crate::reorder::Drag {
                    ids: vec![*id],
                    grab: egui::vec2(60.0, 15.0),
                    cancelled: false,
                    hook_gap: Some(n.next().map_or(pins.len(), |g| g.saturating_sub(1))),
                });
            }
        }
        // CLIPCRAFT_PICK_HISTORY=3,1,2: those rows of the History list (counted from 1, pinned
        // items first) are picked, in that order (#223).
        if let Some(list) = self
            .screenshot
            .as_ref()
            .and_then(|_| crate::hooks::var("CLIPCRAFT_PICK_HISTORY"))
        {
            let ordered = s.ordered();
            let mut rows: Vec<u64> = ordered.iter().filter(|c| c.pinned).map(|c| c.id).collect();
            rows.extend(ordered.iter().filter(|c| !c.pinned).map(|c| c.id));
            for n in list
                .split(',')
                .filter_map(|n| n.trim().parse::<usize>().ok())
            {
                if let Some(id) = n.checked_sub(1).and_then(|i| rows.get(i)) {
                    self.history.picks.toggle(*id, None);
                    self.history.selected = Some(*id);
                }
            }
        }
    }

    /// The hooks that open a dialog, a welcome page, a pop-over or an update-check state.
    pub(crate) fn dialog_hooks(&mut self, ctx: &egui::Context) {
        // Check pictures only: CLIPCRAFT_OPEN_DIALOG=clear|reset|secret opens "Clear history",
        // "Restore factory settings" or "Save to Secrets" (for the selected item when it is text).
        if self.screenshot.is_some() {
            // #370: Settings → AI tools, the gallery of apps (`found`, `none`) and its dialog
            // open at a view (`steps:<id>`, `confirm:<id>`, `ok:<id>`, `error:<id>`,
            // `sent:<id>`), on sample results.
            if let Some(v) = crate::hooks::var("CLIPCRAFT_AI_GALLERY") {
                self.ai_apps_hook(&v);
            }
            match crate::hooks::var("CLIPCRAFT_OPEN_DIALOG").as_deref() {
                Some("clear") => {
                    self.tab = Tab::History;
                    self.dialogs.confirm_clear = true;
                }
                Some("reset") => {
                    self.dialogs.reset = Some(crate::onboarding::ResetDialog {
                        level: crate::onboarding::ResetLevel::Settings,
                        confirm: String::new(),
                    });
                }
                // Slate P6: the settings and welcome dialogs.
                Some(d @ ("lower" | "old-items")) => {
                    self.tab = Tab::Settings;
                    self.open_lowering_demo(ctx, d == "old-items");
                }
                Some("still-running") => self.dialogs.close_hint = true,
                // #360: the list of text rules in Privacy & secrets (`rules-*`) and in Exclusions
                // (`ignore-*`): the catalogue, the form for a rule with a pattern that matches
                // too much, and "Test a text" opened with a text in it.
                Some(
                    d @ ("rules-catalogue" | "rules-search" | "rules-tags" | "rules-try"
                    | "rules-form" | "rules-test" | "ignore-catalogue" | "ignore-form"
                    | "ignore-test"),
                ) => {
                    self.tab = Tab::Settings;
                    self.open_rules_demo(d);
                }
                // A snippet's `{ask:...}` fields (#225).
                Some("ask") => self.open_ask_demo(),
                // Backup & data (#217): the preview of a backup and of a Maccy history.
                Some(d @ ("restore" | "import")) => {
                    self.tab = Tab::Settings;
                    self.settings.section = crate::settings_ui::Section::Data;
                    self.open_data_demo(d == "import");
                }
                // #342: "ClipCraft couldn't recognise this file", and Clipy's settings picker
                // with made-up settings (never Clipy's real preferences file).
                Some(d @ ("unrecognized" | "clipy-settings")) => {
                    self.tab = Tab::Settings;
                    self.settings.section = crate::settings_ui::Section::Data;
                    if d == "unrecognized" {
                        self.dialogs.data = Some(crate::data_ui::DataDialog::NotRecognized(
                            "holiday-photo.png".into(),
                        ));
                    } else {
                        self.open_clipy_settings_demo();
                    }
                }
                // "Edit text…" for the selected item (#228).
                Some("edit-text") => {
                    self.tab = Tab::History;
                    if let Some(id) = self.history.selected {
                        self.open_edit_text(ctx, id);
                    }
                }
                // "Paste as" for the selected item (#224).
                Some("paste-as") => {
                    self.tab = Tab::History;
                    if let Some(id) = self.history.selected {
                        self.open_transform_chooser(
                            ctx,
                            crate::transform_ui::Target::Clips(vec![id]),
                        );
                    }
                }
                // "Search and replace…" of "Paste as" for the selected item (#425): the form as it
                // opens (`replace-form`), with a pair typed (`:filled`), with a regular
                // expression and a group (`:regex`), and with a pattern that is not valid
                // (`:error`). The pair is made up for the picture and never saved.
                Some(d) if d.starts_with("replace-form") => {
                    self.tab = Tab::History;
                    let spec = match d.strip_prefix("replace-form:") {
                        Some("filled") => clipcraft_text::transform::Replace {
                            find: "Thursday".into(),
                            with: "Friday".into(),
                            regex: false,
                        },
                        Some("regex") => clipcraft_text::transform::Replace {
                            find: r"(\w+day) (\w+)".into(),
                            with: "$2 on $1".into(),
                            regex: true,
                        },
                        Some("error") => clipcraft_text::transform::Replace {
                            find: "(".into(),
                            with: String::new(),
                            regex: true,
                        },
                        _ => clipcraft_text::transform::Replace::default(),
                    };
                    self.dialogs.last_replace = Some(spec);
                    if let Some(id) = self.history.selected {
                        self.open_replace_form(crate::transform_ui::Target::Clips(vec![id]));
                    }
                }
                // With CLIPCRAFT_HISTORY=unreadable|newer, which offers it.
                Some("set-aside") => self.ask_set_history_aside(),
                Some("reset-everything") => {
                    self.dialogs.reset = Some(crate::onboarding::ResetDialog {
                        level: crate::onboarding::ResetLevel::Everything,
                        confirm: String::new(),
                    });
                }
                Some("secret") => match self.history.selected {
                    Some(id)
                        if self
                            .store
                            .lock_or_recover()
                            .clips
                            .iter()
                            .any(|c| c.id == id && c.text().is_some()) =>
                    {
                        self.save_clip_to_secrets(id);
                    }
                    _ => self.secrets.open_dialog(None, "", ""),
                },
                _ => {}
            }
            // Slate P6: CLIPCRAFT_WELCOME_PAGE=1|2|3 and CLIPCRAFT_OPEN_POPOVER=type-shortcut.
            crate::onboarding::apply_welcome_hooks(self, ctx, crate::hooks::var);
            self.tour_hooks(ctx);
            // Check pictures only: CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking shows
            // that update-check state, with no network (#74).
            // The install phases (#75: downloading|verifying|ready|manual|install-failed|
            // cancelled) show the newer version with "Download and install" at that point.
            #[cfg(not(feature = "app-store"))]
            let update = crate::hooks::var("CLIPCRAFT_UPDATE");
            #[cfg(not(feature = "app-store"))]
            if let Some(st) = update.as_deref().and_then(crate::update::demo_state) {
                self.updates = Arc::new(Mutex::new(st));
            }
            #[cfg(not(feature = "app-store"))]
            if let Some(phase) = update
                .as_deref()
                .and_then(crate::update_install::demo_phase)
            {
                self.updates = Arc::new(Mutex::new(
                    crate::update::demo_state("available").unwrap_or_default(),
                ));
                self.install.lock_or_recover().phase = phase;
            }
        }
    }

    /// Check pictures only (tours spec §9.1): CLIPCRAFT_OPEN_TOUR=<tour>[:<step>] starts that
    /// tour at that step (a 1-based number or the step's key; the first by default), after
    /// every earlier step's setup, and CLIPCRAFT_TOUR_PHASE=waiting|done|shown shows the step
    /// in that phase (`done`: as if its event had come; `shown`: after Show me).
    ///
    /// CLIPCRAFT_TOURS=<key>=done,<key>=skipped,<key>=<n>,<key>=new,<key>=updated seeds the
    /// hub's states first (`help_ui::seed`), and CLIPCRAFT_OPEN_TOUR=hub opens Settings → Help.
    /// CLIPCRAFT_OPEN_TOUR=offer:<tour> shows that tour's offer card on its screen (§3.6).
    /// CLIPCRAFT_OPEN_TOUR=putback:<tour> shows a settings tour's last step with its put-back
    /// card, two of its settings changed (§4.5).
    fn tour_hooks(&mut self, ctx: &egui::Context) {
        if let Some(spec) = crate::hooks::var("CLIPCRAFT_TOURS") {
            let mut s = self.real_store().lock_or_recover();
            let now = crate::store::now_secs();
            for bad in crate::help_ui::seed(&mut s.settings.tours, &spec, now) {
                eprintln!("CLIPCRAFT_TOURS: can't read \"{bad}\"");
            }
        }
        let Some(value) = crate::hooks::var("CLIPCRAFT_OPEN_TOUR") else {
            return;
        };
        if value.trim() == "hub" {
            self.open_help();
            return;
        }
        if let Some(key) = value.trim().strip_prefix("offer:") {
            match crate::tour_catalogue::tours()
                .into_iter()
                .find(|t| t.key() == key.trim())
            {
                Some(tour) => self.offer_hook(tour),
                None => eprintln!("CLIPCRAFT_OPEN_TOUR: no tour \"{}\" to offer", key.trim()),
            }
            return;
        }
        if let Some(key) = value.trim().strip_prefix("putback:") {
            match crate::tour_ui::catalogue(key.trim()) {
                Some(tour) => self.putback_hook(ctx, tour),
                None => eprintln!("CLIPCRAFT_OPEN_TOUR: no tour \"{}\"", key.trim()),
            }
            return;
        }
        let (key, step) = match value.split_once(':') {
            Some((k, s)) => (k.trim(), Some(s.trim())),
            None => (value.trim(), None),
        };
        let Some(tour) = crate::tour_ui::catalogue(key) else {
            eprintln!("CLIPCRAFT_OPEN_TOUR: no tour \"{key}\"");
            return;
        };
        let at = step.map_or(Some(0), |s| tour_step_index(tour, s));
        let Some(at) = at else {
            eprintln!(
                "CLIPCRAFT_OPEN_TOUR: \"{key}\" has no step \"{}\"",
                step.unwrap_or("")
            );
            return;
        };
        let phase = crate::hooks::var("CLIPCRAFT_TOUR_PHASE");
        self.open_tour_at(ctx, tour, at, phase.as_deref().map(str::trim));
    }

    /// Check pictures only (CLIPCRAFT_TOAST): keep a success, info or error toast, or the
    /// "Deleted · Undo" toast of a real deletion of a sample item, on screen until the picture.
    pub(crate) fn demo_toasts(&mut self, ctx: &egui::Context) {
        let Some(which) = self.shot.demo_toast.clone() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        for kind in which.split(',') {
            match kind {
                "undo" if self.toasts.undo.is_none() && self.shot.frames > 2 => {
                    let id = self
                        .store
                        .lock_or_recover()
                        .clips
                        .iter()
                        .find(|c| !c.pinned)
                        .map(|c| c.id);
                    if let Some(id) = id {
                        self.delete_clip(ctx, id);
                    }
                    self.shot.demo_toast = Some(which.replace("undo", "undone"));
                }
                "undone" => {
                    if let Some(u) = &mut self.toasts.undo {
                        u.until = now + 3600.0;
                    }
                }
                "success" | "info" | "error" | "temporary" if self.toasts.current.is_none() => {
                    match kind {
                        // The message of "In ClipCraft" (#364), for a sample card number.
                        "temporary" => {
                            let at = crate::store::now_secs() + 42;
                            let sample = crate::temp_notice::TempEvent {
                                id: 0,
                                kind: clipcraft_model::Sensitive::Card,
                                expires_at: at,
                                rule: None,
                            };
                            if let Some(n) = crate::temp_notice::compose(&[sample], at - 42) {
                                self.toasts.info(ctx, n.message());
                            }
                        }
                        "success" => self.toasts.success(ctx, crate::i18n::t("Copied")),
                        "info" => {
                            self.toasts
                                .info(ctx, crate::i18n::t("Paused: new copies aren't saved"));
                        }
                        _ => self.toasts.error(
                            ctx,
                            crate::i18n::t("Couldn't reach the clipboard"),
                            Some("The operation couldn't be completed (os error 35)".into()),
                        ),
                    }
                    if let Some(t) = &mut self.toasts.current {
                        t.until = now + 3600.0;
                    }
                }
                _ => {}
            }
        }
    }

    pub(crate) fn tab_hook(&mut self, ctx: &egui::Context) {
        // Check pictures only: CLIPCRAFT_TAB=n presses Tab n times (from frame 60, every other
        // frame), to show the keyboard focus ring (#41); CLIPCRAFT_TAB=-n presses Shift+Tab n
        // times (from the search field that has the focus at start, back into the sidebar).
        if self.screenshot.is_some() && self.shot.frames >= 60 && self.shot.frames.is_multiple_of(2)
        {
            let presses = crate::hooks::var("CLIPCRAFT_TAB")
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(0);
            if (self.shot.frames - 60) / 2 < presses.unsigned_abs() {
                let dir = if presses < 0 {
                    egui::FocusDirection::Previous
                } else {
                    egui::FocusDirection::Next
                };
                ctx.memory_mut(|m| m.move_focus(dir));
            }
        }
    }

    /// Count frames, and ask for the picture once the window has settled (frame 120), again
    /// if it doesn't come (#150). The process exits once it is written, or fails after
    /// [`DEADLINE`] with no picture.
    pub(crate) fn take_picture(&mut self, ctx: &egui::Context) {
        if let Some(path) = self.screenshot.clone() {
            self.shot.frames += 1;
            // Keep frames coming while waiting: a painted frame serves the request, and the
            // GPU poll of a later one completes its read-back.
            ctx.request_repaint();
            match self.shot.wait.step(self.shot.frames, Instant::now()) {
                ShotStep::Wait => {}
                ShotStep::GiveUp => {
                    // Unless a picture is being saved right now, which then exits.
                    if self.shot.finish.claim_timeout() {
                        eprintln!("{}", timeout_message(Some(self.shot.wait.requests)));
                        std::process::exit(TIMED_OUT);
                    }
                }
                ShotStep::Request => {
                    // Silent when the first request is served, as before.
                    if self.shot.wait.requests > 1 {
                        eprintln!(
                            "screenshot: no picture yet at frame {}, asking again (request {})",
                            self.shot.frames, self.shot.wait.requests
                        );
                    }
                    let finish = Arc::clone(&self.shot.finish);
                    ctx.request_screenshot(move |img: Arc<egui::ColorImage>| {
                        // Only the first picture is saved (a request sent again can bring a
                        // second one), and none once the run has timed out.
                        if finish.claim_save() {
                            save_picture(&path, &img);
                        }
                    });
                }
            }
        }
    }
}

/// The step `CLIPCRAFT_OPEN_TOUR` names: a 1-based number or a step key.
pub(crate) fn tour_step_index(tour: &crate::tours::Tour, step: &str) -> Option<usize> {
    match step.parse::<usize>() {
        Ok(n) => (1..=tour.steps.len()).contains(&n).then(|| n - 1),
        Err(_) => tour.steps.iter().position(|s| s.key == step),
    }
}

/// Write the picture and exit: 0 once it is saved, 1 if it couldn't be.
fn save_picture(path: &std::path::Path, img: &egui::ColorImage) -> ! {
    let [w, h] = img.resolution();
    let mut bytes = Vec::with_capacity(w * h * 4);
    for p in img.pixels() {
        bytes.extend_from_slice(&p.to_srgba_unmultiplied());
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
        Some(buf) => match buf.save(path) {
            Ok(()) => {
                println!("saved screenshot to {}", path.display());
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("could not save screenshot: {e}");
                std::process::exit(1);
            }
        },
        None => std::process::exit(1),
    }
}

#[cfg(test)]
mod tests;
