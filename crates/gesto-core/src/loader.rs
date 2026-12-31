use std::collections::{BTreeMap, HashSet};

use crate::binding_layers::{file_profile, layered, shortcut_titled};
use crate::bundled::bundled_profiles;
use crate::json_text::JsonText;
use crate::load_report::describe;
use crate::profile_catalog::ProfileCatalog;
use crate::settings::{AppEntry, Change, NO_WINDOWS_SHORTCUT, Settings, decode_settings};
use crate::settings_edit::{self, Refusal, SettingsChange};
use crate::settings_view::{self, SettingsView};
use crate::{
    ActionBindings, ActionProfile, BlockRules, BoundAction, DecodedProfile, EngineConfiguration,
    LoadReport, Problem, ProfileError, ProfileSection, RecognizerConfiguration, TrailLook, Trigger,
    decode_profile, start_set, windows_effect,
};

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
    /// The `.json` files of the `profiles` folder, by file name.
    pub profiles: Vec<(String, FileState)>,
}

impl Files {
    /// Whether a file could not be read, so that reading it again later may give more.
    pub fn has_unreadable(&self) -> bool {
        self.settings == FileState::Unreadable
            || self
                .profiles
                .iter()
                .any(|(_, state)| *state == FileState::Unreadable)
    }
}

/// The settings file after a change, to be saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewrite {
    /// The complete new text of `settings.json`.
    pub text: String,
    /// `true` if the file on disk is broken. Its old text is kept as `settings.json.invalid`,
    /// and the new text is built on the last valid settings instead.
    pub keep_invalid: bool,
}

/// The settings file that a change starts from if there is none yet.
const EMPTY_FILE: &str = "{\n}\n";

/// The effective configuration.
#[derive(Debug)]
pub struct Configuration {
    /// What the engine runs with.
    pub engine: EngineConfiguration,
    /// `false` while the user has paused gestures.
    pub gestures_enabled: bool,
    /// Whether Gesto may ask GitHub for new versions.
    pub checks_for_updates: bool,
    /// The mouse button that starts a gesture.
    pub trigger: Trigger,
    /// How the trail of a stroke looks.
    pub trail: TrailLook,
    /// The bundle identifiers, in lower case, of the apps in which gestures are off.
    pub excluded_apps: Vec<String>,
    /// The apps and websites in which gestures are off.
    pub block_rules: BlockRules,
}

/// The effective configuration and the report about it.
#[derive(Debug)]
pub struct Loaded {
    /// What the app runs with.
    pub configuration: Configuration,
    /// What was skipped, replaced or ignored.
    pub report: LoadReport,
}

/// Turns file contents into the configuration the engine runs with. It does no I/O.
///
/// A file that cannot be used leaves the last valid settings in place. The same input as before
/// gives no new configuration.
#[derive(Debug, Default)]
pub struct Loader {
    /// The input of the last load.
    last_files: Option<Files>,
    /// The settings in use.
    current: Settings,
    /// The settings of the last file that could be read as an object.
    last_valid: Option<Settings>,
    /// The text of that file, as it was read.
    last_valid_text: Option<String>,
    /// The last profile of each profile file that could be used, by file name.
    profiles: BTreeMap<String, ActionProfile>,
}

impl Loader {
    /// The settings file with `change` applied. A change to the value that is already there gives
    /// the same text. A broken file is built anew on the last valid text. A file that cannot be
    /// read is refused, because writing over it would lose what it holds.
    pub fn edit(&self, on_disk: &FileState, change: &SettingsChange) -> Result<Rewrite, Refusal> {
        let (base, keep_invalid) = match on_disk {
            FileState::Unreadable => return Err(Refusal::Unreadable),
            FileState::Missing => (EMPTY_FILE, false),
            FileState::Text(text) if JsonText::parse(text).is_some() => (text.as_str(), false),
            FileState::Text(_) | FileState::NotUtf8 => {
                (self.last_valid_text.as_deref().unwrap_or("{}"), true)
            }
        };
        Ok(Rewrite {
            text: settings_edit::apply(base, &self.profiles, change)?,
            keep_invalid,
        })
    }

    /// Creates a loader.
    pub fn new() -> Self {
        Self::default()
    }

    /// The first configuration, from `files`, and the loader that later loads continue from.
    pub fn start(files: Files) -> (Self, Loaded) {
        let mut loader = Self::new();
        let loaded = loader.apply(files);
        (loader, loaded)
    }

    /// Builds the configuration from `files`. `None` if the input is the same as the last time.
    pub fn load(&mut self, files: Files) -> Option<Loaded> {
        if self.last_files.as_ref() == Some(&files) {
            return None;
        }
        Some(self.apply(files))
    }

    /// What the settings window shows. A file that cannot be used leaves the last valid settings
    /// in place, as it does for the background process.
    pub fn view(&self) -> SettingsView {
        let file_is_usable = match self.last_files.as_ref().map(|files| &files.settings) {
            None | Some(FileState::Missing) => true,
            // The last valid text is this one only if it could be used.
            Some(FileState::Text(text)) => self.last_valid_text.as_ref() == Some(text),
            Some(FileState::NotUtf8 | FileState::Unreadable) => false,
        };
        settings_view::view(&self.current, &self.profiles, file_is_usable)
    }

    fn apply(&mut self, files: Files) -> Loaded {
        let mut problems = Vec::new();
        let settings = match &files.settings {
            FileState::Missing => {
                self.last_valid = None;
                self.last_valid_text = None;
                Settings::default()
            }
            FileState::Text(text) => match decode_settings(text) {
                Ok((settings, found)) => {
                    problems.extend(found);
                    self.last_valid = Some(settings.clone());
                    self.last_valid_text = Some(text.clone());
                    settings
                }
                Err(problem) => self.keep(&mut problems, problem),
            },
            FileState::NotUtf8 => {
                let problem = Problem::new(FILE, "file", "not UTF-8");
                self.keep(&mut problems, problem)
            }
            FileState::Unreadable => {
                let problem = Problem::new(FILE, "file", "could not be read");
                self.keep(&mut problems, problem)
            }
        };
        let profiles = self.user_profiles(&files.profiles, &mut problems);
        check_profiles(&profiles, &mut problems);
        self.profiles = profiles;
        let mut layers = app_layers(&settings.app_profiles, &self.profiles, &mut problems);
        layers.extend(self.profiles.values().cloned());
        let configuration = configuration(&settings, layers);
        self.current = settings;
        self.last_files = Some(files);
        Loaded {
            configuration,
            report: LoadReport::new(problems),
        }
    }

