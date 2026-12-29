//! Starts the settings window. Other platforms get an empty program.

#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let language = gesto::ui_language::ui_language();
    match gesto_settings::app::run(language) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            let text = gesto_settings::texts::start_failure(language, &error.to_string());
            gesto::message_box::show_error(&text);
            std::process::ExitCode::FAILURE
        }
    }
}

/// Lets the workspace build on other platforms.
#[cfg(not(windows))]
fn main() {}
