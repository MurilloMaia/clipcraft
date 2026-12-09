//! Settings → AI tools (MCP) (#314): the switch, the requests waiting for an answer, the paired
//! tools with a grant per scope, and the activity log. The data and its rules are
//! `clipcraft_model::ai_tools`; the file of the log is `ai_activity.rs`. What feeds the queue
//! and answers a tool's calls is `ai_bridge.rs` (#315), through `clipcraft-cli mcp`.

use crate::app::ShelfApp;
use crate::i18n::{t, tf, tn};
use crate::settings_ui::{group, note, row};
use crate::store::{self, now_secs, shown_date};
use crate::sync::LockExt;
use crate::theme::{self as th, Step, Weight, tok};
use crate::widgets::{self as w, Kind, StatusKind};
use clipcraft_bridge::files::{FileMode, FileModeNote, RootRefusal};
use clipcraft_model::ai_tools::{Grant, Limited, PairingRequest, Scope, activity::Entry};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

/// The most activity rows drawn (the newest); the rest is still in the file.
const SHOWN_ACTIVITY: usize = 50;

/// What a grant picker offers. A time-limited grant starts when it is picked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    Always,
    Never,
    For(Limited),
}

impl Choice {
    fn grant(self, now: u64) -> Grant {
        match self {
            Choice::Always => Grant::Always,
            Choice::Never => Grant::Never,
            Choice::For(length) => Grant::Until(now.saturating_add(length.secs())),
        }
    }
}

/// What the person is choosing for a request that waits, before approving it.
pub(crate) type Draft = Vec<(Scope, Choice)>;

/// What a request's picker starts on for a scope it asked for. Only the low-risk scopes start
/// open (for an hour); the history, snippet writes and the clipboard start on Never, so that a
/// single click on Approve never hands out the history (docs/dev/mcp.md §3.2).
pub(crate) fn default_choice(s: Scope) -> Choice {
    match s {
        Scope::Control | Scope::SnippetsRead => Choice::For(Limited::Hour),
        Scope::SnippetsWrite
        | Scope::HistoryRead
        | Scope::ClipboardWrite
        | Scope::HistoryWrite
        | Scope::Files => Choice::Never,
    }
}

/// A scope in words (the rows of a grant list).
pub(crate) fn scope_label(s: Scope) -> &'static str {
    match s {
        Scope::Control => "Status and pause",
        Scope::SnippetsRead => "Read snippets",
        Scope::SnippetsWrite => "Save snippets",
        Scope::HistoryRead => "Read history",
        Scope::ClipboardWrite => "Put text on the clipboard",
        Scope::HistoryWrite => "Pin and delete history items",
        Scope::Files => "Use files in its folders",
    }
}

/// How long is left of a time-limited grant: "1 d 2 h", "1 h 5 min", "40 min" (the units are
/// translated: "1 T 2 h" in German, "1 j 2 h" in French).
pub(crate) fn left_text(secs: u64) -> String {
    let mins = secs.div_ceil(60).max(1);
    let (d, h, m) = (mins / 1_440, mins % 1_440 / 60, mins % 60);
    let unit = |one: &str, n: u64| tf(one, &[&n]);
    if d > 0 {
        format!("{} {}", unit("{} d", d), unit("{} h", h))
    } else if h > 0 {
        format!("{} {}", unit("{} h", h), unit("{} min", m))
    } else {
        unit("{} min", m)
    }
}

