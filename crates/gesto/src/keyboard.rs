//! Sends shortcuts as Windows keys.

use gesto_core::{KeyCombination, ShortcutKey, SpecialKey};
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, HKL, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS,
    KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyExW,
    VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LCONTROL, VK_LEFT,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_NEXT, VK_OEM_COMMA, VK_PRIOR, VK_RCONTROL, VK_RIGHT,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{Error, Result};

use gesto_core::TriggerModifiers;

use crate::modifiers::HeldModifiers;
use crate::send_input::{MARKER, send_input};

/// One key going down or up.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyStroke {
    /// The key.
    pub key: VIRTUAL_KEY,
    /// Whether it is one of the extended keys, such as the arrows next to the number pad.
    pub extended: bool,
    /// `true` for the release.
    pub up: bool,
}

/// The key strokes for a shortcut sent while the user holds the modifier keys of the trigger.
///
/// The trigger keys that the shortcut does not use are released first, so that the application
/// sees only the shortcut. Alt is released behind a mask key, which keeps Windows from opening the
/// menu bar. Afterwards the released keys are pressed again, in reverse order, and the mask follows
/// again. Windows also releases Control when the right Alt of AltGr is released, so a shortcut with
/// Control then presses it itself and presses the held Control key again afterwards.
///
/// `None` if [`shortcut_strokes`] refuses the shortcut, or if a held key belongs neither to the
/// shortcut nor to the trigger.
pub fn plan(
    keys: &KeyCombination,
    held: HeldModifiers,
    trigger: TriggerModifiers,
) -> Option<Vec<KeyStroke>> {
    let modifiers = keys.modifiers();
    let control_needed = modifiers.command || modifiers.control;
    if held.windows
        || (held.control && !control_needed && !trigger.control)
        || (held.shift && !modifiers.shift && !trigger.shift)
        || (held.alt && !modifiers.option && !trigger.alt)
    {
        return None;
    }
    // The physical keys of the trigger that the shortcut does not use, each side on its own.
    let mut released = Vec::new();
    let mut released_control = false;
    let mut released_shift = false;
    let mut released_alt = false;
    if trigger.control && !control_needed && held.control {
        released.extend(side_keys(Group::Control, held));
        released_control = true;
    }
    if trigger.shift && !modifiers.shift && held.shift {
        released.extend(side_keys(Group::Shift, held));
        released_shift = true;
    }
    if trigger.alt && !modifiers.option && held.alt {
        released.extend(side_keys(Group::Alt, held));
        released_alt = true;
    }
    // Releasing the right Alt of AltGr also releases Control in Windows, although the user still
    // holds it. Only then does the shortcut press Control itself.
    let altgr = released_alt && held.right_alt && held.control && control_needed;
    let remaining = HeldModifiers {
        control: held.control && !released_control && !altgr,
        shift: held.shift && !released_shift,
        alt: held.alt && !released_alt,
        windows: false,
        ..HeldModifiers::default()
    };
    let shortcut = shortcut_strokes(keys, remaining)?;

    let mut strokes = Vec::new();
    if released_alt {
        strokes.extend(mask());
    }
    strokes.extend(released_strokes(&released, true));
    strokes.extend(shortcut);
    if altgr && !released_control {
        // The shortcut released Control again, so the keys the user holds are pressed anew.
        strokes.extend(released_strokes(&side_keys(Group::Control, held), false));
    }
    strokes.extend(released_strokes(&released, false));
    if released_alt {
        strokes.extend(mask());
    }
    Some(strokes)
}

/// The groups of modifier keys that the trigger can hold.
#[derive(Clone, Copy)]
enum Group {
    Control,
    Shift,
    Alt,
}

