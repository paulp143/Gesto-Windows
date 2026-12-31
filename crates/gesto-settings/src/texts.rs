//! Every text of the window, in German and English. The wording follows Gesto for macOS.

use crate::update_status::UpdateStatus;
pub use gesto::action_texts::{arrow_of, arrows, bound, built_in};
use gesto::tray_menu::Language;
use gesto_core::{Attempt, Direction, Exercise};
use gesto_core::{
    BoundAction, Gesture, GestureRow, KeyCombination, Refusal, RowState, ShortcutKey,
    ShortcutProblem, SiteProblem, SpecialKey, Trigger, TriggerButton, UpdateFailure,
    windows_shortcut,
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

// installer/gesto.iss finds the window by both texts of `window_title`. After a change it needs the
// old ones as well, because it closes the version that is already installed.
texts! {
    window_title: "Gesto-Einstellungen", "Gesto Settings";
    tab_general: "Allgemein", "General";
    tab_appearance: "Darstellung", "Appearance";
    tab_gestures: "Gesten", "Gestures";
    tab_apps: "Apps", "Apps";
    tab_blocked: "Gesperrt", "Blocked";
    unusable_file: "settings.json ist beschädigt oder gesperrt. Du siehst den letzten gültigen Stand oder, wenn es keinen gibt, die Standardwerte. Ist die Datei beschädigt, ersetzt die nächste Änderung sie durch diesen Stand und hebt das Original als settings.json.invalid auf.", "settings.json is damaged or locked. You see the last valid settings or, if there are none, the defaults. If the file is damaged, the next change replaces it with these settings and keeps the original as settings.json.invalid.";
    close: "Schließen", "Close";
    news: "Neuerungen", "What’s new";
    notes_new: "Neu", "New";
    notes_improved: "Verbessert", "Improved";
    notes_fixed: "Behoben", "Fixed";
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
    update: "Updates", "Updates";
    update_check: "Nach Updates suchen", "Check for updates";
    update_check_hint: "Beim Start von Gesto und auf Knopfdruck fragt Gesto bei GitHub nach der neuesten Version. GitHub sieht dabei deine IP-Adresse und deine Gesto-Version. Geladen und installiert wird nur auf Klick.", "When Gesto starts and at the press of a button, Gesto asks GitHub for the latest version. GitHub sees your IP address and your version of Gesto. Downloads and installations need a click.";
    update_check_now: "Jetzt prüfen", "Check now";
    update_install: "Jetzt installieren", "Install now";
    update_page: "Release-Seite öffnen", "Open release page";
    update_page_failed: "Die Release-Seite konnte nicht geöffnet werden.", "The release page could not be opened.";
    update_not_installed: "Dieses Gesto wurde nicht mit dem Setup installiert. Lade die neue Version von der Release-Seite.", "This Gesto was not installed with the setup. Download the new version from the release page.";
    update_cancel: "Abbrechen", "Cancel";
    update_restart_title: "Gesto jetzt aktualisieren?", "Update Gesto now?";
    update_restart_text: "Gesto wird kurz beendet und startet in der neuen Version wieder. Dieses Fenster schließt sich. Deine Einstellungen bleiben.", "Gesto closes for a moment and starts again in the new version. This window closes. Your settings stay.";
    update_restart: "Aktualisieren", "Update";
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
    hud: "HUD", "HUD";
    hud_enabled: "Beim Zeichnen anzeigen", "Show while drawing";
    hud_hint: "Zeigt die erkannten Richtungen, die Aktion und mögliche weitere Gesten.", "Shows the recognized directions, the action and possible further gestures.";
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
    sites: "Websites", "Websites";
    sites_hint: "In Chrome, Edge, Firefox und Brave sind Gesten auf diesen Websites und ihren Subdomains aus. Gesto vergleicht die Adresse nur im Speicher und speichert sie nie.", "In Chrome, Edge, Firefox and Brave, gestures are off on these websites and their subdomains. Gesto compares the address only in memory and never saves it.";
    no_sites: "Noch keine Website gesperrt.", "No website is blocked yet.";
    site_example: "figma.com oder eine ganze Adresse", "figma.com or a full address";
    add_site: "Website sperren", "Block website";
    remove_site: "Website entfernen", "Remove website";
    unblock_text: "Gesto erkennt in dieser App danach wieder Gesten.", "Gesto recognizes gestures in this app again.";
    tutorial: "Tutorial", "Tutorial";
    tutorial_hint: "Zeigt die Grundgesten und die Einstellungen.", "Shows the basic gestures and the settings.";
    tutorial_start: "Tutorial starten", "Start tutorial";
    tutorial_welcome: "Willkommen bei Gesto", "Welcome to Gesto";
    tutorial_gestures_hint: "Halte den Auslöser, zeichne und lass los. Hier wird keine Aktion ausgeführt.", "Hold the trigger, draw and release. No action is carried out here.";
    tutorial_solved: "Geschafft! Klick auf „Weiter“.", "Well done! Click “Next”.";
    tutorial_click_first: "Klick zuerst in dieses Fenster.", "Click this window first.";
    tutorial_settings: "Einstellungen", "Settings";
    tutorial_settings_hint: "Alles lässt sich später ändern. Du öffnest die Einstellungen über das Symbol im Infobereich.", "You can change everything later. Open the settings from the icon in the notification area.";
    tutorial_skip: "Überspringen", "Skip";
    tour_general: "Pausieren, Auslöser, Start bei der Anmeldung und Updates.", "Pausing, the trigger, launch at login and updates.";
    tour_appearance: "Aussehen der Spur, Anzeige beim Zeichnen und Toleranz.", "The look of the trail, the display while drawing and the tolerance.";
    tour_gestures: "Gesten für alle Apps und eigene Tastenkürzel.", "Gestures for all apps and your own shortcuts.";
    tour_apps: "Eigene Gesten für einzelne Apps.", "Gestures of their own for single apps.";
    tour_blocked: "Apps und Websites, in denen Gesto nichts tut.", "Apps and websites in which Gesto does nothing.";
    tutorial_next: "Weiter", "Next";
    tutorial_done: "Fertig", "Done";
    practice_paused: "Gesten sind pausiert. Schalte sie ein, um zu üben.", "Gestures are paused. Switch them on to practice.";
    practice_resume: "Gesten einschalten", "Switch gestures on";
    practice_not_running: "Gesto läuft nicht. Starte es, um zu üben.", "Gesto is not running. Start it to practice.";
    practice_start: "Gesto starten", "Start Gesto";
    gesto_not_started: "Gesto konnte nicht gestartet werden.", "Gesto could not be started.";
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

/// Says how to draw in the practice field.
pub fn draw_with(language: Language, trigger: Trigger) -> String {
    let held = trigger.modifiers();
    let mut parts = Vec::new();
    for (is_held, name) in [
        (held.control, key_control(language)),
        (held.alt, key_alt(language)),
        (held.shift, key_shift(language)),
    ] {
        if is_held {
            parts.push(name);
        }
    }
    parts.push(field_button(language, trigger.button()));
    let trigger = parts.join("+");
    match language {
        Language::German => format!("Hier zeichnen: {trigger} halten und ziehen"),
        Language::English => format!("Draw here: hold {trigger} and drag"),
    }
}

/// The name of a button in the sentence of the field. The wheel is not pressed, it is held.
fn field_button(language: Language, which: TriggerButton) -> &'static str {
    match which {
        TriggerButton::Middle => language.pick("Mausrad", "Mouse wheel"),
        other => button(language, other),
    }
}

/// A length, such as `4 px`.
pub fn pixels(value: u32) -> String {
    format!("{value} px")
}

/// The version of the program and the page with the releases. The same in both languages.
pub fn version() -> String {
    let page = env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://");
    format!("Version {} · {page}/releases", env!("CARGO_PKG_VERSION"))
}

/// Where an update stands.
pub fn update_state(language: Language, status: UpdateStatus) -> String {
    let german = language == Language::German;
    match status {
        UpdateStatus::Idle => language
            .pick("Noch nicht geprüft", "Not checked yet")
            .to_owned(),
        UpdateStatus::Checking => language.pick("Prüft …", "Checking…").to_owned(),
        UpdateStatus::UpToDate => language
            .pick("Gesto ist aktuell", "Gesto is up to date")
            .to_owned(),
        UpdateStatus::Available(version) if german => format!("Version {version} ist verfügbar"),
        UpdateStatus::Available(version) => format!("Version {version} is available"),
        UpdateStatus::Downloading(version, _) if german => format!("Lädt Version {version} …"),
        UpdateStatus::Downloading(version, _) => format!("Downloading version {version}…"),
        UpdateStatus::Verifying(_) | UpdateStatus::Confirm(_) => language
            .pick("Download wird geprüft …", "Checking the download…")
            .to_owned(),
        UpdateStatus::Installing => language
            .pick("Update wird gestartet …", "Starting the update…")
            .to_owned(),
        UpdateStatus::Failed(failure) => update_failure(language, failure).to_owned(),
    }
}

/// Why an update did not work.
pub fn update_failure(language: Language, failure: UpdateFailure) -> &'static str {
    match failure {
        UpdateFailure::Unreachable => {
            language.pick("GitHub ist nicht erreichbar.", "GitHub cannot be reached.")
        }
        UpdateFailure::RateLimited => language.pick(
            "GitHub nimmt gerade keine Anfragen mehr an. Versuch es später noch einmal.",
            "GitHub takes no more requests right now. Try again later.",
        ),
        UpdateFailure::Unexpected => language.pick(
            "GitHub hat unerwartet geantwortet.",
            "GitHub gave an unexpected answer.",
        ),
        UpdateFailure::NoRelease => language.pick(
            "Es gibt keine veröffentlichte Version.",
            "There is no published version.",
        ),
        UpdateFailure::NoSetup => language.pick(
            "Dieser Version fehlt die Signatur. Nichts wurde installiert. Versuch es später noch einmal.",
            "This version has no signature. Nothing was installed. Try again later.",
        ),
        UpdateFailure::OtherVersion => language.pick(
            "Inzwischen gibt es eine andere Version. Prüfe noch einmal.",
            "There is a different version by now. Check again.",
        ),
        UpdateFailure::TooLarge => language.pick(
            "Der Download ist größer als angekündigt. Nichts wurde installiert.",
            "The download is larger than announced. Nothing was installed.",
        ),
        UpdateFailure::NotGenuine => language.pick(
            "Die Signatur stimmt nicht. Nichts wurde installiert. Lade diese Version auch nicht von Hand.",
            "The signature is wrong. Nothing was installed. Do not download this version by hand either.",
        ),
        UpdateFailure::Elevated => language.pick(
            "Gesto läuft als Administrator. Starte es normal, um es zu aktualisieren.",
            "Gesto runs as administrator. Start it normally to update it.",
        ),
        UpdateFailure::CannotStart => language.pick(
            "Das Update konnte nicht gestartet werden.",
            "The update could not be started.",
        ),
    }
}

