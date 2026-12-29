//! The app shell (docs/specs/slate.md §5): the sidebar that replaces the top tabs (or, below
//! 860 points, its rail), the status bar under everything, and the shortcut strip drawn over the
//! bottom of the content. The screens themselves draw inside what is left.
//!
//! The drawing is split from the app's state so the tests can run it headless: `nav_entries`
//! says what the sidebar holds, `sidebar_contents` and `status_contents` draw it, `NavSel::apply`
//! is what choosing an item does, and the `ShelfApp` methods at the end glue them to the app.

use crate::app::{ShelfApp, Tab};
use crate::history_ui::Filter;
use crate::i18n::{t, tf, tn};
use crate::icons::Icon;
use crate::settings_ui::Section;
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::tour_ui::TourAnchor;
use crate::widgets;
use eframe::egui::{
    self, Align, Align2, CornerRadius, Layout, Margin, Rect, Response, Sense, Stroke, StrokeKind,
    Ui, UiBuilder, pos2, vec2,
};

/// The shell around the screens: the sidebar's form, the shortcut strip, and where the screen
/// drawn this frame put its list.
#[derive(Default)]
pub(crate) struct ShellState {
    /// The status bar's keyboard button keeps the shortcut strip open.
    pub(crate) strip_on: bool,
    /// Where the content starts: the sidebar's width (0 in the pop-up). Toasts centre on the rest.
    pub(crate) content_left: f32,
    /// The sidebar is its rail (a narrow window): the screens show their pop-up buttons.
    pub(crate) rail: bool,
    /// The list column of the screen drawn this frame (History's), where toasts are centred;
    /// None: the whole content area (spec §4.13).
    pub(crate) toast_column: Option<Rect>,
    /// The content area of the full window this frame: right of the sidebar, under the
    /// banners, above the status bar (the tour offer card sits in its corner).
    pub(crate) content: Option<Rect>,
    /// The selection moved with the keyboard: the screen's list scrolls it into view this
    /// frame.
    pub(crate) scroll_to_sel: bool,
}

// ------------------------------------------------------------------ breakpoints (§5.3)

/// The sidebar in full (224) or as its rail (52).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SidebarMode {
    Full,
    Rail,
}

impl SidebarMode {
    /// The panel's padding: 12 (rail 8). Its item list keeps a 2-point inset for focus rings, so
    /// the rail's sides are 6 here and its 36-point items fill the 52 exactly.
    pub fn margin(self) -> Margin {
        match self {
            SidebarMode::Full => Margin::same(12),
            SidebarMode::Rail => Margin::symmetric(6, 8),
        }
    }

    pub fn width(self) -> f32 {
        match self {
            SidebarMode::Full => tok::SIDEBAR_W,
            SidebarMode::Rail => tok::RAIL_W,
        }
    }
}

/// Where a sidebar item's shortcut badge may go: the item less the room its count takes at the
/// trailing end (the badge sits inside the trailing end of what is left).
pub fn hint_area(item: Rect, count_room: f32) -> Rect {
    item.with_max_x(item.right() - count_room)
}

/// The sidebar for a window `width` points wide: the rail below `RAIL_BREAKPOINT` (860).
pub fn sidebar_mode_for_width(width: f32) -> SidebarMode {
    if width < tok::RAIL_BREAKPOINT {
        SidebarMode::Rail
    } else {
        SidebarMode::Full
    }
}

/// The part of the window a pop-over may use: all of it above the status bar (which is on every
/// screen, `STATUS_H` tall), so a pop-over never covers the bar (#410).
pub fn usable_rect(ctx: &egui::Context) -> Rect {
    let mut r = ctx.content_rect();
    r.max.y = (r.max.y - tok::STATUS_H).max(r.min.y);
    r
}

/// The detail (or editor) panel for a window `width` points wide, as (default, min, max): 340 by
/// default and resizable from 300 up to what leaves the list its 320 from 900 points on; 300
/// below that (and with the rail). The list column always keeps at least `LIST_MIN_W`.
pub fn detail_size(width: f32) -> (f32, f32, f32) {
    if width >= tok::WIDE_BREAKPOINT {
        let max = (width - tok::SIDEBAR_W - tok::LIST_MIN_W).max(tok::DETAIL_W_NARROW);
        (tok::DETAIL_W.min(max), tok::DETAIL_W_NARROW, max)
    } else {
        (
            tok::DETAIL_W_NARROW,
            tok::DETAIL_W_NARROW,
            tok::DETAIL_W_NARROW,
        )
    }
}

// ------------------------------------------------------------------ what the sidebar holds (§5.1)

/// What choosing a sidebar item (or one of the narrow pop-up buttons' items) does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum NavTarget {
    Tab(Tab),
    Filter(Filter),
    AllSnippets,
    Folder(u64),
    NewFolder,
    Section(Section),
}

/// A snippet folder as the sidebar shows it.
#[derive(Clone, Debug, Default)]
pub struct FolderInfo {
    pub id: u64,
    pub name: String,
    pub count: usize,
    pub hotkey: String,
    /// Shown in the menu and the pop-up ("In the menu and pop-up"); dimmed in the sidebar if not.
    pub enabled: bool,
    /// 1 for a sub-folder, else 0 (#229).
    pub depth: u8,
    /// Some for a folder that has sub-folders: whether they are folded away.
    pub fold: Option<bool>,
    /// The folder of the snippets that are in no folder ("No folder").
    pub loose: bool,
    /// "Folder › Sub-folder" for a sub-folder, else the name.
    pub path: String,
    /// Kept away from AI tools (by its own mark or its parent's, #360).
    pub kept: bool,
    /// Created by an AI tool (#360): says so under its name.
    pub made_by_ai: bool,
}

/// Everything the sidebar needs to know, copied from the app.
#[derive(Clone, Debug)]
pub struct NavModel {
    pub tab: Tab,
    pub filter: Filter,
    /// Every filter with how many items it has (All first).
    pub filter_counts: Vec<(Filter, usize)>,
    pub folders: Vec<FolderInfo>,
    /// The "All snippets" shortcut.
    pub all_hotkey: String,
    pub snip_all: bool,
    pub sel_folder: Option<u64>,
    pub secrets: usize,
    pub section: Section,
    /// A newer version is out (#74).
    pub update: bool,
}

/// One sidebar item.
#[derive(Clone, Debug)]
pub struct NavEntry {
    pub target: NavTarget,
    pub icon: Icon,
    pub label: String,
    /// What a screen reader says: the label, then the count and the shortcut.
    pub name: String,
    pub count: Option<usize>,
    pub second: Option<String>,
    pub current: bool,
    pub open: bool,
    pub child: bool,
    pub dot: bool,
    /// The shortcut badge shown while ⌘ / Ctrl is held.
    pub hint: Option<String>,
    /// Dimmed (a folder left out of the menu and the pop-up).
    pub muted: bool,
    /// 1 for a sub-folder (indented one more step).
    pub depth: u8,
    /// Some for a folder with sub-folders: whether they are folded away.
    pub fold: Option<bool>,
    /// Where there is no indent (the narrow pop-up button): "Folder › Sub-folder".
    pub path: String,
    /// A heading drawn above this item (a Settings group, docs/specs/settings-ia.md §2):
    /// a label only, never a stop for the keyboard.
    pub heading: Option<String>,
}

impl NavEntry {
    fn new(target: NavTarget, icon: Icon, label: &str) -> NavEntry {
        NavEntry {
            target,
            icon,
            label: label.to_string(),
            name: label.to_string(),
            count: None,
            second: None,
            current: false,
            open: false,
            child: false,
            dot: false,
            hint: None,
            muted: false,
            depth: 0,
            fold: None,
            path: label.to_string(),
            heading: None,
        }
    }