/// The physical keys of `group` that are down, as virtual key and extended flag. A group that is
/// reported without a side counts as its left key.
fn side_keys(group: Group, held: HeldModifiers) -> Vec<(VIRTUAL_KEY, bool)> {
    let (left, right, left_key, right_key) = match group {
        Group::Control => (
            held.left_control,
            held.right_control,
            VK_LCONTROL,
            VK_RCONTROL,
        ),
        Group::Shift => (held.left_shift, held.right_shift, VK_LSHIFT, VK_RSHIFT),
        Group::Alt => (held.left_alt, held.right_alt, VK_LMENU, VK_RMENU),
    };
    let any = left || right;
    let generic = match group {
        Group::Control => held.control,
        Group::Shift => held.shift,
        Group::Alt => held.alt,
    };
    let mut keys = Vec::new();
    if left || (!any && generic) {
        keys.push((left_key, false));
    }
    if right {
        // The right control and right alt keys are extended keys in Windows.
        keys.push((right_key, !matches!(group, Group::Shift)));
    }
    keys
}

/// Releases `keys` in their order, or presses them again in the reverse order.
fn released_strokes(keys: &[(VIRTUAL_KEY, bool)], release: bool) -> Vec<KeyStroke> {
    let order: Vec<(VIRTUAL_KEY, bool)> = if release {
        keys.to_vec()
    } else {
        keys.iter().rev().copied().collect()
    };
    order
        .into_iter()
        .map(|(key, extended)| KeyStroke {
            key,
            extended,
            up: release,
        })
        .collect()
}

/// The key that Windows does not map to anything, pressed to keep the menu bar closed.
const MASK: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// The mask key pressed and released once.
fn mask() -> [KeyStroke; 2] {
    [
        KeyStroke {
            key: MASK,
            extended: false,
            up: false,
        },
        KeyStroke {
            key: MASK,
            extended: false,
            up: true,
        },
    ]
}

/// The key strokes for a shortcut. Command and control both become Control, option becomes Alt.
///
/// `None` if the shortcut cannot be sent safely:
///
/// - A held modifier does not belong to the shortcut and would change its meaning.
/// - The key is a punctuation mark other than the comma, whose position depends on the layout.
/// - Control and Alt are combined with a printable key. Windows treats them as AltGr, so the
///   shortcut could type text.
///
/// A modifier that is needed and already held is neither pressed nor released, because Windows
/// would otherwise consider it released while it is still held.
fn shortcut_strokes(keys: &KeyCombination, held: HeldModifiers) -> Option<Vec<KeyStroke>> {
    if !keys.is_sendable() {
        return None;
    }
    let modifiers = keys.modifiers();
    let control = modifiers.command || modifiers.control;
    if held.windows
        || (held.control && !control)
        || (held.shift && !modifiers.shift)
        || (held.alt && !modifiers.option)
    {
        return None;
    }
    let (key, extended) = virtual_key(keys.key())?;

    let pressed = [
        (VK_CONTROL, control && !held.control),
        (VK_SHIFT, modifiers.shift && !held.shift),
        (VK_MENU, modifiers.option && !held.alt),
    ]
    .into_iter()
    .filter_map(|(modifier, is_pressed)| is_pressed.then_some((modifier, false)))
    .chain([(key, extended)]);
    let stroke = |up| move |(key, extended)| KeyStroke { key, extended, up };
    let downs = pressed.clone().map(stroke(false));
    let ups = pressed.rev().map(stroke(true));
    Some(downs.chain(ups).collect())
}

/// The key and whether it is extended, `None` for punctuation other than the comma.
fn virtual_key(key: ShortcutKey) -> Option<(VIRTUAL_KEY, bool)> {
    let key = match key {
        // Windows defines the codes of letters and digits as their uppercase ASCII values.
        ShortcutKey::Character(character) if character.is_ascii_alphanumeric() => {
            (VIRTUAL_KEY(character.to_ascii_uppercase() as u16), false)
        }
        ShortcutKey::Character(',') => (VK_OEM_COMMA, false),
        ShortcutKey::Character(_) => return None,
        ShortcutKey::Special(special) => match special {
            SpecialKey::LeftArrow => (VK_LEFT, true),
            SpecialKey::RightArrow => (VK_RIGHT, true),
            SpecialKey::UpArrow => (VK_UP, true),
            SpecialKey::DownArrow => (VK_DOWN, true),
            SpecialKey::PageUp => (VK_PRIOR, true),
            SpecialKey::PageDown => (VK_NEXT, true),
            SpecialKey::Home => (VK_HOME, true),
            SpecialKey::End => (VK_END, true),
            SpecialKey::Tab => (VK_TAB, false),
            SpecialKey::Space => (VK_SPACE, false),
            SpecialKey::Escape => (VK_ESCAPE, false),
            SpecialKey::Backspace => (VK_BACK, false),
        },
    };
    Some(key)
}

