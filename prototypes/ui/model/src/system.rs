//! Windows queries that both settings windows need: the UI language and the open programs.
//! They are not part of either toolkit and are counted for neither.

use crate::text::Language;

#[cfg(windows)]
mod windows_queries {
    use std::ffi::c_void;
    use std::path::Path;

    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, TRUE};
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    };
    use windows::core::BOOL;

    use super::Language;

    /// The UI language of the user.
    pub fn ui_language() -> Language {
        // SAFETY: GetUserDefaultUILanguage takes no arguments and has no preconditions.
        let id = unsafe { GetUserDefaultUILanguage() };
        Language::from_ui_language(id)
    }

    /// Lowercase executable names of the visible top-level windows, without duplicates, sorted.
    pub fn open_programs() -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let parameter = LPARAM(std::ptr::from_mut(&mut names) as isize);
        // SAFETY: `collect_window` is called only during this call, while `names` is alive and
        // not otherwise used. EnumWindows runs the callback on this thread before it returns.
        let _ = unsafe { EnumWindows(Some(collect_window), parameter) };
        names.sort();
        names.dedup();
        names
    }

    /// Adds the program of one window to the list in `parameter`.
    unsafe extern "system" fn collect_window(window: HWND, parameter: LPARAM) -> BOOL {
        // SAFETY: the parameter is the pointer to `names` from `open_programs`, which is valid
        // during the call and not used elsewhere at the same time.
        let names = unsafe { &mut *(parameter.0 as *mut Vec<String>) };
        if let Some(name) = program_name(window) {
            names.push(name);
        }
        TRUE
    }

    /// The executable name of a visible, titled window that is not cloaked and not our own.
    fn program_name(window: HWND) -> Option<String> {
        // SAFETY: IsWindowVisible accepts any window handle and only reads its state.
        if !unsafe { IsWindowVisible(window) }.as_bool() {
            return None;
        }
        // SAFETY: GetWindowTextLengthW accepts any window handle and only reads its state.
        if unsafe { GetWindowTextLengthW(window) } == 0 {
            return None;
        }
        let mut cloaked: u32 = 0;
        // SAFETY: the buffer is a u32 and its size is given as 4 bytes, as DWMWA_CLOAKED requires.
        let attribute = unsafe {
            DwmGetWindowAttribute(
                window,
                DWMWA_CLOAKED,
                std::ptr::from_mut(&mut cloaked).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            )
        };
        if attribute.is_ok() && cloaked != 0 {
            return None;
        }
        let mut process_id = 0;
        // SAFETY: the process ID is written to a valid u32; a null thread ID is not requested.
        unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
        // SAFETY: GetCurrentProcessId has no arguments and no preconditions.
        if process_id == unsafe { GetCurrentProcessId() } {
            return None;
        }
        executable_of(process_id)
    }

    /// The lowercase file name of the executable of a process.
    fn executable_of(process_id: u32) -> Option<String> {
        // SAFETY: OpenProcess only reads the process; the handle is closed below.
        let process: HANDLE =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }.ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        // SAFETY: the buffer holds `length` UTF-16 units, and the length is updated in place.
        let queried = unsafe {
            QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_FORMAT(0),
                windows::core::PWSTR(buffer.as_mut_ptr()),
                &mut length,
            )
        };
        // SAFETY: the handle comes from OpenProcess above and is closed only once.
        let _ = unsafe { CloseHandle(process) };
        queried.ok()?;
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        let file_name = Path::new(&path).file_name()?.to_str()?;
        Some(file_name.to_lowercase())
    }
}

#[cfg(windows)]
pub use windows_queries::{open_programs, ui_language};

/// The UI language. Elsewhere the texts are English.
#[cfg(not(windows))]
pub fn ui_language() -> Language {
    Language::English
}

/// The open programs. Elsewhere there are none.
#[cfg(not(windows))]
pub fn open_programs() -> Vec<String> {
    Vec::new()
}