    /// Add `part` to what a screen reader says ("History" → "History, 18 items").
    fn say(mut self, part: &str) -> NavEntry {
        if !part.is_empty() {
            self.name = format!("{}, {}", self.name, part);
        }
        self
    }
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::History, Tab::Snippets, Tab::Secrets, Tab::Settings];

    /// The tab's name (translated).
    pub fn label(self) -> &'static str {
        match self {
            Tab::History => t("History"),
            Tab::Snippets => "Snippets",
            Tab::Secrets => "Secrets",
            Tab::Settings => t("Settings"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tab::History => Icon::History,
            Tab::Snippets => Icon::Snippet,
            Tab::Secrets => Icon::Lock,
            Tab::Settings => Icon::Sliders,
        }
    }

    /// Its number: its key is `window.tab_<number>` (⌥⌘1 … ⌥⌘4 by default).
    fn number(self) -> &'static str {
        match self {
            Tab::History => "1",
            Tab::Snippets => "2",
            Tab::Secrets => "3",
            Tab::Settings => "4",
        }
    }
}

fn items(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        tn(n, "{} item", "{} items")
    }
}

fn snippets(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        tn(n, "{} snippet", "{} snippets")
    }
}

fn shortcut(hotkey: &str) -> String {
    if hotkey.is_empty() {
        String::new()
    } else {
        tf("shortcut {}", &[&crate::platform::pretty_hotkey(hotkey)])
    }
}

/// The sidebar's items, top to bottom: the four tabs, and under the current one its children
/// (History's filters, the snippet folders and New folder, the settings sections). Only the
/// current tab's group is open; counts are shown on closed top-level items and on children.
pub fn nav_entries(m: &NavModel) -> Vec<NavEntry> {
    let mut out = Vec::new();
    let news = t("A new version of ClipCraft is available");
    let total: usize = m
        .filter_counts
        .iter()
        .find(|(f, _)| *f == Filter::All)
        .map_or(0, |(_, n)| *n);
    let snip_total: usize = m.folders.iter().map(|f| f.count).sum();
    for tab in Tab::ALL {
        let on = m.tab == tab;
        let has_children = tab != Tab::Secrets;
        let mut e = NavEntry::new(NavTarget::Tab(tab), tab.icon(), tab.label());
        e.current = on && !has_children;
        e.open = on && has_children;
        e.hint = crate::keymap::shown(&format!("window.tab_{}", tab.number()));
        e = match tab {
            Tab::History => {
                e.count = Some(total);
                e.say(&items(total))
            }
            Tab::Snippets => {
                e.count = Some(snip_total);
                e.say(&snippets(snip_total))
            }
            Tab::Secrets => {
                e.count = Some(m.secrets);
                let said = if m.secrets == 0 {
                    String::new()
                } else {
                    tn(m.secrets, "{} secret", "{} secrets")
                };
                e.say(&said)
            }
            Tab::Settings => {
                // The update dot: on Settings while another tab is current; inside, on About.
                e.dot = m.update && !on;
                if e.dot { e.say(news) } else { e }
            }
        };
        out.push(e);
        if !on {
            continue;
        }
        match tab {
            Tab::History => {
                for &(f, n) in &m.filter_counts {
                    if !crate::history_ui::chip_shown(f, n, m.filter) {
                        continue;
                    }
                    let mut c = NavEntry::new(NavTarget::Filter(f), f.icon(), t(f.label()));
                    c.child = true;
                    c.count = Some(n);
                    c.current = m.filter == f;
                    out.push(c.say(&items(n)));
                }
            }
            Tab::Snippets => {
                let mut all = NavEntry::new(NavTarget::AllSnippets, Icon::Stack, t("All snippets"));
                all.child = true;
                all.count = Some(snip_total);
                all.current = m.snip_all;
                if !m.all_hotkey.is_empty() {
                    all.second = Some(crate::platform::pretty_hotkey(&m.all_hotkey));
                }
                out.push(all.say(&snippets(snip_total)).say(&shortcut(&m.all_hotkey)));
                for f in &m.folders {
                    // A folder kept away from AI tools has its own icon (the eye crossed out),
                    // and says so to a screen reader (#360).
                    let icon = if f.kept {
                        Icon::EyeOff
                    } else if f.loose {
                        Icon::Snippet
                    } else {
                        Icon::Folder
                    };
                    let mut c = NavEntry::new(NavTarget::Folder(f.id), icon, &f.name);
                    c.child = true;
                    c.depth = f.depth;
                    c.fold = f.fold;
                    if !f.path.is_empty() {
                        c.path = f.path.clone();
                    }
                    c.count = Some(f.count);
                    c.current = !m.snip_all && m.sel_folder == Some(f.id);
                    c.muted = !f.enabled;
                    if !f.hotkey.is_empty() {
                        c.second = Some(crate::platform::pretty_hotkey(&f.hotkey));
                    }
                    // A folder an AI tool made says so, in words, beside its shortcut (#360).
                    if f.made_by_ai {
                        c.second = Some(match c.second.take() {
                            Some(keys) => format!("{} · {keys}", t("AI")),
                            None => crate::i18n::tc("folder", "Made by AI").to_string(),
                        });
                    }
                    let c = c.say(&snippets(f.count)).say(&shortcut(&f.hotkey));
                    let c = if f.made_by_ai {
                        c.say(t("made by AI"))
                    } else {
                        c
                    };
                    let c = if f.kept {
                        c.say(t("not shared with AI tools"))
                    } else {
                        c
                    };
                    out.push(match f.fold {
                        Some(true) => c.say(t("sub-folders hidden")),
                        Some(false) => c.say(t("sub-folders shown")),
                        None => c,
                    });
                }
                let mut new = NavEntry::new(NavTarget::NewFolder, Icon::Plus, t("New folder"));
                new.child = true;
                new.hint = crate::keymap::shown("snippets.new_folder");
                out.push(new);
            }
            Tab::Secrets => {}
            Tab::Settings => {
                for s in Section::ALL {
                    let mut c = NavEntry::new(NavTarget::Section(s), s.icon(), s.title());
                    c.child = true;
                    c.current = m.section == s;
                    c.dot = s == Section::About && m.update;
                    c.heading = s.heading().map(|g| g.title().to_string());
                    out.push(if c.dot { c.say(news) } else { c });
                }
            }
        }
    }
    out
}

/// Where the app is: the parts of its state the sidebar changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NavSel {
    pub tab: Tab,
    pub filter: Filter,
    pub snip_all: bool,
    pub sel_folder: Option<u64>,
    pub section: Section,
}

/// What else choosing an item asks of the app.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct NavEffect {
    /// A tab was chosen: its search field takes the focus, as clicking a tab always did.
    pub focus_search: bool,
    /// The list's selection starts over (another filter or folder).
    pub reset_selection: bool,
    /// "New folder" was chosen.
    pub new_folder: bool,
    /// Another settings section: a shortcut being recorded stops.
    pub stop_recording: bool,
}

impl NavSel {
    /// Choose `target`.
    pub fn apply(&mut self, target: NavTarget) -> NavEffect {
        let mut fx = NavEffect::default();
        match target {
            NavTarget::Tab(tab) => {
                self.tab = tab;
                fx.focus_search = true;
            }
            NavTarget::Filter(f) => {
                self.tab = Tab::History;
                fx.reset_selection = self.filter != f;
                self.filter = f;
            }
            NavTarget::AllSnippets => {
                self.tab = Tab::Snippets;
                fx.reset_selection = !self.snip_all;
                self.snip_all = true;
            }
            NavTarget::Folder(id) => {
                self.tab = Tab::Snippets;
                fx.reset_selection = self.snip_all || self.sel_folder != Some(id);
                self.snip_all = false;
                self.sel_folder = Some(id);
            }
            NavTarget::NewFolder => {
                self.tab = Tab::Snippets;
                fx.new_folder = true;
            }
            NavTarget::Section(s) => {
                self.tab = Tab::Settings;
                fx.stop_recording = self.section != s;
                self.section = s;
            }
        }
        fx
    }
}

