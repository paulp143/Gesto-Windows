//! Adding, changing and deleting global gestures, checked through the loader.

use super::support::{edited, gesture, global, saved};
use super::*;
use crate::Direction::{Down, Left, Right, Up};
use crate::{GestureAction, SystemFunction};

fn bind(replaces: Option<Gesture>, gesture: Gesture, choice: ActionChoice) -> SettingsChange {
    SettingsChange::Bind {
        scope: Scope::Global,
        replaces,
        gesture,
        action: NewAction::Existing(choice),
    }
}

fn unbind(gesture: Gesture) -> SettingsChange {
    SettingsChange::Unbind {
        scope: Scope::Global,
        gesture,
    }
}

fn built_in(action: GestureAction) -> Option<BoundAction> {
    Some(BoundAction::BuiltIn(action))
}

const BACK: ActionChoice = ActionChoice::BuiltIn(GestureAction::Back);
const REDO: ActionChoice = ActionChoice::BuiltIn(GestureAction::Redo);

#[test]
fn new_gesture_is_added_and_the_start_set_stays() {
    let text = saved("{}", bind(None, gesture(&[Down]), BACK));

    let global = global(&text);
    assert_eq!(
        global.get(&gesture(&[Down])).cloned(),
        built_in(GestureAction::Back)
    );
    assert_eq!(global.iter().count(), start_set().iter().count() + 1);
}

#[test]
fn action_of_a_default_gesture_is_changed() {
    let left = gesture(&[Left]);

    let text = saved("{}", bind(Some(left.clone()), left.clone(), REDO));

    assert_eq!(
        global(&text).get(&left).cloned(),
        built_in(GestureAction::Redo)
    );
}

#[test]
fn changed_gesture_leaves_its_old_place() {
    let text = saved("{}", bind(Some(gesture(&[Left])), gesture(&[Down]), BACK));

    let global = global(&text);
    assert_eq!(global.get(&gesture(&[Left])), None);
    assert_eq!(
        global.get(&gesture(&[Down])).cloned(),
        built_in(GestureAction::Back)
    );
}

#[test]
fn deleted_default_gesture_stays_deleted_and_can_be_added_again() {
    let left = gesture(&[Left]);

    let deleted = saved("{}", unbind(left.clone()));
    assert_eq!(global(&deleted).get(&left), None);

    let added = saved(&deleted, bind(None, left.clone(), REDO));
    assert_eq!(
        global(&added).get(&left).cloned(),
        built_in(GestureAction::Redo)
    );
    assert!(!added.contains("removed"), "{added}");
}

#[test]
fn deleted_own_gesture_leaves_no_entry() {
    let text = r#"{"globalBindingOverrides": [{"gesture": ["down"], "action": "back"}]}"#;

    assert_eq!(
        saved(text, unbind(gesture(&[Down]))),
        r#"{"globalBindingOverrides": []}"#
    );
}

#[test]
fn deleting_takes_the_repeated_entries_along() {
    let text = r#"{"globalBindingOverrides": [
        {"gesture": ["down"], "action": "back"},
        {"gesture": ["up"], "action": "undo"},
        {"gesture": ["down"], "action": "redo"}
    ]}"#;

    let global = global(&saved(text, unbind(gesture(&[Down]))));

    assert_eq!(global.get(&gesture(&[Down])), None);
    assert_eq!(
        global.get(&gesture(&[Up])).cloned(),
        built_in(GestureAction::Undo)
    );
}

#[test]
fn default_action_without_an_entry_writes_nothing() {
    let left = gesture(&[Left]);

    assert_eq!(saved("{}", bind(Some(left.clone()), left, BACK)), "{}");
}

#[test]
fn unknown_fields_and_unusable_entries_stay() {
    let text = r#"{"future": {"x": [1, 2]}, "globalBindingOverrides": [5, {"note": "mine", "gesture": ["left"], "action": "undo"}, {"gesture": ["diagonal"]}]}"#;

    let changed = saved(text, bind(Some(gesture(&[Left])), gesture(&[Left]), REDO));

    assert_eq!(changed, text.replace("\"undo\"", "\"redo\""));
}

/// The repetition of the old entry goes, or it would count from now on.
#[test]
fn a_moved_gesture_keeps_the_other_fields_of_its_entry() {
    let text = r#"{"globalBindingOverrides": [{"gesture":["down"],"action":"undo","note":"mine"},{"gesture":["down"],"action":"redo"}]}"#;

    let moved = gesture(&[Down, Left, Down]);
    let changed = saved(text, bind(Some(gesture(&[Down])), moved, REDO));

    assert_eq!(
        changed,
        r#"{"globalBindingOverrides": [{"gesture":["down","left","down"],"action":"redo","note":"mine"}]}"#
    );
}

#[test]
fn own_shortcut_is_bound_by_its_id() {
    let text = r#"{"userShortcuts": [{"id": "reload", "title": "Reload", "shortcut": {"key": "r", "modifiers": ["control"]}}]}"#;
    let down = gesture(&[Down]);

    let changed = saved(
        text,
        bind(
            None,
            down.clone(),
            ActionChoice::UserShortcut("reload".to_owned()),
        ),
    );

    assert!(matches!(
        global(&changed).get(&down),
        Some(BoundAction::Custom(custom)) if custom.title == "Reload"
    ));
}

#[test]
fn taken_gesture_is_refused_with_its_action() {
    assert_eq!(
        edited("{}", bind(None, gesture(&[Left]), REDO)),
        Err(Refusal::GestureTaken {
            action: built_in(GestureAction::Back)
        })
    );
    assert_eq!(
        edited("{}", bind(Some(gesture(&[Right])), gesture(&[Left]), REDO)),
        Err(Refusal::GestureTaken {
            action: built_in(GestureAction::Back)
        })
    );
}

#[test]
fn gesture_with_an_action_of_another_system_counts_as_taken() {
    let text = r#"{"globalBindingOverrides": [{"gesture": ["down"], "system": "volumeUp"}]}"#;

    assert_eq!(
        edited(text, bind(None, gesture(&[Down]), BACK)),
        Err(Refusal::GestureTaken {
            action: Some(BoundAction::System(SystemFunction::VolumeUp))
        })
    );
}

#[test]
fn unusable_gestures_are_refused() {
    let maximum = RecognizerConfiguration::default().maximum_directions();
    let too_long = Gesture::new([Up, Down].into_iter().cycle().take(maximum + 1));

    assert_eq!(
        edited("{}", bind(None, gesture(&[]), BACK)),
        Err(Refusal::EmptyGesture)
    );
    assert_eq!(
        edited("{}", bind(None, too_long, BACK)),
        Err(Refusal::GestureTooLong { maximum })
    );
}

#[test]
fn gesture_that_is_gone_is_refused() {
    assert_eq!(
        edited("{}", bind(Some(gesture(&[Up])), gesture(&[Down]), BACK)),
        Err(Refusal::GestureGone)
    );
    assert_eq!(
        edited("{}", unbind(gesture(&[Up]))),
        Err(Refusal::GestureGone)
    );
}

#[test]
fn unavailable_actions_are_refused() {
    for choice in [
        ActionChoice::BuiltIn(GestureAction::QuitApp),
        ActionChoice::UserShortcut("missing".to_owned()),
        ActionChoice::ProfileShortcut("Reload".to_owned()),
    ] {
        assert_eq!(
            edited("{}", bind(None, gesture(&[Down]), choice.clone())),
            Err(Refusal::ActionUnavailable),
            "{choice:?}"
        );
    }
}
