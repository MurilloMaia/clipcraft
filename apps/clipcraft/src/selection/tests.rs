use super::*;
use crate::platform::Marks;
use crate::store::AppRef;
use std::cell::RefCell;
use std::rc::Rc;

fn target(id: &str) -> FrontTarget {
    FrontTarget {
        app: AppRef {
            name: id.to_string(),
            id: id.to_string(),
            path: String::new(),
        },
        handle: 7,
    }
}

/// The store edition reads no selection: whatever the settings say, the system is not asked.
#[cfg(feature = "app-store")]
#[test]
fn the_store_edition_never_asks_for_the_selection() {
    let (got, asked) = step(SelectionRead::Text("text".into()), false, true);
    assert_eq!(got, Step::Done(Found::Empty(Gap::NotInThisEdition)));
    assert_eq!(asked, 0);
}

/// A system whose reading is fixed, and that counts how often it was asked.
struct Fake {
    read: SelectionRead,
    asked: Arc<std::sync::atomic::AtomicUsize>,
}

impl System for Fake {
    fn read(&mut self, _: Option<&FrontTarget>) -> SelectionRead {
        self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::mem::replace(&mut self.read, SelectionRead::Nothing)
    }
    fn copy_selection(&mut self, _: &Mutex<Store>) -> Copied {
        Copied {
            found: Found::Empty(Gap::Nothing),
            restored: true,
        }
    }
}

fn step(read: SelectionRead, excluded: bool, copy: bool) -> (Step, usize) {
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut f = Fake {
        read,
        asked: asked.clone(),
    };
    let t = target("app");
    let got = plan(excluded, copy, Some(&t), &mut f);
    (got, asked.load(std::sync::atomic::Ordering::SeqCst))
}

#[cfg(not(feature = "app-store"))]
#[test]
fn an_excluded_app_is_never_asked_and_gives_an_empty_result() {
    let (got, asked) = step(SelectionRead::Text("secret".into()), true, true);
    assert_eq!(got, Step::Done(Found::Empty(Gap::Excluded)));
    assert_eq!(
        asked, 0,
        "the selection of an excluded app is not even read"
    );
}

#[cfg(not(feature = "app-store"))]
#[test]
fn the_accessibility_step_gives_the_text_or_says_why_not() {
    let text = |t: &str| step(SelectionRead::Text(t.into()), false, false).0;
    assert_eq!(text("abc"), Step::Done(Found::Text("abc".into())));
    assert_eq!(
        step(SelectionRead::Secure, false, true).0,
        Step::Done(Found::Empty(Gap::Confidential)),
        "a password field is never read, not even by the fallback"
    );
    assert_eq!(
        step(SelectionRead::NoPermission, false, true).0,
        Step::Done(Found::Empty(Gap::NoPermission))
    );
    assert_eq!(
        step(SelectionRead::Nothing, false, false).0,
        Step::Done(Found::Empty(Gap::Nothing)),
        "the fallback is off by default"
    );
    assert_eq!(step(SelectionRead::Nothing, false, true).0, Step::NeedsCopy);
    // With text found, the key is never pressed.
    assert_eq!(
        step(SelectionRead::Text("x".into()), false, true).0,
        Step::Done(Found::Text("x".into()))
    );
}

