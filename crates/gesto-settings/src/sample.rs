//! Made-up settings that show how the window looks. Nothing is read or saved. It goes away once
//! the window works with the real settings.

use gesto_core::Direction::{self, Down, Left, Right, Up};
use gesto_core::{
    ActionChoice, AppView, BlockedApp, BoundAction, CustomAction, DEFAULT_DIRECTION_TOLERANCE,
    Gesture, GestureAction, GestureRow, KeyCombination, RowState, SettingsChange, SettingsView,
    ShortcutKey, ShortcutModifiers, TrailLook, Trigger, UserShortcut,
};

/// The sample and the simple changes made to it.
pub struct Sample {
    /// What the window shows.
    pub view: SettingsView,
    /// Whether Gesto pretends to start at login.
    pub autostart: bool,
}

impl Sample {
    /// The sample as it is at the start.
    pub fn new() -> Self {
        Self {
            view: view(),
            autostart: true,
        }
    }

    /// Applies the changes of switches, sliders and lists. The others have no effect.
    pub fn apply(&mut self, change: &SettingsChange) {
        let view = &mut self.view;
        match change {
            SettingsChange::GesturesEnabled(enabled) => view.gestures_enabled = *enabled,
            SettingsChange::Trigger(trigger) => view.trigger = *trigger,
            SettingsChange::DirectionTolerance(points) => view.direction_tolerance = *points,
            SettingsChange::TrailWidth(width) => view.trail.width = *width,
            SettingsChange::TrailColor(color) => view.trail.color = *color,
            SettingsChange::TrailArrow(shown) => view.trail.arrow = *shown,
            SettingsChange::TrailArrowSize(percent) => view.trail.arrow_percent = *percent,
            SettingsChange::ActionEnabled { action, enabled } => {
                view.disabled_actions.retain(|disabled| disabled != action);
                if !enabled {
                    view.disabled_actions.push(*action);
                }
                for row in &mut view.gestures {
                    if row.action == Some(BoundAction::BuiltIn(*action)) {
                        row.state = if *enabled {
                            RowState::Active
                        } else {
                            RowState::SwitchedOff
                        };
                    }
                }
            }
            SettingsChange::BlockedAppPaused { app, paused } => {
                for blocked in &mut view.blocked_apps {
                    if blocked.app == *app {
                        blocked.paused = *paused;
                    }
                }
            }
            SettingsChange::AppEnabled { app, enabled } => {
                for profile in &mut view.apps {
                    if profile.app == *app {
                        profile.is_enabled = *enabled;
                    }
                }
            }
            _ => {}
        }
    }
}

impl Default for Sample {
    fn default() -> Self {
        Self::new()
    }
}

fn view() -> SettingsView {
    let built_in = |directions: &[Direction], action| GestureRow {
        gesture: Gesture::new(directions.iter().copied()),
        action: Some(BoundAction::BuiltIn(action)),
        choice: Some(ActionChoice::BuiltIn(action)),
        state: RowState::Active,
    };
    let mut gestures = vec![
        built_in(&[Left], GestureAction::Back),
        built_in(&[Right], GestureAction::Forward),
        built_in(&[Up, Left], GestureAction::Undo),
        built_in(&[Up, Right], GestureAction::Redo),
        built_in(&[Left, Right], GestureAction::CloseTab),
        built_in(&[Right, Left], GestureAction::ReopenTab),
    ];
    gestures.extend(
        custom(&[Down, Right], "Aktualisieren", 'r', false).map(|mut row| {
            row.choice = Some(ActionChoice::UserShortcut("reload".to_owned()));
            row
        }),
    );
    gestures.push(GestureRow {
        gesture: Gesture::new([Down, Up]),
        action: Some(BoundAction::BuiltIn(GestureAction::Spotlight)),
        choice: None,
        state: RowState::Unsupported,
    });

    let chrome: Vec<GestureRow> = [
        custom(&[Left, Up], "Reload", 'r', false),
        custom(&[Right, Up], "New Tab", 't', false),
        custom(&[Down, Right], "Downloads", 'j', false),
    ]
    .into_iter()
    .flatten()
    .collect();
    let code: Vec<GestureRow> = [
        custom(&[Left, Down], "New File", 'n', false),
        custom(&[Down, Up], "Command Palette", 'p', true),
    ]
    .into_iter()
    .flatten()
    .collect();
    let app =
        |app: &str, name: Option<&str>, has_file_profile, gestures: Vec<GestureRow>| AppView {
            app: app.to_owned(),
            name: name.map(str::to_owned),
            has_file_profile,
            is_enabled: true,
            is_changed: !has_file_profile,
            shortcuts: gestures.iter().filter_map(offered).collect(),
            gestures,
        };

    SettingsView {
        file_is_usable: true,
        gestures_enabled: true,
        trigger: Trigger::default(),
        direction_tolerance: DEFAULT_DIRECTION_TOLERANCE,
        trail: TrailLook::default(),
        disabled_actions: Vec::new(),
        gestures,
        user_shortcuts: control('r', false)
            .map(|keys| UserShortcut {
                id: "reload".to_owned(),
                title: "Aktualisieren".to_owned(),
                keys,
            })
            .into_iter()
            .collect(),
        blocked_apps: vec![
            BlockedApp {
                app: "game.exe".to_owned(),
                name: Some("Beispielspiel".to_owned()),
                paused: false,
            },
            BlockedApp {
                app: "mspaint.exe".to_owned(),
                name: Some("Paint".to_owned()),
                paused: true,
            },
        ],
        apps: vec![
            app("chrome.exe", None, true, chrome),
            app("code.exe", None, true, code),
            app("notes.exe", Some("Notizen"), false, Vec::new()),
        ],
    }
}

fn control(key: char, shift: bool) -> Option<KeyCombination> {
    let modifiers = ShortcutModifiers {
        control: true,
        shift,
        ..ShortcutModifiers::default()
    };
    KeyCombination::new(ShortcutKey::Character(key), modifiers)
}

fn custom(directions: &[Direction], title: &str, key: char, shift: bool) -> Option<GestureRow> {
    Some(GestureRow {
        gesture: Gesture::new(directions.iter().copied()),
        action: Some(BoundAction::Custom(CustomAction {
            title: title.to_owned(),
            keys: control(key, shift)?,
        })),
        choice: Some(ActionChoice::ProfileShortcut(title.to_owned())),
        state: RowState::Active,
    })
}

fn offered(row: &GestureRow) -> Option<CustomAction> {
    match &row.action {
        Some(BoundAction::Custom(action)) => Some(action.clone()),
        _ => None,
    }
}
