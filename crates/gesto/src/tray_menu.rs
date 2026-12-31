//! What the tray icon offers and says. Free of Windows calls, so that it is tested on every
//! platform. The texts are those of Gesto.

use gesto_core::ReleaseVersion;

/// The language of every text the user sees.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    /// Used when Windows is set to any German variant.
    German,
    /// Used for every other language.
    English,
}

impl Language {
    /// From a Windows language ID: German for every German variant, otherwise English.
    pub fn from_ui_language(id: u16) -> Self {
        // The low ten bits name the language, the rest the region.
        const GERMAN: u16 = 0x07;
        if id & 0x03FF == GERMAN {
            Self::German
        } else {
            Self::English
        }
    }

    /// The text of this language.
    pub fn pick(self, german: &'static str, english: &'static str) -> &'static str {
        match self {
            Self::German => german,
            Self::English => english,
        }
    }
}

/// What the menu reflects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuState {
    /// Gestures are recognized, not paused.
    pub active: bool,
    /// Gesto starts at login.
    pub autostart: bool,
    /// There is a newer version.
    pub update_available: bool,
}

/// What the user asked for. Each names the state to reach, so that a repeated one changes nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    /// Show the newer version in the settings window.
    ShowUpdate,
    /// Stop recognizing gestures.
    Pause,
    /// Recognize gestures again.
    Resume,
    /// Open the settings window.
    OpenSettings,
    /// Open the settings folder in Explorer.
    OpenSettingsFolder,
    /// Start Gesto at login.
    EnableAutostart,
    /// No longer start Gesto at login.
    DisableAutostart,
    /// End Gesto.
    Quit,
}

/// One entry of the menu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MenuItem {
    /// The label of the entry.
    pub text: &'static str,
    /// Shown with a check mark.
    pub checked: bool,
    /// What choosing the entry asks for.
    pub command: Command,
}

/// The entries from top to bottom.
pub fn menu(state: MenuState, language: Language) -> Vec<MenuItem> {
    let (pause_text, pause_command) = if state.active {
        let text = language.pick("Gesten pausieren", "Pause Gestures");
        (text, Command::Pause)
    } else {
        let text = language.pick("Gesten fortsetzen", "Resume Gestures");
        (text, Command::Resume)
    };
    let autostart_command = if state.autostart {
        Command::DisableAutostart
    } else {
        Command::EnableAutostart
    };
    let item = |text, checked, command| MenuItem {
        text,
        checked,
        command,
    };
    let mut items = Vec::new();
    if state.update_available {
        items.push(item(
            language.pick("Update verfügbar…", "Update available…"),
            false,
            Command::ShowUpdate,
        ));
    }
    items.extend([
        item(pause_text, false, pause_command),
        item(
            language.pick("Einstellungen…", "Settings…"),
            false,
            Command::OpenSettings,
        ),
        item(
            language.pick("Einstellungsordner öffnen", "Open Settings Folder"),
            false,
            Command::OpenSettingsFolder,
        ),
        item(
            language.pick("Bei Anmeldung starten", "Launch at login"),
            state.autostart,
            autostart_command,
        ),
        item(
            language.pick("Gesto beenden", "Quit Gesto"),
            false,
            Command::Quit,
        ),
    ]);
    items
}

/// Title and text of the notification about a newer version.
pub fn update_notification(version: ReleaseVersion, language: Language) -> (String, &'static str) {
    let title = match language {
        Language::German => format!("Gesto {version} ist verfügbar"),
        Language::English => format!("Gesto {version} is available"),
    };
    let text = language.pick(
        "Klicke hier, um die Einstellungen zu öffnen.",
        "Click here to open the settings.",
    );
    (title, text)
}

/// The text shown when the pointer rests on the icon.
pub fn tooltip(active: bool, language: Language) -> &'static str {
    if active {
        language.pick("Gesten aktiv", "Gestures active")
    } else {
        language.pick("Gesten pausiert", "Gestures paused")
    }
}

/// Something that went wrong and that the user has to know about.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// Gesto could not start.
    Start,
    /// Paused gestures could not be resumed.
    Resume,
    /// Starting at login could not be turned on or off.
    Autostart,
    /// The pause could not be saved. It still holds until Gesto quits.
    SavePause,
    /// The settings window could not be opened.
    OpenSettings,
    /// The settings folder could not be opened.
    OpenFolder,
}

