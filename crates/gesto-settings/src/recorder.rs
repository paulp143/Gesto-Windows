//! Records a shortcut from the keys pressed in this window. Nothing outside it is read, and
//! nothing is kept.
//!
//! While recording, the keys are taken out of the input before the window library sees them, so
//! that Tab does not move the focus and Escape does not close the dialog.

use eframe::egui::{Context, Event, Id, Key, Modifiers, RawInput};
use gesto_core::{KeyCombination, ShortcutKey, ShortcutModifiers, ShortcutProblem, SpecialKey};

/// What [`filter`] and [`Recorder`] share. It lives in the memory of the window library.
#[derive(Clone, Default)]
struct Tap {
    /// Set by a recorder each time it is drawn, and taken back by the filter. A recorder that is
    /// no longer drawn therefore stops taking keys by itself.
    wanted: bool,
    pressed: Vec<Pressed>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pressed {
    Cancel,
    Key(Option<ShortcutKey>, ShortcutModifiers),
}

fn tap() -> Id {
    Id::unique("shortcut recorder")
}

/// Takes the keys out of the input of the next frame if a recorder wants them. Call it from
/// `raw_input_hook`.
pub fn filter(ctx: &Context, input: &mut RawInput) {
    let wanted = ctx.data_mut(|data| {
        let tap = data.get_temp_mut_or_default::<Tap>(tap());
        std::mem::take(&mut tap.wanted)
    });
    if !wanted {
        copy_and_paste(&mut input.events, gesto::clipboard::text);
        return;
    }
    let pressed = take_keys(&mut input.events);
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Tap>(tap())
            .pressed
            .extend(pressed);
    });
}

/// Removes the key events and returns the presses that count.
fn take_keys(events: &mut Vec<Event>) -> Vec<Pressed> {
    let mut found = Vec::new();
    events.retain(|event| match event {
        Event::Key {
            key,
            physical_key,
            pressed,
            modifiers,
            ..
        } => {
            if *pressed && !is_modifier(*key) {
                found.push(if *key == Key::Escape {
                    Pressed::Cancel
                } else {
                    Pressed::Key(shortcut_key(*key, *physical_key), held(*modifiers))
                });
            }
            false
        }
        Event::Text(_) => false,
        Event::WindowFocused(false) => {
            found.push(Pressed::Cancel);
            true
        }
        _ => true,
    });
    found
}

fn is_modifier(key: Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
    )
}

fn held(modifiers: Modifiers) -> ShortcutModifiers {
    ShortcutModifiers {
        command: false,
        control: modifiers.ctrl,
        option: modifiers.alt,
        shift: modifiers.shift,
    }
}

/// The key of a shortcut. Letters follow the layout. Digits follow the place on the keyboard,
/// because shift turns them into other characters.
fn shortcut_key(key: Key, physical: Option<Key>) -> Option<ShortcutKey> {
    let special = match key {
        Key::ArrowLeft => Some(SpecialKey::LeftArrow),
        Key::ArrowRight => Some(SpecialKey::RightArrow),
        Key::ArrowUp => Some(SpecialKey::UpArrow),
        Key::ArrowDown => Some(SpecialKey::DownArrow),
        Key::Tab => Some(SpecialKey::Tab),
        Key::Space => Some(SpecialKey::Space),
        Key::Backspace => Some(SpecialKey::Backspace),
        Key::PageUp => Some(SpecialKey::PageUp),
        Key::PageDown => Some(SpecialKey::PageDown),
        Key::Home => Some(SpecialKey::Home),
        Key::End => Some(SpecialKey::End),
        _ => None,
    };
    if let Some(special) = special {
        return Some(ShortcutKey::Special(special));
    }
    if let Some(character) = physical
        .and_then(single)
        .filter(|character| character.is_ascii_digit())
    {
        return Some(ShortcutKey::Character(character));
    }
    if let Some(character) = single(key) {
        return Some(ShortcutKey::Character(character));
    }
    // Windows has one key code for the comma on every layout, so Gesto can send it.
    if key == Key::Comma {
        return Some(ShortcutKey::Character(','));
    }
    // Named so that the user learns that punctuation is the reason.
    let punctuation = matches!(
        key,
        Key::Period
            | Key::Minus
            | Key::Plus
            | Key::Equals
            | Key::Semicolon
            | Key::Colon
            | Key::Slash
            | Key::Backslash
            | Key::Quote
            | Key::Backtick
            | Key::OpenBracket
            | Key::CloseBracket
            | Key::Pipe
            | Key::Questionmark
            | Key::Exclamationmark
    );
    punctuation.then_some(ShortcutKey::Character('.'))
}

/// The letter or digit of a key.
fn single(key: Key) -> Option<char> {
    let mut characters = key.name().chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) if character.is_ascii_alphanumeric() => {
            Some(character.to_ascii_lowercase())
        }
        _ => None,
    }
}

/// Lets the text fields copy, cut and paste. The window asks for plain key events, because a
/// recording needs them, so the library does not do it by itself. `pasted` gives the text of the
/// clipboard and is asked only for a paste.
fn copy_and_paste(events: &mut [Event], pasted: impl Fn() -> Option<String>) {
    for event in events {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            continue;
        };
        let (key, modifiers) = (*key, *modifiers);
        if !modifiers.ctrl || modifiers.alt || modifiers.shift {
            continue;
        }
        match key {
            Key::C => *event = Event::Copy,
            Key::X => *event = Event::Cut,
            Key::V => {
                if let Some(text) = pasted() {
                    *event = Event::Paste(text);
                }
            }
            _ => {}
        }
    }
}

