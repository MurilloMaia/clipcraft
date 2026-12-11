use super::*;
use clipcraft_model::SearchMode;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A recogniser that answers what it was told, and counts its readings.
struct Fake {
    answer: Option<String>,
    calls: AtomicUsize,
    nap: Duration,
}

impl Fake {
    fn saying(text: &str) -> Arc<Fake> {
        Arc::new(Fake {
            answer: Some(text.to_string()),
            calls: AtomicUsize::new(0),
            nap: Duration::ZERO,
        })
    }
}

impl Engine for Fake {
    fn recognise(&self, _: &Picture<'_>) -> Result<String, OcrError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(self.nap);
        self.answer
            .clone()
            .ok_or_else(|| OcrError::Engine("no".into()))
    }
}

fn engine(f: &Arc<Fake>) -> Arc<dyn Engine> {
    f.clone()
}

fn picture() -> Pixels {
    Arc::new((2, 2, vec![255; 16]))
}

/// A store with the search on and one picture in it; returns the picture's id.
fn store_with_picture() -> (Store, u64) {
    let mut s = Store::empty(None);
    s.settings.ocr_index = true;
    assert!(s.add_image(2, 2, vec![255; 16], 4242));
    let id = s.clips[0].id;
    (s, id)
}

fn text_of(s: &Store, id: u64) -> Option<String> {
    s.clips
        .iter()
        .find(|c| c.id == id)
        .unwrap()
        .ocr_text
        .clone()
}

#[test]
fn tidy_makes_the_text_plain() {
    assert_eq!(
        tidy("  Hello \r\n\r\n\r\n\r\n world\u{7} \n"),
        "Hello\n\nworld"
    );
    assert_eq!(tidy("\n\n  \n"), "");
    let long = "word ".repeat(MAX_CHARS);
    let cut = tidy(&long);
    assert!(cut.chars().count() <= MAX_CHARS && cut.chars().count() > MAX_CHARS - 10);
    assert!(!cut.ends_with(' '), "cut, then trimmed");
}

