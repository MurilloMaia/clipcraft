//! ClipCraft: a clipboard manager with history, snippets and secrets, built on eframe/egui.
//!
//! `main` reads the command line and starts [`app::ShelfApp`]:
//! * `--screenshot <file.png>` draws the window with sample data (never the person's own),
//!   saves one picture after a few frames and quits. The `CLIPCRAFT_*` variables read in
//!   `app.rs` choose what the picture shows.
//! * `--hidden` starts with the window hidden (used by "Open at login").
//!
//! The data lives in [`store`] (`history.db` through [`db`], JSON files for the rest, secret
//! values in the system's secure store through [`secrets`]); [`monitor`] watches the clipboard
//! on its own thread; [`platform`] has the per-system calls.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about_ui;
mod app;
mod app_icon;
mod app_picker;
mod code;
mod db;
mod detail;
mod fonts;
mod i18n;
mod i18n_pt;
mod icons;
mod importer;
mod keys;
mod monitor;
mod onboarding;
mod platform;
mod popup;
mod search;
mod secrets;
mod secrets_ui;
mod settings_ui;
mod shell;
mod shortcuts;
mod snippets_ui;
mod store;
mod theme;
mod toast;
mod tray;
mod undo;
mod update;
mod views;
mod widgets;
#[cfg(target_os = "linux")]
mod x11_front;

use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let screenshot: Option<PathBuf> = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    let start_hidden = args.iter().any(|a| a == "--hidden");

    // Check pictures can ask for another window size (CLIPCRAFT_SIZE=WxH, screenshot only).
    let size = screenshot
        .as_ref()
        .and_then(|_| std::env::var("CLIPCRAFT_SIZE").ok())
        .and_then(|v| app::parse_size(&v))
        .unwrap_or([900.0, 600.0]);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ClipCraft")
        .with_inner_size(size)
        .with_min_inner_size(app::MIN_SIZE)
        .with_icon(std::sync::Arc::new(views::window_icon()));

    let mut options = eframe::NativeOptions::default();
    // (The shortcut-capture self-test also opens without taking focus.)
    if screenshot.is_some() || std::env::var_os("CLIPCRAFT_TEST_RECORD").is_some() {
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

    eframe::run_native(
        "ClipCraft",
        options,
        Box::new(move |cc| Ok(Box::new(app::ShelfApp::new(cc, screenshot, start_hidden)))),
    )
}
