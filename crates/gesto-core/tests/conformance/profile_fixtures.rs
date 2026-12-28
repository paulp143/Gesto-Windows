//! The valid and invalid profile files of the reference, each with its expected result.

use gesto_core::Direction::{Down, Left, Right, Up};
use gesto_core::{
    ActionBindings, ActionProfile, BoundAction, CustomAction, DecodedProfile, Direction,
    FunctionMenuEntry, Gesture, GestureAction, KeyCombination, ProfileError, ProfileErrorReason,
    ProfileSection, ShortcutKey, ShortcutModifiers, decode_profile,
};

use crate::support;

const FOLDER: &str = "GestoCore/Tests/GestoCoreTests/ProfileFixtures";

#[test]
fn every_profile_fixture_gives_its_expected_result() {
    let files = support::json_files(FOLDER);
    assert_eq!(files.len(), 11);

    for file in files {
        let name = support::relative_name(&file, FOLDER);
        let expected = expected_result(&name);

        assert_eq!(decode_profile(&support::read(&file)), expected, "{name}");
    }
}

/// A new file in the reference has no expectation and fails here.
fn expected_result(name: &str) -> DecodedProfile {
    use ProfileErrorReason as Reason;

    match name {
        "invalid_json.json" | "invalid_not_object.json" => rejected(Reason::InvalidJson),
        "invalid_format_version.json" | "invalid_format_version_bool.json" => {
            rejected(Reason::UnsupportedFormatVersion)
        }
        "invalid_missing_bundle_identifier.json" => rejected(Reason::MissingBundleIdentifier),
        "invalid_missing_bindings.json" => rejected(Reason::MissingBindings),
        "invalid_entries.json" => DecodedProfile {
            errors: invalid_entry_errors(),
            ..accepted(
                "com.example.broken",
                [(gesture([Down]), built_in(GestureAction::Undo))],
                None,
            )
        },
        "valid_empty_bindings.json" => accepted("com.example.empty", [], None),
        "valid_full.json" => accepted(
            "com.example.editor",
            [
                (gesture([Down]), built_in(GestureAction::Undo)),
                (gesture([Up, Left]), built_in(GestureAction::Redo)),
                (
                    gesture([Down, Up]),
                    custom(
                        "Reload Window",
                        keys('r', &["control", "option", "command"]),
                    ),
                ),
                (
                    gesture([Right, Down]),
                    custom("Toggle Sidebar", keys('b', &["command"])),
                ),
            ],
            None,
        ),
        "valid_menu.json" => accepted(
            "com.example.menu",
            [(
                gesture([Left, Up]),
                custom("Reply", keys('r', &["command"])),
            )],
            Some(vec![
                FunctionMenuEntry {
                    title: "New Message".to_owned(),
                    icon: Some("square.and.pencil".to_owned()),
                    keys: keys('n', &["command"]),
                },
                FunctionMenuEntry {
                    title: "Archive".to_owned(),
                    icon: None,
                    keys: keys('a', &["control", "command"]),
                },
            ]),
        ),
        "valid_unknown_keys.json" => accepted(
            "com.example.unknown",
            [(gesture([Left]), built_in(GestureAction::Back))],
            None,
        ),
        other => panic!("no expectation for the profile fixture {other}"),
    }
}

fn invalid_entry_errors() -> Vec<ProfileError> {
    use ProfileErrorReason as Reason;

    let wrong = |field, expected| Reason::WrongType { field, expected };
    let reasons = [
        Reason::InvalidEntry,
        Reason::MissingField("gesture"),
        wrong("gesture", "an array of direction names"),
        Reason::EmptyGesture,
        Reason::UnknownDirection("upp".to_owned()),
        Reason::RepeatedDirection(Up),
        Reason::GestureTooLong {
            count: 9,
            maximum: 8,
        },
        Reason::MissingAction,
        Reason::ConflictingAction,
        wrong("action", "a string"),
        Reason::UnknownAction("undoo".to_owned()),
        Reason::UnexpectedTitle,
        wrong("shortcut", "an object"),
        Reason::MissingField("shortcut.key"),
        wrong("shortcut.key", "a string"),
        Reason::UnsupportedKey("F5".to_owned()),
        Reason::MissingField("shortcut.modifiers"),
        wrong("shortcut.modifiers", "an array of modifier names"),
        Reason::UnknownModifier("cmd".to_owned()),
        Reason::MissingCommandModifier,
        Reason::MissingTitle,
        Reason::DuplicateGesture {
            gesture: gesture([Down]),
            first_entry_index: 0,
        },
    ];
    reasons
        .into_iter()
        .zip(1..)
        .map(|(reason, index)| ProfileError {
            section: ProfileSection::Bindings,
            entry_index: Some(index),
            reason,
        })
        .collect()
}

fn rejected(reason: ProfileErrorReason) -> DecodedProfile {
    DecodedProfile {
        profile: None,
        errors: vec![ProfileError {
            section: ProfileSection::Bindings,
            entry_index: None,
            reason,
        }],
    }
}

fn accepted<const N: usize>(
    bundle_identifier: &str,
    entries: [(Gesture, BoundAction); N],
    menu: Option<Vec<FunctionMenuEntry>>,
) -> DecodedProfile {
    DecodedProfile {
        profile: Some(ActionProfile {
            bundle_identifier: bundle_identifier.to_owned(),
            bindings: ActionBindings::new(entries),
            templates: ActionBindings::new([]),
            menu,
            unbound: Vec::new(),
        }),
        errors: Vec::new(),
    }
}

fn gesture<const N: usize>(directions: [Direction; N]) -> Gesture {
    Gesture::new(directions)
}

fn built_in(action: GestureAction) -> BoundAction {
    BoundAction::BuiltIn(action)
}

fn custom(title: &str, keys: KeyCombination) -> BoundAction {
    BoundAction::Custom(CustomAction {
        title: title.to_owned(),
        keys,
    })
}

fn keys(character: char, names: &[&str]) -> KeyCombination {
    let modifiers = ShortcutModifiers {
        command: names.contains(&"command"),
        shift: names.contains(&"shift"),
        option: names.contains(&"option"),
        control: names.contains(&"control"),
    };
    KeyCombination::new(ShortcutKey::Character(character), modifiers).unwrap()
}
