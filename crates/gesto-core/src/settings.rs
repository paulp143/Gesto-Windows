//! Reads `settings.json` field by field, as Gesto does. A faulty entry is skipped and reported,
//! and the other entries still apply.

use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;

use serde_json::{Map, Value};

use crate::load_report::describe;
use crate::profile::{decode_gesture, decode_shortcut, trim, wrong_type};
use crate::{
    ActionBindings, BoundAction, CustomAction, Gesture, GestureAction, Problem, ProfileErrorReason,
    SystemFunction, Trigger, TriggerButton, TriggerModifiers, windows_shortcut,
};

const FILE: &str = "settings.json";

/// The report of a built-in action that this version cannot carry out.
pub(crate) const NO_WINDOWS_SHORTCUT: &str =
    "this action has no Windows shortcut, the gesture does nothing";

/// The values of `directionTolerance` that can be chosen, in pixels.
pub const DIRECTION_TOLERANCE_RANGE: RangeInclusive<u32> = 5..=80;
/// The value of `directionTolerance` without a setting.
pub const DEFAULT_DIRECTION_TOLERANCE: u32 = 20;

/// Keys that describe what a gesture does. Exactly one of them may be present.
const ACTION_KEYS: [&str; 6] = [
    "action",
    "system",
    "userShortcut",
    "profileShortcut",
    "activateApp",
    "removed",
];

/// What `settings.json` sets. Every field holds its default unless the file gives a valid value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settings {
    /// Gestures whose start binding is removed.
    pub(crate) removed: HashSet<Gesture>,
    /// Gestures that get a new action. Never overlaps with `removed`.
    pub(crate) bindings: ActionBindings,
    /// Built-in actions that trigger nothing, in every app.
    pub(crate) disabled_actions: Vec<GestureAction>,
    /// Smallest segment of a stroke that counts as a direction, in points.
    pub(crate) direction_tolerance: u32,
    /// `false` while the user has paused gestures.
    pub(crate) gestures_enabled: bool,
    /// The app-specific changes, in file order. A bundle identifier occurs once.
    pub(crate) app_profiles: Vec<AppEntry>,
    /// The mouse button that starts a gesture.
    pub(crate) trigger: Trigger,
    /// The bundle identifiers, in lower case, of the apps in which gestures are off.
    pub(crate) excluded_apps: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            removed: HashSet::new(),
            bindings: ActionBindings::new([]),
            disabled_actions: Vec::new(),
            direction_tolerance: DEFAULT_DIRECTION_TOLERANCE,
            gestures_enabled: true,
            app_profiles: Vec::new(),
            trigger: Trigger::default(),
            excluded_apps: Vec::new(),
        }
    }
}

/// One entry of `appProfiles`: the changes of one app.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AppEntry {
    /// Position of the entry in `appProfiles`, for the report.
    pub(crate) index: usize,
    /// The app's bundle identifier, trimmed.
    pub(crate) bundle_identifier: String,
    /// `false` switches the app's file profile off, so the app uses the global gestures.
    pub(crate) enabled: bool,
    /// `true` removes the app's file profile, as if it were switched off.
    pub(crate) deleted: bool,
    /// The changes, one per gesture. The first valid entry of a gesture wins.
    pub(crate) changes: Vec<(Gesture, Change)>,
}

/// What an entry does to its gesture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    /// The gesture gets this action.
    Bind(BoundAction),
    /// The gesture gets the shortcut of the app's profile with this title, if there is one.
    ProfileShortcut(String),
    /// The gesture has no action of its own any more, and the global gesture applies again.
    Remove,
    /// The gesture has no action, and the global gesture does not apply either. Windows cannot
    /// carry the entry out, and the text says why.
    Unsupported(&'static str),
}

