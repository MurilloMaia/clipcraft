//! Settings → About: what the app is, what's in your library right now, whether everything is
//! working, the privacy promise, what's new compared with a classic clipboard manager, credits,
//! and a few handy actions.

use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::theme::{self as th, alpha};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, RichText, Sense, Stroke, pos2, vec2};

/// Numbers shown on the About page, gathered in one go.
struct Stats {
    items: usize,
    texts: usize,
    pictures: usize,
    pinned: usize,
    temporary: usize,
    folders: usize,
    snippets: usize,
    secrets: usize,
    copies: u64,
    since: Option<u64>,
    most_used: Option<(String, u32)>,
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

/// How much disk the saved data takes (history database, pictures, snippets, settings).
fn disk_usage(dir: &std::path::Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => stack.push(e.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
    }
    total
}

/// A tile with a big number.
fn tile(ui: &mut egui::Ui, icon: Icon, color: Color32, number: String, label: &str) {
    let pal = th::pal(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(148.0, 58.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(10), alpha(color, 20));
    p.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, alpha(color, 70)), egui::StrokeKind::Inside);
    crate::icons::paint_at(p, icon, pos2(r.left() + 20.0, r.center().y), 18.0, color);
    p.text(pos2(r.left() + 40.0, r.center().y - 9.0), Align2::LEFT_CENTER, number, FontId::proportional(19.0), pal.strong);
    p.with_clip_rect(r).text(pos2(r.left() + 40.0, r.center().y + 12.0), Align2::LEFT_CENTER, t(label), FontId::proportional(11.5), pal.weak);
}

/// One "is it working?" line. Returns true if its action button was clicked.
///
/// The text wraps beside its icon, and the action button sits on its own line under the text
/// at normal size, so a long line never pushes the card wider than the window (#30).
fn status(ui: &mut egui::Ui, ok: Option<bool>, text: &str, action: Option<&str>) -> bool {
    let pal = th::pal(ui.ctx());
    let (icon, color) = match ok {
        Some(true) => (Icon::Check, pal.success),
        Some(false) => (Icon::Ban, pal.temp),
        None => (Icon::Info, pal.weak),
    };
    let mut clicked = false;
    ui.horizontal_top(|ui| {
        crate::icons::show(ui, icon, 14.0, color);
        ui.vertical(|ui| {
            ui.add(egui::Label::new(RichText::new(text).color(pal.text)).wrap());
            if let Some(a) = action {
                ui.add_space(2.0);
                if th::ghost_button(ui, a, false).clicked() {
                    clicked = true;
                }
                ui.add_space(2.0);
            }
        });
    });
    clicked
}

