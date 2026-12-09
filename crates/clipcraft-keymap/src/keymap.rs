//! The live keymap: the registry's defaults for one system, the person's changes laid over
//! them, and everything asked of it: which chord does what, whether a new chord is free, the
//! changes (with their undo), and what to write back to `settings.json`.

use crate::chord::{Chord, Os};
use crate::registry::{self, ACTIONS, Action, Def, Flag, Remap, When};
use crate::rules::{self, Desktop, Note, Why};
use crate::scope::{Scope, sets_overlap};
use clipcraft_model::keymap_file::KeymapFile;
use serde_json::Value;
use std::collections::HashMap;

/// The most keys one action can have (Q6): today's second keys (`Ctrl+Tab`, `Delete`, `⌥P`,
/// `⌃N`) need two, and one more leaves room for a personal one.
pub const MAX_CHORDS: usize = 3;

/// One chord of an action, with where and when it works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bound {
    pub chord: Chord,
    pub when: When,
    /// Works only in this one of the action's scopes.
    pub only_in: Option<Scope>,
}

/// What the app tells the keymap about the moment a key is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// A text field is being edited.
    pub typing: bool,
    pub vim_keys: bool,
    pub alt_deletes: bool,
    pub shift_paste_deletes: bool,
}

impl When {
    /// Is the binding live in `state`?
    pub fn holds(self, state: &State) -> bool {
        let flag = |f: Flag| match f {
            Flag::VimKeys => state.vim_keys,
            Flag::AltDeletes => state.alt_deletes,
            Flag::ShiftPasteDeletes => state.shift_paste_deletes,
        };
        match self {
            When::Always => true,
            When::Typing => state.typing,
            When::NotTyping => !state.typing,
            When::Setting(f) => flag(f),
            When::NotSetting(f) => !flag(f),
        }
    }
}

/// A shortcut that is not an action of the registry: a snippet folder's or a snippet's own
/// global shortcut. They stay stored where they are; the keymap only needs to name them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dynamic {
    pub kind: OtherKind,
    pub name: String,
    pub chord: Chord,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherKind {
    Action,
    Folder(u64),
    Snippet(u64),
}

/// Something that already has the chord that was asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Other {
    /// The action's id, or `folder:3` / `snippet:7`.
    pub id: String,
    /// The English name of the action (the translation key), or the snippet's own title.
    pub name: String,
    pub kind: OtherKind,
    pub scopes: Vec<Scope>,
    /// May the person take the keys from it? Not from an action that cannot be changed.
    pub takeable: bool,
}

/// What `Keymap::check` answers about a chord for an action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The chord cannot be used, and why.
    pub blocked: Option<Why>,
    /// The action has this chord already.
    pub already: bool,
    /// Used where both work at once: one of them has to give way.
    pub clashes: Vec<Other>,
    /// Used where the two never meet (both keep working).
    pub shared: Vec<Other>,
    /// Allowed, with something to know.
    pub advice: Vec<Note>,
}

impl Report {
    /// Free of every clash and refusal (there may still be advice).
    pub fn is_free(&self) -> bool {
        self.blocked.is_none() && !self.already && self.clashes.is_empty()
    }
}

/// What reading `settings.json` could not use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The saved value for this action is not a list of chords this build can read.
    Unreadable { id: String },
    /// The saved chord is one that is refused, or another action keeps it.
    Refused { id: String, chord: Chord },
}

/// One action's keys before and after a change (`None`: the defaults).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: &'static str,
    pub before: Option<Vec<Chord>>,
    pub after: Option<Vec<Chord>>,
}

/// A change to the keymap, kept so it can be undone as one step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub steps: Vec<Step>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// What to restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    One(&'static str),
    /// Every action whose first scope is this one.
    Group(Scope),
    All,
}

#[derive(Clone)]
struct Slot {
    action: &'static Action,
    /// The chords in force.
    bound: Vec<Bound>,
    /// The person's list, when it differs from the defaults.
    custom: Option<Vec<Chord>>,
}

/// The keymap of one system.
#[derive(Clone)]
pub struct Keymap {
    os: Os,
    desktop: Desktop,
    slots: Vec<Slot>,
    dynamic: Vec<Dynamic>,
    problems: Vec<Problem>,
    /// Saved values this build could not read, kept as read so they are written back.
    raw_kept: HashMap<String, Value>,
}

