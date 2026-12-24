use super::*;

fn point(x: f64, y: f64) -> GesturePoint {
    GesturePoint { x, y }
}

fn on_axis(x: f64) -> GesturePoint {
    point(x, 0.0)
}

/// Appends `count` points 3 apart on the x axis, starting at the origin.
fn append_line(trail: &mut StrokeTrail, count: u32) {
    for index in 0..count {
        trail.append(on_axis(f64::from(index) * 3.0));
    }
}

#[test]
fn the_first_point_is_always_stored() {
    let mut trail = StrokeTrail::default();

    assert!(trail.append(on_axis(0.0)));
    assert_eq!(trail.points(), [on_axis(0.0)]);
}

#[test]
fn points_closer_than_the_minimum_distance_are_dropped() {
    let mut trail = StrokeTrail::default();
    trail.append(on_axis(0.0));

    assert!(!trail.append(on_axis(2.9)));
    assert!(trail.append(on_axis(3.0)));
    assert_eq!(trail.points().len(), 2);
}

#[test]
fn non_finite_points_are_dropped() {
    let mut trail = StrokeTrail::default();

    assert!(!trail.append(on_axis(f64::NAN)));
    assert!(!trail.append(point(0.0, f64::INFINITY)));
    assert!(trail.points().is_empty());
}

#[test]
fn a_long_line_stays_bounded_and_in_drawing_order() {
    let mut trail = StrokeTrail::default();
    for index in 0..=10_000 {
        trail.append(on_axis(f64::from(index) * 10.0));
    }

    assert!(trail.points().len() <= StrokeTrail::DEFAULT_MAXIMUM_POINTS);
    assert!(trail.points().len() >= 2);
    assert_eq!(trail.points()[0], on_axis(0.0));
    assert!(trail.points().is_sorted_by(|a, b| a.x < b.x));
}

#[test]
fn a_full_trail_thins_out_and_keeps_the_minimum_distance() {
    let mut trail = StrokeTrail::new(4, 3.0);
    append_line(&mut trail, 4);

    assert!(trail.append(on_axis(12.0)));
    assert_eq!(trail.points(), [0.0, 6.0, 9.0, 12.0].map(on_axis));
    assert!(trail.append(on_axis(15.0)));
}

/// Every second flat point goes, never two neighbours; the newest quarter (at most 8) stays.
#[test]
fn thinning_never_removes_two_neighbours_or_the_newest_points() {
    let mut trail = StrokeTrail::new(16, 3.0);
    append_line(&mut trail, 17);

    let kept = [0, 2, 4, 6, 8, 10, 12, 13, 14, 15, 16];
    assert_eq!(trail.points(), kept.map(|i| on_axis(f64::from(i) * 3.0)));
}

#[test]
fn a_long_zigzag_keeps_its_turning_points() {
    let mut trail = StrokeTrail::default();
    let mut turns = Vec::new();
    // 300 teeth of 10 points each, more than the trail holds.
    for tooth in 0..300 {
        for step in 0..10 {
            let height = if tooth % 2 == 0 { step } else { 10 - step } * 4;
            let next = point(f64::from(tooth * 10 + step), f64::from(height));
            trail.append(next);
            if step == 0 {
                turns.push(next);
            }
        }
    }

    assert!(trail.points().len() <= StrokeTrail::DEFAULT_MAXIMUM_POINTS);
    assert!(turns.iter().all(|turn| trail.points().contains(turn)));
}

#[test]
fn an_exact_reversal_on_one_line_is_kept() {
    let mut trail = StrokeTrail::new(64, 3.0);
    append_line(&mut trail, 41);
    for index in 1..=40 {
        trail.append(on_axis(120.0 - f64::from(index) * 3.0));
    }

    assert!(trail.points().contains(&on_axis(120.0)));
}

#[test]
fn straight_parts_thin_out_before_curves() {
    let mut trail = StrokeTrail::new(64, 3.0);
    for index in 0..40 {
        trail.append(on_axis(f64::from(index) * 3.0 - 120.0));
    }
    let curve: Vec<_> = (0..25)
        .map(|index| {
            let angle = f64::from(index) * 0.31;
            point(10.0 * angle.sin(), 10.0 - 10.0 * angle.cos())
        })
        .collect();
    for &next in &curve {
        trail.append(next);
    }

    assert!(trail.points().len() < 64);
    assert!(curve.iter().all(|next| trail.points().contains(next)));
}

#[test]
fn endless_scribbling_keeps_the_start_and_the_newest_points() {
    let mut trail = StrokeTrail::default();
    let points: Vec<_> = (0..100_000)
        .map(|index| point(f64::from(index % 97) * 7.0, f64::from(index % 89) * 5.0))
        .collect();
    for &next in &points {
        trail.append(next);
    }

    assert!(trail.points().len() <= StrokeTrail::DEFAULT_MAXIMUM_POINTS);
    assert_eq!(trail.points()[0], points[0]);
    assert!(trail.points().ends_with(&points[points.len() - 8..]));
}

#[test]
fn huge_coordinates_do_not_stall_the_thinning() {
    let mut trail = StrokeTrail::new(8, 3.0);
    for index in 0..40 {
        let x = if index % 2 == 0 { 1e300 } else { -1e300 };
        trail.append(point(x, f64::from(index) * 1e300));
    }

    assert!(trail.points().len() <= 8);
}

#[test]
fn the_capacity_is_at_least_four_and_even() {
    for (maximum, expected) in [(0, 4), (1, 4), (4, 4), (7, 6)] {
        let mut trail = StrokeTrail::new(maximum, 3.0);
        let mut largest = 0;
        for index in 0..40 {
            trail.append(on_axis(f64::from(index) * 3.0));
            largest = largest.max(trail.points().len());
        }

        assert_eq!(largest, expected, "{maximum}");
    }
}

#[test]
fn an_invalid_minimum_distance_falls_back_or_clamps() {
    for distance in [f64::NAN, f64::INFINITY] {
        let mut trail = StrokeTrail::new(8, distance);
        trail.append(on_axis(0.0));

        assert!(!trail.append(on_axis(2.9)), "{distance}");
        assert!(trail.append(on_axis(3.0)), "{distance}");
    }
    let mut trail = StrokeTrail::new(8, -1.0);
    trail.append(on_axis(0.0));

    assert!(trail.append(on_axis(0.0)));
}
