//! Finds out whether the setup installed the running Gesto. Only then can a new setup replace it.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, RRF_NOEXPAND, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::core::{HSTRING, w};

/// Where setup lists the installation. The ID is the `AppId` of installer/gesto.iss.
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{5D9F3A73-9210-4A69-95AA-DEEAFCEF4F92}_is1";
/// Longest folder that is read, in UTF-16 units.
const FOLDER_CAPACITY: usize = 1024;

/// Whether setup installed the program that is running. A copy in another folder is not.
pub fn is_installed() -> bool {
    std::env::current_exe().is_ok_and(|program| {
        program
            .parent()
            .is_some_and(|folder| is_installed_in(UNINSTALL_KEY, folder))
    })
}

/// Whether `key` of the current user names `folder` as the place of the installation.
fn is_installed_in(key: &str, folder: &Path) -> bool {
    let mut data = [0_u16; FOLDER_CAPACITY];
    let mut size = size_of_val(&data) as u32;
    // SAFETY: Both names are zero-terminated, and the pointers refer to live local variables of the
    // stated size.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            w!("InstallLocation"),
            RRF_RT_REG_SZ | RRF_NOEXPAND,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if read.is_err() {
        return false;
    }
    // The size is in bytes and counts the terminating zero.
    let length = (size as usize / size_of::<u16>()).saturating_sub(1);
    let folder: Vec<u16> = folder.as_os_str().encode_wide().collect();
    let listed = without_separator(&data[..length]);
    // Windows does not distinguish the case of paths.
    // SAFETY: Both slices are valid for their length.
    let order = unsafe { CompareStringOrdinal(listed, without_separator(&folder), true) };
    !listed.is_empty() && order == CSTR_EQUAL
}

/// Setup writes the folder with a separator at the end.
fn without_separator(path: &[u16]) -> &[u16] {
    path.strip_suffix(&[u16::from(b'\\')]).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Registry::{REG_SZ, RegDeleteTreeW, RegSetKeyValueW};

    use super::*;

    /// A key for one test, removed again by `Scratch::drop`.
    struct Scratch(String);

    impl Scratch {
        fn new(name: &str, location: &str) -> Self {
            let key = format!(r"Software\Gesto-Test\{name}.{}", std::process::id());
            let data: Vec<u16> = location.encode_utf16().chain([0]).collect();
            // SAFETY: Both names are zero-terminated, and the data is valid for the given length.
            let written = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &HSTRING::from(&key),
                    w!("InstallLocation"),
                    REG_SZ.0,
                    Some(data.as_ptr().cast()),
                    size_of_val(data.as_slice()) as u32,
                )
            };
            assert!(written.is_ok(), "the test key can be written");
            Self(key)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            // SAFETY: The name is zero-terminated.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&self.0)) };
        }
    }

    #[test]
    fn the_listed_folder_is_recognized() {
        let scratch = Scratch::new("installed", r"C:\Users\x\Programs\Gesto\");

        for folder in [
            r"C:\Users\x\Programs\Gesto",
            r"C:\Users\x\Programs\Gesto\",
            r"c:\users\X\programs\gesto",
        ] {
            assert!(is_installed_in(&scratch.0, Path::new(folder)), "{folder}");
        }
    }

    #[test]
    fn another_folder_is_not() {
        let scratch = Scratch::new("elsewhere", r"C:\Users\x\Programs\Gesto\");

        for folder in [r"C:\Users\x\Programs", r"C:\Users\x\Programs\Gesto2", ""] {
            assert!(!is_installed_in(&scratch.0, Path::new(folder)), "{folder}");
        }
    }

    #[test]
    fn a_missing_or_empty_entry_is_no_installation() {
        let scratch = Scratch::new("empty", "");

        assert!(!is_installed_in(&scratch.0, Path::new("")));
        assert!(!is_installed_in(
            r"Software\Gesto-Test\nothing",
            Path::new(r"C:\Gesto")
        ));
    }
}
