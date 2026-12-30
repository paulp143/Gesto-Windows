//! Text on the clipboard of Windows. It is read only when the user pastes, and never kept.

use std::ffi::c_void;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;

/// `CF_UNICODETEXT`: UTF-16 text that ends with a zero.
const UNICODE_TEXT: u32 = 13;
/// Most units that are read. Every field of the settings window is far shorter.
const MAXIMUM_UNITS: usize = 16 * 1024;

/// The text on the clipboard, cut after a generous length. `None` if there is no text or another
/// program holds the clipboard.
pub fn text() -> Option<String> {
    read(active_window())
}

/// Puts `text` on the clipboard. `false` if another program holds it.
pub fn set_text(text: &str) -> bool {
    write(active_window(), text).is_some()
}

/// The window of this thread that has the focus. Windows wants an owner for new content.
fn active_window() -> HWND {
    // SAFETY: Has no preconditions.
    unsafe { GetActiveWindow() }
}

fn read(owner: HWND) -> Option<String> {
    let _clipboard = Clipboard::open(owner)?;
    // SAFETY: The clipboard is open.
    let data = unsafe { GetClipboardData(UNICODE_TEXT) }.ok()?;
    let memory = Locked::new(HGLOBAL(data.0))?;
    // SAFETY: The handle is valid while the clipboard is open.
    let bytes = unsafe { GlobalSize(memory.handle) };
    let units = (bytes / size_of::<u16>()).min(MAXIMUM_UNITS);
    // SAFETY: The memory is locked, holds at least `units` units and is only read.
    let units = unsafe { std::slice::from_raw_parts(memory.start.cast::<u16>(), units) };
    let text = units.split(|unit| *unit == 0).next().unwrap_or(units);
    Some(String::from_utf16_lossy(text))
}

fn write(owner: HWND, text: &str) -> Option<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let _clipboard = Clipboard::open(owner)?;
    // SAFETY: The clipboard is open.
    unsafe { EmptyClipboard() }.ok()?;
    // SAFETY: Takes plain values. The memory is released below or passes to Windows.
    let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, units.len() * size_of::<u16>()) }.ok()?;
    let filled = Locked::new(handle).map(|memory| {
        let target = memory.start.cast::<u16>();
        // SAFETY: The target is locked and was allocated for exactly these units.
        unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), target, units.len()) };
    });
    // SAFETY: The clipboard is open and emptied. On success the memory belongs to Windows.
    let given = filled
        .and_then(|()| unsafe { SetClipboardData(UNICODE_TEXT, Some(HANDLE(handle.0))) }.ok());
    if given.is_none() {
        // SAFETY: The memory still belongs to this function and is not used afterwards.
        let _ = unsafe { GlobalFree(Some(handle)) };
    }
    given.map(drop)
}

/// The open clipboard. Other programs wait until it is dropped.
struct Clipboard;

impl Clipboard {
    fn open(owner: HWND) -> Option<Self> {
        // SAFETY: A null window is allowed.
        unsafe { OpenClipboard(Some(owner)) }.ok().map(|()| Self)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: It was opened by `open` on this thread.
        let _ = unsafe { CloseClipboard() };
    }
}

/// Global memory whose address is fixed for as long as this lives.
struct Locked {
    handle: HGLOBAL,
    start: *mut c_void,
}

impl Locked {
    fn new(handle: HGLOBAL) -> Option<Self> {
        // SAFETY: The caller passes a live handle.
        let start = unsafe { GlobalLock(handle) };
        (!start.is_null()).then_some(Self { handle, start })
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        // SAFETY: Balances the lock in `new`. It reports an error when the last lock is gone,
        // which is what is wanted here.
        let _ = unsafe { GlobalUnlock(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
    };
    use windows::core::{PCWSTR, w};

    use super::*;

    /// One test, because all tests of a process share the clipboard.
    #[test]
    fn text_survives_the_clipboard() {
        // SAFETY: The class belongs to Windows, and the other arguments are plain values.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                PCWSTR::null(),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .expect("a window");

        let written = write(window, "https://müller.de/a");
        let text = read(window);
        let long = "a".repeat(MAXIMUM_UNITS + 5);
        let written_long = write(window, &long);
        let cut = read(window);
        // SAFETY: The window was created above on this thread.
        let _ = unsafe { DestroyWindow(window) };

        assert!(written.is_some() && written_long.is_some());
        assert_eq!(text.as_deref(), Some("https://müller.de/a"));
        assert_eq!(cut.map(|text| text.len()), Some(MAXIMUM_UNITS));
    }
}
