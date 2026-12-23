//! The keyboard shortcuts, written down once: the strip shown while ⌘ (Ctrl) is held, and the
//! full list in Settings → Shortcuts (#32). Also the arrow keys for the lists outside History
//! (#34).

use crate::theme::{self as th};
use clipcraft_keymap::State;
use eframe::egui::{self, Key, Modifiers, RichText, Sense, pos2, vec2};

/// The screens that have shortcuts of their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyScreen {
    /// Everywhere in the full window.
    Window,
    History,
    Snippets,
    Secrets,
    Settings,
    Popup,
}

impl KeyScreen {
    #[cfg(test)]
    pub const ALL: [KeyScreen; 6] = [
        KeyScreen::Window,
        KeyScreen::History,
        KeyScreen::Snippets,
        KeyScreen::Secrets,
        KeyScreen::Settings,
        KeyScreen::Popup,
    ];

    fn title(self) -> &'static str {
        let t = crate::i18n::t;
        match self {
            KeyScreen::Window => t("Everywhere in the window"),
            KeyScreen::History => t("History"),
            KeyScreen::Snippets => "Snippets",
            KeyScreen::Secrets => "Secrets",
            KeyScreen::Settings => t("Settings"),
            KeyScreen::Popup => t("Quick pop-up"),
        }
    }
}

/// What ⇧⏎ does in History (#326): "Paste as plain text" (#220), or, when Settings → Shortcuts
/// "⇧⏎ pastes and deletes" owns the key, "Paste and delete".
pub fn shift_enter_label(shift_deletes: bool) -> &'static str {
    if shift_deletes {
        "Paste and delete"
    } else {
        "Paste as plain text"
    }
}

