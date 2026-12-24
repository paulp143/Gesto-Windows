//! Ported from Gesto's recognizer, classification and configuration tests.

use std::hint::black_box;
use std::time::{Duration, Instant};

use super::*;
use crate::Direction::{Down, Left, Right, Up};

/// Straight polyline through `waypoints` with 10 interpolated points per leg.
fn path(waypoints: &[(f64, f64)]) -> Vec<GesturePoint> {
    const STEPS: u32 = 10;
    let mut points = Vec::new();
    for leg in waypoints.windows(2) {
        let ((ax, ay), (bx, by)) = (leg[0], leg[1]);
        for step in 0..STEPS {
            let t = f64::from(step) / f64::from(STEPS);
            points.push(GesturePoint {
                x: ax + (bx - ax) * t,
                y: ay + (by - ay) * t,
            });
        }
    }
    points.extend(waypoints.last().map(|&(x, y)| GesturePoint { x, y }));
    points
}

/// Horizontal legs of 50 pixels, alternating right and left.
fn zigzag(legs: u32) -> Vec<GesturePoint> {
    let waypoints: Vec<_> = (0..=legs)
        .map(|leg| (f64::from(leg % 2 * 50), 0.0))
        .collect();
    path(&waypoints)
}

fn feed(recognizer: &mut GestureRecognizer, points: &[GesturePoint]) {
    for &point in points {
        recognizer.append(point);
    }
}

fn recognize_with(points: &[GesturePoint], configuration: RecognizerConfiguration) -> Gesture {
    let mut recognizer = GestureRecognizer::new(configuration);
    feed(&mut recognizer, points);
    recognizer.finish()
}

fn recognize(points: &[GesturePoint]) -> Gesture {
    recognize_with(points, RecognizerConfiguration::default())
}

fn gesture<const N: usize>(directions: [Direction; N]) -> Gesture {
    Gesture::new(directions)
}

fn limited_to(maximum_directions: usize) -> RecognizerConfiguration {
    RecognizerConfiguration::new(20.0, 10.0, maximum_directions)
}

#[test]
fn empty_input_and_single_point_give_an_empty_gesture() {
    assert!(recognize(&[]).is_empty());
    assert!(recognize(&[GesturePoint { x: 10.0, y: 10.0 }]).is_empty());
}

#[test]
fn straight_lines() {
    assert_eq!(
        recognize(&path(&[(0.0, 0.0), (100.0, 0.0)])),
        gesture([Right])
    );
    assert_eq!(recognize(&path(&[(0.0, 100.0), (0.0, 0.0)])), gesture([Up]));
}

#[test]
fn jitter_below_the_minimum_length_is_ignored() {
    assert!(recognize(&path(&[(0.0, 0.0), (15.0, 0.0)])).is_empty());
}

#[test]
fn turn_and_reversal() {
    let turn = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)]);
    let reversal = path(&[(0.0, 0.0), (100.0, 0.0), (0.0, 0.0)]);

    assert_eq!(recognize(&turn), gesture([Right, Down]));
    assert_eq!(recognize(&reversal), gesture([Right, Left]));
}

#[test]
fn repeated_direction_is_merged() {
    let points = path(&[(0.0, 0.0), (60.0, 0.0), (60.0, 0.0), (120.0, 0.0)]);

    assert_eq!(recognize(&points).directions(), [Right]);
}

#[test]
fn non_finite_points_are_ignored() {
    let points = [
        (0.0, 0.0),
        (f64::NAN, 5.0),
        (5.0, f64::INFINITY),
        (100.0, 0.0),
    ]
    .map(|(x, y)| GesturePoint { x, y });

    assert_eq!(recognize(&points), gesture([Right]));
}

#[test]
fn non_finite_first_point_does_not_become_the_anchor() {
    let points = [(f64::NAN, 0.0), (0.0, 0.0), (100.0, 0.0)].map(|(x, y)| GesturePoint { x, y });

    assert_eq!(recognize(&points), gesture([Right]));
}

#[test]
fn custom_minimum_length() {
    let points = path(&[(0.0, 0.0), (40.0, 0.0)]);
    let strict = RecognizerConfiguration::new(50.0, 10.0, 8);

    assert!(recognize_with(&points, strict).is_empty());
    assert_eq!(recognize(&points), gesture([Right]));
}

