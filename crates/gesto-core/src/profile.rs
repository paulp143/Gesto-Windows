use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::function_menu;
use crate::{
    ActionBindings, BoundAction, CustomAction, Direction, FunctionMenuEntry, Gesture,
    GestureAction, KeyCombination, RecognizerConfiguration, ShortcutKey, ShortcutModifiers,
};

const FORMAT_VERSION: f64 = 1.0;

/// What a profile file defines for one app.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionProfile {
    /// Identifies the app, trimmed and never empty.
    pub bundle_identifier: String,
    /// Active bindings.
    pub bindings: ActionBindings,
    /// Bindings that the file declares as disabled.
    pub templates: ActionBindings,
    /// Function menu of the app. `None` if the file has no usable menu, empty if it switches the
    /// menu off.
    pub menu: Option<Vec<FunctionMenuEntry>>,
    /// Gestures that have no action in this app, although the global bindings give them one.
    pub unbound: Vec<Gesture>,
}

/// Result of decoding one profile file.
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedProfile {
    /// `None` if and only if the whole file was rejected.
    pub profile: Option<ActionProfile>,
    /// Binding errors in entry order, then menu errors.
    pub errors: Vec<ProfileError>,
}

/// Part of a profile file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileSection {
    /// The file itself and its `bindings`.
    Bindings,
    /// The optional `menu`.
    Menu,
}

/// A problem in a profile file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileError {
    /// Where the problem is.
    pub section: ProfileSection,
    /// 0-based index into the section, `None` if the problem is not about one entry. An error in
    /// [`ProfileSection::Bindings`] without an index rejects the whole file.
    pub entry_index: Option<usize>,
    /// What is wrong.
    pub reason: ProfileErrorReason,
}

/// Why a file, an entry or a menu entry was not accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileErrorReason {
    /// Not JSON, or the top level is not an object.
    InvalidJson,
    /// `formatVersion` is not the number 1.
    UnsupportedFormatVersion,
    /// `bundleIdentifier` is missing, not a string or blank.
    MissingBundleIdentifier,
    /// `bindings` is missing or not an array.
    MissingBindings,
    /// The entry is not an object.
    InvalidEntry,
    /// A required field is absent.
    MissingField(&'static str),
    /// A field has the wrong JSON type.
    WrongType {
        /// Path of the field.
        field: &'static str,
        /// What the field must be.
        expected: &'static str,
    },
    /// The gesture has no direction.
    EmptyGesture,
    /// The gesture names an unknown direction.
    UnknownDirection(String),
    /// The gesture has the same direction twice in a row.
    RepeatedDirection(Direction),
    /// The gesture has more directions than can be recognized.
    GestureTooLong {
        /// Directions in the file.
        count: usize,
        /// Most directions that can be recognized.
        maximum: usize,
    },
    /// Neither `action` nor `shortcut` is present.
    MissingAction,
    /// Both `action` and `shortcut` are present.
    ConflictingAction,
    /// `action` names no built-in action.
    UnknownAction(String),
    /// `title` is only allowed together with `shortcut`.
    UnexpectedTitle,
    /// A title is required and must not be blank.
    MissingTitle,
    /// The shortcut key is not supported.
    UnsupportedKey(String),
    /// The shortcut names an unknown modifier.
    UnknownModifier(String),
    /// The key needs command or control.
    MissingCommandModifier,
    /// An earlier entry already has this gesture.
    DuplicateGesture {
        /// The gesture.
        gesture: Gesture,
        /// Index of the entry that keeps it.
        first_entry_index: usize,
    },
    /// The menu is longer than allowed; the rest is ignored.
    TooManyMenuEntries {
        /// Most entries of a menu.
        maximum: usize,
    },
}

