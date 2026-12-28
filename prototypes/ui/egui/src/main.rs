//! Settings window of the egui prototype. It only shows and edits what is held in memory. Other
//! platforms get an empty program.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() -> eframe::Result {
    app::run(gesto_ui_model::system::ui_language())
}

/// Lets the workspace build on other platforms.
#[cfg(not(windows))]
fn main() {}
