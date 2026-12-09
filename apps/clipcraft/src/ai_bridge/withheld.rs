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
//! * A **history item** is withheld whole when an "ignore text matching" pattern or any enabled
//!   rule matches it now (also when it was copied before the rule was on, D8), and is answered
//!   as if it did not exist.
//! * A **snippet** is [`Verdict::Withheld`] when its text matches an enabled rule or a built-in
//!   check (D6): it is listed by its title and folder, and its text is replaced by [`marker`].
//!   It is [`Verdict::Hidden`], as a history item is, when its *title or description* matches a
//!   rule: those are returned and searched, so the whole snippet is left out.
//! * Rules match anywhere in a text here (D2) and whatever their action is, and whether
//!   "Spot sensitive text automatically" is on or off.

use super::history::flagged;
use crate::rules::RuleSet;
use crate::store::Store;
use clipcraft_model::Snippet;
use clipcraft_text::rules::{Matcher, Scope, Source};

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
    ignore: Matcher,
    /// The texts of the snippets in folders kept away from AI tools, as they are saved and as a
    /// paste leaves them (placeholders filled in with no answers): a clipboard or a history item
    /// that is one of them is the kept text itself, pasted by the person.
    kept: std::collections::HashSet<String>,
}

impl Gate {
    pub(crate) fn new(s: &Store) -> Self {
        let sources: Vec<Source> = s.settings.ignore_patterns.iter().map(Source::new).collect();
        let mut kept = std::collections::HashSet::new();
        let env = crate::placeholders::Env {
            clipboard: None,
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
        // A text a tool gave itself (on the clipboard, in a queue) is the tool's own: it is never
        // withheld for being a kept snippet's text, or the answer would tell the tool that a kept
        // snippet holds its guess (no oracle, D7).
        kept.retain(|t| !s.tool_texts.contains(t));
        Self {
            rules: RuleSet::new(&s.settings),
            ignore: Matcher::new(&sources),
            kept,
        }
    }

    /// Is a history item's text (or the clipboard's) kept from a tool by the patterns of
    /// Exclusions, a rule, or because it is the text of a snippet in a folder kept away from AI
    /// tools?
    pub(crate) fn history_blocked(&self, text: &str) -> bool {
        self.ignore.is_match(text.trim(), Scope::Anywhere)
            || self.rules.matches(text)
            || self.kept.contains(text.trim())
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
        if self.rules.matches(&sn.title) || self.rules.matches(&sn.description) {
            return Verdict::Hidden;
        }
        let mut names = self.rule_names(&sn.content);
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

/// The texts AI tools gave ClipCraft themselves in this run (`clipboard_copy` with a text,
/// `queue_load` with texts, a `history_pin` title), by hash. The oldest go once there are [`ToolTexts::MAX`].
#[derive(Debug, Default)]
pub(crate) struct ToolTexts {
    order: std::collections::VecDeque<u64>,
    set: std::collections::HashSet<u64>,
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
}

/// What stands in for a withheld snippet's text.
pub(crate) fn marker(names: &[String]) -> String {
    format!("[not shared: {}]", names.join(", "))
}

#[cfg(test)]
mod tests;
