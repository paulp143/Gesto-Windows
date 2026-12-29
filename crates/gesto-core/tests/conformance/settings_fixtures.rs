//! Every settings file Gesto ever wrote is read as an object, so none of them is rejected whole.

use std::collections::HashMap;

use gesto_core::{
    BoundAction, FileState, Files, Gesture, Loader, RowState, Trigger, TriggerButton,
    windows_shortcut,
};

use crate::support;

const SETTINGS: &str = "GestoCore/Tests/GestoCoreTests/CompatibilityFixtures/settings";

#[test]
fn every_settings_fixture_is_read_as_an_object() {
    let files = support::json_files(SETTINGS);
    assert_eq!(
        files.len(),
        11,
        "the reference holds eleven settings fixtures"
    );

    for file in files {
        let text = support::read(&file);
        let loaded = Loader::new()
            .load(Files {
                settings: FileState::Text(text),
                profiles: Vec::new(),
            })
            .expect("a first load gives a configuration");

        for problem in loaded.report.problems() {
            assert_ne!(problem.place, "top level", "{}", file.display());
        }
    }
}

/// The trigger that each settings fixture of Gesto gives. Version 0.5.0 uses a preset, and later
/// versions a key trigger, which Windows cannot send, so it is reported and the right button applies.
#[test]
fn trigger_fixtures_give_the_expected_trigger() {
    for file in support::json_files(SETTINGS) {
        let name = file
            .file_name()
            .expect("a fixture has a name")
            .to_string_lossy()
            .into_owned();
        let loaded = Loader::new()
            .load(Files {
                settings: FileState::Text(support::read(&file)),
                profiles: Vec::new(),
            })
            .expect("a first load gives a configuration");
        let trigger_problems: Vec<_> = loaded
            .report
            .problems()
            .iter()
            .filter(|problem| problem.place == "gestureTrigger")
            .collect();

        match name.as_str() {
            "settings-v0.5.0.json" => {
                assert_eq!(
                    loaded.configuration.trigger.button(),
                    TriggerButton::Middle,
                    "{name}"
                );
                assert!(trigger_problems.is_empty(), "{name}");
            }
            "settings-v0.6.0.json"
            | "settings-v0.7.0.json"
            | "settings-v1.1.0.json"
            | "settings-v1.4.0.json"
            | "settings-v1.5.0.json" => {
                assert_eq!(loaded.configuration.trigger, Trigger::default(), "{name}");
                assert_eq!(trigger_problems.len(), 1, "{name}");
                assert_eq!(
                    trigger_problems[0].reason, "key triggers are not supported",
                    "{name}"
                );
            }
            _ => assert_eq!(loaded.configuration.trigger, Trigger::default(), "{name}"),
        }
    }
}

/// The settings window calls exactly those gestures active that the background process carries
/// out.
#[test]
fn active_rows_of_the_view_are_the_gestures_that_run() {
    for file in support::json_files(SETTINGS) {
        let (loader, loaded) = Loader::start(Files {
            settings: FileState::Text(support::read(&file)),
            profiles: Vec::new(),
        });

        let shown: HashMap<Gesture, BoundAction> = loader
            .view()
            .gestures
            .into_iter()
            .filter(|row| row.state == RowState::Active)
            .filter_map(|row| row.action.map(|action| (row.gesture, action)))
            .collect();
        let running: HashMap<Gesture, BoundAction> = loaded
            .configuration
            .engine
            .catalog
            .bindings_for(None)
            .iter()
            .filter(|(_, action)| match action {
                BoundAction::BuiltIn(action) => windows_shortcut(*action).is_some(),
                BoundAction::Custom(custom) => custom.keys.is_sendable(),
                BoundAction::System(_) | BoundAction::ActivateApp(_) => false,
            })
            .map(|(gesture, action)| (gesture.clone(), action.clone()))
            .collect();

        assert_eq!(shown, running, "{}", file.display());
    }
}
