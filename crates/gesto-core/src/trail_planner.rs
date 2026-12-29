use crate::{GesturePoint, PixelRect, StrokeTrail, TrailArrow, TrailLook};

/// Room for the anti-aliased edge around the line, at a scale of 1.0.
const EDGE: f64 = 2.0;
/// The surface grows in steps of this many pixels, so that the window is rarely recreated.
const SURFACE_GRID: i64 = 256;

/// Keeps the points of one stroke and says what to paint for new ones.
///
/// Everything it takes and returns is in physical screen pixels. Inside, it works in logical
/// pixels relative to the display, so a stroke looks the same at every scale.
#[derive(Debug)]
pub struct TrailPlanner {
    display: PixelRect,
    scale: f64,
    /// Width of the line at a scale of 1.0.
    line_width: f64,
    /// Size of the arrow head as a share of its standard size, `None` if there is no arrow.
    arrow_scale: Option<f64>,
    trail: StrokeTrail,
    /// The arrow of the last accepted point.
    arrow: Option<TrailArrow>,
    /// Everything that was ever to paint, for the case that the points are thinned out.
    painted: Bounds,
    surface: PixelRect,
    run_points: Vec<GesturePoint>,
    run_ends: Vec<usize>,
}

/// The smallest box around some points, in logical pixels.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Bounds {
    const EMPTY: Self = Self {
        left: f64::INFINITY,
        top: f64::INFINITY,
        right: f64::NEG_INFINITY,
        bottom: f64::NEG_INFINITY,
    };

    fn add(&mut self, point: GesturePoint) {
        self.left = self.left.min(point.x);
        self.top = self.top.min(point.y);
        self.right = self.right.max(point.x);
        self.bottom = self.bottom.max(point.y);
    }

    fn add_arrow(&mut self, arrow: Option<TrailArrow>) {
        if let Some(arrow) = arrow {
            for corner in [arrow.tip, arrow.base_left, arrow.base_right] {
                self.add(corner);
            }
        }
    }

    fn add_bounds(&mut self, other: Self) {
        self.left = self.left.min(other.left);
        self.top = self.top.min(other.top);
        self.right = self.right.max(other.right);
        self.bottom = self.bottom.max(other.bottom);
    }
}

/// What to paint for the new points of a stroke.
#[derive(Debug)]
pub struct TrailFrame<'a> {
    /// The area the window has to cover.
    pub surface: PixelRect,
    /// The part of `surface` to clear and draw anew.
    pub dirty: PixelRect,
    /// Width of the line in pixels.
    pub line_width: f64,
    /// Tip, left and right corner of the arrow head.
    pub arrow: Option<[GesturePoint; 3]>,
    points: &'a [GesturePoint],
    ends: &'a [usize],
}

impl TrailFrame<'_> {
    /// The connected parts of the line that cross `dirty`, in screen pixels.
    pub fn runs(&self) -> impl Iterator<Item = &[GesturePoint]> {
        let mut start = 0;
        self.ends.iter().map(move |&end| {
            let run = &self.points[start..end];
            start = end;
            run
        })
    }
}

impl TrailPlanner {
    /// A planner for the stroke that starts at `start` on the display `display` and looks like
    /// `look`. A scale that is not finite or not positive counts as 1.0.
    pub fn new(display: PixelRect, scale: f64, start: GesturePoint, look: &TrailLook) -> Self {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let mut planner = Self {
            display,
            scale,
            line_width: f64::from(look.width),
            arrow_scale: look.arrow.then(|| f64::from(look.arrow_percent) / 100.0),
            trail: StrokeTrail::default(),
            arrow: None,
            painted: Bounds::EMPTY,
            surface: PixelRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            run_points: Vec::new(),
            run_ends: Vec::new(),
        };
        planner.trail.append(planner.to_logical(start));
        planner
    }

    /// Adds points and returns what to paint, `None` if nothing visible changes.
    pub fn extend(&mut self, points: &[GesturePoint]) -> Option<TrailFrame<'_>> {
        let mut changed = Bounds::EMPTY;
        changed.add_arrow(self.arrow);
        let mut accepted = false;
        let mut thinned = false;
        for &point in points {
            let count = self.trail.points().len();
            let previous = self.trail.points().last().copied();
            let point = self.to_logical(point);
            if !self.trail.append(point) {
                continue;
            }
            accepted = true;
            thinned |= self.trail.points().len() <= count;
            if let Some(previous) = previous {
                changed.add(previous);
            }
            changed.add(point);
            // After every point, so that the heading does not depend on how points are bundled.
            let heading = self.arrow.map(|arrow| arrow.heading);
            self.arrow = self.arrow_scale.and_then(|scale| {
                TrailArrow::new(self.trail.points(), self.line_width, scale, heading)
            });
        }
        if !accepted {
            return None;
        }
        changed.add_arrow(self.arrow);
        // Thinning moves the line anywhere, so everything painted so far is painted again.
        if thinned {
            changed.add_bounds(self.painted);
        }
        self.painted.add_bounds(changed);

