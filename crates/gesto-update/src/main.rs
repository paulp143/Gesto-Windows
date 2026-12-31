//! Looks for updates of Gesto and installs them. The only program of Gesto that uses the network.
//! Other platforms get an empty program.

#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    use gesto::single_instance::SingleInstance;
    use gesto_core::UpdateGoal;

    // installer/gesto.iss waits until nobody holds this name, because it replaces this program.
    // Without it an update still works, unless this program runs for too long.
    let _running = SingleInstance::announce(windows::core::h!("Local\\Gesto.Update.Running"));
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .filter_map(|argument| argument.into_string().ok())
        .collect();
    if let [task, outcome] = arguments.as_slice()
        && task == "finish"
    {
        let outcome = gesto_update::setup::Outcome::from_argument(outcome);
        gesto_update::setup::finish(outcome, gesto::ui_language::ui_language());
        return ExitCode::SUCCESS;
    }
    match UpdateGoal::from_arguments(&arguments) {
        Some(goal) => gesto_update::run::run(goal),
        None => ExitCode::FAILURE,
    }
}

/// Lets the workspace build on other platforms.
#[cfg(not(windows))]
fn main() {}
