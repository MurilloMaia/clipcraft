//! Contextual tour offers (docs/specs/tours.md §3.6, §3.8): the small card at the bottom right
//! of the content that offers a tour the first time its screen or state shows, and the two
//! offers that live inside the app's own surfaces ("Show me how it works" in "ClipCraft is
//! still running", "What happened?" on the Start fresh banner).
//!
//! The rules are pure, in `tours.rs` (`ToursState::may_offer`, `offer_now`). This side says,
//! each frame, which triggers hold and whether the app is quiet enough for a card, draws the
//! card, and records the answers. A tour plugs in by naming its `Tour::offer_on`; nothing here
//! names a tour, except the welcome tour's own words.
//!
//! Every answer is written to the **real** store (`real_store()`): tour progress is the
//! person's help state, kept in their settings. No offer shows while a tour runs, so the card
//! never sits over practice mode, and Start tour enters it through `start_tour` like the hub.

use crate::app::{ShelfApp, Tab};
use crate::i18n::{t, tc, tf};
use crate::icons::Icon;
use crate::settings_ui::Section;
use crate::sync::LockExt;
use crate::theme::{self as th, Step as Type, Weight, tok};
use crate::tours::{OfferRun, Progress, Tour, TourId, Trigger};
use crate::widgets::{self as w, BadgeKind, Kind};
use eframe::egui::{self, Id, Order, Rect, vec2};

/// The offers' state for one run of the app (`ToursUi::offers`).
#[derive(Default)]
pub(crate) struct Offers {
    /// What this run has offered (one card at most), and whether the welcome tour was left
    /// unfinished before it started.
    pub(crate) run: OfferRun,
    /// The card showing: its tour, and the screen it belongs to. Leaving that screen closes
    /// it with no answer recorded; the card was counted when shown, and an unanswered card
    /// counts as a Not now (Q7).
    pub(crate) showing: Option<(TourId, Screen)>,
    /// The pop-up was opened in this run (the pop-up's offer waits for the full window).
    pub(crate) popup_seen: bool,
    /// The keyboard focus is in the card (F6), and where it was before.
    focus: bool,
    back_focus: Option<Id>,
    /// The card's buttons in Tab order (last frame), and its primary button.
    ids: Vec<Id>,
    primary: Option<Id>,
}

/// Where the window is: the screen, and the Settings section on Settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Screen {
    tab: Tab,
    section: Option<Section>,
}

/// What the card's buttons asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Answer {
    Start,
    /// Not now, × or Esc from the card.
    NotNow,
    /// Don't offer tours.
    StopOffers,
}

/// The id of the card's area.
pub(crate) fn offer_id() -> Id {
    Id::unique("tour-offer")
}

/// The name in "Take a 1-minute tour of {}.": the screen or section the tour belongs to, or
/// else its title.
fn offer_name(tour: &Tour) -> &'static str {
    match tour.offer_on {
        Some(Trigger::TabOpened(tab)) => tab.label(),
        Some(Trigger::SectionOpened(s)) => s.title(),
        _ => (tour.title)(),
    }
}

impl ShelfApp {
    /// A run of the app starts: no offer yet, and the welcome tour, if it was left unfinished
    /// in an earlier run, is offered once more in this one (§3.8). Decided here, as the run
    /// starts, so it is never offered in the run it was left in.
    pub(crate) fn start_offers(&mut self) {
        let left = self
            .real_store()
            .lock_or_recover()
            .settings
            .tours
            .offer_welcome_again();
        self.tours.offers = Offers::default();
        self.tours.offers.run.welcome_left = left;
    }

    /// Where the window is now.
    fn offer_screen(&self) -> Screen {
        Screen {
            tab: self.tab,
            section: (self.tab == Tab::Settings).then_some(self.settings.section),
        }
    }