/// The tab the window-wide keys go to: ⌥⌘1–4 (`jump`), ⌥⌘← / Ctrl+⇧Tab (`back`), ⌥⌘→ / Ctrl+Tab
/// (`forward`, both wrapping) and ⌘, (`settings`). None: no tab key was pressed.
pub fn tab_after_keys(
    current: Tab,
    jump: Option<usize>,
    back: bool,
    forward: bool,
    settings: bool,
) -> Option<Tab> {
    let n = Tab::ALL.len();
    let cur = Tab::ALL.iter().position(|t| *t == current).unwrap_or(0);
    let i = if let Some(j) = jump {
        j.min(n - 1)
    } else if back {
        (cur + n - 1) % n
    } else if forward {
        (cur + 1) % n
    } else if settings {
        3
    } else {
        return None;
    };
    Some(Tab::ALL[i])
}

// ------------------------------------------------------------------ drawing the sidebar

/// What the sidebar did this frame, and where it put things (for the layout tests).
#[derive(Debug)]
pub struct SidebarOut {
    pub activated: Option<NavTarget>,
    /// A folder's arrow was pressed (or ← → on the folder): fold or unfold its sub-folders.
    pub toggled: Option<u64>,
    pub toggle_saving: bool,
    /// Each item drawn, in order, and the part of the sidebar its list can show.
    pub items: Vec<(NavTarget, Rect)>,
    pub list_clip: Rect,
    pub saving: Rect,
}

impl Default for SidebarOut {
    fn default() -> Self {
        SidebarOut {
            activated: None,
            toggled: None,
            toggle_saving: false,
            items: Vec::new(),
            list_clip: Rect::NOTHING,
            saving: Rect::NOTHING,
        }
    }
}

fn folder_rects_key() -> egui::Id {
    egui::Id::unique("sidebar-folder-rects")
}

/// The snippet folders the sidebar showed this frame, and where: what a dragged snippet can be
/// dropped on (#249). Empty in the narrow layout, where the folders are in a pop-up.
pub(crate) fn folder_drop_rects(ctx: &egui::Context) -> Vec<(u64, Rect)> {
    ctx.data(|d| d.get_temp(folder_rects_key()))
        .unwrap_or_default()
}

fn sidebar_ids_key() -> egui::Id {
    egui::Id::unique("sidebar-item-ids")
}

/// ↑ ↓ while a sidebar item has the focus: the focus moves to the item above or below (egui
/// would otherwise look for the nearest widget in that direction, which can be in the content,
/// and the list would also take the arrow). Must run before the screens read their keys.
fn sidebar_folds_key() -> egui::Id {
    egui::Id::unique("sidebar-fold-items")
}

/// → on a folded folder unfolds it, ← on an unfolded one folds it (the folder whose sub-folders
/// they are, if it has the focus). Returns that folder.
fn sidebar_fold_arrows(ui: &Ui) -> Option<u64> {
    let ctx = ui.ctx();
    let folds: Vec<(egui::Id, u64, bool)> = ctx
        .data(|d| d.get_temp(sidebar_folds_key()))
        .unwrap_or_default();
    let focused = ctx.memory(eframe::egui::Memory::focused)?;
    let &(_, fid, collapsed) = folds.iter().find(|(id, _, _)| *id == focused)?;
    let key = if collapsed {
        egui::Key::ArrowRight
    } else {
        egui::Key::ArrowLeft
    };
    // ast-grep-ignore: no-raw-key (the sidebar's own arrows move and fold its items)
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
        .then_some(fid)
}

fn sidebar_arrows(ui: &Ui) {
    let ctx = ui.ctx();
    let ids: Vec<egui::Id> = ctx
        .data(|d| d.get_temp(sidebar_ids_key()))
        .unwrap_or_default();
    let Some(pos) = ctx
        .memory(eframe::egui::Memory::focused)
        .and_then(|f| ids.iter().position(|id| *id == f))
    else {
        return;
    };
    let (up, down) = ctx.input_mut(|i| {
        (
            // ast-grep-ignore: no-raw-key (the sidebar's own arrows)
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            // ast-grep-ignore: no-raw-key (the sidebar's own arrows)
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
        )
    });
    let to = if up {
        pos.saturating_sub(1)
    } else if down {
        (pos + 1).min(ids.len() - 1)
    } else {
        return;
    };
    ctx.memory_mut(|m| {
        m.move_focus(egui::FocusDirection::None);
        m.request_focus(ids[to]);
    });
}

