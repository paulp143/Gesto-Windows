//! The settings window as a program of its own: starting it, and keeping it to one window.

use std::io;
use std::path::PathBuf;
use std::process::Command;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowExW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
};
use windows::core::{HSTRING, PCWSTR, Result, h};

use crate::foreground::app_of;
use crate::keyboard;
use crate::page_request;
use crate::single_instance::SingleInstance;
use crate::start_page::StartPage;

/// The program with the settings window. It lies next to `gesto.exe`.
pub const SETTINGS_PROGRAM: &str = "gesto-settings.exe";

/// Starts the settings program at `page`. If its window is already open, that program brings it
/// forward.
pub fn open(page: StartPage) -> io::Result<()> {
    // It goes on by itself, so nobody waits for it.
    Command::new(program()?)
        .args(page.argument())
        .spawn()
        .map(drop)
}

/// Like [`open`], for a gesture or a notification. Windows lets a program in the background open
/// its window only behind the others, unless it sent the last input and passes that right on.
pub fn open_in_front(page: StartPage) -> io::Result<()> {
    // The mask key does nothing by itself.
    keyboard::mask_menu();
    let child = Command::new(program()?).args(page.argument()).spawn()?;
    // SAFETY: Takes a plain process id. A refusal leaves the window behind the others, which is
    // all that can happen, so the result is not used.
    let _ = unsafe { AllowSetForegroundWindow(child.id()) };
    Ok(())
}

/// The settings program in the folder of the running one.
fn program() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(SETTINGS_PROGRAM))
}

/// Claims to be the only settings program. `None` if another one runs. Its window, which has the
/// title `title`, then shows `page` and is brought forward.
pub fn claim(title: &str, page: StartPage) -> Result<Option<SingleInstance>> {
    // installer/gesto.iss knows this name. After a change it needs the old one as well.
    let instance = SingleInstance::acquire(h!("Local\\Gesto.Settings.SingleInstance"))?;
    if instance.is_none() {
        page_request::send(page);
        bring_forward(title);
    }
    Ok(instance)
}

/// Brings the open settings window to the front. `false` if there is none, or if Windows refuses.
///
/// The caller has to be the program that the user just started, because Windows lets only that one
/// change the window in front.
pub fn bring_forward(title: &str) -> bool {
    let Some(window) = window(title) else {
        return false;
    };
    // SAFETY: Takes a plain handle. A window that is gone counts as not minimized.
    if unsafe { IsIconic(window) }.as_bool() {
        // SAFETY: As above. The result only tells whether the window was visible before.
        let _ = unsafe { ShowWindow(window, SW_RESTORE) };
    }
    // SAFETY: As above.
    unsafe { SetForegroundWindow(window) }.as_bool()
}

/// The window with this title that belongs to the settings program. Other programs, such as a
/// browser or Explorer, may have a window with the same title.
pub(crate) fn window(title: &str) -> Option<HWND> {
    let title = HSTRING::from(title);
    let mut previous = None;
    loop {
        // SAFETY: The title is zero-terminated and outlives the call. The other arguments are
        // optional, and a window that is gone makes the search end.
        let found = unsafe { FindWindowExW(None, previous, PCWSTR::null(), &title) }.ok()?;
        if app_of(found).as_deref() == Some(SETTINGS_PROGRAM) {
            return Some(found);
        }
        previous = Some(found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_lies_next_to_the_running_one() {
        let program = program().expect("the running program is known");
        let running = std::env::current_exe().expect("the running program is known");

        assert_eq!(program.parent(), running.parent());
        assert!(program.ends_with(SETTINGS_PROGRAM));
    }

    #[test]
    fn window_that_does_not_exist_is_not_brought_forward() {
        assert!(!bring_forward("Gesto test: there is no such window"));
    }
}
