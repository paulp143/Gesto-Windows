//! How the trail of a stroke looks.

use std::ops::RangeInclusive;

use serde_json::{Map, Value};

use crate::Problem;
use crate::load_report::describe;
use crate::profile::wrong_type;

/// The file that the report names.
const FILE: &str = "settings.json";

/// A color without opacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    /// Red share.
    pub red: u8,
    /// Green share.
    pub green: u8,
    /// Blue share.
    pub blue: u8,
}

/// The color of the trail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailColor {
    /// The accent color of the system.
    Accent,
    /// A color the user chose.
    Custom(Rgb),
}

impl TrailColor {
    /// The color with this name in the settings file: `accent` or `#RRGGBB` in either case.
    pub fn from_name(text: &str) -> Option<Self> {
        if text == "accent" {
            return Some(Self::Accent);
        }
        let digits = text.strip_prefix('#')?;
        // The parser alone would also take a sign.
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
        Some(Self::Custom(Rgb { red, green, blue }))
    }

    /// The name in the settings file, with upper-case digits.
    pub fn name(self) -> String {
        match self {
            Self::Accent => "accent".to_owned(),
            Self::Custom(Rgb { red, green, blue }) => format!("#{red:02X}{green:02X}{blue:02X}"),
        }
    }
}

/// Line and arrow of the trail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailLook {
    /// Width of the line in pixels at a scale of 100 percent, within [`Self::WIDTH`].
    pub width: u32,
    /// The color of line and arrow.
    pub color: TrailColor,
    /// Whether an arrow marks the tip.
    pub arrow: bool,
    /// Size of the arrow in percent, within [`Self::ARROW_PERCENT`].
    pub arrow_percent: u32,
}

impl TrailLook {
    /// The widths a user can choose.
    pub const WIDTH: RangeInclusive<u32> = 1..=12;
    /// The arrow sizes a user can choose, in percent.
    pub const ARROW_PERCENT: RangeInclusive<u32> = 50..=200;
    /// Distance between two arrow sizes on the slider.
    pub const ARROW_STEP: u32 = 10;
}

impl Default for TrailLook {
    fn default() -> Self {
        Self {
            width: 4,
            color: TrailColor::Accent,
            arrow: true,
            arrow_percent: 100,
        }
    }
}

/// Reads `trailStyle` and `trailEffects`. Each missing or `null` field takes its default, and a
/// faulty one is reported and takes it as well. The glow of Gesto is ignored without a report,
/// because Windows does not draw it.
pub(crate) fn decode_trail(
    style: Option<&Value>,
    effects: Option<&Value>,
    problems: &mut Vec<Problem>,
) -> TrailLook {
    let mut look = TrailLook::default();
    if let Some(fields) = object(style, "trailStyle", problems) {
        if let Some(width) = number(fields, "trailStyle", "width", TrailLook::WIDTH, problems) {
            look.width = width;
        }
        if let Some(value) = present(fields, "color") {
            match value.as_str().and_then(TrailColor::from_name) {
                Some(color) => look.color = color,
                None => problems.push(Problem::new(
                    FILE,
                    "trailStyle.color",
                    "color must be accent or #RRGGBB",
                )),
            }
        }
    }
    if let Some(fields) = object(effects, "trailEffects", problems) {
        if let Some(value) = present(fields, "arrow") {
            match value.as_bool() {
                Some(arrow) => look.arrow = arrow,
                None => problems.push(Problem::new(
                    FILE,
                    "trailEffects.arrow",
                    describe(&wrong_type("arrow", "a boolean")),
                )),
            }
        }
        let size = number(
            fields,
            "trailEffects",
            "arrowSize",
            TrailLook::ARROW_PERCENT,
            problems,
        );
        if let Some(size) = size {
            look.arrow_percent = size;
        }
    }
    look
}

/// The fields of an object. `None` if it is missing, `null` or, which is reported, no object.
fn object<'a>(
    value: Option<&'a Value>,
    name: &'static str,
    problems: &mut Vec<Problem>,
) -> Option<&'a Map<String, Value>> {
    let value = value.filter(|value| !value.is_null())?;
    let fields = value.as_object();
    if fields.is_none() {
        let reason = describe(&wrong_type(name, "an object"));
        problems.push(Problem::new(FILE, name, reason));
    }
    fields
}

/// A field that is there and not `null`.
fn present<'a>(fields: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    fields.get(name).filter(|value| !value.is_null())
}

