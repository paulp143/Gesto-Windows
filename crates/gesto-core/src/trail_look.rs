//! How the trail of a stroke looks.

use std::ops::RangeInclusive;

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

#[cfg(test)]
mod tests {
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
}
