//! Tours on screen (docs/specs/tours.md §5, §6): the anchor registry, the card's placement, the
//! dim and the ring, the coach-mark card, its keys, and what a screen reader hears.
//!
//! The state machine is `tours.rs`; this module turns the person's clicks and keys into its
//! [`Input`]s and runs the [`Effect`]s it returns. [`ToursUi`] is the `tours` field of
//! [`ShelfApp`]. Each frame [`ShelfApp::tour_logic`] runs before the screens draw (it takes the
//! tour's keys first), and [`ShelfApp::tour_overlay`] draws last:
//!
//! * the dim, painted on `Order::Middle`: above the panels, below every menu, pop-over and
//!   dialog, which show undimmed (§5.1). It takes no clicks;
//! * the ring, on the dim's own layer for an anchor in the panels (with a hole cut in the dim),
//!   or on `Order::Tooltip` for an anchor inside a menu or a dialog;
//! * the card, an area on `Order::Tooltip`, so its buttons work above a modal dialog.
//!
//! When no tour runs, [`register`] returns after one read, and nothing is drawn.

use crate::app::{ShelfApp, Tab};
use crate::history_ui::Filter;
use crate::hotkeys::HotAction;
use crate::icons::Icon;
use crate::settings_ui::Section;
use crate::sync::LockExt;
use crate::theme::{self as th, Step as Type, Weight, tok};
use crate::tours::{
    self, CardAction, Condition, CopyNote, Effect, EventMatch, IdMatch, Input, Phase, PickResult,
    Run, SandboxKind, SettingKey, StepCopy, StepKind, Tour, TourEvent, TourId, Wait,
};
use crate::widgets::{self as w, Kind};
use eframe::egui::{self, Color32, Id, LayerId, Order, Pos2, Rect, Response, Vec2, pos2, vec2};

// ------------------------------------------------------------------ anchors (§5.2)

/// Stands for "the item this step's setup chose" in a row anchor (`HistoryRow(TARGET)`); the
/// overlay puts the run's target in its place.
pub const TARGET: u64 = u64::MAX;

/// What a step can point at. Anchoring is by this enum, never by egui's automatic ids, which
/// change with the layout: a widget names itself with `.tour_anchor(Anchor::…)`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[allow(
    dead_code,
    reason = "the fixed list of §5.2: the tours of T4 and T7–T9 register and use the rest"
)]
pub enum Anchor {
    // shell
    SidebarTab(Tab),
    SidebarFilter(Filter),
    SidebarSection(Section),
    SavingSwitch,
    StatusHotkey,
    StatusKeysButton,
    StatusHelpButton,
    NarrowFilterButton,
    // history
    HistorySearch,
    HistoryList,
    HistoryRow(u64),
    RowPin(u64),
    RowBin(u64),
    DetailPaste,
    DetailCopyOnly,
    DetailPin,
    DetailMore,
    DetailBin,
    DetailContent,
    DetailMeta,
    DetailCountdown,
    DetailReveal,
    DetailKeep,
    DetailSaveToSecrets,
    DetailLangMenu,
    DetailFormat,
    PictureName,
    /// A Files item's own actions: Reveal, Copy path and Check files.
    DetailFiles,
    Banner,
    // pop-up
    PopupSearch,
    PopupList,
    PopupRow(usize),
    PopupTabs,
    PopupPreviewToggle,
    PopupFooter,
    // snippets, secrets
    SnippetsNewFolder,
    SnippetsNew,
    SnippetEditorText,
    SnippetInsert,
    SnippetShortcut,
    FolderMenu,
    SecretsNew,
    SecretsList,
    SecretValue,
    SecretShow,
    SecretStoredIn,
    // settings
    SettingsRow(SettingKey),
    ThemeGrid,
    AccentRow,
    LanguageSegment,
    ShortcutField(HotAction),
    // dialogs
    ClearDialogKeepPinned,
    ClearDialogEverything,
    UndoToast,
    // T9: the Start fresh banner's own button ("Start fresh…"), which the `start-fresh` tour
    // points at and never presses.
    BannerAction,
}

impl Anchor {
    /// This anchor with [`TARGET`] replaced by the item the step chose.
    pub(crate) fn resolve(self, target: Option<u64>) -> Anchor {
        let t = |id: u64| {
            if id == TARGET {
                target.unwrap_or(id)
            } else {
                id
            }
        };
        match self {
            Anchor::HistoryRow(id) => Anchor::HistoryRow(t(id)),
            Anchor::RowPin(id) => Anchor::RowPin(t(id)),
            Anchor::RowBin(id) => Anchor::RowBin(t(id)),
            a => a,
        }
    }
}

/// Where an anchor was drawn this frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    /// The widget's own id: for its screen-reader node, and to open its menu.
    pub id: Id,
    pub rect: Rect,
    /// The part of `rect` inside its clip (as `Response::interact_rect`). Empty: not drawn.
    pub visible: Rect,
    pub layer: LayerId,
}

/// This frame's anchors (`ctx.data`, emptied when the pass changes).
#[derive(Clone, Default)]
struct Registry {
    pass: u64,
    hits: Vec<(Anchor, Hit)>,
}

fn active_key() -> Id {
    Id::unique("tour-active")
}

fn registry_key() -> Id {
    Id::unique("tour-anchors")
}

fn reveal_key() -> Id {
    Id::unique("tour-reveal")
}

/// Is a tour showing (so anchors are worth noting)? Set by `tour_logic` before the screens draw.
fn active(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(active_key()))
        .unwrap_or(false)
}

fn set_active(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(active_key(), on));
}

/// Note where anchor `a` was drawn this frame. Returns at once, after one read, when no tour is
/// showing.
pub fn register(ctx: &egui::Context, a: Anchor, hit: Hit) {
    if !active(ctx) {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let r = d.get_temp_mut_or_default::<Registry>(registry_key());
        if r.pass != pass {
            r.pass = pass;
            r.hits.clear();
        }
        r.hits.retain(|(x, _)| *x != a);
        r.hits.push((a, hit));
    });
}

/// [`register`] for something that isn't one widget (a list, a group of keycaps): `rect` on
/// `ui`'s layer, cut by its clip.
pub fn register_rect(ui: &egui::Ui, a: Anchor, rect: Rect) {
    if !active(ui.ctx()) {
        return;
    }
    register(
        ui.ctx(),
        a,
        Hit {
            id: ui.scope_id().with(("tour-anchor", a)),
            rect,
            visible: rect.intersect(ui.clip_rect()),
            layer: ui.layer_id(),
        },
    );
}

/// [`register_rect`] for a part of a scrolling page (a Settings row or group): as a widget's
/// `tour_anchor` does, it scrolls itself into view when the step just started and points at it.
pub fn register_rect_revealed(ui: &egui::Ui, a: Anchor, rect: Rect) {
    if !active(ui.ctx()) {
        return;
    }
    register_rect(ui, a, rect);
    if wants_reveal(ui.ctx(), a) {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
    }
}

/// Where `a` was drawn this frame, if it was (and is in view).
pub fn hit(ctx: &egui::Context, a: Anchor) -> Option<Hit> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<Registry>(registry_key()))
        .filter(|r| r.pass == pass)
        .and_then(|r| r.hits.into_iter().find(|(x, _)| *x == a))
        .map(|(_, h)| h)
        .filter(|h| h.visible.is_positive())
}

/// How long a step's anchors scroll themselves into view after it starts.
const REVEAL_SECS: f32 = 0.5;

/// Every anchor drawn in the last frame (for tests, between frames).
#[cfg(test)]
pub fn hits(ctx: &egui::Context) -> Vec<(Anchor, Hit)> {
    ctx.data(|d| d.get_temp::<Registry>(registry_key()))
        .map(|r| r.hits)
        .unwrap_or_default()
}

/// Should anchor `a` scroll itself into view (the step just started and points at it)?
fn wants_reveal(ctx: &egui::Context, a: Anchor) -> bool {
    ctx.data(|d| d.get_temp::<Vec<Anchor>>(reveal_key()))
        .is_some_and(|v| v.contains(&a))
}

/// `.tour_anchor(Anchor::DetailPin)` on any widget's response: notes where it was drawn, so a
/// tour step can point at it.
pub trait TourAnchor {
    fn tour_anchor(self, a: Anchor) -> Self;
}

impl TourAnchor for Response {
    fn tour_anchor(self, a: Anchor) -> Self {
        if !active(&self.ctx) {
            return self;
        }
        register(
            &self.ctx,
            a,
            Hit {
                id: self.id,
                rect: self.rect,
                visible: self.interact_rect,
                layer: self.layer_id,
            },
        );
        if wants_reveal(&self.ctx, a) {
            self.scroll_to_me(Some(egui::Align::Center));
        }
        self
    }
}

// ------------------------------------------------------------------ placement (§5.3)

/// A side of the anchor the card can sit on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

impl Side {
    fn opposite(self) -> Side {
        match self {
            Side::Above => Side::Below,
            Side::Below => Side::Above,
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }

    /// `prefer`, then the opposite side, then the two others.
    fn order(prefer: Side) -> [Side; 4] {
        match prefer {
            Side::Left | Side::Right => [prefer, prefer.opposite(), Side::Below, Side::Above],
            Side::Above | Side::Below => [prefer, prefer.opposite(), Side::Right, Side::Left],
        }
    }
}

/// Where the card goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement {
    pub rect: Rect,
    /// The side of the anchor it sits on; None when docked or centred.
    pub side: Option<Side>,
    /// The middle of the caret's base, on the card's edge facing the anchor.
    pub caret: Option<Pos2>,
    /// No side fitted: the card spans the window's bottom (or top) edge.
    pub docked: bool,
    /// Docked and still over the anchor: show only the header, the title and the buttons.
    pub compact: bool,
}

/// Room between the card and its anchor: the caret's 6 points, plus 6.
pub const GAP: f32 = 12.0;
/// The caret: 12 wide, 6 deep.
pub const CARET: Vec2 = vec2(12.0, 6.0);
/// The caret keeps this far from the card's corners.
const CARET_INSET: f32 = 16.0;
/// A docked card is at most this wide.
pub const DOCK_MAX_W: f32 = 360.0;
/// The card's narrowest (it is `POPOVER_W` where that fits).
pub const CARD_MIN_W: f32 = 280.0;

/// The card's width in `bounds`: `POPOVER_W`, or all of `bounds` when that is narrower.
pub fn card_width(bounds: Rect) -> f32 {
    tok::POPOVER_W.min(bounds.width().max(CARD_MIN_W.min(bounds.width())))
}

/// Where a `card`-sized card goes for an anchor at `anchor` (None: centred, no caret), inside
/// `bounds`, trying `prefer` first (§5.3). The card never leaves `bounds`, and it never covers
/// the anchor unless no placement can avoid it (then it is docked and `compact`).
pub fn place(anchor: Option<Rect>, card: Vec2, bounds: Rect, prefer: Side) -> Placement {
    let size = vec2(card.x.min(bounds.width()), card.y.min(bounds.height()));
    let Some(a) = anchor else {
        return Placement {
            rect: Rect::from_center_size(bounds.center(), size),
            side: None,
            caret: None,
            docked: false,
            compact: false,
        };
    };
    for side in Side::order(prefer) {
        if let Some(rect) = on_side(a, size, bounds, side) {
            let caret = match side {
                Side::Right => pos2(rect.left(), caret_along(a.center().y, rect.y_range())),
                Side::Left => pos2(rect.right(), caret_along(a.center().y, rect.y_range())),
                Side::Below => pos2(caret_along(a.center().x, rect.x_range()), rect.top()),
                Side::Above => pos2(caret_along(a.center().x, rect.x_range()), rect.bottom()),
            };
            return Placement {
                rect,
                side: Some(side),
                caret: Some(caret),
                docked: false,
                compact: false,
            };
        }
    }
    dock(a, card, bounds)
}

/// The card docked: across `bounds` (at most [`DOCK_MAX_W`], centred), at the bottom, or at the
/// top when the anchor's centre is in the bottom half. No caret: the ring alone shows the anchor.
/// The pop-up without its preview always docks (§5.3).
pub fn dock(anchor: Rect, card: Vec2, bounds: Rect) -> Placement {
    let w = bounds.width().min(DOCK_MAX_W);
    let h = card.y.min(bounds.height());
    let x = bounds.center().x - w / 2.0;
    let top = anchor.center().y > bounds.center().y;
    let y = if top {
        bounds.top()
    } else {
        bounds.bottom() - h
    };
    let rect = Rect::from_min_size(pos2(x, y), vec2(w, h));
    Placement {
        rect,
        side: None,
        caret: None,
        docked: true,
        compact: rect.intersects(anchor),
    }
}