/// The shortcuts of one screen: (keys as shown on this computer, what they do). Enter is
/// "Paste" or "Copy", as on the main button, by the "Paste automatically" setting (#27).
/// `shift_deletes` is Settings → Shortcuts "Hold ⇧ Shift to paste it and then delete it": ⇧⏎ then says so, and the
/// way to paste as plain text is listed under ⇧⌘A instead (#326).
pub fn lines(
    screen: KeyScreen,
    auto_paste: bool,
    shift_deletes: bool,
) -> Vec<(String, &'static str)> {
    let t = crate::i18n::t;
    use crate::keymap::{joined_label, pair_label, shown};
    /// The lines whose action has a key.
    fn keyed(rows: &[(Option<String>, &'static str)]) -> Vec<(String, &'static str)> {
        rows.iter()
            .filter_map(|(keys, what)| Some((keys.clone()?, *what)))
            .collect()
    }
    let enter = t(crate::app::enter_label(auto_paste));
    let quick = if auto_paste {
        t("Paste item 1–9")
    } else {
        t("Copy item 1–9")
    };
    // A line is the keys of an action as the keymap has them now (nothing is written by hand
    // here, so a key changed on the Shortcuts page is the key listed), and what it does.
    let k = |id: &str| shown(id).unwrap_or_default();
    let pair = |a: &str, b: &str| pair_label(a, b).unwrap_or_default();
    let all = |ids: &[&str]| joined_label(ids).unwrap_or_default();
    let run = crate::keymap::run_label(&QUICK).unwrap_or_default();
    let mut out = match screen {
        KeyScreen::Window => keyed(&[
            (
                pair_label("window.tab_prev", "window.tab_next"),
                t("Previous / next tab"),
            ),
            (
                crate::keymap::run_label(&[
                    "window.tab_1",
                    "window.tab_2",
                    "window.tab_3",
                    "window.tab_4",
                ]),
                t("Go to tab 1–4"),
            ),
            (shown("window.settings"), t("Settings")),
            (shown("window.help"), t("Help and tours")),
            (shown("window.pause"), t("Pause or resume saving")),
            (shown("window.clear"), t("Clear history…")),
            (shown("window.quit"), t("Quit ClipCraft")),
        ]),
        KeyScreen::History => vec![
            (k("list.search"), t("Search")),
            (pair("list.up", "list.down"), t("Move")),
            (
                pair("list.range_up", "list.range_down"),
                t("Select a range"),
            ),
            (
                pair("list.step_up", "list.step_down"),
                t("Move, keeping the selection"),
            ),
            (toggle_keys_label(), t("Add or remove from the selection")),
            (k("list.use"), enter),
            (
                k(if shift_deletes {
                    "history.paste_delete"
                } else {
                    "history.paste_plain"
                }),
                t(shift_enter_label(shift_deletes)),
            ),
            (k("list.copy_only"), t("Copy only")),
            (run.clone(), quick),
            (k("history.pin"), t("Pin / unpin")),
            (
                pair("list.reorder_up", "list.reorder_down"),
                t("Move the pin up or down"),
            ),
            (k("history.title"), t("Title of a pin")),
            (k("history.edit"), t("Edit text…")),
            (k("history.show"), t("Show / hide hidden text")),
            (k("history.to_secrets"), t("Save to Secrets…")),
            (k("history.to_snippets"), t("Add to snippets")),
            (k("history.temporary"), t("Make temporary / keep")),
            (k("history.code"), t("Code / plain text")),
            (k("history.format"), t("Format code")),
            (k("history.open_secrets"), t("Open in Secrets")),
            (k("link.open"), t("Open link in browser")),
            (k("link.clean"), t("Copy link without tracking")),
            (k("link.markdown"), t("Copy link as Markdown")),
            (
                all(&["color.hex", "color.rgb", "color.hsl"]),
                t("Copy color as HEX, RGB, HSL"),
            ),
            (
                k("files.reveal"),
                t("Show copied files in the file manager"),
            ),
            (
                k("files.copy_path"),
                t("Copy the path of copied files, or the text in a picture"),
            ),
            (
                k("files.preview"),
                t("Show a preview of a copied picture or PDF"),
            ),
            (k("paste.as"), t("Paste as…")),
            (k("queue.start"), t("Paste the picked items one by one")),
            (k("list.delete"), t("Delete")),
            (k("window.undo_delete"), t("Undo delete")),
            (
                k("list.escape"),
                t("Clear the selection or the search, or hide"),
            ),
        ],
        KeyScreen::Snippets => vec![
            (k("list.search"), t("Search")),
            (pair("list.up", "list.down"), t("Move")),
            (pair("list.prev_folder", "list.next_folder"), t("Folders")),
            (
                pair("list.reorder_up", "list.reorder_down"),
                t("Move the snippet up or down"),
            ),
            (
                pair("list.range_up", "list.range_down"),
                t("Select a range"),
            ),
            (
                pair("list.step_up", "list.step_down"),
                t("Move, keeping the selection"),
            ),
            (toggle_keys_label(), t("Add or remove from the selection")),
            (k("list.use"), enter),
            (k("list.copy_only"), t("Copy only")),
            (run.clone(), quick),
            (k("paste.as"), t("Paste as…")),
            (k("snippets.new"), t("New snippet")),
            (k("snippets.new_folder"), t("New folder")),
            (k("snippets.insert"), t("Insert a placeholder")),
            (k("history.code"), t("Code / plain text")),
            (k("history.format"), t("Format code")),
            (k("list.delete"), t("Delete snippet")),
            (k("list.escape"), t("Clear the selection")),
        ],
        KeyScreen::Secrets => vec![
            (k("list.search"), t("Search")),
            (pair("list.up", "list.down"), t("Move")),
            (k("list.use"), enter),
            (k("list.copy_only"), t("Copy only")),
            (run.clone(), quick),
            (k("secrets.new"), t("New secret")),
            (k("secrets.show"), t("Show / hide")),
            (k("secrets.pin"), t("Pin in history")),
            (k("list.delete"), t("Delete")),
        ],
        KeyScreen::Settings => keyed(&[(
            pair_label("settings.section_prev", "settings.section_next"),
            t("Previous / next section"),
        )]),
        // The same keys as in the window (#31).
        KeyScreen::Popup => vec![
            (k("list.search"), t("Search")),
            (
                pair("list.range_up", "list.range_down"),
                t("Select several items"),
            ),
            (toggle_keys_label(), t("Add or remove from the selection")),
            (k("list.use"), enter),
            (k("history.paste_plain"), t("Paste as plain text")),
            (k("list.copy_only"), t("Copy only")),
            (run.clone(), quick),
            (k("popup.switch"), t("History / Snippets / Symbols")),
            (
                pair("symbols.left", "symbols.right"),
                t("Move over the Symbols grid"),
            ),
            (
                pair("symbols.group_prev", "symbols.group_next"),
                t("Previous / next group of symbols"),
            ),
            (k("history.pin"), t("Pin / unpin")),
            (k("history.show"), t("Show / hide hidden text")),
            (k("history.to_secrets"), t("Save to Secrets…")),
            (k("link.open"), t("Open link in browser")),
            (k("link.clean"), t("Copy link without tracking")),
            (k("link.markdown"), t("Copy link as Markdown")),
            (
                all(&["color.hex", "color.rgb", "color.hsl"]),
                t("Copy color as HEX, RGB, HSL"),
            ),
            (k("paste.as"), t("Paste as…")),
            (k("queue.start"), t("Paste the picked items one by one")),
            (k("list.delete"), t("Delete")),
            (k("popup.preview"), t("Preview panel")),
            (k("window.clear"), t("Clear history…")),
            (k("window.settings"), t("Settings")),
            (k("window.help"), t("Help and tours")),
            (k("list.escape"), t("Close")),
        ],
    };
    // An action whose key was removed shows no line (a key that is shown is a key that works).
    out.retain(|(keys, _)| !keys.is_empty());
    // ⇧⏎ is "Paste and delete" (#326): the plain-text paste is in the "Paste as" chooser (P),
    // listed right after its opening key.
    if screen == KeyScreen::History
        && shift_deletes
        && let Some(at) = out.iter().position(|(_, what)| *what == t("Paste as…"))
    {
        // "Paste as", then P in the chooser: the chooser's letter is fixed.
        let keys = format!("{} P", k("paste.as"));
        out.insert(at + 1, (keys, t("Paste as plain text")));
    }
    // Moving with the keys beside the arrows (#231): right after the search line.
    let mut extra = Vec::new();
    if screen == KeyScreen::Popup {
        extra.push((
            t("The open shortcut").to_string(),
            t("Next item, with ⇧ the one before"),
        ));
    }
    if matches!(
        screen,
        KeyScreen::History | KeyScreen::Snippets | KeyScreen::Secrets | KeyScreen::Popup
    ) && let Some(keys) = crate::keymap::second_pair_label("list.down", "list.up")
    {
        extra.push((keys, t("Move down / up")));
    }
    for (n, line) in extra.into_iter().enumerate() {
        out.insert((1 + n).min(out.len()), line);
    }
    out
}

/// The lines for the strip: the screen's own first, then the ones that work everywhere.
pub fn strip_lines(
    tab: crate::app::Tab,
    popup: bool,
    auto_paste: bool,
    shift_deletes: bool,
) -> Vec<(String, &'static str)> {
    if popup {
        return lines(KeyScreen::Popup, auto_paste, shift_deletes);
    }
    let own = match tab {
        crate::app::Tab::History => KeyScreen::History,
        crate::app::Tab::Snippets => KeyScreen::Snippets,
        crate::app::Tab::Secrets => KeyScreen::Secrets,
        crate::app::Tab::Settings => KeyScreen::Settings,
    };
    let mut out = lines(own, auto_paste, shift_deletes);
    out.extend(lines(KeyScreen::Window, auto_paste, shift_deletes));
    out
}

/// The most columns the strip has.
pub const STRIP_MAX_COLS: usize = 4;

/// The least width of a column (a keycap, the gap and the description's room): the strip has as
/// many columns as fit this, up to `STRIP_MAX_COLS`, so a window of the default size keeps its
/// three columns and a label that does not fit one line wraps onto more (#411).
pub const STRIP_MIN_COL: f32 = 200.0;

/// The share of the window's height the strip may take (its title row included).
pub const STRIP_MAX_SHARE: f32 = 0.40;

/// The height the list under the strip keeps at least: its search row, three item rows and the
/// status bar, so the strip never covers the list it documents (#32).
pub const STRIP_LIST_MIN_H: f32 = 260.0;

/// The title row and the strip's margins, above its list of shortcuts.
pub const STRIP_CHROME_H: f32 = 48.0;

/// One line of the strip: a 20-point keycap and 4 points around it (spec §5.3, `01-12`).
pub const STRIP_ROW_H: f32 = 24.0;

/// The space between a column's description and the next column's keycap.
const STRIP_COL_GAP: f32 = 16.0;

/// The space between a keycap and its description.
const STRIP_KEY_GAP: f32 = 12.0;

/// The padding above and below a description that is taller than one row.
const STRIP_CELL_PAD: f32 = 8.0;

/// How tall the strip's list of shortcuts may be in a window `window_h` points high: the share
/// above, but never so much that the list under it has less than `STRIP_LIST_MIN_H`.
pub fn strip_max_body(window_h: f32) -> f32 {
    let room = (window_h * STRIP_MAX_SHARE).min(window_h - STRIP_LIST_MIN_H);
    (room - STRIP_CHROME_H).max(0.0)
}

type Cell = (std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>);

/// How the strip's lines sit in a width: each column is its own stack of shortcuts (a long label
/// wraps onto more lines and makes only its own cell taller), the columns are filled top to
/// bottom, and the lines are split between them so they end about level.
pub struct StripPlan {
    pub cols: usize,
    /// Per line: its column, its top inside the column and its height.
    place: Vec<(usize, f32, f32)>,
    /// The width of each column's keycaps, with the gap after them.
    key_w: Vec<f32>,
    /// Per line: its laid-out keycap text and description.
    cells: Vec<Cell>,
    /// Per line: the room its description had.
    room: Vec<f32>,
}

impl StripPlan {
    /// The columns of `STRIP_MIN_COL` or more that fit `width`.
    pub fn columns_for(width: f32) -> usize {
        ((width / STRIP_MIN_COL).floor() as usize).clamp(1, STRIP_MAX_COLS)
    }

    /// The layout for `lines` in `width`: as many columns as `columns_for` gives, a description
    /// wrapping onto as many lines as it needs, so none is cut.
    pub fn new(ctx: &egui::Context, lines: &[(String, &'static str)], width: f32) -> Self {
        Self::with_columns(ctx, lines, width, Self::columns_for(width))
    }

    /// The layout in exactly `cols` columns (the pop-up's two).
    pub fn with_columns(
        ctx: &egui::Context,
        lines: &[(String, &'static str)],
        width: f32,
        cols: usize,
    ) -> Self {
        use th::{Step, Weight};
        let cols = cols.clamp(1, STRIP_MAX_COLS);
        let key_font = th::font_at(ctx, Step::Caption, Weight::Medium);
        let what_font = th::font_at(ctx, Step::Label, Weight::Regular);
        let col_w = width / cols as f32;
        let ink = th::pal(ctx).text_secondary;
        let keys: Vec<_> = ctx.fonts_mut(|f| {
            lines
                .iter()
                .map(|(k, _)| f.layout_no_wrap(k.clone(), key_font.clone(), ink))
                .collect()
        });
        let caps: Vec<f32> = keys.iter().map(|g| cap_width(g)).collect();
        let describe = |what: &str, room: f32| {
            let job = |break_anywhere: bool| {
                let mut job =
                    egui::text::LayoutJob::simple(what.to_string(), what_font.clone(), ink, room);
                job.wrap.break_anywhere = break_anywhere;
                job
            };
            let g = ctx.fonts_mut(|f| f.layout_job(job(false)));
            if g.size().x > room + 0.5 {
                // A single word wider than the room: break it rather than cut or overrun it.
                return ctx.fonts_mut(|f| f.layout_job(job(true)));
            }
            g
        };
        let cell_h = |g: &egui::Galley| STRIP_ROW_H.max(g.size().y + STRIP_CELL_PAD);
        // Split the lines between the columns with the widest keycap's room (a column's own
        // keycaps are never wider), the least height each column needs.
        let widest = caps.iter().copied().fold(0.0, f32::max) + STRIP_KEY_GAP;
        let est: Vec<f32> = lines
            .iter()
            .map(|(_, what)| cell_h(&describe(what, (col_w - widest - STRIP_COL_GAP).max(10.0))))
            .collect();
        let ends = split_level(&est, cols);
        let mut key_w = Vec::new();
        let mut cells = Vec::with_capacity(lines.len());
        let mut room = Vec::with_capacity(lines.len());
        let mut place = Vec::with_capacity(lines.len());
        let mut start = 0;
        for (c, end) in ends.into_iter().enumerate() {
            let kw = caps[start..end].iter().copied().fold(0.0, f32::max) + STRIP_KEY_GAP;
            key_w.push(kw);
            let mut top = 0.0;
            for i in start..end {
                let r = (col_w - kw - STRIP_COL_GAP).max(10.0);
                let g = describe(lines[i].1, r);
                let h = cell_h(&g);
                place.push((c, top, h));
                room.push(r);
                cells.push((keys[i].clone(), g));
                top += h;
            }
            start = end;
        }
        key_w.resize(cols, STRIP_KEY_GAP);
        Self {
            cols,
            place,
            key_w,
            cells,
            room,
        }
    }

    /// The height of the tallest column: what the strip needs to show everything.
    pub fn total_h(&self) -> f32 {
        let mut col = vec![0.0_f32; self.cols];
        for &(c, top, h) in &self.place {
            col[c] = col[c].max(top + h);
        }
        col.into_iter().fold(0.0, f32::max)
    }

    /// How tall the strip's list is: all of it when it fits in `max_h`, else a height at the end
    /// of some shortcut, near `max_h` (within a fifth of it, never under two rows), where the
    /// fewest shortcuts are cut in two; the rest scrolls.
    pub fn body_height(&self, max_h: f32) -> f32 {
        let total = self.total_h();
        if total <= max_h {
            return total;
        }
        let floor = (2.0 * STRIP_ROW_H).max(max_h * 0.8);
        let cap = max_h.max(2.0 * STRIP_ROW_H);
        let cut_at = |y: f32| {
            self.place
                .iter()
                .filter(|&&(_, t, h)| t < y - 0.01 && t + h > y + 0.01)
                .count()
        };
        self.place
            .iter()
            .map(|&(_, top, h)| top + h)
            .filter(|&y| y <= cap && y >= floor.min(cap))
            // The fewest cut, then the tallest.
            .min_by(|&a, &b| cut_at(a).cmp(&cut_at(b)).then(b.total_cmp(&a)))
            .unwrap_or(cap)
    }

    /// How many shortcuts show whole in a list `body_h` tall.
    #[cfg(test)]
    pub fn visible_lines(&self, body_h: f32) -> usize {
        self.place
            .iter()
            .filter(|&&(_, top, h)| top + h <= body_h + 0.01)
            .count()
    }

    /// Is the description of `line` laid out whole: nothing elided, and none past its room?
    pub fn is_whole(&self, line: usize) -> bool {
        let g = &self.cells[line].1;
        !g.elided && g.size().x <= self.room[line] + 0.5
    }
}

/// Where each of `cols` columns ends, when the heights `h` are split in order into columns of
/// the least height that holds them all (a column may stay empty).
fn split_level(h: &[f32], cols: usize) -> Vec<usize> {
    let pack = |limit: f32| {
        let mut ends = Vec::with_capacity(cols);
        let mut y = 0.0;
        for (i, &x) in h.iter().enumerate() {
            if y + x > limit + 0.001 && y > 0.0 {
                ends.push(i);
                y = 0.0;
            }
            y += x;
        }
        ends.push(h.len());
        (ends.len() <= cols).then_some(ends)
    };
    let (mut lo, mut hi) = (h.iter().copied().fold(0.0, f32::max), h.iter().sum::<f32>());
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if pack(mid).is_some() {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let mut ends = pack(hi).unwrap_or_else(|| vec![h.len()]);
    ends.resize(cols, h.len());
    ends
}

/// The width of a keycap for a laid-out key.
fn cap_width(key: &egui::Galley) -> f32 {
    (key.size().x + 8.0).max(th::tok::KEYCAP_H)
}

/// The shortcuts of `plan`, each column filled top to bottom: each key as a neutral keycap (spec
/// §4.12, §5.3: `hover` fill, `Caption` Medium `text_secondary`, Inter, so "⌘O" never reads
/// "⌘0"), then what it does in `Label` `text_secondary`, wrapped onto as many lines as it needs:
/// no description is cut, and nothing is drawn over anything.
pub fn shortcut_grid(ui: &mut egui::Ui, lines: &[(String, &'static str)], plan: &StripPlan) {
    use th::tok;
    if lines.is_empty() {
        return;
    }
    let pal = th::pal(ui.ctx());
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, plan.total_h()), Sense::hover());
    let painter = ui.painter_at(rect);
    let cap_fill = th::over(pal.hover, pal.raised);
    let hc = pal.theme == th::ColorTheme::HighContrast;
    let col_w = w / plan.cols as f32;
    for (i, (&(c, top, _), (key, desc))) in plan.place.iter().zip(&plan.cells).enumerate() {
        debug_assert!(plan.is_whole(i), "a strip label is cut");
        let x = rect.left() + c as f32 * col_w;
        let y = rect.top() + top + STRIP_ROW_H / 2.0;
        let cap = egui::Rect::from_min_size(
            pos2(x, y - tok::KEYCAP_H / 2.0),
            vec2(cap_width(key), tok::KEYCAP_H),
        );
        painter.rect_filled(cap, egui::CornerRadius::same(tok::R_BADGE), cap_fill);
        if hc {
            painter.rect_stroke(
                cap,
                egui::CornerRadius::same(tok::R_BADGE),
                egui::Stroke::new(1.0, pal.border_control),
                egui::StrokeKind::Inside,
            );
        }
        painter.galley(
            cap.center() - key.size() / 2.0,
            key.clone(),
            pal.text_secondary,
        );
        // The description starts level with the keycap's middle (its first line does).
        let first_line_h = desc.rows.first().map_or(0.0, |row| row.height());
        let at = pos2(x + plan.key_w[c], y - first_line_h / 2.0);
        painter.galley(at, desc.clone(), pal.text_secondary);
    }
}

/// The screens of the full list, in its two columns (`04-07`): History and Secrets on the left,
/// the rest on the right. A narrow pane shows them in one column, in this order.
const REFERENCE_COLUMNS: [&[KeyScreen]; 2] = [
    &[KeyScreen::History, KeyScreen::Secrets],
    &[
        KeyScreen::Window,
        KeyScreen::Settings,
        KeyScreen::Snippets,
        KeyScreen::Popup,
    ],
];

/// Below this width the full list takes one column.
const REFERENCE_TWO_COLUMNS: f32 = 520.0;

/// The full list for Settings → Shortcuts: every screen, read-only, in two columns (spec §6.4,
/// `04-07`): the group title in `Heading`, then each key in `Body` `text_primary` and what it
/// does in `text_secondary`.
pub fn shortcut_reference(ui: &mut egui::Ui, auto_paste: bool, shift_deletes: bool) {
    use th::{Step, Weight};
    let pal = th::pal(ui.ctx());
    ui.label(
        RichText::new(crate::i18n::t("Keyboard shortcuts"))
            .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    );
    ui.add_space(2.0);
    ui.add(
        egui::Label::new(
            RichText::new(crate::i18n::t("Every shortcut inside ClipCraft. The shortcuts above work from any app; these work while ClipCraft is in front."))
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    let screen_list = |ui: &mut egui::Ui, screens: &[KeyScreen]| {
        let body = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
        for (i, &screen) in screens.iter().enumerate() {
            if i > 0 {
                ui.add_space(12.0);
            }
            ui.label(
                RichText::new(screen.title())
                    .font(th::font_at(ui.ctx(), Step::Body, Weight::Medium))
                    .color(pal.text_primary),
            );
            egui::Grid::new(("shortcut-reference", screen as u8))
                .num_columns(2)
                .min_col_width(96.0)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for (keys, what) in lines(screen, auto_paste, shift_deletes) {
                        ui.label(
                            RichText::new(keys)
                                .font(body.clone())
                                .color(pal.text_primary),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(what)
                                    .font(body.clone())
                                    .color(pal.text_secondary),
                            )
                            .wrap(),
                        );
                        ui.end_row();
                    }
                });
        }
    };
    if ui.available_width() >= REFERENCE_TWO_COLUMNS {
        ui.columns(2, |cols| {
            for (col, screens) in cols.iter_mut().zip(REFERENCE_COLUMNS) {
                screen_list(col, screens);
            }
        });
    } else {
        screen_list(ui, &REFERENCE_COLUMNS.concat());
    }
}

fn row_focus_id() -> egui::Id {
    egui::Id::unique("list-row-focus")
}

/// A list row was drawn with the keyboard focus (#41): Tab reached it, and the row follows
/// the focus, so Enter still uses it.
pub fn note_row_focus(ctx: &egui::Context, resp: &egui::Response) {
    if resp.has_focus() {
        ctx.data_mut(|d| d.insert_temp(row_focus_id(), resp.id));
    }
}

/// May the list take Enter (use the selected item)? Not while Tab has put the focus on a
/// button, tab or chip (#41): Enter presses that, as Space does. A text field (the search box)
/// and a list row leave it to the list.
pub fn enter_for_list(ctx: &egui::Context) -> bool {
    let Some(focused) = ctx.memory(eframe::egui::Memory::focused) else {
        return true;
    };
    ctx.text_edit_focused() || ctx.data(|d| d.get_temp::<egui::Id>(row_focus_id())) == Some(focused)
}

/// Is a text field other than the screen's own search box (`search_id`) being edited? A list
/// then leaves every key of its own to that field (#182): Enter ends the editing there (a
/// picture's name is saved as it is typed), ↑ ↓ and ⌫ edit the text, and nothing uses, moves
/// or deletes the selected item. From the search box ↑ ↓, Enter and the ⌘ keys still reach the
/// list, so typing a few letters and pressing Enter uses the match.
///
/// A bare Esc counts too (#184): egui drops the focus on it before this frame's code runs, so
/// the field that had the focus as the last frame ended decides. Esc in that field only ends
/// the editing; the screen must not also clear its search or hide the window.
pub fn other_text_focused(ctx: &egui::Context, search_id: Option<egui::Id>) -> bool {
    editing_field(ctx).is_some_and(|id| Some(id) != search_id)
}

/// The text field being edited: the focused one, or on a bare Esc the one that had the focus
/// as the last frame ended (egui has just dropped its focus).
fn editing_field(ctx: &egui::Context) -> Option<egui::Id> {
    if ctx.plugin_opt::<TextFocus>().is_none() {
        ctx.add_plugin(TextFocus);
    }
    if let Some(id) = ctx.memory(egui::Memory::focused) {
        return is_text_field(ctx, id).then_some(id);
    }
    if bare_esc_pressed(ctx) {
        let key = text_focus_id(ctx);
        return ctx.data(|d| d.get_temp::<Option<egui::Id>>(key).flatten());
    }
    None
}

fn is_text_field(ctx: &egui::Context, id: egui::Id) -> bool {
    egui::text_edit::TextEditState::load(ctx, id).is_some()
}

/// Esc with no modifier among this frame's key presses: the one egui drops the focus for.
fn bare_esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.any()
            )
        })
    })
}

