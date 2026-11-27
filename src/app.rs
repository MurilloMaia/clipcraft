//! The application: [`ShelfApp`], the `eframe::App` that owns the window, and what every
//! screen shares.
//!
//! [`ShelfApp`] holds the UI state of the whole app (tab, selection, search, dialogs, the pop-up,
//! shortcut recording) and the [`Store`] behind an `Arc<Mutex<_>>`, shared with the clipboard
//! watcher (`monitor`) and the update check (`update`). Each screen adds its own
//! `impl ShelfApp` block in its module (`views`, `detail`, `popup`, `snippets_ui`,
//! `secrets_ui`, `settings_ui`, `about_ui`, `onboarding`, `shell`, ...); this file has the
//! frame loop ([`eframe::App::ui`] and `logic`), global shortcuts, the tray and window
//! commands, saving, and the review-only `CLIPCRAFT_*` hooks read by [`ShelfApp::new`] for
//! `--screenshot` runs.

use crate::platform;
use crate::store::{self, Clip, ClipData, Sensitive, Store, hash_image, hash_text, now_secs};
use crate::sync::LockExt;
use crate::theme::Named as _;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Key, Layout, Margin, Modifiers, RichText, Sense,
    TextureHandle, ViewportCommand, pos2, vec2,
};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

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
    pub const ALL: [Filter; 6] = [
        Filter::All,
        Filter::Text,
        Filter::Images,
        Filter::Pinned,
        Filter::Temporary,
        Filter::Secrets,
    ];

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
        Filter::ALL
            .into_iter()
            .find(|f| format!("{f:?}").eq_ignore_ascii_case(n))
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
        rows.push(ListRow::Item {
            id: *id,
            num: i + 1,
        });
    }
    rows
}

/// The gap between History rows (the spec's "row gap 2", #37). `virtual_list` places every
/// row itself, so egui's item spacing never adds to it.
pub const ROW_GAP: f32 = 2.0;

/// Height of one History row at this density (`ROW_H` × density, spec §2.3): 40 points when
/// comfortable, 32 when compact, 48 when spacious. A picture's row is as high as the others (its
/// thumbnail is the 24-point tile); `image` is kept for the callers.
pub fn item_height(_image: bool, density: f32) -> f32 {
    (crate::theme::tok::ROW_H * density).max(crate::theme::tok::CONTROL_H)
}

/// The space above the "Recent" header.
pub const RECENT_SPACE: f32 = 8.0;

