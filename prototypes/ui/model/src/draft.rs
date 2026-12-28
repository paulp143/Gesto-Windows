//! The gesture that the editor is working on. A drawn stroke replaces it, the arrow buttons add
//! to it, and "remove last" takes the last direction away.

use gesto_core::{Direction, Gesture, GesturePoint, GestureRecognizer, RecognizerConfiguration};

/// The directions of the gesture being edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    directions: Vec<Direction>,
}

impl Draft {
    /// A draft that starts with the directions of an existing gesture.
    pub fn from_gesture(gesture: &Gesture) -> Self {
        Self {
            directions: gesture.directions().to_vec(),
        }
    }

    /// Replaces the draft with the gesture recognized from a stroke. The points are in any
    /// coordinates, as long as they are in pixels of one field.
    pub fn draw(&mut self, points: &[(f64, f64)]) {
        self.directions = recognize(points).directions().to_vec();
    }

    /// Adds a direction at the end.
    pub fn push(&mut self, direction: Direction) {
        self.directions.push(direction);
    }

    /// Removes the last direction, if there is one.
    pub fn remove_last(&mut self) {
        self.directions.pop();
    }

    /// The gesture as it would be bound. Equal neighbors are merged.
    pub fn gesture(&self) -> Gesture {
        Gesture::new(self.directions.iter().copied())
    }
}

/// The gesture of one stroke, with the default recognizer settings of Gesto.
pub fn recognize(points: &[(f64, f64)]) -> Gesture {
    let mut recognizer = GestureRecognizer::new(RecognizerConfiguration::default());
    for &(x, y) in points {
        recognizer.append(GesturePoint { x, y });
    }
    recognizer.finish()
}

#[cfg(test)]
mod tests {
    use gesto_core::Direction::{Down, Right};

    use super::*;

    #[test]
    fn a_stroke_to_the_right_and_down_is_recognized() {
        let points: Vec<(f64, f64)> = vec![(0.0, 0.0), (60.0, 0.0), (60.0, 60.0)];
        assert_eq!(recognize(&points), Gesture::new([Right, Down]));
    }

    #[test]
    fn a_click_is_an_empty_gesture() {
        assert!(recognize(&[(5.0, 5.0)]).is_empty());
    }

    #[test]
    fn arrow_buttons_extend_and_remove_last_shrinks() {
        let mut draft = Draft::default();
        draft.push(Right);
        draft.push(Down);
        assert_eq!(draft.gesture(), Gesture::new([Right, Down]));
        draft.remove_last();
        assert_eq!(draft.gesture(), Gesture::new([Right]));
        draft.remove_last();
        draft.remove_last();
        assert!(draft.gesture().is_empty());
    }

    #[test]
    fn drawing_replaces_the_draft() {
        let mut draft = Draft::from_gesture(&Gesture::new([Down]));
        draft.draw(&[(0.0, 0.0), (60.0, 0.0)]);
        assert_eq!(draft.gesture(), Gesture::new([Right]));
    }
}
