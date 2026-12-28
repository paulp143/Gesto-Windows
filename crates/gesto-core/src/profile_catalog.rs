use std::collections::HashMap;

use crate::{ActionBindings, ActionProfile, BoundAction, Gesture, GestureAction};

/// The bindings of every app. Lookups only read, because each profile is laid over the global
/// bindings when the catalog is created.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileCatalog {
    global: ActionBindings,
    /// Global bindings with the profile on top, by lowercase app key.
    by_app: HashMap<String, ActionBindings>,
}

impl ProfileCatalog {
    /// Creates the catalog. Identifiers are compared without regard to case. If an app has more
    /// than one profile, the first one wins. Templates have no effect.
    pub fn new(global: ActionBindings, profiles: impl IntoIterator<Item = ActionProfile>) -> Self {
        let mut by_app = HashMap::new();
        for profile in profiles {
            by_app
                .entry(profile.bundle_identifier.to_lowercase())
                .or_insert_with(|| {
                    global
                        .retaining(|gesture, _| !profile.unbound.contains(gesture))
                        .overlaid(&profile.bindings)
                });
        }
        Self { global, by_app }
    }

    /// The catalog without the bindings of `disabled` built-in actions, in the global bindings and
    /// in every app's bindings alike. A gesture whose action is disabled triggers nothing, and does
    /// not fall back to the global binding.
    pub fn without_actions(self, disabled: &[GestureAction]) -> Self {
        let keep = |_: &Gesture, action: &BoundAction| !matches!(action, BoundAction::BuiltIn(built_in) if disabled.contains(built_in));
        let global = self.global.retaining(keep);
        let by_app = self
            .by_app
            .into_iter()
            .map(|(app, bindings)| (app, bindings.retaining(keep)))
            .collect();
        Self { global, by_app }
    }

    /// The bindings for an app key as returned by [`app_key`](crate::app_key). The global bindings
    /// apply if the app is unknown or has no profile.
    pub fn bindings_for(&self, app: Option<&str>) -> &ActionBindings {
        app.and_then(|app| self.by_app.get(&app.to_lowercase()))
            .unwrap_or(&self.global)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{self, Down, Left, Up};
    use crate::{BoundAction, Gesture, GestureAction};

    #[test]
    fn disabled_actions_are_removed_from_global_and_profile_bindings() {
        let overrides = bindings([(&[Up], GestureAction::Copy)]);
        let catalog = ProfileCatalog::new(
            global().overlaid(&bindings([(&[Down], GestureAction::Copy)])),
            [profile("chrome.exe", overrides)],
        )
        .without_actions(&[GestureAction::Copy]);

        assert_eq!(
            *catalog.bindings_for(None),
            bindings([(&[Left], GestureAction::Back), (&[Up], GestureAction::Undo)])
        );
        assert_eq!(
            *catalog.bindings_for(Some("chrome.exe")),
            bindings([(&[Left], GestureAction::Back)])
        );
    }

    #[test]
    fn a_disabled_action_does_not_fall_back_to_the_global_gesture() {
        let catalog = ProfileCatalog::new(
            global(),
            [profile(
                "chrome.exe",
                bindings([(&[Left], GestureAction::Copy)]),
            )],
        )
        .without_actions(&[GestureAction::Copy]);

        assert_eq!(
            catalog
                .bindings_for(Some("chrome.exe"))
                .get(&Gesture::new([Left])),
            None
        );
    }

    fn bindings<const N: usize>(entries: [(&[Direction], GestureAction); N]) -> ActionBindings {
        ActionBindings::new(entries.map(|(directions, action)| {
            (
                Gesture::new(directions.iter().copied()),
                BoundAction::BuiltIn(action),
            )
        }))
    }

    fn global() -> ActionBindings {
        bindings([(&[Left], GestureAction::Back), (&[Up], GestureAction::Undo)])
    }

    fn profile(app: &str, bindings: ActionBindings) -> ActionProfile {
        ActionProfile {
            bundle_identifier: app.to_owned(),
            bindings,
            templates: ActionBindings::new([]),
            menu: None,
            unbound: Vec::new(),
        }
    }

    #[test]
    fn profile_replaces_and_adds_gestures_and_keeps_the_other_global_ones() {
        let overrides = bindings([
            (&[Up], GestureAction::Copy),
            (&[Down], GestureAction::Paste),
        ]);
        let catalog = ProfileCatalog::new(global(), [profile("chrome.exe", overrides)]);

        assert_eq!(
            *catalog.bindings_for(Some("chrome.exe")),
            bindings([
                (&[Left], GestureAction::Back),
                (&[Up], GestureAction::Copy),
                (&[Down], GestureAction::Paste),
            ])
        );
    }

    #[test]
    fn global_bindings_apply_without_a_matching_profile() {
        let overrides = bindings([(&[Up], GestureAction::Copy)]);
        let catalog = ProfileCatalog::new(global(), [profile("chrome.exe", overrides)]);

        assert_eq!(*catalog.bindings_for(None), global());
        assert_eq!(*catalog.bindings_for(Some("notepad.exe")), global());
    }

    #[test]
    fn case_of_the_app_does_not_matter() {
        let overrides = bindings([(&[Up], GestureAction::Copy)]);
        let expected = global().overlaid(&overrides);
        let catalog = ProfileCatalog::new(global(), [profile("Chrome.exe", overrides)]);

        assert_eq!(*catalog.bindings_for(Some("chrome.exe")), expected);
        assert_eq!(*catalog.bindings_for(Some("CHROME.EXE")), expected);
    }

    #[test]
    fn first_of_two_profiles_for_one_app_wins() {
        let first = bindings([(&[Up], GestureAction::Copy)]);
        let second = bindings([(&[Up], GestureAction::Paste)]);
        let expected = global().overlaid(&first);
        let catalog = ProfileCatalog::new(
            global(),
            [profile("code.exe", first), profile("Code.exe", second)],
        );

        assert_eq!(*catalog.bindings_for(Some("code.exe")), expected);
    }

    #[test]
    fn unbound_gesture_loses_the_global_binding_in_that_app() {
        let mut unbound = profile("chrome.exe", ActionBindings::new([]));
        unbound.unbound = vec![Gesture::new([Left])];
        let catalog = ProfileCatalog::new(global(), [unbound]);

        assert_eq!(
            catalog
                .bindings_for(Some("chrome.exe"))
                .get(&Gesture::new([Left])),
            None
        );
        assert!(
            catalog
                .bindings_for(None)
                .get(&Gesture::new([Left]))
                .is_some()
        );
    }

    #[test]
    fn templates_have_no_effect() {
        let mut with_template = profile("chrome.exe", ActionBindings::new([]));
        with_template.templates = bindings([(&[Up], GestureAction::Copy)]);
        let catalog = ProfileCatalog::new(global(), [with_template]);

        assert_eq!(*catalog.bindings_for(Some("chrome.exe")), global());
    }
}