/// Decodes a profile file of format version 1. Invalid entries are skipped and reported; only a
/// problem with the file as a whole rejects it.
///
/// Accepted deviations from Gesto:
///
/// - A trailing comma rejects the file as invalid JSON; Gesto accepts it.
/// - Of duplicate keys in an object the last one counts; in Gesto the first one does.
/// - JSON nested more than 127 levels deep, the top-level object included, rejects the file.
/// - A menu title is cut after 100 Unicode scalars; Gesto counts grapheme clusters.
pub fn decode_profile(json: &str) -> DecodedProfile {
    decode_file(json).unwrap_or_else(|reason| DecodedProfile {
        profile: None,
        errors: vec![ProfileError {
            section: ProfileSection::Bindings,
            entry_index: None,
            reason,
        }],
    })
}

/// `Err` carries the reason that rejects the whole file.
fn decode_file(json: &str) -> Result<DecodedProfile, ProfileErrorReason> {
    use ProfileErrorReason as Reason;

    // Gesto accepts a byte order mark, which some editors write.
    let json = json.strip_prefix('\u{FEFF}').unwrap_or(json);
    let Ok(Value::Object(top)) = serde_json::from_str(json) else {
        return Err(Reason::InvalidJson);
    };
    if top.get("formatVersion").and_then(Value::as_f64) != Some(FORMAT_VERSION) {
        return Err(Reason::UnsupportedFormatVersion);
    }
    let bundle_identifier = top
        .get("bundleIdentifier")
        .and_then(Value::as_str)
        .map(trim)
        .filter(|identifier| !identifier.is_empty())
        .ok_or(Reason::MissingBundleIdentifier)?;
    let entries = top
        .get("bindings")
        .and_then(Value::as_array)
        .ok_or(Reason::MissingBindings)?;

    let mut active = Vec::new();
    let mut templates = Vec::new();
    let mut first_index_of_gesture = HashMap::new();
    let mut errors = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let problem = match decode_entry(entry) {
            Err(reason) => reason,
            Ok(entry) => match first_index_of_gesture.get(&entry.gesture) {
                Some(&first_entry_index) => Reason::DuplicateGesture {
                    gesture: entry.gesture,
                    first_entry_index,
                },
                None => {
                    first_index_of_gesture.insert(entry.gesture.clone(), index);
                    let target = if entry.is_enabled {
                        &mut active
                    } else {
                        &mut templates
                    };
                    target.push((entry.gesture, entry.action));
                    continue;
                }
            },
        };
        errors.push(ProfileError {
            section: ProfileSection::Bindings,
            entry_index: Some(index),
            reason: problem,
        });
    }

    let (menu, menu_errors) = function_menu::decode(top.get("menu"));
    errors.extend(menu_errors);
    Ok(DecodedProfile {
        profile: Some(ActionProfile {
            bundle_identifier: bundle_identifier.to_owned(),
            bindings: ActionBindings::new(active),
            templates: ActionBindings::new(templates),
            menu,
            unbound: Vec::new(),
        }),
        errors,
    })
}

struct Entry {
    gesture: Gesture,
    action: BoundAction,
    is_enabled: bool,
}

/// Checks one entry in schema order and stops at the first problem.
fn decode_entry(entry: &Value) -> Result<Entry, ProfileErrorReason> {
    let fields = entry.as_object().ok_or(ProfileErrorReason::InvalidEntry)?;
    let gesture = decode_gesture(fields.get("gesture"))?;
    let action = decode_action(fields)?;
    let is_enabled = match fields.get("enabled") {
        None => true,
        Some(Value::Bool(enabled)) => *enabled,
        Some(_) => return Err(wrong_type("enabled", "a boolean")),
    };
    Ok(Entry {
        gesture,
        action,
        is_enabled,
    })
}

