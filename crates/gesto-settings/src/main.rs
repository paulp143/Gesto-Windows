//! Starts the settings window. Other platforms get an empty program.

#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let language = gesto::ui_language::ui_language();
    let page = gesto::start_page::StartPage::from_arguments(
        std::env::args_os()
            .skip(1)
            .map(|argument| argument.to_string_lossy().into_owned()),
    );
    // Held until the window is closed. If Windows cannot tell, a second window is better than none.
    let title = gesto_settings::texts::window_title(language);
    let claim = gesto::settings_process::claim(title, page);
    if matches!(claim, Ok(None)) {
        return std::process::ExitCode::SUCCESS;
    }
    match gesto_settings::app::run(language, page) {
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
