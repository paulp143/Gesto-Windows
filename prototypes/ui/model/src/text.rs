//! German and English texts. The language follows the Windows UI language.

use gesto_core::{BoundAction, GestureAction, KeyCombination, ShortcutKey, SpecialKey};

use crate::bindings::{BindError, arrow};
use crate::shortcut::ShortcutError;

/// The language of every text the user sees.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    /// Used when Windows is set to any German variant.
    German,
    /// Used for every other language.
    English,
}

impl Language {
    /// From a Windows language ID: German for every German variant, otherwise English. The same
    /// rule as the tray menu of Gesto.
    pub fn from_ui_language(id: u16) -> Self {
        // The low ten bits name the language, the rest the region.
        const GERMAN: u16 = 0x07;
        if id & 0x03FF == GERMAN {
            Self::German
        } else {
            Self::English
        }
    }
}

/// A fixed text of the settings windows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Text {
    /// Window title.
    WindowTitle,
    /// Heading of the list.
    Gestures,
    /// Heading of the list of apps.
    Apps,
    /// Note that nothing is saved.
    PreviewOnly,
    /// Button that adds a gesture.
    AddGesture,
    /// Button that changes the selected gesture.
    ChangeGesture,
    /// Button that deletes the selected gesture.
    DeleteGesture,
    /// Button that opens the list of open programs.
    AddApp,
    /// Heading of the open programs.
    OpenPrograms,
    /// Button that adds the selected open program.
    Add,
    /// Button that goes back.
    Back,
    /// Title of the editor for a new gesture.
    NewGesture,
    /// Title of the editor for a changed gesture.
    EditGesture,
    /// Caption of the drawing field.
    DrawHere,
    /// Button that removes the last direction.
    RemoveLast,
    /// Caption of the preview.
    Preview,
    /// Caption of the action choice.
    Action,
    /// Button that starts recording a shortcut.
    RecordShortcut,
    /// Shown while a shortcut is recorded.
    RecordingHint,
    /// Button that saves the gesture.
    Save,
    /// Button that cancels.
    Cancel,
    /// Title of the delete confirmation.
    ConfirmDeleteTitle,
    /// Question of the delete confirmation.
    ConfirmDeleteQuestion,
    /// Answer that confirms.
    Yes,
    /// Answer that refuses.
    No,
    /// Name of the Control key.
    Control,
    /// Name of the Alt key.
    Alt,
    /// Name of the Shift key.
    Shift,
    /// Name of the Windows key.
    WindowsKey,
    /// Name of the space bar.
    SpaceKey,
    /// Name of the Backspace key.
    BackspaceKey,
    /// Name of the Page Up key.
    PageUpKey,
    /// Name of the Page Down key.
    PageDownKey,
    /// Name of the Escape key.
    EscapeKey,
    /// Name of an action that this prototype cannot show.
    OtherAction,
    /// Message: no action is chosen yet.
    ChooseAction,
    /// Message: the gesture is empty.
    NoDirection,
    /// Message: the gesture is already bound. The name of the action follows.
    AlreadyBound,
    /// Message: the key needs Ctrl.
    NeedsControl,
    /// Message: punctuation keys are refused.
    Punctuation,
    /// Message: Ctrl with Alt and a key is AltGr.
    AltGr,
    /// Message: the key cannot be used.
    UnsupportedKey,
}

