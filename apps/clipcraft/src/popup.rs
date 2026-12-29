//! Quick pop-up: when the shortcut is pressed (and Settings → General says so), the window turns
//! into a small borderless list — search, pick, paste, gone — like a menu. Ideas from Maccy:
//! a preview panel with details, search modes with highlighted matches, app icons, color
//! swatches, picture thumbnails, keys to pin / delete / preview, and a footer.
//!
//! Slate (spec §6.7, `05-01` … `05-07`): one header row (search, History / Snippets / Symbols as
//! icon segments, Preview, Window), the window's list rows, the window's detail panel on the
//! right (`detail.rs`), one 32-point footer, and the shortcut strip over the bottom while ⌘ is
//! held. The Symbols tab (#428) has a grid of its own instead of rows: `popup/symbols.rs`.

use crate::app::{How, Pick, ShelfApp};
use crate::detail::{GAP, PAD, Tile};
use crate::icons::Icon;
use crate::platform;
use crate::store::{self, Clip, ClipData, Highlight, PopupPosition};
use crate::sync::LockExt;
use crate::theme::{self as th, Hint, Step, Weight, alpha, tok};
use crate::widgets::{self, BadgeKind, Kind, RowSpec, TileKind};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Key, Layout, Modifiers, Rect, RichText, Sense,
    Stroke, StrokeKind, UiBuilder, ViewportCommand, pos2, vec2,
};

/// The quick pop-up's state.
#[derive(Default)]
pub(crate) struct PopupState {
    /// The quick pop-up, while the window is showing as one.
    pub(crate) open: Option<Popup>,
    /// Where the full window was before it turned into the pop-up: its frame's position and
    /// its content's size (see `full_geom`).
    pub(crate) saved_geom: Option<egui::Rect>,
    /// Frames to wait before showing the pop-up (lets the resize land first).
    pub(crate) show_in: u8,
    /// The folder the pop-up should open on (set just before opening it).
    pub(crate) folder: Option<u64>,
    /// The text field of ClipCraft's own window that had the focus as the pop-up opened: a pick
    /// goes into it (#382, `own_paste`).
    pub(crate) own: Option<crate::own_paste::Field>,
    /// The picks in hand are not all plain text: a pick into a field is only copied. Set by the
    /// joined paste, taken by `queue_own_insert`.
    pub(crate) own_declined: bool,
    /// What the pick left for that field: the text, and how far back the cursor goes.
    pub(crate) own_insert: Option<(String, usize)>,
    /// The pick's snippet has `{selection}`, which is empty in a field of our own window.
    pub(crate) own_selection_note: bool,
    /// What is left to do for the field once the full window is back.
    pub(crate) own_pending: Option<crate::own_paste::Pending>,
}

/// The list column (`POPUP_LIST_W`, spec §2.3) and the detail panel beside it (`DETAIL_W`).
const LIST_W: f32 = 380.0;
const PREVIEW_W: f32 = tok::DETAIL_W;
const POPUP_H: f32 = 480.0;
pub(crate) const FULL_MIN: egui::Vec2 = egui::Vec2::new(620.0, 420.0);
/// The list column's padding.
const EDGE: f32 = 12.0;

/// The pop-up's search box.
pub(crate) fn popup_search_id() -> egui::Id {
    egui::Id::unique("popup-search")
}

/// The pop-up's keys in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PopupKeys {
    pub up: bool,
    pub down: bool,
    pub enter: bool,
    /// ⇧⏎: use the item as plain text, as in History (Q2 of docs/specs/shortcuts.md).
    pub plain_enter: bool,
    pub copy_only: bool,
    pub esc: bool,
    pub tab: bool,
    pub pin: bool,
    pub delete: bool,
    pub show: bool,
    pub secret: bool,
    /// ⌘L, ⇧⌘L, ⇧⌘M on a link (#222).
    pub link: Option<crate::app::LinkAction>,
    /// ⇧⌘H, ⇧⌘R, ⇧⌘G on a colour (#219).
    pub color: Option<clipcraft_color::Format>,
    /// ⇧⌘A: open "Paste as" (#224).
    pub transform: bool,
    /// ⇧⌘O: paste the picked items one by one (#257).
    pub queue: bool,
    pub preview: bool,
    pub clear: bool,
    pub settings: bool,
    /// F1 (⌘? on a Mac): Help is in the full window (docs/specs/tours.md §6.1).
    pub help: bool,
    /// ⌘F (Ctrl+F): the focus goes to the search field and selects its text (#247).
    pub find: bool,
    /// ⇧↑ ⇧↓ grow or shrink the range of picked snippets, ⌘↑ ⌘↓ (Ctrl) move the cursor
    /// without changing it, ⇧Space picks or unpicks the snippet under the cursor (#248).
    pub range_up: bool,
    pub range_down: bool,
    pub step_up: bool,
    pub step_down: bool,
    pub toggle: bool,
    /// The open shortcut with ⇧ (or ⌥) added: one item back, wrapping at the top (#231).
    pub step_back: bool,
    /// h / l with "Vim keys in lists": the tab before (-1) or after (1) this one (#231).
    pub go_tab: Option<i8>,
    pub quick: Option<usize>,
}

/// What the pop-up reads besides its fixed keys (#231).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PopupNav {
    pub nav: crate::keys::Nav,
    /// The key and modifiers that step back: the open shortcut of this tab with ⇧ or ⌥ added.
    pub back: Option<(Key, Modifiers)>,
}

impl PopupKeys {
    /// How many keys were pressed (for tests: one key, one action).
    #[cfg(test)]
    fn count(&self) -> usize {
        let flags = [
            self.up,
            self.down,
            self.enter,
            self.plain_enter,
            self.copy_only,
            self.esc,
            self.tab,
            self.pin,
            self.delete,
            self.show,
            self.secret,
            self.link.is_some(),
            self.color.is_some(),
            self.preview,
            self.clear,
            self.settings,
            self.help,
            self.find,
            self.range_up,
            self.range_down,
            self.step_up,
            self.step_down,
            self.toggle,
            self.step_back,
        ];
        flags.iter().filter(|f| **f).count()
            + self.quick.is_some() as usize
            + self.go_tab.is_some() as usize
    }

    /// Anything beyond moving up and down: it ends "paste when I let go" (#231).
    fn is_more_than_moving(&self) -> bool {
        PopupKeys {
            up: false,
            down: false,
            step_back: false,
            ..*self
        } != PopupKeys::default()
    }
}

/// Read the pop-up's keys. They are the window's (#31): ⌘P pin, ⌘⌫ or Delete delete, ⌘I show /
/// hide, ⌘S Save to Secrets (Ctrl outside the Mac). The old Maccy-style ⌥P and ⌥⌫ still work,
/// unlisted. The delete keys are left to the search box while there is text in it (#60). Runs
/// before the box is drawn, so taking a key here keeps it from the text.
#[cfg(test)]
pub(crate) fn take_popup_keys(ctx: &egui::Context, search: &str) -> PopupKeys {
    take_popup_keys_with(ctx, search, PopupNav::default())
}

/// [`take_popup_keys`] with the extra ways to move (#231): ⌃N ⌃P on a Mac, j k h l when the
/// setting is on, and the open shortcut with ⇧ for one item back.
pub(crate) fn take_popup_keys_with(
    ctx: &egui::Context,
    search: &str,
    extra: PopupNav,
) -> PopupKeys {
    let clear = crate::keys::take_clear_key(ctx);
    // F1 edits no text, so it works from any field, as in the window.
    let help = crate::keys::take_help_key(ctx);
    // ⌘F goes to the search field from anywhere, a row, a chip or another field (#247).
    let find = crate::keys::take_find(ctx, popup_search_id(), search);
    // Any other text field keeps the list's keys (#182). Esc there only ends the editing: it is
    // taken so nothing else acts on it, and the pop-up stays open (#184).
    if crate::keys::other_text_focused(ctx, Some(popup_search_id())) {
        crate::keymap::take(ctx, "list.escape");
        return PopupKeys {
            clear,
            help,
            find,
            ..PopupKeys::default()
        };
    }
    // The key that switches History and Snippets can be changed (Q7), and with Tab given up,
    // Tab moves between the pop-up's controls.
    let typing = ctx.text_edit_focused();
    let (tab, preview, settings) = ctx.input_mut(|i| {
        (
            crate::keymap::take_in(i, "popup.switch", typing),
            crate::keymap::take_in(i, "popup.preview", typing),
            crate::keymap::take_in(i, "window.settings", typing),
        )
    });
    let delete = crate::history_ui::take_list_keys(
        ctx,
        popup_search_id(),
        search,
        &["list.delete"],
        Some(clipcraft_keymap::Scope::Popup),
    );
    // ⇧Space picks the snippet under the cursor, on every system (Q3); in the search field it
    // only works while the field is empty, since it types a space otherwise.
    let search_focused = ctx.memory(|m| m.has_focus(popup_search_id()));
    let toggle_ok = !ctx.text_edit_focused() || (search_focused && search.is_empty());
    let step_back = extra
        .back
        .is_some_and(|(key, mods)| crate::keys::take_combo(ctx, key, mods));
    // ⇧⏎ pastes as plain text, as in History (Q2). Taken before the plain Enter below, which
    // egui would also match; from the search box too, where Enter uses the item.
    // The pop-up has no "Paste and delete", so the setting that gives that key to History does
    // not reach it.
    let popup_state = clipcraft_keymap::State {
        shift_paste_deletes: false,
        ..crate::keymap::state(false)
    };
    let plain_enter = ctx.input_mut(|i| {
        crate::keymap::take_with(
            i,
            "history.paste_plain",
            &popup_state,
            Some(clipcraft_keymap::Scope::Popup),
        )
    });
    let moved = crate::keys::take_nav_keys(ctx, extra.nav, search);
    let keys = ctx.input_mut(|i| {
        use crate::keymap::{take_in, take_scoped};
        let range_up = take_in(i, "list.range_up", false);
        let range_down = take_in(i, "list.range_down", false);
        let step_up = take_in(i, "list.step_up", false);
        let step_down = take_in(i, "list.step_down", false);
        let toggle = toggle_ok && take_in(i, "list.toggle", false);
        let mut k = PopupKeys {
            link: None,
            color: None,
            transform: false,
            queue: false,
            clear,
            delete,
            find,
            range_up,
            range_down,
            step_up,
            step_down,
            toggle,
            step_back,
            plain_enter,
            go_tab: if moved.left {
                Some(-1)
            } else if moved.right {
                Some(1)
            } else {
                None
            },
            up: moved.up,
            down: moved.down,
            copy_only: take_in(i, "list.copy_only", false),
            enter: take_in(i, "list.use", false),
            esc: take_in(i, "list.escape", false),
            tab,
            pin: take_scoped(i, "history.pin", false, clipcraft_keymap::Scope::Popup),
            show: take_in(i, "history.show", false),
            secret: take_in(i, "history.to_secrets", false),
            preview,
            settings,
            help,
            quick: None,
        };
        k.link = crate::keys::link_key_in(i);
        k.color = crate::keys::color_key_in(i);
        k.transform = crate::transform_ui::transform_key_in(i);
        k.queue = crate::queue::queue_key_in(i);
        for (n, id) in crate::keys::QUICK.iter().enumerate() {
            if take_in(i, id, false) {
                k.quick = Some(n);
            }
        }
        k
    });
    if keys.up || keys.down || keys.range_up || keys.range_down || keys.step_up || keys.step_down {
        crate::keys::keep_focus(ctx);
    }
    keys
}

/// The pop-up's size: the 380-point list, plus the 340-point detail panel when it is open.
pub fn popup_size(preview: bool) -> egui::Vec2 {
    vec2(if preview { LIST_W + PREVIEW_W } else { LIST_W }, POPUP_H)
}

