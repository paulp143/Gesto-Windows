//! Checks a recorded shortcut. Windows sends only the keys that do not depend on the layout.

use gesto_core::{BoundAction, CustomAction, KeyCombination, ShortcutKey, ShortcutModifiers};

/// Why a recorded shortcut cannot be sent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShortcutError {
    /// The key is not one that a shortcut can use.
    UnsupportedKey,
    /// A letter or digit needs Ctrl.
    NeedsControl,
    /// Punctuation keys depend on the keyboard layout.
    Punctuation,
    /// Ctrl and Alt together with a key are AltGr on Windows.
    AltGr,
}

/// The action that a recorded key and its modifiers would send. `key` is `None` for a key that
/// the settings window does not map.
pub fn record(
    key: Option<ShortcutKey>,
    modifiers: ShortcutModifiers,
) -> Result<BoundAction, ShortcutError> {
    let key = key.ok_or(ShortcutError::UnsupportedKey)?;
    let keys = KeyCombination::new(key, modifiers).ok_or(ShortcutError::NeedsControl)?;
    if keys.is_sendable() {
        return Ok(BoundAction::Custom(CustomAction {
            title: String::new(),
            keys,
        }));
    }
    match key {
        ShortcutKey::Character(character) if !character.is_ascii_alphanumeric() => {
            Err(ShortcutError::Punctuation)
        }
        _ => Err(ShortcutError::AltGr),
    }
}

#[cfg(test)]
mod tests {
    use gesto_core::SpecialKey;

    use super::*;

    fn control() -> ShortcutModifiers {
        ShortcutModifiers {
            control: true,
            ..ShortcutModifiers::default()
        }
    }

    #[test]
    fn letter_with_control_is_sendable() {
        assert!(record(Some(ShortcutKey::Character('t')), control()).is_ok());
    }

    #[test]
    fn letter_without_control_needs_it() {
        assert_eq!(
            record(
                Some(ShortcutKey::Character('t')),
                ShortcutModifiers::default()
            ),
            Err(ShortcutError::NeedsControl)
        );
    }

    #[test]
    fn punctuation_is_refused() {
        assert_eq!(
            record(Some(ShortcutKey::Character('-')), control()),
            Err(ShortcutError::Punctuation)
        );
    }

    #[test]
    fn control_with_alt_and_a_letter_is_altgr() {
        let modifiers = ShortcutModifiers {
            option: true,
            ..control()
        };
        assert_eq!(
            record(Some(ShortcutKey::Character('q')), modifiers),
            Err(ShortcutError::AltGr)
        );
    }

    #[test]
    fn unmapped_key_is_refused() {
        assert_eq!(record(None, control()), Err(ShortcutError::UnsupportedKey));
    }

    #[test]
    fn arrow_with_alt_is_sendable() {
        let alt = ShortcutModifiers {
            option: true,
            ..ShortcutModifiers::default()
        };
        assert!(record(Some(ShortcutKey::Special(SpecialKey::LeftArrow)), alt).is_ok());
    }
}