fn default_bound(action: &Action, os: Os) -> Vec<Bound> {
    action
        .defaults
        .iter()
        .filter(|d: &&Def| d.os.has(os))
        .filter_map(|d| {
            Some(Bound {
                chord: Chord::parse(d.chord, os)?,
                when: d.when,
                only_in: d.only_in,
            })
        })
        .collect()
}

fn same_chords(a: &[Bound], b: &[Chord]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.chord == *y)
}

impl Keymap {
    /// The keymap of `os`: the defaults, `file`'s saved changes for this system, and the six
    /// global shortcuts as `(id, text)` read from their old fields (`hotkey_history`…).
    pub fn new(os: Os, desktop: Desktop, file: &KeymapFile, globals: &[(&str, &str)]) -> Keymap {
        let mut km = Keymap {
            os,
            desktop,
            slots: ACTIONS
                .iter()
                .map(|action| Slot {
                    action,
                    bound: default_bound(action, os),
                    custom: None,
                })
                .collect(),
            dynamic: Vec::new(),
            problems: Vec::new(),
            raw_kept: HashMap::new(),
        };
        for (id, text) in globals {
            if let Some(slot) = km.slots.iter_mut().find(|s| s.action.id == *id) {
                let chords: Vec<Chord> = Chord::parse(text, os).into_iter().collect();
                if !same_chords(&slot.bound, &chords) {
                    slot.bound = chords
                        .iter()
                        .map(|c| Bound {
                            chord: *c,
                            when: When::Always,
                            only_in: None,
                        })
                        .collect();
                    slot.custom = Some(chords);
                }
            }
        }
        km.read_file(file);
        km
    }

