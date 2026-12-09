//! What an AI tool is not given of a text, in one place (#360, docs/specs/sensitive-text-rules.md
//! §8). [`Gate`] is built from the store once per call and asked about a history item's text
//! ([`Gate::history_blocked`]) and about a snippet ([`Gate::snippet`]).
//!
//! **The rule for a withheld value (decision D7, no oracle).** A tool may learn that a snippet
//! exists (its title, which the person wrote), but nothing about the withheld text: no reply,
//! count, error or skipped question may depend on it. So a withheld snippet's text is not
//! searched, not compared (an import's `already_there`, a duplicate group), and a change to it
//! always asks the person, even when nothing would change.
//!
//! * A **history item** is withheld whole when a "Don't save" rule (#367; the old "ignore text"
//!   patterns) or any other enabled rule matches it now (also when it was copied before the rule was on, D8), and is answered
//!   as if it did not exist.
//! * A **snippet** is [`Verdict::Withheld`] when its text matches an enabled rule or a built-in
//!   check (D6), a "Don't save" rule included unless it was made from the old list (`migrated`,
//!   which keeps doing only what that list did): it is listed by its title and folder, and its text is replaced by [`marker`].
//!   It is [`Verdict::Hidden`], as a history item is, when its *title or description* matches a
//!   rule: those are returned and searched, so the whole snippet is left out.
//! * Rules match anywhere in a text here (D2) and whatever their action is, and whether
//!   "Spot sensitive text automatically" is on or off.

use super::history::flagged;
use crate::rules::RuleSet;
use crate::store::Store;
use clipcraft_model::Snippet;

/// The name a built-in check gives a withheld snippet: its text looks like a password, a key
/// or a card number.
pub(crate) const BUILT_IN: &str = "sensitive text";

/// What a tool may see of one snippet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Open,
    /// The text is kept back; these rules (English names) are why. Never empty.
    Withheld(Vec<String>),
    /// The snippet does not exist for a tool: its title or description matches a rule.
    Hidden,
}

/// The rules and patterns an AI tool's read is held to, compiled for one call.
pub(crate) struct Gate {
    rules: RuleSet,
    /// The texts of the snippets in folders kept away from AI tools, as they are saved and as a
    /// paste leaves them (placeholders filled in with no answers): a clipboard or a history item
    /// that is one of them is the kept text itself, pasted by the person.
    kept: std::collections::HashSet<String>,
}

impl Gate {
    pub(crate) fn new(s: &Store) -> Self {
        let mut kept = std::collections::HashSet::new();
        let env = crate::placeholders::Env {
            clipboard: None,
            selection: None,
            now: crate::store::local_datetime(crate::store::now_secs()),
            answers: &[],
        };
        for f in s.folders.iter().filter(|f| !super::shared(s, f)) {
            for sn in &f.snippets {
                let saved = sn.content.trim();
                if saved.is_empty() {
                    continue;
                }
                kept.insert(saved.to_string());
                let pasted = crate::placeholders::expand_reporting(&sn.content, &env)
                    .expanded
                    .text;
                if !pasted.trim().is_empty() {
                    kept.insert(pasted.trim().to_string());
                }
            }
        }
        let mut gate = Self {
            rules: RuleSet::new(&s.settings),
            kept,
        };
        // A history item pasted from a snippet in such a folder (#373) is the kept text, whatever
        // the answers to its fields made of it, and also after the snippet is deleted. So is
        // one pasted from a snippet a rule keeps back (hidden by its title or description, or
        // its text withheld): the filled-in text need not match the rule itself, and a tool
        // must not read through the history what it is not given as a snippet.
        for c in &s.clips {
            if let Some(t) = c.text()
                && !t.trim().is_empty()
                && (s.link_kept_from_ai(c)
                    || s.linked_snippet(c)
                        .is_some_and(|sn| gate.snippet(sn) != Verdict::Open))
            {
                gate.kept.insert(t.trim().to_string());
            }
        }
        gate
    }

    /// Is `text` kept from a tool by a "Don't save" rule or any other rule?
    pub(crate) fn rule_blocked(&self, text: &str) -> bool {
        self.rules.dont_save(text) || self.rules.matches(text)
    }

    /// Is `text` the text of a snippet in a folder kept away from AI tools?
    pub(crate) fn is_kept(&self, text: &str) -> bool {
        self.kept.contains(text.trim())
    }

    /// Is a history item's text kept from a tool by a "Don't save" rule, any other rule, or
    /// because it is the text of a snippet in a folder kept away from AI tools? The person's
    /// item: see [`Gate::item_blocked`] for one a tool put there.
    #[cfg(test)]
    pub(crate) fn history_blocked(&self, text: &str) -> bool {
        self.item_blocked(text, false)
    }

