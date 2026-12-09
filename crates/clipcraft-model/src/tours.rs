//! The tours' data: the ids of the catalogue, and the progress kept in `settings.json`
//! (docs/specs/tours.md §3.3, §3.4, §8). The catalogue itself, the state machine that runs a tour
//! and everything that draws are in the app (`tours.rs`, `tour_ui.rs`), which tells this crate
//! what it needs to know about a tour through [`TourMeta`].

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The catalogue's revision (§8.3). Bumped when a release adds a tour or rewrites one, and that
/// tour's `Tour::rev` is set to the new value. Plain copy fixes don't bump it.
pub const CATALOGUE_REV: u32 = 3;

/// After this many offers turned down, a tour is never offered again (§3.6, Q7). Not now, ×,
/// and a card closed without an answer (its screen left, the app quit) all count. It stays in
/// the hub.
pub const OFFER_IGNORES: u8 = 2;

/// The highest catalogue revision of tours that already existed for someone who used
/// ClipCraft before tours (Q12): the welcome tour (1, shipped alone in 0.6.5) and batch A
/// (2). Their offer cards go to new installs only (`start_rev == 0`). An install from before
/// tours that ran 0.6.5 has `start_rev == 1`: it sees batch A as New (the badge and the Help
/// dot) but gets no card for it. Tours above this revision are offered to everyone.
pub const PRE_TOURS_REV: u32 = 2;

// ------------------------------------------------------------------ the catalogue's types

/// One tour per user flow (§2.1), in rank order. The stored id is [`TourId::key`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TourId {
    Welcome,
    Popup,
    History,
    Search,
    Pins,
    Temporary,
    Secrets,
    Snippets,
    Delete,
    Detail,
    Pictures,
    Files,
    Privacy,
    AiTools,
    Appearance,
    Shortcuts,
    Tray,
    ImportExport,
    Backups,
    PopupOptions,
    Updates,
    Health,
    Reset,
    StartFresh,
    Types,
    Order,
    Menu,
    /// The overlay's own demo (T2, `tour_ui::DEMO`): reached only through the check-picture
    /// hook and the tests, never listed in [`TourId::ALL`], and its progress is never saved.
    Demo,
}

impl TourId {
    /// Every tour, in the §2.1 rank (the hub's order inside each group).
    pub const ALL: [TourId; 27] = [
        TourId::Welcome,
        TourId::Popup,
        TourId::History,
        TourId::Search,
        TourId::Pins,
        TourId::Temporary,
        TourId::Secrets,
        TourId::Snippets,
        TourId::Delete,
        TourId::Detail,
        TourId::Pictures,
        TourId::Files,
        TourId::Privacy,
        TourId::AiTools,
        TourId::Appearance,
        TourId::Shortcuts,
        TourId::Tray,
        TourId::ImportExport,
        TourId::Backups,
        TourId::PopupOptions,
        TourId::Updates,
        TourId::Health,
        TourId::Reset,
        TourId::StartFresh,
        TourId::Types,
        TourId::Order,
        TourId::Menu,
    ];

    /// The id saved in `settings.json`. Never renamed: a rename loses saved progress (§9.4).
    pub fn key(self) -> &'static str {
        match self {
            TourId::Welcome => "welcome",
            TourId::Popup => "popup",
            TourId::History => "history",
            TourId::Search => "search",
            TourId::Pins => "pins",
            TourId::Temporary => "temporary",
            TourId::Secrets => "secrets",
            TourId::Snippets => "snippets",
            TourId::Delete => "delete",
            TourId::Detail => "detail",
            TourId::Pictures => "pictures",
            TourId::Files => "files",
            TourId::Privacy => "privacy",
            TourId::AiTools => "ai-tools",
            TourId::Appearance => "appearance",
            TourId::Shortcuts => "shortcuts",
            TourId::Tray => "tray",
            TourId::ImportExport => "import-export",
            TourId::Backups => "backups",
            TourId::PopupOptions => "popup-options",
            TourId::Updates => "updates",
            TourId::Health => "health",
            TourId::Reset => "reset",
            TourId::StartFresh => "start-fresh",
            TourId::Types => "types",
            TourId::Order => "order",
            TourId::Menu => "menu",
            TourId::Demo => "demo",
        }
    }

    /// The tour saved under `key`, if this build knows it.
    pub fn from_key(key: &str) -> Option<TourId> {
        TourId::ALL.into_iter().find(|t| t.key() == key)
    }
}

