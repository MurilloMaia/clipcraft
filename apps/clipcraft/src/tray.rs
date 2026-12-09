//! Menu-bar (macOS) / system-tray (Windows, Linux) icon with a menu that lists the
//! recent history, the snippet folders and the app's commands.

use crate::feedback::Look;
use crate::folder_tree;
use crate::store::{self, ClipData, Store, TrayIconMark};
use crate::sync::LockExt;
use eframe::egui;
use std::sync::{Arc, Mutex};
use tray_icon::menu::Icon;
use tray_icon::menu::accelerator::Accelerator;
use tray_icon::menu::{
    CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{TrayIcon, TrayIconBuilder, TrayIconEvent};

pub const SHOW: &str = "show";
pub const IGNORE_NEXT: &str = "ignore-next";
pub const SNIPPETS: &str = "snippets";
pub const SETTINGS: &str = "settings";
pub const SECRETS: &str = "secrets";
pub const PAUSE: &str = "pause";
pub const CLEAR: &str = "clear";
pub const QUIT: &str = "quit";
pub const UPDATE: &str = "update";
pub const CHECK_UPDATES: &str = "check-updates";

pub enum Action {
    Show,
    Snippets,
    Settings,
    SecretsTab,
    TogglePause,
    IgnoreNext,
    Clear,
    Quit,
    /// "Version X is available": opens Settings → About.
    ShowUpdate,
    CheckUpdates,
    Clip(u64),
    Snippet(u64),
    Secret(u64),
}

pub fn parse(id: &str) -> Option<Action> {
    Some(match id {
        SHOW => Action::Show,
        SNIPPETS => Action::Snippets,
        SETTINGS => Action::Settings,
        SECRETS => Action::SecretsTab,
        PAUSE => Action::TogglePause,
        IGNORE_NEXT => Action::IgnoreNext,
        CLEAR => Action::Clear,
        QUIT => Action::Quit,
        UPDATE => Action::ShowUpdate,
        CHECK_UPDATES => Action::CheckUpdates,
        other => {
            if let Some(n) = other.strip_prefix("clip:") {
                Action::Clip(n.parse().ok()?)
            } else if let Some(n) = other.strip_prefix("secret:") {
                Action::Secret(n.parse().ok()?)
            } else {
                let n = other.strip_prefix("snip:")?;
                Action::Snippet(n.parse().ok()?)
            }
        }
    })
}

/// The mark a setting with no stored choice means on this system: the monochrome ClipCraft
/// mark on macOS (the system tints it for light and dark bars), the colour ClipCraft icon on
/// Windows and Linux. The model crate takes it as an argument, so it stays platform-free.
pub(crate) const fn default_mark() -> TrayIconMark {
    if cfg!(target_os = "macos") {
        TrayIconMark::AppMark
    } else {
        TrayIconMark::AppIcon
    }
}

pub struct Tray {
    icon: TrayIcon,
    /// (history version, paused, ignore next, newer version) the menu was last built for.
    built_for: Option<(u64, bool, bool, Option<String>)>,
    style: TrayIconMark,
    /// The mark on the icon right now (#232), for a moment after a copy.
    look: crate::feedback::Look,
    /// The clock of a waiting temporary item (#364): its pie slices, `None` when none waits.
    clock: Option<u8>,
}

/// Route tray clicks to the app: menu choices are queued and the app is woken up.
pub fn install_handlers(pending: Arc<Mutex<Vec<String>>>, ctx: egui::Context) {
    let p = pending.clone();
    let c = ctx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        p.lock_or_recover().push(e.id.0.clone());
        c.request_repaint();
    })));
    // Double-click on the tray icon (Windows / Linux) opens the window.
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::DoubleClick { .. } = e {
            pending.lock_or_recover().push(SHOW.to_string());
            ctx.request_repaint();
        }
    }));
}

