//! Every recorded mouse path of the reference yields the same directions as in Gesto.

use std::path::Path;

use gesto_core::{Direction, GesturePoint, GestureRecognizer, RecognizerConfiguration};
use serde_json::Value;

use crate::support;

struct MousePath {
    expected: Vec<Direction>,
    points: Vec<GesturePoint>,
}

#[test]
fn mouse_paths_yield_the_expected_directions() {
    let files = support::json_files(support::MOUSE_PATHS);
    assert_eq!(files.len(), 20);

    let mut recognizer = GestureRecognizer::new(RecognizerConfiguration::default());
    let mut mismatches = Vec::new();
    for file in files {
        let path = parse_mouse_path(&file);
        for point in path.points {
            recognizer.append(point);
        }
        let gesture = recognizer.finish();
        if gesture.directions() != path.expected {
            mismatches.push(format!(
                "{}: expected {:?}, got {:?}",
                file.display(),
                path.expected,
                gesture.directions()
            ));
        }
    }

    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

/// Reads one file strictly: a missing or mistyped field fails instead of being defaulted.
fn parse_mouse_path(file: &Path) -> MousePath {
    let shown = file.display();
    let json: Value = serde_json::from_str(&support::read(file))
        .unwrap_or_else(|error| panic!("{shown} is not JSON: {error}"));
    let array = |key: &str| {
        json[key]
            .as_array()
            .unwrap_or_else(|| panic!("{shown}: `{key}` must be an array"))
    };

    assert_eq!(
        json["name"].as_str(),
        file.file_stem().and_then(|stem| stem.to_str()),
        "{shown}: `name` must equal the file name"
    );
    let expected = array("expected")
        .iter()
        .map(|value| {
            value
                .as_str()
                .and_then(Direction::from_name)
                .unwrap_or_else(|| panic!("{shown}: unknown direction {value}"))
        })
        .collect();
    let points: Vec<GesturePoint> = array("points")
        .iter()
        .map(|point| {
            let number = |key: &str| {
                point[key]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{shown}: point without a numeric `{key}`"))
            };
            // Recognition ignores the time, but Gesto requires it in every point.
            number("timestamp");
            GesturePoint {
                x: number("x"),
                y: number("y"),
            }
        })
        .collect();
    assert!(points.len() >= 2, "{shown}: fewer than two points");

    MousePath { expected, points }
}
