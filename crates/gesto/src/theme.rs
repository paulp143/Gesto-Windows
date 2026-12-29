//! Whether Windows is set to dark apps.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

/// Whether the user has chosen the dark mode for apps. Light if Windows does not say.
pub fn is_dark() -> bool {
    dark(apps_use_light_theme())
}

/// The value that Windows keeps for the choice. `None` if it is missing or not a number.
fn apps_use_light_theme() -> Option<u32> {
    let mut value = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: Both names are static, and the pointers refer to live local variables of the stated
    // size.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    read.is_ok().then_some(value)
}

fn dark(apps_use_light_theme: Option<u32>) -> bool {
    apps_use_light_theme == Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_zero_is_dark() {
        assert!(dark(Some(0)));
        assert!(!dark(Some(1)));
        assert!(!dark(None));
    }
}