/// The drop-down of one grant. `current` is what it shows; the menu has Always, Never and, under
/// "For a limited time", the three lengths. Returns what was picked.
fn grant_menu(
    ui: &mut egui::Ui,
    salt: &str,
    name: &str,
    current: &str,
    checked: Option<Choice>,
) -> Option<Choice> {
    let mut picked = None;
    w::select_named(ui, salt, Some(name), current, 190.0, |ui| {
        ui.set_min_width(190.0);
        let flags = |on: bool| w::MenuFlags {
            checked: Some(on),
            ..Default::default()
        };
        for (c, text) in [(Choice::Always, "Always"), (Choice::Never, "Never")] {
            if w::menu_item(ui, None, text, None, flags(checked == Some(c))).clicked() {
                picked = Some(c);
                ui.close();
            }
        }
        w::menu_separator(ui);
        w::menu_header(ui, "For a limited time");
        for (length, text) in [
            (Limited::Hour, "1 hour"),
            (Limited::Day, "1 day"),
            (Limited::Week, "1 week"),
        ] {
            let c = Choice::For(length);
            if w::menu_item(ui, None, text, None, flags(checked == Some(c))).clicked() {
                picked = Some(c);
                ui.close();
            }
        }
    });
    picked
}

fn choice_text(c: Choice) -> String {
    match c {
        Choice::Always => t("Always").to_string(),
        Choice::Never => t("Never").to_string(),
        Choice::For(Limited::Hour) => t("For 1 hour").to_string(),
        Choice::For(Limited::Day) => t("For 1 day").to_string(),
        Choice::For(Limited::Week) => t("For 1 week").to_string(),
    }
}

/// A card: the exclude list's frame, around one request or one paired tool.
fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let pal = th::pal(ui.ctx());
    egui::Frame::new()
        .fill(pal.window)
        .stroke(Stroke::new(1.0, pal.border_subtle))
        .corner_radius(CornerRadius::same(tok::R_CARD))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            add(ui)
        })
        .inner
}

/// A card's title: the tool's name (what it called itself), in `Body` Medium.
fn card_title(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Body, Weight::SemiBold))
                .color(pal.text_primary),
        )
        .wrap(),
    );
}

