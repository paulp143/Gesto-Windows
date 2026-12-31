//! The course of the tutorial: which exercise is next and whether a stroke solves it.

use crate::{
    BoundAction, Direction, Gesture, GestureAction, RowState, SettingsView, StrokeOutcome,
};

/// One thing to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum Exercise {
    /// A single direction.
    Direction(Direction),
    /// The gesture that triggers this action.
    Action(GestureAction, Gesture),
}

impl Exercise {
    /// The gesture that solves it.
    pub fn gesture(&self) -> Gesture {
        match self {
            Self::Direction(direction) => Gesture::new([*direction]),
            Self::Action(_, gesture) => gesture.clone(),
        }
    }
}

/// The steps, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TutorialStep {
    /// Practice the basic gestures.
    Gestures,
    /// See what the settings offer.
    Settings,
}

/// What a stroke meant for the exercise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attempt {
    /// The exercise is solved, and the next one is up.
    Solved,
    /// Another gesture. The exercise stays.
    Wrong,
    /// A click without a stroke. The exercise stays.
    NoGesture,
    /// More directions than a gesture can have. The exercise stays.
    TooManyDirections,
    /// The stroke goes on, or no exercise is open.
    Ignored,
}

/// A run through the tutorial.
#[derive(Clone, Debug, PartialEq)]
pub struct Tutorial {
    exercises: Vec<Exercise>,
    solved: usize,
    /// `None` once it is finished or skipped.
    step: Option<TutorialStep>,
}

impl Tutorial {
    /// Starts with the gestures that `view` shows. They stay the same during the whole run. An
    /// action that is switched off or has no global gesture is left out.
    pub fn new(view: &SettingsView) -> Self {
        let directions = [
            Direction::Right,
            Direction::Left,
            Direction::Up,
            Direction::Down,
        ];
        let actions = [GestureAction::Back, GestureAction::Undo]
            .into_iter()
            .filter_map(|action| Some(Exercise::Action(action, gesture_for(view, action)?)));
        Self {
            exercises: directions
                .into_iter()
                .map(Exercise::Direction)
                .chain(actions)
                .collect(),
            solved: 0,
            step: Some(TutorialStep::Gestures),
        }
    }

    /// The current step. `None` once the tutorial is over.
    pub fn step(&self) -> Option<TutorialStep> {
        self.step
    }

    /// All exercises, in order.
    pub fn exercises(&self) -> &[Exercise] {
        &self.exercises
    }

    /// How many of them are solved.
    pub fn solved(&self) -> usize {
        self.solved
    }

    /// The exercise that is open.
    pub fn exercise(&self) -> Option<&Exercise> {
        if self.step != Some(TutorialStep::Gestures) {
            return None;
        }
        self.exercises.get(self.solved)
    }

    /// Judges a stroke. A stroke that was interrupted must not get here, because it looks like one
    /// with too many directions.
    pub fn record(&mut self, stroke: &StrokeOutcome) -> Attempt {
        let Some(exercise) = self.exercise() else {
            return Attempt::Ignored;
        };
        match stroke {
            StrokeOutcome::Pending => Attempt::Ignored,
            StrokeOutcome::Click { .. } => Attempt::NoGesture,
            StrokeOutcome::Discarded => Attempt::TooManyDirections,
            StrokeOutcome::Recognized(gesture) if *gesture == exercise.gesture() => {
                self.solved += 1;
                Attempt::Solved
            }
            StrokeOutcome::Recognized(_) => Attempt::Wrong,
        }
    }

    /// Goes to the next step, or ends the last one. `false` while an exercise is open, and once
    /// the tutorial is over.
    pub fn advance(&mut self) -> bool {
        if self.exercise().is_some() {
            return false;
        }
        let Some(step) = self.step else {
            return false;
        };
        self.step = match step {
            TutorialStep::Gestures => Some(TutorialStep::Settings),
            TutorialStep::Settings => None,
        };
        true
    }

    /// Ends the tutorial in any step.
    pub fn skip(&mut self) {
        self.step = None;
    }
}

