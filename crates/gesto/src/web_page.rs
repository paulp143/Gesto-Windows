//! Opens a page on GitHub in the browser of the user. Gesto itself fetches nothing here.

use std::io;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

/// Every page that Gesto opens begins like this. Anything else could be a program.
const START: &str = "https://github.com/";

/// Opens `url` in the browser. Refuses everything that is not a page on GitHub.
pub fn open(url: &str) -> io::Result<()> {
    if !url.starts_with(START) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // SAFETY: The texts are zero-terminated and outlive the call, and the other arguments are
    // optional and not used.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Windows returns a value above 32 when the page was opened.
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_on_github_are_opened() {
        for url in [
            "",
            "calc.exe",
            r"C:\Windows\System32\calc.exe",
            "http://github.com/x",
            "https://github.com.example.org/x",
            "file:///C:/x",
        ] {
            let error = open(url).expect_err("it is refused");
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{url}");
        }
    }
}