/// A line of body text in `text_secondary`, shown as given (not translated: it holds a name).
fn plain(ui: &mut egui::Ui, text: &str) {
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

// ---------------------------------------------------------------------------- the guide (#358)

/// The command-line program that goes with this copy of ClipCraft: next to the running program
/// (inside the app bundle on macOS, beside `clipcraft.exe` on Windows, in `/usr/bin` for the
/// Linux package, in the target folder of a build from source). `exe`: the running program.
pub(crate) fn cli_path_for(exe: Option<&std::path::Path>, windows: bool) -> String {
    let name = if windows {
        "clipcraft-cli.exe"
    } else {
        "clipcraft-cli"
    };
    match exe.and_then(std::path::Path::parent) {
        Some(dir) => dir.join(name).display().to_string(),
        None => name.to_string(),
    }
}

/// An AppImage runs from a folder that is made anew at each start and gone when it quits, so
/// the program beside the running one is no path to keep in a tool's settings. The program is
/// taken out of the AppImage first, next to it (`squashfs-root`, as the README says): its path
/// there, and the line that takes it out.
pub(crate) fn appimage_cli(appimage: &std::path::Path) -> (String, String) {
    let dir = appimage
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    let path = dir
        .join("squashfs-root/usr/bin/clipcraft-cli")
        .display()
        .to_string();
    let extract = format!(
        "cd {} && {} --appimage-extract usr/bin/clipcraft-cli",
        quoted(&dir.display().to_string(), false),
        quoted(&appimage.display().to_string(), false)
    );
    (path, extract)
}

/// This computer's path to `clipcraft-cli`, and, for an AppImage, the line that takes it out of
/// the AppImage first.
fn cli_path() -> (String, Option<String>) {
    if let Some(appimage) = crate::update_install::own_appimage() {
        let (path, extract) = appimage_cli(&appimage);
        return (path, Some(extract));
    }
    (
        cli_path_for(std::env::current_exe().ok().as_deref(), cfg!(windows)),
        None,
    )
}

/// `path` as one word of a command line: quoted when it has a space or a character a shell
/// would read. On Windows a path is only wrapped in double quotes (it has no `"`, and a
/// backslash is a plain character there); elsewhere it goes in single quotes, inside which no
/// shell reads anything (not `$`, a backtick or the `!` of history), and a `'` is `'\''`.
pub(crate) fn quoted(path: &str, windows: bool) -> String {
    let plain = path
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-:+@".contains(c) || (windows && c == '\\'));
    if plain {
        return path.to_string();
    }
    if windows {
        return format!("\"{path}\"");
    }
    format!("'{}'", path.replace('\'', "'\\''"))
}

/// The line that adds ClipCraft to Claude Code.
pub(crate) fn claude_command(cli: &str, windows: bool) -> String {
    format!("claude mcp add clipcraft -- {} mcp", quoted(cli, windows))
}

/// The `mcpServers` block for the tools that read one (Claude Desktop, Cursor).
pub(crate) fn servers_json(cli: &str) -> String {
    let value = serde_json::json!({
        "mcpServers": { "clipcraft": { "command": cli, "args": ["mcp"] } }
    });
    serde_json::to_string_pretty(&value).unwrap_or_default()
}

/// What Settings says of how a paired tool's file tools find their files, and why a folder it
/// offered was not used: lines to show, translated.
pub(crate) fn file_mode_lines(note: Option<FileModeNote>) -> Vec<String> {
    let Some(note) = note else {
        return vec![
            t("Files: shown once the tool lists its tools or uses a file tool").to_string(),
        ];
    };
    let mut lines = vec![
        match note.mode {
            FileMode::Flags => t("Files: in the folders the tool was started with"),
            FileMode::Roots => t("Files: in the folders its app works in"),
            FileMode::Window => t("Files: asks you with a file window each time"),
        }
        .to_string(),
    ];
    if let Some(why) = note.refused {
        let why = match why {
            RootRefusal::TooBroad => {
                t("it is your home folder, a folder that holds it, or a whole drive")
            }
            RootRefusal::NotLocal => t("it is not a folder on this computer"),
            RootRefusal::NotAFolder => t("there is no such folder"),
            RootRefusal::OverlapsData => {
                t("it is ClipCraft's own data folder, or inside it, or holds it")
            }
            RootRefusal::Hidden => t("it is a hidden folder, or inside one"),
        };
        lines.push(tf("A folder it offered was not used: {}", &[&why]));
    }
    lines
}

/// A block of text to copy: monospace, selectable, in a frame.
fn code_block(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    egui::Frame::new()
        .fill(pal.window)
        .stroke(Stroke::new(1.0, pal.border_subtle))
        .corner_radius(CornerRadius::same(tok::R_CARD))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(
                    RichText::new(text)
                        .font(th::font_at(ui.ctx(), Step::Mono, Weight::Regular))
                        .color(pal.text_primary),
                )
                .selectable(true)
                .wrap(),
            );
        });
}

/// What one paired tool's card asked for.
enum Act {
    Remove(String),
    /// End the trust given from the question's dialog (#359).
    Revoke(String),
    Set(String, Scope, Grant),
}

impl ShelfApp {
    pub(crate) fn ai_tools(&mut self, ui: &mut egui::Ui, st: &mut store::Settings) {
        let now = now_secs();
        let was_on = st.ai_tools.enabled;
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(
                RichText::new(t("Let an AI tool you trust, such as an assistant in a chat app or a code editor, use ClipCraft through MCP, the Model Context Protocol. Nothing is shared until you turn this on, pair a tool and give it access."))
                    .font(crate::settings_ui::body_font(ui))
                    .color(th::pal(ui.ctx()).text_secondary),
            )
            .wrap(),
        );
        ui.add_space(4.0);
        row(ui, "Allow AI tools", |ui| {
            w::switch(ui, &mut st.ai_tools.enabled, "Allow AI tools");
            note(
                ui,
                "Off: no tool can connect or ask for anything, whatever is set below.",
            );
        });
        if was_on && !st.ai_tools.enabled {
            self.store.lock_or_recover().ai_pairing.clear();
            self.real_store().lock_or_recover().ai_confirm.revoke_all();
        }

