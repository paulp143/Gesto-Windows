//! Starts the update helper. Other platforms get an empty program.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    match gesto_core::UpdateGoal::from_arguments(&arguments) {
        Some(goal) => gesto_update::run::run(goal),
        None => std::process::ExitCode::FAILURE,
    }
}

/// Lets the workspace build on other platforms.
#[cfg(not(windows))]
fn main() {}
