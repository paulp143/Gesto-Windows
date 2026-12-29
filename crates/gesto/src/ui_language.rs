//! The language of the user interface of Windows.

use windows::Win32::Globalization::GetUserDefaultUILanguage;

use crate::tray_menu::Language;

/// The language in which Gesto speaks to the user.
pub fn ui_language() -> Language {
    // SAFETY: Has no preconditions.
    Language::from_ui_language(unsafe { GetUserDefaultUILanguage() })
}