/// The card on `side` of `a`, centred on it across, clamped into `bounds`; None when it doesn't
/// fit there with the gap.
fn on_side(a: Rect, size: Vec2, bounds: Rect, side: Side) -> Option<Rect> {
    let across_x = || clamp_start(a.center().x - size.x / 2.0, size.x, bounds.x_range());
    let across_y = || clamp_start(a.center().y - size.y / 2.0, size.y, bounds.y_range());
    let min = match side {
        Side::Right => pos2(a.right() + GAP, across_y()),
        Side::Left => pos2(a.left() - GAP - size.x, across_y()),
        Side::Below => pos2(across_x(), a.bottom() + GAP),
        Side::Above => pos2(across_x(), a.top() - GAP - size.y),
    };
    let rect = Rect::from_min_size(min, size);
    let inside = rect.left() >= bounds.left() - 0.01
        && rect.right() <= bounds.right() + 0.01
        && rect.top() >= bounds.top() - 0.01
        && rect.bottom() <= bounds.bottom() + 0.01;
    inside.then_some(rect)
}

/// `start` moved so `[start, start + len]` lies in `range` (its start when it can't).
fn clamp_start(start: f32, len: f32, range: egui::Rangef) -> f32 {
    start.min(range.max - len).max(range.min)
}

/// The caret's place along an edge: under the anchor's centre, 16 points from the corners.
fn caret_along(center: f32, edge: egui::Rangef) -> f32 {
    let lo = edge.min + CARET_INSET;
    let hi = edge.max - CARET_INSET;
    if lo > hi {
        edge.center()
    } else {
        center.clamp(lo, hi)
    }
}

// ------------------------------------------------------------------ the tour catalogue

/// Every tour the overlay can show, by its stored key: the catalogue's tours
/// (`tour_catalogue/`: the welcome tour so far; the rest arrive with T7–T9), and the overlay's
/// [`DEMO`], which only the check-picture hook and the tests open.
pub fn catalogue(key: &str) -> Option<&'static Tour> {
    crate::tour_catalogue::tours()
        .into_iter()
        .chain([&DEMO])
        .find(|t| t.key() == key)
}

/// The tour a run belongs to.
fn tour_of(run: &Run) -> Option<&'static Tour> {
    catalogue(run.tour().key())
}

/// The overlay's demo (T2): one step for each kind of anchor the card must handle. A row in the
/// list, a button in the detail panel, a menu item in an open More menu (the menu undimmed), a
/// button inside "Clear history?" (the dialog undimmed, the card above it), the status bar, the
/// pop-up, and a step with no anchor (the card centred). It is never offered or listed, and its
/// progress is never saved: only `CLIPCRAFT_OPEN_TOUR=demo[:step]` and the tests reach it.
pub static DEMO: Tour = Tour {
    id: TourId::Demo,
    title: || crate::i18n::t("A look around"),
    rev: 0,
    sandbox: SandboxKind::Real,
    offer_on: None,
    steps: &DEMO_STEPS,
};

static DEMO_STEPS: [tours::Step; 7] = [
    tours::Step {
        key: "list",
        anchor: &[Anchor::HistoryList],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                crate::i18n::t("This is your history"),
                crate::i18n::t("Everything you copy shows up here, newest first."),
            )
        },
        setup: |app, ctx| app.demo_base(ctx, false, false),
        ..tours::Step::BLANK
    },
    tours::Step {
        key: "pin",
        kind: StepKind::Do,
        wait: Wait::Event(EventMatch::Pinned(IdMatch::Target)),
        anchor: &[Anchor::DetailPin],
        place: Side::Left,
        copy: |c| {
            StepCopy::new(
                crate::i18n::t("Keep what you reuse"),
                crate::i18n::t("Pin an item to keep it at the top."),
            )
            .try_it(
                crate::i18n::t("Try it: press"),
                &[c.cmd.to_string(), "P".into()],
            )
            .success(crate::i18n::t("Pinned. It stays at the top."))
        },
        setup: |app, ctx| {
            app.demo_base(ctx, false, false);
            app.demo_select(|c| !c.pinned && c.text().is_some() && c.sensitive.is_none());
        },
        show_me: Some(|app, _| {
            if let Some(id) = app.tours.run.as_ref().and_then(Run::target) {
                app.toggle_pin(id);
            }
        }),
        ..tours::Step::BLANK
    },
    tours::Step {
        key: "more-menu",
        anchor: &[Anchor::DetailSaveToSecrets, Anchor::DetailMore],
        place: Side::Left,
        copy: |_| {
            StepCopy::new(
                crate::i18n::t("More actions"),
                crate::i18n::t(
                    "What you use less often waits here: save to Secrets, make temporary, add to Snippets.",
                ),
            )
        },
        setup: |app, ctx| {
            app.demo_base(ctx, false, false);
            app.demo_select(|c| c.text().is_some() && c.sensitive.is_none());
            app.tours.open_menu = Some(Anchor::DetailMore);
        },
        ..tours::Step::BLANK
    },
    tours::Step {
        key: "clear-dialog",
        anchor: &[Anchor::ClearDialogKeepPinned],
        place: Side::Below,
        copy: |_| {
            StepCopy::new(
                crate::i18n::t("Clear history"),
                crate::i18n::t(
                    "“Keep pinned, clear the rest” removes everything except what you pinned.",
                ),
            )
        },
        setup: |app, ctx| app.demo_base(ctx, false, true),
        ..tours::Step::BLANK
    },
    tours::Step {
        key: "shortcut",
        anchor: &[Anchor::StatusHotkey],
        place: Side::Above,
        copy: |c| {
            let copy = StepCopy::new(
                crate::i18n::t("Open it from anywhere"),
                crate::i18n::t("This shortcut opens ClipCraft from any app."),
            );
            if c.hotkey.is_empty() {
                copy
            } else {
                copy.try_it(crate::i18n::t("Try it: press"), &c.hotkey)
            }
        },
        setup: |app, ctx| app.demo_base(ctx, false, false),
        ..tours::Step::BLANK
    },
    tours::Step {
        key: "popup",
        anchor: &[Anchor::PopupList],
        place: Side::Right,
        copy: |_| {
            StepCopy::new(
                crate::i18n::t("The pop-up"),
                &crate::i18n::tf(
                    "Use {} and press {}, or click an item.",
                    &[
                        &crate::keymap::pair_or_none("list.up", "list.down"),
                        &crate::keymap::key_or_none("list.use"),
                    ],
                ),
            )
        },
        setup: |app, ctx| app.demo_base(ctx, true, false),
        ..tours::Step::BLANK
    },
    tours::Step {
        key: "end",
        copy: |_| {
            StepCopy::new(
                crate::i18n::t("That's the tour"),
                crate::i18n::t("Every part of ClipCraft will have a short tour like this one."),
            )
        },
        setup: |app, ctx| app.demo_base(ctx, false, false),
        ..tours::Step::BLANK
    },
];

impl ShelfApp {
    /// The demo's steps start from History, with only the pop-up or "Clear history?" they ask
    /// for open.
    fn demo_base(&mut self, ctx: &egui::Context, popup: bool, clear: bool) {
        if popup {
            if self.popup.open.is_none() {
                self.open_popup(ctx, crate::popup::PopupTab::History);
            }
        } else if self.popup.open.is_some() {
            self.restore_full_layout(ctx);
        }
        self.tab = Tab::History;
        self.dialogs.confirm_clear = clear;
    }

    /// Select the first history item that `want` accepts, and make it the step's target.
    fn demo_select(&mut self, want: impl Fn(&crate::store::Clip) -> bool) {
        let id = self
            .store
            .lock_or_recover()
            .ordered()
            .into_iter()
            .find(|c| want(c))
            .map(|c| c.id);
        if let Some(id) = id {
            self.history.selected = Some(id);
            self.shell.scroll_to_sel = true;
        }
        if let Some(run) = &mut self.tours.run {
            run.set_target(id);
        }
    }
}

// ------------------------------------------------------------------ state

/// The tours' state on the app side (§3.4).
#[derive(Default)]
pub(crate) struct ToursUi {
    /// The tour being taken, if any.
    pub(crate) run: Option<Run>,
    /// What the app reported since the last frame (`observe`), fed to the run each frame.
    pub(crate) events: Vec<TourEvent>,
    /// F6 moved the keyboard focus into the card.
    pub(crate) card_focus: bool,
    /// Where the focus was before F6 moved it into the card.
    back_focus: Option<Id>,
    /// The card's buttons in Tab order (last frame), and its primary button.
    card_ids: Vec<Id>,
    primary: Option<Id>,
    /// Give the primary button the focus on the next frame.
    focus_primary: bool,
    /// When the current step started (egui seconds), for the fade in and the ring's pulse.
    step_at: Option<f64>,
    /// Frames in a row in which none of the step's anchors was drawn.
    missing: u32,
    /// The card's full height (measured on the frame before).
    full_h: f32,
    /// The compact card's body is shown ("More").
    more_open: bool,
    /// The card's ··· options are shown.
    menu_open: bool,
    /// Open this anchor's menu once it is drawn (a step's setup asks for it).
    pub(crate) open_menu: Option<Anchor>,
    /// When `CanPaste` was last asked of the system (it is an FFI call).
    can_paste_at: f64,
    /// The last copy the current step saw, for its words (W2: why it wasn't saved, or that it
    /// was already in the history). Cleared when the step changes.
    pub(crate) last_copy: Option<CopyNote>,
    /// How the last item the current step saw being used was used (P4: Copy only, or a
    /// paste). Cleared when the step changes.
    pub(crate) last_pick: Option<crate::app::How>,
    /// The last input moved the run back (Back): a step passed over by its `when` is passed
    /// over backwards too.
    going_back: bool,
    /// The current step's setup put the keyboard somewhere in the app (S4: the search field),
    /// so the card doesn't take it.
    pub(crate) keep_app_focus: bool,
    /// May ClipCraft paste (`platform::can_paste`), as last asked, and when (at most once a
    /// second: it is an FFI call). For the words after a practice pick (W4).
    can_paste: Option<(f64, bool)>,
    /// How the last Clear history the current step saw went (keep pinned or not), for the
    /// words after it (`delete`, step 3). Cleared when the step changes.
    pub(crate) last_cleared: Option<bool>,
    /// The screen as of the last frame, or after the last step's setup: a change from it is a
    /// screen opened (`TourEvent::TabOpened`, reported in `app.rs`).
    pub(crate) seen_tab: Option<Tab>,
    /// Where the card went this frame.
    placement: Option<Placement>,
    /// The ring drawn this frame, its stroke included.
    ring: Option<Rect>,
    /// The current step has said on stderr that none of its anchors is on screen.
    warned_missing: bool,
    /// `theme::tour_dim` for the palette it was worked out for (§5.4: once per palette).
    dim: Option<(th::Pal, Color32)>,
    /// The contextual offers (§3.6, `tour_offer.rs`). They last the whole run of the app, so a
    /// tour ending keeps them (`clear_run`).
    pub(crate) offers: crate::tour_offer::Offers,
    /// The real settings as a Real tour that can change settings found them when it started
    /// (§4.5), for its put-back card. Dropped with the run: leaving a tour any way but its
    /// last step keeps what the person changed, as any change made in Settings is kept.
    pub(crate) before: Option<crate::store::Settings>,
    /// A step's setup or Show me is running: the tour itself is acting, not the person. The
    /// calls that export, import, reset, set the history aside or check for updates refuse
    /// then (`import-export`, `reset`, `start-fresh` and `updates` only point at them).
    pub(crate) acting: bool,
    /// ⌘ (Ctrl) was held as of the last frame, for `TourEvent::HintsShown`.
    pub(crate) held: bool,
}

impl ToursUi {
    /// Is a tour showing?
    pub(crate) fn active(&self) -> bool {
        self.run.is_some()
    }

    /// A run is over: back to the defaults, except the offers, which belong to the run of
    /// the app (at most one offer per run, Q7).
    fn clear_run(&mut self) {
        let offers = std::mem::take(&mut self.offers);
        *self = ToursUi::default();
        self.offers = offers;
    }

    /// The app's action functions report what happened, whichever way it was done (§3.5).
    pub(crate) fn observe(&mut self, e: TourEvent) {
        if self.run.is_some() {
            self.events.push(e);
        }
    }

    /// Where the card went in the last frame, and whether it was ever measured (so shown).
    #[cfg(test)]
    pub(crate) fn card_placement(&self) -> (Option<Placement>, bool) {
        (self.placement, self.full_h > 0.0)
    }

    /// The ring drawn in the last frame, its 3-point stroke included.
    #[cfg(test)]
    pub(crate) fn ring_drawn(&self) -> Option<Rect> {
        self.ring
    }

    /// Has the current step warned that none of its anchors is on screen?
    #[cfg(test)]
    pub(crate) fn warned_missing(&self) -> bool {
        self.warned_missing
    }
}

