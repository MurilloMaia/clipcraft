//! Settings → AI tools → "Connect an AI tool" (#370): a gallery of AI apps, each with its own
//! steps. "On this computer" holds the apps ClipCraft found by looking for their usual paths
//! (`ai_apps_detect.rs`), "Other apps" the rest. A card opens a dialog with the app's exact
//! steps; for a CLI that has its own add command a button runs it after a confirmation that
//! shows the full program path and each argument (`ai_apps_run.rs`). ClipCraft never edits
//! another program's settings file.
//!
//! The page and its dialog share the state in [`State`]. A `--screenshot` run never probes the
//! machine, never starts a program and never opens a link: it uses sample results (docs/dev/
//! testing.md, `CLIPCRAFT_AI_GALLERY`).

use crate::ai_apps::{self, App, BlockKind, Format, Kind as AppKind, Note, Os, Restart};
use crate::ai_apps_detect::{self as detect, Detection, Env, Found, Primary, ProgramFound};
use crate::ai_apps_run::{self as run, End, Finished, Running};
use crate::ai_tools_ui::{card_title, cli_path, code_block, plain};
use crate::app::ShelfApp;
use crate::i18n::{t, tf, tn};
use crate::settings_ui::{group, note};
use crate::sync::LockExt;
use crate::theme as th;
use crate::widgets::{self as w, AppCard, Kind, StatusKind};
use eframe::egui::{self, Id, Key};
use std::path::PathBuf;

/// The path a `--screenshot` run shows for `clipcraft-cli`, so a picture is the same on every
/// machine and never shows a home folder.
const SAMPLE_CLI: &str = "/Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli";

/// What a `--screenshot` run found on the "computer".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sample {
    Found,
    None,
}

/// Which view of the dialog is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum View {
    Steps,
    Confirm,
}

/// Where the keyboard focus goes next, once the button it names is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Want {
    Nothing,
    /// The first button of the steps: the primary action, else the first Copy.
    First,
    Done,
    Retry,
}

/// How the app's own link went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LinkSent {
    Opened,
    Refused,
}

/// An open dialog.
pub(crate) struct Open {
    id: &'static str,
    view: View,
    run: Option<Running>,
    result: Option<Finished>,
    link: Option<LinkSent>,
    want: Want,
    /// The program and arguments the confirmation shows, fixed when it opens: what Run starts
    /// is exactly this, never a value worked out again later.
    planned: Option<(PathBuf, Vec<String>)>,
}

impl Open {
    fn new(id: &'static str) -> Open {
        Open {
            id,
            view: View::Steps,
            run: None,
            result: None,
            link: None,
            want: Want::First,
            planned: None,
        }
    }
}

/// What the confirmation shows and Run starts: the program that was found and the entry's
/// arguments. None when the app's command is not one ClipCraft runs here.
fn plan(m: &Model) -> Option<(PathBuf, Vec<String>)> {
    let Primary::Run(program) = &m.primary else {
        return None;
    };
    let cmd = m.app.command.as_ref().filter(|c| c.automatic)?;
    Some((program.clone(), ai_apps::args(cmd, &m.cli)))
}

