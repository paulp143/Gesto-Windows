//! What the settings window shows.

use std::collections::BTreeMap;

use crate::ReleaseVersion;
use crate::binding_layers::{Layered, file_profile, layered, offered};
use crate::bundled::bundled_profiles;
use crate::settings::{AppEntry, Settings};
use crate::start_set::works_on_windows;
use crate::{
    ActionBindings, ActionProfile, BoundAction, CustomAction, Gesture, GestureAction,
    KeyCombination, TrailLook, Trigger, start_set,
};

/// The settings as a user sees them, defaults included.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsView {
    /// `false` while `settings.json` is broken or cannot be read. The last valid settings are
    /// shown then.
    pub file_is_usable: bool,
    /// `false` while the user has paused gestures.
    pub gestures_enabled: bool,
    /// What starts a gesture.
    pub trigger: Trigger,
    /// Shortest movement that counts as a direction, in pixels.
    pub direction_tolerance: u32,
    /// How the trail looks.
    pub trail: TrailLook,
    /// Whether the HUD shows the gesture while it is drawn.
    pub hud_enabled: bool,
    /// Whether Gesto may ask GitHub for new versions.
    pub checks_for_updates: bool,
    /// The newest version that the user was told about.
    pub announced_update: Option<ReleaseVersion>,
    /// The last version whose notes the user has seen. `None` before 0.2.0.
    pub release_notes_seen: Option<ReleaseVersion>,
    /// Whether the user has finished or skipped the tutorial.
    pub tutorial_finished: bool,
    /// Built-in actions that trigger nothing, in every app.
    pub disabled_actions: Vec<GestureAction>,
    /// The global gestures, short ones first.
    pub gestures: Vec<GestureRow>,
    /// The shortcuts of the user, in file order.
    pub user_shortcuts: Vec<UserShortcut>,
    /// The apps in which gestures are off, in file order.
    pub blocked_apps: Vec<BlockedApp>,
    /// The websites in which gestures are off, by host, in file order.
    pub blocked_sites: Vec<String>,
    /// The apps with gestures of their own.
    pub apps: Vec<AppView>,
}

/// One gesture and what it does.
#[derive(Clone, Debug, PartialEq)]
pub struct GestureRow {
    /// The gesture.
    pub gesture: Gesture,
    /// What it triggers. `None` if it refers to a shortcut that does not exist.
    pub action: Option<BoundAction>,
    /// What the editor preselects. `None` if the action cannot be chosen on Windows.
    pub choice: Option<ActionChoice>,
    /// Whether it works.
    pub state: RowState,
}

/// Whether a gesture does something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowState {
    /// The gesture works.
    Active,
    /// The user has switched its action off.
    SwitchedOff,
    /// Windows cannot carry its action out.
    Unsupported,
}

/// An action that a user can choose for a gesture.
#[derive(Clone, Debug, PartialEq)]
pub enum ActionChoice {
    /// A built-in action.
    BuiltIn(GestureAction),
    /// The user's shortcut with this id.
    UserShortcut(String),
    /// The shortcut of the app's profile with this title. Only in an app.
    ProfileShortcut(String),
}

/// A shortcut that the user defined.
#[derive(Clone, Debug, PartialEq)]
pub struct UserShortcut {
    /// Its id in the settings file.
    pub id: String,
    /// Its name.
    pub title: String,
    /// The keys it sends.
    pub keys: KeyCombination,
}

/// An app in which gestures are off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedApp {
    /// The name of its program file, in lower case.
    pub app: String,
    /// Its display name, if the file gives one.
    pub name: Option<String>,
    /// `true` keeps the entry without blocking the app.
    pub paused: bool,
}

/// An app with gestures of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct AppView {
    /// The name of its program file, in lower case.
    pub app: String,
    /// Its display name, if the file gives one.
    pub name: Option<String>,
    /// Whether a profile comes with Gesto or lies in the `profiles` folder.
    pub has_file_profile: bool,
    /// `false` while only the global gestures apply in it.
    pub is_enabled: bool,
    /// Whether the settings file changes it.
    pub is_changed: bool,
    /// Its own gestures, without the global ones.
    pub gestures: Vec<GestureRow>,
    /// The shortcuts that its profile offers.
    pub shortcuts: Vec<CustomAction>,
}

