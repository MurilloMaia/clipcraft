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
//! It is wired in through [`ToursState`] (in `clipcraft-model`), the `tours` field of [`crate::store::Settings`] (with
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

// The ids of the catalogue and the progress kept in `settings.json` are plain data, in
// `clipcraft-model` (`tours`), which reads a tour through `TourMeta` (implemented below).
pub use clipcraft_model::tours::{
    CATALOGUE_REV, OfferTrigger, Progress, Slot, TourId, TourMeta, ToursState, start_rev_for,
};
#[cfg(test)]
pub use clipcraft_model::tours::{PRE_TOURS_REV, TourRecord};

/// Keys of tours that were removed (§8.3). Their records stay in the file and are ignored, and
/// a key here is never used again for a different tour.
#[allow(
    dead_code,
    reason = "used by the tours, offers and hub of T4–T9 (docs/specs/tours.md §10)"
)]
pub const RETIRED: &[&str] = &[];

// ------------------------------------------------------------------ the catalogue's types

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
    /// History shows files copied in a file manager.
    FirstFiles,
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
    /// Exclusions → "Skip one copy" (Ignore next copy is in the menu-bar / tray menu).
    SkipOneCopy,
    /// Exclusions: which apps' copies are ignored.
    ExcludedApps,
    /// Privacy & secrets → Text rules (the "Don't save" rules, once Exclusions → "Don't save text
    /// like this", #367).
    TextRules,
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
    /// Backup & data → Export history….
    ExportHistory,
    /// Privacy & secrets → Screen sharing: hide ClipCraft from screen sharing and recordings.
    HideFromCapture,
    /// About → Updates: the daily update check.
    CheckUpdates,
    /// Backup & data → Restore factory settings….
    FactoryReset,
    /// About → "Is everything working?".
    Health,
    /// About → Copy support details.
    SupportDetails,
    /// Privacy & secrets → Confidential copies.
    Confidential,
    /// History & clearing → "Copying the same thing".
    Duplicates,
    /// Menu bar / Tray menu → Icon.
    TrayIcon,
    /// Menu bar / Tray menu → Items.
    TrayItems,
    /// Menu bar / Tray menu → the snippet folders in the menu.
    TraySnippets,
    // The rows the `backups`, `import-export` and `ai-tools` tours point at (catalogue rev 3).
    /// Backup & data → Back up now.
    BackUpNow,
    /// Backup & data → Automatic backups.
    AutoBackups,
    /// Backup & data → Restore from a backup….
    RestoreBackup,
    /// Backup & data → Import from another app….
    ImportFromApp,
    /// Backup & data → Storage.
    Storage,
    /// AI tools → "Allow AI tools".
    AllowAiTools,
    /// AI tools → Connect an AI tool.
    AiConnect,
    /// AI tools → What stays private.
    AiPrivate,
    /// AI tools → Paired tools.
    AiPaired,
    /// AI tools → Activity.
    AiActivity,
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

impl TourMeta for Tour {
    fn id(&self) -> TourId {
        self.id
    }

    fn rev(&self) -> u32 {
        self.rev
    }

    fn step_key(&self, step: usize) -> Option<&str> {
        self.steps.get(step).map(|s| s.key)
    }

    fn offer_trigger(&self) -> Option<OfferTrigger> {
        self.offer_on.map(|t| {
            if t == Trigger::FirstPopup {
                OfferTrigger::FirstPopup
            } else {
                OfferTrigger::Other
            }
        })
    }
}

/// Records what `input` did to a run of `tour` in `state`, given the `effect` [`Run::apply`]
/// returned. True when something changed, so the caller saves (`Store::touch`, on the real
/// store).
pub fn record_effect(
    state: &mut ToursState,
    tour: &Tour,
    input: Input,
    effect: Effect,
    now: u64,
) -> bool {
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
    state.set_progress(tour, progress, now);
    if input == Input::StopOffers {
        state.offers = false;
    }
    true
}

#[cfg(test)]
mod tests;
