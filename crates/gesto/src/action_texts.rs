//! The names of actions and gestures, for the HUD and the settings window. The wording follows
//! Gesto for macOS.

use gesto_core::{BoundAction, Direction, Gesture, GestureAction, SystemFunction};

use crate::tray_menu::Language;

/// The name of a built-in action.
pub fn built_in(language: Language, action: GestureAction) -> &'static str {
    use GestureAction::*;

    let (german, english) = match action {
        Back => ("Zurück", "Back"),
        Forward => ("Vorwärts", "Forward"),
        Undo => ("Rückgängig", "Undo"),
        Redo => ("Wiederholen", "Redo"),
        CloseTab => ("Tab schließen", "Close Tab"),
        ReopenTab => ("Tab wieder öffnen", "Reopen Tab"),
        CloseWindow => ("Fenster schließen", "Close Window"),
        HideApp => ("App ausblenden", "Hide App"),
        OpenSettings => ("Einstellungen öffnen", "Open Settings"),
        OpenAppMenu => ("App-Menü öffnen", "Open App Menu"),
        SearchMenu => ("Such-Menü öffnen", "Open Search Menu"),
        AppFunctionMenu => ("App-Funktionsmenü öffnen", "Open App Function Menu"),
        QuitApp => ("App beenden", "Quit App"),
        NewWindow => ("Neues Fenster", "New Window"),
        Save => ("Speichern", "Save"),
        SaveAs => ("Speichern unter", "Save As"),
        NewFolder => ("Neuer Ordner", "New Folder"),
        Rename => ("Umbenennen", "Rename"),
        SelectAll => ("Alles auswählen", "Select All"),
        Copy => ("Kopieren", "Copy"),
        Paste => ("Einfügen", "Paste"),
        Cut => ("Ausschneiden", "Cut"),
        Italic => ("Kursiv", "Italic"),
        ToggleSidebar => ("Seitenleiste ein/aus", "Toggle Sidebar"),
        OpenHelp => ("Hilfe-Fenster", "Help Window"),
        Spotlight => ("Spotlight", "Spotlight"),
        Find => ("Suche in der App", "Find in App"),
        SwitchApp => ("App wechseln", "Switch App"),
        Screenshot => ("Screenshot", "Screenshot"),
        OpenGestoSettings => ("Gesto-Einstellungen öffnen", "Open Gesto Settings"),
    };
    language.pick(german, english)
}

/// The name of whatever a gesture triggers.
pub fn bound(language: Language, action: &BoundAction) -> String {
    use SystemFunction::*;

    match action {
        BoundAction::BuiltIn(action) => built_in(language, *action).to_owned(),
        BoundAction::Custom(action) => action.title.clone(),
        BoundAction::System(function) => {
            let (german, english) = match function {
                VolumeUp => ("Lautstärke erhöhen", "Volume Up"),
                VolumeDown => ("Lautstärke verringern", "Volume Down"),
                ToggleMute => ("Ton aus/ein", "Mute On/Off"),
                BrightnessUp => ("Helligkeit erhöhen", "Brightness Up"),
                BrightnessDown => ("Helligkeit verringern", "Brightness Down"),
                MissionControl => ("Mission Control", "Mission Control"),
                PlayPause => ("Play/Pause", "Play/Pause"),
            };
            language.pick(german, english).to_owned()
        }
        BoundAction::ActivateApp(app) => {
            let what = language.pick("App aktivieren", "Activate App");
            format!("{what}: {}", app.name)
        }
    }
}

/// The arrow of a direction.
pub fn arrow_of(direction: Direction) -> char {
    match direction {
        Direction::Up => '↑',
        Direction::Down => '↓',
        Direction::Left => '←',
        Direction::Right => '→',
    }
}

/// The arrows of a gesture.
pub fn arrows(gesture: &Gesture) -> String {
    let arrows: Vec<String> = gesture
        .directions()
        .iter()
        .map(|direction| arrow_of(*direction).to_string())
        .collect();
    arrows.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_follow_the_directions() {
        let gesture = Gesture::new([Direction::Up, Direction::Left]);

        assert_eq!(arrows(&gesture), "↑ ←");
    }

    #[test]
    fn an_action_is_named_in_both_languages() {
        let back = BoundAction::BuiltIn(GestureAction::Back);

        assert_eq!(bound(Language::German, &back), "Zurück");
        assert_eq!(bound(Language::English, &back), "Back");
    }
}
