/// One of the four main directions of a gesture segment.
///
/// Coordinates follow the screen convention: the origin is top-left and `y` grows downward.
/// [`Direction::Up`] therefore means a decreasing `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Toward smaller `y`.
    Up,
    /// Toward larger `y`.
    Down,
    /// Toward smaller `x`.
    Left,
    /// Toward larger `x`.
    Right,
}

impl Direction {
    /// The name of this direction in Gesto's JSON files.
    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// The direction with this JSON name. Names are case-sensitive.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_names_are_stable() {
        let directions = [
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ];
        let names = directions.map(Direction::name);

        assert_eq!(names, ["up", "down", "left", "right"]);
        assert_eq!(names.map(Direction::from_name), directions.map(Some));
    }

    #[test]
    fn unknown_names_are_rejected() {
        assert_eq!(Direction::from_name("Up"), None);
        assert_eq!(Direction::from_name(""), None);
    }
}
