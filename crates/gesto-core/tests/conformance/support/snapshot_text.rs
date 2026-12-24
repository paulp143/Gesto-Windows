//! Gesto's canonical text of bindings (`BindingsSnapshot.swift`): one line per gesture, fields
//! separated by tabs, lines in the order of Gesto's hint lists.

use gesto_core::{ActionBindings, ActionProfile, BoundAction, Direction, Gesture, KeyCombination};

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

/// Active bindings, then templates, then the function menu. A profile without a menu adds no
/// menu line, an empty menu adds `menu\tempty`.
pub fn profile_lines(profile: &ActionProfile) -> Vec<String> {
    let mut lines = binding_lines(&profile.bindings);
    lines.extend(
        binding_lines(&profile.templates)
            .into_iter()
            .map(|line| line.replacen('\t', "\ttemplate\t", 1)),
    );
    match &profile.menu {
        None => {}
        Some(entries) if entries.is_empty() => lines.push("menu\tempty".to_owned()),
        Some(entries) => lines.extend(entries.iter().map(|entry| {
            let icon = entry.icon.as_deref().unwrap_or("-");
            format!("menu\t{}\t{icon}\t{}", entry.title, keys_text(&entry.keys))
        })),
    }
    lines
}

/// Modifier names in the order command, shift, option, control, then the key, joined by `+`.
fn keys_text(keys: &KeyCombination) -> String {
    let modifiers = keys.modifiers();
    let mut parts: Vec<_> = [
        (modifiers.command, "command"),
        (modifiers.shift, "shift"),
        (modifiers.option, "option"),
        (modifiers.control, "control"),
    ]
    .into_iter()
    .filter(|&(held, _)| held)
    .map(|(_, name)| name.to_owned())
    .collect();
    parts.push(keys.key().name());
    parts.join("+")
}

fn action_text(action: &BoundAction) -> String {
    match action {
        BoundAction::BuiltIn(action) => format!("action\t{}", action.name()),
        BoundAction::System(function) => format!("system\t{}", function.name()),
        BoundAction::ActivateApp(app) => {
            format!("app\t{}\t{}", app.bundle_identifier, app.name)
        }
        BoundAction::Custom(custom) => {
            format!("shortcut\t{}\t{}", custom.title, keys_text(&custom.keys))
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
