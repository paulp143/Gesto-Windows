use crate::{Direction, Gesture, GesturePoint};

const DEFAULT_MINIMUM_SEGMENT_LENGTH: f64 = 20.0;
const DEFAULT_BOUNDARY_TOLERANCE: f64 = 10.0;
/// 45 degrees would make every movement ambiguous.
const MAXIMUM_BOUNDARY_TOLERANCE: f64 = 44.0;
const DEFAULT_MAXIMUM_DIRECTIONS: usize = 8;
/// Bounds the up-front allocation, not the direction limit.
const MAXIMUM_RESERVED_DIRECTIONS: usize = 64;

/// Tunable parameters of [`GestureRecognizer`].
///
/// Directions use four fixed 90 degree sectors centered on the axes. Around each 45 degree sector
/// boundary lies an ambiguity band of plus or minus the boundary tolerance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecognizerConfiguration {
    minimum_segment_length: f64,
    boundary_tolerance: f64,
    maximum_directions: usize,
    /// Squared, so the hot path avoids `sqrt`.
    minimum_segment_length_squared: f64,
    /// `tan(45 - tolerance)`. A vector is unambiguously horizontal when
    /// `|dy| <= |dx| * unambiguous_ratio`, and vertical analogously.
    unambiguous_ratio: f64,
}

impl RecognizerConfiguration {
    /// Creates a configuration. Out-of-range values are clamped: the length to at least 1, the
    /// tolerance in degrees to 0 through 44, the direction limit to at least 1. A non-finite
    /// length or tolerance falls back to its default.
    pub fn new(
        minimum_segment_length: f64,
        boundary_tolerance: f64,
        maximum_directions: usize,
    ) -> Self {
        let length = if minimum_segment_length.is_finite() {
            minimum_segment_length.max(1.0)
        } else {
            DEFAULT_MINIMUM_SEGMENT_LENGTH
        };
        let tolerance = if boundary_tolerance.is_finite() {
            boundary_tolerance.clamp(0.0, MAXIMUM_BOUNDARY_TOLERANCE)
        } else {
            DEFAULT_BOUNDARY_TOLERANCE
        };
        Self {
            minimum_segment_length: length,
            boundary_tolerance: tolerance,
            maximum_directions: maximum_directions.max(1),
            minimum_segment_length_squared: length * length,
            unambiguous_ratio: ((45.0 - tolerance) * std::f64::consts::PI / 180.0).tan(),
        }
    }

    /// Minimum distance from the segment anchor before a movement produces a direction.
    pub fn minimum_segment_length(&self) -> f64 {
        self.minimum_segment_length
    }

    /// Half-width in degrees of the ambiguity band around each 45 degree boundary.
    pub fn boundary_tolerance(&self) -> f64 {
        self.boundary_tolerance
    }

    /// Upper limit of directions per stroke. A stroke with more is discarded.
    pub fn maximum_directions(&self) -> usize {
        self.maximum_directions
    }
}

impl Default for RecognizerConfiguration {
    fn default() -> Self {
        Self::new(
            DEFAULT_MINIMUM_SEGMENT_LENGTH,
            DEFAULT_BOUNDARY_TOLERANCE,
            DEFAULT_MAXIMUM_DIRECTIONS,
        )
    }
}

/// Converts the mouse points of a stroke into a [`Gesture`].
///
/// Call [`append`](Self::append) for every mouse event, then [`finish`](Self::finish) when the
/// stroke ends. The recognizer reads no clock, so recorded paths give reproducible results.
#[derive(Debug)]
pub struct GestureRecognizer {
    configuration: RecognizerConfiguration,
    /// Start point of the current segment, `None` before the first valid point of a stroke.
    anchor: Option<GesturePoint>,
    /// Merged directions of the current stroke.
    directions: Vec<Direction>,
    /// The stroke exceeded the direction limit and is discarded.
    overflowed: bool,
}

impl GestureRecognizer {
    /// Creates a recognizer that is ready for the first stroke.
    pub fn new(configuration: RecognizerConfiguration) -> Self {
        Self {
            configuration,
            anchor: None,
            directions: Vec::with_capacity(
                configuration
                    .maximum_directions
                    .min(MAXIMUM_RESERVED_DIRECTIONS),
            ),
            overflowed: false,
        }
    }

    /// Feeds one mouse point of the current stroke. Points with non-finite coordinates are ignored.
    ///
    /// Does not allocate unless the direction limit is above 64 and the stroke exceeds that.
    pub fn append(&mut self, point: GesturePoint) {
        if self.overflowed || !point.x.is_finite() || !point.y.is_finite() {
            return;
        }
        let Some(anchor) = self.anchor else {
            self.anchor = Some(point);
            return;
        };
        let dx = point.x - anchor.x;
        let dy = point.y - anchor.y;
        if dx * dx + dy * dy < self.configuration.minimum_segment_length_squared {
            return;
        }

        let previous = self.directions.last().copied();
        let direction = classify(dx, dy, previous, self.configuration.unambiguous_ratio);
        if previous != Some(direction) {
            if self.directions.len() >= self.configuration.maximum_directions {
                self.overflowed = true;
                self.directions.clear();
                return;
            }
            self.directions.push(direction);
        }
        self.anchor = Some(point);
    }

    /// The directions so far. Empty after an overflow.
    pub(crate) fn directions(&self) -> &[Direction] {
        &self.directions
    }

    /// Whether the stroke has more directions than the limit.
    pub(crate) fn is_overflowed(&self) -> bool {
        self.overflowed
    }

    /// Ends the stroke, returns the gesture and resets for the next stroke. A trailing movement
    /// shorter than the minimum length is discarded. A stroke with more directions than the limit
    /// yields an empty gesture.
    pub fn finish(&mut self) -> Gesture {
        // Copies instead of moving the buffer out, so the next stroke keeps its capacity. After
        // an overflow the buffer is already empty.
        let gesture = Gesture::from_merged(self.directions.clone());
        self.reset();
        gesture
    }

    /// Discards the current stroke without producing a gesture.
    pub fn reset(&mut self) {
        self.anchor = None;
        self.overflowed = false;
        self.directions.clear();
    }
}

/// Classifies a segment vector in screen coordinates. Near a diagonal the previous direction is
/// kept if it is one of the two candidates, otherwise the dominant component decides and a tie
/// goes horizontal.
fn classify(dx: f64, dy: f64, previous: Option<Direction>, unambiguous_ratio: f64) -> Direction {
    let abs_x = dx.abs();
    let abs_y = dy.abs();
    let horizontal = if dx >= 0.0 {
        Direction::Right
    } else {
        Direction::Left
    };
    let vertical = if dy >= 0.0 {
        Direction::Down
    } else {
        Direction::Up
    };

    if abs_y <= abs_x * unambiguous_ratio {
        return horizontal;
    }
    if abs_x <= abs_y * unambiguous_ratio {
        return vertical;
    }
    match previous {
        Some(previous) if previous == horizontal || previous == vertical => previous,
        _ if abs_x >= abs_y => horizontal,
        _ => vertical,
    }
}

#[cfg(test)]
mod tests;