/// Where the text field focused as the last frame ended is kept, one per viewport (the
/// pop-up has its own focus).
fn text_focus_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique("last-text-focus").with(ctx.viewport_id())
}

/// Notes, as each frame ends, which text field has the focus, for the next frame's Esc
/// (`editing_field`). The tour card does the same with its own buttons (`card_focus`).
struct TextFocus;

impl egui::Plugin for TextFocus {
    fn debug_name(&self) -> &'static str {
        "clipcraft-text-focus"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx();
        let field = ctx
            .memory(egui::Memory::focused)
            .filter(|id| is_text_field(ctx, *id));
        let key = text_focus_id(ctx);
        ctx.data_mut(|d| d.insert_temp(key, field));
    }
}

/// How the lists read the extra ways to move (#231): the setting that switches them on, and the
/// pop-up's search box when it is hidden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Nav {
    /// Settings → Shortcuts → "Vim keys in lists": j k h l.
    pub vim: bool,
    /// The pop-up's search box is not shown (typing still filters, in a chip).
    pub field_hidden: bool,
}

/// What the extra movement keys asked for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavKeys {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

/// May a bare letter (j k h l) move the list rather than type? Never while a text field has the
/// keys. The pop-up's search box when it is hidden is no field: typing still goes to the filter
/// chip, so a letter moves only while that chip is empty (the first letters typed are the
/// search, and j k stop being keys the moment there is something to filter by).
pub fn vim_may_take(text_focused: bool, field_hidden: bool, search: &str) -> bool {
    if text_focused {
        return false;
    }
    !field_hidden || search.is_empty()
}

