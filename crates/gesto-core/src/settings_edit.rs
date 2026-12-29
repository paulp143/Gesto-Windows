//! Changes of the settings that the settings window asks for.

use serde_json::{Value, json};

use crate::json_text::{JsonText, Step};
use crate::{
    ActionChoice, BoundAction, Gesture, GestureAction, KeyCombination, TrailColor, Trigger,
    TriggerButton,
};

/// Where a gesture applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Scope {
    /// In every app.
    Global,
    /// Only in the app with this program file, in lower case.
    App(String),
}

/// The action a gesture gets.
#[derive(Clone, Debug, PartialEq)]
pub enum NewAction {
    /// One that exists.
    Existing(ActionChoice),
    /// A shortcut that was just recorded. It becomes a shortcut of the user.
    Recorded {
        /// Its name.
        title: String,
        /// Its keys.
        keys: KeyCombination,
    },
}

/// One change of the settings.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsChange {
    /// Recognize gestures or pause.
    GesturesEnabled(bool),
    /// What starts a gesture.
    Trigger(Trigger),
    /// Gives a gesture an action.
    Bind {
        /// Where it applies.
        scope: Scope,
        /// The gesture that this one takes the place of. `None` for a new one.
        replaces: Option<Gesture>,
        /// The gesture.
        gesture: Gesture,
        /// Its action.
        action: NewAction,
    },
    /// Removes a gesture.
    Unbind {
        /// Where it applies.
        scope: Scope,
        /// The gesture.
        gesture: Gesture,
    },
    /// Switches a built-in action on or off, in every app.
    ActionEnabled {
        /// The action.
        action: GestureAction,
        /// `false` switches it off.
        enabled: bool,
    },
    /// Adds a shortcut that no gesture uses yet.
    AddShortcut {
        /// Its name.
        title: String,
        /// Its keys.
        keys: KeyCombination,
    },
    /// Renames a shortcut of the user.
    RenameShortcut {
        /// Which one.
        id: String,
        /// The new name.
        title: String,
    },
    /// Gives a shortcut of the user other keys.
    ShortcutKeys {
        /// Which one.
        id: String,
        /// The new keys.
        keys: KeyCombination,
    },
    /// Deletes a shortcut of the user and every use of it.
    DeleteShortcut {
        /// Which one.
        id: String,
    },
    /// Turns gestures off in an app.
    BlockApp {
        /// The name of its program file.
        app: String,
        /// Its display name.
        name: Option<String>,
    },
    /// Keeps a blocked app in the list but lets gestures work in it, or blocks it again.
    BlockedAppPaused {
        /// The name of its program file.
        app: String,
        /// `true` lets gestures work.
        paused: bool,
    },
    /// Removes an app from the blocked ones.
    UnblockApp {
        /// The name of its program file.
        app: String,
    },
    /// Adds an app for gestures of its own.
    AddApp {
        /// The name of its program file.
        app: String,
        /// Its display name.
        name: Option<String>,
    },
    /// Switches the profile of an app on or off.
    AppEnabled {
        /// The name of its program file.
        app: String,
        /// `false` leaves only the global gestures.
        enabled: bool,
    },
    /// Drops every change of an app. An app without a profile file disappears.
    ResetApp {
        /// The name of its program file.
        app: String,
    },
    /// Shortest movement that counts as a direction, in pixels.
    DirectionTolerance(u32),
    /// Width of the trail in pixels.
    TrailWidth(u32),
    /// Color of the trail.
    TrailColor(TrailColor),
    /// Whether an arrow marks the tip of the trail.
    TrailArrow(bool),
    /// Size of that arrow in percent.
    TrailArrowSize(u32),
}

/// Why a change was not made. Nothing is written then.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// The settings file cannot be read, and writing would lose what it holds.
    Unreadable,
    /// The gesture has no direction.
    EmptyGesture,
    /// The gesture has too many directions.
    GestureTooLong {
        /// The highest number of directions.
        maximum: usize,
    },
    /// The gesture already has an action.
    GestureTaken {
        /// That action. `None` if it refers to a shortcut that does not exist.
        action: Option<BoundAction>,
    },
    /// The gesture to replace is gone.
    GestureGone,
    /// The action does not exist or has no Windows shortcut.
    ActionUnavailable,
    /// The name is blank, too long or contains control characters.
    BlankTitle,
    /// Windows cannot send the shortcut.
    NotSendable,
    /// The shortcut is gone.
    ShortcutGone,
    /// The name of the program file is blank or contains control characters.
    InvalidApp,
    /// The profile of the app is switched off.
    AppSwitchedOff,
    /// This version cannot make this change yet.
    NotAvailable,
}