/// What the settings window shows for `settings` and the profile files of the user.
pub(crate) fn view(
    settings: &Settings,
    profiles: &BTreeMap<String, ActionProfile>,
    file_is_usable: bool,
) -> SettingsView {
    let disabled = &settings.disabled_actions;
    SettingsView {
        file_is_usable,
        gestures_enabled: settings.gestures_enabled,
        trigger: settings.trigger,
        direction_tolerance: settings.direction_tolerance,
        trail: settings.trail,
        hud_enabled: settings.hud_enabled,
        checks_for_updates: settings.checks_for_updates,
        announced_update: settings.announced_update,
        release_notes_seen: settings.release_notes_seen,
        tutorial_finished: settings.tutorial_finished,
        disabled_actions: disabled.clone(),
        gestures: rows(layered(&start_set(), None, &settings.changes), disabled),
        user_shortcuts: settings
            .user_shortcuts
            .iter()
            .map(|entry| entry.shortcut.clone())
            .collect(),
        blocked_apps: settings
            .blocked_apps
            .iter()
            .map(|entry| entry.app.clone())
            .collect(),
        blocked_sites: settings
            .blocked_sites
            .iter()
            .map(|entry| entry.site.host().to_owned())
            .collect(),
        apps: app_views(settings, profiles),
    }
}

/// The rows of the list of gestures.
pub(crate) fn rows(layered: Vec<Layered>, disabled: &[GestureAction]) -> Vec<GestureRow> {
    layered
        .into_iter()
        .map(|row| GestureRow {
            state: state(row.effect.as_ref(), disabled),
            gesture: row.gesture,
            action: row.shown,
            choice: row.choice,
        })
        .collect()
}

fn state(effect: Option<&BoundAction>, disabled: &[GestureAction]) -> RowState {
    match effect {
        Some(action) if works_on_windows(action) => match action {
            BoundAction::BuiltIn(action) if disabled.contains(action) => RowState::SwitchedOff,
            _ => RowState::Active,
        },
        _ => RowState::Unsupported,
    }
}