/// The sidebar's contents, inside its panel: the items (scrolling when the window is too short
/// for an open group), then a hairline and the Saving row pinned at the foot. In the rail only
/// the four tabs show, as icons, and the Saving row is a dot. `keys` is false while a dialog or a
/// recording box has the keyboard.
pub fn sidebar_contents(
    ui: &mut Ui,
    entries: &[NavEntry],
    mode: SidebarMode,
    saving: bool,
    icons: bool,
    keys: bool,
    reveal_current: bool,
) -> SidebarOut {
    let pal = th::pal(ui.ctx());
    let mut out = SidebarOut::default();
    if keys {
        sidebar_arrows(ui);
        out.toggled = sidebar_fold_arrows(ui);
    }
    let mut folds: Vec<(egui::Id, u64, bool)> = Vec::new();
    let full = ui.available_rect_before_wrap();
    let foot_h = if mode == SidebarMode::Rail {
        tok::RAIL_ITEM
    } else {
        tok::CONTROL_H
    };
    let foot = Rect::from_min_max(pos2(full.left(), full.bottom() - foot_h), full.max);
    let line_y = foot.top() - 8.0;
    let list = Rect::from_min_max(full.min, pos2(full.right(), line_y - 8.0));
    out.list_clip = list;
    let mut ids = Vec::new();
    // The row the fade below the list must not cover: the current one, or the one holding the
    // keyboard focus (#412).
    let mut keep: Option<Rect> = None;
    ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
        let scrolled = egui::ScrollArea::vertical()
            .id_salt("sidebar-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // A 2-point inset, so the scroll clip never cuts a focus ring (spec §7.1).
                egui::Frame::new()
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = tok::SPACE[0];
                        for e in entries
                            .iter()
                            .filter(|e| mode == SidebarMode::Full || !e.child)
                        {
                            if let (Some(h), SidebarMode::Full) = (&e.heading, mode) {
                                widgets::sidebar_heading(ui, h);
                            }
                            let resp = ui
                                .push_id(e.target, |ui| match mode {
                                    SidebarMode::Full => widgets::sidebar_item(
                                        ui,
                                        &widgets::SidebarItem {
                                            icon: Some(e.icon),
                                            label: &e.label,
                                            current: e.current,
                                            open: e.open,
                                            child: e.child,
                                            count: e.count,
                                            second: e.second.as_deref(),
                                            dot: e.dot,
                                            hide_icon: !icons,
                                            role: None,
                                            name: Some(&e.name),
                                            muted: e.muted,
                                            depth: e.depth,
                                            fold: e.fold,
                                        },
                                    ),
                                    SidebarMode::Rail => {
                                        ui.vertical_centered(|ui| {
                                            widgets::rail_item(
                                                ui,
                                                e.icon,
                                                &e.label,
                                                &e.name,
                                                e.current || e.open,
                                                e.dot,
                                            )
                                        })
                                        .inner
                                    }
                                })
                                .inner;
                            if let Some(h) = &e.hint {
                                // Beside the count, never over it (P8: the badge used to cover it).
                                let room = if mode == SidebarMode::Full {
                                    widgets::sidebar_count_room(ui, e.count, e.open)
                                } else {
                                    0.0
                                };
                                th::paint_hint(ui.ctx(), hint_area(resp.rect, room), h);
                            }
                            if resp.gained_focus() || (reveal_current && e.current) {
                                resp.scroll_to_me(None);
                            }
                            let resp = match e.target {
                                NavTarget::Tab(tab) => {
                                    resp.tour_anchor(crate::tour_ui::Anchor::SidebarTab(tab))
                                }
                                NavTarget::Filter(f) => {
                                    resp.tour_anchor(crate::tour_ui::Anchor::SidebarFilter(f))
                                }
                                NavTarget::Section(s) => {
                                    resp.tour_anchor(crate::tour_ui::Anchor::SidebarSection(s))
                                }
                                NavTarget::NewFolder => {
                                    resp.tour_anchor(crate::tour_ui::Anchor::SnippetsNewFolder)
                                }
                                _ => resp,
                            };
                            // The arrow in front of a folder with sub-folders folds and unfolds
                            // them; it is its own button, reachable with Tab too.
                            let mut folded_now = false;
                            if let (Some(collapsed), NavTarget::Folder(fid), SidebarMode::Full) =
                                (e.fold, e.target, mode)
                            {
                                let at = resp.rect.left() + 12.0 + 8.0;
                                let hit = Rect::from_center_size(
                                    pos2(at, resp.rect.top() + tok::SIDEBAR_ITEM_H / 2.0),
                                    vec2(20.0, tok::SIDEBAR_ITEM_H - 4.0),
                                );
                                let chev =
                                    ui.interact(hit, resp.id.with("fold"), egui::Sense::click());
                                let label = if collapsed {
                                    tf("Show the sub-folders of {}", &[&e.label])
                                } else {
                                    tf("Hide the sub-folders of {}", &[&e.label])
                                };
                                chev.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::Button,
                                        true,
                                        label.clone(),
                                    )
                                });
                                if chev.clicked() {
                                    out.toggled = Some(fid);
                                    folded_now = true;
                                }
                                folds.push((resp.id, fid, collapsed));
                            }
                            if resp.clicked() && !folded_now {
                                out.activated = Some(e.target);
                            }
                            if e.current || resp.has_focus() {
                                keep = Some(resp.rect);
                            }
                            ids.push(resp.id);
                            out.items.push((e.target, resp.rect));
                        }
                    });
            });
        // More below the last visible row: the list fades into the panel there, so a list that
        // is cut (Settings at 680 points, #412) says so beyond its thin scroll handle.
        th::bottom_fade_keeping(ui, &scrolled, pal.sidebar, keep);
    });
    let ppp = ui.ctx().pixels_per_point();
    ui.painter().hline(
        full.x_range(),
        line_y,
        Stroke::new(1.0 / ppp, pal.border_subtle),
    );
    ui.scope_builder(UiBuilder::new().max_rect(foot), |ui| {
        let resp = match mode {
            // What a click does, as the old pill said.
            SidebarMode::Full => widgets::saving_row(ui, saving).on_hover_text(if saving {
                t("Click to stop saving new copies")
            } else {
                t("Click to save new copies again")
            }),
            SidebarMode::Rail => {
                ui.vertical_centered(|ui| widgets::saving_rail(ui, saving))
                    .inner
            }
        };
        let resp = crate::tour_ui::TourAnchor::tour_anchor(
            th::Hint::hint_label(resp, crate::keymap::shown("window.pause")),
            crate::tour_ui::Anchor::SavingSwitch,
        );
        if resp.clicked() {
            out.toggle_saving = true;
        }
        ids.push(resp.id);
        out.saving = resp.rect;
    });
    ui.ctx().data_mut(|d| {
        d.insert_temp(sidebar_ids_key(), ids);
        d.insert_temp(sidebar_folds_key(), folds);
    });
    out
}

// ------------------------------------------------------------------ the status bar (§5.3)

/// What the status bar shows.
#[derive(Clone, Debug, Default)]
pub struct StatusModel {
    /// The left text and whether it is the last-copy line (`text_secondary`) rather than the key
    /// hint (`text_tertiary`).
    pub left: Option<(String, bool)>,
    /// The global shortcut ("" when none is set).
    pub hotkey: String,
}

/// Where the status bar put its parts.
#[derive(Clone, Copy, Debug)]
pub struct StatusOut {
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the layout test"))]
    pub left: Rect,
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests only"))]
    pub right: Rect,
    /// The keyboard button's place: drawn last (`status_button`), so Tab reaches it last.
    pub button: Rect,
    /// The Help button's place, left of the keyboard button (docs/specs/tours.md §5.7): drawn
    /// just before it (`help_button`).
    pub help: Rect,
}

/// The status bar's contents: on the right "Open from any app", the global shortcut's keycaps
/// and room for the Help and keyboard buttons; on the left the last-copy line or the key hint,
/// cut with "…" where it would meet the right side.
pub fn status_contents(ui: &mut Ui, m: &StatusModel) -> StatusOut {
    let pal = th::pal(ui.ctx());
    let bar = ui.available_rect_before_wrap();
    let mut button = Rect::NOTHING;
    let mut help = Rect::NOTHING;
    let right = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(bar)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                // The two buttons 4 apart, the rest 8.
                ui.spacing_mut().item_spacing.x = tok::SPACE[1];
                let size = vec2(tok::CONTROL_H, tok::CONTROL_H);
                button = ui.allocate_exact_size(size, Sense::hover()).0;
                ui.spacing_mut().item_spacing.x = tok::SPACE[2];
                help = ui.allocate_exact_size(size, Sense::hover()).0;
                if !m.hotkey.is_empty() {
                    let keys = ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.x = tok::SPACE[0];
                        for k in crate::views::hotkey_keys(&m.hotkey).iter().rev() {
                            widgets::keycap(ui, k);
                        }
                    });
                    let label = ui.label(
                        egui::RichText::new(t("Open from any app"))
                            .font(th::font_at(ui.ctx(), Step::Caption, Weight::Regular))
                            .color(pal.text_tertiary),
                    );
                    crate::tour_ui::register_rect(
                        ui,
                        crate::tour_ui::Anchor::StatusHotkey,
                        keys.response.rect.union(label.rect),
                    );
                }
                ui.min_rect()
            },
        )
        .inner;
    let mut left = Rect::from_min_size(bar.left_center(), vec2(0.0, 0.0));
    if let Some((text, last_copy)) = &m.left {
        let room = right.left() - tok::SPACE[3] - bar.left();
        let color = if *last_copy {
            pal.text_secondary
        } else {
            pal.text_tertiary
        };
        left = th::text_elided(
            ui.painter(),
            bar.left_center(),
            Align2::LEFT_CENTER,
            text,
            th::font_at(ui.ctx(), Step::Caption, Weight::Regular),
            color,
            room.max(0.0),
        );
    }
    StatusOut {
        left,
        right,
        button,
        help,
    }
}