#[test]
fn finish_resets_the_stroke() {
    let mut recognizer = GestureRecognizer::new(RecognizerConfiguration::default());
    feed(&mut recognizer, &path(&[(0.0, 0.0), (100.0, 0.0)]));
    assert_eq!(recognizer.finish(), gesture([Right]));
    assert!(recognizer.anchor.is_none());
    assert!(recognizer.directions.is_empty());

    feed(&mut recognizer, &path(&[(0.0, 100.0), (0.0, 0.0)]));
    assert_eq!(recognizer.finish(), gesture([Up]));
}

#[test]
fn reset_discards_the_stroke() {
    let mut recognizer = GestureRecognizer::new(RecognizerConfiguration::default());
    feed(&mut recognizer, &path(&[(0.0, 0.0), (100.0, 0.0)]));
    recognizer.reset();

    assert!(recognizer.anchor.is_none());
    assert!(recognizer.directions.is_empty());
    assert!(recognizer.finish().is_empty());
}

#[test]
fn first_point_starts_the_stroke() {
    let mut recognizer = GestureRecognizer::new(RecognizerConfiguration::default());
    assert!(recognizer.anchor.is_none());

    recognizer.append(GesturePoint { x: 0.0, y: 0.0 });
    assert!(recognizer.anchor.is_some());
}

#[test]
fn directions_are_merged_while_the_stroke_runs() {
    let mut recognizer = GestureRecognizer::new(RecognizerConfiguration::default());
    feed(
        &mut recognizer,
        &path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)]),
    );

    assert_eq!(recognizer.directions, [Right, Down]);
}

#[test]
fn diagonal_after_horizontal_keeps_horizontal() {
    // The second leg at about 48 degrees lies inside the ambiguity band.
    let points = path(&[(0.0, 0.0), (100.0, 0.0), (190.0, 100.0)]);

    assert_eq!(recognize(&points), gesture([Right]));
}

#[test]
fn diagonal_outside_the_band_switches_direction() {
    // The second leg at about 63 degrees is unambiguously down.
    let points = path(&[(0.0, 0.0), (100.0, 0.0), (150.0, 100.0)]);

    assert_eq!(recognize(&points), gesture([Right, Down]));
}

#[test]
fn minimum_length_boundary_is_inclusive() {
    assert_eq!(
        recognize(&path(&[(0.0, 0.0), (20.0, 0.0)])),
        gesture([Right])
    );
    assert!(recognize(&path(&[(0.0, 0.0), (19.99, 0.0)])).is_empty());
}

#[test]
fn short_hook_mid_stroke_is_ignored() {
    for height in [10.0, 15.0] {
        let points = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, height), (200.0, height)]);

        assert_eq!(recognize(&points), gesture([Right]), "height {height}");
    }
}

#[test]
fn stroke_at_the_direction_limit_is_recognized() {
    let recognized = recognize(&zigzag(8));

    assert_eq!(recognized.directions().len(), 8);
    assert_eq!(recognized.directions().first(), Some(&Right));
}

#[test]
fn stroke_above_the_direction_limit_is_discarded() {
    assert!(recognize(&zigzag(9)).is_empty());
}

#[test]
fn custom_direction_limit() {
    let turn = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)]);

    assert_eq!(recognize_with(&turn, limited_to(2)), gesture([Right, Down]));
    assert!(recognize_with(&zigzag(3), limited_to(2)).is_empty());
}

#[test]
fn overflow_stays_discarded_until_finish() {
    let mut recognizer = GestureRecognizer::new(limited_to(2));
    feed(&mut recognizer, &zigzag(3));
    feed(&mut recognizer, &path(&[(0.0, 0.0), (0.0, 100.0)]));
    assert!(recognizer.finish().is_empty());

    feed(&mut recognizer, &path(&[(0.0, 100.0), (0.0, 0.0)]));
    assert_eq!(recognizer.finish(), gesture([Up]));
}

