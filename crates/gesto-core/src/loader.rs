use crate::bundled::bundled_profiles;
use crate::profile_catalog::ProfileCatalog;
use crate::settings::{Settings, decode_settings};
use crate::{LoadReport, Problem, start_set};

const FILE: &str = "settings.json";

/// What the settings file looked like when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    /// The file does not exist.
    Missing,
    /// The file was read as text.
    Text(String),
    /// The file is not valid UTF-8.
    NotUtf8,
    /// The file could not be read.
    Unreadable,
}

/// The files the loader reads, as the platform layer found them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Files {
    /// `settings.json`.
    pub settings: FileState,
}

/// The effective configuration and the report about it.
#[derive(Debug)]
pub struct Loaded {
    /// The bindings of every app.
    pub catalog: ProfileCatalog,
    /// What was skipped, replaced or ignored.
    pub report: LoadReport,
}

/// Turns file contents into the configuration the engine runs with. It does no I/O.
#[derive(Debug, Default)]
pub struct Loader;

impl Loader {
    /// Creates a loader.
    pub fn new() -> Self {
        Self
    }

    /// Builds the configuration from `files`.
    pub fn load(&mut self, files: Files) -> Option<Loaded> {
        let mut problems = Vec::new();
        let settings = match files.settings {
            FileState::Missing => Settings::default(),
            FileState::Text(text) => match decode_settings(&text) {
                Ok((settings, found)) => {
                    problems.extend(found);
                    settings
                }
                Err(problem) => {
                    problems.push(problem);
                    Settings::default()
                }
            },
            FileState::NotUtf8 => {
                problems.push(Problem::new(
                    FILE,
                    "file",
                    "not UTF-8, the defaults are used",
                ));
                Settings::default()
            }
            FileState::Unreadable => {
                problems.push(Problem::new(
                    FILE,
                    "file",
                    "could not be read, the defaults are used",
                ));
                Settings::default()
            }
        };
        Some(Loaded {
            catalog: catalog(&settings),
            report: LoadReport::new(problems),
        })
    }
}

