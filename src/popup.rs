//! Quick pop-up: when the shortcut is pressed (and Settings → General says so), the window turns
//! into a small borderless list — search, pick, paste, gone — like a menu. Ideas from Maccy:
//! a preview panel with details, search modes with highlighted matches, app icons, color
//! swatches, picture thumbnails, keys to pin / delete / preview, and a footer.

use crate::theme::Named as _;
use crate::app::{How, Pick, ShelfApp};
use crate::platform;
use crate::store::{self, Clip, ClipData, Highlight, PopupPosition};
use crate::theme::{self as th, alpha, anim, lerp};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, Margin, Modifiers, RichText, Sense, Stroke, ViewportCommand,
    pos2, vec2,
};

const LIST_W: f32 = 420.0;
const PREVIEW_W: f32 = 360.0;
const POPUP_H: f32 = 480.0;
const FULL_MIN: egui::Vec2 = egui::Vec2::new(620.0, 420.0);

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
    pub copy_only: bool,
    pub esc: bool,
    pub tab: bool,
    pub pin: bool,
    pub delete: bool,
    pub show: bool,
    pub secret: bool,
    pub preview: bool,
    pub clear: bool,
    pub settings: bool,
    pub quick: Option<usize>,
}

impl PopupKeys {
    /// How many keys were pressed (for tests: one key, one action).
    #[cfg(test)]
    fn count(&self) -> usize {
        let flags = [
            self.up, self.down, self.enter, self.copy_only, self.esc, self.tab, self.pin, self.delete, self.show,
            self.secret, self.preview, self.clear, self.settings,
        ];
        flags.iter().filter(|f| **f).count() + self.quick.is_some() as usize
    }
}

/// Read the pop-up's keys. They are the window's (#31): ⌘P pin, ⌘⌫ or Delete delete, ⌘I show /
/// hide, ⌘S Save to Secrets (Ctrl outside the Mac). The old Maccy-style ⌥P and ⌥⌫ still work,
/// unlisted. The delete keys are left to the search box while there is text in it (#60). Runs
/// before the box is drawn, so taking a key here keeps it from the text.
pub(crate) fn take_popup_keys(ctx: &egui::Context, search: &str) -> PopupKeys {
    // "Clear history" first: egui matches ⌘⌫ against ⌥⌘⌫ too (extra ⌥ and ⇧ are ignored).
    let (clear_mods, clear_key) = crate::app::clear_keys();
    let clear = ctx.input_mut(|i| i.consume_key(clear_mods, clear_key));
    let delete = crate::app::take_list_keys(
        ctx,
        popup_search_id(),
        search,
        &[(Modifiers::COMMAND, Key::Backspace), (Modifiers::ALT, Key::Backspace), (Modifiers::NONE, Key::Delete)],
    );
    let keys = ctx.input_mut(|i| {
        let mut k = PopupKeys {
            clear,
            delete,
            up: i.consume_key(Modifiers::NONE, Key::ArrowUp),
            down: i.consume_key(Modifiers::NONE, Key::ArrowDown),
            copy_only: i.consume_key(Modifiers::COMMAND, Key::Enter),
            enter: i.consume_key(Modifiers::NONE, Key::Enter),
            esc: i.consume_key(Modifiers::NONE, Key::Escape),
            tab: i.consume_key(Modifiers::NONE, Key::Tab),
            pin: i.consume_key(Modifiers::COMMAND, Key::P) | i.consume_key(Modifiers::ALT, Key::P),
            show: i.consume_key(Modifiers::COMMAND, Key::I),
            secret: i.consume_key(Modifiers::COMMAND, Key::S),
            preview: i.consume_key(Modifiers::CTRL, Key::Space),
            settings: i.consume_key(Modifiers::COMMAND, Key::Comma),
            quick: None,
        };
        let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        for (n, key) in digits.iter().enumerate() {
            if i.consume_key(Modifiers::COMMAND, *key) {
                k.quick = Some(n);
            }
        }
        k
    });
    if keys.up || keys.down {
        crate::keys::keep_focus(ctx);
    }
    keys
}