/// How a recording ended, or why it goes on.
#[derive(Clone, Debug, PartialEq)]
pub enum Recorded {
    /// Escape, or another program came to the front.
    Cancelled,
    /// These keys do not work. The recording goes on.
    Refused(ShortcutProblem),
    /// The shortcut.
    Keys(KeyCombination),
}

/// Records one shortcut.
#[derive(Debug, Default)]
pub struct Recorder {
    recording: bool,
}

impl Recorder {
    /// Starts to take keys.
    pub fn start(&mut self, ctx: &Context) {
        self.recording = true;
        ctx.data_mut(|data| {
            *data.get_temp_mut_or_default::<Tap>(tap()) = Tap {
                wanted: true,
                pressed: Vec::new(),
            };
        });
    }

    /// Stops without a result.
    pub fn stop(&mut self) {
        self.recording = false;
    }

    /// Whether keys are taken.
    pub fn is_recording(&self) -> bool {
        self.recording
    }

    /// The first key press since the last call. Call it in every frame while recording.
    pub fn poll(&mut self, ctx: &Context) -> Option<Recorded> {
        if !self.recording {
            return None;
        }
        let pressed = ctx.data_mut(|data| {
            let tap = data.get_temp_mut_or_default::<Tap>(tap());
            tap.wanted = true;
            std::mem::take(&mut tap.pressed)
        });
        let recorded = match pressed.into_iter().next()? {
            Pressed::Cancel => Recorded::Cancelled,
            Pressed::Key(key, modifiers) => match KeyCombination::recorded(key, modifiers) {
                Ok(keys) => Recorded::Keys(keys),
                Err(problem) => Recorded::Refused(problem),
            },
        };
        if !matches!(recorded, Recorded::Refused(_)) {
            self.recording = false;
        }
        Some(recorded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, physical_key: Option<Key>, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn keys_are_taken_out_and_the_rest_stays() {
        let mut events = vec![
            press(Key::ControlLeft, None, Modifiers::CTRL),
            press(Key::C, Some(Key::C), Modifiers::CTRL),
            Event::Text("c".to_owned()),
            Event::PointerGone,
        ];

        let found = take_keys(&mut events);

        let control = ShortcutModifiers {
            control: true,
            ..ShortcutModifiers::default()
        };
        assert_eq!(
            found,
            [Pressed::Key(Some(ShortcutKey::Character('c')), control)]
        );
        assert_eq!(events, [Event::PointerGone]);
    }

    #[test]
    fn escape_and_losing_the_focus_cancel() {
        let mut events = vec![
            press(Key::Escape, None, Modifiers::NONE),
            Event::WindowFocused(false),
        ];

        assert_eq!(take_keys(&mut events), [Pressed::Cancel, Pressed::Cancel]);
    }

    #[test]
    fn a_digit_with_shift_stays_a_digit() {
        assert_eq!(
            shortcut_key(Key::Exclamationmark, Some(Key::Num1)),
            Some(ShortcutKey::Character('1'))
        );
        assert_eq!(shortcut_key(Key::F5, Some(Key::F5)), None);
        assert_eq!(
            shortcut_key(Key::Comma, Some(Key::Comma)),
            Some(ShortcutKey::Character(','))
        );
        // Stands for every mark that cannot be sent.
        assert_eq!(
            shortcut_key(Key::Period, Some(Key::Period)),
            Some(ShortcutKey::Character('.'))
        );
    }

    #[test]
    fn a_recording_that_is_no_longer_drawn_takes_no_keys() {
        let ctx = Context::default();
        let mut recorder = Recorder::default();
        recorder.start(&ctx);
        let keys = || RawInput {
            events: vec![press(Key::A, None, Modifiers::NONE)],
            ..RawInput::default()
        };

        let mut first = keys();
        filter(&ctx, &mut first);
        assert!(first.events.is_empty());
        assert_eq!(
            recorder.poll(&ctx),
            Some(Recorded::Refused(ShortcutProblem::NeedsControl))
        );
        assert!(recorder.is_recording());

        // Once more wanted by `poll`, then nobody asks again.
        filter(&ctx, &mut keys());
        let mut last = keys();
        filter(&ctx, &mut last);
        assert_eq!(last.events.len(), 1);
    }

    #[test]
    fn pasting_takes_the_text_from_windows() {
        let mut events = vec![press(Key::V, None, Modifiers::CTRL)];

        copy_and_paste(&mut events, || Some("figma.com".to_owned()));

        assert_eq!(events, [Event::Paste("figma.com".to_owned())]);
    }

    #[test]
    fn the_clipboard_is_read_only_for_paste() {
        let mut events = vec![
            press(Key::C, None, Modifiers::CTRL),
            press(Key::V, None, Modifiers::NONE),
            press(Key::V, None, Modifiers::CTRL | Modifiers::SHIFT),
        ];

        copy_and_paste(&mut events, || panic!("nobody pasted"));

        assert_eq!(events[0], Event::Copy);
    }

    #[test]
    fn pasting_without_text_changes_nothing() {
        let mut events = vec![press(Key::V, None, Modifiers::CTRL)];

        copy_and_paste(&mut events, || None);

        assert_eq!(events, [press(Key::V, None, Modifiers::CTRL)]);
    }
}
