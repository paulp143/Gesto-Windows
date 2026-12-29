use std::collections::BTreeSet;
use std::f64::consts::TAU;

use super::*;

fn point(x: f64, y: f64) -> GesturePoint {
    GesturePoint { x, y }
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
    PixelRect {
        left,
        top,
        right,
        bottom,
    }
}

fn full_hd() -> PixelRect {
    rect(0, 0, 1920, 1080)
}

/// What a test keeps of a frame.
struct Painted {
    surface: PixelRect,
    dirty: PixelRect,
    line_width: f64,
    arrow: Option<[GesturePoint; 3]>,
    runs: Vec<Vec<GesturePoint>>,
}

fn extend(planner: &mut TrailPlanner, points: &[GesturePoint]) -> Option<Painted> {
    planner.extend(points).map(|frame| Painted {
        surface: frame.surface,
        dirty: frame.dirty,
        line_width: frame.line_width,
        arrow: frame.arrow,
        runs: frame.runs().map(<[GesturePoint]>::to_vec).collect(),
    })
}

fn assert_close(actual: GesturePoint, expected: GesturePoint) {
    let off = (actual.x - expected.x).hypot(actual.y - expected.y);
    assert!(off < 1e-6, "{actual:?} != {expected:?}");
}

fn length(a: GesturePoint, b: GesturePoint) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Distance from the tip of an arrow to the middle of its base.
fn arrow_length([tip, left, right]: [GesturePoint; 3]) -> f64 {
    length(
        tip,
        point((left.x + right.x) / 2.0, (left.y + right.y) / 2.0),
    )
}

#[test]
fn the_first_frame_starts_where_the_button_was_pressed() {
    let mut planner = TrailPlanner::new(full_hd(), 1.0, point(100.0, 200.0), &TrailLook::default());

    let frame = extend(&mut planner, &[point(130.0, 200.0)]).expect("there is a frame");

    assert_eq!(frame.runs.len(), 1);
    assert_close(frame.runs[0][0], point(100.0, 200.0));
    assert_close(frame.runs[0][1], point(130.0, 200.0));
    assert!(frame.dirty.contains(&rect(100, 198, 130, 202)));
}

#[test]
fn a_point_closer_than_three_pixels_changes_nothing() {
    let mut planner = TrailPlanner::new(full_hd(), 1.0, point(100.0, 200.0), &TrailLook::default());

    assert!(extend(&mut planner, &[point(102.0, 200.0)]).is_none());
    assert!(extend(&mut planner, &[]).is_none());
}

#[test]
fn the_output_is_in_screen_pixels_of_a_scaled_display_left_of_the_primary_one() {
    let display = rect(-2560, -300, 0, 1140);
    let mut planner = TrailPlanner::new(display, 1.5, point(-2000.0, 100.0), &TrailLook::default());

    let frame = extend(&mut planner, &[point(-1900.0, 100.0)]).expect("there is a frame");

    assert_eq!(frame.line_width, 6.0);
    assert_close(frame.runs[0][0], point(-2000.0, 100.0));
    assert_close(frame.runs[0][1], point(-1900.0, 100.0));
    let arrow = frame.arrow.expect("there is an arrow");
    assert_close(arrow[0], point(-1894.0, 100.0));
    assert!((arrow_length(arrow) - 21.0).abs() < 1e-6);
}

#[test]
fn a_logical_stroke_has_the_same_shape_at_every_scale() {
    let logical = [
        point(100.0, 100.0),
        point(140.0, 100.0),
        point(150.0, 130.0),
        point(150.0, 180.0),
    ];
    let shape = |scale: f64| {
        let scaled = logical.map(|p| point(p.x * scale, p.y * scale));
        let mut planner = TrailPlanner::new(full_hd(), scale, scaled[0], &TrailLook::default());
        let frame = extend(&mut planner, &scaled[1..]).expect("there is a frame");
        let mut shape: Vec<_> = frame.runs.concat();
        shape.extend(frame.arrow.expect("there is an arrow"));
        shape.push(point(frame.line_width, 0.0));
        shape
            .into_iter()
            .map(|p| point(p.x / scale, p.y / scale))
            .collect::<Vec<_>>()
    };

    let base = shape(1.0);
    for scale in [1.5, 2.0] {
        let other = shape(scale);
        assert_eq!(other.len(), base.len());
        for (actual, expected) in other.into_iter().zip(&base) {
            assert_close(actual, *expected);
        }
    }
}

