//! Filters in the search box (#424): `app:Safari`, `today`, `yesterday`, `7d`, `since:2026-12-01`,
//! `until:2026-12-31` and `is:link`, `is:color`, `is:code` (#462), as chips under the box.
//!
//! `clipcraft-search` reads them (`filter.rs`) and tests an item against them; this module is
//! what the screens need around that: the words in the person's language, the chip row, the
//! Backspace that takes the last chip away, and the text of each chip. A finished filter (one
//! followed by a space) leaves the box and becomes a chip; the one still being typed filters the
//! list but is not a chip yet.
//!
//! **How it meets the history's size.** The text left of the filters goes to the search exactly
//! as before, so the full-text index (`text_index`) narrows the candidates for it and nothing
//! about it changes. The filters are then a test on each item the list is about to show: its
//! `created` second and the name of its app, no allocation, no query to the database. That is
//! O(items) integer and prefix comparisons, the same shape as the kind filter beside it, and
//! needs no column or index in `history.db` (a 10,000-item history costs well under a
//! millisecond, `a_large_history_is_filtered_beside_the_index`).
//!
//! **Hidden items and saved secrets** are never let through by an `app:` filter, so a filter
//! cannot be used to ask where one of them came from (the date does not say it, so a date
//! filter treats them like any item, as the list always has). No `is:` filter lets them through
//! either, so a filter cannot be used to ask what one holds.
//!
//! **What an item is** for `is:` is what its row's tile shows (`detail::text_tile`), worked out by
//! [`kind_of`]: code when it has a language, a colour when Settings → Content types reads it as
//! one, a link when it is one web address and nothing else. It reads the text, so it runs only
//! while an `is:` filter is in force, and after the date and app tests have let the item through.

use crate::i18n::{t, tf, tn};
use crate::store::Clip;
use crate::theme::{self as th, Step, Weight, tok};
use clipcraft_search::filter::{Active, Filter, Keywords, Kind, commit, iso, parse};
use eframe::egui::{self, Align, Align2, CornerRadius, Key, Layout, Sense, pos2, vec2};

/// What the box holds when read for filters: the text to search for and every filter in force.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Split {
    /// The search text without the filters, trimmed.
    pub(crate) text: String,
    /// The chips, then the filters still being typed (no repeats).
    pub(crate) filters: Vec<Filter>,
}

impl Split {
    /// The filters worked out for now, in the local time zone.
    pub(crate) fn active(&self) -> Active {
        active(&self.filters)
    }
}

/// The filters worked out for now (the clock a `--screenshot` run pins) in the local time zone.
pub(crate) fn active(filters: &[Filter]) -> Active {
    if filters.is_empty() {
        return Active::default();
    }
    let now = i64::try_from(crate::store::now_secs()).unwrap_or(i64::MAX);
    Active::new(filters, &crate::store::local_zone(), now)
}

/// Does `c` pass the filters? Hidden items and saved secrets never pass an `app:` or `is:`
/// filter. `colors`: what Settings → Content types counts as a colour code.
pub(crate) fn passes(active: &Active, c: &Clip, colors: clipcraft_color::Options) -> bool {
    active.matches(
        c.source.as_ref().map(|a| a.name.as_str()),
        c.created,
        c.sensitive.is_some() || c.secret_id().is_some(),
        || kind_of(c, colors),
    )
}

/// What a text item is for `is:` (#462): the same as its row's tile (`detail::text_tile`). Hidden
/// items and secrets are none, and so is a picture or a list of files.
pub(crate) fn kind_of(c: &Clip, colors: clipcraft_color::Options) -> Option<Kind> {
    if c.sensitive.is_some() || c.secret_id().is_some() {
        return None;
    }
    if c.lang.is_some() {
        return Some(Kind::Code);
    }
    let text = c.text()?;
    if clipcraft_color::parse(text, colors).is_some() {
        Some(Kind::Color)
    } else if crate::detail::is_link(text) {
        Some(Kind::Link)
    } else {
        None
    }
}

/// The words for the filters in the current language, beside the English ones.
pub(crate) fn keywords() -> Keywords {
    thread_local! {
        static KEPT: std::cell::RefCell<Option<(&'static str, Keywords)>> =
            const { std::cell::RefCell::new(None) };
    }
    // English has no file: its words are the English ones.
    let Some(tag) = crate::i18n::current_language().tag() else {
        return Keywords::english();
    };
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        match kept.as_ref() {
            Some((have, words)) if *have == tag => words.clone(),
            _ => {
                let words = Keywords::english()
                    .with(
                        t("search word: today"),
                        t("search word: yesterday"),
                        t("search word: since"),
                        t("search word: until"),
                        t("search word: d, the letter after the days in 7d"),
                    )
                    .with_kinds(
                        t("search word: is, before the kind in is:link"),
                        t("search word: link"),
                        t("search word: color"),
                        t("search word: code"),
                    );
                *kept = Some((tag, words.clone()));
                words
            }
        }
    })
}