/// A share, such as `120 %` in German and `120%` in English.
pub fn percent(language: Language, value: u32) -> String {
    match language {
        Language::German => format!("{value} %"),
        Language::English => format!("{value}%"),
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
            "Von den Satzzeichen kann Gesto unter Windows bisher nur das Komma senden.",
            "The comma is the only punctuation Gesto can send on Windows yet.",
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
        Refusal::InvalidSite(SiteProblem::Empty) => language.pick(
            "Gib eine Website ein, zum Beispiel figma.com.",
            "Enter a website, for example figma.com.",
        ),
        Refusal::InvalidSite(SiteProblem::UnsupportedScheme) => language.pick(
            "Nur Adressen mit http oder https gehen.",
            "Only addresses with http or https work.",
        ),
        Refusal::InvalidSite(SiteProblem::NotAnAddress) => language.pick(
            "Das ist keine gültige Adresse. Gib eine Website wie figma.com ein.",
            "This is not a valid address. Enter a website such as figma.com.",
        ),
        Refusal::AppSwitchedOff => language.pick(
            "Das Profil dieser App ist ausgeschaltet. Schalte es zuerst ein.",
            "The profile of this app is switched off. Switch it on first.",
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

/// What to draw in an exercise. Its picture stands next to it, so there are no arrow characters.
pub fn exercise(language: Language, exercise: &Exercise) -> String {
    match exercise {
        Exercise::Direction(direction) => match direction {
            Direction::Right => language.pick("Zeichne nach rechts", "Draw to the right"),
            Direction::Left => language.pick("Zeichne nach links", "Draw to the left"),
            Direction::Up => language.pick("Zeichne nach oben", "Draw up"),
            Direction::Down => language.pick("Zeichne nach unten", "Draw down"),
        }
        .to_owned(),
        Exercise::Action(action, gesture) => {
            let name = built_in(language, *action);
            let what = match language {
                Language::German => format!("Zeichne „{name}“"),
                Language::English => format!("Draw “{name}”"),
            };
            let words: Vec<&str> = gesture
                .directions()
                .iter()
                .map(|direction| direction_word(language, *direction))
                .collect();
            // Said out, because two arrows are easily taken for two strokes. A long gesture would
            // not fit in one line, and its picture shows it.
            if !(2..=3).contains(&words.len()) {
                return what;
            }
            let words = words.join(language.pick(", dann ", ", then "));
            match language {
                Language::German => format!("{what}: in einem Zug {words}"),
                Language::English => format!("{what}: {words}, in one stroke"),
            }
        }
    }
}

/// The short name of an exercise in the list of all of them.
pub fn exercise_name(language: Language, exercise: &Exercise) -> &'static str {
    match exercise {
        Exercise::Direction(Direction::Right) => language.pick("Nach rechts", "Right"),
        Exercise::Direction(Direction::Left) => language.pick("Nach links", "Left"),
        Exercise::Direction(Direction::Up) => language.pick("Nach oben", "Up"),
        Exercise::Direction(Direction::Down) => language.pick("Nach unten", "Down"),
        Exercise::Action(action, _) => built_in(language, *action),
    }
}

fn direction_word(language: Language, direction: Direction) -> &'static str {
    match direction {
        Direction::Up => language.pick("hoch", "up"),
        Direction::Down => language.pick("runter", "down"),
        Direction::Left => language.pick("links", "left"),
        Direction::Right => language.pick("rechts", "right"),
    }
}

/// What an attempt at an exercise says. `None` if there is nothing to say.
pub fn attempt(language: Language, attempt: Attempt) -> Option<&'static str> {
    match attempt {
        Attempt::Solved => Some(language.pick("Richtig!", "Correct!")),
        Attempt::Wrong => Some(language.pick(
            "Das war eine andere Geste. Versuch es noch einmal.",
            "That was another gesture. Try again.",
        )),
        Attempt::NoGesture => Some(language.pick(
            "Das war nur ein Klick. Halte die Taste und zieh weiter.",
            "That was only a click. Hold the button and drag further.",
        )),
        Attempt::TooManyDirections => Some(language.pick(
            "Das waren zu viele Richtungen. Zeichne in einem kurzen Zug.",
            "Those were too many directions. Draw one short stroke.",
        )),
        Attempt::Ignored => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gesto_core::{GestureAction, TriggerModifiers};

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
    fn the_version_names_the_release_page() {
        let version = version();

        assert!(version.starts_with(&format!("Version {} ", env!("CARGO_PKG_VERSION"))));
        assert!(version.ends_with(" github.com/paulp143/Gesto-Windows/releases"));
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

    #[test]
    fn the_state_of_an_update_names_the_version() {
        let status = UpdateStatus::Available(gesto_core::ReleaseVersion::new(0, 3, 0));

        assert_eq!(
            update_state(Language::German, status),
            "Version 0.3.0 ist verfügbar"
        );
        assert_eq!(
            update_state(Language::English, status),
            "Version 0.3.0 is available"
        );
    }

    #[test]
    fn the_switch_says_what_github_sees() {
        assert!(update_check_hint(Language::German).contains("IP-Adresse"));
        assert!(update_check_hint(Language::English).contains("IP address"));
    }

    #[test]
    fn a_refused_website_says_what_is_wrong() {
        let text = |problem| refusal(Language::English, &Refusal::InvalidSite(problem));

        assert!(text(SiteProblem::Empty).starts_with("Enter a website"));
        assert!(text(SiteProblem::UnsupportedScheme).contains("https"));
        assert!(text(SiteProblem::NotAnAddress).contains("not a valid address"));
    }

    #[test]
    fn the_field_names_the_trigger_with_its_keys() {
        assert_eq!(
            draw_with(Language::German, Trigger::default()),
            "Hier zeichnen: Rechte Maustaste halten und ziehen"
        );
        let keys = TriggerModifiers {
            control: true,
            alt: true,
            ..TriggerModifiers::default()
        };
        let trigger = Trigger::new(TriggerButton::Left, keys).expect("a valid trigger");
        assert_eq!(
            draw_with(Language::English, trigger),
            "Draw here: hold Ctrl+Alt+Left button and drag"
        );
    }

    #[test]
    fn the_field_names_every_button_in_both_languages() {
        // The left button needs a key, as in every trigger.
        let control = TriggerModifiers {
            control: true,
            ..TriggerModifiers::default()
        };
        for (button, keys, german, english) in [
            (
                TriggerButton::Left,
                control,
                "Hier zeichnen: Strg+Linke Maustaste halten und ziehen",
                "Draw here: hold Ctrl+Left button and drag",
            ),
            (
                TriggerButton::Right,
                TriggerModifiers::default(),
                "Hier zeichnen: Rechte Maustaste halten und ziehen",
                "Draw here: hold Right button and drag",
            ),
            (
                TriggerButton::Middle,
                TriggerModifiers::default(),
                "Hier zeichnen: Mausrad halten und ziehen",
                "Draw here: hold Mouse wheel and drag",
            ),
            (
                TriggerButton::X1,
                TriggerModifiers::default(),
                "Hier zeichnen: Seitentaste zurück halten und ziehen",
                "Draw here: hold Back side button and drag",
            ),
            (
                TriggerButton::X2,
                TriggerModifiers::default(),
                "Hier zeichnen: Seitentaste vor halten und ziehen",
                "Draw here: hold Forward side button and drag",
            ),
        ] {
            let trigger = Trigger::new(button, keys).expect("a valid trigger");

            assert_eq!(draw_with(Language::German, trigger), german, "{button:?}");
            assert_eq!(draw_with(Language::English, trigger), english, "{button:?}");
        }
    }

    #[test]
    fn an_exercise_says_what_to_draw() {
        let right = Exercise::Direction(Direction::Right);
        assert_eq!(exercise(Language::German, &right), "Zeichne nach rechts");
        assert_eq!(exercise(Language::English, &right), "Draw to the right");
        assert_eq!(exercise_name(Language::German, &right), "Nach rechts");

        let undo = Exercise::Action(
            GestureAction::Undo,
            Gesture::new([Direction::Up, Direction::Left]),
        );
        assert_eq!(
            exercise(Language::German, &undo),
            "Zeichne „Rückgängig“: in einem Zug hoch, dann links"
        );
        assert_eq!(
            exercise(Language::English, &undo),
            "Draw “Undo”: up, then left, in one stroke"
        );
        assert_eq!(exercise_name(Language::English, &undo), "Undo");

        let back = Exercise::Action(GestureAction::Back, Gesture::new([Direction::Left]));
        assert_eq!(exercise(Language::German, &back), "Zeichne „Zurück“");
        assert_eq!(exercise(Language::English, &back), "Draw “Back”");
    }

    #[test]
    fn every_failed_attempt_has_a_hint() {
        for language in [Language::German, Language::English] {
            for failed in [
                Attempt::Wrong,
                Attempt::NoGesture,
                Attempt::TooManyDirections,
            ] {
                assert!(attempt(language, failed).is_some());
            }
            assert_eq!(attempt(language, Attempt::Ignored), None);
        }
    }
}