#[derive(Default)]
pub(crate) struct State {
    detected: Option<Vec<(&'static str, Detection)>>,
    /// The frame the page was last drawn in: a gap means it was left, and is looked at again.
    drawn_at: u64,
    /// The card that is the grid's one Tab stop (its place in reading order).
    stop: usize,
    /// Cards per row the grid was last drawn with (1 when the page is narrow, else 2).
    columns: usize,
    /// A card to give the keyboard focus, and one to scroll into view.
    focus_card: Option<&'static str>,
    scroll_card: Option<&'static str>,
    /// How many apps the last "Check again" found, said once.
    checked: Option<usize>,
    pub(crate) sample: Option<Sample>,
    pub(crate) open: Option<Open>,
}

// ------------------------------------------------------------------------------ pure helpers

/// The grid's arrow keys: where the focus goes from card `at` of `sections`' cards (the number
/// of cards in each section, which start a new row each), `columns` to a row, in reading order. Left and Right walk
/// the order across rows and sections; Up and Down keep the column, or take the row's last card
/// when it has none there; Home and End are the first and last. It stops at the ends.
pub(crate) fn step(sections: &[usize], columns: usize, at: usize, key: Key) -> usize {
    let columns = columns.max(1);
    let total: usize = sections.iter().sum();
    if total == 0 {
        return 0;
    }
    let last = total - 1;
    let at = at.min(last);
    let mut places = Vec::with_capacity(total);
    let mut row0 = 0;
    for n in sections {
        places.extend((0..*n).map(|i| (row0 + i / columns, i % columns)));
        row0 += n.div_ceil(columns);
    }
    let (row, col) = places[at];
    let in_row = |r: usize| -> Option<usize> {
        let same = (0..total).find(|i| places[*i] == (r, col));
        same.or_else(|| (0..total).rev().find(|i| places[*i].0 == r))
    };
    match key {
        Key::ArrowLeft => at.saturating_sub(1),
        Key::ArrowRight => (at + 1).min(last),
        Key::Home => 0,
        Key::End => last,
        Key::ArrowDown => in_row(row + 1).unwrap_or(at),
        Key::ArrowUp => row.checked_sub(1).and_then(in_row).unwrap_or(at),
        _ => at,
    }
}

fn display_name(app: &App) -> String {
    if app.is_other() {
        t("Another app").to_string()
    } else {
        app.name.to_string()
    }
}

fn kind_label(app: &App) -> String {
    match app.kind {
        AppKind::Terminal => t("Terminal app"),
        AppKind::Desktop => t("Desktop app"),
        AppKind::Editor => t("Code editor"),
        AppKind::Extension => t("Editor extension"),
        AppKind::Any => t("Any app with MCP"),
    }
    .to_string()
}

fn former_label(app: &App) -> Option<String> {
    app.former.map(|f| tf("(formerly {})", &[&f]))
}

fn note_text(n: Note, os: Os) -> String {
    match n {
        Note::CodexShared => {
            t("The ChatGPT desktop app and the Codex editor extension use the same settings.")
                .to_string()
        }
        Note::CopilotShared => t("VS Code and Copilot CLI share this file.").to_string(),
        Note::DevinOlder => {
            let file = if os.is_windows() {
                "%USERPROFILE%\\.codeium\\windsurf\\mcp_config.json"
            } else {
                "~/.codeium/windsurf/mcp_config.json"
            };
            tf("An older Windsurf reads this file instead: {}", &[&file])
        }
        Note::ClineCli => t(
            "The command sets up Cline in the terminal. For the editor extension, use the block below.",
        )
        .to_string(),
        Note::OpenCodeTwo => t("With OpenCode 2 you can run this instead:").to_string(),
        Note::LmStudioVersion => t("Needs LM Studio 0.3.17 or later.").to_string(),
    }
}

/// The detections a `--screenshot` run shows: the same on every machine.
fn sample_detection(sample: Sample) -> Vec<(&'static str, Detection)> {
    ai_apps::CATALOGUE
        .iter()
        .map(|a| {
            let at = |p: &str| Found {
                path: PathBuf::from(p),
                weak: false,
            };
            let det = match (sample, a.id) {
                (Sample::Found, "claude-code") => Detection {
                    found: Some(at("/Users/me/.local/bin/claude")),
                    program: Some(ProgramFound {
                        path: PathBuf::from("/Users/me/.local/bin/claude"),
                        runnable: true,
                    }),
                },
                (Sample::Found, "cursor") => Detection {
                    found: Some(at("/Applications/Grok Build.app")),
                    program: None,
                },
                (Sample::Found, "zed") => Detection {
                    found: Some(at("/Applications/Zed.app")),
                    program: None,
                },
                _ => Detection::default(),
            };
            (a.id, det)
        })
        .collect()
}

/// The sample result a `--screenshot` run shows for a finished command.
fn sample_result(ok: bool) -> Finished {
    if ok {
        Finished {
            end: End::Ok,
            said: "Added stdio MCP server clipcraft with command: clipcraft-cli mcp to user config"
                .into(),
            cut: false,
        }
    } else {
        Finished {
            end: End::Code(Some(1)),
            said: "MCP server clipcraft already exists in user config".into(),
            cut: false,
        }
    }
}

/// Everything the dialog needs to know about the app it is open on.
struct Model {
    app: &'static App,
    name: String,
    det: Detection,
    primary: Primary,
    cli: String,
    cli_ok: bool,
    os: Os,
    paired: Option<String>,
    practising: bool,
}

/// What the person asked for in the dialog this frame.
enum Act {
    Close,
    Copy(String),
    AskRun,
    Back,
    Run,
    Stop,
    Again,
    OpenLink(String),
}

/// Give a button the focus if it is the one named.
fn take(resp: &egui::Response, want: &mut Want, me: Want) {
    if *want == me {
        resp.request_focus();
        *want = Want::Nothing;
    }
}

/// A line of text above a code block, named for a screen reader by its words.
fn caption(ui: &mut egui::Ui, text: &str) {
    plain(ui, text);
}

/// A block to copy, with its caption above and its Copy button below.
fn copy_block(
    ui: &mut egui::Ui,
    m: &Model,
    caption_text: &str,
    text: &str,
    button: &str,
    want: &mut Want,
    acts: &mut Vec<Act>,
) {
    caption(ui, caption_text);
    code_block(ui, text);
    let copy = w::name_control(
        w::button(ui, Kind::Secondary, button),
        Some(&tf("{}: {}", &[&t(button), &m.name])),
    );
    take(&copy, want, Want::First);
    if copy.clicked() {
        acts.push(Act::Copy(text.to_string()));
    }
}

/// The format's own name, the same in every language.
fn format_name(format: Format) -> &'static str {
    match format {
        Format::Json => "JSON",
        Format::Toml => "TOML",
        Format::Yaml => "YAML",
    }
}

fn copy_label(format: Format) -> String {
    match format {
        Format::Json => t("Copy JSON").to_string(),
        Format::Toml | Format::Yaml => tf("Copy {}", &[&format_name(format)]),
    }
}

impl ShelfApp {
    /// Is this a `--screenshot` run (sample results, nothing real is touched)?
    fn ai_apps_sampled(&self) -> Option<Sample> {
        self.screenshot
            .as_ref()
            .map(|_| self.settings.ai_apps.sample.unwrap_or(Sample::Found))
    }

    /// This computer's path to `clipcraft-cli`, the line that takes it out of an AppImage, and
    /// whether the file is there.
    fn ai_apps_cli(&self) -> (String, Option<String>, bool) {
        if self.ai_apps_sampled().is_some() {
            return (SAMPLE_CLI.to_string(), None, true);
        }
        let (cli, extract) = cli_path();
        // An AppImage's program exists only after it was taken out, which the page explains.
        let ok = extract.is_some() || std::path::Path::new(&cli).is_file();
        (cli, extract, ok)
    }

    /// Look for the apps again when the page was left since it was last looked at, or when
    /// asked to. Only whether a path exists is asked; nothing is started.
    fn ai_apps_detect(&mut self, ctx: &egui::Context, force: bool) {
        let frame = ctx.cumulative_pass_nr();
        let sampled = self.ai_apps_sampled();
        let st = &mut self.settings.ai_apps;
        let left = st.drawn_at + 2 < frame;
        st.drawn_at = frame;
        if st.detected.is_some() && !left && !force {
            return;
        }
        st.detected = Some(match sampled {
            Some(sample) => sample_detection(sample),
            None => detect::detect_all(&Env::real()),
        });
    }

    fn ai_apps_detection(&self, id: &str) -> Detection {
        self.settings
            .ai_apps
            .detected
            .as_ref()
            .and_then(|d| d.iter().find(|(i, _)| *i == id).map(|(_, d)| d.clone()))
            .unwrap_or_default()
    }

