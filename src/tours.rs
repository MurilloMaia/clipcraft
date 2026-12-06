//! In-app tours: the catalogue's types, the pure state machine and the progress kept in
//! `settings.json` (docs/specs/tours.md §3.3, §3.4, §8).
//!
//! Nothing here draws: the state machine is pure, so the tests drive it directly. A [`Step`]
//! only names what the app runs for it (its `setup`, `show_me` and `copy` functions, its
//! anchors). The app side builds on it (spec §10):
//! * T2 (`tour_ui.rs`): the anchors, placement and the card, which feeds the person's clicks in
//!   as [`Input`]s and runs each [`Effect`].
//! * T3: practice mode, which a [`SandboxKind::Practice`] tour runs in.
//! * T4, T7–T9: the tours themselves (the catalogue, `tour_ui::catalogue`), the per-tour and
//!   per-step `when`, and the `observe(TourEvent::…)` calls that emit events.
//!
//! It is wired in through [`ToursState`], the `tours` field of [`crate::store::Settings`] (with
//! `start_rev` set once by `Store::load_from`, §8.2), through practice mode (`practice.rs`),
//! which runs a [`Tour`], records its [`Progress`] when left from outside, and reports the
//! [`TourEvent`]s it notices, and through the overlay (`tour_ui.rs`).

use crate::app::{How, ShelfApp, Tab};
use crate::history_ui::Filter;
use crate::hotkeys::HotAction;
use crate::popup::PopupTab;
use crate::settings_ui::Section;
use crate::shortcuts::RecKey;
use crate::tour_ui::{Anchor, Side};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The catalogue's revision (§8.3). Bumped when a release adds a tour or rewrites one, and that
/// tour's [`Tour::rev`] is set to the new value. Plain copy fixes don't bump it.
pub const CATALOGUE_REV: u32 = 2;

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

/// Keys of tours that were removed (§8.3). Their records stay in the file and are ignored, and
/// a key here is never used again for a different tour.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
pub const RETIRED: &[&str] = &[];

// ------------------------------------------------------------------ the catalogue's types

/// One tour per user flow (§2.1), in rank order. The stored id is [`TourId::key`].
#[allow(
    dead_code,
    reason = "the catalogue's tours arrive with T4 and T7–T9; T2 runs only the demo"
)]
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
    Privacy,
    Appearance,
    Shortcuts,
    Tray,
    ImportExport,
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
    #[allow(
        dead_code,
        reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
    )]
    /// Every tour, in the §2.1 rank (the hub's order inside each group).
    pub const ALL: [TourId; 24] = [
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
        TourId::Privacy,
        TourId::Appearance,
        TourId::Shortcuts,
        TourId::Tray,
        TourId::ImportExport,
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
            TourId::Privacy => "privacy",
            TourId::Appearance => "appearance",
            TourId::Shortcuts => "shortcuts",
            TourId::Tray => "tray",
            TourId::ImportExport => "import-export",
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

    #[allow(
        dead_code,
        reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
    )]
    /// The tour saved under `key`, if this build knows it.
    pub fn from_key(key: &str) -> Option<TourId> {
        TourId::ALL.into_iter().find(|t| t.key() == key)
    }
}

/// Where a tour's actions land (§4.1).
///
/// Named `SandboxKind` because practice mode's own state, which holds the real store while the
/// practice one is swapped in (§4.2, T3), is the `Sandbox`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SandboxKind {
    /// On a memory-only copy with sample items: the tours that act on items.
    Practice,
    /// On the real app: the tours that change preferences, point at system state, or only look.
    Real,
}

/// What first shows a tour's contextual offer (§3.6). A tour plugs into the offers by naming
/// its trigger ([`Tour::offer_on`]); the app (`tour_offer.rs`) says which triggers hold each
/// frame, and [`offer_now`] picks the offer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    /// A screen or a Settings section is open.
    TabOpened(Tab),
    SectionOpened(Section),
    /// History shows a temporary item.
    FirstTemporary,
    /// History shows a picture.
    FirstPicture,
    /// The pop-up was opened in this run, and the full window is back (the card is drawn
    /// there). Offered only while the welcome tour isn't done.
    FirstPopup,
    /// The window is closed for the first time: not a card, but "Show me how it works" in
    /// "ClipCraft is still running".
    FirstClose,
    /// The history can't be read: not a card, but "What happened?" on the Start fresh banner,
    /// there whenever the banner is (not a timed offer).
    Unreadable,
}

impl Trigger {
    /// Is it offered with the offer card? The first close and an unreadable history have
    /// their own places, in the dialog and the banner they come with.
    pub fn is_card(self) -> bool {
        !matches!(self, Trigger::FirstClose | Trigger::Unreadable)
    }
}

/// One run of the app's offers (§3.6, Q7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OfferRun {
    /// An offer card was shown in this run: a second trigger waits for the next run.
    pub shown: bool,
    /// The welcome tour was left unfinished before this run started: it is offered once more
    /// in this run (§3.8), never in the run it was left in.
    pub welcome_left: bool,
}

/// The offer card to show now, if any (§3.6): none once one was shown in this run (Q7), none
/// while the app isn't `quiet` (a tour running, a dialog, menu or pop-over open, the pop-up
/// showing, the window without the focus), else the first tour of `tours` (the §2.1 rank)
/// whose trigger is among those `seen` now and that [`ToursState::may_offer`] allows. The
/// welcome tour has no trigger: it comes at the start of a run, once ([`OfferRun`]).
pub fn offer_now(
    state: &ToursState,
    run: OfferRun,
    tours: &[&'static Tour],
    seen: &[Trigger],
    quiet: bool,
) -> Option<&'static Tour> {
    if run.shown || !quiet {
        return None;
    }
    tours.iter().copied().find(|t| {
        let now = if t.id == TourId::Welcome {
            run.welcome_left
        } else {
            t.offer_on.is_some_and(|x| x.is_card() && seen.contains(&x))
        };
        now && state.may_offer(t)
    })
}

/// A tour: a short, ordered list of steps about one flow.
#[derive(Debug)]
pub struct Tour {
    pub id: TourId,
    /// What the card and the hub call it ("Pin what you reuse"), translated.
    pub title: fn() -> &'static str,
    /// The catalogue revision it appeared or was last rewritten in (§8.3).
    pub rev: u32,
    pub sandbox: SandboxKind,
    /// The contextual offer's trigger, if it has one (§3.6). Naming it is all a tour does to
    /// be offered: the rules are [`ToursState::may_offer`] and [`offer_now`].
    pub offer_on: Option<Trigger>,
    pub steps: &'static [Step],
}

impl Tour {
    /// The id saved in `settings.json`.
    pub fn key(&self) -> &'static str {
        self.id.key()
    }
}

/// The three kinds of step (§3.3).
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepKind {
    /// Just shows something: it starts done, and its primary button is Next.
    Look,
    /// Waits for a real action, detected through a [`TourEvent`]. Show me does it for them.
    Do,
    /// Waits for something outside ClipCraft's data (the paste permission, closing the
    /// window). Show me does only the first half, so the step keeps waiting.
    RealWorld,
}

/// One step of a tour.
#[derive(Debug)]
pub struct Step {
    /// Stored for Resume ("press-shortcut"). Never renamed, like the tour keys.
    pub key: &'static str,
    pub kind: StepKind,
    /// What completes it.
    pub wait: Wait,
    /// What the step points at: the first one drawn this frame wins. Empty: no ring, and the
    /// card is centred (§5.2). [`crate::tour_ui::TARGET`] in a row anchor stands for the item
    /// the setup chose.
    pub anchor: &'static [Anchor],
    /// The card's preferred side of the anchor (§5.3).
    pub place: Side,
    /// The card's words, for this system and state (§7).
    pub copy: fn(&Ctx) -> StepCopy,
    /// Brings the UI to this step (tab, selection, an open dialog). Idempotent: it sets state
    /// rather than replaying earlier steps, so any step can be shown on its own (§9.1).
    pub setup: fn(&mut ShelfApp, &egui::Context),
    /// Does the action for them (Show me, §3.3). None: Show me only marks the step shown.
    pub show_me: Option<fn(&mut ShelfApp, &egui::Context)>,
    /// Is the step shown at all, in the state it meets (§7.3: `popup` skips its pop-up steps
    /// when the shortcut opens the full window)? A step that isn't is passed over, forward or
    /// back, as if it weren't in the tour.
    pub when: fn(&Ctx) -> bool,
    /// A Do step the person may also just read (§7.4's "optional: Next also goes on", the
    /// `types` and `order` settings rows): while it waits, its primary is Next (it moves on as
    /// Skip this step would), and its event still shows the success line.
    pub optional: bool,
}

impl Step {
    /// A Look step with no anchor, no words and nothing to set up: the base the catalogue's
    /// steps are written over (`Step { key, …, ..Step::BLANK }`).
    pub const BLANK: Step = Step {
        key: "",
        kind: StepKind::Look,
        wait: Wait::Next,
        anchor: &[],
        place: Side::Right,
        copy: |_| StepCopy::default(),
        setup: |_, _| {},
        show_me: None,
        when: |_| true,
        optional: false,
    };
}

