//! Settings window of the Win32 prototype. The Win32 calls and their unsafe blocks are in this
//! crate only. Other platforms get an empty program.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    window::run()
}

/// Lets the workspace build on other platforms.
#[cfg(not(windows))]
fn main() {}
