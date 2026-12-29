use crate::{
    Direction, Gesture, GesturePoint, GestureRecognizer, RecognizerConfiguration, TriggerButton,
    TriggerModifiers,
};

/// One event of the stroke button or the pointer, in physical screen coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerEvent {
    /// The button was pressed.
    Down {
        /// Pointer position.
        at: GesturePoint,
        /// Display scale at this position, 1.0 for 100 %. It applies to the whole stroke. A value
        /// that is not finite or not positive counts as 1.0.
        scale: f64,
        /// The button that was pressed. A click is repeated with it.
        button: TriggerButton,
        /// The modifier keys that were held with the button.
        modifiers: TriggerModifiers,
    },
    /// The pointer moved.
    Move {
        /// Pointer position.
        at: GesturePoint,
    },
    /// The button was released.
    Up {
        /// Pointer position.
        at: GesturePoint,
    },
    /// The stroke must not trigger anything.
    Cancel,
}

/// What an event means for the current stroke.
#[derive(Clone, Debug, PartialEq)]
pub enum StrokeOutcome {
    /// The stroke goes on, or there is none.
    Pending,
    /// The pointer never left the click radius.
    Click {
        /// Where the button was pressed.
        at: GesturePoint,
        /// The button that was pressed.
        button: TriggerButton,
    },
    /// The stroke is complete.
    Recognized(Gesture),
    /// The stroke was cancelled or had too many directions.
    Discarded,
}

/// What a stroke amounts to so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeProgress<'a> {
    /// The directions so far, at least one.
    Directions(&'a [Direction]),
    /// More directions than a gesture can have. The stroke will be discarded.
    TooManyDirections,
}

/// Tells clicks from strokes. The click radius is the minimum segment length of the recognizer,
/// so every stroke that leaves it has at least one direction.
#[derive(Debug)]
pub struct StrokeTracker {
    /// Lengths apply to a display scale of 1.0.
    configuration: RecognizerConfiguration,
    /// `configuration` at the scale of the current stroke, as used by `recognizer`.
    scaled: RecognizerConfiguration,
    recognizer: GestureRecognizer,
    stroke: Option<Stroke>,
}

#[derive(Debug)]
struct Stroke {
    start: GesturePoint,
    button: TriggerButton,
    left_click_radius: bool,
}

impl StrokeTracker {
    /// Creates a tracker without a stroke. The minimum segment length applies to a display scale
    /// of 1.0.
    pub fn new(configuration: RecognizerConfiguration) -> Self {
        Self {
            configuration,
            scaled: configuration,
            recognizer: GestureRecognizer::new(configuration),
            stroke: None,
        }
    }

    /// Uses `configuration` from the next stroke on. Call it between strokes only: a stroke in
    /// progress keeps the configuration it began with.
    pub fn configure(&mut self, configuration: RecognizerConfiguration) {
        self.configuration = configuration;
        self.scaled = configuration;
        self.recognizer = GestureRecognizer::new(configuration);
    }

    /// Feeds the next event. Points with non-finite coordinates are ignored.
    pub fn handle(&mut self, event: PointerEvent) -> StrokeOutcome {
        match event {
            PointerEvent::Down {
                at, scale, button, ..
            } => {
                self.begin(at, scale, button);
                StrokeOutcome::Pending
            }
            PointerEvent::Move { at } => {
                self.track(at);
                StrokeOutcome::Pending
            }
            PointerEvent::Up { at } => {
                self.track(at);
                self.finish()
            }
            PointerEvent::Cancel => match self.stroke.take() {
                Some(_) => StrokeOutcome::Discarded,
                None => StrokeOutcome::Pending,
            },
        }
    }

    /// Where the button was pressed, once the pointer has left the click radius.
    pub fn trail_start(&self) -> Option<GesturePoint> {
        let stroke = self.stroke.as_ref()?;
        stroke.left_click_radius.then_some(stroke.start)
    }

