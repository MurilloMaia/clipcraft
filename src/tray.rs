//! Menu-bar (macOS) / system-tray (Windows, Linux) icon with a menu that lists the
//! recent history, the snippet folders and the app's commands.

use crate::store::{self, ClipData, Store, TrayIconStyle};
use eframe::egui;
use std::sync::{Arc, Mutex};
use tray_icon::menu::accelerator::Accelerator;
use tray_icon::menu::{CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::menu::Icon;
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
            } else if let Some(n) = other.strip_prefix("snip:") {
                Action::Snippet(n.parse().ok()?)
            } else {
                return None;
            }
        }
    })
}

pub struct Tray {
    icon: TrayIcon,
    /// (history version, paused, ignore next, newer version) the menu was last built for.
    built_for: Option<(u64, bool, bool, Option<String>)>,
    style: TrayIconStyle,
}

/// Route tray clicks to the app: menu choices are queued and the app is woken up.
pub fn install_handlers(pending: Arc<Mutex<Vec<String>>>, ctx: egui::Context) {
    let p = pending.clone();
    let c = ctx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        p.lock().unwrap().push(e.id.0.clone());
        c.request_repaint();
    })));
    // Double-click on the tray icon (Windows / Linux) opens the window.
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::DoubleClick { .. } = e {
            pending.lock().unwrap().push(SHOW.to_string());
            ctx.request_repaint();
        }
    }));
}

impl Tray {
    pub fn new(style: TrayIconStyle) -> Result<Self, String> {
        let builder = TrayIconBuilder::new()
            .with_tooltip("ClipCraft — clipboard history")
            .with_menu(Box::new(Menu::new()));
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(template_icon(style).map_err(|e| e.to_string())?);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(color_icon(style).map_err(|e| e.to_string())?);
        let icon = builder.build().map_err(|e| e.to_string())?;
        Ok(Self { icon, built_for: None, style })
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
        let style = store.settings.tray_icon_style;
        if style != self.style {
            self.style = style;
            #[cfg(target_os = "macos")]
            if let Ok(i) = template_icon(style) {
                let _ = self.icon.set_icon_templated(Some(i));
            }
            #[cfg(not(target_os = "macos"))]
            if let Ok(i) = color_icon(style) {
                let _ = self.icon.set_icon(Some(i));
            }
        }
        let key = (store.version, store.paused, store.ignore_next, newer.map(str::to_string));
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
        ClipData::Image { .. } => {
            let name = c.display_name().unwrap_or_default();
            if icons && !st.tray_show_images { format!("🖼 {name}") } else { name }
        }
        ClipData::Secret { secret_id } => {
            // The padlock always marks secrets.
            format!("🔒 {}", store.secret_name(*secret_id).unwrap_or("Secret"))
        }
        ClipData::Text(t) => match c.sensitive {
            Some(k) if st.mask_sensitive => format!("{} {}", k.label(), store::mask(t, k)),
            _ => {
                let line = t.trim().lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                let mut s: String = line.chars().take(max).collect();
                if line.chars().count() > max || t.trim().lines().count() > 1 {
                    s.push('…');
                }
                s
            }
        },
    };
    let pin = if c.pinned && icons { "📌 " } else { "" };
    let timer = if c.expires_at.is_some() && icons { "  ⏱" } else { "" };
    // Menu labels treat '&' as a mnemonic marker on some systems.
    let text = text.replace('&', "&&");
    match n {
        Some(n) if st.show_numbers => format!("{n}. {pin}{text}{timer}"),
        _ => format!("{pin}{text}{timer}"),
    }
}