/// The status bar's 32 × 32 Help button (docs/specs/tours.md §5.7): a ghost icon button with
/// the 6-point dot while there is something to see (`dot`: a tour not announced yet, or one
/// left halfway). Its tooltip names its key: F1, or ⌘? on a Mac.
pub fn help_button(ui: &mut Ui, rect: Rect, dot: bool) -> Response {
    let pal = th::pal(ui.ctx());
    let resp = ui.interact(rect, ui.scope_id().with("status-help"), Sense::click());
    let hover = th::fade(
        ui.ctx(),
        resp.id.with("hover"),
        resp.hovered(),
        tok::MOTION_FAST,
    );
    let r = th::control_radius();
    let p = ui.painter();
    if hover > 0.0 {
        p.rect_filled(
            rect,
            CornerRadius::same(r),
            th::alpha(pal.hover, (255.0 * hover) as u8),
        );
    }
    let fg = th::lerp(pal.text_secondary, pal.text_primary, hover);
    crate::icons::paint_at(p, Icon::Help, rect.center(), 16.0, fg);
    if dot {
        widgets::update_dot(p, rect.center() + vec2(7.0, -7.0));
    }
    let name = if dot {
        format!(
            "{}, {}",
            t("Help and tours"),
            t("new tours, or one to finish")
        )
    } else {
        t("Help and tours").to_string()
    };
    th::accessible(ui, &resp, rect, r, egui::Role::Button, &name, None);
    let tip = match crate::keymap::shown("window.help") {
        Some(keys) => crate::i18n::tf("Help and tours ({})", &[&keys]),
        None => t("Help and tours").to_string(),
    };
    crate::tour_ui::TourAnchor::tour_anchor(
        resp.on_hover_text(tip)
            .on_hover_cursor(egui::CursorIcon::PointingHand),
        crate::tour_ui::Anchor::StatusHelpButton,
    )
}

/// The 32 × 32 "Show keyboard shortcuts" button at the right end of the status bar; `on` while
/// the strip is pinned open by it (`selected` fill, `accent_text` icon).
pub fn status_button(ui: &mut Ui, rect: Rect, on: bool) -> Response {
    let pal = th::pal(ui.ctx());
    let resp = ui.interact(rect, ui.scope_id().with("status-keyboard"), Sense::click());
    let hover = th::fade(
        ui.ctx(),
        resp.id.with("hover"),
        resp.hovered(),
        tok::MOTION_FAST,
    );
    let r = th::control_radius();
    let p = ui.painter();
    if on {
        p.rect_filled(rect, CornerRadius::same(r), pal.selected);
    } else if hover > 0.0 {
        p.rect_filled(
            rect,
            CornerRadius::same(r),
            th::alpha(pal.hover, (255.0 * hover) as u8),
        );
    }
    let fg = if on {
        pal.accent_text
    } else {
        th::lerp(pal.text_secondary, pal.text_primary, hover)
    };
    crate::icons::paint_at(p, Icon::Keyboard, rect.center(), 16.0, fg);
    let name = t("Show keyboard shortcuts");
    th::accessible(ui, &resp, rect, r, egui::Role::Button, name, None);
    if on {
        resp.ctx
            .accesskit_node_builder(resp.id, |n| n.set_toggled(egui::accesskit::Toggled::True));
    }
    resp.on_hover_text(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The left text of the status bar: the last-copy line for `LAST_COPY_SECS` after a copy,
/// otherwise the key hint on a list screen, and nothing on Settings.
pub fn status_left(
    tab: Tab,
    last: &crate::store::LastCopy,
    now: u64,
    auto_paste: bool,
) -> Option<(String, bool)> {
    let fresh = last.at > 0
        && now.saturating_sub(last.at) < LAST_COPY_SECS
        && (last.app.is_some() || !last.reason.is_empty());
    if fresh {
        let app = last
            .app
            .clone()
            .unwrap_or_else(|| t("an unknown app").to_string());
        let text = if last.saved {
            tf("Last copy: from {} — saved", &[&app])
        } else {
            tf(
                "Last copy: from {} — not saved ({})",
                &[&app, &t(last.reason)],
            )
        };
        return Some((text, true));
    }
    if tab == Tab::Settings {
        return None;
    }
    let hint = crate::i18n::tf(
        if auto_paste {
            "{} to move, {} to paste"
        } else {
            "{} to move, {} to copy"
        },
        &[
            &crate::keymap::pair_or_none("list.up", "list.down"),
            &crate::keymap::key_or_none("list.use"),
        ],
    );
    Some((hint, false))
}

/// How long the last-copy line stays in the status bar, in seconds.
pub const LAST_COPY_SECS: u64 = 6;

// ------------------------------------------------------------------ the shortcut strip (§5.3)

/// The shortcut strip over the bottom of `content` (from the sidebar's right edge to the window's,
/// just above the status bar): an `Area`, so it never changes the size of what is under it. At
/// most a quarter of the window high; what doesn't fit scrolls. (The tests' plain strip; the app
/// draws it with its extras, `strip_overlay_with`.)
#[cfg(test)]
pub fn strip_overlay(ctx: &egui::Context, content: Rect, lines: &[(String, &'static str)]) -> Rect {
    strip_overlay_with(ctx, content, lines, &StripExtras::default()).rect
}

/// What the strip shows besides its lines.
#[derive(Clone, Copy, Debug, Default)]
pub struct StripExtras<'a> {
    /// A note after the title ("⌘ + number pastes that row"), on the list screens.
    pub note: Option<&'a str>,
    /// A button at the right ("All shortcuts…", in the pop-up) instead of the quiet "Full list:
    /// Settings → Shortcuts".
    pub link: Option<&'a str>,
    /// Exactly this many columns (the pop-up's two), instead of as many as fit; then every line
    /// shows (no quarter-of-the-window cap: keep such a list short).
    pub columns: Option<usize>,
}

/// The strip as drawn: where it is, and whether its button was pressed.
pub struct StripOut {
    pub rect: Rect,
    pub link: bool,
}

/// The note after the strip's title on a list screen: "⌘ + number pastes that row" (Ctrl
/// outside the Mac; "copies" when pasting isn't automatic).
pub fn strip_note(auto_paste: bool) -> String {
    let key = th::os_word(th::Word::Command);
    if auto_paste {
        tf("{} + number pastes that row", &[&key])
    } else {
        tf("{} + number copies that row", &[&key])
    }
}

/// The strip over the bottom of `content` with its extras (the window's, or the pop-up's six keys
/// in two columns with "All shortcuts…", spec §6.9).
pub fn strip_overlay_with(
    ctx: &egui::Context,
    content: Rect,
    lines: &[(String, &'static str)],
    extras: &StripExtras,
) -> StripOut {
    let pal = th::pal(ctx);
    let margin = Margin::symmetric(16, 8);
    let inner_w = content.width() - margin.sum().x;
    let max_h = crate::keys::strip_max_body(ctx.content_rect().height());
    // As many columns as show every label whole (#411): a narrow window gets fewer, and a long
    // label wraps onto a second line. The pop-up's few keys are in the columns it asks for.
    let plan = match extras.columns {
        Some(n) => crate::keys::StripPlan::with_columns(ctx, lines, inner_w, n),
        None => crate::keys::StripPlan::new(ctx, lines, inner_w),
    };
    let body_h = match extras.columns {
        // Every line shows (no quarter-of-the-window cap: keep such a list short).
        Some(_) => plan.total_h(),
        None => plan.body_height(max_h),
    };
    let frame = egui::Frame::new()
        .fill(pal.raised)
        .stroke(Stroke::new(
            1.0,
            if pal.theme == th::ColorTheme::HighContrast {
                pal.border_control
            } else {
                pal.border_subtle
            },
        ))
        .inner_margin(margin);
    let mut link = false;
    let mut link_rect = None;
    let rect = egui::Area::new(egui::Id::unique("shortcut-strip"))
        .order(egui::Order::Middle)
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(content.left_bottom())
        .constrain(false)
        .interactable(!strip_click_through(ctx))
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(inner_w);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.label(
                        egui::RichText::new(t("Keyboard shortcuts"))
                            .font(th::font_at(ctx, Step::Label, Weight::Medium))
                            .color(pal.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        match extras.link {
                            Some(text) => {
                                let r = widgets::text_button(ui, text, None);
                                link = r.clicked();
                                link_rect = Some(r.rect);
                            }
                            None => {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(t("Full list: Settings → Shortcuts"))
                                            .font(th::font_at(ctx, Step::Caption, Weight::Regular))
                                            .color(pal.text_tertiary),
                                    )
                                    .truncate(),
                                );
                            }
                        }
                        if let Some(note) = extras.note {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(note)
                                            .font(th::font_at(ctx, Step::Caption, Weight::Regular))
                                            .color(pal.text_tertiary),
                                    )
                                    .truncate(),
                                );
                            });
                        }
                    });
                });
                egui::ScrollArea::vertical()
                    .id_salt("shortcut-strip-scroll")
                    .min_scrolled_height(body_h)
                    .max_height(body_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| crate::keys::shortcut_grid(ui, lines, &plan));
            });
        })
        .response
        .rect;
    ctx.data_mut(|d| d.insert_temp::<Option<Rect>>(strip_link_key(), link_rect));
    StripOut { rect, link }
}

