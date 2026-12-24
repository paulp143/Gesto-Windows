//! Gesto's canonical text of bindings (`BindingsSnapshot.swift`): one line per gesture, fields
//! separated by tabs, lines in the order of Gesto's hint lists.

use gesto_core::{ActionBindings, BoundAction, Direction, Gesture};

/// Direction names separated by spaces.
pub fn gesture_text(gesture: &Gesture) -> String {
    let names: Vec<_> = gesture.directions().iter().map(|d| d.name()).collect();
    names.join(" ")
}

/// `<gesture>\t<action>` per binding.
pub fn binding_lines(bindings: &ActionBindings) -> Vec<String> {
    let mut entries: Vec<_> = bindings.iter().collect();
    entries.sort_by_key(|(gesture, _)| hint_order(gesture));
    entries
        .into_iter()
        .map(|(gesture, action)| format!("{}\t{}", gesture_text(gesture), action_text(action)))
        .collect()
}

fn action_text(action: &BoundAction) -> String {
    match action {
        BoundAction::BuiltIn(action) => format!("action\t{}", action.name()),
        BoundAction::System(function) => format!("system\t{}", function.name()),
        BoundAction::ActivateApp(app) => {
            format!("app\t{}\t{}", app.bundle_identifier, app.name)
        }
        BoundAction::Custom(custom) => {
            panic!("shortcuts have no snapshot text yet: {}", custom.title)
        }
    }
}

/// Fewer directions first, then by direction in the order up, down, left, right.
fn hint_order(gesture: &Gesture) -> (usize, Vec<u8>) {
    let ranks = gesture
        .directions()
        .iter()
        .map(|direction| match direction {
            Direction::Up => 0,
            Direction::Down => 1,
            Direction::Left => 2,
            Direction::Right => 3,
        });
    (gesture.directions().len(), ranks.collect())
}
