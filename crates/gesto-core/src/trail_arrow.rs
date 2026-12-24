use crate::GesturePoint;

/// Path length back from the tip over which the heading is measured. Along the line, not straight,
/// so the arrow keeps turning in circles narrower than this.
const HEADING_ARC: f64 = 12.0;
/// Straight distance over `HEADING_ARC` needed for the first arrow of a stroke, so jitter shows none.
const MINIMUM_FIRST_CHORD: f64 = 9.0;
/// Straight distance needed to turn an arrow that already shows; below it the old heading stays.
const MINIMUM_CHORD: f64 = 5.0;
/// Trail points searched backwards for `HEADING_ARC`. Bounds the work per pointer event.
const MAXIMUM_LOOKBACK: usize = 64;
/// Half the base width as a share of the arrow length.
const HALF_WIDTH_RATIO: f64 = 0.65;

/// Unit vector the arrow of a trail points along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heading {
    /// Horizontal share, positive to the right.
    pub dx: f64,
    /// Vertical share, positive downwards.
    pub dy: f64,
}

/// Arrow head lying on the live tip of the stroke trail, with y pointing downwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailArrow {
    /// Where the arrow points.
    pub heading: Heading,
    /// One line width ahead of the last trail point.
    pub tip: GesturePoint,
    /// One corner of the base.
    pub base_left: GesturePoint,
    /// The other corner of the base.
    pub base_right: GesturePoint,
}

impl TrailArrow {
    /// The arrow for the last of `points`. `previous_heading` is the heading of the arrow before
    /// in the same stroke, `None` at the start of one.
    ///
    /// `None` for fewer than two points, a line width or scale that is not finite or not positive,
    /// or without a new and a previous heading.
    pub fn new(
        points: &[GesturePoint],
        line_width: f64,
        scale: f64,
        previous_heading: Option<Heading>,
    ) -> Option<Self> {
        let positive = |value: f64| value.is_finite() && value > 0.0;
        if points.len() < 2 || !positive(line_width) || !positive(scale) {
            return None;
        }
        let minimum_chord = match previous_heading {
            Some(_) => MINIMUM_CHORD,
            None => MINIMUM_FIRST_CHORD,
        };
        let heading = heading_of(points, minimum_chord).or(previous_heading)?;
        let last = points[points.len() - 1];
        let length = (3.5 * line_width).max(12.0) * scale;
        let half_width = length * HALF_WIDTH_RATIO;
        let Heading { dx, dy } = heading;
        let tip = GesturePoint {
            x: last.x + dx * line_width,
            y: last.y + dy * line_width,
        };
        let base = GesturePoint {
            x: tip.x - dx * length,
            y: tip.y - dy * length,
        };
        // The normal of the heading is (-dy, dx).
        Some(Self {
            heading,
            tip,
            base_left: GesturePoint {
                x: base.x - dy * half_width,
                y: base.y + dx * half_width,
            },
            base_right: GesturePoint {
                x: base.x + dy * half_width,
                y: base.y - dx * half_width,
            },
        })
    }
}

/// Direction from the point `HEADING_ARC` back along the line, interpolated, to the last point.
fn heading_of(points: &[GesturePoint], minimum_chord: f64) -> Option<Heading> {
    let tip = *points.last()?;
    let mut travelled = 0.0;
    for pair in points.windows(2).rev().take(MAXIMUM_LOOKBACK) {
        let [far, near] = [pair[0], pair[1]];
        let (dx, dy) = (far.x - near.x, far.y - near.y);
        let segment = (dx * dx + dy * dy).sqrt();
        if travelled + segment >= HEADING_ARC {
            let fraction = if segment > 0.0 {
                (HEADING_ARC - travelled) / segment
            } else {
                0.0
            };
            let chord_x = tip.x - (near.x + dx * fraction);
            let chord_y = tip.y - (near.y + dy * fraction);
            let chord = (chord_x * chord_x + chord_y * chord_y).sqrt();
            return (chord >= minimum_chord).then(|| Heading {
                dx: chord_x / chord,
                dy: chord_y / chord,
            });
        }
        travelled += segment;
    }
    None
}

#[cfg(test)]
mod tests;
