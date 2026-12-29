//! Tells the user about a failure. The programs of Gesto have no console.

use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::{HSTRING, w};

/// Shows `text` in a message box and returns when the user closes it.
pub fn show_error(text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: Both texts are zero-terminated and outlive the call.
    unsafe { MessageBoxW(None, &text, w!("Gesto"), MB_OK | MB_ICONERROR) };
}