/// Why the menu-bar or tray icon couldn't be made (the system's words).
#[derive(Debug, thiserror::Error)]
pub enum TrayError {
    #[error(transparent)]
    Icon(#[from] tray_icon::BadIcon),
    #[error(transparent)]
    System(#[from] tray_icon::Error),
}

impl Tray {
    pub fn new(style: TrayIconMark) -> Result<Self, TrayError> {
        let builder = TrayIconBuilder::new()
            .with_tooltip("ClipCraft — clipboard history")
            .with_menu(Box::new(Menu::new()));
        #[cfg(target_os = "macos")]
        let builder = if style == TrayIconMark::AppIcon {
            // The colour app icon is drawn as it is, not tinted like the monochrome marks.
            builder.with_icon(app_color_icon(Look::Normal, None)?)
        } else {
            builder.with_icon_templated(template_icon(style, Look::Normal, None)?)
        };
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(color_icon(style, Look::Normal, None)?);
        let icon = builder.build()?;
        Ok(Self {
            icon,
            built_for: None,
            style,
            look: Look::Normal,
            clock: None,
        })
    }

    /// Show the mark of a copy on the icon (`Normal` takes it away again). Nothing happens when
    /// the icon already looks that way.
    pub fn set_look(&mut self, look: Look) {
        if look == self.look {
            return;
        }
        self.look = look;
        self.draw_icon();
    }

    /// Show the clock of a waiting temporary item with this many slices (`tray_clock::steps_left`),
    /// or take it away (`None`). Nothing is sent to the system when the icon already looks that way.
    pub fn set_clock(&mut self, clock: Option<u8>) {
        if clock == self.clock {
            return;
        }
        self.clock = clock;
        self.draw_icon();
    }

    /// Send the icon for the current style, look and clock to the system.
    fn draw_icon(&self) {
        // On macOS each setter also sets the template flag, so switching between the colour
        // icon (not a template) and a monochrome mark (a template) at run time stays right.
        #[cfg(target_os = "macos")]
        if self.style == TrayIconMark::AppIcon {
            if let Ok(i) = app_color_icon(self.look, self.clock) {
                let _ = self.icon.set_icon(Some(i));
            }
        } else if let Ok(i) = template_icon(self.style, self.look, self.clock) {
            let _ = self.icon.set_icon_templated(Some(i));
        }
        #[cfg(not(target_os = "macos"))]
        if let Ok(i) = color_icon(self.style, self.look, self.clock) {
            let _ = self.icon.set_icon(Some(i));
        }
    }

    /// Where the icon sits on screen (points, top-left origin), for opening the pop-up under it.
    pub fn icon_rect(&self, pixels_per_point: f32) -> Option<egui::Rect> {
        let r = self.icon.rect()?;
        let k = pixels_per_point.max(0.5);
        Some(egui::Rect::from_min_size(
            egui::pos2(r.position.x as f32 / k, r.position.y as f32 / k),
            egui::vec2(r.size.width as f32 / k, r.size.height as f32 / k),
        ))
    }

    /// Rebuild the menu when the history, snippets or settings changed, or a newer version
    /// (`newer`) was found.
    pub fn refresh(&mut self, store: &mut Store, newer: Option<&str>) {
        let style = store.settings.effective_tray_icon_mark(default_mark());
        if style != self.style {
            self.style = style;
            self.draw_icon();
        }
        let key = (
            store.version,
            store.paused,
            store.ignore_next,
            newer.map(str::to_string),
        );
        if self.built_for.as_ref() == Some(&key) {
            return;
        }
        self.built_for = Some(key);
        self.icon.set_menu(Some(Box::new(build_menu(store, newer))));
    }
}

fn label(store: &Store, c: &store::Clip, n: Option<usize>) -> String {
    let st = &store.settings;
    let max = st.title_length.clamp(10, 200);
    let icons = st.tray_show_icons;
    let text = match &c.data {
        // A pin the person named shows its title (#228).
        ClipData::Text(_) if c.pin_title().is_some() => {
            c.pin_title().unwrap_or_default().to_string()
        }
        ClipData::Image { .. } => {
            let name = c.display_name().unwrap_or_default();
            if icons && !st.tray_show_images {
                format!("🖼 {name}")
            } else {
                name
            }
        }
        ClipData::Files { .. } => {
            let name: String = c
                .display_name()
                .unwrap_or_default()
                .chars()
                .take(max)
                .collect();
            if icons { format!("📄 {name}") } else { name }
        }
        ClipData::Secret { secret_id } => {
            // The padlock always marks secrets.
            format!("🔒 {}", store.secret_name(*secret_id).unwrap_or("Secret"))
        }
        ClipData::Text(t) => match c.sensitive {
            Some(k) if st.mask_sensitive => format!("{} {}", k.label(), store::mask(t, k)),
            _ => {
                let line = t
                    .trim()
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    .unwrap_or("");
                let mut s: String = line.chars().take(max).collect();
                if line.chars().count() > max || t.trim().lines().count() > 1 {
                    s.push('…');
                }
                s
            }
        },
    };
    let pin = if c.pinned && icons { "📌 " } else { "" };
    let timer = if c.expires_at.is_some() && icons {
        "  ⏱"
    } else {
        ""
    };
    // Menu labels treat '&' as a mnemonic marker on some systems.
    let text = text.replace('&', "&&");
    match n {
        Some(n) if st.show_numbers => format!("{n}. {pin}{text}{timer}"),
        _ => format!("{pin}{text}{timer}"),
    }
}

/// The swatch picture of a menu item: the colour in a grey frame, over a checkerboard when it is
/// see-through (#219).
fn swatch(c: clipcraft_color::Rgba) -> Option<Icon> {
    let n = 32usize;
    let mut px = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let edge = x < 2 || y < 2 || x >= n - 2 || y >= n - 2;
            if edge {
                px.extend_from_slice(&[128, 128, 128, 255]);
            } else {
                let [r, g, b] = clipcraft_color::over_checker(c, x as u32, y as u32, 8);
                px.extend_from_slice(&[r, g, b, 255]);
            }
        }
    }
    Icon::from_rgba(px, n as u32, n as u32).ok()
}

fn thumbnail(store: &mut Store, id: u64) -> Option<Icon> {
    let img = store.image(id)?;
    let (w, h) = (img.0 as u32, img.1 as u32);
    let buf = image::RgbaImage::from_raw(w, h, img.2.clone())?;
    // Fit inside the chosen preview box (macOS draws menu pictures at most 18 points tall).
    let bw = store.settings.tray_image_w.max(8) as f32;
    let bh = store.settings.tray_image_h.max(8) as f32;
    let scale = (bw / w as f32).min(bh / h as f32).min(1.0);
    let (tw, th) = (
        ((w as f32 * scale) as u32).max(1),
        ((h as f32 * scale) as u32).max(1),
    );
    let small = image::imageops::thumbnail(&buf, tw, th);
    Icon::from_rgba(small.into_raw(), tw, th).ok()
}

/// What a menu item shows before its text: a picture's thumbnail or a colour code's swatch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ItemIcon {
    None,
    Thumbnail(u64),
    Swatch(clipcraft_color::Rgba),
}

/// One line of the menu, before it is made into `muda` items: the menu's order and words are
/// decided here (and tested on every system), the drawing is the system's.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Line {
    /// A disabled line that names the group under it ("Pinned", "History", "Snippets").
    Header(String),
    /// A disabled line that says why a group is empty.
    Note(String),
    Item {
        id: String,
        text: String,
        enabled: bool,
        accel: Option<String>,
        icon: ItemIcon,
    },
    /// A line with a tick (Ignore next copy).
    Check {
        id: String,
        text: String,
        checked: bool,
    },
    Sub {
        text: String,
        lines: Vec<Line>,
    },
    Separator,
}

fn item(id: &str, text: &str, accel: Option<&str>) -> Line {
    Line::Item {
        id: id.to_string(),
        text: text.to_string(),
        enabled: true,
        accel: accel.map(str::to_string),
        icon: ItemIcon::None,
    }
}

fn clip_line(store: &Store, c: &store::Clip, n: Option<usize>, shortcut: Option<usize>) -> Line {
    let icon = match &c.data {
        ClipData::Image { .. } if store.settings.tray_show_images => ItemIcon::Thumbnail(c.id),
        ClipData::Text(t) if store.settings.tray_color_preview && c.sensitive.is_none() => {
            clipcraft_color::parse(t, store.settings.color_options())
                .map_or(ItemIcon::None, ItemIcon::Swatch)
        }
        _ => ItemIcon::None,
    };
    Line::Item {
        id: format!("clip:{}", c.id),
        text: label(store, c, n),
        enabled: true,
        // The key of "Use item k", as the keymap has it (nothing when the person removed it).
        accel: shortcut
            .and_then(|k| crate::keymap::accelerator(crate::keys::QUICK.get(k.checked_sub(1)?)?)),
        icon,
    }
}