#[test]
fn an_invalid_scale_counts_as_one() {
    for scale in [0.0, -1.5, f64::NAN, f64::INFINITY] {
        let mut planner =
            TrailPlanner::new(full_hd(), scale, point(100.0, 100.0), &TrailLook::default());

        let frame = extend(&mut planner, &[point(200.0, 100.0)]).expect("there is a frame");

        assert_eq!(frame.line_width, 4.0, "{scale}");
    }
}

#[test]
fn a_stroke_ends_at_the_edge_of_its_display_and_goes_on_when_it_returns() {
    // A second display at 150 % starts at x = 1920.
    let mut planner =
        TrailPlanner::new(full_hd(), 1.0, point(1800.0, 500.0), &TrailLook::default());
    let across = extend(&mut planner, &[point(1910.0, 500.0)]).expect("there is a frame");
    assert_eq!(across.dirty.intersection(&full_hd()), across.dirty);

    let leaving = extend(&mut planner, &[point(2400.0, 500.0)]).expect("there is a frame");
    assert_eq!(leaving.dirty.right, 1920);
    assert_eq!(leaving.surface.right, 1920);
    assert!(extend(&mut planner, &[point(2400.0, 600.0)]).is_none());
    assert!(extend(&mut planner, &[point(2400.0, 700.0)]).is_none());

    let back = extend(&mut planner, &[point(1800.0, 700.0)]).expect("there is a frame");

    assert!(back.dirty.right == 1920 && back.dirty.contains(&rect(1800, 700, 1920, 701)));
    // The line comes from the point outside, so it crosses the edge where it really does.
    let run = back.runs.last().expect("there is a run");
    assert_close(run[run.len() - 2], point(2400.0, 700.0));
}

#[test]
fn huge_coordinates_do_not_overflow() {
    let display = rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX);
    let mut planner = TrailPlanner::new(display, 1.0, point(-1e300, -1e300), &TrailLook::default());

    let frame = extend(&mut planner, &[point(1e300, 1e300)]).expect("there is a frame");

    assert!(frame.surface.contains(&frame.dirty));
    assert!(display.contains(&frame.surface));
}

#[test]
fn the_surface_covers_the_dirty_area_and_grows_in_a_grid() {
    let display = rect(-1920, -100, 0, 980);
    let mut planner = TrailPlanner::new(display, 1.0, point(-1800.0, 0.0), &TrailLook::default());
    let mut previous: Option<PixelRect> = None;

    for step in 1..=60 {
        let to = point(-1800.0 + f64::from(step) * 25.0, f64::from(step) * 14.0);
        let frame = extend(&mut planner, &[to]).expect("there is a frame");

        assert!(display.contains(&frame.surface));
        assert!(frame.surface.contains(&frame.dirty));
        let on_grid = |edge: i32, origin: i32, end: i32| (edge - origin) % 256 == 0 || edge == end;
        let surface = frame.surface;
        assert!(on_grid(surface.left, display.left, display.right));
        assert!(on_grid(surface.top, display.top, display.bottom));
        assert!(on_grid(surface.right, display.left, display.right));
        assert!(on_grid(surface.bottom, display.top, display.bottom));
        if previous.is_some_and(|previous| previous != surface) {
            assert!(surface.contains(&previous.expect("checked")));
            assert_eq!(frame.dirty, surface);
        }
        previous = Some(surface);
    }
}

/// The pixels a picture covers: within half the line width of a run, or inside the arrow.
#[derive(Default)]
struct Raster {
    covered: BTreeSet<(i32, i32)>,
}

