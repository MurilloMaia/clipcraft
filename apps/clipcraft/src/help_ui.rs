//! Settings → Help: the tours hub (docs/specs/tours.md §3.7), the status bar's Help dot (§5.7)
//! and the `CLIPCRAFT_TOURS` check-picture hook (§9.1).
//!
//! The hub lists every tour of the catalogue (`tour_catalogue::TOURS`) in its group, with its
//! state and a Start / Resume / Replay button, then "Offer tours", "Reset tour progress…" and
//! Other help. Tour progress is help state kept in the person's own settings, so the hub reads
//! and writes it in the **real** store (`real_store()`), never practice mode's copy: Help is
//! the one Settings section that works while practising (§4.3).

use crate::app::{ShelfApp, Tab};
use crate::i18n::{t, tc, tf, tn};
use crate::icons::Icon;
use crate::settings_ui::Section;
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::tours::{CATALOGUE_REV, Progress, Run, Tour, TourId, ToursState};
use crate::widgets::{self as w, BadgeKind, Kind};
use eframe::egui::{self, RichText, Sense, Vec2, vec2};

/// Where the hub lists a tour (§3.7). The order inside each group is the §2.1 rank.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    StartHere,
    Everyday,
    Safe,
    Yours,
    Moving,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Group::StartHere,
        Group::Everyday,
        Group::Safe,
        Group::Yours,
        Group::Moving,
    ];

    fn title(self) -> &'static str {
        match self {
            Group::StartHere => t("Start here"),
            Group::Everyday => t("Everyday"),
            Group::Safe => t("Keep things safe"),
            Group::Yours => t("Make it yours"),
            Group::Moving => t("Moving and maintenance"),
        }
    }

    /// The group of `id`; None for the overlay's demo, which is never listed.
    pub fn of(id: TourId) -> Option<Group> {
        use TourId as T;
        Some(match id {
            T::Welcome | T::Popup | T::History => Group::StartHere,
            T::Search | T::Pins | T::Detail | T::Pictures | T::Files => Group::Everyday,
            T::Temporary | T::Secrets | T::Privacy | T::AiTools | T::Delete => Group::Safe,
            T::Appearance
            | T::Shortcuts
            | T::PopupOptions
            | T::Snippets
            | T::Order
            | T::Menu
            | T::Types => Group::Yours,
            T::ImportExport
            | T::Backups
            | T::Tray
            | T::Updates
            | T::Health
            | T::Reset
            | T::StartFresh => Group::Moving,
            T::Demo => return None,
        })
    }
}

/// A tour's tile in the hub.
fn icon(id: TourId) -> Icon {
    use TourId as T;
    match id {
        T::Welcome | T::Demo => Icon::Info,
        T::Popup => Icon::Popup,
        T::History => Icon::Clipboard,
        T::Search => Icon::Search,
        T::Pins => Icon::Pin,
        T::Temporary => Icon::Timer,
        T::Secrets => Icon::Lock,
        T::Snippets => Icon::Snippet,
        T::Delete => Icon::Trash,
        T::Detail => Icon::Panel,
        T::Pictures => Icon::Image,
        T::Files => Icon::Folder,
        T::AiTools => Icon::Link,
        T::Backups => Icon::Export,
        T::Privacy => Icon::Shield,
        T::Appearance => Icon::Palette,
        T::Shortcuts => Icon::Keyboard,
        T::Tray => Icon::Window,
        T::ImportExport => Icon::Import,
        T::PopupOptions => Icon::Sliders,
        T::Updates => Icon::External,
        T::Health => Icon::Check,
        T::Reset => Icon::Undo,
        T::StartFresh => Icon::Warning,
        T::Types => Icon::File,
        T::Order => Icon::Rows,
        T::Menu => Icon::Menu,
    }
}

/// The row's second line: how long it takes and how many steps ("1 min · 4 steps"). The welcome
/// tour says "about 1 minute" (§3.7); a short one (three steps or fewer) "30 s".
fn length(tour: &Tour) -> String {
    let n = tour.steps.len();
    let time = if tour.id == TourId::Welcome {
        t("about 1 minute")
    } else if n <= 3 {
        t("30 s")
    } else {
        t("1 min")
    };
    format!("{time} · {}", tn(n, "{} step", "{} steps"))
}

/// The tours the hub lists, in rank order: every tour of the catalogue, except `start-fresh`
/// while the history can be read (`stuck` is false), since it is about that only (§3.7).
pub(crate) fn listed(stuck: bool) -> Vec<&'static Tour> {
    crate::tour_catalogue::TOURS
        .iter()
        .copied()
        .filter(|t| Group::of(t.id).is_some())
        .filter(|t| t.id != TourId::StartFresh || stuck)
        .collect()
}