/// The text in the language.
pub fn text(language: Language, text: Text) -> &'static str {
    let (german, english) = match text {
        Text::WindowTitle => ("Gesto-Einstellungen (Vorschau)", "Gesto Settings (preview)"),
        Text::Gestures => ("Globale Gesten", "Global gestures"),
        Text::Apps => ("Apps", "Apps"),
        Text::PreviewOnly => (
            "Nur Vorschau: Nichts wird gespeichert.",
            "Preview only: nothing is saved.",
        ),
        Text::AddGesture => ("Geste hinzufügen", "Add gesture"),
        Text::ChangeGesture => ("Ändern", "Change"),
        Text::DeleteGesture => ("Löschen", "Delete"),
        Text::AddApp => ("App hinzufügen", "Add app"),
        Text::OpenPrograms => ("Geöffnete Programme", "Open programs"),
        Text::Add => ("Hinzufügen", "Add"),
        Text::Back => ("Zurück", "Back"),
        Text::NewGesture => ("Neue Geste", "New gesture"),
        Text::EditGesture => ("Geste ändern", "Change gesture"),
        Text::DrawHere => (
            "Mit der linken Maustaste hier zeichnen",
            "Draw here with the left mouse button",
        ),
        Text::RemoveLast => ("Letzte Richtung entfernen", "Remove last direction"),
        Text::Preview => ("Vorschau", "Preview"),
        Text::Action => ("Aktion", "Action"),
        Text::RecordShortcut => ("Kürzel aufnehmen", "Record shortcut"),
        Text::RecordingHint => (
            "Drücke jetzt das Kürzel. Esc bricht ab.",
            "Press the shortcut now. Esc cancels.",
        ),
        Text::Save => ("Speichern", "Save"),
        Text::Cancel => ("Abbrechen", "Cancel"),
        Text::ConfirmDeleteTitle => ("Löschen bestätigen", "Confirm deletion"),
        Text::ConfirmDeleteQuestion => ("Diese Geste löschen?", "Delete this gesture?"),
        Text::Yes => ("Ja", "Yes"),
        Text::No => ("Nein", "No"),
        Text::Control => ("Strg", "Ctrl"),
        Text::Alt => ("Alt", "Alt"),
        Text::Shift => ("Umschalt", "Shift"),
        Text::WindowsKey => ("Win", "Win"),
        Text::SpaceKey => ("Leertaste", "Space"),
        Text::BackspaceKey => ("Rücktaste", "Backspace"),
        Text::PageUpKey => ("Bild auf", "Page Up"),
        Text::PageDownKey => ("Bild ab", "Page Down"),
        Text::EscapeKey => ("Esc", "Esc"),
        Text::OtherAction => ("Andere Aktion", "Other action"),
        Text::ChooseAction => ("Wähle zuerst eine Aktion.", "Choose an action first."),
        Text::NoDirection => (
            "Zeichne zuerst eine Geste mit mindestens einer Richtung.",
            "Draw a gesture with at least one direction first.",
        ),
        Text::AlreadyBound => (
            "Diese Geste ist schon belegt mit:",
            "This gesture is already bound to:",
        ),
        Text::NeedsControl => (
            "Ein Kürzel mit Buchstabe oder Zahl braucht Strg.",
            "A shortcut with a letter or digit needs Ctrl.",
        ),
        Text::Punctuation => (
            "Satzzeichen lassen sich nicht zuverlässig senden.",
            "Punctuation keys cannot be sent reliably.",
        ),
        Text::AltGr => (
            "Strg+Alt mit einer Taste ist AltGr und wird nicht gesendet.",
            "Ctrl+Alt with a key is AltGr and cannot be sent.",
        ),
        Text::UnsupportedKey => (
            "Diese Taste lässt sich nicht als Kürzel verwenden.",
            "This key cannot be used in a shortcut.",
        ),
    };
    match language {
        Language::German => german,
        Language::English => english,
    }
}

/// Picks the German or the English word.
fn pick(language: Language, german: &'static str, english: &'static str) -> &'static str {
    match language {
        Language::German => german,
        Language::English => english,
    }
}

/// The name of one of the built-in actions.
fn built_in_name(language: Language, action: GestureAction) -> &'static str {
    match action {
        GestureAction::Back => pick(language, "Zurück", "Back"),
        GestureAction::Forward => pick(language, "Vor", "Forward"),
        GestureAction::Undo => pick(language, "Rückgängig", "Undo"),
        GestureAction::Redo => pick(language, "Wiederholen", "Redo"),
        GestureAction::CloseTab => pick(language, "Tab schließen", "Close tab"),
        GestureAction::ReopenTab => pick(language, "Tab wieder öffnen", "Reopen tab"),
        _ => text(language, Text::OtherAction),
    }
}