// ------------------------------------------------------------------ progress in settings.json

/// The tours part of `settings.json` (§8.1). Read leniently, part by part: a part this build
/// can't read keeps its default (or, for one record, its raw value) and never fails the file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToursState {
    /// Welcome, contextual and "new" offers. The hub always works. Default: true.
    #[serde(deserialize_with = "lenient_offers")]
    pub offers: bool,
    /// The catalogue revision this install started at: Some(0) for a new install (every tour
    /// is new to them), Some(CATALOGUE_REV) for an install that existed before tours. None
    /// until `Store::load_from` sets it once (§8.2).
    #[serde(deserialize_with = "lenient")]
    pub start_rev: Option<u32>,
    /// The highest revision whose new tours were already announced (the Help dot, §5.7).
    #[serde(deserialize_with = "lenient")]
    pub announced_rev: u32,
    /// Per tour, by its stable key ("welcome", "import-export", …). Each record is read on its
    /// own ([`Slot`]), so one record this build can't read never costs the others. Records for
    /// tours this build doesn't know (a later build's, or `RETIRED` ones) are kept as written.
    #[serde(deserialize_with = "lenient")]
    pub records: BTreeMap<String, Slot>,
}

impl Default for ToursState {
    fn default() -> Self {
        Self {
            offers: true,
            start_rev: None,
            announced_rev: 0,
            records: BTreeMap::new(),
        }
    }
}

/// One record as read: understood, or kept exactly as written and written back unchanged (a
/// record from a later build, such as a `state` this build doesn't know). It reads as
/// NotStarted, and is replaced only when the person starts, leaves, skips or finishes that
/// tour here.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Slot {
    Known(TourRecord),
    Raw(serde_json::Value),
}

impl<'de> Deserialize<'de> for Slot {
    /// Known only for an object that reads as a [`TourRecord`]; anything else is kept raw. (An
    /// untagged derive would also read a record from a JSON array, field by field.)
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(only_object(&v)
            .and_then(|()| TourRecord::deserialize(&v).ok())
            .map_or(Slot::Raw(v), Slot::Known))
    }
}

/// `Some` for a JSON object. serde reads a struct from an array too (its fields in order),
/// which for a value this build can't read would be a guess.
fn only_object(v: &serde_json::Value) -> Option<()> {
    v.is_object().then_some(())
}

/// One tour's progress.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TourRecord {
    pub progress: Progress,
    /// The tour's `rev` when this record was last written (to show "Updated").
    pub rev: u32,
    /// When it last changed (seconds since 1970).
    pub at: u64,
    /// Contextual offers dismissed with Not now or × (§3.6). Two means no more offers.
    pub offers_ignored: u8,
    /// Contextual offers shown, answered or not (§3.6). The welcome tour, left unfinished, is
    /// offered once more only (§3.8): once this is 1, it isn't offered again. Not written
    /// while 0, so a record that never had an offer reads back as it was written.
    #[serde(skip_serializing_if = "is_zero")]
    pub offers_shown: u8,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "state", rename_all = "kebab-case")]
#[allow(
    clippy::enum_variant_names,
    reason = "the names are the stored states (\"in-progress\"), as the spec writes them"
)]
pub enum Progress {
    #[default]
    NotStarted,
    /// Resume at this step key; an unknown key (the step was removed) resumes at step 1.
    InProgress {
        step: String,
    },
    Done,
    Skipped,
}