    /// [`Gate::history_blocked`] for one text of a history item. `tools`: the tool put this text
    /// there itself (the item is one a tool's copy made, or the title is one a tool chose), so
    /// it is not withheld for being a kept snippet's text (it is the tool's own guess; in a world
    /// with no kept folder it would be there just the same). Provenance decides, never the text:
    /// the person's own item with that text stays withheld whatever a tool copies (D7).
    pub(crate) fn item_blocked(&self, text: &str, tools: bool) -> bool {
        self.rule_blocked(text) || (!tools && self.is_kept(text))
    }

    /// The names of the rules that match `text`, in English.
    pub(crate) fn rule_names(&self, text: &str) -> Vec<String> {
        self.rules
            .names(text)
            .into_iter()
            .map(String::from)
            .collect()
    }

    /// What a tool may see of `sn`.
    pub(crate) fn snippet(&self, sn: &Snippet) -> Verdict {
        // A title or description is shown and searched, so a rule that matches one hides the
        // snippet; a "Don't save" rule the person set counts as the others do (it never shares
        // more than "AI only", in any field).
        let hides = |t: &str| self.rules.matches(t) || self.rules.dont_save_snippet_matches(t);
        if hides(&sn.title) || hides(&sn.description) {
            return Verdict::Hidden;
        }
        let mut names = self.rule_names(&sn.content);
        // A "Don't save" rule the person set never shares more than "AI only" does.
        for n in self.rules.dont_save_snippet_names(&sn.content) {
            if !names.iter().any(|m| m == n) {
                names.push(n.to_string());
            }
        }
        if names.is_empty() && flagged(&sn.content) {
            names.push(BUILT_IN.to_string());
        }
        if names.is_empty() {
            Verdict::Open
        } else {
            Verdict::Withheld(names)
        }
    }
}

/// Is `sn` kept back from AI tools by a rule now (hidden by its title or description, or its
/// text withheld)? For the store, which marks the snippet's history items as kept when the
/// snippet is deleted (#373): the items are plain text afterwards and must stay out of a tool's
/// view as they were while the snippet existed.
pub(crate) fn kept_back_by_a_rule(settings: &clipcraft_model::Settings, sn: &Snippet) -> bool {
    let gate = Gate {
        rules: RuleSet::new(settings),
        kept: std::collections::HashSet::new(),
    };
    gate.snippet(sn) != Verdict::Open
}

/// The texts AI tools gave ClipCraft themselves in this run (`clipboard_copy` with a text,
/// `queue_load` with texts, a `history_pin` title), by hash. The oldest go once there are [`ToolTexts::MAX`].
/// With them, the history items a tool's copy made and the pin titles a tool chose (by item and
/// the title's hash), so that what a tool is told about those is judged by where they came from.
#[derive(Debug, Default)]
pub(crate) struct ToolTexts {
    order: std::collections::VecDeque<u64>,
    set: std::collections::HashSet<u64>,
    clips: std::collections::HashSet<u64>,
    titles: std::collections::HashSet<(u64, u64)>,
}

impl ToolTexts {
    const MAX: usize = 1 << 16;

    fn key(text: &str) -> u64 {
        crate::store::hash_text(text.trim())
    }

    /// A tool gave `text` itself.
    pub(crate) fn note(&mut self, text: &str) {
        let k = Self::key(text);
        if !self.set.insert(k) {
            return;
        }
        self.order.push_back(k);
        if self.order.len() > Self::MAX
            && let Some(old) = self.order.pop_front()
        {
            self.set.remove(&old);
        }
    }

    pub(crate) fn contains(&self, text: &str) -> bool {
        self.set.contains(&Self::key(text))
    }

    /// History item `id` was made by a tool's copy (not one the person had).
    pub(crate) fn note_item(&mut self, id: u64) {
        self.clips.insert(id);
    }

    /// Did a tool's copy make history item `id`?
    pub(crate) fn made_item(&self, id: u64) -> bool {
        self.clips.contains(&id)
    }

    /// A tool gave history item `id` the pin title `title`.
    pub(crate) fn note_title(&mut self, id: u64, title: &str) {
        self.titles.insert((id, Self::key(title)));
    }

    /// Is `title` the pin title a tool gave item `id` (and not one the person typed since)?
    pub(crate) fn chose_title(&self, id: u64, title: &str) -> bool {
        self.titles.contains(&(id, Self::key(title)))
    }

    /// Forget the items that are no longer in the history (`live` says which are), once the
    /// lists grow past [`ToolTexts::MAX`].
    pub(crate) fn forget_gone(&mut self, live: impl Fn(u64) -> bool) {
        if self.clips.len() + self.titles.len() > Self::MAX {
            self.clips.retain(|id| live(*id));
            self.titles.retain(|(id, _)| live(*id));
        }
    }
}

/// What stands in for a withheld snippet's text.
pub(crate) fn marker(names: &[String]) -> String {
    format!("[not shared: {}]", names.join(", "))
}

#[cfg(test)]
mod tests;
