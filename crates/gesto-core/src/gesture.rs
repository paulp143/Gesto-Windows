use crate::Direction;

/// A single sampled mouse position of a stroke, in screen coordinates with `y` growing downward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GesturePoint {
    /// Horizontal position.
    pub x: f64,
    /// Vertical position.
    pub y: f64,
}

/// An ordered sequence of directions without consecutive duplicates.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Gesture {
    directions: Vec<Direction>,
}

impl Gesture {
    /// Creates a gesture and merges consecutive equal directions.
    pub fn new(directions: impl IntoIterator<Item = Direction>) -> Self {
        let mut directions: Vec<Direction> = directions.into_iter().collect();
        directions.dedup();
        Self { directions }
    }

    /// Takes directions that the caller has already merged.
    pub(crate) fn from_merged(directions: Vec<Direction>) -> Self {
        Self { directions }
    }

    /// The directions in drawing order. Two neighbors are never equal.
    pub fn directions(&self) -> &[Direction] {
        &self.directions
    }

    /// `true` for the gesture without any direction, such as a click or jitter.
    pub fn is_empty(&self) -> bool {
        self.directions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::Gesture;
    use crate::Direction::{Down, Left, Right, Up};

    #[test]
    fn consecutive_duplicates_are_merged() {
        assert_eq!(
            Gesture::new([Right, Right, Down, Down, Down]).directions(),
            [Right, Down]
        );
    }

    #[test]
    fn non_adjacent_repeats_are_kept() {
        assert_eq!(Gesture::new([Up, Down, Up]).directions(), [Up, Down, Up]);
    }

    #[test]
    fn merged_duplicates_are_equal_for_lookup() {
        assert_eq!(Gesture::new([Right, Right]), Gesture::new([Right]));
        let gestures = HashSet::from([Gesture::new([Left, Left]), Gesture::new([Left])]);
        assert_eq!(gestures.len(), 1);
    }

    #[test]
    fn gesture_without_directions_is_empty() {
        assert!(Gesture::new([]).is_empty());
        assert!(!Gesture::new([Up]).is_empty());
    }
}
