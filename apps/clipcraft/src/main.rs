//! ClipCraft: a clipboard manager with history, snippets and secrets, built on eframe/egui.
//!
//! `main` reads the command line and starts [`app::ShelfApp`]:
//! * `--screenshot <file.png>` draws the window with sample data (never the person's own),
//!   saves one picture after a few frames and quits. The `CLIPCRAFT_*` variables (read through
//!   [`hooks`], and only in such a run) choose what the picture shows.
//! * `--version` (`-V`) prints the version and exits, starting nothing.
//! * `--hidden` starts with the window hidden (used by "Open at login").
//! * `--headless` (tests only) serves the control channel with no window, clipboard watcher or
//!   system vault, on the folder `CLIPCRAFT_DATA_DIR` names, until it is told to stop or a timeout
//!   ([`headless`]).
//!
//! A slow start by hand shows a small splash window ([`splash`], #294).
//!
//! A debug build refuses to start on the real data folder ([`guard`], #288).
//!
//! A running app serves the control channel of `clipcraft-cli` ([`control`], #233).
//!
//! The data lives in [`store`] (`history.db` through [`db`], JSON files for the rest, secret
//! values in the system's secure store through [`secrets`]); [`monitor`] watches the clipboard
//! on its own thread; [`platform`] has the per-system calls.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The fuzz crate (`fuzz/`) builds this file as a library to reach the parsers through
// `fuzz_api`; there `main` and everything only it uses are unused.
#![cfg_attr(fuzzing, allow(dead_code, unused_imports))]

mod about_ui;
mod ai_activity;
mod ai_apps;
mod ai_apps_detect;
mod ai_apps_run;
mod ai_apps_ui;
mod ai_bridge;
mod ai_clipboard;
mod ai_confirm_ui;
mod ai_tools_ui;
mod app;
mod app_icon;
mod app_picker;
mod ask_ui;
mod auto_backup;
mod backup;
mod chosen_folders;
mod cli;
mod clip_rich;
mod code;
mod control;
mod data_ui;
mod db;
mod detail;
mod duplicate;
mod feedback;
mod file_preview;
mod files_ui;
mod fonts;
#[cfg(any(fuzzing, test))]
pub mod fuzz_api;
mod guard;
#[cfg(any(not(feature = "app-store"), test))]
mod headless;
mod help_ui;
mod history_pick;
mod history_ui;
mod hooks;
mod hotkeys;
mod i18n;
#[cfg(test)]
mod icon_render;
mod icons;
mod importer;
mod instance;
mod keymap;
mod keys;
#[cfg(target_os = "linux")]
mod linux_clip;
mod marks;
mod monitor;
mod ocr;
mod ocr_native;
mod onboarding;
mod own_paste;
mod pins;
mod platform;
mod popup;
mod practice;
mod private;
mod queue;
mod reorder;
mod rules;
mod save;
mod screen_capture;
mod screenshot;
mod search_filters;
mod secrets;
mod secrets_ui;
mod selection;
mod settings_ui;
#[cfg(any(test, all(target_os = "macos", not(feature = "app-store"))))]
mod shared_folder;
mod shell;
mod shortcuts;
mod smart_ui;
mod snippet_files;
mod snippets_ui;
mod sources;
mod splash;
mod startup;
mod storage;
mod store;
mod symbols;
mod sync;
#[cfg(test)]
mod synthetic;
mod temp_notice;
mod temp_notice_ui;
#[cfg(test)]
mod tests;
mod text_index;
mod theme;
mod toast;
mod tour_catalogue;
mod tour_offer;
mod tour_ui;
mod tours;
mod transfer;
mod transform_ui;
mod tray;
mod tray_clock;
mod turn;
mod undo;
#[cfg(not(feature = "app-store"))]
mod update;
#[cfg(not(feature = "app-store"))]
mod update_install;
// Only the updater uses these two; the store edition is built without it.
#[cfg(feature = "app-store")]
use clipcraft_update as _;
#[cfg(feature = "app-store")]
use ureq as _;
mod views;
mod whats_new;
mod widgets;
mod window;
#[cfg(target_os = "linux")]
mod x11_front;