/// Presses and releases the mask key, which keeps Windows from opening the menu bar when Alt is
/// released after a stroke.
pub fn mask_menu() {
    let layout = foreground_layout();
    let inputs: Vec<INPUT> = mask()
        .into_iter()
        .map(|stroke| keyboard_input(stroke, layout))
        .collect();
    send_input(&inputs);
}

/// Sends a shortcut to the foreground window, while the trigger keys are held as described in [`plan`]. Fails if [`plan`] refuses it or Windows does not
/// accept every event. Windows does not report that a window with administrator rights ignored it.
pub fn send(keys: &KeyCombination, trigger: TriggerModifiers) -> Result<()> {
    let strokes =
        plan(keys, held_modifiers(), trigger).ok_or_else(|| Error::from_hresult(E_INVALIDARG))?;
    let layout = foreground_layout();
    let inputs: Vec<INPUT> = strokes
        .iter()
        .map(|&stroke| keyboard_input(stroke, layout))
        .collect();

    let sent = send_input(&inputs);
    if sent == inputs.len() {
        return Ok(());
    }
    let error = Error::from_thread();
    if sent > 0 {
        // No key may stay down. The plan never contains the modifiers the user holds.
        let releases: Vec<INPUT> = strokes
            .iter()
            .filter(|stroke| stroke.up)
            .map(|&stroke| keyboard_input(stroke, layout))
            .collect();
        send_input(&releases);
    }
    Err(error)
}

/// The modifier keys that are down right now.
pub fn held_modifiers() -> HeldModifiers {
    let left_control = is_held(VK_LCONTROL);
    let right_control = is_held(VK_RCONTROL);
    let left_shift = is_held(VK_LSHIFT);
    let right_shift = is_held(VK_RSHIFT);
    let left_alt = is_held(VK_LMENU);
    let right_alt = is_held(VK_RMENU);
    HeldModifiers {
        control: left_control || right_control,
        shift: left_shift || right_shift,
        alt: left_alt || right_alt,
        windows: is_held(VK_LWIN) || is_held(VK_RWIN),
        left_control,
        right_control,
        left_shift,
        right_shift,
        left_alt,
        right_alt,
    }
}

fn is_held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Takes a plain value and has no preconditions.
    let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
    // The highest bit is set while the key is down.
    state < 0
}

/// The layout of the thread that receives the shortcut.
fn foreground_layout() -> HKL {
    // SAFETY: Has no preconditions.
    let window = unsafe { GetForegroundWindow() };
    // SAFETY: An invalid window yields 0, and no process id is requested.
    let thread = unsafe { GetWindowThreadProcessId(window, None) };
    // SAFETY: Takes a plain value; 0 stands for the current thread.
    unsafe { GetKeyboardLayout(thread) }
}

