use crate::theme::Named as _;
use crate::platform;
use crate::store::{
    self, Clip, ClipData, Folder, Sensitive, Store, ThemeChoice,
    hash_image, hash_text, now_secs,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Key, Layout, Margin, Modifiers, Panel,
    RichText, Sense, Stroke, TextureHandle, ViewportCommand, pos2, vec2,
};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

pub const PRIVATE: Color32 = Color32::from_rgb(232, 112, 64);
pub const PIN: Color32 = Color32::from_rgb(240, 180, 40);
pub const SECRET: Color32 = Color32::from_rgb(168, 130, 255);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tab {
    History,
    Snippets,
    Secrets,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Filter {
    All,
    Text,
    Images,
    Pinned,
    Temporary,
    Secrets,
}

/// Is this filter shown under History in the sidebar? "All" always; the others only when they
/// have items, or when they are the one chosen (so it can be seen, and left).
pub fn chip_shown(f: Filter, count: usize, chosen: Filter) -> bool {
    f == Filter::All || count > 0 || f == chosen
}

impl Filter {
    pub const ALL: [Filter; 6] = [Filter::All, Filter::Text, Filter::Images, Filter::Pinned, Filter::Temporary, Filter::Secrets];

    /// Is `c` one of this filter's items?
    pub fn matches(self, c: &Clip) -> bool {
        match self {
            Filter::All => true,
            Filter::Text => c.text().is_some(),
            Filter::Secrets => c.secret_id().is_some(),
            Filter::Images => c.is_image(),
            Filter::Pinned => c.pinned,
            Filter::Temporary => c.sensitive.is_some() && c.text().is_some(),
        }
    }

    /// Its kind icon in the sidebar (spec §5.1).
    pub fn icon(self) -> crate::icons::Icon {
        use crate::icons::Icon;
        match self {
            Filter::All => Icon::Rows,
            Filter::Text => Icon::Text,
            Filter::Images => Icon::Image,
            Filter::Pinned => Icon::Pin,
            Filter::Temporary => Icon::Timer,
            Filter::Secrets => Icon::Lock,
        }
    }

    /// For check pictures (CLIPCRAFT_FILTER): "all", "text", "images", "pinned", "temporary" or
    /// "secrets".
    pub fn from_name(n: &str) -> Option<Filter> {
        Filter::ALL.into_iter().find(|f| format!("{f:?}").eq_ignore_ascii_case(n))
    }

    /// The chip's name (in English; pass it through `t`).
    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Text => "Text",
            Filter::Images => "Images",
            Filter::Pinned => "Pinned",
            Filter::Temporary => "Temporary",
            Filter::Secrets => "Secrets",
        }
    }
}

/// Keys pressed for list navigation this frame.
#[derive(Default)]
pub struct ListKeys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub enter: bool,
    /// ⌘/Ctrl+Enter: copy without pasting.
    pub copy_only: bool,
    /// ⌘/Ctrl+1–9.
    pub quick: Option<usize>,
    /// ⌘N new item, ⇧⌘N new folder, ⌘⌫ delete, ⌘I show, ⌘P pin.
    pub new: bool,
    pub new_folder: bool,
    pub delete: bool,
    pub show: bool,
    pub pin: bool,
}

/// Move a selection one step through `ids` (clamped at the ends).
pub fn step(ids: &[u64], current: Option<u64>, delta: i32) -> Option<u64> {
    if ids.is_empty() {
        return None;
    }
    let pos = current.and_then(|c| ids.iter().position(|x| *x == c));
    let next = match pos {
        None => 0,
        Some(p) => (p as i32 + delta).clamp(0, ids.len() as i32 - 1) as usize,
    };
    Some(ids[next])
}

/// One line of the History list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListRow {
    /// "PINNED" header with its count.
    Pinned(usize),
    /// "RECENT" header (only under pinned items) with its count.
    Recent(usize),
    /// An item and the number shown beside it (⌘1–9 use the first nine).
    Item { id: u64, num: usize },
}

/// The History list drawn from `order` (pinned items first, as in `visible`): one continuous
/// list, so every item the arrow keys reach is on screen and numbers match positions.
pub fn history_rows(order: &[u64], pinned: usize) -> Vec<ListRow> {
    let pinned = pinned.min(order.len());
    let mut rows = Vec::with_capacity(order.len() + 2);
    if pinned > 0 {
        rows.push(ListRow::Pinned(pinned));
    }
    for (i, id) in order.iter().enumerate() {
        if i == pinned && pinned > 0 {
            rows.push(ListRow::Recent(order.len() - pinned));
        }
        rows.push(ListRow::Item { id: *id, num: i + 1 });
    }
    rows
}

/// The gap between History rows (the spec's "row gap 2", #37). `virtual_list` places every
/// row itself, so egui's item spacing never adds to it.
pub const ROW_GAP: f32 = 2.0;

/// Height of one History row (text or picture) at this density: 40 points (52 for a picture)
/// when comfortable, 32 when compact.
pub fn item_height(image: bool, density: f32) -> f32 {
    (if image { 52.0 } else { 40.0 }) * density
}

/// Height of one History line with the space under it, in points: what `section_header` and
/// `ShelfApp::row` take, and the gap.
pub fn list_row_height(row: ListRow, image: bool, density: f32) -> f32 {
    match row {
        ListRow::Pinned(_) => 28.0 + ROW_GAP,
        ListRow::Recent(_) => 6.0 + 28.0 + ROW_GAP,
        ListRow::Item { .. } => item_height(image, density) + ROW_GAP,
    }
}

/// The rows of a list with these `tops` (each row's top, then the bottom of the last one) that
/// touch the band from `top` to `bottom`.
pub fn visible_rows(tops: &[f32], top: f32, bottom: f32) -> std::ops::Range<usize> {
    let n = tops.len().saturating_sub(1);
    // The first row whose bottom is below `top`, then the first whose top is at or past `bottom`.
    let first = tops[1..].partition_point(|&b| b <= top).min(n);
    let end = tops[..n].partition_point(|&t| t < bottom).max(first);
    first..end
}

/// A vertical list that lays out only the rows in view (#65), so a 10,000-item History costs
/// about one screen of rows per frame. `heights` are the rows' heights (with spacing),
/// `reveal` a row to scroll into view; `draw` draws row `i` into a box of its height.
/// Returns the rows drawn.
pub fn virtual_list(
    ui: &mut egui::Ui,
    id_salt: &str,
    heights: &[f32],
    reveal: Option<usize>,
    mut draw: impl FnMut(&mut egui::Ui, usize),
) -> std::ops::Range<usize> {
    let mut tops = Vec::with_capacity(heights.len() + 1);
    let mut y = 0.0;
    tops.push(0.0);
    for h in heights {
        y += h;
        tops.push(y);
    }
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            // Room at the end while the shortcut strip covers the bottom (spec §5.3).
            ui.set_height(y + crate::shell::strip_reserve(ui.ctx()));
            let origin = ui.max_rect().min;
            let w = ui.available_width();
            let rows = visible_rows(&tops, viewport.top(), viewport.bottom());
            let rect_of = |i: usize| egui::Rect::from_min_size(origin + vec2(0.0, tops[i]), vec2(w, heights[i]));
            for i in rows.clone() {
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect_of(i)).id_salt(("row", i)), |ui| {
                    // Rows are placed by `heights` alone, with no item spacing inside (#37).
                    ui.spacing_mut().item_spacing.y = 0.0;
                    draw(ui, i)
                });
            }
            if let Some(i) = reveal.filter(|&i| i < heights.len()) {
                crate::shell::reveal_above_strip(ui, rect_of(i));
            }
            rows
        })
        .inner
}

/// The window is being closed while "keep running" is on: is this the first time? Marks it as
/// told, so "ClipCraft is still running" is shown once only.
pub fn first_close(st: &mut store::Settings) -> bool {
    !std::mem::replace(&mut st.close_hint_shown, true)
}

/// A shown secret, or the text of a hidden item, is masked again after this many seconds.
pub const REVEAL_SECS: f64 = 10.0;

/// Smallest window, in points at "Normal" interface size. Below about 760 points the rail, the
/// list and the detail panel no longer fit (#17); a larger Interface size raises it in step.
pub const MIN_SIZE: [f32; 2] = [760.0, 480.0];

/// Room left around the smallest window, in screen points: the title bar, the menu bar or
/// taskbar, the Dock. winit gives the monitor's whole size, not the part windows may use.
const SCREEN_MARGIN: [f32; 2] = [40.0, 120.0];

/// The smallest window, in egui points, at interface zoom `zoom` on a monitor of
/// `monitor` points (egui points, so already divided by the zoom; `None` while unknown).
/// It grows with the zoom (MIN_SIZE points) but never past the monitor less a margin (#64),
/// and never below the base MIN_SIZE in screen points (the size at "Normal").
pub fn min_inner_size(zoom: f32, monitor: Option<egui::Vec2>) -> egui::Vec2 {
    let want = egui::vec2(MIN_SIZE[0], MIN_SIZE[1]);
    // MIN_SIZE screen points; below "Normal" the plain MIN_SIZE points are already smaller.
    let base = want / zoom.max(1.0);
    let Some(m) = monitor.filter(|m| m.x > 0.0 && m.y > 0.0) else { return want };
    let usable = m - egui::vec2(SCREEN_MARGIN[0], SCREEN_MARGIN[1]) / zoom.max(0.1);
    want.min(usable).max(base)
}

/// Reads "WxH" (as in CLIPCRAFT_SIZE=760x480) into a window size.
pub fn parse_size(v: &str) -> Option<[f32; 2]> {
    let (w, h) = v.trim().split_once(['x', 'X'])?;
    let (w, h): (f32, f32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w >= 200.0 && h >= 200.0 && w <= 8000.0 && h <= 8000.0).then_some([w, h])
}

/// Has a value shown at `shown_at` been on screen for long enough?
pub fn reveal_over(shown_at: f64, now: f64) -> bool {
    now - shown_at >= REVEAL_SECS
}

/// The keys for "Clear history…" inside the window and the pop-up: ⌥⌘⌫ on a Mac. Elsewhere
/// Ctrl+Shift+Delete, because Ctrl+Alt+Backspace ends the whole session on X11 setups where the
/// server's "zap" option is on (and the X server takes it before any app sees it).
pub fn clear_keys() -> (Modifiers, Key) {
    if cfg!(target_os = "macos") {
        (Modifiers::ALT | Modifiers::COMMAND, Key::Backspace)
    } else {
        (Modifiers::SHIFT | Modifiers::COMMAND, Key::Delete)
    }
}

/// `clear_keys` as shown on this computer: "⌥⌘⌫" or "Ctrl+Shift+Delete".
pub fn clear_keys_label() -> String {
    if cfg!(target_os = "macos") { crate::theme::sc("⌥⌘", "⌫") } else { crate::theme::sc("⇧⌘", "Delete") }
}

/// May Delete, ⌘⌫ (Ctrl+Backspace) and ⌘Z act on the list? Not while the person is typing in a
/// text field: those keys edit text there. The search box with nothing in it is the exception,
/// since it holds the focus whenever History is open and there is no text to edit.
pub fn list_may_take_edit_keys(text_focused: bool, search_focused: bool, search: &str) -> bool {
    !text_focused || (search_focused && search.is_empty())
}

/// The History search box.
pub(crate) fn history_search_id() -> egui::Id {
    egui::Id::unique("history-search")
}

/// Delete or ⌘⌫ (Ctrl+Backspace) pressed to delete the selected history item. Runs before the
/// search box is drawn, so taking the keys here would keep them from the text being edited.
pub(crate) fn take_delete_keys(ctx: &egui::Context, search_id: egui::Id, search: &str) -> bool {
    take_list_keys(ctx, search_id, search, &[(Modifiers::COMMAND, Key::Backspace), (Modifiers::NONE, Key::Delete)])
}

/// Take any of `keys` for the list, unless they belong to the text being edited (see
/// `list_may_take_edit_keys`). Must run before the search box is drawn in the frame.
pub(crate) fn take_list_keys(ctx: &egui::Context, search_id: egui::Id, search: &str, keys: &[(Modifiers, Key)]) -> bool {
    let text_focused = ctx.text_edit_focused();
    let search_focused = ctx.memory(|m| m.has_focus(search_id));
    if !list_may_take_edit_keys(text_focused, search_focused, search) {
        return false;
    }
    ctx.input_mut(|i| keys.iter().any(|(m, k)| i.consume_key(*m, *k)))
}

/// What a global shortcut does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum HotAction {
    History,
    Snippets,
    Secrets,
    Clear,
    Settings,
}

impl HotAction {
    pub const ALL: [HotAction; 5] =
        [HotAction::History, HotAction::Snippets, HotAction::Secrets, HotAction::Clear, HotAction::Settings];

    pub fn label(self) -> &'static str {
        match self {
            HotAction::History => crate::i18n::t("Open history"),
            HotAction::Snippets => crate::i18n::t("Snippets"),
            HotAction::Secrets => crate::i18n::t("Secrets"),
            HotAction::Clear => crate::i18n::t("Clear history"),
            HotAction::Settings => crate::i18n::t("Open settings"),
        }
    }

    pub fn setting(self, st: &mut store::Settings) -> &mut String {
        match self {
            HotAction::History => &mut st.hotkey_history,
            HotAction::Snippets => &mut st.hotkey_snippets,
            HotAction::Secrets => &mut st.hotkey_secrets,
            HotAction::Clear => &mut st.hotkey_clear,
            HotAction::Settings => &mut st.hotkey_settings,
        }
    }
}

/// Something that can be used: a history item, a snippet or a secret.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Clip(u64),
    Snippet(u64),
    Secret(u64),
}

/// A choice in the "Show as code" menu of a History item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LangChoice {
    /// This language, or plain text (None).
    Set(Option<crate::code::Lang>),
    /// Guess the language.
    Detect,
}

/// How it was chosen. The same three rules apply on every screen, in the pop-up, in the
/// menu-bar menu and for an item's own shortcut.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    /// Enter, double-click, the main button, a click in the pop-up or menu, ⌘1–9, the item's
    /// own shortcut: copies, and also pastes when "Paste automatically" is on.
    Use,
    /// ⌘Enter, ⌘-click, "Copy only": copies only.
    CopyOnly,
    /// "Paste" in a right-click menu (and the second button when pasting isn't automatic):
    /// always pastes.
    Paste,
}

/// What Enter (and the main button) is called (#27): "Paste" when pasting is automatic,
/// "Copy" when it isn't. The app never says "Use".
pub fn enter_label(auto_paste: bool) -> &'static str {
    if auto_paste { "Paste" } else { "Copy" }
}

/// The two buttons that use an item, the same on every screen (#27): the main one does what
/// Enter does ("Paste" ⏎, or "Copy" ⏎ when pasting isn't automatic); the other is "Copy only"
/// (⌘⏎), or "Paste" when Enter only copies.
pub fn use_buttons(ui: &mut egui::Ui, auto_paste: bool) -> Option<How> {
    use_buttons_in(ui, auto_paste, true)
}

/// `use_buttons`, with the second one or without it (it is in "More" then).
fn use_buttons_in(ui: &mut egui::Ui, auto_paste: bool, second: bool) -> Option<How> {
    use crate::theme::Hint;
    let mut how = None;
    if crate::theme::primary_button(ui, enter_label(auto_paste)).hint("", "⏎").clicked() {
        how = Some(How::Use);
    }
    if !second {
        return how;
    }
    if auto_paste {
        if crate::theme::ghost_button(ui, "Copy only", false).hint("⌘", "⏎").on_hover_text(crate::i18n::t("Copy it without pasting")).clicked() {
            how = Some(How::CopyOnly);
        }
    } else if crate::theme::ghost_button(ui, "Paste", false).on_hover_text(crate::i18n::t("Copy, step aside and paste into the app you were using")).clicked() {
        how = Some(How::Paste);
    }
    how
}

/// The second use button: "Copy only" when Enter pastes, "Paste" when it only copies.
fn second_use(auto_paste: bool) -> (&'static str, How) {
    if auto_paste { ("Copy only", How::CopyOnly) } else { ("Paste", How::Paste) }
}

/// Space between the preview's buttons.
const PREVIEW_GAP: f32 = 6.0;

/// What fits in the preview's row of buttons (#28), from least to most.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum RowFit {
    /// The main button, Pin and "More" (which holds the second use button and Delete).
    Tight,
    /// Both use buttons, Pin and "More" (which holds Delete).
    NoDelete,
    /// Everything, with Delete at the end of the row.
    All,
}

impl RowFit {
    /// Which of the row fits in `room` points, given the widths of the main button, the
    /// second one and "More" (Pin and Delete are icon buttons, `ICON_W` wide).
    pub fn for_room(room: f32, main: f32, second: f32, more: f32) -> RowFit {
        const ICON_W: f32 = 38.0;
        let tight = main + ICON_W + more + 2.0 * PREVIEW_GAP;
        let no_delete = tight + second + PREVIEW_GAP;
        if room >= no_delete + ICON_W + PREVIEW_GAP {
            RowFit::All
        } else if room >= no_delete {
            RowFit::NoDelete
        } else {
            RowFit::Tight
        }
    }
}

