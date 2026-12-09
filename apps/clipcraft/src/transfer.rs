//! Bringing a file's contents into the store, and saying beforehand what that will do (#217).
//!
//! Restoring a backup and importing from another tool end in the same two steps: snippets go
//! through `importer::merge_folders`, history texts through `Store::import_text`. Both only ever
//! add: what is already in ClipCraft is never replaced, moved or deleted. [`preview`] runs the
//! same rules without changing anything, so what the dialog promises is what happens.

use crate::importer::{self, Imported, SnippetsFile};
use crate::sources::Parsed;
use crate::store::{ImportText, ImportVerdict, Store};

/// What an import does with a list of history texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryPlan {
    /// Texts in the file.
    pub total: usize,
    /// Added (`hidden` of them temporary and hidden, because they look like a password or key).
    pub add: usize,
    pub hidden: usize,
    /// Added pinned.
    pub pinned: usize,
    /// Already in the history, or twice in the file.
    pub already: usize,
    /// Left out: look like a password or key, and Settings says never to keep those.
    pub looks_secret: usize,
    /// Left out: "Don't save text like this", a saved secret's value, saving text is off, blank,
    /// older than "Keep for N days".
    pub ignored: usize,
    /// Left out: the history is full (nothing is removed to make room).
    pub full: usize,
}

impl HistoryPlan {
    fn count(&mut self, item: &ImportText, v: ImportVerdict, sensitive_pin: bool) {
        self.total += 1;
        match v {
            ImportVerdict::Add { hidden } => {
                self.add += 1;
                if hidden {
                    self.hidden += 1;
                }
                if item.pinned && !sensitive_pin {
                    self.pinned += 1;
                }
            }
            ImportVerdict::Already => self.already += 1,
            ImportVerdict::LooksSecret => self.looks_secret += 1,
            ImportVerdict::Full => self.full += 1,
            ImportVerdict::Ignored
            | ImportVerdict::SavedSecret
            | ImportVerdict::SavingOff
            | ImportVerdict::TooOld
            | ImportVerdict::Empty => self.ignored += 1,
        }
    }
}

/// Judge every text (and add the ones that pass when `add`).
fn history(store: &mut Store, items: &[ImportText], add: bool) -> HistoryPlan {
    let mut plan = HistoryPlan::default();
    if add && items.iter().any(|i| i.pinned && i.pin_order > 0) {
        store.place_pins();
    }
    let mut room = store.import_room();
    // Texts without a date are put at the top in the order of the file: the first line is the
    // newest by one second each.
    let now = crate::store::now_secs();
    let mut undated = 0u64;
    for item in items {
        let mut item = item.clone();
        if item.copied.is_none() {
            item.copied = Some(now.saturating_sub(undated));
            undated += 1;
        }
        let v = store.import_text(&item, &mut room, add);
        let hidden = matches!(v, ImportVerdict::Add { hidden: true });
        plan.count(&item, v, hidden);
    }
    plan
}

/// What an import would do, without doing it.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub snippets_in_file: usize,
    /// What `merge_folders` would do.
    pub snippets: Imported,
    pub history: HistoryPlan,
    /// Snippets that look like a password or key. They are added (snippets are things you chose
    /// to keep), but the dialog says so.
    pub snippets_look_secret: usize,
    /// Rows the file had that couldn't be used.
    pub unusable: usize,
}

impl Plan {
    /// Does it add anything at all?
    pub fn adds_anything(&self) -> bool {
        self.snippets.snippets > 0 || self.snippets.new_folders > 0 || self.history.add > 0
    }
}

/// The snippets of `file` that would be added to `store`, found by merging a copy of its folders.
fn preview_snippets(
    store: &Store,
    file: &SnippetsFile,
    for_ai: Option<&dyn Fn(&clipcraft_model::Snippet) -> bool>,
) -> Imported {
    let mut scratch = Store::empty(None);
    scratch.settings = store.settings.clone();
    scratch.folders = store.folders.clone();
    scratch.next_id = store.next_id;
    let copy = SnippetsFile {
        folders: file.folders.clone(),
        pictures: Default::default(),
    };
    match for_ai {
        Some(hidden) => importer::merge_folders_for_ai(&mut scratch, copy, hidden),
        None => importer::merge_folders(&mut scratch, copy, None),
    }
}