fn keyboard_input(stroke: KeyStroke, layout: HKL) -> INPUT {
    // SAFETY: Takes plain values and yields 0 if there is no scan code.
    let scan_code =
        unsafe { MapVirtualKeyExW(u32::from(stroke.key.0), MAPVK_VK_TO_VSC, Some(layout)) };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if stroke.extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if stroke.up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: stroke.key,
                wScan: scan_code as u16,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MARKER,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modifiers::HeldModifiers;
    use gesto_core::{
        BoundAction, ShortcutModifiers, WindowsEffect, bundled_catalog, windows_effect,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_0, VK_7, VK_9, VK_A, VK_LEFT, VK_T, VK_Z,
    };

    const MASK: VIRTUAL_KEY = super::MASK;

    const NO_TRIGGER: TriggerModifiers = TriggerModifiers {
        control: false,
        shift: false,
        alt: false,
    };

    const NONE_HELD: HeldModifiers = HeldModifiers {
        control: false,
        shift: false,
        alt: false,
        windows: false,
        left_control: false,
        right_control: false,
        left_shift: false,
        right_shift: false,
        left_alt: false,
        right_alt: false,
    };

    fn down(key: VIRTUAL_KEY) -> KeyStroke {
        KeyStroke {
            key,
            extended: false,
            up: false,
        }
    }

    fn up(key: VIRTUAL_KEY) -> KeyStroke {
        KeyStroke {
            up: true,
            ..down(key)
        }
    }

    fn extended(stroke: KeyStroke) -> KeyStroke {
        KeyStroke {
            extended: true,
            ..stroke
        }
    }

    /// A shortcut with the modifiers given by their JSON names, separated by spaces.
    fn shortcut(modifiers: &str, key: ShortcutKey) -> KeyCombination {
        let mut all = ShortcutModifiers::default();
        for name in modifiers.split_whitespace() {
            let named = ShortcutModifiers::named(name).expect("the modifier exists");
            all.command |= named.command;
            all.shift |= named.shift;
            all.option |= named.option;
            all.control |= named.control;
        }
        KeyCombination::new(key, all).expect("the shortcut is valid")
    }

    fn character(modifiers: &str, key: char) -> KeyCombination {
        shortcut(modifiers, ShortcutKey::Character(key))
    }

    fn special(modifiers: &str, key: SpecialKey) -> KeyCombination {
        shortcut(modifiers, ShortcutKey::Special(key))
    }

    #[test]
    fn modifiers_are_pressed_in_order_and_released_in_reverse() {
        let table: [(&str, &[VIRTUAL_KEY]); 9] = [
            ("", &[]),
            ("control", &[VK_CONTROL]),
            ("command", &[VK_CONTROL]),
            ("command control", &[VK_CONTROL]),
            ("shift", &[VK_SHIFT]),
            ("option", &[VK_MENU]),
            ("shift control", &[VK_CONTROL, VK_SHIFT]),
            ("option shift", &[VK_SHIFT, VK_MENU]),
            ("option shift command", &[VK_CONTROL, VK_SHIFT, VK_MENU]),
        ];

        for (modifiers, keys) in table {
            let mut expected: Vec<KeyStroke> = keys.iter().copied().map(down).collect();
            expected.extend([down(VK_ESCAPE), up(VK_ESCAPE)]);
            expected.extend(keys.iter().rev().copied().map(up));

            assert_eq!(
                plan(
                    &special(modifiers, SpecialKey::Escape),
                    NONE_HELD,
                    NO_TRIGGER
                ),
                Some(expected),
                "{modifiers}"
            );
        }
    }

    #[test]
    fn letters_and_digits_have_fixed_keys() {
        for (character_key, key) in [('a', VK_A), ('z', VK_Z), ('0', VK_0), ('9', VK_9)] {
            assert_eq!(
                plan(&character("control", character_key), NONE_HELD, NO_TRIGGER),
                Some(vec![down(VK_CONTROL), down(key), up(key), up(VK_CONTROL)])
            );
        }
    }

    #[test]
    fn special_keys_carry_the_extended_flag_where_windows_expects_it() {
        for (special_key, key, is_extended) in [
            (SpecialKey::LeftArrow, VK_LEFT, true),
            (SpecialKey::RightArrow, VK_RIGHT, true),
            (SpecialKey::UpArrow, VK_UP, true),
            (SpecialKey::DownArrow, VK_DOWN, true),
            (SpecialKey::PageUp, VK_PRIOR, true),
            (SpecialKey::PageDown, VK_NEXT, true),
            (SpecialKey::Home, VK_HOME, true),
            (SpecialKey::End, VK_END, true),
            (SpecialKey::Tab, VK_TAB, false),
            (SpecialKey::Space, VK_SPACE, false),
            (SpecialKey::Escape, VK_ESCAPE, false),
            (SpecialKey::Backspace, VK_BACK, false),
        ] {
            let stroke = KeyStroke {
                key,
                extended: is_extended,
                up: false,
            };

            assert_eq!(
                plan(&special("control", special_key), NONE_HELD, NO_TRIGGER),
                Some(vec![
                    down(VK_CONTROL),
                    stroke,
                    KeyStroke { up: true, ..stroke },
                    up(VK_CONTROL)
                ])
            );
        }
    }

    #[test]
    fn the_comma_is_sent_with_its_own_key_code() {
        assert_eq!(
            plan(&character("control", ','), NONE_HELD, NO_TRIGGER),
            Some(vec![
                down(VK_CONTROL),
                down(VK_OEM_COMMA),
                up(VK_OEM_COMMA),
                up(VK_CONTROL)
            ])
        );
    }

    #[test]
    fn punctuation_is_refused() {
        for key in "-=[]\\;'./`".chars() {
            assert_eq!(
                plan(&character("control", key), NONE_HELD, NO_TRIGGER),
                None,
                "{key}"
            );
        }
    }

    #[test]
    fn control_and_alt_are_refused_with_printable_keys_only() {
        for modifiers in ["control option", "command option", "control option shift"] {
            for key in ['q', 'e', '7', ','] {
                assert_eq!(
                    plan(&character(modifiers, key), NONE_HELD, NO_TRIGGER),
                    None
                );
            }
        }
        assert_eq!(
            plan(
                &special("control option", SpecialKey::LeftArrow),
                NONE_HELD,
                NO_TRIGGER
            ),
            Some(vec![
                down(VK_CONTROL),
                down(VK_MENU),
                extended(down(VK_LEFT)),
                extended(up(VK_LEFT)),
                up(VK_MENU),
                up(VK_CONTROL)
            ])
        );
    }

    #[test]
    fn held_modifier_that_does_not_belong_to_the_shortcut_is_refused() {
        let keys = character("control", '7');
        for held in [
            HeldModifiers {
                shift: true,
                ..NONE_HELD
            },
            HeldModifiers {
                alt: true,
                ..NONE_HELD
            },
            HeldModifiers {
                windows: true,
                ..NONE_HELD
            },
            HeldModifiers {
                control: true,
                shift: true,
                ..NONE_HELD
            },
        ] {
            assert_eq!(plan(&keys, held, NO_TRIGGER), None, "{held:?}");
        }
        let control_held = HeldModifiers {
            control: true,
            ..NONE_HELD
        };
        assert_eq!(
            plan(
                &special("option", SpecialKey::LeftArrow),
                control_held,
                NO_TRIGGER
            ),
            None
        );
        assert_eq!(
            plan(&keys, control_held, NO_TRIGGER),
            Some(vec![down(VK_7), up(VK_7)])
        );
    }

    #[test]
    fn every_bundled_shortcut_can_be_sent() {
        let catalog = bundled_catalog();
        for app in [
            None,
            Some("chrome.exe"),
            Some("msedge.exe"),
            Some("brave.exe"),
            Some("firefox.exe"),
            Some("code.exe"),
            Some("explorer.exe"),
        ] {
            for (gesture, action) in catalog.bindings_for(app).iter() {
                let keys = match action {
                    BoundAction::Custom(action) => Some(action.keys.clone()),
                    BoundAction::BuiltIn(action) => match windows_effect(*action) {
                        Some(WindowsEffect::Shortcut(keys)) => Some(keys),
                        // Carried out without a key.
                        Some(WindowsEffect::CloseWindow | WindowsEffect::OpenGestoSettings) => {
                            continue;
                        }
                        None => None,
                    },
                    BoundAction::System(_) | BoundAction::ActivateApp(_) => None,
                };
                let keys = keys.expect("every bundled action has a shortcut");

                assert!(
                    plan(&keys, NONE_HELD, NO_TRIGGER).is_some(),
                    "{app:?} {gesture:?}"
                );
            }
        }
    }

    #[test]
    fn held_alt_is_left_alone_for_the_back_shortcut() {
        let alt_held = HeldModifiers {
            alt: true,
            ..NONE_HELD
        };

        assert_eq!(
            plan(
                &special("option", SpecialKey::LeftArrow),
                alt_held,
                NO_TRIGGER
            ),
            Some(vec![extended(down(VK_LEFT)), extended(up(VK_LEFT))])
        );
    }

    #[test]
    fn held_modifier_of_the_shortcut_is_left_alone() {
        let control_held = HeldModifiers {
            control: true,
            ..NONE_HELD
        };
        let shift_held = HeldModifiers {
            shift: true,
            ..NONE_HELD
        };

        assert_eq!(
            plan(&character("control", 'z'), control_held, NO_TRIGGER),
            Some(vec![down(VK_Z), up(VK_Z)])
        );
        assert_eq!(
            plan(&character("control shift", 't'), shift_held, NO_TRIGGER),
            Some(vec![down(VK_CONTROL), down(VK_T), up(VK_T), up(VK_CONTROL)])
        );
    }

    const HELD_ALT: HeldModifiers = HeldModifiers {
        control: false,
        shift: false,
        alt: true,
        windows: false,
        left_control: false,
        right_control: false,
        left_shift: false,
        right_shift: false,
        left_alt: false,
        right_alt: false,
    };

    const ALT: TriggerModifiers = TriggerModifiers {
        control: false,
        shift: false,
        alt: true,
    };

    fn mask_down() -> KeyStroke {
        down(MASK)
    }

    fn mask_up() -> KeyStroke {
        up(MASK)
    }

    #[test]
    fn trigger_alt_is_released_behind_the_mask_and_pressed_again_around_a_control_shortcut() {
        let copy = VIRTUAL_KEY(u16::from(b'C'));

        assert_eq!(
            plan(&character("control", 'c'), HELD_ALT, ALT),
            Some(vec![
                mask_down(),
                mask_up(),
                up(VK_LMENU),
                down(VK_CONTROL),
                down(copy),
                up(copy),
                up(VK_CONTROL),
                down(VK_LMENU),
                mask_down(),
                mask_up(),
            ])
        );
    }

    #[test]
    fn trigger_alt_shared_with_an_alt_shortcut_is_neither_released_nor_masked() {
        assert_eq!(
            plan(&special("option", SpecialKey::LeftArrow), HELD_ALT, ALT),
            Some(vec![extended(down(VK_LEFT)), extended(up(VK_LEFT))])
        );
    }

    #[test]
    fn altgr_releases_control_too_so_the_shortcut_presses_it_again() {
        // AltGr is the right Alt together with a left Control that Windows presses on its own.
        let held = HeldModifiers {
            control: true,
            left_control: true,
            alt: true,
            right_alt: true,
            ..HeldModifiers::default()
        };
        let copy = VIRTUAL_KEY(u16::from(b'C'));

        assert_eq!(
            plan(&character("control", 'c'), held, ALT),
            Some(vec![
                mask_down(),
                mask_up(),
                extended(up(VK_RMENU)),
                down(VK_CONTROL),
                down(copy),
                up(copy),
                up(VK_CONTROL),
                down(VK_LCONTROL),
                extended(down(VK_RMENU)),
                mask_down(),
                mask_up(),
            ])
        );
    }

    #[test]
    fn a_left_alt_with_a_held_control_leaves_control_alone() {
        let held = HeldModifiers {
            control: true,
            left_control: true,
            alt: true,
            left_alt: true,
            ..HeldModifiers::default()
        };
        let both = TriggerModifiers {
            control: true,
            shift: false,
            alt: true,
        };
        let copy = VIRTUAL_KEY(u16::from(b'C'));

        assert_eq!(
            plan(&character("control", 'c'), held, both),
            Some(vec![
                mask_down(),
                mask_up(),
                up(VK_LMENU),
                down(copy),
                up(copy),
                down(VK_LMENU),
                mask_down(),
                mask_up(),
            ])
        );
    }

    #[test]
    fn trigger_shift_is_released_and_pressed_again_without_the_mask() {
        let held = HeldModifiers {
            shift: true,
            ..HeldModifiers::default()
        };
        let shift = TriggerModifiers {
            shift: true,
            ..TriggerModifiers::default()
        };
        let copy = VIRTUAL_KEY(u16::from(b'C'));

        assert_eq!(
            plan(&character("control", 'c'), held, shift),
            Some(vec![
                up(VK_LSHIFT),
                down(VK_CONTROL),
                down(copy),
                up(copy),
                up(VK_CONTROL),
                down(VK_LSHIFT),
            ])
        );
    }

    #[test]
    fn a_trigger_key_that_the_shortcut_uses_is_left_alone() {
        let held = HeldModifiers {
            control: true,
            ..HeldModifiers::default()
        };
        let control = TriggerModifiers {
            control: true,
            ..TriggerModifiers::default()
        };
        let copy = VIRTUAL_KEY(u16::from(b'C'));

        assert_eq!(
            plan(&character("control", 'c'), held, control),
            Some(vec![down(copy), up(copy)])
        );
    }

    #[test]
    fn a_held_key_that_is_neither_trigger_nor_shortcut_still_refuses() {
        let held = HeldModifiers {
            shift: true,
            ..HELD_ALT
        };

        assert_eq!(plan(&character("control", 'c'), held, ALT), None);
    }

    #[test]
    fn right_alt_is_released_as_the_extended_right_key_and_pressed_again() {
        let held = HeldModifiers {
            alt: true,
            right_alt: true,
            ..HeldModifiers::default()
        };
        let copy = VIRTUAL_KEY(u16::from(b'C'));

        assert_eq!(
            plan(&character("control", 'c'), held, ALT),
            Some(vec![
                mask_down(),
                mask_up(),
                extended(up(VK_RMENU)),
                down(VK_CONTROL),
                down(copy),
                up(copy),
                up(VK_CONTROL),
                extended(down(VK_RMENU)),
                mask_down(),
                mask_up(),
            ])
        );
    }

    #[test]
    fn both_alt_keys_are_released_and_pressed_again_in_reverse_order() {
        let held = HeldModifiers {
            alt: true,
            left_alt: true,
            right_alt: true,
            ..HeldModifiers::default()
        };
        let copy = VIRTUAL_KEY(u16::from(b'C'));

        assert_eq!(
            plan(&character("control", 'c'), held, ALT),
            Some(vec![
                mask_down(),
                mask_up(),
                up(VK_LMENU),
                extended(up(VK_RMENU)),
                down(VK_CONTROL),
                down(copy),
                up(copy),
                up(VK_CONTROL),
                extended(down(VK_RMENU)),
                down(VK_LMENU),
                mask_down(),
                mask_up(),
            ])
        );
    }

    #[test]
    fn right_control_trigger_releases_only_the_right_control_key() {
        let held = HeldModifiers {
            control: true,
            right_control: true,
            ..HeldModifiers::default()
        };
        let control = TriggerModifiers {
            control: true,
            ..TriggerModifiers::default()
        };

        assert_eq!(
            plan(&special("shift", SpecialKey::LeftArrow), held, control),
            Some(vec![
                extended(up(VK_RCONTROL)),
                down(VK_SHIFT),
                extended(down(VK_LEFT)),
                extended(up(VK_LEFT)),
                up(VK_SHIFT),
                extended(down(VK_RCONTROL)),
            ])
        );
    }
}