    /// What the stroke amounts to so far. `None` without a stroke and while it is still a click.
    /// Does not allocate.
    pub fn progress(&self) -> Option<StrokeProgress<'_>> {
        self.stroke.as_ref()?;
        if self.recognizer.is_overflowed() {
            return Some(StrokeProgress::TooManyDirections);
        }
        let directions = self.recognizer.directions();
        (!directions.is_empty()).then_some(StrokeProgress::Directions(directions))
    }

    /// Drops an unfinished stroke and starts a new one at `at`.
    fn begin(&mut self, at: GesturePoint, scale: f64, button: TriggerButton) {
        self.stroke = None;
        if !is_finite(at) {
            return;
        }
        let scaled = scaled_configuration(self.configuration, scale);
        if scaled == self.scaled {
            self.recognizer.reset();
        } else {
            self.scaled = scaled;
            self.recognizer = GestureRecognizer::new(scaled);
        }
        self.recognizer.append(at);
        self.stroke = Some(Stroke {
            start: at,
            button,
            left_click_radius: false,
        });
    }

    fn track(&mut self, at: GesturePoint) {
        let Some(stroke) = &mut self.stroke else {
            return;
        };
        if !is_finite(at) {
            return;
        }
        let dx = at.x - stroke.start.x;
        let dy = at.y - stroke.start.y;
        let radius = self.scaled.minimum_segment_length();
        stroke.left_click_radius |= dx * dx + dy * dy >= radius * radius;
        self.recognizer.append(at);
    }

    fn finish(&mut self) -> StrokeOutcome {
        let Some(stroke) = self.stroke.take() else {
            return StrokeOutcome::Pending;
        };
        if !stroke.left_click_radius {
            return StrokeOutcome::Click {
                at: stroke.start,
                button: stroke.button,
            };
        }
        let gesture = self.recognizer.finish();
        if gesture.is_empty() {
            StrokeOutcome::Discarded
        } else {
            StrokeOutcome::Recognized(gesture)
        }
    }
}

