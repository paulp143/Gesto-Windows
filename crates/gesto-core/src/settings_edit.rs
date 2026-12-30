//! Changes of the settings that the settings window asks for.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use serde_json::{Map, Value, json};

use crate::ReleaseVersion;
use crate::binding_layers::{Layered, file_profile, layered, shortcut_titled};
use crate::json_text::{JsonText, Step};
use crate::profile::trim;
use crate::settings::{
    ACTION_KEYS, AppEntry, GestureEntry, Position, Settings, ShortcutEntry, decode_settings,
};
use crate::{
    ActionBindings, ActionChoice, ActionProfile, BlockedSite, BoundAction,
    DIRECTION_TOLERANCE_RANGE, Gesture, GestureAction, KeyCombination, RecognizerConfiguration,
    SiteProblem, TrailColor, TrailLook, Trigger, TriggerButton, start_set, windows_effect,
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
    /// Turns gestures off on a website and its subdomains.
    BlockSite {
        /// Its address, as the user entered it.
        address: String,
    },
    /// Removes a website from the blocked ones.
    UnblockSite {
        /// Its host, as the view shows it.
        host: String,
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
    /// Whether the HUD shows the gesture while it is drawn.
    HudEnabled(bool),
    /// Whether Gesto may ask GitHub for new versions.
    ChecksForUpdates(bool),
    /// The user was told about this version.
    AnnouncedUpdate(ReleaseVersion),
    /// The notes of this version have been shown.
    ReleaseNotesSeen(ReleaseVersion),
    /// The user has finished or skipped the tutorial.
    TutorialFinished,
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
    /// The text names no website.
    InvalidSite(SiteProblem),
    /// The profile of the app is switched off.
    AppSwitchedOff,
}

/// The profile files of the user, by file name.
type Profiles = BTreeMap<String, ActionProfile>;

/// The settings text with `change` applied. Everything the change does not concern keeps its
/// bytes. A refused change has no effect.
pub(crate) fn apply(
    text: &str,
    profiles: &Profiles,
    change: &SettingsChange,
) -> Result<String, Refusal> {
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
        } => {
            return in_scope(text, profiles, scope, |text| {
                bind(text, profiles, scope, replaces.as_ref(), gesture, action)
            });
        }
        SettingsChange::Unbind { scope, gesture } => {
            return in_scope(text, profiles, scope, |text| {
                unbind(text, profiles, scope, gesture)
            });
        }
        SettingsChange::ActionEnabled { action, enabled } => {
            return set_action_enabled(text, *action, *enabled);
        }
        SettingsChange::AddShortcut { title, keys } => {
            return add_shortcut(text, title, keys).map(|(text, _)| text);
        }
        SettingsChange::RenameShortcut { id, title } => return rename_shortcut(text, id, title),
        SettingsChange::ShortcutKeys { id, keys } => return set_shortcut_keys(text, id, keys),
        SettingsChange::DeleteShortcut { id } => return delete_shortcut(text, id),
        SettingsChange::BlockApp { app, name } => return block_app(text, app, name.as_deref()),
        SettingsChange::BlockedAppPaused { app, paused } => {
            return pause_blocked_app(text, app, *paused);
        }
        SettingsChange::UnblockApp { app } => return unblock_app(text, app),
        SettingsChange::BlockSite { address } => return block_site(text, address),
        SettingsChange::UnblockSite { host } => return unblock_site(text, host),
        SettingsChange::AddApp { app, name } => {
            return add_app(text, profiles, app, name.as_deref());
        }
        SettingsChange::AppEnabled { app, enabled } => return enable_app(text, app, *enabled),
        SettingsChange::ResetApp { app } => return reset_app(text, app),
        SettingsChange::DirectionTolerance(points) => json.set(
            &[Step::Key("directionTolerance")],
            &limited(*points, &DIRECTION_TOLERANCE_RANGE),
        ),
        SettingsChange::TrailWidth(width) => json.set(
            &[Step::Key("trailStyle"), Step::Key("width")],
            &limited(*width, &TrailLook::WIDTH),
        ),
        SettingsChange::TrailColor(color) => json.set(
            &[Step::Key("trailStyle"), Step::Key("color")],
            &Value::from(color.name()),
        ),
        SettingsChange::TrailArrow(is_shown) => json.set(
            &[Step::Key("trailEffects"), Step::Key("arrow")],
            &Value::Bool(*is_shown),
        ),
        SettingsChange::TrailArrowSize(percent) => json.set(
            &[Step::Key("trailEffects"), Step::Key("arrowSize")],
            &limited(*percent, &TrailLook::ARROW_PERCENT),
        ),
        SettingsChange::HudEnabled(enabled) => {
            json.set(&[Step::Key("hudEnabled")], &Value::Bool(*enabled));
        }
        SettingsChange::ChecksForUpdates(enabled) => {
            json.set(&[Step::Key("checksForUpdates")], &Value::Bool(*enabled));
        }
        SettingsChange::AnnouncedUpdate(version) => json.set(
            &[Step::Key("announcedUpdate")],
            &Value::from(version.to_string()),
        ),
        SettingsChange::ReleaseNotesSeen(version) => json.set(
            &[Step::Key("releaseNotesSeen")],
            &Value::from(version.to_string()),
        ),
        SettingsChange::TutorialFinished => {
            json.set(&[Step::Key("tutorialFinished")], &Value::Bool(true));
        }
    }
    Ok(json.into_text())
}