/// Why one part of the file is not used.
enum Fault {
    /// A rule shared with profile files.
    Profile(ProfileErrorReason),
    /// A rule of the settings file, with its text.
    Setting(&'static str),
}

impl Fault {
    fn text(&self) -> String {
        match self {
            Self::Profile(reason) => describe(reason),
            Self::Setting(text) => (*text).to_owned(),
        }
    }
}

/// Reads the settings text. `Err` if the whole file is not a JSON object, otherwise the settings
/// and the problems found. A problem leaves the default of its field in place.
pub(crate) fn decode_settings(text: &str) -> Result<(Settings, Vec<Problem>), Problem> {
    // Gesto accepts a byte order mark, which some editors write.
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let Ok(Value::Object(top)) = serde_json::from_str::<Value>(text) else {
        return Err(Problem::new(
            FILE,
            "top level",
            describe(&ProfileErrorReason::InvalidJson),
        ));
    };
    let mut problems = Vec::new();
    let shortcuts = user_shortcuts(top.get("userShortcuts"), &mut problems);
    let mut settings =
        global_overrides(top.get("globalBindingOverrides"), &shortcuts, &mut problems);
    settings.disabled_actions = disabled_actions(top.get("disabledActions"), &mut problems);
    settings.direction_tolerance =
        direction_tolerance(top.get("directionTolerance"), &mut problems);
    settings.gestures_enabled = gestures_enabled(top.get("gesturesEnabled"), &mut problems);
    settings.app_profiles = app_profiles(top.get("appProfiles"), &shortcuts, &mut problems);
    settings.trigger = gesture_trigger(top.get("gestureTrigger"), &mut problems);
    settings.excluded_apps = excluded_apps(top.get("disabledApps"), &mut problems);
    Ok((settings, problems))
}

/// The items of an array field. `None` if the field is absent, `null` or not an array, and the
/// last case is reported.
fn array_field<'a>(
    value: Option<&'a Value>,
    field: &'static str,
    problems: &mut Vec<Problem>,
) -> Option<&'a [Value]> {
    match value {
        None | Some(Value::Null) => None,
        Some(Value::Array(items)) => Some(items),
        Some(_) => {
            let reason = describe(&wrong_type(field, "an array"));
            problems.push(Problem::new(FILE, field, reason));
            None
        }
    }
}

/// The shortcuts by their trimmed id. A repeated id keeps the first entry.
fn user_shortcuts(
    value: Option<&Value>,
    problems: &mut Vec<Problem>,
) -> HashMap<String, CustomAction> {
    let mut shortcuts = HashMap::new();
    let Some(items) = array_field(value, "userShortcuts", problems) else {
        return shortcuts;
    };
    for (index, item) in items.iter().enumerate() {
        let place = format!("userShortcuts[{index}]");
        match decode_user_shortcut(item) {
            Err(fault) => problems.push(Problem::new(FILE, place, fault.text())),
            Ok((id, _)) if shortcuts.contains_key(&id) => problems.push(Problem::new(
                FILE,
                place,
                "id is repeated, the first entry is kept",
            )),
            Ok((id, action)) => {
                shortcuts.insert(id, action);
            }
        }
    }
    shortcuts
}

fn decode_user_shortcut(item: &Value) -> Result<(String, CustomAction), Fault> {
    let fields = item
        .as_object()
        .ok_or(Fault::Setting("entry is not an object"))?;
    let id = text_field(fields, "id")?;
    if id.is_empty() {
        return Err(Fault::Setting("id is blank"));
    }
    if id.chars().any(char::is_control) {
        return Err(Fault::Setting("id contains control characters"));
    }
    let title = text_field(fields, "title")?;
    if title.is_empty() {
        return Err(Fault::Profile(ProfileErrorReason::MissingTitle));
    }
    let keys = decode_shortcut(fields.get("shortcut")).map_err(Fault::Profile)?;
    if !keys.is_sendable() {
        return Err(Fault::Setting("shortcut cannot be sent by Windows"));
    }
    let action = CustomAction {
        title: title.to_owned(),
        keys,
    };
    Ok((id.to_owned(), action))
}

/// A string field, trimmed. A missing field and one of the wrong type are reported differently.
fn text_field<'a>(fields: &'a Map<String, Value>, name: &'static str) -> Result<&'a str, Fault> {
    let value = fields
        .get(name)
        .ok_or(Fault::Profile(ProfileErrorReason::MissingField(name)))?;
    let text = value
        .as_str()
        .ok_or_else(|| Fault::Profile(wrong_type(name, "a string")))?;
    Ok(trim(text))
}

/// The global entries, as changes of the start set.
fn global_overrides(
    value: Option<&Value>,
    shortcuts: &HashMap<String, CustomAction>,
    problems: &mut Vec<Problem>,
) -> Settings {
    let mut settings = Settings::default();
    let changes = gesture_changes(
        value,
        "globalBindingOverrides",
        "globalBindingOverrides",
        shortcuts,
        false,
        problems,
    );
    let mut bound = Vec::new();
    for (gesture, change) in changes {
        match change {
            Change::Bind(action) => bound.push((gesture, action)),
            Change::Remove | Change::Unsupported(_) => {
                settings.removed.insert(gesture);
            }
            // Refused by `decode_override` outside of app profiles.
            Change::ProfileShortcut(_) => {}
        }
    }
    settings.bindings = ActionBindings::new(bound);
    settings
}