fn strip_link_key() -> egui::Id {
    egui::Id::unique("shortcut-strip-link")
}

/// Does the strip let the pointer through to the rows under it? While ⌘ (Ctrl) is held, which
/// is how the strip is usually shown: a ⌘-click is meant for the row under the pointer (it
/// copies that row only), never for the strip, which is only a list of keys. Its one control,
/// the pop-up's "All shortcuts…", still takes the click when the pointer is on it. Without ⌘
/// (the strip pinned open by the status bar's button) the strip keeps the pointer as before, so
/// its list can be scrolled.
fn strip_click_through(ctx: &egui::Context) -> bool {
    let (command, pointer) = ctx.input(|i| (i.modifiers.command, i.pointer.latest_pos()));
    let on_link = ctx
        .data(|d| d.get_temp::<Option<Rect>>(strip_link_key()))
        .flatten()
        .zip(pointer)
        .is_some_and(|(r, p)| r.contains(p));
    command && !on_link
}

fn strip_reserve_key() -> egui::Id {
    egui::Id::unique("shortcut-strip-reserve")
}

/// How much of the bottom of the content the strip covers (its height on the last frame it was
/// drawn; 0 while it is hidden). The scroll areas under it end with this much empty room and
/// reveal their selection this far above their bottom, so nothing they hold is out of reach
/// while the strip shows; their own size never changes (spec §5.3).
pub fn strip_reserve(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(strip_reserve_key()))
        .unwrap_or(0.0)
}

/// Note how much the strip covers (0: hidden). A change asks for one more frame, so the scroll
/// areas drawn before the strip pick it up at once.
/// Returns true when it changed.
pub fn set_strip_reserve(ctx: &egui::Context, h: f32) -> bool {
    let changed = (strip_reserve(ctx) - h).abs() > 0.5;
    if changed {
        ctx.data_mut(|d| d.insert_temp(strip_reserve_key(), h));
        ctx.request_repaint();
    }
    changed
}

/// The empty room at the end of a scroll area's content while the strip shows.
pub fn pad_for_strip(ui: &mut Ui) {
    let h = strip_reserve(ui.ctx());
    if h > 0.0 {
        ui.allocate_space(vec2(0.0, h));
    }
}

/// Scroll `rect` into view so that it ends above the strip (a plain `scroll_to_rect` while the
/// strip is hidden).
pub fn reveal_above_strip(ui: &Ui, rect: Rect) {
    let h = strip_reserve(ui.ctx());
    ui.scroll_to_rect(
        Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y + h)),
        None,
    );
}

// ------------------------------------------------------------------ the narrow pop-up buttons (§5.3)

/// A pop-up button in the narrow layout: icon, the current choice, a count, a chevron; 32 high,
/// `width` wide, in the field look. `name` is read out.
fn popup_button(
    ui: &mut Ui,
    icon: Icon,
    text: &str,
    count: Option<usize>,
    width: f32,
    name: &str,
) -> Response {
    let pal = th::pal(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(width, tok::CONTROL_H), Sense::click());
    let hover = th::fade(
        ui.ctx(),
        resp.id.with("hover"),
        resp.hovered(),
        tok::MOTION_FAST,
    );
    let r = th::control_radius();
    let p = ui.painter();
    p.rect_filled(
        rect,
        CornerRadius::same(r),
        th::lerp(pal.surface, pal.hover, hover),
    );
    p.rect_stroke(
        rect,
        CornerRadius::same(r),
        Stroke::new(tok::STROKE_CONTROL, pal.border_control),
        StrokeKind::Inside,
    );
    crate::icons::paint_at(
        p,
        icon,
        pos2(rect.left() + 12.0 + 8.0, rect.center().y),
        16.0,
        pal.text_secondary,
    );
    crate::icons::paint_at(
        p,
        Icon::ChevronDown,
        pos2(rect.right() - 12.0 - 8.0, rect.center().y),
        16.0,
        pal.text_secondary,
    );
    let mut right = rect.right() - 12.0 - 16.0 - 8.0;
    if let Some(n) = count.filter(|n| *n > 0) {
        right = p
            .text(
                pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                n.to_string(),
                th::font_at(ui.ctx(), Step::Caption, Weight::Regular),
                pal.text_tertiary,
            )
            .left()
            - 8.0;
    }
    let x = rect.left() + 12.0 + 24.0;
    th::text_elided(
        p,
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        th::font_at(ui.ctx(), Step::Body, Weight::Regular),
        pal.text_primary,
        right - x,
    );
    th::accessible(ui, &resp, rect, r, egui::Role::ComboBox, name, None);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The menu of a pop-up button: one item per sidebar child, the chosen one ticked.
fn popup_menu(button: &Response, entries: &[NavEntry]) -> Option<NavTarget> {
    let mut chosen = None;
    let pal = th::pal(&button.ctx);
    egui::Popup::menu(button)
        .frame(widgets::menu_frame(&pal))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(button.rect.width().max(240.0));
            for e in entries {
                if e.target == NavTarget::NewFolder {
                    widgets::menu_separator(ui);
                }
                if let Some(h) = &e.heading {
                    widgets::menu_heading(ui, h);
                }
                let right = match (&e.second, e.count.filter(|n| *n > 0)) {
                    (Some(s), Some(n)) => Some(format!("{n}   {s}")),
                    (Some(s), None) => Some(s.clone()),
                    (None, Some(n)) => Some(n.to_string()),
                    (None, None) => e.hint.clone(),
                };
                let flags = widgets::MenuFlags {
                    checked: (e.target != NavTarget::NewFolder).then_some(e.current),
                    ..Default::default()
                };
                // A sub-folder is named with its folder: the menu has no indent.
                if widgets::menu_item(ui, Some(e.icon), &e.path, right.as_deref(), flags).clicked()
                {
                    chosen = Some(e.target);
                    ui.close();
                }
            }
        });
    chosen
}

/// The width of a pop-up button showing `label` and `count`: its icon, the label, the count, the
/// chevron and the padding.
pub fn popup_button_width(ui: &Ui, label: &str, count: Option<usize>) -> f32 {
    let w = |text: String, step| {
        ui.painter()
            .layout_no_wrap(
                text,
                th::font_at(ui.ctx(), step, Weight::Regular),
                egui::Color32::PLACEHOLDER,
            )
            .size()
            .x
    };
    let count_w = count
        .filter(|n| *n > 0)
        .map_or(0.0, |n| w(n.to_string(), Step::Caption) + 8.0);
    (12.0 + 24.0 + w(label.to_string(), Step::Body) + 8.0 + count_w + 16.0 + 12.0).ceil()
}