/// A snippet's line: its title (`&` doubled), and the id `snip:<id>` that pastes it.
fn snippet_line(sn: &store::Snippet) -> Line {
    item(
        &format!("snip:{}", sn.id),
        &sn.title.replace('&', "&&"),
        None,
    )
}

/// How many menus deep a folder goes: the Snippets sidebar's depth (a top-level folder and one
/// level of sub-folders, `folder_tree`), kept as a limit here so a tree read from a damaged file
/// can never make the menu endless. A folder below it is not listed.
const MAX_FOLDER_DEPTH: usize = 2;

/// A folder as a menu of its own: its snippets first, then its enabled sub-folders as menus
/// (a disabled folder, with everything under it, is left out); "Empty" when it has neither.
fn folder_line(folders: &[store::Folder], f: &store::Folder, depth: usize) -> Line {
    let mut lines: Vec<Line> = f.snippets.iter().map(snippet_line).collect();
    if depth + 1 < MAX_FOLDER_DEPTH {
        lines.extend(
            folder_tree::children(folders, f.id)
                .into_iter()
                .filter(|c| c.enabled && !c.loose)
                .map(|c| folder_line(folders, c, depth + 1)),
        );
    }
    if lines.is_empty() {
        lines.push(Line::Note(crate::i18n::t("Empty").to_string()));
    }
    Line::Sub {
        text: f.name.replace('&', "&&"),
        lines,
    }
}

/// The menu (spec §6.10, `09-01` … `09-04`): a "Pinned" header above the pinned items; the history header ("History", or "History
/// (paused)") with the numbered items and their number keys, the rest in groups "11 – 20"; the
/// snippet folders; the Secrets submenu; "Pause saving" ("Resume saving", without a tick, while
/// paused), Ignore next copy, Clear history…; Open ClipCraft…, Edit snippets…, Manage secrets…,
/// Settings…; the update line when a newer version is out, Check for updates; Quit ClipCraft. The ids `parse` reads never change. The same
/// order on every system; the keys are shown the system's way (⌘1 / Ctrl+1), and ⌘Q only on
/// the Mac, where the menu-bar menu shows it.
pub(crate) fn menu_lines(store: &Store, newer: Option<&str>, os: crate::theme::Os) -> Vec<Line> {
    let t = crate::i18n::t;
    let st = &store.settings;
    let mut out = Vec::new();

    let ordered = store.ordered();
    let pinned: Vec<&store::Clip> = ordered.iter().copied().filter(|c| c.pinned).collect();
    let rest: Vec<&store::Clip> = ordered.iter().copied().filter(|c| !c.pinned).collect();
    let first = if st.numbers_from_zero { 0 } else { 1 };

    let snippets = |out: &mut Vec<Line>| {
        let folders: Vec<&store::Folder> = store.folders.iter().filter(|f| f.enabled).collect();
        if !st.tray_show_snippets || folders.iter().all(|f| f.loose && f.snippets.is_empty()) {
            return;
        }
        out.push(Line::Header(t("Snippets").to_string()));
        // Snippets that are in no folder come first, straight in the menu. Then each top-level
        // folder is a menu named by its own name, holding its snippets and then its sub-folders
        // as menus, in the order the Snippets sidebar lists them (#365).
        for f in folders.iter().filter(|f| f.loose) {
            out.extend(f.snippets.iter().map(snippet_line));
        }
        for f in folders.iter().filter(|f| !f.loose && f.parent.is_none()) {
            out.push(folder_line(&store.folders, f, 0));
        }
        out.push(Line::Separator);
    };

    if st.snippets_above_history {
        snippets(&mut out);
    }

    if !pinned.is_empty() {
        out.push(Line::Header(t("Pinned").to_string()));
        for c in &pinned {
            out.push(clip_line(store, c, None, None));
        }
    }
    out.push(Line::Header(
        if store.paused {
            t("History (paused)")
        } else {
            t("History")
        }
        .to_string(),
    ));
    if ordered.is_empty() {
        out.push(Line::Note(t("Nothing copied yet").to_string()));
    }
    // Number keys pick the first ten numbered items (wherever they are shown).
    let shortcut = |i: usize| -> Option<usize> {
        (st.tray_number_shortcuts && i < 10).then_some((i + first) % 10)
    };
    let inline = st.tray_inline.min(rest.len());
    for (i, c) in rest.iter().take(inline).enumerate() {
        out.push(clip_line(store, c, Some(i + first), shortcut(i)));
    }
    // The rest goes into folders of `group_size`, like "11 – 20".
    let g = st.group_size.max(1);
    let mut start = inline;
    while start < rest.len() {
        let end = (start + g).min(rest.len());
        let lines = rest[start..end]
            .iter()
            .enumerate()
            .map(|(i, c)| clip_line(store, c, Some(start + i + first), shortcut(start + i)))
            .collect();
        out.push(Line::Sub {
            text: format!("{} – {}", start + first, end - 1 + first),
            lines,
        });
        start = end;
    }
    out.push(Line::Separator);

    if !st.snippets_above_history {
        snippets(&mut out);
    }

    if !store.secrets.is_empty() {
        let lines = store
            .secrets
            .iter()
            .map(|x| {
                item(
                    &format!("secret:{}", x.id),
                    &x.name.replace('&', "&&"),
                    None,
                )
            })
            .collect();
        out.push(Line::Sub {
            text: format!("🔒 {}", t("Secrets")),
            lines,
        });
        out.push(Line::Separator);
    }

    // While paused the item says what it will do, without a tick (`09-04`).
    out.push(item(
        PAUSE,
        if store.paused {
            t("Resume saving")
        } else {
            t("Pause saving")
        },
        None,
    ));
    out.push(Line::Check {
        id: IGNORE_NEXT.to_string(),
        text: t("Ignore next copy").to_string(),
        checked: store.ignore_next,
    });
    if st.tray_clear_item {
        let text = if st.confirm_clear {
            t("Clear history…")
        } else {
            t("Clear history")
        };
        out.push(Line::Item {
            id: CLEAR.to_string(),
            text: text.to_string(),
            enabled: !rest.is_empty(),
            accel: None,
            icon: ItemIcon::None,
        });
    }
    out.push(Line::Separator);
    out.push(item(SHOW, t("Open ClipCraft…"), None));
    out.push(item(SNIPPETS, t("Edit snippets…"), None));
    out.push(item(SECRETS, t("Manage secrets…"), None));
    out.push(item(
        SETTINGS,
        t("Settings…"),
        crate::keymap::accelerator("window.settings").as_deref(),
    ));
    out.push(Line::Separator);
    // The quiet indicator (#74, #91): one line when a newer version is out (it opens About),
    // and the manual check.
    if let Some(v) = newer {
        out.push(item(
            UPDATE,
            &crate::i18n::tf("Version {} is available…", &[&v]),
            None,
        ));
    }
    out.push(item(CHECK_UPDATES, t("Check for updates"), None));
    out.push(Line::Separator);
    let quit_key = (os == crate::theme::Os::Mac).then_some("CmdOrCtrl+Q");
    out.push(item(QUIT, t("Quit ClipCraft"), quit_key));
    out
}