#[test]
fn overflow_clears_the_directions_until_reset() {
    let mut recognizer = GestureRecognizer::new(limited_to(2));
    feed(&mut recognizer, &zigzag(3));
    assert!(recognizer.overflowed);
    assert!(recognizer.directions.is_empty());

    recognizer.reset();
    assert!(!recognizer.overflowed);
    feed(&mut recognizer, &path(&[(0.0, 0.0), (100.0, 0.0)]));
    assert_eq!(recognizer.finish(), gesture([Right]));
}

#[test]
fn buffer_stays_reserved_across_strokes() {
    let mut recognizer = GestureRecognizer::new(RecognizerConfiguration::default());
    let reserved = recognizer.directions.capacity();
    assert!(reserved >= 8);

    for _ in 0..2 {
        feed(&mut recognizer, &zigzag(8));
        assert_eq!(recognizer.directions.capacity(), reserved);
        assert_eq!(recognizer.finish().directions().len(), 8);
        assert_eq!(recognizer.directions.capacity(), reserved);
    }
}

#[test]
fn huge_direction_limit_reserves_little_and_is_not_capped() {
    let mut recognizer = GestureRecognizer::new(limited_to(usize::MAX));
    assert!(recognizer.directions.capacity() < 1_000);

    feed(&mut recognizer, &zigzag(100));
    assert_eq!(recognizer.finish().directions().len(), 100);
}

fn classify_by_default(dx: f64, dy: f64, previous: Option<Direction>) -> Direction {
    let ratio = RecognizerConfiguration::default().unambiguous_ratio;
    classify(dx, dy, previous, ratio)
}

#[test]
fn axis_aligned_vectors() {
    assert_eq!(classify_by_default(20.0, 0.0, None), Right);
    assert_eq!(classify_by_default(-20.0, 0.0, None), Left);
    assert_eq!(classify_by_default(0.0, -20.0, None), Up);
    assert_eq!(classify_by_default(0.0, 20.0, None), Down);
}

#[test]
fn clear_diagonals() {
    assert_eq!(classify_by_default(20.0, 10.0, None), Right);
    assert_eq!(classify_by_default(10.0, -20.0, None), Up);
}

#[test]
fn ambiguous_without_previous_uses_the_dominant_component() {
    assert_eq!(classify_by_default(20.0, 18.0, None), Right);
    assert_eq!(classify_by_default(18.0, 20.0, None), Down);
}

#[test]
fn ambiguous_tie_goes_horizontal() {
    assert_eq!(classify_by_default(20.0, 20.0, None), Right);
    assert_eq!(classify_by_default(-20.0, -20.0, None), Left);
}

#[test]
fn ambiguous_keeps_a_candidate_previous_direction() {
    assert_eq!(classify_by_default(18.0, 20.0, Some(Right)), Right);
    assert_eq!(classify_by_default(20.0, 18.0, Some(Down)), Down);
}

#[test]
fn ambiguous_ignores_a_previous_direction_that_is_no_candidate() {
    assert_eq!(classify_by_default(20.0, 18.0, Some(Up)), Right);
}

#[test]
fn zero_tolerance_has_no_band() {
    assert_eq!(classify(20.0, 19.0, None, 1.0), Right);
    assert_eq!(classify(19.0, 20.0, None, 1.0), Down);
}

#[test]
fn previous_does_not_override_an_unambiguous_vector() {
    assert_eq!(classify_by_default(0.0, 20.0, Some(Right)), Down);
}

#[test]
fn default_values() {
    let configuration = RecognizerConfiguration::default();
    let expected_ratio = (35.0 * std::f64::consts::PI / 180.0).tan();

    assert_eq!(configuration.minimum_segment_length(), 20.0);
    assert_eq!(configuration.boundary_tolerance(), 10.0);
    assert_eq!(configuration.maximum_directions(), 8);
    assert!((configuration.unambiguous_ratio - expected_ratio).abs() < 1e-12);
    assert_eq!(configuration.minimum_segment_length_squared, 400.0);
    assert_eq!(configuration, RecognizerConfiguration::new(20.0, 10.0, 8));
}

