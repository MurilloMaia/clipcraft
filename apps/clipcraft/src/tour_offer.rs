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
mod tests {
    use super::*;
    use crate::app::tests::test_app;
    use crate::tour_catalogue::WELCOME;
    use crate::tour_catalogue::tests::{add_test_tour, data, files, real_store};
    use crate::tours::{CATALOGUE_REV, SandboxKind, Step};
    use eframe::egui::accesskit::Role;
    use eframe::egui::{Pos2, Vec2, pos2};
    use std::sync::{Arc, Mutex};

    static STEPS: [Step; 2] = [
        Step {
            key: "one",
            ..Step::BLANK
        },
        Step {
            key: "two",
            ..Step::BLANK
        },
    ];

    /// Test-only tours, each plugged in by its trigger alone, as T7–T9's will be.
    static SECRETS: Tour = Tour {
        id: TourId::Secrets,
        title: || "Keep secrets in your system's vault",
        rev: 1,
        sandbox: SandboxKind::Real,
        offer_on: Some(Trigger::TabOpened(Tab::Secrets)),
        steps: &STEPS,
    };
    static APPEARANCE: Tour = Tour {
        id: TourId::Appearance,
        offer_on: Some(Trigger::SectionOpened(Section::Appearance)),
        ..SECRETS
    };
    static SNIPPETS: Tour = Tour {
        id: TourId::Snippets,
        sandbox: SandboxKind::Practice,
        offer_on: Some(Trigger::TabOpened(Tab::Snippets)),
        ..SECRETS
    };
    static TRAY: Tour = Tour {
        id: TourId::Tray,
        offer_on: Some(Trigger::FirstClose),
        ..SECRETS
    };
    static START_FRESH: Tour = Tour {
        id: TourId::StartFresh,
        offer_on: Some(Trigger::Unreadable),
        ..SECRETS
    };

    const SIZE: Vec2 = vec2(1100.0, 680.0);
    type Node = (Role, String, Rect);

    thread_local! {
        /// The window size this test's frames run at.
        static WINDOW: std::cell::Cell<Vec2> = const { std::cell::Cell::new(SIZE) };
    }