/// The card's words for the person's own keys, this system and the state the step meets.
pub(crate) fn copy_ctx(app: &ShelfApp) -> tours::Ctx {
    let (hotkey, opens_window, auto_paste, ttl_secs, privacy_note) = {
        let s = app.store.lock_or_recover();
        let st = &s.settings;
        let default_privacy =
            st.detect_sensitive && st.sensitive_action == crate::store::SensitiveAction::Expire;
        (
            st.hotkey_history.clone(),
            st.open_mode == crate::store::OpenMode::Window,
            st.auto_paste,
            st.sensitive_ttl_secs,
            (!default_privacy).then(|| crate::onboarding::privacy_line(st)),
        )
    };
    let (own_accent, keeps_running, show_tray) = {
        let s = app.real_store().lock_or_recover();
        (
            s.settings.color_theme.own_accent(),
            s.settings.close_to_tray,
            s.settings.show_tray,
        )
    };
    let snippets_hotkey = app.store.lock_or_recover().settings.hotkey_snippets.clone();
    let mac = th::os() == th::Os::Mac;
    // A check picture says what the CLIPCRAFT_PASTE_BLOCKED hook says, not what this build
    // happens to be allowed.
    let can_paste = if app.screenshot.is_some() {
        !app.clipboard.paste_blocked
    } else {
        app.tours.can_paste.is_none_or(|(_, ok)| ok)
    };
    // Before the literal: a lock taken inside it is held to its end, so none is taken there.
    let changes = app.settings_changes();
    let paused = app.real_store().lock_or_recover().paused;
    tours::Ctx {
        cmd: if mac { "⌘" } else { "Ctrl" },
        hotkey: if hotkey.is_empty() {
            Vec::new()
        } else {
            crate::views::hotkey_keys(&hotkey)
        },
        snippets_hotkey: if snippets_hotkey.is_empty() {
            Vec::new()
        } else {
            crate::views::hotkey_keys(&snippets_hotkey)
        },
        mac,
        windows: th::os() == th::Os::Windows,
        vault: th::os_word(th::Word::Vault),
        cleared: app.tours.last_cleared,
        shortcuts_off: app.hotkeys.error.is_some(),
        opens_window,
        pick: match (auto_paste, can_paste) {
            (false, _) => PickResult::Copies,
            (true, false) => PickResult::Blocked,
            (true, true) => PickResult::Pastes,
        },
        paused,
        copy: app.tours.last_copy,
        picked: app.tours.last_pick,
        ttl_secs,
        privacy_note,
        copied_during_tour: app.practice.as_ref().is_some_and(|p| {
            let s = app.store.lock_or_recover();
            p.mirrored
                .keys()
                .any(|id| s.clips.iter().any(|c| c.id == *id))
        }),
        shown: app
            .tours
            .run
            .as_ref()
            .is_some_and(|r| r.phase() == Phase::Shown),
        own_accent,
        keeps_running,
        has_tray: app.window.tray.is_some() || (app.screenshot.is_some() && show_tray),
        changes,
    }
}

impl ShelfApp {
    /// What the running Real tour's own steps could touch that changed since it started, as
    /// its put-back card lists it (§4.5). Empty for any other tour.
    pub(crate) fn settings_changes(&self) -> Vec<String> {
        let (Some(run), Some(before)) = (&self.tours.run, &self.tours.before) else {
            return Vec::new();
        };
        let fields = crate::tour_catalogue::put_back_fields(run.tour());
        let s = self.real_store().lock_or_recover();
        tours::changed_lines(fields, before, &s.settings)
    }

    /// "Put back what I had" (§4.5): the running tour's own settings as they were when it
    /// started, and only those; then what follows them (the language, the shortcuts) follows.
    pub(crate) fn put_settings_back(&mut self) {
        let (Some(run), Some(before)) = (&self.tours.run, self.tours.before.take()) else {
            return;
        };
        let fields = crate::tour_catalogue::put_back_fields(run.tour());
        let hotkeys = {
            let mut s = self.real_store().lock_or_recover();
            let keys = |st: &crate::store::Settings| {
                let mut st = st.clone();
                HotAction::ALL.map(|a| a.setting(&mut st).clone())
            };
            let old = keys(&s.settings);
            if tours::put_back(fields, &before, &mut s.settings) == 0 {
                return;
            }
            s.touch();
            if !crate::hooks::is_set("CLIPCRAFT_LANG") {
                crate::i18n::set_language(s.settings.language);
            }
            old != keys(&s.settings)
        };
        if hotkeys {
            self.apply_hotkeys();
        }
    }
}

/// What `step` points at in the state it meets: its words' anchors, or else its own.
pub(crate) fn step_anchors(step: &tours::Step, copy: &StepCopy) -> &'static [Anchor] {
    copy.anchor.unwrap_or(step.anchor)
}