    /// The gallery of "Connect an AI tool". `clients`: the names the paired tools gave.
    pub(crate) fn ai_gallery(&mut self, ui: &mut egui::Ui, enabled: bool, clients: &[String]) {
        let ctx = ui.ctx().clone();
        self.ai_apps_detect(&ctx, false);
        let (cli, extract, cli_ok) = self.ai_apps_cli();
        let top = ui.cursor().top();
        group(ui, "Connect an AI tool");
        note(
            ui,
            "Pick your app to see how to add ClipCraft to it. No folders or other settings are needed. The first time the app connects, it appears below and you approve it here.",
        );
        crate::settings_ui::anchor_since(ui, crate::tours::SettingKey::AiConnect, top);
        if !enabled {
            ui.add_space(4.0);
            w::status(
                ui,
                StatusKind::Info,
                t(
                    "AI tools are off. You can set an app up now; it can connect only after you turn on “Allow AI tools”.",
                ),
            );
        }
        if let Some(extract) = extract {
            ui.add_space(4.0);
            plain(
                ui,
                &tf(
                    "This copy of ClipCraft is an AppImage. First take the program out of it, in a terminal: {}",
                    &[&extract],
                ),
            );
        }
        if !cli_ok {
            ui.add_space(4.0);
            w::status(
                ui,
                StatusKind::Danger,
                &tf(
                    "clipcraft-cli was not found at {}. Install ClipCraft again, then come back here.",
                    &[&cli],
                ),
            );
        }
        ui.add_space(4.0);

        let (here, other): (Vec<&App>, Vec<&App>) = ai_apps::sorted()
            .into_iter()
            .partition(|a| !a.is_other() && self.ai_apps_detection(a.id).found.is_some());
        let paired = |a: &App| ai_apps::paired_as(a, clients.iter().map(String::as_str)).is_some();

        // On this computer.
        let mut check_again = false;
        ui.horizontal(|ui| {
            let button_w = w::button_width(ui, "Check again") + 8.0;
            ui.allocate_ui_with_layout(
                egui::vec2((ui.available_width() - button_w).max(80.0), 24.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    w::section_header(ui, "On this computer");
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                check_again = w::text_button(ui, "Check again", None).clicked();
            });
        });
        note(
            ui,
            "ClipCraft only checks whether each app's usual folder or program is there. It does not start the apps or read their files.",
        );
        ui.add_space(4.0);
        if here.is_empty() {
            plain(
                ui,
                t(
                    "None of these apps was found in the usual places. If you use one, pick it under “Other apps”.",
                ),
            );
        }
        let layout = [here.len(), other.len()];
        let mut cards: Vec<(&'static str, egui::Response)> = Vec::new();
        self.ai_apps_grid(ui, &here, &paired, &mut cards);
        ui.add_space(8.0);
        w::section_header(ui, "Other apps");
        ui.add_space(4.0);
        self.ai_apps_grid(ui, &other, &paired, &mut cards);

        self.ai_apps_keys(&ctx, &layout, &cards);
        if check_again {
            self.ai_apps_detect(&ctx, true);
            let n = self.settings.ai_apps.detected.as_ref().map_or(0, |d| {
                d.iter()
                    .filter(|(id, d)| *id != ai_apps::OTHER && d.found.is_some())
                    .count()
            });
            self.settings.ai_apps.checked = Some(n);
        }
        if let Some(n) = self.settings.ai_apps.checked.take() {
            w::announce(
                &ctx,
                tn(
                    n,
                    "{} app found on this computer",
                    "{} apps found on this computer",
                ),
            );
        }
    }

    /// Two columns of cards; each one's place in reading order is the number of cards drawn
    /// before it, in this section and the one above.
    fn ai_apps_grid(
        &mut self,
        ui: &mut egui::Ui,
        apps: &[&App],
        paired: &dyn Fn(&App) -> bool,
        cards: &mut Vec<(&'static str, egui::Response)>,
    ) {
        let gap = 8.0;
        let one_column = ui.available_width() < 440.0;
        let width = if one_column {
            ui.available_width()
        } else {
            (ui.available_width() - gap) / 2.0
        };
        let per_row = if one_column { 1 } else { 2 };
        self.settings.ai_apps.columns = per_row;
        for chunk in apps.chunks(per_row) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for app in chunk {
                    let index = cards.len();
                    let det = self.ai_apps_detection(app.id);
                    let name = display_name(app);
                    let former = former_label(app);
                    let kind = kind_label(app);
                    let resp = w::app_card(
                        ui,
                        &AppCard {
                            id: Id::unique(("ai-app-card", app.id)),
                            name: &name,
                            former: former.as_deref(),
                            kind: &kind,
                            icon: app.icon,
                            found: det.found.is_some(),
                            paired: paired(app),
                            tab_stop: index == self.settings.ai_apps.stop,
                            width,
                        },
                    );
                    let st = &mut self.settings.ai_apps;
                    if st.focus_card == Some(app.id) {
                        resp.request_focus();
                        st.focus_card = None;
                        st.stop = index;
                    }
                    if st.scroll_card == Some(app.id) {
                        resp.scroll_to_me(None);
                        st.scroll_card = None;
                    }
                    if resp.clicked() {
                        st.stop = index;
                        st.open = Some(Open::new(app.id));
                    }
                    cards.push((app.id, resp));
                }
            });
            ui.add_space(gap);
        }
    }

    /// The arrows, Home and End move between the cards (one Tab stop for the grid, as a list
    /// of options has); the card that has the focus keeps them for itself.
    fn ai_apps_keys(
        &mut self,
        ctx: &egui::Context,
        layout: &[usize],
        cards: &[(&'static str, egui::Response)],
    ) {
        let Some(at) = cards.iter().position(|(_, r)| r.has_focus()) else {
            return;
        };
        ctx.memory_mut(|m| {
            m.set_focus_lock_filter(
                cards[at].1.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        let to = [
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
            Key::Home,
            Key::End,
        ]
        .into_iter()
        // ast-grep-ignore: no-raw-key (the gallery's own arrows, one tab stop for the grid)
        .find(|k| ctx.input(|i| i.key_pressed(*k)))
        .map(|k| step(layout, self.settings.ai_apps.columns, at, k));
        if let Some(to) = to.filter(|to| *to != at) {
            let st = &mut self.settings.ai_apps;
            st.stop = to;
            st.scroll_card = Some(cards[to].0);
            ctx.memory_mut(|m| m.request_focus(cards[to].1.id));
        }
    }

    /// A `--screenshot` hook (`CLIPCRAFT_AI_GALLERY`): `found`, `none`, or a dialog opened at
    /// a view: `steps:<id>`, `confirm:<id>`, `ok:<id>` (a command finished), `error:<id>`,
    /// `sent:<id>` (the app's link was opened).
    pub(crate) fn ai_apps_hook(&mut self, value: &str) {
        let value = value.trim();
        let st = &mut self.settings.ai_apps;
        let (what, id) = value.split_once(':').unwrap_or((value, ""));
        st.sample = Some(if what == "none" {
            Sample::None
        } else {
            Sample::Found
        });
        let Some(app) = ai_apps::by_id(id) else {
            return;
        };
        let mut open = Open::new(app.id);
        match what {
            "confirm" => open.view = View::Confirm,
            "ok" => open.result = Some(sample_result(true)),
            "error" => open.result = Some(sample_result(false)),
            "sent" => open.link = Some(LinkSent::Opened),
            _ => {}
        }
        open.want = Want::Nothing;
        st.open = Some(open);
        st.detected = None;
    }

    /// The dialog of the app that was picked: its steps, and the confirmation before a command
    /// is run.
    pub(crate) fn ai_apps_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut open) = self.settings.ai_apps.open.take() else {
            return;
        };
        let Some(app) = ai_apps::by_id(open.id) else {
            return;
        };
        self.ai_apps_detect(ctx, false);
        let det = self.ai_apps_detection(app.id);
        let (cli, _, cli_ok) = self.ai_apps_cli();
        let clients: Vec<String> = self
            .store
            .lock_or_recover()
            .settings
            .ai_tools
            .clients
            .iter()
            .map(|c| c.name.clone())
            .collect();
        let m = Model {
            app,
            name: display_name(app),
            primary: detect::primary(app, &det),
            det,
            cli,
            cli_ok,
            os: Os::current(),
            paired: ai_apps::paired_as(app, clients.iter().map(String::as_str)).map(str::to_string),
            practising: self.practising(),
        };
        if let Some(fin) = open.run.as_ref().and_then(Running::poll) {
            open.run = None;
            open.want = if fin.end == End::Ok {
                Want::Done
            } else {
                Want::Retry
            };
            w::announce(ctx, result_line(&m, &fin));
            open.result = Some(fin);
        }
        if open.run.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if open.view == View::Confirm && open.planned.is_none() {
            open.planned = plan(&m);
            // Nothing ClipCraft would run here: there is no question to ask.
            if open.planned.is_none() {
                open.view = View::Steps;
            }
        }

        let modal_id = Id::unique(("ai-apps-dialog", open.view as u8));
        let mut acts: Vec<Act> = Vec::new();
        let max_h = (ctx.content_rect().height() - 48.0 - 140.0).max(120.0);
        let running = open.run.is_some();
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(th::tok::DIALOG_W_FORM + 40.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            match open.view {
                View::Steps => {
                    th::dialog_title(ui, &tf("Add ClipCraft to {}", &[&m.name]));
                    egui::ScrollArea::vertical()
                        .max_height(max_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width() - th::SCROLL_HANDLE_ROOM);
                            steps_view(ui, &m, &mut open, &mut acts);
                        });
                    ui.add_space(4.0);
                    let (label, want) = if open.result.as_ref().is_some_and(|f| f.end == End::Ok) {
                        ("Done", Want::Done)
                    } else {
                        ("Close", Want::Nothing)
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let b = w::name_control(w::button(ui, Kind::Secondary, label), None);
                        take(&b, &mut open.want, want);
                        if b.clicked() {
                            acts.push(Act::Close);
                        }
                    });
                }
                View::Confirm => confirm_view(ui, &m, open.planned.as_ref(), modal_id, &mut acts),
            }
        });
        if resp.should_close() && !running {
            acts.push(if open.view == View::Confirm {
                Act::Back
            } else {
                Act::Close
            });
        }

        let mut keep = true;
        for act in acts {
            match act {
                Act::Close => {
                    keep = false;
                    if let Some(r) = open.run.take() {
                        r.stop();
                    }
                    self.settings.ai_apps.focus_card = Some(app.id);
                }
                Act::Copy(text) => {
                    // A practice tour never writes the real clipboard.
                    if !m.practising {
                        ctx.copy_text(text);
                        self.toasts.success(ctx, t("Copied"));
                    }
                }
                Act::AskRun => {
                    open.view = View::Confirm;
                    open.planned = plan(&m);
                }
                Act::Back => {
                    crate::views::forget_focus(ctx, modal_id);
                    open.view = View::Steps;
                    open.planned = None;
                    open.want = Want::First;
                }
                Act::Run => {
                    crate::views::forget_focus(ctx, modal_id);
                    open.view = View::Steps;
                    self.ai_apps_start(ctx, &mut open, &m);
                }
                Act::Stop => {
                    if let Some(r) = &open.run {
                        r.stop();
                    }
                }
                Act::Again => {
                    open.result = None;
                    open.link = None;
                    open.want = Want::First;
                }
                Act::OpenLink(url) => {
                    let ok = !m.practising
                        && self.ai_apps_sampled().is_none()
                        && detect::is_app_link(&url, app)
                        && crate::platform::open_app_link(&url);
                    // A picture of the dialog shows what a successful click leaves.
                    let sent = if ok || self.ai_apps_sampled().is_some() {
                        LinkSent::Opened
                    } else {
                        LinkSent::Refused
                    };
                    w::announce(ctx, link_line(&m, sent));
                    open.link = Some(sent);
                }
            }
        }
        if keep {
            self.settings.ai_apps.open = Some(open);
        } else {
            crate::views::forget_focus(ctx, modal_id);
        }
    }

    /// Start the confirmed command: exactly the program and arguments the confirmation showed.
    /// Never in a practice tour or a `--screenshot` run.
    fn ai_apps_start(&mut self, ctx: &egui::Context, open: &mut Open, m: &Model) {
        let Some((program, args)) = open.planned.take() else {
            return;
        };
        let Some(cmd) = m.app.command.as_ref().filter(|c| c.automatic) else {
            return;
        };
        if self.practising() || self.ai_apps_sampled().is_some() || !m.cli_ok {
            return;
        }
        let env = Env::real();
        let ctx = ctx.clone();
        open.result = None;
        open.link = None;
        w::announce(&ctx, tf("Running {}…", &[&cmd.program]));
        open.run = Some(Running::start(
            run::Spec {
                program,
                args,
                path: env.child_path(),
                home: env.home.clone(),
                limit: run::LIMIT,
            },
            move || ctx.request_repaint(),
        ));
    }
}