// ------------------------------------------------------------------ the app's side

impl ShelfApp {
    /// The sidebar's mode for this window.
    pub(crate) fn sidebar_mode(&self, ctx: &egui::Context) -> SidebarMode {
        sidebar_mode_for_width(ctx.content_rect().width())
    }

    fn nav_sel(&self) -> NavSel {
        NavSel {
            tab: self.tab,
            filter: self.history.filter,
            snip_all: self.snippets.all,
            sel_folder: self.snippets.sel_folder,
            section: self.settings.section,
        }
    }

    /// Choose a sidebar item (or one of a narrow pop-up button's items).
    pub(crate) fn choose(&mut self, target: NavTarget) {
        let mut sel = self.nav_sel();
        let fx = sel.apply(target);
        self.tab = sel.tab;
        self.history.filter = sel.filter;
        self.snippets.all = sel.snip_all;
        self.snippets.sel_folder = sel.sel_folder;
        self.settings.section = sel.section;
        if fx.focus_search {
            self.history.focus_search = true;
        }
        if fx.reset_selection {
            match target {
                NavTarget::Filter(_) => self.history.selected = None,
                _ => self.snippets.sel_snippet = None,
            }
        }
        if fx.stop_recording {
            self.recorder.key = None;
        }
        if fx.new_folder {
            self.new_folder();
        }
        // A filter chosen in the sidebar or the narrow filter button (tours spec §3.5).
        if let NavTarget::Filter(f) = target {
            self.tours.observe(crate::tours::TourEvent::FilterChosen(f));
        }
    }

    /// Everything the sidebar shows, from the store and the screens' state.
    pub(crate) fn nav_model(&self) -> NavModel {
        let update = self.update_available().is_some();
        let s = self.store.lock_or_recover();
        let filter_counts = Filter::ALL
            .iter()
            .map(|f| (*f, s.clips.iter().filter(|c| f.matches(c)).count()))
            .collect();
        // The folders shown, in tree order: a folded folder hides its sub-folders (its count
        // then takes theirs in).
        let folders = crate::folder_tree::visible(&s.folders)
            .into_iter()
            .map(|f| {
                let subs = crate::folder_tree::children(&s.folders, f.id);
                let mut count = f.snippets.len();
                if f.collapsed {
                    count += subs.iter().map(|x| x.snippets.len()).sum::<usize>();
                }
                FolderInfo {
                    id: f.id,
                    name: crate::folder_tree::display_name(f),
                    count,
                    hotkey: f.hotkey.clone(),
                    enabled: f.enabled,
                    depth: u8::from(f.parent.is_some()),
                    fold: (!subs.is_empty()).then_some(f.collapsed),
                    loose: f.loose,
                    path: crate::folder_tree::pick_label(&s.folders, f.id),
                    kept: crate::folder_tree::kept_from_ai(&s.folders, f.id),
                    made_by_ai: f.made_by_ai(),
                }
            })
            .collect();
        NavModel {
            tab: self.tab,
            filter: self.history.filter,
            filter_counts,
            folders,
            all_hotkey: s.settings.hotkey_snippets.clone(),
            snip_all: self.snippets.all || s.folders.is_empty(),
            sel_folder: self
                .snippets
                .sel_folder
                .or_else(|| s.folders.first().map(|f| f.id)),
            secrets: s.secrets.len(),
            section: self.settings.section,
            update,
        }
    }

    /// The sidebar (or rail) on the left of the window.
    pub(crate) fn sidebar(&mut self, ui: &mut Ui, mode: SidebarMode) {
        let pal = th::pal(ui.ctx());
        let entries = nav_entries(&self.nav_model());
        let (saving, icons) = {
            let s = self.store.lock_or_recover();
            (!s.paused, s.settings.tab_icons)
        };
        let keys = self.recorder.key.is_none() && !self.dialog_open();
        // Another Settings section (a key, a link, a tour) brings its row into view; the list
        // is longer than the window is high at the default height (#412).
        let shown_section = egui::Id::unique("sidebar-section-shown");
        let section = (self.tab == Tab::Settings).then_some(self.settings.section);
        let reveal_section = section.is_some()
            && ui
                .ctx()
                .data(|d| d.get_temp::<Option<Section>>(shown_section))
                != Some(section);
        ui.ctx().data_mut(|d| d.insert_temp(shown_section, section));
        // The rail collapse animates the width (none with Reduce motion).
        let w = th::follow(
            ui.ctx(),
            egui::Id::unique("sidebar-width"),
            mode.width(),
            tok::MOTION_SLOW,
        );
        let fill = th::glass_fill(&pal, th::Panel::Sidebar, th::prefs(ui.ctx()).glass);
        let mut out = SidebarOut::default();
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(w)
            .frame(egui::Frame::new().fill(fill).inner_margin(mode.margin()))
            .show(ui, |ui| {
                out = sidebar_contents(
                    ui,
                    &entries,
                    mode,
                    saving,
                    icons,
                    keys,
                    std::mem::take(&mut self.snippets.reveal_folder) || reveal_section,
                );
                // The hairline on its right edge.
                let ppp = ui.ctx().pixels_per_point();
                let m = mode.margin();
                let r = egui::Rect::from_min_max(
                    ui.max_rect().min - vec2(m.left as f32, m.top as f32),
                    ui.max_rect().max + vec2(m.right as f32, m.bottom as f32),
                );
                ui.painter().with_clip_rect(r).vline(
                    r.right() - 0.5 / ppp,
                    r.y_range(),
                    Stroke::new(1.0 / ppp, pal.border_subtle),
                );
            });
        self.shell.content_left = w;
        // Where the folders are, for a snippet dropped on one (#249).
        let rects: Vec<(u64, Rect)> = out
            .items
            .iter()
            .filter(|(_, r)| r.intersects(out.list_clip))
            .filter_map(|(t, r)| match t {
                NavTarget::Folder(id) => Some((*id, *r)),
                _ => None,
            })
            .collect();
        ui.ctx()
            .data_mut(|d| d.insert_temp(folder_rects_key(), rects));
        if let Some(id) = out.toggled {
            self.toggle_fold(id);
        }
        if let Some(target) = out.activated {
            self.choose(target);
        }
        if out.toggle_saving {
            self.toggle_saving(ui.ctx(), false);
        }
    }

    /// Pause or resume saving new copies (the Saving row, ⌥⌘P). The shortcut says what happened
    /// in a toast, as it always did; the row shows it.
    /// Pause is a real privacy control: in practice mode it pauses real saving too, and the
    /// practice store shows the same (docs/specs/tours.md §4.2).
    pub(crate) fn toggle_saving(&mut self, ctx: &egui::Context, toast: bool) {
        let paused = {
            let mut s = self.real_store().lock_or_recover();
            s.paused = !s.paused;
            s.paused
        };
        self.store.lock_or_recover().paused = paused;
        self.tours
            .observe(crate::tours::TourEvent::SavingToggled(paused));
        if toast {
            let msg = if paused {
                "Paused: new copies aren't saved"
            } else {
                "Saving copies again"
            };
            self.toasts.info(ctx, t(msg));
        }
    }

