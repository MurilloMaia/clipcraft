//! "Choose apps" window for the Exclude list: shows the installed applications
//! (and the ones used recently) to tick, with search and a Browse… fallback.

use crate::app::ShelfApp;
use crate::settings_ui::SettingsState;
use crate::store::AppRef;
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, alpha, anim, lerp, tok};
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, RichText, Sense, Stroke, pos2, vec2,
};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

pub struct AppPicker {
    found: Arc<Mutex<Option<Vec<AppRef>>>>,
    search: String,
    chosen: HashSet<String>,
    focus: bool,
}

/// Height of the app list, so the whole picker (title, search, list, buttons) fits in the
/// window with a little room around it: the full 340 points from about 590 high, less below
/// (it overflowed at 760x480, #41).
fn picker_list_height(window_h: f32) -> f32 {
    const CHROME: f32 = 250.0;
    (window_h - CHROME).clamp(120.0, 340.0)
}

fn key(a: &AppRef) -> String {
    if a.id.is_empty() {
        a.name.to_lowercase()
    } else {
        a.id.to_lowercase()
    }
}

/// Find installed applications (runs on a background thread).
fn scan() -> Vec<AppRef> {
    let mut out: Vec<AppRef> = Vec::new();
    #[cfg(target_os = "macos")]
    {
        let mut dirs: Vec<std::path::PathBuf> = vec![
            "/Applications".into(),
            "/Applications/Utilities".into(),
            "/System/Applications".into(),
            "/System/Applications/Utilities".into(),
        ];
        if let Some(home) = dirs::home_dir() {
            dirs.push(home.join("Applications"));
        }
        for d in dirs {
            let Ok(rd) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "app") {
                    out.push(crate::platform::app_from_path(&p));
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        // Programs in Program Files, two folders deep (e.g. Program Files\Vendor\App\app.exe).
        let roots: Vec<std::path::PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .iter()
            .filter_map(|v| std::env::var_os(v).map(std::path::PathBuf::from))
            .collect();
        fn walk(dir: &std::path::Path, depth: usize, out: &mut Vec<AppRef>) {
            let Ok(rd) = std::fs::read_dir(dir) else {
                return;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() && depth > 0 {
                    walk(&p, depth - 1, out);
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    if !(stem.contains("unins")
                        || stem.contains("setup")
                        || stem.contains("update")
                        || stem.contains("crash"))
                    {
                        out.push(crate::platform::app_from_path(&p));
                    }
                }
            }
        }
        for r in roots {
            walk(&r, 2, &mut out);
        }
    }
    #[cfg(target_os = "linux")]
    {
        // The program path is the id, as reported for the window in front (crate::x11_front).
        let program = |exec: &str| -> Option<String> {
            let p = std::path::Path::new(exec);
            let found = if p.is_absolute() {
                Some(p.to_path_buf())
            } else {
                std::env::var_os("PATH").and_then(|path| {
                    std::env::split_paths(&path)
                        .map(|d| d.join(exec))
                        .find(|c| c.is_file())
                })
            }?;
            Some(
                std::fs::canonicalize(&found)
                    .unwrap_or(found)
                    .to_string_lossy()
                    .to_string(),
            )
        };
        let mut dirs: Vec<std::path::PathBuf> = vec![
            "/usr/share/applications".into(),
            "/usr/local/share/applications".into(),
        ];
        if let Some(data) = dirs::data_dir() {
            dirs.push(data.join("applications"));
        }
        for d in dirs {
            let Ok(rd) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "desktop")
                    && let Some((name, exec)) = std::fs::read_to_string(&p)
                        .ok()
                        .as_deref()
                        .and_then(crate::platform::desktop_entry)
                {
                    let id = exec.as_deref().and_then(program).unwrap_or_default();
                    out.push(AppRef {
                        name,
                        id,
                        path: String::new(),
                    });
                }
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out.dedup_by(|a, b| key(a) == key(b));
    out
}

/// The app's own icon, or a letter tile when there is none.
pub fn app_glyph(
    p: &egui::Painter,
    center: egui::Pos2,
    name: &str,
    icon: Option<egui::TextureHandle>,
    dim: bool,
) {
    if let Some(tex) = icon {
        let r = egui::Rect::from_center_size(center, vec2(24.0, 24.0));
        let tint = if dim {
            Color32::from_white_alpha(110)
        } else {
            Color32::WHITE
        };
        p.image(
            tex.id(),
            r,
            egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            tint,
        );
        return;
    }
    avatar(p, center, name);
}

/// A round letter avatar in a color picked from the name.
fn avatar(p: &egui::Painter, center: egui::Pos2, name: &str) {
    let colors = [
        0x22E4FF, 0x9B7BFF, 0xFFC24A, 0xFF8A3D, 0x3DF5A0, 0x0AA3FF, 0xFF4D6A,
    ];
    let h = name
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let c = colors[(h as usize) % colors.len()];
    let col = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let r = egui::Rect::from_center_size(center, vec2(28.0, 28.0));
    p.rect_filled(r, CornerRadius::same(8), alpha(col, 40));
    p.rect_stroke(
        r,
        CornerRadius::same(8),
        Stroke::new(1.0, alpha(col, 120)),
        egui::StrokeKind::Inside,
    );
    let letter: String = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or("?".into());
    p.text(
        center,
        Align2::CENTER_CENTER,
        letter,
        FontId::proportional(14.0),
        col,
    );
}

impl ShelfApp {
    /// One app line (40 high): its icon and name only; `selected` with a check when chosen,
    /// grayed with "excluded" when it is on the list already.
    pub(crate) fn picker_row(
        ui: &mut egui::Ui,
        a: &AppRef,
        icon: Option<egui::TextureHandle>,
        chosen: bool,
        already: bool,
    ) -> egui::Response {
        let pal = th::pal(ui.ctx());
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), tok::ROW_H), Sense::click());
        let h = anim(
            ui.ctx(),
            resp.id.with("h"),
            resp.hovered() && !already,
            tok::MOTION_FAST,
        );
        let p = ui.painter();
        let r = CornerRadius::same(th::control_radius());
        if chosen {
            p.rect_filled(rect, r, pal.selected);
        } else if h > 0.0 {
            p.rect_filled(rect, r, lerp(Color32::TRANSPARENT, pal.hover, h));
        }
        app_glyph(
            p,
            pos2(rect.left() + 20.0, rect.center().y),
            &a.name,
            icon,
            already,
        );
        let tc = if already {
            pal.text_tertiary
        } else {
            pal.text_primary
        };
        let font = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
        th::text_elided(
            p,
            pos2(rect.left() + 42.0, rect.center().y),
            Align2::LEFT_CENTER,
            &a.name,
            font,
            tc,
            rect.width() - 42.0 - 80.0,
        );
        if chosen {
            crate::icons::paint_at(
                p,
                crate::icons::Icon::Check,
                pos2(rect.right() - 18.0, rect.center().y),
                16.0,
                pal.accent_text,
            );
        } else if already {
            p.text(
                pos2(rect.right() - 12.0, rect.center().y),
                Align2::RIGHT_CENTER,
                crate::i18n::t("excluded"),
                th::font_at(ui.ctx(), Step::Caption, Weight::Regular),
                pal.text_tertiary,
            );
        }
        // A tick box: chosen or not (an app excluded already can't be chosen again).
        let name = if already {
            format!("{} ({})", a.name, crate::i18n::t("excluded"))
        } else {
            a.name.clone()
        };
        th::accessible(
            ui,
            &resp,
            rect,
            th::control_radius(),
            egui::Role::CheckBox,
            &name,
            Some(chosen || already),
        );
        resp.on_hover_text(if a.id.is_empty() {
            a.name.clone()
        } else {
            format!("{}\n{}", a.name, a.id)
        })
    }

    pub(crate) fn app_picker_ui(&mut self, ctx: &egui::Context) {
        // Never open in practice mode, where Settings is read-only (docs/specs/tours.md §4.3).
        if self.practising() {
            self.settings.app_picker = None;
        }
        let Some(mut pk) = self.settings.app_picker.take() else {
            return;
        };
        let (recent, excluded) = {
            let s = self.store.lock_or_recover();
            (s.recent_apps.clone(), s.settings.excluded_apps.clone())
        };
        let found = pk.found.lock_or_recover().clone();
        let is_excluded = |a: &AppRef| excluded.iter().any(|e| e.matches(a));
        let mut keep = true;
        let mut add: Vec<AppRef> = Vec::new();
        let resp = th::dialog(ctx, egui::Id::unique("app-picker")).show(ctx, |ui| {
            ui.set_width(tok::DIALOG_W_FORM - 40.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            th::dialog_title(ui, crate::i18n::t("Choose apps to exclude"));
            let pal = th::pal(ui.ctx());
            ui.label(
                RichText::new(crate::i18n::t(
                    "Nothing copied while these apps are in front is saved.",
                ))
                .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                .color(pal.text_secondary),
            );
            let r = w::search_field(
                ui,
                &mut pk.search,
                "Search applications",
                None,
                ui.available_width(),
            );
            if pk.focus {
                r.request_focus();
                pk.focus = false;
            }
            let q = pk.search.trim().to_lowercase();
            let matches = |a: &AppRef| {
                q.is_empty()
                    || a.name.to_lowercase().contains(&q)
                    || a.id.to_lowercase().contains(&q)
            };
            egui::ScrollArea::vertical()
                .max_height(picker_list_height(ctx.content_rect().height()))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let recent: Vec<&AppRef> = recent.iter().filter(|a| matches(a)).collect();
                    if !recent.is_empty() {
                        w::section_header(ui, "Recently used");
                        for a in recent {
                            let k = key(a);
                            let already = is_excluded(a);
                            let icon = self.media.app_icon(ui.ctx(), &a.path);
                            if Self::picker_row(ui, a, icon, pk.chosen.contains(&k), already)
                                .clicked()
                                && !already
                                && !pk.chosen.remove(&k)
                            {
                                pk.chosen.insert(k);
                            }
                        }
                        ui.add_space(4.0);
                    }
                    match &found {
                        None => {
                            // Loading (07-12): skeleton rows while the scan runs on its thread.
                            w::section_header(ui, "Applications");
                            w::status(
                                ui,
                                StatusKind::Info,
                                crate::i18n::t("Looking for applications…"),
                            );
                            for _ in 0..4 {
                                w::skeleton_row(ui);
                            }
                        }
                        Some(apps) => {
                            let list: Vec<&AppRef> = apps.iter().filter(|a| matches(a)).collect();
                            w::section_header(ui, "Applications");
                            if list.is_empty() {
                                w::status(
                                    ui,
                                    StatusKind::Info,
                                    crate::i18n::t(
                                        "No apps match. Use Browse… to pick one from anywhere.",
                                    ),
                                );
                            }
                            for a in list {
                                let k = key(a);
                                let already = is_excluded(a);
                                let icon = self.media.app_icon(ui.ctx(), &a.path);
                                if Self::picker_row(ui, a, icon, pk.chosen.contains(&k), already)
                                    .clicked()
                                    && !already
                                    && !pk.chosen.remove(&k)
                                {
                                    pk.chosen.insert(k);
                                }
                            }
                        }
                    }
                });
            ui.add_space(4.0);
            // [Browse…] at the far left, then Cancel and Add in this system's order (spec §4.9).
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if w::button(ui, Kind::Secondary, "Browse…")
                    .on_hover_text(crate::i18n::t("Pick an app from any folder"))
                    .clicked()
                {
                    add.extend(crate::platform::pick_apps());
                    keep = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let n = pk.chosen.len();
                    let label = if n == 0 {
                        crate::i18n::t("Add").to_string()
                    } else {
                        crate::i18n::tf("Add {}", &[&n])
                    };
                    let add_button = |ui: &mut egui::Ui| {
                        th::Hint::hint_action(
                            ui.add_enabled_ui(n > 0, |ui| w::button(ui, Kind::Primary, &label))
                                .inner,
                            "dialog.press",
                        )
                    };
                    let (cancel, confirm) = if w::cancel_first(th::os()) {
                        let c = add_button(ui);
                        (w::button(ui, Kind::Secondary, "Cancel"), c)
                    } else {
                        let x = w::button(ui, Kind::Secondary, "Cancel");
                        (x, add_button(ui))
                    };
                    let clicked = confirm.clicked()
                        // ast-grep-ignore: no-raw-key (Enter in the picker's search row)
                        || ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.any());
                    if clicked && n > 0 {
                        let all: Vec<AppRef> = recent
                            .iter()
                            .cloned()
                            .chain(found.clone().unwrap_or_default())
                            .collect();
                        for a in all {
                            if pk.chosen.contains(&key(&a))
                                && !add.iter().any(|x| key(x) == key(&a))
                            {
                                add.push(a);
                            }
                        }
                        keep = false;
                    }
                    if th::Hint::hint_action(cancel, "dialog.cancel").clicked() {
                        keep = false;
                    }
                });
            });
        });
        if resp.should_close() {
            keep = false;
        }
        if !add.is_empty() {
            let mut s = self.store.lock_or_recover();
            for a in add {
                if !s.settings.excluded_apps.iter().any(|e| e.matches(&a)) {
                    s.settings.excluded_apps.push(a);
                }
            }
            s.touch();
        }
        if keep {
            if pk.found.lock_or_recover().is_none() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            self.settings.app_picker = Some(pk);
        }
    }
}

impl SettingsState {
    pub(crate) fn open_app_picker(&mut self) {
        let found = Arc::new(Mutex::new(None));
        let f2 = found.clone();
        std::thread::spawn(move || {
            let apps = scan();
            *f2.lock_or_recover() = Some(apps);
        });
        self.app_picker = Some(AppPicker {
            found,
            search: String::new(),
            chosen: HashSet::new(),
            focus: true,
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn picker_list_fits_the_window() {
        assert_eq!(super::picker_list_height(900.0), 340.0);
        assert_eq!(super::picker_list_height(480.0), 230.0);
        assert_eq!(super::picker_list_height(300.0), 120.0);
    }
}
