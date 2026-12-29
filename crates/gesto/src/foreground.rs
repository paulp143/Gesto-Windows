//! Finds out which app is in the foreground.

use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::PWSTR;

/// Longest executable path that is read, in UTF-16 units.
const PATH_CAPACITY: usize = 1024;

/// The key of the app that owns the foreground window, as returned by [`gesto_core::app_key`].
/// `None` if any step fails, for example because there is no foreground window.
pub fn foreground_app() -> Option<String> {
    // SAFETY: Has no preconditions.
    app_of(unsafe { GetForegroundWindow() })
}

/// The key of the app that owns `window`. `None` if the window does not exist or any step fails.
pub fn app_of(window: HWND) -> Option<String> {
    gesto_core::app_key(&path_of(window)?)
}

/// The full path of the program that owns `window`. `None` if any step fails.
pub(crate) fn path_of(window: HWND) -> Option<String> {
    let mut process_id = 0;
    // SAFETY: The pointer refers to a live local variable. An invalid window yields 0.
    let thread_id = unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
    if thread_id == 0 {
        return None;
    }
    image_path(process_id)
}

fn image_path(process_id: u32) -> Option<String> {
    let mut path = [0_u16; PATH_CAPACITY];
    let mut length = PATH_CAPACITY as u32;

    // SAFETY: Takes plain values. The handle is closed below on every path.
    let process =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }.ok()?;
    let path_pointer = PWSTR(path.as_mut_ptr());
    // SAFETY: The handle is open, and `length` is the capacity of the buffer behind the pointer.
    let result = unsafe {
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path_pointer, &mut length)
    };
    // SAFETY: The handle is open and not used afterwards.
    let _ = unsafe { CloseHandle(process) };

    result.ok()?;
    // On success `length` excludes the terminating zero.
    path.get(..length as usize).map(String::from_utf16_lossy)
}
