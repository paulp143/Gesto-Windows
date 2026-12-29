//! Every text of the window, in German and English. The wording follows Gesto for macOS.

use gesto::tray_menu::Language;
use gesto_core::TriggerButton;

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
    tab_general: "Allgemein", "General";
    tab_appearance: "Darstellung", "Appearance";
    tab_gestures: "Gesten", "Gestures";
    tab_apps: "Apps", "Apps";
    tab_blocked: "Gesperrt", "Blocked";
    sample_note: "Vorschau: Änderungen werden nicht gespeichert.", "Preview: changes are not saved.";
    close: "Schließen", "Close";
    reset: "Auf Standard zurücksetzen", "Reset to default";
    recognize: "Gesten erkennen", "Recognize gestures";
    recognize_hint: "Ausgeschaltet erkennt Gesto keine Gesten, und die Maustasten verhalten sich wie ohne Gesto.", "When off, Gesto recognizes no gestures, and the mouse buttons behave as without Gesto.";
    trigger: "Auslöser", "Trigger";
    trigger_hint: "Diese Maustaste halten und ziehen. Ein Klick ohne Strich wirkt wie gewohnt.", "Hold this mouse button and drag. A click without a stroke works as usual.";
    trigger_keys: "Zusatztasten", "Modifier keys";
    trigger_keys_hint: "Müssen beim Drücken der Maustaste gehalten werden. Die linke Taste braucht mindestens eine.", "Must be held while the mouse button is pressed. The left button needs at least one.";
    trigger_alt_hint: "Manche Apps zeigen bei Alt die Tastenhinweise ihres Menüs. Strg oder Umschalt ist die sicherere Wahl.", "Some apps show the key hints of their menu on Alt. Ctrl or Shift is the safer choice.";
    login: "Anmeldung", "Login";
    launch_at_login: "Bei Anmeldung starten", "Launch at login";
    key_control: "Strg", "Ctrl";
    key_shift: "Umschalt", "Shift";
    key_alt: "Alt", "Alt";
    line: "Linie", "Line";
    line_width: "Breite", "Width";
    line_color: "Farbe", "Color";
    color_accent: "Akzentfarbe von Windows", "Windows accent color";
    color_custom: "Eigene Farbe", "Custom color";
    arrow: "Pfeil an der Spitze", "Arrow at the tip";
    arrow_hint: "Zeigt die Richtung der Bewegung.", "Shows the direction of movement.";
    arrow_size: "Pfeilgröße", "Arrow size";
    recognition: "Erkennung", "Recognition";
    tolerance: "Toleranz", "Tolerance";
    tolerance_hint: "Strecke, die die Maus zurücklegen muss, bevor eine neue Richtung zählt. Kürzere Bewegungen gelten als Klick.", "Distance the mouse must travel before a new direction counts. Shorter movements count as a click.";
    tolerance_steps: "Stufe", "Step";
    low: "Niedrig", "Low";
    medium: "Mittel", "Medium";
    high: "Hoch", "High";
}

/// Shown when the window cannot open. `reason` comes from the system or the graphics library.
pub fn start_failure(language: Language, reason: &str) -> String {
    let what = language.pick(
        "Die Einstellungen konnten nicht geöffnet werden",
        "The settings could not be opened",
    );
    format!("{what}: {reason}")
}

/// The name of a mouse button.
pub fn button(language: Language, button: TriggerButton) -> &'static str {
    match button {
        TriggerButton::Left => language.pick("Linke Maustaste", "Left button"),
        TriggerButton::Right => language.pick("Rechte Maustaste", "Right button"),
        TriggerButton::Middle => language.pick("Mausrad drücken", "Middle button"),
        TriggerButton::X1 => language.pick("Seitentaste zurück", "Back side button"),
        TriggerButton::X2 => language.pick("Seitentaste vor", "Forward side button"),
    }
}

/// A length, such as `4 px`.
pub fn pixels(value: u32) -> String {
    format!("{value} px")
}

/// A share, such as `120 %` in German and `120%` in English.
pub fn percent(language: Language, value: u32) -> String {
    match language {
        Language::German => format!("{value} %"),
        Language::English => format!("{value}%"),
    }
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

    #[test]
    fn percent_follows_the_language() {
        assert_eq!(percent(Language::German, 120), "120 %");
        assert_eq!(percent(Language::English, 120), "120%");
    }
}