/// A number, rounded and limited to `range`. Anything else that is present is reported.
fn number(
    fields: &Map<String, Value>,
    parent: &str,
    name: &'static str,
    range: RangeInclusive<u32>,
    problems: &mut Vec<Problem>,
) -> Option<u32> {
    let value = present(fields, name)?;
    let Some(number) = value.as_f64() else {
        let reason = describe(&wrong_type(name, "a number"));
        problems.push(Problem::new(FILE, format!("{parent}.{name}"), reason));
        return None;
    };
    let limited = number
        .round()
        .clamp(f64::from(*range.start()), f64::from(*range.end()));
    // The limits are whole numbers of this type, so nothing is cut off.
    Some(limited as u32)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const BLUE: TrailColor = TrailColor::Custom(Rgb {
        red: 0x35,
        green: 0x84,
        blue: 0xE4,
    });

    #[test]
    fn colors_are_read_in_either_case_and_written_in_upper_case() {
        assert_eq!(TrailColor::from_name("#3584E4"), Some(BLUE));
        assert_eq!(TrailColor::from_name("#3584e4"), Some(BLUE));
        assert_eq!(BLUE.name(), "#3584E4");
        assert_eq!(TrailColor::from_name("accent"), Some(TrailColor::Accent));
        assert_eq!(TrailColor::Accent.name(), "accent");
    }

    #[test]
    fn other_texts_are_no_color() {
        for text in [
            "", "#", "3584E4", "#3584E", "#3584E40", "#zzzzzz", "#+12345", "Accent", "#äää",
        ] {
            assert_eq!(TrailColor::from_name(text), None, "{text}");
        }
    }

    #[test]
    fn the_default_lies_within_the_ranges() {
        let look = TrailLook::default();

        assert!(TrailLook::WIDTH.contains(&look.width));
        assert!(TrailLook::ARROW_PERCENT.contains(&look.arrow_percent));
    }

    fn decoded(style: Value, effects: Value) -> (TrailLook, Vec<(String, String)>) {
        let mut problems = Vec::new();
        let look = decode_trail(Some(&style), Some(&effects), &mut problems);
        let problems = problems
            .into_iter()
            .map(|problem| (problem.place, problem.reason))
            .collect();
        (look, problems)
    }

    #[test]
    fn missing_and_null_values_are_the_defaults_without_a_report() {
        let mut problems = Vec::new();
        assert_eq!(
            decode_trail(None, None, &mut problems),
            TrailLook::default()
        );
        assert!(problems.is_empty());

        assert_eq!(
            decoded(Value::Null, Value::Null),
            (TrailLook::default(), vec![])
        );
        assert_eq!(
            decoded(
                json!({"width": null, "color": null}),
                json!({"arrow": null, "arrowSize": null})
            ),
            (TrailLook::default(), vec![])
        );
    }

    #[test]
    fn valid_values_are_taken() {
        let (look, problems) = decoded(
            json!({"width": 7, "color": "#3584e4"}),
            json!({"arrow": false, "arrowSize": 150, "glow": true}),
        );

        assert_eq!(
            look,
            TrailLook {
                width: 7,
                color: TrailColor::Custom(Rgb {
                    red: 0x35,
                    green: 0x84,
                    blue: 0xE4
                }),
                arrow: false,
                arrow_percent: 150,
            }
        );
        assert!(problems.is_empty());
    }

    /// The edge cases of `TrailEffectsTests` and `OverlayPositionTests` in Gesto.
    #[test]
    fn numbers_are_rounded_and_clamped() {
        for (size, expected) in [
            (json!(20), 50),
            (json!(999), 200),
            (json!(123.6), 124),
            (json!(1e300), 200),
            (json!(-1e300), 50),
        ] {
            let (look, problems) = decoded(json!({}), json!({ "arrowSize": size }));
            assert_eq!(look.arrow_percent, expected, "{size}");
            assert!(problems.is_empty(), "{size}");
        }
        for (width, expected) in [(json!(0), 1), (json!(99), 12), (json!(2.5), 3)] {
            let (look, problems) = decoded(json!({ "width": width }), json!({}));
            assert_eq!(look.width, expected, "{width}");
            assert!(problems.is_empty(), "{width}");
        }
    }

    #[test]
    fn a_faulty_field_takes_its_default_and_the_others_stay() {
        let (look, problems) = decoded(
            json!({"width": "wide", "color": "#12"}),
            json!({"arrow": "yes", "arrowSize": 60}),
        );

        assert_eq!(
            look,
            TrailLook {
                arrow_percent: 60,
                ..TrailLook::default()
            }
        );
        let expected = [
            ("trailStyle.width", "width must be a number"),
            ("trailStyle.color", "color must be accent or #RRGGBB"),
            ("trailEffects.arrow", "arrow must be a boolean"),
        ]
        .map(|(place, reason)| (place.to_owned(), reason.to_owned()));
        assert_eq!(problems, expected);
    }

    #[test]
    fn a_value_that_is_no_object_is_reported() {
        let (look, problems) = decoded(json!(5), json!([]));

        assert_eq!(look, TrailLook::default());
        let expected = [
            ("trailStyle", "trailStyle must be an object"),
            ("trailEffects", "trailEffects must be an object"),
        ]
        .map(|(place, reason)| (place.to_owned(), reason.to_owned()));
        assert_eq!(problems, expected);
    }
}