/// The entries of a field of gesture changes. The first valid entry of a gesture wins. A faulty
/// entry is reported and leaves the default of its gesture in place. `path` names the field in
/// the report, and `in_app` allows `profileShortcut`, which only app profiles know.
fn gesture_changes(
    value: Option<&Value>,
    field: &'static str,
    path: &str,
    shortcuts: &HashMap<String, CustomAction>,
    in_app: bool,
    problems: &mut Vec<Problem>,
) -> Vec<(Gesture, Change)> {
    let Some(items) = array_field(value, field, problems) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut changes = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let place = format!("{path}[{index}]");
        let (gesture, change) = match decode_override(item, shortcuts, in_app) {
            Ok(entry) => entry,
            Err(fault) => {
                problems.push(Problem::new(FILE, place, fault.text()));
                continue;
            }
        };
        if !seen.insert(gesture.clone()) {
            problems.push(Problem::new(
                FILE,
                place,
                "gesture is repeated, the first entry is kept",
            ));
            continue;
        }
        match &change {
            Change::Unsupported(text) => problems.push(Problem::new(FILE, place, *text)),
            Change::Bind(BoundAction::BuiltIn(action)) if windows_shortcut(*action).is_none() => {
                problems.push(Problem::new(FILE, place, NO_WINDOWS_SHORTCUT));
            }
            _ => {}
        }
        changes.push((gesture, change));
    }
    changes
}

/// One gesture entry: its gesture and its change. Checks the fields in schema order.
fn decode_override(
    item: &Value,
    shortcuts: &HashMap<String, CustomAction>,
    in_app: bool,
) -> Result<(Gesture, Change), Fault> {
    let fields = item
        .as_object()
        .ok_or(Fault::Setting("entry is not an object"))?;
    let gesture = decode_gesture(fields.get("gesture")).map_err(Fault::Profile)?;
    let present: Vec<(&str, &Value)> = ACTION_KEYS
        .iter()
        .filter_map(|key| fields.get(*key).map(|value| (*key, value)))
        .collect();
    let [(key, value)] = present.as_slice() else {
        return Err(Fault::Setting(
            "needs exactly one of action, system, userShortcut, profileShortcut, activateApp or removed",
        ));
    };
    let change = match *key {
        "action" => {
            let name = value
                .as_str()
                .ok_or_else(|| Fault::Profile(wrong_type("action", "a string")))?;
            let action = GestureAction::from_name(name).ok_or(Fault::Setting("unknown action"))?;
            Change::Bind(BoundAction::BuiltIn(action))
        }
        "system" => {
            let name = value
                .as_str()
                .ok_or_else(|| Fault::Profile(wrong_type("system", "a string")))?;
            SystemFunction::from_name(name).ok_or(Fault::Setting("unknown system function"))?;
            Change::Unsupported("system functions do not run on Windows")
        }
        "userShortcut" => {
            let id = value
                .as_str()
                .ok_or_else(|| Fault::Profile(wrong_type("userShortcut", "a string")))?;
            match shortcuts.get(trim(id)) {
                Some(action) => Change::Bind(BoundAction::Custom(action.clone())),
                None => Change::Unsupported("refers to no user shortcut"),
            }
        }
        "profileShortcut" => {
            if !in_app {
                return Err(Fault::Setting(
                    "profile shortcuts are only allowed in app profiles",
                ));
            }
            let title = value
                .as_str()
                .ok_or_else(|| Fault::Profile(wrong_type("profileShortcut", "a string")))?;
            let title = trim(title);
            if title.is_empty() {
                return Err(Fault::Profile(ProfileErrorReason::MissingTitle));
            }
            Change::ProfileShortcut(title.to_owned())
        }
        "activateApp" => {
            let app = value
                .as_object()
                .ok_or_else(|| Fault::Profile(wrong_type("activateApp", "an object")))?;
            let bundle = text_field(app, "bundleIdentifier")
                .map_err(|_| Fault::Setting("activateApp needs a bundle identifier"))?;
            if bundle.is_empty() {
                return Err(Fault::Setting("activateApp needs a bundle identifier"));
            }
            Change::Unsupported("activating apps does not run on Windows")
        }
        _ => match value {
            Value::Bool(true) => Change::Remove,
            _ => return Err(Fault::Setting("removed must be true")),
        },
    };
    Ok((gesture, change))
}