    /// May a card show now (§3.6)? No tour running; no dialog open, named here or any egui
    /// modal at all; no menu or pop-over; the pop-up not showing; nothing being recorded; no
    /// error toast showing; and the window has the focus (a check picture, which never has
    /// it, counts as focused).
    fn offer_quiet(&self, ctx: &egui::Context) -> bool {
        let focused =
            self.screenshot.is_some() || ctx.input(|i| i.viewport().focused) != Some(false);
        // An error toast says something went wrong: the card waits until it has gone, so it
        // never covers it (in a narrow window they would meet).
        let now = ctx.input(|i| i.time);
        let error_toast = self
            .toasts
            .current
            .as_ref()
            .is_some_and(|t| t.kind == crate::toast::ToastKind::Error && t.until > now);
        self.tours.run.is_none()
            // Never over practice mode, even for a moment without a run.
            && !self.practising()
            && !self.dialog_open()
            && self.dialogs.confirm_set_aside.is_none()
            && !crate::settings_ui::lowering_open(ctx)
            // Any egui modal at all, so a dialog this list misses still keeps the card away.
            && ctx.memory(egui::Memory::top_modal_layer).is_none()
            && self.popup.open.is_none()
            && self.recorder.key.is_none()
            && !egui::Popup::is_any_open(ctx)
            && !error_toast
            && focused
    }