    /// One frame of the whole app; its AccessKit nodes (role, name, bounds), and the focused
    /// node's name.
    fn frame(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        events: Vec<egui::Event>,
    ) -> (Vec<Node>, Option<String>) {
        let mut f = eframe::Frame::_new_kittest();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, WINDOW.get())),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut f));
        out.textures_delta.clear();
        let Some(u) = out.platform_output.accesskit_update.take() else {
            return (Vec::new(), None);
        };
        let mut focused = None;
        let nodes = u
            .nodes
            .into_iter()
            .map(|(id, n)| {
                let name = n.label().or(n.value()).unwrap_or_default().to_string();
                if id == u.focus {
                    focused = Some(name.clone());
                }
                let b = n.bounds().map_or(Rect::NOTHING, |b| {
                    Rect::from_min_max(
                        pos2(b.x0 as f32, b.y0 as f32),
                        pos2(b.x1 as f32, b.y1 as f32),
                    )
                });
                (n.role(), name, b)
            })
            .collect();
        (nodes, focused)
    }

    fn frames(ctx: &egui::Context, app: &mut ShelfApp, n: usize) -> Vec<Node> {
        let mut nodes = Vec::new();
        for _ in 0..n {
            nodes = frame(ctx, app, Vec::new()).0;
        }
        nodes
    }

    fn has(nodes: &[Node], name: &str) -> bool {
        nodes.iter().any(|n| n.1 == name)
    }

    /// Click the node named `name`, then settle.
    fn click(ctx: &egui::Context, app: &mut ShelfApp, name: &str) {
        let nodes = frames(ctx, app, 2);
        let p = nodes
            .iter()
            .find(|n| n.1 == name)
            .unwrap_or_else(|| {
                panic!(
                    "nothing named {name:?} in {:#?}",
                    nodes.iter().map(|n| &n.1).collect::<Vec<_>>()
                )
            })
            .2
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(ctx, app, vec![egui::Event::PointerMoved(p)]);
        frame(ctx, app, vec![button(true)]);
        frame(ctx, app, vec![button(false)]);
        frames(ctx, app, 2);
    }

    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// A new install's app (every tour is new to it), in English. The catalogue's tours offered
    /// by an item or the pop-up are marked done, so only the tours a test adds are offered (the
    /// sample history has temporary items and a picture, which would offer `temporary` and
    /// `pictures` on History). A screen's catalogue tour stays: the test's own tour of that
    /// screen stands in for it (`add_test_tour`), under the same key.
    fn new_install() -> (egui::Context, ShelfApp) {
        let (ctx, app) = new_install_with_catalogue();
        {
            let mut s = app.store.lock_or_recover();
            for tour in crate::tour_catalogue::TOURS {
                let screen = matches!(
                    tour.offer_on,
                    Some(Trigger::TabOpened(_) | Trigger::SectionOpened(_))
                );
                if tour.offer_on.is_some() && !screen {
                    s.settings.tours.set_progress(tour, Progress::Done, 1);
                }
            }
        }
        (ctx, app)
    }

    /// A new install's app, in English, with every tour of the catalogue still to offer.
    fn new_install_with_catalogue() -> (egui::Context, ShelfApp) {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let app = test_app(&ctx);
        app.store.lock_or_recover().settings.tours.start_rev = Some(0);
        (ctx, app)
    }

    /// The next run of the app, with the same settings (and so the same tour progress).
    fn next_run(app: &ShelfApp) -> (egui::Context, ShelfApp) {
        let tours = app.real_store().lock_or_recover().settings.tours.clone();
        let (ctx, mut next) = new_install();
        next.store.lock_or_recover().settings.tours = tours;
        next.start_offers();
        (ctx, next)
    }

    fn record(app: &ShelfApp, id: TourId) -> crate::tours::TourRecord {
        app.real_store()
            .lock_or_recover()
            .settings
            .tours
            .record(id)
            .cloned()
            .unwrap_or_default()
    }

    const OFFER: &str = "Tour offer: Secrets";
    const WELCOME_OFFER: &str = "Tour offer: Welcome to ClipCraft";

    /// A screen's tour is offered the first time it opens (Q7): one card per run, and none
    /// after two Not nows. The card is a named group with the spec's words, and every answer
    /// is counted in the real settings.
    #[test]
    fn a_screens_tour_is_offered_once_per_run_and_never_after_two_not_nows() {
        let (ctx, mut app) = new_install();
        add_test_tour(&SECRETS);
        add_test_tour(&APPEARANCE);
        assert!(!has(&frames(&ctx, &mut app, 3), OFFER), "not on History");
        app.tab = Tab::Secrets;
        let nodes = frames(&ctx, &mut app, 3);
        let card = nodes.iter().find(|n| n.1 == OFFER).expect("offered");
        assert_eq!(card.0, Role::Group);
        for name in [
            "New here?",
            "Take a 1-minute tour of Secrets.",
            "Start tour",
            "Not now",
            "Don't offer tours",
            "Close",
        ] {
            assert!(has(&nodes, name), "{name}");
        }
        // Bottom right of the content, above the status bar.
        let content = app.shell.content.unwrap();
        assert!(card.2.right() <= content.right() - 11.0);
        assert!(card.2.bottom() <= content.bottom() - 11.0);
        assert!(card.2.width() <= tok::POPOVER_W + 1.0);
        assert_eq!(record(&app, TourId::Secrets).offers_shown, 1);

        click(&ctx, &mut app, "Not now");
        assert!(!has(&frames(&ctx, &mut app, 2), OFFER));
        let r = record(&app, TourId::Secrets);
        assert_eq!((r.offers_ignored, r.progress), (1, Progress::NotStarted));
        // A second trigger in the same run waits for the next run.
        app.tab = Tab::Settings;
        app.settings.section = Section::Appearance;
        assert!(!has(&frames(&ctx, &mut app, 3), "Tour offer: Appearance"));

        let (ctx, mut app) = next_run(&app);
        app.tab = Tab::Settings;
        app.settings.section = Section::Appearance;
        assert!(has(&frames(&ctx, &mut app, 3), "Tour offer: Appearance"));
        // Run 3: Secrets once more; × counts as Not now.
        let (ctx, mut app) = next_run(&app);
        app.tab = Tab::Secrets;
        click(&ctx, &mut app, "Close");
        assert_eq!(record(&app, TourId::Secrets).offers_ignored, 2);
        // Run 4: never again. It stays in the hub.
        let (ctx, mut app) = next_run(&app);
        app.tab = Tab::Secrets;
        assert!(!has(&frames(&ctx, &mut app, 3), OFFER));
        assert!(!app.tours.offers.run.shown);
    }

    /// Leaving the screen closes the card unanswered, and the run's one offer is used. An
    /// unanswered card counts as a Not now (Q7, decided in review): shown twice without being
    /// started, whatever the person pressed, the tour is never offered a third time.
    #[test]
    fn leaving_the_screen_closes_the_card_and_two_unanswered_cards_end_the_offers() {
        let (ctx, mut app) = new_install();
        add_test_tour(&SECRETS);
        app.tab = Tab::Secrets;
        assert!(has(&frames(&ctx, &mut app, 3), OFFER));
        app.tab = Tab::History;
        assert!(!has(&frames(&ctx, &mut app, 2), OFFER));
        app.tab = Tab::Secrets;
        assert!(!has(&frames(&ctx, &mut app, 3), OFFER), "one per run");
        let r = record(&app, TourId::Secrets);
        assert_eq!((r.offers_ignored, r.offers_shown), (0, 1));
        assert_eq!(r.progress, Progress::NotStarted);
        // Run 2: offered again, and left again without an answer.
        let (ctx, mut app) = next_run(&app);
        app.tab = Tab::Secrets;
        assert!(has(&frames(&ctx, &mut app, 3), OFFER), "the second run");
        app.tab = Tab::History;
        assert!(!has(&frames(&ctx, &mut app, 2), OFFER));
        assert_eq!(record(&app, TourId::Secrets).offers_shown, 2);
        // Run 3: no third offer. The hub still has it.
        let (ctx, mut app) = next_run(&app);
        app.tab = Tab::Secrets;
        assert!(!has(&frames(&ctx, &mut app, 3), OFFER), "no third offer");
        assert!(!app.tours.offers.run.shown);
    }

    /// The card never sits over a dialog: not over "Lower the history limit?" (whose buttons
    /// it covered at 760 × 480), nor any egui modal this module doesn't name; and it waits
    /// while an error toast shows, so it doesn't cover that either in a narrow window.
    #[test]
    fn the_card_waits_for_the_lowering_dialog_any_modal_and_an_error_toast() {
        static HISTORY: Tour = Tour {
            id: TourId::Order,
            offer_on: Some(Trigger::SectionOpened(Section::History)),
            ..SECRETS
        };
        WINDOW.set(vec2(760.0, 480.0));
        let (ctx, mut app) = new_install();
        add_test_tour(&HISTORY);
        app.tab = Tab::Settings;
        app.settings.section = Section::History;
        crate::settings_ui::ask_lowering(&ctx, crate::settings_ui::Lowering::Limit(1));
        let nodes = frames(&ctx, &mut app, 3);
        assert!(
            has(&nodes, "Lower the history limit?"),
            "the dialog is open"
        );
        assert!(!has(&nodes, "Tour offer: History & clearing"));
        assert!(!app.tours.offers.run.shown, "it waits, unused");
        crate::settings_ui::close_lowering(&ctx);
        assert!(has(
            &frames(&ctx, &mut app, 3),
            "Tour offer: History & clearing"
        ));

        // Any egui modal at all (here: one this module doesn't know of) hides the card.
        let modal = |ctx: &egui::Context| {
            egui::Modal::new(egui::Id::unique("some-dialog")).show(ctx, |ui| ui.label("A dialog"));
        };
        for _ in 0..3 {
            let mut f = eframe::Frame::_new_kittest();
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, WINDOW.get())),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                modal(ui.ctx());
                eframe::App::ui(&mut app, ui, &mut f);
            });
            out.textures_delta.clear();
        }
        assert!(ctx.memory(egui::Memory::top_modal_layer).is_some());
        assert!(!app.offer_quiet(&ctx), "a modal is open");

        // An error toast: the card waits until it has gone.
        let (ctx, mut app) = new_install();
        add_test_tour(&SECRETS);
        app.toasts.error(&ctx, "Couldn't save.", None);
        app.tab = Tab::Secrets;
        assert!(!has(&frames(&ctx, &mut app, 3), OFFER));
        assert!(!app.tours.offers.run.shown);
        app.toasts.current = None;
        assert!(has(&frames(&ctx, &mut app, 3), OFFER));
    }

    /// No card while the app isn't quiet: a dialog open (it waits, unused, until it closes),
    /// a tour running, or offers off; and none for an install from before tours (Q12).
    #[test]
    fn no_card_over_a_dialog_a_tour_or_for_an_old_install() {
        let (ctx, mut app) = new_install();
        add_test_tour(&SECRETS);
        app.tab = Tab::Secrets;
        app.dialogs.confirm_clear = true;
        assert!(!has(&frames(&ctx, &mut app, 3), OFFER));
        assert!(
            !app.tours.offers.run.shown,
            "not used up while it couldn't show"
        );
        app.dialogs.confirm_clear = false;
        assert!(has(&frames(&ctx, &mut app, 3), OFFER));
        // A dialog opening over the card hides it, and it comes back.
        app.dialogs.confirm_clear = true;
        assert!(!has(&frames(&ctx, &mut app, 2), OFFER));
        app.dialogs.confirm_clear = false;
        assert!(has(&frames(&ctx, &mut app, 2), OFFER));
        // A tour starting closes it, unanswered.
        app.start_tour(&ctx, &crate::tour_ui::DEMO, None);
        assert!(!has(&frames(&ctx, &mut app, 2), OFFER));
        assert!(app.tours.offers.showing.is_none());
        assert_eq!(record(&app, TourId::Secrets).offers_ignored, 0);

        // A tour already running: nothing is offered (practice mode never gets a card).
        let (ctx, mut app) = new_install();
        add_test_tour(&SECRETS);
        app.start_tour(&ctx, &WELCOME, None);
        app.tab = Tab::Secrets;
        app.offer_logic(&ctx);
        assert!(app.tours.offers.showing.is_none());

        // Offers off, or an install from before tours.
        for (offers, start_rev) in [(false, Some(0)), (true, Some(CATALOGUE_REV)), (true, None)] {
            let (ctx, mut app) = new_install();
            add_test_tour(&SECRETS);
            {
                let mut s = app.store.lock_or_recover();
                s.settings.tours.offers = offers;
                s.settings.tours.start_rev = start_rev;
            }
            app.tab = Tab::Secrets;
            assert!(
                !has(&frames(&ctx, &mut app, 3), OFFER),
                "{offers} {start_rev:?}"
            );
        }
    }

    /// Start tour starts it as the hub would: a practice tour in practice mode, on the
    /// practice store, the real data untouched and its progress in the real settings.
    #[test]
    fn start_tour_enters_practice_mode_and_leaves_real_data_alone() {
        let (dir, real) = real_store("offer-start-practice");
        let before = data(&real);
        let (ctx, mut app) = new_install();
        add_test_tour(&SNIPPETS);
        app.store = Arc::new(Mutex::new(real));
        let real = Arc::clone(&app.store);
        app.tab = Tab::Snippets;
        assert!(has(&frames(&ctx, &mut app, 3), "Tour offer: Snippets"));
        click(&ctx, &mut app, "Start tour");
        assert!(app.practising(), "a practice tour runs in practice mode");
        assert!(!Arc::ptr_eq(&app.store, &real));
        assert_eq!(
            app.tours.run.as_ref().map(crate::tours::Run::tour),
            Some(TourId::Snippets)
        );
        assert!(app.tours.offers.showing.is_none());
        assert!(matches!(
            real.lock_or_recover()
                .settings
                .tours
                .progress(TourId::Snippets),
            Progress::InProgress { .. }
        ));
        app.leave_tour(&ctx);
        frames(&ctx, &mut app, 2);
        assert!(!app.practising() && Arc::ptr_eq(&app.store, &real));
        assert_eq!(data(&real.lock_or_recover()), before, "the real data");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Not now, × and Don't offer tours write only the tours' part of the real settings: the
    /// saved files but settings.json stay byte for byte, and what the person has in memory is
    /// as it was.
    #[test]
    fn declining_writes_only_tour_progress_to_the_real_store() {
        for (n, answer) in ["Not now", "Close", "Don't offer tours"].iter().enumerate() {
            let (dir, real) = real_store(&format!("offer-decline-{n}"));
            let before_files = files(&dir);
            let before = data(&real);
            let (ctx, mut app) = new_install();
            add_test_tour(&SECRETS);
            app.store = Arc::new(Mutex::new(real));
            app.tab = Tab::Secrets;
            click(&ctx, &mut app, answer);
            assert!(app.tours.offers.showing.is_none(), "{answer}");
            let real = Arc::clone(app.real_store());
            real.lock_or_recover().save().unwrap();
            assert_eq!(data(&real.lock_or_recover()), before, "{answer}");
            let settings = dir.join("settings.json");
            let others = |f: Vec<(std::path::PathBuf, Vec<u8>)>| {
                f.into_iter()
                    .filter(|(p, _)| *p != settings)
                    .collect::<Vec<_>>()
            };
            assert_eq!(others(files(&dir)), others(before_files), "{answer}");
            // And it was saved: the next start reads it.
            let back = crate::store::Store::load_from(Some(dir.clone()))
                .settings
                .tours;
            if *answer == "Don't offer tours" {
                assert!(!back.offers);
                assert_eq!(
                    app.toasts.current.as_ref().map(|t| t.msg.as_str()),
                    Some("Tours are off. Find them in Settings → Help.")
                );
                assert_eq!(back.record(TourId::Secrets).unwrap().offers_ignored, 0);
            } else {
                assert!(back.offers);
                assert_eq!(back.record(TourId::Secrets).unwrap().offers_ignored, 1);
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The welcome tour, left unfinished, is offered once more at the next run (§3.8) and
    /// resumes where it was left, in practice mode, the real data untouched. Shown once, it is
    /// never offered again, even left unfinished once more.
    #[test]
    fn an_unfinished_welcome_is_offered_once_and_resumes_in_practice_mode() {
        let (dir, mut real) = real_store("offer-welcome-again");
        assert_eq!(real.settings.tours.start_rev, Some(0), "a new install");
        real.settings.tours.set_progress(
            &WELCOME,
            Progress::InProgress {
                step: "pick-one".into(),
            },
            1,
        );
        let before = data(&real);
        let (ctx, mut app) = new_install();
        app.store = Arc::new(Mutex::new(real));
        let real = Arc::clone(&app.store);
        app.start_offers();
        // Offered on whatever screen is open as the run starts.
        app.tab = Tab::Snippets;
        let nodes = frames(&ctx, &mut app, 3);
        assert!(has(&nodes, WELCOME_OFFER));
        assert!(has(&nodes, "Finish the welcome tour?"));
        assert!(has(
            &nodes,
            "You left it at step 4 of 6. The rest takes about a minute."
        ));
        assert_eq!(record(&app, TourId::Welcome).offers_shown, 1);
        click(&ctx, &mut app, "Resume tour");
        let run = app.tours.run.clone().expect("resumed");
        assert_eq!((run.tour(), run.step()), (TourId::Welcome, 3));
        assert!(app.practising() && !Arc::ptr_eq(&app.store, &real));
        app.leave_tour(&ctx);
        frames(&ctx, &mut app, 2);
        assert!(Arc::ptr_eq(&app.store, &real));
        assert_eq!(data(&real.lock_or_recover()), before, "the real data");
        assert!(matches!(
            record(&app, TourId::Welcome).progress,
            Progress::InProgress { .. }
        ));
        // Unfinished again, but already offered once more: never a third time.
        let (ctx, mut next) = next_run(&app);
        assert!(!next.tours.offers.run.welcome_left);
        assert!(!has(&frames(&ctx, &mut next, 3), WELCOME_OFFER));

        // Shown and not answered (the screen left) counts as the once too.
        let (ctx, mut app) = new_install();
        app.store
            .lock_or_recover()
            .settings
            .tours
            .started(&WELCOME, 1);
        app.start_offers();
        assert!(has(&frames(&ctx, &mut app, 3), WELCOME_OFFER));
        app.tab = Tab::Secrets;
        assert!(!has(&frames(&ctx, &mut app, 2), WELCOME_OFFER));
        let (ctx, mut next) = next_run(&app);
        assert!(!has(&frames(&ctx, &mut next, 3), WELCOME_OFFER));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// F6 moves the focus into the card and back (§6.1); the card never takes it alone, and
    /// Esc from it is ×.
    #[test]
    fn f6_reaches_the_card_and_esc_from_it_is_not_now() {
        let (ctx, mut app) = new_install();
        add_test_tour(&SECRETS);
        app.tab = Tab::Secrets;
        frames(&ctx, &mut app, 3);
        let (_, focused) = frame(&ctx, &mut app, Vec::new());
        assert_ne!(focused.as_deref(), Some("Start tour"), "never on its own");
        frame(&ctx, &mut app, vec![key(egui::Key::F6)]);
        let (_, focused) = frame(&ctx, &mut app, Vec::new());
        assert_eq!(focused.as_deref(), Some("Start tour"));
        frame(&ctx, &mut app, vec![key(egui::Key::F6)]);
        let (_, focused) = frame(&ctx, &mut app, Vec::new());
        assert_ne!(focused.as_deref(), Some("Start tour"), "and back");
        frame(&ctx, &mut app, vec![key(egui::Key::F6)]);
        frame(&ctx, &mut app, Vec::new());
        frame(&ctx, &mut app, vec![key(egui::Key::Escape)]);
        assert!(app.tours.offers.showing.is_none());
        assert_eq!(record(&app, TourId::Secrets).offers_ignored, 1);
    }

    /// Tab and Shift+Tab keep the focus inside the card (§6.1), with the default keys
    /// (`tour.stay_next`, `tour.stay_back`): from the last control Tab goes to the first, and
    /// from the first Shift+Tab goes to the last; the focus never leaves for the window behind.
    #[test]
    fn tab_and_shift_tab_stay_inside_the_card() {
        let (ctx, mut app) = new_install();
        add_test_tour(&SECRETS);
        app.tab = Tab::Secrets;
        frames(&ctx, &mut app, 3);
        frame(&ctx, &mut app, vec![key(egui::Key::F6)]);
        let (_, focused) = frame(&ctx, &mut app, Vec::new());
        assert_eq!(focused.as_deref(), Some("Start tour"));
        let ids = app.tours.offers.ids.clone();
        assert!(ids.len() > 1, "the card has more than one control");
        for mods in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
            let mut seen = std::collections::HashSet::new();
            for n in 0..ids.len() * 2 + 1 {
                frame(
                    &ctx,
                    &mut app,
                    vec![egui::Event::Key {
                        key: egui::Key::Tab,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: mods,
                    }],
                );
                frame(&ctx, &mut app, Vec::new());
                let now = ctx.memory(egui::Memory::focused);
                assert!(
                    now.is_some_and(|f| ids.contains(&f)),
                    "{mods:?} Tab {n} left the card"
                );
                seen.extend(now);
            }
            assert!(
                seen.len() > 1,
                "{mods:?} Tab moves between the card's controls"
            );
        }
        assert!(app.tours.offers.showing.is_some(), "Tab answers nothing");
    }

    /// "ClipCraft is still running" has "Show me how it works" when the catalogue has a tour
    /// for the first close and it may be offered; it starts that tour, with the window kept.
    #[test]
    fn the_first_close_offers_its_tour_in_the_dialog() {
        let (ctx, mut app) = new_install();
        app.dialogs.close_hint = true;
        add_test_tour(&TRAY);
        // `new_install` marked the catalogue's own tray tour done; this one stands in for it.
        app.store
            .lock_or_recover()
            .settings
            .tours
            .records
            .remove(TRAY.key());
        assert!(has(&frames(&ctx, &mut app, 2), "Show me how it works"));
        app.store.lock_or_recover().settings.tours.offers = false;
        assert!(
            !has(&frames(&ctx, &mut app, 2), "Show me how it works"),
            "offers off"
        );
        app.store.lock_or_recover().settings.tours.offers = true;
        click(&ctx, &mut app, "Show me how it works");
        assert!(!app.dialogs.close_hint);
        assert_eq!(
            app.tours.run.as_ref().map(crate::tours::Run::tour),
            Some(TourId::Tray)
        );
        assert!(!app.tours.offers.run.shown, "not the run's offer card");
    }

    /// The Start fresh banner has "What happened?" whenever it shows and the catalogue has the
    /// tour, offers on or off (not a timed offer); it starts that tour.
    #[test]
    fn an_unreadable_history_offers_what_happened() {
        let (ctx, mut app) = new_install();
        app.store
            .lock_or_recover()
            .unreadable
            .push(("history.db", "file is not a database".into()));
        let nodes = frames(&ctx, &mut app, 2);
        assert!(has(&nodes, "Start fresh…"));
        add_test_tour(&START_FRESH);
        app.store.lock_or_recover().settings.tours.offers = false;
        assert!(has(&frames(&ctx, &mut app, 2), "What happened?"));
        click(&ctx, &mut app, "What happened?");
        assert_eq!(
            app.tours.run.as_ref().map(crate::tours::Run::tour),
            Some(TourId::StartFresh)
        );
    }

    /// The card's New badge (§8.3): for a tour not announced yet; opening the hub announces.
    #[test]
    fn the_card_says_new_until_the_hub_announces() {
        let (_, app) = new_install();
        let mut st = app.store.lock_or_recover().settings.tours.clone();
        assert!(st.to_announce(&SECRETS), "a new install: not announced yet");
        st.mark_announced(CATALOGUE_REV);
        assert!(!st.to_announce(&SECRETS), "the hub was opened");
    }

    /// `CLIPCRAFT_OPEN_TOUR=offer:<tour>` shows the card on the tour's own screen, with the
    /// install made a new one.
    #[test]
    fn the_offer_hook_opens_the_tours_screen() {
        let (ctx, mut app) = new_install();
        add_test_tour(&APPEARANCE);
        app.store.lock_or_recover().settings.tours.start_rev = Some(CATALOGUE_REV);
        app.offer_hook(&APPEARANCE);
        assert_eq!(
            (app.tab, app.settings.section),
            (Tab::Settings, Section::Appearance)
        );
        assert!(has(&frames(&ctx, &mut app, 3), "Tour offer: Appearance"));
        let (ctx, mut app) = new_install();
        app.offer_hook(&WELCOME);
        assert!(has(
            &frames(&ctx, &mut app, 3),
            "You left it at step 2 of 6. The rest takes about a minute."
        ));
    }

    const TEMPORARY_OFFER: &str = "Tour offer: Passwords that clean up after themselves";
    const POPUP_OFFER: &str = "Tour offer: Open from any app";

    /// The catalogue's own triggers (T7): `temporary` is offered the first time History shows
    /// a temporary item, and Start tour runs it in practice mode; the run's one offer is then
    /// used (Q7).
    #[test]
    fn a_temporary_item_offers_the_temporary_tour() {
        let (ctx, mut app) = new_install_with_catalogue();
        assert!(
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .any(|c| c.expires_at.is_some()),
            "the sample history has a temporary item"
        );
        let nodes = frames(&ctx, &mut app, 3);
        assert!(has(&nodes, TEMPORARY_OFFER));
        assert!(has(
            &nodes,
            "Take a 1-minute tour of Passwords that clean up after themselves."
        ));
        assert_eq!(record(&app, TourId::Temporary).offers_shown, 1);
        click(&ctx, &mut app, "Start tour");
        assert_eq!(
            app.tours.run.as_ref().map(crate::tours::Run::tour),
            Some(TourId::Temporary)
        );
        assert!(app.practising(), "a practice tour");
        // Without a temporary item there is nothing to offer.
        let (ctx, mut app) = new_install_with_catalogue();
        app.store
            .lock_or_recover()
            .clips
            .retain(|c| c.expires_at.is_none());
        assert!(!has(&frames(&ctx, &mut app, 3), TEMPORARY_OFFER));
        // Not on another screen, and never in an install from before this revision.
        let (ctx, mut app) = new_install_with_catalogue();
        app.tab = Tab::Snippets;
        assert!(!has(&frames(&ctx, &mut app, 3), TEMPORARY_OFFER));
        let (ctx, mut app) = new_install_with_catalogue();
        app.store.lock_or_recover().settings.tours.start_rev = Some(CATALOGUE_REV);
        assert!(!has(&frames(&ctx, &mut app, 3), TEMPORARY_OFFER));
    }

    /// `popup` is offered once the pop-up was opened and the full window is back (never over
    /// the pop-up), while the welcome tour isn't done (§3.6).
    #[test]
    fn the_first_popup_offers_the_popup_tour_until_the_welcome_is_done() {
        for welcome_done in [false, true] {
            let (ctx, mut app) = new_install_with_catalogue();
            {
                let mut s = app.store.lock_or_recover();
                let st = &mut s.settings.tours;
                // Their offers out of the way: the sample history has temporary items and a
                // picture.
                st.set_progress(&crate::tour_catalogue::TEMPORARY, Progress::Done, 1);
                st.set_progress(&crate::tour_catalogue::PICTURES, Progress::Done, 1);
                if welcome_done {
                    st.set_progress(&WELCOME, Progress::Done, 1);
                }
            }
            assert!(!has(&frames(&ctx, &mut app, 3), POPUP_OFFER), "not yet");
            app.open_popup(&ctx, crate::popup::PopupTab::History);
            frames(&ctx, &mut app, 2);
            assert!(app.tours.offers.showing.is_none(), "never over the pop-up");
            app.restore_full_layout(&ctx);
            let nodes = frames(&ctx, &mut app, 3);
            assert_eq!(
                has(&nodes, POPUP_OFFER),
                !welcome_done,
                "welcome done {welcome_done}"
            );
        }
    }

    /// Q12: an install from before tours that ran 0.6.5 (start_rev 1) gets no card for batch
    /// A, neither on History with a temporary item nor after the first pop-up; the Help button
    /// still shows its dot.
    #[test]
    fn an_install_from_before_tours_gets_no_batch_a_card() {
        let (ctx, mut app) = new_install_with_catalogue();
        {
            let mut s = app.store.lock_or_recover();
            s.settings.tours.start_rev = Some(1);
            s.settings.tours.announced_rev = 1;
        }
        assert!(!has(&frames(&ctx, &mut app, 3), TEMPORARY_OFFER));
        app.open_popup(&ctx, crate::popup::PopupTab::History);
        frames(&ctx, &mut app, 2);
        app.restore_full_layout(&ctx);
        let nodes = frames(&ctx, &mut app, 3);
        assert!(!has(&nodes, POPUP_OFFER));
        assert!(app.tours.offers.showing.is_none() && !app.tours.offers.run.shown);
        assert!(app.help_dot(), "New tours: the Help dot");
    }

    /// Only `popup` and `temporary` of batch A are offered: `history`, `search` and `pins`
    /// have no trigger, so they are found in the hub only.
    #[test]
    fn history_search_and_pins_are_never_offered() {
        let (ctx, mut app) = new_install_with_catalogue();
        {
            let mut s = app.store.lock_or_recover();
            for tour in crate::tour_catalogue::TOURS {
                if tour.offer_on.is_some() {
                    s.settings.tours.set_progress(tour, Progress::Done, 1);
                }
            }
        }
        for tab in [Tab::History, Tab::Snippets, Tab::Secrets, Tab::Settings] {
            app.tab = tab;
            frames(&ctx, &mut app, 3);
            assert!(app.tours.offers.showing.is_none(), "{tab:?}");
        }
        for tour in [
            &crate::tour_catalogue::HISTORY,
            &crate::tour_catalogue::SEARCH,
            &crate::tour_catalogue::PINS,
        ] {
            assert!(
                !app.real_store()
                    .lock_or_recover()
                    .settings
                    .tours
                    .may_offer(tour),
                "{}",
                tour.key()
            );
        }
    }

    /// #366: the key to the card is the keymap's: given another key, F6 does nothing and that
    /// key moves the focus in.
    #[test]
    fn a_remapped_card_key_reaches_the_card_and_f6_does_not() {
        use crate::keymap::tests::{chord_press, remap_settings};
        let (ctx, mut app) = new_install();
        add_test_tour(&SECRETS);
        app.tab = Tab::Secrets;
        let mut st = app.store.lock_or_recover().settings.clone();
        remap_settings(&mut st, &[("tour.card", "Mod+Alt+J")]);
        app.store.lock_or_recover().settings = st;
        frames(&ctx, &mut app, 3);
        frame(&ctx, &mut app, vec![key(egui::Key::F6)]);
        let (_, focused) = frame(&ctx, &mut app, Vec::new());
        assert_ne!(
            focused.as_deref(),
            Some("Start tour"),
            "F6 does nothing now"
        );
        let (k, mods) = chord_press("Mod+Alt+J");
        frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: mods,
            }],
        );
        let (_, focused) = frame(&ctx, &mut app, Vec::new());
        assert_eq!(focused.as_deref(), Some("Start tour"));
    }
}