/// How many snippets of the file look like a password or key (by the sensitive-text rules).
fn looks_secret(file: &SnippetsFile) -> usize {
    file.folders
        .iter()
        .flat_map(|f| &f.snippets)
        .filter(|s| crate::store::detect_sensitive(&s.content).is_some())
        .count()
}

/// What adding `parsed` to `store` would do. Changes nothing.
pub fn preview(store: &mut Store, parsed: &Parsed) -> Plan {
    preview_as(store, parsed, None)
}

/// [`preview`] for an AI tool (#360): the folders kept away from AI tools are not there, and a
/// snippet `hidden` says so of is not compared with.
pub fn preview_for_ai(
    store: &mut Store,
    parsed: &Parsed,
    hidden: &dyn Fn(&clipcraft_model::Snippet) -> bool,
) -> Plan {
    preview_as(store, parsed, Some(hidden))
}

fn preview_as(
    store: &mut Store,
    parsed: &Parsed,
    for_ai: Option<&dyn Fn(&clipcraft_model::Snippet) -> bool>,
) -> Plan {
    Plan {
        snippets_in_file: parsed.snippet_count(),
        snippets: preview_snippets(store, &parsed.folders, for_ai),
        history: history(store, &parsed.history, false),
        snippets_look_secret: looks_secret(&parsed.folders),
        unusable: parsed.unusable,
    }
}

/// What was done by [`apply`].
#[derive(Debug, Default)]
pub struct Done {
    pub snippets: Imported,
    pub history: HistoryPlan,
}

/// Add `parsed` to `store`. Nothing in it is replaced or removed. The shortcuts that came with
/// snippets are left off (`Done::snippets.offered`: the caller asks).
pub fn apply(store: &mut Store, parsed: Parsed) -> Done {
    apply_as(store, parsed, None)
}

/// [`apply`] for an AI tool (#360): as [`preview_for_ai`] counts it.
pub fn apply_for_ai(
    store: &mut Store,
    parsed: Parsed,
    hidden: &dyn Fn(&clipcraft_model::Snippet) -> bool,
) -> Done {
    apply_as(store, parsed, Some(hidden))
}

fn apply_as(
    store: &mut Store,
    parsed: Parsed,
    for_ai: Option<&dyn Fn(&clipcraft_model::Snippet) -> bool>,
) -> Done {
    let snippets = match for_ai {
        Some(hidden) => importer::merge_folders_for_ai(store, parsed.folders, hidden),
        None => importer::merge_folders(store, parsed.folders, None),
    };
    let history = history(store, &parsed.history, true);
    store.touch();
    Done { snippets, history }
}