    /// The card triggers that hold now, of those some tour of the catalogue waits for (so
    /// History's items are only looked through when a tour asks for them).
    fn offer_seen(&self, tours: &[&'static Tour], screen: Screen) -> Vec<Trigger> {
        let wanted: Vec<Trigger> = tours
            .iter()
            .filter_map(|t| t.offer_on)
            .filter(|t| t.is_card())
            .collect();
        let mut seen = vec![Trigger::TabOpened(screen.tab)];
        if let Some(s) = screen.section {
            seen.push(Trigger::SectionOpened(s));
        }
        if self.tours.offers.popup_seen {
            seen.push(Trigger::FirstPopup);
        }
        let items = [
            Trigger::FirstTemporary,
            Trigger::FirstPicture,
            Trigger::FirstFiles,
        ];
        if screen.tab == Tab::History && items.iter().any(|t| wanted.contains(t)) {
            let s = self.store.lock_or_recover();
            if s.clips.iter().any(|c| c.expires_at.is_some()) {
                seen.push(Trigger::FirstTemporary);
            }
            if s.clips.iter().any(crate::store::Clip::is_image) {
                seen.push(Trigger::FirstPicture);
            }
            if s.clips.iter().any(|c| c.files().is_some()) {
                seen.push(Trigger::FirstFiles);
            }
        }
        seen.retain(|t| wanted.contains(t));
        seen
    }

    /// Each frame, before the screens draw: close a card whose moment has passed, or pick the
    /// one to show (and record that it was shown), and the card's keys.
    pub(crate) fn offer_logic(&mut self, ctx: &egui::Context) {
        if self.popup.open.is_some() {
            self.tours.offers.popup_seen = true;
        }
        let screen = self.offer_screen();
        if let Some((_, at)) = self.tours.offers.showing {
            let offers_on = self.real_store().lock_or_recover().settings.tours.offers;
            // A tour started (the hub, a shortcut), the screen was left, or offers were
            // turned off in the hub: the card goes unanswered (counted when it was shown, Q7).
            if self.tours.run.is_some() || at != screen || !offers_on {
                self.close_offer(ctx);
            } else {
                self.offer_keys(ctx);
            }
            return;
        }
        if self.tours.offers.run.shown || !self.offer_quiet(ctx) {
            return;
        }
        let tours = crate::tour_catalogue::tours();
        let seen = self.offer_seen(&tours, screen);
        let now = crate::store::now_secs();
        let mut s = self.real_store().lock_or_recover();
        let Some(tour) = crate::tours::offer_now(
            &s.settings.tours,
            self.tours.offers.run,
            &tours,
            &seen,
            true,
        ) else {
            return;
        };
        if s.settings.tours.offer_shown(tour, now) {
            s.touch();
        }
        drop(s);
        self.tours.offers.run.shown = true;
        self.tours.offers.showing = Some((tour.id, screen));
    }

    /// The card goes; the focus goes back if it was in it.
    fn close_offer(&mut self, ctx: &egui::Context) {
        let o = &mut self.tours.offers;
        o.showing = None;
        o.ids.clear();
        o.primary = None;
        let back = o.back_focus.take();
        if std::mem::take(&mut o.focus) {
            ctx.memory_mut(|m| match back {
                Some(id) => m.request_focus(id),
                None => {
                    if let Some(f) = m.focused() {
                        m.surrender_focus(f);
                    }
                }
            });
        }
    }

    fn offer_has_focus(&self, ctx: &egui::Context) -> bool {
        ctx.memory(egui::Memory::focused)
            .is_some_and(|f| self.tours.offers.ids.contains(&f))
    }

    /// The card's keys (§6.1): it never takes the focus on its own; F6 (and ⌥⌘T on a Mac)
    /// moves it in and back, Tab wraps inside it, and Esc from it is ×.
    fn offer_keys(&mut self, ctx: &egui::Context) {
        if self.tours.offers.focus && crate::keymap::take(ctx, "tour.leave") {
            self.answer_offer(ctx, Answer::NotNow);
            return;
        }
        let f6 = crate::keymap::take(ctx, "tour.card");
        let focused = ctx.memory(egui::Memory::focused);
        let in_card = self.offer_has_focus(ctx);
        let o = &mut self.tours.offers;
        if f6 {
            if in_card {
                o.focus = false;
                let back = o.back_focus.take();
                ctx.memory_mut(|m| match back {
                    Some(id) => m.request_focus(id),
                    None => {
                        if let Some(f) = m.focused() {
                            m.surrender_focus(f);
                        }
                    }
                });
            } else if let Some(primary) = o.primary {
                o.back_focus = focused;
                o.focus = true;
                ctx.memory_mut(|m| m.request_focus(primary));
            }
            return;
        }
        o.focus = in_card;
        if !in_card {
            return;
        }
        let (tab, back_tab) = ctx.input_mut(|i| {
            (
                focused == o.ids.last().copied()
                    && crate::keymap::take_in(i, "tour.stay_next", false),
                focused == o.ids.first().copied()
                    && crate::keymap::take_in(i, "tour.stay_back", false),
            )
        });
        let to = if tab {
            o.ids.first()
        } else if back_tab {
            o.ids.last()
        } else {
            None
        };
        if let Some(&id) = to {
            ctx.memory_mut(|m| {
                m.move_focus(egui::FocusDirection::None);
                m.request_focus(id);
            });
        }
    }

    /// Do what the card was asked, and close it. Every answer is written to the real store.
    fn answer_offer(&mut self, ctx: &egui::Context, answer: Answer) {
        let Some(tour) = self
            .tours
            .offers
            .showing
            .and_then(|(id, _)| crate::tour_catalogue::find(id))
        else {
            self.close_offer(ctx);
            return;
        };
        self.close_offer(ctx);
        let now = crate::store::now_secs();
        match answer {
            Answer::Start => {
                // An unfinished welcome tour resumes where it was left (§3.8).
                let step = match self
                    .real_store()
                    .lock_or_recover()
                    .settings
                    .tours
                    .progress(tour.id)
                {
                    Progress::InProgress { step } => Some(step),
                    _ => None,
                };
                self.start_tour(ctx, tour, step.as_deref());
            }
            Answer::NotNow => {
                let mut s = self.real_store().lock_or_recover();
                if s.settings.tours.offer_ignored(tour, now) {
                    s.touch();
                }
            }
            Answer::StopOffers => {
                {
                    let mut s = self.real_store().lock_or_recover();
                    s.settings.tours.offers = false;
                    s.touch();
                }
                self.toasts
                    .info(ctx, t("Tours are off. Find them in Settings → Help."));
            }
        }
    }

    /// The offer card (§3.6), drawn last: bottom right of the content, 12 points in, above the
    /// status bar. It hides (and stays) while a dialog, menu or pop-over is open.
    pub(crate) fn offer_card(&mut self, ctx: &egui::Context) {
        let Some((id, _)) = self.tours.offers.showing else {
            return;
        };
        let Some(tour) = crate::tour_catalogue::find(id) else {
            self.close_offer(ctx);
            return;
        };
        if !self.offer_quiet(ctx) {
            self.tours.offers.focus = false;
            return;
        }
        let content = self.shell.content.unwrap_or_else(|| ctx.content_rect());
        let (new, step) = {
            let s = self.real_store().lock_or_recover();
            let st = &s.settings.tours;
            let step = match st.progress(tour.id) {
                Progress::InProgress { step } => {
                    tour.steps.iter().position(|s| s.key == step).unwrap_or(0) + 1
                }
                _ => 1,
            };
            (tour.id != TourId::Welcome && st.to_announce(tour), step)
        };
        let out = draw_offer(ctx, tour, content, new, step, self.offer_has_focus(ctx));
        self.tours.offers.ids = out.ids;
        self.tours.offers.primary = out.primary;
        self.tours.offers.focus = self.offer_has_focus(ctx);
        if let Some(a) = out.answer {
            self.answer_offer(ctx, a);
        }
    }

    /// "ClipCraft is still running"'s "Show me how it works" (§3.6): the tour that waits for
    /// the first close, while it may be offered.
    pub(crate) fn first_close_offer(&self) -> Option<&'static Tour> {
        let s = self.real_store().lock_or_recover();
        crate::tour_catalogue::tours()
            .into_iter()
            .find(|t| t.offer_on == Some(Trigger::FirstClose) && s.settings.tours.may_offer(t))
    }