/// The `muda` items for some lines (pictures loaded as their items are made).
fn append_lines(store: &mut Store, lines: &[Line], add: &mut dyn FnMut(&dyn IsMenuItem)) {
    for line in lines {
        match line {
            Line::Header(text) | Line::Note(text) => add(&MenuItem::new(text, false, None)),
            Line::Separator => add(&PredefinedMenuItem::separator()),
            Line::Check { id, text, checked } => add(&CheckMenuItem::with_id(
                id.as_str(),
                text,
                true,
                *checked,
                None,
            )),
            Line::Item {
                id,
                text,
                enabled,
                accel,
                icon,
            } => {
                let accel = accel.as_deref().and_then(|a| a.parse::<Accelerator>().ok());
                let icon = match icon {
                    ItemIcon::None => None,
                    ItemIcon::Thumbnail(clip) => thumbnail(store, *clip),
                    ItemIcon::Swatch(col) => swatch(*col),
                };
                match icon {
                    Some(i) => add(&IconMenuItem::with_id(
                        id.as_str(),
                        text,
                        *enabled,
                        Some(i),
                        accel,
                    )),
                    None => add(&MenuItem::with_id(id.as_str(), text, *enabled, accel)),
                }
            }
            Line::Sub { text, lines } => {
                let sub = Submenu::new(text, true);
                append_lines(store, lines, &mut |i| {
                    let _ = sub.append(i);
                });
                add(&sub);
            }
        }
    }
}

fn build_menu(store: &mut Store, newer: Option<&str>) -> Menu {
    let lines = menu_lines(store, newer, crate::theme::os());
    let menu = Menu::new();
    append_lines(store, &lines, &mut |i| {
        let _ = menu.append(i);
    });
    menu
}

/// Draw the exact tray glyph in the Settings picker, tinted for the current appearance.
/// The shared mark texture for the picker and the native tray icon.
pub(crate) fn mark_texture(ctx: &egui::Context, style: TrayIconMark) -> egui::TextureHandle {
    let id = ctx
        .viewport_id()
        .0
        .with(egui::IdSalt::new(("clipcraft-tray-mark", style)));
    ctx.data(|data| data.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let n = 44usize;
            // The colour icon keeps its colours (the picker draws it untinted); the other marks
            // are white masks the picker tints.
            let rgba: Vec<u8> = if style == TrayIconMark::AppIcon {
                app_icon_rgba(n)
            } else {
                mark_alpha(style, n)
                    .iter()
                    .flat_map(|alpha| [255, 255, 255, *alpha])
                    .collect()
            };
            let texture = ctx.load_texture(
                format!("tray-mark-{style:?}"),
                egui::ColorImage::from_rgba_unmultiplied([n, n], &rgba),
                egui::TextureOptions::LINEAR,
            );
            ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        })
}

/// Fallback vector marks if a bundled PNG cannot be decoded, plus the legacy bookmark.
fn glyph(style: TrayIconMark, n: usize) -> Vec<bool> {
    let mut m = vec![false; n * n];
    let s = n as f32 / 44.0;
    match style {
        TrayIconMark::AppIcon | TrayIconMark::AppMark | TrayIconMark::AppMarkTile => {
            // Keep the same open, monoline construction as the other tray marks. A filled
            // silhouette loses the familiar clipboard shape when macOS scales it down.
            rounded_rect_outline(&mut m, n, s, (8.0, 8.0, 36.0, 41.0), 3.0, 2.8);
            rounded_rect_outline(&mut m, n, s, (16.0, 3.0, 28.0, 12.0), 2.5, 2.8);
            line(&mut m, n, s, (15.0, 20.0), (29.0, 20.0), 2.5);
            line(&mut m, n, s, (15.0, 26.0), (29.0, 26.0), 2.5);
            line(&mut m, n, s, (15.0, 32.0), (25.0, 32.0), 2.5);
        }
        TrayIconMark::Stack => {
            rounded_rect_outline(&mut m, n, s, (14.0, 5.0, 37.0, 34.0), 2.0, 2.7);
            rounded_rect_outline(&mut m, n, s, (7.0, 10.0, 30.0, 39.0), 2.0, 2.7);
        }
        TrayIconMark::PaperClip => polyline(
            &mut m,
            n,
            s,
            &[
                (30.0, 7.0),
                (35.0, 12.0),
                (35.0, 28.0),
                (33.0, 33.0),
                (28.0, 37.0),
                (22.0, 37.0),
                (17.0, 32.0),
                (17.0, 17.0),
                (19.0, 13.0),
                (23.0, 12.0),
                (27.0, 15.0),
                (27.0, 29.0),
            ],
            2.7,
        ),
        TrayIconMark::Scissors => {
            circle(&mut m, n, s, (12.0, 30.0), 3.5, 2.5);
            circle(&mut m, n, s, (12.0, 38.0), 3.5, 2.5);
            line(&mut m, n, s, (15.0, 28.0), (35.0, 8.0), 2.7);
            line(&mut m, n, s, (15.0, 32.0), (35.0, 39.0), 2.7);
            line(&mut m, n, s, (19.0, 30.0), (36.0, 23.0), 2.7);
        }
        TrayIconMark::TabsFilled => {
            rounded_rect_outline(&mut m, n, s, (14.0, 5.0, 37.0, 34.0), 2.0, 2.7);
            rounded_rect_outline(&mut m, n, s, (7.0, 10.0, 30.0, 39.0), 2.0, 2.7);
        }
        TrayIconMark::Bookmark => {
            polyline(
                &mut m,
                n,
                s,
                &[
                    (13.0, 6.0),
                    (31.0, 6.0),
                    (31.0, 38.0),
                    (22.0, 32.0),
                    (13.0, 38.0),
                    (13.0, 6.0),
                ],
                2.7,
            );
        }
    }
    m
}