/// The message for a failure with the Windows error `code`.
pub fn failure_text(failure: Failure, code: i32, language: Language) -> String {
    let what = match failure {
        Failure::Start => language.pick(
            "Gesto konnte nicht gestartet werden",
            "Gesto could not start",
        ),
        Failure::Resume => language.pick(
            "Die Gesten konnten nicht fortgesetzt werden",
            "Gestures could not be resumed",
        ),
        Failure::Autostart => language.pick(
            "Der Anmeldestart konnte nicht geändert werden",
            "Launching at login could not be changed",
        ),
        Failure::OpenSettings => language.pick(
            "Die Einstellungen konnten nicht geöffnet werden",
            "The settings could not be opened",
        ),
        Failure::OpenFolder => language.pick(
            "Der Einstellungsordner konnte nicht geöffnet werden",
            "The settings folder could not be opened",
        ),
        Failure::SavePause => language.pick(
            "Die Pause konnte nicht gespeichert werden und gilt nur bis zum Beenden",
            "The pause could not be saved and lasts only until Gesto quits",
        ),
    };
    let error = language.pick("Fehler", "error");
    format!("{what} ({error} 0x{code:08X}).")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(
        active: bool,
        autostart: bool,
        language: Language,
    ) -> Vec<(&'static str, bool, Command)> {
        let state = MenuState {
            active,
            autostart,
            update_available: false,
        };
        listed(state, language)
    }

    fn listed(state: MenuState, language: Language) -> Vec<(&'static str, bool, Command)> {
        menu(state, language)
            .into_iter()
            .map(|item| (item.text, item.checked, item.command))
            .collect()
    }

    #[test]
    fn an_update_comes_first_and_leaves_the_rest_alone() {
        let state = MenuState {
            active: true,
            autostart: false,
            update_available: true,
        };
        for (language, text) in [
            (Language::German, "Update verfügbar…"),
            (Language::English, "Update available…"),
        ] {
            let items = listed(state, language);

            assert_eq!(items[0], (text, false, Command::ShowUpdate));
            assert_eq!(items[1..], entries(true, false, language));
        }
    }

    #[test]
    fn german_variants_give_german() {
        // Germany, Austria, Switzerland and the neutral ID.
        for id in [0x0407, 0x0C07, 0x0807, 0x0007] {
            assert_eq!(
                Language::from_ui_language(id),
                Language::German,
                "{id:#06x}"
            );
        }
    }

    #[test]
    fn every_other_language_gives_english() {
        // English, French, none, and an ID that only shares its low byte with German.
        for id in [0x0409, 0x040C, 0x0000, 0x0107] {
            assert_eq!(
                Language::from_ui_language(id),
                Language::English,
                "{id:#06x}"
            );
        }
    }

    #[test]
    fn active_without_autostart_offers_to_pause() {
        assert_eq!(
            entries(true, false, Language::German),
            [
                ("Gesten pausieren", false, Command::Pause),
                ("Einstellungen…", false, Command::OpenSettings),
                (
                    "Einstellungsordner öffnen",
                    false,
                    Command::OpenSettingsFolder
                ),
                ("Bei Anmeldung starten", false, Command::EnableAutostart),
                ("Gesto beenden", false, Command::Quit),
            ]
        );
    }

    #[test]
    fn paused_without_autostart_offers_to_resume() {
        assert_eq!(
            entries(false, false, Language::German),
            [
                ("Gesten fortsetzen", false, Command::Resume),
                ("Einstellungen…", false, Command::OpenSettings),
                (
                    "Einstellungsordner öffnen",
                    false,
                    Command::OpenSettingsFolder
                ),
                ("Bei Anmeldung starten", false, Command::EnableAutostart),
                ("Gesto beenden", false, Command::Quit),
            ]
        );
    }

    #[test]
    fn active_with_autostart_checks_only_the_autostart_entry() {
        assert_eq!(
            entries(true, true, Language::English),
            [
                ("Pause Gestures", false, Command::Pause),
                ("Settings…", false, Command::OpenSettings),
                ("Open Settings Folder", false, Command::OpenSettingsFolder),
                ("Launch at login", true, Command::DisableAutostart),
                ("Quit Gesto", false, Command::Quit),
            ]
        );
    }

    #[test]
    fn paused_with_autostart_offers_to_resume_and_to_turn_autostart_off() {
        assert_eq!(
            entries(false, true, Language::English),
            [
                ("Resume Gestures", false, Command::Resume),
                ("Settings…", false, Command::OpenSettings),
                ("Open Settings Folder", false, Command::OpenSettingsFolder),
                ("Launch at login", true, Command::DisableAutostart),
                ("Quit Gesto", false, Command::Quit),
            ]
        );
    }

    #[test]
    fn tooltip_names_the_state() {
        assert_eq!(tooltip(true, Language::German), "Gesten aktiv");
        assert_eq!(tooltip(false, Language::German), "Gesten pausiert");
        assert_eq!(tooltip(true, Language::English), "Gestures active");
        assert_eq!(tooltip(false, Language::English), "Gestures paused");
    }

    #[test]
    fn a_settings_folder_that_cannot_be_opened_is_reported_in_both_languages() {
        let code = 0x8007_0002_u32 as i32;

        assert_eq!(
            failure_text(Failure::OpenFolder, code, Language::German),
            "Der Einstellungsordner konnte nicht geöffnet werden (Fehler 0x80070002)."
        );
        assert_eq!(
            failure_text(Failure::OpenFolder, code, Language::English),
            "The settings folder could not be opened (error 0x80070002)."
        );
    }

    #[test]
    fn settings_that_cannot_be_opened_are_reported_in_both_languages() {
        let code = 0x8007_0002_u32 as i32;

        assert_eq!(
            failure_text(Failure::OpenSettings, code, Language::German),
            "Die Einstellungen konnten nicht geöffnet werden (Fehler 0x80070002)."
        );
        assert_eq!(
            failure_text(Failure::OpenSettings, code, Language::English),
            "The settings could not be opened (error 0x80070002)."
        );
    }

    #[test]
    fn a_pause_that_is_not_saved_is_reported_in_both_languages() {
        let code = 0x8007_0005_u32 as i32;

        assert_eq!(
            failure_text(Failure::SavePause, code, Language::German),
            "Die Pause konnte nicht gespeichert werden und gilt nur bis zum Beenden (Fehler 0x80070005)."
        );
        assert_eq!(
            failure_text(Failure::SavePause, code, Language::English),
            "The pause could not be saved and lasts only until Gesto quits (error 0x80070005)."
        );
    }

    #[test]
    fn failure_text_names_what_failed_and_the_code() {
        let code = 0x8007_0005_u32 as i32;
        let cases = [
            (
                Failure::Start,
                Language::German,
                "Gesto konnte nicht gestartet werden (Fehler 0x80070005).",
            ),
            (
                Failure::Start,
                Language::English,
                "Gesto could not start (error 0x80070005).",
            ),
            (
                Failure::Resume,
                Language::German,
                "Die Gesten konnten nicht fortgesetzt werden (Fehler 0x80070005).",
            ),
            (
                Failure::Resume,
                Language::English,
                "Gestures could not be resumed (error 0x80070005).",
            ),
            (
                Failure::Autostart,
                Language::German,
                "Der Anmeldestart konnte nicht geändert werden (Fehler 0x80070005).",
            ),
            (
                Failure::Autostart,
                Language::English,
                "Launching at login could not be changed (error 0x80070005).",
            ),
        ];

        for (failure, language, text) in cases {
            assert_eq!(failure_text(failure, code, language), text);
        }
    }

    #[test]
    fn failure_code_always_has_eight_digits() {
        assert_eq!(
            failure_text(Failure::Start, 5, Language::English),
            "Gesto could not start (error 0x00000005)."
        );
    }

    #[test]
    fn the_notification_names_the_version_and_fits() {
        let version = ReleaseVersion::new(0, 3, 0);
        for language in [Language::German, Language::English] {
            let (title, text) = update_notification(version, language);

            assert!(title.contains("0.3.0"));
            // The limits of the shell, including the terminating zero.
            assert!(title.encode_utf16().count() < 64);
            assert!(text.encode_utf16().count() < 256);
        }
    }
}