/// The size a `--screenshot` run gives the pop-up's window, in screen points: what the real window
/// would have, `popup_size` in points times the interface `scale` (egui multiplies points by the
/// zoom), unless `explicit` (`CLIPCRAFT_SIZE`) asks for another one. Without it the window
/// kept the size of the first frame, before the zoom applied (#417).
pub fn popup_shot_size(preview: bool, scale: f32, explicit: Option<egui::Vec2>) -> egui::Vec2 {
    explicit.unwrap_or_else(|| popup_size(preview) * scale.clamp(0.8, 1.4))
}

/// How tall a pop-up row is: `ROW_H` × density, and for a picture tall enough for its thumbnail
/// at the size chosen in Settings → Pop-up → Pictures in the list (`image_h`, Small 28, Medium
/// 40, Large 72 or a custom size, kept between 24 and 120) with 4 points above and below.
pub fn popup_row_height(image: bool, image_h: u32, density: f32) -> f32 {
    let base = (tok::ROW_H * density).max(tok::CONTROL_H);
    if image {
        base.max(picture_height(image_h) + 8.0)
    } else {
        base
    }
}

/// The thumbnail's height for the picture-size setting.
fn picture_height(image_h: u32) -> f32 {
    (image_h as f32).clamp(24.0, 120.0)
}

/// Where a picture row's thumbnail goes: from the tile's left edge, `image_h` tall (never taller
/// than the row allows), its aspect kept and at most 160 wide, vertically centred.
pub fn thumbnail_rect(tile: Rect, row: Rect, size: egui::Vec2, image_h: u32) -> Rect {
    let h = picture_height(image_h)
        .min(row.height() - 8.0)
        .max(tok::TILE);
    let s = (h / size.y.max(1.0)).min(160.0 / size.x.max(1.0));
    let sz = vec2((size.x * s).max(8.0), (size.y * s).max(8.0));
    Rect::from_min_size(pos2(tile.left(), row.center().y - sz.y / 2.0), sz)
}

/// The six keys of the pop-up's strip, in two columns (spec §6.9, `05-06`); the rest are in
/// Settings → Shortcuts ("All shortcuts…").
pub fn strip_lines(auto_paste: bool) -> Vec<(String, &'static str)> {
    let t = crate::i18n::t;
    let quick = if auto_paste {
        t("Paste item 1–9")
    } else {
        t("Copy item 1–9")
    };
    let mut out = Vec::new();
    out.extend(
        crate::keymap::shown("list.use").map(|k| (k, t(crate::app::enter_label(auto_paste)))),
    );
    out.extend(crate::keymap::shown("list.copy_only").map(|k| (k, t("Copy only"))));
    out.extend(crate::keymap::run_label(&crate::keys::QUICK).map(|k| (k, quick)));
    out.extend(
        crate::keymap::shown("popup.switch").map(|k| (k, t("History / Snippets / Symbols"))),
    );
    out.extend(crate::keymap::shown("popup.preview").map(|k| (k, t("Preview panel"))));
    out.extend(crate::keymap::shown("list.escape").map(|k| (k, t("Close"))));
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PopupTab {
    History,
    Snippets,
    /// Emoji and symbols to search and paste (#428), drawn by `symbols`.
    Symbols,
}

impl PopupTab {
    /// The tabs in the order of their buttons.
    const ALL: [PopupTab; 3] = [PopupTab::History, PopupTab::Snippets, PopupTab::Symbols];

    /// The tab `delta` places on (the Tab key goes round: `wrap`), or this one at the ends.
    pub(crate) fn step(self, delta: i8, wrap: bool) -> PopupTab {
        let at = Self::ALL.iter().position(|t| *t == self).unwrap_or(0) as i32;
        let n = Self::ALL.len() as i32;
        let to = at + i32::from(delta);
        let to = if wrap {
            to.rem_euclid(n)
        } else {
            to.clamp(0, n - 1)
        };
        Self::ALL[to as usize]
    }
}

pub struct Popup {
    pub tab: PopupTab,
    /// The group the Symbols tab shows while nothing is searched (#428).
    pub shelf: crate::symbols::Shelf,
    /// How many cells a row of the Symbols grid held when it was last drawn, for ← → ↑ ↓.
    pub grid_cols: usize,
    pub search: String,
    /// The filters that left the search text as chips (#424), on the History tab.
    pub chips: Vec<clipcraft_search::filter::Filter>,
    pub sel: usize,
    /// The pop-up has had keyboard focus at least once (so losing it means "dismiss").
    pub focus_seen: bool,
    pub focus_search: bool,
    /// ⌘F showed the search field although Settings → Pop-up has it off (#247): it stays until
    /// the pop-up closes.
    pub find_shown: bool,
    /// The snippets picked together on the Snippets tab (#248), in pick order.
    pub picks: clipcraft_selection::Selection,
    pub preview: bool,
    /// Show only this snippet folder (opened with the folder's own shortcut).
    pub folder: Option<u64>,
    /// The item the selection is resting on, and since when (to show a snippet's description
    /// after a moment).
    pub rest_key: Option<u64>,
    pub rest_since: f64,
    /// The side panel was opened by the pop-up itself, to show a description.
    pub auto_side: bool,
    /// How far the window moved sideways to make room for the side panel (to move it back).
    pub side_shift: f32,
    /// Bring the selected row into view on the next frame (the strip appeared or changed).
    pub reveal_sel: bool,
    /// "Paste when I let go of the shortcut keys" is watching the keyboard (#231).
    pub release: Option<crate::hotkeys::ReleaseWatch>,
}

impl Popup {
    /// Note which item is selected now; returns how long the selection has rested on it.
    pub fn rest(&mut self, key: Option<u64>, now: f64) -> f64 {
        if self.rest_key != key {
            self.rest_key = key;
            self.rest_since = now;
        }
        now - self.rest_since
    }
}

/// How far a pop-up at `outer` moves to make room for the side panel on its right: not at all,
/// unless that would run past the right edge of the screen. `screen` is the one under the
/// pointer; when the pop-up is on another screen (opened at its last position or under the
/// menu-bar icon), it doesn't move, so it can never jump onto a screen beside it (#69).
pub fn side_shift(outer: egui::Rect, screen: Option<egui::Rect>) -> f32 {
    let Some(s) = screen.filter(|s| s.contains(outer.center())) else {
        return 0.0;
    };
    let over = outer.right() + PREVIEW_W - (s.right() - 8.0);
    if over <= 0.0 {
        0.0
    } else {
        -over.min((outer.left() - s.left()).max(0.0))
    }
}

/// Is it time to open the side panel with the snippet's description?
pub fn description_due(has_description: bool, delay_secs: u32, rested: f64) -> bool {
    has_description && delay_secs > 0 && rested >= delay_secs as f64
}

/// What the search field's placeholder says: the scope it searches (spec §6.7), the folder's
/// name when the pop-up was opened on one folder.
pub fn search_hint(tab: PopupTab, folder: Option<&str>) -> String {
    match (tab, folder) {
        (PopupTab::Snippets, Some(name)) => crate::i18n::tf("Search {}", &[&name]),
        (PopupTab::Snippets, None) => crate::i18n::t("Search snippets").to_string(),
        (PopupTab::History, _) => crate::i18n::t("Search history").to_string(),
        (PopupTab::Symbols, _) => crate::i18n::t("Search symbols").to_string(),
    }
}

/// One pickable line in the pop-up.
#[derive(Clone)]
enum Entry {
    Clip(Clip),
    Snippet {
        id: u64,
        folder: String,
        title: String,
        content: String,
        image: bool,
        lang: Option<crate::code::Lang>,
        description: String,
    },
}

impl Entry {
    /// The id of the item or snippet the row stands for.
    fn id(&self) -> u64 {
        match self {
            Entry::Clip(c) => c.id,
            Entry::Snippet { id, .. } => *id,
        }
    }
}

/// Text with the matched parts highlighted, on one line of at most `max_w` points that ends in
/// "…" when the text is longer (#33: titles used to be cut off mid-letter).
fn highlighted(
    text: &str,
    query: &crate::search::Query,
    st: &store::Settings,
    font: egui::FontId,
    base: Color32,
    hi: Color32,
    max_w: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let plain = egui::TextFormat {
        font_id: font,
        color: base,
        ..Default::default()
    };
    let ranges = if st.highlight == Highlight::Off {
        Vec::new()
    } else {
        query.find(text).unwrap_or_default()
    };
    let mut at = 0;
    for r in ranges {
        if r.start < at
            || r.end > text.len()
            || !text.is_char_boundary(r.start)
            || !text.is_char_boundary(r.end)
        {
            continue;
        }
        job.append(&text[at..r.start], 0.0, plain.clone());
        let mut f = plain.clone();
        match st.highlight {
            Highlight::Color => {
                f.color = hi;
                f.background = alpha(hi, 40);
            }
            Highlight::Underline => f.underline = Stroke::new(1.5, hi),
            Highlight::Off => {}
        }
        job.append(&text[r.start..r.end], 0.0, f);
        at = r.end;
    }
    job.append(&text[at..], 0.0, plain);
    job.wrap.max_width = max_w.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    job
}

/// Colour everything of `job` from byte `from` on in `color`, except what a search match already
/// coloured (a link's path, shown quietly after its host). Sections that straddle `from` are cut
/// in two.
fn quiet_tail(job: &mut egui::text::LayoutJob, from: usize, color: Color32, base: Color32) {
    let old = std::mem::take(job);
    job.wrap = old.wrap;
    job.halign = old.halign;
    job.justify = old.justify;
    for s in &old.sections {
        let (start, end) = (s.byte_range.start.0, s.byte_range.end.0);
        let cut = from.clamp(start, end);
        for (range, quiet, space) in [
            (start..cut, false, s.leading_space),
            (
                cut..end,
                true,
                if cut == start { s.leading_space } else { 0.0 },
            ),
        ] {
            if range.is_empty() {
                continue;
            }
            let mut format = s.format.clone();
            if quiet && format.color == base {
                format.color = color;
            }
            job.append(&old.text[range], space, format);
        }
    }
}

/// The full window's place and size to put back after the pop-up, in the terms the restore
/// sends them: `min` is the frame's top-left (what `OuterPosition` sets) and the size is the
/// content's (what `InnerSize` sets). Taking the frame's size, title bar included, as the
/// content's grew the window by the title bar on every open and close (#174).
fn full_geom(v: &egui::ViewportInfo) -> Option<egui::Rect> {
    Some(egui::Rect::from_min_size(
        v.outer_rect?.min,
        v.inner_rect?.size(),
    ))
}

/// The full window's frame, size and place, kept while the window is hidden at the pop-up's
/// size (#348): `platform::show` sends it before the window appears.
#[derive(Clone, Copy, Default)]
struct PendingFullLayout {
    rect: Option<egui::Rect>,
    since: f64,
}

fn pending_full_layout_id() -> egui::Id {
    egui::Id::unique("clipcraft-pending-full-layout")
}

fn keep_full_layout_for_show(ctx: &egui::Context, rect: egui::Rect) {
    let since = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        d.insert_temp(
            pending_full_layout_id(),
            PendingFullLayout {
                rect: Some(rect),
                since,
            },
        )
    });
}

fn take_pending_full_layout(ctx: &egui::Context) -> Option<egui::Rect> {
    let id = pending_full_layout_id();
    ctx.data_mut(|d| d.remove_temp::<PendingFullLayout>(id))
        .and_then(|p| p.rect)
}

fn pending_full_layout_since(ctx: &egui::Context) -> Option<f64> {
    ctx.data(|d| d.get_temp::<PendingFullLayout>(pending_full_layout_id()))
        .map(|p| p.since)
}

/// Is the full layout waiting for the next show?
pub(crate) fn full_layout_pending(ctx: &egui::Context) -> bool {
    pending_full_layout_since(ctx).is_some()
}

/// Send the full layout that was kept while the window was hidden, if there is one. Called by
/// `platform::show` ahead of the command that shows the window.
pub(crate) fn apply_pending_full_layout(ctx: &egui::Context) {
    if let Some(rect) = take_pending_full_layout(ctx) {
        send_full_layout(ctx, rect);
    }
}

