//! Changes of the settings that the settings window asks for.

use serde_json::{Map, Value, json};

use crate::binding_layers::{Layered, layered, shortcut_titled};
use crate::json_text::{JsonText, Step};
use crate::settings::{
    ACTION_KEYS, GestureEntry, Position, Settings, ShortcutEntry, decode_settings,
};
use crate::{
    ActionBindings, ActionChoice, ActionProfile, BoundAction, Gesture, GestureAction,
    KeyCombination, RecognizerConfiguration, TrailColor, Trigger, TriggerButton, start_set,
    windows_shortcut,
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
        SettingsChange::Bind {
            scope,
            replaces,
            gesture,
            action,
        } => return bind(text, scope, replaces.as_ref(), gesture, action),
        SettingsChange::Unbind { scope, gesture } => return unbind(text, scope, gesture),
        SettingsChange::ActionEnabled { .. }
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

/// The text as JSON that can be changed.
fn json_of(text: &str) -> Result<JsonText, Refusal> {
    JsonText::parse(text).ok_or(Refusal::Unreadable)
}

/// What the text sets. Its problems do not matter here: they are reported when it is loaded.
fn settings_of(text: &str) -> Result<Settings, Refusal> {
    decode_settings(text)
        .map(|(settings, _)| settings)
        .map_err(|_| Refusal::Unreadable)
}

/// `path` with the steps of `rest` behind it.
fn below(path: &[Step<'static>], rest: &[Step<'static>]) -> Vec<Step<'static>> {
    [path, rest].concat()
}

/// Deletes the entries at `positions` from the array at `path`. Their repetitions go too,
/// because otherwise one of them would suddenly count.
fn remove_entries<'a>(
    json: &mut JsonText,
    path: &[Step<'static>],
    positions: impl IntoIterator<Item = &'a Position>,
) {
    let mut indexes: Vec<usize> = positions
        .into_iter()
        .flat_map(|position| position.repeats.iter().copied().chain([position.index]))
        .collect();
    indexes.sort_unstable();
    // From the end, so that the positions still to come stay right.
    for index in indexes.into_iter().rev() {
        json.remove(&below(path, &[Step::Index(index)]));
    }
}

/// One list of gesture entries: where it stands, what it is laid over and what it may refer to.
struct Place {
    path: Vec<Step<'static>>,
    base: ActionBindings,
    /// The profile whose shortcuts the entries may name, `None` for the global gestures.
    offers: Option<ActionProfile>,
    entries: Vec<GestureEntry>,
    shortcuts: Vec<ShortcutEntry>,
}

impl Place {
    fn find(text: &str, scope: &Scope) -> Result<Self, Refusal> {
        let settings = settings_of(text)?;
        match scope {
            Scope::Global => Ok(Self {
                path: vec![Step::Key("globalBindingOverrides")],
                base: start_set(),
                offers: None,
                entries: settings.changes,
                shortcuts: settings.user_shortcuts,
            }),
            Scope::App(_) => Err(Refusal::NotAvailable),
        }
    }

    /// The gestures as the window lists them.
    fn rows(&self) -> Vec<Layered> {
        layered(&self.base, self.offers.as_ref(), &self.entries)
    }

    /// The entry that counts for `gesture`.
    fn entry(&self, gesture: &Gesture) -> Option<&GestureEntry> {
        self.entries.iter().find(|entry| entry.gesture == *gesture)
    }

    /// What `gesture` does without any entry.
    fn default_choice(&self, gesture: &Gesture) -> Option<ActionChoice> {
        layered(&self.base, self.offers.as_ref(), &[])
            .into_iter()
            .find(|row| row.gesture == *gesture)
            .and_then(|row| row.choice)
    }

    /// Refuses an action that Windows cannot carry out or that does not exist here.
    fn check(&self, choice: &ActionChoice) -> Result<(), Refusal> {
        let is_available = match choice {
            ActionChoice::BuiltIn(action) => windows_shortcut(*action).is_some(),
            ActionChoice::UserShortcut(id) => self
                .shortcuts
                .iter()
                .any(|entry| entry.shortcut.id == *id),
            ActionChoice::ProfileShortcut(title) => self
                .offers
                .as_ref()
                .and_then(|profile| shortcut_titled(profile, title))
                .is_some_and(|action| {
                    matches!(action, BoundAction::Custom(custom) if custom.keys.is_sendable())
                }),
        };
        is_available.then_some(()).ok_or(Refusal::ActionUnavailable)
    }
}