/// `deserialize_with` for `Settings::tours`: the outer net, for a `tours` that isn't an object
/// at all (a string, a number). It gives the default for this field only; the rest of the
/// settings file loads as usual. The precedent is `theme::lenient_color_theme`: a failed
/// `Settings` parse would set the whole `settings.json` aside as unreadable.
pub fn lenient_state<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ToursState, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(only_object(&v)
        .and_then(|()| ToursState::deserialize(&v).ok())
        .unwrap_or_default())
}

/// `deserialize_with` for a field: its value, or its default when it can't be read (through
/// `serde_json::Value`, so the error stays inside this field).
fn lenient<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

/// `offers` as [`lenient`] reads it, but a bad value falls back on the field's own default
/// (on), not on `bool`'s (off): a value this build can't read must not turn offers off.
fn lenient_offers<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_bool().unwrap_or(ToursState::default().offers))
}

/// The `start_rev` an install gets the first time it loads with tours (§8.2): 0 for a new
/// install, so every tour is new to them; the current revision for an install that existed
/// before, so nothing old is offered as new.
pub fn start_rev_for(first_run: bool) -> u32 {
    if first_run { 0 } else { CATALOGUE_REV }
}

/// What a contextual offer is triggered by, as far as the rules of [`ToursState::may_offer`]
/// care: the pop-up's first use (which also needs the welcome tour not done, §3.6), or any other.
/// The app's own `Trigger` says which screen or section.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OfferTrigger {
    /// The pop-up was opened in this run.
    FirstPopup,
    /// Any other.
    Other,
}

/// What [`ToursState`] needs to know of a tour of the catalogue (which is in the app: its steps
/// hold functions that draw). `Tour` implements it; the methods that take a tour take any
/// `TourMeta`, so a call passes the catalogue's `&Tour` as before.
pub trait TourMeta {
    /// Which tour: its key is what `settings.json` stores.
    fn id(&self) -> TourId;
    /// The catalogue revision it appeared or was last rewritten in (§8.3).
    fn rev(&self) -> u32;
    /// The key of its `step`th step (0 is the first), if it has one.
    fn step_key(&self, step: usize) -> Option<&str>;
    /// What shows its contextual offer, if it has one (§3.6).
    fn offer_trigger(&self) -> Option<OfferTrigger>;
}

impl<T: TourMeta + ?Sized> TourMeta for &T {
    fn id(&self) -> TourId {
        (**self).id()
    }
    fn rev(&self) -> u32 {
        (**self).rev()
    }
    fn step_key(&self, step: usize) -> Option<&str> {
        (**self).step_key(step)
    }
    fn offer_trigger(&self) -> Option<OfferTrigger> {
        (**self).offer_trigger()
    }
}

impl ToursState {
    /// The record of `tour`, if one was read and understood.
    pub fn record(&self, tour: TourId) -> Option<&TourRecord> {
        match self.records.get(tour.key()) {
            Some(Slot::Known(r)) => Some(r),
            Some(Slot::Raw(_)) | None => None,
        }
    }

    /// `tour`'s progress. A record this build can't read counts as not started.
    pub fn progress(&self, tour: TourId) -> Progress {
        self.record(tour)
            .map(|r| r.progress.clone())
            .unwrap_or_default()
    }

