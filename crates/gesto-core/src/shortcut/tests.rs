//! Ported from Gesto's key combination and vocabulary tests.

use super::*;

/// Modifiers from their JSON names.
fn modifiers(names: &[&str]) -> ShortcutModifiers {
    ShortcutModifiers {
        command: names.contains(&"command"),
        shift: names.contains(&"shift"),
        option: names.contains(&"option"),
        control: names.contains(&"control"),
    }
}

fn accepts(key: ShortcutKey, names: &[&str]) -> bool {
    KeyCombination::new(key, modifiers(names)).is_some()
}

#[test]
fn all_known_modifier_names_are_mapped() {
    for name in ["command", "shift", "option", "control"] {
        assert_eq!(ShortcutModifiers::named(name), Some(modifiers(&[name])));
    }
}

#[test]
fn unknown_modifier_names_are_rejected() {
    for name in ["Command", "cmd", ""] {
        assert_eq!(ShortcutModifiers::named(name), None, "{name}");
    }
}

#[test]
fn accepted_combination_keeps_key_and_modifiers() {
    let expected = modifiers(&["control", "option", "command"]);
    let keys = KeyCombination::new(ShortcutKey::Character('r'), expected).unwrap();

    assert_eq!(keys.key(), ShortcutKey::Character('r'));
    assert_eq!(keys.modifiers(), expected);
}

#[test]
fn every_supported_key_is_accepted_with_command() {
    assert_eq!(
        SUPPORTED_KEYS,
        r"abcdefghijklmnopqrstuvwxyz0123456789-=[]\;',./`"
    );
    for character in SUPPORTED_KEYS.chars() {
        let key = ShortcutKey::Character(character);
        assert!(accepts(key, &["command"]), "{character}");
    }
}

#[test]
fn unsupported_printable_keys_are_rejected() {
    for character in ['R', 'ö', ' ', '\n', 'F'] {
        let key = ShortcutKey::Character(character);
        assert!(!accepts(key, &["command"]), "{character:?}");
    }
}

#[test]
fn printable_keys_need_command_or_control() {
    let key = ShortcutKey::Character('r');

    for names in [&[][..], &["shift"], &["option"], &["shift", "option"]] {
        assert!(!accepts(key, names), "{names:?}");
    }
    assert!(accepts(key, &["control"]));
}

#[test]
fn space_tab_and_backspace_need_command_or_control() {
    for special in [SpecialKey::Space, SpecialKey::Tab, SpecialKey::Backspace] {
        let key = ShortcutKey::Special(special);
        for names in [&[][..], &["shift"], &["option"]] {
            assert!(!accepts(key, names), "{special:?} {names:?}");
        }
        assert!(accepts(key, &["command"]), "{special:?}");
        assert!(accepts(key, &["control"]), "{special:?}");
    }
}

#[test]
fn navigation_keys_need_no_modifier() {
    use SpecialKey::*;

    for special in [
        LeftArrow, RightArrow, UpArrow, DownArrow, Escape, PageUp, PageDown, Home, End,
    ] {
        for names in [&[][..], &["shift"], &["option"]] {
            let key = ShortcutKey::Special(special);
            assert!(accepts(key, names), "{special:?} {names:?}");
        }
    }
}

#[test]
fn special_key_names_are_stable() {
    assert_eq!(
        SpecialKey::ALL.map(SpecialKey::name),
        [
            "leftArrow",
            "rightArrow",
            "upArrow",
            "downArrow",
            "tab",
            "space",
            "escape",
            "pageUp",
            "pageDown",
            "home",
            "end",
            "backspace",
        ]
    );
}

#[test]
fn names_round_trip_for_every_key() {
    let printable = SUPPORTED_KEYS.chars().map(ShortcutKey::Character);
    let special = SpecialKey::ALL.into_iter().map(ShortcutKey::Special);

    for key in printable.chain(special) {
        assert_eq!(ShortcutKey::from_name(&key.name()), Some(key));
    }
}

#[test]
fn unknown_key_names_are_rejected() {
    for name in ["F5", "Return", "return", "LeftArrow", "", "ab", "R", " "] {
        assert_eq!(ShortcutKey::from_name(name), None, "{name:?}");
    }
}

#[test]
fn punctuation_is_not_sendable() {
    for key in "-=[]\\;'./`".chars() {
        let keys =
            KeyCombination::new(ShortcutKey::Character(key), modifiers(&["control"])).unwrap();

        assert!(!keys.is_sendable(), "{key}");
    }
}

#[test]
fn the_comma_is_sendable() {
    let keys = KeyCombination::new(ShortcutKey::Character(','), modifiers(&["control"])).unwrap();

    assert!(keys.is_sendable());
}

#[test]
fn control_and_option_with_a_printable_key_are_not_sendable() {
    for names in [
        &["control", "option"][..],
        &["command", "option"],
        &["control", "option", "shift"],
    ] {
        for key in ['q', 'e', '7', ','] {
            let keys = KeyCombination::new(ShortcutKey::Character(key), modifiers(names)).unwrap();

            assert!(!keys.is_sendable(), "{names:?} {key}");
        }
    }
}

#[test]
fn control_and_option_with_a_special_key_are_sendable() {
    let keys = KeyCombination::new(
        ShortcutKey::Special(SpecialKey::LeftArrow),
        modifiers(&["control", "option"]),
    )
    .unwrap();

    assert!(keys.is_sendable());
}

#[test]
fn letters_and_digits_with_one_modifier_are_sendable() {
    for key in ['a', 'z', '0', '9'] {
        let keys =
            KeyCombination::new(ShortcutKey::Character(key), modifiers(&["command"])).unwrap();

        assert!(keys.is_sendable(), "{key}");
    }
}

#[test]
fn a_recorded_key_press_becomes_a_shortcut_or_says_why_not() {
    let control = ShortcutModifiers {
        control: true,
        ..ShortcutModifiers::default()
    };
    let alt = ShortcutModifiers {
        option: true,
        ..ShortcutModifiers::default()
    };
    let alt_gr = ShortcutModifiers {
        option: true,
        ..control
    };
    let letter = Some(ShortcutKey::Character('c'));
    let tab = Some(ShortcutKey::Special(SpecialKey::Tab));
    let left = Some(ShortcutKey::Special(SpecialKey::LeftArrow));

    assert!(KeyCombination::recorded(letter, control).is_ok());
    assert!(KeyCombination::recorded(left, alt).is_ok());
    assert!(KeyCombination::recorded(Some(ShortcutKey::Character(',')), control).is_ok());
    for (key, modifiers, problem) in [
        (None, control, ShortcutProblem::UnsupportedKey),
        (
            letter,
            ShortcutModifiers::default(),
            ShortcutProblem::NeedsControl,
        ),
        (letter, alt, ShortcutProblem::NeedsControl),
        (
            tab,
            ShortcutModifiers::default(),
            ShortcutProblem::NeedsControl,
        ),
        (
            Some(ShortcutKey::Character('-')),
            control,
            ShortcutProblem::Punctuation,
        ),
        (letter, alt_gr, ShortcutProblem::AltGr),
    ] {
        assert_eq!(KeyCombination::recorded(key, modifiers), Err(problem));
    }
}

#[test]
fn modifier_names_are_those_that_are_read() {
    let modifiers = ShortcutModifiers {
        command: true,
        shift: true,
        option: true,
        control: true,
    };

    let names = modifiers.names();

    assert_eq!(names, ["command", "control", "option", "shift"]);
    for name in names {
        assert!(ShortcutModifiers::named(name).is_some(), "{name}");
    }
    assert!(ShortcutModifiers::default().names().is_empty());
}