#[test]
fn custom_values_are_kept() {
    let configuration = RecognizerConfiguration::new(50.0, 5.0, 3);

    assert_eq!(configuration.minimum_segment_length(), 50.0);
    assert_eq!(configuration.boundary_tolerance(), 5.0);
    assert_eq!(configuration.maximum_directions(), 3);
    assert_eq!(configuration.minimum_segment_length_squared, 2500.0);
}

#[test]
fn length_is_clamped_to_one() {
    for length in [0.0, -10.0] {
        let configuration = RecognizerConfiguration::new(length, 10.0, 8);

        assert_eq!(configuration.minimum_segment_length(), 1.0);
    }
}

#[test]
fn non_finite_length_falls_back_to_the_default() {
    for length in [f64::NAN, f64::INFINITY] {
        let configuration = RecognizerConfiguration::new(length, 10.0, 8);

        assert_eq!(configuration.minimum_segment_length(), 20.0);
    }
}

#[test]
fn tolerance_is_clamped() {
    let low = RecognizerConfiguration::new(20.0, -5.0, 8);
    let high = RecognizerConfiguration::new(20.0, 60.0, 8);

    assert_eq!(low.boundary_tolerance(), 0.0);
    assert_eq!(high.boundary_tolerance(), 44.0);
}

#[test]
fn non_finite_tolerance_falls_back_to_the_default() {
    let configuration = RecognizerConfiguration::new(20.0, f64::NAN, 8);

    assert_eq!(configuration.boundary_tolerance(), 10.0);
}

#[test]
fn zero_tolerance_gives_a_ratio_of_one() {
    let configuration = RecognizerConfiguration::new(20.0, 0.0, 8);

    assert!((configuration.unambiguous_ratio - 1.0).abs() < 1e-12);
}

// `PartialEq` includes the derived values that recognition computes with, so comparing whole
// configurations checks that they come from the clamped input.

#[test]
fn non_finite_input_gives_the_default_configuration() {
    let default = RecognizerConfiguration::default();

    for value in [f64::NAN, f64::INFINITY] {
        assert_eq!(RecognizerConfiguration::new(value, value, 8), default);
    }
}

#[test]
fn clamped_input_gives_the_configuration_of_the_limit() {
    let new = |length, tolerance| RecognizerConfiguration::new(length, tolerance, 8);

    assert_eq!(new(20.0, 60.0), new(20.0, 44.0));
    assert_eq!(new(20.0, -5.0), new(20.0, 0.0));
    assert_eq!(new(0.0, 10.0), new(1.0, 10.0));
}

#[test]
fn ratio_is_the_tangent_of_the_unambiguous_angle() {
    let configuration = RecognizerConfiguration::new(20.0, 5.0, 8);
    let expected = 40.0_f64.to_radians().tan();

    assert!((configuration.unambiguous_ratio - expected).abs() < 1e-12);
}

/// Gesto's performance budget: a typical stroke of 200 points is recognized in under 1 ms.
#[test]
fn typical_stroke_is_recognized_in_under_a_millisecond() {
    const RECOGNITIONS_PER_RUN: u32 = 100;

    // 100 points to the right, then 100 downward, with a wobble of up to 2 pixels.
    let points: Vec<_> = (0..100)
        .map(|i| (100.0 + f64::from(i) * 2.0, 100.0 + f64::from(i % 3)))
        .chain((0..100).map(|i| (298.0 + f64::from(i % 3), 102.0 + f64::from(i) * 2.0)))
        .map(|(x, y)| GesturePoint { x, y })
        .collect();
    assert_eq!(points.len(), 200);
    let run = || {
        let started = Instant::now();
        for _ in 0..RECOGNITIONS_PER_RUN {
            assert_eq!(recognize(black_box(&points)), gesture([Right, Down]));
        }
        started.elapsed()
    };

    run(); // warm up
    // The fastest run is the one least disturbed by other work on the machine.
    let fastest = (0..10).map(|_| run()).min().unwrap();
    let per_recognition = fastest / RECOGNITIONS_PER_RUN;

    assert!(
        per_recognition < Duration::from_millis(1),
        "{per_recognition:?}"
    );
}

#[test]
fn direction_limit_is_clamped_to_one() {
    assert_eq!(limited_to(0).maximum_directions(), 1);
}
