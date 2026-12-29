//! Every text of the window, in German and English. The wording follows Gesto for macOS.

use gesto::tray_menu::Language;
use gesto_core::{
    BoundAction, Direction, Gesture, GestureAction, GestureRow, KeyCombination, Refusal, RowState,
    ShortcutKey, ShortcutProblem, SpecialKey, SystemFunction, TriggerButton, windows_shortcut,
};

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
    unusable_file: "settings.json ist beschädigt oder gesperrt. Du siehst den letzten gültigen Stand oder, wenn es keinen gibt, die Standardwerte. Ist die Datei beschädigt, ersetzt die nächste Änderung sie durch diesen Stand und hebt das Original als settings.json.invalid auf.", "settings.json is damaged or locked. You see the last valid settings or, if there are none, the defaults. If the file is damaged, the next change replaces it with these settings and keeps the original as settings.json.invalid.";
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
    search_hint: "Gesten suchen (z. B. ↓→, rechts, Zurück)", "Search gestures (e.g. ↓→, right, Back)";
    no_results: "Keine passenden Gesten", "No matching gestures";
    global_gestures: "Globale Gesten", "Global gestures";
    global_hint: "Diese Gesten gelten in jeder App. Eine Geste im Profil einer App geht dort vor.", "These gestures apply in every app. A gesture in the profile of an app takes precedence there.";
    paused_hint: "Gesten sind unter „Allgemein“ ausgeschaltet. Die Einstellungen hier gelten, sobald Gesten wieder erkannt werden.", "Gestures are switched off under “General”. The settings here apply once gestures are recognized again.";
    new_gesture: "Neue Geste", "New gesture";
    change_gesture: "Geste ändern", "Change gesture";
    delete_gesture: "Geste löschen", "Delete gesture";
    delete_gesture_question: "Geste löschen?", "Delete gesture?";
    delete: "Löschen", "Delete";
    cancel: "Abbrechen", "Cancel";
    save: "Sichern", "Save";
    draw_here: "Hier mit gedrückter linker Maustaste zeichnen", "Hold the left mouse button and draw here";
    not_recognized: "Nicht erkannt, bitte noch einmal zeichnen.", "Not recognized, please draw again.";
    remove_last: "Letzte entfernen", "Remove last";
    action: "Aktion", "Action";
    choose_action: "Aktion wählen", "Choose action";
    group_actions: "Aktionen", "Actions";
    group_user_shortcuts: "Eigene Kürzel", "Custom shortcuts";
    group_profile_shortcuts: "Kürzel des Profils", "Profile shortcuts";
    record: "Kürzel aufnehmen", "Record shortcut";
    recording: "Tasten drücken …", "Press keys …";
    recording_hint: "Drücke jetzt die Tastenkombination. Escape bricht ab. Kombinationen, die Windows selbst benutzt, kommen hier nicht an.", "Press the key combination now. Escape cancels. Combinations that Windows uses itself do not arrive here.";
    name: "Name", "Name";
    action_is_off: "Diese Aktion ist ausgeschaltet. Die Geste wirkt erst, wenn du sie wieder einschaltest.", "This action is switched off. The gesture works once you switch it on again.";
    user_shortcuts: "Eigene Tastenkürzel", "Custom keyboard shortcuts";
    user_shortcuts_hint: "Ein gelöschtes Kürzel verschwindet auch von allen Gesten, die es benutzen.", "A deleted shortcut also disappears from every gesture that uses it.";
    no_shortcuts: "Noch keine eigenen Kürzel.", "No custom shortcuts yet.";
    add_shortcut: "Kürzel hinzufügen", "Add shortcut";
    delete_shortcut: "Kürzel löschen", "Delete shortcut";
    missing_shortcut: "Kürzel nicht gefunden", "Shortcut not found";
    unsupported: "Unter Windows nicht verfügbar", "Not available on Windows";
    switched_off: "Ausgeschaltet", "Switched off";
    add_app: "App hinzufügen", "Add app";
    remove_app: "App entfernen", "Remove app";
    remove: "Entfernen", "Remove";
    choose_app: "App auswählen", "Choose app";
    choose_app_hint: "Diese Programme sind gerade offen. Fehlt eins, öffne es und komm hierher zurück.", "These programs are open right now. If one is missing, open it and come back here.";
    no_programs: "Kein Programm offen.", "No program open.";
    other_program: "Andere .exe wählen …", "Choose another .exe …";
    add: "Hinzufügen", "Add";
    apps_hint: "Die Gesten eines Profils gelten nur in dieser App und ersetzen dort die globale Geste mit denselben Richtungen. Alle anderen globalen Gesten wirken weiter.", "The gestures of a profile apply only in this app and replace the global gesture with the same directions there. All other global gestures keep working.";
    no_apps: "Noch keine Apps. Füge eine hinzu.", "No apps yet. Add one.";
    bundled: "mitgeliefert", "bundled";
    bundled_changed: "mitgeliefert, geändert", "bundled, changed";
    bundled_off: "mitgeliefert, aus", "bundled, off";
    own_profile: "eigenes Profil", "own profile";
    profile_enabled: "Profil aktiv", "Profile enabled";
    profile_off: "Profil aus: In dieser App gelten nur die globalen Gesten.", "Profile off: only the global gestures apply in this app.";
    reset_profile: "Auf Standard zurücksetzen …", "Reset to default …";
    reset_action: "Zurücksetzen", "Reset";
    reset_profile_text: "Alle geänderten, hinzugefügten und entfernten Gesten dieses Profils gehen verloren. Das Profil wird wieder eingeschaltet.", "All changed, added and removed gestures of this profile are lost. The profile is switched on again.";
    delete_profile: "Profil löschen …", "Delete profile …";
    delete_profile_text: "Die Gesten dieses Profils gehen verloren. In der App gelten danach wieder die globalen Gesten.", "The gestures of this profile are lost. The global gestures apply in the app again.";
    blocked_hint: "In gesperrten Apps erkennt Gesto keine Gesten. Der Auslöser geht dort direkt an die App. Ausgeschaltete Einträge bleiben in der Liste, sperren aber nichts.", "In blocked apps Gesto recognizes no gestures. The trigger goes straight to the app. Entries that are switched off stay in the list but block nothing.";
    no_blocked: "Keine gesperrten Apps.", "No blocked apps.";
    unblock_text: "Gesto erkennt in dieser App danach wieder Gesten.", "Gesto recognizes gestures in this app again.";
}

