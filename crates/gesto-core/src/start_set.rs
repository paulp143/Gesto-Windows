use crate::Direction::{self, Left, Right, Up};
use crate::{
    ActionBindings, BoundAction, Gesture, GestureAction, KeyCombination, ShortcutKey,
    ShortcutModifiers, SpecialKey,
};

const CONTROL: ShortcutModifiers = ShortcutModifiers {
    command: false,
    shift: false,
    option: false,
    control: true,
};
const CONTROL_SHIFT: ShortcutModifiers = ShortcutModifiers {
    shift: true,
    ..CONTROL
};
/// The option key is Alt on Windows.
const ALT: ShortcutModifiers = ShortcutModifiers {
    command: false,
    shift: false,
    option: true,
    control: false,
};

/// The global gestures Gesto for Windows ships with. Every action in it has a
/// [`windows_shortcut`].
pub fn start_set() -> ActionBindings {
    let gestures: [(&[Direction], GestureAction); 6] = [
        (&[Left], GestureAction::Back),
        (&[Right], GestureAction::Forward),
        (&[Up, Left], GestureAction::Undo),
        (&[Up, Right], GestureAction::Redo),
        (&[Left, Right], GestureAction::CloseTab),
        (&[Right, Left], GestureAction::ReopenTab),
    ];
    ActionBindings::new(gestures.map(|(directions, action)| {
        (
            Gesture::new(directions.iter().copied()),
            BoundAction::BuiltIn(action),
        )
    }))
}

/// The usual Windows shortcut of an action, `None` if this version cannot carry it out.
pub fn windows_shortcut(action: GestureAction) -> Option<KeyCombination> {
    use GestureAction::*;

    // No wildcard, so that a new action needs a decision here.
    let (key, modifiers) = match action {
        Back => (ShortcutKey::Special(SpecialKey::LeftArrow), ALT),
        Forward => (ShortcutKey::Special(SpecialKey::RightArrow), ALT),
        Undo => (ShortcutKey::Character('z'), CONTROL),
        Redo => (ShortcutKey::Character('y'), CONTROL),
        CloseTab => (ShortcutKey::Character('w'), CONTROL),
        ReopenTab => (ShortcutKey::Character('t'), CONTROL_SHIFT),
        CloseWindow | HideApp | OpenSettings | OpenAppMenu | QuitApp | NewWindow | Save
        | SaveAs | NewFolder | Rename | SelectAll | Copy | Paste | Cut | Italic | ToggleSidebar
        | OpenHelp | Spotlight | Find | SwitchApp | Screenshot | OpenGestoSettings | SearchMenu
        | AppFunctionMenu => return None,
    };
    KeyCombination::new(key, modifiers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::Down;

    fn bound(directions: &[Direction]) -> Option<BoundAction> {
        start_set()
            .get(&Gesture::new(directions.iter().copied()))
            .cloned()
    }

    #[test]
    fn binds_exactly_six_gestures_to_windows_shortcuts() {
        use GestureAction::*;
        let left_arrow = ShortcutKey::Special(SpecialKey::LeftArrow);
        let right_arrow = ShortcutKey::Special(SpecialKey::RightArrow);
        let expected: [(&[Direction], _, _, _); 6] = [
            (&[Left], Back, left_arrow, ALT),
            (&[Right], Forward, right_arrow, ALT),
            (&[Up, Left], Undo, ShortcutKey::Character('z'), CONTROL),
            (&[Up, Right], Redo, ShortcutKey::Character('y'), CONTROL),
            (
                &[Left, Right],
                CloseTab,
                ShortcutKey::Character('w'),
                CONTROL,
            ),
            (
                &[Right, Left],
                ReopenTab,
                ShortcutKey::Character('t'),
                CONTROL_SHIFT,
            ),
        ];

        assert_eq!(start_set().iter().count(), expected.len());
        for (directions, action, key, modifiers) in expected {
            assert_eq!(bound(directions), Some(BoundAction::BuiltIn(action)));
            let shortcut = windows_shortcut(action).expect("the action has a shortcut");
            assert_eq!(shortcut.key(), key, "{action:?}");
            assert_eq!(shortcut.modifiers(), modifiers, "{action:?}");
        }
    }

    #[test]
    fn down_is_free() {
        assert_eq!(bound(&[Down]), None);
    }

    #[test]
    fn only_actions_of_the_start_set_have_a_shortcut() {
        let with_shortcut = GestureAction::ALL
            .iter()
            .filter(|&&action| windows_shortcut(action).is_some())
            .count();

        assert_eq!(with_shortcut, 6);
        assert_eq!(windows_shortcut(GestureAction::QuitApp), None);
    }
}
