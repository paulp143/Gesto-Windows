use crate::Direction::{self, Down, Left, Right, Up};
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

/// What Windows does to carry out an action.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowsEffect {
    /// Send this shortcut to the frontmost app.
    Shortcut(KeyCombination),
    /// Close the frontmost window, like its close button does.
    CloseWindow,
    /// Open the settings of Gesto.
    OpenGestoSettings,
}

/// The global gestures Gesto for Windows ships with. Every action in it has a
/// [`windows_effect`].
pub fn start_set() -> ActionBindings {
    let gestures: [(&[Direction], GestureAction); 9] = [
        (&[Left], GestureAction::Back),
        (&[Right], GestureAction::Forward),
        (&[Up, Left], GestureAction::Undo),
        (&[Up, Right], GestureAction::Redo),
        (&[Left, Right], GestureAction::CloseTab),
        (&[Right, Left], GestureAction::ReopenTab),
        (&[Up, Down], GestureAction::OpenSettings),
        (&[Down, Right], GestureAction::CloseWindow),
        (&[Right, Down, Left, Up], GestureAction::OpenGestoSettings),
    ];
    ActionBindings::new(gestures.map(|(directions, action)| {
        (
            Gesture::new(directions.iter().copied()),
            BoundAction::BuiltIn(action),
        )
    }))
}

/// How Windows carries out an action, `None` if this version cannot.
pub fn windows_effect(action: GestureAction) -> Option<WindowsEffect> {
    match action {
        GestureAction::CloseWindow => Some(WindowsEffect::CloseWindow),
        GestureAction::OpenGestoSettings => Some(WindowsEffect::OpenGestoSettings),
        _ => windows_shortcut(action).map(WindowsEffect::Shortcut),
    }
}

/// Whether this version can carry the action out on Windows.
pub(crate) fn works_on_windows(action: &BoundAction) -> bool {
    match action {
        BoundAction::BuiltIn(action) => windows_effect(*action).is_some(),
        BoundAction::Custom(custom) => custom.keys.is_sendable(),
        BoundAction::System(_) | BoundAction::ActivateApp(_) => false,
    }
}

/// The usual Windows shortcut of an action, `None` if it has none.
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
        OpenSettings => (ShortcutKey::Character(','), CONTROL),
        CloseWindow | HideApp | OpenAppMenu | QuitApp | NewWindow | Save | SaveAs | NewFolder
        | Rename | SelectAll | Copy | Paste | Cut | Italic | ToggleSidebar | OpenHelp
        | Spotlight | Find | SwitchApp | Screenshot | OpenGestoSettings | SearchMenu
        | AppFunctionMenu => return None,
    };
    KeyCombination::new(key, modifiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bound(directions: &[Direction]) -> Option<BoundAction> {
        start_set()
            .get(&Gesture::new(directions.iter().copied()))
            .cloned()
    }

    #[test]
    fn binds_exactly_seven_gestures_to_windows_shortcuts() {
        use GestureAction::*;
        let left_arrow = ShortcutKey::Special(SpecialKey::LeftArrow);
        let right_arrow = ShortcutKey::Special(SpecialKey::RightArrow);
        let expected: [(&[Direction], _, _, _); 7] = [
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
            (
                &[Up, Down],
                OpenSettings,
                ShortcutKey::Character(','),
                CONTROL,
            ),
        ];

        // The other two have no shortcut.
        assert_eq!(start_set().iter().count(), expected.len() + 2);
        for (directions, action, key, modifiers) in expected {
            assert_eq!(bound(directions), Some(BoundAction::BuiltIn(action)));
            let shortcut = windows_shortcut(action).expect("the action has a shortcut");
            assert_eq!(shortcut.key(), key, "{action:?}");
            assert_eq!(shortcut.modifiers(), modifiers, "{action:?}");
        }
    }

    #[test]
    fn binds_two_gestures_to_commands_of_windows() {
        for (directions, action, effect) in [
            (
                &[Down, Right][..],
                GestureAction::CloseWindow,
                WindowsEffect::CloseWindow,
            ),
            (
                &[Right, Down, Left, Up],
                GestureAction::OpenGestoSettings,
                WindowsEffect::OpenGestoSettings,
            ),
        ] {
            assert_eq!(bound(directions), Some(BoundAction::BuiltIn(action)));
            assert_eq!(windows_effect(action), Some(effect));
            assert_eq!(windows_shortcut(action), None, "{action:?}");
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

        assert_eq!(with_shortcut, 7);
        assert_eq!(windows_shortcut(GestureAction::QuitApp), None);
    }
}