// Moved to crates (#293); the modules keep their old paths, so `crate::folder_tree::repair` and
// `crate::search::Query` and `crate::placeholders::expand` still work.
use clipcraft_search as search;
use clipcraft_snippets::{folder_tree, placeholders};
use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result {
    startup::start();
    // `args_os`, not `args`: an argument that isn't Unicode must not panic at startup (#283).
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let cli = cli::Cli::parse(&args);
    // First of all, before any file, database, keychain, clipboard, hotkey, tray, lock or
    // window: `--version` starts nothing (every build), and a debug build refuses to open the
    // real data folder (#288).
    if cli.version {
        println!("ClipCraft {}", env!("CARGO_PKG_VERSION"));
        std::process::exit(0);
    }
    if let Err(e) = guard::check(&args) {
        eprintln!("{e}");
        std::process::exit(2);
    }
    #[cfg(not(feature = "app-store"))]
    if cli.headless {
        std::process::exit(headless::run(cli.headless_timeout));
    }
    // The store edition serves no control channel, so there is nothing to run headless.
    #[cfg(feature = "app-store")]
    if cli.headless {
        eprintln!("ClipCraft: the Mac App Store edition has no --headless");
        std::process::exit(2);
    }
    let screenshot: Option<PathBuf> = cli.screenshot;
    let start_hidden = cli.hidden;
    // The CLIPCRAFT_* review hooks are read only in a --screenshot run (#129).
    hooks::enable(screenshot.is_some());
    // The relaunch after an in-app update never shows the splash (#294).
    if screenshot.is_none() {
        startup::read_update_relaunch();
    }

    // Check pictures can ask for another window size (CLIPCRAFT_SIZE=WxH).
    let size = hooks::var("CLIPCRAFT_SIZE")
        .and_then(|v| window::parse_size(&v))
        .unwrap_or([900.0, 600.0]);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ClipCraft")
        .with_inner_size(size)
        .with_min_inner_size(window::MIN_SIZE)
        .with_icon(std::sync::Arc::new(views::window_icon()));

    let mut options = eframe::NativeOptions::default();
    // (The shortcut-capture self-test, CLIPCRAFT_TEST_RECORD, is a --screenshot run too.)
    if screenshot.is_some() {
        // Never steal focus from the person while a check takes a picture.
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            options.event_loop_builder = Some(Box::new(|builder| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                builder.with_activate_ignoring_other_apps(false);
            }));
        }
    }
    options.viewport = viewport;
    // The app installs the system font provider itself, for the Han forms of its own language
    // (`fonts::follow_language`, #266); eframe's would follow the system's locale.
    options.system_font_fallback = false;

    // One copy per data folder (#512), taken before anything in it is opened and held until the
    // process ends. A check picture runs on sample data and takes none.
    // The website edition on macOS first moves its data into the folder it shares with the
    // Mac App Store edition, when that edition has run (#512). Only the real folders.
    #[cfg(all(target_os = "macos", not(feature = "app-store")))]
    if screenshot.is_none() && std::env::var_os("CLIPCRAFT_DATA_DIR").is_none() {
        shared_folder::run_at_start();
    }
    let _instance = if screenshot.is_none() {
        instance::take_or_quit(store::Store::default_dir().as_deref())
    } else {
        None
    };

    eframe::run_native(
        "ClipCraft",
        options,
        Box::new(move |cc| {
            startup::mark("creation callback");
            // A login item is started with no arguments (#475): ask the system why we run.
            #[cfg(all(target_os = "macos", feature = "app-store"))]
            let start_hidden = start_hidden || platform::launched_at_login();
            let mut app = app::ShelfApp::new(cc, screenshot, start_hidden);
            // A real --screenshot run fails instead of hanging (#150); tests never arm it (#166).
            app.arm_watchdog();
            startup::mark("app built");
            Ok(Box::new(app))
        }),
    )
}