/// Take a key press that has exactly `want` held (ctrl, alt, shift, ⌘ on a Mac) and nothing
/// more, so ⇧J or ⌘J is not J. Returns whether it was there; the press leaves the frame's
/// events, so nothing else sees it.
fn take_exact(i: &mut egui::InputState, key: Key, want: Modifiers) -> bool {
    let at = i.events.iter().position(|e| {
        matches!(
            e,
            egui::Event::Key { key: k, pressed: true, modifiers, .. }
                if *k == key && *modifiers == want
        )
    });
    at.map(|n| i.events.remove(n)).is_some()
}

/// Take the Vim letter `id` (`list.vim_up`…) and the text it would type, so a hidden filter chip
/// does not also read it.
fn take_vim(i: &mut egui::InputState, id: &str, text: &str, st: &State) -> bool {
    let found = crate::keymap::take_with(i, id, st, None);
    if found
        && let Some(n) = i
            .events
            .iter()
            .position(|e| matches!(e, egui::Event::Text(t) if t == text))
    {
        i.events.remove(n);
    }
    found
}

/// The ways to move (#231, #366): the keys of "Move up" and "Move down" (↑ ↓, and ⌃P ⌃N on a Mac,
/// or whatever the person gave them), and the Vim letters j k h l when the setting is on and the
/// keys are not for a text field. Call before the search box is drawn, as the other list keys.
/// `search` is the text of the screen's search box.
pub fn take_nav_keys(ctx: &egui::Context, nav: Nav, search: &str) -> NavKeys {
    let text_focused = ctx.text_edit_focused();
    let vim = nav.vim && vim_may_take(text_focused, nav.field_hidden, search);
    let st = State {
        vim_keys: vim,
        ..crate::keymap::state(false)
    };
    ctx.input_mut(|i| {
        let mut k = NavKeys {
            up: crate::keymap::take_with(i, "list.up", &st, None),
            down: crate::keymap::take_with(i, "list.down", &st, None),
            ..NavKeys::default()
        };
        if vim {
            k.down |= take_vim(i, "list.vim_down", "j", &st);
            k.up |= take_vim(i, "list.vim_up", "k", &st);
            k.left = take_vim(i, "list.vim_left", "h", &st);
            k.right = take_vim(i, "list.vim_right", "l", &st);
        }
        k
    })
}