/// What fits in the preview's row here: the buttons' widths as `primary_button` and
/// `ghost_icon` draw them.
fn preview_row_fit(ui: &egui::Ui, auto_paste: bool) -> RowFit {
    let w = |text: &str, size: f32| ui.painter().layout_no_wrap(crate::i18n::t(text).to_string(), FontId::proportional(size), Color32::WHITE).size().x;
    let main = w(enter_label(auto_paste), 13.5) + 28.0;
    let second = w(second_use(auto_paste).0, 13.0) + 24.0;
    let more = w("More ▾", 13.0) + 24.0;
    RowFit::for_room(ui.available_width(), main, second, more)
}

/// What was pressed in a preview's row of buttons.
#[derive(Default)]
pub(crate) struct RowPress {
    pub how: Option<How>,
    pub pin: bool,
    pub delete: bool,
}

/// The preview's one fixed row of buttons (#28), the same for every History item, secrets
/// included: the use buttons, Pin, "More ▾" and Delete at the right end. In a narrow panel
/// Delete, then the second use button, move into "More". `more` adds the item's own actions
/// to the menu; `delete` is what Delete is called (its tooltip and its line in "More").
pub(crate) fn preview_row(ui: &mut egui::Ui, auto_paste: bool, pinned: bool, delete: &str, more: impl FnOnce(&mut egui::Ui)) -> RowPress {
    use crate::icons::Icon;
    use crate::theme::{Hint, sc};
    let t = crate::i18n::t;
    let mut press = RowPress::default();
    let fit = preview_row_fit(ui, auto_paste);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = PREVIEW_GAP;
        press.how = use_buttons_in(ui, auto_paste, fit >= RowFit::NoDelete);
        let pin_tip = if pinned { t("Unpin") } else { t("Pin") };
        if crate::theme::ghost_icon(ui, Some(Icon::Pin), "", false).hint("⌘", "P").on_hover_text(pin_tip).named(pin_tip).clicked() {
            press.pin = true;
        }
        let button = crate::theme::ghost_button(ui, "More ▾", false).on_hover_text(t("More actions"));
        egui::Popup::menu(&button)
            .info(egui::UiStackInfo::new(egui::UiKind::Menu))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(200.0);
                if fit == RowFit::Tight {
                    let (label, second) = second_use(auto_paste);
                    let keys = if auto_paste { sc("⌘", "⏎") } else { String::new() };
                    if ui.add(egui::Button::new(t(label)).shortcut_text(keys)).clicked() {
                        press.how = Some(second);
                        ui.close();
                    }
                    ui.separator();
                }
                more(ui);
                if fit < RowFit::All {
                    ui.separator();
                    if ui.add(egui::Button::new(RichText::new(t(delete)).color(crate::theme::pal(ui.ctx()).danger)).shortcut_text(sc("⌘", "⌫"))).clicked() {
                        press.delete = true;
                        ui.close();
                    }
                }
            });
        if fit == RowFit::All {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if crate::theme::ghost_icon(ui, Some(Icon::Trash), "", true).hint("⌘", "⌫").on_hover_text(t(delete)).named(t(delete)).clicked() {
                    press.delete = true;
                }
            });
        }
    });
    press
}

/// A small icon button drawn in a History row, ending at `right` (#35). Returns its response
/// and where the next thing to its left ends.
fn row_icon_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    id: egui::Id,
    right: f32,
    cy: f32,
    icon: crate::icons::Icon,
    color: Color32,
    hover_color: Color32,
    label: &str,
) -> (egui::Response, f32) {
    let rect = egui::Rect::from_center_size(pos2(right - 12.0, cy), vec2(24.0, 24.0));
    let r = ui.interact(rect, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let lit = r.hovered() || crate::theme::shows_focus(&r);
    if lit {
        painter.rect_filled(rect, CornerRadius::same(6), crate::theme::alpha(hover_color, 40));
    }
    crate::icons::paint_at(painter, icon, rect.center(), 14.0, if lit { hover_color } else { color });
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    crate::theme::focus_ring(painter, &r, rect, 6);
    (r, rect.left())
}

/// "Paste" and "Copy only" for a right-click menu, each doing just that (#27).
pub fn use_menu(ui: &mut egui::Ui) -> Option<How> {
    let mut how = None;
    if ui.button(crate::i18n::t("Paste")).clicked() {
        how = Some(How::Paste);
        ui.close();
    }
    if ui.button(crate::i18n::t("Copy only")).clicked() {
        how = Some(How::CopyOnly);
        ui.close();
    }
    how
}

/// What a registered global shortcut triggers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HotTarget {
    Action(HotAction),
    /// Open the quick pop-up with this snippet folder.
    Folder(u64),
    /// Paste this snippet straight away.
    Snippet(u64),
}

/// Which shortcut box is waiting for keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum RecKey {
    Action(HotAction),
    Folder(u64),
    Snippet(u64),
}

pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    registered: Vec<(HotKey, HotTarget)>,
}

pub struct ShelfApp {
    pub(crate) store: Arc<Mutex<Store>>,
    pub(crate) clipboard: Option<arboard::Clipboard>,
    pub(crate) tab: Tab,
    pub(crate) search: String,
    pub(crate) filter: Filter,
    pub(crate) selected: Option<u64>,
    pub(crate) visible: Vec<u64>,
    /// Hidden items shown for now, and when each was shown (masked again after `REVEAL_SECS`).
    pub(crate) reveal: HashMap<u64, f64>,
    pub(crate) textures: HashMap<u64, TextureHandle>,
    pub(crate) sel_folder: Option<u64>,
    pub(crate) sel_snippet: Option<u64>,
    pub(crate) hotkeys: Option<Hotkeys>,
    pub(crate) hotkey_error: Option<String>,
    /// Which shortcut is waiting for keys to be pressed.
    pub(crate) recording: Option<RecKey>,
    pub(crate) settings_section: crate::settings_ui::Section,
    pub(crate) login_error: Option<String>,
    pub(crate) exclude_sel: Option<usize>,
    pub(crate) exclude_new: String,
    pub(crate) pattern_new: String,
    pub(crate) pending_hotkeys: Arc<Mutex<Vec<u32>>>,
    pub(crate) screenshot: Option<PathBuf>,
    pub(crate) frames: u32,
    pub(crate) shot_requested: bool,
    pub(crate) last_save: f64,
    pub(crate) toast: Option<crate::toast::Toast>,
    pub(crate) focus_search: bool,
    /// The theme fields last handed to egui and the title bar (spec §3.2).
    pub(crate) applied_theme: Option<(ThemeChoice, crate::theme::ColorTheme)>,
    pub(crate) confirm_clear: bool,
    pub(crate) tray: Option<crate::tray::Tray>,
    pub(crate) tray_error: Option<String>,
    pub(crate) pending_tray: Arc<Mutex<Vec<String>>>,
    pub(crate) quitting: bool,
    pub(crate) asked_permission: bool,
    pub(crate) sel_secret: Option<u64>,
    pub(crate) secret_names: HashMap<u64, String>,
    pub(crate) secret_search: String,
    pub(crate) revealed_secret: Option<(u64, String)>,
    /// When `revealed_secret` was shown.
    pub(crate) secret_shown_at: f64,
    pub(crate) secret_dialog: Option<crate::secrets_ui::SecretDraft>,
    pub(crate) confirm_delete_secret: Option<u64>,
    pub(crate) paste_blocked: bool,
    /// Row that was just copied, and when (for the copy flash).
    pub(crate) flash: Option<(u64, f64)>,
    /// The selection moved with the keyboard: scroll it into view this frame.
    pub(crate) scroll_to_sel: bool,
    /// The "Choose apps" window for the Exclude list, when open.
    pub(crate) app_picker: Option<crate::app_picker::AppPicker>,
    /// App icons by path (None = this system gave none), and how many may still load this frame.
    pub(crate) app_icons: HashMap<String, Option<TextureHandle>>,
    pub(crate) icon_budget: usize,
    /// The quick pop-up, while the window is showing as one.
    pub(crate) popup: Option<crate::popup::Popup>,
    /// Where the full window was before it turned into the pop-up.
    pub(crate) saved_geom: Option<egui::Rect>,
    /// Search mode from Settings, copied here each frame (so searching never waits on a lock).
    pub(crate) search_mode: store::SearchMode,
    /// Frames to wait before showing the pop-up (lets the resize land first).
    pub(crate) popup_show_in: u8,
    /// The (colour theme, accent) egui's style was last built for (`theme::apply_style`).
    pub(crate) applied_look: Option<(crate::theme::ColorTheme, crate::theme::Accent)>,
    pub(crate) welcome: Option<crate::onboarding::Welcome>,
    pub(crate) reset_dialog: Option<crate::onboarding::ResetDialog>,
    /// Snippets screen: showing every folder at once, and its search text.
    pub(crate) snip_all: bool,
    pub(crate) snip_search: String,
    /// The folder the pop-up should open on (set just before opening it).
    pub(crate) popup_folder: Option<u64>,
    pub(crate) confirm_delete_folder: Option<u64>,
    /// The snippet waiting for a second "Delete" (or ⌘⌫) to be deleted.
    pub(crate) confirm_delete_snippet: Option<u64>,
    /// The last deleted history item or snippet, while "Undo" is offered.
    pub(crate) undo: Option<crate::undo::Undo>,
    /// A shortcut just captured for the box that is recording.
    pub(crate) recorded: Option<String>,
    /// Global shortcuts are switched off while a box is recording.
    pub(crate) hotkeys_suspended: bool,
    /// The box that is recording was drawn this frame.
    pub(crate) rec_alive: bool,
    /// About page: (when measured, bytes on disk).
    pub(crate) about_disk: Option<(f64, u64)>,
    /// The by-hand shortcut builder (▾ next to each shortcut box).
    pub(crate) manual: crate::shortcuts::Manual,
    /// The minimum window size last sent (points), see `min_inner_size`.
    pub(crate) min_size_sent: Option<egui::Vec2>,
    /// "ClipCraft is still running", shown the first time the window is closed.
    pub(crate) close_hint: bool,
    /// Where the update check stands (#74), shared with its background thread.
    pub(crate) updates: crate::update::Shared,
    /// Check pictures only: CLIPCRAFT_GALLERY=1 draws the components gallery instead of the app.
    pub(crate) gallery: bool,
    /// Check pictures only: CLIPCRAFT_TOAST=success|info|error|undo keeps that toast showing.
    pub(crate) demo_toast: Option<String>,
    /// The status bar's keyboard button keeps the shortcut strip open.
    pub(crate) strip_on: bool,
    /// Where the content starts: the sidebar's width (0 in the pop-up). Toasts centre on the rest.
    pub(crate) content_left: f32,
    /// The sidebar is its rail (a narrow window): the screens show their pop-up buttons.
    pub(crate) rail: bool,
    /// ← → chose another snippet folder: the sidebar scrolls it into view.
    pub(crate) reveal_folder: bool,
}

impl ShelfApp {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>, start_hidden: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        // Inter on every system; symbols like ⌘ ↑ ✕ come with the app on Linux and Windows (#25).
        crate::theme::install_fonts(&ctx);
        crate::theme::apply_style(&ctx);
        crate::theme::set_force_focus_ring(crate::theme::forces_focus_ring(screenshot.is_some(), std::env::var_os("CLIPCRAFT_TAB").as_deref()));

        let store = if screenshot.is_some() {
            // Pictures for checks use sample data, never the person's real clipboard
            // (CLIPCRAFT_EMPTY=1: no data at all, for the empty states).
            let mut s = if std::env::var_os("CLIPCRAFT_EMPTY").is_some() { crate::views::empty_demo_store() } else { crate::views::demo_store() };
            // Review-only hooks for check pictures: theme, accent, effects, density and
            // interface size.
            crate::settings_ui::apply_look_hooks(&mut s.settings, |k| std::env::var(k).ok());
            if let Some(v) = std::env::var("CLIPCRAFT_SCALE").ok().and_then(|v| v.parse::<f32>().ok()) {
                s.settings.ui_scale = v;
            }
            // Saving paused, as the sidebar's Saving row (or ⌥⌘P) would leave it.
            if std::env::var_os("CLIPCRAFT_PAUSED").is_some() {
                s.paused = true;
            }
            // A long history, to check that History stays quick (#65).
            if let Some(n) = std::env::var("CLIPCRAFT_DEMO_ITEMS").ok().and_then(|v| v.parse::<usize>().ok()) {
                crate::views::add_demo_items(&mut s, n.min(100_000));
            }
            s
        } else {
            Store::load()
        };
        let settings = store.settings.clone();
        let store = Arc::new(Mutex::new(store));

        let mut app = Self {
            store: store.clone(),
            clipboard: None,
            tab: Tab::History,
            search: String::new(),
            filter: Filter::All,
            selected: None,
            visible: Vec::new(),
            reveal: HashMap::new(),
            textures: HashMap::new(),
            sel_folder: None,
            sel_snippet: None,
            hotkeys: None,
            hotkey_error: None,
            recording: None,
            settings_section: crate::settings_ui::Section::General,
            login_error: None,
            exclude_sel: None,
            exclude_new: String::new(),
            pattern_new: String::new(),
            pending_hotkeys: Arc::new(Mutex::new(Vec::new())),
            screenshot: screenshot.clone(),
            frames: 0,
            shot_requested: false,
            last_save: 0.0,
            toast: None,
            focus_search: true,
            applied_theme: None,
            confirm_clear: false,
            tray: None,
            tray_error: None,
            pending_tray: Arc::new(Mutex::new(Vec::new())),
            quitting: false,
            asked_permission: false,
            sel_secret: None,
            secret_names: HashMap::new(),
            secret_search: String::new(),
            revealed_secret: None,
            secret_shown_at: 0.0,
            secret_dialog: None,
            confirm_delete_secret: None,
            paste_blocked: false,
            flash: None,
            scroll_to_sel: false,
            app_picker: None,
            app_icons: HashMap::new(),
            icon_budget: 0,
            popup: None,
            saved_geom: None,
            search_mode: store::SearchMode::Mixed,
            popup_show_in: 0,
            applied_look: None,
            welcome: None,
            reset_dialog: None,
            snip_all: false,
            snip_search: String::new(),
            popup_folder: None,
            confirm_delete_folder: None,
            confirm_delete_snippet: None,
            undo: None,
            recorded: None,
            hotkeys_suspended: false,
            rec_alive: false,
            about_disk: None,
            manual: crate::shortcuts::Manual::default(),
            min_size_sent: None,
            close_hint: false,
            updates: Default::default(),
            gallery: screenshot.is_some() && std::env::var("CLIPCRAFT_GALLERY").as_deref() == Ok("1"),
            demo_toast: screenshot.as_ref().and_then(|_| std::env::var("CLIPCRAFT_TOAST").ok()),
            strip_on: false,
            content_left: 0.0,
            rail: false,
            reveal_folder: false,
        };
        // Lets a check picture open on a given screen.
        app.tab = match std::env::var("CLIPCRAFT_START_TAB").as_deref() {
            Ok("snippets") => Tab::Snippets,
            Ok("secrets") => Tab::Secrets,
            Ok(t) if t.starts_with("settings") => Tab::Settings,
            _ => Tab::History,
        };
        // Check pictures only: the Snippets and Secrets hooks open their screen (spec §8.2).
        if let Some(tab) = screenshot.as_ref().and_then(|_| crate::snippets_ui::hook_tab(|k| std::env::var(k).ok())) {
            app.tab = tab;
        }
        // Check pictures only: CLIPCRAFT_FILTER=all|text|images|pinned|temporary|secrets opens
        // History on that filter.
        if let Some(f) = screenshot.as_ref().and_then(|_| std::env::var("CLIPCRAFT_FILTER").ok()).as_deref().and_then(Filter::from_name) {
            app.filter = f;
        }
        crate::i18n::set_language(store.lock().unwrap().settings.language);
        if std::env::var("CLIPCRAFT_LANG").as_deref() == Ok("pt") {
            crate::i18n::set_language(crate::i18n::Language::Portuguese);
        }
        if (screenshot.is_none() && store.lock().unwrap().first_run) || std::env::var("CLIPCRAFT_OPEN_WELCOME").is_ok() {
            app.open_welcome();
        }
        if std::env::var_os("CLIPCRAFT_TEST_RECORD").is_some() {
            app.recording = Some(RecKey::Action(HotAction::Secrets));
            app.rec_alive = true;
        }
        if std::env::var("CLIPCRAFT_OPEN_POPUP").is_ok() {
            app.open_popup(&ctx, crate::popup::PopupTab::History);
        }
        if std::env::var("CLIPCRAFT_OPEN_PICKER").is_ok() {
            app.open_app_picker();
        }
        // Check pictures only: pasting blocked by macOS, as after choosing an item without the
        // Accessibility permission (the History banner, Settings → General and About).
        if screenshot.is_some() && std::env::var_os("CLIPCRAFT_PASTE_BLOCKED").is_some() {
            platform::force_paste_blocked();
            app.paste_blocked = true;
        }
        app.settings_section = crate::settings_ui::Section::from_name(
            std::env::var("CLIPCRAFT_START_TAB").ok().as_deref().and_then(|t| t.strip_prefix("settings:")).unwrap_or(""),
        );
        {
            let s = store.lock().unwrap();
            app.selected = s.clips.first().map(|c| c.id);
            app.sel_folder = s.folders.first().map(|f| f.id);
            app.sel_snippet = s.folders.first().and_then(|f| f.snippets.first()).map(|s| s.id);
            // For check pictures: start on the first item shown as code.
            if screenshot.is_some() && std::env::var_os("CLIPCRAFT_SELECT_CODE").is_some() {
                if let Some(c) = s.clips.iter().find(|c| c.lang.is_some()) {
                    app.selected = Some(c.id);
                }
                if let Some(sn) = s.folders.iter().flat_map(|f| f.snippets.iter()).find(|sn| sn.lang.is_some()) {
                    app.sel_snippet = Some(sn.id);
                }
            }
            // Or on the first item of a kind: CLIPCRAFT_SELECT=text, image, temp or secret
            // (check pictures only: read with --screenshot alone).
            let kind = screenshot.as_ref().and_then(|_| std::env::var("CLIPCRAFT_SELECT").ok()).unwrap_or_default();
            let found = s.clips.iter().find(|c| match kind.as_str() {
                "text" => c.text().is_some() && c.sensitive.is_none() && c.lang.is_none(),
                "image" => c.is_image(),
                "temp" => c.expires_at.is_some(),
                "secret" => c.secret_id().is_some(),
                _ => false,
            });
            if let Some(c) = found {
                app.selected = Some(c.id);
            }
        }
        // Check pictures only: CLIPCRAFT_OPEN_DIALOG=clear|reset|secret opens "Clear history",
        // "Restore factory settings" or "Save to Secrets" (for the selected item when it is text).
        if screenshot.is_some() {
            match std::env::var("CLIPCRAFT_OPEN_DIALOG").as_deref() {
                Ok("clear") => {
                    app.tab = Tab::History;
                    app.confirm_clear = true;
                }
                Ok("reset") => {
                    app.reset_dialog = Some(crate::onboarding::ResetDialog { level: crate::onboarding::ResetLevel::Settings, confirm: String::new() });
                }
                Ok("secret") => match app.selected {
                    Some(id) if store.lock().unwrap().clips.iter().any(|c| c.id == id && c.text().is_some()) => app.save_clip_to_secrets(id),
                    _ => app.open_secret_dialog(None, "", ""),
                },
                _ => {}
            }
            // Check pictures only: CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking shows
            // that update-check state, with no network (#74).
            if let Some(st) = std::env::var("CLIPCRAFT_UPDATE").ok().as_deref().and_then(crate::update::demo_state) {
                app.updates = Arc::new(Mutex::new(st));
            }
        }