/// What a finished command says, in one line (also announced).
fn result_line(m: &Model, fin: &Finished) -> String {
    let program = m
        .app
        .command
        .as_ref()
        .map_or(m.name.as_str(), |c| c.program);
    match &fin.end {
        End::Ok => tf("{} finished without an error.", &[&program]),
        End::Code(Some(code)) => tf("{} ended with an error (code {}).", &[&program, code]),
        End::Code(None) => tf("{} ended with an error (code {}).", &[&program, &"-"]),
        End::NotStarted(why) => tf("{} could not be started: {}", &[&program, why]),
        End::Timeout(secs) => tf(
            "{} did not finish in {} seconds, so ClipCraft stopped it.",
            &[&program, secs],
        ),
        End::Stopped => tf("You stopped {}.", &[&program]),
    }
}

fn link_line(m: &Model, sent: LinkSent) -> String {
    match sent {
        LinkSent::Opened => tf(
            "Sent to {}. Finish there: it asks you to confirm.",
            &[&m.name],
        ),
        LinkSent::Refused => tf("The link could not be opened. Is {} installed?", &[&m.name]),
    }
}

/// The steps: what was found, the primary way, and the manual way under it.
fn steps_view(ui: &mut egui::Ui, m: &Model, open: &mut Open, acts: &mut Vec<Act>) {
    let app = m.app;
    // One status line: found, or not.
    if !app.is_other() {
        match &m.det.found {
            Some(f) => {
                w::status(
                    ui,
                    StatusKind::Success,
                    &tf("Found: {}", &[&f.path.display()]),
                );
            }
            None => {
                w::status(
                    ui,
                    StatusKind::Info,
                    &tf(
                        "{} was not found in the usual places. The steps still work if it is installed somewhere else.",
                        &[&m.name],
                    ),
                );
            }
        }
    }
    if let Some(client) = &m.paired {
        w::status(
            ui,
            StatusKind::Info,
            &tf(
                "Already paired as “{}”. You need these steps again only if you moved ClipCraft or removed it from {}.",
                &[client, &m.name],
            ),
        );
    }
    if !m.cli_ok {
        w::status(
            ui,
            StatusKind::Danger,
            &tf(
                "clipcraft-cli was not found at {}. Install ClipCraft again, then come back here.",
                &[&m.cli],
            ),
        );
    }
    let has_primary = primary_section(ui, m, open, acts);
    if has_primary {
        ui.add_space(4.0);
        card_title(ui, t("Or do it yourself"));
    }
    manual_section(ui, m, open, acts);
    for n in app
        .notes
        .iter()
        .filter(|n| !matches!(n, Note::ClineCli | Note::OpenCodeTwo))
    {
        plain(ui, &note_text(*n, m.os));
    }
    let first = if app.is_other() {
        t("The first time the app connects, ClipCraft asks you before it shares anything. You answer under “Waiting for your answer” on this page.").to_string()
    } else {
        tf(
            "The first time {} connects, ClipCraft asks you before it shares anything. You answer under “Waiting for your answer” on this page.",
            &[&m.name],
        )
    };
    w::status(ui, StatusKind::Info, &first);
}

