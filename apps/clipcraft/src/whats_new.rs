//! Settings → About → What's new (#445): every released version, newest first, with its date and
//! its lines, read from the `CHANGELOG.md` compiled into the app. Nothing is fetched: it works
//! offline and sends nothing (docs/user/privacy.md). The notes stay in English, as they are
//! written; the page around them is translated.
//!
//! After an update, the first window says once that ClipCraft was updated and where to read what
//! changed (`settings.whats_new_seen`).

use crate::i18n::{t, tf};
use crate::theme::{self as th, Step, Weight};
use eframe::egui::{self, RichText};

/// The changelog as it was when this build was made.
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// One released version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    /// "0.21.0".
    pub version: String,
    /// "2026-12-14", as the heading has it.
    pub date: String,
    /// ("Added", its lines), in the order of the changelog.
    pub groups: Vec<(String, Vec<String>)>,
}

/// The released versions of `md` (a Keep a Changelog file), newest first as written. The
/// Unreleased part is left out: it is not in any version yet.
pub fn parse(md: &str) -> Vec<Version> {
    let mut out: Vec<Version> = Vec::new();
    let mut in_release = false;
    for line in md.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            in_release = false;
            // "[0.21.0] - 2026-12-14"
            let Some((ver, date)) = rest
                .strip_prefix('[')
                .and_then(|r| r.split_once(']'))
                .map(|(v, d)| (v.trim(), d.trim().trim_start_matches('-').trim()))
            else {
                continue;
            };
            if ver.eq_ignore_ascii_case("unreleased") || ver.is_empty() {
                continue;
            }
            in_release = true;
            out.push(Version {
                version: ver.to_string(),
                date: date.to_string(),
                groups: Vec::new(),
            });
            continue;
        }
        if !in_release {
            continue;
        }
        let Some(v) = out.last_mut() else { continue };
        if let Some(group) = line.strip_prefix("### ") {
            v.groups.push((group.trim().to_string(), Vec::new()));
        } else if let Some(entry) = line.strip_prefix("- ") {
            if v.groups.is_empty() {
                v.groups.push((String::new(), Vec::new()));
            }
            if let Some((_, lines)) = v.groups.last_mut() {
                lines.push(entry.trim().to_string());
            }
        } else if line.starts_with("  ") && !line.trim().is_empty() {
            // A list item that goes on over more lines, or a nested item: part of the last one.
            if let Some(last) = v.groups.last_mut().and_then(|(_, l)| l.last_mut()) {
                let more = line.trim().trim_start_matches("- ");
                last.push(' ');
                last.push_str(more);
            }
        }
    }
    for v in &mut out {
        v.groups.retain(|(_, lines)| !lines.is_empty());
    }
    out
}

/// The versions of this build's changelog, read once.
pub fn versions() -> &'static [Version] {
    static ALL: std::sync::LazyLock<Vec<Version>> = std::sync::LazyLock::new(|| parse(CHANGELOG));
    &ALL
}

/// A changelog line as plain text: links become their words, and the bold and code marks go.
pub fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    // `[words](link)` → words.
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        // The words end at the first `]`, which must open the link at once: "⌘[ ⌘]" is no link.
        let link = after.find(']').and_then(|close| {
            let target = after[close + 1..].strip_prefix('(')?;
            target.find(')').map(|end| (close, close + 2 + end))
        });
        match link {
            Some((close, end)) => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..close]);
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "")
}

/// Should the window say "Updated to …" once? Yes when the version seen last is not this one,
/// and this is not a new install (a new install has seen nothing to compare with). A settings
/// file from before 0.22.0 has no version (`None`): that person updated from an older one.
pub fn notice_due(seen: Option<&str>, current: &str, first_run: bool) -> bool {
    !first_run && seen != Some(current)
}

/// The "What's new" part of About: one disclosure per version, the installed one open.
pub fn section(ui: &mut egui::Ui) {
    let pal = th::pal(ui.ctx());
    let current = env!("CARGO_PKG_VERSION");
    if crate::i18n::current_language() != crate::i18n::Language::English {
        small(
            ui,
            t("The release notes are in English, as they are written."),
        );
        ui.add_space(4.0);
    }
    let all = versions();
    if all.is_empty() {
        small(ui, t("No release notes in this build."));
        return;
    }
    for v in all {
        let date = jiff::civil::Date::strptime("%Y-%m-%d", &v.date)
            .map(clipcraft_model::dates::day_month_year)
            .unwrap_or_else(|_| v.date.clone());
        let label = if v.version == current {
            tf("{} · {} · installed", &[&v.version, &date])
        } else {
            format!("{} · {}", v.version, date)
        };
        let id = ui.make_persistent_id(("whats-new", &v.version));
        let open_at_start = v.version == current;
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            id,
            open_at_start,
        );
        let openness = state.openness(ui.ctx());
        if crate::widgets::disclosure_header(ui, &label, openness).clicked() {
            state.toggle(ui);
        }
        state.show_body_unindented(ui, |ui| {
            for (group, lines) in &v.groups {
                if !group.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(group.as_str())
                            .font(th::font_at(ui.ctx(), Step::Label, Weight::SemiBold))
                            .color(pal.text_primary),
                    );
                }
                for line in lines {
                    small(ui, &format!("•  {}", plain(line)));
                }
            }
            ui.add_space(6.0);
        });
    }
}

/// Small print, as About writes it.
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

#[cfg(test)]
mod tests;