    /// The profiles of the profile files, sorted by file name. A file that cannot be used keeps
    /// the profile it had before, and a deleted file gives none.
    fn user_profiles(
        &self,
        files: &[(String, FileState)],
        problems: &mut Vec<Problem>,
    ) -> BTreeMap<String, ActionProfile> {
        let mut sorted: Vec<&(String, FileState)> = files.iter().collect();
        sorted.sort_by(|left, right| left.0.cmp(&right.0));
        let mut profiles = BTreeMap::new();
        for (name, state) in sorted {
            let file = format!("profiles/{name}");
            let kept = self.profiles.get(name).cloned();
            let problem = match state {
                FileState::Missing => continue,
                FileState::Text(text) => match decode_profile(text) {
                    DecodedProfile {
                        profile: Some(profile),
                        errors,
                    } => {
                        problems.extend(errors.iter().map(|error| profile_problem(&file, error)));
                        problems.extend(dead_bindings(&file, &profile));
                        profiles.insert(name.clone(), profile);
                        continue;
                    }
                    DecodedProfile { errors, .. } => match errors.first() {
                        Some(error) => profile_problem(&file, error),
                        None => Problem::new(file.clone(), "top level", "not a profile"),
                    },
                },
                FileState::NotUtf8 => Problem::new(file.clone(), "file", "not UTF-8"),
                FileState::Unreadable => Problem::new(file.clone(), "file", "could not be read"),
            };
            let (outcome, kept) = match kept {
                Some(profile) => ("the last valid version stays in use", Some(profile)),
                None => ("the bundled profile is used", None),
            };
            problems.push(Problem::new(
                problem.file,
                problem.place,
                format!("{}, {outcome}", problem.reason),
            ));
            if let Some(profile) = kept {
                profiles.insert(name.clone(), profile);
            }
        }
        profiles
    }

    /// Reports an unusable file and returns the settings that stay in use.
    fn keep(&self, problems: &mut Vec<Problem>, problem: Problem) -> Settings {
        let (outcome, settings) = match &self.last_valid {
            Some(settings) => ("the last valid settings stay in use", settings.clone()),
            None => ("the defaults are used", Settings::default()),
        };
        problems.push(Problem::new(
            problem.file,
            problem.place,
            format!("{}, {outcome}", problem.reason),
        ));
        settings
    }
}

/// The profiles of the `appProfiles` entries. Each one is laid over the file profile of its app,
/// or stands alone if there is none.
fn app_layers(
    entries: &[AppEntry],
    user: &BTreeMap<String, ActionProfile>,
    problems: &mut Vec<Problem>,
) -> Vec<ActionProfile> {
    entries
        .iter()
        .map(|entry| {
            let base = file_profile(&entry.bundle_identifier, user);
            app_layer(entry, base, problems)
        })
        .collect()
}

/// Reports the bindings of a profile file that Windows cannot carry out.
fn dead_bindings(file: &str, profile: &ActionProfile) -> Vec<Problem> {
    profile
        .bindings
        .iter()
        .filter_map(|(_, action)| match action {
            BoundAction::Custom(custom) if !custom.keys.is_sendable() => {
                Some("shortcut cannot be sent by Windows")
            }
            BoundAction::BuiltIn(action) if windows_effect(*action).is_none() => {
                Some(NO_WINDOWS_SHORTCUT)
            }
            _ => None,
        })
        .map(|reason| Problem::new(file, "bindings", reason))
        .collect()
}

/// One app's profile: the file profile with the entry's changes on top. A switched off or
/// deleted app gets an empty profile, which hides its file profile and so uses the global
/// gestures. A switched off flag without a file profile has no effect.
fn app_layer(
    entry: &AppEntry,
    base: Option<ActionProfile>,
    problems: &mut Vec<Problem>,
) -> ActionProfile {
    let bundle_identifier = entry.bundle_identifier.clone();
    if entry.deleted || (!entry.enabled && base.is_some()) {
        return ActionProfile {
            bundle_identifier,
            bindings: ActionBindings::new([]),
            templates: ActionBindings::new([]),
            menu: None,
            unbound: Vec::new(),
        };
    }
    for change in &entry.changes {
        if let Change::ProfileShortcut(title) = &change.change
            && base
                .as_ref()
                .and_then(|profile| shortcut_titled(profile, title))
                .is_none()
        {
            problems.push(Problem::new(
                FILE,
                format!("appProfiles[{}].bindingOverrides", entry.position.index),
                "profile shortcut refers to no shortcut of the app's profile",
            ));
        }
    }
    let empty = ActionBindings::new([]);
    let own = base.as_ref().map_or(&empty, |profile| &profile.bindings);
    let mut bound = Vec::new();
    let mut unbound = Vec::new();
    for row in layered(own, base.as_ref(), &entry.changes) {
        match row.effect {
            Some(action) => bound.push((row.gesture, action)),
            None => unbound.push(row.gesture),
        }
    }
    ActionProfile {
        bundle_identifier,
        bindings: ActionBindings::new(bound),
        templates: base.as_ref().map_or_else(
            || ActionBindings::new([]),
            |profile| profile.templates.clone(),
        ),
        menu: base.and_then(|profile| profile.menu),
        unbound,
    }
}

/// A problem of a profile file, with the place of the entry.
fn profile_problem(file: &str, error: &ProfileError) -> Problem {
    let place = match (error.section, error.entry_index) {
        (ProfileSection::Bindings, None) => "top level".to_owned(),
        (ProfileSection::Bindings, Some(index)) => format!("bindings[{index}]"),
        (ProfileSection::Menu, None) => "menu".to_owned(),
        (ProfileSection::Menu, Some(index)) => format!("menu[{index}]"),
    };
    Problem::new(file, place, describe(&error.reason))
}