/// Shown when the window cannot open. `reason` comes from the system or the graphics library.
pub fn start_failure(language: Language, reason: &str) -> String {
    let what = language.pick(
        "Die Einstellungen konnten nicht geöffnet werden",
        "The settings could not be opened",
    );
    format!("{what}: {reason}")
}

/// Shown when Windows could not write the settings file.
pub fn save_failure(language: Language, code: i32) -> String {
    let what = language.pick(
        "Die Änderung konnte nicht gespeichert werden",
        "The change could not be saved",
    );
    let error = language.pick("Fehler", "error");
    format!("{what} ({error} 0x{code:08X}).")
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

/// The name of the action of a gesture in a list.
pub fn row_title(language: Language, row: &GestureRow) -> String {
    match &row.action {
        Some(action) => bound(language, action),
        None => missing_shortcut(language).to_owned(),
    }
}

/// The line below that name: the keys, or why the gesture does nothing.
pub fn row_detail(language: Language, row: &GestureRow) -> String {
    match row.state {
        RowState::Unsupported => unsupported(language).to_owned(),
        RowState::SwitchedOff => switched_off(language).to_owned(),
        RowState::Active => match &row.action {
            Some(BoundAction::BuiltIn(action)) => {
                windows_shortcut(*action).map_or_else(String::new, |keys| shortcut(language, &keys))
            }
            Some(BoundAction::Custom(action)) => shortcut(language, &action.keys),
            _ => String::new(),
        },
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

/// A shortcut as Windows programs write it, such as `Strg+Umschalt+T`.
pub fn shortcut(language: Language, keys: &KeyCombination) -> String {
    let modifiers = keys.modifiers();
    let mut parts = Vec::new();
    if modifiers.control || modifiers.command {
        parts.push(key_control(language).to_owned());
    }
    if modifiers.option {
        parts.push(key_alt(language).to_owned());
    }
    if modifiers.shift {
        parts.push(key_shift(language).to_owned());
    }
    parts.push(match keys.key() {
        ShortcutKey::Character(character) => character.to_uppercase().to_string(),
        ShortcutKey::Special(key) => special_key(language, key).to_owned(),
    });
    parts.join("+")
}

fn special_key(language: Language, key: SpecialKey) -> &'static str {
    match key {
        SpecialKey::LeftArrow => "←",
        SpecialKey::RightArrow => "→",
        SpecialKey::UpArrow => "↑",
        SpecialKey::DownArrow => "↓",
        SpecialKey::Tab => "Tab",
        SpecialKey::Escape => "Esc",
        SpecialKey::Space => language.pick("Leertaste", "Space"),
        SpecialKey::PageUp => language.pick("Bild auf", "Page Up"),
        SpecialKey::PageDown => language.pick("Bild ab", "Page Down"),
        SpecialKey::Home => language.pick("Pos1", "Home"),
        SpecialKey::End => language.pick("Ende", "End"),
        SpecialKey::Backspace => language.pick("Rücktaste", "Backspace"),
    }
}

/// Why a key press was not taken while recording.
pub fn shortcut_problem(language: Language, problem: ShortcutProblem) -> &'static str {
    match problem {
        ShortcutProblem::UnsupportedKey => language.pick(
            "Diese Taste geht nicht. Erlaubt sind Buchstaben, Ziffern, Pfeiltasten, Tab, Leertaste, Rücktaste, Bild auf/ab, Pos1 und Ende.",
            "This key does not work. Letters, digits, arrow keys, Tab, Space, Backspace, Page Up/Down, Home and End are allowed.",
        ),
        ShortcutProblem::NeedsControl => language.pick(
            "Diese Taste braucht Strg. Halte Strg dazu gedrückt.",
            "This key needs Ctrl. Hold Ctrl with it.",
        ),
        ShortcutProblem::Punctuation => language.pick(
            "Satzzeichen kann Gesto unter Windows noch nicht senden.",
            "Gesto cannot send punctuation on Windows yet.",
        ),
        ShortcutProblem::AltGr => language.pick(
            "Strg und Alt zusammen sind für Windows AltGr. Lass eine der beiden Tasten weg.",
            "Ctrl and Alt together are AltGr for Windows. Leave one of them out.",
        ),
    }
}

/// Why a change was not made.
pub fn refusal(language: Language, refusal: &Refusal) -> String {
    let text = match refusal {
        Refusal::Unreadable => language.pick(
            "Die Einstellungsdatei kann gerade nicht gelesen werden. Nichts wurde geändert.",
            "The settings file cannot be read right now. Nothing was changed.",
        ),
        Refusal::EmptyGesture => {
            language.pick("Zeichne zuerst eine Geste.", "Draw a gesture first.")
        }
        Refusal::GestureTooLong { maximum } => {
            return match language {
                Language::German => format!("Zu viele Richtungen (höchstens {maximum})."),
                Language::English => format!("Too many directions (at most {maximum})."),
            };
        }
        Refusal::GestureTaken { action } => {
            let title = match action {
                Some(action) => bound(language, action),
                None => missing_shortcut(language).to_owned(),
            };
            return match language {
                Language::German => {
                    format!("Diese Geste ist bereits belegt mit „{title}“. Nichts wurde geändert.")
                }
                Language::English => {
                    format!("This gesture is already bound to “{title}”. Nothing was changed.")
                }
            };
        }
        Refusal::GestureGone => language.pick(
            "Diese Geste gibt es nicht mehr. Sie wurde inzwischen gelöscht.",
            "This gesture no longer exists. It has been deleted in the meantime.",
        ),
        Refusal::ActionUnavailable => language.pick(
            "Diese Aktion ist nicht verfügbar. Wähle eine andere.",
            "This action is not available. Choose another one.",
        ),
        Refusal::BlankTitle => language.pick(
            "Gib dem Kürzel einen Namen mit höchstens 40 Zeichen.",
            "Give the shortcut a name of at most 40 characters.",
        ),
        Refusal::NotSendable => language.pick(
            "Windows kann dieses Kürzel nicht senden.",
            "Windows cannot send this shortcut.",
        ),
        Refusal::ShortcutGone => language.pick(
            "Dieses Kürzel gibt es nicht mehr. Es wurde inzwischen gelöscht.",
            "This shortcut no longer exists. It has been deleted in the meantime.",
        ),
        Refusal::InvalidApp => language.pick(
            "Dieser Programmname ist nicht gültig.",
            "This program name is not valid.",
        ),
        Refusal::AppSwitchedOff => language.pick(
            "Das Profil dieser App ist ausgeschaltet. Schalte es zuerst ein.",
            "The profile of this app is switched off. Switch it on first.",
        ),
        Refusal::NotAvailable => language.pick(
            "Diese Änderung ist in dieser Version noch nicht möglich.",
            "This change is not possible in this version yet.",
        ),
    };
    text.to_owned()
}

/// The question before a gesture is deleted.
pub fn delete_gesture_text(language: Language, gesture: &Gesture, title: &str) -> String {
    let arrows = arrows(gesture);
    match language {
        Language::German => format!("{arrows} löst danach nicht mehr „{title}“ aus."),
        Language::English => format!("{arrows} will no longer trigger “{title}”."),
    }
}

/// The question before a shortcut is deleted.
pub fn delete_shortcut_question(language: Language, title: &str) -> String {
    match language {
        Language::German => format!("Kürzel „{title}“ löschen?"),
        Language::English => format!("Delete shortcut “{title}”?"),
    }
}

/// Says that a gesture of an app hides a global one.
pub fn replaces_global(language: Language, title: &str) -> String {
    match language {
        Language::German => format!("Ersetzt in dieser App global: {title}"),
        Language::English => format!("Replaces the global one in this app: {title}"),
    }
}

/// The name of an app: the one from the settings, that of a program Gesto knows, or its file.
pub fn app_name(language: Language, app: &str, name: Option<&str>) -> String {
    if let Some(name) = name {
        return name.to_owned();
    }
    let known = match app {
        "chrome.exe" => "Google Chrome",
        "msedge.exe" => "Microsoft Edge",
        "brave.exe" => "Brave",
        "firefox.exe" => "Firefox",
        "code.exe" => "Visual Studio Code",
        "explorer.exe" => language.pick("Explorer", "File Explorer"),
        other => other,
    };
    known.to_owned()
}

/// The question before something of an app is lost. `what` is the text of the button.
pub fn app_question(language: Language, what: AppQuestion, name: &str) -> String {
    match (language, what) {
        (Language::German, AppQuestion::Reset) => format!("Profil „{name}“ zurücksetzen?"),
        (Language::English, AppQuestion::Reset) => format!("Reset profile “{name}”?"),
        (Language::German, AppQuestion::Delete) => format!("Profil „{name}“ löschen?"),
        (Language::English, AppQuestion::Delete) => format!("Delete profile “{name}”?"),
        (Language::German, AppQuestion::Unblock) => format!("„{name}“ nicht mehr sperren?"),
        (Language::English, AppQuestion::Unblock) => format!("Stop blocking “{name}”?"),
    }
}

/// What the user is asked about an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppQuestion {
    /// Drop the changes of a profile that comes with Gesto.
    Reset,
    /// Delete a profile of the user.
    Delete,
    /// Remove an app from the blocked ones.
    Unblock,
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

    #[test]
    fn shortcuts_are_written_as_on_windows() {
        let keys = windows_shortcut(GestureAction::ReopenTab).expect("a shortcut");
        assert_eq!(shortcut(Language::German, &keys), "Strg+Umschalt+T");
        assert_eq!(shortcut(Language::English, &keys), "Ctrl+Shift+T");

        let keys = windows_shortcut(GestureAction::Back).expect("a shortcut");
        assert_eq!(shortcut(Language::German, &keys), "Alt+←");
    }

    #[test]
    fn a_taken_gesture_names_its_action() {
        let taken = Refusal::GestureTaken {
            action: Some(BoundAction::BuiltIn(GestureAction::Back)),
        };

        assert!(refusal(Language::German, &taken).contains("„Zurück“"));
        assert!(refusal(Language::English, &taken).contains("“Back”"));
    }

    #[test]
    fn arrows_follow_the_directions() {
        let gesture = Gesture::new([Direction::Up, Direction::Left]);

        assert_eq!(arrows(&gesture), "↑ ←");
    }

    #[test]
    fn apps_get_the_best_name_there_is() {
        let german = Language::German;

        assert_eq!(app_name(german, "code.exe", Some("Editor")), "Editor");
        assert_eq!(app_name(german, "code.exe", None), "Visual Studio Code");
        assert_eq!(app_name(german, "tool.exe", None), "tool.exe");
    }

    #[test]
    fn failed_save_names_the_code() {
        let code = 0x8007_0005_u32 as i32;

        assert_eq!(
            save_failure(Language::German, code),
            "Die Änderung konnte nicht gespeichert werden (Fehler 0x80070005)."
        );
        assert_eq!(
            save_failure(Language::English, code),
            "The change could not be saved (error 0x80070005)."
        );
    }
}