/// Frame back, minimum, size and place of the full window.
fn send_full_layout(ctx: &egui::Context, rect: egui::Rect) {
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
    ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(FULL_MIN));
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(rect.size().max(FULL_MIN)));
    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(rect.min));
}

/// The row after stepping `delta` from `sel` among `n`, wrapping round at the ends (#231).
pub(crate) fn wrap_step(sel: usize, n: usize, delta: i32) -> usize {
    if n == 0 {
        return 0;
    }
    (sel.min(n - 1) as i64 + i64::from(delta)).rem_euclid(n as i64) as usize
}

/// What the pop-up's footer and header asked for this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ask {
    Preview,
    Window,
    Settings,
    Clear,
    AllShortcuts,
}

impl ShelfApp {
    /// Open the pop-up showing only one snippet folder (its own shortcut was pressed).
    pub(crate) fn open_popup_folder(&mut self, ctx: &egui::Context, folder: u64) {
        self.popup.folder = Some(folder);
        self.open_popup(ctx, PopupTab::Snippets);
    }

    /// Move the pop-up's selection one item (`delta` 1 or -1) for the open shortcut pressed
    /// again, wrapping round at the ends (#231). With "Paste when I let go" on, this is what
    /// lets the release paste.
    pub(crate) fn step_popup(&mut self, ctx: &egui::Context, delta: i32) {
        let entries = self.popup_entries();
        let Some(pp) = self.popup.open.as_mut() else {
            return;
        };
        pp.sel = wrap_step(pp.sel, entries.len(), delta);
        pp.reveal_sel = true;
        if let Some(e) = entries.get(pp.sel) {
            pp.picks.collapse(e.id());
        }
        let tab = pp.tab;
        self.arm_release(tab, true);
        ctx.request_repaint();
    }

    /// Start watching for the shortcut's keys to be let go, when Settings has "Paste when I let
    /// go of the shortcut keys" on. `stepped`: the shortcut moved to an item.
    pub(crate) fn arm_release(&mut self, tab: PopupTab, stepped: bool) {
        let text = {
            let s = self.store.lock_or_recover();
            if !s.settings.paste_on_release {
                return;
            }
            match tab {
                PopupTab::History => s.settings.hotkey_history.clone(),
                PopupTab::Snippets => s.settings.hotkey_snippets.clone(),
                // No shortcut opens the Symbols tab: Tab goes to it.
                PopupTab::Symbols => return,
            }
        };
        let Some(pp) = self.popup.open.as_mut() else {
            return;
        };
        let stepped = stepped || pp.release.is_some_and(|w| w.stepped);
        pp.release = crate::hotkeys::ReleaseWatch::for_shortcut(&text, stepped);
    }

    /// Stop watching for the keys to be let go: something else was done in the pop-up.
    pub(crate) fn popup_release_off(&mut self) {
        if let Some(pp) = self.popup.open.as_mut() {
            pp.release = None;
        }
    }

    /// One frame of watching: true when the keys have been let go after the shortcut stepped
    /// to an item, so the pop-up uses the selected one as if Enter were pressed.
    fn popup_release_due(&mut self, ctx: &egui::Context) -> bool {
        let Some(pp) = self.popup.open.as_mut() else {
            return false;
        };
        let Some(watch) = pp.release else {
            return false;
        };
        // Typing a search or picking several items is not stepping to one.
        if !pp.search.is_empty() || !pp.chips.is_empty() || pp.picks.is_multi() {
            pp.release = None;
            return false;
        }
        match watch.update(platform::modifiers_held()) {
            crate::hotkeys::ReleaseStep::Wait => {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
                false
            }
            crate::hotkeys::ReleaseStep::Paste => {
                pp.release = None;
                true
            }
            crate::hotkeys::ReleaseStep::Off => {
                pp.release = None;
                false
            }
        }
    }