        if screenshot.is_none() {
            crate::update::spawn_scheduler(app.updates.clone(), store.clone(), ctx.clone());
            app.clipboard = arboard::Clipboard::new().ok();
            crate::monitor::spawn(store, ctx.clone());
            match GlobalHotKeyManager::new() {
                Ok(manager) => {
                    app.hotkeys = Some(Hotkeys { manager, registered: Vec::new() });
                    app.apply_hotkeys();
                }
                Err(e) => app.hotkey_error = Some(crate::i18n::tf("Global shortcuts are unavailable here: {}", &[&e])),
            }
            let pending = app.pending_hotkeys.clone();
            let ctx2 = ctx.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed {
                    pending.lock().unwrap().push(e.id);
                    ctx2.request_repaint();
                }
            }));
            crate::shortcuts::install(&ctx);
            crate::tray::install_handlers(app.pending_tray.clone(), ctx.clone());
            if settings.show_tray {
                app.ensure_tray();
            }
            if start_hidden || (settings.start_in_tray && app.tray.is_some()) {
                app.hide_window(&ctx);
            }
        }
        app
    }

    /// Register every shortcut from Settings (and drop the old ones).
    pub(crate) fn apply_hotkeys(&mut self) {
        let Some(hk) = &mut self.hotkeys else { return };
        for (h, _) in hk.registered.drain(..) {
            let _ = hk.manager.unregister(h);
        }
        // Everything that has a shortcut: the app's own actions, snippet folders, single snippets.
        let mut wanted: Vec<(String, String, HotTarget)> = Vec::new();
        {
            let s = self.store.lock().unwrap();
            let mut st = s.settings.clone();
            for action in HotAction::ALL {
                wanted.push((crate::i18n::t(action.label()).to_string(), action.setting(&mut st).trim().to_string(), HotTarget::Action(action)));
            }
            for f in &s.folders {
                wanted.push((f.name.clone(), f.hotkey.trim().to_string(), HotTarget::Folder(f.id)));
                for sn in &f.snippets {
                    wanted.push((sn.title.clone(), sn.hotkey.trim().to_string(), HotTarget::Snippet(sn.id)));
                }
            }
        }
        let mut errors = Vec::new();
        let mut used: Vec<u32> = Vec::new();
        for (label, text, target) in wanted {
            if text.is_empty() {
                continue;
            }
            match HotKey::from_str(&text) {
                Ok(h) if used.contains(&h.id()) => {
                    errors.push(crate::i18n::tf("{}: {} is already used by another shortcut", &[&label, &platform::pretty_hotkey(&text)]));
                }
                Ok(h) => match hk.manager.register(h) {
                    Ok(()) => {
                        used.push(h.id());
                        hk.registered.push((h, target));
                    }
                    Err(e) => errors.push(format!("{label}: {} ({e})", platform::pretty_hotkey(&text))),
                },
                Err(e) => errors.push(format!("{label}: {e}")),
            }
        }
        self.hotkey_error = if errors.is_empty() { None } else { Some(errors.join("\n")) };
    }

    /// How many global shortcuts are registered right now.
    pub(crate) fn hotkey_count(&self) -> usize {
        self.hotkeys.as_ref().map(|h| h.registered.len()).unwrap_or(0)
    }

    /// Switch every global shortcut off (while a box records one).
    pub(crate) fn suspend_hotkeys(&mut self) {
        if let Some(hk) = &mut self.hotkeys {
            for (h, _) in hk.registered.drain(..) {
                let _ = hk.manager.unregister(h);
            }
        }
    }

    /// Clear the history now, or ask first when Settings says so.
    pub(crate) fn request_clear(&mut self, ctx: &egui::Context) {
        if self.store.lock().unwrap().settings.confirm_clear {
            self.confirm_clear = true;
            self.tab = Tab::History;
            self.show_full(ctx);
        } else {
            self.clear_history(true);
            self.toast(ctx, crate::i18n::t("History cleared (pinned items kept)"));
        }
    }

    /// Clear the history (and the system clipboard too, if Settings says so).
    pub(crate) fn clear_history(&mut self, keep_pinned: bool) {
        // "This can't be undone": a deletion from just before can't come back either.
        self.undo = None;
        let wipe = {
            let mut s = self.store.lock().unwrap();
            s.clear(keep_pinned);
            s.settings.clear_system_clipboard
        };
        if wipe {
            if let Some(cb) = &mut self.clipboard {
                let _ = cb.clear();
            }
            self.store.lock().unwrap().last_seen = 0;
        }
    }

    /// Save (and clear first if "Clear history when ClipCraft quits" is on).
    pub(crate) fn before_quit(&mut self) {
        if self.screenshot.is_some() {
            return;
        }
        let mut s = self.store.lock().unwrap();
        if s.settings.clear_on_quit {
            s.clear(true);
        }
        s.save();
    }

    /// The clipboard couldn't be read or written (another app may be holding it).
    pub(crate) fn clipboard_error(&mut self, ctx: &egui::Context) {
        self.toast_error(ctx, crate::i18n::t("Couldn't reach the clipboard. Try again in a moment."), None);
    }

    /// Delete a history item, whichever way it was asked for, and offer "Undo" for a few seconds.
    pub(crate) fn delete_clip(&mut self, ctx: &egui::Context, id: u64) {
        let taken = self.store.lock().unwrap().take_clip(id);
        self.reveal.remove(&id);
        if let Some(d) = taken {
            self.offer_undo(ctx, crate::undo::Deleted::Clip(d));
        }
    }

    /// Delete a snippet (after it was confirmed) and offer "Undo" for a few seconds.
    pub(crate) fn delete_snippet(&mut self, ctx: &egui::Context, id: u64) {
        let taken = self.store.lock().unwrap().take_snippet(id);
        self.confirm_delete_snippet = None;
        if let Some(d) = taken {
            let hotkey = d.has_hotkey();
            self.offer_undo(ctx, crate::undo::Deleted::Snippet(d));
            if hotkey {
                self.apply_hotkeys();
            }
        }
    }

    fn offer_undo(&mut self, ctx: &egui::Context, deleted: crate::undo::Deleted) {
        // Only the last deletion can be undone; an older one is final now.
        let undo = crate::undo::Undo::new(deleted, ctx.input(|i| i.time), &self.store.lock().unwrap());
        self.undo = Some(undo);
        // The undo toast takes the place of whatever toast was showing.
        self.toast = None;
    }

    /// Is "Undo" still offered? Not after its 5 s, and never once the history was cleared.
    /// Check pictures only (CLIPCRAFT_TOAST): keep a success, info or error toast, or the
    /// "Deleted · Undo" toast of a real deletion of a sample item, on screen until the picture.
    fn demo_toasts(&mut self, ctx: &egui::Context) {
        let Some(which) = self.demo_toast.clone() else { return };
        let now = ctx.input(|i| i.time);
        for kind in which.split(',') {
            match kind {
                "undo" if self.undo.is_none() && self.frames > 2 => {
                    let id = self.store.lock().unwrap().clips.iter().find(|c| !c.pinned).map(|c| c.id);
                    if let Some(id) = id {
                        self.delete_clip(ctx, id);
                    }
                    self.demo_toast = Some(which.replace("undo", "undone"));
                }
                "undone" => {
                    if let Some(u) = &mut self.undo {
                        u.until = now + 3600.0;
                    }
                }
                "success" | "info" | "error" if self.toast.is_none() => {
                    match kind {
                        "success" => self.toast(ctx, crate::i18n::t("Copied")),
                        "info" => self.toast_info(ctx, crate::i18n::t("Paused: new copies aren't saved")),
                        _ => self.toast_error(ctx, crate::i18n::t("Couldn't reach the clipboard"), Some("The operation couldn't be completed (os error 35)".into())),
                    }
                    if let Some(t) = &mut self.toast {
                        t.until = now + 3600.0;
                    }
                }
                _ => {}
            }
        }
    }

    pub(crate) fn undo_open(&self, ctx: &egui::Context) -> bool {
        self.undo.as_ref().is_some_and(|u| self.undo_open_for(u, ctx))
    }

    fn undo_open_for(&self, u: &crate::undo::Undo, ctx: &egui::Context) -> bool {
        u.open(ctx.input(|i| i.time), &self.store.lock().unwrap())
    }

    /// Bring the last deleted item or snippet back, as it was.
    pub(crate) fn undo_delete(&mut self, ctx: &egui::Context) {
        let Some(u) = self.undo.take() else { return };
        if !self.undo_open_for(&u, ctx) {
            return;
        }
        let back = match u.deleted {
            crate::undo::Deleted::Clip(d) => {
                let id = d.id();
                let ok = self.store.lock().unwrap().restore_clip(d);
                if ok {
                    self.selected = Some(id);
                    self.scroll_to_sel = true;
                }
                ok
            }
            crate::undo::Deleted::Snippet(d) => {
                let (id, folder, hotkey) = (d.id(), d.folder_id(), d.has_hotkey());
                let ok = self.store.lock().unwrap().restore_snippet(d);
                if ok {
                    self.sel_snippet = Some(id);
                    if !self.snip_all {
                        self.sel_folder = Some(folder);
                    }
                    self.scroll_to_sel = true;
                    if hotkey {
                        self.apply_hotkeys();
                    }
                }
                ok
            }
        };
        if back {
            self.toast(ctx, crate::i18n::t("Restored"));
        } else {
            self.toast_error(ctx, crate::i18n::t("Couldn't bring it back."), None);
        }
    }

    /// ⌘Z (Ctrl+Z) while "Undo" is offered, unless the person is editing text.
    fn undo_keys(&mut self, ctx: &egui::Context) {
        if !self.undo_open(ctx) || self.recording.is_some() || self.dialog_open() {
            return;
        }
        let (search_focused, search) = match (&self.popup, self.tab) {
            (Some(pp), _) => (ctx.memory(|m| m.has_focus(crate::popup::popup_search_id())), pp.search.as_str()),
            (None, Tab::Snippets) => (ctx.memory(|m| m.has_focus(crate::snippets_ui::snippet_search_id())), self.snip_search.as_str()),
            (None, _) => (ctx.memory(|m| m.has_focus(history_search_id())), self.search.as_str()),
        };
        if !list_may_take_edit_keys(ctx.text_edit_focused(), search_focused, search) {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            self.undo_delete(ctx);
        }
    }

    /// Show a saved secret's value (it is masked again after `REVEAL_SECS`), or hide it.
    pub(crate) fn toggle_secret_shown(&mut self, ctx: &egui::Context, id: u64) {
        if self.revealed_secret.as_ref().is_some_and(|(x, _)| *x == id) {
            self.revealed_secret = None;
            return;
        }
        let v = self.store.lock().unwrap().read_secret(id);
        match v {
            Ok(v) => {
                self.revealed_secret = Some((id, v));
                self.secret_shown_at = ctx.input(|i| i.time);
            }
            Err(e) => self.toast_error(ctx, crate::i18n::t("Couldn't read this secret from the system vault."), Some(e)),
        }
    }

    /// Mask every shown secret and hidden item again.
    pub(crate) fn mask_all(&mut self) {
        self.revealed_secret = None;
        self.reveal.clear();
    }

    /// Mask what was shown once its time is up, or when the window loses the focus to another app.
    fn expire_reveals(&mut self, ctx: &egui::Context) {
        if self.revealed_secret.is_none() && self.reveal.is_empty() {
            return;
        }
        let now = ctx.input(|i| i.time);
        if self.screenshot.is_none() && ctx.input(|i| i.viewport().focused) == Some(false) {
            self.mask_all();
            return;
        }
        if self.revealed_secret.is_some() && reveal_over(self.secret_shown_at, now) {
            self.revealed_secret = None;
        }
        self.reveal.retain(|_, shown_at| !reveal_over(*shown_at, now));
        if self.revealed_secret.is_some() || !self.reveal.is_empty() {
            // Keep the countdown ring moving, and wake up to mask in time.
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    pub(crate) fn set_clipboard_text(&mut self, text: &str) -> bool {
        let Some(cb) = &mut self.clipboard else { return self.screenshot.is_some() };
        if cb.set_text(text.to_string()).is_ok() {
            self.store.lock().unwrap().last_seen = hash_text(text);
            true
        } else {
            false
        }
    }

    /// Put a history item back on the clipboard, and optionally paste it.
    pub(crate) fn use_clip(&mut self, ctx: &egui::Context, id: u64, paste: bool) {
        self.flash = Some((id, ctx.input(|i| i.time)));
        let (data, img) = {
            let mut s = self.store.lock().unwrap();
            let Some(c) = s.clips.iter().find(|c| c.id == id).cloned() else { return };
            let img = if c.is_image() { s.image(id) } else { None };
            (c.data, img)
        };
        if let ClipData::Secret { secret_id } = data {
            self.use_secret(ctx, secret_id, paste);
            return;
        }
        let ok = match &data {
            ClipData::Text(t) => {
                let ok = self.set_clipboard_text(t);
                self.store.lock().unwrap().mark_used(id);
                ok
            }
            ClipData::Image { .. } => {
                let mut ok = self.screenshot.is_some();
                if let (Some(cb), Some(img)) = (&mut self.clipboard, img) {
                    let data = arboard::ImageData {
                        width: img.0,
                        height: img.1,
                        bytes: std::borrow::Cow::Owned(img.2.clone()),
                    };
                    ok = cb.set_image(data).is_ok();
                    let back = cb.get_image().ok().map(|b| hash_image(b.width, b.height, &b.bytes));
                    let mut s = self.store.lock().unwrap();
                    s.mark_used(id);
                    if let Some(h) = back {
                        s.last_seen = h;
                    }
                }
                ok
            }
            ClipData::Secret { .. } => false,
        };
        if !ok {
            self.clipboard_error(ctx);
            return;
        }
        self.after_use(ctx, paste);
    }

    /// Copy a saved secret (and paste it if asked). The clipboard is wiped again after the
    /// temporary time, and the copy never enters the history.
    pub(crate) fn use_secret(&mut self, ctx: &egui::Context, id: u64, paste: bool) {
        let value = self.store.lock().unwrap().use_secret(id);
        match value {
            Ok(v) => {
                if self.set_clipboard_text(&v) {
                    let mut s = self.store.lock().unwrap();
                    if s.settings.clear_clipboard_on_expire {
                        let at = now_secs() + s.settings.sensitive_ttl_secs as u64;
                        s.clipboard_wipes.push((hash_text(&v), at));
                    }
                    drop(s);
                    self.after_use(ctx, paste);
                } else {
                    self.clipboard_error(ctx);
                }
            }
            Err(e) => self.toast_error(ctx, crate::i18n::t("Couldn't read this secret from the system vault."), Some(e)),
        }
    }

    /// The one way every screen uses an item (see `How`).
    pub(crate) fn pick(&mut self, ctx: &egui::Context, item: Pick, how: How) {
        let paste = match how {
            How::Use => self.store.lock().unwrap().settings.auto_paste,
            How::CopyOnly => false,
            How::Paste => true,
        };
        match item {
            Pick::Clip(id) => self.use_clip(ctx, id, paste),
            Pick::Snippet(id) => self.use_snippet_id(ctx, id, paste),
            Pick::Secret(id) => self.use_secret(ctx, id, paste),
        }
    }

    /// Use a snippet by id: text (with placeholders filled) or a picture.
    pub(crate) fn use_snippet_id(&mut self, ctx: &egui::Context, id: u64, paste: bool) {
        let (content, image) = {
            let mut s = self.store.lock().unwrap();
            let found = s.snippet(id).map(|(_, sn)| (sn.content.clone(), sn.image.is_some()));
            let Some((content, is_image)) = found else { return };
            for f in s.folders.iter_mut() {
                if let Some(sn) = f.snippets.iter_mut().find(|x| x.id == id) {
                    sn.uses += 1;
                }
            }
            s.dirty = true;
            let img = if is_image { s.image(id) } else { None };
            (content, img.map(|i| (is_image, i)).or(if is_image { None } else { Some((false, std::sync::Arc::new((0, 0, Vec::new())))) }))
        };
        match image {
            Some((true, img)) => {
                let mut ok = self.screenshot.is_some();
                if let Some(cb) = &mut self.clipboard {
                    let data = arboard::ImageData { width: img.0, height: img.1, bytes: std::borrow::Cow::Owned(img.2.clone()) };
                    ok = cb.set_image(data).is_ok();
                    // Remember what is on the clipboard so it isn't recorded as a new copy.
                    if let Ok(back) = cb.get_image() {
                        self.store.lock().unwrap().last_seen = hash_image(back.width, back.height, &back.bytes);
                    }
                }
                if ok {
                    self.after_use(ctx, paste);
                } else {
                    self.clipboard_error(ctx);
                }
            }
            Some((false, _)) => self.use_snippet(ctx, &content, paste),
            None => self.toast_error(ctx, crate::i18n::t("That picture is missing from ClipCraft's files."), None),
        }
    }

    pub(crate) fn use_snippet(&mut self, ctx: &egui::Context, content: &str, paste: bool) {
        let current = self.clipboard.as_mut().and_then(|c| c.get_text().ok());
        let text = store::expand_placeholders(content, current.as_deref());
        if self.set_clipboard_text(&text) {
            self.after_use(ctx, paste);
        } else {
            self.clipboard_error(ctx);
        }
    }

    fn after_use(&mut self, ctx: &egui::Context, paste: bool) {
        let hide = self.store.lock().unwrap().settings.hide_after_use;
        if paste && self.screenshot.is_none() && !platform::can_paste() {
            // Without the system permission the key press would silently do nothing.
            if !self.asked_permission {
                self.asked_permission = true;
                platform::ask_paste_permission();
            }
            self.paste_blocked = true;
            self.toast_error(ctx, crate::i18n::tf("Copied. To paste for you, allow “{}” under Accessibility", &[&platform::permission_app_name()]), None);
            platform::show(ctx);
        } else if paste && self.screenshot.is_none() {
            self.paste_blocked = false;
            self.hide_window(ctx);
            crate::monitor::paste_into_front_app();
            self.toast(ctx, crate::i18n::t("Pasted"));
        } else if hide && self.screenshot.is_none() {
            self.toast(ctx, crate::i18n::t("Copied"));
            self.hide_window(ctx);
        } else {
            self.toast(ctx, crate::i18n::t("Copied to clipboard"));
        }
    }

    /// An app's icon (loaded a few per frame so long lists stay smooth).
    pub(crate) fn app_icon(&mut self, ctx: &egui::Context, path: &str) -> Option<TextureHandle> {
        if path.is_empty() {
            return None;
        }
        if let Some(t) = self.app_icons.get(path) {
            return t.clone();
        }
        if self.icon_budget == 0 {
            ctx.request_repaint();
            return None;
        }
        self.icon_budget -= 1;
        let tex = crate::platform::app_icon_rgba(path).map(|(w, h, rgba)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            ctx.load_texture(format!("app-icon-{path}"), img, egui::TextureOptions::LINEAR)
        });
        self.app_icons.insert(path.to_string(), tex.clone());
        tex
    }

    pub(crate) fn texture_for(&mut self, ctx: &egui::Context, id: u64) -> Option<TextureHandle> {
        if let Some(t) = self.textures.get(&id) {
            return Some(t.clone());
        }
        let img = self.store.lock().unwrap().image(id)?;
        let (w, h, rgba) = (img.0, img.1, &img.2);
        let buf = image::RgbaImage::from_raw(w as u32, h as u32, rgba.clone())?;
        let max = 640;
        let buf = if w > max || h > max {
            let scale = max as f32 / (w.max(h) as f32);
            image::imageops::thumbnail(&buf, (w as f32 * scale) as u32, (h as f32 * scale) as u32)
        } else {
            buf
        };
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [buf.width() as usize, buf.height() as usize],
            buf.as_raw(),
        );
        let tex = ctx.load_texture(format!("clip-{id}"), color, egui::TextureOptions::LINEAR);
        self.textures.insert(id, tex.clone());
        Some(tex)
    }

    pub(crate) fn hide_window(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() {
            return;
        }
        // Nothing stays shown for the next time the window opens.
        self.mask_all();
        let hide_dock = self.store.lock().unwrap().settings.hide_dock_in_tray;
        platform::hide(ctx, self.tray.is_some(), self.tray.is_some() && hide_dock);
    }

    /// The newer version to point at (this session's check, or the one remembered in settings).
    pub(crate) fn update_available(&self) -> Option<crate::update::Release> {
        let known = self.store.lock().unwrap().settings.update_known.clone();
        self.updates.lock().unwrap().available(known.as_ref()).cloned()
    }

    /// "Check for updates" (About, tray menu): in the background; About shows the answer.
    pub(crate) fn check_for_updates(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() {
            return;
        }
        crate::update::check_now(self.updates.clone(), self.store.clone(), ctx.clone());
    }

    fn ensure_tray(&mut self) {
        if self.tray.is_none() {
            match crate::tray::Tray::new(self.store.lock().unwrap().settings.tray_icon_style) {
                Ok(t) => {
                    self.tray = Some(t);
                    self.tray_error = None;
                }
                Err(e) => {
                    eprintln!("tray icon error: {e}");
                    self.tray_error = Some(crate::i18n::tf("The tray icon couldn't be created: {}", &[&e]));
                }
            }
        }
    }

    /// Create or remove the tray icon to match settings, refresh its menu and act on its clicks.
    fn handle_tray(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() {
            return;
        }
        let want = self.store.lock().unwrap().settings.show_tray;
        if want {
            self.ensure_tray();
        } else if self.tray.is_some() {
            self.tray = None;
            platform::show(ctx);
        }
        let newer = self.update_available().map(|r| r.version);
        if let Some(t) = &mut self.tray {
            t.refresh(&mut self.store.lock().unwrap(), newer.as_deref());
        }

        let ids: Vec<String> = std::mem::take(&mut *self.pending_tray.lock().unwrap());
        for id in ids {
            let Some(action) = crate::tray::parse(&id) else { continue };
            use crate::tray::Action;
            match action {
                Action::Show | Action::Snippets | Action::Settings | Action::SecretsTab => {
                    self.tab = match action {
                        Action::Snippets => Tab::Snippets,
                        Action::SecretsTab => Tab::Secrets,
                        Action::Settings => Tab::Settings,
                        _ => Tab::History,
                    };
                    self.focus_search = true;
                    self.show_full(ctx);
                }
                // Both open Settings → About, where the answer shows (never a pop-up).
                Action::ShowUpdate | Action::CheckUpdates => {
                    if matches!(action, Action::CheckUpdates) {
                        self.check_for_updates(ctx);
                    }
                    self.tab = Tab::Settings;
                    self.settings_section = crate::settings_ui::Section::About;
                    self.show_full(ctx);
                }
                Action::IgnoreNext => {
                    let mut s = self.store.lock().unwrap();
                    s.ignore_next = !s.ignore_next;
                }
                Action::TogglePause => {
                    let mut s = self.store.lock().unwrap();
                    s.paused = !s.paused;
                }
                Action::Clear => self.request_clear(ctx),
                Action::Quit => {
                    self.before_quit();
                    std::process::exit(0);
                }
                Action::Clip(cid) => self.pick(ctx, Pick::Clip(cid), How::Use),
                Action::Secret(id) => self.pick(ctx, Pick::Secret(id), How::Use),
                Action::Snippet(sid) => self.pick(ctx, Pick::Snippet(sid), How::Use),
            }
        }
    }

    fn handle_global_hotkeys(&mut self, ctx: &egui::Context) {
        let ids: Vec<u32> = std::mem::take(&mut *self.pending_hotkeys.lock().unwrap());
        if ids.is_empty() || self.recording.is_some() {
            return;
        }
        for id in ids {
            let target = self
                .hotkeys
                .as_ref()
                .and_then(|h| h.registered.iter().find(|(k, _)| k.id() == id).map(|(_, a)| *a));
            let action = match target {
                Some(HotTarget::Action(a)) => Some(a),
                Some(HotTarget::Folder(fid)) => {
                    // A folder's own shortcut opens the same thing the general snippets shortcut
                    // does ("Shortcut opens" in Settings), just on that folder.
                    if self.store.lock().unwrap().settings.open_mode == store::OpenMode::Popup {
                        self.open_popup_folder(ctx, fid);
                    } else {
                        self.tab = Tab::Snippets;
                        self.snip_all = false;
                        self.sel_folder = Some(fid);
                        self.sel_snippet = None;
                        self.show_full(ctx);
                    }
                    continue;
                }
                Some(HotTarget::Snippet(sid)) => {
                    // A snippet's own shortcut uses it like picking it anywhere else.
                    self.pick(ctx, Pick::Snippet(sid), How::Use);
                    continue;
                }
                None => None,
            };
            let popup_mode = self.store.lock().unwrap().settings.open_mode == store::OpenMode::Popup;
            match action {
                Some(HotAction::History) if popup_mode => {
                    self.open_popup(ctx, crate::popup::PopupTab::History);
                    continue;
                }
                Some(HotAction::Snippets) if popup_mode => {
                    self.open_popup(ctx, crate::popup::PopupTab::Snippets);
                    continue;
                }
                Some(HotAction::History) => {
                    self.tab = Tab::History;
                    self.search.clear();
                    self.selected = None;
                }
                Some(HotAction::Snippets) => self.tab = Tab::Snippets,
                Some(HotAction::Secrets) => self.tab = Tab::Secrets,
                Some(HotAction::Settings) => self.tab = Tab::Settings,
                Some(HotAction::Clear) => {
                    self.request_clear(ctx);
                    continue;
                }
                None => continue,
            }
            self.focus_search = true;
            self.show_full(ctx);
        }
    }
}