impl Raster {
    /// Clears `dirty` and draws into it, as the canvas does.
    fn paint(
        &mut self,
        dirty: PixelRect,
        line_width: f64,
        runs: &[Vec<GesturePoint>],
        arrow: Option<[GesturePoint; 3]>,
    ) {
        self.covered.retain(|&(x, y)| {
            x < dirty.left || x >= dirty.right || y < dirty.top || y >= dirty.bottom
        });
        let reach = line_width / 2.0;
        for pair in runs.iter().flat_map(|run| run.windows(2)) {
            let [a, b] = [pair[0], pair[1]];
            self.fill(dirty, &[a, b], reach, |p| distance(p, a, b) <= reach);
        }
        if let Some(corners) = arrow {
            self.fill(dirty, &corners, 0.0, |p| {
                let sides = [0, 1, 2].map(|index| {
                    let (a, b) = (corners[index], corners[(index + 1) % 3]);
                    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
                });
                sides.iter().all(|&side| side >= 0.0) || sides.iter().all(|&side| side <= 0.0)
            });
        }
    }

    /// Sets the pixels of `dirty` around `points`, widened by `reach`, that `hits` accepts.
    fn fill(
        &mut self,
        dirty: PixelRect,
        points: &[GesturePoint],
        reach: f64,
        hits: impl Fn(GesturePoint) -> bool,
    ) {
        let mut around = rect(i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for p in points {
            around.left = around.left.min((p.x - reach).floor() as i32);
            around.top = around.top.min((p.y - reach).floor() as i32);
            around.right = around.right.max((p.x + reach).ceil() as i32);
            around.bottom = around.bottom.max((p.y + reach).ceil() as i32);
        }
        let area = around.intersection(&dirty);
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                if hits(point(f64::from(x) + 0.5, f64::from(y) + 0.5)) {
                    self.covered.insert((x, y));
                }
            }
        }
    }
}

fn distance(p: GesturePoint, a: GesturePoint, b: GesturePoint) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let squared = dx * dx + dy * dy;
    let along = if squared == 0.0 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / squared).clamp(0.0, 1.0)
    };
    length(p, point(a.x + along * dx, a.y + along * dy))
}

/// Everything the planner holds, painted at once.
fn whole(planner: &TrailPlanner) -> Raster {
    let mut raster = Raster::default();
    let line: Vec<_> = planner
        .trail
        .points()
        .iter()
        .map(|&p| planner.to_screen(p))
        .collect();
    let arrow = planner
        .arrow
        .map(|a| [a.tip, a.base_left, a.base_right].map(|p| planner.to_screen(p)));
    raster.paint(
        planner.display,
        planner.line_width * planner.scale,
        &[line],
        arrow,
    );
    raster
}

/// Draws `path` in bundles and compares the picture built from the frames with the one painted at
/// once. Returns the arrow of the last frame.
// Die Signatur `fn check_raster(path: &[GesturePoint], bundle: usize)` und ihre erste Zeile werden zu:
fn check_raster(path: &[GesturePoint], bundle: usize) -> Option<[GesturePoint; 3]> {
    check_raster_with(path, bundle, &TrailLook::default())
}

/// As above, for a trail that looks like `look`.
fn check_raster_with(
    path: &[GesturePoint],
    bundle: usize,
    look: &TrailLook,
) -> Option<[GesturePoint; 3]> {
    let mut planner = TrailPlanner::new(full_hd(), 1.0, path[0], look);
    let mut parts = Raster::default();
    let mut arrow = None;
    for points in path[1..].chunks(bundle) {
        if let Some(frame) = extend(&mut planner, points) {
            parts.paint(frame.dirty, frame.line_width, &frame.runs, frame.arrow);
            arrow = frame.arrow;
        }
    }
    let whole = whole(&planner).covered;
    let missing = whole.difference(&parts.covered).count();
    let left_over = parts.covered.difference(&whole).count();
    assert_eq!((missing, left_over), (0, 0), "bundles of {bundle}");
    arrow
}

/// Checks all bundle sizes and that they end with the same arrow.
fn check_bundles(path: &[GesturePoint]) {
    let single = check_raster(path, 1);
    assert!(single.is_some());
    for bundle in [7, path.len()] {
        assert_eq!(check_raster(path, bundle), single, "bundles of {bundle}");
    }
}

/// A circle that crosses itself and turns back, one point every few pixels.
#[test]
fn a_tangled_stroke_painted_in_parts_is_the_whole_picture() {
    let mut path: Vec<_> = (0..=80)
        .map(|step| {
            let angle = f64::from(step) / 40.0 * TAU;
            point(
                200.0 + 60.0 * angle.cos(),
                200.0 + 60.0 * (angle * 2.0).sin(),
            )
        })
        .collect();
    path.extend((0..=20).map(|step| point(260.0 - f64::from(step) * 6.0, 200.0)));

    check_bundles(&path);
}