/// The one primary action, or what stands in its place. True when something is shown under a
/// heading, so the manual way is headed "Or do it yourself".
fn primary_section(ui: &mut egui::Ui, m: &Model, open: &mut Open, acts: &mut Vec<Act>) -> bool {
    let app = m.app;
    // A command that ran, or is running, replaces its button.
    if let Some(r) = open.run.as_ref() {
        let _ = r;
        card_title(ui, t("Set up automatically"));
        let program = app.command.as_ref().map_or("", |c| c.program);
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new());
            plain(ui, &tf("Running {}…", &[&program]));
        });
        let stop = w::button(ui, Kind::Secondary, "Stop");
        if stop.clicked() {
            acts.push(Act::Stop);
        }
        return true;
    }
    if let Some(fin) = open.result.clone() {
        card_title(ui, t("Set up automatically"));
        result_view(ui, m, &fin, open, acts);
        return true;
    }
    let practice_note = |ui: &mut egui::Ui| plain(ui, t("Not offered in a practice tour."));
    match &m.primary {
        Primary::Run(_) => {
            card_title(ui, t("Set up automatically"));
            plain(
                ui,
                &tf(
                    "ClipCraft can run {}'s own command for you. You see the exact command before anything runs.",
                    &[&m.name],
                ),
            );
            if m.practising {
                practice_note(ui);
            } else {
                ui.add_enabled_ui(m.cli_ok, |ui| {
                    let b = w::name_control(
                        w::button(ui, Kind::Primary, "Set up automatically…"),
                        Some(&tf("Set up automatically: {}", &[&m.name])),
                    );
                    take(&b, &mut open.want, Want::First);
                    if b.clicked() {
                        acts.push(Act::AskRun);
                    }
                });
            }
            true
        }
        Primary::Open => {
            let Some(kind) = app.link else { return false };
            let url = ai_apps::link_url(kind, &m.cli);
            card_title(ui, &tf("Open in {}", &[&m.name]));
            plain(
                ui,
                &tf(
                    "This opens {} with ClipCraft's details filled in. You confirm there.",
                    &[&m.name],
                ),
            );
            if m.practising {
                practice_note(ui);
            } else {
                ui.add_enabled_ui(m.cli_ok, |ui| {
                    let b = w::button(ui, Kind::Primary, &tf("Open in {}", &[&m.name]));
                    take(&b, &mut open.want, Want::First);
                    if b.clicked() {
                        acts.push(Act::OpenLink(url.clone()));
                    }
                });
            }
            if let Some(sent) = open.link {
                w::status(
                    ui,
                    if sent == LinkSent::Opened {
                        StatusKind::Info
                    } else {
                        StatusKind::Danger
                    },
                    &link_line(m, sent),
                );
            }
            caption(ui, t("The link it opens:"));
            code_block(ui, &url);
            true
        }
        Primary::Missing(program) => {
            card_title(ui, t("Set up automatically"));
            plain(
                ui,
                &tf(
                    "Not offered here: {} was not found on this computer.",
                    &[program],
                ),
            );
            true
        }
        Primary::Script(program) => {
            card_title(ui, t("Set up automatically"));
            plain(
                ui,
                &tf(
                    "Not offered here: on this computer {} is a script file, which ClipCraft does not run.",
                    &[program],
                ),
            );
            true
        }
        Primary::Nothing => false,
    }
}