fn circle(mask: &mut [bool], n: usize, scale: f32, center: (f32, f32), radius: f32, width: f32) {
    for y in 0..n {
        for x in 0..n {
            let px = (x as f32 + 0.5) / scale;
            let py = (y as f32 + 0.5) / scale;
            if ((px - center.0).hypot(py - center.1) - radius).abs() <= width / 2.0 {
                mask[y * n + x] = true;
            }
        }
    }
}

fn line(mask: &mut [bool], n: usize, scale: f32, from: (f32, f32), to: (f32, f32), width: f32) {
    let (x0, y0) = from;
    let (x1, y1) = to;
    let vx = x1 - x0;
    let vy = y1 - y0;
    let len2 = vx * vx + vy * vy;
    let radius = width / 2.0;
    for y in 0..n {
        for x in 0..n {
            let px = (x as f32 + 0.5) / scale;
            let py = (y as f32 + 0.5) / scale;
            let t = (((px - x0) * vx + (py - y0) * vy) / len2).clamp(0.0, 1.0);
            let dx = px - (x0 + t * vx);
            let dy = py - (y0 + t * vy);
            if dx.hypot(dy) <= radius {
                mask[y * n + x] = true;
            }
        }
    }
}

fn mark_png(style: TrayIconMark) -> Option<&'static [u8]> {
    Some(match style {
        TrayIconMark::PaperClip => include_bytes!("../../../assets/icons/tray/paperclip.png"),
        TrayIconMark::Scissors => include_bytes!("../../../assets/icons/tray/scissors.png"),
        TrayIconMark::Stack => include_bytes!("../../../assets/icons/tray/tabs-outline.png"),
        TrayIconMark::TabsFilled => include_bytes!("../../../assets/icons/tray/tabs-filled.png"),
        TrayIconMark::AppMark => include_bytes!("../../../assets/icons/tray/clipcraft-mark.png"),
        TrayIconMark::AppMarkTile => {
            include_bytes!("../../../assets/icons/tray/clipcraft-mark-tile.png")
        }
        TrayIconMark::Bookmark | TrayIconMark::AppIcon => return None,
    })
}

/// Alpha mask at the requested native size. The source SVG is rasterized with antialiasing at
/// 44 × 44, then resized for system trays that ask for a smaller image.
fn mark_alpha(style: TrayIconMark, n: usize) -> Vec<u8> {
    if style == TrayIconMark::AppIcon {
        return app_icon_rgba(n)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| px[3])
            .collect();
    }
    if let Some(bytes) = mark_png(style)
        && let Ok(image) = image::load_from_memory(bytes)
    {
        let resized = image::imageops::resize(
            &image.to_rgba8(),
            n as u32,
            n as u32,
            image::imageops::FilterType::Lanczos3,
        );
        return resized.pixels().map(|pixel| pixel[3]).collect();
    }
    glyph(style, n)
        .into_iter()
        .map(|on| if on { 255 } else { 0 })
        .collect()
}

fn polyline(mask: &mut [bool], n: usize, scale: f32, points: &[(f32, f32)], width: f32) {
    for pair in points.windows(2) {
        line(mask, n, scale, pair[0], pair[1], width);
    }
}

fn rounded_rect_outline(
    mask: &mut [bool],
    n: usize,
    scale: f32,
    bounds: (f32, f32, f32, f32),
    radius: f32,
    width: f32,
) {
    let (x0, y0, x1, y1) = bounds;
    let start_x = (x0 * scale).floor().max(0.0) as usize;
    let start_y = (y0 * scale).floor().max(0.0) as usize;
    let end_x = ((x1 * scale).ceil() as usize).min(n);
    let end_y = ((y1 * scale).ceil() as usize).min(n);
    let half_w = (x1 - x0) / 2.0;
    let half_h = (y1 - y0) / 2.0;
    for y in start_y..end_y {
        for x in start_x..end_x {
            let px = (x as f32 + 0.5) / scale;
            let py = (y as f32 + 0.5) / scale;
            let qx = (px - (x0 + half_w)).abs() - (half_w - radius);
            let qy = (py - (y0 + half_h)).abs() - (half_h - radius);
            let outside = qx.max(0.0).hypot(qy.max(0.0));
            let inside = qx.max(qy).min(0.0);
            let distance = outside + inside - radius;
            if distance.abs() <= width / 2.0 {
                mask[y * n + x] = true;
            }
        }
    }
}

/// The colour ClipCraft icon at `n` × `n` px as straight RGBA: the tray's own image (44 px on
/// macOS, 48 px elsewhere) as it is, or resized for another size.
fn app_icon_rgba(n: usize) -> Vec<u8> {
    let icon = crate::app_icon::tray();
    if icon.size as usize == n {
        return icon.rgba;
    }
    match image::RgbaImage::from_raw(icon.size, icon.size, icon.rgba) {
        Some(img) => image::imageops::resize(
            &img,
            n as u32,
            n as u32,
            image::imageops::FilterType::Lanczos3,
        )
        .into_raw(),
        None => vec![0; n * n * 4],
    }
}

/// The colour app icon for the tray, with the mark of a copy on it. The dot is a green that
/// shows on a light and on a dark bar.
fn app_color_icon(look: Look, clock: Option<u8>) -> Result<tray_icon::Icon, tray_icon::BadIcon> {
    const DOT: [u8; 3] = [46, 184, 92];
    let mut icon = crate::app_icon::tray();
    if let Some(steps) = clock {
        crate::tray_clock::paint(
            &mut icon.rgba,
            icon.size as usize,
            steps,
            crate::tray_clock::COLOR,
        );
    }
    crate::feedback::paint(&mut icon.rgba, icon.size as usize, look, DOT);
    tray_icon::Icon::from_rgba(icon.rgba, icon.size, icon.size)
}