/// What a step's words may depend on (§7.1): the person's own keys, this system, and the state
/// the step meets (§7.3's variants).
#[derive(Clone, Debug, Default)]
pub struct Ctx {
    /// ⌘ on a Mac, Ctrl elsewhere.
    pub cmd: &'static str,
    /// The person's "Open history" shortcut as keycaps ("⇧", "⌘", "V"); empty when none is set.
    pub hotkey: Vec<String>,
    /// The person's Snippets shortcut as keycaps; empty when none is set.
    pub snippets_hotkey: Vec<String>,
    /// Running on macOS.
    pub mac: bool,
    /// Running on Windows (Linux is neither this nor `mac`).
    pub windows: bool,
    /// The system vault's name in this system's words, untranslated ("your macOS Keychain",
    /// "Windows Credential Manager", …: the "Stored in" helper, `theme::os_word`).
    pub vault: &'static str,
    /// How the last Clear history the current step saw went: Some(keep pinned).
    pub cleared: Option<bool>,
    /// Global shortcuts couldn't be set up in this session (`HotkeysState::error`).
    pub shortcuts_off: bool,
    /// The shortcut opens the full window, not the pop-up (Settings → General).
    pub opens_window: bool,
    /// What choosing an item does outside the tour.
    pub pick: PickResult,
    /// Saving is paused (the real store's Pause).
    pub paused: bool,
    /// The last copy the current step saw (`TourEvent::CopySeen`), for W2's words.
    pub copy: Option<CopyNote>,
    /// Practice mode put copies the person made during the tour into its list (§4.4).
    pub copied_during_tour: bool,
    /// How the item the current step saw being used was used (Copy only, or a paste), for
    /// the words after a practice pick (P4, H2).
    pub picked: Option<How>,
    /// The time a temporary item lasts (Settings → Privacy & secrets), in seconds.
    pub ttl_secs: u32,
    /// What sensitive text becomes when it isn't the default "removed after a time" (spotting
    /// off, never saved, or kept hidden): the welcome's privacy line for it (T1).
    pub privacy_note: Option<String>,
    /// The current step was done for the person by Show me (its success line says so).
    pub shown: bool,
    /// The chosen colour theme brings its own accent (Appearance skips the accent step).
    pub own_accent: bool,
    /// Closing the window keeps ClipCraft running (Settings → General → Window).
    pub keeps_running: bool,
    /// There is a menu-bar / tray icon to click.
    pub has_tray: bool,
    /// The settings this Real tour's own steps could touch that changed since it started, as
    /// the put-back card lists them ("Theme: Forest", §4.5), all of them.
    pub changes: Vec<String>,
}

/// What choosing an item does outside the tour, for the words after a practice pick (W4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickResult {
    /// It is pasted into the app the person was in.
    #[default]
    Pastes,
    /// macOS doesn't let ClipCraft paste yet: it is only copied.
    Blocked,
    /// "Paste automatically" is off: it is only copied.
    Copies,
}

/// A copy the watcher saw during a step (`TourEvent::CopySeen`), as the card words it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyNote {
    pub saved: bool,
    pub recopy: bool,
    pub reason: Option<NotSaved>,
}

impl CopyNote {
    /// The note for `e`, if it is a `CopySeen`.
    pub fn of(e: &TourEvent) -> Option<CopyNote> {
        match *e {
            TourEvent::CopySeen {
                saved,
                recopy,
                reason,
            } => Some(CopyNote {
                saved,
                recopy,
                reason,
            }),
            _ => None,
        }
    }
}

/// A button the card can carry for one state of a step, beside its words (W2's Resume).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAction {
    /// Turn saving back on (the real store's Pause).
    ResumeSaving,
    /// Finish the tour and open Settings → Help (W6's "See all tours").
    OpenHub,
    /// "Put back what I had" (§4.5): restore the settings this tour's steps could touch, as
    /// they were when it started, then finish it.
    PutBack,
}

/// A step's words, already translated.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepCopy {
    pub title: String,
    pub body: String,
    /// The "Try it" line: its text, then the keys as keycaps (§5.4).
    pub try_it: Option<(String, Vec<String>)>,
    /// The success line, once the step is done or shown.
    pub success: Option<String>,
    /// A button for this state of the step (its label, translated), drawn while it waits.
    pub action: Option<(String, CardAction)>,
    /// A secondary button beside the primary once the step is done (W6's "See all tours").
    pub finish: Option<(String, CardAction)>,
    /// What this state of the step points at, in place of the step's own anchors (W2 points at
    /// the saving switch while saving is paused).
    pub anchor: Option<&'static [Anchor]>,
    /// The primary button's words in place of Next / Done ("Keep them" on the put-back card).
    pub primary: Option<String>,
    /// The put-back card's list (§4.5): its title ("You changed 2 settings during this tour.")
    /// and at most four lines ("Theme: Forest").
    pub changes: Option<(String, Vec<String>)>,
}

impl StepCopy {
    pub fn new(title: &str, body: &str) -> Self {
        StepCopy {
            title: title.to_string(),
            body: body.to_string(),
            ..StepCopy::default()
        }
    }

    pub fn try_it(mut self, text: &str, keys: &[String]) -> Self {
        self.try_it = Some((text.to_string(), keys.to_vec()));
        self
    }

    pub fn success(mut self, text: &str) -> Self {
        self.success = Some(text.to_string());
        self
    }

    pub fn action(mut self, label: &str, action: CardAction) -> Self {
        self.action = Some((label.to_string(), action));
        self
    }

    pub fn finish(mut self, label: &str, action: CardAction) -> Self {
        self.finish = Some((label.to_string(), action));
        self
    }

    pub fn anchor(mut self, anchor: &'static [Anchor]) -> Self {
        self.anchor = Some(anchor);
        self
    }

    pub fn primary(mut self, label: &str) -> Self {
        self.primary = Some(label.to_string());
        self
    }

    pub fn changes(mut self, title: &str, lines: Vec<String>) -> Self {
        self.changes = Some((title.to_string(), lines));
        self
    }
}

#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
/// What completes a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wait {
    /// Nothing: a Look step.
    Next,
    /// One kind of event.
    Event(EventMatch),
    /// Any of these events.
    Any(&'static [EventMatch]),
    /// A state rather than an action, checked by the app once per frame while waiting and fed
    /// in as [`Input::Holds`].
    Poll(Condition),
}

impl Wait {
    fn completed_by(self, input: &Input, target: Option<u64>) -> bool {
        match (self, input) {
            (Wait::Event(m), Input::Event(e)) => m.matches(e, target),
            (Wait::Any(ms), Input::Event(e)) => ms.iter().any(|m| m.matches(e, target)),
            (Wait::Poll(c), Input::Holds(h)) => c == *h,
            _ => false,
        }
    }
}

#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
/// The states a step can wait for (§3.5, `Wait::Poll`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Condition {
    /// ClipCraft may paste (`platform::can_paste`, checked at most once a second).
    CanPaste,
    /// The window is narrow: the sidebar is a rail.
    Narrow,
    /// "Clear history?" is open.
    ClearDialogOpen,
}

// ------------------------------------------------------------------ putting settings back (§4.5)

/// One setting a Real tour's steps can touch, for its put-back card (§4.5): one line of the
/// card ("Theme: Forest"), which may stand for several stored fields (`theme` and
/// `color_theme`).
pub struct SettingField {
    /// Its name, translated ("Theme").
    pub label: fn() -> &'static str,
    /// Its value as the card shows it, translated ("Forest").
    pub value: fn(&crate::store::Settings) -> String,
    /// Do its stored fields differ between the two?
    pub changed: fn(&crate::store::Settings, &crate::store::Settings) -> bool,
    /// Copy its stored fields from the second into the first, and nothing else.
    pub restore: fn(&mut crate::store::Settings, &crate::store::Settings),
}

impl std::fmt::Debug for SettingField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SettingField")
            .field(&(self.label)())
            .finish()
    }
}

/// The card's lines for what changed among `fields` since `before`: "Theme: Forest", each with
/// its value now.
pub fn changed_lines(
    fields: &[SettingField],
    before: &crate::store::Settings,
    now: &crate::store::Settings,
) -> Vec<String> {
    fields
        .iter()
        .filter(|f| (f.changed)(before, now))
        .map(|f| format!("{}: {}", (f.label)(), (f.value)(now)))
        .collect()
}

/// "Put back what I had": each of `fields` that changed gets its value from `before` again.
/// Only those fields: a setting the person changed anywhere else in the meantime stays as it
/// is (§4.5). Returns how many were put back.
pub fn put_back(
    fields: &[SettingField],
    before: &crate::store::Settings,
    now: &mut crate::store::Settings,
) -> usize {
    let mut n = 0;
    for f in fields {
        if (f.changed)(before, now) {
            (f.restore)(now, before);
            n += 1;
        }
    }
    n
}

// ------------------------------------------------------------------ events

/// Where an item was used from.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickedFrom {
    Window,
    Popup,
    Tray,
}

/// What kind of thing was used or deleted.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Clip,
    Snippet,
    Secret,
}

/// Why a copy the watcher saw wasn't saved (§4.4), the first that applies.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotSaved {
    Paused,
    IgnoreNext,
    ExcludedApp,
    ShortLived,
    OtherDevice,
    /// An ignore pattern, sensitive text set to "don't record", or "Save text" off.
    Rules,
}

/// Where the hidden window was shown from.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShownFrom {
    Tray,
    Hotkey,
    Other,
}