    /// Turn the window into the quick pop-up, placed as chosen in Settings.
    pub(crate) fn open_popup(&mut self, ctx: &egui::Context, tab: PopupTab) {
        // The window was hidden still at the pop-up's size (#348): what it reports is not the
        // full window, so the geometry kept from before stands.
        let kept = take_pending_full_layout(ctx).is_some();
        if self.popup.open.is_none() {
            // Remember where the full window was, to put it back later.
            if !kept {
                self.popup.saved_geom = ctx
                    .input(|i| full_geom(i.viewport()))
                    .or(self.popup.saved_geom);
            }
            // And the text field the person was in, if ClipCraft's own window is in front.
            self.remember_own_field(ctx);
        }
        let (preview, position, last, shelf) = {
            let s = self.store.lock_or_recover();
            (
                s.settings.popup_preview,
                s.settings.popup_position,
                s.settings.popup_last_pos,
                crate::symbols::Shelf::first(&s.settings.recent_symbols),
            )
        };
        let size = popup_size(preview && !crate::hooks::is_set("CLIPCRAFT_POPUP_DESC"));
        let folder = self.popup.folder.take();
        self.popup.open = Some(Popup {
            tab,
            shelf,
            grid_cols: symbols::DEFAULT_COLUMNS,
            search: String::new(),
            chips: Vec::new(),
            sel: 0,
            focus_seen: false,
            focus_search: true,
            find_shown: false,
            picks: clipcraft_selection::Selection::default(),
            preview,
            folder,
            rest_key: None,
            rest_since: ctx.input(|i| i.time),
            auto_side: false,
            side_shift: 0.0,
            reveal_sel: false,
            release: None,
        });
        self.tours
            .observe(crate::tours::TourEvent::PopupOpened(tab));
        self.popup_check_picture_hooks();
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(300.0, 260.0)));
        if self.screenshot.is_some() {
            // The zoom of this run reaches egui a frame after the pop-up opens, so the size is
            // given in the points of the zoom now in force: the window ends the size the real one
            // has once the zoom applies (#417).
            let scale = self.store.lock_or_recover().settings.ui_scale;
            let explicit = crate::hooks::var("CLIPCRAFT_SIZE")
                .and_then(|v| crate::window::parse_size(&v))
                .map(|[w, h]| vec2(w, h));
            let shot = popup_shot_size(
                preview && !crate::hooks::is_set("CLIPCRAFT_POPUP_DESC"),
                scale,
                explicit,
            );
            let native = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.1);
            let zoom_now = (ctx.pixels_per_point() / native).max(0.1);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(shot / zoom_now));
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        let ppp = ctx.pixels_per_point();
        let screen = platform::screen_under_cursor(ppp);
        let monitor = ctx.input(|i| i.viewport().monitor_size);
        let center_of =
            |r: egui::Rect| pos2(r.center().x - size.x / 2.0, r.center().y - size.y / 2.0);
        let at = match position {
            PopupPosition::Cursor => {
                platform::cursor_position(ppp).map(|p| platform::place_near(p, size, screen))
            }
            PopupPosition::ScreenCenter => screen.map(center_of),
            PopupPosition::LastPosition => last
                .map(|(x, y)| pos2(x, y))
                .or_else(|| screen.map(center_of)),
            PopupPosition::MenuIcon => self
                .window
                .tray
                .as_ref()
                .and_then(|t| t.icon_rect(ppp))
                .map(|r| platform::place_near(pos2(r.left(), r.bottom()), size, screen)),
        }
        .or_else(|| monitor.map(|m| pos2((m.x - size.x) / 2.0, (m.y - size.y) / 3.0)));
        if let Some(at) = at {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(at));
        }
        // Show it once the new size and place have been applied (no flash of the big window).
        self.popup.show_in = 2;
        ctx.request_repaint();
    }

    /// The check pictures' hooks (spec §8.2): CLIPCRAFT_POPUP_DESC starts on the first snippet
    /// with a description, CLIPCRAFT_SELECT_CODE on the first item shown as code,
    /// CLIPCRAFT_SELECT=text|image|temp|secret|color|link on the first item of that kind, and
    /// CLIPCRAFT_SEARCH types into the search field (screenshot runs only, like every hook).
    fn popup_check_picture_hooks(&mut self) {
        if crate::hooks::is_set("CLIPCRAFT_POPUP_DESC") {
            if let Some(p) = self.popup.open.as_mut() {
                p.tab = PopupTab::Snippets;
                p.preview = false;
            }
            let at = self.popup_entries().iter().position(
                |e| matches!(e, Entry::Snippet { description, .. } if !description.is_empty()),
            );
            if let (Some(at), Some(p)) = (at, self.popup.open.as_mut()) {
                p.sel = at;
            }
        }
        if self.screenshot.is_none() {
            return;
        }
        if let (Some(q), Some(p)) = (
            crate::hooks::var("CLIPCRAFT_SEARCH"),
            self.popup.open.as_mut(),
        ) {
            p.search = q;
        }
        // CLIPCRAFT_SYMBOLS=<group>|recent: the Symbols tab's group (`smileys`, `animals`, …,
        // `greek`, as in assets/symbols/symbols.tsv); `recent` also seeds a few recent characters
        // (#428).
        if let Some(v) = crate::hooks::var("CLIPCRAFT_SYMBOLS") {
            let v = v.trim().to_string();
            if v == "recent" {
                self.store.lock_or_recover().settings.recent_symbols =
                    crate::symbols::sample_recent();
            }
            if let Some(p) = self.popup.open.as_mut() {
                p.shelf = if v == "recent" {
                    crate::symbols::Shelf::Recent
                } else {
                    crate::symbols::Category::of_tag(&v)
                        .map_or(p.shelf, crate::symbols::Shelf::Group)
                };
            }
        }
        // CLIPCRAFT_POPUP_PICTURES=small|medium|large|<points>: Settings → Pop-up → Pictures in
        // the list.
        if let Some(v) = crate::hooks::var("CLIPCRAFT_POPUP_PICTURES") {
            let h = match v.as_str() {
                "small" => Some(28),
                "medium" => Some(40),
                "large" => Some(72),
                other => other.parse().ok(),
            };
            if let Some(h) = h {
                self.store.lock_or_recover().settings.popup_image_height = h;
            }
        }
        // CLIPCRAFT_PICK=3,1: those rows of the Snippets tab (counted from 1) are picked, in
        // that order.
        if let Some(list) = crate::hooks::var("CLIPCRAFT_PICK") {
            let rows: Vec<u64> = self
                .popup_entries()
                .iter()
                .filter_map(|e| match e {
                    Entry::Snippet { id, .. } => Some(*id),
                    Entry::Clip(_) => None,
                })
                .collect();
            if let Some(p) = self.popup.open.as_mut() {
                for n in list
                    .split(',')
                    .filter_map(|n| n.trim().parse::<usize>().ok())
                {
                    if let Some(id) = n.checked_sub(1).and_then(|i| rows.get(i)) {
                        p.picks.toggle(*id, None);
                        p.sel = n - 1;
                    }
                }
            }
        }
        // CLIPCRAFT_PICK_HISTORY=3,1: the same for the History tab (#223).
        if let Some(list) = crate::hooks::var("CLIPCRAFT_PICK_HISTORY") {
            let rows: Vec<u64> = self.popup_entries().iter().map(Entry::id).collect();
            if let Some(p) = self.popup.open.as_mut()
                && p.tab == PopupTab::History
            {
                for n in list
                    .split(',')
                    .filter_map(|n| n.trim().parse::<usize>().ok())
                {
                    if let Some(id) = n.checked_sub(1).and_then(|i| rows.get(i)) {
                        p.picks.toggle(*id, None);
                        p.sel = n - 1;
                    }
                }
            }
        }
        let kind = crate::hooks::var("CLIPCRAFT_SELECT").unwrap_or_default();
        let code = crate::hooks::is_set("CLIPCRAFT_SELECT_CODE");
        let opts = self.store.lock_or_recover().settings.color_options();
        let at = self.popup_entries().iter().position(|e| match e {
            Entry::Clip(c) if code => c.lang.is_some(),
            Entry::Clip(c) => match kind.as_str() {
                "text" => c.text().is_some() && c.sensitive.is_none() && c.lang.is_none(),
                "image" => c.is_image(),
                "temp" => c.expires_at.is_some(),
                "secret" => c.secret_id().is_some(),
                "color" => {
                    c.sensitive.is_none()
                        && c.text()
                            .is_some_and(|t| clipcraft_color::parse(t, opts).is_some())
                }
                "link" => c.sensitive.is_none() && c.text().is_some_and(crate::detail::is_link),
                _ => false,
            },
            Entry::Snippet { lang, .. } => code && lang.is_some(),
        });
        if let (Some(at), Some(p)) = (at, self.popup.open.as_mut()) {
            p.sel = at;
        }
    }

    /// Put the full window's frame, size and place back (the pop-up is gone).
    pub(crate) fn restore_full_layout(&mut self, ctx: &egui::Context) {
        self.leave_popup(ctx, false);
    }

    /// [`ShelfApp::restore_full_layout`]. `hidden`: the window is going out of sight, so its
    /// frame, size and place are kept for the next show instead of being resized now: a hidden
    /// window that grows back also grows its drawable surface back (#348).
    fn leave_popup(&mut self, ctx: &egui::Context, hidden: bool) {
        let Some(closed) = self.popup.open.take() else {
            return;
        };
        th::set_hint_block(ctx, None);
        let _ = crate::shell::set_strip_reserve(ctx, 0.0);
        // Remember where the pop-up was ("Last position"). A side panel that opened on its own
        // may have pushed the window left from the screen's edge; that push is not part of where
        // the person put it.
        if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
            let mut s = self.store.lock_or_recover();
            let x = r.min.x
                - if closed.auto_side {
                    closed.side_shift
                } else {
                    0.0
                };
            s.settings.popup_last_pos = Some((x, r.min.y));
            s.dirty = true;
        }
        // The window's own minimum (it grows with the interface size) is sent again next frame.
        self.window.min_size_sent = None;
        let rect = self.popup.saved_geom.unwrap_or(egui::Rect::from_min_size(
            pos2(120.0, 120.0),
            vec2(900.0, 600.0),
        ));
        if hidden {
            keep_full_layout_for_show(ctx, rect);
        } else {
            send_full_layout(ctx, rect);
        }
        // The field the pop-up came from gets the focus back, and the pick's text (#382).
        self.hand_back_to_field(ctx);
    }

    /// Close the pop-up: step aside (focus goes back to the app you were in) and restore the window.
    pub(crate) fn dismiss_popup(&mut self, ctx: &egui::Context) {
        // It went away because the person went elsewhere: nothing goes into a field now.
        self.forget_own_field();
        self.hide_window(ctx);
        // Out of sight (the tray, or macOS's app hide): the window keeps the pop-up's size and
        // the full layout comes back on the next show, before it appears (#348). A window that
        // is only minimized, or a screenshot run, can still be seen, so it is resized now.
        let out_of_sight =
            self.screenshot.is_none() && (cfg!(target_os = "macos") || self.window.tray.is_some());
        self.leave_popup(ctx, out_of_sight);
    }

    /// The window is in front again without `platform::show` (the Dock icon was clicked): put
    /// the full layout back at once if one is waiting.
    pub(crate) fn apply_stale_full_layout(&mut self, ctx: &egui::Context) {
        let Some(at) = pending_full_layout_since(ctx) else {
            return;
        };
        if ctx.input(|i| i.viewport().focused) == Some(true) && ctx.input(|i| i.time) - at > 0.3 {
            apply_pending_full_layout(ctx);
        }
    }

    /// Open the full ClipCraft window (leaving pop-up mode if needed).
    pub(crate) fn show_full(&mut self, ctx: &egui::Context) {
        self.show_full_from(ctx, crate::tours::ShownFrom::Other);
    }

    /// [`ShelfApp::show_full`], saying where it was asked from (the tray tour waits for it,
    /// docs/specs/tours.md §7.4).
    pub(crate) fn show_full_from(&mut self, ctx: &egui::Context, from: crate::tours::ShownFrom) {
        self.restore_full_layout(ctx);
        platform::show(ctx);
        self.tours
            .observe(crate::tours::TourEvent::WindowShown(from));
    }

    /// With the search field switched off, typing still filters the list: the typed text shows as
    /// a chip (`field_on` false), and Backspace takes the last filter chip or letter away.
    pub(super) fn popup_hidden_search(&mut self, ctx: &egui::Context, field_on: bool) {
        if field_on {
            return;
        }
        let typed: String = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let egui::Event::Text(t) = e {
                        Some(t.clone())
                    } else {
                        None
                    }
                })
                .collect()
        });
        // ast-grep-ignore: no-raw-key (Backspace edits the filter chip while the field is hidden: typing, not a shortcut)
        let back = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace));
        if let Some(pp) = &mut self.popup.open {
            if !typed.is_empty() {
                pp.search.push_str(&typed);
                pp.sel = 0;
            }
            if back && pp.search.is_empty() && !pp.chips.is_empty() {
                // Nothing typed: the last filter chip goes.
                pp.chips.pop();
                pp.sel = 0;
            } else if back {
                pp.search.pop();
                pp.sel = 0;
            }
        }
    }

    /// The shortcut strip over the bottom while ⌘ is held (`lines`: its keys, in two columns), and
    /// the room the list keeps for it.
    fn popup_strip(
        &mut self,
        ctx: &egui::Context,
        whole: Rect,
        lines: Vec<(String, &'static str)>,
        auto_paste: bool,
        footer: Option<Rect>,
        ask: &mut Option<Ask>,
    ) {
        if self.popup_strip_wanted(ctx) {
            let note = crate::shell::strip_note(auto_paste);
            let extras = crate::shell::StripExtras {
                note: Some(&note),
                link: Some("All shortcuts…"),
                columns: Some(2),
            };
            let out = crate::shell::strip_overlay_with(ctx, whole, &lines, &extras);
            th::set_hint_block(ctx, Some(out.rect));
            // The list ends with room for the strip, and the selection moves above it.
            let covered = (out.rect.height() - footer.map_or(0.0, |f| f.height())).max(0.0);
            if crate::shell::set_strip_reserve(ctx, covered)
                && let Some(pp) = &mut self.popup.open
            {
                pp.reveal_sel = true;
            }
            if out.link {
                *ask = Some(Ask::AllShortcuts);
            }
        } else {
            th::set_hint_block(ctx, None);
            let _ = crate::shell::set_strip_reserve(ctx, 0.0);
        }
    }

    /// What the header or footer asked for. True when it left the pop-up (the full window is
    /// showing, or the clear question is), so the caller stops drawing.
    fn popup_answer(&mut self, ctx: &egui::Context, ask: Option<Ask>, preview_on: bool) -> bool {
        match ask {
            Some(Ask::Preview) => self.set_popup_preview(ctx, !preview_on),
            Some(Ask::Window) => {
                self.show_full(ctx);
                return true;
            }
            Some(Ask::Settings) => {
                self.tab = crate::app::Tab::Settings;
                self.show_full(ctx);
                return true;
            }
            Some(Ask::AllShortcuts) => {
                self.tab = crate::app::Tab::Settings;
                self.settings.section = crate::settings_ui::Section::Shortcuts;
                self.show_full(ctx);
                return true;
            }
            Some(Ask::Clear) => {
                self.request_clear(ctx);
                return true;
            }
            None => {}
        }
        false
    }

    fn popup_entries(&self) -> Vec<Entry> {
        let Some(pp) = &self.popup.open else {
            return Vec::new();
        };
        // The History tab reads app and date filters out of the box (#424); Snippets searches the
        // text as typed.
        let (q, active) = match pp.tab {
            PopupTab::History => {
                let split = crate::search_filters::split(&pp.search, &pp.chips);
                let active = split.active();
                (split.text, active)
            }
            PopupTab::Snippets => (pp.search.trim().to_string(), Default::default()),
            // The Symbols tab has its own grid (`symbols`), not rows.
            PopupTab::Symbols => return Vec::new(),
        };
        let query = self.queries.get(&q);
        let s = self.store.lock_or_recover();
        match pp.tab {
            PopupTab::History => {
                let ordered: Vec<&Clip> = s.ordered();
                let colors = s.settings.color_options();
                let shown = |c: &&&Clip| {
                    crate::search_filters::passes(&active, c, colors) && self.query_match(c, &q)
                };
                let mut out: Vec<Entry> = ordered
                    .iter()
                    .filter(|c| c.pinned)
                    .filter(shown)
                    .map(|c| Entry::Clip((*c).clone()))
                    .collect();
                out.extend(
                    ordered
                        .iter()
                        .filter(|c| !c.pinned)
                        .filter(shown)
                        .map(|c| Entry::Clip((*c).clone())),
                );
                out
            }
            PopupTab::Snippets => s
                .folders
                .iter()
                // One folder when it was opened by that folder's shortcut (with its
                // sub-folders), else every folder that is on.
                .filter(|f| match pp.folder {
                    Some(id) => f.id == id || f.parent == Some(id),
                    None => f.enabled,
                })
                .flat_map(|f| {
                    // "Folder › Sub-folder"; none for snippets that are in no folder.
                    let label = s.folder_path(f.id);
                    f.snippets.iter().map(move |sn| Entry::Snippet {
                        id: sn.id,
                        folder: label.clone(),
                        title: sn.title.clone(),
                        content: sn.content.clone(),
                        image: sn.image.is_some(),
                        lang: sn.lang,
                        description: sn.description.clone(),
                    })
                })
                .filter(|e| match e {
                    // Title, folder, text and description, as on the Snippets screen (#33).
                    Entry::Snippet {
                        folder,
                        title,
                        content,
                        description,
                        ..
                    } => {
                        query.matches(title)
                            || query.matches(folder)
                            || query.matches(content)
                            || (!description.is_empty() && query.matches(description))
                    }
                    Entry::Clip(_) => true,
                })
                .collect(),
            PopupTab::Symbols => Vec::new(),
        }
    }

    /// The name of the folder the pop-up was opened on (by that folder's shortcut).
    fn popup_folder_name(&self) -> Option<String> {
        let id = self.popup.open.as_ref()?.folder?;
        let s = self.store.lock_or_recover();
        s.folders
            .iter()
            .any(|f| f.id == id)
            .then(|| crate::folder_tree::pick_label(&s.folders, id))
    }

    /// ⌘I / "Show": a saved secret's value or a hidden item's text, for a few seconds.
    fn toggle_shown(&mut self, ctx: &egui::Context, c: &Clip) {
        match c.secret_id() {
            Some(sid) => self.toggle_secret_shown(ctx, sid),
            None if c.sensitive.is_some() => self.toggle_reveal(ctx, c.id),
            None => {}
        }
    }

    /// Use an item. `pick` steps aside (pasting lands in the app you were using) and puts the
    /// full window back behind the scenes when the pop-up is open.
    fn popup_pick(&mut self, ctx: &egui::Context, entry: Entry, how: How, fmt: crate::app::Format) {
        match entry {
            Entry::Clip(c) => self.pick_as(ctx, Pick::Clip(c.id), how, fmt),
            Entry::Snippet { id, .. } => self.pick(ctx, Pick::Snippet(id), how),
        }
    }

    fn set_popup_preview(&mut self, ctx: &egui::Context, on: bool) {
        // The side panel may already be open on its own (showing a description).
        let now = ctx.input(|i| i.time);
        let mut was_wide = false;
        if let Some(pp) = &mut self.popup.open {
            was_wide = pp.preview || pp.auto_side;
            pp.preview = on;
            pp.auto_side = false;
            // Closed by hand: a description comes back only after the wait, not at once.
            pp.rest_since = now;
        }
        {
            let mut s = self.store.lock_or_recover();
            s.settings.popup_preview = on;
            s.touch();
        }
        if was_wide != on {
            self.popup.resize_side(ctx, on);
        }
    }

    /// Open or close the pop-up's side panel on its own (to show a snippet's description),
    /// without changing the "preview panel" setting.
    fn set_popup_auto_side(&mut self, ctx: &egui::Context, on: bool) {
        let Some(pp) = &mut self.popup.open else {
            return;
        };
        if pp.preview || pp.auto_side == on {
            return;
        }
        pp.auto_side = on;
        self.popup.resize_side(ctx, on);
    }

    /// Is the pop-up's strip shown? While ⌘ (Ctrl alone, outside the Mac) has been held past the
    /// hold delay, when the strip is on in Settings → Shortcuts. A click doesn't hide it, so its
    /// "All shortcuts…" can be pressed.
    fn popup_strip_wanted(&self, ctx: &egui::Context) -> bool {
        if !th::hint_prefs(ctx).1 || self.dialog_open() || self.recorder.key.is_some() {
            return false;
        }
        if th::hints_forced() {
            return true;
        }
        match th::hold(ctx).strip_in(ctx.input(|i| i.time)) {
            Some(left) if left > 0.0 => {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.min(0.1)));
                false
            }
            Some(_) => ctx.input(|i| i.modifiers.command),
            None => false,
        }
    }

    pub(crate) fn popup_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let before = self.popup.open.as_ref().map(|p| (p.search.clone(), p.tab));
        self.popup_ui_inner(ui, ctx);
        // However the search or the list changed this frame (typing, ⇥, a click), a tour step
        // sees it (tours spec §3.5). A pick closes the pop-up: nothing to report then.
        let after = self.popup.open.as_ref().map(|p| (p.search.clone(), p.tab));
        if let (Some((search, tab)), Some((search_now, tab_now))) = (before, after) {
            if search_now != search {
                self.tours.observe(crate::tours::TourEvent::SearchTyped {
                    len: search_now.chars().count(),
                });
            }
            if tab_now != tab {
                self.tours
                    .observe(crate::tours::TourEvent::PopupTabChanged(tab_now));
            }
        }
    }

    fn popup_ui_inner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = th::pal(ctx);
        let st = {
            let s = self.store.lock_or_recover();
            self.secrets
                .refresh_names(std::sync::Arc::as_ptr(&self.store) as usize, &s);
            s.settings.clone()
        };
        // The Symbols tab is a grid with its own keys and layout (#428).
        if self
            .popup
            .open
            .as_ref()
            .is_some_and(|p| p.tab == PopupTab::Symbols)
        {
            self.popup_symbols_ui(ui, ctx, &st);
            return;
        }
        // Filters in the box (#424): Backspace in the empty box takes the last chip away, and a
        // finished filter becomes a chip. Only on the History tab.
        if let Some(pp) = self
            .popup
            .open
            .as_mut()
            .filter(|p| p.tab == PopupTab::History)
        {
            if crate::search_filters::backspace_on_empty(
                ctx,
                popup_search_id(),
                &pp.search,
                &pp.chips,
            ) {
                pp.chips.pop();
                pp.sel = 0;
            }
            crate::search_filters::settle_in(ctx, popup_search_id(), &mut pp.search, &mut pp.chips);
        }
        let entries = self.popup_entries();
        let n = entries.len();

        // ---------------------------------------------------------------- keys
        let search_text = self
            .popup
            .open
            .as_ref()
            .map(|p| p.search.clone())
            .unwrap_or_default();
        // The sheet that asks for a snippet's fields has the keys while it is open (#225).
        let ask_open = self.ask_open();
        let (tab_now, find_shown) = self
            .popup
            .open
            .as_ref()
            .map_or((PopupTab::History, false), |p| (p.tab, p.find_shown));
        let open_text = if tab_now == PopupTab::History {
            &st.hotkey_history
        } else {
            &st.hotkey_snippets
        };
        let keys = if ask_open {
            PopupKeys::default()
        } else {
            take_popup_keys_with(
                ctx,
                &search_text,
                PopupNav {
                    nav: crate::keys::Nav {
                        vim: st.vim_keys,
                        field_hidden: !(st.popup_show_search || find_shown),
                    },
                    back: crate::hotkeys::reverse_combo(open_text),
                },
            )
        };
        // The open shortcut with ⇧ added: one item back (#231).
        if keys.step_back {
            self.step_popup(ctx, -1);
        }
        // Anything but moving ends "paste when I let go" (#231), and so does a click.
        if keys.is_more_than_moving() || ctx.input(|i| i.pointer.any_pressed()) {
            self.popup_release_off();
        }
        let PopupKeys {
            up,
            down,
            enter,
            plain_enter,
            copy_only: cmd_enter,
            esc,
            tab: tab_key,
            quick,
            find,
            ..
        } = keys;
        // The keys were let go after the shortcut stepped to an item: paste it (#231).
        let enter = enter || self.popup_release_due(ctx);
        if find && let Some(pp) = &mut self.popup.open {
            pp.find_shown = true;
            pp.focus_search = true;
        }
        let field_on =
            st.popup_show_search || self.popup.open.as_ref().is_some_and(|p| p.find_shown);
        self.popup_hidden_search(ctx, field_on);
        let mut scroll_sel = false;
        // The rows that can be picked: the ids of this tab's rows, in list order (#248 snippets,
        // #223 History items; a tab shows one kind).
        let snippet_ids: Vec<u64> = entries.iter().map(Entry::id).collect();
        let picks_before = self
            .popup
            .open
            .as_ref()
            .map(|p| p.picks.ids().to_vec())
            .unwrap_or_default();
        let mut esc = esc;
        let mut switched = false;
        let mut to_symbols = false;
        if let Some(pp) = &mut self.popup.open {
            scroll_sel = std::mem::take(&mut pp.reveal_sel);
            pp.picks.prune(&snippet_ids);
            let snippet_at = |i: usize| entries.get(i).map(Entry::id);
            let cursor = snippet_at(pp.sel);
            if (keys.range_up || keys.range_down) && n > 0 {
                let to = if keys.range_up {
                    pp.sel.saturating_sub(1)
                } else {
                    (pp.sel + 1).min(n - 1)
                };
                if let Some(id) = snippet_at(to) {
                    pp.picks.extend_to(id, &snippet_ids, cursor);
                    pp.sel = to;
                    if pp.picks.settle().is_some() {
                        pp.sel = to;
                    }
                    scroll_sel = true;
                }
            } else if (keys.step_up || keys.step_down) && n > 0 {
                if let Some(c) = cursor {
                    pp.picks.seed(c);
                }
                pp.sel = if keys.step_up {
                    pp.sel.saturating_sub(1)
                } else {
                    (pp.sel + 1).min(n - 1)
                };
                scroll_sel = true;
            } else {
                if down && n > 0 {
                    pp.sel = (pp.sel + 1).min(n - 1);
                    scroll_sel = true;
                }
                if up {
                    pp.sel = pp.sel.saturating_sub(1);
                    scroll_sel = true;
                }
                if (down || up)
                    && let Some(id) = snippet_at(pp.sel)
                {
                    pp.picks.collapse(id);
                }
            }
            if keys.toggle
                && let Some(c) = snippet_at(pp.sel)
            {
                pp.picks.toggle(c, Some(c));
            }
            // Esc puts the picks away first (#248); the next one closes as before.
            if esc && pp.picks.is_multi() {
                pp.picks.clear();
                esc = false;
            }
            let want_tab = if tab_key {
                Some(pp.tab.step(1, true))
            } else {
                keys.go_tab
                    .map(|d| pp.tab.step(d, false))
                    .filter(|t| *t != pp.tab)
            };
            if let Some(t) = want_tab {
                switched = true;
                to_symbols = t == PopupTab::Symbols;
                if to_symbols {
                    pp.shelf = crate::symbols::Shelf::first(&st.recent_symbols);
                }
                pp.tab = t;
                pp.sel = 0;
                // egui would also move the focus on Tab: typing goes on in the search field.
                pp.focus_search = true;
            }
            pp.sel = pp.sel.min(n.saturating_sub(1));
        }
        if esc {
            if self
                .popup
                .open
                .as_ref()
                .is_some_and(|p| !p.search.is_empty())
            {
                if let Some(pp) = &mut self.popup.open {
                    pp.search.clear();
                }
            } else if self
                .popup
                .open
                .as_ref()
                .is_some_and(|p| !p.chips.is_empty())
            {
                if let Some(pp) = &mut self.popup.open {
                    pp.chips.clear();
                    pp.sel = 0;
                }
            } else if self.own_field_active() {
                // Esc from the pop-up that came from a field: back to that field, as it was.
                self.restore_full_layout(ctx);
                return;
            } else {
                self.dismiss_popup(ctx);
                return;
            }
        }
        if to_symbols {
            // The Symbols tab draws this frame itself, as it will the next ones (#428).
            self.popup_symbols_ui(ui, ctx, &st);
            return;
        }
        // Tab switched the list: read it again.
        let entries = if switched {
            self.popup_entries()
        } else {
            entries
        };
        let n = entries.len();
        let sel = self
            .popup
            .open
            .as_ref()
            .map(|p| p.sel)
            .unwrap_or(0)
            .min(n.saturating_sub(1));
        let selected: Option<Entry> = entries.get(sel).cloned();
        // A snippet's description opens in the side panel once the selection has rested on it
        // for the time set in Settings → Pop-up; moving on closes it again.
        {
            let now = ctx.input(|i| i.time);
            let (key, has_desc) = match &selected {
                Some(Entry::Snippet {
                    id, description, ..
                }) => (Some(*id), !description.trim().is_empty()),
                Some(Entry::Clip(c)) => (Some(c.id), false),
                None => (None, false),
            };
            let delay = if crate::hooks::is_set("CLIPCRAFT_POPUP_DESC") {
                1
            } else {
                st.popup_desc_secs
            };
            let mut rested = self
                .popup
                .open
                .as_mut()
                .map(|p| p.rest(key, now))
                .unwrap_or(0.0);
            if crate::hooks::var("CLIPCRAFT_POPUP_DESC").is_some_and(|v| v != "wait") {
                rested += 60.0; // check pictures don't wait ("wait" keeps the real one-second wait)
            }
            let due = description_due(has_desc, delay, rested);
            self.set_popup_auto_side(ctx, due);
            if has_desc && delay > 0 && !due {
                let left = (delay as f64 - rested).max(0.02);
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }
        if keys.preview {
            // ⌃Space while a description is showing keeps the panel open for good; otherwise it toggles.
            let on = !self.popup.open.as_ref().is_some_and(|p| p.preview);
            self.set_popup_preview(ctx, on);
        }
        // Several History items picked: pin and delete act on all of them (#223).
        let picked_clips: Vec<u64> = match (&self.popup.open, &selected) {
            (Some(pp), Some(Entry::Clip(_))) if pp.picks.is_multi() => {
                let order: Vec<u64> = entries.iter().map(Entry::id).collect();
                pp.picks.in_list_order(&order)
            }
            _ => Vec::new(),
        };
        if !picked_clips.is_empty() {
            if keys.pin {
                self.pin_clips(&picked_clips);
            }
            if keys.delete {
                self.delete_clips(ctx, &picked_clips);
                if let Some(pp) = &mut self.popup.open {
                    pp.picks.clear();
                }
            }
        } else if let Some(Entry::Clip(c)) = &selected {
            if keys.pin {
                self.toggle_pin(c.id);
            }
            if keys.show {
                self.toggle_shown(ctx, c);
            }
            if let Some(act) = keys.link {
                self.use_link(ctx, c.id, act);
                return;
            }
            if let Some(fmt) = keys.color {
                self.use_color(ctx, c.id, fmt, false);
                return;
            }
            if keys.secret && c.secret_id().is_none() && c.text().is_some() {
                // The Save dialog belongs to the full window: ⌘S opens it there, never saves.
                self.save_clip_to_secrets(c.id);
                self.show_full(ctx);
                return;
            }
            if keys.delete {
                self.delete_clip(ctx, c.id);
            }
        }
        if keys.clear {
            self.request_clear(ctx);
            return;
        }
        if keys.settings {
            self.tab = crate::app::Tab::Settings;
            self.show_full(ctx);
            return;
        }
        if keys.help {
            // Help is a screen of the full window: F1 opens it there, as ⌘, opens Settings.
            self.open_help();
            self.show_full(ctx);
            return;
        }
        let mut pick: Option<(usize, How)> = None;
        let mut pick_many: Option<How> = None;
        if let Some(k) = quick
            && k < n
        {
            pick = Some((k, How::Use));
            if let Some(pp) = &mut self.popup.open {
                pp.picks.clear();
            }
        }
        if (enter || plain_enter || cmd_enter) && n > 0 {
            let how = if enter || plain_enter {
                How::Use
            } else {
                How::CopyOnly
            };
            if self.popup.open.as_ref().is_some_and(|p| p.picks.is_multi()) {
                pick_many = Some(how);
            } else {
                pick = Some((sel, how));
            }
        }

        // ---------------------------------------------------------------- layout
        let preview_on = self.popup.open.as_ref().is_some_and(|p| p.preview);
        let side_on = self
            .popup
            .open
            .as_ref()
            .is_some_and(|p| p.preview || p.auto_side);
        let query = self
            .popup
            .open
            .as_ref()
            .map(|p| p.search.clone())
            .unwrap_or_default();
        // What the History rows highlight (the filters are not words to find), and whether there
        // is any narrowing at all (the text, or filters alone).
        let (words, filtered) = match self.popup.open.as_ref() {
            Some(p) if p.tab == PopupTab::History => {
                let split = crate::search_filters::split(&p.search, &p.chips);
                (split.text, !split.filters.is_empty())
            }
            _ => (query.clone(), false),
        };
        let searching = !query.trim().is_empty() || filtered;
        let tab = self
            .popup
            .open
            .as_ref()
            .map(|p| p.tab)
            .unwrap_or(PopupTab::History);
        let folder_name = self.popup_folder_name();
        let whole = ui.max_rect();
        ui.painter()
            .rect_filled(whole, CornerRadius::ZERO, pal.window);
        let mut ask: Option<Ask> = None;

        // The detail panel and the footer take their places first; they are drawn after the
        // list, so Tab goes header → rows → detail actions → footer (spec §7.1).
        let side = (side_on && n > 0).then(|| {
            egui::Panel::right("popup-preview")
                .exact_size(PREVIEW_W)
                .resizable(false)
                .frame(egui::Frame::new().fill(th::surface_fill(ctx)))
                .show(ui, |ui| ui.max_rect())
                .inner
        });
        let footer = st.popup_show_footer.then(|| {
            egui::Panel::bottom("popup-footer")
                .exact_size(tok::CONTROL_H + 9.0)
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show(ui, |ui| ui.max_rect())
                .inner
        });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin {
                        left: EDGE as i8,
                        right: EDGE as i8,
                        top: EDGE as i8,
                        bottom: 4,
                    }),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = GAP;
                widgets::live_region(ui);
                if field_on {
                    self.popup.header(
                        ui,
                        tab,
                        folder_name.as_deref(),
                        preview_on,
                        &st.recent_symbols,
                        &mut ask,
                    );
                } else if !query.is_empty() {
                    self.popup.filter_chip(ui, &query);
                }
                // The filters taken out of the box (#424), under it.
                let chips = self
                    .popup
                    .open
                    .as_ref()
                    .filter(|p| p.tab == PopupTab::History)
                    .map(|p| p.chips.clone())
                    .unwrap_or_default();
                if !chips.is_empty()
                    && let Some(i) = crate::search_filters::chip_row(ui, &chips)
                    && let Some(pp) = &mut self.popup.open
                {
                    pp.chips.remove(i);
                    pp.sel = 0;
                    pp.focus_search = true;
                }
                let mut sel_rect: Option<egui::Rect> = None;
                let list = egui::ScrollArea::vertical()
                    .id_salt(("popup-list", tab == PopupTab::History))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // A 2-point inset inside the clip, so focus rings are whole (spec §7.1).
                        egui::Frame::new()
                            .inner_margin(egui::Margin::same(2))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = crate::history_ui::ROW_GAP;
                                if entries.is_empty() {
                                    self.popup.empty(ui, tab, searching, folder_name.is_some());
                                }
                                for (i, e) in entries.iter().enumerate() {
                                    let picks = self.popup.open.as_ref().map(|p| &p.picks);
                                    let sid = Some(e.id());
                                    let (on, outlined, rank) = match (picks, sid) {
                                        (Some(pk), Some(id)) if !pk.ids().is_empty() => (
                                            pk.contains(id),
                                            i == sel && !pk.contains(id),
                                            pk.is_multi()
                                                .then(|| pk.rank(id).map(|r| (r, pk.len())))
                                                .flatten(),
                                        ),
                                        _ => (i == sel, false, None),
                                    };
                                    let resp = self.popup_row(
                                        ui,
                                        ctx,
                                        e,
                                        i,
                                        (on, outlined, rank),
                                        &words,
                                        &st,
                                    );
                                    if i == sel {
                                        sel_rect = Some(resp.rect);
                                    }
                                    if i == sel && scroll_sel {
                                        // Rows differ in height (pictures); this one ends above the strip.
                                        crate::shell::reveal_above_strip(ui, resp.rect);
                                    }
                                    if resp.hovered()
                                        && ctx.input(|inp| inp.pointer.delta() != egui::Vec2::ZERO)
                                        && let Some(pp) = &mut self.popup.open
                                    {
                                        pp.sel = i;
                                    }
                                    if resp.gained_focus()
                                        && let Some(pp) = &mut self.popup.open
                                    {
                                        pp.sel = i;
                                    }
                                    if resp.clicked() {
                                        let mods = ctx.input(|inp| inp.modifiers);
                                        if let (Some(id), true) = (sid, mods.shift || mods.command)
                                            && let Some(pp) = &mut self.popup.open
                                        {
                                            // Shift-click picks a range, ⌘-click (Ctrl-click)
                                            // one more or one less, on the Snippets tab (#248).
                                            let cursor = entries.get(pp.sel).map(Entry::id);
                                            if mods.shift {
                                                pp.picks.extend_to(id, &snippet_ids, cursor);
                                            } else {
                                                pp.picks.toggle(id, cursor);
                                            }
                                            pp.sel = i;
                                            if pp.picks.settle().is_some() {
                                                pp.sel = i;
                                            }
                                        } else {
                                            pick = Some((i, How::Use));
                                        }
                                    }
                                }
                                // Room at the end while the strip covers the bottom (spec §5.3).
                                crate::shell::pad_for_strip(ui);
                            });
                    });
                crate::tour_ui::register_rect(
                    ui,
                    crate::tour_ui::Anchor::PopupList,
                    list.inner_rect,
                );
                // The row cut off at the bottom fades out, so the list says it goes on (#36).
                // It never covers the selected row (a tall picture row at the end stays readable).
                th::bottom_fade_keeping(ui, &list, pal.window, sel_rect);
            });

        if let Some(rect) = side {
            self.popup_side_panel(ui, ctx, rect, selected.as_ref(), &st);
            if self.popup.open.is_none() {
                return; // used, or handed over to the full window
            }
        }
        if let Some(rect) = footer {
            self.popup_footer(ui, rect, st.confirm_clear, &mut ask);
        }

        // The shortcut strip over the bottom while ⌘ is held: six keys in two columns.
        self.popup_strip(
            ctx,
            whole,
            strip_lines(crate::app::pastes_on_choosing(st.auto_paste)),
            crate::app::pastes_on_choosing(st.auto_paste),
            footer,
            &mut ask,
        );
        popup_edge(ui, whole);
        if self.popup_answer(ctx, ask, preview_on) {
            return;
        }
        // What the picks look like to a screen reader: "3 selected" when they change.
        if let Some(pp) = &self.popup.open {
            let now = pp.picks.ids();
            if now != picks_before.as_slice() {
                widgets::announce(
                    ctx,
                    if now.len() >= 2 {
                        crate::i18n::tf("{} selected", &[&now.len()])
                    } else if picks_before.len() >= 2 {
                        crate::i18n::t("Selection cleared").to_string()
                    } else {
                        String::new()
                    },
                );
            }
        }
        if keys.queue {
            let order = self
                .popup
                .open
                .as_ref()
                .filter(|p| p.picks.is_multi())
                .map(|p| p.picks.ids().to_vec())
                .unwrap_or_default();
            if tab == PopupTab::History && self.own_field_active() {
                // From a field of ClipCraft's own window there is no other app to step
                // through: the items go in together, or are only copied (#382). Only the
                // pop-up's own key gets here, never a tool's queue.
                if order.len() >= 2 {
                    self.queue_into_field(ctx, &order);
                } else {
                    self.toasts.info(
                        ctx,
                        crate::i18n::t("Pick two or more items first (Shift-click or ⌘-click), then paste them one by one."),
                    );
                }
            } else if tab == PopupTab::History {
                self.start_queue(ctx, &order);
            } else {
                self.toasts.info(
                    ctx,
                    crate::i18n::t("Paste one by one works with History items."),
                );
            }
        }
        if keys.transform && self.dialogs.transform.is_none() {
            // The picked items (in the order picked), or the one under the cursor.
            let many = self.popup.open.as_ref().is_some_and(|p| p.picks.is_multi());
            let order = self
                .popup
                .open
                .as_ref()
                .map(|p| p.picks.ids().to_vec())
                .unwrap_or_default();
            let target = match (&selected, many) {
                (Some(Entry::Clip(_)), true) => Some(crate::transform_ui::Target::Clips(order)),
                (Some(Entry::Snippet { .. }), true) => {
                    Some(crate::transform_ui::Target::Snippets(order))
                }
                (Some(Entry::Clip(c)), false) => {
                    Some(crate::transform_ui::Target::Clips(vec![c.id]))
                }
                (Some(Entry::Snippet { id, .. }), false) => {
                    Some(crate::transform_ui::Target::Snippets(vec![*id]))
                }
                _ => None,
            };
            if let Some(target) = target {
                self.open_transform_chooser(ctx, target);
            }
        }
        if let Some(how) = pick_many {
            let order = self
                .popup
                .open
                .as_ref()
                .map(|p| p.picks.ids().to_vec())
                .unwrap_or_default();
            if tab == PopupTab::History {
                self.use_clips_joined(ctx, &order, how);
            } else {
                self.use_snippets_joined(ctx, &order, how);
            }
        } else if let Some((i, how)) = pick
            && let Some(e) = entries.into_iter().nth(i)
        {
            // ⇧⏎ pastes a History item as plain text (Q2); a snippet is what it is.
            let fmt = if plain_enter && !enter {
                crate::app::Format::Plain
            } else {
                crate::app::Format::Default
            };
            self.popup_pick(ctx, e, how, fmt);
        }
    }

    /// One row: the window's list row (spec §4.3) with the ⌘ digit as index, the kind tile (a
    /// picture's thumbnail, a colour's swatch, the source app's icon over its corner), the title
    /// with its matches highlighted and cut with "…", the time (a timer and the countdown for a
    /// temporary item), and the keycap that replaces the index while ⌘ is held.
    #[allow(
        clippy::too_many_arguments,
        reason = "a drawing helper: each part comes from a different place in the caller"
    )]
    fn popup_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        e: &Entry,
        i: usize,
        // (selected, only the cursor row, number badge as (place, of how many)).
        state: (bool, bool, Option<(usize, usize)>),
        query: &str,
        st: &store::Settings,
    ) -> egui::Response {
        let (selected, outlined, rank) = state;
        let pal = th::pal(ctx);
        let num = i + 1;
        // On one folder's pop-up its own snippets don't repeat its name; those of its
        // sub-folders keep their "Folder › Sub-folder".
        let own_label = self.popup_folder_name();
        let (title, spoken, tile, badge, time, pinned, temporary, masked, described, hidden) =
            match e {
                Entry::Clip(c) => {
                    let revealed = self.history.reveal.contains_key(&c.id);
                    let title = crate::views::list_title(c, st, revealed, &self.secrets.names);
                    let spoken = crate::views::spoken_title(c, st, revealed, &self.secrets.names);
                    let tile = match &c.data {
                        ClipData::Image { .. } => {
                            match self.media.texture(ctx, &self.store, c.id) {
                                Some(tex) => TileFill::Picture(tex),
                                None => TileFill::Icon(Icon::Image, TileKind::Neutral),
                            }
                        }
                        ClipData::Secret { .. } => TileFill::Icon(Icon::Lock, TileKind::Secret),
                        ClipData::Files { paths } => {
                            TileFill::Icon(crate::files_ui::paths_icon(paths), TileKind::Neutral)
                        }
                        ClipData::Text(_) => match crate::detail::text_tile(c, st) {
                            Tile::Swatch(col) if st.popup_color_swatch => TileFill::Swatch(col),
                            Tile::Swatch(_) => TileFill::Icon(Icon::Text, TileKind::Neutral),
                            Tile::Icon(i, k) => TileFill::Icon(i, k),
                            Tile::Picture(_) => TileFill::Icon(Icon::Text, TileKind::Neutral),
                        },
                    };
                    let time = match c.expires_at {
                        Some(exp) => crate::views::time_left(exp.saturating_sub(store::now_secs())),
                        None => crate::views::short_ago(c.created),
                    };
                    // Pasted from a snippet that still exists (#373): its icon and the word.
                    let from_snippet =
                        crate::views::snippet_title(c, &self.secrets.names).is_some();
                    let tile = match tile {
                        TileFill::Icon(..) | TileFill::Swatch(_)
                            if from_snippet && c.text().is_some() =>
                        {
                            TileFill::Icon(Icon::Snippet, TileKind::Neutral)
                        }
                        other => other,
                    };
                    let spoken = if from_snippet {
                        crate::i18n::tf("{}, snippet", &[&spoken])
                    } else {
                        spoken
                    };
                    let badge = match (c.lang, c.sensitive) {
                        _ if from_snippet => Some(crate::i18n::t("Snippet")),
                        (Some(l), None) => Some(l.tag()),
                        _ => None,
                    };
                    (
                        title,
                        spoken,
                        tile,
                        badge,
                        Some(time),
                        c.pinned,
                        c.expires_at.is_some(),
                        c.secret_id().is_some(),
                        false,
                        c.sensitive.is_some(),
                    )
                }
                Entry::Snippet {
                    id,
                    folder,
                    title,
                    image,
                    lang,
                    description,
                    ..
                } => {
                    let icon = if lang.is_some() {
                        Icon::Code
                    } else {
                        Icon::Snippet
                    };
                    let tile = match (*image, self.media.texture(ctx, &self.store, *id)) {
                        (true, Some(tex)) => TileFill::Picture(tex),
                        (true, None) => TileFill::Icon(Icon::Image, TileKind::Neutral),
                        _ => TileFill::Icon(icon, TileKind::Neutral),
                    };
                    // Inside a single folder the folder name would only repeat.
                    let title =
                        if folder.is_empty() || own_label.as_deref() == Some(folder.as_str()) {
                            title.clone()
                        } else {
                            format!("{folder} › {title}")
                        };
                    (
                        title.clone(),
                        title,
                        tile,
                        lang.map(super::code::Lang::tag),
                        None,
                        false,
                        false,
                        false,
                        !description.trim().is_empty(),
                        false,
                    )
                }
            };
        // Practice mode's sample items and snippets say so (docs/specs/tours.md §5.6).
        let sample = self.is_sample(match e {
            Entry::Clip(c) => c.id,
            Entry::Snippet { id, .. } => *id,
        });
        let badge = if sample {
            Some(crate::i18n::t("Sample"))
        } else {
            badge
        };
        let spoken = if sample {
            crate::i18n::tf("{}, sample", &[&spoken])
        } else {
            spoken
        };
        let spoken = match rank {
            Some((n, of)) => crate::i18n::tf("{}, {} of {} selected", &[&spoken, &n, &of]),
            None => spoken,
        };
        let (icon, kind) = match &tile {
            TileFill::Icon(i, k) => (*i, *k),
            _ => (Icon::Text, TileKind::Neutral),
        };
        let spec = RowSpec {
            index: st.show_numbers.then_some(num),
            icon,
            tile: kind,
            // Drawn below, with the matches highlighted.
            title: "",
            masked: false,
            quiet: crate::widgets::Quiet::default(),
            badge,
            pinned,
            time: time.as_deref(),
            temporary,
            selected,
            pick: rank.map(|(n, _)| n),
            source_icon: match e {
                Entry::Clip(c) => self.media.source_icon(ctx, st.popup_app_icons, c),
                Entry::Snippet { .. } => None,
            },
            // A thumbnail or a swatch is painted over the tile, then the marks.
            marks_after_fill: !matches!(tile, TileFill::Icon(..)),
        };
        // A picture item: a taller row with its thumbnail at the size set in Settings → Pop-up.
        let picture = matches!(e, Entry::Clip(c) if c.is_image());
        let height = popup_row_height(picture, st.popup_image_height, th::density(ctx));
        let thumb = picture && matches!(tile, TileFill::Picture(_));
        let resp = widgets::list_row_sized(ui, &spec, &spoken, height, !thumb);
        let rect = resp.rect;
        let p = ui.painter_at(rect);
        let mut tile_rect = widgets::row_tile_rect(rect);
        match &tile {
            TileFill::Picture(tex) if thumb => {
                tile_rect = thumbnail_rect(
                    tile_rect,
                    rect,
                    tex.resolution_vec2(),
                    st.popup_image_height,
                );
                let r = CornerRadius::same(th::control_radius());
                p.add(
                    egui::epaint::RectShape::filled(tile_rect, r, Color32::WHITE)
                        .with_texture(tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
                );
                p.rect_stroke(
                    tile_rect,
                    r,
                    Stroke::new(1.0, pal.border_subtle),
                    StrokeKind::Inside,
                );
            }
            TileFill::Picture(tex) => crate::detail::paint_tile(&p, tile_rect, &Tile::Picture(tex)),
            TileFill::Swatch(col) => crate::detail::paint_tile(&p, tile_rect, &Tile::Swatch(*col)),
            TileFill::Icon(..) => {}
        }
        if outlined {
            // The cursor row while others are picked: outlined, not filled.
            p.rect_stroke(
                rect,
                CornerRadius::same(th::control_radius()),
                Stroke::new(1.0, pal.accent_fill),
                StrokeKind::Inside,
            );
        }
        if spec.marks_after_fill {
            widgets::paint_row_marks(&p, tile_rect, &spec);
        }
        // The title, highlighted (never inside a hidden item, whose title is only its kind).
        let badge_w = badge.map(|b| {
            p.layout_no_wrap(
                b.to_string(),
                th::font_at(ctx, Step::Caption, Weight::Medium),
                Color32::PLACEHOLDER,
            )
            .size()
            .x + 16.0
        });
        let (left, right) = widgets::row_title_span(rect, badge_w);
        // After a thumbnail wider than the tile.
        let left = left.max(tile_rect.right() + 8.0);
        let body = th::font_at(ctx, Step::Body, Weight::Regular);
        let q = self
            .queries
            .cache
            .get(if hidden { "" } else { query }, st.search_mode);
        // A link is its host and the start of its path; the marks for the blanks at the ends of
        // a text go around the title (#222, #232). Nothing else changes the title.
        let shown = match e {
            Entry::Clip(c) => {
                let revealed = self.history.reveal.contains_key(&c.id);
                crate::views::row_text(c, st, revealed, &self.secrets.names)
            }
            Entry::Snippet { .. } => crate::views::RowText {
                title: title.clone(),
                ..Default::default()
            },
        };
        let display = format!("{}{}", shown.title, shown.tail);
        let mut job = highlighted(
            &display,
            &q,
            st,
            body.clone(),
            pal.text_primary,
            pal.accent_text,
            right - left,
        );
        if !shown.tail.is_empty() {
            quiet_tail(
                &mut job,
                shown.title.len(),
                pal.text_tertiary,
                pal.text_primary,
            );
        }
        if !shown.before.is_empty() || !shown.after.is_empty() {
            job =
                crate::marks::wrap_job(job, &shown.before, &shown.after, &body, pal.text_tertiary);
        }
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let gw = galley.size().x;
        p.galley(
            pos2(left, rect.center().y - galley.size().y / 2.0),
            galley,
            pal.text_primary,
        );
        if masked {
            // Secrets: the name, then dots. The value is never shown in the list.
            th::text_elided(
                &p,
                pos2(left + gw + 8.0, rect.center().y),
                Align2::LEFT_CENTER,
                "••••••",
                body,
                pal.text_tertiary,
                right - left - gw - 8.0,
            );
        }
        // A snippet with a description carries a mark in the pin slot (it opens beside the list).
        if described {
            let x = rect.right() - 8.0 - tok::ROW_TIME_W - 8.0 - tok::ROW_PIN_W / 2.0;
            crate::icons::paint_at(
                &p,
                Icon::Info,
                pos2(x, rect.center().y),
                14.0,
                if selected {
                    pal.accent_text
                } else {
                    pal.text_tertiary
                },
            );
        }
        if let Some(keys) = crate::keymap::quick(num) {
            th::paint_hint_in(ui, rect.shrink2(vec2(4.0, 6.0)), &keys);
        }
        crate::keys::note_row_focus(ctx, &resp);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// The detail panel in `rect` (spec §6.7): for an item, the window's own panel (`detail.rs`:
    /// Paste, Copy only, Pin, More actions, Delete; secrets masked until Show); for a snippet its
    /// header, Paste and Copy only, its description and its content.
    fn popup_side_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: Rect,
        e: Option<&Entry>,
        st: &store::Settings,
    ) {
        let pal = th::pal(ctx);
        ui.painter().vline(
            rect.left(),
            rect.y_range(),
            Stroke::new(
                1.0,
                if pal.theme == th::ColorTheme::HighContrast {
                    pal.border_control
                } else {
                    pal.border_subtle
                },
            ),
        );
        let Some(e) = e else { return };
        let (tab, dialog) = (self.tab, self.dialog_open());
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min))
                .id_salt("popup-detail"),
        );
        child.shrink_clip_rect(rect);
        egui::ScrollArea::vertical()
            .id_salt("popup-detail-scroll")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(PAD as i8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match e {
                            Entry::Clip(c) => self.history_detail(ui, ctx, c, st),
                            Entry::Snippet {
                                id,
                                folder,
                                title,
                                content,
                                image,
                                lang,
                                description,
                            } => {
                                self.popup_snippet_detail(
                                    ui,
                                    ctx,
                                    *id,
                                    folder,
                                    title,
                                    content,
                                    *image,
                                    *lang,
                                    description,
                                    crate::app::pastes_on_choosing(st.auto_paste),
                                );
                            }
                        }
                    });
            });
        // "Open in Secrets" and "Save to Secrets…" belong to the full window.
        if self.popup.open.is_some() && (self.tab != tab || (!dialog && self.dialog_open())) {
            self.show_full(ctx);
        }
    }

    /// A snippet in the detail panel (`05-03`): tile, title and folder badge; Paste and Copy only;
    /// the description; the content (code in colour, a picture or the text).
    #[allow(
        clippy::too_many_arguments,
        reason = "a drawing helper: each part comes from a different place in the caller"
    )]
    fn popup_snippet_detail(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        id: u64,
        folder: &str,
        title: &str,
        content: &str,
        image: bool,
        lang: Option<crate::code::Lang>,
        description: &str,
        auto_paste: bool,
    ) {
        let t = crate::i18n::t;
        let pal = th::pal(ctx);
        ui.spacing_mut().item_spacing.y = 12.0;
        let texture = if image {
            self.media.texture(ctx, &self.store, id)
        } else {
            None
        };
        let tile = match &texture {
            Some(tex) => Tile::Picture(tex),
            None if image => Tile::Icon(Icon::Image, TileKind::Neutral),
            None if lang.is_some() => Tile::Icon(Icon::Code, TileKind::Neutral),
            None => Tile::Icon(Icon::Snippet, TileKind::Neutral),
        };
        let badge = [(folder, BadgeKind::Neutral)];
        let badges = if folder.is_empty() { &[][..] } else { &badge };
        crate::detail::header(ui, &tile, title, badges);
        let how = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            crate::app::use_buttons(ui, auto_paste)
        });
        if let Some(how) = how.inner {
            self.pick(ctx, Pick::Snippet(id), how);
            return;
        }
        if !description.trim().is_empty() {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(
                    RichText::new(t("Description"))
                        .font(th::font_at(ctx, Step::Label, Weight::Regular))
                        .color(pal.text_secondary),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(description.trim())
                            .font(th::font_at(ctx, Step::Body, Weight::Regular))
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
            });
        }
        let max_h = (ui.available_height() - 24.0).max(96.0);
        crate::detail::content_box(ui, |ui| match &texture {
            Some(tex) => {
                let sz = tex.resolution_vec2();
                let s = (ui.available_width() / sz.x).min(max_h / sz.y).min(1.0);
                ui.vertical_centered(|ui| ui.image((tex.id(), sz * s)));
            }
            None => {
                egui::ScrollArea::vertical()
                    .id_salt("popup-snippet")
                    .max_height(max_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| match lang {
                        Some(l) => {
                            let job = crate::code::highlight(
                                content,
                                l,
                                &pal,
                                Step::Mono.size(),
                                ui.available_width(),
                            );
                            ui.add(egui::Label::new(job).wrap().selectable(true));
                        }
                        None => {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(content)
                                        .font(th::font_at(ctx, Step::Body, Weight::Regular))
                                        .color(pal.text_primary),
                                )
                                .wrap()
                                .selectable(true),
                            );
                        }
                    });
            }
        });
    }

    /// The footer (spec §6.7): one 32-point bar under a hairline, with Open ClipCraft and
    /// Settings… on the left and Clear history… last at the far right, Ghost buttons.
    fn popup_footer(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        confirm: bool,
        ask: &mut Option<Ask>,
    ) {
        let pal = th::pal(ui.ctx());
        let line = if pal.theme == th::ColorTheme::HighContrast {
            pal.border_control
        } else {
            pal.border_subtle
        };
        ui.painter().hline(
            rect.left() + EDGE..=rect.right() - EDGE,
            rect.top() + 0.5,
            Stroke::new(1.0, line),
        );
        let bar = Rect::from_min_size(
            pos2(rect.left() + 4.0, rect.top() + 1.0),
            vec2(rect.width() - 8.0, tok::CONTROL_H),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(bar)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if widgets::button(ui, Kind::Ghost, "Open ClipCraft").clicked() {
                    *ask = Some(Ask::Window);
                }
                if widgets::button(ui, Kind::Ghost, "Settings…")
                    .hint_label(crate::keymap::shown("window.settings"))
                    .clicked()
                {
                    *ask = Some(Ask::Settings);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // "…" only when it asks first (Settings → Privacy), as in the menu-bar menu.
                    let label = if confirm {
                        "Clear history…"
                    } else {
                        "Clear history"
                    };
                    if widgets::button(ui, Kind::Ghost, label)
                        .hint_label(crate::keymap::shown("window.clear"))
                        .clicked()
                    {
                        *ask = Some(Ask::Clear);
                    }
                });
            },
        );
    }
}