fn is_finite(point: GesturePoint) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn scaled_configuration(
    configuration: RecognizerConfiguration,
    scale: f64,
) -> RecognizerConfiguration {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    RecognizerConfiguration::new(
        configuration.minimum_segment_length() * scale,
        configuration.boundary_tolerance(),
        configuration.maximum_directions(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Direction::{self, Down, Left, Right};

    fn point(x: f64, y: f64) -> GesturePoint {
        GesturePoint { x, y }
    }

    fn down(x: f64, y: f64) -> PointerEvent {
        down_scaled(x, y, 1.0)
    }

    fn down_scaled(x: f64, y: f64, scale: f64) -> PointerEvent {
        PointerEvent::Down {
            at: point(x, y),
            scale,
            button: TriggerButton::Right,
            modifiers: TriggerModifiers::default(),
        }
    }

    fn moved(x: f64, y: f64) -> PointerEvent {
        PointerEvent::Move { at: point(x, y) }
    }

    fn up(x: f64, y: f64) -> PointerEvent {
        PointerEvent::Up { at: point(x, y) }
    }

    fn tracker() -> StrokeTracker {
        StrokeTracker::new(RecognizerConfiguration::default())
    }

    /// Feeds all events, expects every one but the last to be pending and returns the last outcome.
    fn run<const N: usize>(
        tracker: &mut StrokeTracker,
        events: [PointerEvent; N],
    ) -> StrokeOutcome {
        let mut last = StrokeOutcome::Pending;
        for event in events {
            assert_eq!(last, StrokeOutcome::Pending);
            last = tracker.handle(event);
        }
        last
    }

    fn recognized<const N: usize>(directions: [Direction; N]) -> StrokeOutcome {
        StrokeOutcome::Recognized(Gesture::new(directions))
    }

    fn click(x: f64, y: f64) -> StrokeOutcome {
        StrokeOutcome::Click {
            at: point(x, y),
            button: TriggerButton::Right,
        }
    }

    #[test]
    fn movement_below_the_radius_is_a_click_where_the_button_was_pressed() {
        let events = [down(100.0, 50.0), moved(119.9, 50.0), up(105.0, 52.0)];

        assert_eq!(run(&mut tracker(), events), click(100.0, 50.0));
    }

    #[test]
    fn movement_of_exactly_the_radius_is_a_stroke() {
        let events = [down(100.0, 50.0), moved(120.0, 50.0), up(120.0, 50.0)];

        assert_eq!(run(&mut tracker(), events), recognized([Right]));
    }

    #[test]
    fn stroke_that_returns_into_the_radius_stays_a_stroke() {
        let events = [down(0.0, 0.0), moved(25.0, 0.0), up(0.0, 0.0)];

        assert_eq!(run(&mut tracker(), events), recognized([Right, Left]));
    }

    #[test]
    fn release_outside_the_radius_without_movement_is_a_stroke() {
        let events = [down(0.0, 0.0), up(0.0, 40.0)];

        assert_eq!(run(&mut tracker(), events), recognized([Down]));
    }

    #[test]
    fn display_scale_enlarges_the_radius() {
        let mut tracker = tracker();

        assert_eq!(
            run(&mut tracker, [down_scaled(0.0, 0.0, 1.5), up(29.0, 0.0)]),
            click(0.0, 0.0)
        );
        assert_eq!(
            run(&mut tracker, [down_scaled(0.0, 0.0, 1.5), up(30.0, 0.0)]),
            recognized([Right])
        );
    }

    #[test]
    fn display_scale_applies_to_every_segment_of_its_stroke_only() {
        let mut tracker = tracker();
        let hook = [moved(40.0, 0.0), up(40.0, 29.0)];

        assert_eq!(
            run(&mut tracker, [down_scaled(0.0, 0.0, 1.5), hook[0], hook[1]]),
            recognized([Right])
        );
        assert_eq!(
            run(&mut tracker, [down(0.0, 0.0), hook[0], hook[1]]),
            recognized([Right, Down])
        );
    }

    #[test]
    fn invalid_display_scale_counts_as_one() {
        for scale in [0.0, -1.5, f64::NAN, f64::INFINITY] {
            let mut tracker = tracker();

            assert_eq!(
                run(&mut tracker, [down_scaled(0.0, 0.0, scale), up(19.0, 0.0)]),
                click(0.0, 0.0),
                "{scale}"
            );
            assert_eq!(
                run(&mut tracker, [down_scaled(0.0, 0.0, scale), up(20.0, 0.0)]),
                recognized([Right]),
                "{scale}"
            );
        }
    }

    #[test]
    fn stroke_with_too_many_directions_is_discarded() {
        let mut tracker = tracker();
        run(&mut tracker, [down(0.0, 0.0)]);
        for index in 0..9 {
            let x = if index % 2 == 0 { 30.0 } else { 0.0 };
            assert_eq!(tracker.handle(moved(x, 0.0)), StrokeOutcome::Pending);
        }

        assert_eq!(tracker.handle(up(30.0, 0.0)), StrokeOutcome::Discarded);
        assert_eq!(
            run(&mut tracker, [down(0.0, 0.0), up(-30.0, 0.0)]),
            recognized([Left])
        );
    }

    #[test]
    fn cancel_discards_the_stroke() {
        let mut tracker = tracker();
        let events = [down(0.0, 0.0), moved(30.0, 0.0), PointerEvent::Cancel];

        assert_eq!(run(&mut tracker, events), StrokeOutcome::Discarded);
        assert_eq!(tracker.handle(up(60.0, 0.0)), StrokeOutcome::Pending);
    }

    #[test]
    fn second_down_starts_over() {
        let mut tracker = tracker();
        let events = [
            down(0.0, 0.0),
            moved(30.0, 0.0),
            down(200.0, 200.0),
            up(201.0, 200.0),
        ];

        assert_eq!(run(&mut tracker, events), click(200.0, 200.0));
    }

    #[test]
    fn nothing_of_an_earlier_stroke_reaches_the_next_one() {
        let endings: [&[PointerEvent]; 3] = [
            // A click, a cancelled stroke and one that never ended.
            &[down(0.0, 0.0), up(0.0, 0.0)],
            &[down(0.0, 0.0), moved(0.0, 100.0), PointerEvent::Cancel],
            &[down(0.0, 0.0), moved(0.0, 100.0)],
        ];
        for ending in endings {
            let mut tracker = tracker();
            for &event in ending {
                tracker.handle(event);
            }

            assert_eq!(
                run(&mut tracker, [down(500.0, 500.0), up(470.0, 500.0)]),
                recognized([Left]),
                "{ending:?}"
            );
        }
    }

    #[test]
    fn click_radius_is_a_circle() {
        let inside = [down(0.0, 0.0), up(12.0, 12.0)];
        let outside = [down(0.0, 0.0), up(15.0, 15.0)];

        assert_eq!(run(&mut tracker(), inside), click(0.0, 0.0));
        assert_ne!(run(&mut tracker(), outside), click(0.0, 0.0));
    }

    #[test]
    fn events_without_a_stroke_are_pending() {
        let mut tracker = tracker();

        for event in [moved(30.0, 0.0), up(60.0, 0.0), PointerEvent::Cancel] {
            assert_eq!(tracker.handle(event), StrokeOutcome::Pending);
        }
        assert_eq!(
            run(&mut tracker, [down(0.0, 0.0), up(0.0, 0.0)]),
            click(0.0, 0.0)
        );
    }

    #[test]
    fn the_trail_starts_once_the_pointer_has_left_the_click_radius() {
        let mut tracker = tracker();
        assert_eq!(tracker.trail_start(), None);

        tracker.handle(down(100.0, 50.0));
        tracker.handle(moved(119.9, 50.0));
        assert_eq!(tracker.trail_start(), None);

        tracker.handle(moved(120.0, 50.0));
        assert_eq!(tracker.trail_start(), Some(point(100.0, 50.0)));
        tracker.handle(moved(100.0, 50.0));
        assert_eq!(tracker.trail_start(), Some(point(100.0, 50.0)));
    }

    #[test]
    fn the_trail_ends_with_the_stroke() {
        for ending in [up(130.0, 0.0), PointerEvent::Cancel, down(0.0, 0.0)] {
            let mut tracker = tracker();
            tracker.handle(down(0.0, 0.0));
            tracker.handle(moved(30.0, 0.0));

            tracker.handle(ending);

            assert_eq!(tracker.trail_start(), None, "{ending:?}");
        }
    }

    #[test]
    fn non_finite_points_are_ignored() {
        let mut tracker = tracker();

        assert_eq!(
            run(
                &mut tracker,
                [down(0.0, 0.0), moved(f64::NAN, 0.0), up(f64::INFINITY, 0.0)]
            ),
            click(0.0, 0.0)
        );
        assert_eq!(
            run(&mut tracker, [down(f64::NAN, 0.0), up(60.0, 0.0)]),
            StrokeOutcome::Pending
        );
    }

    #[test]
    fn progress_follows_the_directions() {
        let mut tracker = tracker();
        tracker.handle(down(0.0, 0.0));

        tracker.handle(moved(30.0, 0.0));
        let right = StrokeProgress::Directions(&[Right]);
        assert_eq!(tracker.progress(), Some(right));
        tracker.handle(moved(60.0, 0.0));
        assert_eq!(tracker.progress(), Some(right));

        tracker.handle(moved(60.0, 30.0));
        let hook = StrokeProgress::Directions(&[Right, Down]);
        assert_eq!(tracker.progress(), Some(hook));
    }

    #[test]
    fn there_is_no_progress_within_the_click_radius_and_after_the_stroke() {
        for ending in [up(30.0, 0.0), PointerEvent::Cancel, down(0.0, 0.0)] {
            let mut tracker = tracker();
            assert_eq!(tracker.progress(), None);
            tracker.handle(down(0.0, 0.0));
            tracker.handle(moved(19.0, 0.0));
            assert_eq!(tracker.progress(), None);
            tracker.handle(moved(30.0, 0.0));
            assert!(tracker.progress().is_some());

            tracker.handle(ending);

            assert_eq!(tracker.progress(), None, "{ending:?}");
        }
    }

    #[test]
    fn progress_reports_too_many_directions() {
        let mut tracker = tracker();
        tracker.handle(down(0.0, 0.0));
        for index in 0..9 {
            let x = if index % 2 == 0 { 30.0 } else { 0.0 };
            tracker.handle(moved(x, 0.0));
        }

        assert_eq!(tracker.progress(), Some(StrokeProgress::TooManyDirections));
        tracker.handle(moved(0.0, 0.0));
        assert_eq!(tracker.progress(), Some(StrokeProgress::TooManyDirections));
    }
}