/// The settings text with `change` applied. Everything the change does not concern keeps its
/// bytes. A refused change has no effect.
pub(crate) fn apply(text: &str, change: &SettingsChange) -> Result<String, Refusal> {
    let mut json = JsonText::parse(text).ok_or(Refusal::Unreadable)?;
    match change {
        SettingsChange::GesturesEnabled(enabled) => {
            json.set(&[Step::Key("gesturesEnabled")], &Value::Bool(*enabled));
        }
        SettingsChange::Trigger(trigger) => {
            json.set(&[Step::Key("gestureTrigger")], &trigger_value(*trigger));
        }
        SettingsChange::Bind { .. }
        | SettingsChange::Unbind { .. }
        | SettingsChange::ActionEnabled { .. }
        | SettingsChange::AddShortcut { .. }
        | SettingsChange::RenameShortcut { .. }
        | SettingsChange::ShortcutKeys { .. }
        | SettingsChange::DeleteShortcut { .. }
        | SettingsChange::BlockApp { .. }
        | SettingsChange::BlockedAppPaused { .. }
        | SettingsChange::UnblockApp { .. }
        | SettingsChange::AddApp { .. }
        | SettingsChange::AppEnabled { .. }
        | SettingsChange::ResetApp { .. }
        | SettingsChange::DirectionTolerance(_)
        | SettingsChange::TrailWidth(_)
        | SettingsChange::TrailColor(_)
        | SettingsChange::TrailArrow(_)
        | SettingsChange::TrailArrowSize(_) => return Err(Refusal::NotAvailable),
    }
    Ok(json.into_text())
}

/// How `gestureTrigger` names a trigger: by its preset if Gesto has one, else by the number of
/// the button and the names of the keys.
fn trigger_value(trigger: Trigger) -> Value {
    let held = trigger.modifiers();
    let preset = match (trigger.button(), held.control, held.shift, held.alt) {
        (TriggerButton::Right, false, false, false) => Some("secondaryButtonDrag"),
        (TriggerButton::Middle, false, false, false) => Some("middleButtonDrag"),
        (TriggerButton::Left, false, false, true) => Some("optionPrimaryButtonDrag"),
        (TriggerButton::Left, true, false, false) => Some("controlPrimaryButtonDrag"),
        (TriggerButton::Left, false, true, false) => Some("shiftPrimaryButtonDrag"),
        _ => None,
    };
    if let Some(preset) = preset {
        return Value::from(preset);
    }
    let button = match trigger.button() {
        TriggerButton::Left => 0,
        TriggerButton::Right => 1,
        TriggerButton::Middle => 2,
        TriggerButton::X1 => 3,
        TriggerButton::X2 => 4,
    };
    let modifiers: Vec<&str> = [
        (held.control, "control"),
        (held.shift, "shift"),
        (held.alt, "option"),
    ]
    .into_iter()
    .filter_map(|(is_held, name)| is_held.then_some(name))
    .collect();
    if modifiers.is_empty() {
        json!({ "button": button })
    } else {
        json!({ "button": button, "modifiers": modifiers })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileState, Files, Loader, TriggerButton, TriggerModifiers};

    #[test]
    fn unchanged_value_gives_the_same_text() {
        let text = "{ \"gesturesEnabled\" : false }";

        assert_eq!(
            apply(text, &SettingsChange::GesturesEnabled(false)),
            Ok(text.to_owned())
        );
    }

    #[test]
    fn wrong_type_is_replaced() {
        assert_eq!(
            apply(
                "{\"gesturesEnabled\": \"no\"}",
                &SettingsChange::GesturesEnabled(false)
            ),
            Ok("{\"gesturesEnabled\": false}".to_owned())
        );
    }

    #[test]
    fn change_that_this_version_cannot_make_is_refused() {
        assert_eq!(
            apply("{}", &SettingsChange::TrailWidth(5)),
            Err(Refusal::NotAvailable)
        );
    }

    /// The trigger that Gesto runs with after loading `text`.
    fn loaded_trigger(text: &str) -> Trigger {
        let files = Files {
            settings: FileState::Text(text.to_owned()),
            profiles: Vec::new(),
        };
        let (_, loaded) = Loader::start(files);
        assert!(loaded.report.problems().is_empty(), "{text}");
        loaded.configuration.trigger
    }

    #[test]
    fn every_trigger_is_loaded_as_it_was_chosen() {
        let buttons = [
            TriggerButton::Left,
            TriggerButton::Right,
            TriggerButton::Middle,
            TriggerButton::X1,
            TriggerButton::X2,
        ];
        let mut checked = 0;
        for button in buttons {
            for held in 0..8 {
                let modifiers = TriggerModifiers {
                    control: held & 1 != 0,
                    shift: held & 2 != 0,
                    alt: held & 4 != 0,
                };
                let Some(trigger) = Trigger::new(button, modifiers) else {
                    continue;
                };
                let text = apply("{}", &SettingsChange::Trigger(trigger))
                    .expect("the trigger is accepted");
                assert_eq!(loaded_trigger(&text), trigger, "{text}");
                checked += 1;
            }
        }
        // Every combination but the plain left button.
        assert_eq!(checked, 39);
    }

    #[test]
    fn trigger_is_written_as_gesto_writes_it() {
        let written = |button, modifiers| {
            let trigger = Trigger::new(button, modifiers).expect("a valid trigger");
            apply("{}", &SettingsChange::Trigger(trigger)).expect("the trigger is accepted")
        };
        let none = TriggerModifiers::default();
        let shift = TriggerModifiers {
            shift: true,
            ..none
        };

        assert_eq!(
            written(TriggerButton::Right, none),
            "{\"gestureTrigger\": \"secondaryButtonDrag\"}"
        );
        assert_eq!(
            written(TriggerButton::Left, shift),
            "{\"gestureTrigger\": \"shiftPrimaryButtonDrag\"}"
        );
        assert_eq!(
            written(TriggerButton::X1, none),
            "{\"gestureTrigger\": {\"button\":3}}"
        );
        assert_eq!(
            written(TriggerButton::Right, shift),
            "{\"gestureTrigger\": {\"button\":1,\"modifiers\":[\"shift\"]}}"
        );
    }
}