/// "macOS, Apple silicon" instead of "macOS (aarch64)": the system and the kind of processor
/// in plain words. "Copy support details" still gives the exact names.
fn platform_label(os: &str, arch: &str) -> String {
    let os_name = match os {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    let chip = match (os, arch) {
        ("macos", "aarch64") => "Apple silicon",
        ("macos", "x86_64") => "Intel",
        (_, "x86_64") => t("64-bit Intel or AMD"),
        (_, "x86") => t("32-bit Intel or AMD"),
        (_, "aarch64") => t("64-bit ARM"),
        (_, other) => other,
    };
    format!("{os_name}, {chip}")
}

fn heading(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add_space(6.0);
    crate::views::section_header(ui, text, pal.weak, None);
}

/// The line About shows for the update check (#74), when no newer version is known: what the
/// last check found, or how checks happen. A failed automatic check says nothing; a failed check
/// that was asked for says so plainly. Returns (text, ok) for `status`.
fn update_line(state: &crate::update::State, auto: bool) -> (String, Option<bool>) {
    use crate::update::Outcome;
    if state.checking {
        return (t("Checking for updates…").to_string(), None);
    }
    match &state.last {
        Some(Outcome::UpToDate) => (tf("ClipCraft is up to date (version {}).", &[&crate::update::running_version()]), Some(true)),
        Some(Outcome::NoInfo) => (t("No update information is published yet.").to_string(), None),
        Some(Outcome::Failed(_)) if state.manual => (t("Couldn't check for updates. Try again later.").to_string(), None),
        _ if auto => (t("ClipCraft checks for updates once a day.").to_string(), None),
        _ => (t("Automatic update checks are off.").to_string(), None),
    }
}

/// Release notes are Markdown (from CHANGELOG.md): show them as plain text, without the
/// heading marks, with bullets for list items and the link syntax reduced to its words.
fn notes_as_text(md: &str) -> String {
    let link = markdown_link();
    md.lines()
        .map(|l| {
            let l = l.trim_end();
            let l = if l.trim_start().starts_with('#') { l.trim_start().trim_start_matches('#').trim_start() } else { l };
            let l = match l.trim_start().strip_prefix("- ").or_else(|| l.trim_start().strip_prefix("* ")) {
                Some(rest) => format!("•  {rest}"),
                None => l.to_string(),
            };
            link.replace_all(&l, "$1").replace("**", "").replace('`', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `[words](link)` → the words.
fn markdown_link() -> &'static regex::Regex {
    static RX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RX.get_or_init(|| regex::Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap())
}

impl ShelfApp {
    /// About → Updates: the newer version with its notes and release page, or where the check
    /// stands, and "Check for updates".
    fn about_updates(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &crate::store::Settings) {
        let pal = th::pal(ctx);
        let state = self.updates.lock().unwrap().clone();
        let newer = state.available(st.update_known.as_ref()).cloned();
        if let Some(r) = &newer {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                crate::views::update_dot_at(ui.painter(), dot.center(), &pal);
                ui.add(egui::Label::new(RichText::new(tf("Version {} is available", &[&r.version])).size(14.5).strong().color(pal.strong)).wrap());
            });
            ui.label(RichText::new(tf("You have version {}.", &[&crate::update::running_version()])).size(12.0).color(pal.weak));
            if !r.notes.is_empty() {
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(alpha(pal.primary, 10))
                    .stroke(Stroke::new(1.0, alpha(pal.primary, 40)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().id_salt("update-notes").max_height(120.0).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(notes_as_text(&r.notes)).size(12.0).color(pal.text)).wrap());
                        });
                    });
            }
        } else {
            let (text, ok) = update_line(&state, st.check_updates);
            status(ui, ok, &text, None);
        }
        let last = if state.finished_at > 0 { state.finished_at } else { st.update_last_check };
        if last > 0 && !state.checking {
            ui.label(RichText::new(tf("Last checked {}.", &[&crate::store::shown_date(last)])).size(12.0).color(pal.weak));
        }
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            if let Some(r) = newer.as_ref().filter(|r| crate::update::is_release_page(&r.url)) {
                if th::ghost_icon(ui, Some(Icon::Expand), "Open the release page", false).on_hover_text(&r.url).clicked() {
                    if !crate::platform::open_url(&r.url) {
                        self.toast_error(ctx, t("Couldn't open the release page in your browser."), None);
                    }
                }
            }
            ui.add_enabled_ui(!state.checking, |ui| {
                if th::ghost_button(ui, "Check for updates", false).clicked() {
                    self.check_for_updates(ctx);
                }
            });
        });
    }

    pub(crate) fn about(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let pal = th::pal(ctx);
        let (stats, st, paused, place, data_dir, in_db) = {
            let s = self.store.lock().unwrap();
            let most_used = s
                .clips
                .iter()
                .filter(|c| c.uses > 0 && c.sensitive.is_none())
                .max_by_key(|c| c.uses)
                .map(|c| (crate::views::clip_title(c, &s.settings, false, &self.secret_names), c.uses));
            let stats = Stats {
                items: s.clips.len(),
                texts: s.clips.iter().filter(|c| c.text().is_some()).count(),
                pictures: s.clips.iter().filter(|c| c.is_image()).count(),
                pinned: s.clips.iter().filter(|c| c.pinned).count(),
                temporary: s.clips.iter().filter(|c| c.expires_at.is_some()).count(),
                folders: s.folders.len(),
                snippets: s.folders.iter().map(|f| f.snippets.len()).sum(),
                secrets: s.secrets.len(),
                copies: s.clips.iter().map(|c| c.copies.max(1) as u64).sum(),
                since: s.clips.iter().map(|c| if c.first_copied > 0 { c.first_copied } else { c.created }).min(),
                most_used,
            };
            (stats, s.settings.clone(), s.paused, s.vault.place(), s.data_dir.clone(), s.db.is_some())
        };
        // Disk use is measured every few seconds, not every frame.
        let now = ctx.input(|i| i.time);
        if self.about_disk.is_none_or(|(at, _)| now - at > 3.0) {
            let bytes = data_dir.as_deref().map(disk_usage).unwrap_or(0);
            self.about_disk = Some((now, bytes));
        }
        let disk = self.about_disk.map(|(_, b)| b).unwrap_or(0);

        // ---------------------------------------------------------------- who
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
            th::gradient_rrect(ui.painter(), r, 12.0, pal.primary, pal.secret);
            crate::icons::paint_at(ui.painter(), Icon::Clipboard, r.center(), 24.0, pal.on_primary);
            ui.vertical(|ui| {
                ui.label(RichText::new("ClipCraft").size(22.0).strong().color(pal.strong));
                let os = platform_label(std::env::consts::OS, std::env::consts::ARCH);
                ui.label(RichText::new(tf("Version {} · {}", &[&env!("CARGO_PKG_VERSION"), &os])).size(12.0).color(pal.weak));
            });
        });
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                RichText::new(t("Everything you copy, ready to paste again: a searchable history, snippets with their own shortcuts, and a safe place for passwords, cards and keys."))
                    .color(pal.text),
            )
            .wrap(),
        );

        // ---------------------------------------------------------------- updates
        heading(ui, "UPDATES");
        self.about_updates(ui, ctx, &st);

        // ---------------------------------------------------------------- library
        heading(ui, "YOUR LIBRARY RIGHT NOW");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            tile(ui, Icon::History, pal.primary, stats.items.to_string(), "items in the history");
            tile(ui, Icon::Text, pal.primary, stats.texts.to_string(), "texts");
            tile(ui, Icon::Image, pal.primary, stats.pictures.to_string(), "pictures");
            tile(ui, Icon::Pin, pal.pinned, stats.pinned.to_string(), "pinned");
            tile(ui, Icon::Timer, pal.temp, stats.temporary.to_string(), "temporary");
            tile(ui, Icon::Snippet, pal.primary, stats.snippets.to_string(), "snippets");
            tile(ui, Icon::Folder, pal.primary, stats.folders.to_string(), "snippet folders");
            tile(ui, Icon::Lock, pal.secret, stats.secrets.to_string(), "secrets");
        });
        ui.add_space(4.0);
        let limit = st.max_history.max(1);
        let unpinned = stats.items.saturating_sub(stats.pinned);
        ui.label(
            RichText::new(tf("History is {}% full ({} of {} items; pinned ones don't count).", &[&((unpinned * 100) / limit).min(100), &unpinned, &limit]))
                .size(12.0)
                .color(pal.weak),
        );
        if let Some(since) = stats.since {
            ui.label(
                RichText::new(tf("{} copies kept since {}.", &[&stats.copies, &crate::store::shown_day(since)]))
                    .size(12.0)
                    .color(pal.weak),
            );
        }
        if let Some((title, uses)) = &stats.most_used {
            let short: String = title.chars().take(48).collect();
            ui.label(RichText::new(tf("Most used: “{}” ({} times).", &[&short, uses])).size(12.0).color(pal.weak));
        }

        // ---------------------------------------------------------------- status
        heading(ui, "IS EVERYTHING WORKING?");
        if status(ui, Some(!paused), if paused { t("Saving is paused: new copies are not saved.") } else { t("Watching the clipboard: new copies are saved.") }, paused.then_some("Resume")) {
            self.store.lock().unwrap().paused = false;
        }
        if cfg!(target_os = "macos") {
            let ok = crate::platform::can_paste();
            let who = crate::platform::permission_app_name();
            let text = if ok {
                t("Allowed to paste into other apps.").to_string()
            } else {
                tf("Not allowed to paste yet: switch on “{}” under Privacy & Security → Accessibility.", &[&who])
            };
            status(ui, Some(ok), &text, None);
            if !ok {
                ui.indent("paste-permission", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if th::ghost_button(ui, "Ask for permission", false).clicked() {
                            crate::platform::ask_paste_permission();
                        }
                        if th::ghost_button(ui, "Open Accessibility settings", false).clicked() {
                            if !crate::platform::open_paste_permission_settings() {
                                self.toast_error(ctx, crate::toast::settings_open_failed(), None);
                            }
                        }
                    });
                    crate::views::paste_permission_hints(ui, &who);
                });
            }
        }
        match (&self.tray_error, st.show_tray, self.tray.is_some()) {
            (Some(e), _, _) => {
                status(ui, Some(false), e, None);
            }
            (None, true, true) => {
                status(ui, Some(true), t("The menu-bar / tray icon is showing."), None);
            }
            (None, false, _) => {
                status(ui, None, t("The menu-bar / tray icon is switched off."), None);
            }
            _ => {
                status(ui, None, t("The menu-bar / tray icon isn't available here."), None);
            }
        }
        let active = self.hotkey_count();
        match &self.hotkey_error {
            Some(e) => {
                status(ui, Some(false), &format!("{}\n{e}", tf("{} global shortcuts are active; some couldn't be set:", &[&active])), None);
            }
            None => {
                status(ui, Some(active > 0), &tf("{} global shortcuts are active.", &[&active]), None);
            }
        }
        status(ui, Some(true), &tf("Secrets are kept in {}.", &[&t(place)]), None);
        match &data_dir {
            Some(dir) => {
                let how = if in_db { t("a database (it can't be corrupted by a sudden shutdown)") } else { t("a plain file") };
                status(ui, Some(true), &tf("History is saved in {} — {} on disk.", &[&how, &human_size(disk)]), None);
                ui.add(egui::Label::new(RichText::new(dir.display().to_string()).monospace().size(11.0).color(pal.weak)).wrap());
            }
            None => {
                status(ui, None, t("Sample data only: nothing is saved."), None);
            }
        }
        status(
            ui,
            None,
            if st.launch_at_login { t("ClipCraft starts when you log in.") } else { t("ClipCraft doesn't start by itself when you log in.") },
            None,
        );

        // ---------------------------------------------------------------- privacy
        heading(ui, "YOUR PRIVACY");
        // True to the settings: the update check is the one request ClipCraft makes (#74).
        let online = if st.check_updates {
            "Everything stays on this computer: no account and no sync. ClipCraft goes online only to check for updates once a day, sending just its version and your system's name."
        } else {
            "Everything stays on this computer: no account, no sync, and ClipCraft connects to the internet only when you press “Check for updates”."
        };
        for line in [
            online,
            "Passwords, card numbers and keys it spots are hidden and delete themselves; they are never written to disk.",
            "Secret values live only in your system's vault. ClipCraft's files hold just their names.",
            "What you copy in the apps on your Exclude list is never saved.",
        ] {
            ui.horizontal(|ui| {
                crate::icons::show(ui, Icon::Shield, 14.0, pal.secret);
                ui.add(egui::Label::new(RichText::new(t(line)).size(12.5).color(pal.text)).wrap());
            });
        }

        // ---------------------------------------------------------------- new
        heading(ui, "BEYOND A CLASSIC CLIPBOARD MANAGER");
        for (icon, line) in [
            (Icon::Popup, "A quick pop-up at the pointer, with a preview panel and three ways to search"),
            (Icon::Timer, "Temporary items that delete themselves after the time you choose"),
            (Icon::Lock, "Secrets kept in your system's vault, shown only by name"),
            (Icon::Snippet, "Snippets that hold text or pictures, with a shortcut per folder and per snippet"),
            (Icon::Keyboard, "Shortcuts for everything: hold ⌘ / Ctrl to see them"),
            (Icon::Palette, "Themes, accent colors, density and interface size"),
            (Icon::Auto, "The same app on macOS, Windows and Linux, in English and Portuguese"),
        ] {
            ui.horizontal(|ui| {
                crate::icons::show(ui, icon, 14.0, pal.primary);
                ui.add(egui::Label::new(RichText::new(t(line)).size(12.5).color(pal.text)).wrap());
            });
        }

        // ---------------------------------------------------------------- actions
        heading(ui, "HANDY");
        ui.horizontal_wrapped(|ui| {
            if let Some(dir) = &data_dir {
                if th::ghost_icon(ui, Some(Icon::Folder), "Open the data folder", false).clicked() {
                    if !crate::platform::open_folder(dir) {
                        self.toast_error(ctx, t("Couldn't open the data folder."), None);
                    }
                }
            }
            if th::ghost_icon(ui, Some(Icon::Copy), "Copy support details", false)
                .on_hover_text(t("Version, system and settings summary — never what you copied"))
                .clicked()
            {
                let details = format!(
                    "ClipCraft {} · {} {} · language {:?}\nhistory: {} items ({} pinned, {} temporary), limit {} · snippets: {} in {} folders · secrets: {}\nopens: {:?} · paste automatically: {} · can paste: {} · tray: {} · global shortcuts: {}{}\nstorage: {} · {} on disk",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    st.language,
                    stats.items,
                    stats.pinned,
                    stats.temporary,
                    st.max_history,
                    stats.snippets,
                    stats.folders,
                    stats.secrets,
                    st.open_mode,
                    st.auto_paste,
                    crate::platform::can_paste(),
                    if self.tray.is_some() { "on" } else { "off" },
                    active,
                    self.hotkey_error.as_ref().map(|e| format!(" (errors: {e})")).unwrap_or_default(),
                    if in_db { "database" } else { "file" },
                    human_size(disk),
                );
                if self.set_clipboard_text(&details) {
                    self.toast(ctx, t("Support details copied"));
                } else {
                    self.clipboard_error(ctx);
                }
            }
            if th::ghost_icon(ui, Some(Icon::Keyboard), "Keyboard shortcuts", false).clicked() {
                self.settings_section = crate::settings_ui::Section::Shortcuts;
            }
            if th::ghost_icon(ui, Some(Icon::Info), "Show the welcome again", false).clicked() {
                self.open_welcome();
            }
        });

        // ---------------------------------------------------------------- credits
        heading(ui, "CREDITS");
        ui.add(
            egui::Label::new(
                RichText::new(t("Inspired by the open-source clipboard managers Clipy and Maccy. Built with Rust and egui. The look is the “Cryo Console” design."))
                    .size(12.0)
                    .color(pal.weak),
            )
            .wrap(),
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn platform_in_plain_words() {
        use super::platform_label;
        assert_eq!(platform_label("macos", "aarch64"), "macOS, Apple silicon");
        assert_eq!(platform_label("macos", "x86_64"), "macOS, Intel");
        assert_eq!(platform_label("windows", "x86_64"), "Windows, 64-bit Intel or AMD");
        assert_eq!(platform_label("windows", "aarch64"), "Windows, 64-bit ARM");
        assert_eq!(platform_label("linux", "x86_64"), "Linux, 64-bit Intel or AMD");
        assert_eq!(platform_label("freebsd", "riscv64"), "freebsd, riscv64");
    }

    #[test]
    fn release_notes_read_as_plain_text() {
        let md = "### Added\n- Check for a new version ([#74](https://github.com/x/y/issues/74)).\n* **Bold** and `code`\n\nPlain line";
        assert_eq!(super::notes_as_text(md), "Added\n•  Check for a new version (#74).\n•  Bold and code\n\nPlain line");
    }

    /// #74: an automatic check that fails says nothing; one that was asked for says so; 404
    /// (nothing published yet) is information, not an error.
    #[test]
    fn update_line_is_quiet_about_automatic_failures() {
        use crate::update::{Failure, Outcome, State};
        let failed = |manual| State { last: Some(Outcome::Failed(Failure::Timeout)), manual, ..Default::default() };
        let quiet = super::update_line(&State::default(), true);
        assert_eq!(super::update_line(&failed(false), true), quiet, "automatic: as if nothing happened");
        assert_eq!(super::update_line(&failed(true), true).0, "Couldn't check for updates. Try again later.");
        let no_info = State { last: Some(Outcome::NoInfo), ..Default::default() };
        assert_eq!(super::update_line(&no_info, true), ("No update information is published yet.".to_string(), None));
        let ok = State { last: Some(Outcome::UpToDate), ..Default::default() };
        assert_eq!(super::update_line(&ok, true).1, Some(true));
        assert!(super::update_line(&ok, true).0.contains(env!("CARGO_PKG_VERSION")));
        assert_eq!(super::update_line(&State::default(), false).0, "Automatic update checks are off.");
        let checking = State { checking: true, last: Some(Outcome::UpToDate), ..Default::default() };
        assert_eq!(super::update_line(&checking, true).0, "Checking for updates…");
    }

    /// The privacy lines are picked from a list, so the source check can't see them.
    #[test]
    fn privacy_lines_about_going_online_are_translated() {
        for en in [
            "Everything stays on this computer: no account and no sync. ClipCraft goes online only to check for updates once a day, sending just its version and your system's name.",
            "Everything stays on this computer: no account, no sync, and ClipCraft connects to the internet only when you press “Check for updates”.",
        ] {
            assert!(crate::i18n_pt::PT.iter().any(|(e, _)| *e == en), "{en}");
        }
    }

    #[test]
    fn sizes_read_well() {
        assert_eq!(super::human_size(512), "512 B");
        assert_eq!(super::human_size(80 * 1024), "80 KB");
        assert_eq!(super::human_size(3 * 1_048_576 + 524_288), "3.5 MB");
    }
}