/// The built-in actions of `disabledActions`. Unknown names are reported and dropped.
fn disabled_actions(value: Option<&Value>, problems: &mut Vec<Problem>) -> Vec<GestureAction> {
    let Some(items) = array_field(value, "disabledActions", problems) else {
        return Vec::new();
    };
    let mut actions = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let place = format!("disabledActions[{index}]");
        match item.as_str() {
            None => problems.push(Problem::new(
                FILE,
                place,
                describe(&wrong_type("disabledActions item", "a string")),
            )),
            Some(name) => match GestureAction::from_name(name) {
                Some(action) => actions.push(action),
                None => problems.push(Problem::new(FILE, place, "unknown action")),
            },
        }
    }
    actions
}

/// `directionTolerance`: an integer, clamped to its range. Anything else takes the default.
fn direction_tolerance(value: Option<&Value>, problems: &mut Vec<Problem>) -> u32 {
    let (minimum, maximum) = DIRECTION_TOLERANCE_RANGE.into_inner();
    let default = DEFAULT_DIRECTION_TOLERANCE;
    match value {
        None | Some(Value::Null) => default,
        Some(value) => match value.as_i64() {
            Some(points) => u32::try_from(points.clamp(i64::from(minimum), i64::from(maximum)))
                .unwrap_or(default),
            None => {
                let reason = describe(&wrong_type("directionTolerance", "an integer"));
                problems.push(Problem::new(FILE, "directionTolerance", reason));
                default
            }
        },
    }
}

/// `gesturesEnabled`: a boolean. Anything else takes the default, `true`.
fn gestures_enabled(value: Option<&Value>, problems: &mut Vec<Problem>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::Bool(enabled)) => *enabled,
        Some(_) => {
            let reason = describe(&wrong_type("gesturesEnabled", "a boolean"));
            problems.push(Problem::new(FILE, "gesturesEnabled", reason));
            true
        }
    }
}

/// `gestureTrigger`: a preset name or an object with `button` and `modifiers`. A trigger that
/// cannot be used is reported and gives the right button.
fn gesture_trigger(value: Option<&Value>, problems: &mut Vec<Problem>) -> Trigger {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Trigger::default();
    };
    match decode_trigger(value) {
        Ok(trigger) => trigger,
        Err(reason) => {
            problems.push(Problem::new(FILE, "gestureTrigger", reason));
            Trigger::default()
        }
    }
}

/// The trigger that a `gestureTrigger` value names. The error is the reason for the report.
fn decode_trigger(value: &Value) -> std::result::Result<Trigger, &'static str> {
    if let Some(name) = value.as_str() {
        let none = TriggerModifiers::default();
        let option = TriggerModifiers { alt: true, ..none };
        let control = TriggerModifiers {
            control: true,
            ..none
        };
        let shift = TriggerModifiers {
            shift: true,
            ..none
        };
        return match name {
            "secondaryButtonDrag" => Ok(Trigger::default()),
            "middleButtonDrag" => trigger_with(TriggerButton::Middle, none),
            "optionPrimaryButtonDrag" => trigger_with(TriggerButton::Left, option),
            "controlPrimaryButtonDrag" => trigger_with(TriggerButton::Left, control),
            "shiftPrimaryButtonDrag" => trigger_with(TriggerButton::Left, shift),
            _ => Err("unknown trigger preset"),
        };
    }
    let Some(fields) = value.as_object() else {
        return Err("gestureTrigger is neither a preset nor an object");
    };
    if fields.contains_key("key") {
        return Err("key triggers are not supported");
    }
    let Some(number) = fields.get("button").and_then(Value::as_i64) else {
        return Err("gestureTrigger needs a button number");
    };
    let button = match number {
        0 => TriggerButton::Left,
        1 => TriggerButton::Right,
        2 => TriggerButton::Middle,
        3 => TriggerButton::X1,
        4 => TriggerButton::X2,
        5..=31 => return Err("this button is not supported"),
        _ => return Err("unknown button number"),
    };
    let mut modifiers = TriggerModifiers::default();
    for name in fields
        .get("modifiers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match name.as_str() {
            Some("control" | "command") => modifiers.control = true,
            Some("option") => modifiers.alt = true,
            Some("shift") => modifiers.shift = true,
            _ => return Err("unknown modifier key"),
        }
    }
    trigger_with(button, modifiers)
}

fn trigger_with(
    button: TriggerButton,
    modifiers: TriggerModifiers,
) -> std::result::Result<Trigger, &'static str> {
    Trigger::new(button, modifiers).ok_or("the left button needs a modifier key")
}