/// Reports profiles that replace a bundled one, and files for an app that another file already
/// gives. The first file by name wins.
fn check_profiles(profiles: &BTreeMap<String, ActionProfile>, problems: &mut Vec<Problem>) {
    let bundled: HashSet<String> = bundled_profiles()
        .map(|profile| profile.bundle_identifier.to_lowercase())
        .collect();
    let mut seen = HashSet::new();
    for (name, profile) in profiles {
        let file = format!("profiles/{name}");
        let app = profile.bundle_identifier.to_lowercase();
        if !seen.insert(app.clone()) {
            let reason = "another file already gives this app, this one is not used";
            problems.push(Problem::new(file, "top level", reason));
        } else if bundled.contains(&app) {
            let reason = "replaces the bundled profile of this app";
            problems.push(Problem::new(file, "top level", reason));
        }
    }
}

/// The configuration of `settings`: the start set with the file's changes on top, the profiles
/// of the user over it and then the bundled ones, the disabled actions removed, and the recognizer
/// with the tolerance.
fn configuration(settings: &Settings, user_profiles: Vec<ActionProfile>) -> Configuration {
    let global = ActionBindings::new(
        layered(&start_set(), None, &settings.changes)
            .into_iter()
            .filter_map(|row| row.effect.map(|action| (row.gesture, action))),
    );
    let catalog = ProfileCatalog::new(global, user_profiles.into_iter().chain(bundled_profiles()))
        .without_actions(&settings.disabled_actions);
    let defaults = RecognizerConfiguration::default();
    let recognizer = RecognizerConfiguration::new(
        f64::from(settings.direction_tolerance),
        defaults.boundary_tolerance(),
        defaults.maximum_directions(),
    );
    let excluded_apps: Vec<String> = settings
        .blocked_apps
        .iter()
        .filter(|entry| !entry.app.paused)
        .map(|entry| entry.app.app.clone())
        .collect();
    let sites = settings
        .blocked_sites
        .iter()
        .map(|entry| entry.site.clone())
        .collect();
    Configuration {
        engine: EngineConfiguration {
            catalog,
            recognizer,
            hud_enabled: settings.hud_enabled,
        },
        gestures_enabled: settings.gestures_enabled,
        checks_for_updates: settings.checks_for_updates,
        trigger: settings.trigger,
        trail: settings.trail,
        block_rules: BlockRules::new(excluded_apps.clone(), sites),
        excluded_apps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{Down, Left, Right, Up};
    use crate::TriggerButton;
    use crate::{
        BoundAction, CustomAction, Gesture, GestureAction, KeyCombination, ShortcutKey,
        ShortcutModifiers, bundled_catalog, start_set,
    };

    fn text(json: &str) -> Files {
        Files {
            settings: FileState::Text(json.to_owned()),
            profiles: Vec::new(),
        }
    }

    fn load(json: &str) -> Loaded {
        Loader::new()
            .load(text(json))
            .expect("a load gives a configuration")
    }

    fn global(loaded: &Loaded) -> &crate::ActionBindings {
        loaded.configuration.engine.catalog.bindings_for(None)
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
                profiles: Vec::new(),
            })
            .expect("a load gives a configuration");

        assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
        assert_eq!(loaded.report, LoadReport::default());
    }

    #[test]
    fn empty_object_gives_the_bundled_catalog_without_report() {
        let loaded = load("{}");

        assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn unknown_keys_and_null_fields_are_silent() {
        let loaded = load(r#"{"somethingElse": 1, "globalBindingOverrides": null}"#);

        assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn byte_order_mark_is_accepted() {
        let loaded = load("\u{FEFF}{}");

        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn changed_global_gesture_uses_the_built_in_action() {
        let loaded = load(r#"{"globalBindingOverrides":[{"gesture":["left"],"action":"undo"}]}"#);

        assert_eq!(
            global(&loaded).get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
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
            {"gesture":["left"],"action":"undo"},
            {"gesture":["up"],"action":"undo","removed":true},
            {"gesture":["down"],"action":"redo"}
        ]}"#;
        let loaded = load(json);

        assert_eq!(
            global(&loaded).get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(
            global(&loaded).get(&Gesture::new([Down])),
            Some(&BoundAction::BuiltIn(GestureAction::Redo))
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
            {"gesture":["left"],"action":"undo"},
            {"gesture":["left"],"action":"redo"}
        ]}"#;
        let loaded = load(json);

        assert_eq!(
            global(&loaded).get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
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

        assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
        assert_eq!(
            problems(&loaded),
            [(
                "top level".to_owned(),
                "not a JSON object, the defaults are used".to_owned()
            )]
        );
    }

    #[test]
    fn empty_file_uses_the_defaults_and_is_reported() {
        let loaded = load("");

        assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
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
                profiles: Vec::new(),
            })
            .expect("a load gives a configuration");

        assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn unreadable_file_uses_the_defaults_and_is_reported() {
        let loaded = Loader::new()
            .load(Files {
                settings: FileState::Unreadable,
                profiles: Vec::new(),
            })
            .expect("a load gives a configuration");

        assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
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

    #[test]
    fn disabled_action_loses_its_global_binding() {
        let loaded = load(r#"{"disabledActions":["back"]}"#);

        assert_eq!(global(&loaded).get(&Gesture::new([Left])), None);
        assert!(global(&loaded).get(&Gesture::new([Right])).is_some());
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn disabled_action_is_removed_in_every_app_profile() {
        let loaded = load(r#"{"disabledActions":["back"]}"#);

        for app in ["chrome.exe", "code.exe", "explorer.exe"] {
            assert_eq!(
                loaded
                    .configuration
                    .engine
                    .catalog
                    .bindings_for(Some(app))
                    .get(&Gesture::new([Left])),
                None,
                "{app}"
            );
        }
    }

    #[test]
    fn unknown_disabled_action_is_reported_and_the_rest_applies() {
        let loaded = load(r#"{"disabledActions":["nope","forward"]}"#);

        assert_eq!(global(&loaded).get(&Gesture::new([Right])), None);
        assert!(global(&loaded).get(&Gesture::new([Left])).is_some());
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn disabled_actions_that_are_not_an_array_are_reported() {
        let loaded = load(r#"{"disabledActions":"back"}"#);

        assert!(global(&loaded).get(&Gesture::new([Left])).is_some());
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn direction_tolerance_is_the_minimum_segment_length() {
        let loaded = load(r#"{"directionTolerance":35}"#);

        assert_eq!(
            loaded
                .configuration
                .engine
                .recognizer
                .minimum_segment_length(),
            35.0
        );
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn direction_tolerance_is_clamped_to_five_through_eighty() {
        let low = load(r#"{"directionTolerance":1}"#);
        let high = load(r#"{"directionTolerance":1000}"#);

        assert_eq!(
            low.configuration.engine.recognizer.minimum_segment_length(),
            5.0
        );
        assert_eq!(
            high.configuration
                .engine
                .recognizer
                .minimum_segment_length(),
            80.0
        );
        assert!(low.report.problems().is_empty());
        assert!(high.report.problems().is_empty());
    }

    #[test]
    fn direction_tolerance_without_a_value_takes_the_default() {
        let loaded = load(r#"{"directionTolerance":null}"#);

        assert_eq!(
            loaded
                .configuration
                .engine
                .recognizer
                .minimum_segment_length(),
            20.0
        );
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn fractional_direction_tolerance_takes_the_default_and_is_reported() {
        let loaded = load(r#"{"directionTolerance":20.5}"#);

        assert_eq!(
            loaded
                .configuration
                .engine
                .recognizer
                .minimum_segment_length(),
            20.0
        );
        assert_eq!(
            problems(&loaded),
            [(
                "directionTolerance".to_owned(),
                "directionTolerance must be an integer".to_owned()
            )]
        );
    }

    #[test]
    fn gestures_are_enabled_unless_the_file_pauses_them() {
        assert!(load("{}").configuration.gestures_enabled);
        assert!(
            !load(r#"{"gesturesEnabled":false}"#)
                .configuration
                .gestures_enabled
        );
    }

    #[test]
    fn gestures_enabled_of_the_wrong_type_is_reported_and_stays_on() {
        let loaded = load(r#"{"gesturesEnabled":"no"}"#);

        assert!(loaded.configuration.gestures_enabled);
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn the_hud_is_on_unless_the_file_switches_it_off() {
        assert!(load("{}").configuration.engine.hud_enabled);
        assert!(
            !load(r#"{"hudEnabled":false}"#)
                .configuration
                .engine
                .hud_enabled
        );
    }

    #[test]
    fn a_null_hud_setting_counts_as_on_without_a_report() {
        let loaded = load(r#"{"hudEnabled":null}"#);

        assert!(loaded.configuration.engine.hud_enabled);
        assert!(problems(&loaded).is_empty());
    }

    #[test]
    fn a_hud_value_of_the_wrong_type_is_reported_and_counts_as_on() {
        let loaded = load(r#"{"hudEnabled":"no"}"#);

        assert!(loaded.configuration.engine.hud_enabled);
        assert_eq!(
            problems(&loaded),
            [(
                "hudEnabled".to_owned(),
                "hudEnabled must be a boolean".to_owned()
            )]
        );
    }

    #[test]
    fn broken_file_keeps_the_last_valid_settings() {
        let mut loader = Loader::new();
        let valid = Files {
            settings: FileState::Text(
                r#"{"globalBindingOverrides":[{"gesture":["left"],"action":"undo"}]}"#.to_owned(),
            ),
            profiles: Vec::new(),
        };
        let broken = Files {
            settings: FileState::Text("{".to_owned()),
            profiles: Vec::new(),
        };
        loader
            .load(valid)
            .expect("the first load gives a configuration");
        let loaded = loader
            .load(broken)
            .expect("a changed input gives a configuration");

        assert_eq!(
            global(&loaded).get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn unreadable_file_keeps_the_last_valid_settings() {
        let mut loader = Loader::new();
        loader
            .load(text(r#"{"gesturesEnabled":false}"#))
            .expect("the first load gives a configuration");
        let loaded = loader
            .load(Files {
                settings: FileState::Unreadable,
                profiles: Vec::new(),
            })
            .expect("a changed input gives a configuration");

        assert!(!loaded.configuration.gestures_enabled);
    }

    #[test]
    fn next_valid_version_after_a_broken_one_applies() {
        let mut loader = Loader::new();
        loader
            .load(text(r#"{"gesturesEnabled":false}"#))
            .expect("first load");
        loader.load(text("{")).expect("broken load");
        let loaded = loader
            .load(text(r#"{"gesturesEnabled":true}"#))
            .expect("valid load");

        assert!(loaded.configuration.gestures_enabled);
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn deleted_file_gives_the_defaults_again() {
        let mut loader = Loader::new();
        loader
            .load(text(r#"{"gesturesEnabled":false}"#))
            .expect("first load");
        let loaded = loader
            .load(Files {
                settings: FileState::Missing,
                profiles: Vec::new(),
            })
            .expect("a changed input gives a configuration");

        assert!(loaded.configuration.gestures_enabled);
        assert_eq!(loaded.configuration.engine.catalog, bundled_catalog());
    }

    #[test]
    fn same_input_gives_nothing_new() {
        let mut loader = Loader::new();
        let files = text(r#"{"gesturesEnabled":false}"#);

        assert!(loader.load(files.clone()).is_some());
        assert!(loader.load(files).is_none());
    }

    #[test]
    fn same_broken_input_gives_nothing_new() {
        let mut loader = Loader::new();

        assert!(loader.load(text("{")).is_some());
        assert!(loader.load(text("{")).is_none());
    }

    const WORK: &str = r#"{"formatVersion":1,"bundleIdentifier":"work.exe","bindings":[{"gesture":["up"],"action":"undo"}]}"#;

    fn profile_files(files: &[(&str, &str)]) -> Files {
        Files {
            settings: FileState::Missing,
            profiles: files
                .iter()
                .map(|(name, json)| ((*name).to_owned(), FileState::Text((*json).to_owned())))
                .collect(),
        }
    }

    fn load_profiles(files: &[(&str, &str)]) -> Loaded {
        Loader::new()
            .load(profile_files(files))
            .expect("a first load gives a configuration")
    }

    fn app<'a>(loaded: &'a Loaded, app: &str) -> &'a crate::ActionBindings {
        loaded.configuration.engine.catalog.bindings_for(Some(app))
    }

    /// The file of the first problem.
    fn first_file(loaded: &Loaded) -> &str {
        &loaded.report.problems()[0].file
    }

    #[test]
    fn profile_for_a_new_app_is_used() {
        let loaded = load_profiles(&[("work.json", WORK)]);

        assert_eq!(
            app(&loaded, "work.exe").get(&Gesture::new([Up])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn profile_replaces_the_bundled_one_and_is_reported() {
        let json = r#"{"formatVersion":1,"bundleIdentifier":"chrome.exe","bindings":[{"gesture":["down"],"action":"undo"}]}"#;
        let loaded = load_profiles(&[("chrome.json", json)]);

        assert_eq!(
            app(&loaded, "chrome.exe").get(&Gesture::new([Down])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        // Reload is bound only by the bundled chrome profile, not by the start set.
        assert_eq!(
            app(&loaded, "chrome.exe").get(&Gesture::new([Left, Up])),
            None
        );
        assert_eq!(first_file(&loaded), "profiles/chrome.json");
        assert_eq!(
            problems(&loaded),
            [(
                "top level".to_owned(),
                "replaces the bundled profile of this app".to_owned()
            )]
        );
    }

    #[test]
    fn bundle_identifier_of_a_profile_is_matched_without_regard_to_case() {
        let json = r#"{"formatVersion":1,"bundleIdentifier":"CHROME.EXE","bindings":[]}"#;
        let loaded = load_profiles(&[("chrome.json", json)]);

        assert_eq!(
            app(&loaded, "chrome.exe").get(&Gesture::new([Left, Up])),
            None
        );
    }

    #[test]
    fn of_two_files_for_one_app_the_first_by_name_wins_and_the_other_is_reported() {
        let paste = r#"{"formatVersion":1,"bundleIdentifier":"work.exe","bindings":[{"gesture":["up"],"action":"redo"}]}"#;
        let loaded = load_profiles(&[("b.json", WORK), ("a.json", paste)]);

        assert_eq!(
            app(&loaded, "work.exe").get(&Gesture::new([Up])),
            Some(&BoundAction::BuiltIn(GestureAction::Redo))
        );
        assert_eq!(first_file(&loaded), "profiles/b.json");
        assert_eq!(
            problems(&loaded),
            [(
                "top level".to_owned(),
                "another file already gives this app, this one is not used".to_owned()
            )]
        );
    }

    #[test]
    fn broken_profile_keeps_the_last_valid_version() {
        let mut loader = Loader::new();
        loader
            .load(profile_files(&[("work.json", WORK)]))
            .expect("first load");
        let loaded = loader
            .load(profile_files(&[("work.json", "{")]))
            .expect("a changed input gives a configuration");

        assert_eq!(
            app(&loaded, "work.exe").get(&Gesture::new([Up])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert!(
            loaded
                .report
                .to_string()
                .contains("the last valid version stays in use")
        );
    }

    #[test]
    fn broken_profile_without_a_last_valid_version_gives_no_profile() {
        let loaded = load_profiles(&[("work.json", "[]")]);

        assert_eq!(
            *app(&loaded, "work.exe"),
            *bundled_catalog().bindings_for(None)
        );
        assert!(
            loaded
                .report
                .to_string()
                .contains("the bundled profile is used")
        );
    }

    #[test]
    fn deleted_profile_gives_the_bundled_profile_back() {
        let json = r#"{"formatVersion":1,"bundleIdentifier":"chrome.exe","bindings":[]}"#;
        let mut loader = Loader::new();
        loader
            .load(profile_files(&[("chrome.json", json)]))
            .expect("first load");
        let loaded = loader
            .load(profile_files(&[]))
            .expect("a changed input gives a configuration");

        assert_eq!(
            app(&loaded, "chrome.exe"),
            bundled_catalog().bindings_for(Some("chrome.exe"))
        );
    }

    #[test]
    fn faulty_entry_of_a_profile_is_reported_and_the_others_apply() {
        let json = r#"{"formatVersion":1,"bundleIdentifier":"work.exe","bindings":[
            {"gesture":["up"],"action":"undo"},
            {"gesture":["down"],"action":"unknownAction"}
        ]}"#;
        let loaded = load_profiles(&[("work.json", json)]);

        assert_eq!(
            app(&loaded, "work.exe").get(&Gesture::new([Up])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(first_file(&loaded), "profiles/work.json");
        assert_eq!(
            problems(&loaded),
            [("bindings[1]".to_owned(), "unknown action".to_owned())]
        );
    }

    fn with_app_profiles(app_profiles: &str) -> Loaded {
        load(&format!(r#"{{"appProfiles":[{app_profiles}]}}"#))
    }

    #[test]
    fn app_profile_changes_one_gesture_and_keeps_the_rest_of_the_bundled_profile() {
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"chrome.exe","bindingOverrides":[{"gesture":["down"],"action":"undo"}]}"#,
        );
        let chrome = app(&loaded, "chrome.exe");

        assert_eq!(
            chrome.get(&Gesture::new([Down])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(
            chrome.get(&Gesture::new([Left, Up])),
            bundled_catalog()
                .bindings_for(Some("chrome.exe"))
                .get(&Gesture::new([Left, Up]))
        );
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn switched_off_app_profile_uses_the_global_gestures() {
        let loaded = with_app_profiles(r#"{"bundleIdentifier":"chrome.exe","isEnabled":false}"#);

        assert_eq!(app(&loaded, "chrome.exe"), global(&loaded));
        assert_eq!(
            app(&loaded, "chrome.exe").get(&Gesture::new([Left, Up])),
            None
        );
    }

    #[test]
    fn deleted_app_profile_uses_the_global_gestures() {
        let loaded = with_app_profiles(r#"{"bundleIdentifier":"chrome.exe","deleted":true}"#);

        assert_eq!(app(&loaded, "chrome.exe"), global(&loaded));
    }

    #[test]
    fn switched_off_flag_without_a_file_profile_has_no_effect() {
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"notes.exe","isEnabled":false,"bindingOverrides":[{"gesture":["down"],"action":"undo"}]}"#,
        );

        assert_eq!(
            app(&loaded, "notes.exe").get(&Gesture::new([Down])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(
            app(&loaded, "notes.exe").get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Back))
        );
    }

    #[test]
    fn app_without_a_file_profile_gets_its_own_profile_over_the_global_gestures() {
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"notes.exe","bindingOverrides":[{"gesture":["up"],"action":"undo"}]}"#,
        );

        assert_eq!(
            app(&loaded, "notes.exe").get(&Gesture::new([Up])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(
            app(&loaded, "notes.exe").get(&Gesture::new([Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Back))
        );
    }

    #[test]
    fn removed_in_an_app_gives_the_global_gesture_back() {
        // Up, Left is Previous Tab in the bundled chrome profile and Undo in the global gestures.
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"chrome.exe","bindingOverrides":[{"gesture":["up","left"],"removed":true}]}"#,
        );

        assert_eq!(
            app(&loaded, "chrome.exe").get(&Gesture::new([Up, Left])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
    }

    #[test]
    fn profile_shortcut_uses_the_shortcut_of_the_apps_profile_with_that_title() {
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"chrome.exe","bindingOverrides":[{"gesture":["down","right"],"profileShortcut":"Reload"}]}"#,
        );

        assert_eq!(
            app(&loaded, "chrome.exe").get(&Gesture::new([Down, Right])),
            bundled_catalog()
                .bindings_for(Some("chrome.exe"))
                .get(&Gesture::new([Left, Up]))
        );
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn unknown_profile_shortcut_gives_no_action_and_no_global_fallback() {
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"chrome.exe","bindingOverrides":[{"gesture":["left"],"profileShortcut":"No Such Title"}]}"#,
        );

        assert_eq!(app(&loaded, "chrome.exe").get(&Gesture::new([Left])), None);
    }

    #[test]
    fn app_profile_is_laid_over_the_user_file_profile() {
        let mut loader = Loader::new();
        loader
            .load(profile_files(&[("work.json", WORK)]))
            .expect("first load");
        let settings = r#"{"appProfiles":[{"bundleIdentifier":"work.exe","bindingOverrides":[{"gesture":["down"],"action":"redo"}]}]}"#;
        let loaded = loader
            .load(Files {
                settings: FileState::Text(settings.to_owned()),
                profiles: vec![("work.json".to_owned(), FileState::Text(WORK.to_owned()))],
            })
            .expect("a changed input gives a configuration");

        assert_eq!(
            app(&loaded, "work.exe").get(&Gesture::new([Up])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(
            app(&loaded, "work.exe").get(&Gesture::new([Down])),
            Some(&BoundAction::BuiltIn(GestureAction::Redo))
        );
    }

    #[test]
    fn repeated_app_entry_keeps_the_first_and_is_reported() {
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"chrome.exe","bindingOverrides":[{"gesture":["down"],"action":"undo"}]},
               {"bundleIdentifier":"CHROME.EXE","bindingOverrides":[{"gesture":["down"],"action":"redo"}]}"#,
        );

        assert_eq!(
            app(&loaded, "chrome.exe").get(&Gesture::new([Down])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(
            problems(&loaded),
            [(
                "appProfiles[1]".to_owned(),
                "bundle identifier is repeated, the first entry is kept".to_owned()
            )]
        );
    }

    #[test]
    fn app_name_with_spaces_is_accepted() {
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"My App.exe","bindingOverrides":[{"gesture":["down"],"action":"undo"}]}"#,
        );

        assert_eq!(
            app(&loaded, "my app.exe").get(&Gesture::new([Down])),
            Some(&BoundAction::BuiltIn(GestureAction::Undo))
        );
    }

    #[test]
    fn app_entry_without_bundle_identifier_is_reported_and_dropped() {
        let loaded = with_app_profiles(r#"{"isEnabled":false}"#);

        assert_eq!(loaded.report.problems().len(), 1);
        assert_eq!(
            app(&loaded, "chrome.exe"),
            bundled_catalog().bindings_for(Some("chrome.exe"))
        );
    }

    fn rewritten(on_disk: &str, enabled: bool) -> String {
        Loader::new()
            .edit(
                &FileState::Text(on_disk.to_owned()),
                &SettingsChange::GesturesEnabled(enabled),
            )
            .expect("a readable file gives a rewrite")
            .text
    }

    #[test]
    fn only_the_value_of_gestures_enabled_changes() {
        let on_disk = "{\r\n  \"directionTolerance\": 30,\r\n  \"gesturesEnabled\": true,\r\n  \"unknown\": [1, 2]\r\n}\r\n";

        assert_eq!(
            rewritten(on_disk, false),
            "{\r\n  \"directionTolerance\": 30,\r\n  \"gesturesEnabled\": false,\r\n  \"unknown\": [1, 2]\r\n}\r\n"
        );
    }

    #[test]
    fn empty_object_gets_the_key_without_a_separator() {
        assert_eq!(rewritten("{}", false), "{\"gesturesEnabled\": false}");
    }

    #[test]
    fn key_is_inserted_first_when_the_object_has_members() {
        assert_eq!(
            rewritten("{ \"a\": 1 }", false),
            "{\"gesturesEnabled\": false, \"a\": 1 }"
        );
    }

    #[test]
    fn byte_order_mark_is_kept() {
        assert_eq!(
            rewritten("\u{FEFF}{}", false),
            "\u{FEFF}{\"gesturesEnabled\": false}"
        );
    }

    #[test]
    fn last_of_repeated_keys_is_the_one_replaced() {
        assert_eq!(
            rewritten(
                "{\"gesturesEnabled\": true, \"gesturesEnabled\": true}",
                false
            ),
            "{\"gesturesEnabled\": true, \"gesturesEnabled\": false}"
        );
    }

    #[test]
    fn escaped_key_is_found() {
        assert_eq!(
            rewritten("{\"gestures\\u0045nabled\": true}", false),
            "{\"gestures\\u0045nabled\": false}"
        );
    }

    #[test]
    fn rewritten_text_loads_with_the_new_value() {
        let text = rewritten(
            "{\"directionTolerance\": 30, \"gesturesEnabled\": true}",
            false,
        );

        let loaded = load(&text);

        assert!(!loaded.configuration.gestures_enabled);
        assert_eq!(
            loaded
                .configuration
                .engine
                .recognizer
                .minimum_segment_length(),
            30.0
        );
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn missing_file_gets_a_loadable_object() {
        let rewrite = Loader::new()
            .edit(&FileState::Missing, &SettingsChange::GesturesEnabled(false))
            .expect("a missing file gives a rewrite");

        assert!(!rewrite.keep_invalid);
        assert!(!load(&rewrite.text).configuration.gestures_enabled);
    }

    #[test]
    fn unreadable_file_is_not_rewritten() {
        assert_eq!(
            Loader::new().edit(
                &FileState::Unreadable,
                &SettingsChange::GesturesEnabled(false)
            ),
            Err(Refusal::Unreadable)
        );
    }

    #[test]
    fn broken_file_is_kept_aside_and_built_on_the_last_valid_text() {
        let mut loader = Loader::new();
        loader
            .load(text("{\"directionTolerance\": 30}"))
            .expect("the first load gives a configuration");

        let rewrite = loader
            .edit(
                &FileState::Text("{".to_owned()),
                &SettingsChange::GesturesEnabled(false),
            )
            .expect("a broken file gives a rewrite");

        assert!(rewrite.keep_invalid);
        assert_eq!(
            rewrite.text,
            "{\"gesturesEnabled\": false,\"directionTolerance\": 30}"
        );
    }

    #[test]
    fn broken_file_without_a_last_valid_text_is_built_on_an_empty_object() {
        let rewrite = Loader::new()
            .edit(
                &FileState::Text("[".to_owned()),
                &SettingsChange::GesturesEnabled(true),
            )
            .expect("a broken file gives a rewrite");

        assert!(rewrite.keep_invalid);
        assert_eq!(rewrite.text, "{\"gesturesEnabled\": true}");
    }

    #[test]
    fn file_that_is_not_utf_8_is_kept_aside_too() {
        let rewrite = Loader::new()
            .edit(&FileState::NotUtf8, &SettingsChange::GesturesEnabled(false))
            .expect("a file that is not UTF-8 gives a rewrite");

        assert!(rewrite.keep_invalid);
    }

    #[test]
    fn missing_file_is_written_with_one_key_per_line() {
        let rewrite = Loader::new()
            .edit(&FileState::Missing, &SettingsChange::GesturesEnabled(false))
            .expect("a missing file gives a rewrite");

        assert_eq!(rewrite.text, "{\n  \"gesturesEnabled\": false\n}\n");
    }

    #[test]
    fn empty_file_counts_as_broken() {
        let rewrite = Loader::new()
            .edit(
                &FileState::Text(String::new()),
                &SettingsChange::GesturesEnabled(false),
            )
            .expect("an empty file gives a rewrite");

        assert!(rewrite.keep_invalid);
        assert_eq!(rewrite.text, "{\"gesturesEnabled\": false}");
    }

    #[test]
    fn change_is_built_on_the_file_and_not_on_what_was_loaded() {
        let mut loader = Loader::new();
        loader
            .load(text("{\"directionTolerance\": 30}"))
            .expect("the first load gives a configuration");

        let rewrite = loader
            .edit(
                &FileState::Text("{\"directionTolerance\": 40}".to_owned()),
                &SettingsChange::GesturesEnabled(false),
            )
            .expect("a readable file gives a rewrite");

        assert!(!rewrite.keep_invalid);
        assert_eq!(
            rewrite.text,
            "{\"gesturesEnabled\": false,\"directionTolerance\": 40}"
        );
    }

    fn trigger_of(json: &str) -> (Trigger, Vec<(String, String)>) {
        let loaded = load(&format!(r#"{{"gestureTrigger": {json}}}"#));
        (loaded.configuration.trigger, problems(&loaded))
    }

    #[test]
    fn no_trigger_in_the_file_is_the_right_button() {
        assert_eq!(load("{}").configuration.trigger, Trigger::default());
    }

    #[test]
    fn presets_without_modifier_keys_are_used() {
        let (middle, problems) = trigger_of(r#""middleButtonDrag""#);
        assert_eq!(middle.button(), TriggerButton::Middle);
        assert!(problems.is_empty());
        let (secondary, problems) = trigger_of(r#""secondaryButtonDrag""#);
        assert_eq!(secondary, Trigger::default());
        assert!(problems.is_empty());
    }

    #[test]
    fn modifier_presets_use_the_left_button_with_their_key() {
        for (preset, control, shift, alt) in [
            ("controlPrimaryButtonDrag", true, false, false),
            ("shiftPrimaryButtonDrag", false, true, false),
            ("optionPrimaryButtonDrag", false, false, true),
        ] {
            let (trigger, problems) = trigger_of(&format!("\"{preset}\""));

            assert_eq!(trigger.button(), TriggerButton::Left, "{preset}");
            let modifiers = trigger.modifiers();
            assert_eq!(
                (modifiers.control, modifiers.shift, modifiers.alt),
                (control, shift, alt),
                "{preset}"
            );
            assert!(problems.is_empty(), "{preset}");
        }
    }

    #[test]
    fn button_numbers_zero_to_four_are_accepted() {
        let expected = [
            (1, TriggerButton::Right),
            (2, TriggerButton::Middle),
            (3, TriggerButton::X1),
            (4, TriggerButton::X2),
        ];
        for (number, button) in expected {
            let (trigger, problems) = trigger_of(&format!(r#"{{"button": {number}}}"#));
            assert_eq!(trigger.button(), button, "{number}");
            assert!(problems.is_empty(), "{number}");
        }
    }

    #[test]
    fn left_button_without_a_modifier_key_is_refused_with_a_reason() {
        let (trigger, problems) = trigger_of(r#"{"button": 0}"#);

        assert_eq!(trigger, Trigger::default());
        assert_eq!(
            problems,
            [(
                "gestureTrigger".to_owned(),
                "the left button needs a modifier key".to_owned()
            )]
        );
    }

    #[test]
    fn button_numbers_from_five_to_thirty_one_are_refused_with_a_reason() {
        let (trigger, problems) = trigger_of(r#"{"button": 5}"#);

        assert_eq!(trigger, Trigger::default());
        assert_eq!(
            problems,
            [(
                "gestureTrigger".to_owned(),
                "this button is not supported".to_owned()
            )]
        );
    }

    #[test]
    fn unknown_button_numbers_are_refused() {
        let (trigger, problems) = trigger_of(r#"{"button": 40}"#);

        assert_eq!(trigger, Trigger::default());
        assert_eq!(problems[0].1, "unknown button number");
    }

    #[test]
    fn key_triggers_and_modifier_only_triggers_are_refused() {
        assert_eq!(
            trigger_of(r#"{"key": 105, "label": "F13"}"#).1[0].1,
            "key triggers are not supported"
        );
        assert_eq!(
            trigger_of(r#"{"modifiers": ["control"]}"#).1[0].1,
            "gestureTrigger needs a button number"
        );
    }

    #[test]
    fn unknown_preset_and_unknown_modifier_are_refused() {
        assert_eq!(
            trigger_of(r#""fingerDrag""#).1[0].1,
            "unknown trigger preset"
        );
        assert_eq!(
            trigger_of(r#"{"button": 1, "modifiers": ["hyper"]}"#).1[0].1,
            "unknown modifier key"
        );
    }

    #[test]
    fn a_trigger_with_modifier_keys_is_reported_and_the_right_button_is_used() {
        let (trigger, problems) = trigger_of(r#"{"button": 2, "modifiers": ["option"]}"#);

        assert_eq!(trigger.button(), TriggerButton::Middle);
        assert!(trigger.modifiers().alt);
        assert!(problems.is_empty());
    }

    #[test]
    fn modifier_preset_is_reported_and_the_right_button_is_used() {
        let (trigger, problems) = trigger_of(r#""optionPrimaryButtonDrag""#);

        assert_eq!(trigger.button(), TriggerButton::Left);
        assert!(trigger.modifiers().alt);
        assert!(problems.is_empty());
    }

    #[test]
    fn a_trigger_of_the_wrong_type_is_reported_and_the_right_button_is_used() {
        let (trigger, problems) = trigger_of("42");

        assert_eq!(trigger, Trigger::default());
        assert_eq!(
            problems[0].1,
            "gestureTrigger is neither a preset nor an object"
        );
    }

    #[test]
    fn disabled_app_is_excluded_in_lower_case() {
        let loaded = load(r#"{"disabledApps": [{"bundleIdentifier": "Game.EXE"}]}"#);

        assert_eq!(loaded.configuration.excluded_apps, ["game.exe"]);
        assert!(loaded.report.problems().is_empty());
    }

    #[test]
    fn paused_entry_does_not_exclude_its_app() {
        let loaded =
            load(r#"{"disabledApps": [{"bundleIdentifier": "game.exe", "paused": true}]}"#);

        assert!(loaded.configuration.excluded_apps.is_empty());
    }

    #[test]
    fn first_entry_of_an_app_counts_even_when_paused() {
        let loaded = load(
            r#"{"disabledApps": [
                {"bundleIdentifier": "game.exe", "paused": true},
                {"bundleIdentifier": "GAME.exe"}
            ]}"#,
        );

        assert!(loaded.configuration.excluded_apps.is_empty());
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn app_name_with_spaces_and_a_name_field_are_accepted() {
        let loaded =
            load(r#"{"disabledApps": [{"bundleIdentifier": "My Game.exe", "name": "My Game"}]}"#);

        assert_eq!(loaded.configuration.excluded_apps, ["my game.exe"]);
    }

    #[test]
    fn blank_identifier_is_reported_and_dropped() {
        let loaded = load(r#"{"disabledApps": [{"bundleIdentifier": "  "}]}"#);

        assert!(loaded.configuration.excluded_apps.is_empty());
        assert_eq!(loaded.report.problems().len(), 1);
    }

    #[test]
    fn blocked_apps_and_websites_become_rules() {
        let (loader, loaded) = Loader::start(text(
            r#"{
                "disabledApps": [{"bundleIdentifier": "Game.EXE"}],
                "disabledSites": ["figma.com"]
            }"#,
        ));

        let rules = &loaded.configuration.block_rules;
        assert!(rules.blocks_app("game.exe"));
        assert!(rules.needs_address("chrome.exe").is_some());
        assert_eq!(loader.view().blocked_sites, ["figma.com"]);
        assert!(load("{}").configuration.block_rules.is_empty());
    }

    #[test]
    fn unreadable_settings_or_profile_file_asks_for_another_read() {
        let files = |settings: FileState, profile: FileState| Files {
            settings,
            profiles: vec![("work.json".to_owned(), profile)],
        };

        assert!(files(FileState::Unreadable, FileState::Missing).has_unreadable());
        assert!(files(FileState::Missing, FileState::Unreadable).has_unreadable());
        assert!(!files(FileState::Missing, FileState::NotUtf8).has_unreadable());
    }

    #[test]
    fn a_built_in_action_without_a_windows_shortcut_is_reported() {
        let loaded = load(r#"{"globalBindingOverrides":[{"gesture":["down"],"action":"copy"}]}"#);

        assert_eq!(
            problems(&loaded),
            [(
                "globalBindingOverrides[0]".to_owned(),
                "this action has no Windows shortcut, the gesture does nothing".to_owned()
            )]
        );
    }

    #[test]
    fn a_command_without_a_shortcut_is_accepted() {
        let loaded = load(
            r#"{"globalBindingOverrides":[
                {"gesture":["down"],"action":"closeWindow"},
                {"gesture":["up"],"action":"openGestoSettings"}
            ]}"#,
        );

        assert_eq!(problems(&loaded), []);
    }

    #[test]
    fn a_profile_file_reports_what_windows_cannot_carry_out() {
        let json = r#"{"formatVersion":1,"bundleIdentifier":"work.exe","bindings":[
            {"gesture":["up"],"action":"copy"},
            {"gesture":["down"],"title":"Dash","shortcut":{"key":"-","modifiers":["control"]}}
        ]}"#;
        let loaded = load_profiles(&[("work.json", json)]);

        assert_eq!(loaded.report.problems().len(), 2);
        assert!(
            loaded
                .report
                .to_string()
                .contains("profiles/work.json: bindings")
        );
    }

    #[test]
    fn an_unknown_profile_shortcut_title_is_reported() {
        let loaded = with_app_profiles(
            r#"{"bundleIdentifier":"chrome.exe","bindingOverrides":[{"gesture":["left"],"profileShortcut":"No Such Title"}]}"#,
        );

        assert_eq!(
            problems(&loaded),
            [(
                "appProfiles[0].bindingOverrides".to_owned(),
                "profile shortcut refers to no shortcut of the app's profile".to_owned()
            )]
        );
    }

    #[test]
    fn the_configuration_says_whether_to_check_for_updates() {
        assert!(!load("{}").configuration.checks_for_updates);
        assert!(
            load(r#"{"checksForUpdates":true}"#)
                .configuration
                .checks_for_updates
        );
    }
}