/// The start set with the file's changes on top, and the bundled profiles over it.
fn catalog(settings: &Settings) -> ProfileCatalog {
    let global = start_set()
        .retaining(|gesture, _| !settings.removed.contains(gesture))
        .overlaid(&settings.bindings);
    ProfileCatalog::new(global, bundled_profiles())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{Down, Left, Right, Up};
    use crate::{
        BoundAction, CustomAction, Gesture, GestureAction, KeyCombination, ShortcutKey,
        ShortcutModifiers, bundled_catalog, start_set,
    };

    fn text(json: &str) -> Files {
        Files {
            settings: FileState::Text(json.to_owned()),
        }
    }

    fn load(json: &str) -> Loaded {
        Loader::new()
            .load(text(json))
            .expect("a load gives a configuration")
    }

    fn global(loaded: &Loaded) -> &crate::ActionBindings {
        loaded.catalog.bindings_for(None)
    }

    fn problems(loaded: &Loaded) -> Vec<(String, String)> {
        loaded
            .report
            .problems()
            .iter()
            .map(|problem| (problem.place.clone(), problem.reason.clone()))
            .collect()
    }

    fn control(key: char) -> KeyCombination {
        let modifiers = ShortcutModifiers {
            control: true,
            ..ShortcutModifiers::default()
        };
        KeyCombination::new(ShortcutKey::Character(key), modifiers).expect("valid shortcut")
    }

    fn reload() -> BoundAction {
        BoundAction::Custom(CustomAction {
            title: "Reload".to_owned(),
            keys: control('r'),
        })
    }

    const RELOAD: &str = r#"{"userShortcuts":[{"id":"reload","title":"Reload","shortcut":{"key":"r","modifiers":["control"]}}]}"#;

    #[test]
    fn missing_file_gives_the_bundled_catalog_without_report() {
        let loaded = Loader::new()
            .load(Files {
                settings: FileState::Missing,
            })
            .expect("a load gives a configuration");

        assert_eq!(loaded.catalog, bundled_catalog());
        assert_eq!(loaded.report, LoadReport::default());
    }

    #[test]
    fn empty_object_gives_the_bundled_catalog_without_report() {
        let loaded = load("{}");

        assert_eq!(loaded.catalog, bundled_catalog());
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn unknown_keys_and_null_fields_are_silent() {
        let loaded = load(r#"{"somethingElse": 1, "globalBindingOverrides": null}"#);

        assert_eq!(loaded.catalog, bundled_catalog());
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn byte_order_mark_is_accepted() {
        let loaded = load("\u{FEFF}{}");

        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn changed_global_gesture_uses_the_built_in_action() {
        let loaded = load(r#"{"globalBindingOverrides":[{"gesture":["left"],"action":"copy"}]}"#);

        assert_eq!(
            global(&loaded).get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Copy))
        );
        assert_eq!(
            global(&loaded).get(&Gesture::new([Right])),
            start_set().get(&Gesture::new([Right])).cloned().as_ref()
        );
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn removed_global_gesture_has_no_binding() {
        let loaded = load(r#"{"globalBindingOverrides":[{"gesture":["left"],"removed":true}]}"#);

        assert_eq!(global(&loaded).get(&Gesture::new([Left])), None);
        assert!(global(&loaded).get(&Gesture::new([Right])).is_some());
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn global_gesture_with_user_shortcut() {
        let json = format!(
            r#"{{{}, "globalBindingOverrides":[{{"gesture":["up","left"],"userShortcut":"reload"}}]}}"#,
            &RELOAD[1..RELOAD.len() - 1]
        );
        let loaded = load(&json);

        assert_eq!(
            global(&loaded).get(&Gesture::new([Up, Left])),
            Some(&reload())
        );
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn surrounding_white_space_of_the_shortcut_id_is_ignored() {
        let json = format!(
            r#"{{{}, "globalBindingOverrides":[{{"gesture":["down"],"userShortcut":"  reload "}}]}}"#,
            &RELOAD[1..RELOAD.len() - 1]
        );
        let loaded = load(&json);

        assert_eq!(global(&loaded).get(&Gesture::new([Down])), Some(&reload()));
    }

    #[test]
    fn user_shortcut_without_id_gives_no_action_and_is_reported() {
        let json = r#"{
            "userShortcuts":[{"title":"Reload","shortcut":{"key":"r","modifiers":["control"]}}],
            "globalBindingOverrides":[{"gesture":["up","left"],"userShortcut":"reload"}]
        }"#;
        let loaded = load(json);

        assert_eq!(global(&loaded).get(&Gesture::new([Up, Left])), None);
        assert_eq!(
            problems(&loaded),
            [
                ("userShortcuts[0]".to_owned(), "id is missing".to_owned()),
                (
                    "globalBindingOverrides[0]".to_owned(),
                    "refers to no user shortcut".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn user_shortcut_that_cannot_be_sent_is_dropped_and_its_gesture_has_no_action() {
        let json = r#"{
            "userShortcuts":[{"id":"dash","title":"Dash","shortcut":{"key":"-","modifiers":["control"]}}],
            "globalBindingOverrides":[{"gesture":["down"],"userShortcut":"dash"}]
        }"#;
        let loaded = load(json);

        assert_eq!(global(&loaded).get(&Gesture::new([Down])), None);
        assert_eq!(loaded.report.problems().len(), 2);
    }

    #[test]
    fn invalid_entry_between_valid_ones_only_loses_itself() {
        let json = r#"{"globalBindingOverrides":[
            {"gesture":["left"],"action":"copy"},
            {"gesture":["up"],"action":"copy","removed":true},
            {"gesture":["down"],"action":"paste"}
        ]}"#;
        let loaded = load(json);

        assert_eq!(
            global(&loaded).get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Copy))
        );
        assert_eq!(
            global(&loaded).get(&Gesture::new([Down])),
            Some(&BoundAction::BuiltIn(GestureAction::Paste))
        );
        assert_eq!(
            global(&loaded).get(&Gesture::new([Up])),
            start_set().get(&Gesture::new([Up])).cloned().as_ref()
        );
        assert_eq!(
            problems(&loaded),
            [(
                "globalBindingOverrides[1]".to_owned(),
                "needs exactly one of action, system, userShortcut, profileShortcut, activateApp or removed".to_owned()
            )]
        );
    }

    #[test]
    fn first_entry_of_a_repeated_gesture_wins() {
        let json = r#"{"globalBindingOverrides":[
            {"gesture":["left"],"action":"copy"},
            {"gesture":["left"],"action":"paste"}
        ]}"#;
        let loaded = load(json);

        assert_eq!(
            global(&loaded).get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Copy))
        );
        assert_eq!(
            problems(&loaded),
            [(
                "globalBindingOverrides[1]".to_owned(),
                "gesture is repeated, the first entry is kept".to_owned()
            )]
        );
    }

    #[test]
    fn profile_shortcut_is_refused_globally_and_the_default_stays() {
        let json =
            r#"{"globalBindingOverrides":[{"gesture":["left"],"profileShortcut":"Reload"}]}"#;
        let loaded = load(json);

        assert_eq!(
            global(&loaded).get(&Gesture::new([Left])),
            start_set().get(&Gesture::new([Left])).cloned().as_ref()
        );
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn system_function_is_reported_and_leaves_the_gesture_without_action() {
        let json = r#"{"globalBindingOverrides":[{"gesture":["left"],"system":"volumeUp"}]}"#;
        let loaded = load(json);

        assert_eq!(global(&loaded).get(&Gesture::new([Left])), None);
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn activate_app_is_reported_and_leaves_the_gesture_without_action() {
        let json = r#"{"globalBindingOverrides":[{"gesture":["left"],"activateApp":{"bundleIdentifier":"com.apple.Finder","name":"Finder"}}]}"#;
        let loaded = load(json);

        assert_eq!(global(&loaded).get(&Gesture::new([Left])), None);
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn report_names_no_value_from_the_file() {
        let json =
            r#"{"globalBindingOverrides":[{"gesture":["Sideways"],"action":"secretAction"}]}"#;
        let loaded = load(json);
        let report = loaded.report.to_string();

        assert!(!report.contains("Sideways"));
        assert!(!report.contains("secretAction"));
    }

    #[test]
    fn wrong_top_level_type_uses_the_defaults_and_is_reported() {
        let loaded = load("[]");

        assert_eq!(loaded.catalog, bundled_catalog());
        assert_eq!(
            problems(&loaded),
            [("top level".to_owned(), "not a JSON object".to_owned())]
        );
    }

    #[test]
    fn empty_file_uses_the_defaults_and_is_reported() {
        let loaded = load("");

        assert_eq!(loaded.catalog, bundled_catalog());
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn wrong_field_type_uses_the_default_of_that_field_only() {
        let json = r#"{"globalBindingOverrides":"left","userShortcuts":[{"id":"reload","title":"Reload","shortcut":{"key":"r","modifiers":["control"]}}]}"#;
        let loaded = load(json);

        assert_eq!(global(&loaded), bundled_catalog().bindings_for(None));
        assert_eq!(
            problems(&loaded),
            [(
                "globalBindingOverrides".to_owned(),
                "globalBindingOverrides must be an array".to_owned()
            )]
        );
    }

    #[test]
    fn file_that_is_not_utf_8_uses_the_defaults_and_is_reported() {
        let loaded = Loader::new()
            .load(Files {
                settings: FileState::NotUtf8,
            })
            .expect("a load gives a configuration");

        assert_eq!(loaded.catalog, bundled_catalog());
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn unreadable_file_uses_the_defaults_and_is_reported() {
        let loaded = Loader::new()
            .load(Files {
                settings: FileState::Unreadable,
            })
            .expect("a load gives a configuration");

        assert_eq!(loaded.catalog, bundled_catalog());
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn entry_problem_names_the_entry_index() {
        let loaded = load(r#"{"globalBindingOverrides":[{"gesture":["left"]}]}"#);

        assert_eq!(
            problems(&loaded),
            [(
                "globalBindingOverrides[0]".to_owned(),
                "needs exactly one of action, system, userShortcut, profileShortcut, activateApp or removed".to_owned()
            )]
        );
    }
}