    /// The Start fresh banner's "What happened?" (§3.6): the tour about an unreadable history.
    /// Not a timed offer: there whenever the banner is, offers on or off, except while
    /// practising (Start fresh… isn't offered then either).
    pub(crate) fn unreadable_offer(&self) -> Option<&'static Tour> {
        if self.practising() {
            return None;
        }
        crate::tour_catalogue::tours()
            .into_iter()
            .find(|t| t.offer_on == Some(Trigger::Unreadable))
    }

    /// `CLIPCRAFT_OPEN_TOUR=offer:<tour>` (§9.1): `tour`'s offer card on its screen. The
    /// install is made a new one with offers on and the tour not started, or, for the welcome
    /// tour, left unfinished (at step 2 unless `CLIPCRAFT_TOURS` set a step) in an earlier run.
    pub(crate) fn offer_hook(&mut self, tour: &'static Tour) {
        let now = crate::store::now_secs();
        {
            let mut s = self.real_store().lock_or_recover();
            let st = &mut s.settings.tours;
            st.offers = true;
            st.start_rev = Some(0);
            if tour.id == TourId::Welcome {
                if !matches!(st.progress(tour.id), Progress::InProgress { .. }) {
                    let step = tour.steps.get(1).or(tour.steps.first());
                    let step = step.map_or_else(String::new, |s| s.key.to_string());
                    st.set_progress(tour, Progress::InProgress { step }, now);
                }
                if let Some(crate::tours::Slot::Known(r)) = st.records.get_mut(tour.key()) {
                    r.offers_shown = 0;
                    r.offers_ignored = 0;
                }
            } else {
                st.records.remove(tour.key());
            }
        }
        match tour.offer_on {
            Some(Trigger::TabOpened(tab)) => self.tab = tab,
            Some(Trigger::SectionOpened(section)) => {
                self.tab = Tab::Settings;
                self.settings.section = section;
            }
            Some(Trigger::FirstTemporary | Trigger::FirstPicture | Trigger::FirstFiles) => {
                self.tab = Tab::History;
            }
            Some(Trigger::FirstPopup) => self.tours.offers.popup_seen = true,
            Some(Trigger::FirstClose) => self.dialogs.close_hint = true,
            Some(Trigger::Unreadable) | None => {}
        }
        self.tours.offers.run = OfferRun {
            shown: false,
            welcome_left: tour.id == TourId::Welcome,
        };
    }
}

/// What the card was asked to do this frame.
#[derive(Default)]
struct OfferOut {
    answer: Option<Answer>,
    ids: Vec<Id>,
    primary: Option<Id>,
}