/// Height of one History line with the space under it, in points: what `section_header` and
/// `ShelfApp::row` take, and the gap.
pub fn list_row_height(row: ListRow, image: bool, density: f32) -> f32 {
    match row {
        ListRow::Pinned(_) => crate::theme::tok::SECTION_HEADER_H + ROW_GAP,
        ListRow::Recent(_) => RECENT_SPACE + crate::theme::tok::SECTION_HEADER_H + ROW_GAP,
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

/// The inset inside a list's scroll area: as wide as the focus ring (spec §7.1).
pub const LIST_INSET: f32 = crate::theme::FOCUS_RING_W;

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
            // Room at the end while the shortcut strip covers the bottom (spec §5.3), and a
            // 2-point inset all round, so the clip never cuts a row's focus ring (critique C1).
            ui.set_height(y + 2.0 * LIST_INSET + crate::shell::strip_reserve(ui.ctx()));
            let origin = ui.max_rect().min + vec2(LIST_INSET, LIST_INSET);
            let w = ui.available_width() - 2.0 * LIST_INSET;
            let rows = visible_rows(
                &tops,
                viewport.top() - LIST_INSET,
                viewport.bottom() - LIST_INSET,
            );
            let rect_of = |i: usize| {
                egui::Rect::from_min_size(origin + vec2(0.0, tops[i]), vec2(w, heights[i]))
            };
            for i in rows.clone() {
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(rect_of(i))
                        .id_salt(("row", i)),
                    |ui| {
                        // Rows are placed by `heights` alone, with no item spacing inside (#37).
                        ui.spacing_mut().item_spacing.y = 0.0;
                        draw(ui, i);
                    },
                );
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

/// The error the CLIPCRAFT_BANNER check pictures show.
const SAMPLE_ERROR: &str = "sample error";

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
    let Some(m) = monitor.filter(|m| m.x > 0.0 && m.y > 0.0) else {
        return want;
    };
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
    if cfg!(target_os = "macos") {
        crate::theme::sc("⌥⌘", "⌫")
    } else {
        crate::theme::sc("⇧⌘", "Delete")
    }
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
    take_list_keys(
        ctx,
        search_id,
        search,
        &[
            (Modifiers::COMMAND, Key::Backspace),
            (Modifiers::NONE, Key::Delete),
        ],
    )
}

/// Take any of `keys` for the list, unless they belong to the text being edited (see
/// `list_may_take_edit_keys`). Must run before the search box is drawn in the frame.
pub(crate) fn take_list_keys(
    ctx: &egui::Context,
    search_id: egui::Id,
    search: &str,
    keys: &[(Modifiers, Key)],
) -> bool {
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
    pub const ALL: [HotAction; 5] = [
        HotAction::History,
        HotAction::Snippets,
        HotAction::Secrets,
        HotAction::Clear,
        HotAction::Settings,
    ];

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

/// What a click on a History row does: `how` from the row (None: a plain click, which only
/// selects; Use: a double-click; or a right-click menu choice). ⌘-click (Ctrl-click) and
/// ⌘-double-click copy only, as in the pop-up; the right-click menu does just what it says.
pub fn click_how(how: Option<How>, m: Modifiers) -> Option<How> {
    match how {
        None | Some(How::Use) if m.command => Some(How::CopyOnly),
        other => other,
    }
}

/// What Enter (and the main button) is called (#27): "Paste" when pasting is automatic,
/// "Copy" when it isn't. The app never says "Use".
pub fn enter_label(auto_paste: bool) -> &'static str {
    if auto_paste { "Paste" } else { "Copy" }
}

/// The two buttons that use an item, the same on every screen (#27): the main one does what
/// Enter does ("Paste" ⏎, or "Copy" ⏎ when pasting isn't automatic, Primary); the other is
/// "Copy only" (⌘⏎), or "Paste" when Enter only copies (Secondary).
pub fn use_buttons(ui: &mut egui::Ui, auto_paste: bool) -> Option<How> {
    use crate::theme::Hint;
    use crate::widgets::{Kind, button};
    let mut how = None;
    if button(ui, Kind::Primary, enter_label(auto_paste))
        .hint("", "⏎")
        .clicked()
    {
        how = Some(How::Use);
    }
    let (label, second) = second_use(auto_paste);
    let r = button(ui, Kind::Secondary, label);
    let r = if auto_paste {
        r.hint("⌘", "⏎")
            .on_hover_text(crate::i18n::t("Copy it without pasting"))
    } else {
        r.on_hover_text(crate::i18n::t(
            "Copy, step aside and paste into the app you were using",
        ))
    };
    if r.clicked() {
        how = Some(second);
    }
    how
}

/// The second use button: "Copy only" when Enter pastes, "Paste" when it only copies.
pub(crate) fn second_use(auto_paste: bool) -> (&'static str, How) {
    if auto_paste {
        ("Copy only", How::CopyOnly)
    } else {
        ("Paste", How::Paste)
    }
}

/// A row's hover button (pin or bin, #35): a 24-point square with a 16-point icon, in a 32-point
/// high target that ends at `right`. Shown while the pointer is on the row or Tab is on it, so
/// Tab still reaches it. Returns its response and where the next one to its left ends.
#[allow(
    clippy::too_many_arguments,
    reason = "a drawing helper: each part comes from a different place in the caller"
)]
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
    let target = egui::Rect::from_center_size(
        pos2(right - 14.0, cy),
        vec2(28.0, crate::theme::tok::CONTROL_H),
    );
    let r = ui
        .interact(target, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let face = egui::Rect::from_center_size(target.center(), vec2(24.0, 24.0));
    let lit = r.hovered() || crate::theme::shows_focus(&r);
    let pal = crate::theme::pal(ui.ctx());
    if lit {
        painter.rect_filled(
            face,
            CornerRadius::same(crate::theme::tok::R_BADGE),
            pal.hover,
        );
    }
    crate::icons::paint_at(
        painter,
        icon,
        face.center(),
        16.0,
        if lit { hover_color } else { color },
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    crate::theme::focus_ring(painter, &r, face, crate::theme::tok::R_BADGE);
    (r, target.left())
}

/// "Paste" and "Copy only" for a right-click menu, each doing just that (#27).
pub fn use_menu(ui: &mut egui::Ui) -> Option<How> {
    use crate::widgets::{MenuFlags, menu_item};
    let mut how = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    if menu_item(
        ui,
        Some(crate::icons::Icon::Paste),
        "Paste",
        None,
        MenuFlags::default(),
    )
    .clicked()
    {
        how = Some(How::Paste);
        ui.close();
    }
    if menu_item(
        ui,
        Some(crate::icons::Icon::Copy),
        "Copy only",
        None,
        MenuFlags::default(),
    )
    .clicked()
    {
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
    /// The theme fields last handed to egui and the title bar (spec §3.2), with the base egui
    /// resolved where the title bar needs it (`settings_ui::title_bar_key`).
    pub(crate) applied_theme: Option<crate::settings_ui::TitleBarKey>,
    pub(crate) confirm_clear: bool,
    /// "Set the old history aside and start fresh?" is open: the time (seconds) its new name
    /// was made from.
    pub(crate) confirm_set_aside: Option<u64>,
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
    /// The searches compiled for the search texts in use, by (mode, text) (#131).
    pub(crate) search_cache: crate::search::QueryCache,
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
    /// The list column of the screen drawn this frame (History's), where toasts are centred;
    /// None: the whole content area (spec §4.13).
    pub(crate) toast_column: Option<egui::Rect>,
    /// Data files that couldn't be read at start (and so are never saved over this session):
    /// said once, in an error toast on the first frame drawn (worded then, in the language
    /// the window shows).
    pub(crate) unreadable_note: bool,
    /// The store's `save_error` has been shown in a toast (once per run of failed saves).
    pub(crate) save_error_shown: bool,
}

/// The error toast for data files that couldn't be read at start, and for a history saved by a
/// newer ClipCraft (`newer_history`): the sentences, and the system's words for the first
/// problem.
pub(crate) fn unreadable_note(
    unreadable: &[(&'static str, String)],
    newer_history: Option<&str>,
) -> Option<(String, String)> {
    let mut msg = Vec::new();
    let mut detail = None;
    if let Some(why) = newer_history {
        msg.push(
            crate::i18n::t(
                "This history was saved by a newer ClipCraft. It is left as it is, and this session's history isn't saved. Update ClipCraft to use it, or use “Start fresh…” in History.",
            )
            .to_string(),
        );
        detail = Some(why.to_string());
    }
    // history.db stays unreadable after a restart too (a damaged file): the way out is
    // "Start fresh…", which sets it aside. The other files are only ever unreadable for
    // permissions or the disk, which a restart can find fixed.
    if let Some((_, why)) = unreadable.iter().find(|(f, _)| *f == "history.db") {
        msg.push(
            crate::i18n::t(
                "Couldn't read history.db. It is left as it is, and new copies aren't saved. To keep them, use “Start fresh…” in History.",
            )
            .to_string(),
        );
        detail.get_or_insert_with(|| why.clone());
    }
    let others: Vec<&(&'static str, String)> = unreadable
        .iter()
        .filter(|(f, _)| *f != "history.db")
        .collect();
    if let Some((_, first)) = others.first() {
        let files: Vec<&str> = others.iter().map(|(f, _)| *f).collect();
        msg.push(crate::i18n::tf(
            "Couldn't read {}. It is left as it is, and changes to it aren't saved until ClipCraft restarts.",
            &[&files.join(", ")],
        ));
        detail.get_or_insert_with(|| first.clone());
    }
    Some((msg.join(" "), detail?))
}

impl ShelfApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot: Option<PathBuf>,
        start_hidden: bool,
    ) -> Self {
        let ctx = cc.egui_ctx.clone();
        // Inter on every system; symbols like ⌘ ↑ ✕ come with the app on Linux and Windows (#25).
        crate::theme::install_fonts(&ctx);
        crate::theme::apply_style(&ctx);
        crate::theme::set_force_focus_ring(crate::theme::forces_focus_ring(
            screenshot.is_some(),
            crate::hooks::var("CLIPCRAFT_TAB")
                .as_deref()
                .map(std::ffi::OsStr::new),
        ));

        let store = if screenshot.is_some() {
            // Pictures for checks use sample data, never the person's real clipboard
            // (CLIPCRAFT_EMPTY=1: no data at all, for the empty states).
            let mut s = if crate::hooks::is_set("CLIPCRAFT_EMPTY") {
                crate::views::empty_demo_store()
            } else {
                crate::views::demo_store()
            };
            // Review-only hooks for check pictures: theme, accent, effects, density and
            // interface size.
            crate::settings_ui::apply_look_hooks(&mut s.settings, crate::hooks::var);
            if let Some(v) =
                crate::hooks::var("CLIPCRAFT_SCALE").and_then(|v| v.parse::<f32>().ok())
            {
                s.settings.ui_scale = v;
            }
            // History as if history.db couldn't be read, or was saved by a newer ClipCraft: the
            // banner, the toast, Settings → Advanced and "Set the old history aside…" (#137).
            match crate::hooks::var("CLIPCRAFT_HISTORY").as_deref() {
                Some("unreadable") => s
                    .unreadable
                    .push(("history.db", "file is not a database".into())),
                Some("newer") => {
                    s.newer_history = Some(format!(
                        "history.db has schema version {}; this build knows up to {}",
                        crate::db::MIGRATIONS.len() + 1,
                        crate::db::MIGRATIONS.len()
                    ));
                }
                _ => {}
            }
            // Saving paused, as the sidebar's Saving row (or ⌥⌘P) would leave it.
            if crate::hooks::is_set("CLIPCRAFT_PAUSED") {
                s.paused = true;
            }
            // A long history, to check that History stays quick (#65).
            if let Some(n) =
                crate::hooks::var("CLIPCRAFT_DEMO_ITEMS").and_then(|v| v.parse::<usize>().ok())
            {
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
            confirm_set_aside: None,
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
            search_cache: crate::search::QueryCache::default(),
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
            gallery: screenshot.is_some()
                && crate::hooks::var("CLIPCRAFT_GALLERY").as_deref() == Some("1"),
            demo_toast: screenshot
                .as_ref()
                .and_then(|_| crate::hooks::var("CLIPCRAFT_TOAST")),
            strip_on: false,
            content_left: 0.0,
            rail: false,
            reveal_folder: false,
            toast_column: None,
            unreadable_note: true,
            save_error_shown: false,
        };
        // Lets a check picture open on a given screen.
        app.tab = match crate::hooks::var("CLIPCRAFT_START_TAB").as_deref() {
            Some("snippets") => Tab::Snippets,
            Some("secrets") => Tab::Secrets,
            Some(t) if t.starts_with("settings") => Tab::Settings,
            _ => Tab::History,
        };
        // Check pictures only: the Snippets and Secrets hooks open their screen (spec §8.2).
        if let Some(tab) = screenshot
            .as_ref()
            .and_then(|_| crate::snippets_ui::hook_tab(crate::hooks::var))
        {
            app.tab = tab;
        }
        // Check pictures only: CLIPCRAFT_FILTER=all|text|images|pinned|temporary|secrets opens
        // History on that filter.
        if let Some(f) = screenshot
            .as_ref()
            .and_then(|_| crate::hooks::var("CLIPCRAFT_FILTER"))
            .as_deref()
            .and_then(Filter::from_name)
        {
            app.filter = f;
        }
        crate::i18n::set_language(store.lock_or_recover().settings.language);
        if crate::hooks::var("CLIPCRAFT_LANG").as_deref() == Some("pt") {
            crate::i18n::set_language(crate::i18n::Language::Portuguese);
        }
        if (screenshot.is_none() && store.lock_or_recover().first_run)
            || crate::hooks::is_set("CLIPCRAFT_OPEN_WELCOME")
        {
            app.open_welcome();
        }
        if crate::hooks::is_set("CLIPCRAFT_TEST_RECORD") {
            app.recording = Some(RecKey::Action(HotAction::Secrets));
            app.rec_alive = true;
        }
        if crate::hooks::is_set("CLIPCRAFT_OPEN_POPUP") {
            app.open_popup(&ctx, crate::popup::PopupTab::History);
        }
        if crate::hooks::is_set("CLIPCRAFT_OPEN_PICKER") {
            app.open_app_picker();
        }
        // Check pictures only: CLIPCRAFT_SEARCH=text types it into History's search field (for
        // `01-08`); CLIPCRAFT_BANNER=shortcuts|tray shows the "global shortcuts unavailable" or
        // "tray icon couldn't be created" banner.
        if screenshot.is_some() {
            if let Some(q) = crate::hooks::var("CLIPCRAFT_SEARCH") {
                app.search = q;
            }
            match crate::hooks::var("CLIPCRAFT_BANNER").as_deref() {
                Some("shortcuts") => {
                    app.hotkey_error = Some(crate::i18n::tf(
                        "Global shortcuts are unavailable here: {}",
                        &[&SAMPLE_ERROR],
                    ));
                }
                Some("tray") => {
                    app.tray_error = Some(crate::i18n::tf(
                        "The tray icon couldn't be created: {}",
                        &[&SAMPLE_ERROR],
                    ));
                }
                _ => {}
            }
        }
        // Check pictures only: pasting blocked by macOS, as after choosing an item without the
        // Accessibility permission (the History banner, Settings → General and About).
        if screenshot.is_some() && crate::hooks::is_set("CLIPCRAFT_PASTE_BLOCKED") {
            platform::force_paste_blocked();
            app.paste_blocked = true;
        }
        app.settings_section = crate::settings_ui::Section::from_name(
            crate::hooks::var("CLIPCRAFT_START_TAB")
                .as_deref()
                .and_then(|t| t.strip_prefix("settings:"))
                .unwrap_or(""),
        );
        {
            let s = store.lock_or_recover();
            app.selected = s.clips.first().map(|c| c.id);
            app.sel_folder = s.folders.first().map(|f| f.id);
            app.sel_snippet = s
                .folders
                .first()
                .and_then(|f| f.snippets.first())
                .map(|s| s.id);
            // For check pictures: start on the first item shown as code.
            if screenshot.is_some() && crate::hooks::is_set("CLIPCRAFT_SELECT_CODE") {
                if let Some(c) = s.clips.iter().find(|c| c.lang.is_some()) {
                    app.selected = Some(c.id);
                }
                if let Some(sn) = s
                    .folders
                    .iter()
                    .flat_map(|f| f.snippets.iter())
                    .find(|sn| sn.lang.is_some())
                {
                    app.sel_snippet = Some(sn.id);
                }
            }
            // Or on the first item of a kind: CLIPCRAFT_SELECT=text, image, temp, secret, color or link
            // (check pictures only: read with --screenshot alone).
            let kind = screenshot
                .as_ref()
                .and_then(|_| crate::hooks::var("CLIPCRAFT_SELECT"))
                .unwrap_or_default();
            let found = s.clips.iter().find(|c| match kind.as_str() {
                "text" => c.text().is_some() && c.sensitive.is_none() && c.lang.is_none(),
                "image" => c.is_image(),
                "temp" => c.expires_at.is_some(),
                "secret" => c.secret_id().is_some(),
                "color" => {
                    c.sensitive.is_none()
                        && c.text()
                            .is_some_and(|t| crate::detail::color_code(t).is_some())
                }
                "link" => c.sensitive.is_none() && c.text().is_some_and(crate::detail::is_link),
                _ => false,
            });
            if let Some(c) = found {
                app.selected = Some(c.id);
            }
        }
        // Check pictures only: CLIPCRAFT_OPEN_DIALOG=clear|reset|secret opens "Clear history",
        // "Restore factory settings" or "Save to Secrets" (for the selected item when it is text).
        if screenshot.is_some() {
            match crate::hooks::var("CLIPCRAFT_OPEN_DIALOG").as_deref() {
                Some("clear") => {
                    app.tab = Tab::History;
                    app.confirm_clear = true;
                }
                Some("reset") => {
                    app.reset_dialog = Some(crate::onboarding::ResetDialog {
                        level: crate::onboarding::ResetLevel::Settings,
                        confirm: String::new(),
                    });
                }
                // Slate P6: the settings and welcome dialogs.
                Some(d @ ("lower" | "old-items")) => {
                    app.tab = Tab::Settings;
                    app.open_lowering_demo(&ctx, d == "old-items");
                }
                Some("still-running") => app.close_hint = true,
                // With CLIPCRAFT_HISTORY=unreadable|newer, which offers it.
                Some("set-aside") => app.ask_set_history_aside(),
                Some("reset-everything") => {
                    app.reset_dialog = Some(crate::onboarding::ResetDialog {
                        level: crate::onboarding::ResetLevel::Everything,
                        confirm: String::new(),
                    });
                }
                Some("secret") => match app.selected {
                    Some(id)
                        if store
                            .lock_or_recover()
                            .clips
                            .iter()
                            .any(|c| c.id == id && c.text().is_some()) =>
                    {
                        app.save_clip_to_secrets(id);
                    }
                    _ => app.open_secret_dialog(None, "", ""),
                },
                _ => {}
            }
            // Slate P6: CLIPCRAFT_WELCOME_PAGE=1|2|3 and CLIPCRAFT_OPEN_POPOVER=type-shortcut.
            crate::onboarding::apply_welcome_hooks(&mut app, &ctx, crate::hooks::var);
            // Check pictures only: CLIPCRAFT_UPDATE=available|none|failed|noinfo|checking shows
            // that update-check state, with no network (#74).
            if let Some(st) = crate::hooks::var("CLIPCRAFT_UPDATE")
                .as_deref()
                .and_then(crate::update::demo_state)
            {
                app.updates = Arc::new(Mutex::new(st));
            }
        }

        if screenshot.is_none() {
            crate::update::spawn_scheduler(app.updates.clone(), store.clone(), ctx.clone());
            app.clipboard = arboard::Clipboard::new().ok();
            // Saves are written on their own thread, with the store unlocked (#126).
            crate::save::Saver::spawn(store.clone(), Some(ctx.clone()));
            crate::monitor::spawn(store, ctx.clone());
            match GlobalHotKeyManager::new() {
                Ok(manager) => {
                    app.hotkeys = Some(Hotkeys {
                        manager,
                        registered: Vec::new(),
                    });
                    app.apply_hotkeys();
                }
                Err(e) => {
                    app.hotkey_error = Some(crate::i18n::tf(
                        "Global shortcuts are unavailable here: {}",
                        &[&e],
                    ));
                }
            }
            let pending = app.pending_hotkeys.clone();
            let ctx2 = ctx.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed {
                    pending.lock_or_recover().push(e.id);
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
            let s = self.store.lock_or_recover();
            let mut st = s.settings.clone();
            for action in HotAction::ALL {
                wanted.push((
                    crate::i18n::t(action.label()).to_string(),
                    action.setting(&mut st).trim().to_string(),
                    HotTarget::Action(action),
                ));
            }
            for f in &s.folders {
                wanted.push((
                    f.name.clone(),
                    f.hotkey.trim().to_string(),
                    HotTarget::Folder(f.id),
                ));
                for sn in &f.snippets {
                    wanted.push((
                        sn.title.clone(),
                        sn.hotkey.trim().to_string(),
                        HotTarget::Snippet(sn.id),
                    ));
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
                    errors.push(crate::i18n::tf(
                        "{}: {} is already used by another shortcut",
                        &[&label, &platform::pretty_hotkey(&text)],
                    ));
                }
                Ok(h) => match hk.manager.register(h) {
                    Ok(()) => {
                        used.push(h.id());
                        hk.registered.push((h, target));
                    }
                    Err(e) => {
                        errors.push(format!("{label}: {} ({e})", platform::pretty_hotkey(&text)));
                    }
                },
                Err(e) => errors.push(format!("{label}: {e}")),
            }
        }
        self.hotkey_error = if errors.is_empty() {
            None
        } else {
            Some(errors.join("\n"))
        };
    }

    /// How many global shortcuts are registered right now.
    pub(crate) fn hotkey_count(&self) -> usize {
        self.hotkeys
            .as_ref()
            .map(|h| h.registered.len())
            .unwrap_or(0)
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
        if self.store.lock_or_recover().settings.confirm_clear {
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
            let mut s = self.store.lock_or_recover();
            s.clear(keep_pinned);
            s.settings.clear_system_clipboard
        };
        if wipe {
            if let Some(cb) = &mut self.clipboard {
                let _ = cb.clear();
            }
            self.store.lock_or_recover().last_seen = 0;
        }
    }

    /// Save (and clear first if "Clear history when ClipCraft quits" is on).
    pub(crate) fn before_quit(&mut self) {
        if self.screenshot.is_some() {
            return;
        }
        {
            let mut s = self.store.lock_or_recover();
            if s.settings.clear_on_quit {
                s.clear(true);
            }
        }
        // Written here, before returning (so before the app exits), with the store unlocked: a
        // save the save thread is writing finishes first, and one still waiting is skipped.
        // Nothing can be shown any more; the save has logged what failed.
        if let Err(e) = crate::save::save_now(&self.store) {
            eprintln!("quitting with unsaved changes: {e}");
        }
    }

    /// The clipboard couldn't be read or written (another app may be holding it).
    pub(crate) fn clipboard_error(&mut self, ctx: &egui::Context) {
        self.toast_error(
            ctx,
            crate::i18n::t("Couldn't reach the clipboard. Try again in a moment."),
            None,
        );
    }

    /// Delete a history item, whichever way it was asked for, and offer "Undo" for a few seconds.
    pub(crate) fn delete_clip(&mut self, ctx: &egui::Context, id: u64) {
        let taken = self.store.lock_or_recover().take_clip(id);
        self.reveal.remove(&id);
        if let Some(d) = taken {
            self.offer_undo(ctx, crate::undo::Deleted::Clip(d));
        }
    }

    /// Delete a snippet (after it was confirmed) and offer "Undo" for a few seconds.
    pub(crate) fn delete_snippet(&mut self, ctx: &egui::Context, id: u64) {
        let taken = self.store.lock_or_recover().take_snippet(id);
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
        let undo = crate::undo::Undo::new(
            deleted,
            ctx.input(|i| i.time),
            &self.store.lock_or_recover(),
        );
        self.undo = Some(undo);
        // The undo toast takes the place of whatever toast was showing.
        self.toast = None;
    }

    /// Is "Undo" still offered? Not after its 5 s, and never once the history was cleared.
    /// Check pictures only (CLIPCRAFT_TOAST): keep a success, info or error toast, or the
    /// "Deleted · Undo" toast of a real deletion of a sample item, on screen until the picture.
    fn demo_toasts(&mut self, ctx: &egui::Context) {
        let Some(which) = self.demo_toast.clone() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        for kind in which.split(',') {
            match kind {
                "undo" if self.undo.is_none() && self.frames > 2 => {
                    let id = self
                        .store
                        .lock_or_recover()
                        .clips
                        .iter()
                        .find(|c| !c.pinned)
                        .map(|c| c.id);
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
                        "info" => {
                            self.toast_info(ctx, crate::i18n::t("Paused: new copies aren't saved"));
                        }
                        _ => self.toast_error(
                            ctx,
                            crate::i18n::t("Couldn't reach the clipboard"),
                            Some("The operation couldn't be completed (os error 35)".into()),
                        ),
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
        self.undo
            .as_ref()
            .is_some_and(|u| self.undo_open_for(u, ctx))
    }

    fn undo_open_for(&self, u: &crate::undo::Undo, ctx: &egui::Context) -> bool {
        u.open(ctx.input(|i| i.time), &self.store.lock_or_recover())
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
                let ok = self.store.lock_or_recover().restore_clip(d);
                if ok {
                    self.selected = Some(id);
                    self.scroll_to_sel = true;
                }
                ok
            }
            crate::undo::Deleted::Snippet(d) => {
                let (id, folder, hotkey) = (d.id(), d.folder_id(), d.has_hotkey());
                let ok = self.store.lock_or_recover().restore_snippet(d);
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
    pub(crate) fn undo_keys(&mut self, ctx: &egui::Context) {
        if !self.undo_open(ctx) || self.recording.is_some() || self.dialog_open() {
            return;
        }
        let (search_focused, search) = match (&self.popup, self.tab) {
            (Some(pp), _) => (
                ctx.memory(|m| m.has_focus(crate::popup::popup_search_id())),
                pp.search.as_str(),
            ),
            (None, Tab::Snippets) => (
                ctx.memory(|m| m.has_focus(crate::snippets_ui::snippet_search_id())),
                self.snip_search.as_str(),
            ),
            (None, _) => (
                ctx.memory(|m| m.has_focus(history_search_id())),
                self.search.as_str(),
            ),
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
        let v = crate::store::read_secret_in(&self.store, id);
        match v {
            Ok(v) => {
                self.revealed_secret = Some((id, v));
                self.secret_shown_at = ctx.input(|i| i.time);
            }
            Err(e) => self.toast_error(
                ctx,
                crate::i18n::t("Couldn't read this secret from the system vault."),
                Some(e.to_string()),
            ),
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
        self.reveal
            .retain(|_, shown_at| !reveal_over(*shown_at, now));
        if self.revealed_secret.is_some() || !self.reveal.is_empty() {
            // Keep the countdown ring moving, and wake up to mask in time.
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    pub(crate) fn set_clipboard_text(&mut self, text: &str) -> bool {
        let Some(cb) = &mut self.clipboard else {
            return self.screenshot.is_some();
        };
        if cb.set_text(text.to_string()).is_ok() {
            self.store.lock_or_recover().last_seen = hash_text(text);
            true
        } else {
            false
        }
    }

    /// Put a history item back on the clipboard, and optionally paste it.
    pub(crate) fn use_clip(&mut self, ctx: &egui::Context, id: u64, paste: bool) {
        self.flash = Some((id, ctx.input(|i| i.time)));
        let (data, img) = {
            let mut s = self.store.lock_or_recover();
            let Some(c) = s.clips.iter().find(|c| c.id == id).cloned() else {
                return;
            };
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
                self.store.lock_or_recover().mark_used(id);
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
                    let back = cb
                        .get_image()
                        .ok()
                        .map(|b| hash_image(b.width, b.height, &b.bytes));
                    let mut s = self.store.lock_or_recover();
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
        let value = crate::store::use_secret_in(&self.store, id);
        match value {
            Ok(v) => {
                if self.set_clipboard_text(&v) {
                    let mut s = self.store.lock_or_recover();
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
            Err(e) => self.toast_error(
                ctx,
                crate::i18n::t("Couldn't read this secret from the system vault."),
                Some(e.to_string()),
            ),
        }
    }

    /// The one way every screen uses an item (see `How`).
    pub(crate) fn pick(&mut self, ctx: &egui::Context, item: Pick, how: How) {
        let paste = match how {
            How::Use => self.store.lock_or_recover().settings.auto_paste,
            How::CopyOnly => false,
            How::Paste => true,
        };
        match item {
            Pick::Clip(id) => self.use_clip(ctx, id, paste),
            Pick::Snippet(id) => self.use_snippet_id(ctx, id, paste),
            Pick::Secret(id) => self.use_secret(ctx, id, paste),
        }
        // From the pop-up (a row, a key or its detail panel): make sure it is out of the way
        // (pasting already stepped aside, so it lands in the app you were using), then put the
        // full window back behind the scenes.
        if self.popup.is_some() {
            if !paste {
                self.hide_window(ctx);
            }
            self.restore_full_layout(ctx);
        }
    }

    /// Use a snippet by id: text (with placeholders filled) or a picture.
    pub(crate) fn use_snippet_id(&mut self, ctx: &egui::Context, id: u64, paste: bool) {
        let (content, image) = {
            let mut s = self.store.lock_or_recover();
            let found = s
                .snippet(id)
                .map(|(_, sn)| (sn.content.clone(), sn.image.is_some()));
            let Some((content, is_image)) = found else {
                return;
            };
            for f in &mut s.folders {
                if let Some(sn) = f.snippets.iter_mut().find(|x| x.id == id) {
                    sn.uses += 1;
                }
            }
            s.dirty = true;
            let img = if is_image { s.image(id) } else { None };
            (
                content,
                img.map(|i| (is_image, i)).or(if is_image {
                    None
                } else {
                    Some((false, std::sync::Arc::new((0, 0, Vec::new()))))
                }),
            )
        };
        match image {
            Some((true, img)) => {
                let mut ok = self.screenshot.is_some();
                if let Some(cb) = &mut self.clipboard {
                    let data = arboard::ImageData {
                        width: img.0,
                        height: img.1,
                        bytes: std::borrow::Cow::Owned(img.2.clone()),
                    };
                    ok = cb.set_image(data).is_ok();
                    // Remember what is on the clipboard so it isn't recorded as a new copy.
                    if let Ok(back) = cb.get_image() {
                        self.store.lock_or_recover().last_seen =
                            hash_image(back.width, back.height, &back.bytes);
                    }
                }
                if ok {
                    self.after_use(ctx, paste);
                } else {
                    self.clipboard_error(ctx);
                }
            }
            Some((false, _)) => self.use_snippet(ctx, &content, paste),
            None => self.toast_error(
                ctx,
                crate::i18n::t("That picture is missing from ClipCraft's files."),
                None,
            ),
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
        let hide = self.store.lock_or_recover().settings.hide_after_use;
        if paste && self.screenshot.is_none() && !platform::can_paste() {
            // Without the system permission the key press would silently do nothing.
            if !self.asked_permission {
                self.asked_permission = true;
                platform::ask_paste_permission();
            }
            self.paste_blocked = true;
            self.toast_error(
                ctx,
                crate::i18n::tf(
                    "Copied. To paste for you, allow “{}” under Accessibility",
                    &[&platform::permission_app_name()],
                ),
                None,
            );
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
            ctx.load_texture(
                format!("app-icon-{path}"),
                img,
                egui::TextureOptions::LINEAR,
            )
        });
        self.app_icons.insert(path.to_string(), tex.clone());
        tex
    }

    pub(crate) fn texture_for(&mut self, ctx: &egui::Context, id: u64) -> Option<TextureHandle> {
        if let Some(t) = self.textures.get(&id) {
            return Some(t.clone());
        }
        let img = self.store.lock_or_recover().image(id)?;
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
        let hide_dock = self.store.lock_or_recover().settings.hide_dock_in_tray;
        platform::hide(ctx, self.tray.is_some(), self.tray.is_some() && hide_dock);
    }

    /// The newer version to point at (this session's check, or the one remembered in settings).
    pub(crate) fn update_available(&self) -> Option<crate::update::Release> {
        let known = self.store.lock_or_recover().settings.update_known.clone();
        self.updates
            .lock_or_recover()
            .available(known.as_ref())
            .cloned()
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
            match crate::tray::Tray::new(self.store.lock_or_recover().settings.tray_icon_style) {
                Ok(t) => {
                    self.tray = Some(t);
                    self.tray_error = None;
                }
                Err(e) => {
                    eprintln!("tray icon error: {e}");
                    self.tray_error = Some(crate::i18n::tf(
                        "The tray icon couldn't be created: {}",
                        &[&e.to_string()],
                    ));
                }
            }
        }
    }

    /// Create or remove the tray icon to match settings, refresh its menu and act on its clicks.
    fn handle_tray(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() {
            return;
        }
        let want = self.store.lock_or_recover().settings.show_tray;
        if want {
            self.ensure_tray();
        } else if self.tray.is_some() {
            self.tray = None;
            platform::show(ctx);
        }
        let newer = self.update_available().map(|r| r.version);
        if let Some(t) = &mut self.tray {
            t.refresh(&mut self.store.lock_or_recover(), newer.as_deref());
        }

        let ids: Vec<String> = std::mem::take(&mut *self.pending_tray.lock_or_recover());
        for id in ids {
            let Some(action) = crate::tray::parse(&id) else {
                continue;
            };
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
                    let mut s = self.store.lock_or_recover();
                    s.ignore_next = !s.ignore_next;
                }
                Action::TogglePause => {
                    let mut s = self.store.lock_or_recover();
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
        let ids: Vec<u32> = std::mem::take(&mut *self.pending_hotkeys.lock_or_recover());
        if ids.is_empty() || self.recording.is_some() {
            return;
        }
        for id in ids {
            let target = self.hotkeys.as_ref().and_then(|h| {
                h.registered
                    .iter()
                    .find(|(k, _)| k.id() == id)
                    .map(|(_, a)| *a)
            });
            let action = match target {
                Some(HotTarget::Action(a)) => Some(a),
                Some(HotTarget::Folder(fid)) => {
                    // A folder's own shortcut opens the same thing the general snippets shortcut
                    // does ("Shortcut opens" in Settings), just on that folder.
                    if self.store.lock_or_recover().settings.open_mode == store::OpenMode::Popup {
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
            let popup_mode =
                self.store.lock_or_recover().settings.open_mode == store::OpenMode::Popup;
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
            let s = self.store.lock_or_recover();
            (s.settings.theme, s.settings.color_theme)
        };
        let x11 = crate::platform::x11_session();
        let (theme, color) = look;
        if self.applied_theme.map(|k| (k.theme, k.color)) != Some(look) {
            ctx.set_theme(crate::settings_ui::egui_theme(theme, color));
        }
        // On X11 the System card pins the base egui resolved, so a later change of the system's
        // theme (once egui hears of it) changes the key and the title bar follows (spec §5.2).
        let key =
            crate::settings_ui::title_bar_key(theme, color, x11, ctx.theme() == egui::Theme::Dark);
        if self.applied_theme != Some(key) {
            // The native title bar follows the card: System hands it back to the system (so
            // macOS keeps following the system's appearance), the others pin their base.
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(
                crate::settings_ui::title_bar_theme(
                    theme,
                    color,
                    x11,
                    ctx.theme() == egui::Theme::Dark,
                ),
            ));
            self.applied_theme = Some(key);
        }

        // Keep watching in the background when the window is closed, like a menu-bar helper.
        if ctx.input(|i| i.viewport().close_requested())
            && self.store.lock_or_recover().settings.close_to_tray
            && !self.quitting
            && self.screenshot.is_none()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            let first = self.popup.is_none() && {
                let mut s = self.store.lock_or_recover();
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
            // Written by the save thread; a failure is kept in `save_error` and shown below
            // (the thread wakes the window when it is done).
            self.store.lock_or_recover().save_in_background(now_secs());
        }
        if self.screenshot.is_none() {
            self.note_save_error(ctx);
        }

        self.expire_reveals(ctx);

        // Countdown labels for private items need a tick every second.
        let has_expiring = self
            .store
            .lock_or_recover()
            .clips
            .iter()
            .any(|c| c.expires_at.is_some());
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
        // Once, when the window is first drawn (not while it starts hidden in the tray).
        if std::mem::take(&mut self.unreadable_note) {
            let note = {
                let s = self.store.lock_or_recover();
                unreadable_note(&s.unreadable, s.newer_history.as_deref())
            };
            if let Some((msg, detail)) = note {
                self.toast_error(&ctx, msg, Some(detail));
            }
        }
        // Check pictures only: CLIPCRAFT_TAB=n presses Tab n times (from frame 60, every other
        // frame), to show the keyboard focus ring (#41); CLIPCRAFT_TAB=-n presses Shift+Tab n
        // times (from the search field that has the focus at start, back into the sidebar).
        if self.screenshot.is_some() && self.frames >= 60 && self.frames.is_multiple_of(2) {
            let presses = crate::hooks::var("CLIPCRAFT_TAB")
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(0);
            if (self.frames - 60) / 2 < presses.unsigned_abs() {
                let dir = if presses < 0 {
                    egui::FocusDirection::Previous
                } else {
                    egui::FocusDirection::Next
                };
                ctx.memory_mut(|m| m.move_focus(dir));
            }
        }
        let (reduce, mode, prefs, emoji, scale) = {
            let s = self.store.lock_or_recover();
            let st = &s.settings;
            let prefs = crate::theme::Prefs {
                color: st.color_theme,
                accent: st.accent,
                glow: st.glow,
                glass: st.glass,
                backdrop: st.backdrop,
                density: st.density,
            };
            (
                st.reduce_motion || self.screenshot.is_some(),
                st.search_mode,
                prefs,
                st.emoji_icons,
                st.ui_scale,
            )
        };
        self.search_mode = mode;
        if !crate::hooks::is_set("CLIPCRAFT_LANG") {
            crate::i18n::set_language(self.store.lock_or_recover().settings.language);
        }
        // Appearance: hand the choices to the drawing code; restyle egui when the colour theme or
        // the accent changes.
        crate::theme::set_prefs(&ctx, prefs);
        {
            let s = self.store.lock_or_recover();
            crate::theme::set_hint_prefs(
                &ctx,
                s.settings.shortcut_badges,
                s.settings.shortcut_card,
            );
        }
        crate::icons::set_use_emoji(&ctx, emoji);
        if self.applied_look != Some((prefs.color, prefs.accent)) {
            self.applied_look = Some((prefs.color, prefs.accent));
            crate::theme::apply_style(&ctx);
        }
        let scale = scale.clamp(0.8, 1.4);
        if (ctx.zoom_factor() - scale).abs() > 0.001 {
            ctx.set_zoom_factor(scale);
        } else if self.popup.is_none() {
            // The minimum is given in points, which the zoom makes bigger: "Larger" keeps the
            // same room for the layout instead of squeezing it (sent once the zoom applies),
            // as far as the screen allows (#64). Sent again when the window changes monitor,
            // and when the pop-up (whose own minimum is smaller) hands the window back.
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
            self.toast_column = None;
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
        self.toast_column = None;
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
        self.set_aside_dialog(&ctx);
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
        let q = self.search_cache.get(query, self.search_mode);
        let m = |hay: &str| q.matches(hay);
        let ql = query.to_lowercase();
        match (&c.data, c.sensitive) {
            // Private items can only be found by their kind, never by their content.
            (ClipData::Text(_), Some(k)) => m(k.label()),
            (ClipData::Text(t), None) => {
                m(t) || c
                    .lang
                    .is_some_and(|l| l.name().to_lowercase() == ql || l.tag() == ql || ql == "code")
            }
            (ClipData::Image { .. }, _) => {
                c.display_name().is_some_and(|n| m(&n))
                    || "image picture screenshot".contains(ql.as_str())
            }
            // Secrets are found by their name, never by their value.
            (ClipData::Secret { secret_id }, _) => {
                self.secret_names.get(secret_id).is_some_and(|n| m(n))
                    || "secret".contains(ql.as_str())
            }
        }
    }

    /// Choosing an item while holding a modifier key (Settings → Advanced). Returns true if handled.
    fn modified_use(&mut self, ctx: &egui::Context, id: u64, alt: bool, shift: bool) -> bool {
        let (alt_on, shift_on) = {
            let s = self.store.lock_or_recover();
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
        if self.recording.is_some()
            || self.confirm_clear
            || self.secret_dialog.is_some()
            || self.app_picker.is_some()
        {
            return ListKeys::default();
        }
        let (id, search) = match self.tab {
            Tab::Snippets => (
                Some(crate::snippets_ui::snippet_search_id()),
                self.snip_search.as_str(),
            ),
            Tab::Secrets => (
                Some(crate::secrets_ui::secret_search_id()),
                self.secret_search.as_str(),
            ),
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
        let (left, right, up, down, pause, clear, settings, ctrl_tab_back, ctrl_tab) = ctx
            .input_mut(|i| {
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
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q)) && self.screenshot.is_none()
        {
            self.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let mut jump = None;
        for (n, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
            .iter()
            .enumerate()
        {
            if ctx.input_mut(|i| i.consume_key(am, *key)) {
                jump = Some(n);
            }
        }
        if let Some(tab) = crate::shell::tab_after_keys(
            self.tab,
            jump,
            left || ctrl_tab_back,
            right || ctrl_tab,
            settings,
        ) {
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

    fn history_keys(&mut self, ctx: &egui::Context) {
        let mut use_sel = None;
        // Code: ⇧⌘F formats (taken before ⌘F, which would also match), ⌘E code on / off.
        let (k_format, k_code) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::SHIFT | Modifiers::COMMAND, Key::F),
                i.consume_key(Modifiers::COMMAND, Key::E),
            )
        });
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
            let secret = self
                .store
                .lock_or_recover()
                .clips
                .iter()
                .find(|c| c.id == id)
                .and_then(super::store::Clip::secret_id);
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
            if k_open && let Some(sid) = secret {
                self.tab = Tab::Secrets;
                self.sel_secret = Some(sid);
            }
            if k_copy {
                self.pick(ctx, Pick::Clip(id), How::CopyOnly);
            }
        }
        // Advanced: hold Alt/Option to delete, Shift to paste and delete.
        let (alt_enter, shift_enter) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::ALT, Key::Enter),
                i.consume_key(Modifiers::SHIFT, Key::Enter),
            )
        });
        if let Some(id) = self.selected
            && (alt_enter || shift_enter)
            && self.modified_use(ctx, id, alt_enter, shift_enter)
        {
            return;
        }
        if up || down {
            self.scroll_to_sel = true;
            if ctx.memory(|m| m.has_focus(history_search_id())) {
                crate::keys::keep_focus(ctx); // typing goes on in the search box
            }
        }
        let pos = self
            .selected
            .and_then(|s| self.visible.iter().position(|v| *v == s));
        if down && !self.visible.is_empty() {
            let p = pos
                .map(|p| (p + 1).min(self.visible.len() - 1))
                .unwrap_or(0);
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
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        for (n, k) in digits.iter().enumerate() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, *k)) {
                use_sel = self.visible.get(n).copied();
            }
        }
        if let Some(id) = use_sel {
            self.pick(ctx, Pick::Clip(id), How::Use);
        }
        if del && let Some(id) = self.selected {
            let next = pos.and_then(|p| {
                self.visible
                    .get(p + 1)
                    .or_else(|| p.checked_sub(1).and_then(|q| self.visible.get(q)))
                    .copied()
            });
            self.delete_clip(ctx, id);
            self.selected = next;
        }
        if pin && let Some(id) = self.selected {
            self.toggle_pin(id);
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
        let (clips, settings, paused) = {
            let s = self.store.lock_or_recover();
            self.secret_names = s.secrets.iter().map(|x| (x.id, x.name.clone())).collect();
            (
                s.ordered().into_iter().cloned().collect::<Vec<Clip>>(),
                s.settings.clone(),
                s.paused,
            )
        };
        if let Some(sel) = self.selected
            && !clips.iter().any(|c| c.id == sel)
        {
            self.selected = None;
        }
        // What the list shows, pinned items first (as `visible`, which the keys walk).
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

        // The detail panel's place first (panels go before the list), its content after the
        // list, so Tab goes sidebar → search → rows → detail actions (spec §7.1, `12-02`). It is
        // hidden while the list is empty (spec §4.15).
        let detail = (!shown.is_empty()).then(|| crate::detail::reserve(ui, "preview"));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 16,
                        right: 16,
                        top: 16,
                        bottom: 0,
                    }),
            )
            .show(ui, |ui| {
                // Toasts sit at the bottom centre of this column (spec §4.13).
                self.toast_column = Some(ui.max_rect());
                // Search (and in the narrow layout the filter button beside it: the sidebar's
                // filters are in the rail's way). The row is split by hand, the field first, so
                // Tab reaches it before the button, and the field can never widen the column.
                // With nothing copied yet there is nothing to search: one centred message only
                // (`01-09`).
                if clips.is_empty() {
                    self.history_banner(ui, ctx, paused);
                    self.history_empty(ui, true, "", &settings.hotkey_history);
                    return;
                }
                let filter_w = if self.rail {
                    self.filter_button_width(ui)
                } else {
                    0.0
                };
                let row = egui::Rect::from_min_size(
                    ui.cursor().min,
                    vec2(ui.available_width(), crate::theme::tok::CONTROL_H),
                );
                let field_w = row.width() - if filter_w > 0.0 { filter_w + 8.0 } else { 0.0 };
                let field_rect = egui::Rect::from_min_size(row.min, vec2(field_w, row.height()));
                let changed = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(field_rect), |ui| {
                        self.history_search(ui, field_w)
                    })
                    .inner;
                if changed {
                    self.selected = None;
                    // The list above was filtered with the text from before this key.
                    ctx.request_repaint();
                }
                if filter_w > 0.0 {
                    let r = egui::Rect::from_min_size(
                        egui::pos2(row.right() - filter_w, row.top()),
                        vec2(filter_w, row.height()),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(r)
                            .layout(Layout::left_to_right(Align::Center)),
                        |ui| self.filter_button(ui, filter_w),
                    );
                }
                ui.advance_cursor_after_rect(row);
                ui.add_space(8.0);
                self.history_banner(ui, ctx, paused);

                if shown.is_empty() {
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
                    .map(|r| list_row_height(*r, false, density))
                    .collect();
                let reveal = if std::mem::take(&mut self.scroll_to_sel) {
                    self.selected.and_then(|sel| {
                        rows.iter()
                            .position(|r| matches!(r, ListRow::Item { id, .. } if *id == sel))
                    })
                } else {
                    None
                };
                virtual_list(ui, "history-list", &heights, reveal, |ui, i| {
                    match rows[i] {
                        // One section: no header (spec §4.4).
                        ListRow::Pinned(_) => {
                            crate::widgets::section_header(ui, "Pinned");
                        }
                        ListRow::Recent(_) => {
                            ui.add_space(RECENT_SPACE);
                            crate::widgets::section_header(ui, "Recent");
                        }
                        ListRow::Item { id, num } => {
                            let Some(c) = ordered.get(num - 1).copied().filter(|c| c.id == id)
                            else {
                                return;
                            };
                            if let Some(a) = self.row(ui, ctx, c, num, &settings) {
                                clicked = Some(a);
                            }
                        }
                    }
                });
                if let Some((id, how)) = clicked {
                    self.selected = Some(id);
                    let m = ctx.input(|i| i.modifiers);
                    // Alt-click deletes and Shift-double-click pastes and deletes (when on);
                    // the right-click menu does just what it says.
                    let use_it = how == Some(How::Use);
                    if ((m.alt && how.is_none()) || (m.shift && use_it))
                        && self.modified_use(ctx, id, m.alt && how.is_none(), m.shift && use_it)
                    {
                        return;
                    }
                    if let Some(how) = click_how(how, m) {
                        self.pick(ctx, Pick::Clip(id), how);
                    }
                }
            });

        if let Some(rect) = detail {
            let sel = self
                .selected
                .and_then(|id| clips.iter().find(|c| c.id == id).cloned());
            crate::detail::contents(ui, rect, "preview", |ui| match sel {
                Some(c) => self.history_detail(ui, ctx, &c, &settings),
                None => {
                    let pal = crate::theme::pal(ctx);
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(crate::i18n::t("Pick an item to see it here."))
                                .color(pal.text_tertiary),
                        )
                    });
                }
            });
        }
    }

    /// The History search field (spec §4.5): a search icon, "Search history", the quiet "⌘F" while
    /// it is empty and a ✕ that empties it while it has text. Returns whether the text changed.
    fn history_search(&mut self, ui: &mut egui::Ui, width: f32) -> bool {
        use crate::theme::{self as th, Step, Weight, tok};
        let pal = th::pal(ui.ctx());
        let id = history_search_id();
        let key = th::sc("⌘", "F");
        let caption = th::font_at(ui.ctx(), Step::Caption, Weight::Regular);
        let mut cleared = false;
        let inner = crate::widgets::field_frame(&pal, false).show(ui, |ui| {
            ui.set_width(width - 16.0);
            ui.set_height(tok::CONTROL_H);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                crate::icons::show(ui, crate::icons::Icon::Search, 16.0, pal.text_tertiary);
                let trail = if self.search.is_empty() {
                    ui.painter()
                        .layout_no_wrap(key.clone(), caption.clone(), pal.text_tertiary)
                        .size()
                        .x
                        + 8.0
                } else {
                    24.0 + 8.0
                };
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .min_size(vec2(0.0, tok::CONTROL_H))
                        .align(egui::Align2::LEFT_CENTER)
                        .hint_text(crate::i18n::t("Search history"))
                        .desired_width((ui.available_width() - trail).max(40.0))
                        .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular)),
                );
                if self.search.is_empty() {
                    ui.label(
                        RichText::new(&key)
                            .font(caption.clone())
                            .color(pal.text_tertiary),
                    );
                } else {
                    // The end of the field is for the field itself: ✕ empties it.
                    let (rect, x) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                    let x = x
                        .on_hover_text(crate::i18n::t("Clear search"))
                        .named(crate::i18n::t("Clear search"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if x.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(tok::R_BADGE), pal.hover);
                    }
                    crate::icons::paint_at(
                        ui.painter(),
                        crate::icons::Icon::Close,
                        rect.center(),
                        14.0,
                        pal.text_secondary,
                    );
                    th::focus_ring(ui.painter(), &x, rect, tok::R_BADGE);
                    cleared = x.clicked();
                }
                r
            })
            .inner
        });
        let r = inner.inner;
        th::paint_hint(ui.ctx(), inner.response.rect, &key);
        if th::shows_focus(&r) {
            th::paint_focus_ring(ui.painter(), inner.response.rect, th::control_radius());
        }
        if self.focus_search {
            r.request_focus();
            self.focus_search = false;
        }
        if cleared {
            self.search.clear();
            r.request_focus();
        }
        r.changed() || cleared
    }

    /// At most one banner under the search field (spec §4.14), the most pressing first: the
    /// history can't be saved (history.db unreadable or from a newer ClipCraft, with "Start
    /// fresh…"), pasting blocked by macOS (with "Fix…", which opens the steps and both buttons
    /// in place), saving paused (Resume), global shortcuts unavailable, the tray icon couldn't
    /// be created.
    fn history_banner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, paused: bool) {
        use crate::icons::Icon;
        use crate::widgets::{BannerKind, banner};
        let t = crate::i18n::t;
        let stuck = {
            let s = self.store.lock_or_recover();
            s.history_can_be_set_aside()
                .then_some(s.newer_history.is_some())
        };
        let shown = if let Some(newer) = stuck {
            let text = if newer {
                t("From a newer ClipCraft.")
            } else {
                t("Couldn't read the history.")
            };
            if banner(
                ui,
                BannerKind::Danger,
                Icon::Warning,
                text,
                Some("Start fresh…"),
                None,
            )
            .action
            {
                self.ask_set_history_aside();
            }
            true
        } else if self.paste_blocked && !platform::can_paste() {
            let text = t("macOS is blocking paste. Items are copied; press ⌘V yourself.");
            // Check pictures only: CLIPCRAFT_PASTE_BLOCKED=open shows the banner opened by "Fix…".
            if self.screenshot.is_some()
                && self.frames < 2
                && crate::hooks::var("CLIPCRAFT_PASTE_BLOCKED").as_deref() == Some("open")
            {
                ui.data_mut(|d| d.insert_temp(ui.scope_id().with(("banner", text)), true));
            }
            let mut steps = |ui: &mut egui::Ui| crate::views::paste_permission_row(ui);
            banner(
                ui,
                BannerKind::Warning,
                Icon::Warning,
                text,
                Some("Fix…"),
                Some(&mut steps),
            );
            true
        } else if paused {
            if banner(
                ui,
                BannerKind::Warning,
                Icon::Pause,
                t("Paused. New copies aren't saved."),
                Some("Resume"),
                None,
            )
            .action
            {
                self.toggle_saving(ctx, true);
            }
            true
        } else if let Some(e) = self.hotkey_error.clone() {
            // No shortcut works at all, or some could not be set: the first problem, and where
            // to fix it.
            let text = if self.hotkeys.is_none() {
                t("Global shortcuts are unavailable").to_string()
            } else {
                e.lines().next().unwrap_or_default().to_string()
            };
            if banner(
                ui,
                BannerKind::Warning,
                Icon::Keyboard,
                &text,
                Some("Fix…"),
                None,
            )
            .action
            {
                self.tab = Tab::Settings;
                self.settings_section = crate::settings_ui::Section::Shortcuts;
            }
            true
        } else if let Some(e) = self.tray_error.clone() {
            if banner(
                ui,
                BannerKind::Warning,
                Icon::Menubar,
                &e,
                Some("Fix…"),
                None,
            )
            .action
            {
                self.tab = Tab::Settings;
                self.settings_section = crate::settings_ui::Section::Menu;
            }
            true
        } else {
            false
        };
        if shown {
            ui.add_space(8.0);
        }
    }

    /// The History list with nothing to show (spec §4.15, `01-08`, `01-09`): one centred
    /// message with one action, and no detail panel.
    fn history_empty(
        &mut self,
        ui: &mut egui::Ui,
        nothing_copied: bool,
        query: &str,
        hotkey: &str,
    ) {
        use crate::i18n::{t, tf};
        use crate::icons::Icon;
        use crate::widgets::{Kind, button, empty_state};
        ui.add_space(((ui.available_height() - 180.0) / 2.0).max(24.0));
        if nothing_copied {
            let helper = if hotkey.is_empty() {
                t("Copy anything. Then open ClipCraft to get it back.")
            } else {
                // The shortcut itself is drawn as keycaps just below.
                t("Copy anything. Then press this shortcut in any app to get it back:")
            };
            empty_state(ui, Icon::History, t("Nothing copied yet"), helper, |ui| {
                if !hotkey.is_empty() {
                    let keys = crate::views::hotkey_keys(hotkey);
                    crate::widgets::chord(ui, &keys.iter().map(String::as_str).collect::<Vec<_>>());
                }
            });
            return;
        }
        let kind = (self.filter != Filter::All).then(|| t(self.filter.label()));
        let text = match (query.is_empty(), kind) {
            (false, Some(k)) => tf("Nothing matches “{}” in {}", &[&query, &k]),
            (false, None) => tf("Nothing matches “{}”", &[&query]),
            (true, Some(k)) => tf("Nothing in {}", &[&k]),
            (true, None) => t("Nothing here").to_string(),
        };
        let (mut clear, mut all) = (false, false);
        empty_state(ui, Icon::Search, t("No matches"), &text, |ui| {
            // One action: leave the filter, or else empty the search.
            if self.filter != Filter::All {
                all = button(ui, Kind::Secondary, "Show all").clicked();
            } else if !query.is_empty() {
                clear = button(ui, Kind::Secondary, "Clear search").clicked();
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

    /// One History row (`widgets::list_row`, spec §4.3), with a picture's thumbnail or a colour's
    /// swatch in its tile, the copy flash, and the pin and bin buttons while the pointer or Tab is
    /// on it. Returns the id and how to use it when clicked (None: just select it).
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        c: &Clip,
        num: usize,
        st: &store::Settings,
    ) -> Option<(u64, Option<How>)> {
        use crate::detail::Tile;
        use crate::icons::Icon;
        use crate::theme::{self as th, alpha};
        use crate::widgets::{RowSpec, TileKind};
        let pal = th::pal(ctx);
        let id = egui::Id::unique(("row", c.id));
        // (`virtual_list` scrolls the selected row into view, drawn or not.)
        let selected = self.selected == Some(c.id);
        let h = item_height(c.is_image(), th::density(ctx));
        let rect = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
        // The whole row counts, also while the pointer is on its pin or bin button; from the
        // keyboard (Tab) they show while the row or one of them has the focus (#41).
        let row_id = ui.next_auto_id();
        let over = ui.rect_contains_pointer(rect) && ctx.dragged_id().is_none();
        let keyboard = ctx.memory(|m| {
            [row_id, id.with("pin"), id.with("bin")]
                .iter()
                .any(|i| m.has_focus(*i))
        });
        let buttons = over || keyboard;

        let revealed = self.reveal.contains_key(&c.id);
        let title = crate::views::list_title(c, st, revealed, &self.secret_names);
        let spoken = crate::views::spoken_title(c, st, revealed, &self.secret_names);
        let tile = match &c.data {
            ClipData::Image { .. } => Tile::Icon(Icon::Image, TileKind::Neutral),
            ClipData::Secret { .. } => Tile::Icon(Icon::Lock, TileKind::Secret),
            ClipData::Text(_) => crate::detail::text_tile(c),
        };
        let (icon, tile_kind) = match tile {
            Tile::Icon(i, k) => (i, k),
            _ => (Icon::Palette, TileKind::Neutral),
        };
        let time = match c.expires_at {
            Some(exp) => crate::views::time_left(exp.saturating_sub(now_secs())),
            None => crate::views::short_ago(c.created),
        };
        let badge = match (c.lang, c.sensitive) {
            (Some(lang), None) => Some(lang.tag()),
            _ => None,
        };
        let spec = RowSpec {
            index: st.show_numbers.then_some(num),
            icon,
            tile: tile_kind,
            title: &title,
            // Secrets: the name, then dots. The value is never shown in the list.
            masked: c.secret_id().is_some(),
            badge,
            // The pin and time slots make room for the row's buttons.
            pinned: c.pinned && !buttons,
            time: (!buttons).then_some(time.as_str()),
            temporary: c.expires_at.is_some(),
            selected,
        };
        let resp = crate::widgets::list_row_named(ui, &spec, &spoken);
        ui.add_space(ROW_GAP);
        let rect = resp.rect;
        let painter = ui.painter_at(rect);
        let tile_rect = crate::widgets::row_tile_rect(rect);
        if c.is_image() {
            if let Some(tex) = self.texture_for(ctx, c.id) {
                crate::detail::paint_tile(&painter, tile_rect, &Tile::Picture(&tex));
            }
        } else if let Tile::Swatch(col) = tile {
            crate::detail::paint_tile(&painter, tile_rect, &Tile::Swatch(col));
        }
        if num <= 9 {
            th::paint_hint_in(
                ui,
                rect.shrink2(vec2(4.0, 6.0)),
                &th::sc("⌘", &num.to_string()),
            );
        }
        // Copy flash: the row lights up and settles.
        if let Some((fid, t0)) = self.flash {
            let k = (ctx.input(|i| i.time) - t0) as f32 / 0.35;
            if fid == c.id && k < 1.0 {
                painter.rect_filled(
                    rect,
                    CornerRadius::same(th::control_radius()),
                    alpha(pal.accent_fill, (60.0 * (1.0 - k)) as u8),
                );
                ctx.request_repaint();
            }
        }

        // Pin and bin: real buttons (#35) at the trailing end, over the pin and time slots.
        let mut delete = false;
        if buttons {
            let cy = rect.center().y;
            let rx = rect.right() - 4.0;
            let tip = if c.secret_id().is_some() {
                crate::i18n::t("Remove from history")
            } else {
                crate::i18n::t("Delete")
            };
            let pin_tip = if c.pinned {
                crate::i18n::t("Unpin")
            } else {
                crate::i18n::t("Pin")
            };
            let pin_color = if c.pinned {
                pal.accent_text
            } else {
                pal.text_tertiary
            };
            // Made in reading order (the pin, then the bin) so Tab goes row → pin → bin.
            let pin_right = rx - 28.0;
            let (pr, _) = row_icon_button(
                ui,
                &painter,
                id.with("pin"),
                pin_right,
                cy,
                Icon::Pin,
                pin_color,
                pal.text_primary,
                pin_tip,
            );
            if pr.on_hover_text(pin_tip).clicked() {
                self.toggle_pin(c.id);
            }
            let (dr, _) = row_icon_button(
                ui,
                &painter,
                id.with("bin"),
                rx,
                cy,
                Icon::Trash,
                pal.text_tertiary,
                pal.danger,
                tip,
            );
            if dr.on_hover_text(tip).clicked() {
                delete = true;
            }
        }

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
            crate::widgets::menu_separator(ui);
            if crate::widgets::menu_item(
                ui,
                Some(Icon::Pin),
                if c.pinned { "Unpin" } else { "Pin" },
                None,
                crate::widgets::MenuFlags::default(),
            )
            .clicked()
            {
                self.toggle_pin(c.id);
                ui.close();
            }
            if crate::widgets::menu_item(
                ui,
                Some(Icon::Trash),
                "Delete",
                None,
                crate::widgets::MenuFlags {
                    danger: true,
                    ..Default::default()
                },
            )
            .clicked()
            {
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
            self.selected = pos.and_then(|p| {
                self.visible
                    .get(p + 1)
                    .or_else(|| p.checked_sub(1).and_then(|q| self.visible.get(q)))
                    .copied()
            });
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
        let mut s = self.store.lock_or_recover();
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
            let s = self.store.lock_or_recover();
            s.clips.iter().find(|c| c.id == id).and_then(|c| {
                c.text().map(|t| {
                    let name = match c.sensitive {
                        Some(k) => crate::i18n::t(k.label()).to_string(),
                        None => t
                            .trim()
                            .lines()
                            .next()
                            .unwrap_or("")
                            .chars()
                            .take(24)
                            .collect(),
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
    pub(crate) fn add_clip_to_folder(
        &mut self,
        ctx: &egui::Context,
        clip_id: u64,
        folder: Option<u64>,
    ) {
        let added = {
            let mut s = self.store.lock_or_recover();
            s.add_snippet_from_clip(clip_id, folder)
                .and_then(|sid| s.snippet(sid).map(|(f, _)| (sid, f.id, f.name.clone())))
        };
        match added {
            Some((sid, fid, name)) => {
                self.sel_folder = Some(fid);
                self.snip_all = false;
                self.sel_snippet = Some(sid);
                self.toast(ctx, crate::i18n::tf("Added to “{}”", &[&name]));
            }
            None => self.toast_error(
                ctx,
                crate::i18n::t("This item can't be a snippet: only text and pictures can."),
                None,
            ),
        }
    }

    /// Show a text item as code (in the default or guessed language), or back as plain text.
    pub(crate) fn toggle_code(&mut self, ctx: &egui::Context, id: u64) {
        let found = {
            let s = self.store.lock_or_recover();
            s.clips
                .iter()
                .find(|c| c.id == id && c.sensitive.is_none())
                .and_then(|c| c.text().map(|t| (c.lang, s.code_lang_for(t))))
        };
        match found {
            Some((Some(_), _)) => self.set_clip_lang(ctx, id, None),
            Some((None, Some(lang))) => self.set_clip_lang(ctx, id, Some(lang)),
            Some((None, None)) => self.toast_info(
                ctx,
                crate::i18n::t("Couldn't tell the language — choose one in “Show as code”"),
            ),
            None => {}
        }
    }

    /// Show a text item as code in `lang` (None: plain text again).
    pub(crate) fn set_clip_lang(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        lang: Option<crate::code::Lang>,
    ) {
        self.store.lock_or_recover().set_clip_lang(id, lang);
        match lang {
            Some(l) => self.toast(ctx, crate::i18n::tf("Shown as {} code", &[&l.name()])),
            None => self.toast_info(ctx, crate::i18n::t("Shown as plain text")),
        }
    }

    /// Guess the language of a text item and show it as code.
    pub(crate) fn detect_clip_lang(&mut self, ctx: &egui::Context, id: u64) {
        let guess = self
            .store
            .lock_or_recover()
            .clips
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.text().and_then(crate::code::detect));
        match guess {
            Some(l) => self.set_clip_lang(ctx, id, Some(l)),
            None => self.toast_info(
                ctx,
                crate::i18n::t("Couldn't tell the language — choose one in “Show as code”"),
            ),
        }
    }

    /// Run the standard formatter on a code item.
    pub(crate) fn format_clip(&mut self, ctx: &egui::Context, id: u64) {
        let (is_code, result) = {
            let mut s = self.store.lock_or_recover();
            let is_code = s.clips.iter().any(|c| c.id == id && c.lang.is_some());
            (is_code, s.format_clip(id))
        };
        match (is_code, result) {
            (false, _) => self.toast_info(
                ctx,
                crate::i18n::t("Turn it into code first (Show as code)"),
            ),
            (_, Ok(true)) => self.toast(ctx, crate::i18n::t("Formatted")),
            (_, Ok(false)) => self.toast_info(ctx, crate::i18n::t("Already tidy")),
            (_, Err(e)) => self.toast_error(
                ctx,
                crate::i18n::t("Couldn't format it: the code may have a mistake."),
                Some(e.to_string()),
            ),
        }
    }

    pub(crate) fn toggle_pin(&mut self, id: u64) {
        let mut s = self.store.lock_or_recover();
        if let Some(c) = s.clips.iter_mut().find(|c| c.id == id) {
            c.pinned = !c.pinned;
            if c.pinned {
                c.expires_at = None; // pinned items stay (private ones still never go to disk)
            }
        }
        s.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_rows_finds_the_rows_in_a_band() {
        // Rows 10 high: 0..10, 10..20, 20..30, 30..40.
        let tops = [0.0, 10.0, 20.0, 30.0, 40.0];
        assert_eq!(visible_rows(&tops, 0.0, 15.0), 0..2);
        assert_eq!(
            visible_rows(&tops, 10.0, 20.0),
            1..2,
            "touching edges are not in view"
        );
        assert_eq!(visible_rows(&tops, 12.0, 35.0), 1..4);
        assert_eq!(
            visible_rows(&tops, 50.0, 60.0),
            4..4,
            "past the end: nothing"
        );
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
            .map(|r| {
                list_row_height(
                    *r,
                    matches!(r, ListRow::Item { num, .. } if num % 7 == 0),
                    1.0,
                )
            })
            .collect();
        (rows, heights)
    }

    /// One frame of `virtual_list` in a 900x600 window; returns the rows drawn.
    fn list_frame(
        ctx: &egui::Context,
        heights: &[f32],
        reveal: Option<usize>,
        drawn: &mut Vec<usize>,
    ) -> std::ops::Range<usize> {
        // Time moves on a second a frame, so scrolling (animated) has settled by the next one.
        let time = ctx.input(|i| i.time) + 1.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(900.0, 600.0),
            )),
            time: Some(time),
            ..Default::default()
        };
        let mut range = 0..0;
        let mut out = ctx.run_ui(input, |ui| {
            range = virtual_list(ui, "test-list", heights, reveal, |ui, i| {
                drawn.push(i);
                ui.allocate_exact_size(
                    vec2(ui.available_width(), heights[i] - ROW_GAP),
                    Sense::click(),
                );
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
        assert!(
            !drawn.is_empty() && drawn.len() <= 18,
            "drew {} rows",
            drawn.len()
        );
        assert_eq!(drawn[0], 0, "starts at the PINNED header");

        // Keyboard selection of item 9,000: the list scrolls there and draws only around it.
        let target = rows
            .iter()
            .position(|r| matches!(r, ListRow::Item { num: 9_000, .. }))
            .unwrap();
        list_frame(&ctx, &heights, Some(target), &mut Vec::new());
        let mut drawn = Vec::new();
        let mut range = 0..0;
        for _ in 0..3 {
            drawn.clear();
            range = list_frame(&ctx, &heights, None, &mut drawn);
        }
        assert!(
            range.contains(&target),
            "row {target} not in view: {range:?}"
        );
        assert!(drawn.len() <= 18, "drew {} rows", drawn.len());
        assert_eq!(drawn, range.collect::<Vec<_>>());
    }

    #[test]
    fn list_row_heights_match_the_drawn_rows() {
        // Comfortable: every row 40 (a picture too: its thumbnail is the tile), then the 2-point
        // gap of the spec (#37); headers 24, "Recent" with 8 above it.
        assert_eq!(
            list_row_height(ListRow::Item { id: 1, num: 1 }, false, 1.0),
            42.0
        );
        assert_eq!(
            list_row_height(ListRow::Item { id: 1, num: 1 }, true, 1.0),
            42.0
        );
        assert_eq!(list_row_height(ListRow::Pinned(2), false, 1.0), 26.0);
        assert_eq!(list_row_height(ListRow::Recent(2), false, 1.0), 34.0);
        // Compact 32, spacious 48.
        assert_eq!(
            item_height(
                false,
                crate::theme::density_factor(crate::theme::Density::Compact)
            ),
            32.0
        );
        assert_eq!(
            list_row_height(ListRow::Item { id: 1, num: 1 }, false, 0.8),
            34.0
        );
        assert_eq!(item_height(true, 1.2), 48.0);
        // What `widgets::list_row` draws is exactly that high.
        for d in [
            crate::theme::Density::Compact,
            crate::theme::Density::Comfortable,
            crate::theme::Density::Spacious,
        ] {
            let density = crate::theme::density_factor(d);
            let ctx = egui::Context::default();
            let mut h = 0.0;
            let mut out = ctx.run_ui(Default::default(), |ui| {
                crate::theme::set_prefs(
                    ui.ctx(),
                    crate::theme::Prefs {
                        density: d,
                        ..Default::default()
                    },
                );
                let spec = crate::widgets::RowSpec {
                    index: Some(1),
                    icon: crate::icons::Icon::Text,
                    tile: crate::widgets::TileKind::Neutral,
                    title: "x",
                    masked: false,
                    badge: None,
                    pinned: false,
                    time: None,
                    temporary: false,
                    selected: false,
                };
                h = crate::widgets::list_row(ui, &spec).rect.height();
            });
            out.textures_delta.clear();
            assert_eq!(h, item_height(false, density), "density {density}");
        }
    }

    /// FEATURES §2: ⌘-click (Ctrl-click) on a History row copies only; a plain click selects.
    #[test]
    fn command_click_copies_only() {
        assert_eq!(click_how(None, Modifiers::NONE), None);
        assert_eq!(click_how(Some(How::Use), Modifiers::NONE), Some(How::Use));
        assert_eq!(click_how(None, Modifiers::COMMAND), Some(How::CopyOnly));
        assert_eq!(
            click_how(Some(How::Use), Modifiers::COMMAND),
            Some(How::CopyOnly)
        );
        assert_eq!(
            click_how(Some(How::Paste), Modifiers::COMMAND),
            Some(How::Paste)
        );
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
        let heights = [
            list_row_height(ListRow::Item { id: 1, num: 1 }, false, 1.0),
            list_row_height(ListRow::Recent(1), false, 1.0),
            42.0,
        ];
        let ctx = egui::Context::default();
        let mut rects = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            virtual_list(ui, "gap-list", &heights, None, |ui, i| {
                if i == 1 {
                    ui.add_space(RECENT_SPACE);
                    rects.push(crate::widgets::section_header(ui, "Recent").rect);
                } else {
                    rects.push(ui.allocate_exact_size(vec2(100.0, 40.0), Sense::click()).0);
                }
                ui.add_space(ROW_GAP);
            });
        });
        out.textures_delta.clear(); // nothing is painted in a test
        assert_eq!(rects.len(), 3);
        assert_eq!(
            rects[1].top() - rects[0].bottom(),
            ROW_GAP + RECENT_SPACE,
            "the header's own space only"
        );
        assert_eq!(rects[2].top() - rects[1].bottom(), ROW_GAP);
    }

    /// #35: the pin (and bin) drawn on a row take the click; the row under them doesn't.
    /// Before, the pin was only painted, so a click on it selected the row like anywhere else.
    #[test]
    fn row_buttons_take_their_click() {
        let ctx = egui::Context::default();
        let frame = |ctx: &egui::Context, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    pos2(0.0, 0.0),
                    vec2(400.0, 200.0),
                )),
                events,
                ..Default::default()
            };
            let mut out = (false, false);
            let mut full = ctx.run_ui(input, |ui| {
                let (rect, row) = ui.allocate_exact_size(vec2(300.0, 40.0), Sense::click());
                let painter = ui.painter().clone();
                let (pin, _) = row_icon_button(
                    ui,
                    &painter,
                    egui::Id::unique("pin"),
                    rect.right() - 10.0,
                    rect.center().y,
                    crate::icons::Icon::Pin,
                    Color32::GRAY,
                    Color32::YELLOW,
                    "Pin",
                );
                out = (row.clicked(), pin.clicked());
            });
            full.textures_delta.clear(); // nothing is painted in a test
            out
        };
        let click = |p: egui::Pos2| {
            vec![
                egui::Event::PointerMoved(p),
                egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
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
            assert_eq!(
                min_inner_size(zoom, Some(m)),
                egui::vec2(760.0, 480.0),
                "zoom {zoom}"
            );
        }
        // Unknown monitor (first frame): as before #64.
        assert_eq!(min_inner_size(1.3, None), egui::vec2(760.0, 480.0));
        assert_eq!(
            min_inner_size(1.3, Some(egui::Vec2::ZERO)),
            egui::vec2(760.0, 480.0)
        );
    }

    #[test]
    fn min_window_fits_a_small_laptop_at_larger() {
        // 1366x768 at 125% is 1093x614 screen points; "Larger" is zoom 1.3.
        let zoom = 1.3;
        let screen = egui::vec2(1366.0, 768.0) / 1.25;
        let min = on_screen(zoom, min_inner_size(zoom, Some(screen / zoom)));
        // Before: 988x624, taller than the screen.
        assert!(
            min.x <= screen.x - 40.0 + 0.01 && min.y <= screen.y - 120.0 + 0.01,
            "{min:?} on {screen:?}"
        );
        assert!(
            (min.x - 988.0).abs() < 0.01,
            "the width still fits, so it still grows: {min:?}"
        );
        assert!(min.y >= 480.0, "never below the base size: {min:?}");
    }

    #[test]
    fn min_window_never_goes_below_the_base_size() {
        // A tiny 800x500 screen at "Larger": the base 760x480 stays, even if it is tight.
        let zoom = 1.3;
        let min = on_screen(
            zoom,
            min_inner_size(zoom, Some(egui::vec2(800.0, 500.0) / zoom)),
        );
        assert!(
            (min.x - 760.0).abs() < 0.01 && (min.y - 480.0).abs() < 0.01,
            "{min:?}"
        );
        // At "Normal" nothing changes on any screen.
        let min = min_inner_size(1.0, Some(egui::vec2(800.0, 500.0)));
        assert_eq!(min, egui::vec2(760.0, 480.0));
    }

    fn key(k: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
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
        for (k, m) in [
            (Key::Delete, Modifiers::NONE),
            (Key::Backspace, Modifiers::COMMAND),
        ] {
            let ctx = egui::Context::default();
            let mut text = "pasword".to_string();
            history_frame(&ctx, egui::RawInput::default(), &mut text); // the box takes the focus
            history_frame(&ctx, key(Key::ArrowLeft, Modifiers::NONE), &mut text); // cursor before "d"
            let deleted = history_frame(&ctx, key(k, m), &mut text);
            assert!(
                !deleted,
                "{k:?} deleted an item while typing in the search box"
            );
            assert_ne!(text, "pasword", "{k:?} never reached the search box");
        }
    }

    #[test]
    fn delete_keys_still_delete_from_an_empty_search_box() {
        for (k, m) in [
            (Key::Delete, Modifiers::NONE),
            (Key::Backspace, Modifiers::COMMAND),
        ] {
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
            assert_eq!(
                (m, k),
                (Modifiers::ALT | Modifiers::COMMAND, Key::Backspace)
            );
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
        let drawn: Vec<(u64, usize)> = rows
            .iter()
            .filter_map(|r| {
                if let ListRow::Item { id, num } = r {
                    Some((*id, *num))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(drawn.len(), order.len());
        let mut sel = None;
        for i in 0..order.len() {
            sel = step(&order, sel, 1);
            let (_, num) = drawn
                .iter()
                .find(|(id, _)| Some(*id) == sel)
                .expect("selection is on a drawn row");
            assert_eq!(*num, i + 1);
        }
        assert_eq!(rows[0], ListRow::Pinned(2));
        assert_eq!(rows[3], ListRow::Recent(16));
        assert_eq!(rows.len(), 20, "no folder headers in the window's list");
        // No pinned items: no headers at all.
        assert!(
            history_rows(&order, 0)
                .iter()
                .all(|r| matches!(r, ListRow::Item { .. }))
        );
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
        let back: store::Settings =
            serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert!(back.close_hint_shown);
        // Settings files from before this change read as "not told yet".
        let old: store::Settings = serde_json::from_str("{}").unwrap();
        assert!(!old.close_hint_shown);
    }

    /// The whole window on the sample data, as a check picture draws it (never the person's own
    /// data: `--screenshot` mode keeps everything in memory and starts no watcher).
    fn test_app(ctx: &egui::Context) -> ShelfApp {
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        ShelfApp::new(
            &cc,
            Some(std::env::temp_dir().join("clipcraft-test-never-written.png")),
            false,
        )
    }

    /// #128: a failed save is said once, in an error toast with the system's words, and again
    /// only after a save worked in between.
    #[test]
    fn a_failed_save_is_said_once() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        app.note_save_error(&ctx);
        assert!(app.toast.is_none(), "nothing failed");
        app.store.lock_or_recover().save_error = Some("settings.json: Permission denied".into());
        app.note_save_error(&ctx);
        let toast = app.toast.take().unwrap();
        assert_eq!(toast.kind, crate::toast::ToastKind::Error);
        assert_eq!(
            toast.msg,
            crate::i18n::t("Couldn't save your changes. ClipCraft will keep trying.")
        );
        assert_eq!(
            toast.detail.as_deref(),
            Some("settings.json: Permission denied")
        );
        app.note_save_error(&ctx);
        assert!(app.toast.is_none(), "not again while it keeps failing");
        app.store.lock_or_recover().save_error = None;
        app.note_save_error(&ctx);
        app.store.lock_or_recover().save_error = Some("snippets.json: No space left".into());
        app.note_save_error(&ctx);
        assert!(
            app.toast.take().is_some(),
            "a new failure after a save worked"
        );
    }

    /// #128: "Export history…" into a folder that can't be written says so (it used to look
    /// like it worked); into one that can, it writes the export.
    #[cfg(unix)]
    #[test]
    fn a_failed_history_export_is_said() {
        let ctx = egui::Context::default();
        let mut app = test_app(&ctx);
        let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
            .join(format!("export-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.json");
        if crate::store::tests::make_read_only(&dir) {
            let done = crate::settings_ui::export_history(&app.store, &path);
            assert!(done.is_err());
            app.history_exported(&ctx, done);
            let toast = app.toast.take().unwrap();
            assert_eq!(toast.kind, crate::toast::ToastKind::Error);
            assert_eq!(
                toast.msg,
                crate::i18n::t("Couldn't export the history. Try another folder.")
            );
            assert!(toast.detail.is_some(), "with the system's words");
            assert!(!path.exists());
            crate::store::tests::make_writable(&dir);
        }
        let done = crate::settings_ui::export_history(&app.store, &path);
        assert!(done.is_ok());
        app.history_exported(&ctx, done);
        assert!(app.toast.is_none());
        let back: Vec<(String, String, bool)> =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert!(!back.is_empty(), "the sample history's text items");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An AccessKit node as the checks compare it: its role and name.
    type Node = (egui::accesskit::Role, String);

    /// One frame of the window at `size`; returns every node of the tree and the one with the
    /// keyboard focus, as (role, name).
    fn app_frame(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> (Vec<Node>, Option<Node>) {
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), size)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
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
                let named = (n.role(), n.label().unwrap_or_default().to_string());
                if id == focus {
                    focused = Some(named.clone());
                }
                named
            })
            .collect();
        (nodes, focused)
    }

    /// One frame of the window at `size` points; returns every node with bounds as (role, name,
    /// value, bounds).
    fn app_frame_bounds(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        size: egui::Vec2,
    ) -> Vec<(egui::accesskit::Role, String, String, egui::Rect)> {
        let mut frame = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        out.textures_delta.clear();
        let Some(u) = out.platform_output.accesskit_update.take() else {
            return Vec::new();
        };
        u.nodes
            .into_iter()
            .filter_map(|(_, n)| {
                let b = n.bounds()?;
                let r = egui::Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                );
                Some((
                    n.role(),
                    n.label().unwrap_or_default().to_string(),
                    n.value().unwrap_or_default().to_string(),
                    r,
                ))
            })
            .collect()
    }

    /// Phase 8 (spec §5.3, §9 P8 "done when"): every screen at the narrow sizes, in both
    /// languages and at the larger interface sizes, has no control or text partly over another
    /// and none outside the window. Sizes: the 760 × 480 minimum (rail), 859 (still the rail),
    /// 860 (sidebar, detail 300), 900 (detail 340), and 760 × 380, the height "Larger" leaves on a
    /// 1366 × 768 laptop at 125 % (`min_window_fits_a_small_laptop_at_larger`).
    ///
    /// Nodes are the AccessKit tree's (every control, label and row). Two nodes clash when they
    /// intersect and neither holds the other (a row holds its pin and bin). What scrolls under the
    /// status bar or out of a panel is clipped there, so only nodes wholly inside the content
    /// band (above the status bar) are compared with each other.
    #[test]
    fn narrow_screens_have_no_overlap() {
        use crate::settings_ui::Section;
        use egui::accesskit::Role;
        let controls = [
            Role::Button,
            Role::CheckBox,
            Role::RadioButton,
            Role::ComboBox,
            Role::SpinButton,
            Role::TextInput,
            Role::MultilineTextInput,
            Role::Switch,
            Role::Tab,
            Role::ListItem,
            Role::Label,
            Role::Slider,
        ];
        let mut screens: Vec<(Tab, Option<Section>)> = vec![
            (Tab::History, None),
            (Tab::Snippets, None),
            (Tab::Secrets, None),
        ];
        screens.extend(Section::ALL.iter().map(|s| (Tab::Settings, Some(*s))));
        let mut bad = Vec::new();
        let mut checked = 0;
        for lang in [
            crate::i18n::Language::English,
            crate::i18n::Language::Portuguese,
        ] {
            for zoom in [1.0f32, 1.15, 1.3] {
                for (w, h) in [
                    (760.0, 480.0),
                    (859.0, 520.0),
                    (860.0, 560.0),
                    (900.0, 600.0),
                    (760.0, 380.0),
                ] {
                    if h < 480.0 && zoom < 1.3 {
                        continue;
                    }
                    let ctx = crate::theme::a11y_check::context();
                    let mut app = test_app(&ctx);
                    {
                        let mut s = app.store.lock_or_recover();
                        s.settings.language = lang;
                        s.settings.ui_scale = zoom;
                    }
                    for &(tab, section) in &screens {
                        app.tab = tab;
                        if let Some(sec) = section {
                            app.settings_section = sec;
                        }
                        let size = vec2(w, h);
                        let mut nodes = Vec::new();
                        for _ in 0..4 {
                            nodes = app_frame_bounds(&ctx, &mut app, size);
                        }
                        let band = egui::Rect::from_min_max(
                            pos2(0.0, 0.0),
                            pos2(w, h - crate::theme::tok::STATUS_H),
                        );
                        let window = egui::Rect::from_min_size(pos2(0.0, 0.0), size);
                        let tag = format!("{lang:?} zoom {zoom} {w}x{h} {tab:?} {section:?}");
                        let shown: Vec<_> = nodes
                            .iter()
                            .filter(|n| controls.contains(&n.0) && n.3.is_positive())
                            .collect();
                        for n in &shown {
                            // Nothing sticks out of the window sideways (scrolled content may run
                            // past the bottom, clipped by its scroll area).
                            if n.3.left() < window.left() - 0.5
                                || n.3.right() > window.right() + 0.5
                            {
                                bad.push(format!(
                                    "{tag}: {:?} {:?} {:?} sticks out at {:?}",
                                    n.0, n.1, n.2, n.3
                                ));
                            }
                        }
                        let inside: Vec<_> =
                            shown.iter().filter(|n| band.contains_rect(n.3)).collect();
                        // The sidebar's items scroll above its pinned Saving row and are clipped
                        // there (`shell_parts_never_overlap` checks what shows of them).
                        let sidebar_w = app.content_left;
                        let saving_row = |n: &&&(Role, String, String, egui::Rect)| {
                            n.0 == Role::Switch && n.3.right() <= sidebar_w + 0.5
                        };
                        for (i, a) in inside.iter().enumerate() {
                            for b in &inside[i + 1..] {
                                if (saving_row(a) || saving_row(b))
                                    && a.3.right() <= sidebar_w + 0.5
                                    && b.3.right() <= sidebar_w + 0.5
                                {
                                    continue;
                                }
                                let (ra, rb) = (a.3.shrink(0.5), b.3.shrink(0.5));
                                if ra.intersects(rb)
                                    && !a.3.expand(0.5).contains_rect(b.3)
                                    && !b.3.expand(0.5).contains_rect(a.3)
                                {
                                    bad.push(format!("{tag}: {:?} {:?} {:?} at {:?} overlaps {:?} {:?} {:?} at {:?}", a.0, a.1, a.2, a.3, b.0, b.1, b.2, b.3));
                                }
                            }
                        }
                        assert!(
                            inside.len() >= 8,
                            "{tag}: only {} nodes to compare",
                            inside.len()
                        );
                        checked += 1;
                    }
                }
            }
        }
        crate::i18n::set_language(crate::i18n::Language::English);
        bad.dedup();
        assert!(
            bad.is_empty(),
            "{} overlaps:\n{}",
            bad.len(),
            bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n")
        );
        assert!(checked >= 13 * 2 * 9, "screens checked: {checked}");
    }

    fn tab_key(shift: bool) -> egui::Event {
        egui::Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            },
        }
    }

    /// Spec §7.1 and `12-02`: Tab walks History in reading order, sidebar → search → rows (each
    /// with its pin and bin) → the detail panel's actions → the status bar's button, then round
    /// to the sidebar. Before, the detail panel was drawn first, so its buttons came between the
    /// sidebar and the search field.
    #[test]
    fn history_tab_order_is_reading_order() {
        use egui::accesskit::Role;
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        let size = vec2(900.0, 600.0);
        for _ in 0..3 {
            app_frame(&ctx, &mut app, size, vec![]);
        }
        let (_, focused) = app_frame(&ctx, &mut app, size, vec![]);
        assert_eq!(
            focused.as_ref().map(|f| f.0),
            Some(Role::TextInput),
            "History opens with the search field focused: {focused:?}"
        );
        let mut order: Vec<(Role, String)> = Vec::new();
        for _ in 0..200 {
            app_frame(&ctx, &mut app, size, vec![tab_key(false)]);
            let (_, f) = app_frame(&ctx, &mut app, size, vec![]);
            let f = f.expect("Tab gives the focus to something");
            if f.0 == Role::TextInput {
                break;
            }
            order.push(f);
        }
        let at = |name: &str| {
            order
                .iter()
                .position(|(_, n)| n == name)
                .unwrap_or_else(|| panic!("Tab never reached {name:?}: {order:#?}"))
        };
        let history = order
            .iter()
            .position(|(r, n)| *r == Role::Tab && n.starts_with("History"))
            .expect("Tab reaches the sidebar");
        let rows: Vec<usize> = order[..history]
            .iter()
            .enumerate()
            .filter(|(_, (r, _))| *r == Role::ListItem)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(
            rows.first(),
            Some(&0),
            "right after the search field comes the first row: {order:#?}"
        );
        assert_eq!(
            order[1].1, "Unpin",
            "then the first row's pin (it is pinned)"
        );
        let paste = at("Paste");
        let keyboard = at("Show keyboard shortcuts");
        assert!(
            rows.iter().all(|&r| r < paste),
            "every row before the detail panel's Paste: {order:#?}"
        );
        assert!(
            paste < at("Copy only") && at("Copy only") < at("More actions"),
            "the action row in its order"
        );
        assert!(
            paste < keyboard,
            "the status bar's button after the detail panel"
        );
        assert!(keyboard < history, "then round to the sidebar: {order:#?}");
        let row_names: Vec<&String> = rows.iter().map(|&i| &order[i].1).collect();
        assert!(
            order[history..]
                .iter()
                .all(|(_, n)| !row_names.contains(&n)),
            "after the sidebar comes the search field again, not the list"
        );
    }

    /// Spec §4.3, §7.1: History's rows are read by their title, a secret by its name only and a
    /// masked item as "Hidden item" (never its value, nor its masked form), in every theme of the
    /// row; and the pin and the time line up across rows (they keep their slots).
    #[test]
    fn history_rows_are_named_and_never_read_a_value() {
        use egui::accesskit::Role;
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let mut app = test_app(&ctx);
        let size = vec2(900.0, 600.0);
        app_frame(&ctx, &mut app, size, vec![]);
        let (nodes, _) = app_frame(&ctx, &mut app, size, vec![]);
        let rows: Vec<&str> = nodes
            .iter()
            .filter(|(r, _)| *r == Role::ListItem)
            .map(|(_, n)| n.as_str())
            .collect();
        assert!(
            rows.contains(&"GitHub token") && rows.contains(&"Bank card"),
            "secrets by their name: {rows:?}"
        );
        assert!(
            rows.contains(&"Hidden item"),
            "a masked item says so: {rows:?}"
        );
        assert!(
            rows.iter().any(|n| n.starts_with("Meeting notes")),
            "{rows:?}"
        );
        let secrets = app
            .store
            .lock_or_recover()
            .secrets
            .iter()
            .map(|x| x.id)
            .collect::<Vec<_>>();
        for sid in secrets {
            let value = app.store.lock_or_recover().read_secret(sid).unwrap();
            assert!(
                nodes.iter().all(|(_, n)| !n.contains(&value)),
                "a secret's value is never in the tree"
            );
        }
        for (_, n) in &nodes {
            assert!(
                !n.contains("4111") && !n.contains("1111") && !n.contains("Tr0ub4dor"),
                "a hidden item's text, even masked, is never read: {n:?}"
            );
        }
    }

    /// Spec §4.3: every row keeps its pin slot and time slot, so the times line up whether the
    /// row is pinned, temporary, code with a badge or plain.
    #[test]
    fn row_slots_line_up() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut shapes_at = Vec::new();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            ui.set_width(336.0);
            for (pinned, badge, time) in [
                (true, None, "10\u{a0}min"),
                (false, Some("py"), "2\u{a0}min"),
                (false, None, "now"),
            ] {
                let spec = crate::widgets::RowSpec {
                    index: Some(1),
                    icon: crate::icons::Icon::Text,
                    tile: crate::widgets::TileKind::Neutral,
                    title: "A rather long title that will be cut",
                    masked: false,
                    badge,
                    pinned,
                    time: Some(time),
                    temporary: false,
                    selected: false,
                };
                let r = crate::widgets::list_row(ui, &spec);
                shapes_at.push((r.rect, pinned));
            }
        });
        // The time is right-aligned 8 from the row's end in every row; the title is cut before
        // the pin slot in every row (pinned or not).
        let texts: Vec<(egui::Rect, String)> = out
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    Some((t.visual_bounding_rect(), t.galley.text().to_string()))
                } else {
                    None
                }
            })
            .collect();
        out.textures_delta.clear();
        let times: Vec<f32> = texts
            .iter()
            .filter(|(_, t)| t.contains("min") || t == "now")
            .map(|(r, _)| r.right())
            .collect();
        assert_eq!(times.len(), 3);
        assert!(
            times.iter().all(|x| (x - times[0]).abs() < 1.5),
            "times end at the same x: {times:?}"
        );
        let titles: Vec<f32> = texts
            .iter()
            .filter(|(_, t)| t.starts_with("A rather"))
            .map(|(r, _)| r.right())
            .collect();
        let pin_left = shapes_at[0].0.right()
            - 8.0
            - crate::theme::tok::ROW_TIME_W
            - 8.0
            - crate::theme::tok::ROW_PIN_W;
        assert!(
            titles.iter().all(|x| *x <= pin_left),
            "titles stop before the pin slot: {titles:?} vs {pin_left}"
        );
    }

    /// #19: chips with no items are hidden, except "All" and the one that is chosen.
    #[test]
    fn empty_filter_chips_are_hidden() {
        assert!(chip_shown(Filter::All, 0, Filter::All));
        assert!(!chip_shown(Filter::Images, 0, Filter::All));
        assert!(chip_shown(Filter::Images, 2, Filter::All));
        assert!(
            chip_shown(Filter::Pinned, 0, Filter::Pinned),
            "the chosen one stays, so it can be left"
        );
    }
}