/// `value` within `range`, as Gesto reads it.
fn limited(value: u32, range: &RangeInclusive<u32>) -> Value {
    Value::from(value.clamp(*range.start(), *range.end()))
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
    fn find(text: &str, profiles: &Profiles, scope: &Scope) -> Result<Self, Refusal> {
        let settings = settings_of(text)?;
        match scope {
            Scope::Global => Ok(Self {
                path: vec![Step::Key("globalBindingOverrides")],
                base: start_set(),
                offers: None,
                entries: settings.changes,
                shortcuts: settings.user_shortcuts,
            }),
            Scope::App(app) => {
                let app = clean_app(app)?;
                let offers = file_profile(&app, profiles);
                // `in_scope` has made sure that there is an entry.
                let entry = settings
                    .app_profiles
                    .into_iter()
                    .find(|entry| is_for(entry, &app))
                    .ok_or(Refusal::InvalidApp)?;
                Ok(Self {
                    path: vec![
                        APP_PROFILES,
                        Step::Index(entry.position.index),
                        Step::Key("bindingOverrides"),
                    ],
                    base: offers.as_ref().map_or_else(
                        || ActionBindings::new([]),
                        |profile| profile.bindings.clone(),
                    ),
                    offers,
                    entries: entry.changes,
                    shortcuts: settings.user_shortcuts,
                })
            }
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
            ActionChoice::BuiltIn(action) => windows_effect(*action).is_some(),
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
    profiles: &Profiles,
    scope: &Scope,
    replaces: Option<&Gesture>,
    gesture: &Gesture,
    action: &NewAction,
) -> Result<String, Refusal> {
    let place = Place::find(text, profiles, scope)?;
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
    let (text, choice) = match action {
        NewAction::Existing(choice) => {
            place.check(choice)?;
            (text.to_owned(), choice.clone())
        }
        NewAction::Recorded { title, keys } => {
            let (text, id) = add_shortcut(text, title, keys)?;
            (text, ActionChoice::UserShortcut(id))
        }
    };
    let text = match replaces {
        Some(old) if old != gesture => {
            if let Some(moved) = move_entry(&text, profiles, scope, old, gesture, &choice)? {
                return Ok(moved);
            }
            unbind(&text, profiles, scope, old)?
        }
        _ => text,
    };
    write_binding(&text, profiles, scope, gesture, &choice)
}

/// Turns the entry of `old` into the one of `gesture`, so that its other fields stay. `None` if
/// that would not do: `old` has no entry of its own or a default that the entry has to remove, or
/// `gesture` has an entry already.
fn move_entry(
    text: &str,
    profiles: &Profiles,
    scope: &Scope,
    old: &Gesture,
    gesture: &Gesture,
    choice: &ActionChoice,
) -> Result<Option<String>, Refusal> {
    let place = Place::find(text, profiles, scope)?;
    let Some(entry) = place.entry(old) else {
        return Ok(None);
    };
    if place.base.get(old).is_some() || place.entry(gesture).is_some() {
        return Ok(None);
    }
    let mut json = json_of(text)?;
    let item = below(&place.path, &[Step::Index(entry.position.index)]);
    json.set(
        &below(&item, &[Step::Key("gesture")]),
        &directions_of(gesture),
    );
    let (key, value) = action_field(choice);
    set_action(&mut json, &place, entry, key, &value);
    // From the end, so that the positions still to come stay right. They all follow the entry.
    for index in entry.position.repeats.iter().rev() {
        json.remove(&below(&place.path, &[Step::Index(*index)]));
    }
    Ok(Some(json.into_text()))
}

/// Takes the action from `gesture`. A gesture that has one without an entry gets an entry that
/// removes it.
fn unbind(
    text: &str,
    profiles: &Profiles,
    scope: &Scope,
    gesture: &Gesture,
) -> Result<String, Refusal> {
    let place = Place::find(text, profiles, scope)?;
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
    profiles: &Profiles,
    scope: &Scope,
    gesture: &Gesture,
    choice: &ActionChoice,
) -> Result<String, Refusal> {
    let place = Place::find(text, profiles, scope)?;
    let mut json = json_of(text)?;
    let (key, value) = action_field(choice);
    match place.entry(gesture) {
        Some(entry) => set_action(&mut json, &place, entry, key, &value),
        None if place.default_choice(gesture).as_ref() == Some(choice) => {}
        None => json.push(&place.path, &new_entry(gesture, key, value)),
    }
    Ok(json.into_text())
}

/// The key and value that give an entry this action.
fn action_field(choice: &ActionChoice) -> (&'static str, Value) {
    match choice {
        ActionChoice::BuiltIn(action) => ("action", Value::from(action.name())),
        ActionChoice::UserShortcut(id) => ("userShortcut", Value::from(id.as_str())),
        ActionChoice::ProfileShortcut(title) => ("profileShortcut", Value::from(title.as_str())),
    }
}

/// The directions of a gesture as an entry names them.
fn directions_of(gesture: &Gesture) -> Value {
    Value::Array(
        gesture
            .directions()
            .iter()
            .map(|direction| Value::from(direction.name()))
            .collect(),
    )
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
    let mut entry = Map::new();
    entry.insert("gesture".to_owned(), directions_of(gesture));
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

/// Longest title of a shortcut, in characters, as in Gesto.
const MAXIMUM_TITLE: usize = 40;

/// A title as it is stored: without space around it and not too long.
fn clean_title(title: &str) -> Result<String, Refusal> {
    let title = trim(title);
    if title.is_empty() || title.chars().any(char::is_control) {
        return Err(Refusal::BlankTitle);
    }
    let short: String = title.chars().take(MAXIMUM_TITLE).collect();
    Ok(trim(&short).to_owned())
}

/// The text as a JSON value, for what the decoder leaves out.
fn document_of(text: &str) -> Result<Value, Refusal> {
    let body = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    serde_json::from_str(body).map_err(|_| Refusal::Unreadable)
}

/// Whether `id` occurs anywhere in `value`. Entries that cannot be used count too, so that a new
/// shortcut never brings one of them back to life.
fn mentions(value: &Value, id: &str) -> bool {
    match value {
        Value::String(text) => trim(text) == id,
        Value::Array(items) => items.iter().any(|item| mentions(item, id)),
        Value::Object(members) => members.values().any(|member| mentions(member, id)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

/// Adds a shortcut and gives the new text and the id of the shortcut.
fn add_shortcut(
    text: &str,
    title: &str,
    keys: &KeyCombination,
) -> Result<(String, String), Refusal> {
    let title = clean_title(title)?;
    if !keys.is_sendable() {
        return Err(Refusal::NotSendable);
    }
    let document = document_of(text)?;
    let mut number = 1_usize;
    let mut id = format!("shortcut-{number}");
    while mentions(&document, &id) {
        number += 1;
        id = format!("shortcut-{number}");
    }
    let entry = json!({
        "id": id,
        "title": title,
        "shortcut": { "key": keys.key().name(), "modifiers": keys.modifiers().names() },
    });
    let mut json = json_of(text)?;
    json.push(&[Step::Key("userShortcuts")], &entry);
    Ok((json.into_text(), id))
}

/// Where the shortcut `id` stands.
fn shortcut_position(settings: &Settings, id: &str) -> Result<Position, Refusal> {
    settings
        .user_shortcuts
        .iter()
        .find(|entry| entry.shortcut.id == id)
        .map(|entry| entry.position.clone())
        .ok_or(Refusal::ShortcutGone)
}

fn rename_shortcut(text: &str, id: &str, title: &str) -> Result<String, Refusal> {
    let index = shortcut_position(&settings_of(text)?, id)?.index;
    let title = clean_title(title)?;
    let mut json = json_of(text)?;
    json.set(
        &[
            Step::Key("userShortcuts"),
            Step::Index(index),
            Step::Key("title"),
        ],
        &Value::from(title),
    );
    Ok(json.into_text())
}

fn set_shortcut_keys(text: &str, id: &str, keys: &KeyCombination) -> Result<String, Refusal> {
    let index = shortcut_position(&settings_of(text)?, id)?.index;
    if !keys.is_sendable() {
        return Err(Refusal::NotSendable);
    }
    let mut json = json_of(text)?;
    let values = [
        ("key", json!(keys.key().name())),
        ("modifiers", json!(keys.modifiers().names())),
    ];
    for (name, value) in &values {
        json.set(
            &[
                Step::Key("userShortcuts"),
                Step::Index(index),
                Step::Key("shortcut"),
                Step::Key(name),
            ],
            value,
        );
    }
    Ok(json.into_text())
}

/// Deletes a shortcut and every gesture that uses it, in all apps. Gestures of the start set and
/// of the app profiles get their own action back.
fn delete_shortcut(text: &str, id: &str) -> Result<String, Refusal> {
    let settings = settings_of(text)?;
    let shortcut = shortcut_position(&settings, id)?;
    let mut json = json_of(text)?;
    let choice = Some(ActionChoice::UserShortcut(id.to_owned()));
    let uses = |entries: &[GestureEntry]| -> Vec<Position> {
        entries
            .iter()
            .filter(|entry| entry.choice == choice)
            .map(|entry| entry.position.clone())
            .collect()
    };
    remove_entries(
        &mut json,
        &[Step::Key("globalBindingOverrides")],
        &uses(&settings.changes),
    );
    for app in &settings.app_profiles {
        let path = [
            Step::Key("appProfiles"),
            Step::Index(app.position.index),
            Step::Key("bindingOverrides"),
        ];
        remove_entries(&mut json, &path, &uses(&app.changes));
    }
    remove_entries(&mut json, &[Step::Key("userShortcuts")], [&shortcut]);
    Ok(json.into_text())
}

/// Switches a built-in action off or on, for every app. Its gestures keep their entries.
fn set_action_enabled(text: &str, action: GestureAction, enabled: bool) -> Result<String, Refusal> {
    let list = Step::Key("disabledActions");
    let mut json = json_of(text)?;
    if enabled {
        let document = document_of(text)?;
        let names = document
            .get("disabledActions")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        // From the end, so that the positions still to come stay right.
        for (index, name) in names.iter().enumerate().rev() {
            if name.as_str() == Some(action.name()) {
                json.remove(&[list, Step::Index(index)]);
            }
        }
    } else if !settings_of(text)?.disabled_actions.contains(&action) {
        json.push(&[list], &Value::from(action.name()));
    }
    Ok(json.into_text())
}

/// The array of the blocked apps.
const BLOCKED_APPS: Step<'static> = Step::Key("disabledApps");

/// The key of an app: its executable name, trimmed and in lower case.
fn clean_app(app: &str) -> Result<String, Refusal> {
    let app = trim(app);
    if app.is_empty() || app.chars().any(char::is_control) {
        return Err(Refusal::InvalidApp);
    }
    Ok(app.to_lowercase())
}

/// The fields of a new entry for an app. A blank name is left out.
fn app_fields(app: &str, name: Option<&str>) -> Map<String, Value> {
    let mut fields = Map::new();
    fields.insert("bundleIdentifier".to_owned(), Value::from(app));
    if let Some(name) = name.map(trim).filter(|name| !name.is_empty()) {
        fields.insert("name".to_owned(), Value::from(name));
    }
    fields
}

/// Blocks an app. A paused entry counts again.
fn block_app(text: &str, app: &str, name: Option<&str>) -> Result<String, Refusal> {
    let app = clean_app(app)?;
    let settings = settings_of(text)?;
    if settings
        .blocked_apps
        .iter()
        .any(|entry| entry.app.app == app)
    {
        return pause_blocked_app(text, &app, false);
    }
    let mut json = json_of(text)?;
    json.push(&[BLOCKED_APPS], &Value::Object(app_fields(&app, name)));
    Ok(json.into_text())
}

/// Pauses the entry of an app or makes it count again. Without an entry nothing changes.
fn pause_blocked_app(text: &str, app: &str, paused: bool) -> Result<String, Refusal> {
    let app = clean_app(app)?;
    let settings = settings_of(text)?;
    let mut json = json_of(text)?;
    if let Some(entry) = settings
        .blocked_apps
        .iter()
        .find(|entry| entry.app.app == app && entry.app.paused != paused)
    {
        let field = [
            BLOCKED_APPS,
            Step::Index(entry.position.index),
            Step::Key("paused"),
        ];
        if paused {
            json.set(&field, &Value::Bool(true));
        } else {
            // Gesto leaves the field out as well, so the entry looks as if it was never paused.
            json.remove(&field);
        }
    }
    Ok(json.into_text())
}

/// Removes all entries of an app.
fn unblock_app(text: &str, app: &str) -> Result<String, Refusal> {
    let app = clean_app(app)?;
    let settings = settings_of(text)?;
    let mut json = json_of(text)?;
    let positions = settings
        .blocked_apps
        .iter()
        .filter(|entry| entry.app.app == app)
        .map(|entry| &entry.position);
    remove_entries(&mut json, &[BLOCKED_APPS], positions);
    Ok(json.into_text())
}

/// The array of the blocked websites.
const BLOCKED_SITES: Step<'static> = Step::Key("disabledSites");

/// Blocks a website. One that is listed already stays as it is.
fn block_site(text: &str, address: &str) -> Result<String, Refusal> {
    let site = BlockedSite::parse(address).map_err(Refusal::InvalidSite)?;
    let settings = settings_of(text)?;
    let mut json = json_of(text)?;
    if !settings
        .blocked_sites
        .iter()
        .any(|entry| entry.site == site)
    {
        json.push(&[BLOCKED_SITES], &Value::from(site.host()));
    }
    Ok(json.into_text())
}

/// Removes all entries of a website.
fn unblock_site(text: &str, host: &str) -> Result<String, Refusal> {
    let site = BlockedSite::parse(host).map_err(Refusal::InvalidSite)?;
    let settings = settings_of(text)?;
    let mut json = json_of(text)?;
    let positions = settings
        .blocked_sites
        .iter()
        .filter(|entry| entry.site == site)
        .map(|entry| &entry.position);
    remove_entries(&mut json, &[BLOCKED_SITES], positions);
    Ok(json.into_text())
}

/// The array of the app profiles.
const APP_PROFILES: Step<'static> = Step::Key("appProfiles");

/// Whether `entry` belongs to `app`, which is in lower case.
fn is_for(entry: &AppEntry, app: &str) -> bool {
    entry.bundle_identifier.to_lowercase() == app
}

/// The text with a new entry for `app` that changes nothing yet.
fn push_app(text: &str, app: &str, name: Option<&str>) -> Result<String, Refusal> {
    let mut fields = app_fields(app, name);
    fields.insert("bindingOverrides".to_owned(), Value::Array(Vec::new()));
    let mut json = json_of(text)?;
    json.push(&[APP_PROFILES], &Value::Object(fields));
    Ok(json.into_text())
}

/// Runs `edit` for the gestures of `scope`. An app needs an entry for that. It gets one here, and
/// loses it again if the edit changes nothing.
fn in_scope(
    text: &str,
    profiles: &Profiles,
    scope: &Scope,
    edit: impl FnOnce(&str) -> Result<String, Refusal>,
) -> Result<String, Refusal> {
    let Scope::App(app) = scope else {
        return edit(text);
    };
    let app = clean_app(app)?;
    let settings = settings_of(text)?;
    if let Some(entry) = settings
        .app_profiles
        .iter()
        .find(|entry| is_for(entry, &app))
    {
        // Without a profile file the switch has no effect, as when loading.
        let is_off = !entry.enabled && file_profile(&app, profiles).is_some();
        if entry.deleted || is_off {
            return Err(Refusal::AppSwitchedOff);
        }
        return edit(text);
    }
    let prepared = push_app(text, &app, None)?;
    let edited = edit(&prepared)?;
    Ok(if edited == prepared {
        text.to_owned()
    } else {
        edited
    })
}

/// Lists an app. One with a profile file is listed anyway, and a deleted one comes back.
fn add_app(
    text: &str,
    profiles: &Profiles,
    app: &str,
    name: Option<&str>,
) -> Result<String, Refusal> {
    let app = clean_app(app)?;
    let settings = settings_of(text)?;
    match settings
        .app_profiles
        .iter()
        .find(|entry| is_for(entry, &app))
    {
        Some(entry) if entry.deleted => enable_app(text, &app, true),
        Some(_) => Ok(text.to_owned()),
        None if file_profile(&app, profiles).is_some() => Ok(text.to_owned()),
        None => push_app(text, &app, name),
    }
}

/// Switches the profile of an app on or off. Its changes stay.
fn enable_app(text: &str, app: &str, enabled: bool) -> Result<String, Refusal> {
    let app = clean_app(app)?;
    let settings = settings_of(text)?;
    let Some(entry) = settings
        .app_profiles
        .iter()
        .find(|entry| is_for(entry, &app))
    else {
        if enabled {
            return Ok(text.to_owned());
        }
        return enable_app(&push_app(text, &app, None)?, &app, false);
    };
    let index = entry.position.index;
    let field = |name: &'static str| [APP_PROFILES, Step::Index(index), Step::Key(name)];
    let mut json = json_of(text)?;
    if enabled {
        // On is what a missing field means.
        json.remove(&field("isEnabled"));
        json.remove(&field("deleted"));
    } else {
        json.set(&field("isEnabled"), &Value::Bool(false));
    }
    Ok(json.into_text())
}

/// Removes everything the settings say about an app: an own profile is gone, one from a file is
/// as it was.
fn reset_app(text: &str, app: &str) -> Result<String, Refusal> {
    let app = clean_app(app)?;
    let settings = settings_of(text)?;
    let mut json = json_of(text)?;
    let positions = settings
        .app_profiles
        .iter()
        .filter(|entry| is_for(entry, &app))
        .map(|entry| &entry.position);
    remove_entries(&mut json, &[APP_PROFILES], positions);
    Ok(json.into_text())
}

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod blocked_app_tests;
#[cfg(test)]
mod gesture_tests;
#[cfg(test)]
mod shortcut_tests;
#[cfg(test)]
mod site_tests;
#[cfg(test)]
mod support;
#[cfg(test)]
mod tests {
    use super::*;

    use crate::{FileState, Files, Loader, TriggerButton, TriggerModifiers};

    /// These tests need no profile files.
    fn apply(text: &str, change: &SettingsChange) -> Result<String, Refusal> {
        super::apply(text, &BTreeMap::new(), change)
    }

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

    /// What the window shows after `change` to `text`.
    fn view_after(text: &str, change: &SettingsChange) -> crate::SettingsView {
        let text = apply(text, change).expect("the change is accepted");
        let (loader, loaded) = crate::Loader::start(crate::Files {
            settings: crate::FileState::Text(text),
            profiles: Vec::new(),
        });
        assert!(loaded.report.problems().is_empty());
        loader.view()
    }

    #[test]
    fn the_look_of_the_trail_is_changed_field_by_field() {
        use crate::{Rgb, TrailColor};

        let color = TrailColor::Custom(Rgb {
            red: 0x35,
            green: 0x84,
            blue: 0xE4,
        });
        for text in [
            "{}",
            r#"{"trailStyle":{"width":7,"color":"accent"},"trailEffects":{"arrowSize":150}}"#,
        ] {
            let trail = |change| view_after(text, &change).trail;
            assert_eq!(trail(SettingsChange::TrailWidth(9)).width, 9);
            assert_eq!(trail(SettingsChange::TrailColor(color)).color, color);
            assert_eq!(
                trail(SettingsChange::TrailColor(TrailColor::Accent)).color,
                TrailColor::Accent
            );
            assert!(!trail(SettingsChange::TrailArrow(false)).arrow);
            assert_eq!(trail(SettingsChange::TrailArrowSize(80)).arrow_percent, 80);
        }
    }

    #[test]
    fn fields_of_the_trail_that_are_not_changed_stay() {
        let text = r##"{"trailStyle":{"color":"#3584E4","note":1,"width":7},"trailEffects":{"glow":true}}"##;

        let text = apply(text, &SettingsChange::TrailWidth(3)).expect("the change is accepted");
        let text =
            apply(&text, &SettingsChange::TrailArrow(false)).expect("the change is accepted");

        assert_eq!(
            text,
            r##"{"trailStyle":{"color":"#3584E4","note":1,"width":3},"trailEffects":{"arrow": false,"glow":true}}"##
        );
    }

    #[test]
    fn numbers_are_kept_within_their_range() {
        let view = |change| view_after("{}", &change);
        for (value, expected) in [(0, 1), (99, 12)] {
            assert_eq!(
                view(SettingsChange::TrailWidth(value)).trail.width,
                expected
            );
        }
        for (value, expected) in [(0, 50), (999, 200)] {
            let trail = view(SettingsChange::TrailArrowSize(value)).trail;
            assert_eq!(trail.arrow_percent, expected);
        }
        for (value, expected) in [(0, 5), (30, 30), (999, 80)] {
            let view = view(SettingsChange::DirectionTolerance(value));
            assert_eq!(view.direction_tolerance, expected);
        }
    }

    #[test]
    fn a_trail_value_of_the_wrong_type_is_replaced() {
        let text = apply(r#"{"trailStyle":5}"#, &SettingsChange::TrailWidth(3));

        assert_eq!(text.as_deref(), Ok(r#"{"trailStyle":{"width": 3}}"#));
    }

    #[test]
    fn switching_the_hud_survives_a_reload_and_keeps_the_rest() {
        assert!(!view_after("{}", &SettingsChange::HudEnabled(false)).hud_enabled);
        let off = r#"{"hudEnabled":false}"#;
        assert!(view_after(off, &SettingsChange::HudEnabled(true)).hud_enabled);

        let text = r#"{"future":[1, 2],"hudEnabled":true}"#;
        assert_eq!(
            apply(text, &SettingsChange::HudEnabled(false)).as_deref(),
            Ok(r#"{"future":[1, 2],"hudEnabled":false}"#)
        );
    }

    #[test]
    fn switching_update_checks_survives_a_reload_and_keeps_the_rest() {
        assert!(view_after("{}", &SettingsChange::ChecksForUpdates(true)).checks_for_updates);
        let on = r#"{"checksForUpdates":true}"#;
        assert!(!view_after(on, &SettingsChange::ChecksForUpdates(false)).checks_for_updates);

        let text = r#"{"future":[1, 2],"checksForUpdates":true}"#;
        assert_eq!(
            apply(text, &SettingsChange::ChecksForUpdates(false)).as_deref(),
            Ok(r#"{"future":[1, 2],"checksForUpdates":false}"#)
        );
    }

    #[test]
    fn the_announced_update_survives_a_reload() {
        let version = crate::ReleaseVersion::new(0, 3, 0);

        let view = view_after("{}", &SettingsChange::AnnouncedUpdate(version));

        assert_eq!(view.announced_update, Some(version));
    }

    #[test]
    fn what_gesto_remembers_survives_a_reload_and_keeps_the_rest() {
        let version = crate::ReleaseVersion::new(0, 2, 0);
        let seen = view_after("{}", &SettingsChange::ReleaseNotesSeen(version));
        assert_eq!(seen.release_notes_seen, Some(version));
        assert!(!seen.tutorial_finished);
        assert!(view_after("{}", &SettingsChange::TutorialFinished).tutorial_finished);

        let text = r#"{"future":[1, 2],"tutorialFinished":false}"#;
        assert_eq!(
            apply(text, &SettingsChange::TutorialFinished).as_deref(),
            Ok(r#"{"future":[1, 2],"tutorialFinished":true}"#)
        );
    }
}