/// #387 (review of 0.16.0): on Linux the app checked against Exclusions is the one in front
/// when the snippet is chosen, looked up then; when that lookup fails there is no app, and
/// the app remembered from earlier is not used in its place. Elsewhere the remembered app is
/// the one, and the fresh lookup is not made.
#[test]
fn linux_uses_a_fresh_front_app_and_never_a_stale_one() {
    use crate::platform::selection_target;
    let old = target("old");
    let now = target("now");
    // Linux, the lookup works: the app in front now, whatever was remembered.
    assert_eq!(
        selection_target(true, || Some(now.clone()), Some(old.clone())),
        Some(now.clone())
    );
    // Linux, the lookup fails: no app (the reading then says the app is unknown).
    assert_eq!(selection_target(true, || None, Some(old.clone())), None);
    // Other systems: the remembered app, with no lookup.
    let looked = std::cell::Cell::new(false);
    let got = selection_target(
        false,
        || {
            looked.set(true);
            Some(now.clone())
        },
        Some(old.clone()),
    );
    assert_eq!(got, Some(old.clone()));
    assert!(!looked.get());
    // ClipCraft itself in front (its pop-up): the app before it is the one meant.
    let mut own = target("own");
    own.app.name = "ClipCraft".into();
    assert_eq!(
        selection_target(true, || Some(own.clone()), Some(old.clone())),
        Some(old)
    );
    // And what an unknown app comes to: nothing is read.
    assert_eq!(
        crate::platform::primary_selection_read(None, || Some("x".into())),
        SelectionRead::UnknownApp
    );
}

/// #387: the PRIMARY selection belongs to the system, so on Linux it is read only for an app
/// that is known and was checked against Exclusions; an unknown app gives its own gap.
#[cfg(not(feature = "app-store"))]
#[test]
fn the_primary_selection_is_read_only_for_a_known_app() {
    use crate::platform::primary_selection_read as read;
    let asked = std::cell::Cell::new(false);
    let unknown = read(None, || {
        asked.set(true);
        Some("secret".into())
    });
    assert_eq!(unknown, SelectionRead::UnknownApp);
    assert!(!asked.get(), "the selection is not even read");
    let t = target("app");
    assert_eq!(
        read(Some(&t), || Some("abc".into())),
        SelectionRead::Text("abc".into())
    );
    assert_eq!(
        read(Some(&t), || Some(String::new())),
        SelectionRead::Nothing
    );
    assert_eq!(read(Some(&t), || None), SelectionRead::Nothing);

    // What each case comes to, with the Exclusions check in front of it.
    let mut s = Store::empty(None);
    s.settings.excluded_apps.push(t.app.clone());
    let run = |target: Option<&FrontTarget>| {
        let mut f = Fake {
            read: read(target, || Some("text".into())),
            asked: Arc::default(),
        };
        plan(is_excluded(&s, target), true, target, &mut f)
    };
    assert_eq!(run(Some(&t)), Step::Done(Found::Empty(Gap::Excluded)));
    assert_eq!(run(None), Step::Done(Found::Empty(Gap::UnknownApp)));
    assert_eq!(
        run(Some(&target("other"))),
        Step::Done(Found::Text("text".into()))
    );
    assert!(!Gap::UnknownApp.message().is_empty());
}

#[test]
fn exclusions_follow_the_rules_of_a_copy() {
    let mut s = Store::empty(None);
    let t = target("com.bank.app");
    assert!(!is_excluded(&s, Some(&t)));
    s.settings.excluded_apps.push(t.app.clone());
    assert!(is_excluded(&s, Some(&t)));
    assert!(!is_excluded(&s, Some(&target("other"))));
    // "Ignore all apps except the listed ones": an unlisted or unknown app is excluded.
    s.settings.exclude_all_except = true;
    assert!(!is_excluded(&s, Some(&t)));
    assert!(is_excluded(&s, Some(&target("other"))));
    assert!(is_excluded(&s, None));
}

// ---------------------------------------------------------------- the fallback

type Landed = Box<dyn FnMut(&str)>;

/// A clipboard and a copy key in one, sharing what is on the clipboard.
struct Rig {
    text: Rc<RefCell<Option<String>>>,
    counter: Rc<RefCell<u64>>,
    /// What the app in front copies when the key is pressed (None: it copies nothing).
    selected: Option<String>,
    marks: Marks,
    snapshot: Snapshot,
    restore_ok: bool,
    pressed: u32,
    restored: Vec<Snapshot>,
    /// A watcher pass that read the clipboard just before the store's lock is taken: it
    /// is called with every text that lands on the clipboard.
    on_landed: Option<Landed>,
}