/// The end of a command: what happened, what it said, and what to do next.
fn result_view(ui: &mut egui::Ui, m: &Model, fin: &Finished, open: &mut Open, acts: &mut Vec<Act>) {
    let line = result_line(m, fin);
    if fin.end == End::Ok {
        w::status(ui, StatusKind::Success, &line);
    } else {
        w::status(ui, StatusKind::Danger, &line);
    }
    caption(ui, t("What it said:"));
    if fin.said.is_empty() {
        plain(ui, t("It printed nothing."));
    } else {
        code_block(ui, &fin.said);
        if fin.cut {
            plain(ui, t("… (the rest was left out)"));
        }
    }
    if fin.end == End::Ok {
        plain(
            ui,
            &tf(
                "Now open {}. The first time it connects, you answer under “Waiting for your answer” on this page.",
                &[&m.name],
            ),
        );
        return;
    }
    plain(
        ui,
        t(
            "ClipCraft changed nothing. You can try again, or run the command yourself in a terminal.",
        ),
    );
    ui.horizontal(|ui| {
        let again = w::button(ui, Kind::Secondary, "Try again");
        take(&again, &mut open.want, Want::Retry);
        if again.clicked() {
            acts.push(Act::Again);
        }
        if let Some(cmd) = &m.app.command
            && let Some(text) = ai_apps::command_line(cmd, &m.cli, m.os)
        {
            let copy = w::name_control(
                w::button(ui, Kind::Secondary, "Copy command"),
                Some(&tf("{}: {}", &[&t("Copy command"), &m.name])),
            );
            if copy.clicked() {
                acts.push(Act::Copy(text));
            }
        }
    });
}

/// The ways to do it by hand: the line for a terminal, and the block for the app's settings file.
fn manual_section(ui: &mut egui::Ui, m: &Model, open: &mut Open, acts: &mut Vec<Act>) {
    let app = m.app;
    let line = app
        .command
        .as_ref()
        .and_then(|c| ai_apps::command_line(c, &m.cli, m.os));
    // OpenCode's command comes after the block (it depends on the program's version).
    let command_last = app.command.as_ref().is_some_and(|c| !c.automatic) && app.block.is_some();
    let show_command = |ui: &mut egui::Ui, open: &mut Open, acts: &mut Vec<Act>| {
        if let Some(line) = &line {
            copy_block(
                ui,
                m,
                t("Run this once in a terminal:"),
                line,
                "Copy command",
                &mut open.want,
                acts,
            );
        }
    };
    if !command_last {
        show_command(ui, open, acts);
    }
    if app.notes.contains(&Note::ClineCli) {
        plain(ui, &note_text(Note::ClineCli, m.os));
    }
    if let Some(block) = &app.block {
        let text = ai_apps::block_text(block.kind, &m.cli);
        if app.is_other() {
            plain(
                ui,
                t(
                    "Any app that can start a local MCP server works. Give it this program and this one argument.",
                ),
            );
            caption(ui, t("Program"));
            code_block(ui, &m.cli);
            caption(ui, t("Argument"));
            code_block(ui, "mcp");
            caption(ui, t("Add this to the app's settings file:"));
        } else {
            caption(ui, &tf("Add this to {}'s settings file:", &[&m.name]));
        }
        code_block(ui, &text);
        let copy = w::name_control(
            w::button(ui, Kind::Secondary, &copy_label(block.kind.format())),
            Some(&tf("{}: {}", &[&copy_label(block.kind.format()), &m.name])),
        );
        take(&copy, &mut open.want, Want::First);
        if copy.clicked() {
            acts.push(Act::Copy(text));
        }
        if block.kind != BlockKind::OpenCode || block.file(m.os).is_some() {
            plain(
                ui,
                &tf(
                    "If the file already has “{}”, add only the “clipcraft” part inside it.",
                    &[&block.kind.key()],
                ),
            );
        }
        match (block.file(m.os), block.opens_in) {
            (file, opens) if file.is_some() || opens.is_some() => {
                if let Some(file) = file {
                    ui.horizontal_wrapped(|ui| {
                        plain(ui, t("File"));
                        code_block(ui, file);
                    });
                    let copy = w::name_control(
                        w::button(ui, Kind::Secondary, "Copy path"),
                        Some(&tf("{}: {}", &[&t("Copy path"), &m.name])),
                    );
                    if copy.clicked() {
                        acts.push(Act::Copy(file.to_string()));
                    }
                } else if opens.is_some() {
                    plain(ui, &tf("{} opens this file for you.", &[&m.name]));
                }
                if let Some(opens) = opens {
                    ui.horizontal_wrapped(|ui| {
                        plain(ui, t("In the app"));
                        code_block(ui, opens);
                    });
                }
            }
            _ => {}
        }
        if !app.is_other() {
            plain(
                ui,
                &match block.restart {
                    Restart::Restart => tf("Then restart {} if it is open.", &[&m.name]),
                    Restart::Quit => tf("Then quit {} completely and open it again.", &[&m.name]),
                },
            );
        }
        plain(
            ui,
            t("ClipCraft does not change other apps' files, so this step is yours."),
        );
    }
    if command_last {
        plain(ui, &note_text(Note::OpenCodeTwo, m.os));
        show_command(ui, open, acts);
    }
}

