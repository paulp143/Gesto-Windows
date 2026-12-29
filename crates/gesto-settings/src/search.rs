//! The search field of the gesture list. It finds gestures by direction and by action, with the
//! rules of Gesto for macOS and Linux.

use gesto_core::{Direction, Gesture};

/// A search text, read once per change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GestureQuery {
    text: String,
    /// `None` unless the whole text consists of direction words and arrows.
    directions: Option<Vec<Direction>>,
}

impl GestureQuery {
    /// Reads `text`.
    pub fn new(text: &str) -> Self {
        let text = normalized(text);
        Self {
            directions: directions(&text),
            text,
        }
    }

    /// Whether the text is blank, which matches everything.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Whether the directions occur in a row in `gesture`, or the text in `title`.
    pub fn matches(&self, gesture: &Gesture, title: &str) -> bool {
        if self.is_empty() {
            return true;
        }
        let drawn = self.directions.as_ref().is_some_and(|directions| {
            gesture
                .directions()
                .windows(directions.len())
                .any(|part| part == directions)
        });
        drawn || normalized(title).contains(&self.text)
    }
}

/// Trimmed, in lower case and without accents, so that `zuruck` finds `Zurück`.
fn normalized(text: &str) -> String {
    text.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|character| match character {
            'ä' | 'á' | 'à' | 'â' => 'a',
            'ö' | 'ó' | 'ò' | 'ô' => 'o',
            'ü' | 'ú' | 'ù' | 'û' => 'u',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            other => other,
        })
        .collect()
}

/// The directions of a text that names nothing else. Words are separated by white space, commas
/// and hyphens, an arrow is a word of its own, and `dann` connects.
fn directions(text: &str) -> Option<Vec<Direction>> {
    let mut found = Vec::new();
    let spaced: String = text
        .chars()
        .flat_map(|character| match character {
            ',' | '-' => vec![' '],
            '↑' | '↓' | '←' | '→' => vec![' ', character, ' '],
            other => vec![other],
        })
        .collect();
    for word in spaced.split_whitespace().filter(|word| *word != "dann") {
        found.push(match word {
            "↑" | "hoch" | "oben" | "rauf" | "auf" | "up" => Direction::Up,
            "↓" | "runter" | "unten" | "ab" | "down" => Direction::Down,
            "←" | "links" | "left" => Direction::Left,
            "→" | "rechts" | "right" => Direction::Right,
            _ => return None,
        });
    }
    (!found.is_empty()).then_some(found)
}

#[cfg(test)]
mod tests {
    use gesto_core::Direction::{Down, Left, Right};

    use super::*;

    fn finds(query: &str, title: &str) -> bool {
        GestureQuery::new(query).matches(&Gesture::new([Down, Right, Left]), title)
    }

    #[test]
    fn blank_text_finds_everything() {
        assert!(GestureQuery::new("  ").is_empty());
        assert!(finds("  ", "Anything"));
    }

    #[test]
    fn directions_are_found_in_a_row() {
        for query in [
            "↓→",
            "runter, rechts",
            "Runter dann rechts",
            "down-right",
            "→ ←",
        ] {
            assert!(finds(query, "x"), "{query}");
        }
        for query in ["↓←", "rechts runter", "hoch"] {
            assert!(!finds(query, "x"), "{query}");
        }
    }

    #[test]
    fn titles_are_found_without_case_and_accents() {
        assert!(finds("zuruck", "Zurück"));
        assert!(finds("ZURÜ", "Zurück"));
        assert!(finds("auf", "Tab auf"));
        assert!(!finds("vor", "Zurück"));
    }

    #[test]
    fn more_directions_than_the_gesture_has_find_nothing() {
        assert!(!finds("↓→←↓", "x"));
    }
}
