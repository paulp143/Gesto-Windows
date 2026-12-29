//! The gesture that the dialog is putting together, drawn or built from directions.

use gesto_core::{Direction, Gesture, GesturePoint, GestureRecognizer, RecognizerConfiguration};

/// A gesture under construction and the last stroke.
#[derive(Debug)]
pub struct GestureDraft {
    gesture: Gesture,
    recognizer: GestureRecognizer,
    stroke: Vec<(f32, f32)>,
}

impl GestureDraft {
    /// Starts with `gesture`. `tolerance` is the shortest movement that counts as a direction, so
    /// that drawing here behaves as everywhere.
    pub fn new(gesture: Gesture, tolerance: u32) -> Self {
        let defaults = RecognizerConfiguration::default();
        let configuration = RecognizerConfiguration::new(
            f64::from(tolerance),
            defaults.boundary_tolerance(),
            defaults.maximum_directions(),
        );
        Self {
            gesture,
            recognizer: GestureRecognizer::new(configuration),
            stroke: Vec::new(),
        }
    }

    /// The gesture so far.
    pub fn gesture(&self) -> &Gesture {
        &self.gesture
    }

    /// The points of the last stroke.
    pub fn stroke(&self) -> &[(f32, f32)] {
        &self.stroke
    }

    /// A stroke starts.
    pub fn begin(&mut self) {
        self.recognizer.reset();
        self.stroke.clear();
    }

    /// The stroke goes on.
    pub fn point(&mut self, x: f32, y: f32) {
        self.stroke.push((x, y));
        self.recognizer.append(GesturePoint {
            x: f64::from(x),
            y: f64::from(y),
        });
    }

    /// The stroke ends. `false` if it gives no gesture, and then the old one stays.
    pub fn finish(&mut self) -> bool {
        let gesture = self.recognizer.finish();
        if gesture.is_empty() {
            return false;
        }
        self.gesture = gesture;
        true
    }

    /// Adds a direction. Nothing happens for the same direction again, or if there is no room.
    pub fn push(&mut self, direction: Direction) {
        self.stroke.clear();
        let directions = self.gesture.directions();
        if directions.len() < RecognizerConfiguration::default().maximum_directions() {
            self.gesture = Gesture::new(directions.iter().copied().chain([direction]));
        }
    }

    /// Removes the last direction.
    pub fn remove_last(&mut self) {
        self.stroke.clear();
        let directions = self.gesture.directions();
        let kept = directions.len().saturating_sub(1);
        self.gesture = Gesture::new(directions.iter().copied().take(kept));
    }
}

#[cfg(test)]
mod tests {
    use gesto_core::Direction::{Down, Left, Right, Up};

    use super::*;

    fn empty() -> GestureDraft {
        GestureDraft::new(Gesture::new([]), 20)
    }

    fn draw(draft: &mut GestureDraft, points: &[(f32, f32)]) -> bool {
        draft.begin();
        for (x, y) in points {
            draft.point(*x, *y);
        }
        draft.finish()
    }

    #[test]
    fn a_stroke_replaces_the_gesture() {
        let mut draft = empty();

        assert!(draw(&mut draft, &[(0.0, 0.0), (60.0, 0.0), (60.0, 60.0)]));

        assert_eq!(draft.gesture().directions(), [Right, Down]);
        assert_eq!(draft.stroke().len(), 3);
    }

    #[test]
    fn a_click_keeps_the_gesture() {
        let mut draft = GestureDraft::new(Gesture::new([Left]), 20);

        assert!(!draw(&mut draft, &[(0.0, 0.0), (3.0, 0.0)]));

        assert_eq!(draft.gesture().directions(), [Left]);
    }

    #[test]
    fn directions_are_added_and_removed() {
        let mut draft = empty();
        for direction in [Up, Up, Left] {
            draft.push(direction);
        }
        assert_eq!(draft.gesture().directions(), [Up, Left]);

        draft.remove_last();
        assert_eq!(draft.gesture().directions(), [Up]);
        draft.remove_last();
        draft.remove_last();
        assert!(draft.gesture().is_empty());
    }

    #[test]
    fn there_is_room_for_eight_directions() {
        let mut draft = empty();
        for _ in 0..6 {
            draft.push(Up);
            draft.push(Down);
        }

        assert_eq!(draft.gesture().directions().len(), 8);
    }
}