/// Take the press of `key` with exactly the modifiers `mods` (the open shortcut with ⇧ added,
/// #231): it leaves the frame with the text it may have typed (⌥V types a letter on a Mac).
pub fn take_combo(ctx: &egui::Context, key: Key, mods: Modifiers) -> bool {
    ctx.input_mut(|i| {
        let found = take_exact(i, key, mods);
        if found {
            i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
        }
        found
    })
}

/// Keys for the Snippets and Secrets lists (`screen` says which: ⌘N is a new snippet on one and
/// a new secret on the other). Nothing while another text field is being edited; from the
/// screen's own search box ↑ ↓, Enter and the ⌘ keys still reach the list (#34), as in History,
/// while ← → stay with the text and ⌘⌫ only acts on an empty box (#60). Every key is the
/// keymap's (#366): a changed key works, and the one it left does not.
pub fn take_list_keys(
    ctx: &egui::Context,
    screen: KeyScreen,
    search_id: Option<egui::Id>,
    search: &str,
    nav: Nav,
) -> ListKeys {
    // ⌘F first, also while another field is being edited (#247).
    if let Some(id) = search_id {
        take_find(ctx, id, search);
    }
    if other_text_focused(ctx, search_id) {
        return ListKeys::default();
    }
    let text_focused = ctx.text_edit_focused();
    let search_focused = search_id.is_some_and(|id| ctx.memory(|m| m.has_focus(id)));
    let delete = list_may_take_edit_keys(text_focused, search_focused, search);
    let enter = enter_for_list(ctx);
    let pick = take_pick_keys(ctx, None);
    let extra = take_nav_keys(ctx, nav, search);
    let snippets = screen == KeyScreen::Snippets;
    let secrets = screen == KeyScreen::Secrets;
    let keys = ctx.input_mut(|i| {
        let mut take = |id: &str| crate::keymap::take_in(i, id, false);
        let mut k = ListKeys {
            reorder_up: pick.reorder_up,
            reorder_down: pick.reorder_down,
            range_up: pick.range_up,
            range_down: pick.range_down,
            step_up: pick.step_up,
            step_down: pick.step_down,
            toggle: pick.toggle,
            up: extra.up,
            down: extra.down,
            left: (!text_focused && take("list.prev_folder")) | extra.left,
            right: (!text_focused && take("list.next_folder")) | extra.right,
            enter: enter && take("list.use"),
            copy_only: take("list.copy_only"),
            quick: None,
            new_folder: snippets && take("snippets.new_folder"),
            new: (snippets && take("snippets.new")) | (secrets && take("secrets.new")),
            delete: delete && take("list.delete"),
            show: secrets && take("secrets.show"),
            pin: secrets && take("secrets.pin"),
        };
        for (n, id) in QUICK.iter().enumerate() {
            if take(id) {
                k.quick = Some(n);
            }
        }
        k
    });
    if search_focused && (keys.up || keys.down || keys.range_up || keys.range_down) {
        keep_focus(ctx);
    }
    if search_focused && (keys.step_up || keys.step_down) {
        keep_focus(ctx);
    }
    keys
}