/// The settings rows a step can wait on (`SettingChanged`). T2's `SettingsRow` anchor uses the
/// same enum.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SettingKey {
    SaveText,
    CodeAutoDetect,
    SortBy,
    // The rows the batch C tours point at and never wait on (T9).
    /// Advanced → "Skip one copy" (Ignore next copy is in the menu-bar / tray menu).
    SkipOneCopy,
    /// Exclude apps: which apps' copies are ignored.
    ExcludedApps,
    /// Exclude apps → "Don't save text like this".
    IgnoreText,
    /// Appearance → Interface size.
    UiScale,
    /// Pop-up → Position.
    PopupPosition,
    /// Pop-up → Show (the preview, search field and footer).
    PopupShow,
    /// General → "Shortcut opens".
    OpenMode,
    /// General → Window: keep running when the window is closed.
    KeepRunning,
    /// Privacy & secrets → Export history….
    ExportHistory,
    /// Privacy & secrets → Screen sharing: hide ClipCraft from screen sharing and recordings.
    HideFromCapture,
    /// Privacy & secrets → Network: the daily update check.
    CheckUpdates,
    /// Advanced → Restore factory settings….
    FactoryReset,
    /// About → "Is everything working?".
    Health,
    /// About → Copy support details.
    SupportDetails,
    /// Types → Confidential copies.
    Confidential,
    /// General → "Copying the same thing".
    Duplicates,
    /// Menu bar / Tray menu → Icon.
    TrayIcon,
    /// Menu bar / Tray menu → Items.
    TrayItems,
    /// Menu bar / Tray menu → the snippet folders in the menu.
    TraySnippets,
}

/// What the app's own action functions report (§3.5). The app pushes them with
/// `tours.observe(…)` at each choke point, whether a key, a click or a menu did it.
#[allow(
    dead_code,
    reason = "T2 emits only `Pinned` and `Unpinned`: the other emitters come with their tours (T4–T9)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TourEvent {
    HotkeyPressed(HotAction),
    FolderHotkey,
    PopupOpened(PopupTab),
    PopupTabChanged(PopupTab),
    PopupClosed,
    Picked {
        from: PickedFrom,
        how: How,
        kind: ItemKind,
    },
    /// The watcher saw a new clipboard content (never ClipCraft's own writes).
    CopySeen {
        saved: bool,
        /// It was already in the history and moved to the top.
        recopy: bool,
        /// Why it wasn't saved, when it wasn't.
        reason: Option<NotSaved>,
    },
    Pinned(u64),
    Unpinned(u64),
    /// The search text changed; `len` is its length in characters.
    SearchTyped {
        len: usize,
    },
    FilterChosen(Filter),
    TabOpened(Tab),
    SectionOpened(Section),
    Selected(u64),
    Revealed(u64),
    MadeTemporary(u64),
    Kept(u64),
    SecretSaved,
    SnippetCreated,
    FolderCreated,
    PlaceholderInserted,
    Deleted(ItemKind),
    Undone,
    Cleared {
        keep_pinned: bool,
    },
    ShownAsCode(u64),
    Formatted(u64),
    MoreMenuOpened,
    PictureRenamed(u64),
    SavingToggled(bool),
    ThemeChosen,
    AccentChosen,
    LanguageChosen,
    SettingChanged(SettingKey),
    HintsShown,
    StripOpened,
    WindowHidden,
    WindowShown(ShownFrom),
    ShortcutRecorded(RecKey),
}

/// Which item an id-carrying event must be about.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IdMatch {
    /// Any item: detection is generous (§3.3).
    Any,
    /// The item the step's setup chose ([`Run::set_target`]). Any item while none is chosen.
    Target,
}

impl IdMatch {
    fn matches(self, id: u64, target: Option<u64>) -> bool {
        match (self, target) {
            (IdMatch::Target, Some(t)) => id == t,
            _ => true,
        }
    }
}

/// What a step waits for: one [`TourEvent`] kind, with optional conditions on what it
/// carries. A `None` accepts any value.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventMatch {
    HotkeyPressed(Option<HotAction>),
    FolderHotkey,
    PopupOpened(Option<PopupTab>),
    PopupTabChanged(Option<PopupTab>),
    PopupClosed,
    Picked {
        how: Option<How>,
        kind: Option<ItemKind>,
    },
    /// A copy that was saved. One that wasn't keeps the step waiting (§7.3, W2).
    CopySaved,
    Pinned(IdMatch),
    Unpinned(IdMatch),
    /// The search has at least this many characters (the waits use 2).
    SearchTyped {
        min_len: usize,
    },
    /// The search was emptied.
    SearchCleared,
    FilterChosen(Option<Filter>),
    TabOpened(Tab),
    SectionOpened(Section),
    Selected(IdMatch),
    Revealed(IdMatch),
    MadeTemporary(IdMatch),
    Kept(IdMatch),
    SecretSaved,
    SnippetCreated,
    FolderCreated,
    PlaceholderInserted,
    Deleted(Option<ItemKind>),
    Undone,
    Cleared,
    ShownAsCode(IdMatch),
    Formatted(IdMatch),
    MoreMenuOpened,
    PictureRenamed(IdMatch),
    SavingToggled,
    ThemeChosen,
    AccentChosen,
    LanguageChosen,
    SettingChanged(SettingKey),
    HintsShown,
    StripOpened,
    WindowHidden,
    WindowShown,
    ShortcutRecorded,
}

/// `want` is None (anything) or equal to `got`.
fn opt<T: PartialEq>(want: Option<T>, got: T) -> bool {
    want.is_none_or(|w| w == got)
}

impl EventMatch {
    /// Does `e` complete a wait for this? `target` is the item the step's setup chose.
    pub fn matches(self, e: &TourEvent, target: Option<u64>) -> bool {
        use EventMatch as M;
        use TourEvent as E;
        match (self, *e) {
            (M::HotkeyPressed(w), E::HotkeyPressed(a)) => opt(w, a),
            (M::PopupOpened(w), E::PopupOpened(t))
            | (M::PopupTabChanged(w), E::PopupTabChanged(t)) => opt(w, t),
            (
                M::Picked { how, kind },
                E::Picked {
                    how: h, kind: k, ..
                },
            ) => opt(how, h) && opt(kind, k),
            (M::CopySaved, E::CopySeen { saved, .. }) => saved,
            (M::SearchTyped { min_len }, E::SearchTyped { len }) => len >= min_len,
            (M::SearchCleared, E::SearchTyped { len }) => len == 0,
            (M::FilterChosen(w), E::FilterChosen(f)) => opt(w, f),
            (M::TabOpened(w), E::TabOpened(t)) => w == t,
            (M::SectionOpened(w), E::SectionOpened(s)) => w == s,
            (M::Deleted(w), E::Deleted(k)) => opt(w, k),
            (M::SettingChanged(w), E::SettingChanged(k)) => w == k,
            (M::Pinned(m), E::Pinned(id))
            | (M::Unpinned(m), E::Unpinned(id))
            | (M::Selected(m), E::Selected(id))
            | (M::Revealed(m), E::Revealed(id))
            | (M::MadeTemporary(m), E::MadeTemporary(id))
            | (M::Kept(m), E::Kept(id))
            | (M::ShownAsCode(m), E::ShownAsCode(id))
            | (M::Formatted(m), E::Formatted(id))
            | (M::PictureRenamed(m), E::PictureRenamed(id)) => m.matches(id, target),
            (M::FolderHotkey, E::FolderHotkey)
            | (M::PopupClosed, E::PopupClosed)
            | (M::SecretSaved, E::SecretSaved)
            | (M::SnippetCreated, E::SnippetCreated)
            | (M::FolderCreated, E::FolderCreated)
            | (M::PlaceholderInserted, E::PlaceholderInserted)
            | (M::Undone, E::Undone)
            | (M::Cleared, E::Cleared { .. })
            | (M::MoreMenuOpened, E::MoreMenuOpened)
            | (M::SavingToggled, E::SavingToggled(_))
            | (M::ThemeChosen, E::ThemeChosen)
            | (M::AccentChosen, E::AccentChosen)
            | (M::LanguageChosen, E::LanguageChosen)
            | (M::HintsShown, E::HintsShown)
            | (M::StripOpened, E::StripOpened)
            | (M::WindowHidden, E::WindowHidden)
            | (M::WindowShown, E::WindowShown(_))
            | (M::ShortcutRecorded, E::ShortcutRecorded(_)) => true,
            _ => false,
        }
    }
}

// ------------------------------------------------------------------ the state machine

/// Where the current step is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// Waiting for the step's action.
    Waiting,
    /// Done by the person (and where every Look step starts).
    Done,
    /// Done for them by Show me.
    Shown,
}

/// What reaches the state machine: the app's events, the card's buttons, and polled states.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    Event(TourEvent),
    /// A [`Condition`] the app found true this frame.
    Holds(Condition),
    Next,
    Back,
    ShowMe,
    SkipStep,
    SkipTour,
    /// × or Esc: ends the tour, keeping the step for Resume.
    Leave,
    /// "Don't show tours again": [`Input::SkipTour`], and offers off (§3.6).
    StopOffers,
}

/// What the app does after a transition.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    None,
    /// Run this step's setup: the run moved to it.
    RunSetup(usize),
    /// Run this step's Show me.
    RunShowMe(usize),
    /// The tour is over: drop the run.
    Finished(Outcome),
    /// The person left at this step: drop the run, which can be resumed there.
    Left {
        step: usize,
    },
}

/// How a finished tour ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// The last step's Next was pressed, whether its steps were done, shown or skipped.
    Done,
    /// "Skip the tour" or "Don't show tours again".
    Skipped,
}

/// A tour being taken. It holds no reference to the catalogue: every call is given the
/// [`Tour`] it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    tour: TourId,
    step: usize,
    phase: Phase,
    /// Bit `i`: the person did step `i` (or read it, for a Look step). Going Back doesn't clear
    /// it: what was done stays done.
    done_steps: u64,
    /// The item the current step points at, chosen by its setup (`IdMatch::Target`).
    target: Option<u64>,
}

impl Run {
    /// Starts `tour` at its first step. The app runs the returned setup.
    pub fn start(tour: &Tour) -> (Run, Effect) {
        Run::at(tour, 0)
    }

