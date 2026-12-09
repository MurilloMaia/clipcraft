//! The window's half of the clipboard tools of an AI tool (#318): `clipboard_copy`, `queue_load`,
//! `history_pin` and `secret_open`. The checks and the store's part are in
//! `ai_bridge/clipboard.rs`; this is what needs the window, the clipboard and the paste queue.
//!
//! **No tool here presses the paste key.** A copy loads the clipboard (`set_clipboard_text`), the
//! queue loads its first item (`start_queue`), a pin changes a flag and `secret_open` changes
//! the tab; none calls `after_use`, `paste_into_front_app` or the queue's `queue_next` (the
//! person's shortcut). `the_clipboard_tools_cannot_reach_a_key_press` follows the calls to prove
//! it. Each shows the person a toast that names the tool.

use crate::ai_bridge::{
    ClipboardPlan, Who, clipboard_limits, clipboard_note, clipboard_plan, keep_all, keep_text,
    pin_item,
};
use crate::app::ShelfApp;
use crate::i18n::tf;
use crate::store::now_secs;
use crate::sync::LockExt;
use clipcraft_bridge::protocol::{Command, ErrorBody, ErrorCode, Reply};
use eframe::egui;
use std::time::{Duration, Instant};

/// A tool may bring the Secrets screen forward at most this often, so one that asks again and
/// again cannot keep the window out of the person's hands.
const OPEN_EVERY: Duration = Duration::from_secs(5);

fn busy(message: &str) -> ErrorBody {
    ErrorBody::new(ErrorCode::Busy, message)
}

fn practice_busy() -> ErrorBody {
    busy(
        "The person is taking a practice tour in ClipCraft, so nothing is copied or changed for AI tools until it ends. Try again in a few minutes.",
    )
}

impl ShelfApp {
    /// Run a clipboard tool's command on the window's thread (`control.rs`).
    pub(crate) fn run_ai_clipboard(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        match command {
            Command::ClipboardCopy(_) => self.ai_copy(ctx, who, command),
            Command::QueueLoad(_) => self.ai_queue(ctx, who, command),
            Command::HistoryPin(_) => self.ai_pin(ctx, who, command),
            Command::SecretOpen(_) => self.ai_open_secret(ctx, who, command),
            _ => Err(ErrorBody::new(
                ErrorCode::Unsupported,
                "not a clipboard tool",
            )),
        }
    }

    /// While the person's paste queue runs the clipboard is its: a tool must not swap the item
    /// the person is about to paste.
    fn ai_queue_running(&self) -> Result<(), ErrorBody> {
        if self.queue.active() {
            return Err(busy(
                "The person is pasting a queue in ClipCraft right now, so the clipboard is not changed. Try again when it ends.",
            ));
        }
        Ok(())
    }