/// The nine "Use item N" actions, in order.
pub const QUICK: [&str; 9] = [
    "list.quick_1",
    "list.quick_2",
    "list.quick_3",
    "list.quick_4",
    "list.quick_5",
    "list.quick_6",
    "list.quick_7",
    "list.quick_8",
    "list.quick_9",
];

/// The keys that pick several rows and move them (#248, #249, #223), read the same way on every
/// list: Snippets, History and the pop-up's rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PickKeys {
    /// ⌥↑ ⌥↓ (Alt on Windows and Linux): move the selected row one place; never from a text field.
    pub reorder_up: bool,
    pub reorder_down: bool,
    /// ⇧↑ ⇧↓: grow or shrink the range of selected rows.
    pub range_up: bool,
    pub range_down: bool,
    /// ⌘↑ ⌘↓ (Ctrl on Windows and Linux): move the focus row, the selection stays.
    pub step_up: bool,
    pub step_down: bool,
    /// ⇧Space: add the focus row or take it out.
    pub toggle: bool,
}

/// Take the pick keys (they are consumed, so egui's plain ↑ ↓ and the text field don't also see
/// them). Call before the plain arrows are read. ⌥↑ ⌥↓ and the toggle leave a text field alone,
/// as the search box with text in it keeps its own keys.
///
/// `search`: a search box and its text. While it is empty it counts as part of the list, so the
/// toggle and ⌥↑ ⌥↓ work there too (a space typed into an empty search finds nothing anyway). Snippets
/// pass none: the toggle there waits for a row to have the focus.
pub fn take_pick_keys(ctx: &egui::Context, search: Option<(egui::Id, &str)>) -> PickKeys {
    let text_focused = ctx.text_edit_focused();
    let on_list = list_has_focus(ctx);
    let in_empty_search =
        search.is_some_and(|(id, text)| text.is_empty() && ctx.memory(|m| m.has_focus(id)));
    ctx.input_mut(|i| {
        let mut take = |id: &str| crate::keymap::take_in(i, id, false);
        PickKeys {
            reorder_up: (!text_focused || in_empty_search) && on_list && take("list.reorder_up"),
            reorder_down: (!text_focused || in_empty_search)
                && on_list
                && take("list.reorder_down"),
            range_up: take("list.range_up"),
            range_down: take("list.range_down"),
            step_up: take("list.step_up"),
            step_down: take("list.step_down"),
            toggle: on_list
                && (!text_focused || toggle_in_text() || in_empty_search)
                && take("list.toggle"),
        }
    })
}

