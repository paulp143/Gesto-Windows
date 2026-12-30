//! Reads `settings.json` field by field, as Gesto does. A faulty entry is skipped and reported,
//! and the other entries still apply.

use std::ops::RangeInclusive;

use serde_json::{Map, Value};

use crate::load_report::describe;
use crate::profile::{decode_gesture, decode_shortcut, trim, wrong_type};
use crate::trail_look::decode_trail;
use crate::{
    ActionChoice, BlockedApp, BlockedSite, BoundAction, CustomAction, Gesture, GestureAction,
    LauncherApp, Problem, ProfileErrorReason, ReleaseVersion, SystemFunction, TrailLook, Trigger,
    TriggerButton, TriggerModifiers, UserShortcut, windows_effect,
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
pub(crate) const ACTION_KEYS: [&str; 6] = [
    "action",
    "system",
    "userShortcut",
    "profileShortcut",
    "activateApp",
    "removed",
];

/// What `settings.json` sets. Every field holds its default unless the file gives a valid value.
/// Entries keep their place in the file, so that a change can find them again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settings {
    /// `false` while the user has paused gestures.
    pub(crate) gestures_enabled: bool,
    /// The mouse button that starts a gesture.
    pub(crate) trigger: Trigger,
    /// Smallest segment of a stroke that counts as a direction, in points.
    pub(crate) direction_tolerance: u32,
    /// How the trail of a stroke looks.
    pub(crate) trail: TrailLook,
    /// Whether the HUD shows the gesture while it is drawn.
    pub(crate) hud_enabled: bool,
    /// Whether Gesto may ask GitHub for new versions.
    pub(crate) checks_for_updates: bool,
    /// The newest version that the user was told about.
    pub(crate) announced_update: Option<ReleaseVersion>,
    /// The last version whose notes the user has seen.
    pub(crate) release_notes_seen: Option<ReleaseVersion>,
    /// Whether the user has finished or skipped the tutorial.
    pub(crate) tutorial_finished: bool,
    /// Built-in actions that trigger nothing, in every app.
    pub(crate) disabled_actions: Vec<GestureAction>,
    /// The changes of the global gestures. A gesture occurs once.
    pub(crate) changes: Vec<GestureEntry>,
    /// The user's shortcuts. An id occurs once.
    pub(crate) user_shortcuts: Vec<ShortcutEntry>,
    /// The apps in which gestures are off, also those that are paused. An app occurs once.
    pub(crate) blocked_apps: Vec<BlockedEntry>,
    /// The websites on which gestures are off. A website occurs once.
    pub(crate) blocked_sites: Vec<SiteEntry>,
    /// The app-specific changes. A bundle identifier occurs once.
    pub(crate) app_profiles: Vec<AppEntry>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            gestures_enabled: true,
            trigger: Trigger::default(),
            direction_tolerance: DEFAULT_DIRECTION_TOLERANCE,
            trail: TrailLook::default(),
            hud_enabled: true,
            checks_for_updates: false,
            announced_update: None,
            release_notes_seen: None,
            tutorial_finished: false,
            disabled_actions: Vec::new(),
            changes: Vec::new(),
            user_shortcuts: Vec::new(),
            blocked_apps: Vec::new(),
            blocked_sites: Vec::new(),
            app_profiles: Vec::new(),
        }
    }
}

/// Where an entry stands in its array.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Position {
    /// The entry that counts.
    pub(crate) index: usize,
    /// Later valid entries for the same thing, which do not count. Ascending.
    pub(crate) repeats: Vec<usize>,
}

impl Position {
    fn at(index: usize) -> Self {
        Self {
            index,
            repeats: Vec::new(),
        }
    }
}

/// One entry that changes a gesture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GestureEntry {
    pub(crate) position: Position,
    pub(crate) gesture: Gesture,
    /// What it does.
    pub(crate) change: Change,
    /// The action it names, also if that does not exist.
    pub(crate) choice: Option<ActionChoice>,
    /// The action it asks for, also if Windows cannot carry it out.
    pub(crate) shown: Option<BoundAction>,
}

/// One entry of `userShortcuts`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShortcutEntry {
    pub(crate) position: Position,
    pub(crate) shortcut: UserShortcut,
}