impl Rig {
    fn new(clipboard: Option<&str>, selected: Option<&str>) -> Self {
        Rig {
            text: Rc::new(RefCell::new(clipboard.map(str::to_string))),
            counter: Rc::new(RefCell::new(1)),
            selected: selected.map(str::to_string),
            marks: Marks::default(),
            snapshot: match clipboard {
                Some(t) => Snapshot::Text {
                    text: t.to_string(),
                    rich: None,
                },
                None => Snapshot::Empty,
            },
            restore_ok: true,
            pressed: 0,
            restored: Vec::new(),
            on_landed: None,
        }
    }

    fn land(&mut self, text: Option<String>) {
        *self.text.borrow_mut() = text.clone();
        *self.counter.borrow_mut() += 1;
        if let (Some(t), Some(f)) = (text, self.on_landed.as_mut()) {
            f(&t);
        }
    }
}

struct RigBoard<'a>(&'a RefCell<Rig>);
struct RigKeys<'a>(&'a RefCell<Rig>);

impl Board for RigBoard<'_> {
    fn snapshot(&mut self) -> Snapshot {
        self.0.borrow().snapshot.clone()
    }
    fn counter(&mut self) -> Option<u64> {
        Some(*self.0.borrow().counter.borrow())
    }
    fn text(&mut self) -> Option<String> {
        self.0.borrow().text.borrow().clone()
    }
    fn marks(&mut self) -> Marks {
        self.0.borrow().marks.clone()
    }
    fn restore(&mut self, snapshot: &Snapshot) -> bool {
        let mut rig = self.0.borrow_mut();
        rig.restored.push(snapshot.clone());
        if !rig.restore_ok {
            return false;
        }
        let text = match snapshot {
            Snapshot::Text { text, .. } => Some(text.clone()),
            _ => None,
        };
        rig.land(text);
        true
    }
}

impl Keys for RigKeys<'_> {
    fn copy(&mut self) {
        let mut rig = self.0.borrow_mut();
        rig.pressed += 1;
        if let Some(t) = rig.selected.clone() {
            rig.land(Some(t));
        }
    }
}

fn run(rig: Rig) -> (Copied, Rig, Arc<Mutex<Store>>) {
    let store = Arc::new(Mutex::new(Store::empty(None)));
    let rig = RefCell::new(rig);
    let got = copy_selection(
        &store,
        &mut RigBoard(&rig),
        &mut RigKeys(&rig),
        Duration::from_millis(60),
    );
    (got, rig.into_inner(), store)
}

#[test]
fn the_fallback_reads_the_copy_and_puts_the_clipboard_back() {
    let (got, rig, store) = run(Rig::new(Some("my clipboard"), Some("the selection")));
    assert_eq!(got.found, Found::Text("the selection".into()));
    assert!(got.restored);
    assert_eq!(rig.pressed, 1);
    assert_eq!(rig.text.borrow().as_deref(), Some("my clipboard"));
    assert_eq!(
        rig.restored,
        vec![Snapshot::Text {
            text: "my clipboard".into(),
            rich: None
        }]
    );
    let s = store.lock_or_recover();
    assert_eq!(s.last_seen, hash_text("my clipboard"));
    assert!(
        !s.selection_claim.covers(hash_text("other"), Instant::now()),
        "the hold ends with the fallback"
    );
}

#[test]
fn an_empty_clipboard_is_left_empty_and_formatting_is_put_back() {
    let (got, rig, _) = run(Rig::new(None, Some("x")));
    assert_eq!(got.found, Found::Text("x".into()));
    assert_eq!(rig.restored, vec![Snapshot::Empty]);
    assert_eq!(*rig.text.borrow(), None);

    let rich = clipcraft_model::Rich::new(Some("<b>a</b>".into()), None);
    let mut r = Rig::new(Some("a"), Some("sel"));
    r.snapshot = Snapshot::Text {
        text: "a".into(),
        rich: rich.clone(),
    };
    let (_, rig, _) = run(r);
    assert_eq!(
        rig.restored,
        vec![Snapshot::Text {
            text: "a".into(),
            rich
        }],
        "what the snapshot held, formatting included, is what is restored"
    );
}

