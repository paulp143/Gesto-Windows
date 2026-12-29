//! The user's own shortcuts and switched-off actions, checked through the loader.

use super::support::{edited, gesture, global, saved};
use super::*;
use crate::Direction::{Down, Left, Up};
use crate::{ShortcutKey, ShortcutModifiers};

const RELOAD: &str = r#"{"userShortcuts": [{"id": "reload", "color": 7, "title": "Reload", "shortcut": {"key": "r", "modifiers": ["control"]}}], "globalBindingOverrides": [{"gesture": ["down"], "userShortcut": "reload"}, {"gesture": ["left"], "userShortcut": "reload"}, {"gesture": ["up"], "action": "undo"}], "appProfiles": [{"bundleIdentifier": "chrome.exe", "bindingOverrides": [{"gesture": ["up"], "userShortcut": "reload"}]}]}"#;

fn control(key: char) -> KeyCombination {
    let modifiers = ShortcutModifiers {
        control: true,
        ..ShortcutModifiers::default()
    };
    KeyCombination::new(ShortcutKey::Character(key), modifiers).expect("a valid shortcut")
}

fn add(title: &str, keys: KeyCombination) -> SettingsChange {
    SettingsChange::AddShortcut {
        title: title.to_owned(),
        keys,
    }
}

fn action_enabled(action: GestureAction, enabled: bool) -> SettingsChange {
    SettingsChange::ActionEnabled { action, enabled }
}

/// The shortcuts of `text` as id, title and keys.
fn shortcuts(text: &str) -> Vec<(String, String, KeyCombination)> {
    settings_of(text)
        .expect("the text is a JSON object")
        .user_shortcuts
        .into_iter()
        .map(|entry| {
            let shortcut = entry.shortcut;
            (shortcut.id, shortcut.title, shortcut.keys)
        })
        .collect()
}

#[test]
fn recorded_shortcut_is_added_with_its_gesture() {
    let down = gesture(&[Down]);
    let text = saved(
        "{}",
        SettingsChange::Bind {
            scope: Scope::Global,
            replaces: None,
            gesture: down.clone(),
            action: NewAction::Recorded {
                title: " Kopieren ".to_owned(),
                keys: control('c'),
            },
        },
    );

    assert_eq!(
        shortcuts(&text),
        [("shortcut-1".to_owned(), "Kopieren".to_owned(), control('c'))]
    );
    assert!(matches!(
        global(&text).get(&down),
        Some(BoundAction::Custom(custom)) if custom.keys == control('c')
    ));
}

#[test]
fn refused_gesture_adds_no_shortcut() {
    let change = SettingsChange::Bind {
        scope: Scope::Global,
        replaces: None,
        gesture: gesture(&[Left]),
        action: NewAction::Recorded {
            title: "Copy".to_owned(),
            keys: control('c'),
        },
    };

    assert!(matches!(
        edited("{}", change),
        Err(Refusal::GestureTaken { .. })
    ));
}

#[test]
fn new_id_avoids_every_id_that_is_mentioned() {
    let text = r#"{"userShortcuts": [{"id": "shortcut-1"}], "globalBindingOverrides": [{"gesture": ["down"], "userShortcut": " shortcut-2 "}]}"#;

    let ids: Vec<String> = shortcuts(&saved(text, add("Copy", control('c'))))
        .into_iter()
        .map(|(id, _, _)| id)
        .collect();

    assert_eq!(ids, ["shortcut-3"]);
}

#[test]
fn titles_are_trimmed_cut_and_checked() {
    let long = format!("  {}", "ä".repeat(50));
    let added = shortcuts(&saved("{}", add(&long, control('c'))));

    assert_eq!(added[0].1, "ä".repeat(40));
    for title in ["", " \t", "a\nb"] {
        assert_eq!(
            edited("{}", add(title, control('c'))),
            Err(Refusal::BlankTitle),
            "{title:?}"
        );
    }
}

#[test]
fn keys_that_windows_cannot_send_are_refused() {
    assert_eq!(
        edited("{}", add("Period", control('.'))),
        Err(Refusal::NotSendable)
    );
    assert_eq!(
        edited(
            RELOAD,
            SettingsChange::ShortcutKeys {
                id: "reload".to_owned(),
                keys: control('.'),
            }
        ),
        Err(Refusal::NotSendable)
    );
}

#[test]
fn renaming_and_new_keys_change_only_their_value() {
    let renamed = saved(
        RELOAD,
        SettingsChange::RenameShortcut {
            id: "reload".to_owned(),
            title: "Neu laden".to_owned(),
        },
    );
    assert_eq!(renamed, RELOAD.replace("\"Reload\"", "\"Neu laden\""));

    let changed = saved(
        RELOAD,
        SettingsChange::ShortcutKeys {
            id: "reload".to_owned(),
            keys: control('x'),
        },
    );
    assert!(changed.contains("\"color\": 7"), "{changed}");
    assert_eq!(
        shortcuts(&changed),
        [("reload".to_owned(), "Reload".to_owned(), control('x'))]
    );
}

#[test]
fn deleting_a_shortcut_deletes_its_uses_and_brings_defaults_back() {
    let text = saved(
        RELOAD,
        SettingsChange::DeleteShortcut {
            id: "reload".to_owned(),
        },
    );

    assert!(!text.contains("reload"), "{text}");
    let global = global(&text);
    assert_eq!(global.get(&gesture(&[Down])), None);
    assert_eq!(
        global.get(&gesture(&[Left])).cloned(),
        Some(BoundAction::BuiltIn(GestureAction::Back))
    );
    assert_eq!(
        global.get(&gesture(&[Up])).cloned(),
        Some(BoundAction::BuiltIn(GestureAction::Undo))
    );
}

#[test]
fn unknown_shortcut_is_refused() {
    let id = || "gone".to_owned();
    for change in [
        SettingsChange::RenameShortcut {
            id: id(),
            title: "Gone".to_owned(),
        },
        SettingsChange::ShortcutKeys {
            id: id(),
            keys: control('c'),
        },
        SettingsChange::DeleteShortcut { id: id() },
    ] {
        assert_eq!(edited(RELOAD, change), Err(Refusal::ShortcutGone));
    }
}

#[test]
fn switched_off_action_keeps_its_gesture() {
    let off = saved("{}", action_enabled(GestureAction::Back, false));

    assert_eq!(off, "{\"disabledActions\": [\"back\"]}");
    assert_eq!(global(&off).get(&gesture(&[Left])), None);

    let on = saved(&off, action_enabled(GestureAction::Back, true));

    assert_eq!(on, "{\"disabledActions\": []}");
    assert_eq!(
        global(&on).get(&gesture(&[Left])).cloned(),
        Some(BoundAction::BuiltIn(GestureAction::Back))
    );
}

#[test]
fn switching_twice_changes_nothing_and_repetitions_all_go() {
    let text = "{\"disabledActions\": [\"back\", 5, \"undo\", \"back\"]}";

    assert_eq!(
        saved(text, action_enabled(GestureAction::Back, false)),
        text
    );
    assert_eq!(
        saved(text, action_enabled(GestureAction::Back, true)),
        "{\"disabledActions\": [5, \"undo\"]}"
    );
}