/// The first global gesture that works and triggers `action`.
fn gesture_for(view: &SettingsView, action: GestureAction) -> Option<Gesture> {
    view.gestures
        .iter()
        .find(|row| {
            row.state == RowState::Active
                && matches!(&row.action, Some(BoundAction::BuiltIn(found)) if *found == action)
        })
        .map(|row| row.gesture.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{Down, Left, Right, Up};
    use crate::{FileState, Files, GesturePoint, Loader, TriggerButton};

    fn tutorial(settings: &str) -> Tutorial {
        let (loader, _) = Loader::start(Files {
            settings: FileState::Text(settings.to_owned()),
            profiles: Vec::new(),
        });
        Tutorial::new(&loader.view())
    }

    fn drawn(directions: &[Direction]) -> StrokeOutcome {
        StrokeOutcome::Recognized(Gesture::new(directions.iter().copied()))
    }

    fn solve_all(tutorial: &mut Tutorial) {
        while let Some(exercise) = tutorial.exercise() {
            let stroke = StrokeOutcome::Recognized(exercise.gesture());
            assert_eq!(tutorial.record(&stroke), Attempt::Solved);
        }
    }

    #[test]
    fn the_exercises_are_the_directions_and_then_back_and_undo() {
        let tutorial = tutorial("{}");

        assert_eq!(
            tutorial.exercises(),
            [
                Exercise::Direction(Right),
                Exercise::Direction(Left),
                Exercise::Direction(Up),
                Exercise::Direction(Down),
                Exercise::Action(GestureAction::Back, Gesture::new([Left])),
                Exercise::Action(GestureAction::Undo, Gesture::new([Up, Left])),
            ]
        );
        assert_eq!(tutorial.step(), Some(TutorialStep::Gestures));
        assert_eq!(tutorial.solved(), 0);
    }

    #[test]
    fn changed_gestures_are_the_ones_to_practice() {
        let tutorial = tutorial(
            r#"{"globalBindingOverrides": [
                {"gesture": ["left"], "removed": true},
                {"gesture": ["down", "left"], "action": "back"}
            ]}"#,
        );

        assert_eq!(
            tutorial.exercises().get(4),
            Some(&Exercise::Action(
                GestureAction::Back,
                Gesture::new([Down, Left])
            ))
        );
    }

    #[test]
    fn an_action_that_is_off_or_has_no_gesture_has_no_exercise() {
        let off = tutorial(r#"{"disabledActions": ["back"]}"#);
        assert_eq!(off.exercises().len(), 5);
        assert!(matches!(
            off.exercises().last(),
            Some(Exercise::Action(GestureAction::Undo, _))
        ));

        let without = tutorial(
            r#"{"globalBindingOverrides": [{"gesture": ["up", "left"], "removed": true}]}"#,
        );
        assert_eq!(without.exercises().len(), 5);
    }

    #[test]
    fn all_exercises_lead_to_the_settings_and_then_to_the_end() {
        let mut tutorial = tutorial("{}");

        assert!(!tutorial.advance(), "an exercise is open");
        solve_all(&mut tutorial);
        assert_eq!(tutorial.solved(), 6);
        assert_eq!(tutorial.step(), Some(TutorialStep::Gestures));

        assert!(tutorial.advance());
        assert_eq!(tutorial.step(), Some(TutorialStep::Settings));
        assert!(tutorial.advance());
        assert_eq!(tutorial.step(), None);
        assert!(!tutorial.advance());
    }

    #[test]
    fn a_failed_attempt_keeps_the_exercise() {
        let mut tutorial = tutorial("{}");
        let click = StrokeOutcome::Click {
            at: GesturePoint { x: 0.0, y: 0.0 },
            button: TriggerButton::Right,
        };

        for (stroke, attempt) in [
            (drawn(&[Left]), Attempt::Wrong),
            (drawn(&[Right, Down]), Attempt::Wrong),
            (click, Attempt::NoGesture),
            (StrokeOutcome::Discarded, Attempt::TooManyDirections),
            (StrokeOutcome::Pending, Attempt::Ignored),
        ] {
            assert_eq!(tutorial.record(&stroke), attempt);
            assert_eq!(tutorial.exercise(), Some(&Exercise::Direction(Right)));
        }
    }

    #[test]
    fn strokes_count_only_while_an_exercise_is_open() {
        let mut tutorial = tutorial("{}");
        solve_all(&mut tutorial);

        assert_eq!(tutorial.record(&drawn(&[Right])), Attempt::Ignored);
        assert!(tutorial.advance());
        assert_eq!(tutorial.record(&drawn(&[Right])), Attempt::Ignored);
    }

    #[test]
    fn skipping_ends_it_in_every_step() {
        let mut first = tutorial("{}");
        first.skip();
        assert_eq!(first.step(), None);
        assert_eq!(first.exercise(), None);

        let mut second = tutorial("{}");
        solve_all(&mut second);
        assert!(second.advance());
        second.skip();
        assert_eq!(second.step(), None);
    }
}