/// The key that adds the focus row to the selection, or takes it out (#248): ⇧Space on every
/// system (Q3 of docs/specs/shortcuts.md; it was Ctrl+Space on Windows and Linux, which input
/// methods use to switch). Space alone types a space in a text field and presses a focused
/// button, so it can't be the key. The first key of "Add or remove from the selection", as a
/// test presses it.
#[cfg(test)]
pub fn toggle_keys() -> (Modifiers, Key) {
    let (key, mods) = crate::keymap::tests::first_press("list.toggle");
    (mods, key)
}

/// Does the toggle key also work while a text field (the search box) has the focus? ⇧Space
/// types a space there, so only an empty search box lets it through.
fn toggle_in_text() -> bool {
    false
}

/// The key of "Add or remove from the selection" as shown on this computer; empty when it has
/// none.
pub fn toggle_keys_label() -> String {
    crate::keymap::shown("list.toggle").unwrap_or_default()
}

/// Is the keyboard on the list (a row has the focus, or nothing does), not on a sidebar item,
/// a button or a text field? Keys that only make sense on the list wait for this.
pub fn list_has_focus(ctx: &egui::Context) -> bool {
    match ctx.memory(eframe::egui::Memory::focused) {
        None => true,
        Some(f) => {
            ctx.data(|d| d.get_temp::<egui::Id>(row_focus_id())) == Some(f) || is_text_field(ctx, f)
        }
    }
}

