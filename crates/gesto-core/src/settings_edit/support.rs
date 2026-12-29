//! Helpers for the tests that change a settings text.

use std::collections::BTreeMap;

use super::{Refusal, SettingsChange, apply};
use crate::{ActionBindings, Direction, FileState, Files, Gesture, Loader};

/// The text after `change`, or the refusal.
pub(super) fn edited(text: &str, change: SettingsChange) -> Result<String, Refusal> {
    apply(text, &BTreeMap::new(), &change)
}

/// The text after a change that must be accepted.
pub(super) fn saved(text: &str, change: SettingsChange) -> String {
    edited(text, change).expect("the change is accepted")
}

/// The global gestures that Gesto runs with after loading `text`.
pub(super) fn global(text: &str) -> ActionBindings {
    let files = Files {
        settings: FileState::Text(text.to_owned()),
        profiles: Vec::new(),
    };
    let (_, loaded) = Loader::start(files);
    loaded
        .configuration
        .engine
        .catalog
        .bindings_for(None)
        .clone()
}

/// The gesture with these directions.
pub(super) fn gesture(directions: &[Direction]) -> Gesture {
    Gesture::new(directions.iter().copied())
}
