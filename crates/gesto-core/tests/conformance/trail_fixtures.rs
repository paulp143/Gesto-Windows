//! The shared trail cases of the reference: thinning yields exactly the points Gesto keeps.

use gesto_core::{GesturePoint, StrokeTrail};
use serde_json::Value;

use crate::support;

const THINNING: &str = "GestoLinux/Tests/Fixtures/trail-thinning.json";

#[test]
fn thinning_keeps_the_same_points() {
    for case in cases(THINNING, 5) {
        let name = text(&case["name"]);
        let capacity = case["capacity"]
            .as_u64()
            .and_then(|capacity| usize::try_from(capacity).ok())
            .unwrap_or_else(|| panic!("{name}: no capacity"));
        let mut trail = StrokeTrail::new(capacity, StrokeTrail::DEFAULT_MINIMUM_DISTANCE);

        for point in points(&case["points"]) {
            trail.append(point);
        }

        assert_eq!(trail.points(), points(&case["kept"]), "{name}");
    }
}

/// The cases of a fixture file, which must hold at least `minimum` of them.
fn cases(file: &str, minimum: usize) -> Vec<Value> {
    let json: Value = serde_json::from_str(&support::read(file))
        .unwrap_or_else(|error| panic!("{file} is not JSON: {error}"));
    let cases = json["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{file}: `cases` must be an array"))
        .clone();
    assert!(cases.len() >= minimum, "{file}: fewer than {minimum} cases");
    cases
}

fn text(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not a text: {value}"))
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("not a number: {value}"))
}

/// Reads a point written as `[x, y]`.
fn point(value: &Value) -> GesturePoint {
    let pair = value.as_array().filter(|pair| pair.len() == 2);
    let pair = pair.unwrap_or_else(|| panic!("not a point: {value}"));
    GesturePoint {
        x: number(&pair[0]),
        y: number(&pair[1]),
    }
}

fn points(value: &Value) -> Vec<GesturePoint> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not a list of points: {value}"))
        .iter()
        .map(point)
        .collect()
}