/// The second view: the exact program and arguments, one per line, and Run.
fn confirm_view(
    ui: &mut egui::Ui,
    m: &Model,
    planned: Option<&(PathBuf, Vec<String>)>,
    modal_id: Id,
    acts: &mut Vec<Act>,
) {
    th::dialog_title(ui, t("Run this command?"));
    crate::settings_ui::dialog_body(
        ui,
        t(
            "ClipCraft will start this program once, with exactly these arguments, and show you what it answers.",
        ),
    );
    let (program, args) = planned.map_or((String::new(), &[][..]), |(p, a)| {
        (p.display().to_string(), a.as_slice())
    });
    caption(ui, t("Program"));
    code_block(ui, &program);
    caption(ui, t("Arguments"));
    let numbered: Vec<String> = args
        .iter()
        .enumerate()
        .map(|(i, a)| format!("{}  {a}", i + 1))
        .collect();
    code_block(ui, &numbered.join("\n"));
    plain(
        ui,
        &tf(
            "This is {}'s own command for adding an MCP server. It changes {}'s settings, not ClipCraft's.",
            &[&m.name, &m.name],
        ),
    );
    let b = w::dialog_buttons(ui, "Cancel", "Run", Kind::Primary, None);
    // Nothing to run (the program is no longer one ClipCraft starts): Run does nothing.
    let can_run = planned.is_some();
    let cancel = th::Hint::hint_action(b.cancel, "dialog.cancel");
    crate::views::focus_once(ui, modal_id, &cancel);
    if cancel.clicked() {
        acts.push(Act::Back);
    }
    if b.confirm.clicked() && can_run {
        acts.push(Act::Run);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_walk_the_cards_in_reading_order_and_stop_at_the_ends() {
        // Three found apps (two rows: 2 + 1), then five others (3 rows: 2 + 2 + 1).
        let s = [3, 5];
        assert_eq!(step(&s, 2, 0, Key::ArrowRight), 1);
        assert_eq!(step(&s, 2, 1, Key::ArrowRight), 2);
        // From the last found app on into the other section.
        assert_eq!(step(&s, 2, 2, Key::ArrowRight), 3);
        assert_eq!(step(&s, 2, 7, Key::ArrowRight), 7);
        assert_eq!(step(&s, 2, 0, Key::ArrowLeft), 0);
        assert_eq!(step(&s, 2, 3, Key::ArrowLeft), 2);
        assert_eq!(step(&s, 2, 4, Key::Home), 0);
        assert_eq!(step(&s, 2, 0, Key::End), 7);
    }

    #[test]
    fn up_and_down_keep_the_column_across_sections() {
        let s = [3, 5];
        // Column 0 down: row 0 -> row 1 (card 2, alone) -> the other section's first row.
        assert_eq!(step(&s, 2, 0, Key::ArrowDown), 2);
        assert_eq!(step(&s, 2, 2, Key::ArrowDown), 3);
        // Column 1 down from the first row: the second row has no card there, so its last.
        assert_eq!(step(&s, 2, 1, Key::ArrowDown), 2);
        // Into the other section's column 1.
        assert_eq!(step(&s, 2, 3, Key::ArrowDown), 5);
        assert_eq!(step(&s, 2, 4, Key::ArrowDown), 6);
        // The last row has one card: every column ends there; and nothing is below it.
        assert_eq!(step(&s, 2, 6, Key::ArrowDown), 7);
        assert_eq!(step(&s, 2, 7, Key::ArrowDown), 7);
        // Up is the way back, and stops at the top.
        assert_eq!(step(&s, 2, 5, Key::ArrowUp), 3);
        assert_eq!(step(&s, 2, 3, Key::ArrowUp), 2);
        assert_eq!(step(&s, 2, 0, Key::ArrowUp), 0);
        assert_eq!(step(&s, 2, 1, Key::ArrowUp), 1);
    }

    /// A narrow page draws one card to a row: Up and Down then move one card, not two.
    #[test]
    fn one_column_moves_one_card_up_and_down() {
        let s = [3, 5];
        assert_eq!(step(&s, 1, 0, Key::ArrowDown), 1);
        assert_eq!(step(&s, 1, 2, Key::ArrowDown), 3);
        assert_eq!(step(&s, 1, 3, Key::ArrowUp), 2);
        assert_eq!(step(&s, 1, 7, Key::ArrowDown), 7);
        // Zero columns is taken as one, not a division by zero.
        assert_eq!(step(&s, 0, 0, Key::ArrowDown), 1);
    }

    #[test]
    fn an_empty_or_single_section_never_panics() {
        assert_eq!(step(&[], 2, 0, Key::ArrowDown), 0);
        assert_eq!(step(&[0, 0], 2, 3, Key::End), 0);
        // Nothing found: the other section alone, from its first row.
        assert_eq!(step(&[0, 3], 2, 0, Key::ArrowDown), 2);
        assert_eq!(step(&[0, 3], 2, 2, Key::ArrowUp), 0);
        assert_eq!(step(&[1], 2, 9, Key::ArrowLeft), 0);
    }

    #[test]
    fn every_app_has_a_name_a_kind_and_a_way_to_say_it_was_renamed() {
        for app in ai_apps::CATALOGUE {
            assert!(!display_name(app).is_empty());
            assert!(!kind_label(app).is_empty());
            assert_eq!(former_label(app).is_some(), app.former.is_some());
        }
    }

    #[test]
    fn the_samples_never_show_a_real_folder() {
        for sample in [Sample::Found, Sample::None] {
            for (_, d) in sample_detection(sample) {
                let shown = d
                    .found
                    .iter()
                    .map(|f| f.path.clone())
                    .chain(d.program.iter().map(|p| p.path.clone()));
                for p in shown {
                    let p = p.display().to_string();
                    assert!(
                        p.starts_with("/Applications/") || p.starts_with("/Users/me/"),
                        "{p}"
                    );
                }
            }
        }
        let found = sample_detection(Sample::Found);
        assert!(
            found
                .iter()
                .any(|(id, d)| *id == "claude-code" && d.program.is_some())
        );
        assert!(
            sample_detection(Sample::None)
                .iter()
                .all(|(_, d)| *d == Detection::default())
        );
    }

    /// The card of an app.
    fn card_id(app: &str) -> Id {
        Id::unique(("ai-app-card", app))
    }

    fn pressed(key: Key) -> egui::RawInput {
        crate::theme::a11y_check::input(vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }])
    }

    /// The grid is one Tab stop (only the card that last had the focus), the arrows, Home and
    /// End move the focus between the cards, and Enter opens the dialog of the focused one.
    #[test]
    fn the_grid_is_one_tab_stop_and_the_arrows_move_the_focus() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = crate::app::tests::test_app(&ctx);
        // The run is a `--screenshot` one: sample results, nothing looked at.
        assert_eq!(app.ai_apps_sampled(), Some(Sample::Found));
        let frame = |inp: egui::RawInput, app: &mut ShelfApp| {
            let mut out = ctx.run_ui(inp, |ui| app.ai_gallery(ui, true, &[]));
            out.textures_delta.clear();
        };
        let focused = |ctx: &egui::Context| ctx.memory(egui::Memory::focused);
        for _ in 0..2 {
            frame(crate::theme::a11y_check::input(vec![]), &mut app);
        }
        // Tab visits one card at most, however many times it is pressed.
        let all: Vec<Id> = ai_apps::CATALOGUE.iter().map(|a| card_id(a.id)).collect();
        let mut cards_reached = std::collections::HashSet::new();
        // (Five presses: the Check again button, the one card, off the end, round again, the card.)
        for _ in 0..5 {
            frame(pressed(Key::Tab), &mut app);
            if let Some(f) = focused(&ctx).filter(|f| all.contains(f)) {
                cards_reached.insert(f);
            }
        }
        assert!(
            cards_reached.len() <= 1,
            "{} cards were Tab stops",
            cards_reached.len()
        );
        // From a card the arrows walk in reading order: Claude Code, Grok Build, Zed are found.
        ctx.memory_mut(|m| m.request_focus(card_id("claude-code")));
        frame(crate::theme::a11y_check::input(vec![]), &mut app);
        let go = |key: Key, app: &mut ShelfApp| {
            frame(pressed(key), app);
            frame(crate::theme::a11y_check::input(vec![]), app);
            focused(&ctx)
        };
        assert_eq!(go(Key::ArrowRight, &mut app), Some(card_id("cursor")));
        // Down from the second column: the next row has one card, its last.
        assert_eq!(go(Key::ArrowDown, &mut app), Some(card_id("zed")));
        // On into "Other apps", the first of them (Claude Desktop).
        assert_eq!(
            go(Key::ArrowDown, &mut app),
            Some(card_id("claude-desktop"))
        );
        assert_eq!(go(Key::ArrowLeft, &mut app), Some(card_id("zed")));
        assert_eq!(go(Key::Home, &mut app), Some(card_id("claude-code")));
        assert_eq!(go(Key::ArrowLeft, &mut app), Some(card_id("claude-code")));
        assert_eq!(go(Key::End, &mut app), Some(card_id(ai_apps::OTHER)));
        // Enter opens the dialog of the focused card.
        frame(pressed(Key::Enter), &mut app);
        let open = app.settings.ai_apps.open.as_ref().map(|o| o.id);
        assert_eq!(open, Some(ai_apps::OTHER));
    }

    /// Every app's dialog draws in every view, Esc closes the steps and returns the focus to the
    /// app's card, and Esc in the confirmation goes back to the steps (it runs nothing).
    #[test]
    fn every_dialog_draws_and_escape_backs_out() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = crate::app::tests::test_app(&ctx);
        let frame = |inp: egui::RawInput, app: &mut ShelfApp| {
            let mut out = ctx.run_ui(inp, |ui| app.ai_apps_dialog(ui.ctx()));
            out.textures_delta.clear();
        };
        let quiet = || crate::theme::a11y_check::input(vec![]);
        for a in ai_apps::CATALOGUE {
            for what in ["steps", "confirm", "ok", "error", "sent"] {
                app.ai_apps_hook(&format!("{what}:{}", a.id));
                frame(quiet(), &mut app);
                frame(quiet(), &mut app);
                assert!(app.settings.ai_apps.open.is_some(), "{what}:{}", a.id);
            }
        }
        app.ai_apps_hook("confirm:claude-code");
        frame(quiet(), &mut app);
        // The confirmation holds the exact program and arguments Run would start.
        let planned = app
            .settings
            .ai_apps
            .open
            .as_ref()
            .and_then(|o| o.planned.clone());
        let (program, args) = planned.expect("a planned command");
        assert_eq!(program, PathBuf::from("/Users/me/.local/bin/claude"));
        assert_eq!(
            args,
            ai_apps::args(
                ai_apps::by_id("claude-code")
                    .and_then(|a| a.command.as_ref())
                    .expect("command"),
                SAMPLE_CLI
            )
        );
        frame(pressed(Key::Escape), &mut app);
        let open = app.settings.ai_apps.open.as_ref().expect("still open");
        assert_eq!((open.id, open.view), ("claude-code", View::Steps));
        assert!(open.run.is_none() && open.result.is_none());
        assert!(open.planned.is_none());
        frame(quiet(), &mut app);
        frame(pressed(Key::Escape), &mut app);
        assert!(app.settings.ai_apps.open.is_none());
        // An app whose program was not found has no question to ask: the steps show instead.
        app.ai_apps_hook("confirm:gemini-cli");
        frame(quiet(), &mut app);
        let open = app.settings.ai_apps.open.as_ref().expect("open");
        assert_eq!((open.view, open.planned.is_none()), (View::Steps, true));
        assert_eq!(app.settings.ai_apps.focus_card, Some("claude-code"));
    }
}
