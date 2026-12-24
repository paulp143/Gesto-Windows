//! The shared trail cases of the reference: thinning and the arrow head agree with Gesto.

use gesto_core::{Direction, GesturePoint, Heading, StrokeTrail, TrailArrow};
use serde_json::Value;

use crate::support;

const THINNING: &str = "GestoLinux/Tests/Fixtures/trail-thinning.json";
const ARROW: &str = "GestoLinux/Tests/Fixtures/trail-arrow.json";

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

#[test]
fn arrow_heads_have_the_same_shape() {
    for case in cases(ARROW, 9) {
        let name = text(&case["name"]);
        let previous = case["previousHeading"].as_array().map(|_| {
            let GesturePoint { x, y } = point(&case["previousHeading"]);
            Heading { dx: x, dy: y }
        });

        let arrow = TrailArrow::new(
            &points(&case["points"]),
            number(&case["lineWidth"]),
            number(&case["scale"]),
            previous,
        );

        let expected = &case["arrow"];
        let Some(arrow) = arrow else {
            assert!(expected.is_null(), "{name}: no arrow");
            continue;
        };
        assert!(!expected.is_null(), "{name}: unexpected arrow");
        let heading = GesturePoint {
            x: arrow.heading.dx,
            y: arrow.heading.dy,
        };
        for (field, actual) in [
            ("heading", heading),
            ("tip", arrow.tip),
            ("baseLeft", arrow.base_left),
            ("baseRight", arrow.base_right),
        ] {
            let wanted = point(&expected[field]);
            let off = (actual.x - wanted.x).abs().max((actual.y - wanted.y).abs());
            assert!(
                off <= 0.001,
                "{name}: {field} is {actual:?}, not {wanted:?}"
            );
        }
    }
}

#[test]
fn jitter_never_shows_an_arrow() {
    assert!(arrows("jitter").1.iter().all(Option::is_none));
}

#[test]
fn the_final_arrow_follows_the_last_direction() {
    for name in [
        "right",
        "left",
        "up",
        "down",
        "up_left",
        "up_right",
        "down_right",
        "up_down",
        "left_right",
        "right_left",
    ] {
        let (expected, arrows) = arrows(name);
        let arrow = arrows.last().copied().flatten();
        let arrow = arrow.unwrap_or_else(|| panic!("{name}: no arrow at the end"));
        let (dx, dy) = match expected.last() {
            Some(Direction::Right) => (1.0, 0.0),
            Some(Direction::Left) => (-1.0, 0.0),
            Some(Direction::Up) => (0.0, -1.0),
            Some(Direction::Down) => (0.0, 1.0),
            None => panic!("{name}: no expected direction"),
        };

        let cosine = arrow.heading.dx * dx + arrow.heading.dy * dy;
        assert!(cosine > 0.7, "{name}: {:?}", arrow.heading);
    }
}

#[test]
fn the_arrow_does_not_jitter() {
    for name in ["right_pause_right", "right_wobbly"] {
        let headings: Vec<_> = arrows(name).1.iter().flatten().map(|a| a.heading).collect();

        assert!(!headings.is_empty(), "{name} shows no arrow");
        for pair in headings.windows(2) {
            let cosine = pair[0].dx * pair[1].dx + pair[0].dy * pair[1].dy;
            assert!(cosine > 0.866, "{name}");
        }
    }
}

/// The expected directions of a recorded mouse path, and the arrow after each point the trail
/// accepted, built as the overlay does it.
fn arrows(name: &str) -> (Vec<Direction>, Vec<Option<TrailArrow>>) {
    let file = format!("{}/{name}.json", support::MOUSE_PATHS);
    let json: Value = serde_json::from_str(&support::read(&file))
        .unwrap_or_else(|error| panic!("{file} is not JSON: {error}"));
    let list = |key: &str| {
        json[key]
            .as_array()
            .unwrap_or_else(|| panic!("{file}: `{key}` must be an array"))
    };
    let expected = list("expected")
        .iter()
        .map(|value| {
            Direction::from_name(text(value))
                .unwrap_or_else(|| panic!("{file}: unknown direction {value}"))
        })
        .collect();

    let mut trail = StrokeTrail::default();
    let mut heading = None;
    let mut arrows = Vec::new();
    for recorded in list("points") {
        let at = GesturePoint {
            x: number(&recorded["x"]),
            y: number(&recorded["y"]),
        };
        if trail.append(at) {
            let arrow = TrailArrow::new(trail.points(), 4.0, 1.0, heading);
            heading = arrow.map(|arrow| arrow.heading);
            arrows.push(arrow);
        }
    }
    (expected, arrows)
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
