//! moon_vfs GUI.
//!
//! * [`app`]: state, frame loop and the actions the UI triggers.
//! * [`ui`]: drawing (title bar, toolbar, mod grid, side panel, dialogs).
//! * [`builtin`]: the built-in grid columns and panels, written against `moon_plugin` like
//!   any third-party plugin.
//! * [`jobs`]: background work (scans, running games).

// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod builtin;
mod jobs;
mod settings;
mod ui;

use moon_core::AppHome;

const APP_TITLE: &str = concat!("moon_vfs v", env!("CARGO_PKG_VERSION"));

fn main() -> eframe::Result {
    // Next to the executable, or in the working directory when that is not writable
    // (installed under Program Files).
    let home = AppHome::portable()
        .or_else(|_| AppHome::open(moon_core::home::HOME_DIR_NAME))
        .map_err(|e| eframe::Error::AppCreation(Box::new(e)))?;
    let (settings, load_error) = settings::GuiSettings::load(&home);

    let viewport = egui::ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_app_id("moon_vfs")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([720.0, 440.0])
        .with_transparent(settings.transparent)
        .with_decorations(!settings.custom_title_bar)
        .with_resizable(true);
    let options = eframe::NativeOptions { viewport, ..Default::default() };

    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, home, settings, load_error)))),
    )
}
