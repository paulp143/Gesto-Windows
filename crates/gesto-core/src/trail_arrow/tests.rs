use std::f64::consts::PI;

use super::*;
use crate::StrokeTrail;

fn point(x: f64, y: f64) -> GesturePoint {
    GesturePoint { x, y }
}

/// Points from `from` to `to` in steps of 3, including the end point.
fn line(from: (f64, f64), to: (f64, f64)) -> Vec<GesturePoint> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let distance = dx.hypot(dy);
    let mut points: Vec<_> = (0..=(distance / 3.0).floor() as u32)
        .map(|index| {
            let fraction = (f64::from(index) * 3.0 / distance).min(1.0);
            point(from.0 + dx * fraction, from.1 + dy * fraction)
        })
        .collect();
    if points.last() != Some(&point(to.0, to.1)) {
        points.push(point(to.0, to.1));
    }
    points
}

/// Points on a circle around the origin, 3 apart.
fn circle(radius: f64, count: u32) -> Vec<GesturePoint> {
    let step = 2.0 * (1.5 / radius).asin();
    (0..count)
        .map(|index| {
            let angle = f64::from(index) * step;
            point(radius * angle.cos(), radius * angle.sin())
        })
        .collect()
}

fn arrow(points: &[GesturePoint], previous_heading: Option<Heading>) -> Option<TrailArrow> {
    TrailArrow::new(points, 4.0, 1.0, previous_heading)
}

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

const DOWN: Heading = Heading { dx: 0.0, dy: 1.0 };

#[test]
fn there_is_no_arrow_for_fewer_than_two_points() {
    assert_eq!(arrow(&[], Some(DOWN)), None);
    assert_eq!(arrow(&[point(1.0, 1.0)], Some(DOWN)), None);
}

#[test]
fn there_is_no_arrow_for_an_invalid_width_or_scale() {
    let points = line((100.0, 100.0), (200.0, 100.0));
    for invalid in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(TrailArrow::new(&points, invalid, 1.0, None), None);
        assert_eq!(TrailArrow::new(&points, 4.0, invalid, None), None);
    }
}

#[test]
fn the_length_grows_with_the_line_width_and_the_scale() {
    let points = line((0.0, 0.0), (200.0, 0.0));
    for (width, scale, length) in [(4.0, 1.0, 14.0), (2.0, 1.0, 12.0), (12.0, 1.4, 58.8)] {
        let arrow = TrailArrow::new(&points, width, scale, None).expect("there is an arrow");

        assert_close(arrow.tip.x - arrow.base_left.x, length);
    }
}

#[test]
fn the_tip_lies_one_line_width_ahead_of_the_last_point() {
    let points = line((100.0, 100.0), (200.0, 100.0));

    let arrow = arrow(&points, None).expect("there is an arrow");

    assert_eq!(arrow.heading, Heading { dx: 1.0, dy: 0.0 });
    assert_close(arrow.tip.x, 204.0);
    assert_close(arrow.tip.y, 100.0);
    assert_close(arrow.base_left.x, 190.0);
    assert_close(arrow.base_right.x, 190.0);
    assert_close(arrow.base_left.y, 109.1);
    assert_close(arrow.base_right.y, 90.9);
}

#[test]
fn the_direction_is_measured_along_the_line_across_a_long_segment() {
    let points = [point(0.0, 0.0), point(100.0, 0.0), point(100.0, 9.0)];

    let arrow = arrow(&points, None).expect("there is an arrow");

    let distance = 3.0_f64.hypot(9.0);
    assert_close(arrow.heading.dx, 3.0 / distance);
    assert_close(arrow.heading.dy, 9.0 / distance);
}

#[test]
fn without_a_new_direction_the_arrow_keeps_the_old_one() {
    let short = [point(0.0, 0.0), point(3.0, 0.0)];

    assert_eq!(arrow(&short, None), None);
    let kept = arrow(&short, Some(DOWN)).expect("there is an arrow");

    assert_eq!(kept.heading, DOWN);
    assert_eq!(kept.tip, point(3.0, 4.0));
}

