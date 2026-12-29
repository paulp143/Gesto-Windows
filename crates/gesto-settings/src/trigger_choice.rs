//! Keeps the trigger valid while the user changes its parts: the left button needs a key.

use gesto_core::{Trigger, TriggerButton, TriggerModifiers};

/// The buttons in the order of the list.
pub const BUTTONS: [TriggerButton; 5] = [
    TriggerButton::Right,
    TriggerButton::Middle,
    TriggerButton::X1,
    TriggerButton::X2,
    TriggerButton::Left,
];

/// `trigger` with another button. The left button gets control if no key is chosen.
pub fn with_button(trigger: Trigger, button: TriggerButton) -> Trigger {
    let mut modifiers = trigger.modifiers();
    if button == TriggerButton::Left && modifiers.is_empty() {
        modifiers.control = true;
    }
    Trigger::new(button, modifiers).unwrap_or(trigger)
}

/// `trigger` with other keys. `None` if the left button would be left without any.
pub fn with_modifiers(trigger: Trigger, modifiers: TriggerModifiers) -> Option<Trigger> {
    Trigger::new(trigger.button(), modifiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: TriggerModifiers = TriggerModifiers {
        control: false,
        shift: false,
        alt: false,
    };

    #[test]
    fn the_left_button_gets_control_only_if_no_key_is_chosen() {
        let left = with_button(Trigger::default(), TriggerButton::Left);
        assert_eq!(left.button(), TriggerButton::Left);
        assert_eq!(
            left.modifiers(),
            TriggerModifiers {
                control: true,
                ..NONE
            }
        );

        let shift = TriggerModifiers {
            shift: true,
            ..NONE
        };
        let trigger = with_modifiers(Trigger::default(), shift).expect("a valid trigger");
        assert_eq!(with_button(trigger, TriggerButton::Left).modifiers(), shift);
    }

    #[test]
    fn the_left_button_keeps_its_last_key() {
        let left = with_button(Trigger::default(), TriggerButton::Left);

        assert_eq!(with_modifiers(left, NONE), None);
    }

    #[test]
    fn every_button_is_offered_once() {
        for button in BUTTONS {
            assert_eq!(BUTTONS.iter().filter(|other| **other == button).count(), 1);
            assert_eq!(with_button(Trigger::default(), button).button(), button);
        }
    }
}