#[test]
fn a_reading_goes_through_the_engine_and_is_tidied() {
    let fake = Fake::saying("  Invoice 42  \n");
    let got = read(&engine(&fake), picture(), TIME_LIMIT).unwrap();
    assert_eq!(got, "Invoice 42");
    assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn a_picture_over_the_size_cap_is_never_given_to_the_engine() {
    let fake = Fake::saying("x");
    let big = Arc::new((5000, 5000, Vec::new()));
    assert!(matches!(
        read(&engine(&fake), big, TIME_LIMIT),
        Err(OcrError::TooLarge)
    ));
    // Pixels that are not all there are refused too.
    let short = Arc::new((10, 10, vec![0; 8]));
    assert!(matches!(
        read(&engine(&fake), short, TIME_LIMIT),
        Err(OcrError::TooLarge)
    ));
    assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn a_slow_reading_is_given_up_on() {
    let fake = Arc::new(Fake {
        answer: Some("late".into()),
        calls: AtomicUsize::new(0),
        nap: Duration::from_millis(600),
    });
    let t = std::time::Instant::now();
    let r = read(&engine(&fake), picture(), Duration::from_millis(50));
    assert!(matches!(r, Err(OcrError::TimedOut)));
    assert!(t.elapsed() < Duration::from_millis(500), "it did not wait");
}

#[test]
fn an_engine_that_panics_is_an_error_not_a_crash() {
    struct Boom;
    impl Engine for Boom {
        #[allow(clippy::panic, reason = "a test: the recogniser's library crashing")]
        fn recognise(&self, _: &Picture<'_>) -> Result<String, OcrError> {
            panic!("boom")
        }
    }
    let e: Arc<dyn Engine> = Arc::new(Boom);
    assert!(matches!(
        read(&e, picture(), TIME_LIMIT),
        Err(OcrError::Engine(_))
    ));
}

#[test]
fn secret_looking_text_is_found_in_a_line_or_a_word() {
    assert!(looks_secret("4111 1111 1111 1111").is_some());
    assert!(
        looks_secret("Account\nToken: ghp_abcdefghijklmnopqrstuvwxyz0123456789\nDone").is_some()
    );
    assert!(looks_secret("see https://example.com and AKIAIOSFODNN7EXAMPLE here").is_some());
    assert!(
        looks_secret("-----BEGIN RSA PRIVATE KEY-----\nMIIE\n-----END RSA PRIVATE KEY-----")
            .is_some()
    );
    assert!(looks_secret("Meeting notes\nBring the laptop on Tuesday").is_none());
}

#[test]
fn the_text_is_stored_with_the_picture() {
    let (mut s, id) = store_with_picture();
    let fake = Fake::saying("Quarterly report\nRevenue grew");
    let (id2, img) = s.ocr_next().unwrap();
    assert_eq!(id2, id);
    let out = read(&engine(&fake), img, TIME_LIMIT);
    assert_eq!(
        s.ocr_record(id, out),
        Kept::Text("Quarterly report\nRevenue grew".into())
    );
    assert_eq!(
        text_of(&s, id).as_deref(),
        Some("Quarterly report\nRevenue grew")
    );
    // Looked at: it is not asked for again.
    assert!(s.ocr_next().is_none());
}

#[test]
fn nothing_is_read_while_the_setting_is_off() {
    let (mut s, id) = store_with_picture();
    s.settings.ocr_index = false;
    assert!(s.ocr_next().is_none());
    assert_eq!(s.ocr_record(id, Ok("text".into())), Kept::Nothing);
    assert_eq!(text_of(&s, id), None, "not even a mark");
    let shared = Mutex::new(s);
    let fake = Fake::saying("text");
    assert_eq!(index_one(&shared, &engine(&fake), TIME_LIMIT), None);
    assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn text_that_looks_like_a_secret_is_not_stored() {
    for text in [
        "Password manager\nGitHub: ghp_abcdefghijklmnopqrstuvwxyz0123456789",
        "4111 1111 1111 1111",
    ] {
        let (mut s, id) = store_with_picture();
        assert_eq!(s.ocr_record(id, Ok(text.into())), Kept::Nothing, "{text}");
        assert_eq!(
            text_of(&s, id).as_deref(),
            Some(""),
            "marked as looked at, nothing kept"
        );
        assert!(s.clips[0].picture_text().is_none());
        let json = serde_json::to_string(&s.clips[0]).unwrap();
        assert!(!json.contains("ghp_") && !json.contains("4111"), "{json}");
    }
}

#[test]
fn the_ignore_patterns_and_saved_secrets_apply_to_picture_text() {
    let (mut s, id) = store_with_picture();
    s.settings.add_dont_save_pattern("(?i)internal only");
    assert_eq!(
        s.ocr_record(id, Ok("INTERNAL ONLY\nplan".into())),
        Kept::Nothing
    );
    let (mut s, id) = store_with_picture();
    s.add_secret("Bank", "correct horse 42").unwrap();
    assert_eq!(
        s.ocr_record(id, Ok("correct horse 42".into())),
        Kept::Nothing
    );
}

#[test]
fn a_picture_from_an_excluded_app_is_never_read() {
    let app = AppRef {
        name: "Vault".into(),
        id: "com.example.vault".into(),
        path: String::new(),
    };
    let mut s = Store::empty(None);
    s.settings.ocr_index = true;
    s.copy_source = Some(app.clone());
    s.add_image(2, 2, vec![255; 16], 7);
    s.copy_source = None;
    let id = s.clips[0].id;
    // The app is put on the Exclude list after the picture was saved.
    s.settings.excluded_apps.push(app);
    assert!(s.ocr_next().is_none(), "never handed to the recogniser");
    assert_eq!(text_of(&s, id).as_deref(), Some(""));
    // Even a text that arrives for it is not kept.
    s.clips[0].ocr_text = None;
    assert_eq!(s.ocr_record(id, Ok("hello".into())), Kept::Nothing);
    assert_eq!(text_of(&s, id).as_deref(), Some(""));
}

#[test]
fn with_the_allow_list_only_listed_apps_are_read() {
    let (mut s, id) = store_with_picture();
    s.settings.exclude_all_except = true;
    assert!(s.ocr_next().is_none(), "no known app: not on the list");
    assert_eq!(text_of(&s, id).as_deref(), Some(""));
}

#[test]
fn a_picture_too_large_is_not_tried_again() {
    let (mut s, id) = store_with_picture();
    assert!(s.ocr_next().is_some());
    assert_eq!(s.ocr_record(id, Err(OcrError::TooLarge)), Kept::Nothing);
    assert_eq!(text_of(&s, id).as_deref(), Some(""));
    assert_eq!(s.clips[0].ocr_failed, None, "it is not a failure");
    assert!(s.ocr_next().is_none());
}

const DAY: u64 = RETRY_AFTER;

/// A recogniser that can be broken and mended, and that may say it can't work at all.
struct Flaky {
    working: std::sync::atomic::AtomicBool,
    unavailable: Option<&'static str>,
    calls: AtomicUsize,
}

impl Flaky {
    fn new(working: bool) -> Arc<Flaky> {
        Arc::new(Flaky {
            working: working.into(),
            unavailable: None,
            calls: AtomicUsize::new(0),
        })
    }
}

impl Engine for Flaky {
    fn recognise(&self, _: &Picture<'_>) -> Result<String, OcrError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.working.load(Ordering::SeqCst) {
            Ok("Receipt 7".into())
        } else {
            Err(OcrError::Engine("broken install".into()))
        }
    }

    fn unavailable(&self) -> Option<&'static str> {
        self.unavailable
    }
}

#[test]
fn an_engine_error_is_a_failure_not_a_reading_with_no_text() {
    let (mut s, id) = store_with_picture();
    assert!(s.ocr_next().is_some());
    let err = Err(OcrError::Engine("no".into()));
    assert_eq!(s.ocr_record_at(id, err, 1000), Kept::Nothing);
    assert_eq!(text_of(&s, id), None, "not marked as looked at");
    assert_eq!(
        s.clips[0].ocr_failed,
        Some(OcrFailure {
            attempts: 1,
            at: 1000
        })
    );
    assert_eq!(s.ocr_status, OcrStatus::Failed("no".into()));
    // "Read, no text" is something else.
    let (mut s, id) = store_with_picture();
    s.ocr_record(id, Ok(String::new()));
    assert_eq!(text_of(&s, id).as_deref(), Some(""));
    assert_eq!(s.clips[0].ocr_failed, None);
    assert_eq!(s.ocr_status, OcrStatus::Working);
}

#[test]
fn a_failed_picture_is_read_after_the_next_start_without_toggling_the_setting() {
    let (mut s, id) = store_with_picture();
    let fake = Flaky::new(false);
    let (id2, img) = s.ocr_next_at(1000).unwrap();
    assert_eq!(id2, id);
    let out = read(&(fake.clone() as Arc<dyn Engine>), img, TIME_LIMIT);
    s.ocr_record_at(id, out, 1000);
    // Not again in this run, however long it lasts...
    assert!(s.ocr_next_at(1000).is_none());
    assert!(s.ocr_next_at(1000 + 10 * DAY).is_none());
    // ...but after a restart (the set of pictures given out is empty), with the engine mended.
    s.ocr_tried.clear();
    fake.working.store(true, Ordering::SeqCst);
    let shared = Mutex::new(s);
    assert_eq!(
        index_one(&shared, &(fake as Arc<dyn Engine>), TIME_LIMIT),
        Some(id)
    );
    let s = shared.lock_or_recover();
    assert_eq!(text_of(&s, id).as_deref(), Some("Receipt 7"));
    assert_eq!(s.clips[0].ocr_failed, None, "the failure is forgotten");
    assert_eq!(s.ocr_status, OcrStatus::Working);
}

#[test]
fn retries_wait_a_day_and_stop_after_the_cap() {
    let (mut s, id) = store_with_picture();
    let mut now = 1000;
    let fail = |s: &mut Store, now| {
        s.ocr_record_at(id, Err(OcrError::Engine("x".into())), now);
    };
    // First failure: waits for the next start.
    assert!(s.ocr_next_at(now).is_some());
    fail(&mut s, now);
    s.ocr_tried.clear();
    // Second failure (on the next start): now a day must pass.
    assert!(s.ocr_next_at(now).is_some());
    now += 5;
    fail(&mut s, now);
    s.ocr_tried.clear();
    assert!(s.ocr_next_at(now + DAY - 1).is_none(), "too early");
    now += DAY;
    assert!(s.ocr_next_at(now).is_some(), "a day later");
    fail(&mut s, now);
    // Third failure: a day again, even without a restart.
    assert!(s.ocr_next_at(now + DAY - 1).is_none());
    now += DAY;
    assert!(s.ocr_next_at(now).is_some());
    fail(&mut s, now);
    // The fourth failure is the last: given up on, and it says so.
    assert_eq!(s.clips[0].ocr_failed.unwrap().attempts, MAX_ATTEMPTS);
    assert_eq!(text_of(&s, id).as_deref(), Some(""));
    assert!(s.ocr_next_at(now + 100 * DAY).is_none());
}

#[test]
fn due_follows_the_schedule() {
    let f = |attempts, at| OcrFailure { attempts, at };
    assert!(due(f(1, 5), 5, false) && !due(f(1, 5), 9_999_999, true));
    assert!(!due(f(2, 100), 100 + DAY - 1, false) && due(f(2, 100), 100 + DAY, true));
    assert!(!due(f(MAX_ATTEMPTS, 0), u64::MAX, false));
    // A clock that went back does not make it due.
    assert!(!due(f(3, 1_000_000), 10, false));
}

#[test]
fn a_recogniser_that_cannot_work_is_not_given_pictures() {
    let (s, _) = store_with_picture();
    let shared = Mutex::new(s);
    let fake = Arc::new(Flaky {
        working: true.into(),
        unavailable: Some("no language"),
        calls: AtomicUsize::new(0),
    });
    assert_eq!(
        index_one(&shared, &(fake.clone() as Arc<dyn Engine>), TIME_LIMIT),
        None
    );
    assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
    let s = shared.lock_or_recover();
    assert_eq!(s.ocr_unavailable, Some("no language"));
    assert_eq!(s.clips[0].ocr_failed, None, "no retry was used up");
    assert_eq!(s.clips[0].ocr_text, None);
}

#[test]
fn the_state_text_says_what_is_wrong() {
    let working = state(None, &OcrStatus::Working, true).unwrap();
    assert!(working.ok && working.text.contains("working"));
    let idle = state(None, &OcrStatus::Idle, true).unwrap();
    assert!(idle.ok);
    let failed = state(None, &OcrStatus::Failed("broken install".into()), true).unwrap();
    assert!(
        !failed.ok && failed.text.contains("broken install"),
        "{}",
        failed.text
    );
    // Off, and nothing wrong: nothing to say.
    assert_eq!(state(None, &OcrStatus::Working, false), None);
    // Can't work: said even with the setting off, with the reason.
    let gone = state(
        Some("the tesseract program is not installed"),
        &OcrStatus::Idle,
        false,
    )
    .unwrap();
    assert!(!gone.ok && gone.text.contains("tesseract"), "{}", gone.text);
    assert!(!missing_reason().is_empty());
}

#[test]
fn a_failure_survives_a_round_trip_and_older_rows_have_none() {
    let (mut s, id) = store_with_picture();
    s.ocr_record_at(id, Err(OcrError::TimedOut), 77);
    let json = serde_json::to_string(&s.clips[0]).unwrap();
    let back: Clip = serde_json::from_str(&json).unwrap();
    assert_eq!(
        back.ocr_failed,
        Some(OcrFailure {
            attempts: 1,
            at: 77
        })
    );
    let old = r#"{"id":7,"data":{"Image":{"width":3,"height":2}},"hash":3,"created":80}"#;
    let old: Clip = serde_json::from_str(old).unwrap();
    assert_eq!(old.ocr_failed, None);
    assert!(!serde_json::to_string(&old).unwrap().contains("ocr_failed"));
}

#[test]
fn turning_the_setting_off_forgets_failures_too() {
    let (mut s, id) = store_with_picture();
    s.ocr_record_at(id, Err(OcrError::TimedOut), 77);
    s.clear_ocr_text();
    assert_eq!(s.clips[0].ocr_failed, None);
    assert!(s.ocr_tried.is_empty());
}

#[test]
fn hidden_pictures_and_other_items_are_left_alone() {
    let (mut s, id) = store_with_picture();
    s.add_text("hello".into());
    let text_id = s.clips[0].id;
    assert_eq!(s.ocr_record(text_id, Ok("x".into())), Kept::Nothing);
    assert_eq!(text_of(&s, text_id), None);
    s.clips.iter_mut().find(|c| c.id == id).unwrap().sensitive = Some(Sensitive::Manual);
    assert!(s.ocr_next().is_none());
}

#[test]
fn index_one_reads_the_newest_picture_and_the_worker_path_stores_it() {
    let (s, id) = store_with_picture();
    let shared = Mutex::new(s);
    let fake = Fake::saying("Boarding pass\nGate 12");
    assert_eq!(index_one(&shared, &engine(&fake), TIME_LIMIT), Some(id));
    assert_eq!(index_one(&shared, &engine(&fake), TIME_LIMIT), None);
    assert_eq!(
        text_of(&shared.lock_or_recover(), id).as_deref(),
        Some("Boarding pass\nGate 12")
    );
    assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn turning_the_setting_off_forgets_the_text() {
    let (mut s, id) = store_with_picture();
    s.ocr_record(id, Ok("kept text".into()));
    assert_eq!(s.clear_ocr_text(), 1);
    assert_eq!(text_of(&s, id), None);
    assert!(s.clips[0].picture_text().is_none());
}

#[test]
fn clear_history_takes_the_text_with_it() {
    let (mut s, id) = store_with_picture();
    s.ocr_record(id, Ok("kept text".into()));
    s.clear(false);
    assert!(s.clips.is_empty());
}

#[test]
fn the_search_finds_the_picture_by_its_text_and_shows_the_line() {
    let q = |t: &str| Query::new(t, SearchMode::Exact);
    let text = "Quarterly report\nRevenue grew 12%\nThanks";
    assert_eq!(
        matching_line(text, &q("revenue")).as_deref(),
        Some("Revenue grew 12%")
    );
    assert_eq!(matching_line(text, &q("invoice")), None);
    let fuzzy = Query::new("rvnu", SearchMode::Fuzzy);
    assert_eq!(
        matching_line(text, &fuzzy).as_deref(),
        Some("Revenue grew 12%")
    );
    let long = format!("{}needle", "a".repeat(100));
    let line = matching_line(&long, &q("needle")).unwrap();
    assert_eq!(line.chars().count(), 81);
}

#[test]
fn picture_text_survives_a_round_trip_and_older_rows_have_none() {
    let (mut s, id) = store_with_picture();
    s.ocr_record(id, Ok("round trip".into()));
    let json = serde_json::to_string(&s.clips[0]).unwrap();
    let back: Clip = serde_json::from_str(&json).unwrap();
    assert_eq!(back.picture_text(), Some("round trip"));
    // A row written before this field existed.
    let old = r#"{"id":7,"data":{"Image":{"width":3,"height":2}},"hash":3,"created":80}"#;
    let old: Clip = serde_json::from_str(old).unwrap();
    assert_eq!(old.ocr_text, None);
    assert!(!serde_json::to_string(&old).unwrap().contains("ocr_text"));
}

#[test]
fn on_demand_reads_in_the_background_and_reports_once() {
    let fake = Fake::saying("copy me");
    let mut od = OnDemand::default();
    assert!(od.poll().is_none());
    od.start(
        engine(&fake),
        5,
        picture(),
        eframe::egui::Context::default(),
    );
    assert!(od.busy(5) && od.is_busy());
    let mut got = None;
    for _ in 0..200 {
        got = od.poll();
        if got.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let (id, text) = got.unwrap();
    assert_eq!((id, text.unwrap().as_str()), (5, "copy me"));
    assert!(!od.is_busy());
    assert!(od.poll().is_none());
}

/// The real recogniser of this computer, on a picture of words drawn here (macOS: Vision;
/// Windows: Windows.Media.Ocr; Linux: `tesseract`). It needs the system's own engine and,
/// on Windows, a recognition language, so it is not part of the normal run:
/// `cargo test -p clipcraft ocr::tests::the_real_engine -- --ignored`.
#[test]
#[ignore = "needs the system's own recogniser; run it by hand (see the doc comment)"]
fn the_real_engine_reads_a_drawn_word() {
    let Some(engine) = system() else {
        eprintln!("no recogniser on this computer: nothing to check");
        return;
    };
    let (w, h, rgba) = crate::ocr_native::sample_picture("HELLO CLIPCRAFT");
    let text = read(&engine, Arc::new((w, h, rgba)), TIME_LIMIT).unwrap();
    assert!(text.to_uppercase().contains("CLIPCRAFT"), "read: {text:?}");
}
