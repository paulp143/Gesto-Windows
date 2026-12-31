//! A field in which the user draws with the real trigger. Nothing is triggered by it.
//!
//! It works only while [`gesto::practice::Practice`] lives or Gesto does not run: otherwise Gesto
//! swallows the trigger before it reaches the window.

use eframe::egui::{
    Color32, CornerRadius, Event, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Shape,
    Stroke, Ui, Vec2,
};
use gesto_core::{
    GesturePoint, PointerEvent, RecognizerConfiguration, Rgb, StrokeOutcome, StrokeTracker,
    TrailColor, TrailLook, Trigger, TriggerButton, TriggerModifiers,
};

use crate::motion::{TRAIL_HOLD, trail_opacity};
use crate::style::Palette;

/// How far back along the stroke the direction of its tip is taken, so that a shaky last point
/// does not turn the arrow.
const TIP_REACH: f32 = 14.0;

/// The field and its last stroke.
pub struct PracticeField {
    tracker: StrokeTracker,
    /// The button is down, and the press was in the field.
    drawing: bool,
    points: Vec<Pos2>,
    /// When the button was released. The trail fades from then on.
    released_at: Option<f64>,
}

impl PracticeField {
    /// `tolerance` is the shortest movement that counts as a direction, so that drawing here
    /// behaves as everywhere.
    pub fn new(tolerance: u32) -> Self {
        let defaults = RecognizerConfiguration::default();
        Self {
            tracker: StrokeTracker::new(RecognizerConfiguration::new(
                f64::from(tolerance),
                defaults.boundary_tolerance(),
                defaults.maximum_directions(),
            )),
            drawing: false,
            points: Vec::new(),
            released_at: None,
        }
    }

    /// Forgets the stroke. Call it while the field is not shown.
    pub fn reset(&mut self) {
        self.tracker.handle(PointerEvent::Cancel);
        self.drawing = false;
        self.points.clear();
        self.released_at = None;
    }

    /// Draws the field with `content` in it and the stroke on top. Gives a stroke once it ended.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        height: f32,
        trigger: Trigger,
        look: &TrailLook,
        palette: &Palette,
        content: impl FnOnce(&Painter, Rect),
    ) -> Option<StrokeOutcome> {
        let size = Vec2::new(ui.available_width(), height);
        // It takes the clicks, so that nothing behind it does.
        let (area, _) = ui.allocate_exact_size(size, Sense::drag());
        let events = ui.input(|input| input.events.clone());
        let ended = self.take(&events, area, trigger);

        let painter = ui.painter_at(area);
        painter.rect_filled(area, CornerRadius::same(14), palette.card);
        content(&painter, area);
        let now = ui.input(|input| input.time);
        if ended.is_some() {
            self.released_at = Some(now);
        }
        let mut opacity = 1.0;
        if let Some(released_at) = self.released_at {
            let age = now - released_at;
            opacity = trail_opacity(age);
            if opacity == 0.0 {
                self.points.clear();
                self.released_at = None;
            } else if age < TRAIL_HOLD {
                let wait = std::time::Duration::from_secs_f64(TRAIL_HOLD - age);
                ui.ctx().request_repaint_after(wait);
            } else {
                ui.ctx().request_repaint();
            }
        }
        if !self.points.is_empty() {
            let color = match look.color {
                TrailColor::Accent => palette.highlight,
                TrailColor::Custom(Rgb { red, green, blue }) => Color32::from_rgb(red, green, blue),
            };
            let stroke = Stroke::new(look.width as f32, color.gamma_multiply(opacity));
            if look.arrow {
                let size = (12.0 + 2.0 * stroke.width) * look.arrow_percent as f32 / 100.0;
                arrow_tip(&painter, &self.points, size, stroke);
            }
            painter.line(self.points.clone(), stroke);
        }
        ended
    }

    /// Feeds the events of one frame. An interrupted stroke gives nothing.
    fn take(&mut self, events: &[Event], area: Rect, trigger: Trigger) -> Option<StrokeOutcome> {
        let button = pointer_button(trigger.button());
        let mut ended = None;
        for event in events {
            let outcome = match event {
                Event::PointerButton {
                    pos,
                    button: changed,
                    pressed: true,
                    modifiers,
                } if *changed == button
                    && area.contains(*pos)
                    && are_held(trigger.modifiers(), *modifiers) =>
                {
                    self.drawing = true;
                    self.released_at = None;
                    self.points = vec![*pos];
                    // Points of the window already contain the display scale.
                    self.tracker.handle(PointerEvent::Down {
                        at: point(*pos),
                        scale: 1.0,
                        button: trigger.button(),
                        modifiers: trigger.modifiers(),
                    })
                }
                Event::PointerButton {
                    pos,
                    button: changed,
                    pressed: false,
                    ..
                } if self.drawing && *changed == button => {
                    self.drawing = false;
                    self.points.push(*pos);
                    self.tracker.handle(PointerEvent::Up { at: point(*pos) })
                }
                Event::PointerMoved(pos) if self.drawing => {
                    self.points.push(*pos);
                    self.tracker.handle(PointerEvent::Move { at: point(*pos) })
                }
                Event::WindowFocused(false) => {
                    self.reset();
                    continue;
                }
                _ => continue,
            };
            if outcome != StrokeOutcome::Pending {
                ended = Some(outcome);
            }
        }
        ended
    }
}