/// One entry of `disabledApps`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BlockedEntry {
    pub(crate) position: Position,
    pub(crate) app: BlockedApp,
}

/// One entry of `disabledSites`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SiteEntry {
    pub(crate) position: Position,
    pub(crate) site: BlockedSite,
}

/// One entry of `appProfiles`: the changes of one app.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AppEntry {
    pub(crate) position: Position,
    /// The app's bundle identifier, trimmed.
    pub(crate) bundle_identifier: String,
    /// The name to show, if the entry gives one.
    pub(crate) name: Option<String>,
    /// `false` switches the app's file profile off, so the app uses the global gestures.
    pub(crate) enabled: bool,
    /// `true` removes the app's file profile, as if it were switched off.
    pub(crate) deleted: bool,
    /// The changes. A gesture occurs once.
    pub(crate) changes: Vec<GestureEntry>,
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
    let changes = gesture_changes(
        top.get("globalBindingOverrides"),
        "globalBindingOverrides",
        "globalBindingOverrides",
        &shortcuts,
        false,
        &mut problems,
    );
    // The fields are read in this order, which is the order of the report.
    let settings = Settings {
        changes,
        disabled_actions: disabled_actions(top.get("disabledActions"), &mut problems),
        direction_tolerance: direction_tolerance(top.get("directionTolerance"), &mut problems),
        trail: decode_trail(
            top.get("trailStyle"),
            top.get("trailEffects"),
            &mut problems,
        ),
        gestures_enabled: switch(
            top.get("gesturesEnabled"),
            "gesturesEnabled",
            true,
            &mut problems,
        ),
        hud_enabled: switch(top.get("hudEnabled"), "hudEnabled", true, &mut problems),
        checks_for_updates: switch(
            top.get("checksForUpdates"),
            "checksForUpdates",
            false,
            &mut problems,
        ),
        announced_update: version(top.get("announcedUpdate"), "announcedUpdate", &mut problems),
        release_notes_seen: version(
            top.get("releaseNotesSeen"),
            "releaseNotesSeen",
            &mut problems,
        ),
        tutorial_finished: switch(
            top.get("tutorialFinished"),
            "tutorialFinished",
            false,
            &mut problems,
        ),
        app_profiles: app_profiles(top.get("appProfiles"), &shortcuts, &mut problems),
        trigger: gesture_trigger(top.get("gestureTrigger"), &mut problems),
        blocked_apps: blocked_apps(top.get("disabledApps"), &mut problems),
        blocked_sites: blocked_sites(top.get("disabledSites"), &mut problems),
        user_shortcuts: shortcuts,
    };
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

/// The shortcuts of the user. A repeated id keeps the first entry.
fn user_shortcuts(value: Option<&Value>, problems: &mut Vec<Problem>) -> Vec<ShortcutEntry> {
    let mut entries: Vec<ShortcutEntry> = Vec::new();
    let Some(items) = array_field(value, "userShortcuts", problems) else {
        return entries;
    };
    for (index, item) in items.iter().enumerate() {
        let place = format!("userShortcuts[{index}]");
        let shortcut = match decode_user_shortcut(item) {
            Ok(shortcut) => shortcut,
            Err(fault) => {
                problems.push(Problem::new(FILE, place, fault.text()));
                continue;
            }
        };
        match entries
            .iter_mut()
            .find(|entry| entry.shortcut.id == shortcut.id)
        {
            Some(first) => {
                first.position.repeats.push(index);
                problems.push(Problem::new(
                    FILE,
                    place,
                    "id is repeated, the first entry is kept",
                ));
            }
            None => entries.push(ShortcutEntry {
                position: Position::at(index),
                shortcut,
            }),
        }
    }
    entries
}

fn decode_user_shortcut(item: &Value) -> Result<UserShortcut, Fault> {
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
    Ok(UserShortcut {
        id: id.to_owned(),
        title: title.to_owned(),
        keys,
    })
}