        let mut dirty = self.to_pixels(changed).intersection(&self.display);
        if dirty.is_empty() {
            return None;
        }
        if !self.surface.contains(&dirty) {
            self.surface = self.snap_to_grid(self.surface.union(&dirty));
            dirty = self.surface;
        }
        self.collect_runs(dirty);
        Some(TrailFrame {
            surface: self.surface,
            dirty,
            line_width: self.line_width * self.scale,
            arrow: self
                .arrow
                .map(|a| [a.tip, a.base_left, a.base_right].map(|p| self.to_screen(p))),
            points: &self.run_points,
            ends: &self.run_ends,
        })
    }

    /// Room around the line at a scale of 1.0: half its width and the anti-aliased edge.
    fn margin(&self) -> f64 {
        self.line_width / 2.0 + EDGE
    }

    fn to_logical(&self, point: GesturePoint) -> GesturePoint {
        GesturePoint {
            x: (point.x - f64::from(self.display.left)) / self.scale,
            y: (point.y - f64::from(self.display.top)) / self.scale,
        }
    }

    fn to_screen(&self, point: GesturePoint) -> GesturePoint {
        GesturePoint {
            x: f64::from(self.display.left) + point.x * self.scale,
            y: f64::from(self.display.top) + point.y * self.scale,
        }
    }

    /// The pixels touched by a line through `bounds`. Huge values saturate.
    fn to_pixels(&self, bounds: Bounds) -> PixelRect {
        let margin = self.margin();
        let low = self.to_screen(GesturePoint {
            x: bounds.left - margin,
            y: bounds.top - margin,
        });
        let high = self.to_screen(GesturePoint {
            x: bounds.right + margin,
            y: bounds.bottom + margin,
        });
        PixelRect {
            left: low.x.floor() as i32,
            top: low.y.floor() as i32,
            right: high.x.ceil() as i32,
            bottom: high.y.ceil() as i32,
        }
    }

    /// Widens `area` to the grid that starts at the display origin, within the display.
    fn snap_to_grid(&self, area: PixelRect) -> PixelRect {
        let down = |edge: i32, origin: i32| {
            let steps = (i64::from(edge) - i64::from(origin)).div_euclid(SURFACE_GRID);
            saturate(i64::from(origin) + steps * SURFACE_GRID)
        };
        let up = |edge: i32, origin: i32| {
            let steps =
                (i64::from(edge) - i64::from(origin) + SURFACE_GRID - 1).div_euclid(SURFACE_GRID);
            saturate(i64::from(origin) + steps * SURFACE_GRID)
        };
        PixelRect {
            left: down(area.left, self.display.left),
            top: down(area.top, self.display.top),
            right: up(area.right, self.display.left),
            bottom: up(area.bottom, self.display.top),
        }
        .intersection(&self.display)
    }

    /// Fills the run buffers with the connected parts of the line that cross `dirty`.
    fn collect_runs(&mut self, dirty: PixelRect) {
        self.run_points.clear();
        self.run_ends.clear();
        let margin = self.margin() * self.scale;
        let crosses = |a: GesturePoint, b: GesturePoint| {
            a.x.max(b.x) + margin >= f64::from(dirty.left)
                && a.x.min(b.x) - margin <= f64::from(dirty.right)
                && a.y.max(b.y) + margin >= f64::from(dirty.top)
                && a.y.min(b.y) - margin <= f64::from(dirty.bottom)
        };
        let mut running = false;
        for pair in self.trail.points().windows(2) {
            let [a, b] = [self.to_screen(pair[0]), self.to_screen(pair[1])];
            if !crosses(a, b) {
                running = false;
                continue;
            }
            if !running {
                self.run_points.push(a);
                self.run_ends.push(self.run_points.len());
                running = true;
            }
            self.run_points.push(b);
            if let Some(end) = self.run_ends.last_mut() {
                *end = self.run_points.len();
            }
        }
    }
}

fn saturate(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests;
