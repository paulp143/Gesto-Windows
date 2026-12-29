//! The programs that have a window open, for the user to choose an app from.

use std::collections::{BTreeSet, HashSet};
use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, IsWindowVisible};
use windows::core::{BOOL, HSTRING, w};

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

    // A program with several windows is looked at only once.
    let paths: BTreeSet<String> = windows
        .into_iter()
        .filter(|window| is_shown(*window))
        .filter_map(path_of)
        .collect();
    let mut programs: Vec<Program> = paths
        .iter()
        .filter_map(|path| program(path))
        .filter(|program| !matches!(program.app.as_str(), "gesto.exe" | "gesto-settings.exe"))
        .collect();
    programs.sort_by_key(|program| (program.name.to_lowercase(), program.app.clone()));
    let mut seen = HashSet::new();
    programs.retain(|program| seen.insert(program.app.clone()));
    programs
}

/// The program in a file that the user chose.
pub fn program_at(path: &Path) -> Option<Program> {
    program(path.to_str()?)
}

/// The program with this path, named as it describes itself, else after its file.
fn program(path: &str) -> Option<Program> {
    let app = gesto_core::app_key(path)?;
    let name = match description(path) {
        Some(name) => name,
        None => Path::new(path).file_stem()?.to_str()?.to_owned(),
    };
    Some(Program { app, name })
}

/// The description in the version information of a file, such as `Google Chrome`.
fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: The path is zero-terminated and outlives the call.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    // Whole words, because the information holds numbers that have to be aligned.
    let mut information = vec![0_u32; (size as usize).div_ceil(size_of::<u32>())];
    let buffer = information.as_mut_ptr().cast::<c_void>();
    // SAFETY: The buffer has at least `size` bytes.
    unsafe { GetFileVersionInfoW(&path, None, size, buffer) }.ok()?;

    let translation = value(&information, w!(r"\VarFileInfo\Translation"))?;
    let [language, code_page] = *translation.first_chunk::<2>()?;
    let place = HSTRING::from(format!(
        r"\StringFileInfo\{language:04x}{code_page:04x}\FileDescription"
    ));
    let text = value(&information, windows::core::PCWSTR(place.as_ptr()))?;
    let text = String::from_utf16_lossy(text);
    let text = text.trim_matches(|character: char| character == '\0' || character.is_whitespace());
    let is_usable = !text.is_empty() && !text.chars().any(char::is_control);
    is_usable.then(|| text.to_owned())
}

/// The value at `place` in version information, as 16-bit units.
fn value(information: &[u32], place: windows::core::PCWSTR) -> Option<&[u16]> {
    let mut start = std::ptr::null_mut::<c_void>();
    let mut length = 0;
    let block = information.as_ptr().cast::<c_void>();
    // SAFETY: The block was filled by `GetFileVersionInfoW`, the place is zero-terminated, and
    // the pointers refer to live local variables.
    let found = unsafe { VerQueryValueW(block, place, &mut start, &mut length) };
    if !found.as_bool() || start.is_null() {
        return None;
    }
    // Windows gives the length of a text in characters, but that of other values in bytes. The
    // slice may therefore reach past such a value, but never past the block.
    let units = information.len() * 2;
    // SAFETY: Both pointers lie in the same block.
    let offset = unsafe { start.cast::<u16>().offset_from(block.cast::<u16>()) };
    let rest = units.checked_sub(usize::try_from(offset).ok()?)?;
    let length = (length as usize).min(rest);
    // SAFETY: The value starts in the block, is aligned to 16 bits, and is cut at its end. The
    // result borrows from `information`.
    Some(unsafe { std::slice::from_raw_parts(start.cast::<u16>(), length) })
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

    #[test]
    fn a_program_is_named_as_it_describes_itself() {
        let windows = std::env::var_os("WINDIR").expect("Windows names its folder");
        let path = Path::new(&windows).join("explorer.exe");

        let program = program_at(&path).expect("Explorer is there");

        assert_eq!(program.app, "explorer.exe");
        assert!(!program.name.is_empty());
        assert_ne!(program.name, "explorer");
    }

    #[test]
    fn a_file_without_a_description_has_none() {
        assert_eq!(description(r"C:\does\not\exist.exe"), None);
    }
}
