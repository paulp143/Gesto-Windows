//! What the HUD shows while a gesture is drawn.

use crate::start_set::works_on_windows;
use crate::{ActionBindings, BoundAction, Gesture, GesturePoint};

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

/// What the HUD says about `gesture` in an app with these bindings.
pub(crate) fn hud_content(bindings: &ActionBindings, gesture: Gesture) -> HudContent {
    let action = bindings
        .get(&gesture)
        .filter(|action| works_on_windows(action))
        .cloned();
    HudContent::Gesture {
        gesture,
        action,
        continuations: Vec::new(),
    }
}