#[test]
fn nothing_selected_changes_nothing() {
    let (got, rig, _) = run(Rig::new(Some("keep"), None));
    assert_eq!(got.found, Found::Empty(Gap::Nothing));
    assert!(got.restored);
    assert!(
        rig.restored.is_empty(),
        "an untouched clipboard is not rewritten"
    );
    assert_eq!(rig.text.borrow().as_deref(), Some("keep"));
}

#[test]
fn a_picture_or_files_on_the_clipboard_stop_the_fallback_before_any_key() {
    let mut r = Rig::new(Some("x"), Some("sel"));
    r.snapshot = Snapshot::Unsupported;
    let (got, rig, _) = run(r);
    assert_eq!(got.found, Found::Empty(Gap::BusyClipboard));
    assert_eq!(rig.pressed, 0);
    assert!(rig.restored.is_empty());
}

#[test]
fn a_copy_marked_confidential_is_dropped_and_the_clipboard_still_restored() {
    let mut r = Rig::new(Some("mine"), Some("hunter2"));
    r.marks.confidential = true;
    let (got, rig, _) = run(r);
    assert_eq!(got.found, Found::Empty(Gap::Confidential));
    assert_eq!(rig.text.borrow().as_deref(), Some("mine"));
    let mut r = Rig::new(Some("mine"), Some("otp"));
    r.marks.transient = true;
    assert_eq!(run(r).0.found, Found::Empty(Gap::Confidential));
}

#[test]
fn a_clipboard_that_cannot_be_restored_is_reported() {
    let mut r = Rig::new(Some("mine"), Some("sel"));
    r.restore_ok = false;
    let (got, _, _) = run(r);
    assert_eq!(got.found, Found::Text("sel".into()));
    assert!(!got.restored);
}

#[test]
fn the_watcher_saves_neither_the_temporary_copy_nor_the_restored_clipboard() {
    use crate::monitor::record_text;
    let store = Arc::new(Mutex::new(Store::empty(None)));
    let rig = RefCell::new(Rig::new(Some("my clipboard"), Some("the selection")));
    // Every text that lands is also read by a watcher pass that took `last_seen` before
    // it, and records it unless the store says it is ClipCraft's own.
    let seen_by_watcher = Rc::new(RefCell::new(Vec::<String>::new()));
    {
        let store = store.clone();
        let log = seen_by_watcher.clone();
        rig.borrow_mut().on_landed = Some(Box::new(move |t| {
            log.borrow_mut().push(t.to_string());
            let mut s = store.lock_or_recover();
            record_text(
                &mut s,
                t.to_string(),
                None,
                &Marks::default(),
                None,
                None,
                false,
                false,
            );
        }));
    }
    let got = copy_selection(
        &store,
        &mut RigBoard(&rig),
        &mut RigKeys(&rig),
        Duration::from_millis(60),
    );
    assert_eq!(got.found, Found::Text("the selection".into()));
    assert_eq!(
        *seen_by_watcher.borrow(),
        vec!["the selection".to_string(), "my clipboard".to_string()],
        "the watcher did see both copies land"
    );
    assert!(
        store.lock_or_recover().clips.is_empty(),
        "and saved neither of them"
    );
    // A pass that reads the restored clipboard later, after the hold ended, is ClipCraft's
    // own copy still (the last seen hash), and so is a late read of the temporary one.
    let mut s = store.lock_or_recover();
    assert!(!record_text(
        &mut s,
        "my clipboard".into(),
        None,
        &Marks::default(),
        None,
        None,
        false,
        false
    ));
    assert!(!record_text(
        &mut s,
        "the selection".into(),
        None,
        &Marks::default(),
        None,
        None,
        false,
        false
    ));
    assert!(s.clips.is_empty());
}