pub(crate) fn decode_gesture(value: Option<&Value>) -> Result<Gesture, ProfileErrorReason> {
    use ProfileErrorReason as Reason;

    let value = value.ok_or(Reason::MissingField("gesture"))?;
    let names: Vec<&str> = value
        .as_array()
        .and_then(|items| items.iter().map(Value::as_str).collect())
        .ok_or_else(|| wrong_type("gesture", "an array of direction names"))?;
    if names.is_empty() {
        return Err(Reason::EmptyGesture);
    }
    let directions = names
        .into_iter()
        .map(|name| {
            Direction::from_name(name).ok_or_else(|| Reason::UnknownDirection(name.to_owned()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(pair) = directions.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(Reason::RepeatedDirection(pair[0]));
    }
    // A longer gesture could never be drawn.
    let maximum = RecognizerConfiguration::default().maximum_directions();
    if directions.len() > maximum {
        return Err(Reason::GestureTooLong {
            count: directions.len(),
            maximum,
        });
    }
    Ok(Gesture::from_merged(directions))
}

/// An entry has either `action` alone or `shortcut` with `title`. A key that is present with the
/// value `null` counts as present.
fn decode_action(fields: &Map<String, Value>) -> Result<BoundAction, ProfileErrorReason> {
    use ProfileErrorReason as Reason;

    match (fields.get("action"), fields.get("shortcut")) {
        (Some(_), Some(_)) => Err(Reason::ConflictingAction),
        (None, None) => Err(Reason::MissingAction),
        (Some(action), None) => {
            let name = action
                .as_str()
                .ok_or_else(|| wrong_type("action", "a string"))?;
            let action = GestureAction::from_name(name)
                .ok_or_else(|| Reason::UnknownAction(name.to_owned()))?;
            if fields.contains_key("title") {
                return Err(Reason::UnexpectedTitle);
            }
            Ok(BoundAction::BuiltIn(action))
        }
        (None, shortcut) => {
            let keys = decode_shortcut(shortcut)?;
            let title = match fields.get("title") {
                None => "",
                Some(title) => trim(
                    title
                        .as_str()
                        .ok_or_else(|| wrong_type("title", "a string"))?,
                ),
            };
            if title.is_empty() {
                return Err(Reason::MissingTitle);
            }
            Ok(BoundAction::Custom(CustomAction {
                title: title.to_owned(),
                keys,
            }))
        }
    }
}

/// Validates a `shortcut` value in schema order: object, key, modifiers, needed modifier.
pub(crate) fn decode_shortcut(value: Option<&Value>) -> Result<KeyCombination, ProfileErrorReason> {
    use ProfileErrorReason as Reason;

    let shortcut = value
        .ok_or(Reason::MissingField("shortcut"))?
        .as_object()
        .ok_or_else(|| wrong_type("shortcut", "an object"))?;
    let name = shortcut
        .get("key")
        .ok_or(Reason::MissingField("shortcut.key"))?
        .as_str()
        .ok_or_else(|| wrong_type("shortcut.key", "a string"))?;
    let key =
        ShortcutKey::from_name(name).ok_or_else(|| Reason::UnsupportedKey(name.to_owned()))?;

    let wrong_modifiers = || wrong_type("shortcut.modifiers", "an array of modifier names");
    let items = shortcut
        .get("modifiers")
        .ok_or(Reason::MissingField("shortcut.modifiers"))?
        .as_array()
        .ok_or_else(wrong_modifiers)?;
    let mut modifiers = ShortcutModifiers::default();
    for item in items {
        let name = item.as_str().ok_or_else(wrong_modifiers)?;
        let named = ShortcutModifiers::named(name)
            .ok_or_else(|| Reason::UnknownModifier(name.to_owned()))?;
        modifiers.command |= named.command;
        modifiers.shift |= named.shift;
        modifiers.option |= named.option;
        modifiers.control |= named.control;
    }
    KeyCombination::new(key, modifiers).ok_or(Reason::MissingCommandModifier)
}

/// Trims what Gesto trims: white space and the zero width space, which `str::trim` keeps.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches(|character: char| character.is_whitespace() || character == '\u{200B}')
}

pub(crate) fn wrong_type(field: &'static str, expected: &'static str) -> ProfileErrorReason {
    ProfileErrorReason::WrongType { field, expected }
}

#[cfg(test)]
mod tests;