/// The arrow at the end of a stroke. A stroke that barely moved has none.
fn arrow_tip(painter: &Painter, points: &[Pos2], size: f32, stroke: Stroke) {
    let Some(&tip) = points.last() else {
        return;
    };
    let Some(&before) = points
        .iter()
        .rev()
        .find(|point| point.distance(tip) > TIP_REACH)
    else {
        return;
    };
    let back = (before - tip).angle();
    let side = |turn: f32| tip + Vec2::angled(back + turn) * size;
    painter.add(Shape::line(vec![side(0.6), tip, side(-0.6)], stroke));
}

fn point(pos: Pos2) -> GesturePoint {
    GesturePoint {
        x: f64::from(pos.x),
        y: f64::from(pos.y),
    }
}

fn pointer_button(button: TriggerButton) -> PointerButton {
    match button {
        TriggerButton::Left => PointerButton::Primary,
        TriggerButton::Right => PointerButton::Secondary,
        TriggerButton::Middle => PointerButton::Middle,
        TriggerButton::X1 => PointerButton::Extra1,
        TriggerButton::X2 => PointerButton::Extra2,
    }
}

/// The same rule as in the background process for Ctrl, Alt and Shift: without keys in the
/// trigger, held ones do not matter; otherwise exactly these must be held. Only the background
/// process rejects the Windows key, the field does not look at it.
fn are_held(wanted: TriggerModifiers, held: Modifiers) -> bool {
    wanted.is_empty()
        || (held.ctrl == wanted.control && held.shift == wanted.shift && held.alt == wanted.alt)
}

#[cfg(test)]
mod tests {
    use gesto_core::{Direction, Gesture};

    use super::*;

