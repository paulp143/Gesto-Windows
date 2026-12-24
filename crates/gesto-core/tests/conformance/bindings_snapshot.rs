//! The reference bindings of the core are the default bindings of Gesto.

use gesto_core::{
    ActionBindings, BoundAction, Direction, Gesture, GestureAction, gesto_reference_bindings,
    gesto_reference_quit_confirmation,
};
use serde_json::Value;

use crate::support::{self, snapshot_text};

const SNAPSHOT: &str =
    "GestoCore/Tests/GestoCoreTests/CompatibilityFixtures/default-bindings.snapshot";

fn snapshot_section(name: &str) -> Vec<String> {
    support::parse_snapshot(&support::read(SNAPSHOT))
        .into_iter()
        .find(|section| section.name == name)
        .unwrap_or_else(|| panic!("no section [{name}] in {SNAPSHOT}"))
        .lines
}

#[track_caller]
fn assert_section(name: &str, actual: &[String]) {
    let expected = snapshot_section(name);
    let first_difference =
        (0..expected.len().max(actual.len())).find(|&line| expected.get(line) != actual.get(line));
    if let Some(line) = first_difference {
        panic!(
            "[{name}] differs from line {}\n--- expected\n{}\n--- actual\n{}",
            line + 1,
            expected.join("\n"),
            actual.join("\n")
        );
    }
}

#[test]
fn global_bindings_match_the_snapshot() {
    let actual = snapshot_text::binding_lines(&gesto_reference_bindings());

    assert_section("global", &actual);
}

#[test]
fn quit_confirmation_matches_the_snapshot() {
    let actual = snapshot_text::gesture_text(&gesto_reference_quit_confirmation());

    assert_section("quitConfirmation", &[actual]);
}

/// Pins Gesto's default trigger, a drag with the secondary mouse button. The core has no trigger
/// model yet (issue #25), so this only notices when the reference changes its default.
#[test]
fn default_trigger_is_still_the_secondary_button_drag() {
    assert_section("trigger", &["secondaryButtonDrag".to_owned()]);
}

/// Gesto compares built-in actions only: a gesture bound to anything else has no expected action.
#[test]
fn mouse_paths_expect_the_reference_actions() {
    let files = support::json_files(support::MOUSE_PATHS);
    assert_eq!(files.len(), 20);
    let bindings = gesto_reference_bindings();

    let mut mismatches = Vec::new();
    for file in files {
        let shown = file.display();
        let json: Value = serde_json::from_str(&support::read(&file))
            .unwrap_or_else(|error| panic!("{shown} is not JSON: {error}"));
        let directions = json["expected"]
            .as_array()
            .unwrap_or_else(|| panic!("{shown}: `expected` must be an array"))
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .and_then(Direction::from_name)
                    .unwrap_or_else(|| panic!("{shown}: unknown direction {value}"))
            });
        let gesture = Gesture::new(directions);
        let expected = match &json["expectedAction"] {
            Value::Null => None,
            value => Some(
                value
                    .as_str()
                    .and_then(GestureAction::from_name)
                    .unwrap_or_else(|| panic!("{shown}: unknown action {value}")),
            ),
        };
        let actual = built_in_action(&bindings, &gesture);
        if actual != expected {
            mismatches.push(format!("{shown}: expected {expected:?}, got {actual:?}"));
        }
    }

    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

fn built_in_action(bindings: &ActionBindings, gesture: &Gesture) -> Option<GestureAction> {
    match bindings.get(gesture) {
        Some(BoundAction::BuiltIn(action)) => Some(*action),
        _ => None,
    }
}

#[test]
fn snapshot_lines_are_in_hint_order() {
    use Direction::{Down, Left, Right, Up};

    let back = BoundAction::BuiltIn(GestureAction::Back);
    let bindings = ActionBindings::new(
        [
            &[Up, Down][..],
            &[Right],
            &[Up, Left],
            &[Left],
            &[Down],
            &[Up],
        ]
        .map(|directions| (Gesture::new(directions.iter().copied()), back.clone())),
    );

    let gestures: Vec<_> = snapshot_text::binding_lines(&bindings)
        .iter()
        .filter_map(|line| line.split('\t').next().map(str::to_owned))
        .collect();

    assert_eq!(
        gestures,
        ["up", "down", "left", "right", "up down", "up left"]
    );
}
