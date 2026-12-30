//! Keeps gestures off in the settings window while the user practices there, so that the window
//! itself receives the strokes.
//!
//! The window carries a mark and tells the tray window about it. Gesto trusts only the mark: it is
//! gone with the window, so a settings program that crashed leaves nothing behind.

use std::ffi::c_void;

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetPropW, PostMessageW, RegisterWindowMessageW, RemovePropW,
    SetPropW,
};
use windows::core::{PCWSTR, w};

use crate::{settings_process, tray};

/// The mark, a property of the window.
const PROPERTY: PCWSTR = w!("Gesto.Practice");
/// The class of every winit window. `installer/gesto.iss` knows it as well.
const SETTINGS_CLASS: PCWSTR = w!("Window Class");

/// Gestures stay off in the settings window as long as this lives.
#[derive(Debug)]
pub struct Practice {
    window: isize,
}

impl Practice {
    /// Marks the settings window with the title `title`. `None` if there is none.
    pub fn begin(title: &str) -> Option<Self> {
        let window = settings_process::window(title)?;
        if !mark(window) {
            return None;
        }
        report(window.0 as isize);
        Some(Self {
            window: window.0 as isize,
        })
    }
}

impl Drop for Practice {
    fn drop(&mut self) {
        unmark(HWND(self.window as *mut c_void));
        report(0);
    }
}

/// The message that tells the tray window which window practices, 0 for none. 0 if Windows has no
/// number left for it.
pub fn practice_message() -> u32 {
    // SAFETY: The name is zero-terminated.
    unsafe { RegisterWindowMessageW(w!("Gesto.Practice")) }
}

/// The window from a message, if it still practices.
pub fn reported(window: isize) -> Option<HWND> {
    let window = HWND(window as *mut c_void);
    is_open(window).then_some(window)
}

/// The window that practices already, for a Gesto that starts later.
pub fn open_window() -> Option<HWND> {
    let mut previous = None;
    loop {
        // SAFETY: The class is zero-terminated, the other arguments are optional, and a window
        // that is gone makes the search end.
        let found =
            unsafe { FindWindowExW(None, previous, SETTINGS_CLASS, PCWSTR::null()) }.ok()?;
        if is_open(found) {
            return Some(found);
        }
        previous = Some(found);
    }
}

/// Whether `window` carries the mark. A window that is gone does not.
pub(crate) fn is_open(window: HWND) -> bool {
    // SAFETY: Takes a plain handle and a zero-terminated name.
    !unsafe { GetPropW(window, PROPERTY) }.is_invalid()
}

/// Sets the mark. `false` if Windows refuses.
pub(crate) fn mark(window: HWND) -> bool {
    // Any value but 0 will do. It is never used as a handle.
    // SAFETY: Takes plain handles and a zero-terminated name.
    unsafe { SetPropW(window, PROPERTY, Some(HANDLE(window.0))) }.is_ok()
}

/// Removes the mark.
pub(crate) fn unmark(window: HWND) {
    // The window may be gone already, and the mark with it.
    // SAFETY: Takes a plain handle and a zero-terminated name.
    let _ = unsafe { RemovePropW(window, PROPERTY) };
}

/// A window that is never shown, for the tests of the marks. The test destroys it.
#[cfg(test)]
pub(crate) fn test_window() -> HWND {
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WINDOW_EX_STYLE, WS_POPUP};

    // SAFETY: The class belongs to Windows, and the window takes no creation data.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Gesto test"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
    }
    .expect("the window is created")
}

/// Tells a running Gesto. Without one there is nobody to tell.
fn report(window: isize) {
    let message = practice_message();
    if message == 0 {
        return;
    }
    // SAFETY: The class is zero-terminated, and the title is not asked for.
    let Ok(tray) = (unsafe { FindWindowW(tray::CLASS_NAME, PCWSTR::null()) }) else {
        return;
    };
    // SAFETY: Posting does not wait for the window, and the message carries plain values.
    let _ = unsafe { PostMessageW(Some(tray), message, WPARAM(window as usize), LPARAM(0)) };
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;

    use super::*;

    // Nothing here reports to the tray: tests of the tray run in the same process.
    #[test]
    fn only_a_marked_window_counts() {
        let window = test_window();
        let number = window.0 as isize;
        assert!(!is_open(window));
        assert_eq!(reported(number), None);

        assert!(mark(window));
        assert!(is_open(window));
        assert_eq!(reported(number), Some(window));

        unmark(window);
        assert!(!is_open(window));
        // SAFETY: The window was created above, on this thread.
        unsafe { DestroyWindow(window) }.expect("the window is destroyed");
        assert_eq!(reported(number), None);
    }

    #[test]
    fn no_window_is_not_reported() {
        assert_eq!(reported(0), None);
    }

    #[test]
    fn practice_needs_the_settings_window() {
        assert!(Practice::begin("Gesto test: there is no such window").is_none());
    }
}