/// Keycaps as a screen reader says them ("Shift Command V").
fn spoken_keys(keys: &[String]) -> String {
    keys.iter()
        .map(|k| match k.as_str() {
            "⌘" => "Command",
            "⇧" => "Shift",
            "⌥" => "Option",
            "⌃" => "Control",
            "⏎" => "Return",
            "⌫" => "Delete",
            "⇥" => "Tab",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the card was asked to do this frame.
#[derive(Default)]
struct CardOut {
    input: Option<Input>,
    rect: Option<Rect>,
    ids: Vec<Id>,
    primary: Option<Id>,
    body: Option<Id>,
    more: bool,
    menu: bool,
    restart: bool,
    action: Option<CardAction>,
}

impl ShelfApp {
    /// Start `tour` (at the step saved as `step_key`, or its first).
    pub(crate) fn start_tour(
        &mut self,
        ctx: &egui::Context,
        tour: &'static Tour,
        step_key: Option<&str>,
    ) {
        if !self.tour_shown_now(tour) {
            return;
        }
        if self.tours.run.is_some() {
            self.tour_input(ctx, Input::Leave, false);
        }
        if tour.sandbox == SandboxKind::Practice {
            self.enter_practice(ctx, Some(tour));
        }
        self.begin_run(ctx, tour, step_key);
    }

    /// Is `tour` there at all in this state? `start-fresh` is only while the history can't be
    /// read (§3.7, F21): there is nothing to explain otherwise.
    pub(crate) fn tour_shown_now(&self, tour: &Tour) -> bool {
        tour.id != TourId::StartFresh
            || self
                .real_store()
                .lock_or_recover()
                .history_can_be_set_aside()
    }

    /// The run itself, once practice mode is on for a practice tour: at `step_key` (or the
    /// first step), recorded as started, with that step's setup run.
    fn begin_run(&mut self, ctx: &egui::Context, tour: &'static Tour, step_key: Option<&str>) {
        let (run, effect) = match step_key {
            Some(k) => Run::resume(tour, k),
            None => Run::start(tour),
        };
        self.tours.run = Some(run);
        self.tours.events.clear();
        self.tours.last_copy = None;
        // Progress is help state, saved in the person's own settings: the real store's.
        if tour.id != TourId::Demo {
            let now = crate::store::now_secs();
            let before = {
                let mut s = self.real_store().lock_or_recover();
                s.settings.tours.started(tour, now);
                s.touch();
                // A tour that can change settings remembers them as it starts (§4.5).
                (!crate::tour_catalogue::put_back_fields(tour.id).is_empty())
                    .then(|| s.settings.clone())
            };
            self.tours.before = before;
        }
        set_active(ctx, true);
        self.run_effect(ctx, tour, effect, true);
    }

    /// Show `tour` at step `at` (check pictures and tests, §9.1): every earlier step's setup runs
    /// first, in order, then this one's; `phase` is `done` (as if its event had come), `shown`
    /// (after Show me) or anything else (waiting).
    ///
    /// A practice tour enters practice mode **before** the earlier setups run, so none of them
    /// ever acts on the real store: what they select, open or choose lands in the practice
    /// store (and entering practice mode after them would reset it anyway).
    pub(crate) fn open_tour_at(
        &mut self,
        ctx: &egui::Context,
        tour: &'static Tour,
        at: usize,
        phase: Option<&str>,
    ) {
        let Some(step) = tour.steps.get(at) else {
            return;
        };
        if !self.tour_shown_now(tour) {
            eprintln!("tour {}: not shown in this state", tour.key());
            return;
        }
        if self.tours.run.is_some() {
            self.tour_input(ctx, Input::Leave, false);
        }
        if tour.sandbox == SandboxKind::Practice {
            self.enter_practice(ctx, Some(tour));
        }
        self.tours.run = Some(Run::start(tour).0);
        for s in &tour.steps[..at] {
            self.tours.acting = true;
            (s.setup)(self, ctx);
            self.tours.acting = false;
        }
        // Only a stand-in for the earlier setups (a target to set): not a run to leave.
        self.tours.run = None;
        self.begin_run(ctx, tour, Some(step.key));
        match phase {
            Some("done") => {
                if let Some(run) = &mut self.tours.run {
                    run.show_done();
                }
            }
            Some("shown") => self.tour_input(ctx, Input::ShowMe, false),
            _ => {}
        }
    }

    /// Feed `input` to the run, and do what it says. `from_card`: a button of the card (or its
    /// key) did it, so the focus goes to the card's primary button after.
    pub(crate) fn tour_input(&mut self, ctx: &egui::Context, input: Input, from_card: bool) {
        let Some(run) = &mut self.tours.run else {
            return;
        };
        let Some(tour) = tour_of(run) else {
            self.tours.run = None;
            return;
        };
        let effect = run.apply(tour, input);
        if matches!(effect, Effect::RunSetup(_)) {
            self.tours.going_back = input == Input::Back;
        }
        if tour.id != TourId::Demo {
            let now = crate::store::now_secs();
            let mut s = self.real_store().lock_or_recover();
            if crate::tours::record_effect(&mut s.settings.tours, tour, input, effect, now) {
                s.touch();
            }
        }
        self.run_effect(ctx, tour, effect, from_card);
    }

    fn run_effect(&mut self, ctx: &egui::Context, tour: &Tour, effect: Effect, from_card: bool) {
        match effect {
            Effect::None => {}
            Effect::RunSetup(i) => {
                self.tours.step_at = None;
                // Each step measures its own card: a docked card's height is only ever raised
                // while docked (see the placement), so the last step's height must not carry
                // over to words of another length.
                self.tours.full_h = 0.0;
                self.tours.missing = 0;
                self.tours.warned_missing = false;
                self.tours.more_open = false;
                self.tours.menu_open = false;
                self.tours.open_menu = None;
                self.tours.last_copy = None;
                self.tours.last_pick = None;
                self.tours.last_cleared = None;
                self.tours.keep_app_focus = false;
                // A held Undo (§6.5) belongs to the step that asked for it.
                self.toasts.hold = false;
                if let Some(step) = tour.steps.get(i) {
                    // A step this state doesn't show is passed over, the way the run was going
                    // (never back past the first step).
                    let back = self.tours.going_back;
                    if !(step.when)(&copy_ctx(self)) && !(back && i == 0) {
                        let phase = self.tours.run.as_ref().map(Run::phase);
                        let over = match (back, phase) {
                            (true, _) => Input::Back,
                            (false, Some(Phase::Waiting)) => Input::SkipStep,
                            (false, _) => Input::Next,
                        };
                        self.tour_input(ctx, over, from_card);
                        return;
                    }
                    // The tour acts, not the person: nothing that exports, imports, resets or
                    // sets data aside may run now.
                    self.tours.acting = true;
                    (step.setup)(self, ctx);
                    self.tours.acting = false;
                }
                // The screen the setup brought is where the step starts: only a screen the
                // person opens from here is `TabOpened`.
                self.tours.seen_tab = Some(self.tab);
                let target = self.tours.run.as_ref().and_then(Run::target);
                if let Some(p) = &mut self.practice {
                    p.progress = tours::Progress::InProgress {
                        step: tour
                            .steps
                            .get(i)
                            .map_or_else(String::new, |s| s.key.to_string()),
                    };
                    p.target = target;
                }
                // A step whose setup keeps the keyboard in the app keeps it there (S4: Esc
                // clears the search, where from the card it would leave the tour). F6 still
                // reaches the card.
                self.tours.focus_primary =
                    from_card && self.popup.open.is_none() && !self.tours.keep_app_focus;
            }
            Effect::RunShowMe(i) => {
                if let Some(f) = tour.steps.get(i).and_then(|s| s.show_me) {
                    self.tours.acting = true;
                    f(self, ctx);
                    self.tours.acting = false;
                }
                self.tours.focus_primary = from_card && self.popup.open.is_none();
            }
            Effect::Finished(_) | Effect::Left { .. } => self.end_tour(ctx),
        }
    }

    /// The run is over: drop it, and give the focus back if the card had it.
    fn end_tour(&mut self, ctx: &egui::Context) {
        // As of the last frame too: egui drops the focus on a bare Esc before this frame's code.
        let had_focus = self.tours.card_focus || self.card_has_focus(ctx);
        let back = self.tours.back_focus.take();
        self.tours.clear_run();
        self.toasts.hold = false;
        // The run's own buttons recorded the outcome; practice mode only has to end.
        if self.practising() {
            self.leave_practice();
        }
        set_active(ctx, false);
        ctx.data_mut(|d| {
            d.remove::<Vec<Anchor>>(reveal_key());
            d.remove::<Registry>(registry_key());
        });
        if had_focus {
            ctx.memory_mut(|m| match back {
                Some(id) => m.request_focus(id),
                None => {
                    if let Some(f) = m.focused() {
                        m.surrender_focus(f);
                    }
                }
            });
        }
    }

    /// Quitting during a Real tour: it is recorded as in progress at the step it was at, so the
    /// hub can resume it (§4.6). What the person changed in Settings meanwhile stays changed:
    /// only the tour's last step offers to put it back (§4.5).
    pub(crate) fn keep_real_tours_place(&mut self) {
        let Some(run) = &self.tours.run else {
            return;
        };
        let Some(tour) = tour_of(run) else {
            return;
        };
        if tour.sandbox != SandboxKind::Real || tour.id == TourId::Demo {
            return;
        }
        let progress = run.progress(tour);
        let mut s = self.real_store().lock_or_recover();
        s.settings
            .tours
            .set_progress(tour, progress, crate::store::now_secs());
        s.touch();
    }

    /// × or Esc: leave the tour, keeping the step for Resume.
    pub(crate) fn leave_tour(&mut self, ctx: &egui::Context) {
        self.tour_input(ctx, Input::Leave, false);
    }

    fn card_has_focus(&self, ctx: &egui::Context) -> bool {
        ctx.memory(egui::Memory::focused)
            .is_some_and(|f| self.tours.card_ids.contains(&f))
    }

    /// Each frame, before the screens draw: the tour's keys, the events of the last frame, and
    /// the state a step may wait for (§3.4, §3.5, §6.1).
    pub(crate) fn tour_logic(&mut self, ctx: &egui::Context) {
        set_active(ctx, self.tours.run.is_some());
        let Some(run) = &self.tours.run else {
            return;
        };
        let Some(tour) = tour_of(run) else {
            self.tours.clear_run();
            set_active(ctx, false);
            return;
        };
        // Practice mode was left from outside the tour (its banner, the tray, a shortcut, quitting):
        // it recorded where the tour was, so the run just ends.
        if tour.sandbox == SandboxKind::Practice && !self.practising() {
            self.end_tour(ctx);
            return;
        }
        self.tour_keys(ctx);
        // A step's first frame: its anchors scroll themselves into view as they draw, not a
        // frame later (the overlay keeps asking for the step's first half second).
        if self.tours.step_at.is_none()
            && let Some(run) = &self.tours.run
            && let Some(s) = tour.steps.get(run.step())
        {
            let copy = (s.copy)(&copy_ctx(self));
            let anchors: Vec<Anchor> = step_anchors(s, &copy)
                .iter()
                .map(|a| a.resolve(run.target()))
                .collect();
            ctx.data_mut(|d| d.insert_temp(reveal_key(), anchors));
        }
        if self.screenshot.is_none() {
            let now = ctx.input(|i| i.time);
            if self.tours.can_paste.is_none_or(|(at, _)| now - at >= 1.0) {
                self.tours.can_paste = Some((now, crate::platform::can_paste()));
            }
        }
        if let Some(p) = &mut self.practice {
            self.tours.events.append(&mut p.events);
        }
        // A step that asks for the Undo keeps "Deleted · Undo" up while it shows (§6.5), in
        // practice mode only: the 5 s start again every frame.
        if self.toasts.hold && self.practising() {
            let now = ctx.input(|i| i.time);
            if let Some(u) = &mut self.toasts.undo {
                u.until = u.until.max(now + crate::undo::UNDO_SECS);
            }
        }
        for e in std::mem::take(&mut self.tours.events) {
            // The step's words follow the last copy it saw (W2), and the last pick (P4),
            // whatever they came to.
            let note = CopyNote::of(&e);
            let pick = match e {
                TourEvent::Picked { how, .. } => Some(how),
                _ => None,
            };
            let cleared = match e {
                TourEvent::Cleared { keep_pinned } => Some(keep_pinned),
                _ => None,
            };
            self.tour_input(ctx, Input::Event(e), false);
            if note.is_some() && self.tours.run.is_some() {
                self.tours.last_copy = note;
            }
            if pick.is_some() && self.tours.run.is_some() {
                self.tours.last_pick = pick;
            }
            if cleared.is_some() && self.tours.run.is_some() {
                self.tours.last_cleared = cleared;
            }
        }
        let Some(run) = &self.tours.run else {
            return;
        };
        if run.phase() != Phase::Waiting {
            return;
        }
        if let Some(Wait::Poll(c)) = tour.steps.get(run.step()).map(|s| s.wait) {
            let holds = match c {
                Condition::Narrow => self.shell.rail,
                Condition::ClearDialogOpen => self.dialogs.confirm_clear,
                Condition::CanPaste => {
                    let now = ctx.input(|i| i.time);
                    if self.screenshot.is_none() && now - self.tours.can_paste_at >= 1.0 {
                        self.tours.can_paste_at = now;
                        crate::platform::can_paste()
                    } else {
                        false
                    }
                }
            };
            if holds {
                self.tour_input(ctx, Input::Holds(c), false);
            }
        }
    }

    /// The card's keys (§6.1): F6 (and ⌥⌘T on a Mac) moves the focus into the card and back,
    /// Tab wraps inside it, and Esc from it leaves the tour.
    fn tour_keys(&mut self, ctx: &egui::Context) {
        // egui drops the focus on a bare Esc before any app code runs this frame (`Focus::
        // begin_pass`), so Esc goes by where the focus was at the end of the last frame.
        if self.tours.card_focus && crate::keymap::take(ctx, "tour.leave") {
            self.leave_tour(ctx);
            return;
        }
        let card_key = crate::keymap::take(ctx, "tour.card");
        let focused = ctx.memory(egui::Memory::focused);
        let in_card = self.card_has_focus(ctx);
        if card_key {
            if in_card {
                self.tours.card_focus = false;
                let back = self.tours.back_focus.take();
                ctx.memory_mut(|m| match back {
                    Some(id) => m.request_focus(id),
                    None => {
                        if let Some(f) = m.focused() {
                            m.surrender_focus(f);
                        }
                    }
                });
            } else if let Some(primary) = self.tours.primary {
                self.tours.back_focus = focused;
                self.tours.card_focus = true;
                ctx.memory_mut(|m| m.request_focus(primary));
            }
            return;
        }
        if !in_card {
            self.tours.card_focus = false;
            return;
        }
        self.tours.card_focus = true;
        let ids = self.tours.card_ids.clone();
        let (tab, back_tab) = ctx.input_mut(|i| {
            let last = focused == ids.last().copied();
            let first = focused == ids.first().copied();
            (
                last && crate::keymap::take_in(i, "tour.stay_next", false),
                first && crate::keymap::take_in(i, "tour.stay_back", false),
            )
        });
        let to = if tab {
            ids.first()
        } else if back_tab {
            ids.last()
        } else {
            None
        };
        if let Some(id) = to {
            let id = *id;
            ctx.memory_mut(|m| {
                m.move_focus(egui::FocusDirection::None);
                m.request_focus(id);
            });
        }
    }

    /// Draw the tour, last of all (§5.1): the dim, the ring and the card.
    pub(crate) fn tour_overlay(&mut self, ctx: &egui::Context) {
        let Some(run) = self.tours.run.clone() else {
            return;
        };
        let Some(tour) = tour_of(&run) else {
            return;
        };
        let Some(step) = tour.steps.get(run.step()) else {
            return;
        };
        let now = ctx.input(|i| i.time);
        let step_at = *self.tours.step_at.get_or_insert(now);
        let age = (now - step_at) as f32;
        let reduce = th::reduce_motion(ctx);
        let pal = th::pal(ctx);

        let copy = (step.copy)(&copy_ctx(self));
        // The anchor: the first of the step's list drawn this frame.
        let anchors: Vec<Anchor> = step_anchors(step, &copy)
            .iter()
            .map(|a| a.resolve(run.target()))
            .collect();
        // Newly shown anchors scroll themselves into view, for the step's first frames only
        // (`tour_logic` asks for it before the screens draw the step's first frame).
        if age < REVEAL_SECS {
            ctx.data_mut(|d| d.insert_temp(reveal_key(), anchors.clone()));
        } else {
            ctx.data_mut(|d| d.remove::<Vec<Anchor>>(reveal_key()));
        }
        let found = anchors.iter().find_map(|a| hit(ctx, *a).map(|h| (*a, h)));
        // In the step's first half second an anchor not in view yet is on its way: a Settings
        // page scrolls it in (`wants_reveal`), the list scrolls to the step's row (which is
        // drawn only once in view). The card waits for it, without a warning.
        let scrolling = found.is_none() && age < REVEAL_SECS;
        if let Some(menu) = self.tours.open_menu
            && let Some(h) = hit(ctx, menu)
        {
            egui::Popup::open_id(ctx, h.id.with("popup"));
            self.tours.open_menu = None;
        }
        if found.is_none() && !anchors.is_empty() && !scrolling {
            self.tours.missing = self.tours.missing.saturating_add(1);
            if self.tours.missing == 2 {
                self.tours.warned_missing = true;
                eprintln!(
                    "tour {}: step {} has none of its anchors on screen ({anchors:?})",
                    tour.key(),
                    step.key
                );
            }
        } else {
            self.tours.missing = 0;
        }
        // Waiting for an anchor that may come next frame: nothing yet (two frames, §5.2), or
        // while it scrolls into view.
        let waiting_for_anchor =
            found.is_none() && !anchors.is_empty() && (self.tours.missing < 2 || scrolling);

        // A dialog the step doesn't point into hides the card until it closes (§4.6).
        let in_overlay = found.is_some_and(|(_, h)| h.layer.order > Order::Middle);
        let hidden_by_dialog = self.dialog_open() && !in_overlay;

        let screen = ctx.content_rect();
        let ring = found.map(|(_, h)| ring_rect(ctx, h.visible));
        let ring_alpha = if reduce || step.kind == StepKind::Look {
            1.0
        } else {
            pulse(age)
        };
        if step.kind != StepKind::Look && !reduce && age < PULSE_SECS {
            ctx.request_repaint();
        }

        // The dim, with its hole and the ring for an anchor in the panels.
        let dim = match self.tours.dim {
            Some((p, d)) if p == pal => d,
            _ => {
                let d = th::tour_dim(&pal);
                self.tours.dim = Some((pal, d));
                d
            }
        };
        let dim_layer = LayerId::new(Order::Middle, Id::unique("tour-dim"));
        let painter = ctx.layer_painter(dim_layer);
        let radius = f32::from(th::control_radius()) + 4.0;
        let hole = match (found, ring) {
            (Some((_, h)), Some(r)) if h.layer.order <= Order::Middle => Some(r),
            _ => None,
        };
        if dim.a() > 0 && !waiting_for_anchor {
            painter.add(dim_mesh(screen, hole.map(|r| (r, radius)), dim));
        }
        if let (Some((_, h)), Some(r)) = (found, ring) {
            let stroke = egui::Stroke::new(
                RING_STROKE,
                th::alpha(pal.accent_fill, alpha_u8(ring_alpha)),
            );
            let corner = egui::CornerRadius::same(radius.round() as u8);
            let p = if h.layer.order <= Order::Middle {
                painter.clone()
            } else {
                ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("tour-ring")))
            };
            p.rect_stroke(r, corner, stroke, egui::StrokeKind::Outside);
        }
        self.tours.ring = ring.map(|r| r.expand(RING_STROKE));
        if hidden_by_dialog || waiting_for_anchor {
            // No card this frame: the focus can't be in it.
            self.tours.card_focus = false;
            // An anchor that never comes: the card shows centred once the wait is over, without
            // waiting for the mouse to move (nothing else may be asking for a frame then).
            if scrolling {
                ctx.request_repaint_after_secs(REVEAL_SECS - age);
            } else if waiting_for_anchor {
                ctx.request_repaint(); // the second frame of §5.2's two
            }
            return;
        }

        // Where the card goes. A dialog or menu the anchor sits in is kept clear as a whole.
        let bounds = screen.shrink(8.0);
        let width = card_width(bounds);
        let avoid = found.map(|(_, h)| {
            let container = (h.layer.order > Order::Middle)
                .then(|| ctx.memory(|m| m.area_rect(h.layer.id)))
                .flatten();
            let ring = ring.unwrap_or(h.visible).expand(3.0);
            container.map_or(ring, |c| c.union(ring))
        });
        let full_h = if self.tours.full_h > 0.0 {
            self.tours.full_h
        } else {
            160.0
        };
        let narrow_popup = self
            .popup
            .open
            .as_ref()
            .is_some_and(|p| !(p.preview || p.auto_side));
        let card = vec2(width, full_h);
        let place_in = |bounds: Rect| match avoid {
            Some(a) if narrow_popup => dock(a, card, bounds),
            a => place(a, card, bounds, step.place),
        };
        let mut placement = place_in(bounds);
        // A toast (an error, "Deleted · Undo") stays readable and its buttons reachable: the
        // card goes above it when it would cover it. Toasts sit at the window's bottom. The
        // toast the step points at is its anchor, kept clear already.
        for toast in crate::toast::shown_toasts(ctx) {
            if avoid.is_some_and(|a| a.intersects(toast)) || !placement.rect.intersects(toast) {
                continue;
            }
            let mut above = bounds;
            above.max.y = toast.top() - GAP;
            if above.height() >= tok::CONTROL_H * 2.0 {
                let p = place_in(above);
                if !p.rect.intersects(toast) {
                    placement = p;
                }
            }
        }

        self.tours.placement = Some(placement);
        // The card fades in (a first frame at 0 measures it), moving 4 points toward its anchor.
        let measuring = self.tours.full_h <= 0.0;
        let fade = th::fade_secs(reduce, tok::MOTION_BASE);
        let k = if measuring {
            0.0
        } else if fade <= 0.0 {
            1.0
        } else {
            (age / fade).clamp(0.0, 1.0)
        };
        if k < 1.0 {
            ctx.request_repaint();
        }
        let travel = if reduce || measuring {
            Vec2::ZERO
        } else {
            let away = match placement.side {
                Some(Side::Right) => vec2(4.0, 0.0),
                Some(Side::Left) => vec2(-4.0, 0.0),
                Some(Side::Below) => vec2(0.0, 4.0),
                Some(Side::Above) => vec2(0.0, -4.0),
                None => Vec2::ZERO,
            };
            away * (1.0 - ease_out(k))
        };

        // The first frame measures the whole card (at alpha 0), compact or not.
        let compact = placement.compact && !self.tours.more_open && !measuring;
        let out = draw_card(
            ctx,
            &CardView {
                tour,
                step: run.step(),
                kind: step.kind,
                optional: step.optional,
                phase: run.phase(),
                copy: &copy,
                rect: placement.rect.translate(travel),
                compact,
                show_more: placement.compact,
                menu_open: self.tours.menu_open,
                opacity: k,
                focus_hint: self.card_has_focus(ctx),
                // Docked at the bottom, the card keeps to the bottom edge whatever its height:
                // compact, it is shorter than the full height it was placed with.
                pin_bottom: placement.docked && placement.rect.bottom() >= bounds.bottom() - 0.5,
            },
        );
        if let (Some(caret), Some(side), Some(_)) = (placement.caret, placement.side, out.rect) {
            let layer = LayerId::new(Order::Tooltip, card_id());
            paint_caret(&ctx.layer_painter(layer), caret + travel, side, &pal, k);
        }
        if let Some(r) = out.rect
            && !compact
        {
            let h = r.height();
            // A docked card is wider than one beside its anchor, so the same words make it
            // shorter. That shorter height must not become the height the next frame places
            // with: where the room beside the anchor lies between the two, the card would fit
            // there again, grow, dock again, and jump between the two places on every frame.
            let shorter_docked = placement.docked && h < self.tours.full_h;
            if (h - self.tours.full_h).abs() > 0.5 && !shorter_docked {
                self.tours.full_h = h;
                ctx.request_repaint();
            }
        }
        // The anchor says why it is ringed: its description is the card's body.
        if let (Some((_, h)), Some(body)) = (found, out.body)
            && ctx.has_accesskit_node(h.id)
        {
            ctx.accesskit_node_builder(h.id, |n| n.push_described_by(body.accesskit_id()));
        }
        self.tours.card_ids = out.ids;
        self.tours.primary = out.primary;
        if out.more {
            self.tours.more_open = !self.tours.more_open;
        }
        if out.menu {
            self.tours.menu_open = !self.tours.menu_open;
        }
        if std::mem::take(&mut self.tours.focus_primary)
            && let Some(p) = self.tours.primary
        {
            if !self.card_has_focus(ctx) {
                self.tours.back_focus = ctx.memory(egui::Memory::focused);
            }
            ctx.memory_mut(|m| m.request_focus(p));
        }
        // Where the focus is as the frame ends: next frame's Esc goes by it (`tour_keys`).
        self.tours.card_focus = self.card_has_focus(ctx);
        if out.action == Some(CardAction::ResumeSaving)
            && self.real_store().lock_or_recover().paused
        {
            self.toggle_saving(ctx, true);
        }
        if out.action == Some(CardAction::OpenHub) {
            // As Done would: the tour ends (and practice mode with it), then the hub opens.
            self.tour_input(ctx, Input::Next, true);
            self.open_help();
            return;
        }
        if out.action == Some(CardAction::PutBack) {
            // Put back, then finish as the primary would: from a waiting (optional) step as
            // Skip this step does, else as Done.
            self.put_settings_back();
            let input = if run.phase() == Phase::Waiting {
                Input::SkipStep
            } else {
                Input::Next
            };
            self.tour_input(ctx, input, true);
            return;
        }
        if out.restart {
            // Start over keeps what the settings were when the tour first started.
            let before = self.tours.before.take();
            self.start_tour(ctx, tour, None);
            if before.is_some() {
                self.tours.before = before;
            }
        } else if let Some(input) = out.input {
            self.tour_input(ctx, input, true);
        }
    }
}

/// The ring's stroke, drawn outside its rect.
const RING_STROKE: f32 = 3.0;

/// How long the ring pulses at the start of a Do step: twice, 0.6 s each.
const PULSE_SECS: f32 = 1.2;

/// The ring's alpha `age` seconds into a Do step: 1 → 0.55 → 1, twice, then still.
fn pulse(age: f32) -> f32 {
    if age >= PULSE_SECS || age < 0.0 {
        return 1.0;
    }
    let phase = (age % 0.6) / 0.6;
    1.0 - 0.45 * (std::f32::consts::PI * phase).sin()
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn alpha_u8(k: f32) -> u8 {
    (k.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The ring's rect, 4 points outside the anchor, moving between anchors at `MOTION_BASE` (and
/// jumping with Reduce motion).
///
/// The ring keeps its stroke inside the window: around an anchor at the window's edge (the
/// status bar's Help button) it runs along that edge instead of off it.
fn ring_rect(ctx: &egui::Context, visible: Rect) -> Rect {
    let target = visible
        .expand(4.0)
        .intersect(ctx.content_rect().shrink(RING_STROKE));
    let secs = th::move_secs(th::reduce_motion(ctx), tok::MOTION_BASE);
    let id = Id::unique("tour-ring-rect");
    let v = |i: usize, x: f32| ctx.animate_value_with_time(id.with(i), x, secs);
    Rect::from_min_max(
        pos2(v(0, target.min.x), v(1, target.min.y)),
        pos2(v(2, target.max.x), v(3, target.max.y)),
    )
}

/// The dim over `screen`, with a rounded hole (its rect and corner radius) left clear.
fn dim_mesh(screen: Rect, hole: Option<(Rect, f32)>, color: Color32) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    let Some((h, r)) = hole.map(|(h, r)| (h.intersect(screen), r)) else {
        mesh.add_colored_rect(screen, color);
        return mesh;
    };
    if !h.is_positive() {
        mesh.add_colored_rect(screen, color);
        return mesh;
    }
    let r = r.min(h.width() / 2.0).min(h.height() / 2.0).max(0.0);
    let band = |mesh: &mut egui::Mesh, min: Pos2, max: Pos2| {
        let rect = Rect::from_min_max(min, max);
        if rect.is_positive() {
            mesh.add_colored_rect(rect, color);
        }
    };
    band(&mut mesh, screen.min, pos2(screen.right(), h.top()));
    band(&mut mesh, pos2(screen.left(), h.bottom()), screen.max);
    band(
        &mut mesh,
        pos2(screen.left(), h.top()),
        pos2(h.left(), h.bottom()),
    );
    band(
        &mut mesh,
        pos2(h.right(), h.top()),
        pos2(screen.right(), h.bottom()),
    );
    // The four corners: each the square minus its quarter circle, as a fan from the corner.
    use std::f32::consts::{FRAC_PI_2, PI};
    let corners = [
        (h.left_top(), pos2(h.left() + r, h.top() + r), PI),
        (h.right_top(), pos2(h.right() - r, h.top() + r), 1.5 * PI),
        (h.right_bottom(), pos2(h.right() - r, h.bottom() - r), 0.0),
        (
            h.left_bottom(),
            pos2(h.left() + r, h.bottom() - r),
            FRAC_PI_2,
        ),
    ];
    const SEGMENTS: usize = 8;
    for (corner, center, start) in corners {
        if r <= 0.0 {
            break;
        }
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(corner, color);
        for i in 0..=SEGMENTS {
            let a = start + FRAC_PI_2 * i as f32 / SEGMENTS as f32;
            mesh.colored_vertex(center + r * vec2(a.cos(), a.sin()), color);
        }
        for i in 0..SEGMENTS as u32 {
            mesh.add_triangle(base, base + 1 + i, base + 2 + i);
        }
    }
    mesh
}

/// The caret: a 12 × 6 triangle in `raised`, its two outer edges in `border_subtle`, on the
/// card's edge facing the anchor (`side` is where the card sits, so the caret points the other
/// way).
fn paint_caret(p: &egui::Painter, base: Pos2, side: Side, pal: &th::Pal, k: f32) {
    let half = CARET.x / 2.0;
    let d = CARET.y;
    let (a, b, tip) = match side {
        Side::Right => (
            pos2(base.x + 1.0, base.y - half),
            pos2(base.x + 1.0, base.y + half),
            pos2(base.x - d, base.y),
        ),
        Side::Left => (
            pos2(base.x - 1.0, base.y - half),
            pos2(base.x - 1.0, base.y + half),
            pos2(base.x + d, base.y),
        ),
        Side::Below => (
            pos2(base.x - half, base.y + 1.0),
            pos2(base.x + half, base.y + 1.0),
            pos2(base.x, base.y - d),
        ),
        Side::Above => (
            pos2(base.x - half, base.y - 1.0),
            pos2(base.x + half, base.y - 1.0),
            pos2(base.x, base.y + d),
        ),
    };
    let a8 = alpha_u8(k);
    let edge = if pal.theme == th::ColorTheme::HighContrast {
        pal.border_control
    } else {
        pal.border_subtle
    };
    p.add(egui::Shape::convex_polygon(
        vec![a, tip, b],
        th::alpha(pal.raised, a8),
        egui::Stroke::NONE,
    ));
    let stroke = egui::Stroke::new(1.0, th::alpha(edge, a8));
    p.line_segment([a, tip], stroke);
    p.line_segment([tip, b], stroke);
}

pub(crate) fn card_id() -> Id {
    Id::unique("tour-card")
}

/// What the card shows.
struct CardView<'a> {
    tour: &'a Tour,
    step: usize,
    kind: StepKind,
    /// A Do step that may just be read (`Step::optional`): Next while it waits.
    optional: bool,
    phase: Phase,
    copy: &'a StepCopy,
    rect: Rect,
    /// Only the header, the title and the buttons (the body behind "More").
    compact: bool,
    /// Offer "More" / "Less" (the card is docked over its anchor).
    show_more: bool,
    menu_open: bool,
    opacity: f32,
    focus_hint: bool,
    pin_bottom: bool,
}

/// The coach-mark card (§5.4): header (progress, dots, ···, ×), title, body, the "Try it" line or
/// the success line, and the buttons. A non-modal dialog for a screen reader (§6.2).
fn draw_card(ctx: &egui::Context, v: &CardView) -> CardOut {
    use crate::i18n::{t, tf};
    let pal = th::pal(ctx);
    let n = v.tour.steps.len();
    let step_no = v.step + 1;
    let name = tf(
        "Tour: {}, step {} of {}",
        &[&(v.tour.title)(), &step_no, &n],
    );
    let mut out = CardOut::default();
    let waiting = v.phase == Phase::Waiting;
    let last = v.step + 1 == n;
    let area = egui::Area::new(card_id())
        .order(Order::Tooltip)
        .pivot(if v.pin_bottom {
            egui::Align2::LEFT_BOTTOM
        } else {
            egui::Align2::LEFT_TOP
        })
        .fixed_pos(if v.pin_bottom {
            v.rect.left_bottom()
        } else {
            v.rect.min
        })
        .constrain(false)
        .interactable(true)
        .role(egui::accesskit::Role::Dialog)
        .accessible_name(name)
        .show(ctx, |ui| {
            ui.set_opacity(v.opacity);
            w::popover_frame(&pal).show(ui, |ui| {
                let inner_w = w::popover_inner_width(v.rect.width());
                ui.set_width(inner_w);
                ui.spacing_mut().item_spacing.y = 8.0;
                // Header: "2 of 6", the dots, then ··· and ×.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        egui::RichText::new(tf("{} of {}", &[&step_no, &n]))
                            .font(th::font_at(ui.ctx(), Type::Caption, Weight::Medium))
                            .color(pal.text_tertiary),
                    );
                    w::page_dots(ui, n, v.step, &tf("Step {} of {}", &[&step_no, &n]));
                    // ··· and × at the right edge, in reading (and Tab) order.
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space((ui.available_width() - 2.0 * tok::CONTROL_H).max(0.0));
                    let more = w::ghost_icon_button(ui, Icon::More, "Tour options");
                    let close = th::Hint::hint_action(
                        w::ghost_icon_button(ui, Icon::Close, "Leave tour"),
                        "dialog.cancel",
                    );
                    if more.clicked() {
                        out.menu = true;
                    }
                    if close.clicked() {
                        out.input = Some(Input::Leave);
                    }
                    out.ids.push(more.id);
                    out.ids.push(close.id);
                });
                if v.menu_open {
                    // The header's options, inline: a menu would open under the card, which
                    // sits above every menu.
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let skip =
                        w::menu_item(ui, None, "Skip the tour", None, w::MenuFlags::default());
                    let never = w::menu_item(
                        ui,
                        None,
                        "Don't show tours again",
                        None,
                        w::MenuFlags::default(),
                    );
                    let restart =
                        w::menu_item(ui, None, "Start over", None, w::MenuFlags::default());
                    ui.spacing_mut().item_spacing.y = 8.0;
                    out.ids.extend([skip.id, never.id, restart.id]);
                    if skip.clicked() {
                        out.input = Some(Input::SkipTour);
                    } else if never.clicked() {
                        out.input = Some(Input::StopOffers);
                    } else if restart.clicked() {
                        out.restart = true;
                        out.menu = true;
                    }
                }
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&v.copy.title)
                            .font(th::font_at(ui.ctx(), Type::Heading, Weight::SemiBold))
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
                if !v.compact {
                    let body = ui.add(
                        egui::Label::new(
                            egui::RichText::new(&v.copy.body)
                                .font(th::font_at(ui.ctx(), Type::Body, Weight::Regular))
                                .color(pal.text_secondary),
                        )
                        .wrap(),
                    );
                    ui.ctx().accesskit_node_builder(body.id, |n| {
                        n.set_live(egui::accesskit::Live::Polite);
                    });
                    out.body = Some(body.id);
                    if waiting && let Some((text, keys)) = &v.copy.try_it {
                        let line = ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                egui::RichText::new(text)
                                    .font(th::font_at(ui.ctx(), Type::Body, Weight::Medium))
                                    .color(pal.text_primary),
                            );
                            if !keys.is_empty() {
                                let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
                                // The keycaps go to the next line rather than past the card's
                                // edge (a nested row doesn't wrap by itself).
                                // (`available_width` is the whole row's in a wrapping layout.)
                                let left = ui.max_rect().right() - ui.cursor().min.x;
                                if w::chord_width(ui, &keys) > left {
                                    ui.end_row();
                                }
                                w::chord(ui, &keys);
                            }
                        });
                        let spoken = format!("{text} {}", spoken_keys(keys));
                        line.response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Label, true, spoken.trim())
                        });
                    }
                    if waiting && let Some((label, action)) = &v.copy.action {
                        let r = w::button(ui, Kind::Secondary, label);
                        out.ids.push(r.id);
                        if r.clicked() {
                            out.action = Some(*action);
                        }
                    }
                    if !waiting && let Some(ok) = &v.copy.success {
                        let line = w::status(ui, w::StatusKind::Success, ok);
                        // Read without moving the focus, ending with the way to the card.
                        let said = tf(
                            "Done. {} {}",
                            &[
                                ok,
                                &tf(
                                    "Press {} to go to the tour.",
                                    &[&crate::keymap::key_or_none("tour.card")],
                                ),
                            ],
                        );
                        ui.ctx().accesskit_node_builder(line.id, |n| {
                            n.set_label(said);
                            n.set_live(egui::accesskit::Live::Polite);
                        });
                        out.body = Some(line.id);
                    }
                    // The put-back card (§4.5): what changed during the tour, at most four
                    // lines, above "Put back what I had" and "Keep them".
                    if (!waiting || v.optional)
                        && let Some((title, lines)) = &v.copy.changes
                    {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .font(th::font_at(ui.ctx(), Type::Body, Weight::Medium))
                                    .color(pal.text_primary),
                            )
                            .wrap(),
                        );
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for line in lines.iter().take(4) {
                            ui.horizontal(|ui| {
                                ui.add_space(12.0);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(line)
                                            .font(th::font_at(
                                                ui.ctx(),
                                                Type::Body,
                                                Weight::Regular,
                                            ))
                                            .color(pal.text_secondary),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                        ui.spacing_mut().item_spacing.y = 8.0;
                    }
                    if v.tour.sandbox == SandboxKind::Practice && v.step == 0 {
                        ui.label(
                            egui::RichText::new(t("Practice mode · sample items"))
                                .font(th::font_at(ui.ctx(), Type::Caption, Weight::Regular))
                                .color(pal.text_tertiary),
                        );
                    }
                }
                // The buttons: Skip this step or Back on the left, then More / Less when the card
                // is compact (in the same row, so a compact card stays short), the primary on
                // the right.
                ui.add_space(4.0);
                // A second button once done (W6's "See all tours"): beside the primary when the
                // row has room, else on a row of its own above it (Portuguese is longer).
                // An optional step waits with Next as its primary (and its put-back buttons).
                let reading = !waiting || v.optional;
                let finish = v.copy.finish.as_ref().filter(|_| reading);
                let primary_label =
                    v.copy
                        .primary
                        .as_deref()
                        .unwrap_or(if last { "Done" } else { "Next" });
                let row_w = |finish: &str| {
                    let primary = primary_label;
                    let back = if v.step > 0 {
                        w::button_width(ui, "Back") + 8.0
                    } else {
                        0.0
                    };
                    // A compact card's More / Less sits in the same row.
                    let more = if v.show_more {
                        w::button_width(ui, if v.compact { "More" } else { "Less" }) + 8.0
                    } else {
                        0.0
                    };
                    back + more + w::button_width(ui, finish) + 8.0 + w::button_width(ui, primary)
                };
                let finish_apart = finish.is_some_and(|(label, _)| row_w(label) > inner_w);
                if let Some((label, action)) = finish.filter(|_| finish_apart) {
                    let layout = egui::Layout::right_to_left(egui::Align::Center);
                    ui.allocate_ui_with_layout(vec2(inner_w, tok::CONTROL_H), layout, |ui| {
                        let r = w::button(ui, Kind::Secondary, label);
                        out.ids.push(r.id);
                        if r.clicked() {
                            out.action = Some(*action);
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let left = if !reading && v.kind != StepKind::Look {
                        Some(("Skip this step", Input::SkipStep))
                    } else if v.step > 0 {
                        Some(("Back", Input::Back))
                    } else {
                        None
                    };
                    if let Some((text, input)) = left {
                        let r = w::text_button(ui, text, None);
                        out.ids.push(r.id);
                        if r.clicked() {
                            out.input = Some(input);
                        }
                    }
                    if v.show_more {
                        let label = if v.compact { "More" } else { "Less" };
                        let r = w::text_button(ui, label, None);
                        out.ids.push(r.id);
                        if r.clicked() {
                            out.more = true;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (text, input) = if !reading {
                            ("Show me", Input::ShowMe)
                        } else if waiting {
                            // An optional step moves on unanswered, as Skip this step does.
                            (primary_label, Input::SkipStep)
                        } else {
                            (primary_label, Input::Next)
                        };
                        let r = w::button(ui, Kind::Primary, text);
                        let r = if v.focus_hint {
                            th::Hint::hint_action(r, "dialog.press")
                        } else {
                            r
                        };
                        out.ids.push(r.id);
                        out.primary = Some(r.id);
                        if r.clicked() {
                            out.input = Some(input);
                        }
                        // Left of the primary; drawn after it (right to left), so Tab reaches
                        // it after the primary.
                        if let Some((label, action)) = finish.filter(|_| !finish_apart) {
                            let s = w::button(ui, Kind::Secondary, label);
                            out.ids.push(s.id);
                            if s.clicked() {
                                out.action = Some(*action);
                            }
                        }
                    });
                });
            });
        });
    out.rect = Some(area.response.rect);
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::app::tests::test_app;
    use egui::accesskit::{Live, Role};

    /// Where `a` was drawn in the last frame (`hit` answers for the frame being drawn).
    pub(crate) fn last_hit(ctx: &egui::Context, a: Anchor) -> Option<Hit> {
        hits(ctx)
            .into_iter()
            .find(|(x, _)| *x == a)
            .map(|(_, h)| h)
            .filter(|h| h.visible.is_positive())
    }

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    /// The window sizes the card must work in, as the overlay's bounds (inset 8).
    fn windows() -> Vec<Rect> {
        [
            (1100.0, 680.0),
            (760.0, 480.0),
            (380.0, 480.0),
            (720.0, 480.0),
        ]
        .into_iter()
        .map(|(w, h)| r(0.0, 0.0, w, h).shrink(8.0))
        .collect()
    }

    /// A grid of anchors across `bounds`: small buttons, rows, a tall list.
    fn anchors(bounds: Rect) -> Vec<Rect> {
        let mut out = Vec::new();
        for (w, h) in [(32.0, 32.0), (240.0, 40.0), (120.0, 20.0), (300.0, 400.0)] {
            for fx in [0.0, 0.25, 0.5, 0.75, 1.0] {
                for fy in [0.0, 0.3, 0.5, 0.7, 1.0] {
                    let x = bounds.left() + (bounds.width() - w).max(0.0) * fx;
                    let y = bounds.top() + (bounds.height() - h).max(0.0) * fy;
                    out.push(r(x, y, w.min(bounds.width()), h.min(bounds.height())));
                }
            }
        }
        out
    }

    fn cards(bounds: Rect) -> Vec<Vec2> {
        let w = card_width(bounds);
        [120.0, 180.0, 260.0, 420.0]
            .into_iter()
            .map(|h| vec2(w, h))
            .collect()
    }

    const SIDES: [Side; 4] = [Side::Above, Side::Below, Side::Left, Side::Right];

    /// §9.2: whatever the anchor, card and window, the card never covers the anchor, unless no
    /// placement could avoid it: then it is docked, and compact. Beside an anchor it keeps the
    /// 12-point gap.
    #[test]
    fn card_never_covers_its_anchor() {
        let mut checked = 0;
        for bounds in windows() {
            for a in anchors(bounds) {
                for card in cards(bounds) {
                    for prefer in SIDES {
                        let p = place(Some(a), card, bounds, prefer);
                        if p.rect.intersects(a) {
                            assert!(
                                p.docked && p.compact,
                                "{a:?} {card:?} in {bounds:?}: covered, as {p:?}"
                            );
                        }
                        if let Some(side) = p.side {
                            let gap = match side {
                                Side::Right => p.rect.left() - a.right(),
                                Side::Left => a.left() - p.rect.right(),
                                Side::Below => p.rect.top() - a.bottom(),
                                Side::Above => a.top() - p.rect.bottom(),
                            };
                            assert!(gap >= GAP - 0.01, "{a:?}: {gap} from the anchor");
                        }
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 1000, "{checked}");
    }

    #[test]
    fn card_stays_inside_bounds() {
        for bounds in windows() {
            for a in anchors(bounds) {
                for card in cards(bounds) {
                    for prefer in SIDES {
                        let p = place(Some(a), card, bounds, prefer);
                        assert!(
                            bounds.expand(0.01).contains_rect(p.rect),
                            "{a:?} {card:?}: {p:?} leaves {bounds:?}"
                        );
                        if let Some(c) = p.caret {
                            assert!(p.rect.expand(0.01).contains(c), "the caret is on the card");
                        }
                    }
                }
            }
            let centred = place(None, vec2(320.0, 200.0), bounds, Side::Right);
            assert!(bounds.expand(0.01).contains_rect(centred.rect));
            assert_eq!((centred.caret, centred.docked), (None, false));
        }
        // Width: POPOVER_W, or the whole of a narrower window.
        assert_eq!(card_width(r(0.0, 0.0, 1084.0, 664.0)), tok::POPOVER_W);
        assert_eq!(card_width(r(0.0, 0.0, 300.0, 400.0)), 300.0);
    }

    #[test]
    fn preferred_side_wins_when_it_fits() {
        let bounds = r(8.0, 8.0, 1084.0, 664.0);
        let a = r(500.0, 300.0, 40.0, 32.0);
        let card = vec2(320.0, 180.0);
        for prefer in SIDES {
            let p = place(Some(a), card, bounds, prefer);
            assert_eq!(p.side, Some(prefer));
            assert!(!p.docked && !p.compact);
        }
        // Centred across the anchor, the caret under the anchor's centre.
        let p = place(Some(a), card, bounds, Side::Right);
        assert!((p.rect.center().y - a.center().y).abs() < 0.01);
        assert_eq!(p.caret, Some(pos2(p.rect.left(), a.center().y)));
        // Near an edge: clamped in, the caret still under the anchor (16 from the corners).
        let low = r(500.0, 640.0, 40.0, 24.0);
        let p = place(Some(low), card, bounds, Side::Right);
        assert_eq!(p.rect.bottom(), bounds.bottom());
        assert_eq!(
            p.caret.unwrap().y,
            low.center().y.min(p.rect.bottom() - 16.0)
        );
        // No room on the right (a detail-panel anchor): the opposite side.
        let right = r(1000.0, 300.0, 40.0, 32.0);
        assert_eq!(
            place(Some(right), card, bounds, Side::Right).side,
            Some(Side::Left)
        );
        // Nor left or right: below, then above.
        let wide = r(8.0, 100.0, 1084.0, 40.0);
        assert_eq!(
            place(Some(wide), card, bounds, Side::Right).side,
            Some(Side::Below)
        );
        let wide_low = r(8.0, 500.0, 1084.0, 40.0);
        assert_eq!(
            place(Some(wide_low), card, bounds, Side::Right).side,
            Some(Side::Above)
        );
    }

    #[test]
    fn docks_opposite_the_anchor_when_no_side_fits() {
        // The 380-wide pop-up: no side has room for the card beside a row near the top.
        let bounds = r(8.0, 8.0, 364.0, 464.0);
        let card = vec2(card_width(bounds), 405.0);
        let top_row = r(10.0, 20.0, 360.0, 40.0);
        let p = place(Some(top_row), card, bounds, Side::Right);
        assert_eq!((p.side, p.docked, p.caret), (None, true, None));
        assert_eq!(p.rect.bottom(), bounds.bottom(), "to the bottom");
        assert!(p.rect.width() <= DOCK_MAX_W);
        assert!(
            (p.rect.center().x - bounds.center().x).abs() < 0.01,
            "centred"
        );
        assert!(!p.compact && !p.rect.intersects(top_row));
        let low_row = r(10.0, 420.0, 360.0, 40.0);
        let p = place(Some(low_row), card, bounds, Side::Right);
        assert!(p.docked);
        assert_eq!(
            p.rect.top(),
            bounds.top(),
            "to the top, as the anchor is low"
        );
        assert!(!p.compact && !p.rect.intersects(low_row));
        // `dock` is what the pop-up without its preview always uses.
        assert_eq!(dock(top_row, card, bounds), p_dock(top_row, card, bounds));
    }

    fn p_dock(a: Rect, card: Vec2, bounds: Rect) -> Placement {
        place(Some(a), card, bounds, Side::Below)
    }

    #[test]
    fn compact_when_docked_would_cover() {
        // A very short window, and an anchor across the middle of it.
        let bounds = r(8.0, 8.0, 744.0, 200.0);
        let a = r(8.0, 60.0, 744.0, 80.0);
        let p = place(Some(a), vec2(320.0, 180.0), bounds, Side::Right);
        assert!(p.docked && p.compact);
        assert!(bounds.expand(0.01).contains_rect(p.rect));
        // With room above or below, a docked card isn't compact.
        let p = place(
            Some(r(8.0, 8.0, 744.0, 40.0)),
            vec2(320.0, 420.0),
            r(8.0, 8.0, 744.0, 464.0),
            Side::Right,
        );
        assert!(p.docked && !p.compact);
    }

    /// The dim leaves the hole clear, rounded corners and all, and covers the rest.
    #[test]
    fn dim_leaves_the_hole_clear() {
        let screen = r(0.0, 0.0, 400.0, 300.0);
        let hole = r(100.0, 100.0, 120.0, 40.0);
        let mesh = dim_mesh(screen, Some((hole, 10.0)), Color32::BLACK);
        let covered = |p: Pos2| {
            mesh.indices.chunks(3).any(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].pos);
                let s = |p1: Pos2, p2: Pos2, p3: Pos2| {
                    (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
                };
                let (d1, d2, d3) = (s(p, a, b), s(p, b, c), s(p, c, a));
                let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
                let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
                !(neg && pos)
            })
        };
        assert!(!covered(hole.center()), "the anchor stays clear");
        assert!(!covered(pos2(hole.left() + 10.0, hole.top() + 2.0)));
        assert!(
            covered(pos2(hole.left() + 0.5, hole.top() + 0.5)),
            "a rounded corner"
        );
        for p in [
            pos2(5.0, 5.0),
            pos2(395.0, 295.0),
            pos2(99.0, 120.0),
            pos2(160.0, 141.0),
        ] {
            assert!(covered(p), "{p:?} is dimmed");
        }
        assert_eq!(dim_mesh(screen, None, Color32::BLACK).indices.len(), 6);
    }

    pub(crate) type Node = (Role, String, Rect, Option<Live>);

    /// One frame at `size`; returns the AccessKit nodes as (role, name, bounds, live) and the
    /// focused node's name.
    pub(crate) fn frame(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        size: Vec2,
        events: Vec<egui::Event>,
    ) -> (Vec<Node>, Option<String>) {
        let mut f = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut f));
        out.textures_delta.clear();
        let Some(u) = out.platform_output.accesskit_update.take() else {
            return (Vec::new(), None);
        };
        let focus = u.focus;
        let mut focused = None;
        let nodes = u
            .nodes
            .into_iter()
            .map(|(id, n)| {
                let name = n.label().or(n.value()).unwrap_or_default().to_string();
                if id == focus {
                    focused = Some(name.clone());
                }
                let b = n.bounds().map_or(Rect::NOTHING, |b| {
                    Rect::from_min_max(
                        pos2(b.x0 as f32, b.y0 as f32),
                        pos2(b.x1 as f32, b.y1 as f32),
                    )
                });
                (n.role(), name, b, n.live())
            })
            .collect();
        (nodes, focused)
    }

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    }

    fn f6() -> Vec<egui::Event> {
        key(egui::Key::F6, egui::Modifiers::NONE)
    }

    fn click_at(p: Pos2) -> [Vec<egui::Event>; 2] {
        let button = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        [
            vec![egui::Event::PointerMoved(p), button(true)],
            vec![button(false)],
        ]
    }

    fn demo_step(key: &str) -> usize {
        DEMO.steps.iter().position(|s| s.key == key).unwrap()
    }

    const WIDE: Vec2 = vec2(1100.0, 680.0);

    /// The window size to draw at: the pop-up's own while it is open.
    pub(crate) fn size_for(app: &ShelfApp, window: Vec2) -> Vec2 {
        match &app.popup.open {
            Some(p) => crate::popup::popup_size(p.preview || p.auto_side),
            None => window,
        }
    }

    /// The demo at `step`, after a few frames.
    fn demo_at(step: &str) -> (egui::Context, ShelfApp) {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.open_tour_at(&ctx, &DEMO, demo_step(step), None);
        for _ in 0..4 {
            frame(&ctx, &mut app, WIDE, Vec::new());
        }
        (ctx, app)
    }

    /// No cost when no tour runs: nothing is noted, and nothing is drawn.
    #[test]
    fn anchors_are_noted_only_while_a_tour_runs() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        for _ in 0..3 {
            frame(&ctx, &mut app, WIDE, Vec::new());
        }
        assert!(hits(&ctx).is_empty(), "register returned at once");
        assert!(ctx.memory(|m| m.area_rect(card_id())).is_none(), "no card");
        app.open_tour_at(&ctx, &DEMO, 0, None);
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(last_hit(&ctx, Anchor::HistoryList).is_some());
        app.leave_tour(&ctx);
        assert!(app.tours.run.is_none());
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(hits(&ctx).is_empty(), "none once the tour is left");
    }

    /// §9.4, for the demo: every step's anchor is drawn at the wide and the narrow window (the
    /// pop-up's steps in the pop-up), and the card is inside the window and off the anchor
    /// (unless docked and compact), in English and Portuguese.
    #[test]
    fn every_demo_step_is_drawn_beside_its_anchor() {
        let mut bad = Vec::new();
        for lang in crate::i18n::Language::CONCRETE.iter().copied() {
            for window in [WIDE, vec2(760.0, 480.0)] {
                for (i, step) in DEMO.steps.iter().enumerate() {
                    let ctx = crate::theme::a11y_check::context();
                    let mut app = test_app(&ctx);
                    app.store.lock_or_recover().settings.language = lang;
                    app.open_tour_at(&ctx, &DEMO, i, None);
                    let size = size_for(&app, window);
                    for _ in 0..5 {
                        frame(&ctx, &mut app, size, Vec::new());
                    }
                    let tag = format!("{lang:?} {size:?} {}", step.key);
                    let bounds = Rect::from_min_size(Pos2::ZERO, size);
                    let Some(card) = ctx.memory(|m| m.area_rect(card_id())) else {
                        bad.push(format!("{tag}: no card"));
                        continue;
                    };
                    if !bounds.expand(0.5).contains_rect(card) {
                        bad.push(format!("{tag}: card {card:?} leaves the window"));
                    }
                    if step.anchor.is_empty() {
                        continue;
                    }
                    let target = app.tours.run.as_ref().and_then(Run::target);
                    let Some(h) = step
                        .anchor
                        .iter()
                        .find_map(|a| last_hit(&ctx, a.resolve(target)))
                    else {
                        bad.push(format!("{tag}: none of {:?} drawn", step.anchor));
                        continue;
                    };
                    if !bounds.expand(0.5).contains_rect(h.visible) {
                        bad.push(format!("{tag}: anchor {:?} outside", h.visible));
                    }
                    if app.tours.full_h <= 0.0 {
                        bad.push(format!(
                            "{tag}: the card was never measured, so never shown"
                        ));
                    }
                    let compact = app.tours.placement.is_some_and(|p| p.compact);
                    if card.intersects(h.visible) && !compact {
                        bad.push(format!("{tag}: card {card:?} covers {:?}", h.visible));
                    }
                }
            }
        }
        crate::i18n::set_language(crate::i18n::Language::English);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// §5.3: in the 380-wide pop-up (no preview) the card docks, never beside a row; with the
    /// preview it sits beside the list.
    #[test]
    fn the_narrow_popup_always_docks() {
        for preview in [false, true] {
            let ctx = crate::theme::a11y_check::context();
            let mut app = test_app(&ctx);
            app.store.lock_or_recover().settings.popup_preview = preview;
            app.open_tour_at(&ctx, &DEMO, demo_step("popup"), None);
            let size = size_for(&app, WIDE);
            assert_eq!(size.x, if preview { 720.0 } else { 380.0 });
            for _ in 0..5 {
                frame(&ctx, &mut app, size, Vec::new());
            }
            let p = app.tours.placement.expect("placed");
            assert_eq!(p.docked, !preview, "preview {preview}: {p:?}");
            let card = ctx.memory(|m| m.area_rect(card_id())).unwrap();
            assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(card));
        }
    }

    /// §5.1: the More menu and "Clear history?" are above the dim (`Order::Middle`), so they
    /// show undimmed; the card keeps clear of the whole menu or dialog an anchor is in.
    #[test]
    fn menus_and_dialogs_stay_above_the_dim() {
        for (step, anchor) in [
            ("more-menu", Anchor::DetailSaveToSecrets),
            ("clear-dialog", Anchor::ClearDialogKeepPinned),
        ] {
            // At 760 × 480 the card docks, compact, and keeps to the bottom edge.
            for size in [WIDE, vec2(760.0, 480.0)] {
                let ctx = crate::theme::a11y_check::context();
                let mut app = test_app(&ctx);
                app.open_tour_at(&ctx, &DEMO, demo_step(step), None);
                for _ in 0..5 {
                    frame(&ctx, &mut app, size, Vec::new());
                }
                let h = last_hit(&ctx, anchor)
                    .unwrap_or_else(|| panic!("{step} {size:?}: {anchor:?} drawn"));
                assert!(h.layer.order > Order::Middle, "{step}: {:?}", h.layer.order);
                let container = ctx.memory(|m| m.area_rect(h.layer.id)).unwrap();
                let card = ctx.memory(|m| m.area_rect(card_id())).unwrap();
                assert!(
                    !card.intersects(container),
                    "{step} {size:?}: {card:?} over {container:?}"
                );
            }
        }
        // An anchor in the panels is below the dim: the hole keeps it clear.
        let (ctx, _app) = demo_at("pin");
        assert_eq!(
            last_hit(&ctx, Anchor::DetailPin).unwrap().layer.order,
            Order::Background
        );
    }

    /// §9.3: the card is above "Clear history?" (a modal), and its buttons still take clicks.
    #[test]
    fn card_buttons_work_over_a_modal() {
        let (ctx, mut app) = demo_at("clear-dialog");
        assert!(app.dialogs.confirm_clear, "the dialog is open");
        assert!(
            ctx.memory(egui::Memory::top_modal_layer).is_some(),
            "as a modal"
        );
        let (nodes, _) = frame(&ctx, &mut app, WIDE, Vec::new());
        let next = nodes
            .iter()
            .find(|n| n.0 == Role::Button && n.1 == "Next")
            .expect("the card's Next")
            .2;
        let [down, up] = click_at(next.center());
        frame(&ctx, &mut app, WIDE, down);
        frame(&ctx, &mut app, WIDE, up);
        let run = app.tours.run.as_ref().expect("still running");
        assert_eq!(run.step(), demo_step("clear-dialog") + 1, "Next went on");
        assert!(
            !app.dialogs.confirm_clear,
            "the next step closed the dialog"
        );
    }

    /// §6.1: Esc with the focus in the app and the search empty leaves the tour (instead of
    /// hiding the window); with the focus in the card it leaves too, on any screen, and gives
    /// the focus back.
    #[test]
    fn esc_leaves_the_tour_instead_of_hiding() {
        let (ctx, mut app) = demo_at("list");
        // Focus out of the card first (F6), so Esc reaches History.
        frame(&ctx, &mut app, WIDE, f6());
        assert!(!app.card_has_focus(&ctx));
        assert!(app.history.search.is_empty());
        frame(
            &ctx,
            &mut app,
            WIDE,
            key(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(app.tours.run.is_none(), "Esc left the tour");
        // Esc from the card leaves the tour, whatever the screen behind would do with it
        // (egui drops the focus on Esc before app code runs, so the card goes by the last
        // frame's focus): History with text in its search, Settings, the pop-up.
        let esc = || key(egui::Key::Escape, egui::Modifiers::NONE);
        let (ctx, mut app) = demo_at("list");
        assert!(
            app.card_has_focus(&ctx),
            "a tour starts with the card's primary focused"
        );
        app.history.search = "or".into();
        frame(&ctx, &mut app, WIDE, Vec::new());
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(app.card_has_focus(&ctx));
        frame(&ctx, &mut app, WIDE, esc());
        assert!(app.tours.run.is_none(), "Esc from the card left the tour");
        assert_eq!(app.history.search, "or", "and left the search alone");
        let (ctx, mut app) = demo_at("list");
        app.tab = Tab::Settings;
        // The list isn't on Settings: the card waits half a second for it, then shows centred.
        for _ in 0..34 {
            frame(&ctx, &mut app, WIDE, Vec::new());
        }
        if !app.card_has_focus(&ctx) {
            frame(&ctx, &mut app, WIDE, f6());
            frame(&ctx, &mut app, WIDE, Vec::new());
        }
        assert!(
            app.card_has_focus(&ctx),
            "the card, on Settings, has the focus"
        );
        frame(&ctx, &mut app, WIDE, esc());
        assert!(app.tours.run.is_none(), "Esc from the card on Settings");
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.open_tour_at(&ctx, &DEMO, demo_step("popup"), None);
        let size = size_for(&app, WIDE);
        for _ in 0..4 {
            frame(&ctx, &mut app, size, Vec::new());
        }
        assert!(
            !app.card_has_focus(&ctx),
            "the card never takes focus in the pop-up"
        );
        frame(&ctx, &mut app, size, f6());
        frame(&ctx, &mut app, size, Vec::new());
        assert!(app.card_has_focus(&ctx), "F6 moved into the card");
        frame(&ctx, &mut app, size, esc());
        assert!(app.tours.run.is_none(), "Esc from the card in the pop-up");
        assert!(app.popup.open.is_some(), "and the pop-up stays open");
        // The focus goes back to where it was before F6.
        let (ctx, mut app) = demo_at("pin");
        frame(&ctx, &mut app, WIDE, f6());
        let search = crate::history_ui::history_search_id();
        ctx.memory_mut(|m| m.request_focus(search));
        frame(&ctx, &mut app, WIDE, Vec::new());
        frame(&ctx, &mut app, WIDE, f6());
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(app.card_has_focus(&ctx));
        frame(&ctx, &mut app, WIDE, esc());
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(app.tours.run.is_none());
        assert!(
            ctx.memory(|m| m.has_focus(search)),
            "back to the search field"
        );
        // Esc that clears a search keeps its job.
        let (ctx, mut app) = demo_at("list");
        frame(&ctx, &mut app, WIDE, f6());
        app.history.search = "or".into();
        frame(
            &ctx,
            &mut app,
            WIDE,
            key(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(app.history.search.is_empty() && app.tours.run.is_some());
    }

    /// §6.1: F6 moves the focus into the card's primary button and back to where it was; Tab
    /// stays inside the card.
    #[test]
    fn f6_moves_focus_into_the_card_and_back() {
        let (ctx, mut app) = demo_at("pin");
        let (_, focused) = frame(&ctx, &mut app, WIDE, f6());
        assert_ne!(focused.as_deref(), Some("Show me"), "out of the card");
        let search = crate::history_ui::history_search_id();
        ctx.memory_mut(|m| m.request_focus(search));
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(ctx.memory(|m| m.has_focus(search)));
        frame(&ctx, &mut app, WIDE, f6());
        let (_, focused) = frame(&ctx, &mut app, WIDE, Vec::new());
        assert_eq!(
            focused.as_deref(),
            Some("Show me"),
            "into the card's primary"
        );
        assert!(app.tours.card_focus);
        // Tab from the last button wraps to the first (···), Shift+Tab back to the last.
        frame(
            &ctx,
            &mut app,
            WIDE,
            key(egui::Key::Tab, egui::Modifiers::NONE),
        );
        let (_, focused) = frame(&ctx, &mut app, WIDE, Vec::new());
        assert_eq!(
            focused.as_deref(),
            Some("Tour options"),
            "Tab wraps inside the card"
        );
        frame(
            &ctx,
            &mut app,
            WIDE,
            key(egui::Key::Tab, egui::Modifiers::SHIFT),
        );
        let (_, focused) = frame(&ctx, &mut app, WIDE, Vec::new());
        assert_eq!(focused.as_deref(), Some("Show me"));
        frame(&ctx, &mut app, WIDE, f6());
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(
            ctx.memory(|m| m.has_focus(search)),
            "back to the search field"
        );
        assert!(!app.tours.card_focus);
    }

    /// §6.2: the card is a dialog named after the tour and step, its buttons are named, and
    /// its body (then the success line, with the F6 hint) is a polite live region.
    #[test]
    fn card_is_named_and_live() {
        let (ctx, mut app) = demo_at("pin");
        let (nodes, _) = frame(&ctx, &mut app, WIDE, Vec::new());
        let n = DEMO.steps.len();
        let name = format!("Tour: A look around, step 2 of {n}");
        assert!(
            nodes.iter().any(|x| x.0 == Role::Dialog && x.1 == name),
            "the dialog node {name:?}"
        );
        for b in ["Show me", "Skip this step", "Leave tour", "Tour options"] {
            assert!(
                nodes.iter().any(|x| x.0 == Role::Button && x.1 == b),
                "button {b:?}"
            );
        }
        assert!(
            nodes.iter().any(|x| x.1 == format!("Step 2 of {n}")),
            "the dots"
        );
        assert!(
            nodes
                .iter()
                .any(|x| x.3 == Some(Live::Polite) && x.1.contains("Pin an item")),
            "the body is live"
        );
        // The person pins it: the success line is read, with the way to the card.
        let id = app
            .tours
            .run
            .as_ref()
            .and_then(Run::target)
            .expect("a target");
        app.toggle_pin(id);
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert_eq!(app.tours.run.as_ref().unwrap().phase(), Phase::Done);
        let (nodes, _) = frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(
            nodes.iter().any(|x| x.3 == Some(Live::Polite)
                && x.1 == "Done. Pinned. It stays at the top. Press F6 to go to the tour."),
            "the success line is live"
        );
        assert!(nodes.iter().any(|x| x.0 == Role::Button && x.1 == "Next"));
        assert!(nodes.iter().any(|x| x.0 == Role::Button && x.1 == "Back"));
    }

    /// The demo goes from start to end with its buttons, and saves no progress.
    #[test]
    fn the_demo_runs_to_the_end_and_saves_nothing() {
        let (ctx, mut app) = demo_at("list");
        let before = app.store.lock_or_recover().settings.tours.clone();
        for _ in 0..40 {
            let Some(run) = &app.tours.run else {
                break;
            };
            let input = if run.phase() == Phase::Waiting {
                Input::ShowMe
            } else {
                Input::Next
            };
            app.tour_input(&ctx, input, true);
            for _ in 0..3 {
                let size = size_for(&app, WIDE);
                frame(&ctx, &mut app, size, Vec::new());
            }
        }
        assert!(app.tours.run.is_none(), "finished");
        assert!(app.popup.open.is_none() && !app.dialogs.confirm_clear);
        assert_eq!(app.store.lock_or_recover().settings.tours, before);
    }

    static PRACTICE_STEPS: [tours::Step; 2] = [
        tours::Step {
            key: "first",
            anchor: &[Anchor::HistoryList],
            setup: |app, _| {
                app.demo_select(|c| c.text().is_some() && c.sensitive.is_none());
            },
            ..tours::Step::BLANK
        },
        tours::Step {
            key: "second",
            ..tours::Step::BLANK
        },
    ];

    /// A practice tour for the overlay's tests. Every id now has a catalogue tour, so the
    /// tests that run it plug it in for themselves (`add_test_tour`), standing in for the menu
    /// tour in that test only.
    pub(super) static PRACTICE: Tour = Tour {
        id: TourId::Menu,
        title: || "The menu",
        rev: 1,
        sandbox: SandboxKind::Practice,
        offer_on: None,
        steps: &PRACTICE_STEPS,
    };

    /// A practice tour runs in practice mode (T3): progress goes to the real store, the
    /// sandbox follows the step and its target, and every way out ends practice mode, the
    /// overlay's own buttons and practice mode's (its banner, the tray, quitting) alike.
    #[test]
    fn practice_tours_run_in_practice_mode() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        let real = std::sync::Arc::clone(&app.store);
        crate::tour_catalogue::tests::add_test_tour(&PRACTICE);
        app.start_tour(&ctx, &PRACTICE, None);
        assert!(app.practising(), "practice mode is on");
        assert!(
            !std::sync::Arc::ptr_eq(&app.store, &real),
            "the practice store is swapped in"
        );
        let progress = |_: &ShelfApp| real.lock_or_recover().settings.tours.progress(PRACTICE.id);
        assert_eq!(
            progress(&app),
            tours::Progress::InProgress {
                step: "first".into()
            },
            "recorded in the real store"
        );
        let sandbox = app.practice.as_ref().unwrap();
        assert!(
            sandbox.target.is_some(),
            "the step's target never expires under it"
        );
        assert_eq!(sandbox.target, app.tours.run.as_ref().unwrap().target());
        frame(&ctx, &mut app, WIDE, Vec::new());
        app.tour_input(&ctx, Input::Next, true);
        assert_eq!(
            app.practice.as_ref().unwrap().progress,
            tours::Progress::InProgress {
                step: "second".into()
            }
        );
        app.tour_input(&ctx, Input::Next, true);
        assert!(
            app.tours.run.is_none() && !app.practising(),
            "Done ends practice mode"
        );
        assert!(std::sync::Arc::ptr_eq(&app.store, &real));
        assert_eq!(progress(&app), tours::Progress::Done);
        // Left from outside (the practice banner's Leave tour): the run ends with it.
        crate::tour_catalogue::tests::add_test_tour(&PRACTICE);
        app.start_tour(&ctx, &PRACTICE, None);
        frame(&ctx, &mut app, WIDE, Vec::new());
        app.leave_practice_keeping_place();
        frame(&ctx, &mut app, WIDE, Vec::new());
        assert!(app.tours.run.is_none(), "the run ended with practice mode");
        assert_eq!(
            progress(&app),
            tours::Progress::InProgress {
                step: "first".into()
            }
        );
        // × on the card: left, resumable, and out of practice mode.
        crate::tour_catalogue::tests::add_test_tour(&PRACTICE);
        app.start_tour(&ctx, &PRACTICE, None);
        app.leave_tour(&ctx);
        assert!(!app.practising() && std::sync::Arc::ptr_eq(&app.store, &real));
    }

    #[test]
    fn the_hook_names_a_step_by_number_or_key() {
        use crate::screenshot::tour_step_index;
        assert_eq!(tour_step_index(&DEMO, "1"), Some(0));
        assert_eq!(tour_step_index(&DEMO, "4"), Some(3));
        assert_eq!(tour_step_index(&DEMO, "clear-dialog"), Some(3));
        assert_eq!(tour_step_index(&DEMO, "0"), None);
        assert_eq!(tour_step_index(&DEMO, "99"), None);
        assert_eq!(tour_step_index(&DEMO, "nope"), None);
        assert!(catalogue("demo").is_some() && catalogue("no-such-tour").is_none());
    }

    #[test]
    fn the_ring_pulses_twice_then_stays() {
        assert_eq!(pulse(0.0), 1.0);
        assert!((pulse(0.3) - 0.55).abs() < 0.01);
        assert!((pulse(0.9) - 0.55).abs() < 0.01);
        assert_eq!(pulse(1.2), 1.0);
        assert_eq!(pulse(5.0), 1.0);
        assert_eq!(
            spoken_keys(&["⇧".into(), "⌘".into(), "V".into()]),
            "Shift Command V"
        );
    }

    /// While a step waits for an anchor that isn't drawn, the overlay asks for a frame by the
    /// end of the wait, so the card shows (centred) without the mouse moving: a Look step asks
    /// for no other frame (no pulse), and neither does any step with Reduce motion.
    #[test]
    fn waiting_for_a_missing_anchor_asks_for_a_frame() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        app.open_tour_at(&ctx, &DEMO, demo_step("list"), None);
        frame(&ctx, &mut app, WIDE, Vec::new());
        // The step starts again on Settings, where its list isn't drawn.
        app.tab = Tab::Settings;
        app.tours.step_at = None;
        app.tours.missing = 0;
        app.tours.placement = None;
        let soonest = std::sync::Arc::new(std::sync::Mutex::new(None::<std::time::Duration>));
        let s = soonest.clone();
        ctx.set_repaint_observer(move |i| {
            let mut s = s.lock().unwrap();
            *s = Some(s.map_or(i.delay, |d| d.min(i.delay)));
        });
        for _ in 0..60 {
            *soonest.lock().unwrap() = None;
            frame(&ctx, &mut app, WIDE, Vec::new());
            if app.tours.placement.is_some() {
                return;
            }
            let next = soonest.lock().unwrap().map(|d| d.as_secs_f32());
            assert!(
                next.is_some_and(|d| d <= REVEAL_SECS),
                "the card waits for an anchor with the next frame at {next:?}"
            );
        }
        panic!("the card never showed");
    }
}