impl eframe::App for ShelfApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_global_hotkeys(ctx);
        self.handle_tray(ctx);

        if self.popup_show_in > 0 {
            self.popup_show_in -= 1;
            if self.popup_show_in == 0 {
                platform::show(ctx);
            } else {
                ctx.request_repaint();
            }
        }
        // Like a menu, the pop-up goes away when you click into another app.
        if self.screenshot.is_none() {
            let focused = ctx.input(|i| i.viewport().focused);
            let mut dismiss = false;
            if let Some(pp) = &mut self.popup {
                if focused == Some(true) {
                    pp.focus_seen = true;
                } else if focused == Some(false) && pp.focus_seen {
                    dismiss = true;
                }
            }
            if dismiss {
                self.dismiss_popup(ctx);
            }
        }

        let look = {
            let s = self.store.lock().unwrap();
            (s.settings.theme, s.settings.color_theme)
        };
        if self.applied_theme != Some(look) {
            let (theme, color) = look;
            ctx.set_theme(crate::settings_ui::egui_theme(theme, color));
            // The native title bar follows the card: System hands it back to the system (so
            // macOS keeps following the system's appearance), the others pin their base.
            let x11 = crate::platform::x11_session();
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(crate::settings_ui::title_bar_theme(theme, color, x11, ctx.theme() == egui::Theme::Dark)));
            self.applied_theme = Some(look);
        }

        // Keep watching in the background when the window is closed, like a menu-bar helper.
        if ctx.input(|i| i.viewport().close_requested())
            && self.store.lock().unwrap().settings.close_to_tray
            && !self.quitting
            && self.screenshot.is_none()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            let first = self.popup.is_none() && {
                let mut s = self.store.lock().unwrap();
                let first = first_close(&mut s.settings);
                if first {
                    s.touch();
                }
                first
            };
            if first {
                // Say where ClipCraft went before it goes; "Got it" hides the window.
                self.close_hint = true;
            } else if !self.close_hint {
                self.hide_window(ctx);
            }
        }

        let now = ctx.input(|i| i.time);
        if self.screenshot.is_none() && now - self.last_save > 2.0 {
            self.last_save = now;
            let mut s = self.store.lock().unwrap();
            if s.dirty {
                s.save();
            }
        }

        self.expire_reveals(ctx);

        // Countdown labels for private items need a tick every second.
        let has_expiring = self.store.lock().unwrap().clips.iter().any(|c| c.expires_at.is_some());
        if has_expiring {
            ctx.request_repaint_after(std::time::Duration::from_millis(1000));
        }

        if let Some(path) = self.screenshot.clone() {
            self.frames += 1;
            ctx.request_repaint();
            if self.frames >= 120 && !self.shot_requested {
                self.shot_requested = true;
                ctx.request_screenshot(move |img: Arc<egui::ColorImage>| {
                    let [w, h] = img.size;
                    let mut bytes = Vec::with_capacity(w * h * 4);
                    for p in &img.pixels {
                        bytes.extend_from_slice(&p.to_srgba_unmultiplied());
                    }
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    match image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                        Some(buf) => match buf.save(&path) {
                            Ok(()) => {
                                println!("saved screenshot to {}", path.display());
                                std::process::exit(0);
                            }
                            Err(e) => {
                                eprintln!("could not save screenshot: {e}");
                                std::process::exit(1);
                            }
                        },
                        None => std::process::exit(1),
                    }
                });
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Check pictures only: CLIPCRAFT_TAB=n presses Tab n times (from frame 60, every other
        // frame), to show the keyboard focus ring (#41); CLIPCRAFT_TAB=-n presses Shift+Tab n
        // times (from the search field that has the focus at start, back into the sidebar).
        if self.screenshot.is_some() && self.frames >= 60 && self.frames % 2 == 0 {
            let presses = std::env::var("CLIPCRAFT_TAB").ok().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
            if (self.frames - 60) / 2 < presses.unsigned_abs() {
                let dir = if presses < 0 { egui::FocusDirection::Previous } else { egui::FocusDirection::Next };
                ctx.memory_mut(|m| m.move_focus(dir));
            }
        }
        let (reduce, mode, prefs, emoji, scale) = {
            let s = self.store.lock().unwrap();
            let st = &s.settings;
            let prefs = crate::theme::Prefs {
                color: st.color_theme,
                accent: st.accent,
                glow: st.glow,
                glass: st.glass,
                backdrop: st.backdrop,
                density: st.density,
            };
            (st.reduce_motion || self.screenshot.is_some(), st.search_mode, prefs, st.emoji_icons, st.ui_scale)
        };
        self.search_mode = mode;
        if std::env::var("CLIPCRAFT_LANG").is_err() {
            crate::i18n::set_language(self.store.lock().unwrap().settings.language);
        }
        // Appearance: hand the choices to the drawing code; restyle egui when the colour theme or
        // the accent changes.
        crate::theme::set_prefs(&ctx, prefs);
        {
            let s = self.store.lock().unwrap();
            crate::theme::set_hint_prefs(&ctx, s.settings.shortcut_badges, s.settings.shortcut_card);
        }
        crate::icons::set_use_emoji(&ctx, emoji);
        if self.applied_look != Some((prefs.color, prefs.accent)) {
            self.applied_look = Some((prefs.color, prefs.accent));
            crate::theme::apply_style(&ctx);
        }
        let scale = scale.clamp(0.8, 1.4);
        if (ctx.zoom_factor() - scale).abs() > 0.001 {
            ctx.set_zoom_factor(scale);
        } else {
            // The minimum is given in points, which the zoom makes bigger: "Larger" keeps the
            // same room for the layout instead of squeezing it (sent once the zoom applies),
            // as far as the screen allows (#64). Sent again when the window changes monitor.
            let monitor = ctx.input(|i| i.viewport().monitor_size);
            let min = min_inner_size(scale, monitor);
            if self.min_size_sent != Some(min) {
                self.min_size_sent = Some(min);
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min));
            }
        }
        crate::theme::set_reduce_motion(&ctx, reduce);
        self.icon_budget = 6;
        crate::theme::set_dialog_open(&ctx, self.dialog_open());
        crate::theme::track_hold(&ctx);
        self.capture_recording(&ctx);
        self.undo_keys(&ctx);
        if self.popup.is_some() {
            self.content_left = 0.0;
            let _ = crate::shell::set_strip_reserve(&ctx, 0.0);
            self.popup_ui(ui, &ctx);
            self.draw_toast(&ctx);
            self.draw_undo(&ctx);
            return;
        }
        crate::theme::background(ui, ui.max_rect());
        if self.gallery {
            crate::widgets::gallery(ui);
            return;
        }
        self.demo_toasts(&ctx);
        self.global_keys(&ctx);
        // The shell (spec §5): the status bar under everything, the sidebar (or its rail) on the
        // left, the screen in what is left, then the status bar's button (last in Tab order)
        // and the shortcut strip over the content.
        let mode = self.sidebar_mode(&ctx);
        self.rail = mode == crate::shell::SidebarMode::Rail;
        let keyboard_button = self.status_bar(ui);
        self.sidebar(ui, mode);
        let content = ui.available_rect_before_wrap();
        match self.tab {
            Tab::History => self.history_tab(ui, &ctx),
            Tab::Snippets => self.snippets_tab(ui, &ctx),
            Tab::Secrets => self.secrets_tab(ui, &ctx),
            Tab::Settings => self.settings_tab(ui, &ctx),
        }
        self.status_keyboard_button(ui, keyboard_button);
        self.shortcut_strip(&ctx, content);
        self.draw_toast(&ctx);
        self.draw_undo(&ctx);
        self.clear_dialog(&ctx);
        self.secret_dialog_ui(&ctx);
        self.app_picker_ui(&ctx);
        self.welcome_ui(&ctx);
        self.reset_ui(&ctx);
        self.close_hint_ui(&ctx);
    }

    fn on_exit(&mut self) {
        self.before_quit();
    }
}

