//! Ported from Gesto's `ActionMap` tests.

use super::*;
use crate::Direction::{self, Down, Left, Right, Up};
use crate::{BoundAction, GestureAction, LauncherApp, SystemFunction};

fn bound(directions: &[Direction]) -> Option<BoundAction> {
    gesto_reference_bindings()
        .get(&Gesture::new(directions.iter().copied()))
        .cloned()
}

fn built_in(action: GestureAction) -> Option<BoundAction> {
    Some(BoundAction::BuiltIn(action))
}

#[test]
fn holds_28_actions_6_system_functions_and_1_app() {
    let bindings = gesto_reference_bindings();
    let count = |matches: fn(&BoundAction) -> bool| {
        bindings
            .iter()
            .filter(|(_, action)| matches(action))
            .count()
    };

    assert_eq!(count(|a| matches!(a, BoundAction::BuiltIn(_))), 28);
    assert_eq!(count(|a| matches!(a, BoundAction::System(_))), 6);
    assert_eq!(count(|a| matches!(a, BoundAction::ActivateApp(_))), 1);
    assert_eq!(bindings.iter().count(), 35);
}

#[test]
fn core_actions_are_resolved() {
    for (directions, action) in [
        (&[Left][..], GestureAction::Back),
        (&[Right], GestureAction::Forward),
        (&[Down], GestureAction::OpenAppMenu),
        (&[Up, Left], GestureAction::Undo),
        (&[Up, Right], GestureAction::Redo),
        (&[Up, Down], GestureAction::OpenSettings),
        (&[Down, Right], GestureAction::SearchMenu),
        (&[Left, Right], GestureAction::CloseTab),
        (&[Right, Left], GestureAction::ReopenTab),
        (&[Left, Right, Down], GestureAction::ToggleSidebar),
        (&[Right, Left, Up], GestureAction::OpenHelp),
        (&[Up, Down, Up, Left], GestureAction::QuitApp),
        (&[Left, Left], GestureAction::Back),
    ] {
        assert_eq!(bound(directions), built_in(action), "{directions:?}");
    }
}

#[test]
fn all_actions_except_close_window_and_hide_app_are_bound() {
    let bindings = gesto_reference_bindings();
    for &action in GestureAction::ALL {
        let is_bound = bindings
            .iter()
            .any(|(_, bound)| *bound == BoundAction::BuiltIn(action));
        let expected = !matches!(action, GestureAction::CloseWindow | GestureAction::HideApp);

        assert_eq!(is_bound, expected, "{action:?}");
    }
}

#[test]
fn system_functions_are_bound() {
    assert_eq!(
        bound(&[Left, Down, Up]),
        Some(BoundAction::System(SystemFunction::PlayPause))
    );
    assert_eq!(
        bound(&[Up, Right, Down, Left]),
        Some(BoundAction::System(SystemFunction::VolumeUp))
    );
}

#[test]
fn finder_is_activated_by_left_right_up() {
    let finder = LauncherApp {
        bundle_identifier: "com.apple.finder".to_owned(),
        name: "Finder".to_owned(),
    };

    assert_eq!(
        bound(&[Left, Right, Up]),
        Some(BoundAction::ActivateApp(finder))
    );
}

#[test]
fn unknown_and_empty_gestures_are_unbound() {
    assert_eq!(bound(&[Up]), None);
    assert_eq!(bound(&[Right, Left, Right]), None);
    assert_eq!(bound(&[]), None);
}

#[test]
fn quit_confirmation_is_up_down_up_right() {
    assert_eq!(
        gesto_reference_quit_confirmation(),
        Gesture::new([Up, Down, Up, Right])
    );
}