/// A badge on a hub row. Each has words, so state is never colour alone (§3.7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Badge {
    Done,
    Skipped,
    /// In progress: step `.0` of `.1` (1-based).
    Step(usize, usize),
    New,
    /// Rewritten since it was finished or skipped.
    Updated,
}

impl Badge {
    fn text(&self) -> String {
        match self {
            Badge::Done => tc("tour", "Done").to_string(),
            Badge::Skipped => t("Skipped").to_string(),
            Badge::Step(n, m) => tf("Step {} of {}", &[n, m]),
            Badge::New => tc("tour", "New").to_string(),
            Badge::Updated => t("Updated").to_string(),
        }
    }

    fn kind(&self) -> BadgeKind {
        match self {
            Badge::Done => BadgeKind::Success,
            Badge::Skipped | Badge::Updated => BadgeKind::Neutral,
            Badge::Step(..) => BadgeKind::Accent,
            Badge::New => BadgeKind::New,
        }
    }
}

/// What a hub row's button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowButton {
    Start,
    /// Resume at this step key.
    Resume(String),
    Replay,
}

impl RowButton {
    fn label(&self) -> &'static str {
        match self {
            RowButton::Start => t("Start"),
            RowButton::Resume(_) => t("Resume"),
            RowButton::Replay => t("Replay"),
        }
    }
}

/// A hub row's badges and button, from the tour's record (§3.7, §8.3): Done (with Updated when
/// it was rewritten since), Skipped, "Step 2 of 4", New, or nothing for not started; Start,
/// Resume or Replay.
pub fn row_state(st: &ToursState, tour: &Tour) -> (Vec<Badge>, RowButton) {
    let updated = st.is_updated(tour);
    match st.progress(tour.id) {
        Progress::Done => {
            let mut b = vec![Badge::Done];
            if updated {
                b.push(Badge::Updated);
            }
            (b, RowButton::Replay)
        }
        Progress::Skipped => {
            let mut b = vec![Badge::Skipped];
            if updated {
                b.push(Badge::Updated);
            }
            (b, RowButton::Start)
        }
        Progress::InProgress { step } => {
            // A step key this build doesn't have resumes at step 1 (§8.3).
            let at = tour.steps.iter().position(|s| s.key == step).unwrap_or(0);
            (
                vec![Badge::Step(at + 1, tour.steps.len())],
                RowButton::Resume(step),
            )
        }
        Progress::NotStarted if st.is_new(tour) => (vec![Badge::New], RowButton::Start),
        Progress::NotStarted => (Vec::new(), RowButton::Start),
    }
}

/// `CLIPCRAFT_TOURS=<key>=done,<key>=skipped,<key>=<n>,<key>=new,<key>=updated` (§9.1): seeds
/// the hub's states for a check picture. `<n>` is in progress at step n; `new` makes the
/// install a new one (every tour not started is New); `updated` is done in an older revision.
/// Returns what it couldn't read.
pub fn seed(st: &mut ToursState, spec: &str, now: u64) -> Vec<String> {
    let mut bad = Vec::new();
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let Some((key, state)) = part.split_once('=') else {
            bad.push(part.to_string());
            continue;
        };
        let Some(tour) = crate::tour_catalogue::TOURS
            .iter()
            .copied()
            .find(|t| t.key() == key.trim())
        else {
            bad.push(part.to_string());
            continue;
        };
        match state.trim() {
            "done" => st.set_progress(tour, Progress::Done, now),
            "skipped" => st.set_progress(tour, Progress::Skipped, now),
            "new" => {
                st.records.remove(tour.key());
                st.start_rev = Some(0);
            }
            "updated" => {
                st.set_progress(tour, Progress::Done, now);
                if let Some(crate::tours::Slot::Known(r)) = st.records.get_mut(tour.key()) {
                    r.rev = tour.rev.saturating_sub(1);
                }
            }
            n => match n.parse::<usize>() {
                Ok(n) if (1..=tour.steps.len()).contains(&n) => st.set_progress(
                    tour,
                    Progress::InProgress {
                        step: tour.steps[n - 1].key.to_string(),
                    },
                    now,
                ),
                _ => bad.push(part.to_string()),
            },
        }
    }
    bad
}

/// The id of the in-place "Mark every tour as not started?" question (UI state only).
fn reset_ask_id() -> egui::Id {
    egui::Id::unique("help-reset-tours-ask")
}

/// The Release notes link: this repository's Releases page, the only kind of page ClipCraft
/// opens (`update::is_release_page`).
#[cfg(not(feature = "app-store"))]
pub const RELEASE_NOTES_URL: &str = "https://github.com/MurilloMaia/clipcraft/releases/latest";

impl ShelfApp {
    /// Open Settings → Help (the Help button, F1 / ⌘?, W6's "See all tours").
    pub(crate) fn open_help(&mut self) {
        self.tab = Tab::Settings;
        self.settings.section = Section::Help;
    }