#[test]
fn a_real_copy_after_the_claim_runs_out_is_saved() {
    use crate::monitor::record_text;
    let mut s = Store::empty(None);
    let t0 = Instant::now();
    s.selection_claim.note(hash_text("the selection"), t0);
    assert!(s.selection_claim.covers(hash_text("the selection"), t0));
    let later = t0 + KEEP + Duration::from_millis(1);
    assert!(
        !s.selection_claim.covers(hash_text("the selection"), later),
        "the same text copied by the person later is theirs"
    );
    // The hold has a deadline of its own, so a dead thread cannot silence the watcher.
    s.selection_claim.hold(t0);
    assert!(s.selection_claim.covers(1, t0));
    assert!(
        !s.selection_claim
            .covers(1, t0 + HOLD_MAX + Duration::from_millis(1))
    );
    s.selection_claim = Claim::default();
    assert!(record_text(
        &mut s,
        "copied by me".into(),
        None,
        &Marks::default(),
        None,
        None,
        false,
        false
    ));
    assert_eq!(s.clips.len(), 1);
}

// ---------------------------------------------------------------- in the app

use crate::app::tests::test_app;

/// A fake system reading `read`, whose fallback finds `copied`. Each stage (the reading,
/// then the fallback) asks for a system of its own.
fn fake(read: fn() -> SelectionRead, copied: Copied) -> impl Fn() -> Box<dyn System> + Send + Sync {
    struct F(fn() -> SelectionRead, Copied);
    impl System for F {
        fn read(&mut self, _: Option<&FrontTarget>) -> SelectionRead {
            (self.0)()
        }
        fn copy_selection(&mut self, _: &Mutex<Store>) -> Copied {
            self.1.clone()
        }
    }
    move || Box::new(F(read, copied.clone()))
}

fn settle(app: &mut ShelfApp, ctx: &egui::Context) {
    let end = Instant::now() + Duration::from_secs(5);
    while app.clipboard.selection.busy() && Instant::now() < end {
        app.poll_selection(ctx);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!app.clipboard.selection.busy(), "the reading finished");
}

fn app_with(
    content: &str,
    system: impl Fn() -> Box<dyn System> + Send + Sync + 'static,
) -> (egui::Context, ShelfApp, u64) {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.clipboard.selection.use_fake(system);
    let id = app
        .store
        .lock_or_recover()
        .add_text_snippet(None, "S", content);
    (ctx, app, id)
}

#[cfg(not(feature = "app-store"))]
#[test]
fn a_snippet_is_filled_with_the_selection_and_the_cursor_still_works() {
    let (ctx, mut app, id) = app_with(
        "> {selection}{cursor} <",
        fake(
            || SelectionRead::Text("quoted".into()),
            Copied {
                found: Found::Empty(Gap::Nothing),
                restored: true,
            },
        ),
    );
    app.use_snippet_id(&ctx, id, false);
    settle(&mut app, &ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("> quoted <"));
}

#[cfg(not(feature = "app-store"))]
#[test]
fn nothing_selected_fills_nothing_and_says_so() {
    let (ctx, mut app, id) = app_with(
        "[{selection}]",
        fake(
            || SelectionRead::Nothing,
            Copied {
                found: Found::Empty(Gap::Nothing),
                restored: true,
            },
        ),
    );
    app.use_snippet_id(&ctx, id, false);
    settle(&mut app, &ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("[]"));
    assert_eq!(
        app.clipboard.selection.told,
        vec![Gap::Nothing],
        "a message says nothing was found"
    );
}