    fn ai_copy(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            return Err(practice_busy());
        }
        self.ai_queue_running()?;
        let plan = {
            let s = self.store.lock_or_recover();
            crate::ai_bridge::check_held(&s)?;
            let plan = clipboard_plan(&s, command)?;
            clipboard_limits(&s, &who.id, &plan, now_secs())?;
            plan
        };
        let ClipboardPlan::Copy { text, keep, item } = &plan else {
            return Err(ErrorBody::new(ErrorCode::Unsupported, "not a copy"));
        };
        let (keep, item) = (*keep, *item);
        // A temporary copy is marked private, so other clipboard managers leave it alone.
        let conceal = keep == clipcraft_bridge::clipboard::KeepCopy::Temporary;
        if !self.set_clipboard_text(text, conceal) {
            self.toasts.clipboard_error(ctx);
            return Err(ErrorBody::new(
                ErrorCode::Failed,
                "the clipboard did not take the text",
            ));
        }
        let saved = {
            let mut s = self.store.lock_or_recover();
            let saved = match item {
                Some(id) => {
                    s.mark_used(id);
                    true
                }
                None => {
                    s.tool_texts.note(text);
                    keep_text(&mut s, text, keep)
                }
            };
            clipboard_note(&mut s, &who.id, &plan, false, now_secs());
            saved
        };
        self.toasts.info(
            ctx,
            tf(
                "{} put text on your clipboard (nothing was pasted)",
                &[&who.name],
            ),
        );
        Ok(Reply::Copied {
            clipboard: true,
            saved,
        })
    }

    fn ai_queue(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            return Err(practice_busy());
        }
        self.ai_queue_running()?;
        let ids = {
            let mut s = self.store.lock_or_recover();
            crate::ai_bridge::check_held(&s)?;
            let plan = clipboard_plan(&s, command)?;
            let now = now_secs();
            clipboard_limits(&s, &who.id, &plan, now)?;
            let ids = match &plan {
                ClipboardPlan::Queue { ids } => ids.clone(),
                ClipboardPlan::QueueTexts { texts } => keep_all(&mut s, texts)?,
                _ => return Err(ErrorBody::new(ErrorCode::Unsupported, "not a queue")),
            };
            clipboard_note(&mut s, &who.id, &plan, false, now);
            ids
        };
        // The first item goes on the clipboard; the person pastes and moves on themselves.
        self.start_queue(ctx, &ids);
        let Some(items) = self.queue.queue.as_ref().map(|q| q.place().1) else {
            return Err(ErrorBody::new(
                ErrorCode::Failed,
                "ClipCraft could not load the paste queue",
            ));
        };
        self.toasts.info(
            ctx,
            tf(
                "{} loaded the paste queue (nothing was pasted)",
                &[&who.name],
            ),
        );
        Ok(Reply::Queued {
            items: items as u64,
        })
    }

    fn ai_pin(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            return Err(practice_busy());
        }
        let (id, pinned, changed) = {
            let mut s = self.store.lock_or_recover();
            crate::ai_bridge::check_held(&s)?;
            let plan = clipboard_plan(&s, command)?;
            let now = now_secs();
            clipboard_limits(&s, &who.id, &plan, now)?;
            let ClipboardPlan::Pin { id, pinned, title } = &plan else {
                return Err(ErrorBody::new(ErrorCode::Unsupported, "not a pin"));
            };
            let (id, pinned) = (*id, *pinned);
            let changed = pin_item(&mut s, id, pinned, title.as_deref());
            clipboard_note(&mut s, &who.id, &plan, changed, now);
            (id, pinned, changed)
        };
        if changed {
            let said = if pinned {
                "{} pinned an item"
            } else {
                "{} unpinned an item"
            };
            self.toasts.info(ctx, tf(said, &[&who.name]));
        }
        Ok(Reply::Pinned { id, pinned })
    }

    /// Show the Secrets screen with this secret selected. Its value stays masked: the person
    /// shows or copies it themselves, here.
    fn ai_open_secret(
        &mut self,
        ctx: &egui::Context,
        who: &Who,
        command: &Command,
    ) -> Result<Reply, ErrorBody> {
        if self.practising() {
            return Err(practice_busy());
        }
        if self
            .control
            .last_open
            .is_some_and(|at| at.elapsed() < OPEN_EVERY)
        {
            return Err(busy(
                "ClipCraft just opened a secret for the person. Wait a few seconds before asking again.",
            ));
        }
        let secret = {
            let s = self.store.lock_or_recover();
            crate::ai_bridge::check_held(&s)?;
            let ClipboardPlan::Open { secret } = clipboard_plan(&s, command)? else {
                return Err(ErrorBody::new(ErrorCode::Unsupported, "not a secret"));
            };
            secret
        };
        self.control.last_open = Some(Instant::now());
        self.tab = crate::app::Tab::Secrets;
        self.secrets.selected = Some(secret);
        self.secrets.search.clear();
        // Whatever was shown is masked again.
        self.secrets.revealed = None;
        self.show_full(ctx);
        self.toasts.info(
            ctx,
            tf("{} asks you to open a secret in ClipCraft", &[&who.name]),
        );
        Ok(Reply::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ClipData;
    use clipcraft_bridge::clipboard::{ClipboardCopy, HistoryPin, KeepCopy, QueueLoad, SecretOpen};

    fn who() -> Who {
        Who {
            id: "c1".into(),
            name: "Claude Desktop".into(),
            paired_at: 0,
        }
    }

    fn app() -> (ShelfApp, egui::Context) {
        let ctx = egui::Context::default();
        let app = crate::app::tests::test_app(&ctx);
        app.store.lock_or_recover().settings.hide_after_use = false;
        (app, ctx)
    }

    fn add(app: &ShelfApp, text: &str) -> u64 {
        let mut s = app.store.lock_or_recover();
        s.add_text(text.to_string());
        s.clips[0].id
    }

    fn copy(text: &str, keep: Option<KeepCopy>) -> Command {
        Command::ClipboardCopy(ClipboardCopy {
            text: Some(text.into()),
            clip_id: None,
            keep,
        })
    }

    fn queue(ids: &[u64]) -> Command {
        Command::QueueLoad(QueueLoad {
            ids: ids.to_vec(),
            items: vec![],
        })
    }

    #[test]
    fn a_copy_loads_the_clipboard_and_keeps_what_the_tool_asked() {
        let (mut app, ctx) = app();
        let r = app.run_ai_clipboard(&ctx, &who(), &copy("from a tool", None));
        assert_eq!(
            r,
            Ok(Reply::Copied {
                clipboard: true,
                saved: true
            })
        );
        assert_eq!(app.clipboard.last_text.as_deref(), Some("from a tool"));
        let kept = |app: &ShelfApp, t: &str| {
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .any(|c| matches!(&c.data, ClipData::Text(x) if x == t))
        };
        assert!(kept(&app, "from a tool"));
        // `none` leaves the history alone.
        let r = app.run_ai_clipboard(
            &ctx,
            &who(),
            &copy("only the clipboard", Some(KeepCopy::None)),
        );
        assert_eq!(
            r,
            Ok(Reply::Copied {
                clipboard: true,
                saved: false
            })
        );
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("only the clipboard")
        );
        assert!(!kept(&app, "only the clipboard"));
    }

    #[test]
    fn a_copy_by_id_puts_that_items_text_there_and_only_if_it_may_be_shared() {
        let (mut app, ctx) = app();
        let shown = add(&app, "a shareable line");
        let hidden = add(&app, "hidden one");
        app.store
            .lock_or_recover()
            .clips
            .iter_mut()
            .find(|c| c.id == hidden)
            .unwrap()
            .sensitive = Some(crate::store::Sensitive::Manual);
        let by_id = |id| {
            Command::ClipboardCopy(ClipboardCopy {
                text: None,
                clip_id: Some(id),
                keep: None,
            })
        };
        assert!(app.run_ai_clipboard(&ctx, &who(), &by_id(shown)).is_ok());
        assert_eq!(app.clipboard.last_text.as_deref(), Some("a shareable line"));
        let before = app.clipboard.writes;
        let e = app
            .run_ai_clipboard(&ctx, &who(), &by_id(hidden))
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        assert_eq!(
            app.clipboard.writes, before,
            "the clipboard was not touched"
        );
    }

    #[test]
    fn a_queue_loads_its_first_item_and_waits_for_the_person() {
        let (mut app, ctx) = app();
        let (a, b, c) = (
            add(&app, "queue item a"),
            add(&app, "queue item b"),
            add(&app, "queue item c"),
        );
        let r = app.run_ai_clipboard(&ctx, &who(), &queue(&[a, b, c]));
        assert_eq!(r, Ok(Reply::Queued { items: 3 }));
        assert!(app.queue.active());
        assert_eq!(
            app.queue
                .queue
                .as_ref()
                .map(crate::queue::PasteQueue::place),
            Some((1, 3))
        );
        assert_eq!(app.clipboard.last_text.as_deref(), Some("queue item a"));
        // Nothing moved on, and nothing was pasted: the person's shortcut does that.
        assert!(!app.clipboard.paste_blocked);
    }

    #[test]
    fn while_the_persons_queue_runs_a_tool_changes_neither_the_clipboard_nor_the_queue() {
        let (mut app, ctx) = app();
        let (a, b) = (add(&app, "mine one"), add(&app, "mine two"));
        app.start_queue(&ctx, &[a, b]);
        assert!(app.queue.active());
        let writes = app.clipboard.writes;
        for command in [copy("takeover", None), queue(&[a, b])] {
            let e = app.run_ai_clipboard(&ctx, &who(), &command).unwrap_err();
            assert_eq!(e.code, ErrorCode::Busy, "{}", command.method());
        }
        assert_eq!(app.clipboard.writes, writes);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("mine one"));
        // Pinning is not the clipboard's.
        let pin = Command::HistoryPin(HistoryPin {
            id: a,
            pinned: true,
            title: None,
        });
        assert!(app.run_ai_clipboard(&ctx, &who(), &pin).is_ok());
    }

    #[test]
    fn a_secret_is_shown_by_name_masked_and_not_again_at_once() {
        let (mut app, ctx) = app();
        let id = app
            .store
            .lock_or_recover()
            .add_secret("Mail login", "correct-horse-9911")
            .unwrap();
        app.tab = crate::app::Tab::History;
        app.secrets.revealed = Some((id, "was shown".into()));
        let open = |name: &str| Command::SecretOpen(SecretOpen { name: name.into() });
        let r = app.run_ai_clipboard(&ctx, &who(), &open("mail login"));
        assert_eq!(r, Ok(Reply::Done));
        assert_eq!(app.tab, crate::app::Tab::Secrets);
        assert_eq!(app.secrets.selected, Some(id));
        assert!(app.secrets.revealed.is_none(), "the value is masked");
        // The reply holds nothing but "done".
        assert!(!format!("{r:?}").contains("9911"));
        // Asking again at once is turned away; the clipboard was never touched.
        let writes = app.clipboard.writes;
        let again = app.run_ai_clipboard(&ctx, &who(), &open("mail login"));
        assert_eq!(again.unwrap_err().code, ErrorCode::Busy);
        assert_eq!(app.clipboard.writes, writes);
        assert_ne!(
            app.clipboard.last_text.as_deref(),
            Some("correct-horse-9911")
        );
    }

    #[test]
    fn nothing_waits_in_a_practice_tour() {
        let (mut app, ctx) = app();
        app.enter_practice(&ctx, None);
        for command in [
            copy("x", None),
            Command::SecretOpen(SecretOpen { name: "n".into() }),
        ] {
            let e = app.run_ai_clipboard(&ctx, &who(), &command).unwrap_err();
            assert_eq!(e.code, ErrorCode::Busy, "{}", command.method());
        }
    }

    /// The functions called in `body`: an identifier right before a `(`, with the module its
    /// path names (`platform::show(` is `show` in `platform.rs`; `None` when the call can be to
    /// any file). Left out, because they cannot be the window's way to a key press:
    /// * a call on a type (`ErrorBody::new(`, `Instant::now(`): a library's or a plain data
    ///   type's, and the same names (`new`, `now`) belong to hundreds of functions;
    /// * a method call on anything but the window itself (`self.f(` and `app.f(` are followed;
    ///   `self.toasts.info(` and `s.add_text(` are not): the key press is reached only through
    ///   the window's own methods (`after_use`, `queue_next`, which need `&mut ShelfApp`) or the
    ///   free function `monitor::paste_into_front_app`, which a path call names.
    fn calls(body: &str) -> Vec<(Option<String>, String)> {
        let b = body.as_bytes();
        let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
        let mut out = Vec::new();
        for i in 0..b.len() {
            if b[i] != b'(' {
                continue;
            }
            let mut start = i;
            while start > 0 && is_word(b[start - 1]) {
                start -= 1;
            }
            // Not a call: the function's own name in `fn name(`.
            if start == i || body[..start].trim_end().ends_with("fn") {
                continue;
            }
            let mut module = None;
            if start >= 1 && b[start - 1] == b'.' {
                let end = start - 1;
                let mut recv = end;
                while recv > 0 && is_word(b[recv - 1]) {
                    recv -= 1;
                }
                let on_window = matches!(&body[recv..end], "self" | "app")
                    && (recv == 0 || b[recv - 1] != b'.');
                if !on_window {
                    continue;
                }
            } else if start >= 2 && &b[start - 2..start] == b"::" {
                let mut seg = start - 2;
                while seg > 0 && is_word(b[seg - 1]) {
                    seg -= 1;
                }
                let segment = &body[seg..start - 2];
                if segment != "Self" && b.get(seg).is_some_and(u8::is_ascii_uppercase) {
                    continue;
                }
                if !matches!(segment, "Self" | "crate" | "super" | "self") {
                    module = Some(format!("{segment}.rs"));
                }
            }
            out.push((module, body[start..i].to_string()));
        }
        out
    }

    /// No tool presses the paste key, sends a key event or types into another program: from
    /// the window's entry point for these tools, follow every call through all of the app's own
    /// code (`src/`, module folders included; an over-estimate: a bare call or a method of the
    /// window follows every function of that name, in any file) and none of them reaches the
    /// functions that press a key or paste. `ai_bridge/clipboard.rs` is also pinned by its own
    /// source test.
    #[test]
    fn the_clipboard_tools_cannot_reach_a_key_press() {
        let fns = crate::practice::tests::functions();
        let key_presses = [
            "paste_into_front_app",
            "press_paste",
            "press_left",
            "after_use",
            "queue_next",
            "use_clip",
            "use_clip_as",
            "pick",
            "pick_as",
        ];
        // The key-press functions exist, so the search below is looking at the right code.
        for name in [
            "paste_into_front_app",
            "press_paste",
            "after_use",
            "queue_next",
        ] {
            assert!(
                fns.iter().any(|(_, n, _)| n == name),
                "{name} moved: update this test"
            );
        }
        type Node = (String, String);
        let start: Node = ("ai_clipboard.rs".into(), "run_ai_clipboard".into());
        let mut seen: std::collections::BTreeSet<Node> = [start.clone()].into();
        let mut via: std::collections::BTreeMap<Node, Node> = Default::default();
        let mut todo = vec![start];
        while let Some(node) = todo.pop() {
            for (file, n, body) in &fns {
                if (file, n) != (&node.0, &node.1) {
                    continue;
                }
                for (module, called) in calls(body) {
                    // A path through a module alias (`th::font_at(` for `theme`) names no
                    // file: then any file.
                    let module = module.filter(|m| fns.iter().any(|(f, _, _)| f == m));
                    for (f, name, _) in &fns {
                        if *name != called || module.as_ref().is_some_and(|m| m != f) {
                            continue;
                        }
                        let next = (f.clone(), name.clone());
                        if seen.insert(next.clone()) {
                            via.insert(next.clone(), node.clone());
                            todo.push(next);
                        }
                    }
                }
            }
        }
        for name in key_presses {
            let Some(hit) = seen.iter().find(|(_, n)| n == name) else {
                continue;
            };
            let mut path = vec![hit.clone()];
            while let Some(from) = path.last().and_then(|n| via.get(n)) {
                path.push(from.clone());
            }
            let path: Vec<String> = path.iter().map(|(f, n)| format!("{f}:{n}")).collect();
            panic!("a clipboard tool reaches {name}: {}", path.join(" <- "));
        }
        let seen: std::collections::BTreeSet<&str> = seen.iter().map(|(_, n)| n.as_str()).collect();
        // And the way in is what it should be: these functions are all that were followed from
        // the tools' own code, a short list the person can read.
        for expected in ["ai_copy", "ai_queue", "start_queue", "set_clipboard_text"] {
            assert!(
                seen.contains(expected),
                "{expected} was not followed: {seen:?}"
            );
        }
    }
}