/// The box and the chips read together.
pub(crate) fn split(search: &str, chips: &[Filter]) -> Split {
    let live = parse(search, &keywords());
    let mut filters = chips.to_vec();
    for f in live.filters {
        if !filters.contains(&f) {
            filters.push(f);
        }
    }
    Split {
        text: live.text.trim().to_string(),
        filters,
    }
}

/// Move the finished filters out of the box to the chips. Returns whether anything moved.
pub(crate) fn settle(search: &mut String, chips: &mut Vec<Filter>) -> bool {
    // Nothing to read in a text with no space after a word.
    if !search.contains(char::is_whitespace) {
        return false;
    }
    let done = commit(search, &keywords());
    if done.filters.is_empty() {
        return false;
    }
    for f in done.filters {
        if !chips.contains(&f) {
            chips.push(f);
        }
    }
    *search = done.text;
    true
}

/// [`settle`] for a text field with the id `field`: the cursor goes to the end of what is left.
pub(crate) fn settle_in(
    ctx: &egui::Context,
    field: egui::Id,
    search: &mut String,
    chips: &mut Vec<Filter>,
) -> bool {
    if !settle(search, chips) {
        return false;
    }
    if let Some(mut state) = egui::TextEdit::load_state(ctx, field) {
        let end = egui::text::CCursor::new(search.chars().count());
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ctx, field);
    }
    true
}

/// Backspace in the empty search box `field` with chips under it: the last chip goes. Call it
/// before the box is drawn, while it is still empty (the key would empty it first otherwise).
pub(crate) fn backspace_on_empty(
    ctx: &egui::Context,
    field: egui::Id,
    search: &str,
    chips: &[Filter],
) -> bool {
    if chips.is_empty() || !search.is_empty() || !ctx.memory(|m| m.has_focus(field)) {
        return false;
    }
    // ast-grep-ignore: no-raw-key (Backspace in the empty search box is editing its text, not a shortcut)
    ctx.input(|i| i.key_pressed(Key::Backspace) && !i.modifiers.any())
}

/// A filter chip's words.
pub(crate) fn label(f: &Filter) -> String {
    match f {
        Filter::App(name) => tf("App: {}", &[name]),
        Filter::Today => t("Today").to_string(),
        Filter::Yesterday => t("Yesterday").to_string(),
        Filter::LastDays(n) => tn(*n as usize, "Last {} day", "Last {} days"),
        Filter::Since(d) => tf("Since {}", &[&iso(*d)]),
        Filter::Until(d) => tf("Until {}", &[&iso(*d)]),
        Filter::Is(Kind::Link) => t("Link").to_string(),
        Filter::Is(Kind::Color) => t("Color").to_string(),
        Filter::Is(Kind::Code) => t("Code").to_string(),
    }
}

/// The filters (chips and the ones typed) as the search box would take them back, for the
/// "Clear filters" action: what is left of the box once its filters are gone.
pub(crate) fn text_without_filters(search: &str) -> String {
    parse(search, &keywords()).text
}

/// The chips in a row (a wrapped one, when they do not fit), each a button that removes its
/// filter. Returns the one that was clicked, or taken with Space or Enter.
pub(crate) fn chip_row(ui: &mut egui::Ui, chips: &[Filter]) -> Option<usize> {
    let mut removed = None;
    ui.with_layout(
        Layout::left_to_right(Align::Min).with_main_wrap(true),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            for (i, f) in chips.iter().enumerate() {
                if chip(ui, &label(f)).clicked() {
                    removed = Some(i);
                }
            }
        },
    );
    removed
}

/// One chip: the words and a ✕, 24 points high. Named for a screen reader as what pressing it
/// does.
fn chip(ui: &mut egui::Ui, text: &str) -> egui::Response {
    const H: f32 = 24.0;
    let pal = th::pal(ui.ctx());
    let font = th::font_at(ui.ctx(), Step::Label, Weight::Regular);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), pal.text_primary);
    let w = (8.0 + galley.size().x + 6.0 + 12.0 + 6.0).min(ui.available_width().max(60.0));
    let (rect, resp) = ui.allocate_exact_size(vec2(w, H), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if resp.hovered() {
        th::over(pal.hover, pal.selected)
    } else {
        pal.hover
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(tok::R_BADGE), fill);
    let text_w = (rect.width() - 8.0 - 6.0 - 12.0 - 6.0).max(0.0);
    th::text_elided(
        ui.painter(),
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        pal.text_primary,
        text_w,
    );
    crate::icons::paint_at(
        ui.painter(),
        crate::icons::Icon::Close,
        pos2(rect.right() - 6.0 - 6.0, rect.center().y),
        12.0,
        pal.text_secondary,
    );
    th::accessible(
        ui,
        &resp,
        rect,
        tok::R_BADGE,
        egui::Role::Button,
        &tf("Remove filter {}", &[&text]),
        None,
    );
    resp.on_hover_text(tf("Remove filter {}", &[&text]))
}

/// What the search box's tooltip says about filters.
pub(crate) fn tooltip() -> &'static str {
    t(
        "Filter by app, date or kind: app:Safari, today, yesterday, 7d, since:2026-12-01, is:link, is:color, is:code. Backspace in the empty box removes the last filter.",
    )
}

#[cfg(test)]
mod tests;