/// The card (§3.6): ⓘ, "New here?" (with a New badge for a tour not announced yet, §8.3) and
/// ×; "Take a 1-minute tour of {}."; Don't offer tours, Not now and Start tour. The welcome
/// tour's own words say where it was left. A group named "Tour offer: …" for a screen reader,
/// which never takes the focus by itself.
fn draw_offer(
    ctx: &egui::Context,
    tour: &Tour,
    content: Rect,
    new: bool,
    step: usize,
    focus_hint: bool,
) -> OfferOut {
    let pal = th::pal(ctx);
    let welcome = tour.id == TourId::Welcome;
    let name = if welcome {
        (tour.title)()
    } else {
        offer_name(tour)
    };
    let (title, body, start) = if welcome {
        (
            t("Finish the welcome tour?").to_string(),
            tf(
                "You left it at step {} of {}. The rest takes about a minute.",
                &[&step, &tour.steps.len()],
            ),
            t("Resume tour"),
        )
    } else {
        (
            t("New here?").to_string(),
            tf("Take a 1-minute tour of {}.", &[&name]),
            t("Start tour"),
        )
    };
    let width = tok::POPOVER_W.min(content.width() - 24.0).max(200.0);
    let corner = content.right_bottom() - vec2(12.0, 12.0);
    let mut out = OfferOut::default();
    egui::Area::new(offer_id())
        .order(Order::Foreground)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(corner)
        .constrain(false)
        .interactable(true)
        .role(egui::accesskit::Role::Group)
        .accessible_name(tf("Tour offer: {}", &[&name]))
        .show(ctx, |ui| {
            w::popover_frame(&pal).show(ui, |ui| {
                let inner = w::popover_inner_width(width);
                ui.set_width(inner);
                ui.spacing_mut().item_spacing.y = 6.0;
                // ⓘ, the title (and New), then × at the right edge.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (icon, _) = ui.allocate_exact_size(vec2(16.0, 20.0), egui::Sense::hover());
                    crate::icons::paint_at(
                        ui.painter(),
                        Icon::Info,
                        icon.center(),
                        16.0,
                        pal.accent_text,
                    );
                    let title_w = ui.available_width() - tok::CONTROL_H - 8.0;
                    ui.scope(|ui| {
                        ui.set_max_width(title_w);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&title)
                                    .font(th::font_at(ui.ctx(), Type::Heading, Weight::SemiBold))
                                    .color(pal.text_primary),
                            )
                            .wrap(),
                        );
                    });
                    if new {
                        w::badge(ui, tc("tour", "New"), BadgeKind::New);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        let close = w::ghost_icon_button(ui, Icon::Close, "Close");
                        if close.clicked() {
                            out.answer = Some(Answer::NotNow);
                        }
                        out.ids.push(close.id);
                    });
                });
                // The body, in line with the title.
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&body)
                                .font(th::font_at(ui.ctx(), Type::Body, Weight::Regular))
                                .color(pal.text_secondary),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(6.0);
                // Don't offer tours on the left, Not now and Start tour on the right: one row
                // when they fit, else Don't offer tours goes under the buttons (Portuguese).
                let buttons = w::button_width(ui, "Not now") + 8.0 + w::button_width(ui, start);
                let link = w::button_width(ui, "Don't offer tours") - 8.0;
                // The text button's own 8-point padding is the gap before the buttons.
                let one_row = link + buttons <= inner;
                let mut stop = None;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if one_row {
                        stop = Some(w::text_button(ui, "Don't offer tours", None));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let go = w::button(ui, Kind::Primary, start);
                        let go = if focus_hint {
                            th::Hint::hint_action(go, "dialog.press")
                        } else {
                            go
                        };
                        let later = w::button(ui, Kind::Secondary, "Not now");
                        if go.clicked() {
                            out.answer = Some(Answer::Start);
                        }
                        if later.clicked() {
                            out.answer = Some(Answer::NotNow);
                        }
                        out.primary = Some(go.id);
                        // Tab order: Not now, then Start tour.
                        out.ids.extend([later.id, go.id]);
                    });
                });
                if !one_row {
                    stop = Some(w::text_button(ui, "Don't offer tours", None));
                }
                if let Some(stop) = stop {
                    if stop.clicked() {
                        out.answer = Some(Answer::StopOffers);
                    }
                    // Before the buttons when it is on their row, after them when it is under.
                    if one_row {
                        out.ids.insert(1, stop.id);
                    } else {
                        out.ids.push(stop.id);
                    }
                }
            });
        });
    out
}

#[cfg(test)]
mod tests;