/// Thinning keeps the newest points, so the arrow of a full trail does not move when it is
/// thinned out.
#[test]
fn thinning_does_not_turn_the_arrow() {
    let on_circle = |index: u32| {
        let angle = f64::from(index) * 0.1;
        point(40.0 * angle.cos(), 40.0 * angle.sin())
    };
    let mut trail = StrokeTrail::new(64, StrokeTrail::DEFAULT_MINIMUM_DISTANCE);
    for index in 0..64 {
        trail.append(on_circle(index));
    }
    let mut whole = trail.points().to_vec();
    assert_eq!(whole.len(), 64);

    trail.append(on_circle(64));
    whole.push(on_circle(64));

    assert!(trail.points().len() < 64);
    let thinned = arrow(trail.points(), None);
    assert!(thinned.is_some());
    assert_eq!(thinned, arrow(&whole, None));
}

/// A long line, then as many tiny steps as the search goes back: nothing to measure from.
#[test]
fn the_search_back_is_bounded() {
    let mut points = line((0.0, 0.0), (300.0, 0.0));
    points.extend((1..=64).map(|index| point(300.0 + f64::from(index) * 0.1, 0.0)));

    assert_eq!(arrow(&points, None), None);
}

/// Hand jitter at the start shows no arrow. Later a shorter chord is enough to turn it.
#[test]
fn the_first_arrow_needs_a_longer_chord_than_the_following_ones() {
    // 12 along the line, 8.5 straight.
    let bent = [point(0.0, 0.0), point(6.0, 0.0), point(6.0, 6.0)];
    let up = Heading { dx: 0.0, dy: -1.0 };

    assert_eq!(arrow(&bent, None), None);
    let turned = arrow(&bent, Some(up)).expect("there is an arrow");

    assert_ne!(turned.heading, up);
}

/// A circle of 8 across: no point of it is 12 away, the arrow still turns with every step.
#[test]
fn the_arrow_turns_at_every_step_of_a_tiny_circle() {
    let points = circle(4.0, 40);
    let mut heading = Heading { dx: 1.0, dy: 0.0 };
    for count in 5..=points.len() {
        let next = arrow(&points[..count], Some(heading)).expect("there is an arrow");

        let turn = heading.dx * next.heading.dx + heading.dy * next.heading.dy;
        assert!(count == 5 || turn < 0.95, "step {count}");
        heading = next.heading;
    }
}

#[test]
fn the_arrow_lags_at_most_fifty_degrees_on_a_circle_of_radius_eight() {
    let points = circle(8.0, 40);
    for count in 6..=points.len() {
        let next = arrow(&points[..count], None).expect("there is an arrow");

        // Tangent of the circle around the origin, in the direction of travel.
        let tip = points[count - 1];
        let radius = tip.x.hypot(tip.y);
        let cosine = next.heading.dx * (-tip.y / radius) + next.heading.dy * (tip.x / radius);
        assert!(cosine > (50.0 * PI / 180.0).cos(), "step {count}");
    }
}

#[test]
fn an_exact_reversal_keeps_the_arrow_then_flips_it() {
    let mut points = line((0.0, 0.0), (99.0, 0.0));
    let mut heading = Heading { dx: 1.0, dy: 0.0 };
    let directions = [96.0, 93.0, 90.0, 87.0].map(|x| {
        points.push(point(x, 0.0));
        heading = arrow(&points, Some(heading))
            .expect("there is an arrow")
            .heading;
        heading.dx
    });

    assert_eq!(directions, [1.0, 1.0, -1.0, -1.0]);
}

#[test]
fn the_round_end_of_the_line_stays_inside_the_arrow() {
    let points = line((0.0, 0.0), (200.0, 0.0));
    let centre = points[points.len() - 1];
    for width in [1.0, 2.0, 4.0, 8.0, 12.0] {
        for scale in [0.5, 1.0, 2.0] {
            let arrow = TrailArrow::new(&points, width, scale, None).expect("there is an arrow");
            let corners = [arrow.tip, arrow.base_left, arrow.base_right];
            for index in 0..3 {
                let [a, b, other] = [0, 1, 2].map(|offset| corners[(index + offset) % 3]);
                let length = (b.x - a.x).hypot(b.y - a.y);
                let side = |p: GesturePoint| {
                    ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / length
                };
                // Same side as the third corner, at least the radius of the round end away.
                let inwards = side(centre) * side(other).signum();
                assert!(inwards >= width / 2.0, "width {width}, scale {scale}");
            }
        }
    }
}
