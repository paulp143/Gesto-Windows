//! What the HUD shows while a gesture is drawn.

use crate::binding_layers::hint_order;
use crate::start_set::works_on_windows;
use crate::{ActionBindings, BoundAction, Gesture, GesturePoint};

/// Most continuations the HUD lists, as in Gesto.
pub(crate) const MAXIMUM_CONTINUATIONS: usize = 3;

/// A gesture and what it triggers.
#[derive(Clone, Debug, PartialEq)]
pub struct GestureBinding {
    /// The gesture.
    pub gesture: Gesture,
    /// What it triggers.
    pub action: BoundAction,
}

/// What the HUD shows.
#[derive(Clone, Debug, PartialEq)]
pub enum HudContent {
    /// The gesture as it was drawn so far.
    Gesture {
        /// The directions so far.
        gesture: Gesture,
        /// What it triggers in the app. `None` if it does nothing.
        action: Option<BoundAction>,
        /// Longer gestures that begin with it.
        continuations: Vec<GestureBinding>,
    },
    /// The stroke has more directions than a gesture can have.
    TooManyDirections,
}

/// A change of the HUD. Every value is complete, so that all but the latest may be skipped.
#[derive(Clone, Debug, PartialEq)]
pub enum HudUpdate {
    /// Shows this until the next update.
    Show {
        /// Where the stroke began. The HUD appears on that screen.
        start: GesturePoint,
        /// What to show.
        content: HudContent,
    },
    /// Shows this for a moment. The stroke is over.
    Linger {
        /// Where the stroke began.
        start: GesturePoint,
        /// What to show.
        content: HudContent,
    },
    /// Removes the HUD at once.
    Hide,
}

/// What the HUD says about `gesture` in an app with these bindings, with at most `limit`
/// continuations.
pub(crate) fn hud_content(bindings: &ActionBindings, gesture: Gesture, limit: usize) -> HudContent {
    let action = bindings
        .get(&gesture)
        .filter(|action| works_on_windows(action))
        .cloned();
    let continuations = continuations(bindings, &gesture, limit);
    HudContent::Gesture {
        gesture,
        action,
        continuations,
    }
}