impl PopupState {
    /// The empty and no-match states (`05-05`), centred in the list.
    fn empty(&mut self, ui: &mut egui::Ui, tab: PopupTab, searching: bool, one_folder: bool) {
        let t = crate::i18n::t;
        let (icon, title, text) = match (!searching, tab) {
            (false, _) => (Icon::Search, t("No matches"), ""),
            (true, PopupTab::History) => (
                Icon::History,
                t("Nothing copied yet"),
                t("Copy anything in any app and it shows up here."),
            ),
            // The Symbols tab never has an empty list: its grid has a message of its own.
            (true, PopupTab::Symbols) => (Icon::Smile, t("No matches"), ""),
            (true, PopupTab::Snippets) => {
                let title = if one_folder {
                    t("No snippets in this folder")
                } else {
                    t("No snippets here yet")
                };
                (
                    Icon::Snippet,
                    title,
                    t("Make them on the Snippets screen of the full window."),
                )
            }
        };
        ui.add_space(((ui.available_height() - 120.0) / 2.0).max(16.0));
        let mut clear = false;
        widgets::empty_state(ui, icon, title, text, |ui| {
            if searching {
                clear = widgets::button(ui, Kind::Secondary, "Clear search").clicked();
            }
        });
        if clear && let Some(pp) = &mut self.open {
            pp.search.clear();
            pp.chips.clear();
            pp.sel = 0;
            pp.focus_search = true;
        }
    }

