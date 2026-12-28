use std::collections::HashMap;

use crate::{BoundAction, Gesture};

/// Lookup from gestures to what they trigger. It never contains the empty gesture, so that a
/// click or jitter triggers nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionBindings {
    actions: HashMap<Gesture, BoundAction>,
}

impl ActionBindings {
    /// Creates the bindings. An empty gesture is dropped. If a gesture occurs more than once,
    /// the last entry wins.
    pub fn new(actions: impl IntoIterator<Item = (Gesture, BoundAction)>) -> Self {
        let actions = actions
            .into_iter()
            .filter(|(gesture, _)| !gesture.is_empty())
            .collect();
        Self { actions }
    }

    /// The action bound to `gesture`.
    pub fn get(&self, gesture: &Gesture) -> Option<&BoundAction> {
        self.actions.get(gesture)
    }

    /// All bindings, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&Gesture, &BoundAction)> {
        self.actions.iter()
    }

    /// A copy in which every gesture of `overrides` replaces or adds its binding.
    pub fn overlaid(&self, overrides: &ActionBindings) -> ActionBindings {
        let mut actions = self.actions.clone();
        actions.extend(overrides.actions.clone());
        Self { actions }
    }
    /// A copy that keeps only the bindings for which `keep` returns `true`.
    pub fn retaining(&self, keep: impl Fn(&Gesture, &BoundAction) -> bool) -> ActionBindings {
        let actions = self
            .actions
            .iter()
            .filter(|(gesture, action)| keep(gesture, action))
            .map(|(gesture, action)| (gesture.clone(), action.clone()))
            .collect();
        Self { actions }
    }
}

#[cfg(test)]
mod tests {
    use super::ActionBindings;
    use crate::Direction::{Down, Left, Right, Up};
    use crate::{
        BoundAction, CustomAction, Gesture, GestureAction, KeyCombination, ShortcutKey,
        ShortcutModifiers, gesto_reference_bindings,
    };

    fn built_in(action: GestureAction) -> BoundAction {
        BoundAction::BuiltIn(action)
    }

    fn reload() -> BoundAction {
        let modifiers = ShortcutModifiers {
            command: true,
            option: true,
            control: true,
            ..ShortcutModifiers::default()
        };
        BoundAction::Custom(CustomAction {
            title: "Reload Window".to_owned(),
            keys: KeyCombination::new(ShortcutKey::Character('r'), modifiers).unwrap(),
        })
    }

    #[test]
    fn empty_gesture_is_dropped() {
        let bindings = ActionBindings::new([
            (Gesture::new([]), built_in(GestureAction::Undo)),
            (Gesture::new([Down]), built_in(GestureAction::Redo)),
        ]);

        assert_eq!(bindings.iter().count(), 1);
        assert_eq!(bindings.get(&Gesture::new([])), None);
    }

    #[test]
    fn last_entry_of_a_repeated_gesture_wins() {
        let bindings = ActionBindings::new([
            (Gesture::new([Down]), built_in(GestureAction::Undo)),
            (Gesture::new([Down, Down]), built_in(GestureAction::Redo)),
        ]);

        assert_eq!(bindings.iter().count(), 1);
        assert_eq!(
            bindings.get(&Gesture::new([Down])),
            Some(&built_in(GestureAction::Redo))
        );
    }

    #[test]
    fn overlay_replaces_only_the_overlapping_gesture() {
        let global = gesto_reference_bindings();
        let overlay = ActionBindings::new([(
            Gesture::new([Up, Left]),
            built_in(GestureAction::CloseWindow),
        )]);
        let merged = global.overlaid(&overlay);

        assert_eq!(
            merged.get(&Gesture::new([Up, Left])),
            Some(&built_in(GestureAction::CloseWindow))
        );
        for (gesture, action) in global.iter() {
            if *gesture != Gesture::new([Up, Left]) {
                assert_eq!(merged.get(gesture), Some(action));
            }
        }
        assert_eq!(merged.iter().count(), global.iter().count());
    }

    #[test]
    fn overlay_adds_new_gestures() {
        let global = gesto_reference_bindings();
        let overlay = ActionBindings::new([(Gesture::new([Up]), reload())]);
        let merged = global.overlaid(&overlay);

        assert_eq!(merged.iter().count(), global.iter().count() + 1);
        assert_eq!(merged.get(&Gesture::new([Up])), Some(&reload()));
    }

    #[test]
    fn overlay_replaces_the_default_down_gesture() {
        let global = gesto_reference_bindings();
        let overlay = ActionBindings::new([(Gesture::new([Down]), reload())]);
        let merged = global.overlaid(&overlay);

        assert_eq!(merged.get(&Gesture::new([Down])), Some(&reload()));
        assert_eq!(merged.iter().count(), global.iter().count());
    }

    #[test]
    fn empty_overlay_changes_nothing() {
        let global = gesto_reference_bindings();

        assert_eq!(global.overlaid(&ActionBindings::new([])), global);
    }

    #[test]
    fn overlay_keeps_the_empty_gesture_out() {
        let overlay = ActionBindings::new([(Gesture::new([]), built_in(GestureAction::Undo))]);
        let merged = ActionBindings::new([(Gesture::new([Right]), reload())]).overlaid(&overlay);

        assert_eq!(merged.iter().count(), 1);
        assert_eq!(merged.get(&Gesture::new([])), None);
        assert_eq!(merged.get(&Gesture::new([Left])), None);
    }

    #[test]
    fn retaining_keeps_only_matching_gestures() {
        let bindings = ActionBindings::new([
            (Gesture::new([Down]), built_in(GestureAction::Undo)),
            (Gesture::new([Up]), built_in(GestureAction::Redo)),
        ]);

        let kept = bindings.retaining(|gesture, _| *gesture == Gesture::new([Up]));

        assert_eq!(kept.iter().count(), 1);
        assert_eq!(kept.get(&Gesture::new([Down])), None);
        assert_eq!(
            kept.get(&Gesture::new([Up])),
            Some(&built_in(GestureAction::Redo))
        );
    }

    #[test]
    fn retaining_filters_by_action() {
        let bindings = ActionBindings::new([
            (Gesture::new([Down]), built_in(GestureAction::Undo)),
            (Gesture::new([Up]), reload()),
        ]);

        let kept = bindings.retaining(|_, action| matches!(action, BoundAction::Custom(_)));

        assert_eq!(kept.iter().count(), 1);
        assert_eq!(kept.get(&Gesture::new([Up])), Some(&reload()));
    }

    #[test]
    fn retaining_nothing_gives_empty_bindings() {
        let bindings = gesto_reference_bindings();

        assert_eq!(bindings.retaining(|_, _| false).iter().count(), 0);
    }
}