// ------------------------------------------------------------------ history

impl ShelfApp {
    fn matching(&self, c: &Clip, query: &str) -> bool {
        self.filter.matches(c) && self.query_match(c, query)
    }

    /// Does the item match the search text? (Private items match only by kind, secrets by name.)
    pub(crate) fn query_match(&self, c: &Clip, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let m = |hay: &str| crate::search::matches(hay, query, self.search_mode);
        let ql = query.to_lowercase();
        match (&c.data, c.sensitive) {
            // Private items can only be found by their kind, never by their content.
            (ClipData::Text(_), Some(k)) => m(k.label()),
            (ClipData::Text(t), None) => m(t) || c.lang.is_some_and(|l| l.name().to_lowercase() == ql || l.tag() == ql || ql == "code"),
            (ClipData::Image { .. }, _) => {
                c.display_name().is_some_and(|n| m(&n)) || "image picture screenshot".contains(ql.as_str())
            }
            // Secrets are found by their name, never by their value.
            (ClipData::Secret { secret_id }, _) => {
                self.secret_names.get(secret_id).is_some_and(|n| m(n)) || "secret".contains(ql.as_str())
            }
        }
    }

    /// Choosing an item while holding a modifier key (Settings → Advanced). Returns true if handled.
    fn modified_use(&mut self, ctx: &egui::Context, id: u64, alt: bool, shift: bool) -> bool {
        let (alt_on, shift_on) = {
            let s = self.store.lock().unwrap();
            (s.settings.alt_deletes, s.settings.shift_paste_deletes)
        };
        if alt && alt_on {
            self.delete_clip(ctx, id);
            self.selected = None;
            return true;
        }
        if shift && shift_on {
            self.use_clip(ctx, id, true);
            self.delete_clip(ctx, id);
            self.selected = None;
            return true;
        }
        false
    }

    /// Keys for the lists outside History: none while a dialog is open or another text field is
    /// being edited; from the screen's search box the arrows and Enter still work (#34).
    pub(crate) fn list_keys(&mut self, ctx: &egui::Context) -> ListKeys {
        if self.recording.is_some() || self.confirm_clear || self.secret_dialog.is_some() || self.app_picker.is_some() {
            return ListKeys::default();
        }
        let (id, search) = match self.tab {
            Tab::Snippets => (Some(crate::snippets_ui::snippet_search_id()), self.snip_search.as_str()),
            Tab::Secrets => (Some(crate::secrets_ui::secret_search_id()), self.secret_search.as_str()),
            _ => (None, ""),
        };
        crate::keys::take_list_keys(ctx, id, search)
    }