    /// The status bar under everything. Returns where the Help and keyboard buttons go.
    pub(crate) fn status_bar(&mut self, ui: &mut Ui) -> (Rect, Rect) {
        let pal = th::pal(ui.ctx());
        let practising = self.practising();
        let model = {
            let s = self.store.lock_or_recover();
            StatusModel {
                // Practice mode says so in place of "Last copy…" (docs/specs/tours.md §5.6).
                left: if practising {
                    Some((t("Practice mode — sample items only").to_string(), false))
                } else {
                    status_left(
                        self.tab,
                        &s.last_copy,
                        crate::store::now_secs(),
                        crate::app::pastes_on_choosing(s.settings.auto_paste),
                    )
                },
                hotkey: s.settings.hotkey_history.clone(),
            }
        };
        if model.left.as_ref().is_some_and(|(_, last)| *last) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
        let mut buttons = (Rect::NOTHING, Rect::NOTHING);
        egui::Panel::bottom("status")
            .exact_size(tok::STATUS_H)
            .frame(egui::Frame::new().fill(pal.sidebar).inner_margin(Margin {
                left: 12,
                right: 4,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| {
                let ppp = ui.ctx().pixels_per_point();
                let r = ui.max_rect();
                ui.painter().with_clip_rect(r.expand(1.0)).hline(
                    r.x_range().expand(16.0),
                    r.top() + 0.5 / ppp,
                    Stroke::new(1.0 / ppp, pal.border_subtle),
                );
                let out = status_contents(ui, &model);
                buttons = (out.help, out.button);
            });
        buttons
    }

    /// The shortcut strip over `content`: while ⌘ / Ctrl is held past the hold delay (when that
    /// is on in Settings → Shortcuts) or while the keyboard button is on. Never over a dialog or
    /// a recording box.
    pub(crate) fn shortcut_strip(&mut self, ctx: &egui::Context, content: Rect) {
        if self.dialog_open() || self.recorder.key.is_some() {
            let _ = set_strip_reserve(ctx, 0.0);
            th::set_hint_block(ctx, None);
            return;
        }
        let held = th::hint_prefs(ctx).1 && th::command_held(ctx) && {
            let now = ctx.input(|i| i.time);
            th::hints_forced()
                || match th::hold(ctx).strip_in(now) {
                    None => false,
                    Some(left) if left > 0.0 => {
                        ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                            left.min(0.1),
                        ));
                        false
                    }
                    Some(_) => true,
                }
        };
        if !held && !self.shell.strip_on {
            let _ = set_strip_reserve(ctx, 0.0);
            th::set_hint_block(ctx, None);
            return;
        }
        let (auto_paste, shift_deletes) = {
            let s = self.store.lock_or_recover();
            (
                crate::app::pastes_on_choosing(s.settings.auto_paste),
                s.settings.shift_paste_deletes,
            )
        };
        // The list screens' note: the number keys paste the rows (whose keycaps show now).
        let note = (self.tab != Tab::Settings).then(|| strip_note(auto_paste));
        let extras = StripExtras {
            note: note.as_deref(),
            ..Default::default()
        };
        let strip = strip_overlay_with(
            ctx,
            content,
            &crate::keys::strip_lines(self.tab, false, auto_paste, shift_deletes),
            &extras,
        )
        .rect;
        // No badge or keycap is drawn over the strip (#69 review: ⌘8, ⌘9 sat on it).
        th::set_hint_block(ctx, Some(strip));
        // The strip just appeared (or changed height): the selected row moves above it.
        if set_strip_reserve(ctx, strip.height()) {
            self.shell.scroll_to_sel = true;
        }
    }

    /// History in the narrow layout: the filter button beside the search field.
    pub(crate) fn filter_button(&mut self, ui: &mut Ui, width: f32) {
        let entries: Vec<NavEntry> = nav_entries(&self.nav_model())
            .into_iter()
            .filter(|e| matches!(e.target, NavTarget::Filter(_)))
            .collect();
        let Some(cur) = entries.iter().find(|e| e.current).or(entries.first()) else {
            return;
        };
        let name = format!("{}: {}", t("Filter"), cur.name);
        let resp = popup_button(ui, Icon::Funnel, &cur.label, cur.count, width, &name)
            .tour_anchor(crate::tour_ui::Anchor::NarrowFilterButton);
        if let Some(target) = popup_menu(&resp, &entries) {
            self.choose(target);
        }
    }

    /// The width `filter_button` needs for the current filter.
    pub(crate) fn filter_button_width(&self, ui: &Ui) -> f32 {
        let entries: Vec<NavEntry> = nav_entries(&self.nav_model())
            .into_iter()
            .filter(|e| matches!(e.target, NavTarget::Filter(_)))
            .collect();
        entries
            .iter()
            .find(|e| e.current)
            .or(entries.first())
            .map_or(0.0, |e| popup_button_width(ui, &e.label, e.count))
    }

    /// Snippets in the narrow layout: the folder pop-up button above the list.
    pub(crate) fn folder_button(&mut self, ui: &mut Ui) {
        let entries: Vec<NavEntry> = nav_entries(&self.nav_model())
            .into_iter()
            .filter(|e| {
                matches!(
                    e.target,
                    NavTarget::AllSnippets | NavTarget::Folder(_) | NavTarget::NewFolder
                )
            })
            .collect();
        let Some(cur) = entries.iter().find(|e| e.current).or(entries.first()) else {
            return;
        };
        let icon = if cur.target == NavTarget::AllSnippets {
            Icon::Stack
        } else {
            Icon::Folder
        };
        let name = format!("{}: {}", t("Folder"), cur.name);
        let resp = popup_button(
            ui,
            icon,
            &cur.path.clone(),
            cur.count,
            ui.available_width(),
            &name,
        );
        // In the narrow layout New folder is in this pop-up.
        let resp = crate::tour_ui::TourAnchor::tour_anchor(
            resp,
            crate::tour_ui::Anchor::SnippetsNewFolder,
        );
        if let Some(target) = popup_menu(&resp, &entries) {
            self.choose(target);
        }
    }

    /// Settings in the narrow layout: the section pop-up button, which stands in for the page
    /// title (#413). Returns the row it took, where the section keys' hint goes.
    pub(crate) fn section_button(&mut self, ui: &mut Ui) -> Rect {
        let entries: Vec<NavEntry> = nav_entries(&self.nav_model())
            .into_iter()
            .filter(|e| matches!(e.target, NavTarget::Section(_)))
            .collect();
        let Some(cur) = entries.iter().find(|e| e.current).or(entries.first()) else {
            return Rect::NOTHING;
        };
        let pal = th::pal(ui.ctx());
        let mut chosen = None;
        let row = ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(t("Settings"))
                    .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                    .color(pal.text_secondary),
            );
            let name = format!("{}: {}", t("Settings section"), cur.name);
            let resp = popup_button(
                ui,
                cur.icon,
                &cur.label.clone(),
                None,
                260.0f32.min(ui.available_width()),
                &name,
            );
            chosen = popup_menu(&resp, &entries);
        });
        if let Some(target) = chosen {
            self.choose(target);
        }
        row.response.rect
    }
}

impl ShelfApp {
    /// The status bar's Help and keyboard buttons, drawn after the screens so Tab reaches them
    /// last: Help (which opens Settings → Help), then the keyboard button.
    pub(crate) fn status_buttons(&mut self, ui: &mut Ui, (help, keyboard): (Rect, Rect)) {
        if help.is_positive() {
            let dot = self.help_dot();
            let clicked = ui
                .scope_builder(UiBuilder::new().max_rect(help), |ui| {
                    help_button(ui, help, dot).clicked()
                })
                .inner;
            if clicked {
                self.open_help();
            }
        }
        if !keyboard.is_positive() {
            return;
        }
        let on = self.shell.strip_on;
        let clicked = ui
            .scope_builder(UiBuilder::new().max_rect(keyboard), |ui| {
                status_button(ui, keyboard, on)
                    .tour_anchor(crate::tour_ui::Anchor::StatusKeysButton)
                    .clicked()
            })
            .inner;
        if clicked {
            self.shell.strip_on = !self.shell.strip_on;
            if self.shell.strip_on {
                self.tours.observe(crate::tours::TourEvent::StripOpened);
            }
        }
    }
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests;