/// Menu-bar icon drawn in black with transparency; macOS tints it for light/dark menu bars.
#[cfg(target_os = "macos")]
fn template_icon(
    style: TrayIconMark,
    look: Look,
    clock: Option<u8>,
) -> Result<tray_icon::Icon, tray_icon::BadIcon> {
    let n = 44usize;
    let alpha = mark_alpha(style, n);
    let mut rgba = vec![0u8; n * n * 4];
    for (i, a) in alpha.into_iter().enumerate() {
        rgba[i * 4..i * 4 + 4].copy_from_slice(&[0, 0, 0, a]);
    }
    // A template icon is tinted by the system from its shape alone: the clock and the dot are
    // black too.
    if let Some(steps) = clock {
        crate::tray_clock::paint(&mut rgba, n, steps, [0, 0, 0]);
    }
    crate::feedback::paint(&mut rgba, n, look, [0, 0, 0]);
    tray_icon::Icon::from_rgba(rgba, n as u32, n as u32)
}

#[cfg(not(target_os = "macos"))]
fn color_icon(
    style: TrayIconMark,
    look: Look,
    clock: Option<u8>,
) -> Result<tray_icon::Icon, tray_icon::BadIcon> {
    // The dot of a saved copy: a green that shows on a light and on a dark taskbar.
    const DOT: [u8; 3] = [46, 184, 92];
    if style == TrayIconMark::AppIcon {
        return app_color_icon(look, clock);
    }
    let n = 32usize;
    let alpha = mark_alpha(style, n);
    let mut rgba = vec![0u8; n * n * 4];
    for (i, a) in alpha.into_iter().enumerate() {
        rgba[i * 4..i * 4 + 4].copy_from_slice(&[64, 120, 255, a]);
    }
    if let Some(steps) = clock {
        crate::tray_clock::paint(&mut rgba, n, steps, crate::tray_clock::COLOR);
    }
    crate::feedback::paint(&mut rgba, n, look, DOT);
    tray_icon::Icon::from_rgba(rgba, n as u32, n as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Os;

    const ALL_OS: [Os; 4] = [Os::Mac, Os::Windows, Os::Gnome, Os::Kde];

    /// The ids of the menu's own items (not the clips, snippets and secrets), top to bottom.
    fn command_ids(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .filter_map(|l| match l {
                Line::Item { id, .. } | Line::Check { id, .. } if !id.contains(':') => {
                    Some(id.clone())
                }
                _ => None,
            })
            .collect()
    }

    fn tree_folder(
        id: u64,
        name: &str,
        parent: Option<u64>,
        titles: &[(u64, &str)],
    ) -> store::Folder {
        store::Folder {
            id,
            name: name.into(),
            enabled: true,
            parent,
            snippets: titles
                .iter()
                .map(|(i, t)| store::Snippet {
                    id: *i,
                    title: (*t).into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    /// The Snippets part of the menu: from its header to the separator after it.
    fn snippet_lines(folders: Vec<store::Folder>) -> Vec<Line> {
        crate::i18n::set_language(crate::i18n::Language::English);
        let mut s = Store::empty(None);
        s.settings.tray_show_snippets = true;
        s.settings.snippets_above_history = true;
        s.folders = folders;
        let lines = menu_lines(&s, None, Os::Mac);
        let start = header_at(&lines, "Snippets").expect("a Snippets header") + 1;
        let end = lines[start..]
            .iter()
            .position(|l| matches!(l, Line::Separator))
            .map_or(lines.len(), |n| start + n);
        lines[start..end].to_vec()
    }

    fn item_ids(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .filter_map(|l| match l {
                Line::Item { id, .. } => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    /// Snippet folders are a tree of menus named by their own names (#365): loose snippets
    /// straight in the menu first, then each folder's snippets before its sub-folders, with the
    /// ids `snip:<id>` unchanged, an empty sub-folder saying "Empty", and a disabled parent
    /// taking everything under it away.
    #[test]
    fn snippet_folders_are_a_tree_of_menus() {
        let mut loose = tree_folder(1, "No folder", None, &[(10, "loose & free")]);
        loose.loose = true;
        let python = tree_folder(2, "python", None, &[(20, "main")]);
        let io = tree_folder(3, "io", Some(2), &[(30, "read"), (31, "write")]);
        let data = tree_folder(4, "data", Some(2), &[]);
        let off = tree_folder(5, "off", None, &[(50, "hidden")]);
        let mut off_child = tree_folder(6, "inside", Some(5), &[(60, "also hidden")]);
        off_child.enabled = true;
        let mut off = off;
        off.enabled = false;
        let top = snippet_lines(vec![loose, python, io, data, off, off_child]);

        assert_eq!(item_ids(&top), ["snip:10"], "loose snippets come first");
        assert!(matches!(&top[0], Line::Item { text, .. } if text == "loose && free"));
        let subs: Vec<&Line> = top
            .iter()
            .filter(|l| matches!(l, Line::Sub { .. }))
            .collect();
        assert_eq!(
            subs.len(),
            1,
            "one top-level folder; the disabled one and its child are out"
        );
        let Line::Sub { text, lines } = subs[0] else {
            panic!("not a folder menu")
        };
        assert_eq!(text, "python", "named by its own name, not a path");
        assert_eq!(item_ids(lines), ["snip:20"]);
        assert!(
            matches!(lines[0], Line::Item { .. }),
            "its snippets come before its sub-folders"
        );
        let names: Vec<&str> = lines
            .iter()
            .filter_map(|l| match l {
                Line::Sub { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["io", "data"], "sub-folders in the sidebar's order");
        let Line::Sub {
            lines: io_lines, ..
        } = &lines[1]
        else {
            panic!("not a folder menu")
        };
        assert_eq!(item_ids(io_lines), ["snip:30", "snip:31"]);
        let Line::Sub {
            lines: data_lines, ..
        } = &lines[2]
        else {
            panic!("not a folder menu")
        };
        assert!(
            matches!(data_lines.as_slice(), [Line::Note(n)] if n == "Empty"),
            "an empty sub-folder says so"
        );
    }

    /// A top-level folder that holds only sub-folders is a menu of those, not "Empty"; a
    /// disabled sub-folder is left out of an enabled parent; `&` in a folder name is doubled.
    #[test]
    fn a_folder_of_only_sub_folders_and_a_disabled_sub_folder() {
        let a = tree_folder(1, "R&D", None, &[]);
        let b = tree_folder(2, "kept", Some(1), &[(20, "x")]);
        let mut c = tree_folder(3, "dropped", Some(1), &[(30, "y")]);
        c.enabled = false;
        let top = snippet_lines(vec![a, b, c]);
        let [Line::Sub { text, lines }] = top.as_slice() else {
            panic!("{top:?}")
        };
        assert_eq!(text, "R&&D");
        assert!(matches!(lines.as_slice(), [Line::Sub { text, .. }] if text == "kept"));
    }

    #[test]
    fn every_tray_mark_draws_a_distinct_visible_glyph() {
        let glyphs: Vec<_> = TrayIconMark::ALL
            .into_iter()
            .map(|mark| (mark, mark_alpha(mark, 44)))
            .collect();
        for (index, (mark, pixels)) in glyphs.iter().enumerate() {
            assert_eq!(pixels.len(), 44 * 44, "{mark:?} has the expected canvas");
            assert!(
                pixels.iter().any(|alpha| *alpha > 0),
                "{mark:?} has visible artwork"
            );
            assert!(
                pixels.contains(&0),
                "{mark:?} does not fill the whole canvas"
            );
            for (other, other_pixels) in &glyphs[index + 1..] {
                assert_ne!(pixels, other_pixels, "{mark:?} differs from {other:?}");
            }
        }
    }

    /// The monochrome ClipCraft mark is a solid clipboard 42 px tall on a 44 px canvas: its
    /// clip sits in a notch at the top, and the selected row (a box holding a check and a dash)
    /// and the two text lines are cut out of it. The picker, the template icon and the blue
    /// Windows/Linux mask all use it.
    #[test]
    fn the_monochrome_clipcraft_mark_is_a_solid_clipboard() {
        let n = 44usize;
        let image = image::load_from_memory(include_bytes!(
            "../../../assets/icons/tray/clipcraft-mark.png"
        ))
        .expect("the committed mark decodes")
        .to_rgba8();
        assert_eq!((image.width(), image.height()), (44, 44));
        let alpha = mark_alpha(TrayIconMark::AppMark, n);
        assert_eq!(alpha.len(), n * n);
        let at = |x: usize, y: usize| alpha[y * n + x];
        let solid_in = |cells: Vec<(usize, usize)>| -> Vec<(usize, usize)> {
            cells
                .into_iter()
                .filter(|&(x, y)| at(x, y) >= 128)
                .collect()
        };
        // It is nearly as tall as the canvas, narrower than it, and centred both ways.
        let column = solid_in((0..n).map(|y| (n / 2, y)).collect());
        let (top, bottom) = (column[0].1, column[column.len() - 1].1);
        assert!(bottom - top + 1 >= 40, "tall: {top}..{bottom}");
        assert!(
            top.abs_diff(n - 1 - bottom) <= 1,
            "centred: {top}..{bottom}"
        );
        let row = solid_in((0..n).map(|x| (x, n / 2 + 3)).collect());
        let (left, right) = (row[0].0, row[row.len() - 1].0);
        assert!(right - left + 1 < bottom - top + 1, "taller than wide");
        assert!(
            left.abs_diff(n - 1 - right) <= 1,
            "centred: {left}..{right}"
        );
        // The body is solid; the clip sits above it with a gap between them.
        assert!(at(8, 25) >= 200, "the body is solid");
        assert!(at(22, 3) >= 200, "the clip is solid");
        assert!(at(22, 7) < 64, "a gap between the clip and the body");
        // The selected row is a box cut out of the body, with a solid check and dash in it.
        assert!(at(28, 14) < 64, "the row's box is cut out");
        assert!(at(14, 19) >= 200, "the check is solid");
        assert!(at(27, 17) >= 200, "the dash after the check is solid");
        // The text lines below it are cut out too.
        assert!(at(21, 29) < 64, "the first line is cut out");
        // It is black with transparency, so a template icon tints it from the shape alone.
        assert!(
            image.pixels().all(|p| p[3] == 0 || p.0[..3] == [0, 0, 0]),
            "no colour in a monochrome mark"
        );
    }

    /// Both ClipCraft icons draw: the colour one keeps its colours (not a mask), the monochrome
    /// one is a mask, and the two differ.
    #[test]
    fn the_two_clipcraft_icons_differ_and_only_the_colour_one_has_colour() {
        let colour = app_icon_rgba(44);
        assert!(
            colour
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 0 && p[..3] != [0, 0, 0])
        );
        assert_ne!(
            mark_alpha(TrayIconMark::AppIcon, 44),
            mark_alpha(TrayIconMark::AppMark, 44)
        );
    }

    fn find<'a>(lines: &'a [Line], want: &str) -> Option<&'a Line> {
        lines
            .iter()
            .find(|l| matches!(l, Line::Item { id, .. } | Line::Check { id, .. } if id == want))
    }

    fn header_at(lines: &[Line], text: &str) -> Option<usize> {
        lines
            .iter()
            .position(|l| matches!(l, Line::Header(h) if h == text))
    }

    /// Every item is there on every system, in the spec's order (§6.10), and each id still means
    /// what `parse` reads (menu ids never change).
    #[test]
    fn tray_menu_items_are_present_on_every_system() {
        let mut s = crate::views::demo_store();
        s.settings.tray_clear_item = true;
        for os in ALL_OS {
            let lines = menu_lines(&s, Some("9.9.9"), os);
            assert_eq!(
                command_ids(&lines),
                [
                    PAUSE,
                    IGNORE_NEXT,
                    CLEAR,
                    SHOW,
                    SNIPPETS,
                    SECRETS,
                    SETTINGS,
                    UPDATE,
                    CHECK_UPDATES,
                    QUIT
                ],
                "{os:?}"
            );
            for id in command_ids(&lines) {
                assert!(parse(&id).is_some(), "{os:?}: {id} is not read back");
            }
            // The clips, snippets and secrets the menu lists are read back too.
            let mut picked = 0;
            let mut walk = vec![lines.clone()];
            while let Some(ls) = walk.pop() {
                for l in ls {
                    match l {
                        Line::Item { id, .. } if id.contains(':') => {
                            assert!(parse(&id).is_some(), "{id}");
                            picked += 1;
                        }
                        Line::Sub { lines, .. } => walk.push(lines),
                        _ => {}
                    }
                }
            }
            assert!(
                picked > 10,
                "{os:?}: the demo history, snippets and secrets are listed"
            );
            // Settings… shows its key everywhere (⌘, / Ctrl+,); Quit shows ⌘Q on the Mac only.
            assert!(
                matches!(find(&lines, SETTINGS), Some(Line::Item { accel: Some(a), .. }) if a == "CmdOrCtrl+Comma")
            );
            let quit_key = matches!(find(&lines, QUIT), Some(Line::Item { accel: Some(_), .. }));
            assert_eq!(quit_key, os == Os::Mac, "{os:?}");
            // The update line only while a newer version is out.
            assert!(find(&menu_lines(&s, None, os), UPDATE).is_none());
        }
    }

    /// "Pinned" names the pinned rows above the history (`09-01`); the history's own numbered
    /// rows come after its header, with number keys.
    #[test]
    fn pinned_rows_have_their_own_header() {
        let s = crate::views::demo_store();
        assert!(
            s.clips.iter().any(|c| c.pinned),
            "the demo data has pinned items"
        );
        let lines = menu_lines(&s, None, Os::Mac);
        let pinned = header_at(&lines, crate::i18n::t("Pinned")).expect("a Pinned header");
        let history = header_at(&lines, crate::i18n::t("History")).expect("a History header");
        assert!(pinned < history);
        let between: Vec<&Line> = lines[pinned + 1..history].iter().collect();
        let pinned_ids: Vec<String> = s
            .ordered()
            .iter()
            .filter(|c| c.pinned)
            .map(|c| format!("clip:{}", c.id))
            .collect();
        assert_eq!(between.len(), pinned_ids.len());
        assert!(
            between
                .iter()
                .zip(&pinned_ids)
                .all(|(l, id)| matches!(l, Line::Item { id: i, accel: None, .. } if i == id))
        );
        assert!(
            matches!(&lines[history + 1], Line::Item { accel: Some(a), .. } if a == "CmdOrCtrl+1")
        );
        // Without pinned items there is no Pinned header.
        let mut none = crate::views::demo_store();
        none.clips.iter_mut().for_each(|c| c.pinned = false);
        assert!(header_at(&menu_lines(&none, None, Os::Mac), crate::i18n::t("Pinned")).is_none());
    }

    /// #228: a pin the person named shows its title in the menu, in the order they gave the pins;
    /// an unpinned item shows its text as always.
    #[test]
    fn pinned_rows_show_their_title_and_the_order_given() {
        let mut s = crate::store::Store::empty(None);
        s.settings.save_duplicates = false;
        for t in ["one", "two", "three"] {
            s.add_text(t.to_string());
        }
        let id = |s: &crate::store::Store, t: &str| {
            s.clips.iter().find(|c| c.text() == Some(t)).unwrap().id
        };
        for t in ["one", "two"] {
            let i = id(&s, t);
            s.clips
                .iter_mut()
                .find(|c| c.id == i)
                .unwrap()
                .set_pinned(true);
        }
        let two = id(&s, "two");
        s.rename_clip(two, "Greeting");
        let one = id(&s, "one");
        s.move_pins(&[one], crate::reorder::MoveTo::Top).unwrap();
        let lines = menu_lines(&s, None, Os::Mac);
        let items: Vec<String> = lines
            .iter()
            .filter_map(|l| match l {
                Line::Item { text, id, .. } if id.starts_with("clip:") => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(items[0].contains("one"), "{items:?}");
        assert!(
            items[1].contains("Greeting") && !items[1].contains("two"),
            "{items:?}"
        );
        assert!(items[2].contains("three"), "{items:?}");
    }

    /// While paused the pause item reads "Resume saving" and has no tick (spec §6.10), and the
    /// history header says it is paused; its id is the same.
    #[test]
    fn tray_labels_while_paused() {
        let mut s = crate::views::demo_store();
        for paused in [false, true] {
            s.paused = paused;
            let lines = menu_lines(&s, None, Os::Windows);
            let want = if paused {
                crate::i18n::t("Resume saving")
            } else {
                crate::i18n::t("Pause saving")
            };
            assert!(
                matches!(find(&lines, PAUSE), Some(Line::Item { text, .. }) if text == want),
                "paused={paused}"
            );
            assert!(
                !lines
                    .iter()
                    .any(|l| matches!(l, Line::Check { id, .. } if id == PAUSE)),
                "never a ticked item"
            );
            let header = if paused {
                crate::i18n::t("History (paused)")
            } else {
                crate::i18n::t("History")
            };
            assert!(header_at(&lines, header).is_some());
        }
        assert!(matches!(parse(PAUSE), Some(Action::TogglePause)));
        // Ignore next copy keeps its tick.
        s.ignore_next = true;
        assert!(matches!(
            find(&menu_lines(&s, None, Os::Mac), IGNORE_NEXT),
            Some(Line::Check { checked: true, .. })
        ));
    }

    /// Nothing copied yet (`09-04`): the history header with its note, and every command.
    #[test]
    fn an_empty_history_still_has_every_command() {
        let s = crate::views::empty_demo_store();
        let lines = menu_lines(&s, None, Os::Gnome);
        let history = header_at(&lines, crate::i18n::t("History")).unwrap();
        assert!(
            matches!(&lines[history + 1], Line::Note(n) if n == crate::i18n::t("Nothing copied yet"))
        );
        assert!(header_at(&lines, crate::i18n::t("Pinned")).is_none());
        for id in [
            PAUSE,
            IGNORE_NEXT,
            SHOW,
            SNIPPETS,
            SECRETS,
            SETTINGS,
            CHECK_UPDATES,
            QUIT,
        ] {
            assert!(find(&lines, id).is_some(), "{id}");
        }
        // Clear history is there but off while there is nothing to clear.
        if let Some(Line::Item { enabled, .. }) = find(&lines, CLEAR) {
            assert!(!enabled);
        }
    }
}
