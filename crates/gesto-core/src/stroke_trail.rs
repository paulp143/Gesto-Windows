use crate::GesturePoint;

/// Newest points that thinning never removes, fewer in a small buffer.
const PROTECTED_NEWEST_POINTS: usize = 8;
/// How far a point may lie off the line between its neighbours to be removed, at first.
const INITIAL_TOLERANCE: f64 = 0.25;

/// Bounded, thinned point buffer for drawing a stroke trail, with one instance per stroke.
///
/// Points closer than the minimum distance are dropped. When the buffer is full, the flattest
/// points go first, so turns and reversals of a long stroke survive with bounded memory and
/// amortized constant appends.
#[derive(Clone, Debug)]
pub struct StrokeTrail {
    maximum_points: usize,
    minimum_distance: f64,
    points: Vec<GesturePoint>,
    /// Squared tolerance of the thinning; doubles whenever too few points are flat enough.
    tolerance_squared: f64,
}

impl StrokeTrail {
    /// How many points a trail holds by default.
    pub const DEFAULT_MAXIMUM_POINTS: usize = 2048;
    /// How close to the last stored point a point is dropped by default.
    pub const DEFAULT_MINIMUM_DISTANCE: f64 = 3.0;

    /// An empty trail. `maximum_points` is raised to at least 4 and rounded down to an even
    /// number. A negative `minimum_distance` counts as 0, one that is not finite as the default.
    pub fn new(maximum_points: usize, minimum_distance: f64) -> Self {
        let maximum_points = maximum_points.max(4) & !1;
        Self {
            maximum_points,
            minimum_distance: if minimum_distance.is_finite() {
                minimum_distance.max(0.0)
            } else {
                Self::DEFAULT_MINIMUM_DISTANCE
            },
            points: Vec::with_capacity(maximum_points),
            tolerance_squared: INITIAL_TOLERANCE * INITIAL_TOLERANCE,
        }
    }

    /// Returns `true` if `point` was stored. Points that are not finite are dropped. The first
    /// point is always stored. A full buffer is thinned out before storing.
    pub fn append(&mut self, point: GesturePoint) -> bool {
        if !point.x.is_finite() || !point.y.is_finite() {
            return false;
        }
        if let Some(last) = self.points.last() {
            let dx = point.x - last.x;
            let dy = point.y - last.y;
            if dx * dx + dy * dy < self.minimum_distance * self.minimum_distance {
                return false;
            }
        }
        if self.points.len() == self.maximum_points {
            self.thin_out();
        }
        self.points.push(point);
        true
    }

    /// The stored points in drawing order.
    pub fn points(&self) -> &[GesturePoint] {
        &self.points
    }

    /// Removes at least a quarter of the points, in place: one pass from the start, never two
    /// neighbours. The first and the newest points stay.
    fn thin_out(&mut self) {
        let count = self.points.len();
        let end = count - (count / 4).clamp(1, PROTECTED_NEWEST_POINTS);
        // The tolerance ends at infinity at the latest, where every other point may go.
        while self.removable_count(end) < count / 4 {
            self.tolerance_squared *= 2.0;
        }
        let mut write = 1;
        let mut removed_previous = false;
        for read in 1..count {
            if read < end && !removed_previous && self.is_flat(read) {
                removed_previous = true;
                continue;
            }
            removed_previous = false;
            self.points[write] = self.points[read];
            write += 1;
        }
        self.points.truncate(write);
    }

    fn removable_count(&self, end: usize) -> usize {
        let mut removable = 0;
        let mut removed_previous = false;
        for index in 1..end {
            removed_previous = !removed_previous && self.is_flat(index);
            removable += usize::from(removed_previous);
        }
        removable
    }

    /// Whether the point lies within the tolerance of the segment between its neighbours. The
    /// tip of a reversal is far from that segment, although it is on the same line.
    fn is_flat(&self, index: usize) -> bool {
        let [previous, point, next] = [
            self.points[index - 1],
            self.points[index],
            self.points[index + 1],
        ];
        let dx = next.x - previous.x;
        let dy = next.y - previous.y;
        let length_squared = dx * dx + dy * dy;
        let along = if length_squared > 0.0 {
            ((point.x - previous.x) * dx + (point.y - previous.y) * dy) / length_squared
        } else {
            0.0
        };
        let along = along.clamp(0.0, 1.0);
        let off_x = point.x - previous.x - along * dx;
        let off_y = point.y - previous.y - along * dy;
        let off_squared = off_x * off_x + off_y * off_y;
        // An overflow to NaN counts as flat, so the loop in `thin_out` ends.
        off_squared.is_nan() || off_squared <= self.tolerance_squared
    }
}

impl Default for StrokeTrail {
    fn default() -> Self {
        Self::new(Self::DEFAULT_MAXIMUM_POINTS, Self::DEFAULT_MINIMUM_DISTANCE)
    }
}

#[cfg(test)]
mod tests;
