//! Every text of the window, in German and English. The wording follows Gesto for macOS.

use gesto::tray_menu::Language;

/// Defines one function per text, so that a text without a translation does not compile.
macro_rules! texts {
    ($($name:ident: $german:literal, $english:literal;)+) => {
        $(
            #[doc = $english]
            pub fn $name(language: Language) -> &'static str {
                language.pick($german, $english)
            }
        )+

        #[cfg(test)]
        const ALL: &[fn(Language) -> &'static str] = &[$($name),+];
    };
}

texts! {
    window_title: "Gesto-Einstellungen", "Gesto Settings";
}

/// Shown when the window cannot open. `reason` comes from the system or the graphics library.
pub fn start_failure(language: Language, reason: &str) -> String {
    let what = language.pick(
        "Die Einstellungen konnten nicht geöffnet werden",
        "The settings could not be opened",
    );
    format!("{what}: {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_text_is_blank_or_padded() {
        for text in ALL {
            for language in [Language::German, Language::English] {
                let text = text(language);
                assert!(!text.is_empty());
                assert_eq!(text, text.trim());
            }
        }
    }

    #[test]
    fn a_start_failure_names_its_reason() {
        assert_eq!(
            start_failure(Language::English, "no adapter"),
            "The settings could not be opened: no adapter"
        );
        assert!(start_failure(Language::German, "x").ends_with(": x"));
    }
}