/// The `name` of an app. It is only shown, so one that cannot be used is no problem.
fn display_name(fields: &Map<String, Value>) -> Option<String> {
    fields
        .get("name")
        .and_then(Value::as_str)
        .map(trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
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

/// The entries of a field of gesture changes. The first valid entry of a gesture wins. A faulty
/// entry is reported and leaves the default of its gesture in place. `path` names the field in
/// the report, and `in_app` allows `profileShortcut`, which only app profiles know.
fn gesture_changes(
    value: Option<&Value>,
    field: &'static str,
    path: &str,
    shortcuts: &[ShortcutEntry],
    in_app: bool,
    problems: &mut Vec<Problem>,
) -> Vec<GestureEntry> {
    let mut entries: Vec<GestureEntry> = Vec::new();
    let Some(items) = array_field(value, field, problems) else {
        return entries;
    };
    for (index, item) in items.iter().enumerate() {
        let place = format!("{path}[{index}]");
        let entry = match decode_override(item, shortcuts, in_app, index) {
            Ok(entry) => entry,
            Err(fault) => {
                problems.push(Problem::new(FILE, place, fault.text()));
                continue;
            }
        };
        if let Some(first) = entries
            .iter_mut()
            .find(|first| first.gesture == entry.gesture)
        {
            first.position.repeats.push(index);
            problems.push(Problem::new(
                FILE,
                place,
                "gesture is repeated, the first entry is kept",
            ));
            continue;
        }
        match &entry.change {
            Change::Unsupported(text) => problems.push(Problem::new(FILE, place, *text)),
            Change::Bind(BoundAction::BuiltIn(action)) if windows_effect(*action).is_none() => {
                problems.push(Problem::new(FILE, place, NO_WINDOWS_SHORTCUT));
            }
            _ => {}
        }
        entries.push(entry);
    }
    entries
}

/// One gesture entry. Checks the fields in schema order.
fn decode_override(
    item: &Value,
    shortcuts: &[ShortcutEntry],
    in_app: bool,
    index: usize,
) -> Result<GestureEntry, Fault> {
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
    let (change, choice, shown) = match *key {
        "action" => {
            let name = value
                .as_str()
                .ok_or_else(|| Fault::Profile(wrong_type("action", "a string")))?;
            let action = GestureAction::from_name(name).ok_or(Fault::Setting("unknown action"))?;
            (
                Change::Bind(BoundAction::BuiltIn(action)),
                Some(ActionChoice::BuiltIn(action)),
                Some(BoundAction::BuiltIn(action)),
            )
        }
        "system" => {
            let name = value
                .as_str()
                .ok_or_else(|| Fault::Profile(wrong_type("system", "a string")))?;
            let function =
                SystemFunction::from_name(name).ok_or(Fault::Setting("unknown system function"))?;
            (
                Change::Unsupported("system functions do not run on Windows"),
                None,
                Some(BoundAction::System(function)),
            )
        }
        "userShortcut" => {
            let id = value
                .as_str()
                .ok_or_else(|| Fault::Profile(wrong_type("userShortcut", "a string")))?;
            let id = trim(id);
            let choice = Some(ActionChoice::UserShortcut(id.to_owned()));
            match shortcuts.iter().find(|entry| entry.shortcut.id == id) {
                Some(entry) => {
                    let action = BoundAction::Custom(CustomAction {
                        title: entry.shortcut.title.clone(),
                        keys: entry.shortcut.keys.clone(),
                    });
                    (Change::Bind(action.clone()), choice, Some(action))
                }
                None => (
                    Change::Unsupported("refers to no user shortcut"),
                    choice,
                    None,
                ),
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
            // Which shortcut that is, only the app's profile knows.
            (
                Change::ProfileShortcut(title.to_owned()),
                Some(ActionChoice::ProfileShortcut(title.to_owned())),
                None,
            )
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
            let launcher = LauncherApp {
                bundle_identifier: bundle.to_owned(),
                name: display_name(app).unwrap_or_else(|| bundle.to_owned()),
            };
            (
                Change::Unsupported("activating apps does not run on Windows"),
                None,
                Some(BoundAction::ActivateApp(launcher)),
            )
        }
        _ => match value {
            Value::Bool(true) => (Change::Remove, None, None),
            _ => return Err(Fault::Setting("removed must be true")),
        },
    };
    Ok(GestureEntry {
        position: Position::at(index),
        gesture,
        change,
        choice,
        shown,
    })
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

/// The version in `field`. `None` without one, and anything else is reported.
fn version(
    value: Option<&Value>,
    field: &'static str,
    problems: &mut Vec<Problem>,
) -> Option<ReleaseVersion> {
    let value = value.filter(|value| !value.is_null())?;
    let version = value.as_str().and_then(ReleaseVersion::parse);
    if version.is_none() {
        let reason = format!("{field} must be a version such as 1.2.3");
        problems.push(Problem::new(FILE, field, reason));
    }
    version
}

/// The switch `field`: a boolean. Anything else takes `default`.
fn switch(
    value: Option<&Value>,
    field: &'static str,
    default: bool,
    problems: &mut Vec<Problem>,
) -> bool {
    match value {
        None | Some(Value::Null) => default,
        Some(Value::Bool(enabled)) => *enabled,
        Some(_) => {
            let reason = describe(&wrong_type(field, "a boolean"));
            problems.push(Problem::new(FILE, field, reason));
            default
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

/// The apps of `disabledApps`. An entry with `"paused": true` is kept in the file but does not
/// exclude its app. Among the entries of an app, the first one counts, paused or not.
fn blocked_apps(value: Option<&Value>, problems: &mut Vec<Problem>) -> Vec<BlockedEntry> {
    let mut entries: Vec<BlockedEntry> = Vec::new();
    let Some(items) = array_field(value, "disabledApps", problems) else {
        return entries;
    };
    for (index, item) in items.iter().enumerate() {
        let place = format!("disabledApps[{index}]");
        let app = match decode_blocked_app(item) {
            Ok(app) => app,
            Err(fault) => {
                problems.push(Problem::new(FILE, place, fault.text()));
                continue;
            }
        };
        match entries.iter_mut().find(|entry| entry.app.app == app.app) {
            Some(first) => {
                first.position.repeats.push(index);
                problems.push(Problem::new(
                    FILE,
                    place,
                    "bundle identifier is repeated, the first entry is kept",
                ));
            }
            None => entries.push(BlockedEntry {
                position: Position::at(index),
                app,
            }),
        }
    }
    entries
}

/// An entry of `disabledApps`, with the bundle identifier in lower case.
fn decode_blocked_app(item: &Value) -> Result<BlockedApp, Fault> {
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
    Ok(BlockedApp {
        app: bundle_identifier.to_lowercase(),
        name: display_name(fields),
        paused,
    })
}

/// The websites of `disabledSites`. Among the entries of a website, the first one counts.
fn blocked_sites(value: Option<&Value>, problems: &mut Vec<Problem>) -> Vec<SiteEntry> {
    let mut entries: Vec<SiteEntry> = Vec::new();
    let Some(items) = array_field(value, "disabledSites", problems) else {
        return entries;
    };
    for (index, item) in items.iter().enumerate() {
        let place = format!("disabledSites[{index}]");
        let site = match decode_blocked_site(item) {
            Ok(site) => site,
            Err(fault) => {
                problems.push(Problem::new(FILE, place, fault.text()));
                continue;
            }
        };
        match entries.iter_mut().find(|entry| entry.site == site) {
            Some(first) => {
                first.position.repeats.push(index);
                problems.push(Problem::new(
                    FILE,
                    place,
                    "website is repeated, the first entry is kept",
                ));
            }
            None => entries.push(SiteEntry {
                position: Position::at(index),
                site,
            }),
        }
    }
    entries
}

/// An entry of `disabledSites`: a host, or an object with a host. Gesto for macOS also knows links
/// and paused entries. They are left out here, because blocking the whole website would be more
/// than the user asked for.
fn decode_blocked_site(item: &Value) -> Result<BlockedSite, Fault> {
    let host = match item {
        Value::String(host) => trim(host),
        Value::Object(fields) => {
            if fields
                .get("path")
                .is_some_and(|path| !is_whole_website(path))
            {
                return Err(Fault::Setting(
                    "links are not supported on Windows, only whole websites",
                ));
            }
            if fields.get("paused") == Some(&Value::Bool(true)) {
                return Err(Fault::Setting(
                    "paused websites are not supported on Windows",
                ));
            }
            text_field(fields, "host")?
        }
        _ => return Err(Fault::Setting("entry is neither a text nor an object")),
    };
    BlockedSite::from_host(host).ok_or(Fault::Setting("website is not a valid host name"))
}

/// Whether the `path` of an entry leaves the whole website.
fn is_whole_website(path: &Value) -> bool {
    path.is_null() || matches!(path.as_str().map(trim), Some("" | "/"))
}

/// The entries of `appProfiles`. A repeated bundle identifier, ignoring case, keeps the first
/// entry. An entry that cannot be used is reported and dropped.
fn app_profiles(
    value: Option<&Value>,
    shortcuts: &[ShortcutEntry],
    problems: &mut Vec<Problem>,
) -> Vec<AppEntry> {
    let Some(items) = array_field(value, "appProfiles", problems) else {
        return Vec::new();
    };
    let mut entries: Vec<AppEntry> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let place = format!("appProfiles[{index}]");
        let entry = match decode_app_entry(item, shortcuts, index, problems) {
            Ok(entry) => entry,
            Err(fault) => {
                problems.push(Problem::new(FILE, place, fault.text()));
                continue;
            }
        };
        let key = entry.bundle_identifier.to_lowercase();
        if let Some(first) = entries
            .iter_mut()
            .find(|first| first.bundle_identifier.to_lowercase() == key)
        {
            first.position.repeats.push(index);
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
    shortcuts: &[ShortcutEntry],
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
        position: Position::at(index),
        bundle_identifier: bundle_identifier.to_owned(),
        name: display_name(fields),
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

    fn decoded(text: &str) -> Settings {
        decode_settings(text).expect("an object").0
    }

    #[test]
    fn update_checks_are_off_unless_the_file_switches_them_on() {
        assert!(!decoded("{}").checks_for_updates);
        assert!(!decoded(r#"{"checksForUpdates":null}"#).checks_for_updates);
        assert!(decoded(r#"{"checksForUpdates":true}"#).checks_for_updates);
    }

    #[test]
    fn an_update_switch_of_the_wrong_type_is_reported_and_stays_off() {
        let (settings, problems) =
            decode_settings(r#"{"checksForUpdates":"yes"}"#).expect("an object");

        assert!(!settings.checks_for_updates);
        assert_eq!(
            problems,
            [Problem::new(
                FILE,
                "checksForUpdates",
                "checksForUpdates must be a boolean"
            )]
        );
    }

    #[test]
    fn entries_know_their_position_and_their_repeats() {
        let settings = decoded(
            r#"{
                "globalBindingOverrides": [
                    {"gesture": ["down"], "action": "nonsense"},
                    {"gesture": ["left"], "action": "undo"},
                    {"gesture": ["left"], "removed": true},
                    {"gesture": ["left"], "action": "redo"}
                ],
                "disabledApps": [
                    5,
                    {"bundleIdentifier": "Game.exe", "name": " Game ", "paused": true},
                    {"bundleIdentifier": "game.exe"}
                ],
                "appProfiles": [
                    {"bundleIdentifier": "Tool.exe", "name": "Tool"},
                    {"bundleIdentifier": "tool.exe"}
                ],
                "userShortcuts": [
                    {"id": "a", "title": "A", "shortcut": {"key": "r", "modifiers": ["control"]}},
                    {"id": "a", "title": "B", "shortcut": {"key": "s", "modifiers": ["control"]}}
                ]
            }"#,
        );

        assert_eq!(settings.changes.len(), 1);
        assert_eq!(
            settings.changes[0].position,
            Position {
                index: 1,
                repeats: vec![2, 3]
            }
        );
        assert_eq!(
            settings.blocked_apps,
            [BlockedEntry {
                position: Position {
                    index: 1,
                    repeats: vec![2]
                },
                app: BlockedApp {
                    app: "game.exe".to_owned(),
                    name: Some("Game".to_owned()),
                    paused: true,
                },
            }]
        );
        assert_eq!(settings.app_profiles.len(), 1);
        assert_eq!(settings.app_profiles[0].bundle_identifier, "Tool.exe");
        assert_eq!(settings.app_profiles[0].name.as_deref(), Some("Tool"));
        assert_eq!(settings.app_profiles[0].position.repeats, [1]);
        assert_eq!(settings.user_shortcuts.len(), 1);
        assert_eq!(settings.user_shortcuts[0].shortcut.title, "A");
        assert_eq!(settings.user_shortcuts[0].position.repeats, [1]);
    }

    #[test]
    fn entries_know_what_they_ask_for() {
        let settings = decoded(
            r#"{
                "globalBindingOverrides": [
                    {"gesture": ["up"], "userShortcut": " gone "},
                    {"gesture": ["down"], "activateApp": {"bundleIdentifier": "mail.exe"}},
                    {"gesture": ["left"], "removed": true}
                ]
            }"#,
        );

        let [missing, app, removed] = settings.changes.as_slice() else {
            panic!("three entries");
        };
        assert_eq!(
            missing.choice,
            Some(ActionChoice::UserShortcut("gone".to_owned()))
        );
        assert_eq!(missing.shown, None);
        assert_eq!(app.choice, None);
        assert_eq!(
            app.shown,
            Some(BoundAction::ActivateApp(LauncherApp {
                bundle_identifier: "mail.exe".to_owned(),
                name: "mail.exe".to_owned(),
            }))
        );
        assert_eq!((&removed.choice, &removed.shown), (&None, &None));
    }

    #[test]
    fn unusable_name_of_an_app_is_ignored_without_a_report() {
        let (settings, problems) =
            decode_settings(r#"{"disabledApps": [{"bundleIdentifier": "a.exe", "name": 5}]}"#)
                .expect("an object");

        assert_eq!(settings.blocked_apps[0].app.name, None);
        assert!(problems.is_empty());
    }

    #[test]
    fn websites_know_their_position_and_their_repeats() {
        let (settings, problems) = decode_settings(
            r#"{"disabledSites": [5, "www.Figma.com", {"host": "example.org", "path": null}, "figma.com"]}"#,
        )
        .expect("an object");

        let sites: Vec<(&str, usize, &[usize])> = settings
            .blocked_sites
            .iter()
            .map(|entry| {
                let position = &entry.position;
                (
                    entry.site.host(),
                    position.index,
                    position.repeats.as_slice(),
                )
            })
            .collect();
        assert_eq!(
            sites,
            [("figma.com", 1, &[3][..]), ("example.org", 2, &[][..])]
        );
        let places: Vec<&str> = problems
            .iter()
            .map(|problem| problem.place.as_str())
            .collect();
        assert_eq!(places, ["disabledSites[0]", "disabledSites[3]"]);
    }

    #[test]
    fn links_and_paused_websites_are_reported_and_never_widened() {
        let (settings, problems) = decode_settings(
            r#"{"disabledSites": [
                {"host": "a.com", "path": "/docs"},
                {"host": "b.com", "paused": true},
                "c.com/docs",
                "https://d.com",
                {"path": "/"},
                {"host": "e.com", "path": "/", "paused": false}
            ]}"#,
        )
        .expect("an object");

        let hosts: Vec<&str> = settings
            .blocked_sites
            .iter()
            .map(|entry| entry.site.host())
            .collect();
        assert_eq!(hosts, ["e.com"]);
        let reasons: Vec<&str> = problems
            .iter()
            .map(|problem| problem.reason.as_str())
            .collect();
        assert_eq!(
            reasons,
            [
                "links are not supported on Windows, only whole websites",
                "paused websites are not supported on Windows",
                "website is not a valid host name",
                "website is not a valid host name",
                "host is missing",
            ]
        );
    }

    #[test]
    fn a_website_list_of_the_wrong_type_is_reported() {
        let (settings, problems) =
            decode_settings(r#"{"disabledSites": "figma.com"}"#).expect("an object");

        assert!(settings.blocked_sites.is_empty());
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn the_announced_update_is_a_version_or_nothing() {
        let announced = |text: &str| decoded(text).announced_update;

        assert_eq!(announced("{}"), None);
        assert_eq!(announced(r#"{"announcedUpdate":null}"#), None);
        assert_eq!(
            announced(r#"{"announcedUpdate":"0.3.0"}"#),
            Some(ReleaseVersion::new(0, 3, 0))
        );
        for text in [r#"{"announcedUpdate":3}"#, r#"{"announcedUpdate":"new"}"#] {
            let (settings, problems) = decode_settings(text).expect("an object");
            assert_eq!(settings.announced_update, None);
            assert_eq!(
                problems,
                [Problem::new(
                    FILE,
                    "announcedUpdate",
                    "announcedUpdate must be a version such as 1.2.3"
                )]
            );
        }
    }
}