    const AREA: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(400.0, 200.0));
    const START: Pos2 = Pos2::new(100.0, 100.0);

    fn press(pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        }
    }

    /// A stroke of 80 points to the right.
    fn stroke(button: PointerButton, modifiers: Modifiers) -> [Event; 4] {
        [
            press(START, button, true, modifiers),
            Event::PointerMoved(Pos2::new(140.0, 100.0)),
            Event::PointerMoved(Pos2::new(180.0, 100.0)),
            press(Pos2::new(180.0, 100.0), button, false, modifiers),
        ]
    }

    fn right() -> Option<StrokeOutcome> {
        Some(StrokeOutcome::Recognized(Gesture::new([Direction::Right])))
    }

    #[test]
    fn every_button_can_draw() {
        for (button, pointer) in [
            (TriggerButton::Right, PointerButton::Secondary),
            (TriggerButton::Middle, PointerButton::Middle),
            (TriggerButton::X1, PointerButton::Extra1),
            (TriggerButton::X2, PointerButton::Extra2),
        ] {
            let trigger = Trigger::new(button, TriggerModifiers::default()).expect("valid");
            let mut field = PracticeField::new(20);

            assert_eq!(
                field.take(&stroke(pointer, Modifiers::NONE), AREA, trigger),
                right(),
                "{button:?}"
            );
        }
    }

    #[test]
    fn another_button_draws_nothing() {
        let mut field = PracticeField::new(20);
        let events = stroke(PointerButton::Primary, Modifiers::NONE);

        assert_eq!(field.take(&events, AREA, Trigger::default()), None);
        assert!(field.points.is_empty());
    }

    #[test]
    fn the_keys_of_the_trigger_must_be_held_exactly() {
        let control = TriggerModifiers {
            control: true,
            ..TriggerModifiers::default()
        };
        let trigger = Trigger::new(TriggerButton::Left, control).expect("valid");
        for (held, outcome) in [
            (Modifiers::CTRL, right()),
            (Modifiers::NONE, None),
            (Modifiers::CTRL | Modifiers::SHIFT, None),
        ] {
            let events = stroke(PointerButton::Primary, held);

            let drawn = PracticeField::new(20).take(&events, AREA, trigger);

            assert_eq!(drawn, outcome, "{held:?}");
        }
        // Without keys in the trigger, held ones do not matter, as in every other window.
        let events = stroke(PointerButton::Secondary, Modifiers::SHIFT);
        let drawn = PracticeField::new(20).take(&events, AREA, Trigger::default());
        assert_eq!(drawn, right());
    }

    #[test]
    fn a_stroke_starts_in_the_field_and_may_end_outside() {
        let mut field = PracticeField::new(20);
        let small = Rect::from_min_max(Pos2::ZERO, Pos2::new(120.0, 120.0));
        let events = stroke(PointerButton::Secondary, Modifiers::NONE);
        assert_eq!(field.take(&events, small, Trigger::default()), right());

        let elsewhere = Rect::from_min_max(Pos2::ZERO, Pos2::new(50.0, 50.0));
        assert_eq!(field.take(&events, elsewhere, Trigger::default()), None);
    }

    #[test]
    fn a_click_is_told_and_an_interruption_is_not() {
        let mut field = PracticeField::new(20);
        let button = PointerButton::Secondary;
        let click = [
            press(START, button, true, Modifiers::NONE),
            press(START, button, false, Modifiers::NONE),
        ];
        assert!(matches!(
            field.take(&click, AREA, Trigger::default()),
            Some(StrokeOutcome::Click { .. })
        ));

        let interrupted = [
            press(START, button, true, Modifiers::NONE),
            Event::PointerMoved(Pos2::new(180.0, 100.0)),
            Event::WindowFocused(false),
            press(START, button, false, Modifiers::NONE),
        ];
        assert_eq!(field.take(&interrupted, AREA, Trigger::default()), None);
        assert!(field.points.is_empty());
    }

    #[test]
    fn a_stroke_survives_the_pointer_leaving_before_the_release() {
        let mut field = PracticeField::new(20);
        let button = PointerButton::Secondary;
        let events = [
            press(START, button, true, Modifiers::NONE),
            Event::PointerMoved(Pos2::new(140.0, 100.0)),
            Event::PointerMoved(Pos2::new(180.0, 100.0)),
            Event::PointerGone,
            press(Pos2::new(180.0, 100.0), button, false, Modifiers::NONE),
        ];

        assert_eq!(field.take(&events, AREA, Trigger::default()), right());
    }

    #[test]
    fn a_stroke_goes_on_over_several_frames() {
        let mut field = PracticeField::new(20);
        let events = stroke(PointerButton::Secondary, Modifiers::NONE);
        let (first, second) = events.split_at(2);

        assert_eq!(field.take(first, AREA, Trigger::default()), None);
        assert_eq!(field.take(second, AREA, Trigger::default()), right());
    }
}
