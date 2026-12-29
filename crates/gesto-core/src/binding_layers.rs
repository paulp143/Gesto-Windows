//! Lays the changes of the settings over the bindings that Gesto ships with. The background
//! process and the settings window both use it, so they cannot disagree.

use std::collections::BTreeMap;

use crate::bundled::bundled_profiles;
use crate::settings::{Change, GestureEntry};
use crate::{
    ActionBindings, ActionChoice, ActionProfile, BoundAction, CustomAction, Direction, Gesture,
};

/// What one gesture does after the changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layered {
    pub(crate) gesture: Gesture,
    /// `None` if the gesture is taken but does nothing.
    pub(crate) effect: Option<BoundAction>,
    /// What the entry asks for, even if Windows cannot carry it out. `None` if that is unknown.
    pub(crate) shown: Option<BoundAction>,
    /// How the settings name the action.
    pub(crate) choice: Option<ActionChoice>,
}

/// The bindings of `base` with `changes` on top, sorted by [`hint_order`]. `offers` is the profile
/// whose shortcuts the changes may name, `None` for the global gestures.
pub(crate) fn layered(
    base: &ActionBindings,
    offers: Option<&ActionProfile>,
    changes: &[GestureEntry],
) -> Vec<Layered> {
    let mut rows: Vec<Layered> = base
        .iter()
        .map(|(gesture, action)| Layered {
            gesture: gesture.clone(),
            effect: Some(action.clone()),
            shown: Some(action.clone()),
            choice: shipped_choice(action),
        })
        .collect();
    for entry in changes {
        rows.retain(|row| row.gesture != entry.gesture);
        let (effect, shown) = match &entry.change {
            Change::Remove => continue,
            Change::Bind(action) => (Some(action.clone()), entry.shown.clone()),
            Change::ProfileShortcut(title) => {
                let action = offers.and_then(|profile| shortcut_titled(profile, title));
                (action.clone(), action)
            }
            Change::Unsupported(_) => (None, entry.shown.clone()),
        };
        rows.push(Layered {
            gesture: entry.gesture.clone(),
            effect,
            shown,
            choice: entry.choice.clone(),
        });
    }
    rows.sort_by_cached_key(|row| hint_order(&row.gesture));
    rows
}

/// How the settings would name an action that a profile or the start set binds.
fn shipped_choice(action: &BoundAction) -> Option<ActionChoice> {
    match action {
        BoundAction::BuiltIn(action) => Some(ActionChoice::BuiltIn(*action)),
        BoundAction::Custom(custom) => Some(ActionChoice::ProfileShortcut(custom.title.clone())),
        BoundAction::System(_) | BoundAction::ActivateApp(_) => None,
    }
}

/// The shortcuts a profile offers. Active bindings come before templates, then
/// [`hint_order`] decides.
pub(crate) fn offered(profile: &ActionProfile) -> Vec<CustomAction> {
    let mut found = Vec::new();
    for (group, bindings) in [(0_u8, &profile.bindings), (1_u8, &profile.templates)] {
        for (gesture, action) in bindings.iter() {
            if let BoundAction::Custom(custom) = action {
                found.push(((group, hint_order(gesture)), custom.clone()));
            }
        }
    }
    found.sort_by(|left, right| left.0.cmp(&right.0));
    found.into_iter().map(|(_, custom)| custom).collect()
}

/// The first shortcut with `title` that a profile offers.
pub(crate) fn shortcut_titled(profile: &ActionProfile, title: &str) -> Option<BoundAction> {
    offered(profile)
        .into_iter()
        .find(|custom| custom.title == title)
        .map(BoundAction::Custom)
}

/// Shorter gestures come first, then the directions in the order up, down, left, right.
pub(crate) fn hint_order(gesture: &Gesture) -> (usize, Vec<u8>) {
    let ranks: Vec<u8> = gesture
        .directions()
        .iter()
        .map(|direction| match direction {
            Direction::Up => 0,
            Direction::Down => 1,
            Direction::Left => 2,
            Direction::Right => 3,
        })
        .collect();
    (ranks.len(), ranks)
}

/// The profile file of an app: the user's first by file name, else the bundled one.
pub(crate) fn file_profile(
    app: &str,
    user: &BTreeMap<String, ActionProfile>,
) -> Option<ActionProfile> {
    let key = app.to_lowercase();
    let same_app = |profile: &ActionProfile| profile.bundle_identifier.to_lowercase() == key;
    user.values()
        .find(|profile| same_app(profile))
        .cloned()
        .or_else(|| bundled_profiles().find(|profile| same_app(profile)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{Down, Left, Right, Up};
    use crate::settings::decode_settings;
    use crate::{GestureAction, start_set};

    fn changes(entries: &str) -> Vec<GestureEntry> {
        decode_settings(&format!(r#"{{"globalBindingOverrides": {entries}}}"#))
            .expect("an object")
            .0
            .changes
    }

    fn chrome() -> ActionProfile {
        file_profile("Chrome.exe", &BTreeMap::new()).expect("Chrome has a bundled profile")
    }

    #[test]
    fn start_set_is_listed_in_hint_order() {
        let gestures: Vec<Gesture> = layered(&start_set(), None, &[])
            .into_iter()
            .map(|row| row.gesture)
            .collect();

        assert_eq!(
            gestures,
            [
                Gesture::new([Left]),
                Gesture::new([Right]),
                Gesture::new([Up, Down]),
                Gesture::new([Up, Left]),
                Gesture::new([Up, Right]),
                Gesture::new([Down, Right]),
                Gesture::new([Left, Right]),
                Gesture::new([Right, Left]),
                Gesture::new([Right, Down, Left, Up]),
            ]
        );
    }

    #[test]
    fn change_replaces_adds_and_removes() {
        let rows = layered(
            &start_set(),
            None,
            &changes(
                r#"[
                    {"gesture": ["left"], "action": "undo"},
                    {"gesture": ["down"], "action": "redo"},
                    {"gesture": ["right"], "removed": true}
                ]"#,
            ),
        );
        let effect = |gesture: Gesture| {
            rows.iter()
                .find(|row| row.gesture == gesture)
                .and_then(|row| row.effect.clone())
        };

        assert_eq!(
            effect(Gesture::new([Left])),
            Some(BoundAction::BuiltIn(GestureAction::Undo))
        );
        assert_eq!(
            effect(Gesture::new([Down])),
            Some(BoundAction::BuiltIn(GestureAction::Redo))
        );
        assert!(!rows.iter().any(|row| row.gesture == Gesture::new([Right])));
        assert_eq!(rows.len(), 9);
    }

    #[test]
    fn entry_without_effect_stays_visible() {
        let rows = layered(
            &start_set(),
            None,
            &changes(r#"[{"gesture": ["left"], "userShortcut": "gone"}]"#),
        );

        assert_eq!(
            rows[0],
            Layered {
                gesture: Gesture::new([Left]),
                effect: None,
                shown: None,
                choice: Some(ActionChoice::UserShortcut("gone".to_owned())),
            }
        );
    }

    #[test]
    fn profile_offers_active_shortcuts_before_templates() {
        let titles: Vec<String> = offered(&chrome())
            .into_iter()
            .map(|custom| custom.title)
            .collect();

        assert_eq!(
            titles,
            [
                "Previous Tab",
                "Next Tab",
                "Reload",
                "New Tab",
                "Stop Loading"
            ]
        );
        assert!(shortcut_titled(&chrome(), "Stop Loading").is_some());
        assert!(shortcut_titled(&chrome(), "reload").is_none());
    }
}