    /// Does the Help button show its dot (§5.7)? Something new to announce, or a tour left
    /// halfway (not the one being taken).
    pub(crate) fn help_dot(&self) -> bool {
        let running = self.tours.run.as_ref().map(Run::tour);
        let s = self.real_store().lock_or_recover();
        let listed = listed(s.history_can_be_set_aside());
        s.settings.tours.help_news(&listed, running)
    }

    /// Help's banner in practice mode: the general one (Help isn't read-only, so not Settings'
    /// "can't be changed"), with Leave tour.
    pub(crate) fn help_practice_banner(&mut self, ui: &mut egui::Ui) {
        if !self.practising() {
            return;
        }
        let leave = w::banner(
            ui,
            w::BannerKind::Info,
            Icon::Info,
            t("You're practising with sample items. Nothing here changes your real history."),
            Some("Leave tour"),
            None,
        )
        .action;
        ui.add_space(8.0);
        if leave {
            self.leave_practice_keeping_place();
        }
    }

    /// Settings → Help (§3.7). Returns the tour a row's button asked to start (and the step to
    /// resume at); the caller starts it once the section is drawn.
    pub(crate) fn help_section(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
    ) -> Option<(&'static Tour, Option<String>)> {
        let real = std::sync::Arc::clone(self.real_store());
        // Opening the hub announces everything up to now (§3.7, §8.3): the Help dot goes.
        let (state, may_save, stuck) = {
            let mut s = real.lock_or_recover();
            if s.settings.tours.mark_announced(CATALOGUE_REV) {
                s.touch();
            }
            (
                s.settings.tours.clone(),
                s.may_write("settings.json"),
                s.history_can_be_set_aside(),
            )
        };
        let pal = th::pal(ui.ctx());
        let mut start = None;

        heading(ui, "Tours");
        let mut offers = state.offers;
        if w::checkbox(
            ui,
            &mut offers,
            "Offer tours when I open something new",
            None,
        )
        .changed()
        {
            let mut s = real.lock_or_recover();
            s.settings.tours.offers = offers;
            s.touch();
        }
        if !may_save {
            w::status(
                ui,
                w::StatusKind::Warning,
                t("Tour progress can't be saved right now."),
            );
        }
        let tours = listed(stuck);
        for g in Group::ALL {
            let in_group: Vec<&'static Tour> = tours
                .iter()
                .copied()
                .filter(|t| Group::of(t.id) == Some(g))
                .collect();
            if in_group.is_empty() {
                continue;
            }
            ui.add_space(4.0);
            w::section_heading(ui, g.title());
            for tour in in_group {
                if let Some(s) = tour_row(ui, &state, tour) {
                    start = Some(s);
                }
            }
        }

        // Reset tour progress…, asking in place.
        ui.add_space(8.0);
        let asking = ctx.data(|d| d.get_temp::<bool>(reset_ask_id()).unwrap_or(false));
        if asking {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new(t("Mark every tour as not started?"))
                        .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                        .color(pal.text_primary),
                );
                let cancel = w::button(ui, Kind::Secondary, "Cancel");
                let reset = w::button(ui, Kind::DangerFill, "Reset");
                if reset.clicked() {
                    let mut s = real.lock_or_recover();
                    if s.settings.tours.reset_progress() {
                        s.touch();
                    }
                }
                if cancel.clicked() || reset.clicked() {
                    ctx.data_mut(|d| d.remove::<bool>(reset_ask_id()));
                }
            });
        } else {
            let any = state.has_progress();
            let r = ui
                .add_enabled_ui(any, |ui| {
                    w::button(ui, Kind::Secondary, "Reset tour progress…")
                })
                .inner;
            if r.clicked() {
                ctx.data_mut(|d| d.insert_temp(reset_ask_id(), true));
            }
        }

        heading(ui, "Other help");
        self.other_help(ui, ctx);
        start
    }

    /// Other help: Keyboard shortcuts, Show the welcome again (not while practising: the sheet
    /// records shortcuts and can bring Clipy's settings over, §4.3) and Release notes.
    fn other_help(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Only the release notes button reports an error.
        #[cfg(feature = "app-store")]
        let _ = ctx;
        let practising = self.practising();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if w::button_icon(
                ui,
                Kind::Secondary,
                Some(Icon::Keyboard),
                "Keyboard shortcuts",
            )
            .clicked()
            {
                self.settings.section = Section::Shortcuts;
            }
            let welcome = crate::practice::guard(ui, practising, |ui| {
                w::button(ui, Kind::Secondary, "Show the welcome again")
            });
            if welcome.clicked() && !practising {
                self.dialogs.open_welcome();
            }
            #[cfg(not(feature = "app-store"))]
            if w::button_icon(ui, Kind::Secondary, Some(Icon::External), "Release notes")
                .on_hover_text(RELEASE_NOTES_URL)
                .clicked()
                && !crate::platform::open_url(RELEASE_NOTES_URL)
            {
                self.toasts.error(
                    ctx,
                    t("Couldn't open the release page in your browser."),
                    None,
                );
            }
        });
    }
}