/// The apps of `disabledApps`, in lower case. An entry with `"paused": true` is kept in the file
/// but does not exclude its app. Among the entries of an app, the first one counts, paused or not.
fn excluded_apps(value: Option<&Value>, problems: &mut Vec<Problem>) -> Vec<String> {
    let Some(items) = array_field(value, "disabledApps", problems) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let place = format!("disabledApps[{index}]");
        match decode_excluded_app(item) {
            Err(fault) => problems.push(Problem::new(FILE, place, fault.text())),
            Ok((app, _)) if !seen.insert(app.clone()) => problems.push(Problem::new(
                FILE,
                place,
                "bundle identifier is repeated, the first entry is kept",
            )),
            Ok((_, true)) => {}
            Ok((app, false)) => apps.push(app),
        }
    }
    apps
}

/// The lower-case bundle identifier of an entry of `disabledApps`, and whether it is paused.
fn decode_excluded_app(item: &Value) -> Result<(String, bool), Fault> {
    let fields = item
        .as_object()
        .ok_or(Fault::Setting("entry is not an object"))?;
    let bundle_identifier = text_field(fields, "bundleIdentifier")?;
    if bundle_identifier.is_empty() {
        return Err(Fault::Setting("bundle identifier is blank"));
    }
    if bundle_identifier.chars().any(char::is_control) {
        return Err(Fault::Setting(
            "bundle identifier contains control characters",
        ));
    }
    let paused = match fields.get("paused") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(paused)) => *paused,
        Some(_) => return Err(Fault::Profile(wrong_type("paused", "a boolean"))),
    };
    Ok((bundle_identifier.to_lowercase(), paused))
}

/// The entries of `appProfiles`. A repeated bundle identifier, ignoring case, keeps the first
/// entry. An entry that cannot be used is reported and dropped.
fn app_profiles(
    value: Option<&Value>,
    shortcuts: &HashMap<String, CustomAction>,
    problems: &mut Vec<Problem>,
) -> Vec<AppEntry> {
    let Some(items) = array_field(value, "appProfiles", problems) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let place = format!("appProfiles[{index}]");
        let entry = match decode_app_entry(item, shortcuts, index, problems) {
            Ok(entry) => entry,
            Err(fault) => {
                problems.push(Problem::new(FILE, place, fault.text()));
                continue;
            }
        };
        if !seen.insert(entry.bundle_identifier.to_lowercase()) {
            problems.push(Problem::new(
                FILE,
                place,
                "bundle identifier is repeated, the first entry is kept",
            ));
            continue;
        }
        entries.push(entry);
    }
    entries
}

fn decode_app_entry(
    item: &Value,
    shortcuts: &HashMap<String, CustomAction>,
    index: usize,
    problems: &mut Vec<Problem>,
) -> Result<AppEntry, Fault> {
    let fields = item
        .as_object()
        .ok_or(Fault::Setting("entry is not an object"))?;
    let bundle_identifier = text_field(fields, "bundleIdentifier")?;
    if bundle_identifier.is_empty() {
        return Err(Fault::Setting("bundle identifier is blank"));
    }
    if bundle_identifier.chars().any(char::is_control) {
        return Err(Fault::Setting(
            "bundle identifier contains control characters",
        ));
    }
    let enabled = flag(fields, "isEnabled", true, index, problems);
    let deleted = flag(fields, "deleted", false, index, problems);
    let changes = gesture_changes(
        fields.get("bindingOverrides"),
        "bindingOverrides",
        &format!("appProfiles[{index}].bindingOverrides"),
        shortcuts,
        true,
        problems,
    );
    Ok(AppEntry {
        index,
        bundle_identifier: bundle_identifier.to_owned(),
        enabled,
        deleted,
        changes,
    })
}

/// A boolean field of an app entry. A missing or `null` field takes `default`, and any other
/// non-boolean value is reported and takes it as well.
fn flag(
    fields: &Map<String, Value>,
    name: &'static str,
    default: bool,
    index: usize,
    problems: &mut Vec<Problem>,
) -> bool {
    match fields.get(name) {
        None | Some(Value::Null) => default,
        Some(Value::Bool(value)) => *value,
        Some(_) => {
            let reason = describe(&wrong_type(name, "a boolean"));
            problems.push(Problem::new(FILE, format!("appProfiles[{index}]"), reason));
            default
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_level_must_be_an_object() {
        assert!(decode_settings("[]").is_err());
        assert!(decode_settings("null").is_err());
        assert!(decode_settings("").is_err());
    }

    #[test]
    fn valid_empty_object_gives_defaults_without_problems() {
        let (settings, problems) = decode_settings("{}").expect("an object");

        assert_eq!(settings, Settings::default());
        assert!(problems.is_empty());
    }
}