pub fn popup_size(preview: bool) -> egui::Vec2 {
    vec2(if preview { LIST_W + PREVIEW_W } else { LIST_W }, POPUP_H)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PopupTab {
    History,
    Snippets,
}

pub struct Popup {
    pub tab: PopupTab,
    pub search: String,
    pub sel: usize,
    /// The pop-up has had keyboard focus at least once (so losing it means "dismiss").
    pub focus_seen: bool,
    pub focus_search: bool,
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
/// menu-bar icon), it doesn't move, so it can never jump onto a screen beside it.
pub fn side_shift(outer: egui::Rect, screen: Option<egui::Rect>) -> f32 {
    let Some(s) = screen.filter(|s| s.contains(outer.center())) else { return 0.0 };
    let over = outer.right() + PREVIEW_W - (s.right() - 8.0);
    if over <= 0.0 { 0.0 } else { -over.min((outer.left() - s.left()).max(0.0)) }
}

/// Is it time to open the side panel with the snippet's description?
pub fn description_due(has_description: bool, delay_secs: u32, rested: f64) -> bool {
    has_description && delay_secs > 0 && rested >= delay_secs as f64
}

/// One pickable line in the pop-up.
#[derive(Clone)]
enum Entry {
    Clip(Clip),
    Snippet { id: u64, folder: String, title: String, content: String, image: bool, lang: Option<crate::code::Lang>, description: String },
}

/// Text with the matched parts highlighted, on one line of at most `max_w` points that ends in
/// "…" when the text is longer (#33: titles used to be cut off mid-letter).
fn highlighted(text: &str, query: &str, st: &store::Settings, base: Color32, hi: Color32, size: f32, max_w: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font = FontId::proportional(size);
    let plain = egui::TextFormat { font_id: font.clone(), color: base, ..Default::default() };
    let ranges = if st.highlight == Highlight::Off || query.trim().is_empty() {
        Vec::new()
    } else {
        crate::search::find(text, query, st.search_mode).unwrap_or_default()
    };
    let mut at = 0;
    for r in ranges {
        if r.start < at || r.end > text.len() || !text.is_char_boundary(r.start) || !text.is_char_boundary(r.end) {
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

fn color_code(text: &str) -> Option<Color32> {
    let t = text.trim();
    let hex = t.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

impl ShelfApp {
    /// Turn the window into the quick pop-up, placed as chosen in Settings.
    /// Open the pop-up showing only one snippet folder (its own shortcut was pressed).
    pub(crate) fn open_popup_folder(&mut self, ctx: &egui::Context, folder: u64) {
        self.popup_folder = Some(folder);
        self.open_popup(ctx, PopupTab::Snippets);
    }

    pub(crate) fn open_popup(&mut self, ctx: &egui::Context, tab: PopupTab) {
        if self.popup.is_none() {
            // Remember where the full window was, to put it back later.
            self.saved_geom = ctx.input(|i| i.viewport().outer_rect).or(self.saved_geom);
        }
        let (preview, position, last) = {
            let s = self.store.lock().unwrap();
            (s.settings.popup_preview, s.settings.popup_position, s.settings.popup_last_pos)
        };
        let size = popup_size(preview && std::env::var_os("CLIPCRAFT_POPUP_DESC").is_none());
        let folder = self.popup_folder.take();
        self.popup = Some(Popup {
            tab,
            search: String::new(),
            sel: 0,
            focus_seen: false,
            focus_search: true,
            preview,
            folder,
            rest_key: None,
            rest_since: ctx.input(|i| i.time),
            auto_side: false,
            side_shift: 0.0,
        });
        // For check pictures: start on the first snippet that has a description.
        if std::env::var_os("CLIPCRAFT_POPUP_DESC").is_some() {
            if let Some(p) = self.popup.as_mut() {
                p.tab = PopupTab::Snippets;
                p.preview = false;
            }
            let at = self.popup_entries().iter().position(|e| matches!(e, Entry::Snippet { description, .. } if !description.is_empty()));
            if let (Some(at), Some(p)) = (at, self.popup.as_mut()) {
                p.sel = at;
            }
        }
        // For check pictures: start on the first item shown as code.
        if self.screenshot.is_some() && std::env::var_os("CLIPCRAFT_SELECT_CODE").is_some() {
            let at = self.popup_entries().iter().position(|e| matches!(e, Entry::Clip(c) if c.lang.is_some()));
            if let (Some(at), Some(p)) = (at, self.popup.as_mut()) {
                p.sel = at;
            }
        }
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(300.0, 260.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        if self.screenshot.is_some() {
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        let ppp = ctx.pixels_per_point();
        let screen = platform::screen_under_cursor(ppp);
        let monitor = ctx.input(|i| i.viewport().monitor_size);
        let center_of = |r: egui::Rect| pos2(r.center().x - size.x / 2.0, r.center().y - size.y / 2.0);
        let at = match position {
            PopupPosition::Cursor => platform::cursor_position(ppp).map(|p| platform::place_near(p, size, screen)),
            PopupPosition::ScreenCenter => screen.map(center_of),
            PopupPosition::LastPosition => last.map(|(x, y)| pos2(x, y)).or_else(|| screen.map(center_of)),
            PopupPosition::MenuIcon => self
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
        self.popup_show_in = 2;
        ctx.request_repaint();
    }

    /// Put the full window's frame, size and place back (the pop-up is gone).
    pub(crate) fn restore_full_layout(&mut self, ctx: &egui::Context) {
        let Some(closed) = self.popup.take() else { return };
        // Remember where the pop-up was ("Last position"). A side panel that opened on its own
        // may have pushed the window left from the screen's edge; that push is not part of where
        // the person put it.
        if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
            let mut s = self.store.lock().unwrap();
            let x = r.min.x - if closed.auto_side { closed.side_shift } else { 0.0 };
            s.settings.popup_last_pos = Some((x, r.min.y));
            s.dirty = true;
        }
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(FULL_MIN));
        let rect = self.saved_geom.unwrap_or(egui::Rect::from_min_size(pos2(120.0, 120.0), vec2(900.0, 600.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(rect.size().max(FULL_MIN)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(rect.min));
    }

    /// Close the pop-up: step aside (focus goes back to the app you were in) and restore the window.
    pub(crate) fn dismiss_popup(&mut self, ctx: &egui::Context) {
        self.hide_window(ctx);
        self.restore_full_layout(ctx);
    }

    /// Open the full ClipCraft window (leaving pop-up mode if needed).
    pub(crate) fn show_full(&mut self, ctx: &egui::Context) {
        self.restore_full_layout(ctx);
        platform::show(ctx);
    }

    fn popup_entries(&self) -> Vec<Entry> {
        let Some(pp) = &self.popup else { return Vec::new() };
        let q = pp.search.trim().to_string();
        let s = self.store.lock().unwrap();
        match pp.tab {
            PopupTab::History => {
                let ordered: Vec<&Clip> = s.ordered();
                let mut out: Vec<Entry> = ordered
                    .iter()
                    .filter(|c| c.pinned && self.query_match(c, &q))
                    .map(|c| Entry::Clip((*c).clone()))
                    .collect();
                out.extend(
                    ordered.iter().filter(|c| !c.pinned && self.query_match(c, &q)).map(|c| Entry::Clip((*c).clone())),
                );
                out
            }
            PopupTab::Snippets => s
                .folders
                .iter()
                // One folder when it was opened by that folder's shortcut, else every folder that is on.
                .filter(|f| match pp.folder {
                    Some(id) => f.id == id,
                    None => f.enabled,
                })
                .flat_map(|f| {
                    f.snippets.iter().map(move |sn| Entry::Snippet {
                        id: sn.id,
                        folder: f.name.clone(),
                        title: sn.title.clone(),
                        content: sn.content.clone(),
                        image: sn.image.is_some(),
                        lang: sn.lang,
                        description: sn.description.clone(),
                    })
                })
                .filter(|e| match e {
                    // Title, folder, text and description, as on the Snippets screen (#33).
                    Entry::Snippet { folder, title, content, description, .. } => {
                        crate::search::matches(title, &q, self.search_mode)
                            || crate::search::matches(folder, &q, self.search_mode)
                            || crate::search::matches(content, &q, self.search_mode)
                            || (!description.is_empty() && crate::search::matches(description, &q, self.search_mode))
                    }
                    _ => true,
                })
                .collect(),
        }
    }

    /// ⌘I / "Show": a saved secret's value or a hidden item's text, for a few seconds.
    fn toggle_shown(&mut self, ctx: &egui::Context, c: &Clip) {
        match c.secret_id() {
            Some(sid) => self.toggle_secret_shown(ctx, sid),
            None if c.sensitive.is_some() => self.toggle_reveal(ctx, c.id),
            None => {}
        }
    }

    fn popup_pick(&mut self, ctx: &egui::Context, entry: Entry, how: How) {
        let paste = how == How::Paste || (how == How::Use && self.store.lock().unwrap().settings.auto_paste);
        // Use it (pasting steps aside so it lands in the app you were using), make sure the
        // pop-up is out of the way, then put the full window back behind the scenes.
        match entry {
            Entry::Clip(c) => self.pick(ctx, Pick::Clip(c.id), how),
            Entry::Snippet { id, .. } => self.pick(ctx, Pick::Snippet(id), how),
        }
        if !paste {
            self.hide_window(ctx);
        }
        self.restore_full_layout(ctx);
    }

    fn set_popup_preview(&mut self, ctx: &egui::Context, on: bool) {
        // The side panel may already be open on its own (showing a description).
        let now = ctx.input(|i| i.time);
        let mut was_wide = false;
        if let Some(pp) = &mut self.popup {
            was_wide = pp.preview || pp.auto_side;
            pp.preview = on;
            pp.auto_side = false;
            // Closed by hand: a description comes back only after the wait, not at once.
            pp.rest_since = now;
        }
        {
            let mut s = self.store.lock().unwrap();
            s.settings.popup_preview = on;
            s.touch();
        }
        if was_wide != on {
            self.resize_popup_side(ctx, on);
        }
    }

    /// Open or close the pop-up's side panel on its own (to show a snippet's description),
    /// without changing the "preview panel" setting.
    fn set_popup_auto_side(&mut self, ctx: &egui::Context, on: bool) {
        let Some(pp) = &mut self.popup else { return };
        if pp.preview || pp.auto_side == on {
            return;
        }
        pp.auto_side = on;
        self.resize_popup_side(ctx, on);
    }

    /// Make room for the side panel, or take it away. The panel is on the right, as in the full
    /// window (#33), so the window grows to the right and the list stays under the pointer;
    /// only near the right edge of the screen does it move left, and back when the panel closes.
    fn resize_popup_side(&mut self, ctx: &egui::Context, on: bool) {
        let size = popup_size(on);
        let screen = platform::screen_under_cursor(ctx.pixels_per_point());
        if let (Some(r), Some(pp)) = (ctx.input(|i| i.viewport().outer_rect), self.popup.as_mut()) {
            let dx = if on { side_shift(r, screen) } else { -pp.side_shift };
            pp.side_shift = if on { dx } else { 0.0 };
            if dx != 0.0 {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(r.min.x + dx, r.min.y)));
            }
        }
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    }

    pub(crate) fn popup_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = th::pal(ctx);
        let st = {
            let s = self.store.lock().unwrap();
            self.secret_names = s.secrets.iter().map(|x| (x.id, x.name.clone())).collect();
            s.settings.clone()
        };
        let entries = self.popup_entries();
        let n = entries.len();

        // ---------------------------------------------------------------- keys
        let search_text = self.popup.as_ref().map(|p| p.search.clone()).unwrap_or_default();
        let keys = take_popup_keys(ctx, &search_text);
        let PopupKeys { up, down, enter, copy_only: cmd_enter, esc, tab: tab_key, quick, .. } = keys;
        // Search field hidden: still let typing filter the list.
        if !st.popup_show_search {
            let typed: String = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None })
                    .collect()
            });
            let back = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace));
            if let Some(pp) = &mut self.popup {
                if !typed.is_empty() {
                    pp.search.push_str(&typed);
                    pp.sel = 0;
                }
                if back {
                    pp.search.pop();
                    pp.sel = 0;
                }
            }
        }
        let mut scroll_sel = false;
        if let Some(pp) = &mut self.popup {
            if down && n > 0 {
                pp.sel = (pp.sel + 1).min(n - 1);
                scroll_sel = true;
            }
            if up {
                pp.sel = pp.sel.saturating_sub(1);
                scroll_sel = true;
            }
            if tab_key {
                pp.tab = if pp.tab == PopupTab::History { PopupTab::Snippets } else { PopupTab::History };
                pp.sel = 0;
            }
            pp.sel = pp.sel.min(n.saturating_sub(1));
        }
        if esc {
            if self.popup.as_ref().is_some_and(|p| !p.search.is_empty()) {
                if let Some(pp) = &mut self.popup {
                    pp.search.clear();
                }
            } else {
                self.dismiss_popup(ctx);
                return;
            }
        }
        let sel = self.popup.as_ref().map(|p| p.sel).unwrap_or(0);
        let selected: Option<Entry> = entries.get(sel).cloned();
        // A snippet's description opens in the side panel once the selection has rested on it
        // for the time set in Settings → Pop-up; moving on closes it again.
        {
            let now = ctx.input(|i| i.time);
            let (key, has_desc) = match &selected {
                Some(Entry::Snippet { id, description, .. }) => (Some(*id), !description.trim().is_empty()),
                Some(Entry::Clip(c)) => (Some(c.id), false),
                None => (None, false),
            };
            let delay = if std::env::var_os("CLIPCRAFT_POPUP_DESC").is_some() { 1 } else { st.popup_desc_secs };
            let mut rested = self.popup.as_mut().map(|p| p.rest(key, now)).unwrap_or(0.0);
            if std::env::var("CLIPCRAFT_POPUP_DESC").is_ok_and(|v| v != "wait") {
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
            let on = !self.popup.as_ref().is_some_and(|p| p.preview);
            self.set_popup_preview(ctx, on);
        }
        if let Some(Entry::Clip(c)) = &selected {
            if keys.pin {
                self.toggle_pin(c.id);
            }
            if keys.show {
                self.toggle_shown(ctx, c);
            }
            if keys.secret && c.secret_id().is_none() && c.text().is_some() {
                // The dialog belongs to the full window.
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
        let mut pick: Option<(usize, How)> = None;
        if let Some(k) = quick {
            if k < n {
                pick = Some((k, How::Use));
            }
        }
        if (enter || cmd_enter) && n > 0 {
            pick = Some((sel, if enter { How::Use } else { How::CopyOnly }));
        }

        // ---------------------------------------------------------------- layout
        let preview_on = self.popup.as_ref().is_some_and(|p| p.preview);
        let side_on = self.popup.as_ref().is_some_and(|p| p.preview || p.auto_side);
        let query = self.popup.as_ref().map(|p| p.search.clone()).unwrap_or_default();
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, CornerRadius::ZERO, pal.bg1);
        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, pal.hair_strong), egui::StrokeKind::Inside);
        let mut open_full = false;
        let mut action: Option<&'static str> = None;

        // The shortcuts strip (while ⌘ is held), docked at the bottom like in the full window.
        self.shortcut_card(ui, true);
        if side_on {
            egui::Panel::right("popup-preview")
                .exact_size(PREVIEW_W)
                .resizable(false)
                .frame(egui::Frame::new().fill(alpha(pal.bg0, 200)).inner_margin(Margin::same(12)))
                .show(ui, |ui| self.popup_preview(ui, ctx, selected.as_ref(), &st));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::same(10)))
            .show(ui, |ui| {
                // Header: logo, History / Snippets, search, preview toggle, open the full app.
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    th::gradient_rrect(ui.painter(), r, 5.0, pal.primary, pal.secret);
                    let tab = self.popup.as_ref().map(|p| p.tab).unwrap_or(PopupTab::History);
                    let only_folder = self.popup.as_ref().and_then(|p| p.folder);
                    let folder_name = only_folder.and_then(|id| {
                        self.store.lock().unwrap().folders.iter().find(|f| f.id == id).map(|f| f.name.clone())
                    });
                    for (t, label) in [(PopupTab::History, "History"), (PopupTab::Snippets, "Snippets")] {
                        let on = tab == t && !(t == PopupTab::Snippets && folder_name.is_some());
                        if th::chip(ui, on, label, None, pal.primary).clicked() {
                            if let Some(pp) = &mut self.popup {
                                pp.tab = t;
                                pp.folder = None;
                                pp.sel = 0;
                                pp.focus_search = true;
                            }
                        }
                    }
                    if let (Some(name), PopupTab::Snippets) = (&folder_name, tab) {
                        // The folder this pop-up was opened for.
                        th::chip_icon(ui, true, Some(crate::icons::Icon::Folder), name, None, pal.primary);
                    }
                    // Named, not icons alone (#36): the pop-up is used from the keyboard, where a
                    // tooltip never shows. "Preview" is lit while the side panel is open.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if th::chip_icon(ui, false, Some(crate::icons::Icon::Expand), "Window", None, pal.primary).on_hover_text(crate::i18n::t("Open the full ClipCraft window")).clicked() {
                            open_full = true;
                        }
                        let tip = if cfg!(target_os = "macos") { crate::i18n::t("Preview (⌃Space)") } else { crate::i18n::t("Preview (Ctrl+Space)") };
                        if crate::theme::Hint::hint(th::chip_icon(ui, preview_on, Some(crate::icons::Icon::Sidebar), "Preview", None, pal.primary), "⌃", "Space").on_hover_text(tip).clicked() {
                            action = Some("preview");
                        }
                    });
                });
                ui.add_space(6.0);
                let show_field = st.popup_show_search || !query.is_empty();
                if show_field {
                    if let Some(pp) = &mut self.popup {
                        let hint = match st.search_mode {
                            store::SearchMode::Exact => crate::i18n::t("Type to search"),
                            store::SearchMode::Fuzzy => crate::i18n::t("Type to search (fuzzy)"),
                            store::SearchMode::Regex => crate::i18n::t("Type a pattern"),
                            store::SearchMode::Mixed => crate::i18n::t("Type to search"),
                        };
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut pp.search)
                                .id(popup_search_id())
                                .hint_text(hint)
                                .desired_width(f32::INFINITY)
                                .margin(Margin::symmetric(8, 5)),
                        );
                        if pp.focus_search && st.popup_show_search {
                            r.request_focus();
                            pp.focus_search = false;
                        }
                        if r.changed() {
                            pp.sel = 0;
                        }
                    }
                    ui.add_space(6.0);
                }
                let footer_h = if st.popup_show_footer { 64.0 } else { 20.0 };
                let list_h = ui.available_height() - footer_h;
                let list = egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
                    if entries.is_empty() {
                        ui.add_space(20.0);
                        let tab = self.popup.as_ref().map(|p| p.tab).unwrap_or(PopupTab::History);
                        let (icon, title, helper) = match (query.trim().is_empty(), tab) {
                            (false, _) => (crate::icons::Icon::Search, crate::i18n::tf("Nothing matches “{}”", &[&query.trim()]), String::new()),
                            (true, PopupTab::History) => (
                                crate::icons::Icon::Clipboard,
                                crate::i18n::t("Nothing copied yet").to_string(),
                                crate::i18n::t("Copy anything in any app and it shows up here.").to_string(),
                            ),
                            (true, PopupTab::Snippets) => (
                                crate::icons::Icon::Snippet,
                                crate::i18n::t("No snippets here yet").to_string(),
                                crate::i18n::t("Make them on the Snippets screen of the full window.").to_string(),
                            ),
                        };
                        let mut clear = false;
                        crate::views::empty_state(ui, icon, if query.trim().is_empty() { pal.primary } else { pal.weak }, &title, &helper, |ui| {
                            if !query.trim().is_empty() && crate::theme::ghost_button(ui, "Clear search", false).clicked() {
                                clear = true;
                            }
                        });
                        if clear {
                            if let Some(pp) = &mut self.popup {
                                pp.search.clear();
                                pp.sel = 0;
                                pp.focus_search = true;
                            }
                        }
                    }
                    for (i, e) in entries.iter().enumerate() {
                        let resp = self.popup_row(ui, ctx, e, i, i == sel, &query, &st);
                        if i == sel && scroll_sel {
                            resp.scroll_to_me(None);
                        }
                        if resp.hovered() && ctx.input(|inp| inp.pointer.delta() != egui::Vec2::ZERO) {
                            if let Some(pp) = &mut self.popup {
                                pp.sel = i;
                            }
                        }
                        if resp.clicked() {
                            // ⌘-click copies only, like Maccy.
                            let cmd = ctx.input(|inp| inp.modifiers.command);
                            pick = Some((i, if cmd { How::CopyOnly } else { How::Use }));
                        }
                    }
                });
                // The row cut off at the bottom fades out, so the list says it goes on (#36).
                th::bottom_fade_to(ui, &list, pal.bg1);
                if st.popup_show_footer {
                    // No "Clear history…" here any more (#33): it is one slip away from the most
                    // used rows. It stays on its keys, in the menu-bar menu and in the window.
                    ui.separator();
                    let mac = cfg!(target_os = "macos");
                    for (label, key, id) in [
                        (crate::i18n::t("Open ClipCraft"), "", "open"),
                        (crate::i18n::t("Settings…"), if mac { "⌘," } else { "Ctrl+," }, "settings"),
                    ] {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                        let h = anim(ctx, resp.id.with("h"), resp.hovered(), 0.08);
                        if h > 0.0 {
                            ui.painter().rect_filled(r, CornerRadius::same(6), alpha(pal.primary, (26.0 * h) as u8));
                        }
                        ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.5), pal.text);
                        ui.painter().text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, key, FontId::proportional(11.0), pal.weak);
                        th::accessible(ui, &resp, r, 6, egui::Role::Button, label, None);
                        if resp.clicked() {
                            action = Some(id);
                        }
                    }
                } else {
                    // Enter pastes, or only copies, as in the main window (#27); the item keys are
                    // the window's (#31).
                    let hint = match (cfg!(target_os = "macos"), self.store.lock().unwrap().settings.auto_paste) {
                        (true, true) => crate::i18n::t("⏎ paste · ⌘⏎ copy only · ⌘P pin · ⌘⌫ delete · ⌃Space preview · esc"),
                        (true, false) => crate::i18n::t("⏎ copy · ⌘P pin · ⌘⌫ delete · ⌃Space preview · esc"),
                        (false, true) => crate::i18n::t("Enter paste · Ctrl+Enter copy only · Ctrl+P pin · Ctrl+⌫ delete · Ctrl+Space preview"),
                        (false, false) => crate::i18n::t("Enter copy · Ctrl+P pin · Ctrl+⌫ delete · Ctrl+Space preview"),
                    };
                    ui.label(RichText::new(hint).size(11.0).color(pal.weak));
                }
            });

        match action {
            Some("preview") => self.set_popup_preview(ctx, !preview_on),
            Some("open") => {
                self.show_full(ctx);
                return;
            }
            Some("settings") => {
                self.tab = crate::app::Tab::Settings;
                self.show_full(ctx);
                return;
            }
            _ => {}
        }
        if open_full {
            self.show_full(ctx);
            return;
        }
        if let Some((i, how)) = pick {
            if let Some(e) = entries.into_iter().nth(i) {
                self.popup_pick(ctx, e, how);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn popup_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        e: &Entry,
        i: usize,
        selected: bool,
        query: &str,
        st: &store::Settings,
    ) -> egui::Response {
        let pal = th::pal(ctx);
        let is_img = matches!(e, Entry::Clip(c) if c.is_image());
        let h_row = if is_img { (st.popup_image_height as f32).clamp(24.0, 120.0) + 8.0 } else { 30.0 * th::density(ctx) };
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h_row), Sense::click());
        let h = anim(ctx, resp.id.with("h"), selected, 0.08);
        let p = ui.painter().clone();
        if h > 0.0 {
            p.rect_filled(rect, CornerRadius::same(8), alpha(pal.primary, (30.0 * h) as u8));
            let bar = egui::Rect::from_center_size(pos2(rect.left() + 1.5, rect.center().y), vec2(3.0, 16.0 * h));
            p.rect_filled(bar, CornerRadius::same(2), pal.primary);
        }
        let cy = rect.center().y;
        // ⌘1–9 hint for the first nine.
        if i < 9 {
            let hint = if cfg!(target_os = "macos") { format!("⌘{}", i + 1) } else { format!("Ctrl+{}", i + 1) };
            p.text(pos2(rect.right() - 8.0, cy), Align2::RIGHT_CENTER, hint, FontId::monospace(11.0), pal.weak);
        }
        let mut x = rect.left() + 8.0;
        let mut title_col = pal.text;
        let title: String = match e {
            Entry::Clip(c) => {
                // Leading glyph: the source app's icon (if asked), else the kind badge.
                let icon = if st.popup_app_icons && c.secret_id().is_none() {
                    c.source.as_ref().and_then(|a| self.app_icon(ctx, &a.path))
                } else {
                    None
                };
                // The orange timer badge is the leading glyph only for plain text without an app icon.
                let timer_badge = matches!((&c.data, &icon), (ClipData::Text(_), None)) && c.secret_id().is_none();
                match (&c.data, icon) {
                    (ClipData::Secret { .. }, _) => {
                        th::kind_badge(&p, pos2(x + 12.0, cy), crate::icons::Icon::Lock, pal.secret);
                        title_col = pal.secret_text;
                    }
                    (_, Some(tex)) => {
                        let r = egui::Rect::from_center_size(pos2(x + 12.0, cy), vec2(20.0, 20.0));
                        p.image(tex.id(), r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    (ClipData::Image { .. }, None) => th::kind_badge(&p, pos2(x + 12.0, cy), crate::icons::Icon::Image, pal.primary),
                    (ClipData::Text(_), None) if c.expires_at.is_some() => th::kind_badge(&p, pos2(x + 12.0, cy), crate::icons::Icon::Timer, pal.temp),
                    (ClipData::Text(_), None) if c.sensitive.is_some() => th::kind_badge(&p, pos2(x + 12.0, cy), crate::icons::Icon::Eye, pal.temp),
                    (ClipData::Text(_), None) if c.lang.is_some() => th::kind_badge(&p, pos2(x + 12.0, cy), crate::icons::Icon::Code, pal.primary),
                    (ClipData::Text(_), None) => th::kind_badge(&p, pos2(x + 12.0, cy), crate::icons::Icon::Text, pal.primary),
                }
                // A temporary item keeps a small timer mark whatever the leading glyph is (#33).
                if c.expires_at.is_some() && !timer_badge {
                    let at = pos2(x + 21.0, cy + 7.0);
                    p.circle_filled(at, 6.5, pal.bg1);
                    p.circle_filled(at, 5.5, pal.temp);
                    crate::icons::paint_at(&p, crate::icons::Icon::Timer, at, 8.0, pal.bg1);
                }
                x += 30.0;
                if c.pinned {
                    crate::icons::paint_at(&p, crate::icons::Icon::Pin, pos2(x + 6.0, cy), 12.0, pal.pinned);
                    x += 18.0;
                }
                let revealed = self.reveal.contains_key(&c.id);
                if c.sensitive.is_some() && !revealed {
                    title_col = pal.weak;
                }
                // Picture thumbnail, at the height chosen in Settings.
                if c.is_image() {
                    if let Some(tex) = self.texture_for(ctx, c.id) {
                        let th_h = (st.popup_image_height as f32).clamp(24.0, 120.0);
                        let sz = tex.size_vec2();
                        let s = (th_h / sz.y).min(160.0 / sz.x);
                        let r = egui::Rect::from_min_size(pos2(x, cy - sz.y * s / 2.0), sz * s);
                        p.image(tex.id(), r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        x += sz.x * s + 8.0;
                    }
                }
                // Color swatch for color codes.
                if st.popup_color_swatch && c.sensitive.is_none() {
                    if let Some(col) = c.text().and_then(color_code) {
                        let r = egui::Rect::from_center_size(pos2(x + 7.0, cy), vec2(14.0, 14.0));
                        p.rect_filled(r, CornerRadius::same(3), col);
                        p.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.0, pal.hair_strong), egui::StrokeKind::Inside);
                        x += 20.0;
                    }
                }
                let t = crate::views::clip_title(c, st, revealed, &self.secret_names);
                if c.secret_id().is_some() { format!("{t}  ••••••") } else { t }
            }
            Entry::Snippet { id, folder, title, image, lang, .. } => {
                let icon = if *image {
                    crate::icons::Icon::Image
                } else if lang.is_some() {
                    crate::icons::Icon::Code
                } else {
                    crate::icons::Icon::Snippet
                };
                th::kind_badge(&p, pos2(x + 12.0, cy), icon, pal.primary);
                x += 30.0;
                if *image {
                    if let Some(tex) = self.texture_for(ctx, *id) {
                        let sz = tex.size_vec2();
                        let s = ((rect.height() - 6.0) / sz.y).min(80.0 / sz.x);
                        let r = egui::Rect::from_min_size(pos2(x, cy - sz.y * s / 2.0), sz * s);
                        p.image(tex.id(), r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        x += sz.x * s + 8.0;
                    }
                }
                // Inside a single folder the folder name would only repeat.
                if self.popup.as_ref().is_some_and(|p| p.folder.is_some()) { title.clone() } else { format!("{folder} › {title}") }
            }
        };
        // Code items carry a small language tag before the shortcut hint.
        let lang = match e {
            Entry::Clip(c) if c.sensitive.is_none() => c.lang,
            Entry::Snippet { lang, .. } => *lang,
            _ => None,
        };
        let mut right = rect.right() - 48.0;
        if let Some(l) = lang {
            right = crate::code::paint_tag(&p, pos2(right, cy), l, &pal) - 8.0;
        }
        // Snippets with a description carry a small mark (the description opens beside the list).
        if matches!(e, Entry::Snippet { description, .. } if !description.trim().is_empty()) {
            crate::icons::paint_at(&p, crate::icons::Icon::Info, pos2(right - 7.0, cy), 13.0, if selected { pal.primary } else { pal.weak });
            right -= 22.0;
        }
        let clip = egui::Rect::from_min_max(pos2(x, rect.top()), pos2(right, rect.bottom()));
        // Highlight matches (never inside hidden items, whose title is only their kind).
        let q = if matches!(e, Entry::Clip(c) if c.sensitive.is_some()) { "" } else { query };
        let job = highlighted(&title, q, st, lerp(title_col, pal.strong, h), pal.primary, 13.0, right - x);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        p.with_clip_rect(clip).galley(pos2(x, cy - galley.size().y / 2.0), galley, pal.text);
        let spoken = match e {
            Entry::Clip(c) => crate::views::spoken_title(c, st, self.reveal.contains_key(&c.id), &self.secret_names),
            Entry::Snippet { .. } => title,
        };
        th::accessible(ui, &resp, rect, 8, egui::Role::ListBoxOption, &spoken, Some(selected));
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// Side panel: the selected item in full, its details, and pin / delete.
    fn popup_preview(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, e: Option<&Entry>, st: &store::Settings) {
        let pal = th::pal(ctx);
        let Some(e) = e else {
            ui.centered_and_justified(|ui| ui.label(RichText::new(crate::i18n::t("Nothing selected")).color(pal.weak)));
            return;
        };
        match e {
            Entry::Snippet { id, folder, title, content, image, lang, description } => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{folder} › {title}")).strong().color(pal.strong));
                    if let Some(l) = lang {
                        crate::views::badge(ui, l.name(), pal.primary);
                    }
                });
                ui.add_space(6.0);
                if !description.trim().is_empty() {
                    // What the snippet is for, first.
                    egui::Frame::new()
                        .fill(alpha(pal.primary, 16))
                        .stroke(Stroke::new(1.0, alpha(pal.primary, 70)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                crate::icons::show(ui, crate::icons::Icon::Info, 13.0, pal.primary);
                                ui.label(RichText::new(crate::i18n::t("Description")).size(11.5).strong().color(pal.primary));
                            });
                            ui.add_space(2.0);
                            egui::ScrollArea::vertical().id_salt("popup-description").max_height(150.0).show(ui, |ui| {
                                ui.add(egui::Label::new(RichText::new(description.trim()).size(13.0).color(pal.text)).wrap());
                            });
                        });
                    ui.add_space(8.0);
                }
                if *image {
                    if let Some(tex) = self.texture_for(ctx, *id) {
                        let sz = tex.size_vec2();
                        let s = (ui.available_width() / sz.x).min((ui.available_height() - 20.0).max(60.0) / sz.y).min(1.0);
                        ui.image((tex.id(), sz * s));
                    }
                } else {
                    let max_h = (ui.available_height() - 20.0).max(60.0);
                    preview_box(ui, &pal, |ui| {
                        egui::ScrollArea::vertical().id_salt("popup-snippet").max_height(max_h).show(ui, |ui| match lang {
                            Some(l) => {
                                let job = crate::code::highlight(content, *l, &pal, 12.5, ui.available_width());
                                ui.add(egui::Label::new(job).wrap());
                            }
                            None => {
                                ui.add(egui::Label::new(RichText::new(content).monospace().size(12.5)).wrap());
                            }
                        });
                    });
                }
            }
            Entry::Clip(c) => {
                // Actions: show / hide, pin, delete, with the window's keys (#31).
                let secret_shown = match c.secret_id() {
                    Some(sid) => self.revealed_secret.as_ref().filter(|(x, _)| *x == sid).map(|(_, v)| v.clone()),
                    None => None,
                };
                let revealed = self.reveal.contains_key(&c.id) || secret_shown.is_some();
                let can_show = c.secret_id().is_some() || c.sensitive.is_some();
                ui.horizontal(|ui| {
                    let kind = match (&c.data, c.sensitive) {
                        (ClipData::Image { .. }, _) => "Picture".to_string(),
                        (ClipData::Secret { .. }, _) => "Secret".to_string(),
                        (_, Some(k)) => k.label().to_string(),
                        _ if c.lang.is_some() => "Code".to_string(),
                        _ => "Text".to_string(),
                    };
                    ui.label(RichText::new(crate::i18n::t(&kind)).strong().color(pal.strong));
                    if let (Some(l), None) = (c.lang, c.sensitive) {
                        crate::views::badge(ui, l.name(), pal.primary);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        use crate::theme::{Hint, sc};
                        if th::ghost_icon(ui, Some(crate::icons::Icon::Trash), "", true).hint("⌘", "⌫").on_hover_text(crate::i18n::tf("Delete ({})", &[&sc("⌘", "⌫")])).named(crate::i18n::t("Delete")).clicked() {
                            self.delete_clip(ctx, c.id);
                        }
                        let pin = if c.pinned { crate::i18n::t("Unpin") } else { "" };
                        if th::ghost_icon(ui, Some(crate::icons::Icon::Pin), pin, false).hint("⌘", "P").on_hover_text(crate::i18n::tf("Pin or unpin ({})", &[&sc("⌘", "P")])).clicked() {
                            self.toggle_pin(c.id);
                        }
                        if can_show {
                            let label = if revealed { crate::i18n::t("Hide") } else { crate::i18n::t("Show") };
                            if th::ghost_icon(ui, Some(crate::icons::Icon::Eye), label, false).hint("⌘", "I").on_hover_text(crate::i18n::tf("Show or hide ({})", &[&sc("⌘", "I")])).clicked() {
                                self.toggle_shown(ctx, c);
                            }
                            let shown_at = match c.secret_id() {
                                Some(_) if secret_shown.is_some() => Some(self.secret_shown_at),
                                _ => self.reveal.get(&c.id).copied(),
                            };
                            if let Some(at) = shown_at {
                                crate::views::reveal_ring(ui, at);
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                let max_h = ui.available_height() - 120.0;
                match &c.data {
                    ClipData::Image { .. } => {
                        if let Some(tex) = self.texture_for(ctx, c.id) {
                            let sz = tex.size_vec2();
                            let s = (ui.available_width() / sz.x).min(max_h.max(60.0) / sz.y).min(1.0);
                            ui.image((tex.id(), sz * s));
                        }
                    }
                    ClipData::Secret { secret_id } => {
                        let name = self.secret_names.get(secret_id).cloned().unwrap_or_default();
                        preview_box(ui, &pal, |ui| {
                            ui.horizontal(|ui| {
                                crate::icons::show(ui, crate::icons::Icon::Lock, 14.0, pal.secret);
                                ui.label(RichText::new(name.clone()).color(pal.secret_text));
                            });
                            match &secret_shown {
                                Some(v) => {
                                    ui.add(egui::Label::new(RichText::new(v).monospace().color(pal.text)).wrap());
                                }
                                None => {
                                    ui.label(RichText::new("••••••••••••").monospace().color(pal.weak));
                                }
                            }
                        });
                    }
                    ClipData::Text(t) => {
                        let shown = match c.sensitive {
                            Some(k) if st.mask_sensitive && !revealed => store::mask(t, k),
                            _ => t.clone(),
                        };
                        preview_box(ui, &pal, |ui| {
                            egui::ScrollArea::vertical().max_height(max_h.max(60.0)).show(ui, |ui| match (c.lang, c.sensitive) {
                                (Some(l), None) => {
                                    let job = crate::code::highlight(&shown, l, &pal, 12.5, ui.available_width());
                                    ui.add(egui::Label::new(job).wrap());
                                }
                                _ => {
                                    ui.add(egui::Label::new(if st.mono_previews { RichText::new(shown).monospace().size(12.5) } else { RichText::new(shown).size(13.5) }).wrap());
                                }
                            });
                        });
                    }
                }
                ui.add_space(8.0);
                // Details, like Maccy: application, size, first / last copy, number of copies.
                egui::Grid::new("popup-details").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    let label = |ui: &mut egui::Ui, t: &str| {
                        ui.label(RichText::new(crate::i18n::t(t)).size(11.5).color(pal.weak));
                    };
                    let value = |ui: &mut egui::Ui, t: String| {
                        ui.label(RichText::new(t).size(11.5).color(pal.text));
                    };
                    if let Some(app) = &c.source {
                        label(ui, "Application");
                        ui.horizontal(|ui| {
                            if let Some(tex) = self.app_icon(ctx, &app.path) {
                                ui.image((tex.id(), vec2(14.0, 14.0)));
                            }
                            value(ui, app.name.clone());
                        });
                        ui.end_row();
                    }
                    match &c.data {
                        ClipData::Image { width, height } => {
                            label(ui, "Dimensions");
                            value(ui, format!("{width}×{height}"));
                            ui.end_row();
                        }
                        ClipData::Text(t) if c.sensitive.is_none() => {
                            label(ui, "Size");
                            value(ui, crate::views::text_size(t, false));
                            ui.end_row();
                        }
                        _ => {}
                    }
                    if c.first_copied > 0 {
                        label(ui, "First copy");
                        value(ui, store::shown_date(c.first_copied));
                        ui.end_row();
                    }
                    label(ui, "Last copy");
                    value(ui, store::shown_date(c.created));
                    ui.end_row();
                    label(ui, "Copies");
                    value(ui, c.copies.max(1).to_string());
                    ui.end_row();
                    if c.uses > 0 {
                        label(ui, "Pasted");
                        value(ui, crate::i18n::tf("{} times", &[&c.uses]));
                        ui.end_row();
                    }
                });
            }
        }
    }
}

