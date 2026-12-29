//! What the settings window shows.

use crate::{
    BoundAction, CustomAction, Gesture, GestureAction, KeyCombination, TrailLook, Trigger,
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
    /// Built-in actions that trigger nothing, in every app.
    pub disabled_actions: Vec<GestureAction>,
    /// The global gestures, short ones first.
    pub gestures: Vec<GestureRow>,
    /// The shortcuts of the user, in file order.
    pub user_shortcuts: Vec<UserShortcut>,
    /// The apps in which gestures are off, in file order.
    pub blocked_apps: Vec<BlockedApp>,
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
