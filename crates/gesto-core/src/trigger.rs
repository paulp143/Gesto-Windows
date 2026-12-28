//! What starts a gesture: a mouse button, optionally with modifier keys.

/// A mouse button that can start a gesture. The numbers in the settings file are the same as in
/// Gesto: 0 left, 1 right, 2 middle, 3 the first side button and 4 the second one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TriggerButton {
    /// The left button.
    Left,
    /// The right button.
    Right,
    /// The middle button, the wheel.
    Middle,
    /// The first side button, back.
    X1,
    /// The second side button, forward.
    X2,
}

/// The modifier keys a trigger holds, as Windows names them. `command` and `control` both mean
/// control, and `option` means alt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TriggerModifiers {
    /// Control.
    pub control: bool,
    /// Shift.
    pub shift: bool,
    /// Alt.
    pub alt: bool,
}

impl TriggerModifiers {
    /// Whether no modifier key is held.
    pub fn is_empty(self) -> bool {
        !(self.control || self.shift || self.alt)
    }
}

/// The mouse button that starts a gesture, with the modifier keys that must be held with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Trigger {
    button: TriggerButton,
    modifiers: TriggerModifiers,
}

impl Trigger {
    /// `None` for the left button without modifier keys, because a plain left click would delay
    /// every click.
    pub fn new(button: TriggerButton, modifiers: TriggerModifiers) -> Option<Self> {
        if button == TriggerButton::Left && modifiers.is_empty() {
            return None;
        }
        Some(Self { button, modifiers })
    }

    /// The button.
    pub fn button(&self) -> TriggerButton {
        self.button
    }

    /// The modifier keys.
    pub fn modifiers(&self) -> TriggerModifiers {
        self.modifiers
    }
}

impl Default for Trigger {
    /// The right button, as in every version of Gesto.
    fn default() -> Self {
        Self {
            button: TriggerButton::Right,
            modifiers: TriggerModifiers::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_the_right_button_without_modifiers() {
        assert_eq!(Trigger::default().button(), TriggerButton::Right);
        assert!(Trigger::default().modifiers().is_empty());
    }

    #[test]
    fn left_button_needs_a_modifier_key() {
        assert_eq!(
            Trigger::new(TriggerButton::Left, TriggerModifiers::default()),
            None
        );
        let alt = TriggerModifiers {
            alt: true,
            ..TriggerModifiers::default()
        };
        assert!(Trigger::new(TriggerButton::Left, alt).is_some());
    }

    #[test]
    fn other_buttons_need_no_modifier_key() {
        for button in [
            TriggerButton::Right,
            TriggerButton::Middle,
            TriggerButton::X1,
            TriggerButton::X2,
        ] {
            assert!(Trigger::new(button, TriggerModifiers::default()).is_some());
        }
    }
}
