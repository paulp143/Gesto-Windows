//! Gesto background process.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    gesto::daemon::run()
}

/// Lets the workspace build on other platforms.
#[cfg(not(windows))]
fn main() {}