/// The sentence about the history part: "Added 12 items to the history, 3 pinned. 2 were already
/// there."
pub fn history_message(h: &HistoryPlan) -> String {
    use crate::i18n::{tf, tn};
    let mut parts = Vec::new();
    if h.total == 0 {
        return String::new();
    }
    parts.push(if h.add == 0 {
        crate::i18n::t("No history items were added.").to_string()
    } else {
        tf(
            "Added {} to the history.",
            &[&tn(h.add, "{} item", "{} items")],
        )
    });
    if h.pinned > 0 {
        parts.push(tf("{} pinned.", &[&h.pinned]));
    }
    if h.hidden > 0 {
        parts.push(tn(
            h.hidden,
            "{} looks like a password or key and is kept hidden and temporary.",
            "{} look like passwords or keys and are kept hidden and temporary.",
        ));
    }
    if h.already > 0 {
        parts.push(tf("{} already there.", &[&h.already]));
    }
    if h.looks_secret > 0 {
        parts.push(tn(
            h.looks_secret,
            "{} left out: it looks like a password or key.",
            "{} left out: they look like passwords or keys.",
        ));
    }
    if h.ignored > 0 {
        parts.push(tf(
            "{} left out by your “Don't save” rules, saved secrets or blanks.",
            &[&h.ignored],
        ));
    }
    if h.full > 0 {
        parts.push(tf(
            "{} left out: the history is full (nothing was removed to make room).",
            &[&h.full],
        ));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::ImportSource;

    fn item(text: &str, copied: Option<u64>, pinned: bool) -> ImportText {
        ImportText {
            text: text.into(),
            copied,
            copies: 1,
            pinned,
            ..Default::default()
        }
    }

    fn texts(s: &Store) -> Vec<String> {
        s.clips
            .iter()
            .filter_map(|c| c.text().map(str::to_string))
            .collect()
    }

    #[test]
    fn the_history_goes_in_by_date_and_keeps_what_is_there() {
        let mut s = Store::empty(None);
        s.add_text("mine".into());
        let mine = s.clips[0].clone();
        let now = crate::store::now_secs();
        let parsed = Parsed {
            history: vec![
                item("old", Some(now - 5000), false),
                item("newer", Some(now - 100), false),
                item("pin", Some(now - 9000), true),
                item("mine", Some(now - 7), false),
                item("newer", Some(now - 8), false),
                item("  ", None, false),
            ],
            ..Default::default()
        };
        let plan = preview(&mut s, &parsed);
        assert_eq!(texts(&s), ["mine"], "a preview changes nothing");
        assert_eq!(plan.history.add, 3);
        assert_eq!(plan.history.already, 2, "mine, and newer twice in the file");
        assert_eq!(plan.history.pinned, 1);
        let done = apply(&mut s, parsed);
        assert_eq!(done.history, plan.history, "what was said is what is done");
        // "mine" is the newest (just copied), then "newer", "old", "pin" by date.
        assert_eq!(texts(&s), ["mine", "newer", "old", "pin"]);
        assert_eq!(s.clips[0].id, mine.id);
        assert_eq!(
            s.clips[0].created, mine.created,
            "the existing one is not moved"
        );
        assert!(s.clips[3].pinned);
        assert_eq!(s.clips[1].created, now - 100);
        // The same file again adds nothing.
        let again = Parsed {
            history: vec![
                item("old", Some(now - 5000), false),
                item("pin", None, true),
            ],
            ..Default::default()
        };
        assert_eq!(apply(&mut s, again).history.add, 0);
        assert_eq!(s.clips.len(), 4);
    }

    #[test]
    fn undated_texts_keep_the_order_of_the_file() {
        let mut s = Store::empty(None);
        let parsed = Parsed {
            history: vec![
                item("a", None, false),
                item("b", None, false),
                item("c", None, false),
            ],
            ..Default::default()
        };
        apply(&mut s, parsed);
        assert_eq!(texts(&s), ["a", "b", "c"]);
    }

    /// The history limit: nothing existing is removed to make room, pins don't count.
    #[test]
    fn a_full_history_loses_nothing() {
        let mut s = Store::empty(None);
        s.settings.max_history = 3;
        s.add_text("one".into());
        s.add_text("two".into());
        let parsed = Parsed {
            history: vec![
                item("x", Some(10), false),
                item("y", Some(11), false),
                item("p", Some(12), true),
            ],
            ..Default::default()
        };
        let plan = preview(&mut s, &parsed);
        assert_eq!(
            (plan.history.add, plan.history.full, plan.history.pinned),
            (2, 1, 1)
        );
        let done = apply(&mut s, parsed);
        assert_eq!(done.history, plan.history);
        let all = texts(&s);
        assert!(all.contains(&"one".to_string()) && all.contains(&"two".to_string()));
        assert_eq!(s.clips.iter().filter(|c| !c.pinned).count(), 3);
        assert!(s.clips.iter().any(|c| c.pinned && c.text() == Some("p")));
    }

    /// Imported text that looks like a secret follows the sensitive-text rules.
    #[test]
    fn secret_looking_text_follows_the_sensitive_rules() {
        let key = "sk-live-4eC39HqLyjWDarjtT1zdp7dc";
        let card = "4111 1111 1111 1111";
        let parsed = || Parsed {
            history: vec![
                item(key, Some(10), true),
                item(card, Some(11), false),
                item("fine", Some(12), false),
            ],
            ..Default::default()
        };
        // Default: kept hidden and temporary, never pinned.
        let mut s = Store::empty(None);
        assert!(s.settings.detect_sensitive);
        let plan = preview(&mut s, &parsed());
        let hidden = plan.history.hidden;
        assert!(hidden >= 1, "at least the card number: {plan:?}");
        apply(&mut s, parsed());
        for c in &s.clips {
            if c.sensitive.is_some() {
                assert!(
                    c.expires_at.is_some() && !c.pinned,
                    "temporary and unpinned"
                );
            }
        }
        assert_eq!(
            s.clips.iter().filter(|c| c.sensitive.is_some()).count(),
            hidden
        );
        // "Never keep them": left out.
        let mut s = Store::empty(None);
        s.settings.sensitive_action = crate::store::SensitiveAction::Ignore;
        let plan = preview(&mut s, &parsed());
        assert_eq!(plan.history.looks_secret, hidden);
        apply(&mut s, parsed());
        assert!(s.clips.iter().all(|c| c.sensitive.is_none()));
        assert!(texts(&s).contains(&"fine".to_string()));
        // "Don't save text like this" applies too.
        let mut s = Store::empty(None);
        s.settings.ignore_patterns = vec!["^fine$".into()];
        assert_eq!(preview(&mut s, &parsed()).history.ignored, 1);
        // Saving text off: nothing.
        let mut s = Store::empty(None);
        s.settings.save_text = false;
        assert_eq!(apply(&mut s, parsed()).history.add, 0);
        assert!(s.clips.is_empty());
    }

    #[test]
    fn snippets_are_added_to_folders_without_copies() {
        let mut s = Store::empty(None);
        let mut sources_file = crate::sources::Csv
            .parse_text("Folder,Title,Content\nWork,Hi,Hello\nWork,Bye,See you\n")
            .unwrap();
        let plan = preview(&mut s, &sources_file);
        assert_eq!((plan.snippets.new_folders, plan.snippets.snippets), (1, 2));
        assert!(s.folders.is_empty(), "a preview changes nothing");
        apply(&mut s, std::mem::take(&mut sources_file));
        assert_eq!(s.folders.len(), 1);
        let again = crate::sources::Csv
            .parse_text("Folder,Title,Content\nwork,Hi,Hello\nWork,New,One\n")
            .unwrap();
        let plan = preview(&mut s, &again);
        assert_eq!(
            (
                plan.snippets.new_folders,
                plan.snippets.snippets,
                plan.snippets.skipped
            ),
            (0, 1, 1)
        );
        apply(&mut s, again);
        assert_eq!(s.folders.len(), 1, "merged by name");
        assert_eq!(s.folders[0].snippets.len(), 3);
    }

    /// An item older than "Keep for N days" would be removed again at once: it is left out, and
    /// the preview says so. Pins are never aged out.
    #[test]
    fn items_older_than_the_age_limit_are_left_out() {
        let now = crate::store::now_secs();
        let mut s = Store::empty(None);
        s.settings.max_age_days = 30;
        let parsed = || Parsed {
            history: vec![
                item("ancient", Some(now - 90 * 86_400), false),
                item("old pin", Some(now - 90 * 86_400), true),
                item("recent", Some(now - 86_400), false),
            ],
            ..Default::default()
        };
        let plan = preview(&mut s, &parsed());
        assert_eq!((plan.history.add, plan.history.ignored), (2, 1));
        let done = apply(&mut s, parsed());
        assert_eq!(done.history, plan.history);
        s.expire(now);
        assert_eq!(s.clips.len(), 2, "what was promised is what stays");
    }

    #[test]
    fn the_message_says_what_happened() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let h = HistoryPlan {
            total: 9,
            add: 4,
            hidden: 1,
            pinned: 2,
            already: 2,
            looks_secret: 1,
            ignored: 1,
            full: 1,
        };
        assert_eq!(
            history_message(&h),
            "Added 4 items to the history. 2 pinned. 1 looks like a password or key and is kept hidden and temporary. 2 already there. 1 left out: it looks like a password or key. 1 left out by your “Don't save” rules, saved secrets or blanks. 1 left out: the history is full (nothing was removed to make room)."
        );
        assert_eq!(history_message(&HistoryPlan::default()), "");
    }
}