fn preview_box(ui: &mut egui::Ui, pal: &th::Pal, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(pal.bg0)
        .stroke(Stroke::new(1.0, pal.hair))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }],
            ..Default::default()
        }
    }

    /// One pop-up frame: its keys are read first, then the search box is drawn.
    fn popup_frame(ctx: &egui::Context, input: egui::RawInput, text: &mut String) -> PopupKeys {
        let mut keys = PopupKeys::default();
        let mut out = ctx.run_ui(input, |ui| {
            keys = take_popup_keys(ui.ctx(), text);
            ui.add(egui::TextEdit::singleline(text).id(popup_search_id())).request_focus();
        });
        out.textures_delta.clear(); // nothing is painted in a test
        keys
    }

    /// The keys one press gives, with `text` in the (focused) search box.
    fn keys_for(text: &str, key: Key, modifiers: Modifiers) -> (PopupKeys, String) {
        let ctx = egui::Context::default();
        let mut text = text.to_string();
        popup_frame(&ctx, egui::RawInput::default(), &mut text); // the box takes the focus
        let k = popup_frame(&ctx, press(key, modifiers), &mut text);
        (k, text)
    }

    #[test]
    fn option_backspace_edits_the_search_text_instead_of_deleting_an_item() {
        let (k, text) = keys_for("github token", Key::Backspace, Modifiers::ALT);
        assert!(!k.delete, "⌥⌫ deleted an item while typing in the pop-up search");
        assert_ne!(text, "github token", "⌥⌫ never reached the search box");
    }

    #[test]
    fn option_backspace_still_deletes_from_an_empty_search_box() {
        assert!(keys_for("", Key::Backspace, Modifiers::ALT).0.delete);
    }

    #[test]
    fn the_window_keys_work_in_the_popup() {
        // #31: ⌘P, ⌘⌫ / Delete, ⌘I and ⌘S (Ctrl elsewhere), as in the window; one key, one action.
        let only = |k: PopupKeys, f: fn(&PopupKeys) -> bool| f(&k) && k.count() == 1;
        assert!(only(keys_for("", Key::P, Modifiers::COMMAND).0, |k| k.pin));
        assert!(only(keys_for("", Key::Backspace, Modifiers::COMMAND).0, |k| k.delete));
        assert!(only(keys_for("", Key::Delete, Modifiers::NONE).0, |k| k.delete));
        assert!(only(keys_for("", Key::I, Modifiers::COMMAND).0, |k| k.show));
        assert!(only(keys_for("", Key::S, Modifiers::COMMAND).0, |k| k.secret));
        // The old Maccy-style key still works.
        assert!(only(keys_for("", Key::P, Modifiers::ALT).0, |k| k.pin));
        // While typing a query, ⌘P, ⌘I and ⌘S still act on the selected item (they edit nothing).
        assert!(keys_for("tok", Key::P, Modifiers::COMMAND).0.pin);
        assert!(keys_for("tok", Key::I, Modifiers::COMMAND).0.show);
        assert!(keys_for("tok", Key::S, Modifiers::COMMAND).0.secret);
    }

    #[test]
    fn delete_keys_edit_the_search_text_while_there_is_some() {
        // #60's rule, for the window's keys too.
        for (key, mods) in [(Key::Backspace, Modifiers::COMMAND), (Key::Delete, Modifiers::NONE)] {
            let ctx = egui::Context::default();
            let mut text = "token".to_string();
            popup_frame(&ctx, egui::RawInput::default(), &mut text);
            if key == Key::Delete {
                // The cursor to the start, so that Delete has something to remove.
                popup_frame(&ctx, press(Key::Home, Modifiers::NONE), &mut text);
            }
            let k = popup_frame(&ctx, press(key, mods), &mut text);
            assert!(!k.delete, "{key:?} deleted an item while typing");
            assert_ne!(text, "token", "{key:?} never reached the search box");
        }
    }

    #[test]
    fn arrows_leave_the_focus_in_the_search_box() {
        // egui would move the focus to the row below; typing must go on in the search box.
        let ctx = egui::Context::default();
        let mut text = "to".to_string();
        let frame = |input: egui::RawInput, text: &mut String, focus: bool| {
            let mut keys = PopupKeys::default();
            let mut out = ctx.run_ui(input, |ui| {
                keys = take_popup_keys(ui.ctx(), text);
                let r = ui.add(egui::TextEdit::singleline(text).id(popup_search_id()));
                if focus {
                    r.request_focus();
                }
                let _ = ui.add(egui::Button::new("row below"));
            });
            out.textures_delta.clear();
            keys
        };
        frame(egui::RawInput::default(), &mut text, true);
        assert!(frame(press(Key::ArrowDown, Modifiers::NONE), &mut text, false).down);
        assert!(ctx.memory(|m| m.has_focus(popup_search_id())));
    }

    #[test]
    fn clear_history_keys_are_not_taken_for_delete() {
        let (mods, key) = crate::app::clear_keys();
        let (k, _) = keys_for("", key, mods);
        assert!(k.clear && !k.delete);
    }

    #[test]
    fn description_opens_after_resting_and_restarts_on_a_new_item() {
        let mut pp = Popup {
            tab: PopupTab::Snippets,
            search: String::new(),
            sel: 0,
            focus_seen: false,
            focus_search: false,
            preview: false,
            folder: None,
            rest_key: None,
            rest_since: 0.0,
            auto_side: false,
            side_shift: 0.0,
        };
        // Landing on a snippet starts the wait.
        assert_eq!(pp.rest(Some(7), 10.0), 0.0);
        assert!(!description_due(true, 2, pp.rest(Some(7), 11.5)));
        assert!(description_due(true, 2, pp.rest(Some(7), 12.0)));
        // Moving to another one starts again.
        assert!(!description_due(true, 2, pp.rest(Some(8), 12.1)));
        assert!(description_due(true, 2, pp.rest(Some(8), 14.2)));
        // No description, or switched off in Settings: never.
        assert!(!description_due(false, 2, 60.0));
        assert!(!description_due(true, 0, 60.0));
    }

    #[test]
    fn side_panel_grows_right_unless_the_screen_ends() {
        let screen = Some(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0)));
        let at = |x: f32| egui::Rect::from_min_size(pos2(x, 100.0), popup_size(false));
        assert_eq!(side_shift(at(200.0), screen), 0.0);
        assert_eq!(side_shift(at(200.0), None), 0.0);
        // Near the right edge it moves left just enough, never off the left edge.
        let s = side_shift(at(900.0), screen);
        assert!(s < 0.0 && at(900.0).right() + PREVIEW_W + s <= 1440.0 - 8.0);
        let narrow = Some(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 900.0)));
        assert_eq!(side_shift(at(40.0), narrow), -40.0);
        // The pointer on a screen to the left: the pop-up stays on its own screen.
        let left_screen = Some(egui::Rect::from_min_size(pos2(-1440.0, 500.0), vec2(1440.0, 900.0)));
        assert_eq!(side_shift(at(900.0), left_screen), 0.0);
    }

    #[test]
    fn snippets_start_without_a_description_and_old_ones_still_load() {
        let mut s = store::Store::empty(None);
        let id = s.add_text_snippet(None, "Hi", "Hello");
        assert_eq!(s.snippet(id).unwrap().1.description, "");
        let old: store::Snippet = serde_json::from_str(r#"{"id":1,"title":"a","content":"b"}"#).unwrap();
        assert_eq!(old.description, "");
    }
}