    /// Shortcuts that work on every screen of the window.
    fn global_keys(&mut self, ctx: &egui::Context) {
        if self.recording.is_some() || self.dialog_open() {
            return;
        }
        let am = Modifiers::ALT | Modifiers::COMMAND;
        let (clear_mods, clear_key) = clear_keys();
        let (left, right, up, down, pause, clear, settings, ctrl_tab_back, ctrl_tab) = ctx.input_mut(|i| {
            (
                i.consume_key(am, Key::ArrowLeft),
                i.consume_key(am, Key::ArrowRight),
                i.consume_key(am, Key::ArrowUp),
                i.consume_key(am, Key::ArrowDown),
                i.consume_key(am, Key::P),
                i.consume_key(clear_mods, clear_key),
                i.consume_key(Modifiers::COMMAND, Key::Comma),
                i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab),
                i.consume_key(Modifiers::CTRL, Key::Tab),
            )
        });
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q)) && self.screenshot.is_none() {
            self.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let mut jump = None;
        for (n, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4].iter().enumerate() {
            if ctx.input_mut(|i| i.consume_key(am, *key)) {
                jump = Some(n);
            }
        }
        if let Some(tab) = crate::shell::tab_after_keys(self.tab, jump, left || ctrl_tab_back, right || ctrl_tab, settings) {
            self.tab = tab;
            self.focus_search = true;
        }
        if (up || down) && self.tab == Tab::Settings {
            self.settings_section = self.settings_section.step(if up { -1 } else { 1 });
        }
        if pause {
            self.toggle_saving(ctx, true);
        }
        if clear {
            self.request_clear(ctx);
        }
    }

    /// Is a dialog open on top of the window? (The shortcuts card never shows over one.)
    pub(crate) fn dialog_open(&self) -> bool {
        self.confirm_clear
            || self.secret_dialog.is_some()
            || self.app_picker.is_some()
            || self.welcome.is_some()
            || self.reset_dialog.is_some()
            || self.close_hint
    }

    /// The shortcuts strip's height besides its list: the title row, the margins and the border.
    const STRIP_CHROME_H: f32 = 48.0;

    /// The quick pop-up's shortcut strip (the window's is `shell::strip_overlay`, over the
    /// content). Hold ⌘ (Ctrl) for a moment to see the shortcuts. It is a strip docked at
    /// the bottom that pushes the content up — it never floats over other windows or dialogs —
    /// and it can be switched off in Settings → Shortcuts. It takes at most a quarter of the
    /// window (scrolling past that), and Settings → Shortcuts has the full list (#32).
    pub(crate) fn shortcut_card(&mut self, ui: &mut egui::Ui, popup: bool) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let wanted = crate::theme::hint_prefs(&ctx).1 && crate::theme::command_held(&ctx) && !self.dialog_open() && self.recording.is_none();
        if !wanted {
            return;
        }
        if !crate::theme::hints_forced() {
            match crate::theme::hold(&ctx).strip_in(now) {
                None => return,
                Some(left) if left > 0.0 => {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.min(0.1)));
                    return;
                }
                Some(_) => {}
            }
        }
        let auto_paste = self.store.lock().unwrap().settings.auto_paste;
        let lines = crate::keys::strip_lines(self.tab, popup, auto_paste);
        let pal = crate::theme::pal(&ctx);
        // The whole strip (its title row and margins too) takes at most a quarter of the window.
        let body_h = crate::keys::strip_body_height(lines.len(), ui.max_rect().width() - 28.0, ctx.content_rect().height() * 0.25 - Self::STRIP_CHROME_H);
        Panel::bottom(if popup { "shortcut-card-popup" } else { "shortcut-card" })
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg2)
                    .stroke(Stroke::new(1.0, crate::theme::alpha(pal.primary, 90)))
                    .inner_margin(Margin::symmetric(14, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::t("Keyboard shortcuts")).size(12.0).strong().color(pal.strong));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(crate::i18n::t("Full list: Settings → Shortcuts")).size(11.0).color(pal.weak)).truncate());
                    });
                });
                egui::ScrollArea::vertical()
                    .id_salt("shortcut-card-scroll")
                    .min_scrolled_height(body_h)
                    .max_height(body_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| crate::keys::shortcut_grid(ui, &lines, crate::keys::STRIP_MIN_COL));
            });
    }

    fn history_keys(&mut self, ctx: &egui::Context) {
        let mut use_sel = None;
        // Code: ⇧⌘F formats (taken before ⌘F, which would also match), ⌘E code on / off.
        let (k_format, k_code) = ctx.input_mut(|i| (i.consume_key(Modifiers::SHIFT | Modifiers::COMMAND, Key::F), i.consume_key(Modifiers::COMMAND, Key::E)));
        if let Some(id) = self.selected {
            if k_format {
                self.format_clip(ctx, id);
            }
            if k_code {
                self.toggle_code(ctx, id);
            }
        }
        // Delete and ⌘⌫ are left to the search box while there is text in it (or to any other
        // text field being edited), so fixing a typo never deletes an item.
        let del = take_delete_keys(ctx, history_search_id(), &self.search);
        let enter_ok = crate::keys::enter_for_list(ctx);
        let (up, down, enter, pin, find, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                enter_ok && i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::COMMAND, Key::P),
                i.consume_key(Modifiers::COMMAND, Key::F),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        // More actions on the selected item: ⇧⌘S snippet, ⌘S secrets, ⌘T temporary, ⌘I show,
        // ⌘O open a secret, ⌘⏎ copy only.
        let (k_snip, k_secret, k_temp, k_show, k_open, k_copy) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::SHIFT | Modifiers::COMMAND, Key::S),
                i.consume_key(Modifiers::COMMAND, Key::S),
                i.consume_key(Modifiers::COMMAND, Key::T),
                i.consume_key(Modifiers::COMMAND, Key::I),
                i.consume_key(Modifiers::COMMAND, Key::O),
                i.consume_key(Modifiers::COMMAND, Key::Enter),
            )
        });
        if let Some(id) = self.selected {
            let secret = self.store.lock().unwrap().clips.iter().find(|c| c.id == id).and_then(|c| c.secret_id());
            if k_snip {
                self.save_clip_as_snippet(ctx, id);
            }
            if k_secret && secret.is_none() {
                self.save_clip_to_secrets(id);
            }
            if k_temp {
                self.toggle_temporary(id);
            }
            if k_show {
                match secret {
                    Some(sid) => self.toggle_secret_shown(ctx, sid),
                    None => self.toggle_reveal(ctx, id),
                }
            }
            if k_open {
                if let Some(sid) = secret {
                    self.tab = Tab::Secrets;
                    self.sel_secret = Some(sid);
                }
            }
            if k_copy {
                self.pick(ctx, Pick::Clip(id), How::CopyOnly);
            }
        }
        // Advanced: hold Alt/Option to delete, Shift to paste and delete.
        let (alt_enter, shift_enter) =
            ctx.input_mut(|i| (i.consume_key(Modifiers::ALT, Key::Enter), i.consume_key(Modifiers::SHIFT, Key::Enter)));
        if let Some(id) = self.selected {
            if (alt_enter || shift_enter) && self.modified_use(ctx, id, alt_enter, shift_enter) {
                return;
            }
        }
        if up || down {
            self.scroll_to_sel = true;
            if ctx.memory(|m| m.has_focus(history_search_id())) {
                crate::keys::keep_focus(ctx); // typing goes on in the search box
            }
        }
        let pos = self.selected.and_then(|s| self.visible.iter().position(|v| *v == s));
        if down && !self.visible.is_empty() {
            let p = pos.map(|p| (p + 1).min(self.visible.len() - 1)).unwrap_or(0);
            self.selected = Some(self.visible[p]);
        }
        if up && !self.visible.is_empty() {
            let p = pos.map(|p| p.saturating_sub(1)).unwrap_or(0);
            self.selected = Some(self.visible[p]);
        }
        if enter {
            use_sel = self.selected;
        }
        let digits = [
            Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9,
        ];
        for (n, k) in digits.iter().enumerate() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, *k)) {
                use_sel = self.visible.get(n).copied();
            }
        }
        if let Some(id) = use_sel {
            self.pick(ctx, Pick::Clip(id), How::Use);
        }
        if del {
            if let Some(id) = self.selected {
                let next = pos.and_then(|p| {
                    self.visible
                        .get(p + 1)
                        .or_else(|| p.checked_sub(1).and_then(|q| self.visible.get(q)))
                        .copied()
                });
                self.delete_clip(ctx, id);
                self.selected = next;
            }
        }
        if pin {
            if let Some(id) = self.selected {
                self.toggle_pin(id);
            }
        }
        if find {
            self.focus_search = true;
        }
        if esc {
            if !self.search.is_empty() {
                self.search.clear();
            } else if self.screenshot.is_none() {
                self.hide_window(ctx);
            }
        }
    }

    fn history_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if !self.confirm_clear {
            self.history_keys(ctx);
        }
        let (clips, settings) = {
            let s = self.store.lock().unwrap();
            self.secret_names = s.secrets.iter().map(|x| (x.id, x.name.clone())).collect();
            (s.ordered().into_iter().cloned().collect::<Vec<Clip>>(), s.settings.clone())
        };
        if let Some(sel) = self.selected {
            if !clips.iter().any(|c| c.id == sel) {
                self.selected = None;
            }
        }

        // 340 by default, 300 in a narrow window; the list keeps at least 320 (spec §5.3).
        let (preview_default, preview_min, preview_max) = crate::shell::detail_size(ctx.content_rect().width());
        Panel::right("preview")
            .resizable(true)
            .default_size(preview_default)
            .min_size(preview_min)
            .max_size(preview_max)
            .frame(egui::Frame::new().fill(crate::theme::panel_fill_ctx(ui.ctx())).inner_margin(Margin::same(14)))
            .show(ui, |ui| {
                // What doesn't fit scrolls here, instead of making the panel (and its divider
                // line) taller than the room above the shortcuts strip.
                egui::ScrollArea::vertical().id_salt("preview-panel").auto_shrink([false, false]).show(ui, |ui| {
                let sel = self.selected.and_then(|id| clips.iter().find(|c| c.id == id).cloned());
                match sel {
                    Some(c) => self.preview(ui, ctx, &c, &settings),
                    // With nothing copied yet, the list itself says what to do.
                    None if clips.is_empty() => {}
                    None => {
                        ui.centered_and_justified(|ui| {
                            ui.label(RichText::new(crate::i18n::t("Pick an item to see it here.")).color(ui.visuals().weak_text_color()));
                        });
                    }
                }
                // Room at the end while the shortcut strip covers the bottom (spec §5.3).
                crate::shell::pad_for_strip(ui);
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT).inner_margin(Margin::symmetric(14, 10)))
            .show(ui, |ui| {
                if self.paste_blocked && !platform::can_paste() {
                    egui::Frame::new()
                        .fill(PRIVATE.gamma_multiply(0.15))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(crate::i18n::t("Pasting is blocked by macOS. Your item was copied — press ⌘V to paste it yourself.")).color(crate::theme::pal(ui.ctx()).temp));
                            crate::views::paste_permission_row(ui);
                        });
                    ui.add_space(6.0);
                }
                // Search: glass box whose border and glow light up on focus. In the narrow layout the
                // filter button sits beside it (the sidebar's filters are in the rail's way).
                let pal = crate::theme::pal(ctx);
                let filter_w = if self.rail && !clips.is_empty() { self.filter_button_width(ui) } else { 0.0 };
                // The row is split by hand (the field first, so Tab reaches it before the
                // button), and the field is held to its part, so it can never widen the column.
                let row = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 34.0));
                let field_w = row.width() - if filter_w > 0.0 { filter_w + 8.0 } else { 0.0 };
                let field_rect = egui::Rect::from_min_size(row.min, vec2(field_w, row.height()));
                ui.scope_builder(egui::UiBuilder::new().max_rect(field_rect), |ui| {
                let search_id = history_search_id();
                let focused = ctx.memory(|m| m.has_focus(search_id));
                let f = crate::theme::anim(ctx, search_id.with("focus"), focused, 0.14);
                let glow_idx = ui.painter().add(egui::Shape::Noop);
                let frame = egui::Frame::new()
                    .fill(crate::theme::alpha(pal.bg0, 220))
                    .stroke(Stroke::new(1.0 + 0.5 * f, crate::theme::lerp(pal.hair_strong, pal.primary, f)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.set_height(26.0);
                        ui.horizontal_centered(|ui| {
                            crate::icons::show(ui, crate::icons::Icon::Search, 15.0, pal.weak);
                            let w = (ui.available_width() - 70.0).max(40.0);
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .id(search_id)
                                    .frame(egui::Frame::NONE)
                                    .hint_text(if settings.auto_paste {
                                        crate::i18n::t("Search history   ·   ↑ ↓ move   ·   Enter to paste")
                                    } else {
                                        crate::i18n::t("Search history   ·   ↑ ↓ move   ·   Enter to copy")
                                    })
                                    .desired_width(w),
                            );
                            if self.focus_search {
                                r.request_focus();
                                self.focus_search = false;
                            }
                            if r.changed() {
                                self.selected = None;
                            }
                            // The end of the field is for the field itself: ✕ empties it. "Clear
                            // history…" lives in the tray menu, the pop-up and its shortcut.
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if !self.search.is_empty() {
                                    let x = crate::icons::show(ui, crate::icons::Icon::Close, 14.0, pal.weak).interact(Sense::click()).on_hover_text(crate::i18n::t("Clear search")).named(crate::i18n::t("Clear search"));
                                    crate::theme::focus_ring(ui.painter(), &x, x.rect.expand(3.0), 4);
                                    if x.clicked() {
                                        self.search.clear();
                                    }
                                } else if !focused {
                                    crate::theme::keycap(ui, if cfg!(target_os = "macos") { "⌘F" } else { "Ctrl+F" });
                                }
                            });
                        });
                    });
                crate::theme::paint_hint(ctx, frame.response.rect, &crate::theme::sc("⌘", "F"));
                if f > 0.0 {
                    let rect = frame.response.rect;
                    let shadow = egui::epaint::Shadow {
                        offset: [0, 0],
                        blur: 18,
                        spread: 1,
                        color: crate::theme::alpha(pal.primary, (70.0 * f * pal.glow) as u8),
                    };
                    ui.painter().set(glow_idx, shadow.as_shape(rect, CornerRadius::same(10)));
                }
                });
                if filter_w > 0.0 {
                    let r = egui::Rect::from_min_size(egui::pos2(row.right() - filter_w, row.top()), vec2(filter_w, row.height()));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)), |ui| self.filter_button(ui, filter_w));
                }
                ui.advance_cursor_after_rect(row);
                ui.add_space(8.0);
                let query = self.search.trim().to_string();
                let shown: Vec<&Clip> = clips.iter().filter(|c| self.matching(c, &query)).collect();
                let pinned: Vec<&Clip> = shown.iter().copied().filter(|c| c.pinned).collect();
                let rest: Vec<&Clip> = shown.iter().copied().filter(|c| !c.pinned).collect();
                let mut order: Vec<u64> = pinned.iter().map(|c| c.id).collect();
                order.extend(rest.iter().map(|c| c.id));
                self.visible = order;
                if self.selected.is_none() {
                    self.selected = rest.first().or(pinned.first()).map(|c| c.id);
                }

                if shown.is_empty() {
                    ui.add_space(40.0);
                    self.history_empty(ui, clips.is_empty(), &query, &settings.hotkey_history);
                    return;
                }

                let mut clicked: Option<(u64, Option<How>)> = None;
                let rows = history_rows(&self.visible, pinned.len());
                // Same order as `visible` (pinned, then the rest), so row number n is
                // `ordered[n - 1]`: no search per row, even with a 10,000-item history.
                let ordered: Vec<&Clip> = pinned.iter().chain(rest.iter()).copied().collect();
                // One continuous list: every item the arrow keys can reach is in it, but only
                // the rows in view are laid out (#65). (Folders of "Items per folder" are for the
                // menu-bar/tray menu only.)
                let density = crate::theme::density(ctx);
                let heights: Vec<f32> = rows
                    .iter()
                    .map(|r| {
                        let image = matches!(r, ListRow::Item { num, .. } if ordered.get(num - 1).is_some_and(|c| c.is_image()));
                        list_row_height(*r, image, density)
                    })
                    .collect();
                let reveal = if std::mem::take(&mut self.scroll_to_sel) {
                    self.selected.and_then(|sel| rows.iter().position(|r| matches!(r, ListRow::Item { id, .. } if *id == sel)))
                } else {
                    None
                };
                let pal = crate::theme::pal(ctx);
                virtual_list(ui, "history-list", &heights, reveal, |ui, i| match rows[i] {
                    ListRow::Pinned(n) => {
                        crate::views::section_header(ui, "PINNED", pal.pinned, Some(n));
                    },
                    ListRow::Recent(n) => {
                        ui.add_space(6.0);
                        crate::views::section_header(ui, "RECENT", pal.weak, Some(n));
                    }
                    ListRow::Item { id, num } => {
                        let Some(c) = ordered.get(num - 1).copied().filter(|c| c.id == id) else { return };
                        if let Some(a) = self.row(ui, ctx, c, num, &settings) {
                            clicked = Some(a);
                        }
                    }
                });
                if let Some((id, how)) = clicked {
                    self.selected = Some(id);
                    let m = ctx.input(|i| i.modifiers);
                    // Alt-click deletes and Shift-double-click pastes and deletes (when on);
                    // the right-click menu does just what it says.
                    let use_it = how == Some(How::Use);
                    if (m.alt && how.is_none()) || (m.shift && use_it) {
                        if self.modified_use(ctx, id, m.alt && how.is_none(), m.shift && use_it) {
                            return;
                        }
                    }
                    if let Some(how) = how {
                        self.pick(ctx, Pick::Clip(id), how);
                    }
                }
            });
    }

    /// The History list with nothing to show: what to do first, or what was searched and a
    /// way out.
    fn history_empty(&mut self, ui: &mut egui::Ui, nothing_copied: bool, query: &str, hotkey: &str) {
        use crate::i18n::{t, tf};
        use crate::icons::Icon;
        let pal = crate::theme::pal(ui.ctx());
        if nothing_copied {
            let helper = if hotkey.is_empty() {
                t("Copy anything. Then open ClipCraft to get it back.").to_string()
            } else {
                // The shortcut itself is drawn as keycaps just below.
                t("Copy anything. Then press this shortcut in any app to get it back:").to_string()
            };
            crate::views::empty_state(ui, Icon::Clipboard, pal.primary, t("Nothing copied yet"), &helper, |ui| {
                if !hotkey.is_empty() {
                    crate::views::shortcut_keycaps(ui, hotkey);
                }
            });
            return;
        }
        let kind = (self.filter != Filter::All).then(|| t(self.filter.label()));
        let title = match (query.is_empty(), kind) {
            (false, Some(k)) => tf("Nothing matches “{}” in {}", &[&query, &k]),
            (false, None) => tf("Nothing matches “{}”", &[&query]),
            (true, Some(k)) => tf("Nothing in {}", &[&k]),
            (true, None) => t("Nothing here").to_string(),
        };
        let (mut clear, mut all) = (false, false);
        crate::views::empty_state(ui, Icon::Search, pal.weak, &title, "", |ui| {
            if !query.is_empty() && crate::theme::primary_button(ui, "Clear search").clicked() {
                clear = true;
            }
            if self.filter != Filter::All && crate::theme::ghost_button(ui, "Show all", false).clicked() {
                all = true;
            }
        });
        if clear {
            self.search.clear();
            self.focus_search = true;
        }
        if all {
            self.filter = Filter::All;
        }
        if clear || all {
            self.selected = None;
        }
    }

    /// One history row. Returns the id and how to use it when clicked (None: just select it).
    fn row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &Clip, num: usize, st: &store::Settings) -> Option<(u64, Option<How>)> {
        use crate::theme::{self as th, alpha, anim, lerp};
        let pal = th::pal(ctx);
        let h = item_height(c.is_image(), crate::theme::density(ctx));
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        ui.add_space(ROW_GAP);
        let id = egui::Id::unique(("row", c.id));
        // (`virtual_list` scrolls the selected row into view, drawn or not.)
        let selected = self.selected == Some(c.id);
        if num <= 9 {
            crate::theme::paint_hint_in(ui, rect.shrink2(vec2(4.0, 6.0)), &crate::theme::sc("⌘", &num.to_string()));
        }
        // The whole row counts, also while the pointer is on its pin or bin button.
        let over = ui.rect_contains_pointer(rect) && ui.ctx().dragged_id().is_none();
        let hv = anim(ctx, id.with("hover"), over, if over { 0.11 } else { 0.16 });
        let sel = anim(ctx, id.with("sel"), selected, 0.12);
        let painter = ui.painter_at(rect.expand(8.0));
        // Hover lifts the row by 1px (the space it takes stays the same).
        let r = rect.shrink2(vec2(4.0, 0.0)).translate(vec2(0.0, -hv));
        if hv > 0.0 && sel < 1.0 {
            th::glow(&painter, r, 10, alpha(pal.primary, (40.0 * hv * pal.glow) as u8), 12, 0, [0, 0]);
            painter.rect_filled(r, CornerRadius::same(10), alpha(pal.bg2, (255.0 * hv) as u8));
        }
        if sel > 0.0 {
            for fill in th::selected_row_fills(&pal, sel, resp.is_pointer_button_down_on()) {
                painter.rect_filled(r, CornerRadius::same(10), fill);
            }
            painter.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, alpha(pal.primary, (70.0 * sel) as u8)), egui::StrokeKind::Inside);
            let bar = egui::Rect::from_center_size(pos2(r.left() + 1.5, r.center().y), vec2(3.0, 20.0 * sel));
            th::glow(&painter, bar, 2, alpha(pal.primary, (70.0 * sel * pal.glow) as u8), 18, 1, [0, 0]);
            painter.rect_filled(bar, CornerRadius::same(2), pal.primary);
        }
        // Copy flash: the row lights up and settles.
        if let Some((fid, t0)) = self.flash {
            let k = (ctx.input(|i| i.time) - t0) as f32 / 0.35;
            if fid == c.id && k < 1.0 {
                painter.rect_filled(r, CornerRadius::same(10), alpha(pal.primary, (70.0 * (1.0 - k)) as u8));
                ctx.request_repaint();
            }
        }

        let cy = r.center().y;
        let mut x = r.left() + 10.0;
        if st.show_numbers {
            painter.text(pos2(x + 9.0, cy), Align2::CENTER_CENTER, format!("{num}"), FontId::monospace(11.0), pal.weak);
            x += 22.0;
        }
        match &c.data {
            ClipData::Image { .. } => {
                let thumb = egui::Rect::from_min_size(pos2(x, r.top() + 6.0), vec2(56.0, h - 12.0));
                if let Some(tex) = self.texture_for(ctx, c.id) {
                    let sz = tex.size_vec2();
                    let s = (thumb.width() / sz.x).min(thumb.height() / sz.y);
                    let ir = egui::Rect::from_center_size(thumb.center(), sz * s);
                    painter.add(egui::epaint::RectShape::filled(ir, CornerRadius::same(6), Color32::WHITE).with_texture(
                        tex.id(),
                        egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    ));
                    painter.rect_stroke(ir, CornerRadius::same(6), Stroke::new(1.0, pal.hair), egui::StrokeKind::Inside);
                } else {
                    painter.rect_filled(thumb, CornerRadius::same(6), pal.bg0);
                }
                x += 66.0;
            }
            ClipData::Secret { .. } => {
                th::kind_badge(&painter, pos2(x + 12.0, cy), crate::icons::Icon::Lock, pal.secret);
                x += 34.0;
            }
            ClipData::Text(_) => {
                // The padlock is kept for saved secrets only.
                let (glyph, col) = match c.sensitive {
                    Some(_) if c.expires_at.is_some() => (crate::icons::Icon::Timer, pal.temp),
                    Some(_) => (crate::icons::Icon::Eye, pal.temp),
                    None if c.lang.is_some() => (crate::icons::Icon::Code, pal.primary),
                    None => (crate::icons::Icon::Text, pal.primary),
                };
                th::kind_badge(&painter, pos2(x + 12.0, cy), glyph, col);
                x += 34.0;
            }
        }

        // Right side: time, pin and the countdown ring for temporary items.
        let mut rx = r.right() - 12.0;
        if let Some(exp) = c.expires_at {
            let now = now_secs();
            let left = exp.saturating_sub(now);
            let total = st.sensitive_ttl_secs.max(1) as f32;
            let c0 = pos2(rx - 9.0, cy);
            let urgent = left <= 10;
            let mut col = if urgent { pal.danger } else { pal.temp };
            if urgent && !th::reduce_motion(ctx) {
                let a = 0.8 + 0.2 * ((ctx.input(|i| i.time) * std::f64::consts::TAU * 2.0).sin() as f32);
                col = col.gamma_multiply(a);
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            // The ring alone, and the time left beside it in readable type (#39).
            th::ring(&painter, c0, 8.0, left as f32 / total, if pal.dark { Color32::from_white_alpha(20) } else { Color32::from_black_alpha(20) }, col, 2.0);
            let tl = painter.text(pos2(rx - 24.0, cy), Align2::RIGHT_CENTER, crate::views::time_left(left), FontId::proportional(11.5), col);
            rx = tl.left() - 10.0;
        }
        let tr = painter.text(pos2(rx, cy), Align2::RIGHT_CENTER, crate::views::ago(c.created), FontId::proportional(11.5), pal.weak);
        rx = tr.left() - 4.0;
        // Pin, and a bin beside it while the pointer is on the row: real buttons (#35). The
        // pin of a pinned item stays, and unpins it.
        let mut delete = false;
        // From the keyboard (Tab) they show while the row or one of them has the focus (#41).
        let keyboard = ctx.memory(|m| [resp.id, id.with("pin"), id.with("bin")].iter().any(|i| m.has_focus(*i)));
        let shown = if keyboard { 1.0 } else { hv };
        if c.pinned || shown > 0.3 {
            let tip = if c.pinned { crate::i18n::t("Unpin") } else { crate::i18n::t("Pin") };
            let col = if c.pinned { pal.pinned } else { alpha(pal.weak, (200.0 * shown) as u8) };
            let (pr, x0) = row_icon_button(ui, &painter, id.with("pin"), rx, cy, crate::icons::Icon::Pin, col, pal.pinned, tip);
            if pr.on_hover_text(tip).clicked() {
                self.toggle_pin(c.id);
            }
            rx = x0;
        }
        if shown > 0.3 {
            let tip = if c.secret_id().is_some() { crate::i18n::t("Remove from history") } else { crate::i18n::t("Delete") };
            let (dr, x0) = row_icon_button(ui, &painter, id.with("bin"), rx, cy, crate::icons::Icon::Trash, alpha(pal.weak, (200.0 * shown) as u8), pal.danger, tip);
            if dr.on_hover_text(tip).clicked() {
                delete = true;
            }
            rx = x0;
        }
        rx -= 4.0;

        if let (Some(lang), None) = (c.lang, c.sensitive) {
            rx = crate::code::paint_tag(&painter, pos2(rx, cy), lang, &pal) - 8.0;
        }

        let revealed = self.reveal.contains_key(&c.id);
        let title = crate::views::list_title(c, st, revealed, &self.secret_names);
        // The title is cut with "…" by measured width only, never mid-glyph under the time
        // (#37: "Maximum text length" is for the menu-bar menu).
        let room = rx - x;
        if c.secret_id().is_some() {
            // Secrets: the name, then dots. The value is never shown in the list.
            let dots = painter.layout_no_wrap("••••••".to_string(), FontId::monospace(12.0), pal.weak);
            let dots_w = dots.size().x + 10.0;
            let tr = th::text_elided(&painter, pos2(x, cy), Align2::LEFT_CENTER, &title, FontId::proportional(13.5), pal.secret_text, room - dots_w);
            if tr.right() + dots_w <= rx {
                painter.galley(pos2(tr.right() + 10.0, cy - dots.size().y / 2.0), dots, pal.weak);
            }
        } else {
            let base = if c.sensitive.is_some() && !revealed { pal.weak } else { pal.text };
            th::text_elided(&painter, pos2(x, cy), Align2::LEFT_CENTER, &title, FontId::proportional(13.5), lerp(base, pal.strong, hv.max(sel)), room);
        }

        let spoken = crate::views::spoken_title(c, st, revealed, &self.secret_names);
        th::accessible(ui, &resp, r, 10, egui::Role::ListBoxOption, &spoken, Some(selected));
        crate::keys::note_row_focus(ctx, &resp);
        if resp.gained_focus() {
            self.selected = Some(c.id);
        }

        let mut out = None;
        if resp.clicked() {
            out = Some((c.id, None));
        }
        if resp.double_clicked() {
            out = Some((c.id, Some(How::Use)));
        }
        resp.context_menu(|ui| {
            if let Some(how) = use_menu(ui) {
                out = Some((c.id, Some(how)));
            }
            ui.separator();
            if ui.button(if c.pinned { crate::i18n::t("Unpin") } else { crate::i18n::t("Pin") }).clicked() {
                self.toggle_pin(c.id);
                ui.close();
            }
            if ui.button(crate::i18n::t("Delete")).clicked() {
                delete = true;
                ui.close();
            }
        });
        if delete {
            self.delete_from_list(ctx, c.id);
            out = None;
        }
        out
    }

    /// Delete a History item (undo is offered); when it was selected, the next one is.
    /// (Same as ⌘⌫ on the selected item.)
    pub(crate) fn delete_from_list(&mut self, ctx: &egui::Context, id: u64) {
        if self.selected == Some(id) {
            let pos = self.visible.iter().position(|v| *v == id);
            self.selected = pos.and_then(|p| self.visible.get(p + 1).or_else(|| p.checked_sub(1).and_then(|q| self.visible.get(q))).copied());
        }
        self.delete_clip(ctx, id);
    }

    /// Show or hide a hidden item's text in the preview.
    /// (Masked again after `REVEAL_SECS`.)
    pub(crate) fn toggle_reveal(&mut self, ctx: &egui::Context, id: u64) {
        if self.reveal.remove(&id).is_none() {
            self.reveal.insert(id, ctx.input(|i| i.time));
        }
    }

    /// Make an item temporary (it deletes itself after the time in Settings), or keep it.
    pub(crate) fn toggle_temporary(&mut self, id: u64) {
        let mut s = self.store.lock().unwrap();
        let ttl = s.settings.sensitive_ttl_secs as u64;
        if let Some(x) = s.clips.iter_mut().find(|x| x.id == id) {
            if x.secret_id().is_some() || x.is_image() {
                return;
            }
            if x.sensitive.is_some() {
                x.sensitive = None;
                x.expires_at = None;
            } else {
                x.sensitive = Some(Sensitive::Manual);
                x.pinned = false;
                x.expires_at = Some(now_secs() + ttl);
            }
        }
        s.touch();
    }

    /// Open "Save to Secrets" for a text item, with a suggested name.
    pub(crate) fn save_clip_to_secrets(&mut self, id: u64) {
        let found = {
            let s = self.store.lock().unwrap();
            s.clips.iter().find(|c| c.id == id).and_then(|c| {
                c.text().map(|t| {
                    let name = match c.sensitive {
                        Some(k) => crate::i18n::t(k.label()).to_string(),
                        None => t.trim().lines().next().unwrap_or("").chars().take(24).collect(),
                    };
                    (name, t.to_string())
                })
            })
        };
        if let Some((name, text)) = found {
            self.open_secret_dialog(Some(id), &name, &text);
        }
    }

    /// Add a history item to the snippet folder that is selected (or the first one).
    pub(crate) fn save_clip_as_snippet(&mut self, ctx: &egui::Context, id: u64) {
        let folder = self.sel_folder;
        self.add_clip_to_folder(ctx, id, folder);
    }

    /// Add a history item (text or picture) to a snippet folder.
    pub(crate) fn add_clip_to_folder(&mut self, ctx: &egui::Context, clip_id: u64, folder: Option<u64>) {
        let added = {
            let mut s = self.store.lock().unwrap();
            s.add_snippet_from_clip(clip_id, folder).and_then(|sid| s.snippet(sid).map(|(f, _)| (sid, f.id, f.name.clone())))
        };
        match added {
            Some((sid, fid, name)) => {
                self.sel_folder = Some(fid);
                self.snip_all = false;
                self.sel_snippet = Some(sid);
                self.toast(ctx, crate::i18n::tf("Added to “{}”", &[&name]));
            }
            None => self.toast_error(ctx, crate::i18n::t("This item can't be a snippet: only text and pictures can."), None),
        }
    }

    /// Show a text item as code (in the default or guessed language), or back as plain text.
    pub(crate) fn toggle_code(&mut self, ctx: &egui::Context, id: u64) {
        let found = {
            let s = self.store.lock().unwrap();
            s.clips.iter().find(|c| c.id == id && c.sensitive.is_none()).and_then(|c| c.text().map(|t| (c.lang, s.code_lang_for(t))))
        };
        match found {
            Some((Some(_), _)) => self.set_clip_lang(ctx, id, None),
            Some((None, Some(lang))) => self.set_clip_lang(ctx, id, Some(lang)),
            Some((None, None)) => self.toast_info(ctx, crate::i18n::t("Couldn't tell the language — choose one in “Show as code”")),
            None => {}
        }
    }

    /// Show a text item as code in `lang` (None: plain text again).
    pub(crate) fn set_clip_lang(&mut self, ctx: &egui::Context, id: u64, lang: Option<crate::code::Lang>) {
        self.store.lock().unwrap().set_clip_lang(id, lang);
        match lang {
            Some(l) => self.toast(ctx, crate::i18n::tf("Shown as {} code", &[&l.name()])),
            None => self.toast_info(ctx, crate::i18n::t("Shown as plain text")),
        }
    }

    /// Guess the language of a text item and show it as code.
    pub(crate) fn detect_clip_lang(&mut self, ctx: &egui::Context, id: u64) {
        let guess = self.store.lock().unwrap().clips.iter().find(|c| c.id == id).and_then(|c| c.text().and_then(crate::code::detect));
        match guess {
            Some(l) => self.set_clip_lang(ctx, id, Some(l)),
            None => self.toast_info(ctx, crate::i18n::t("Couldn't tell the language — choose one in “Show as code”")),
        }
    }

    /// Run the standard formatter on a code item.
    pub(crate) fn format_clip(&mut self, ctx: &egui::Context, id: u64) {
        let (is_code, result) = {
            let mut s = self.store.lock().unwrap();
            let is_code = s.clips.iter().any(|c| c.id == id && c.lang.is_some());
            (is_code, s.format_clip(id))
        };
        match (is_code, result) {
            (false, _) => self.toast_info(ctx, crate::i18n::t("Turn it into code first (Show as code)")),
            (_, Ok(true)) => self.toast(ctx, crate::i18n::t("Formatted")),
            (_, Ok(false)) => self.toast_info(ctx, crate::i18n::t("Already tidy")),
            (_, Err(e)) => self.toast_error(ctx, crate::i18n::t("Couldn't format it: the code may have a mistake."), Some(e.to_string())),
        }
    }

    pub(crate) fn toggle_pin(&mut self, id: u64) {
        let mut s = self.store.lock().unwrap();
        if let Some(c) = s.clips.iter_mut().find(|c| c.id == id) {
            c.pinned = !c.pinned;
            if c.pinned {
                c.expires_at = None; // pinned items stay (private ones still never go to disk)
            }
        }
        s.touch();
    }

    /// The preview of a History item (#28): what it is, one fixed row of buttons (the two use
    /// buttons, Pin, "More ▾" and Delete at the end), the content, then the details.
    fn preview(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &Clip, st: &store::Settings) {
        if let Some(sid) = c.secret_id() {
            self.secret_preview(ui, ctx, c, sid);
            return;
        }
        use crate::theme::Hint;
        use crate::icons::Icon;
        let t = crate::i18n::t;
        let weak = ui.visuals().weak_text_color();
        let revealed = self.reveal.contains_key(&c.id);
        let masked = c.sensitive.is_some() && !revealed && st.mask_sensitive;
        ui.horizontal(|ui| {
            let kind = match (&c.data, c.sensitive) {
                (ClipData::Image { .. }, _) => t("Picture").to_string(),
                (_, Some(s)) => t(s.label()).to_string(),
                _ if c.lang.is_some() => t("Code").to_string(),
                _ => t("Text").to_string(),
            };
            ui.label(RichText::new(kind).strong().size(15.0));
            if c.pinned {
                crate::views::badge(ui, crate::i18n::tc("item", "Pinned"), PIN);
            }
            if c.expires_at.is_some() {
                crate::views::badge(ui, crate::i18n::tc("item", "Temporary"), PRIVATE);
            } else if c.sensitive.is_some() {
                crate::views::badge(ui, crate::i18n::tc("item", "Hidden"), PRIVATE);
            }
        });
        ui.add_space(6.0);

        if let Some(exp) = c.expires_at {
            let left = exp.saturating_sub(now_secs());
            let total = st.sensitive_ttl_secs.max(1) as f32;
            ui.label(RichText::new(crate::i18n::tf("Removes itself in {}", &[&crate::views::short_dur(left)])).color(crate::theme::pal(ui.ctx()).temp));
            ui.add(egui::ProgressBar::new((left as f32 / total).clamp(0.0, 1.0)).desired_height(4.0).fill(PRIVATE));
            ui.add_space(6.0);
        }

        // One row, the same for every item: the buttons never move.
        let press = self.more_menu(ui, ctx, c, st.auto_paste);
        if let Some(how) = press.how {
            self.pick(ctx, Pick::Clip(c.id), how);
        }
        if press.pin {
            self.toggle_pin(c.id);
        }
        if press.delete {
            self.delete_from_list(ctx, c.id);
            return;
        }

        // Code: its language and Format, only for an item already shown as code.
        if let (Some(lang), None) = (c.lang, c.sensitive) {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tc("code", "Language")).color(weak));
                let mut choice = None;
                ui.menu_button(format!("{} ▾", lang.name()), |ui| {
                    choice = self.lang_menu(ui, Some(lang));
                })
                .response
                .hint("⌘", "E");
                if let Some(how) = choice {
                    self.apply_lang_choice(ctx, c.id, how);
                }
                if crate::theme::ghost_icon(ui, Some(Icon::Code), "Format", false).hint("⇧⌘", "F").on_hover_text(t(lang.formatter_note())).clicked() {
                    self.format_clip(ctx, c.id);
                }
            });
        }
        ui.add_space(8.0);

        // The content, straight under the buttons; it scrolls, and leaves room for the details.
        let detail_rows = 2 + usize::from(!masked) + usize::from(c.is_image());
        let reserve = detail_rows as f32 * (ui.spacing().interact_size.y + 6.0) + 24.0;
        let max_h = (ui.available_height() - reserve).max(80.0);
        egui::ScrollArea::vertical().id_salt("preview-scroll").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| match &c.data {
            ClipData::Text(text) => {
                let shown = match c.sensitive {
                    Some(k) if masked => store::mask(text, k),
                    _ => text.clone(),
                };
                egui::Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if let (Some(lang), None) = (c.lang, c.sensitive) {
                            let pal = crate::theme::pal(ui.ctx());
                            let job = crate::code::highlight(&shown, lang, &pal, 13.0, ui.available_width());
                            ui.add(egui::Label::new(job).wrap().selectable(true));
                        } else {
                            let rt = if st.mono_previews { RichText::new(shown).monospace().size(13.0) } else { RichText::new(shown).size(14.0) };
                            if c.sensitive.is_some() {
                                // Hidden text: Show / Hide sits on the text it shows, like a
                                // password field's eye.
                                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                    let tip = if revealed { t("Hide") } else { t("Show") };
                                    if crate::theme::ghost_icon(ui, Some(Icon::Eye), "", false).hint("⌘", "I").on_hover_text(tip).named(tip).clicked() {
                                        self.toggle_reveal(ctx, c.id);
                                    }
                                    if let Some(&shown_at) = self.reveal.get(&c.id) {
                                        crate::views::reveal_ring(ui, shown_at);
                                    }
                                    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                                        ui.add(egui::Label::new(rt).wrap().selectable(!masked));
                                    });
                                });
                            } else {
                                ui.add(egui::Label::new(rt).wrap().selectable(true));
                            }
                        }
                    });
            }
            ClipData::Image { .. } => {
                if let Some(tex) = self.texture_for(ctx, c.id) {
                    let sz = tex.size_vec2();
                    let s = (ui.available_width() / sz.x).min(max_h / sz.y).min(1.0);
                    ui.image((tex.id(), sz * s));
                }
            }
            ClipData::Secret { .. } => {} // shown by secret_preview
        });
        ui.add_space(8.0);
        ui.separator();

        egui::Grid::new("details").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            if let ClipData::Image { width, height } = &c.data {
                // Pictures can be renamed; the default name is "Picture W × H".
                detail_label(ui, t("Name"), weak);
                let mut name = c.name.clone().unwrap_or_default();
                let r = ui.add(crate::theme::field(egui::TextEdit::singleline(&mut name).hint_text(store::default_picture_name(*width, *height)).desired_width(f32::INFINITY)));
                if r.changed() {
                    self.store.lock().unwrap().rename_clip(c.id, &name);
                }
                ui.end_row();
            }
            // Values wrap, so the 300-point narrow panel never grows past its edge (spec §5.3).
            detail_label(ui, t("Copied"), weak);
            ui.add(egui::Label::new(store::shown_date(c.created)).wrap());
            ui.end_row();
            detail_label(ui, t("Used"), weak);
            ui.add(egui::Label::new(if c.uses == 0 { t("not yet").to_string() } else { crate::i18n::tf("{} times", &[&c.uses]) }).wrap());
            ui.end_row();
            match &c.data {
                // While the text is hidden its size would describe it (#39).
                ClipData::Text(_) if masked => {}
                ClipData::Text(text) => {
                    detail_label(ui, t("Size"), weak);
                    ui.add(egui::Label::new(crate::views::text_size(text, true)).wrap());
                    ui.end_row();
                }
                ClipData::Image { width, height } => {
                    detail_label(ui, t("Size"), weak);
                    ui.add(egui::Label::new(crate::i18n::tf("{} × {} pixels", &[width, height])).wrap());
                    ui.end_row();
                }
                ClipData::Secret { .. } => {} // shown by secret_preview
            }
        });
    }

    /// The preview's row (#28) with "More ▾" holding the actions used less often.
    fn more_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &Clip, auto_paste: bool) -> RowPress {
        use crate::theme::sc;
        let t = crate::i18n::t;
        let text = c.text().is_some();
        let folders: Vec<(u64, String)> = self.store.lock().unwrap().folders.iter().map(|f| (f.id, f.name.clone())).collect();
        let mut secrets = false;
        let mut temporary = false;
        let mut lang = None;
        let mut target: Option<Option<u64>> = None;
        let store = self.store.clone();
        let press = preview_row(ui, auto_paste, c.pinned, "Delete", |ui| {
            if text {
                if ui.add(egui::Button::new(t("Save to Secrets…")).shortcut_text(sc("⌘", "S"))).on_hover_text(t("Keep it in your system's secure vault under a name")).clicked() {
                    secrets = true;
                    ui.close();
                }
                let mark = if c.sensitive.is_some() { t("Keep it (not temporary)") } else { t("Make temporary") };
                if ui.add(egui::Button::new(mark).shortcut_text(sc("⌘", "T"))).on_hover_text(t("Temporary items delete themselves after the time set in Settings")).clicked() {
                    temporary = true;
                    ui.close();
                }
            }
            if c.sensitive.is_none() {
                // Add this item (text or picture) to a snippet folder of your choice.
                ui.menu_button(t("Add to snippets"), |ui| {
                    ui.label(RichText::new(t("Choose a folder")).strong());
                    for (id, name) in &folders {
                        if ui.button(name).clicked() {
                            target = Some(Some(*id));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button(t("New folder…")).clicked() {
                        let mut s = store.lock().unwrap();
                        let id = s.new_id();
                        s.folders.push(Folder { id, name: t("New folder").into(), enabled: true, ..Default::default() });
                        s.touch();
                        target = Some(Some(id));
                        ui.close();
                    }
                });
                // Plain text can be shown as code; code has its own controls in the preview.
                if text && c.lang.is_none() {
                    ui.menu_button(t("Show as code"), |ui| lang = self.lang_menu(ui, None))
                        .response
                        .on_hover_text(t("Show this text with code colors in the language you choose. The text itself doesn't change."));
                }
            }
        });
        if secrets {
            self.save_clip_to_secrets(c.id);
        }
        if temporary {
            self.toggle_temporary(c.id);
        }
        if let Some(folder) = target {
            self.add_clip_to_folder(ctx, c.id, folder);
        }
        if let Some(choice) = lang {
            self.apply_lang_choice(ctx, c.id, choice);
        }
        press
    }

    /// The languages to show a text item as: "Plain text", "Detect automatically", then each
    /// language. Returns the choice.
    fn lang_menu(&self, ui: &mut egui::Ui, current: Option<crate::code::Lang>) -> Option<LangChoice> {
        let mut choice = None;
        ui.set_min_width(170.0);
        if ui.selectable_label(current.is_none(), crate::i18n::t("Plain text")).clicked() {
            choice = Some(LangChoice::Set(None));
            ui.close();
        }
        if ui.button(crate::i18n::t("Detect automatically")).clicked() {
            choice = Some(LangChoice::Detect);
            ui.close();
        }
        ui.separator();
        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            for l in crate::code::Lang::ALL {
                if ui.selectable_label(current == Some(l), l.name()).clicked() {
                    choice = Some(LangChoice::Set(Some(l)));
                    ui.close();
                }
            }
        });
        choice
    }

    fn apply_lang_choice(&mut self, ctx: &egui::Context, id: u64, choice: LangChoice) {
        match choice {
            LangChoice::Set(lang) => self.set_clip_lang(ctx, id, lang),
            LangChoice::Detect => self.detect_clip_lang(ctx, id),
        }
    }

}

