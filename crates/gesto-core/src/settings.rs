//! Reads `settings.json` field by field, as Gesto does. A faulty entry is skipped and reported,
//! and the other entries still apply.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use crate::load_report::describe;
use crate::profile::{decode_gesture, decode_shortcut, trim, wrong_type};
use crate::{
    ActionBindings, BoundAction, CustomAction, Gesture, GestureAction, Problem, ProfileErrorReason,
    SystemFunction,
};

const FILE: &str = "settings.json";

/// Keys that describe what a global gesture does. Exactly one of them may be present.
const ACTION_KEYS: [&str; 6] = [
    "action",
    "system",
    "userShortcut",
    "profileShortcut",
    "activateApp",
    "removed",
];

/// The changes that `settings.json` makes to the start set.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settings {
    /// Gestures whose start binding is removed.
    pub(crate) removed: HashSet<Gesture>,
    /// Gestures that get a new action. Never overlaps with `removed`.
    pub(crate) bindings: ActionBindings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            removed: HashSet::new(),
            bindings: ActionBindings::new([]),
        }
    }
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

/// What a global entry does to its gesture.
enum Change {
    /// The gesture gets this action.
    Bind(BoundAction),
    /// The gesture has no action any more.
    Remove,
    /// The gesture has no action any more, because Windows cannot carry this out. The text goes
    /// into the report.
    Unsupported(&'static str),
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
    let settings = global_overrides(top.get("globalBindingOverrides"), &shortcuts, &mut problems);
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

/// The global entries. The first valid entry of a gesture wins.
fn global_overrides(
    value: Option<&Value>,
    shortcuts: &HashMap<String, CustomAction>,
    problems: &mut Vec<Problem>,
) -> Settings {
    let mut settings = Settings::default();
    let Some(items) = array_field(value, "globalBindingOverrides", problems) else {
        return settings;
    };
    let mut seen = HashSet::new();
    let mut bound = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let place = format!("globalBindingOverrides[{index}]");
        let (gesture, change) = match decode_override(item, shortcuts) {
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
        match change {
            Change::Bind(action) => bound.push((gesture, action)),
            Change::Remove => {
                settings.removed.insert(gesture);
            }
            Change::Unsupported(text) => {
                settings.removed.insert(gesture);
                problems.push(Problem::new(FILE, place, text));
            }
        }
    }
    settings.bindings = ActionBindings::new(bound);
    settings
}

/// One global entry: its gesture and its change. Checks the fields in schema order.
fn decode_override(
    item: &Value,
    shortcuts: &HashMap<String, CustomAction>,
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
            return Err(Fault::Setting(
                "profile shortcuts are only allowed in app profiles",
            ));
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