/// The first `limit` gestures that begin with `prefix`, are longer and do something. Short ones
/// come first, then the order is up, down, left, right.
fn continuations(bindings: &ActionBindings, prefix: &Gesture, limit: usize) -> Vec<GestureBinding> {
    if limit == 0 {
        return Vec::new();
    }
    let prefix = prefix.directions();
    let mut found: Vec<_> = bindings
        .iter()
        .filter(|(gesture, action)| {
            let directions = gesture.directions();
            directions.len() > prefix.len()
                && directions.starts_with(prefix)
                && works_on_windows(action)
        })
        .collect();
    found.sort_by_cached_key(|(gesture, _)| hint_order(gesture));
    found
        .into_iter()
        .take(limit)
        .map(|(gesture, action)| GestureBinding {
            gesture: gesture.clone(),
            action: action.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{self, Down, Left, Right, Up};
    use crate::{
        ActionProfile, GestureAction, ProfileCatalog, SystemFunction, bundled_catalog, start_set,
    };

    fn bindings<const N: usize>(entries: [(&[Direction], GestureAction); N]) -> ActionBindings {
        ActionBindings::new(entries.map(|(directions, action)| {
            (
                Gesture::new(directions.iter().copied()),
                BoundAction::BuiltIn(action),
            )
        }))
    }

    /// The gestures that the HUD suggests after `drawn`.
    fn suggested(bindings: &ActionBindings, drawn: &[Direction]) -> Vec<Gesture> {
        let drawn = Gesture::new(drawn.iter().copied());
        match hud_content(bindings, drawn, MAXIMUM_CONTINUATIONS) {
            HudContent::Gesture { continuations, .. } => {
                continuations.into_iter().map(|next| next.gesture).collect()
            }
            HudContent::TooManyDirections => panic!("a gesture was drawn"),
        }
    }

    fn gestures<const N: usize>(gestures: [&[Direction]; N]) -> Vec<Gesture> {
        gestures
            .into_iter()
            .map(|directions| Gesture::new(directions.iter().copied()))
            .collect()
    }

    #[test]
    fn the_first_three_continuations_come_in_the_fixed_order() {
        let bindings = bindings([
            (&[Up, Right], GestureAction::Redo),
            (&[Up, Down, Up], GestureAction::Back),
            (&[Up, Left], GestureAction::Undo),
            (&[Up, Down], GestureAction::CloseTab),
            (&[Up], GestureAction::Forward),
            (&[Left], GestureAction::Back),
        ]);

        assert_eq!(
            suggested(&bindings, &[Up]),
            gestures([&[Up, Down], &[Up, Left], &[Up, Right]])
        );
        assert_eq!(
            suggested(&bindings, &[Up, Down]),
            gestures([&[Up, Down, Up]])
        );
        assert_eq!(suggested(&bindings, &[Left]), []);
    }

    #[test]
    fn an_unbound_gesture_can_have_continuations() {
        let HudContent::Gesture {
            action,
            continuations,
            ..
        } = hud_content(&start_set(), Gesture::new([Up]), MAXIMUM_CONTINUATIONS)
        else {
            panic!("a gesture was drawn");
        };

        assert_eq!(action, None);
        assert_eq!(continuations.len(), 3);
        let first = GestureBinding {
            gesture: Gesture::new([Up, Down]),
            action: BoundAction::BuiltIn(GestureAction::OpenSettings),
        };
        assert_eq!(continuations[0], first);
    }

    #[test]
    fn continuations_of_the_profile_replace_the_global_ones() {
        let profile = ActionProfile {
            bundle_identifier: "tool.exe".to_owned(),
            bindings: bindings([(&[Up, Left], GestureAction::CloseTab)]),
            templates: ActionBindings::new([]),
            menu: None,
            unbound: Vec::new(),
        };
        let catalog =
            ProfileCatalog::new(bindings([(&[Up, Left], GestureAction::Undo)]), [profile]);

        let HudContent::Gesture { continuations, .. } = hud_content(
            catalog.bindings_for(Some("tool.exe")),
            Gesture::new([Up]),
            MAXIMUM_CONTINUATIONS,
        ) else {
            panic!("a gesture was drawn");
        };

        let expected = GestureBinding {
            gesture: Gesture::new([Up, Left]),
            action: BoundAction::BuiltIn(GestureAction::CloseTab),
        };
        assert_eq!(continuations, [expected]);
    }

    #[test]
    fn switched_off_and_dead_actions_are_not_suggested() {
        let global = ActionBindings::new([
            (
                Gesture::new([Up, Left]),
                BoundAction::BuiltIn(GestureAction::Undo),
            ),
            (
                Gesture::new([Up, Right]),
                BoundAction::BuiltIn(GestureAction::Redo),
            ),
            (
                Gesture::new([Up, Down]),
                BoundAction::System(SystemFunction::VolumeUp),
            ),
            (
                Gesture::new([Up, Down, Up]),
                BoundAction::BuiltIn(GestureAction::QuitApp),
            ),
        ]);
        let catalog = ProfileCatalog::new(global, []).without_actions(&[GestureAction::Undo]);

        assert_eq!(
            suggested(catalog.bindings_for(None), &[Up]),
            gestures([&[Up, Right]])
        );
        // Nor does its name appear.
        let drawn = Gesture::new([Up, Left]);
        let HudContent::Gesture { action, .. } = hud_content(catalog.bindings_for(None), drawn, 0)
        else {
            panic!("a gesture was drawn");
        };
        assert_eq!(action, None);
    }

    #[test]
    fn every_bundled_profile_can_be_asked() {
        let catalog = bundled_catalog();
        for app in ["chrome.exe", "code.exe", "explorer.exe"] {
            for direction in [Up, Down, Left, Right] {
                let found = suggested(catalog.bindings_for(Some(app)), &[direction]);
                assert!(found.len() <= MAXIMUM_CONTINUATIONS);
            }
        }
    }
}