#[test]
fn a_snippet_without_selection_never_reads_it() {
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let a = asked.clone();
    let (ctx, mut app, id) = app_with("plain {clipboard}", move || {
        a.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Box::new(Silent)
    });
    app.use_snippet_id(&ctx, id, false);
    assert!(!app.clipboard.selection.busy());
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("plain "));
}

#[cfg(not(feature = "app-store"))]
#[test]
fn the_fallback_runs_only_when_the_setting_is_on() {
    let found = Copied {
        found: Found::Text("copied".into()),
        restored: true,
    };
    let (ctx, mut app, id) = app_with(
        "<{selection}>",
        fake(|| SelectionRead::Nothing, found.clone()),
    );
    assert!(!app.store.lock_or_recover().settings.snippet_selection_copy);
    app.use_snippet_id(&ctx, id, false);
    settle(&mut app, &ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("<>"));

    let (ctx, mut app, id) = app_with("<{selection}>", fake(|| SelectionRead::Nothing, found));
    app.store.lock_or_recover().settings.snippet_selection_copy = true;
    app.use_snippet_id(&ctx, id, false);
    settle(&mut app, &ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("<copied>"));
}

/// #373 with #375: the history keeps the paste with the selection it was filled with, and
/// using that item later acts as the snippet, so the selection is read again then.
#[cfg(not(feature = "app-store"))]
#[test]
fn a_kept_paste_holds_its_text_and_using_it_reads_the_selection_again() {
    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let r = reads.clone();
    let (ctx, mut app, id) = app_with("<{selection}>", move || {
        let n = r.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let text = if n == 0 { "first" } else { "second" };
        Box::new(Fixed(SelectionRead::Text(text.into())))
    });
    app.store.lock_or_recover().clips.clear();
    app.use_snippet_id(&ctx, id, false);
    settle(&mut app, &ctx);
    let item = {
        let s = app.store.lock_or_recover();
        assert_eq!(s.clips.len(), 1, "one item for the paste");
        assert_eq!(s.clips[0].text(), Some("<first>"));
        assert_eq!(
            s.clips[0].snippet.map(clipcraft_model::SnippetRef::id),
            Some(id)
        );
        s.clips[0].id
    };
    app.pick(&ctx, crate::app::Pick::Clip(item), How::CopyOnly);
    settle(&mut app, &ctx);
    assert_eq!(app.clipboard.last_text.as_deref(), Some("<second>"));
    assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 2);
    // As with `{ask:...}` answers, the new filling is an item of its own, on top.
    let s = app.store.lock_or_recover();
    let texts: Vec<_> = s.clips.iter().map(|c| c.text()).collect();
    assert_eq!(texts, vec![Some("<second>"), Some("<first>")]);
}

/// A system whose reading is always the same.
struct Fixed(SelectionRead);

impl System for Fixed {
    fn read(&mut self, _: Option<&FrontTarget>) -> SelectionRead {
        std::mem::replace(&mut self.0, SelectionRead::Nothing)
    }
    fn copy_selection(&mut self, _: &Mutex<Store>) -> Copied {
        Copied {
            found: Found::Empty(Gap::Nothing),
            restored: true,
        }
    }
}

#[cfg(not(feature = "app-store"))]
#[test]
fn joined_snippets_share_one_selection() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = test_app(&ctx);
    app.clipboard.selection.use_fake(fake(
        || SelectionRead::Text("S".into()),
        Copied {
            found: Found::Empty(Gap::Nothing),
            restored: true,
        },
    ));
    let ids: Vec<u64> = {
        let mut s = app.store.lock_or_recover();
        ["a {selection}", "b {selection}"]
            .iter()
            .map(|c| s.add_text_snippet(None, "S", c))
            .collect()
    };
    app.use_snippets_joined(&ctx, &ids, How::CopyOnly);
    settle(&mut app, &ctx);
    let text = app.clipboard.last_text.clone().unwrap_or_default();
    // No text in the message: the clipboard passes through the secrets path in other tests.
    assert!(text.contains("a S") && text.contains("b S"));
}
