//! Tells the user about a failure. The programs of Gesto have no console.

use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
};
use windows::core::{HSTRING, w};

/// Shows `text` in a message box and returns when the user closes it.
pub fn show_error(text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: Both texts are zero-terminated and outlive the call.
    unsafe { MessageBoxW(None, &text, w!("Gesto"), MB_OK | MB_ICONERROR) };
}

/// Shows a failure with a question at its end. `true` if the user answers yes.
pub fn ask(text: &str) -> bool {
    let text = HSTRING::from(text);
    // In front, because the program that asks has no window of its own.
    let style = MB_YESNO | MB_ICONERROR | MB_SETFOREGROUND;
    // SAFETY: Both texts are zero-terminated and outlive the call.
    unsafe { MessageBoxW(None, &text, w!("Gesto"), style) == IDYES }
}