    fn read_file(&mut self, file: &KeymapFile) {
        let os = self.os;
        let saved: Vec<(&str, &Value)> = file.system(os.storage_name());
        // First the saved lists as they read; then, in registry order, each one is checked
        // against the actions before it.
        let mut wanted: HashMap<&'static str, Vec<Chord>> = HashMap::new();
        for (id, value) in saved {
            let Some(action) = registry::find(id) else {
                // A later version's action: kept as read, written back.
                self.raw_kept.insert(id.to_string(), value.clone());
                continue;
            };
            if registry::is_global(id) {
                // Stored in the old fields, never here.
                self.raw_kept.insert(id.to_string(), value.clone());
                continue;
            }
            let Some(list) = value.as_array() else {
                self.problems
                    .push(Problem::Unreadable { id: id.to_string() });
                self.raw_kept.insert(id.to_string(), value.clone());
                continue;
            };
            let mut chords = Vec::new();
            let mut readable = true;
            for item in list {
                match item.as_str().and_then(|t| Chord::parse(t, os)) {
                    Some(c) => {
                        if !chords.contains(&c) {
                            chords.push(c);
                        }
                    }
                    None => readable = false,
                }
            }
            if !readable {
                self.problems
                    .push(Problem::Unreadable { id: id.to_string() });
                self.raw_kept.insert(id.to_string(), value.clone());
                continue;
            }
            chords.truncate(MAX_CHORDS);
            wanted.insert(action.id, chords);
        }
        // Every readable saved list is laid over the defaults first; then, in registry order,
        // each is checked: a key that is refused, or that an earlier action or one the person
        // did not change already has, does not work (the earlier action keeps it). A later
        // action the person did change gave the key up in the same file (a swap, a "take it"):
        // it does not count against this one.
        let order: Vec<&'static str> = ACTIONS.iter().map(|a| a.id).collect();
        let mut checking: Vec<(&'static str, Vec<Chord>)> = Vec::new();
        for id in &order {
            let Some(chords) = wanted.remove(id) else {
                continue;
            };
            let Some(action) = registry::find(id) else {
                continue;
            };
            if action.remap_on(os) != Remap::Free {
                // Cannot be changed in this build (a later one may have made it changeable):
                // the saved value is ignored, and kept as read so a save writes it back.
                if let Some(value) = file
                    .system(os.storage_name())
                    .into_iter()
                    .find_map(|(k, v)| (k == *id).then_some(v))
                {
                    self.raw_kept.insert((*id).to_string(), value.clone());
                }
                continue;
            }
            self.set_custom(id, Some(chords.clone()));
            // `set_custom` forgets the raw value; a chord that fails below puts it back as a
            // problem, and the defaults come back.
            checking.push((id, chords));
        }
        let position = |id: &str| order.iter().position(|x| *x == id).unwrap_or(usize::MAX);
        for (id, chords) in checking {
            let mut kept = Vec::new();
            let mut trouble = false;
            let defaults = self.default_chords(id);
            for c in chords {
                // An action's own default is never refused for it (the pop-up's Tab), so a list
                // that keeps it next to a new key reads back whole.
                let refused = !defaults.contains(&c) && rules::in_app_refusal(os, &c).is_some();
                let taken = self
                    .report_for(id, &c)
                    .clashes
                    .iter()
                    .any(|o| position(&o.id) < position(id) || !self.is_changed(&o.id));
                if refused || taken {
                    trouble = true;
                    self.problems.push(Problem::Refused {
                        id: id.to_string(),
                        chord: c,
                    });
                } else {
                    kept.push(c);
                }
            }
            if !trouble {
                continue;
            }
            if kept.is_empty() {
                // Nothing usable: the defaults, if they are free, else no key.
                self.set_custom(id, None);
                let free = self.slot(id).is_some_and(|s| {
                    s.bound.iter().all(|b| {
                        self.report_for(id, &b.chord)
                            .clashes
                            .iter()
                            .all(|o| position(&o.id) > position(id) && self.is_changed(&o.id))
                    })
                });
                if !free {
                    self.set_custom(id, Some(Vec::new()));
                }
            } else {
                self.set_custom(id, Some(kept));
            }
        }
    }

    fn slot(&self, id: &str) -> Option<&Slot> {
        self.slots.iter().find(|s| s.action.id == id)
    }

    fn set_custom(&mut self, id: &str, list: Option<Vec<Chord>>) {
        let os = self.os;
        let Some(slot) = self.slots.iter_mut().find(|s| s.action.id == id) else {
            return;
        };
        let defaults = default_bound(slot.action, os);
        match list {
            Some(chords) if !same_chords(&defaults, &chords) => {
                // A key the action had by default keeps where and when it works (Delete only
                // while no field is being typed in, the pop-up's own ⌥P); a new key works
                // wherever the action does.
                slot.bound = chords
                    .iter()
                    .map(|c| {
                        defaults
                            .iter()
                            .find(|d| d.chord == *c)
                            .copied()
                            .unwrap_or(Bound {
                                chord: *c,
                                when: When::Always,
                                only_in: None,
                            })
                    })
                    .collect();
                slot.custom = Some(chords);
            }
            _ => {
                slot.bound = defaults;
                slot.custom = None;
            }
        }
        self.raw_kept.remove(id);
    }

    pub fn os(&self) -> Os {
        self.os
    }

    /// What reading the file could not use.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Name the snippet folders' and snippets' own global shortcuts, so a clash with one can be
    /// told by name.
    pub fn set_dynamic(&mut self, dynamic: Vec<Dynamic>) {
        self.dynamic = dynamic;
    }

    /// The action with this id.
    pub fn action(&self, id: &str) -> Option<&'static Action> {
        self.slot(id).map(|s| s.action)
    }

    /// The chords in force for an action, with where and when each works.
    pub fn bound(&self, id: &str) -> &[Bound] {
        self.slot(id).map_or(&[], |s| s.bound.as_slice())
    }

    /// The chords in force, in order.
    pub fn chords(&self, id: &str) -> Vec<Chord> {
        self.bound(id).iter().map(|b| b.chord).collect()
    }