/// Gives `gesture` an action. `replaces` is the gesture that is being changed, `None` for a new
/// one.
fn bind(
    text: &str,
    scope: &Scope,
    replaces: Option<&Gesture>,
    gesture: &Gesture,
    action: &NewAction,
) -> Result<String, Refusal> {
    let place = Place::find(text, scope)?;
    if gesture.is_empty() {
        return Err(Refusal::EmptyGesture);
    }
    let maximum = RecognizerConfiguration::default().maximum_directions();
    if gesture.directions().len() > maximum {
        return Err(Refusal::GestureTooLong { maximum });
    }
    let rows = place.rows();
    if replaces != Some(gesture)
        && let Some(taken) = rows.iter().find(|row| row.gesture == *gesture)
    {
        return Err(Refusal::GestureTaken {
            action: taken.shown.clone(),
        });
    }
    if let Some(old) = replaces
        && !rows.iter().any(|row| row.gesture == *old)
    {
        return Err(Refusal::GestureGone);
    }
    let NewAction::Existing(choice) = action else {
        return Err(Refusal::NotAvailable);
    };
    place.check(choice)?;
    let text = match replaces {
        Some(old) if old != gesture => unbind(text, scope, old)?,
        _ => text.to_owned(),
    };
    write_binding(&text, scope, gesture, choice)
}

/// Takes the action from `gesture`. A gesture that has one without an entry gets an entry that
/// removes it.
fn unbind(text: &str, scope: &Scope, gesture: &Gesture) -> Result<String, Refusal> {
    let place = Place::find(text, scope)?;
    if !place.rows().iter().any(|row| row.gesture == *gesture) {
        return Err(Refusal::GestureGone);
    }
    let mut json = json_of(text)?;
    let has_default = place.base.get(gesture).is_some();
    match place.entry(gesture) {
        Some(entry) if has_default => {
            set_action(&mut json, &place, entry, "removed", &Value::Bool(true));
        }
        Some(entry) => remove_entries(&mut json, &place.path, [&entry.position]),
        None => json.push(
            &place.path,
            &new_entry(gesture, "removed", Value::Bool(true)),
        ),
    }
    Ok(json.into_text())
}

/// Writes the action of `gesture` into its entry, or into a new one. The action that the gesture
/// has anyway needs no entry.
fn write_binding(
    text: &str,
    scope: &Scope,
    gesture: &Gesture,
    choice: &ActionChoice,
) -> Result<String, Refusal> {
    let place = Place::find(text, scope)?;
    let mut json = json_of(text)?;
    let (key, value) = match choice {
        ActionChoice::BuiltIn(action) => ("action", Value::from(action.name())),
        ActionChoice::UserShortcut(id) => ("userShortcut", Value::from(id.as_str())),
        ActionChoice::ProfileShortcut(title) => ("profileShortcut", Value::from(title.as_str())),
    };
    match place.entry(gesture) {
        Some(entry) => set_action(&mut json, &place, entry, key, &value),
        None if place.default_choice(gesture).as_ref() == Some(choice) => {}
        None => json.push(&place.path, &new_entry(gesture, key, value)),
    }
    Ok(json.into_text())
}

/// Changes what an entry does and keeps its other fields.
fn set_action(
    json: &mut JsonText,
    place: &Place,
    entry: &GestureEntry,
    key: &'static str,
    value: &Value,
) {
    let item = below(&place.path, &[Step::Index(entry.position.index)]);
    for other in ACTION_KEYS {
        if other != key {
            json.remove(&below(&item, &[Step::Key(other)]));
        }
    }
    json.set(&below(&item, &[Step::Key(key)]), value);
}

/// An entry for `gesture` with one action key.
fn new_entry(gesture: &Gesture, key: &str, value: Value) -> Value {
    let directions: Vec<Value> = gesture
        .directions()
        .iter()
        .map(|direction| Value::from(direction.name()))
        .collect();
    let mut entry = Map::new();
    entry.insert("gesture".to_owned(), Value::Array(directions));
    entry.insert(key.to_owned(), value);
    Value::Object(entry)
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
mod gesture_tests;
#[cfg(test)]
mod support;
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
