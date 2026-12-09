//! Settings → About (spec §6.5): what the app is, the update check, what's in your library right
//! now, whether everything is working, the privacy promise and what's new compared with a
//! classic clipboard manager (as disclosures), a few handy actions, and the credits.

use crate::app::ShelfApp;
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, Kind, StatusKind};
use eframe::egui::{self, CornerRadius, Margin, RichText, Sense, pos2, vec2};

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

pub(crate) fn human_size(bytes: u64) -> String {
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
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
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

/// One "is it working?" line (a status line, its icon first). Returns true if its action button
/// (drawn under the text, in line with it) was clicked.
///
/// The text wraps, and the action button sits on its own line under the text, so a long line
/// never pushes the page wider than the window (#30).
fn status(ui: &mut egui::Ui, kind: StatusKind, text: &str, action: Option<&str>) -> bool {
    w::status(ui, kind, text);
    let mut clicked = false;
    if let Some(a) = action {
        indented(ui, |ui| {
            if w::button(ui, Kind::Secondary, a).clicked() {
                clicked = true;
            }
        });
    }
    clicked
}

/// Content in line with a status line's text (after its 16-point icon and the 8 gap).
fn indented<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal_top(|ui| {
        ui.add_space(24.0 - ui.spacing().item_spacing.x);
        ui.vertical(add).inner
    })
    .inner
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

/// A group title: `Heading` Semi Bold, 24 below the group before it. Translated.
fn heading(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add_space(16.0);
    ui.label(
        RichText::new(t(text))
            .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    );
    ui.add_space(2.0);
}

/// Small print: `Label` in `text_secondary`, wrapped (shown as given).
fn small(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

/// The line About shows for the update check (#74), when no newer version is known: what the
/// last check found, or how checks happen. A failed automatic check says nothing; a failed check
/// that was asked for says so plainly. Returns (text, ok).
fn update_line(state: &crate::update::State, auto: bool) -> (String, Option<bool>) {
    use crate::update::Outcome;
    if state.checking {
        return (t("Checking for updates…").to_string(), None);
    }
    match &state.last {
        Some(Outcome::UpToDate) => (
            tf(
                "ClipCraft is up to date (version {}).",
                &[&crate::update::running_version()],
            ),
            Some(true),
        ),
        Some(Outcome::NoInfo) => (
            t("No update information is published yet.").to_string(),
            None,
        ),
        Some(Outcome::Failed(_)) if state.manual => (
            t("Couldn't check for updates. Try again later.").to_string(),
            Some(false),
        ),
        _ if auto => (
            t("ClipCraft checks for updates once a day.").to_string(),
            None,
        ),
        _ => (t("Automatic update checks are off.").to_string(), None),
    }
}

/// The status line's look for `update_line`'s answer: a check when up to date, a warning when
/// a check that was asked for failed, information otherwise (nothing published, checks off).
fn update_kind(ok: Option<bool>) -> StatusKind {
    match ok {
        Some(true) => StatusKind::Success,
        Some(false) => StatusKind::Danger,
        None => StatusKind::Info,
    }
}

/// Why "Download and install" stopped (#75), in plain words. Every one says what happened to
/// the download and that the running version is untouched.
fn install_error_text(e: &crate::update_install::Error) -> String {
    use crate::update_install::Error;
    match e {
        Error::NoAsset => t("There's no download of this version for your system. Get it from the release page.").to_string(),
        Error::NoChecksum => t("This version has no published checksum for your system's download, so nothing was downloaded or installed.").to_string(),
        Error::BadSums => t("The published checksums can't be read, so nothing was installed.").to_string(),
        Error::Mismatch => t("The download didn't match its published checksum, so it was deleted. Nothing was installed.").to_string(),
        Error::Unsigned => t("This version's checksums aren't signed, so nothing was downloaded or installed. To update, download it yourself from the release page.").to_string(),
        Error::BadSignature(_) => t("This version's checksums aren't signed with a ClipCraft release key, so nothing was downloaded or installed. To update, download it yourself from the release page.").to_string(),
        Error::Offline => t("The download stopped: there's no connection. Nothing was installed. Try again later.").to_string(),
        Error::Timeout => t("The download stopped: the connection stalled. Nothing was installed. Try again later.").to_string(),
        Error::Refused(code) => tf("The download stopped: GitHub answered {}. Nothing was installed. Try again later.", &[code]),
        Error::BadHost => t("The download pointed somewhere other than GitHub, so it was stopped. Nothing was installed.").to_string(),
        Error::WrongSize => t("The download wasn't the size the release says, so it was deleted. Nothing was installed.").to_string(),
        Error::Disk(why) => tf("Couldn't save the download ({}). Nothing was installed.", &[why]),
        Error::Prepare(why) => tf("Couldn't get the update ready ({}). Your current version is unchanged.", &[why]),
        Error::Start(why) => tf("Couldn't start the update ({}). Your current version is unchanged.", &[why]),
    }
}

/// macOS, before a new copy replaces this one (#75): said plainly, not hidden. macOS ties the
/// Accessibility (paste) permission and the keychain access to the app's signature (its
/// designated requirement). Releases are signed with the project's release certificate (#55,
/// docs/release/macos-signing.md), but this copy isn't (an ad-hoc release up to 0.8, a CI build, or a
/// copy built with the local identity), so the new version is signed differently and macOS
/// asks again, once.
const MAC_RESIGN_NOTE: &str = "Afterwards macOS will probably ask you once more to allow pasting (Privacy & Security → Accessibility) and to let ClipCraft use its keychain items, because this copy is signed differently from the new version. Later updates should keep these permissions.";

/// macOS, the same moment when this copy is signed with the release certificate
/// (`update_install::release_signed`): the update must be signed the same way
/// (`update_install` refuses it otherwise), so macOS should keep both permissions.
const MAC_KEEP_NOTE: &str = "macOS should keep ClipCraft's permission to paste and its keychain access: the new version is signed with the same ClipCraft certificate as this one. If it asks again, allow it once more under Privacy & Security → Accessibility.";

/// Which of the two notes above fits this copy.
fn mac_update_note() -> &'static str {
    if crate::update_install::release_signed() {
        MAC_KEEP_NOTE
    } else {
        MAC_RESIGN_NOTE
    }
}

/// The line About shows for "Download and install" (#75): where it stands, or None before it
/// started.
fn install_line(phase: &crate::update_install::Phase) -> Option<(String, StatusKind)> {
    use crate::update_install::{Manual, Phase, Prepared};
    Some(match phase {
        Phase::Idle => return None,
        Phase::Downloading {
            version,
            received,
            total,
        } => (
            match total {
                Some(n) => tf(
                    "Downloading version {}… {} of {}",
                    &[version, &human_size(*received), &human_size(*n)],
                ),
                None => tf(
                    "Downloading version {}… {}",
                    &[version, &human_size(*received)],
                ),
            },
            StatusKind::Info,
        ),
        Phase::Verifying { .. } => (t("Checking the download…").to_string(), StatusKind::Info),
        Phase::Preparing { version } => (
            tf("Getting version {} ready…", &[version]),
            StatusKind::Info,
        ),
        Phase::Ready { version, prepared } => match prepared {
            Prepared::OpenFile {
                why: Manual::Deb, ..
            } => (
                tf(
                    "Version {} is downloaded and checked. Open the package to install it with your system's software installer.",
                    &[version],
                ),
                StatusKind::Success,
            ),
            Prepared::OpenFile {
                why: Manual::ReadOnly(dir),
                ..
            } => (
                tf(
                    "Version {} is downloaded and checked, but ClipCraft can't replace itself in {}. Open the disk image and drag ClipCraft to Applications.",
                    &[version, &dir.display()],
                ),
                StatusKind::Warning,
            ),
            Prepared::OpenFile {
                why: Manual::NotAnApp,
                ..
            } => (
                tf(
                    "Version {} is downloaded and checked. This copy of ClipCraft isn't an installed app, so open the disk image and drag ClipCraft to Applications.",
                    &[version],
                ),
                StatusKind::Warning,
            ),
            _ => (
                tf(
                    "Version {} is downloaded and checked. ClipCraft restarts to finish.",
                    &[version],
                ),
                StatusKind::Success,
            ),
        },
        Phase::Restarting { .. } => (t("Restarting to update…").to_string(), StatusKind::Info),
        Phase::Cancelled { .. } => (
            t("Download cancelled. Nothing was installed.").to_string(),
            StatusKind::Info,
        ),
        Phase::Failed { error, .. } => (install_error_text(error), StatusKind::Danger),
    })
}

/// A thin progress bar, `fraction` (0–1) filled with the accent.
fn progress_bar(ui: &mut egui::Ui, fraction: f32) {
    let pal = th::pal(ui.ctx());
    let w = ui.available_width().min(360.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 6.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(3), pal.hover);
    let mut fill = rect;
    fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
    if fill.width() > 0.5 {
        ui.painter()
            .rect_filled(fill, CornerRadius::same(3), pal.accent_fill);
    }
}

/// Release notes are Markdown (from CHANGELOG.md): show them as plain text, without the
/// heading marks, with bullets for list items and the link syntax reduced to its words.
fn notes_as_text(md: &str) -> String {
    let link = markdown_link();
    md.lines()
        .map(|l| {
            let l = l.trim_end();
            let l = if l.trim_start().starts_with('#') {
                l.trim_start().trim_start_matches('#').trim_start()
            } else {
                l
            };
            let l = match l
                .trim_start()
                .strip_prefix("- ")
                .or_else(|| l.trim_start().strip_prefix("* "))
            {
                Some(rest) => format!("•  {rest}"),
                None => l.to_string(),
            };
            let l = match link {
                Some(link) => link.replace_all(&l, "$1").into_owned(),
                None => l,
            };
            l.replace("**", "").replace('`', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `[words](link)` → the words. `None` if the fixed pattern did not compile (it does): then
/// links stay as written instead of the app stopping (#280).
fn markdown_link() -> Option<&'static regex::Regex> {
    static RX: std::sync::LazyLock<Option<regex::Regex>> =
        std::sync::LazyLock::new(|| compile_link_pattern(MARKDOWN_LINK));
    RX.as_ref()
}

const MARKDOWN_LINK: &str = r"\[([^\]]*)\]\([^)]*\)";

fn compile_link_pattern(pattern: &str) -> Option<regex::Regex> {
    match regex::Regex::new(pattern) {
        Ok(rx) => Some(rx),
        Err(e) => {
            eprintln!("the link pattern for release notes is invalid: {e}");
            None
        }
    }
}

/// "Your library right now" as a two-column definition list: (label, number) pairs, the label
/// in `text_secondary`, the number right-aligned in `text_primary`.
fn library_list(ui: &mut egui::Ui, items: &[(&str, usize)]) {
    let pal = th::pal(ui.ctx());
    let font = th::font_at(ui.ctx(), Step::Body, Weight::Regular);
    let gap = 24.0;
    let two = ui.available_width() >= 360.0;
    let col_w = if two {
        (ui.available_width() - gap) / 2.0
    } else {
        ui.available_width()
    };
    let rows = if two {
        items.len().div_ceil(2)
    } else {
        items.len()
    };
    for r in 0..rows {
        let (line, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::hover());
        let cols: Vec<usize> = if two { vec![r, r + rows] } else { vec![r] };
        for (c, i) in cols.into_iter().enumerate() {
            let Some((label, n)) = items.get(i) else {
                continue;
            };
            let left = line.left() + c as f32 * (col_w + gap);
            ui.painter().text(
                pos2(left, line.center().y),
                egui::Align2::LEFT_CENTER,
                t(label),
                font.clone(),
                pal.text_secondary,
            );
            ui.painter().text(
                pos2(left + col_w, line.center().y),
                egui::Align2::RIGHT_CENTER,
                n.to_string(),
                font.clone(),
                pal.text_primary,
            );
        }
    }
}

impl ShelfApp {
    /// About → Updates, under the release notes (#75): "Download and install", its progress
    /// and Cancel, "Restart to update" (or "Open the package"), or why it stopped.
    fn about_install(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        r: &crate::update::Release,
    ) {
        use crate::update_install::{Manual, Phase, Prepared};
        let phase = self.install.lock_or_recover().phase.clone();
        let installable = crate::update_install::installable(r, crate::update_install::detect());
        let line = install_line(&phase);
        if let Some((text, kind)) = &line {
            w::status(ui, *kind, text);
        }
        let mut body = |ui: &mut egui::Ui| match &phase {
            Phase::Downloading {
                received, total, ..
            } => {
                progress_bar(
                    ui,
                    total.map_or(0.0, |n| *received as f32 / n.max(1) as f32),
                );
                ui.add_space(4.0);
                if w::button(ui, Kind::Secondary, "Cancel").clicked() {
                    crate::update_install::cancel(&self.install);
                }
            }
            Phase::Ready { prepared, .. } if prepared.restarts() => {
                if w::button(ui, Kind::Primary, "Restart to update").clicked() {
                    self.restart_to_update();
                }
                small(
                    ui,
                    t("Your history, snippets, secrets and settings stay as they are."),
                );
                if matches!(prepared, Prepared::SwapApp { .. }) {
                    small(ui, t(mac_update_note()));
                }
            }
            Phase::Ready {
                prepared: Prepared::OpenFile { file, why },
                ..
            } => {
                let label = if *why == Manual::Deb {
                    "Open the package"
                } else {
                    "Open the disk image"
                };
                if w::button(ui, Kind::Primary, label).clicked() {
                    self.open_update_file(ctx, file);
                }
                if *why == Manual::Deb {
                    small(
                        ui,
                        &tf("Or in a terminal: sudo apt install {}", &[&file.display()]),
                    );
                } else {
                    small(ui, t(mac_update_note()));
                }
            }
            Phase::Verifying { .. } | Phase::Preparing { .. } | Phase::Restarting { .. } => {}
            Phase::Idle | Phase::Cancelled { .. } | Phase::Failed { .. } | Phase::Ready { .. } => {
                if installable {
                    let label = if matches!(phase, Phase::Failed { .. }) {
                        "Try again"
                    } else {
                        "Download and install"
                    };
                    if w::button(ui, Kind::Primary, label).clicked() {
                        self.download_update(ctx);
                    }
                } else if matches!(phase, Phase::Idle) {
                    small(ui, t("To install it, download it from the release page."));
                }
            }
        };
        // In line with the status line's text when there is one; else at the left edge.
        if line.is_some() {
            indented(ui, body);
        } else {
            body(ui);
        }
    }

    /// About → Updates: the newer version with its notes and release page, or where the check
    /// stands, and "Check for updates".
    fn about_updates(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        st: &crate::store::Settings,
    ) {
        let pal = th::pal(ctx);
        let state = self.updates.lock_or_recover().clone();
        let newer = state.available(st.update_known.as_ref()).cloned();
        let last = if state.finished_at > 0 {
            state.finished_at
        } else {
            st.update_last_check
        };
        let last_line = (last > 0 && !state.checking)
            .then(|| tf("Last checked {}.", &[&crate::store::shown_date(last)]));
        if let Some(r) = &newer {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 18.0), Sense::hover());
                crate::views::update_dot_at(ui.painter(), dot.center(), &pal);
                ui.label(
                    RichText::new(tf("Version {} is available", &[&r.version]))
                        .font(th::font_at(ui.ctx(), Step::Body, Weight::Medium))
                        .color(pal.text_primary),
                );
                ui.label(
                    RichText::new(tf(
                        "You have version {}.",
                        &[&crate::update::running_version()],
                    ))
                    .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                    .color(pal.text_secondary),
                );
            });
            if !r.notes.is_empty() {
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(egui::Stroke::new(1.0, pal.border_subtle))
                    .corner_radius(CornerRadius::same(tok::R_CARD))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_salt("update-notes")
                            .max_height(140.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(notes_as_text(&r.notes))
                                            .font(th::font_at(
                                                ui.ctx(),
                                                Step::Label,
                                                Weight::Regular,
                                            ))
                                            .color(pal.text_primary),
                                    )
                                    .wrap(),
                                );
                            });
                    });
            }
            self.about_install(ui, ctx, r);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if crate::update::is_release_page(&r.url)
                    && w::button_icon(
                        ui,
                        Kind::Secondary,
                        Some(Icon::External),
                        "Open the release page",
                    )
                    .on_hover_text(&r.url)
                    .clicked()
                    && !crate::platform::open_url(&r.url)
                {
                    self.toasts.error(
                        ctx,
                        t("Couldn't open the release page in your browser."),
                        None,
                    );
                }
                ui.add_enabled_ui(!state.checking, |ui| {
                    if w::button(ui, Kind::Secondary, "Check for updates").clicked() {
                        self.check_for_updates(ctx);
                    }
                });
            });
            if let Some(l) = &last_line {
                small(ui, l);
            }
        } else {
            let (text, ok) = update_line(&state, st.check_updates);
            w::status(ui, update_kind(ok), &text);
            indented(ui, |ui| {
                match &last_line {
                    Some(l) => small(ui, l),
                    // The checking and "nothing yet" lines say how checks happen.
                    None if !text.starts_with(t("ClipCraft checks for updates once a day."))
                        && st.check_updates =>
                    {
                        small(ui, t("ClipCraft checks for updates once a day."));
                    }
                    None => {}
                }
                ui.add_enabled_ui(!state.checking, |ui| {
                    if w::button(ui, Kind::Secondary, "Check for updates").clicked() {
                        self.check_for_updates(ctx);
                    }
                });
            });
        }
    }

    /// `check_updates` is the frame's copy of that setting (`settings_tab` saves it).
    pub(crate) fn about(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        check_updates: &mut bool,
    ) {
        let pal = th::pal(ctx);
        let (stats, st, paused, place, data_dir, in_db) = {
            let s = self.store.lock_or_recover();
            let most_used = s
                .clips
                .iter()
                .filter(|c| c.uses > 0 && c.sensitive.is_none())
                .max_by_key(|c| c.uses)
                .map(|c| {
                    (
                        crate::views::clip_title(c, &s.settings, false, &self.secrets.names),
                        c.uses,
                    )
                });
            let stats = Stats {
                items: s.clips.len(),
                texts: s.clips.iter().filter(|c| c.text().is_some()).count(),
                pictures: s.clips.iter().filter(|c| c.is_image()).count(),
                pinned: s.clips.iter().filter(|c| c.pinned).count(),
                temporary: s.clips.iter().filter(|c| c.expires_at.is_some()).count(),
                folders: s.folders.iter().filter(|f| !f.loose).count(),
                snippets: s.folders.iter().map(|f| f.snippets.len()).sum(),
                secrets: s.secrets.len(),
                copies: s.clips.iter().map(|c| c.copies.max(1) as u64).sum(),
                since: s
                    .clips
                    .iter()
                    .map(|c| {
                        if c.first_copied > 0 {
                            c.first_copied
                        } else {
                            c.created
                        }
                    })
                    .min(),
                most_used,
            };
            (
                stats,
                s.settings.clone(),
                s.paused,
                s.vault.place(),
                s.data_dir.clone(),
                s.has_history_db(),
            )
        };
        // Disk use is measured every few seconds, not every frame.
        let now = ctx.input(|i| i.time);
        if self
            .settings
            .about_disk
            .is_none_or(|(at, _)| now - at > 3.0)
        {
            let bytes = data_dir.as_deref().map(disk_usage).unwrap_or(0);
            self.settings.about_disk = Some((now, bytes));
        }
        let disk = self.settings.about_disk.map(|(_, b)| b).unwrap_or(0);

        // ---------------------------------------------------------------- who
        ui.add_space(12.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            crate::app_icon::badge(ui, 48.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("ClipCraft").font(th::font_at(ui.ctx(), Step::Title, Weight::SemiBold)).color(pal.text_primary));
                let os = platform_label(std::env::consts::OS, std::env::consts::ARCH);
                small(ui, &tf("Version {} · {}", &[&env!("CARGO_PKG_VERSION"), &os]));
                ui.add(
                    egui::Label::new(
                        RichText::new(t("Everything you copy, ready to paste again: a searchable history, snippets with their own shortcuts, and a safe place for passwords, cards and keys."))
                            .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                            .color(pal.text_secondary),
                    )
                    .wrap(),
                );
            });
        });

        // ---------------------------------------------------------------- updates
        heading(ui, "Updates");
        self.about_updates(ui, ctx, &st);
        // The daily check's switch, beside the button that checks now (it was under Privacy &
        // secrets → Network).
        crate::settings_ui::anchored(ui, crate::tours::SettingKey::CheckUpdates, |ui| {
            w::checkbox(
                ui,
                check_updates,
                "Check for updates automatically",
                Some(
                    "Once a day ClipCraft asks GitHub whether a newer version is out. It sends only its version and the name of your system, never what you copy. “Check for updates” here and in the menu still works when this is off.",
                ),
            )
        });

        // ---------------------------------------------------------------- library
        heading(ui, "Your library right now");
        library_list(
            ui,
            &[
                ("Items in the history", stats.items),
                ("Texts", stats.texts),
                ("Pictures", stats.pictures),
                ("Pinned", stats.pinned),
                ("Temporary", stats.temporary),
                ("Secrets", stats.secrets),
                ("Snippet folders", stats.folders),
                ("Snippets", stats.snippets),
            ],
        );
        let limit = st.max_history.max(1);
        let unpinned = stats.items.saturating_sub(stats.pinned);
        let mut facts = vec![tf(
            "History is {}% full ({} of {} items; pinned ones don't count).",
            &[&((unpinned * 100) / limit).min(100), &unpinned, &limit],
        )];
        if let Some(since) = stats.since {
            facts.push(tf(
                "{} copies kept since {}.",
                &[&stats.copies, &crate::store::shown_day(since)],
            ));
        }
        if let Some((title, uses)) = &stats.most_used {
            let short: String = title.chars().take(48).collect();
            facts.push(tf("Most used: “{}” ({} times).", &[&short, uses]));
        }
        small(ui, &facts.join(" "));

        // ---------------------------------------------------------------- status
        let title = ui
            .scope(|ui| heading(ui, "Is everything working?"))
            .response;
        crate::tour_ui::register_rect_revealed(
            ui,
            crate::tour_ui::Anchor::SettingsRow(crate::tours::SettingKey::Health),
            title.rect,
        );
        ui.spacing_mut().item_spacing.y = 8.0;
        let (kind, text) = if paused {
            (
                StatusKind::Warning,
                t("Saving is paused: new copies are not saved."),
            )
        } else {
            (
                StatusKind::Success,
                t("Watching the clipboard: new copies are saved."),
            )
        };
        if status(ui, kind, text, paused.then_some("Resume")) {
            self.store.lock_or_recover().paused = false;
        }
        // Reading text from pictures (#325): only when it is on, or can't work.
        let ocr = self.store.lock_or_recover().ocr_state();
        if let Some(s) = ocr {
            let kind = if s.ok {
                StatusKind::Success
            } else {
                StatusKind::Warning
            };
            status(ui, kind, &s.text, None);
        }
        if cfg!(target_os = "macos") {
            let ok = crate::platform::can_paste();
            let who = crate::platform::permission_app_name();
            if ok {
                status(
                    ui,
                    StatusKind::Success,
                    t("Allowed to paste into other apps."),
                    None,
                );
            } else {
                // The Ask-for-permission row: the warning, both buttons, and the small print.
                let text = tf(
                    "Not allowed to paste yet: switch on “{}” under Privacy & Security → Accessibility.",
                    &[&who],
                );
                w::status(ui, StatusKind::Warning, &text);
                indented(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if w::button(ui, Kind::Secondary, "Ask for permission").clicked() {
                            crate::platform::ask_paste_permission();
                        }
                        if w::button_icon(
                            ui,
                            Kind::Secondary,
                            Some(Icon::External),
                            "Open Accessibility settings",
                        )
                        .clicked()
                            && !crate::platform::open_paste_permission_settings()
                        {
                            self.toasts
                                .error(ctx, crate::toast::settings_open_failed(), None);
                        }
                    });
                    crate::views::paste_permission_hints(ui, &who);
                });
            }
        }
        // Snippets that couldn't move to one file per folder (#273).
        let snippet_problem = self.store.lock_or_recover().snippet_problem.clone();
        match snippet_problem {
            Some(crate::store::SnippetProblem::Stayed(why)) => {
                status(
                    ui,
                    StatusKind::Warning,
                    &tf(
                        "Snippets couldn't be moved to one file per folder, so they stay in snippets.json. Nothing is lost; ClipCraft tries again next time it starts. {}",
                        &[&why],
                    ),
                    None,
                );
            }
            Some(crate::store::SnippetProblem::NotRenamed(why)) => {
                status(
                    ui,
                    StatusKind::Warning,
                    &tf(
                        "Snippets are saved as one file per folder, but the old snippets.json couldn't be renamed to snippets.json.migrated. It isn't used any more. {}",
                        &[&why],
                    ),
                    None,
                );
            }
            None => {}
        }
        if st.hide_from_capture {
            let (kind, text) = match (
                crate::platform::capture_hiding_available(),
                self.window.capture_hidden,
            ) {
                (false, _) => (
                    StatusKind::Info,
                    t("Hiding ClipCraft from screen sharing isn't available on this system."),
                ),
                (true, Some(true)) => (
                    StatusKind::Success,
                    t("ClipCraft is hidden from screen sharing and recordings."),
                ),
                (true, _) => (
                    StatusKind::Warning,
                    t("Couldn't hide ClipCraft from screen sharing and recordings."),
                ),
            };
            status(ui, kind, text, None);
        }
        match (
            &self.window.tray_error,
            st.show_tray,
            self.window.tray.is_some(),
        ) {
            (Some(e), _, _) => {
                status(ui, StatusKind::Warning, e, None);
            }
            (None, true, true) => {
                status(
                    ui,
                    StatusKind::Success,
                    t(th::per_os(
                        "The menu-bar icon is showing.",
                        "The tray icon is showing.",
                    )),
                    None,
                );
            }
            (None, false, _) => {
                status(
                    ui,
                    StatusKind::Warning,
                    t(th::per_os(
                        "The menu-bar icon is switched off.",
                        "The tray icon is switched off.",
                    )),
                    None,
                );
            }
            _ => {
                status(
                    ui,
                    StatusKind::Info,
                    t(th::per_os(
                        "The menu-bar icon isn't available here.",
                        "The tray icon isn't available here.",
                    )),
                    None,
                );
            }
        }
        let active = self.hotkeys.count();
        match &self.hotkeys.error {
            Some(e) => {
                status(
                    ui,
                    StatusKind::Warning,
                    &format!(
                        "{}\n{e}",
                        tf(
                            "{} global shortcuts are active; some couldn't be set:",
                            &[&active]
                        )
                    ),
                    None,
                );
            }
            None => {
                status(
                    ui,
                    if active > 0 {
                        StatusKind::Success
                    } else {
                        StatusKind::Warning
                    },
                    &tf("{} global shortcuts are active.", &[&active]),
                    None,
                );
            }
        }
        status(
            ui,
            StatusKind::Success,
            &tf("Secrets are kept in {}.", &[&t(place)]),
            None,
        );
        match &data_dir {
            Some(dir) => {
                let how = if in_db {
                    t("a database (it can't be corrupted by a sudden shutdown)")
                } else {
                    t("a plain file")
                };
                status(
                    ui,
                    StatusKind::Success,
                    &tf(
                        "History is saved in {} — {} on disk.",
                        &[&how, &human_size(disk)],
                    ),
                    None,
                );
                indented(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(dir.display().to_string())
                                .font(th::font_at(ui.ctx(), Step::Caption, Weight::Regular))
                                .color(pal.text_tertiary),
                        )
                        .wrap(),
                    );
                });
            }
            None => {
                status(
                    ui,
                    StatusKind::Info,
                    t("Sample data only: nothing is saved."),
                    None,
                );
            }
        }
        status(
            ui,
            StatusKind::Info,
            if st.launch_at_login {
                t("ClipCraft starts when you log in.")
            } else {
                t("ClipCraft doesn't start by itself when you log in.")
            },
            None,
        );

        // ---------------------------------------------------------------- more
        heading(ui, "More");
        // True to the settings: the update check is the one request ClipCraft makes (#74).
        let online = if st.check_updates {
            "Everything stays on this computer: no account and no sync. ClipCraft goes online only to check for updates once a day, sending just its version and your system's name."
        } else {
            "Everything stays on this computer: no account, no sync, and ClipCraft connects to the internet only when you press “Check for updates”."
        };
        crate::views::fold_section(ui, "about-privacy", "Your privacy", None, false, |ui| {
            for line in [
                online,
                "Passwords, card numbers and keys it spots are hidden and delete themselves; they are never written to disk.",
                "Secret values live only in your system's vault. ClipCraft's files hold just their names.",
                "What you copy in the apps on your Exclude list is never saved.",
            ] {
                small(ui, &format!("•  {}", t(line)));
            }
        });
        crate::views::fold_section(
            ui,
            "about-beyond",
            "Beyond a classic clipboard manager",
            None,
            false,
            |ui| {
                for line in [
                    "A quick pop-up at the pointer, with a preview panel and three ways to search",
                    "Temporary items that delete themselves after the time you choose",
                    "Secrets kept in your system's vault, shown only by name",
                    "Snippets that hold text or pictures, with a shortcut per folder and per snippet",
                    th::per_os(
                        "Shortcuts for everything: hold ⌘ to see them",
                        "Shortcuts for everything: hold Ctrl to see them",
                    ),
                    "Themes, accent colors, density and interface size",
                    "The same app on macOS, Windows and Linux, in several languages",
                ] {
                    small(ui, &format!("•  {}", t(line)));
                }
            },
        );

        // ---------------------------------------------------------------- actions
        heading(ui, "Handy");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if let Some(dir) = &data_dir
                && w::button_icon(ui, Kind::Secondary, Some(Icon::Folder), "Open the data folder").clicked()
                    && !crate::platform::open_folder(dir) {
                        self.toasts.error(ctx, t("Couldn't open the data folder."), None);
                    }
            if crate::tour_ui::TourAnchor::tour_anchor(
                w::button_icon(ui, Kind::Secondary, Some(Icon::Copy), "Copy support details"),
                crate::tour_ui::Anchor::SettingsRow(crate::tours::SettingKey::SupportDetails),
            )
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
                    if self.window.tray.is_some() { "on" } else { "off" },
                    active,
                    self.hotkeys.error.as_ref().map(|e| format!(" (errors: {e})")).unwrap_or_default(),
                    if in_db { "database" } else { "file" },
                    human_size(disk),
                );
                if self.set_clipboard_text(&details, false) {
                    self.toasts.success(ctx, t("Support details copied"));
                } else {
                    self.toasts.clipboard_error(ctx);
                }
            }
            if w::button_icon(ui, Kind::Secondary, Some(Icon::Keyboard), "Keyboard shortcuts").clicked() {
                self.settings.section = crate::settings_ui::Section::Shortcuts;
            }
            if w::button(ui, Kind::Secondary, "Show the welcome again").clicked() {
                self.dialogs.open_welcome();
            }
        });
        small(
            ui,
            t("Version, system and settings summary — never what you copied"),
        );

        // ---------------------------------------------------------------- credits
        heading(ui, "Credits");
        small(
            ui,
            t(
                "Inspired by the open-source clipboard managers Clipy and Maccy. Built with Rust and egui. The look is the “Slate” design.",
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    /// #280: the release-notes link pattern compiles, and a pattern that does not is `None`
    /// (links stay as written) rather than a panic.
    #[test]
    fn the_link_pattern_never_panics() {
        assert_eq!(
            super::notes_as_text("- see [the notes](https://example.com/x) now"),
            "•  see the notes now"
        );
        assert!(super::compile_link_pattern(super::MARKDOWN_LINK).is_some());
        assert!(super::compile_link_pattern(r"\[(unclosed").is_none());
    }

    #[test]
    fn platform_in_plain_words() {
        use super::platform_label;
        assert_eq!(platform_label("macos", "aarch64"), "macOS, Apple silicon");
        assert_eq!(platform_label("macos", "x86_64"), "macOS, Intel");
        assert_eq!(
            platform_label("windows", "x86_64"),
            "Windows, 64-bit Intel or AMD"
        );
        assert_eq!(platform_label("windows", "aarch64"), "Windows, 64-bit ARM");
        assert_eq!(
            platform_label("linux", "x86_64"),
            "Linux, 64-bit Intel or AMD"
        );
        assert_eq!(platform_label("freebsd", "riscv64"), "freebsd, riscv64");
    }

    #[test]
    fn release_notes_read_as_plain_text() {
        let md = "### Added\n- Check for a new version ([#74](https://github.com/x/y/issues/74)).\n* **Bold** and `code`\n\nPlain line";
        assert_eq!(
            super::notes_as_text(md),
            "Added\n•  Check for a new version (#74).\n•  Bold and code\n\nPlain line"
        );
    }

    /// #74: an automatic check that fails says nothing; one that was asked for says so; 404
    /// (nothing published yet) is information, not an error.
    #[test]
    fn update_line_is_quiet_about_automatic_failures() {
        use crate::update::{Failure, Outcome, State};
        let failed = |manual| State {
            last: Some(Outcome::Failed(Failure::Timeout)),
            manual,
            ..Default::default()
        };
        let quiet = super::update_line(&State::default(), true);
        assert_eq!(
            super::update_line(&failed(false), true),
            quiet,
            "automatic: as if nothing happened"
        );
        assert_eq!(
            super::update_line(&failed(true), true).0,
            "Couldn't check for updates. Try again later."
        );
        let no_info = State {
            last: Some(Outcome::NoInfo),
            ..Default::default()
        };
        assert_eq!(
            super::update_line(&no_info, true),
            ("No update information is published yet.".to_string(), None)
        );
        let ok = State {
            last: Some(Outcome::UpToDate),
            ..Default::default()
        };
        assert_eq!(super::update_line(&ok, true).1, Some(true));
        assert!(
            super::update_line(&ok, true)
                .0
                .contains(env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(
            super::update_line(&State::default(), false).0,
            "Automatic update checks are off."
        );
        let checking = State {
            checking: true,
            last: Some(Outcome::UpToDate),
            ..Default::default()
        };
        assert_eq!(
            super::update_line(&checking, true).0,
            "Checking for updates…"
        );
    }

    /// #75: every install phase has its line (none before it starts), a failure is a danger
    /// line that says nothing was installed or the current version is unchanged, and the
    /// buttons picked from two labels are translated.
    #[test]
    fn every_install_phase_has_its_line() {
        use crate::update_install::{Error, Phase, demo_phase};
        use crate::widgets::StatusKind;
        assert_eq!(super::install_line(&Phase::Idle), None);
        let kind = |k: &str| super::install_line(&demo_phase(k).expect(k)).expect(k);
        let (text, k) = kind("downloading");
        assert_eq!(
            (text.as_str(), k),
            (
                "Downloading version 0.5.0… 14.3 MB of 38.0 MB",
                StatusKind::Info
            )
        );
        assert_eq!(kind("verifying").1, StatusKind::Info);
        assert_eq!(kind("ready").1, StatusKind::Success);
        assert!(kind("ready").0.contains("restarts to finish"));
        assert_eq!(kind("install-failed").1, StatusKind::Danger);
        assert!(kind("cancelled").0.contains("Nothing was installed"));
        assert!(kind("manual").0.contains("downloaded and checked"));
        for e in [
            Error::NoChecksum,
            Error::BadSums,
            Error::Unsigned,
            Error::BadSignature(crate::update_install::SigError::Invalid),
            Error::Mismatch,
            Error::Offline,
            Error::Timeout,
            Error::Refused(403),
            Error::BadHost,
            Error::WrongSize,
            Error::Disk("disk full".into()),
            Error::Prepare("mount failed".into()),
            Error::Start("no".into()),
        ] {
            let text = super::install_error_text(&e);
            assert!(
                text.contains("Nothing was installed")
                    || text.contains("nothing was installed")
                    || text.contains("nothing was downloaded or installed")
                    || text.contains("current version is unchanged"),
                "{e:?}: {text}"
            );
        }
        for en in [
            "Download and install",
            "Try again",
            "Restart to update",
            "Open the package",
            "Open the disk image",
            super::MAC_RESIGN_NOTE,
            super::MAC_KEEP_NOTE,
        ] {
            assert!(crate::i18n::translated_in_every_language(en), "{en}");
        }
    }

    /// The privacy lines are picked from a list, so the source check can't see them.
    #[test]
    fn privacy_lines_about_going_online_are_translated() {
        for en in [
            "Everything stays on this computer: no account and no sync. ClipCraft goes online only to check for updates once a day, sending just its version and your system's name.",
            "Everything stays on this computer: no account, no sync, and ClipCraft connects to the internet only when you press “Check for updates”.",
        ] {
            assert!(crate::i18n::translated_in_every_language(en), "{en}");
        }
    }

    #[test]
    fn sizes_read_well() {
        assert_eq!(super::human_size(512), "512 B");
        assert_eq!(super::human_size(80 * 1024), "80 KB");
        assert_eq!(super::human_size(3 * 1_048_576 + 524_288), "3.5 MB");
    }

    /// Every `CLIPCRAFT_UPDATE` state gets its status line (04-11): a check when up to date, a
    /// warning when a check that was asked for failed, information for checking, nothing
    /// published yet and checks switched off.
    #[test]
    fn every_update_state_has_its_status_line() {
        use crate::widgets::StatusKind;
        let kind = |name: &str, auto: bool| {
            let st = crate::update::demo_state(name).expect(name);
            super::update_kind(super::update_line(&st, auto).1)
        };
        assert_eq!(kind("none", true), StatusKind::Success);
        assert_eq!(kind("failed", true), StatusKind::Danger);
        assert_eq!(kind("noinfo", true), StatusKind::Info);
        assert_eq!(kind("checking", true), StatusKind::Info);
        assert_eq!(
            super::update_kind(super::update_line(&crate::update::State::default(), false).1),
            StatusKind::Info
        );
        // The credits name the Slate design, in both languages.
        let en = "Inspired by the open-source clipboard managers Clipy and Maccy. Built with Rust and egui. The look is the “Slate” design.";
        assert!(
            crate::i18n::translation_in(crate::i18n::Language::Portuguese, en)
                .is_some_and(|p| p.contains("“Slate”"))
        );
    }
}
