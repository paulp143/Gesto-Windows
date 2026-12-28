//! The global gestures in memory. Nothing is read from or written to disk.

use gesto_core::{ActionBindings, BoundAction, Direction, Gesture, start_set};

/// The four directions the arrow buttons offer, in the order of the buttons.
pub const ARROWS: [Direction; 4] = [
    Direction::Up,
    Direction::Left,
    Direction::Right,
    Direction::Down,
];

/// The arrow character of one direction.
pub fn arrow(direction: Direction) -> char {
    match direction {
        Direction::Up => '↑',
        Direction::Down => '↓',
        Direction::Left => '←',
        Direction::Right => '→',
    }
}

/// The six built-in actions of the start set, in the order that the action choice offers them.
pub const BUILT_IN: [gesto_core::GestureAction; 6] = [
    gesto_core::GestureAction::Back,
    gesto_core::GestureAction::Forward,
    gesto_core::GestureAction::Undo,
    gesto_core::GestureAction::Redo,
    gesto_core::GestureAction::CloseTab,
    gesto_core::GestureAction::ReopenTab,
];

/// One gesture with its action.
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    gesture: Gesture,
    action: BoundAction,
}

impl Binding {
    /// The gesture.
    pub fn gesture(&self) -> &Gesture {
        &self.gesture
    }

    /// The action.
    pub fn action(&self) -> &BoundAction {
        &self.action
    }
}

/// Why a binding was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum BindError {
    /// The gesture has no direction, so it would match a click.
    Empty,
    /// Another gesture already has this gesture. Carries its current action.
    AlreadyBound(BoundAction),
}

/// The global gestures. Each gesture occurs at most once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bindings {
    items: Vec<Binding>,
}

impl Bindings {
    /// The gestures that Gesto for Windows ships with, sorted by their arrows.
    pub fn start() -> Self {
        let defaults: ActionBindings = start_set();
        let mut items: Vec<Binding> = defaults
            .iter()
            .map(|(gesture, action)| Binding {
                gesture: gesture.clone(),
                action: action.clone(),
            })
            .collect();
        items.sort_by_key(|binding| sort_key(&binding.gesture));
        Self { items }
    }

    /// The bindings in list order.
    pub fn items(&self) -> &[Binding] {
        &self.items
    }

    /// Adds a binding at the end of the list.
    pub fn add(&mut self, gesture: Gesture, action: BoundAction) -> Result<(), BindError> {
        self.check(&gesture, None)?;
        self.items.push(Binding { gesture, action });
        Ok(())
    }

    /// Replaces the gesture and action at `index`. Keeping the same gesture is allowed. An index
    /// past the end changes nothing.
    pub fn change(
        &mut self,
        index: usize,
        gesture: Gesture,
        action: BoundAction,
    ) -> Result<(), BindError> {
        self.check(&gesture, Some(index))?;
        if let Some(item) = self.items.get_mut(index) {
            *item = Binding { gesture, action };
        }
        Ok(())
    }

    /// Removes the binding at `index`, if there is one.
    pub fn delete(&mut self, index: usize) -> Option<Binding> {
        (index < self.items.len()).then(|| self.items.remove(index))
    }

    /// Refuses an empty gesture and a gesture that another binding already has. `except` is the
    /// index that is being changed, which may keep its own gesture.
    fn check(&self, gesture: &Gesture, except: Option<usize>) -> Result<(), BindError> {
        if gesture.is_empty() {
            return Err(BindError::Empty);
        }
        let taken = self
            .items
            .iter()
            .enumerate()
            .find(|(index, binding)| Some(*index) != except && binding.gesture == *gesture);
        match taken {
            Some((_, binding)) => Err(BindError::AlreadyBound(binding.action.clone())),
            None => Ok(()),
        }
    }
}

/// The arrows of a gesture as text, for sorting.
fn sort_key(gesture: &Gesture) -> String {
    gesture
        .directions()
        .iter()
        .map(|direction| direction.name())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use gesto_core::{Direction, GestureAction, KeyCombination, ShortcutKey, ShortcutModifiers};

    use super::*;

    fn built_in(action: GestureAction) -> BoundAction {
        BoundAction::BuiltIn(action)
    }

    #[test]
    fn start_has_the_six_built_in_gestures() {
        let bindings = Bindings::start();
        assert_eq!(bindings.items().len(), 6);
        assert_eq!(bindings.items()[0].action(), &built_in(GestureAction::Back));
    }

    #[test]
    fn adding_an_existing_gesture_names_its_action() {
        let mut bindings = Bindings::start();
        let error = bindings
            .add(
                Gesture::new([Direction::Left]),
                built_in(GestureAction::Undo),
            )
            .unwrap_err();
        assert_eq!(
            error,
            BindError::AlreadyBound(built_in(GestureAction::Back))
        );
        assert_eq!(bindings.items().len(), 6);
    }

    #[test]
    fn adding_a_new_gesture_appends_it() {
        let mut bindings = Bindings::start();
        bindings
            .add(
                Gesture::new([Direction::Down]),
                built_in(GestureAction::Save),
            )
            .unwrap();
        assert_eq!(bindings.items().len(), 7);
    }

    #[test]
    fn empty_gesture_is_refused() {
        let mut bindings = Bindings::start();
        let error = bindings
            .add(Gesture::new([]), built_in(GestureAction::Back))
            .unwrap_err();
        assert_eq!(error, BindError::Empty);
    }

    #[test]
    fn change_keeps_its_own_gesture_and_refuses_another_one() {
        let mut bindings = Bindings::start();
        let index = bindings
            .items()
            .iter()
            .position(|binding| binding.gesture() == &Gesture::new([Direction::Left]))
            .unwrap();
        bindings
            .change(
                index,
                Gesture::new([Direction::Left]),
                built_in(GestureAction::Save),
            )
            .unwrap();
        let error = bindings
            .change(
                index,
                Gesture::new([Direction::Right]),
                built_in(GestureAction::Save),
            )
            .unwrap_err();
        assert_eq!(
            error,
            BindError::AlreadyBound(built_in(GestureAction::Forward))
        );
    }

    #[test]
    fn delete_removes_only_the_given_index() {
        let mut bindings = Bindings::start();
        let removed = bindings.delete(0).unwrap();
        assert_eq!(removed.action(), &built_in(GestureAction::Back));
        assert_eq!(bindings.items().len(), 5);
        assert!(bindings.delete(99).is_none());
    }

    #[test]
    fn custom_shortcut_can_be_bound() {
        let mut bindings = Bindings::start();
        let keys = KeyCombination::new(
            ShortcutKey::Character('s'),
            ShortcutModifiers {
                control: true,
                ..ShortcutModifiers::default()
            },
        )
        .unwrap();
        let action = BoundAction::Custom(gesto_core::CustomAction {
            title: "Ctrl+S".to_owned(),
            keys,
        });
        bindings
            .add(Gesture::new([Direction::Down, Direction::Right]), action)
            .unwrap();
        assert_eq!(bindings.items().len(), 7);
    }
}