/// A group's title in the section: `Heading` Semi Bold, as Settings' groups are. Translated.
fn heading(ui: &mut egui::Ui, title: &str) {
    let pal = th::pal(ui.ctx());
    ui.add_space(16.0);
    ui.label(
        RichText::new(t(title))
            .font(th::font_at(ui.ctx(), Step::Heading, Weight::SemiBold))
            .color(pal.text_primary),
    );
    ui.add_space(2.0);
}

/// The height of a hub row: two lines in a 48-point row.
const ROW_H: f32 = 48.0;

/// One hub row (§3.7): the tour's tile, its title and length, its badges and its button (and,
/// for one in progress, ··· with Start over). Returns the tour to start, if asked.
fn tour_row(
    ui: &mut egui::Ui,
    st: &ToursState,
    tour: &'static Tour,
) -> Option<(&'static Tour, Option<String>)> {
    let pal = th::pal(ui.ctx());
    let (badges, button) = row_state(st, tour);
    let title = (tour.title)();
    let mut start = None;
    ui.push_id(tour.key(), |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let ui = &mut row;
        ui.spacing_mut().item_spacing.x = 8.0;
        // What the button says to a screen reader: what it does, to which tour, in which state.
        let mut said = tf("{}: {}", &[&button.label(), &title]);
        for b in &badges {
            said = format!("{said}, {}", b.text());
        }
        let r = w::button(ui, Kind::Secondary, button.label()).accessible_name(said);
        if r.clicked() {
            start = Some(match &button {
                RowButton::Resume(step) => (tour, Some(step.clone())),
                RowButton::Start | RowButton::Replay => (tour, None),
            });
        }
        if matches!(button, RowButton::Resume(_)) {
            let more = w::ghost_icon_button(ui, Icon::More, "Tour options");
            egui::Popup::menu(&more)
                .frame(w::menu_frame(&pal))
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.set_min_width(160.0);
                    if w::menu_item(ui, None, "Start over", None, w::MenuFlags::default()).clicked()
                    {
                        start = Some((tour, None));
                        ui.close();
                    }
                });
        }
        for b in badges.iter().rev() {
            badge(ui, b);
        }
        // The tile and the two lines take what is left, from the left.
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add_space(12.0); // in line with the group title
            let (tile, _) = ui.allocate_exact_size(Vec2::splat(tok::TILE), Sense::hover());
            w::kind_tile(ui.painter(), tile, icon(tour.id), w::TileKind::Neutral);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // The two lines centred in the row.
                let lines = Step::Body.line_height() + Step::Caption.line_height();
                ui.add_space(((ROW_H - lines) / 2.0).max(0.0));
                ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                            .color(pal.text_primary),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(length(tour))
                            .font(th::font_at(ui.ctx(), Step::Caption, Weight::Regular))
                            .color(pal.text_tertiary),
                    )
                    .truncate(),
                );
            });
        });
    });
    start
}

/// A badge, Done with its check (§3.7: Success badge with a check).
fn badge(ui: &mut egui::Ui, b: &Badge) {
    if *b != Badge::Done {
        w::badge(ui, &b.text(), b.kind());
        return;
    }
    let pal = th::pal(ui.ctx());
    let (fill, fg) = w::badge_colors(&pal, b.kind());
    let text = b.text();
    let g = ui.painter().layout_no_wrap(
        text,
        th::font_at(ui.ctx(), Step::Caption, Weight::Medium),
        fg,
    );
    let (rect, _) = ui.allocate_exact_size(
        vec2(8.0 + 12.0 + 4.0 + g.size().x + 8.0, tok::BADGE_H),
        Sense::hover(),
    );
    let p = ui.painter();
    p.rect_filled(rect, egui::CornerRadius::same(tok::R_BADGE), fill);
    if pal.theme == th::ColorTheme::HighContrast {
        p.rect_stroke(
            rect,
            egui::CornerRadius::same(tok::R_BADGE),
            egui::Stroke::new(1.0, pal.border_control),
            egui::StrokeKind::Inside,
        );
    }
    crate::icons::paint_at(
        p,
        Icon::Check,
        egui::pos2(rect.left() + 8.0 + 6.0, rect.center().y),
        12.0,
        fg,
    );
    p.galley(
        egui::pos2(rect.left() + 24.0, rect.center().y - g.size().y / 2.0),
        g,
        fg,
    );
}

#[cfg(test)]
mod tests;
