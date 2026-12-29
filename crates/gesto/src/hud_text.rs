//! What the HUD says, as text. Free of Windows calls, so that it is tested on every platform.

use gesto_core::{BoundAction, Gesture, GestureBinding, HudContent};

use crate::action_texts::{arrows, bound};
use crate::tray_menu::Language;

/// Longest name of an action, in characters. Names come from files of the user.
const MAXIMUM_NAME: usize = 200;

/// The texts of the HUD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudText {
    /// The first line: the arrows, or a message.
    pub title: String,
    /// The name of the action, right of the arrows.
    pub name: Option<String>,
    /// One line for each possible next gesture.
    pub hints: Vec<String>,
}

/// The texts for `content`.
pub fn hud_text(language: Language, content: &HudContent) -> HudText {
    match content {
        HudContent::Gesture {
            gesture,
            action,
            continuations,
        } => HudText {
            title: arrows(gesture),
            name: action.as_ref().map(|action| name(language, action)),
            hints: continuations
                .iter()
                .map(|GestureBinding { gesture, action }| hint(language, gesture, action))
                .collect(),
        },
        HudContent::TooManyDirections => HudText {
            title: language
                .pick("Zu viele Richtungen", "Too many directions")
                .to_owned(),
            name: None,
            hints: Vec::new(),
        },
    }
}

fn hint(language: Language, gesture: &Gesture, action: &BoundAction) -> String {
    format!("{}  {}", arrows(gesture), name(language, action))
}

/// The name of an action in one line.
fn name(language: Language, action: &BoundAction) -> String {
    bound(language, action)
        .chars()
        .take(MAXIMUM_NAME)
        .map(|character| match character {
            // Both separate lines, but do not count as control characters.
            '\u{2028}' | '\u{2029}' => ' ',
            character if character.is_control() => ' ',
            character => character,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use gesto_core::Direction::{Left, Right, Up};
    use gesto_core::{CustomAction, GestureAction, KeyCombination, ShortcutKey, ShortcutModifiers};

    use super::*;

    fn custom(title: &str) -> BoundAction {
        let modifiers = ShortcutModifiers {
            control: true,
            ..ShortcutModifiers::default()
        };
        BoundAction::Custom(CustomAction {
            title: title.to_owned(),
            keys: KeyCombination::new(ShortcutKey::Character('r'), modifiers)
                .expect("the shortcut is valid"),
        })
    }

    #[test]
    fn a_gesture_is_shown_with_its_action_and_the_next_gestures() {
        let content = HudContent::Gesture {
            gesture: Gesture::new([Up, Left]),
            action: Some(BoundAction::BuiltIn(GestureAction::Undo)),
            continuations: vec![GestureBinding {
                gesture: Gesture::new([Up, Left, Right]),
                action: custom("Reload"),
            }],
        };

        assert_eq!(
            hud_text(Language::German, &content),
            HudText {
                title: "↑ ←".to_owned(),
                name: Some("Rückgängig".to_owned()),
                hints: vec!["↑ ← →  Reload".to_owned()],
            }
        );
    }

    #[test]
    fn a_gesture_without_an_action_shows_only_its_arrows() {
        let content = HudContent::Gesture {
            gesture: Gesture::new([Up]),
            action: None,
            continuations: Vec::new(),
        };

        let text = hud_text(Language::English, &content);

        assert_eq!((text.title.as_str(), text.name), ("↑", None));
        assert_eq!(text.hints, Vec::<String>::new());
    }

    #[test]
    fn too_many_directions_are_said_in_both_languages() {
        let title = |language| hud_text(language, &HudContent::TooManyDirections).title;

        assert_eq!(title(Language::German), "Zu viele Richtungen");
        assert_eq!(title(Language::English), "Too many directions");
    }

    #[test]
    fn a_name_from_a_file_stays_on_one_line_and_is_not_endless() {
        let name = |title: &str| {
            let content = HudContent::Gesture {
                gesture: Gesture::new([Up]),
                action: Some(custom(title)),
                continuations: Vec::new(),
            };
            hud_text(Language::English, &content).name
        };

        assert_eq!(name("a\nb\tc\u{2028}d").as_deref(), Some("a b c d"));
        assert_eq!(name(&"ä".repeat(500)), Some("ä".repeat(200)));
    }
}