/// The apps with a profile: the bundled ones, then those of the user's files by file name, then
/// those that only have an entry in the settings.
fn app_views(settings: &Settings, profiles: &BTreeMap<String, ActionProfile>) -> Vec<AppView> {
    let entries = settings
        .app_profiles
        .iter()
        .map(|entry| entry.bundle_identifier.to_lowercase());
    let mut keys: Vec<String> = Vec::new();
    for key in bundled_profiles()
        .map(|profile| profile.bundle_identifier.to_lowercase())
        .chain(
            profiles
                .values()
                .map(|profile| profile.bundle_identifier.to_lowercase()),
        )
        .chain(entries)
    {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys.into_iter()
        .filter_map(|app| {
            let entry = settings
                .app_profiles
                .iter()
                .find(|entry| entry.bundle_identifier.to_lowercase() == app);
            let base = file_profile(&app, profiles);
            app_view(app, entry, base.as_ref(), &settings.disabled_actions)
        })
        .collect()
}

/// `None` for an app whose profile the user deleted.
fn app_view(
    app: String,
    entry: Option<&AppEntry>,
    base: Option<&ActionProfile>,
    disabled: &[GestureAction],
) -> Option<AppView> {
    if entry.is_some_and(|entry| entry.deleted) {
        return None;
    }
    let is_switched_off = entry.is_some_and(|entry| !entry.enabled);
    let changes = entry.map_or(&[][..], |entry| entry.changes.as_slice());
    let empty = ActionBindings::new([]);
    let own = base.map_or(&empty, |profile| &profile.bindings);
    Some(AppView {
        app,
        name: entry.and_then(|entry| entry.name.clone()),
        has_file_profile: base.is_some(),
        // Without a profile file there is nothing to switch off.
        is_enabled: base.is_none() || !is_switched_off,
        is_changed: is_switched_off || !changes.is_empty(),
        gestures: rows(layered(own, base, changes), disabled),
        shortcuts: base.map(choices).unwrap_or_default(),
    })
}

/// The shortcuts of a profile that a gesture can use. Of those with the same title the first one
/// counts.
fn choices(profile: &ActionProfile) -> Vec<CustomAction> {
    let mut choices: Vec<CustomAction> = Vec::new();
    for shortcut in offered(profile) {
        if !choices.iter().any(|known| known.title == shortcut.title) {
            choices.push(shortcut);
        }
    }
    choices.retain(|shortcut| shortcut.keys.is_sendable());
    choices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{Down, Left, Right, Up};
    use crate::{FileState, Files, Loader};

    fn files(settings: FileState, profiles: &[(&str, &str)]) -> Files {
        Files {
            settings,
            profiles: profiles
                .iter()
                .map(|(name, text)| ((*name).to_owned(), FileState::Text((*text).to_owned())))
                .collect(),
        }
    }

    fn view_of(settings: &str) -> SettingsView {
        let (loader, _) = Loader::start(files(FileState::Text(settings.to_owned()), &[]));
        loader.view()
    }

    fn row(rows: &[GestureRow], gesture: Gesture) -> &GestureRow {
        rows.iter()
            .find(|row| row.gesture == gesture)
            .expect("the gesture is listed")
    }

    fn app<'a>(view: &'a SettingsView, key: &str) -> &'a AppView {
        view.apps
            .iter()
            .find(|app| app.app == key)
            .expect("the app is listed")
    }

    #[test]
    fn defaults_show_the_start_set_and_the_bundled_apps() {
        for view in [
            Loader::new().view(),
            Loader::start(files(FileState::Missing, &[])).0.view(),
            view_of("{}"),
        ] {
            assert!(view.file_is_usable);
            assert!(view.gestures_enabled);
            assert_eq!(view.direction_tolerance, 20);
            assert_eq!(view.gestures.len(), 9);
            assert!(
                view.gestures
                    .iter()
                    .all(|row| row.state == RowState::Active)
            );
            let apps: Vec<&str> = view.apps.iter().map(|app| app.app.as_str()).collect();
            assert_eq!(
                apps,
                [
                    "chrome.exe",
                    "msedge.exe",
                    "brave.exe",
                    "firefox.exe",
                    "code.exe",
                    "explorer.exe"
                ]
            );
            assert!(
                view.apps
                    .iter()
                    .all(|app| app.has_file_profile && app.is_enabled && !app.is_changed)
            );
        }
    }

    #[test]
    fn switched_off_action_keeps_its_row() {
        let view = view_of(r#"{"disabledActions": ["back"]}"#);

        assert_eq!(view.disabled_actions, [GestureAction::Back]);
        assert_eq!(
            row(&view.gestures, Gesture::new([Left])).state,
            RowState::SwitchedOff
        );
        assert_eq!(
            row(&view.gestures, Gesture::new([Right])).state,
            RowState::Active
        );
    }

    #[test]
    fn what_windows_cannot_do_is_shown_as_unsupported() {
        let view = view_of(
            r#"{"globalBindingOverrides": [
                {"gesture": ["down"], "action": "copy"},
                {"gesture": ["up"], "userShortcut": "gone"},
                {"gesture": ["down", "up"], "activateApp": {"bundleIdentifier": "mail.exe"}}
            ]}"#,
        );

        let copy = row(&view.gestures, Gesture::new([Down]));
        assert_eq!(copy.state, RowState::Unsupported);
        assert_eq!(copy.action, Some(BoundAction::BuiltIn(GestureAction::Copy)));
        let gone = row(&view.gestures, Gesture::new([Up]));
        assert_eq!(gone.state, RowState::Unsupported);
        assert_eq!(gone.action, None);
        assert_eq!(
            gone.choice,
            Some(ActionChoice::UserShortcut("gone".to_owned()))
        );
        let mail = row(&view.gestures, Gesture::new([Down, Up]));
        assert_eq!(mail.state, RowState::Unsupported);
        assert!(matches!(mail.action, Some(BoundAction::ActivateApp(_))));
    }

    #[test]
    fn removed_gesture_is_not_listed() {
        let view =
            view_of(r#"{"globalBindingOverrides": [{"gesture": ["left"], "removed": true}]}"#);

        assert_eq!(view.gestures.len(), 8);
    }

    #[test]
    fn app_shows_its_own_gestures_and_the_shortcuts_of_its_profile() {
        let view = view_of(
            r#"{"appProfiles": [{"bundleIdentifier": "Chrome.exe", "name": "Chrome",
                "bindingOverrides": [
                    {"gesture": ["down"], "profileShortcut": "Reload"},
                    {"gesture": ["up", "left"], "removed": true}
                ]}]}"#,
        );

        let chrome = app(&view, "chrome.exe");
        assert_eq!(chrome.name.as_deref(), Some("Chrome"));
        assert!(chrome.is_changed);
        assert_eq!(chrome.gestures.len(), 4);
        let reload = row(&chrome.gestures, Gesture::new([Down]));
        assert_eq!(reload.state, RowState::Active);
        assert_eq!(
            reload.choice,
            Some(ActionChoice::ProfileShortcut("Reload".to_owned()))
        );
        let titles: Vec<&str> = chrome
            .shortcuts
            .iter()
            .map(|shortcut| shortcut.title.as_str())
            .collect();
        assert_eq!(
            titles,
            [
                "Previous Tab",
                "Next Tab",
                "Reload",
                "New Tab",
                "Stop Loading"
            ]
        );
    }

    #[test]
    fn switched_off_app_still_shows_its_gestures() {
        let view = view_of(
            r#"{"appProfiles": [
                {"bundleIdentifier": "chrome.exe", "isEnabled": false},
                {"bundleIdentifier": "tool.exe", "isEnabled": false}
            ]}"#,
        );

        assert!(!app(&view, "chrome.exe").is_enabled);
        assert!(app(&view, "chrome.exe").is_changed);
        assert_eq!(app(&view, "chrome.exe").gestures.len(), 4);
        // Without a profile file the flag has no effect.
        assert!(app(&view, "tool.exe").is_enabled);
        assert!(!app(&view, "tool.exe").has_file_profile);
    }

    #[test]
    fn deleted_app_is_not_listed_and_own_apps_come_last() {
        let work = r#"{"formatVersion": 1, "bundleIdentifier": "Work.exe", "bindings": []}"#;
        let settings = r#"{"appProfiles": [
            {"bundleIdentifier": "tool.exe"},
            {"bundleIdentifier": "chrome.exe", "deleted": true}
        ]}"#;
        let (loader, _) = Loader::start(files(
            FileState::Text(settings.to_owned()),
            &[("work.json", work)],
        ));

        let view = loader.view();
        let apps: Vec<&str> = view.apps.iter().map(|app| app.app.as_str()).collect();

        assert_eq!(
            apps,
            [
                "msedge.exe",
                "brave.exe",
                "firefox.exe",
                "code.exe",
                "explorer.exe",
                "work.exe",
                "tool.exe"
            ]
        );
    }

    #[test]
    fn broken_file_shows_the_last_valid_settings() {
        let (mut loader, _) = Loader::start(files(
            FileState::Text(r#"{"directionTolerance": 30}"#.to_owned()),
            &[],
        ));
        for broken in [
            FileState::Text("{".to_owned()),
            FileState::NotUtf8,
            FileState::Unreadable,
        ] {
            loader.load(files(broken, &[]));

            assert!(!loader.view().file_is_usable);
            assert_eq!(loader.view().direction_tolerance, 30);
        }

        loader.load(files(FileState::Missing, &[]));

        assert!(loader.view().file_is_usable);
        assert_eq!(loader.view().direction_tolerance, 20);
    }

    #[test]
    fn a_faulty_note_of_gesto_counts_as_none() {
        for value in [r#""0.2""#, "2", "null", r#""v0.2.0""#] {
            let view = view_of(&format!(r#"{{"releaseNotesSeen": {value}}}"#));

            assert_eq!(view.release_notes_seen, None, "{value}");
        }
        assert!(!view_of(r#"{"tutorialFinished": "yes"}"#).tutorial_finished);
    }
}