    /// With the search field switched off (`05-04`): what was typed, as a chip that clears it.
    fn filter_chip(&mut self, ui: &mut egui::Ui, query: &str) {
        let pal = th::pal(ui.ctx());
        let mut clear = false;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), tok::CONTROL_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.label(
                    RichText::new(crate::i18n::t("Filter"))
                        .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                        .color(pal.text_secondary),
                );
                let font = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
                let g = ui
                    .painter()
                    .layout_no_wrap(query.to_string(), font, pal.text_primary);
                let w = (8.0 + g.size().x + 6.0 + 12.0 + 8.0).min(ui.available_width());
                let (rect, resp) = ui.allocate_exact_size(vec2(w, tok::CONTROL_H), Sense::click());
                let chip = rect.shrink2(vec2(0.0, 2.0));
                let fill = if resp.hovered() {
                    th::over(pal.hover, pal.selected)
                } else {
                    pal.hover
                };
                ui.painter()
                    .rect_filled(chip, CornerRadius::same(tok::R_BADGE), fill);
                let text_w = (chip.width() - 8.0 - 6.0 - 12.0 - 8.0).max(0.0);
                th::text_elided(
                    ui.painter(),
                    pos2(chip.left() + 8.0, chip.center().y),
                    Align2::LEFT_CENTER,
                    query,
                    th::font_at(ui.ctx(), Step::Body, Weight::Regular),
                    pal.text_primary,
                    text_w,
                );
                crate::icons::paint_at(
                    ui.painter(),
                    Icon::Close,
                    pos2(chip.right() - 8.0 - 6.0, chip.center().y),
                    12.0,
                    pal.text_secondary,
                );
                th::accessible(
                    ui,
                    &resp,
                    chip,
                    tok::R_BADGE,
                    egui::Role::Button,
                    crate::i18n::t("Clear filter"),
                    None,
                );
                clear = resp.clicked();
            },
        );
        if clear && let Some(pp) = &mut self.open {
            pp.search.clear();
            pp.sel = 0;
        }
    }

    /// The header row (spec §6.7): the search field (its placeholder names the scope), History /
    /// Snippets as two icon segments (Tab switches), Preview (⌃Space) and Window.
    fn header(
        &mut self,
        ui: &mut egui::Ui,
        tab: PopupTab,
        folder: Option<&str>,
        preview_on: bool,
        recent_symbols: &[String],
        ask: &mut Option<Ask>,
    ) {
        let w = ui.available_width();
        // Three 32-point segments in their track, two icon buttons, 8 apart.
        let tools = (2.0 + 32.0 + 2.0 + 32.0 + 2.0 + 32.0 + 2.0)
            + GAP
            + tok::CONTROL_H
            + GAP
            + tok::CONTROL_H;
        ui.allocate_ui_with_layout(
            vec2(w, tok::CONTROL_H),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                let hint = search_hint(tab, folder);
                let focus = self.open.as_ref().is_some_and(|p| p.focus_search);
                if let Some(pp) = &mut self.open {
                    let r = widgets::search_field_with_id(
                        ui,
                        &mut pp.search,
                        &hint,
                        None,
                        (w - tools - GAP).max(120.0),
                        Some(popup_search_id()),
                    );
                    // Filters work on the History tab (#424): say so where it is typed.
                    let r = if tab == PopupTab::History {
                        r.on_hover_text(crate::search_filters::tooltip())
                    } else {
                        r
                    };
                    crate::tour_ui::register_rect(ui, crate::tour_ui::Anchor::PopupSearch, r.rect);
                    if focus {
                        r.request_focus();
                        pp.focus_search = false;
                    }
                    if r.changed() {
                        pp.sel = 0;
                    }
                }
                let mut chosen = tab;
                let segments = ui.scope(|ui| {
                    widgets::segmented_icons(
                        ui,
                        &mut chosen,
                        &[
                            (PopupTab::History, Icon::History, "History"),
                            (PopupTab::Snippets, Icon::Snippet, "Snippets"),
                            (PopupTab::Symbols, Icon::Smile, "Symbols"),
                        ],
                    )
                });
                crate::tour_ui::register_rect(
                    ui,
                    crate::tour_ui::Anchor::PopupTabs,
                    segments.response.rect,
                );
                if segments.inner
                    && let Some(pp) = &mut self.open
                {
                    if chosen == PopupTab::Symbols && pp.tab != chosen {
                        pp.shelf = crate::symbols::Shelf::first(recent_symbols);
                    }
                    pp.tab = chosen;
                    pp.folder = None;
                    pp.sel = 0;
                    pp.focus_search = true;
                }
                let preview_keys = crate::keymap::shown("popup.preview");
                let tip = match &preview_keys {
                    Some(keys) => crate::i18n::tf("Preview ({})", &[keys]),
                    None => crate::i18n::t("Preview").to_string(),
                };
                if widgets::icon_button_with(ui, Icon::Panel, "Preview", preview_on, false)
                    .hint_label(preview_keys)
                    .on_hover_text(tip)
                    .clicked()
                {
                    *ask = Some(Ask::Preview);
                }
                if widgets::icon_button(ui, Icon::Window, "Open the full ClipCraft window")
                    .clicked()
                {
                    *ask = Some(Ask::Window);
                }
            },
        );
    }

    /// Make room for the side panel, or take it away. The panel is on the right, as in the full
    /// window (#33), so the window grows to the right and the list stays under the pointer;
    /// only near the right edge of the screen does it move left (never off that screen), and
    /// back when the panel closes.
    fn resize_side(&mut self, ctx: &egui::Context, on: bool) {
        let size = popup_size(on);
        let screen = platform::screen_under_cursor(ctx.pixels_per_point());
        if let (Some(r), Some(pp)) = (ctx.input(|i| i.viewport().outer_rect), self.open.as_mut()) {
            let dx = if on {
                side_shift(r, screen)
            } else {
                -pp.side_shift
            };
            pp.side_shift = if on { dx } else { 0.0 };
            if dx != 0.0 {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(r.min.x + dx, r.min.y)));
            }
        }
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    }
}

/// The borderless window's edge.
fn popup_edge(ui: &egui::Ui, whole: Rect) {
    let pal = th::pal(ui.ctx());
    let edge = if pal.theme == th::ColorTheme::HighContrast {
        pal.border_control
    } else {
        pal.border_subtle
    };
    ui.painter().rect_stroke(
        whole,
        CornerRadius::ZERO,
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
}

/// What a row's tile shows.
enum TileFill {
    Icon(Icon, TileKind),
    Picture(egui::TextureHandle),
    Swatch(clipcraft_color::Rgba),
}

mod symbols;

#[cfg(test)]
mod tests;