/// The name of an action as the list shows it.
pub fn action_name(language: Language, action: &BoundAction) -> String {
    match action {
        BoundAction::BuiltIn(action) => built_in_name(language, *action).to_owned(),
        BoundAction::Custom(custom) => shortcut_label(language, &custom.keys),
        _ => text(language, Text::OtherAction).to_owned(),
    }
}

/// A shortcut such as `Strg+Umschalt+T`, with the names of the language.
pub fn shortcut_label(language: Language, keys: &KeyCombination) -> String {
    let modifiers = keys.modifiers();
    let mut parts = Vec::new();
    if modifiers.command {
        parts.push(text(language, Text::WindowsKey));
    }
    if modifiers.control {
        parts.push(text(language, Text::Control));
    }
    if modifiers.option {
        parts.push(text(language, Text::Alt));
    }
    if modifiers.shift {
        parts.push(text(language, Text::Shift));
    }
    let key = match keys.key() {
        ShortcutKey::Character(character) => character.to_ascii_uppercase().to_string(),
        ShortcutKey::Special(special) => special_name(language, special).to_owned(),
    };
    parts.push(&key);
    parts.join("+")
}

fn special_name(language: Language, special: SpecialKey) -> &'static str {
    match special {
        SpecialKey::LeftArrow => "←",
        SpecialKey::RightArrow => "→",
        SpecialKey::UpArrow => "↑",
        SpecialKey::DownArrow => "↓",
        SpecialKey::Tab => "Tab",
        SpecialKey::Space => text(language, Text::SpaceKey),
        SpecialKey::Escape => text(language, Text::EscapeKey),
        SpecialKey::PageUp => text(language, Text::PageUpKey),
        SpecialKey::PageDown => text(language, Text::PageDownKey),
        SpecialKey::Home => pick(language, "Pos1", "Home"),
        SpecialKey::End => pick(language, "Ende", "End"),
        SpecialKey::Backspace => text(language, Text::BackspaceKey),
    }
}

/// The message for a refused binding.
pub fn bind_message(language: Language, error: &BindError) -> String {
    match error {
        BindError::Empty => text(language, Text::NoDirection).to_owned(),
        BindError::AlreadyBound(action) => format!(
            "{} {}",
            text(language, Text::AlreadyBound),
            action_name(language, action)
        ),
    }
}

/// The message for a refused shortcut.
pub fn shortcut_message(language: Language, error: ShortcutError) -> &'static str {
    let text_id = match error {
        ShortcutError::UnsupportedKey => Text::UnsupportedKey,
        ShortcutError::NeedsControl => Text::NeedsControl,
        ShortcutError::Punctuation => Text::Punctuation,
        ShortcutError::AltGr => Text::AltGr,
    };
    text(language, text_id)
}

/// The arrows of a gesture, one per direction, such as `← ↑`.
pub fn arrows(gesture: &gesto_core::Gesture) -> String {
    gesture
        .directions()
        .iter()
        .map(|&direction| arrow(direction).to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use gesto_core::{Direction, Gesture, KeyCombination, ShortcutModifiers};

    use super::*;

    #[test]
    fn german_variants_give_german() {
        for id in [0x0407, 0x0C07, 0x0807, 0x0007] {
            assert_eq!(Language::from_ui_language(id), Language::German);
        }
    }

    #[test]
    fn other_languages_give_english() {
        for id in [0x0409, 0x040C, 0x0000] {
            assert_eq!(Language::from_ui_language(id), Language::English);
        }
    }

    #[test]
    fn arrows_are_listed_in_drawing_order() {
        let gesture = Gesture::new([Direction::Left, Direction::Up]);
        assert_eq!(arrows(&gesture), "← ↑");
    }

    #[test]
    fn shortcut_label_names_modifiers_in_order() {
        let modifiers = ShortcutModifiers {
            shift: true,
            control: true,
            ..ShortcutModifiers::default()
        };
        let keys = KeyCombination::new(ShortcutKey::Character('t'), modifiers).unwrap();
        assert_eq!(shortcut_label(Language::English, &keys), "Ctrl+Shift+T");
        assert_eq!(shortcut_label(Language::German, &keys), "Strg+Umschalt+T");
    }
}