    /// The defaults of an action on this system.
    pub fn default_chords(&self, id: &str) -> Vec<Chord> {
        self.slot(id)
            .map(|s| {
                default_bound(s.action, self.os)
                    .iter()
                    .map(|b| b.chord)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Has the person changed this action's keys?
    pub fn is_changed(&self, id: &str) -> bool {
        self.slot(id).is_some_and(|s| s.custom.is_some())
    }

    /// The ids changed, in registry order.
    pub fn changed(&self) -> Vec<&'static str> {
        self.slots
            .iter()
            .filter(|s| s.custom.is_some())
            .map(|s| s.action.id)
            .collect()
    }

    /// Can the person change this action's keys on this system?
    pub fn is_remappable(&self, id: &str) -> bool {
        self.slot(id)
            .is_some_and(|s| s.action.remap_on(self.os) == Remap::Free)
    }

    /// The first chord, as shown (`⇧⌘V`); None for an action with no key.
    pub fn shown(&self, id: &str) -> Option<String> {
        self.bound(id).first().map(|b| b.chord.compact(self.os))
    }

    /// Every chord, as shown.
    pub fn shown_all(&self, id: &str) -> Vec<String> {
        self.bound(id)
            .iter()
            .map(|b| b.chord.compact(self.os))
            .collect()
    }

    /// Does `chord` trigger `id` in `state`? The four modifiers match exactly: `⌘P` is not
    /// `⇧⌘P`, so the order the code reads keys in no longer decides who wins (C1, C2).
    pub fn matches(&self, id: &str, chord: &Chord, state: &State) -> bool {
        self.matches_in(id, chord, state, None)
    }

    /// [`Keymap::matches`] for a screen: a key that works in one of the action's places only
    /// (the pop-up's `⌥P`, `⌥⌫`) counts when `scope` is that place.
    pub fn matches_in(&self, id: &str, chord: &Chord, state: &State, scope: Option<Scope>) -> bool {
        self.bound(id).iter().any(|b| {
            b.chord == *chord
                && b.when.holds(state)
                && b.only_in.is_none_or(|only| Some(only) == scope)
        })
    }

    /// Every action `chord` triggers in `state` when the screens in `active` are in front
    /// (`[Window, History]`, `[Popup]`, `[Dialog]`; `Lists` and `Global` need not be named).
    pub fn actions_at(&self, chord: &Chord, active: &[Scope], state: &State) -> Vec<&'static str> {
        self.slots
            .iter()
            .filter(|s| {
                s.bound.iter().any(|b| {
                    let scopes: &[Scope] = match &b.only_in {
                        Some(one) => std::slice::from_ref(one),
                        None => s.action.scopes,
                    };
                    b.chord == *chord
                        && b.when.holds(state)
                        && scopes.iter().any(|sc| sc.is_active(active))
                })
            })
            .map(|s| s.action.id)
            .collect()
    }

    /// What the keymap says about giving `chord` to `id`.
    pub fn check(&self, id: &str, chord: &Chord) -> Report {
        let Some(slot) = self.slot(id) else {
            return Report {
                blocked: Some(Why::NotChangeable),
                ..Report::default()
            };
        };
        if slot.action.remap_on(self.os) != Remap::Free {
            return Report {
                blocked: Some(Why::NotChangeable),
                ..Report::default()
            };
        }
        let global = slot.action.scopes.contains(&Scope::Global);
        let refusal = if global {
            rules::global_refusal(chord)
        } else {
            rules::in_app_refusal(self.os, chord)
        };
        if let Some(why) = refusal {
            return Report {
                blocked: Some(why),
                ..Report::default()
            };
        }
        let mut report = self.report_for(id, chord);
        report.already = slot.bound.iter().any(|b| b.chord == *chord);
        if let Some(fixed) = report.clashes.iter().find(|o| !o.takeable) {
            let name = registry::find(&fixed.id).map_or("", |a| a.name);
            report.blocked = Some(Why::TakenByFixed { name });
        }
        report.advice = rules::advice(self.os, self.desktop, chord, slot.action.scopes);
        report
    }

    /// Who else has `chord`, for `id`: the clashes and the shared uses, with none of the
    /// refusal rules (the question "is this free?" for keys that are known to be allowed, such
    /// as an action's own defaults).
    pub fn uses(&self, id: &str, chord: &Chord) -> Report {
        self.report_for(id, chord)
    }

    fn report_for(&self, id: &str, chord: &Chord) -> Report {
        let mut report = Report::default();
        let Some(me) = self.slot(id) else {
            return report;
        };
        // Where and when this action has the chord already (the pop-up's own ⌥P, ⌘Z only while no
        // text is edited); a chord it does not have yet works wherever it does.
        let mine = me.bound.iter().find(|b| b.chord == *chord);
        let my_when = mine.map_or(When::Always, |b| b.when);
        let my_scopes: &[Scope] = match mine.and_then(|b| b.only_in.as_ref()) {
            Some(one) => std::slice::from_ref(one),
            None => me.action.scopes,
        };
        for other in self.slots.iter().filter(|s| s.action.id != id) {
            let mut overlapping = false;
            let mut found = false;
            for b in other.bound.iter().filter(|b| b.chord == *chord) {
                found = true;
                let scopes: &[Scope] = match &b.only_in {
                    Some(one) => std::slice::from_ref(one),
                    None => other.action.scopes,
                };
                if sets_overlap(my_scopes, scopes) && my_when.can_both(b.when) {
                    overlapping = true;
                }
            }
            if !found {
                continue;
            }
            let o = Other {
                id: other.action.id.to_string(),
                name: other.action.name.to_string(),
                kind: OtherKind::Action,
                scopes: other.action.scopes.to_vec(),
                takeable: other.action.remap_on(self.os) == Remap::Free,
            };
            if overlapping {
                report.clashes.push(o);
            } else {
                report.shared.push(o);
            }
        }
        for dynamic in self.dynamic.iter().filter(|d| d.chord == *chord) {
            let (id, kind) = match dynamic.kind {
                OtherKind::Folder(n) => (format!("folder:{n}"), dynamic.kind),
                OtherKind::Snippet(n) => (format!("snippet:{n}"), dynamic.kind),
                OtherKind::Action => (String::new(), dynamic.kind),
            };
            // A snippet's own shortcut works from any app: it meets every scope.
            report.clashes.push(Other {
                id,
                name: dynamic.name.clone(),
                kind,
                scopes: vec![Scope::Global],
                takeable: true,
            });
        }
        report
    }

    fn step(&self, id: &'static str, after: Option<Vec<Chord>>) -> Option<Step> {
        let slot = self.slot(id)?;
        let after = match after {
            Some(list) if same_chords(&default_bound(slot.action, self.os), &list) => None,
            other => other,
        };
        (slot.custom != after).then(|| Step {
            id,
            before: slot.custom.clone(),
            after,
        })
    }

    /// Give `id` exactly these chords (at most [`MAX_CHORDS`]). A list equal to the defaults
    /// is the defaults. Nothing happens for an action that cannot be changed. The caller has
    /// asked [`Keymap::check`] first.
    pub fn set(&mut self, id: &str, chords: Vec<Chord>) -> Change {
        let Some(action) = registry::find(id) else {
            return Change::default();
        };
        if action.remap_on(self.os) != Remap::Free {
            return Change::default();
        }
        let max = self.max_chords(action.id);
        let mut list: Vec<Chord> = Vec::new();
        for c in chords {
            if !list.contains(&c) && list.len() < max {
                list.push(c);
            }
        }
        let change = Change {
            steps: self.step(action.id, Some(list)).into_iter().collect(),
        };
        self.apply(&change);
        change
    }

    /// The chords of `id` with `chord` put at `index` (or added when `index` is None or past
    /// the end), and nothing else changed.
    pub fn with_chord(&self, id: &str, index: Option<usize>, chord: Chord) -> Vec<Chord> {
        let mut list = self.chords(id);
        let max = self.max_chords(id);
        match index {
            Some(i) if i < list.len() => list[i] = chord,
            // Full (a global shortcut has one key): the new chord replaces the last.
            _ if list.len() >= max => list[max - 1] = chord,
            _ => list.push(chord),
        }
        list
    }

    /// How many keys `id` can have: [`MAX_CHORDS`], and one for a shortcut that works from
    /// any app (it is kept in its old one-key field of `settings.json`).
    pub fn max_chords(&self, id: &str) -> usize {
        if registry::is_global(id) {
            1
        } else {
            MAX_CHORDS
        }
    }

    /// Take `chord` from every action that has it where both would work, and give it to `id`
    /// in place of the chord at `index` (or as another chord). The actions it was taken from
    /// are left with one chord fewer. One change, one undo.
    pub fn take(&mut self, id: &str, index: Option<usize>, chord: Chord) -> Change {
        let clashes = self.report_for(id, &chord).clashes;
        let mut change = Change::default();
        for other in clashes
            .iter()
            .filter(|o| o.kind == OtherKind::Action && o.takeable)
        {
            let without: Vec<Chord> = self
                .chords(&other.id)
                .into_iter()
                .filter(|c| *c != chord)
                .collect();
            if let Some(step) =
                registry::find(&other.id).and_then(|a| self.step(a.id, Some(without)))
            {
                change.steps.push(step);
            }
        }
        // Apply the others first so the new owner's own step is computed on the result.
        let first = change.clone();
        self.apply(&first);
        let list = self.with_chord(id, index, chord);
        let mine = self.set(id, list);
        change.steps.extend(mine.steps);
        change
    }

    /// Give `chord` to `id` in place of the chord at `index`, and give that old chord to the
    /// action that had `chord` (in place of it). None when that is not possible: no old chord
    /// to give, several owners, an owner that cannot be changed, or an old chord the owner
    /// cannot take.
    pub fn swap(&mut self, id: &str, index: usize, chord: Chord, other: &str) -> Option<Change> {
        let old = *self.chords(id).get(index)?;
        let clashes = self.report_for(id, &chord).clashes;
        if clashes.len() != 1 || clashes[0].id != other || !clashes[0].takeable {
            return None;
        }
        let me_id = registry::find(id)?.id;
        let other_id = registry::find(other)?.id;
        let mut theirs = self.chords(other);
        let at = theirs.iter().position(|c| *c == chord)?;
        theirs[at] = old;
        let mut dedup = Vec::new();
        for c in theirs {
            if !dedup.contains(&c) {
                dedup.push(c);
            }
        }
        let mut mine = self.chords(id);
        mine[index] = chord;
        let mut trial = self.clone();
        let change = Change {
            steps: [
                trial.step(other_id, Some(dedup)),
                trial.step(me_id, Some(mine)),
            ]
            .into_iter()
            .flatten()
            .collect(),
        };
        trial.apply(&change);
        // Both must be free once both have moved.
        for (who, c) in [(other, old), (id, chord)] {
            let global = registry::find(who)?.scopes.contains(&Scope::Global);
            let refused = if global {
                rules::global_refusal(&c)
            } else {
                rules::in_app_refusal(self.os, &c)
            };
            let own_default = self.default_chords(who).contains(&c);
            if (refused.is_some() && !own_default) || !trial.report_for(who, &c).clashes.is_empty()
            {
                return None;
            }
        }
        self.apply(&change);
        Some(change)
    }

    /// What `restore` would change: `(id, chords now, chords by default)`, for the question
    /// that asks before restoring.
    pub fn restore_plan(&self, which: Which) -> Vec<(&'static str, Vec<Chord>, Vec<Chord>)> {
        self.slots
            .iter()
            .filter(|s| s.custom.is_some())
            .filter(|s| match which {
                Which::One(id) => s.action.id == id,
                Which::Group(scope) => s.action.scopes.first() == Some(&scope),
                Which::All => true,
            })
            .map(|s| {
                (
                    s.action.id,
                    s.bound.iter().map(|b| b.chord).collect(),
                    default_bound(s.action, self.os)
                        .iter()
                        .map(|b| b.chord)
                        .collect(),
                )
            })
            .collect()
    }

    /// Put actions back to their defaults.
    pub fn restore(&mut self, which: Which) -> Change {
        let ids: Vec<&'static str> = self.restore_plan(which).iter().map(|p| p.0).collect();
        let change = Change {
            steps: ids
                .into_iter()
                .filter_map(|id| self.step(id, None))
                .collect(),
        };
        self.apply(&change);
        change
    }

    /// Do a change again.
    pub fn apply(&mut self, change: &Change) {
        for step in &change.steps {
            self.set_custom(step.id, step.after.clone());
        }
    }

    /// Undo a change.
    pub fn revert(&mut self, change: &Change) {
        for step in change.steps.iter().rev() {
            self.set_custom(step.id, step.before.clone());
        }
    }

    /// The `keymap` field to save: `base`'s other systems and entries this build does not know
    /// or could not read, as they were, and this system's changes (only what differs from the
    /// defaults). The six global shortcuts are not here: they stay in their old fields.
    pub fn to_file(&self, base: &KeymapFile) -> KeymapFile {
        let name = self.os.storage_name();
        let mut entries: Vec<(String, Value)> = Vec::new();
        for (id, value) in base.system(name) {
            let known = registry::find(id).is_some();
            if !known || registry::is_global(id) || self.raw_kept.contains_key(id) {
                entries.push((id.to_string(), value.clone()));
            }
        }
        for slot in &self.slots {
            if registry::is_global(slot.action.id) {
                continue;
            }
            if let Some(list) = &slot.custom {
                entries.push((
                    slot.action.id.to_string(),
                    Value::Array(list.iter().map(|c| Value::String(c.stored())).collect()),
                ));
            }
        }
        let mut file = base.clone();
        file.set_system(name, entries);
        file
    }
}