/// Was the key of "Search" (⌘F, Ctrl+F) pressed (#247)? It is taken, so nothing else sees it.
/// ⇧⌘F is not ⌘F: it formats code.
pub fn take_find_key(ctx: &egui::Context) -> bool {
    crate::keymap::take(ctx, "list.search")
}

/// Put the focus in the search box `id` and select all its `text`, so typing replaces the old
/// query (#247). Works from anywhere: the text of a field being edited stays as typed.
pub fn focus_and_select(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::select_all_str(text)));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

/// ⌘F on a screen with a search box: one helper for History, Snippets, Secrets and the pop-up
/// (#247). Returns whether the key was pressed.
pub fn take_find(ctx: &egui::Context, search_id: egui::Id, search: &str) -> bool {
    let found = take_find_key(ctx);
    if found {
        focus_and_select(ctx, search_id, search);
    }
    found
}

/// ↑ ↓ in a one-line text field also ask egui to move the focus to the widget above or below.
/// When the list took the arrow, the search box keeps the focus, so typing goes on there.
pub fn keep_focus(ctx: &egui::Context) {
    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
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
    /// ⇧↑ ⇧↓: grow or shrink the range of selected rows (#248).
    pub range_up: bool,
    pub range_down: bool,
    /// ⌘↑ ⌘↓ (Ctrl on Windows and Linux): move the focus row, the selection stays (#248).
    pub step_up: bool,
    pub step_down: bool,
    /// ⇧Space: add the focus row to the selection or take it out (#248).
    pub toggle: bool,
    /// ⌥↑ ⌥↓: move the selected snippet one place (#249); never from a text field.
    pub reorder_up: bool,
    pub reorder_down: bool,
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

/// Was the key for "Clear history…" pressed (consumed if so)? ⌥⌘⌫ on a Mac; elsewhere
/// Ctrl+Shift+Delete, because Ctrl+Alt+Backspace ends the whole session on X11 setups where the
/// server's "zap" option is on (and the X server takes it before any app sees it). The same
/// key in the window and the pop-up; it can be changed in Settings → Shortcuts.
pub fn take_clear_key(ctx: &egui::Context) -> bool {
    crate::keymap::take(ctx, "window.clear")
}

/// Was the Help key pressed (consumed if so)? F1 everywhere; on a Mac also ⌘? (⌘⇧/: egui
/// reports it as "?" or as "/" with Shift, by keyboard). It can be changed in Settings →
/// Shortcuts.
pub fn take_help_key(ctx: &egui::Context) -> bool {
    crate::keymap::take(ctx, "window.help")
}

/// Which link key was pressed (consumed if so), #222: ⌘L opens the link in the browser, ⇧⌘L
/// copies it without tracking parameters, ⇧⌘M copies it as a Markdown link. Whether the selected
/// item is a link is for the caller (`ShelfApp::use_link`); Enter is never one of these.
pub fn take_link_key(ctx: &egui::Context) -> Option<crate::app::LinkAction> {
    ctx.input_mut(link_key_in)
}

/// `take_link_key` for code that already holds the input.
pub fn link_key_in(i: &mut egui::InputState) -> Option<crate::app::LinkAction> {
    use crate::app::LinkAction;
    [
        ("link.clean", LinkAction::CopyClean),
        ("link.markdown", LinkAction::CopyMarkdown),
        ("link.open", LinkAction::Open),
    ]
    .into_iter()
    .find_map(|(id, act)| crate::keymap::take_in(i, id, false).then_some(act))
}

/// Which colour key was pressed (consumed if so), #219: ⇧⌘H copies a colour as HEX, ⇧⌘R as RGB,
/// ⇧⌘G as HSL. Whether the selected item is a colour is for the caller (`ShelfApp::use_color`).
pub fn take_color_key(ctx: &egui::Context) -> Option<clipcraft_color::Format> {
    ctx.input_mut(color_key_in)
}

/// `take_color_key` for code that already holds the input.
pub fn color_key_in(i: &mut egui::InputState) -> Option<clipcraft_color::Format> {
    use clipcraft_color::Format;
    [
        ("color.hex", Format::Hex),
        ("color.rgb", Format::Rgb),
        ("color.hsl", Format::Hsl),
    ]
    .into_iter()
    .find_map(|(id, fmt)| crate::keymap::take_in(i, id, false).then_some(fmt))
}

/// May Delete, ⌘⌫ (Ctrl+Backspace) and ⌘Z act on the list? Not while the person is typing in a
/// text field: those keys edit text there. The search box with nothing in it is the exception,
/// since it holds the focus whenever History is open and there is no text to edit.
pub fn list_may_take_edit_keys(text_focused: bool, search_focused: bool, search: &str) -> bool {
    !text_focused || (search_focused && search.is_empty())
}
#[cfg(test)]
mod tests;
