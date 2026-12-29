//! The programs that have a window open, for the user to choose an app from.

use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, IsWindowVisible};
use windows::core::BOOL;

use crate::foreground::path_of;

/// A program that the user can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The key of the app: the name of its file, in lower case.
    pub app: String,
    /// The name to show.
    pub name: String,
}

/// The programs with a visible window, by name and without repeats. Gesto itself is left out.
pub fn open_programs() -> Vec<Program> {
    let mut windows: Vec<HWND> = Vec::new();
    let parameter = LPARAM(std::ptr::from_mut(&mut windows) as isize);
    // SAFETY: The callback runs only during this call, while `windows` is alive and not used
    // otherwise.
    let _ = unsafe { EnumWindows(Some(collect), parameter) };

    let mut programs: Vec<Program> = windows
        .into_iter()
        .filter(|window| is_shown(*window))
        .filter_map(path_of)
        .filter_map(|path| program(&path))
        .filter(|program| !matches!(program.app.as_str(), "gesto.exe" | "gesto-settings.exe"))
        .collect();
    programs.sort_by_key(|program| (program.name.to_lowercase(), program.app.clone()));
    programs.dedup_by(|left, right| left.app == right.app);
    programs
}

/// The program with this path, named after its file.
fn program(path: &str) -> Option<Program> {
    let name = Path::new(path).file_stem()?.to_str()?;
    Some(Program {
        app: gesto_core::app_key(path)?,
        name: name.to_owned(),
    })
}

/// Adds a window to the list in `parameter`.
unsafe extern "system" fn collect(window: HWND, parameter: LPARAM) -> BOOL {
    // SAFETY: The parameter points to the list in `open_programs`, which is alive during the call
    // and not used at the same time.
    let windows = unsafe { &mut *(parameter.0 as *mut Vec<HWND>) };
    windows.push(window);
    TRUE
}

/// Whether the user can see the window. Windows keeps hidden windows of Store apps that count as
/// visible; they are cloaked.
fn is_shown(window: HWND) -> bool {
    // SAFETY: Takes any window handle.
    if !unsafe { IsWindowVisible(window) }.as_bool() {
        return false;
    }
    // SAFETY: Takes any window handle.
    if unsafe { GetWindowTextLengthW(window) } == 0 {
        return false;
    }
    let mut cloaked = 0_u32;
    let value = std::ptr::from_mut(&mut cloaked).cast::<c_void>();
    let size = size_of::<u32>() as u32;
    // SAFETY: The pointer refers to a live local variable of the stated size.
    let known = unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED, value, size) };
    known.is_err() || cloaked == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_named_after_its_file() {
        assert_eq!(
            program(r"C:\Program Files\Tool\MyTool.exe"),
            Some(Program {
                app: "mytool.exe".to_owned(),
                name: "MyTool".to_owned(),
            })
        );
        assert_eq!(program(""), None);
    }

    #[test]
    fn open_programs_are_listed_once_and_without_gesto() {
        let programs = open_programs();

        for (index, program) in programs.iter().enumerate() {
            assert_eq!(program.app, program.app.to_lowercase());
            assert!(!program.app.starts_with("gesto"));
            assert!(
                programs[index + 1..]
                    .iter()
                    .all(|other| other.app != program.app)
            );
        }
    }
}