        self.ai_guide(ui);

        group(ui, "What stays private");
        ui.spacing_mut().item_spacing.y = 4.0;
        note(
            ui,
            "Secrets: a tool never gets their values, or even their names.",
        );
        note(
            ui,
            "Copies from the apps in Exclusions are never saved, so a tool never gets them.",
        );
        note(
            ui,
            "What a tool does with what you allow is up to that tool and its provider. ClipCraft decides only what it hands out, and to whom.",
        );
        ui.spacing_mut().item_spacing.y = 8.0;
        if let Some(e) = &self.settings.ai_approve_error {
            w::status(ui, StatusKind::Danger, e);
        }

        self.ai_kept_folders(ui);
        self.ai_pending(ui, st, now);
        self.ai_clients(ui, st, now);
        self.ai_activity(ui);
    }

    /// The snippet folders kept away from AI tools (#360), each with a way to share it again. They
    /// are marked in Snippets; the names are shown here only because this is the person's own
    /// screen: a tool never gets them.
    fn ai_kept_folders(&mut self, ui: &mut egui::Ui) {
        group(ui, "Folders kept away from AI tools");
        let kept: Vec<(u64, String)> = {
            let s = self.store.lock_or_recover();
            s.folders
                .iter()
                .filter(|f| !f.loose && !f.share_with_ai)
                .map(|f| (f.id, s.folder_path(f.id)))
                .collect()
        };
        if kept.is_empty() {
            note(
                ui,
                "No folder is kept away. In Snippets, open a folder's options and choose “Don't share with AI tools”.",
            );
            return;
        }
        note(
            ui,
            "A tool does not see these folders, their sub-folders or their snippets, not even their names. You use them as always.",
        );
        let mut share_again = None;
        for (id, name) in &kept {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| card_title(ui, name));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        let r = w::name_control(
                            w::button(ui, Kind::Secondary, "Share again"),
                            Some(&tf("Share {} with AI tools again", &[name])),
                        );
                        if r.clicked() {
                            share_again = Some(*id);
                        }
                    });
                });
            });
        }
        if let Some(id) = share_again {
            self.edit_folder(id, |f| f.share_with_ai = true);
        }
    }

    /// "Connect an AI tool": the command for Claude Code and the block for the tools that read an
    /// `mcpServers` file, with this computer's path to `clipcraft-cli` and a Copy button each.
    fn ai_guide(&mut self, ui: &mut egui::Ui) {
        let (cli, extract) = cli_path();
        let practising = self.practising();
        group(ui, "Connect an AI tool");
        note(
            ui,
            "Add ClipCraft to your AI tool with one of these. No folders or other settings are needed. When the tool asks to connect, it appears below and you approve it here.",
        );
        ui.add_space(4.0);
        if let Some(extract) = extract {
            plain(
                ui,
                &tf(
                    "This copy of ClipCraft is an AppImage. First take the program out of it, in a terminal: {}",
                    &[&extract],
                ),
            );
            ui.add_space(4.0);
        }
        let command = claude_command(&cli, cfg!(windows));
        let json = servers_json(&cli);
        for (title, hint, text, button) in [
            (
                "Claude Code",
                "Run this once in a terminal:",
                &command,
                "Copy command",
            ),
            (
                "Claude Desktop, Cursor and other tools with an mcpServers file",
                "Add this to the tool's MCP settings file:",
                &json,
                "Copy JSON",
            ),
        ] {
            card(ui, |ui| {
                card_title(ui, t(title));
                note(ui, hint);
                code_block(ui, text);
                let copy = w::name_control(
                    w::button(ui, Kind::Secondary, button),
                    Some(&tf("{}: {}", &[&t(button), &t(title)])),
                );
                // A practice tour never writes the real clipboard.
                if copy.clicked() && !practising {
                    ui.ctx().copy_text(text.clone());
                    self.toasts.success(ui.ctx(), t("Copied"));
                }
            });
            ui.add_space(4.0);
        }
    }

    /// The requests waiting for an answer, each with a grant per scope it asked for.
    fn ai_pending(&mut self, ui: &mut egui::Ui, st: &mut store::Settings, now: u64) {
        let pending: Vec<PairingRequest> =
            self.store.lock_or_recover().ai_pairing.pending().to_vec();
        if pending.is_empty() {
            return;
        }
        group(ui, "Waiting for your answer");
        // One minute of the clock is enough for a request's age; the page redraws on its own.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(30));
        let mut approve: Option<(u64, Vec<(Scope, Grant)>)> = None;
        let mut deny: Option<u64> = None;
        for req in &pending {
            let draft = self.settings.ai_drafts.entry(req.id).or_insert_with(|| {
                req.scopes
                    .iter()
                    .map(|s| (*s, default_choice(*s)))
                    .collect()
            });
            card(ui, |ui| {
                card_title(ui, &tf("{} wants to connect", &[&req.client_name]));
                if draft.is_empty() {
                    note(ui, "It did not ask for any access yet.");
                } else {
                    note(
                        ui,
                        "Choose what it may do, then approve. Anything left on Never stays closed.",
                    );
                }
                for (scope, choice) in draft.iter_mut() {
                    row(ui, scope_label(*scope), |ui| {
                        let salt = format!("ai-draft-{}-{}", req.id, scope.id());
                        let name = format!("{}: {}", req.client_name, t(scope_label(*scope)));
                        if let Some(c) =
                            grant_menu(ui, &salt, &name, &choice_text(*choice), Some(*choice))
                        {
                            *choice = c;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let ok = w::name_control(
                        w::button(ui, Kind::Primary, "Approve"),
                        Some(&tf("Approve {}", &[&req.client_name])),
                    );
                    if ok.clicked() {
                        approve = Some((
                            req.id,
                            draft.iter().map(|(s, c)| (*s, c.grant(now))).collect(),
                        ));
                    }
                    let no = w::name_control(
                        w::button(ui, Kind::Secondary, "Deny"),
                        Some(&tf("Deny {}", &[&req.client_name])),
                    );
                    if no.clicked() {
                        deny = Some(req.id);
                    }
                });
            });
        }
        let ts = jiff::Timestamp::from_second(i64::try_from(now).unwrap_or(0)).unwrap_or_default();
        if let Some((id, grants)) = approve {
            self.settings.ai_drafts.remove(&id);
            // The token the tool will prove itself with is made now; only its hash is kept.
            let approved = crate::ai_bridge::approve_request(
                &mut self.store.lock_or_recover().ai_pairing,
                &mut st.ai_tools,
                id,
                &grants,
                ts,
            );
            self.settings.ai_approve_error = approved.is_none().then(|| {
                t("Couldn't approve: the system gave no random number for the tool's token. Try again.")
                    .to_string()
            });
        }
        if let Some(id) = deny {
            self.settings.ai_drafts.remove(&id);
            self.store.lock_or_recover().ai_pairing.deny(id);
        }
        // Drafts of requests that are gone (answered, expired) are forgotten.
        let alive: Vec<u64> = self
            .store
            .lock_or_recover()
            .ai_pairing
            .pending()
            .iter()
            .map(|p| p.id)
            .collect();
        self.settings.ai_drafts.retain(|id, _| alive.contains(id));
    }

    /// The paired tools: a grant per scope, and Remove.
    fn ai_clients(&mut self, ui: &mut egui::Ui, st: &mut store::Settings, now: u64) {
        group(ui, "Paired tools");
        note(
            ui,
            "Today a tool can read and fill in your snippets, see ClipCraft's status, and pause or resume saving. “Read history” also lets it search and read the text of your history, except hidden and temporary items, saved secrets, anything that looks like a password, key or card number, and pictures; what it reads goes to that tool's provider. “Save snippets” lets it save new snippets, marked as made by AI, and change its own; changing one it did not make asks you first, and deleting snippets always asks you. With both, it can save a copied item as a snippet. “Put text on the clipboard” lets it put text on your clipboard and load the paste queue; it can also ask ClipCraft to open one of your Secrets for you to use yourself. “Pin and delete history items”, together with “Read history”, lets it pin items and delete the ones you allow. It never presses paste or types for you, and it never gets a secret's value.",
        );
        if st.ai_tools.clients.is_empty() {
            note(
                ui,
                "No tool is paired yet. When one asks to connect, it appears here.",
            );
            return;
        }
        let ts = jiff::Timestamp::from_second(i64::try_from(now).unwrap_or(0)).unwrap_or_default();
        let mut acts = Vec::new();
        for client in &st.ai_tools.clients {
            // "Allow this tool's changes for a while" (#359): kept in memory, so it ends with the app.
            let trust = self
                .real_store()
                .lock_or_recover()
                .ai_confirm
                .trust_until(&client.id, now);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        card_title(ui, &client.name);
                        plain(ui, &tf("Paired: {}", &[&shown_date(client.paired_at)]));
                        let mode = self
                            .store
                            .lock_or_recover()
                            .ai_file_modes
                            .get(&client.id)
                            .copied();
                        for line in file_mode_lines(mode) {
                            plain(ui, &line);
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        let rm = w::name_control(
                            w::button(ui, Kind::Danger, "Remove"),
                            Some(&tf("Remove {}", &[&client.name])),
                        );
                        if rm.clicked() {
                            acts.push(Act::Remove(client.id.clone()));
                        }
                    });
                });
                if let Some(until) = trust {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs(15));
                    row(ui, "Changes without asking", |ui| {
                        plain(
                            ui,
                            &tf(
                                "Until {} ({} left)",
                                &[&shown_date(until), &left_text(until.saturating_sub(now))],
                            ),
                        );
                        let revoke = w::name_control(
                            w::button(ui, Kind::Secondary, "Revoke"),
                            Some(&tf(
                                "Revoke the changes allowed without asking for {}",
                                &[&client.name],
                            )),
                        );
                        if revoke.clicked() {
                            acts.push(Act::Revoke(client.id.clone()));
                        }
                    });
                }
                for scope in Scope::ALL {
                    let grant = client.grant(scope);
                    let (current, checked) = match grant {
                        Grant::Always => (choice_text(Choice::Always), Some(Choice::Always)),
                        Grant::Never => (choice_text(Choice::Never), Some(Choice::Never)),
                        Grant::Until(_) => match grant.remaining_secs(ts) {
                            Some(left) => (tf("{} left", &[&left_text(left)]), None),
                            // Ran out: it is Never now.
                            None => (choice_text(Choice::Never), Some(Choice::Never)),
                        },
                    };
                    row(ui, scope_label(scope), |ui| {
                        let salt = format!("ai-grant-{}-{}", client.id, scope.id());
                        let name = format!("{}: {}", client.name, t(scope_label(scope)));
                        if let Some(c) = grant_menu(ui, &salt, &name, &current, checked) {
                            acts.push(Act::Set(client.id.clone(), scope, c.grant(now)));
                        }
                    });
                }
            });
        }
        for act in acts {
            match act {
                Act::Remove(id) => {
                    st.ai_tools.remove_client(&id);
                    self.real_store().lock_or_recover().ai_confirm.revoke(&id);
                }
                Act::Revoke(id) => {
                    self.real_store().lock_or_recover().ai_confirm.revoke(&id);
                }
                Act::Set(id, scope, grant) => {
                    if let Some(c) = st.ai_tools.clients.iter_mut().find(|c| c.id == id) {
                        c.set_grant(scope, grant);
                    }
                }
            }
        }
    }

    /// The last 7 days of what tools asked for, and Clear.
    fn ai_activity(&mut self, ui: &mut egui::Ui) {
        group(ui, "Activity");
        note(
            ui,
            "What each tool asked for in the last 7 days: which tool, when, how many items and which, and the text it searched for. Never the content of an item.",
        );
        let (entries, total): (Vec<Entry>, usize) = {
            let s = self.store.lock_or_recover();
            let all = s.ai_activity.entries();
            (
                all.iter().rev().take(SHOWN_ACTIVITY).cloned().collect(),
                all.len(),
            )
        };
        if entries.is_empty() {
            note(ui, "Nothing yet.");
        }
        let pal = th::pal(ui.ctx());
        for e in &entries {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new(shown_date(e.time))
                        .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                        .color(pal.text_tertiary),
                );
                ui.label(
                    RichText::new(format!("{} · {}", e.client, e.tool))
                        .font(th::font_at(ui.ctx(), Step::Label, Weight::Medium))
                        .color(pal.text_primary),
                );
                let mut detail = Vec::new();
                if e.refused {
                    detail.push(t("refused").to_string());
                } else {
                    detail.push(tn(e.count as usize, "{} item", "{} items"));
                }
                if !e.ids.is_empty() {
                    let ids: Vec<String> = e.ids.iter().take(8).map(|i| format!("#{i}")).collect();
                    let more = if e.ids.len() > 8 { " …" } else { "" };
                    detail.push(format!("{}{more}", ids.join(" ")));
                }
                if let Some(q) = &e.search {
                    detail.push(tf("searched for “{}”", &[q]));
                }
                ui.label(
                    RichText::new(detail.join(" · "))
                        .font(th::font_at(ui.ctx(), Step::Label, Weight::Regular))
                        .color(pal.text_secondary),
                );
            });
        }
        if total > entries.len() {
            plain(
                ui,
                &tf("Showing the last {} of {}", &[&entries.len(), &total]),
            );
        }
        if let Some(e) = &self.settings.ai_clear_error {
            w::status(ui, StatusKind::Danger, e);
        }
        ui.add_enabled_ui(total > 0, |ui| {
            if w::button(ui, Kind::Danger, "Clear activity").clicked() {
                let r = self.store.lock_or_recover().ai_activity.clear();
                self.settings.ai_clear_error = r
                    .err()
                    .map(|e| tf("Couldn't clear the activity: {}", &[&e]));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_left_is_rounded_up_to_the_minute() {
        assert_eq!(left_text(1), "1 min");
        assert_eq!(left_text(60), "1 min");
        assert_eq!(left_text(61), "2 min");
        assert_eq!(left_text(40 * 60), "40 min");
        assert_eq!(left_text(3_600), "1 h 0 min");
        assert_eq!(left_text(3_600 + 5 * 60), "1 h 5 min");
        assert_eq!(left_text(86_400), "1 d 0 h");
        assert_eq!(left_text(26 * 3_600 + 5 * 60), "1 d 2 h");
    }

    #[test]
    fn a_limited_choice_starts_when_it_is_picked() {
        for l in Limited::ALL {
            assert_eq!(Choice::For(l).grant(1_000), Grant::Until(1_000 + l.secs()));
        }
        assert_eq!(Choice::Always.grant(5), Grant::Always);
        assert_eq!(Choice::Never.grant(5), Grant::Never);
    }

    #[test]
    fn approving_without_changes_never_opens_the_history_or_a_write() {
        for s in [
            Scope::HistoryRead,
            Scope::SnippetsWrite,
            Scope::ClipboardWrite,
            Scope::HistoryWrite,
            Scope::Files,
        ] {
            assert_eq!(default_choice(s), Choice::Never, "{s:?}");
        }
        for s in Scope::ALL {
            assert!(!matches!(default_choice(s), Choice::Always), "{s:?}");
        }
    }

    #[test]
    fn the_guide_names_this_computers_program() {
        use std::path::Path;
        // The macOS, Linux and AppImage paths are joined with the system's separator, so they
        // are checked where that separator is `/`.
        #[cfg(unix)]
        {
            let mac = Path::new("/Applications/ClipCraft.app/Contents/MacOS/clipcraft");
            assert_eq!(
                cli_path_for(Some(mac), false),
                "/Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli"
            );
            let deb = Path::new("/usr/bin/clipcraft");
            assert_eq!(cli_path_for(Some(deb), false), "/usr/bin/clipcraft-cli");
        }
        assert!(
            cli_path_for(Some(Path::new("/x/clipcraft.exe")), true).ends_with("clipcraft-cli.exe")
        );
        assert_eq!(cli_path_for(None, false), "clipcraft-cli");
        // An AppImage: the program taken out beside it, never the folder it runs from.
        #[cfg(unix)]
        {
            let (path, extract) = appimage_cli(Path::new("/home/me/Apps/ClipCraft 1.AppImage"));
            assert_eq!(path, "/home/me/Apps/squashfs-root/usr/bin/clipcraft-cli");
            assert_eq!(
                extract,
                "cd /home/me/Apps && '/home/me/Apps/ClipCraft 1.AppImage' --appimage-extract usr/bin/clipcraft-cli"
            );
        }
        assert_eq!(
            claude_command(
                "/Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli",
                false
            ),
            "claude mcp add clipcraft -- /Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli mcp"
        );
        // A path with a space is one word; a quote in it cannot end the word, and nothing in it
        // is read by the shell.
        assert_eq!(
            claude_command("/Users/a b/clipcraft-cli", false),
            "claude mcp add clipcraft -- '/Users/a b/clipcraft-cli' mcp"
        );
        assert_eq!(quoted("a\"b c", false), "'a\"b c'");
        assert_eq!(quoted("a$b!`c`", false), "'a$b!`c`'");
        assert_eq!(quoted("it's", false), "'it'\\''s'");
        // On Windows a backslash is a plain character, and a space needs the quotes.
        assert_eq!(
            claude_command("C:\\Program Files\\ClipCraft\\clipcraft-cli.exe", true),
            "claude mcp add clipcraft -- \"C:\\Program Files\\ClipCraft\\clipcraft-cli.exe\" mcp"
        );
        assert_eq!(
            quoted("C:\\Users\\me\\clipcraft-cli.exe", true),
            "C:\\Users\\me\\clipcraft-cli.exe"
        );
    }

    #[test]
    fn the_json_block_is_valid_and_has_no_folders() {
        let text = servers_json("C:\\Program Files\\ClipCraft\\clipcraft-cli.exe");
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let server = &v["mcpServers"]["clipcraft"];
        assert_eq!(
            server["command"],
            "C:\\Program Files\\ClipCraft\\clipcraft-cli.exe"
        );
        assert_eq!(server["args"], serde_json::json!(["mcp"]));
        assert!(!text.contains("root"));
    }

    #[test]
    fn a_tools_file_mode_and_a_refused_folder_are_said_without_a_path() {
        assert_eq!(file_mode_lines(None).len(), 1);
        for (mode, refused, n) in [
            (FileMode::Flags, None, 1),
            (FileMode::Roots, None, 1),
            (FileMode::Window, Some(RootRefusal::TooBroad), 2),
            (FileMode::Window, Some(RootRefusal::OverlapsData), 2),
            (FileMode::Window, Some(RootRefusal::NotLocal), 2),
            (FileMode::Window, Some(RootRefusal::NotAFolder), 2),
            (FileMode::Window, Some(RootRefusal::Hidden), 2),
        ] {
            let lines = file_mode_lines(Some(FileModeNote { mode, refused }));
            assert_eq!(lines.len(), n, "{mode:?} {refused:?}");
            assert!(lines.iter().all(|l| !l.contains('/')), "{lines:?}");
        }
    }

    #[test]
    fn every_scope_has_a_label() {
        for s in Scope::ALL {
            assert!(!scope_label(s).is_empty());
        }
    }
}