/// A label in the details grid: weak, in an 88-point column, right-aligned against its value
/// (the spec's details grid, #46). Also used by the secret preview.
pub(crate) fn detail_label(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(egui::vec2(DETAIL_LABEL_W, h), Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_width(DETAIL_LABEL_W);
        ui.label(RichText::new(text).size(11.5).color(color));
    });
}

/// Width of the details grid's label column (points).
const DETAIL_LABEL_W: f32 = 88.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_rows_finds_the_rows_in_a_band() {
        // Rows 10 high: 0..10, 10..20, 20..30, 30..40.
        let tops = [0.0, 10.0, 20.0, 30.0, 40.0];
        assert_eq!(visible_rows(&tops, 0.0, 15.0), 0..2);
        assert_eq!(visible_rows(&tops, 10.0, 20.0), 1..2, "touching edges are not in view");
        assert_eq!(visible_rows(&tops, 12.0, 35.0), 1..4);
        assert_eq!(visible_rows(&tops, 50.0, 60.0), 4..4, "past the end: nothing");
        assert_eq!(visible_rows(&tops, -5.0, 100.0), 0..4);
        assert_eq!(visible_rows(&[0.0], 0.0, 100.0), 0..0, "an empty list");
    }

    /// The heights of a History list like the real one: a pinned section, then the rest, with
    /// a picture every so often.
    fn long_history(n: usize) -> (Vec<ListRow>, Vec<f32>) {
        let order: Vec<u64> = (1..=n as u64).collect();
        let rows = history_rows(&order, 3);
        let heights = rows
            .iter()
            .map(|r| list_row_height(*r, matches!(r, ListRow::Item { num, .. } if num % 7 == 0), 1.0))
            .collect();
        (rows, heights)
    }

    /// One frame of `virtual_list` in a 900x600 window; returns the rows drawn.
    fn list_frame(ctx: &egui::Context, heights: &[f32], reveal: Option<usize>, drawn: &mut Vec<usize>) -> std::ops::Range<usize> {
        // Time moves on a second a frame, so scrolling (animated) has settled by the next one.
        let time = ctx.input(|i| i.time) + 1.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0))),
            time: Some(time),
            ..Default::default()
        };
        let mut range = 0..0;
        let mut out = ctx.run_ui(input, |ui| {
            range = virtual_list(ui, "test-list", heights, reveal, |ui, i| {
                drawn.push(i);
                ui.allocate_exact_size(vec2(ui.available_width(), heights[i] - ROW_GAP), Sense::click());
            });
        });
        out.textures_delta.clear(); // nothing is painted in a test
        range
    }

    /// #65: with a 10,000-item history only about one screen of rows is laid out, wherever
    /// the list is scrolled to, and a selected row far down is scrolled into view.
    #[test]
    fn history_lays_out_only_the_rows_in_view() {
        let (rows, heights) = long_history(10_000);
        assert_eq!(rows.len(), 10_002);
        let ctx = egui::Context::default();
        let mut drawn = Vec::new();
        list_frame(&ctx, &heights, None, &mut drawn);
        // 600 points of 42-point rows: about 15 rows; never hundreds.
        assert!(!drawn.is_empty() && drawn.len() <= 18, "drew {} rows", drawn.len());
        assert_eq!(drawn[0], 0, "starts at the PINNED header");

        // Keyboard selection of item 9,000: the list scrolls there and draws only around it.
        let target = rows.iter().position(|r| matches!(r, ListRow::Item { num: 9_000, .. })).unwrap();
        list_frame(&ctx, &heights, Some(target), &mut Vec::new());
        let mut drawn = Vec::new();
        let mut range = 0..0;
        for _ in 0..3 {
            drawn.clear();
            range = list_frame(&ctx, &heights, None, &mut drawn);
        }
        assert!(range.contains(&target), "row {target} not in view: {range:?}");
        assert!(drawn.len() <= 18, "drew {} rows", drawn.len());
        assert_eq!(drawn, range.collect::<Vec<_>>());
    }

    #[test]
    fn list_row_heights_match_the_drawn_rows() {
        // Comfortable: text 40, picture 52, then the 2-point gap of the spec (#37).
        assert_eq!(list_row_height(ListRow::Item { id: 1, num: 1 }, false, 1.0), 42.0);
        assert_eq!(list_row_height(ListRow::Item { id: 1, num: 1 }, true, 1.0), 54.0);
        assert_eq!(list_row_height(ListRow::Pinned(2), false, 1.0), 30.0);
        assert_eq!(list_row_height(ListRow::Recent(2), false, 1.0), 36.0);
        // Compact: 32-point rows.
        assert_eq!(item_height(false, crate::theme::density_factor(crate::theme::Density::Compact)), 32.0);
        assert_eq!(list_row_height(ListRow::Item { id: 1, num: 1 }, false, 0.8), 34.0);
    }

    /// #28: the preview's row keeps its buttons in place; when the panel is too narrow, Delete
    /// and then the second use button go into "More" instead of overlapping.
    #[test]
    fn preview_row_gives_way_from_the_end() {
        // Main 64, second 84, More 69, icon buttons 38, gaps 6: 183 / 273 / 317 points.
        let fit = |room| RowFit::for_room(room, 64.0, 84.0, 69.0);
        assert_eq!(fit(400.0), RowFit::All);
        assert_eq!(fit(317.0), RowFit::All);
        assert_eq!(fit(316.0), RowFit::NoDelete);
        assert_eq!(fit(273.0), RowFit::NoDelete);
        assert_eq!(fit(272.0), RowFit::Tight);
        assert_eq!(fit(100.0), RowFit::Tight);
    }

    /// #27: the main button is named after what Enter does.
    #[test]
    fn main_button_is_what_enter_does() {
        assert_eq!(enter_label(true), "Paste");
        assert_eq!(enter_label(false), "Copy");
        assert_eq!(second_use(true), ("Copy only", How::CopyOnly));
        assert_eq!(second_use(false), ("Paste", How::Paste));
    }

    /// #37: inside the list each row sits right under the one before, 2 points apart, whatever
    /// egui's item spacing is; a row with a space before it (the RECENT header) still fits.
    #[test]
    fn list_rows_are_two_points_apart() {
        let heights = [list_row_height(ListRow::Item { id: 1, num: 1 }, false, 1.0), list_row_height(ListRow::Recent(1), false, 1.0), 42.0];
        let ctx = egui::Context::default();
        let mut rects = Vec::new();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            virtual_list(ui, "gap-list", &heights, None, |ui, i| {
                if i == 1 {
                    ui.add_space(6.0);
                    rects.push(ui.allocate_exact_size(vec2(100.0, 28.0), Sense::hover()).0);
                } else {
                    rects.push(ui.allocate_exact_size(vec2(100.0, 40.0), Sense::click()).0);
                }
                ui.add_space(ROW_GAP);
            });
        });
        out.textures_delta.clear(); // nothing is painted in a test
        assert_eq!(rects.len(), 3);
        assert_eq!(rects[1].top() - rects[0].bottom(), ROW_GAP + 6.0, "the header's own space only");
        assert_eq!(rects[2].top() - rects[1].bottom(), ROW_GAP);
    }

    /// #35: the pin (and bin) drawn on a row take the click; the row under them doesn't.
    /// Before, the pin was only painted, so a click on it selected the row like anywhere else.
    #[test]
    fn row_buttons_take_their_click() {
        let ctx = egui::Context::default();
        let frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))),
                events,
                ..Default::default()
            };
            let mut out = (false, false);
            let mut full = ctx.run_ui(input, |ui| {
                let (rect, row) = ui.allocate_exact_size(vec2(300.0, 40.0), Sense::click());
                let painter = ui.painter().clone();
                let (pin, _) = row_icon_button(ui, &painter, egui::Id::unique("pin"), rect.right() - 10.0, rect.center().y, crate::icons::Icon::Pin, Color32::GRAY, Color32::YELLOW, "Pin");
                out = (row.clicked(), pin.clicked());
            });
            full.textures_delta.clear(); // nothing is painted in a test
            out
        };
        let click = |p: egui::Pos2| {
            vec![
                egui::Event::PointerMoved(p),
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
            ]
        };
        frame(&ctx, vec![]);
        // The pin's center: 12 points left of where it ends.
        let on_pin = pos2(300.0 - 10.0 - 12.0, 20.0);
        let mut got = frame(&ctx, click(on_pin));
        if got == (false, false) {
            got = frame(&ctx, vec![]);
        }
        assert_eq!(got, (false, true), "a click on the pin is the pin's");
        frame(&ctx, vec![]);
        let mut got = frame(&ctx, click(pos2(50.0, 20.0)));
        if got == (false, false) {
            got = frame(&ctx, vec![]);
        }
        assert_eq!(got, (true, false), "elsewhere it is the row's");
    }

    /// Screen points (what the person's display shows) of a minimum given in egui points.
    fn on_screen(zoom: f32, pts: egui::Vec2) -> egui::Vec2 {
        pts * zoom
    }

    #[test]
    fn min_window_grows_with_interface_size_on_a_big_screen() {
        // 1920x1080 at 100%: the monitor is 1920x1080 screen points, divided by the zoom.
        for zoom in [0.8, 1.0, 1.15, 1.3, 1.4] {
            let m = egui::vec2(1920.0, 1080.0) / zoom;
            assert_eq!(min_inner_size(zoom, Some(m)), egui::vec2(760.0, 480.0), "zoom {zoom}");
        }
        // Unknown monitor (first frame): as before #64.
        assert_eq!(min_inner_size(1.3, None), egui::vec2(760.0, 480.0));
        assert_eq!(min_inner_size(1.3, Some(egui::Vec2::ZERO)), egui::vec2(760.0, 480.0));
    }

    #[test]
    fn min_window_fits_a_small_laptop_at_larger() {
        // 1366x768 at 125% is 1093x614 screen points; "Larger" is zoom 1.3.
        let zoom = 1.3;
        let screen = egui::vec2(1366.0, 768.0) / 1.25;
        let min = on_screen(zoom, min_inner_size(zoom, Some(screen / zoom)));
        // Before: 988x624, taller than the screen.
        assert!(min.x <= screen.x - 40.0 + 0.01 && min.y <= screen.y - 120.0 + 0.01, "{min:?} on {screen:?}");
        assert!((min.x - 988.0).abs() < 0.01, "the width still fits, so it still grows: {min:?}");
        assert!(min.y >= 480.0, "never below the base size: {min:?}");
    }

    #[test]
    fn min_window_never_goes_below_the_base_size() {
        // A tiny 800x500 screen at "Larger": the base 760x480 stays, even if it is tight.
        let zoom = 1.3;
        let min = on_screen(zoom, min_inner_size(zoom, Some(egui::vec2(800.0, 500.0) / zoom)));
        assert!((min.x - 760.0).abs() < 0.01 && (min.y - 480.0).abs() < 0.01, "{min:?}");
        // At "Normal" nothing changes on any screen.
        let min = min_inner_size(1.0, Some(egui::vec2(800.0, 500.0)));
        assert_eq!(min, egui::vec2(760.0, 480.0));
    }

    fn key(k: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers }],
            ..Default::default()
        }
    }

    /// One frame drawn the way History does it: its keys are read first, then the search box.
    /// Returns whether the keys deleted the item.
    fn history_frame(ctx: &egui::Context, input: egui::RawInput, text: &mut String) -> bool {
        let id = history_search_id();
        let mut deleted = false;
        let mut out = ctx.run_ui(input, |ui| {
            deleted = take_delete_keys(ui.ctx(), id, text);
            let r = ui.add(egui::TextEdit::singleline(text).id(id));
            r.request_focus();
        });
        out.textures_delta.clear(); // nothing is painted in a test
        deleted
    }

    #[test]
    fn delete_keys_edit_the_search_text_instead_of_deleting_an_item() {
        for (k, m) in [(Key::Delete, Modifiers::NONE), (Key::Backspace, Modifiers::COMMAND)] {
            let ctx = egui::Context::default();
            let mut text = "pasword".to_string();
            history_frame(&ctx, egui::RawInput::default(), &mut text); // the box takes the focus
            history_frame(&ctx, key(Key::ArrowLeft, Modifiers::NONE), &mut text); // cursor before "d"
            let deleted = history_frame(&ctx, key(k, m), &mut text);
            assert!(!deleted, "{k:?} deleted an item while typing in the search box");
            assert_ne!(text, "pasword", "{k:?} never reached the search box");
        }
    }

    #[test]
    fn delete_keys_still_delete_from_an_empty_search_box() {
        for (k, m) in [(Key::Delete, Modifiers::NONE), (Key::Backspace, Modifiers::COMMAND)] {
            let ctx = egui::Context::default();
            let mut text = String::new();
            history_frame(&ctx, egui::RawInput::default(), &mut text);
            assert!(history_frame(&ctx, key(k, m), &mut text), "{k:?}");
        }
    }

    #[test]
    fn edit_keys_go_to_the_list_only_when_nothing_is_being_typed() {
        assert!(list_may_take_edit_keys(false, false, ""));
        assert!(list_may_take_edit_keys(true, true, ""));
        assert!(!list_may_take_edit_keys(true, true, "abc"));
        // Another field (a picture's name, say) is being edited.
        assert!(!list_may_take_edit_keys(true, false, ""));
    }

    #[test]
    fn window_size_hook_reads_width_by_height() {
        assert_eq!(parse_size("760x480"), Some([760.0, 480.0]));
        assert_eq!(parse_size(" 900X600 "), Some([900.0, 600.0]));
        assert_eq!(parse_size("760"), None);
        assert_eq!(parse_size("ax480"), None);
        assert_eq!(parse_size("10x10"), None);
    }

    #[test]
    fn shown_values_are_masked_after_ten_seconds() {
        assert!(!reveal_over(100.0, 100.0));
        assert!(!reveal_over(100.0, 109.9));
        assert!(reveal_over(100.0, 110.0));
    }

    #[test]
    fn clear_history_keys_avoid_the_x11_session_killer() {
        let (m, k) = clear_keys();
        if cfg!(target_os = "macos") {
            assert_eq!((m, k), (Modifiers::ALT | Modifiers::COMMAND, Key::Backspace));
            assert_eq!(clear_keys_label(), "⌥⌘⌫");
        } else {
            // Ctrl+Alt+Backspace is the X server's "zap": it ends the session.
            assert!(!(m.alt && m.command && k == Key::Backspace));
            assert_eq!(clear_keys_label(), "Ctrl+Shift+Delete");
        }
    }

    /// #18: with more items than "Items per folder", ↓ used to walk into a folded group whose
    /// rows were not drawn. Every step now lands on a drawn row, numbered by its position.
    #[test]
    fn every_item_the_arrows_reach_is_drawn() {
        let order: Vec<u64> = (1..=18).collect(); // 2 pinned, 16 recent (default folder size 10)
        let rows = history_rows(&order, 2);
        let drawn: Vec<(u64, usize)> =
            rows.iter().filter_map(|r| if let ListRow::Item { id, num } = r { Some((*id, *num)) } else { None }).collect();
        assert_eq!(drawn.len(), order.len());
        let mut sel = None;
        for i in 0..order.len() {
            sel = step(&order, sel, 1);
            let (_, num) = drawn.iter().find(|(id, _)| Some(*id) == sel).expect("selection is on a drawn row");
            assert_eq!(*num, i + 1);
        }
        assert_eq!(rows[0], ListRow::Pinned(2));
        assert_eq!(rows[3], ListRow::Recent(16));
        assert_eq!(rows.len(), 20, "no folder headers in the window's list");
        // No pinned items: no headers at all.
        assert!(history_rows(&order, 0).iter().all(|r| matches!(r, ListRow::Item { .. })));
    }

    #[test]
    fn arrow_steps_stay_in_the_list() {
        let ids = [10, 20, 30];
        assert_eq!(step(&ids, None, 1), Some(10));
        assert_eq!(step(&ids, Some(10), 1), Some(20));
        assert_eq!(step(&ids, Some(30), 1), Some(30));
        assert_eq!(step(&ids, Some(10), -1), Some(10));
        assert_eq!(step(&ids, Some(99), -1), Some(10));
        assert_eq!(step(&[], Some(1), 1), None);
    }

    /// #14: closing the window with "keep running" on said nothing. The first close now says
    /// where ClipCraft went, once, and remembers that in the settings.
    #[test]
    fn closing_the_window_explains_once() {
        let mut st = store::Settings::default();
        assert!(st.close_to_tray, "keep running is the default");
        assert!(!st.close_hint_shown);
        assert!(first_close(&mut st), "the first close explains");
        assert!(st.close_hint_shown);
        assert!(!first_close(&mut st), "later closes just hide the window");
        // Remembered across restarts: it is part of the saved settings.
        let back: store::Settings = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert!(back.close_hint_shown);
        // Settings files from before this change read as "not told yet".
        let old: store::Settings = serde_json::from_str("{}").unwrap();
        assert!(!old.close_hint_shown);
    }

    /// #19: chips with no items are hidden, except "All" and the one that is chosen.
    #[test]
    fn empty_filter_chips_are_hidden() {
        assert!(chip_shown(Filter::All, 0, Filter::All));
        assert!(!chip_shown(Filter::Images, 0, Filter::All));
        assert!(chip_shown(Filter::Images, 2, Filter::All));
        assert!(chip_shown(Filter::Pinned, 0, Filter::Pinned), "the chosen one stays, so it can be left");
    }
}