    /// Resumes `tour` at the step saved as `step_key`, or at the first step when that step no
    /// longer exists (§8.3).
    pub fn resume(tour: &Tour, step_key: &str) -> (Run, Effect) {
        let i = tour
            .steps
            .iter()
            .position(|s| s.key == step_key)
            .unwrap_or(0);
        Run::at(tour, i)
    }

    fn at(tour: &Tour, step: usize) -> (Run, Effect) {
        let mut run = Run {
            tour: tour.id,
            step: 0,
            phase: Phase::Waiting,
            done_steps: 0,
            target: None,
        };
        let effect = run.go_to(tour, step);
        (run, effect)
    }

    pub fn tour(&self) -> TourId {
        self.tour
    }

    /// The current step's index.
    pub fn step(&self) -> usize {
        self.step
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    #[allow(
        dead_code,
        reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
    )]
    /// Did the person do step `i`?
    pub fn was_done(&self, i: usize) -> bool {
        u32::try_from(i)
            .ok()
            .and_then(|i| 1u64.checked_shl(i))
            .is_some_and(|bit| self.done_steps & bit != 0)
    }

    /// The item the current step points at; set by its setup, cleared on every step change.
    pub fn target(&self) -> Option<u64> {
        self.target
    }

    pub fn set_target(&mut self, id: Option<u64>) {
        self.target = id;
    }

    /// The current step as if its event had come (check pictures, `CLIPCRAFT_TOUR_PHASE=done`,
    /// §9.1). Only a waiting step changes.
    pub fn show_done(&mut self) {
        if self.phase == Phase::Waiting {
            self.phase = Phase::Done;
            self.mark_done(self.step);
        }
    }

    #[allow(
        dead_code,
        reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
    )]
    /// The progress to save for this run: in progress at the current step.
    pub fn progress(&self, tour: &Tour) -> Progress {
        Progress::InProgress {
            step: tour
                .steps
                .get(self.step)
                .map_or_else(String::new, |s| s.key.to_string()),
        }
    }

    /// Moves to step `i` in its starting phase (Look steps start done).
    fn go_to(&mut self, tour: &Tour, i: usize) -> Effect {
        let Some(step) = tour.steps.get(i) else {
            return Effect::Finished(Outcome::Done);
        };
        self.step = i;
        self.target = None;
        self.phase = if step.kind == StepKind::Look {
            self.mark_done(i);
            Phase::Done
        } else {
            Phase::Waiting
        };
        Effect::RunSetup(i)
    }

    fn mark_done(&mut self, i: usize) {
        if let Some(bit) = u32::try_from(i).ok().and_then(|i| 1u64.checked_shl(i)) {
            self.done_steps |= bit;
        }
    }

    /// The transitions of §3.4:
    ///
    /// ```text
    ///              Event matches wait           Next
    ///   Waiting ───────────────────────▶ Done ───────▶ next step's Waiting (RunSetup)
    ///      │  ShowMe (RunShowMe) ───────▶ Shown ──Next─▶   … last step: Finished(Done)
    ///      │  SkipStep ─────────────────────────────────▶ next step's Waiting
    ///      │  Back ──────────────────────────────────────▶ previous step's Waiting (RunSetup)
    ///      │  Leave (×, Esc) ────────────────────────────▶ Left{step}: saved as InProgress
    ///      └  SkipTour ──────────────────────────────────▶ Finished(Skipped)
    /// ```
    ///
    /// Look steps start in Done. An event that doesn't match the wait is ignored, and so is any
    /// event in Done or Shown. Nothing changes without an input: no step moves on by itself.
    pub fn apply(&mut self, tour: &Tour, input: Input) -> Effect {
        let Some(step) = tour.steps.get(self.step) else {
            // A run past the end (a catalogue changed under it): it is over.
            return Effect::Finished(Outcome::Done);
        };
        match input {
            Input::Event(_) | Input::Holds(_) => {
                if self.phase == Phase::Waiting && step.wait.completed_by(&input, self.target) {
                    self.phase = Phase::Done;
                    self.mark_done(self.step);
                }
                Effect::None
            }
            Input::Next => match self.phase {
                Phase::Waiting => Effect::None,
                Phase::Done | Phase::Shown => self.go_to(tour, self.step + 1),
            },
            Input::SkipStep => match self.phase {
                // "Skip this step" is shown only while waiting. On the last step it ends the
                // tour, as Next would.
                Phase::Waiting => self.go_to(tour, self.step + 1),
                Phase::Done | Phase::Shown => Effect::None,
            },
            Input::ShowMe => match (self.phase, step.kind) {
                (Phase::Waiting, StepKind::Do) => {
                    self.phase = Phase::Shown;
                    Effect::RunShowMe(self.step)
                }
                // Only the first half can be done for them: the step keeps waiting.
                (Phase::Waiting, StepKind::RealWorld) => Effect::RunShowMe(self.step),
                _ => Effect::None,
            },
            Input::Back => match self.step.checked_sub(1) {
                Some(prev) => self.go_to(tour, prev),
                None => Effect::None,
            },
            Input::Leave => Effect::Left { step: self.step },
            Input::SkipTour | Input::StopOffers => Effect::Finished(Outcome::Skipped),
        }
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
    /// tours this build doesn't know (a later build's, or [`RETIRED`] ones) are kept as written.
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

#[allow(
    dead_code,
    reason = "the hub (T5) and the offers (T6) read the records; T2 writes them"
)]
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
    pub fn set_progress(&mut self, tour: &Tour, progress: Progress, now: u64) {
        let (offers_ignored, offers_shown) = match self.records.get(tour.key()) {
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
            tour.key().to_string(),
            Slot::Known(TourRecord {
                progress,
                rev: tour.rev,
                at: now,
                offers_ignored,
                offers_shown,
            }),
        );
    }

    /// A run of `tour` started (or started over): in progress at its first step.
    pub fn started(&mut self, tour: &Tour, now: u64) {
        let step = tour
            .steps
            .first()
            .map_or_else(String::new, |s| s.key.to_string());
        self.set_progress(tour, Progress::InProgress { step }, now);
    }

    /// Records what `input` did to a run of `tour`, given the `effect` [`Run::apply`] returned.
    /// True when something changed, so the caller saves (`Store::touch`, on the real store).
    pub fn record_effect(&mut self, tour: &Tour, input: Input, effect: Effect, now: u64) -> bool {
        let progress = match effect {
            Effect::Left { step } => Progress::InProgress {
                step: tour
                    .steps
                    .get(step)
                    .map_or_else(String::new, |s| s.key.to_string()),
            },
            Effect::Finished(Outcome::Done) => Progress::Done,
            Effect::Finished(Outcome::Skipped) => Progress::Skipped,
            Effect::None | Effect::RunSetup(_) | Effect::RunShowMe(_) => return false,
        };
        self.set_progress(tour, progress, now);
        if input == Input::StopOffers {
            self.offers = false;
        }
        true
    }

    /// The `start_rev` in effect: an install that hasn't had it set counts as existing.
    fn start_rev(&self) -> u32 {
        self.start_rev.unwrap_or(CATALOGUE_REV)
    }

    /// Is `tour` New for this person (§8.3): added after they started, and not started yet?
    pub fn is_new(&self, tour: &Tour) -> bool {
        tour.rev > self.start_rev() && self.progress(tour.id) == Progress::NotStarted
    }

    /// Is `tour` still to be announced (the Help dot, §5.7): newer than what was announced,
    /// with offers on?
    pub fn to_announce(&self, tour: &Tour) -> bool {
        self.offers && tour.rev > self.announced_rev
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
    pub fn help_news(&self, tours: &[&Tour], running: Option<TourId>) -> bool {
        tours.iter().any(|t| {
            self.to_announce(t)
                || (Some(t.id) != running
                    && matches!(self.progress(t.id), Progress::InProgress { .. }))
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
    pub fn is_updated(&self, tour: &Tour) -> bool {
        self.record(tour.id).is_some_and(|r| {
            matches!(r.progress, Progress::Done | Progress::Skipped) && tour.rev > r.rev
        })
    }

    /// Is the welcome tour, left unfinished, to be offered once more (§3.8)? As an offer card at
    /// the start of a run of the app ([`OfferRun::welcome_left`]): only on a new install (§8.3:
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
    /// ([`offer_now`])? Offers are on, and:
    /// * the welcome tour: as [`ToursState::offer_welcome_again`] says;
    /// * any other: it has a trigger; it is newer than this install's start (people who used
    ///   ClipCraft before a tour existed are never offered it, Q12); it was never started (a
    ///   Done or Skipped tour is never offered again, even rewritten: the hub shows it as
    ///   Updated); it was shown fewer than [`OFFER_IGNORES`] times (Q7: a card closed without
    ///   an answer, the screen left or the app quit, counts as a Not now); and its record
    ///   isn't one a later build wrote, which this one can't read. The pop-up's offer also
    ///   needs the welcome tour not done (§3.6).
    pub fn may_offer(&self, tour: &Tour) -> bool {
        if !self.offers {
            return false;
        }
        if tour.id == TourId::Welcome {
            return self.offer_welcome_again();
        }
        let Some(trigger) = tour.offer_on else {
            return false;
        };
        let fresh = match self.records.get(tour.key()) {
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
            && tour.rev > start
            // Q12: tours that existed before this install used tours are never offered to
            // it, only announced (New, the Help dot).
            && (start == 0 || tour.rev > PRE_TOURS_REV)
            && (trigger != Trigger::FirstPopup || self.progress(TourId::Welcome) != Progress::Done)
    }

    /// `tour`'s offer card was shown (§3.6). True when that changed something, so the caller
    /// saves (on the real store).
    pub fn offer_shown(&mut self, tour: &Tour, now: u64) -> bool {
        self.count_offer(tour, now, |r| {
            r.offers_shown = r.offers_shown.saturating_add(1);
        })
    }

    /// `tour`'s offer was turned down with Not now or × (§3.6): after [`OFFER_IGNORES`] of
    /// those it is never offered again. True when that changed something.
    pub fn offer_ignored(&mut self, tour: &Tour, now: u64) -> bool {
        self.count_offer(tour, now, |r| {
            r.offers_ignored = r.offers_ignored.saturating_add(1);
        })
    }

    /// Counts an offer in `tour`'s record (a new one, not started, if it has none). A record
    /// this build can't read is left as written: its tour isn't offered here anyway.
    fn count_offer(&mut self, tour: &Tour, now: u64, count: impl FnOnce(&mut TourRecord)) -> bool {
        let slot = self
            .records
            .entry(tour.key().to_string())
            .or_insert_with(|| {
                Slot::Known(TourRecord {
                    rev: tour.rev,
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

#[cfg(test)]
mod tests {
    use super::*;

    const PIN: EventMatch = EventMatch::Pinned(IdMatch::Any);
    const SEARCH: EventMatch = EventMatch::SearchTyped { min_len: 2 };

    /// A test tour with one step of each kind and wait.
    static STEPS: [Step; 5] = [
        Step {
            key: "look",
            kind: StepKind::Look,
            wait: Wait::Next,
            ..Step::BLANK
        },
        Step {
            key: "pin",
            kind: StepKind::Do,
            wait: Wait::Event(PIN),
            ..Step::BLANK
        },
        Step {
            key: "search-or-filter",
            kind: StepKind::Do,
            wait: Wait::Any(&[SEARCH, EventMatch::FilterChosen(Some(Filter::Pinned))]),
            ..Step::BLANK
        },
        Step {
            key: "permission",
            kind: StepKind::RealWorld,
            wait: Wait::Poll(Condition::CanPaste),
            ..Step::BLANK
        },
        Step {
            key: "the-end",
            kind: StepKind::Look,
            wait: Wait::Next,
            ..Step::BLANK
        },
    ];

    static TOUR: Tour = Tour {
        id: TourId::Pins,
        title: || "Pin what you reuse",
        rev: 1,
        sandbox: SandboxKind::Practice,
        offer_on: None,
        steps: &STEPS,
    };

    fn at(step: usize) -> Run {
        let (run, effect) = Run::resume(&TOUR, STEPS[step].key);
        assert_eq!(effect, Effect::RunSetup(step));
        run
    }

    fn pinned() -> Input {
        Input::Event(TourEvent::Pinned(7))
    }

    #[test]
    fn look_steps_start_done_and_next_advances() {
        let (mut run, effect) = Run::start(&TOUR);
        assert_eq!(effect, Effect::RunSetup(0));
        assert_eq!((run.step(), run.phase()), (0, Phase::Done));
        assert!(run.was_done(0), "a Look step counts as read");
        assert_eq!(run.apply(&TOUR, Input::Next), Effect::RunSetup(1));
        assert_eq!((run.step(), run.phase()), (1, Phase::Waiting));
        // Show me and Skip this step are only for a waiting step.
        let mut look = at(4);
        assert_eq!(look.apply(&TOUR, Input::ShowMe), Effect::None);
        assert_eq!(look.apply(&TOUR, Input::SkipStep), Effect::None);
        assert_eq!(look.phase(), Phase::Done);
    }

    #[test]
    fn do_step_waits_for_its_event_and_ignores_others() {
        let mut run = at(2);
        // A pin doesn't complete a search wait, nor does a search too short, nor another filter.
        for e in [
            TourEvent::Pinned(7),
            TourEvent::SearchTyped { len: 1 },
            TourEvent::FilterChosen(Filter::Images),
            TourEvent::PopupClosed,
        ] {
            assert_eq!(run.apply(&TOUR, Input::Event(e)), Effect::None);
            assert_eq!(run.phase(), Phase::Waiting, "{e:?}");
        }
        // Next does nothing while waiting.
        assert_eq!(run.apply(&TOUR, Input::Next), Effect::None);
        assert_eq!((run.step(), run.phase()), (2, Phase::Waiting));
        // Either of its events does.
        run.apply(&TOUR, Input::Event(TourEvent::SearchTyped { len: 2 }));
        assert_eq!(run.phase(), Phase::Done);
        assert!(run.was_done(2));
        let mut other = at(2);
        other.apply(&TOUR, Input::Event(TourEvent::FilterChosen(Filter::Pinned)));
        assert_eq!(other.phase(), Phase::Done);
        // An event in Done changes nothing.
        let before = run.clone();
        run.apply(&TOUR, Input::Event(TourEvent::SearchTyped { len: 9 }));
        run.apply(&TOUR, pinned());
        assert_eq!(run, before);
        // A poll completes only its own condition.
        let mut poll = at(3);
        poll.apply(&TOUR, Input::Holds(Condition::Narrow));
        poll.apply(&TOUR, pinned());
        assert_eq!(poll.phase(), Phase::Waiting);
        poll.apply(&TOUR, Input::Holds(Condition::CanPaste));
        assert_eq!(poll.phase(), Phase::Done);
        // A Look step's Next wait takes no event.
        let mut look = at(0);
        look.apply(&TOUR, pinned());
        assert_eq!((look.step(), look.phase()), (0, Phase::Done));
    }

    #[test]
    fn the_target_narrows_an_id_wait() {
        let m = EventMatch::Selected(IdMatch::Target);
        assert!(
            m.matches(&TourEvent::Selected(3), None),
            "no target: any item"
        );
        assert!(m.matches(&TourEvent::Selected(3), Some(3)));
        assert!(!m.matches(&TourEvent::Selected(4), Some(3)));
        assert!(EventMatch::Selected(IdMatch::Any).matches(&TourEvent::Selected(4), Some(3)));
        // A copy that wasn't saved keeps the step waiting (W2).
        let unsaved = TourEvent::CopySeen {
            saved: false,
            recopy: false,
            reason: Some(NotSaved::Paused),
        };
        assert!(!EventMatch::CopySaved.matches(&unsaved, None));
        let recopied = TourEvent::CopySeen {
            saved: true,
            recopy: true,
            reason: None,
        };
        assert!(EventMatch::CopySaved.matches(&recopied, None));
        assert!(EventMatch::SearchCleared.matches(&TourEvent::SearchTyped { len: 0 }, None));
        assert!(!EventMatch::SearchCleared.matches(&TourEvent::SearchTyped { len: 1 }, None));
        // The setup's target lasts only for its step.
        let mut run = at(1);
        run.set_target(Some(9));
        assert_eq!(run.target(), Some(9));
        run.apply(&TOUR, Input::SkipStep);
        assert_eq!(run.target(), None);
    }

    #[test]
    fn show_me_marks_shown_and_counts_as_finished_for_the_tour() {
        let mut run = at(1);
        assert_eq!(run.apply(&TOUR, Input::ShowMe), Effect::RunShowMe(1));
        assert_eq!(run.phase(), Phase::Shown);
        assert!(!run.was_done(1), "shown, not done by the person");
        // Events after Show me are ignored, and a second Show me does nothing.
        run.apply(&TOUR, pinned());
        assert_eq!(run.phase(), Phase::Shown);
        assert_eq!(run.apply(&TOUR, Input::ShowMe), Effect::None);
        // Next goes on, as after Done.
        assert_eq!(run.apply(&TOUR, Input::Next), Effect::RunSetup(2));
        // A Real-world step's Show me does the first half; the step keeps waiting.
        let mut real = at(3);
        assert_eq!(real.apply(&TOUR, Input::ShowMe), Effect::RunShowMe(3));
        assert_eq!(real.phase(), Phase::Waiting);
        assert_eq!(real.apply(&TOUR, Input::Next), Effect::None);
        real.apply(&TOUR, Input::Holds(Condition::CanPaste));
        assert_eq!(real.phase(), Phase::Done);
    }

    #[test]
    fn skip_step_moves_on_without_done() {
        let mut run = at(1);
        assert_eq!(run.apply(&TOUR, Input::SkipStep), Effect::RunSetup(2));
        assert_eq!((run.step(), run.phase()), (2, Phase::Waiting));
        assert!(!run.was_done(1));
        // Skip this step on a waiting last step ends the tour as done: there is always a way on.
        static LAST: [Step; 1] = [Step {
            key: "only",
            kind: StepKind::Do,
            wait: Wait::Event(PIN),
            ..Step::BLANK
        }];
        let one = Tour {
            steps: &LAST,
            ..TOUR
        };
        let (mut run, _) = Run::start(&one);
        assert_eq!(
            run.apply(&one, Input::SkipStep),
            Effect::Finished(Outcome::Done)
        );
    }

    #[test]
    fn back_reruns_setup_of_the_previous_step() {
        let mut run = at(1);
        run.apply(&TOUR, pinned());
        run.apply(&TOUR, Input::Next);
        assert_eq!(run.step(), 2);
        // Back to a Do step: its setup runs again and it waits again; what was done stays done.
        assert_eq!(run.apply(&TOUR, Input::Back), Effect::RunSetup(1));
        assert_eq!((run.step(), run.phase()), (1, Phase::Waiting));
        assert!(run.was_done(1));
        // Back to a Look step: done, as always.
        assert_eq!(run.apply(&TOUR, Input::Back), Effect::RunSetup(0));
        assert_eq!(run.phase(), Phase::Done);
        // No Back from the first step.
        assert_eq!(run.apply(&TOUR, Input::Back), Effect::None);
        assert_eq!(run.step(), 0);
        // Back works from any phase, even while waiting.
        let mut waiting = at(2);
        assert_eq!(waiting.apply(&TOUR, Input::Back), Effect::RunSetup(1));
    }

    #[test]
    fn leave_saves_the_step_key_and_resume_starts_there() {
        let mut state = ToursState::default();
        let (mut run, _) = Run::start(&TOUR);
        state.started(&TOUR, 100);
        assert_eq!(
            state.progress(TourId::Pins),
            Progress::InProgress {
                step: "look".into()
            }
        );
        run.apply(&TOUR, Input::Next);
        run.apply(&TOUR, Input::SkipStep);
        assert_eq!(
            run.progress(&TOUR),
            Progress::InProgress {
                step: "search-or-filter".into()
            }
        );
        let effect = run.apply(&TOUR, Input::Leave);
        assert_eq!(effect, Effect::Left { step: 2 });
        assert!(state.record_effect(&TOUR, Input::Leave, effect, 200));
        let rec = state.record(TourId::Pins).unwrap();
        assert_eq!(
            rec.progress,
            Progress::InProgress {
                step: "search-or-filter".into()
            }
        );
        assert_eq!((rec.rev, rec.at), (1, 200));
        assert!(state.offers, "leaving keeps offers on");
        // It survives settings.json, and Resume starts at that step, waiting.
        let back: ToursState =
            serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        let Progress::InProgress { step } = back.progress(TourId::Pins) else {
            panic!("not in progress");
        };
        let (run, effect) = Run::resume(&TOUR, &step);
        assert_eq!(effect, Effect::RunSetup(2));
        assert_eq!((run.step(), run.phase()), (2, Phase::Waiting));
    }

    #[test]
    fn resume_with_an_unknown_step_key_starts_at_one() {
        let (run, effect) = Run::resume(&TOUR, "a-step-that-was-removed");
        assert_eq!(effect, Effect::RunSetup(0));
        assert_eq!(run.step(), 0);
        let (run, _) = Run::resume(&TOUR, "");
        assert_eq!(run.step(), 0);
    }

    #[test]
    fn skip_tour_records_skipped() {
        let mut state = ToursState::default();
        let mut run = at(1);
        let effect = run.apply(&TOUR, Input::SkipTour);
        assert_eq!(effect, Effect::Finished(Outcome::Skipped));
        assert!(state.record_effect(&TOUR, Input::SkipTour, effect, 5));
        assert_eq!(state.progress(TourId::Pins), Progress::Skipped);
        assert!(state.offers);
        // Transitions within the tour record nothing.
        let mut run = at(1);
        for input in [Input::Next, Input::ShowMe, Input::Back] {
            let effect = run.apply(&TOUR, input);
            assert!(!state.record_effect(&TOUR, input, effect, 6), "{input:?}");
        }
        assert_eq!(state.record(TourId::Pins).unwrap().at, 5);
    }

    #[test]
    fn dont_show_again_records_skipped_and_turns_offers_off() {
        let mut state = ToursState::default();
        let mut run = at(3);
        let effect = run.apply(&TOUR, Input::StopOffers);
        assert_eq!(effect, Effect::Finished(Outcome::Skipped));
        assert!(state.record_effect(&TOUR, Input::StopOffers, effect, 5));
        assert_eq!(state.progress(TourId::Pins), Progress::Skipped);
        assert!(!state.offers);
    }

    #[test]
    fn the_last_next_records_done_whatever_was_shown_or_skipped() {
        // Every mix of doing, Show me and skipping the three waiting steps.
        let ways = [pinned(), Input::ShowMe, Input::SkipStep];
        for a in ways {
            for b in [
                Input::Event(TourEvent::SearchTyped { len: 4 }),
                Input::ShowMe,
                Input::SkipStep,
            ] {
                for c in [Input::Holds(Condition::CanPaste), Input::SkipStep] {
                    let (mut run, _) = Run::start(&TOUR);
                    run.apply(&TOUR, Input::Next);
                    for input in [a, b, c] {
                        let step = run.step();
                        run.apply(&TOUR, input);
                        if run.step() == step {
                            run.apply(&TOUR, Input::Next);
                        }
                    }
                    assert_eq!(run.step(), 4, "{a:?} {b:?} {c:?}");
                    let effect = run.apply(&TOUR, Input::Next);
                    assert_eq!(effect, Effect::Finished(Outcome::Done), "{a:?} {b:?} {c:?}");
                    let mut state = ToursState::default();
                    assert!(state.record_effect(&TOUR, Input::Next, effect, 9));
                    assert_eq!(state.progress(TourId::Pins), Progress::Done);
                }
            }
        }
    }

    /// No time pressure (§6.5): the run has no clock, so frames in which nothing the step waits
    /// for happens (here 10,000 of them, each with an event of another kind, a condition that
    /// isn't waited for, or nothing at all) leave every step exactly as it was.
    #[test]
    fn no_step_advances_without_input() {
        for step in 0..STEPS.len() {
            let mut run = at(step);
            let before = run.clone();
            for frame in 0..10_000u32 {
                let unrelated = match frame % 3 {
                    0 => Some(Input::Event(TourEvent::PopupClosed)),
                    1 => Some(Input::Holds(Condition::ClearDialogOpen)),
                    _ => None,
                };
                if let Some(input) = unrelated {
                    assert_eq!(run.apply(&TOUR, input), Effect::None);
                }
            }
            assert_eq!(run, before, "step {step}");
        }
    }

    #[test]
    fn tour_ids_and_keys_are_stable() {
        // Stored in settings.json: renaming one loses saved progress. Add the old key to
        // RETIRED and pick a new one, or keep the key.
        let keys: Vec<&str> = TourId::ALL.iter().map(|t| t.key()).collect();
        assert_eq!(
            keys,
            [
                "welcome",
                "popup",
                "history",
                "search",
                "pins",
                "temporary",
                "secrets",
                "snippets",
                "delete",
                "detail",
                "pictures",
                "privacy",
                "appearance",
                "shortcuts",
                "tray",
                "import-export",
                "popup-options",
                "updates",
                "health",
                "reset",
                "start-fresh",
                "types",
                "order",
                "menu",
            ]
        );
        for t in TourId::ALL {
            assert_eq!(TourId::from_key(t.key()), Some(t));
            assert!(
                !RETIRED.contains(&t.key()),
                "{t:?}: a retired key is never reused"
            );
        }
        assert_eq!(TourId::from_key("sync"), None);
        // A run's done steps are a 64-bit set; a step past that only isn't remembered.
        let run = at(0);
        assert!(!run.was_done(64) && !run.was_done(usize::MAX));
    }

    /// §8.3's example, as a table: a later release adds a "Sync" tour one revision above
    /// today's catalogue (played here by `secrets`, so the example needs no tour this build
    /// lacks), over an old tour of revision 1.
    #[test]
    fn new_and_announced_follow_the_revisions() {
        let old = Tour {
            id: TourId::Pins,
            rev: 1,
            ..TOUR
        };
        let sync = Tour {
            id: TourId::Secrets,
            rev: CATALOGUE_REV + 1,
            ..TOUR
        };
        let state = |start_rev, announced_rev| ToursState {
            start_rev: Some(start_rev),
            announced_rev,
            ..ToursState::default()
        };
        // (who, state, old tour new?, Sync new?, old announced?, Sync announced?)
        let table = [
            (
                "installed at 0.7, hub opened",
                state(0, 1),
                true,
                true,
                false,
                true,
            ),
            (
                "upgraded into tours at 0.7, hub opened",
                state(1, 1),
                false,
                true,
                false,
                true,
            ),
            (
                "upgraded into tours at 0.7, hub never opened",
                state(1, 0),
                false,
                true,
                true,
                true,
            ),
            ("a new 0.8 install", state(0, 0), true, true, true, true),
            (
                "not set yet: counts as existing",
                ToursState::default(),
                false,
                true,
                true,
                true,
            ),
        ];
        for (who, mut s, old_new, sync_new, old_ann, sync_ann) in table {
            assert_eq!(s.is_new(&old), old_new, "{who}: old tour new");
            assert_eq!(s.is_new(&sync), sync_new, "{who}: Sync new");
            assert_eq!(s.to_announce(&old), old_ann, "{who}: old tour announced");
            assert_eq!(s.to_announce(&sync), sync_ann, "{who}: Sync announced");
            // The Help dot shows once: opening the hub announces everything.
            s.mark_announced(CATALOGUE_REV + 1);
            assert!(!s.to_announce(&old) && !s.to_announce(&sync), "{who}");
            assert_eq!(s.is_new(&sync), sync_new, "{who}: still New until started");
            s.mark_announced(1);
            assert_eq!(s.announced_rev, CATALOGUE_REV + 1, "{who}: never goes back");
            // Starting it ends New. Offers off: nothing is announced.
            s.started(&sync, 1);
            assert!(!s.is_new(&sync), "{who}");
            s.offers = false;
            s.announced_rev = 0;
            assert!(!s.to_announce(&sync), "{who}: offers off");
        }
        // Old tours are never replayed: a rewritten Done tour isn't New, but shows Updated.
        let mut s = state(0, 2);
        s.set_progress(&old, Progress::Done, 1);
        let rewritten = Tour { rev: 2, ..old };
        assert!(!s.is_new(&rewritten));
        assert!(s.is_updated(&rewritten));
        assert!(!s.is_updated(&old));
        s.set_progress(&old, Progress::InProgress { step: "pin".into() }, 2);
        assert!(
            !s.is_updated(&rewritten),
            "only Done or Skipped shows Updated"
        );
    }

    /// The same example for the offers (§8.3): Sync is offered to everyone the first time
    /// its screen opens, the 0.7 tours only to those who installed with tours (Q12), and a
    /// rewritten tour that was finished never again.
    #[test]
    fn new_tours_are_offered_and_old_ones_are_not_replayed() {
        let old = Tour {
            id: TourId::Pins,
            rev: 1,
            offer_on: Some(Trigger::TabOpened(Tab::History)),
            ..TOUR
        };
        let sync = Tour {
            id: TourId::Secrets,
            rev: CATALOGUE_REV + 1,
            offer_on: Some(Trigger::TabOpened(Tab::Secrets)),
            ..TOUR
        };
        let state = |start_rev| ToursState {
            start_rev: Some(start_rev),
            ..ToursState::default()
        };
        for (who, s, old_offered) in [
            ("installed at 0.7", state(0), true),
            ("upgraded into tours at 0.7", state(1), false),
            ("a new 0.8 install", state(0), true),
            (
                "not set yet: counts as existing",
                ToursState::default(),
                false,
            ),
        ] {
            assert_eq!(s.may_offer(&old), old_offered, "{who}: old tour");
            assert!(s.may_offer(&sync), "{who}: Sync");
        }
        let mut s = state(0);
        for p in [Progress::Done, Progress::Skipped] {
            s.set_progress(&old, p, 1);
            assert!(
                !s.may_offer(&Tour { rev: 2, ..old }),
                "rewritten: never replayed"
            );
        }
    }

    /// §9.2 `offers_follow_the_rules` (§3.6, Q7, Q12): an offer is off when offers are off,
    /// once the tour started, after two Not nows, a second time in one run, while the app
    /// isn't quiet (a dialog open), and for a tour at or below `start_rev`. The welcome tour,
    /// left unfinished, is offered once more, once.
    #[test]
    fn offers_follow_the_rules() {
        static SECRETS: Tour = Tour {
            id: TourId::Secrets,
            offer_on: Some(Trigger::TabOpened(Tab::Secrets)),
            ..TOUR
        };
        static SNIPPETS: Tour = Tour {
            id: TourId::Snippets,
            offer_on: Some(Trigger::TabOpened(Tab::Snippets)),
            ..TOUR
        };
        static POPUP: Tour = Tour {
            id: TourId::Popup,
            offer_on: Some(Trigger::FirstPopup),
            ..TOUR
        };
        static TRAY: Tour = Tour {
            id: TourId::Tray,
            offer_on: Some(Trigger::FirstClose),
            ..TOUR
        };
        static START_FRESH: Tour = Tour {
            id: TourId::StartFresh,
            offer_on: Some(Trigger::Unreadable),
            ..TOUR
        };
        static WELCOME: Tour = Tour {
            id: TourId::Welcome,
            ..TOUR
        };
        let tours: [&'static Tour; 6] =
            [&WELCOME, &POPUP, &SECRETS, &SNIPPETS, &TRAY, &START_FRESH];
        let secrets = [Trigger::TabOpened(Tab::Secrets)];
        let fresh = || ToursState {
            start_rev: Some(0),
            ..ToursState::default()
        };
        let run = OfferRun::default();
        let offer = |s: &ToursState, run: OfferRun, seen: &[Trigger], quiet: bool| {
            offer_now(s, run, &tours, seen, quiet).map(|t| t.id)
        };

        // A new install, the Secrets screen opened: Secrets is offered.
        let mut s = fresh();
        assert_eq!(offer(&s, run, &secrets, true), Some(TourId::Secrets));
        // Only what was seen: nothing on History, and never a trigger that isn't a card.
        assert_eq!(
            offer(&s, run, &[Trigger::TabOpened(Tab::History)], true),
            None
        );
        assert_eq!(
            offer(&s, run, &[Trigger::FirstClose, Trigger::Unreadable], true),
            None
        );
        // Not while the app isn't quiet (a dialog, a menu, a running tour).
        assert_eq!(offer(&s, run, &secrets, false), None);
        // At most one per run: a second trigger waits for the next run.
        let shown = OfferRun { shown: true, ..run };
        assert_eq!(
            offer(&s, shown, &[Trigger::TabOpened(Tab::Snippets)], true),
            None
        );
        assert_eq!(
            offer(&s, run, &[Trigger::TabOpened(Tab::Snippets)], true),
            Some(TourId::Snippets),
            "next run"
        );
        // Several at once: the first in rank order.
        assert_eq!(
            offer(
                &s,
                run,
                &[Trigger::TabOpened(Tab::Snippets), secrets[0]],
                true
            ),
            Some(TourId::Secrets)
        );
        // Offers off: none.
        s.offers = false;
        assert_eq!(offer(&s, run, &secrets, true), None);
        s.offers = true;
        // Two Not nows (or ×) and that tour is never offered again; another still is.
        assert!(s.offer_ignored(&SECRETS, 5));
        assert!(s.may_offer(&SECRETS), "one Not now");
        assert!(s.offer_shown(&SECRETS, 6));
        assert!(
            s.may_offer(&SECRETS),
            "that Not now was on this card: still one"
        );
        assert!(s.offer_ignored(&SECRETS, 7));
        assert!(!s.may_offer(&SECRETS), "two Not nows");
        assert_eq!(offer(&s, run, &secrets, true), None);
        assert!(s.may_offer(&SNIPPETS));
        let r = s.record(TourId::Secrets).unwrap();
        assert_eq!(
            (r.offers_ignored, r.offers_shown, r.progress.clone()),
            (2, 1, Progress::NotStarted)
        );
        // A card closed without an answer (the screen left, the app quit) counts as a Not
        // now: shown twice and never started, it is never offered again.
        let mut s = fresh();
        assert!(s.offer_shown(&SNIPPETS, 1));
        assert!(s.may_offer(&SNIPPETS), "shown once, unanswered");
        assert!(s.offer_shown(&SNIPPETS, 2));
        assert!(!s.may_offer(&SNIPPETS), "shown twice, unanswered");
        // One unanswered, then one Not now: two as well.
        let mut s = fresh();
        s.offer_shown(&SNIPPETS, 1);
        s.offer_shown(&SNIPPETS, 2);
        s.offer_ignored(&SNIPPETS, 2);
        assert!(!s.may_offer(&SNIPPETS));
        // Started (from the offer, the hub or anywhere): no more offers, whatever it came to.
        for p in [
            Progress::InProgress { step: "pin".into() },
            Progress::Done,
            Progress::Skipped,
        ] {
            let mut s = fresh();
            s.set_progress(&SNIPPETS, p.clone(), 1);
            assert!(!s.may_offer(&SNIPPETS), "{p:?}");
        }
        // Starting keeps the counts.
        let mut s = fresh();
        s.offer_ignored(&SNIPPETS, 1);
        s.started(&SNIPPETS, 2);
        assert_eq!(s.record(TourId::Snippets).unwrap().offers_ignored, 1);
        // Q12: an install from before tours (start_rev = CATALOGUE_REV) gets no offer for a
        // tour at or below it; nor does one whose start isn't set yet.
        for s in [
            ToursState {
                start_rev: Some(1),
                ..ToursState::default()
            },
            ToursState::default(),
        ] {
            assert_eq!(offer(&s, run, &secrets, true), None);
        }
        // A record a later build wrote, which this one can't read, isn't guessed at, nor
        // written over by an offer.
        let mut s = fresh();
        let raw = serde_json::json!({ "progress": { "state": "from-the-future" } });
        s.records.insert("secrets".into(), Slot::Raw(raw.clone()));
        assert!(!s.may_offer(&SECRETS));
        assert!(!s.offer_ignored(&SECRETS, 1) && !s.offer_shown(&SECRETS, 1));
        assert_eq!(s.records["secrets"], Slot::Raw(raw));
        // The pop-up's offer: only while the welcome tour isn't done.
        let mut s = fresh();
        assert_eq!(
            offer(&s, run, &[Trigger::FirstPopup], true),
            Some(TourId::Popup)
        );
        s.set_progress(&WELCOME, Progress::Done, 1);
        assert_eq!(offer(&s, run, &[Trigger::FirstPopup], true), None);
        // The first close and an unreadable history aren't cards, but may be offered.
        let s = fresh();
        assert!(s.may_offer(&TRAY) && s.may_offer(&START_FRESH));
        assert!(!s.may_offer(&TOUR), "no trigger, no offer");

        // The welcome tour: offered once more, at the start of the run after it was left
        // unfinished, whatever screen is open; once shown, answered or not, never again.
        let mut s = fresh();
        let left = OfferRun {
            welcome_left: true,
            ..run
        };
        assert_eq!(
            offer(&s, left, &[], true),
            None,
            "not started: nothing to finish"
        );
        s.started(&WELCOME, 1);
        assert!(s.offer_welcome_again());
        assert_eq!(
            offer(&s, run, &[], true),
            None,
            "not in the run it was left in"
        );
        assert_eq!(offer(&s, left, &[], true), Some(TourId::Welcome));
        assert_eq!(
            offer(&s, left, &secrets, true),
            Some(TourId::Welcome),
            "before the screen's own offer"
        );
        assert!(s.offer_shown(&WELCOME, 2));
        assert!(!s.offer_welcome_again(), "shown once: never a third time");
        assert_eq!(offer(&s, left, &[], true), None);
        assert_eq!(
            offer(&s, left, &secrets, true),
            Some(TourId::Secrets),
            "the welcome done with, the screen's offer comes"
        );
        // Resumed from that offer and left again: still not offered again.
        s.set_progress(&WELCOME, Progress::InProgress { step: "pin".into() }, 3);
        assert!(!s.offer_welcome_again());
        // Only on a new install, and with offers on.
        let mut existing = ToursState {
            start_rev: Some(1),
            ..ToursState::default()
        };
        existing.started(&WELCOME, 1);
        assert!(!existing.offer_welcome_again());
        let mut off = fresh();
        off.started(&WELCOME, 1);
        off.offers = false;
        assert!(!off.offer_welcome_again());
    }

    #[test]
    fn restore_factory_settings_keeps_progress_unless_everything() {
        let mut s = ToursState {
            start_rev: Some(1),
            announced_rev: 1,
            offers: false,
            ..ToursState::default()
        };
        s.set_progress(&TOUR, Progress::Done, 3);
        assert_eq!(s.clone().after_reset(false), s);
        let everything = s.after_reset(true);
        assert_eq!(
            everything,
            ToursState {
                start_rev: Some(0),
                ..ToursState::default()
            }
        );
    }

    // ---------------------------------------------------------------- persistence

    use crate::store::{Settings, Store};

    /// A settings.json as ClipCraft 0.6.2 wrote it (the release before tours; `Settings` was
    /// the same through 0.6.4), with some settings changed from their defaults.
    const SETTINGS_0_6_2: &str = include_str!("testdata/settings-0.6.2.json");

    /// The settings of `SETTINGS_0_6_2` that differ from the defaults, all intact.
    fn assert_0_6_2_settings(s: &Settings) {
        assert_eq!(s.max_history, 321);
        assert_eq!(s.hotkey_history, "Alt+Shift+H");
        assert_eq!(s.color_theme, crate::theme::ColorTheme::Forest);
        assert_eq!(s.accent, crate::theme::Accent::Rose);
        assert_eq!(s.sort_by, crate::store::SortBy::MostUsed);
        assert_eq!(s.ignore_patterns, ["^\\d{6}$"]);
        assert!(s.close_hint_shown);
        assert!(!s.check_updates);
    }

    /// `SETTINGS_0_6_2` with its `tours` set to `tours` (a JSON value).
    fn with_tours(tours: &str) -> String {
        let mut v: serde_json::Value = serde_json::from_str(SETTINGS_0_6_2).unwrap();
        v["tours"] = serde_json::from_str(tours).unwrap();
        v.to_string()
    }

    fn read(json: &str) -> Settings {
        Settings::from_file(json.as_bytes()).expect("the settings file loads")
    }

    #[test]
    fn a_0_6_2_settings_file_loads_with_default_tours() {
        assert!(!SETTINGS_0_6_2.contains("tours"));
        let s = read(SETTINGS_0_6_2);
        assert_0_6_2_settings(&s);
        assert_eq!(s.tours, ToursState::default());
        assert!(s.tours.offers);
        // And through Store::load_from, which also sets start_rev (below).
        let dir = crate::store::tests::test_dir("tours-0.6.2");
        std::fs::write(dir.join("settings.json"), SETTINGS_0_6_2).unwrap();
        let store = Store::load_from(Some(dir.clone()));
        assert!(store.unreadable.is_empty(), "{:?}", store.unreadable);
        assert_0_6_2_settings(&store.settings);
        assert!(store.settings.tours.records.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn start_rev_is_zero_for_new_installs_and_current_for_existing() {
        // A new install: no settings.json.
        let fresh = crate::store::tests::test_dir("tours-start-new");
        let mut s = Store::load_from(Some(fresh.clone()));
        assert!(s.first_run);
        assert_eq!(s.settings.tours.start_rev, Some(0));
        assert!(s.dirty, "set once, then saved");
        s.save().unwrap();
        // An install that existed before tours.
        let existing = crate::store::tests::test_dir("tours-start-existing");
        std::fs::write(existing.join("settings.json"), SETTINGS_0_6_2).unwrap();
        let mut e = Store::load_from(Some(existing.clone()));
        assert!(!e.first_run);
        assert_eq!(e.settings.tours.start_rev, Some(CATALOGUE_REV));
        assert!(e.dirty);
        e.save().unwrap();
        // Set once: the next start reads it back and changes nothing.
        for (dir, want) in [(&fresh, 0), (&existing, CATALOGUE_REV)] {
            let again = Store::load_from(Some(dir.clone()));
            assert_eq!(again.settings.tours.start_rev, Some(want));
            assert!(!again.dirty, "nothing to save at the next start");
        }
        let _ = std::fs::remove_dir_all(&fresh);
        let _ = std::fs::remove_dir_all(&existing);
    }

    #[test]
    fn a_tours_value_that_is_not_an_object_loads_as_default_and_keeps_every_other_setting() {
        for bad in [r#""done""#, "42", "true", "null", "[1, 2]"] {
            let s = read(&with_tours(bad));
            assert_0_6_2_settings(&s);
            assert_eq!(s.tours, ToursState::default(), "{bad}");
        }
        // A "future" tours value: fields this build doesn't know are ignored, the rest read.
        let future = with_tours(
            r#"{"offers": false, "start_rev": 3, "announced_rev": 4, "sync_hint": {"x": 1},
                "records": {"welcome": {"progress": {"state": "done"}, "rev": 3}}}"#,
        );
        let s = read(&future);
        assert_0_6_2_settings(&s);
        assert!(!s.tours.offers);
        assert_eq!((s.tours.start_rev, s.tours.announced_rev), (Some(3), 4));
        assert_eq!(s.tours.progress(TourId::Welcome), Progress::Done);
    }

    #[test]
    fn a_bad_offers_value_keeps_the_records() {
        let s = read(&with_tours(
            r#"{"offers": "sometimes", "start_rev": "one", "announced_rev": -1,
                "records": {"pins": {"progress": {"state": "skipped"}, "rev": 1, "at": 9},
                            "delete": [{"state": "done"}, 1, 2, 0], "detail": "done"}}"#,
        ));
        // Records that aren't objects are kept as written, never guessed at.
        assert!(matches!(s.tours.records["delete"], Slot::Raw(_)));
        assert!(matches!(s.tours.records["detail"], Slot::Raw(_)));
        assert_0_6_2_settings(&s);
        assert!(s.tours.offers, "a bad value is the field's default: on");
        assert_eq!(s.tours.start_rev, None);
        assert_eq!(s.tours.announced_rev, 0);
        assert_eq!(s.tours.progress(TourId::Pins), Progress::Skipped);
        assert_eq!(s.tours.record(TourId::Pins).unwrap().at, 9);
        // `records` itself not an object: only the records are lost.
        let s = read(&with_tours(r#"{"offers": false, "records": "all done"}"#));
        assert!(!s.tours.offers);
        assert!(s.tours.records.is_empty());
    }

    #[test]
    fn one_unreadable_record_keeps_the_others_and_is_written_back_unchanged() {
        let future = r#"{"progress": {"state": "from-the-future"}, "rev": 7, "stars": [1, 2]}"#;
        let tours = format!(
            r#"{{"offers": true, "start_rev": 0, "announced_rev": 1, "records": {{
                "welcome": {{"progress": {{"state": "done"}}, "rev": 1, "at": 1795552620, "offers_ignored": 0}},
                "popup": {{"progress": {{"state": "in-progress", "step": "type-to-find"}}, "rev": 1, "at": 1795552700}},
                "secrets": {future}
            }}}}"#
        );
        let dir = crate::store::tests::test_dir("tours-unreadable-record");
        std::fs::write(dir.join("settings.json"), with_tours(&tours)).unwrap();
        let mut store = Store::load_from(Some(dir.clone()));
        assert!(store.unreadable.is_empty(), "{:?}", store.unreadable);
        assert_0_6_2_settings(&store.settings);
        let t = &store.settings.tours;
        assert_eq!(t.progress(TourId::Welcome), Progress::Done);
        assert_eq!(
            t.progress(TourId::Popup),
            Progress::InProgress {
                step: "type-to-find".into()
            }
        );
        assert!(matches!(t.records["secrets"], Slot::Raw(_)));
        assert_eq!(
            t.progress(TourId::Secrets),
            Progress::NotStarted,
            "reads as not started"
        );
        // Saved (another setting changed), the record is in the file exactly as written.
        store.settings.max_history = 400;
        store.touch();
        store.save().unwrap();
        let file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
        let want: serde_json::Value = serde_json::from_str(future).unwrap();
        assert_eq!(file["tours"]["records"]["secrets"], want);
        assert_eq!(file["max_history"], 400);
        assert_eq!(
            file["tours"]["records"]["welcome"]["progress"]["state"],
            "done"
        );
        // Only the person's own start replaces it, keeping nothing it can't read.
        let mut t = store.settings.tours.clone();
        let secrets = Tour {
            id: TourId::Secrets,
            ..TOUR
        };
        t.started(&secrets, 10);
        assert!(matches!(t.records["secrets"], Slot::Known(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn records_for_unknown_tours_survive_a_save() {
        let sync = r#"{"progress": {"state": "done"}, "rev": 2, "at": 5, "offers_ignored": 1}"#;
        let retired = r#"{"progress": {"state": "in-progress", "step": "s"}, "rev": 1, "at": 4, "offers_ignored": 0}"#;
        let dir = crate::store::tests::test_dir("tours-unknown-tours");
        std::fs::write(
            dir.join("settings.json"),
            with_tours(&format!(
                r#"{{"records": {{"sync": {sync}, "old-tour": {retired}}}}}"#
            )),
        )
        .unwrap();
        let mut store = Store::load_from(Some(dir.clone()));
        assert_eq!(store.settings.tours.records.len(), 2);
        store.touch();
        store.save().unwrap();
        let again = Store::load_from(Some(dir.clone()));
        assert_eq!(again.settings.tours, store.settings.tours);
        let file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
        for (key, want) in [("sync", sync), ("old-tour", retired)] {
            let want: serde_json::Value = serde_json::from_str(want).unwrap();
            assert_eq!(file["tours"]["records"][key], want, "{key}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