#[test]
fn a_reversal_painted_in_parts_is_the_whole_picture() {
    let mut path: Vec<_> = (0..=30)
        .map(|step| point(f64::from(100 + step * 4), 100.0))
        .collect();
    path.extend((0..=30).map(|step| point(f64::from(220 - step * 4), 101.0)));

    check_bundles(&path);
}

/// A circle of 10 pixels across, three turns: the arrow lies across its own line all the time.
#[test]
fn a_tight_circle_painted_in_parts_is_the_whole_picture() {
    let mut path = vec![point(150.0, 200.0)];
    path.extend((0..=40).map(|step| {
        let angle = f64::from(step) * 0.6;
        point(200.0 + 5.0 * angle.cos(), 200.0 + 5.0 * angle.sin())
    }));

    check_bundles(&path);
}

/// The trail keeps a bounded number of points and thins them out; the picture must still match.
#[test]
fn thinning_out_a_very_long_stroke_repaints_it() {
    let path: Vec<_> = (0..2248)
        .map(|step| {
            point(
                f64::from(step % 60 * 4 + 20),
                f64::from(step / 60 * 8 + step % 7 + 20),
            )
        })
        .collect();

    check_bundles(&path);
}

/// Here no point is flat at first, so the thinning visibly moves the line far from the pointer.
#[test]
fn thinning_that_moves_the_line_repaints_what_is_already_drawn() {
    let path: Vec<_> = (0..2248)
        .map(|step| {
            point(
                f64::from(step % 100 * 4 + 20),
                f64::from(step / 100 * 16 + step % 2 * 5 + 20),
            )
        })
        .collect();

    check_bundles(&path);
}

#[test]
fn the_width_of_the_look_is_the_width_of_the_line() {
    for width in [1, 12] {
        let look = TrailLook {
            width,
            ..TrailLook::default()
        };
        let mut planner = TrailPlanner::new(full_hd(), 1.5, point(100.0, 200.0), &look);

        let frame = extend(&mut planner, &[point(200.0, 200.0)]).expect("there is a frame");

        assert_eq!(frame.line_width, f64::from(width) * 1.5);
    }
}

#[test]
fn without_the_arrow_only_the_line_is_painted() {
    let look = TrailLook {
        arrow: false,
        ..TrailLook::default()
    };
    let mut planner = TrailPlanner::new(full_hd(), 1.0, point(100.0, 200.0), &look);

    let frame = extend(&mut planner, &[point(200.0, 200.0)]).expect("there is a frame");

    assert!(frame.arrow.is_none());
}

/// The standard arrow is 14 pixels long: 3.5 times the line width of 4.
#[test]
fn the_arrow_size_scales_the_arrow() {
    for (arrow_percent, expected) in [(50, 7.0), (100, 14.0), (200, 28.0)] {
        let look = TrailLook {
            arrow_percent,
            ..TrailLook::default()
        };
        let mut planner = TrailPlanner::new(full_hd(), 1.0, point(100.0, 200.0), &look);

        let frame = extend(&mut planner, &[point(200.0, 200.0)]).expect("there is a frame");

        let arrow = frame.arrow.expect("there is an arrow");
        assert!((arrow_length(arrow) - expected).abs() < 1e-6);
    }
}

/// A thick line and a large arrow reach further than the standard ones. What is cleared and drawn
/// again must still cover all of it.
#[test]
fn every_look_painted_in_parts_is_the_whole_picture() {
    let path: Vec<_> = (0..=80)
        .map(|step| {
            let angle = f64::from(step) / 40.0 * TAU;
            point(
                300.0 + 60.0 * angle.cos(),
                300.0 + 60.0 * (angle * 2.0).sin(),
            )
        })
        .collect();
    for (width, arrow, arrow_percent) in [(1, true, 50), (12, true, 200), (12, false, 100)] {
        let look = TrailLook {
            width,
            arrow,
            arrow_percent,
            ..TrailLook::default()
        };
        for bundle in [1, 7] {
            let shown = check_raster_with(&path, bundle, &look);
            assert_eq!(shown.is_some(), arrow, "{look:?}");
        }
    }
}