    /// Writes `tour`'s progress, keeping its counts of offers. Replaces a record this build
    /// couldn't read, which only the person's own start, leave, skip or finish does.
    pub fn set_progress<T: TourMeta + ?Sized>(&mut self, tour: &T, progress: Progress, now: u64) {
        let (offers_ignored, offers_shown) = match self.records.get(tour.id().key()) {
            Some(Slot::Known(r)) => (r.offers_ignored, r.offers_shown),
            Some(Slot::Raw(v)) => {
                let count = |field: &str| {
                    v.get(field)
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|n| u8::try_from(n).ok())
                        .unwrap_or(0)
                };
                (count("offers_ignored"), count("offers_shown"))
            }
            None => (0, 0),
        };
        self.records.insert(
            tour.id().key().to_string(),
            Slot::Known(TourRecord {
                progress,
                rev: tour.rev(),
                at: now,
                offers_ignored,
                offers_shown,
            }),
        );
    }

    /// A run of `tour` started (or started over): in progress at its first step.
    pub fn started<T: TourMeta + ?Sized>(&mut self, tour: &T, now: u64) {
        let step = tour
            .step_key(0)
            .map_or_else(String::new, ToString::to_string);
        self.set_progress(tour, Progress::InProgress { step }, now);
    }

    /// The `start_rev` in effect: an install that hasn't had it set counts as existing.
    fn start_rev(&self) -> u32 {
        self.start_rev.unwrap_or(CATALOGUE_REV)
    }

    /// Is `tour` New for this person (§8.3): added after they started, and not started yet?
    pub fn is_new<T: TourMeta + ?Sized>(&self, tour: &T) -> bool {
        tour.rev() > self.start_rev() && self.progress(tour.id()) == Progress::NotStarted
    }

    /// Is `tour` still to be announced (the Help dot, §5.7): newer than what was announced,
    /// with offers on?
    pub fn to_announce<T: TourMeta + ?Sized>(&self, tour: &T) -> bool {
        self.offers && tour.rev() > self.announced_rev
    }

    /// The hub was opened: everything up to `catalogue_rev` (the app passes [`CATALOGUE_REV`])
    /// has been announced. True when that changed something (so the caller saves).
    pub fn mark_announced(&mut self, catalogue_rev: u32) -> bool {
        let before = self.announced_rev;
        self.announced_rev = self.announced_rev.max(catalogue_rev);
        self.announced_rev != before
    }

    /// Is there something for the Help button's dot (§5.7): one of `tours` still to be
    /// announced, or left halfway (other than `running`, the one being taken now)?
    pub fn help_news<T: TourMeta + ?Sized>(&self, tours: &[&T], running: Option<TourId>) -> bool {
        tours.iter().any(|t| {
            self.to_announce(*t)
                || (Some(t.id()) != running
                    && matches!(self.progress(t.id()), Progress::InProgress { .. }))
        })
    }

    /// The hub's "Reset tour progress…" (§3.7): every tour this build knows is not started
    /// again, its ignored offers forgotten too. A record this build couldn't read (a later
    /// build's) is kept as written, since what it says isn't known here. Offers, `start_rev`
    /// and `announced_rev` stay, and so does the record of a tour this build doesn't have (a
    /// later build's, or a removed one, §8.3). True when something was reset.
    pub fn reset_progress(&mut self) -> bool {
        let before = self.records.len();
        self.records
            .retain(|key, slot| !Self::resettable(key, slot));
        self.records.len() != before
    }

    /// Is there any progress for "Reset tour progress…" to reset?
    pub fn has_progress(&self) -> bool {
        self.records.iter().any(|(k, s)| Self::resettable(k, s))
    }

    /// Does "Reset tour progress…" forget this record? Only a readable one of a tour this
    /// build knows.
    fn resettable(key: &str, slot: &Slot) -> bool {
        matches!(slot, Slot::Known(_)) && TourId::from_key(key).is_some()
    }

    /// Was `tour` rewritten since it was finished or skipped (the hub's "Updated")? Such a tour
    /// is never offered again (§8.3).
    pub fn is_updated<T: TourMeta + ?Sized>(&self, tour: &T) -> bool {
        self.record(tour.id()).is_some_and(|r| {
            matches!(r.progress, Progress::Done | Progress::Skipped) && tour.rev() > r.rev
        })
    }

    /// Is the welcome tour, left unfinished, to be offered once more (§3.8)? As an offer card at
    /// the start of a run of the app (`OfferRun::welcome_left`): only on a new install (§8.3:
    /// a rewritten welcome is never pushed to existing users), with offers on, while it is in
    /// progress, and **once**: an offer of it that was shown, answered or not, ends it, as a
    /// Not now or × does. It never starts by itself (Q1), and the hub always has it.
    pub fn offer_welcome_again(&self) -> bool {
        self.offers
            && self.start_rev == Some(0)
            && self.record(TourId::Welcome).is_some_and(|r| {
                matches!(r.progress, Progress::InProgress { .. })
                    && r.offers_ignored == 0
                    && r.offers_shown == 0
            })
    }

    /// May `tour`'s contextual offer be shown (§3.6, Q7, Q12, §8.3), this run's limit aside
    /// (`offer_now`)? Offers are on, and:
    /// * the welcome tour: as [`ToursState::offer_welcome_again`] says;
    /// * any other: it has a trigger; it is newer than this install's start (people who used
    ///   ClipCraft before a tour existed are never offered it, Q12); it was never started (a
    ///   Done or Skipped tour is never offered again, even rewritten: the hub shows it as
    ///   Updated); it was shown fewer than [`OFFER_IGNORES`] times (Q7: a card closed without
    ///   an answer, the screen left or the app quit, counts as a Not now); and its record
    ///   isn't one a later build wrote, which this one can't read. The pop-up's offer also
    ///   needs the welcome tour not done (§3.6).
    pub fn may_offer<T: TourMeta + ?Sized>(&self, tour: &T) -> bool {
        if !self.offers {
            return false;
        }
        if tour.id() == TourId::Welcome {
            return self.offer_welcome_again();
        }
        let Some(trigger) = tour.offer_trigger() else {
            return false;
        };
        let fresh = match self.records.get(tour.id().key()) {
            None => true,
            Some(Slot::Raw(_)) => false,
            Some(Slot::Known(r)) => {
                // A card shown and closed without an answer counts as a Not now: shown
                // counts every card that wasn't started (a Not now is also one shown).
                r.progress == Progress::NotStarted
                    && r.offers_ignored.max(r.offers_shown) < OFFER_IGNORES
            }
        };
        let start = self.start_rev();
        fresh
            && tour.rev() > start
            // Q12: tours that existed before this install used tours are never offered to
            // it, only announced (New, the Help dot).
            && (start == 0 || tour.rev() > PRE_TOURS_REV)
            && (trigger != OfferTrigger::FirstPopup || self.progress(TourId::Welcome) != Progress::Done)
    }

    /// `tour`'s offer card was shown (§3.6). True when that changed something, so the caller
    /// saves (on the real store).
    pub fn offer_shown<T: TourMeta + ?Sized>(&mut self, tour: &T, now: u64) -> bool {
        self.count_offer(tour, now, |r| {
            r.offers_shown = r.offers_shown.saturating_add(1);
        })
    }

    /// `tour`'s offer was turned down with Not now or × (§3.6): after [`OFFER_IGNORES`] of
    /// those it is never offered again. True when that changed something.
    pub fn offer_ignored<T: TourMeta + ?Sized>(&mut self, tour: &T, now: u64) -> bool {
        self.count_offer(tour, now, |r| {
            r.offers_ignored = r.offers_ignored.saturating_add(1);
        })
    }

    /// Counts an offer in `tour`'s record (a new one, not started, if it has none). A record
    /// this build can't read is left as written: its tour isn't offered here anyway.
    fn count_offer<T: TourMeta + ?Sized>(
        &mut self,
        tour: &T,
        now: u64,
        count: impl FnOnce(&mut TourRecord),
    ) -> bool {
        let slot = self
            .records
            .entry(tour.id().key().to_string())
            .or_insert_with(|| {
                Slot::Known(TourRecord {
                    rev: tour.rev(),
                    ..TourRecord::default()
                })
            });
        let Slot::Known(r) = slot else {
            return false;
        };
        count(r);
        r.at = now;
        true
    }

    /// The tours part after Restore factory settings (§8.1, Q8): kept for the lighter levels,
    /// since it is help progress and not a preference. "Everything" resets it and treats the
    /// install as new.
    pub fn after_reset(self, everything: bool) -> ToursState {
        if everything {
            ToursState {
                start_rev: Some(start_rev_for(true)),
                ..ToursState::default()
            }
        } else {
            self
        }
    }
}
