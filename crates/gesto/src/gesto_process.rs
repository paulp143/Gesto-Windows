//! The background process, seen from the settings window.

use std::io;
use std::path::PathBuf;
use std::process::Command;

use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows::core::PCWSTR;

use crate::tray;

/// Whether Gesto runs. Its tray window exists once it has started completely.
pub fn is_running() -> bool {
    // SAFETY: The class is zero-terminated, and the title is not asked for.
    unsafe { FindWindowW(tray::CLASS_NAME, PCWSTR::null()) }.is_ok()
}

/// Starts the Gesto in the folder of this program. A second one ends by itself.
pub fn start() -> io::Result<()> {
    // It goes on by itself, so nobody waits for it.
    Command::new(program()?).spawn().map(drop)
}

/// The background program in the folder of the running one.
fn program() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("gesto.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gesto_lies_next_to_the_running_program() {
        let program = program().expect("the running program is known");
        let running = std::env::current_exe().expect("the running program is known");

        assert_eq!(program.parent(), running.parent());
        assert!(program.ends_with("gesto.exe"));
    }
}