/// A "#4078FF" style color code, if the text is one.
fn color_code(text: &str) -> Option<[u8; 3]> {
    let t = text.trim();
    let hex = t.strip_prefix('#').unwrap_or(t);
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) || !t.starts_with('#') {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn swatch(rgb: [u8; 3]) -> Option<Icon> {
    let n = 32usize;
    let mut px = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let edge = x < 2 || y < 2 || x >= n - 2 || y >= n - 2;
            if edge {
                px.extend_from_slice(&[128, 128, 128, 255]);
            } else {
                px.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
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
    let (tw, th) = (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1));
    let small = image::imageops::thumbnail(&buf, tw, th);
    Icon::from_rgba(small.into_raw(), tw, th).ok()
}

fn clip_item(store: &mut Store, c: &store::Clip, n: Option<usize>, shortcut: Option<usize>) -> Box<dyn IsMenuItem> {
    let text = label(store, c, n);
    let id = format!("clip:{}", c.id);
    let accel = shortcut.and_then(|k| format!("CmdOrCtrl+{k}").parse::<Accelerator>().ok());
    let icon = match &c.data {
        ClipData::Image { .. } if store.settings.tray_show_images => thumbnail(store, c.id),
        ClipData::Text(t) if store.settings.tray_color_preview && c.sensitive.is_none() => color_code(t).and_then(swatch),
        _ => None,
    };
    match icon {
        Some(i) => Box::new(IconMenuItem::with_id(id, text, true, Some(i), accel)),
        None => Box::new(MenuItem::with_id(id, text, true, accel)),
    }
}

fn build_menu(store: &mut Store, newer: Option<&str>) -> Menu {
    let menu = Menu::new();
    let st = store.settings.clone();
    let sep = || PredefinedMenuItem::separator();
    let header = |t: &str| MenuItem::new(t, false, None);

    let ordered: Vec<store::Clip> = store.ordered().into_iter().cloned().collect();
    let pinned: Vec<&store::Clip> = ordered.iter().filter(|c| c.pinned).collect();
    let rest: Vec<&store::Clip> = ordered.iter().filter(|c| !c.pinned).collect();
    let first = if st.numbers_from_zero { 0 } else { 1 };

    let folders: Vec<store::Folder> = store.folders.iter().filter(|f| f.enabled).cloned().collect();
    let snippets = |menu: &Menu| {
        if !st.tray_show_snippets || folders.is_empty() {
            return;
        }
        let _ = menu.append(&header("Snippets"));
        for f in &folders {
            let sub = Submenu::new(f.name.replace('&', "&&"), true);
            if f.snippets.is_empty() {
                let _ = sub.append(&MenuItem::new(crate::i18n::t("Empty"), false, None));
            }
            for sn in &f.snippets {
                let _ = sub.append(&MenuItem::with_id(format!("snip:{}", sn.id), sn.title.replace('&', "&&"), true, None));
            }
            let _ = menu.append(&sub);
        }
        let _ = menu.append(&sep());
    };

    if st.snippets_above_history {
        snippets(&menu);
    }

    let _ = menu.append(&header(if store.paused { crate::i18n::t("History (paused)") } else { crate::i18n::t("History") }));
    if ordered.is_empty() {
        let _ = menu.append(&MenuItem::new(crate::i18n::t("   Nothing copied yet"), false, None));
    }
    for c in &pinned {
        let item = clip_item(store, c, None, None);
        let _ = menu.append(item.as_ref());
    }
    // Number keys pick the first ten numbered items (wherever they are shown).
    let shortcut = |i: usize| -> Option<usize> { (st.tray_number_shortcuts && i < 10).then_some((i + first) % 10) };
    let inline = st.tray_inline.min(rest.len());
    for (i, c) in rest.iter().take(inline).enumerate() {
        let item = clip_item(store, c, Some(i + first), shortcut(i));
        let _ = menu.append(item.as_ref());
    }
    // The rest goes into folders of `group_size`, like "11 – 20".
    let g = st.group_size.max(1);
    let mut start = inline;
    while start < rest.len() {
        let end = (start + g).min(rest.len());
        let sub = Submenu::new(format!("{} – {}", start + first, end - 1 + first), true);
        for (i, c) in rest[start..end].iter().enumerate() {
            let item = clip_item(store, c, Some(start + i + first), shortcut(start + i));
            let _ = sub.append(item.as_ref());
        }
        let _ = menu.append(&sub);
        start = end;
    }
    let _ = menu.append(&sep());

    if !st.snippets_above_history {
        snippets(&menu);
    }

    if !store.secrets.is_empty() {
        let sub = Submenu::new("🔒 Secrets", true);
        for x in &store.secrets {
            let _ = sub.append(&MenuItem::with_id(format!("secret:{}", x.id), x.name.replace('&', "&&"), true, None));
        }
        let _ = menu.append(&sub);
        let _ = menu.append(&sep());
    }

    let _ = menu.append(&CheckMenuItem::with_id(PAUSE, crate::i18n::t("Pause saving"), true, store.paused, None));
    let _ = menu.append(&CheckMenuItem::with_id(IGNORE_NEXT, crate::i18n::t("Ignore next copy"), true, store.ignore_next, None));
    if st.tray_clear_item {
        let text = if st.confirm_clear { crate::i18n::t("Clear history…") } else { crate::i18n::t("Clear history") };
        let _ = menu.append(&MenuItem::with_id(CLEAR, text, !rest.is_empty(), None));
    }
    let _ = menu.append(&sep());
    let _ = menu.append(&MenuItem::with_id(SHOW, crate::i18n::t("Open ClipCraft…"), true, None));
    let _ = menu.append(&MenuItem::with_id(SNIPPETS, crate::i18n::t("Edit snippets…"), true, None));
    let _ = menu.append(&MenuItem::with_id(SECRETS, crate::i18n::t("Manage secrets…"), true, None));
    let settings_accel = "CmdOrCtrl+Comma".parse::<Accelerator>().ok();
    let _ = menu.append(&MenuItem::with_id(SETTINGS, crate::i18n::t("Settings…"), true, settings_accel));
    let _ = menu.append(&sep());
    // The quiet indicator (#74): one line when a newer version is out, and the manual check.
    if let Some(v) = newer {
        let _ = menu.append(&MenuItem::with_id(UPDATE, crate::i18n::tf("Version {} is available…", &[&v]), true, None));
    }
    let _ = menu.append(&MenuItem::with_id(CHECK_UPDATES, crate::i18n::t("Check for updates"), true, None));
    let _ = menu.append(&sep());
    let _ = menu.append(&MenuItem::with_id(QUIT, crate::i18n::t("Quit ClipCraft"), true, None));
    menu
}

/// The menu-bar glyph for each icon style, as a black-on-transparent mask.
fn glyph(style: TrayIconStyle, n: usize) -> Vec<bool> {
    let mut m = vec![false; n * n];
    let s = n as f32 / 44.0;
    let r = |v: f32| (v * s) as usize;
    let mut fill = |x0: f32, y0: f32, x1: f32, y1: f32| {
        for y in r(y0)..r(y1).min(n) {
            for x in r(x0)..r(x1).min(n) {
                m[y * n + x] = true;
            }
        }
    };
    match style {
        TrayIconStyle::Clipboard => {
            fill(8.0, 6.0, 36.0, 10.0);
            fill(8.0, 38.0, 36.0, 42.0);
            fill(8.0, 6.0, 11.0, 42.0);
            fill(33.0, 6.0, 36.0, 42.0);
            fill(15.0, 2.0, 29.0, 10.0);
            for l in [17.0, 24.0, 31.0] {
                fill(15.0, l, 29.0, l + 3.0);
            }
        }
        TrayIconStyle::Stack => {
            for (i, y) in [6.0f32, 17.0, 28.0].iter().enumerate() {
                let inset = i as f32 * 0.0;
                fill(6.0 + inset, *y, 38.0 - inset, y + 8.0);
            }
        }
        TrayIconStyle::Bookmark => {
            fill(11.0, 4.0, 33.0, 30.0);
            for k in 0..12 {
                let k = k as f32;
                fill(11.0, 30.0 + k, 22.0 - k, 31.0 + k);
                fill(22.0 + k, 30.0 + k, 33.0, 31.0 + k);
            }
        }
    }
    m
}

/// Menu-bar icon drawn in black with transparency; macOS tints it for light/dark menu bars.
#[cfg(target_os = "macos")]
fn template_icon(style: TrayIconStyle) -> Result<tray_icon::Icon, tray_icon::BadIcon> {
    let n = 44usize;
    let mask = glyph(style, n);
    let mut rgba = vec![0u8; n * n * 4];
    for (i, on) in mask.iter().enumerate() {
        if *on {
            rgba[i * 4..i * 4 + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    tray_icon::Icon::from_rgba(rgba, n as u32, n as u32)
}

#[cfg(not(target_os = "macos"))]
fn color_icon(style: TrayIconStyle) -> Result<tray_icon::Icon, tray_icon::BadIcon> {
    if style == TrayIconStyle::Clipboard {
        let icon = crate::views::window_icon();
        return tray_icon::Icon::from_rgba(icon.rgba, icon.width, icon.height);
    }
    let n = 32usize;
    let mask = glyph(style, n);
    let mut rgba = vec![0u8; n * n * 4];
    for (i, on) in mask.iter().enumerate() {
        if *on {
            rgba[i * 4..i * 4 + 4].copy_from_slice(&[64, 120, 255, 255]);
        }
    }
    tray_icon::Icon::from_rgba(rgba, n as u32, n as u32)
}
