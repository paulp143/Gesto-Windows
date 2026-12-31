//! The course of the short animations of the tutorial, by their age in seconds. All of them end,
//! so that nothing draws the window again and again.

/// How long the trail of a stroke stays, and how long it then takes to fade.
pub const TRAIL_HOLD: f64 = 0.7;
const TRAIL_FADE: f64 = 0.5;

const DEMO_DELAY: f64 = 0.25;
const DEMO_CYCLE: f64 = 1.1;
/// The part of a cycle in which the line grows. It rests for the remainder.
const DEMO_GROWTH: f64 = 0.7;
/// From this age on the example stands still.
pub const DEMO_END: f64 = DEMO_DELAY + 2.0 * DEMO_CYCLE;

/// How opaque the trail is, `age` after the button was released.
pub fn trail_opacity(age: f64) -> f32 {
    (1.0 - (age - TRAIL_HOLD) / TRAIL_FADE).clamp(0.0, 1.0) as f32
}

/// How much of the example is drawn. It is drawn twice and then stays.
pub fn demo_progress(age: f64) -> f32 {
    if age >= DEMO_END {
        return 1.0;
    }
    let cycle = (age - DEMO_DELAY).max(0.0) % DEMO_CYCLE;
    let linear = (cycle / (DEMO_CYCLE * DEMO_GROWTH)).min(1.0) as f32;
    linear * linear * (3.0 - 2.0 * linear)
}

/// How far something has appeared that starts after `delay` and takes `duration`.
pub fn appear(age: f64, delay: f64, duration: f64) -> f32 {
    let linear = ((age - delay) / duration).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - linear) * (1.0 - linear)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trail_stays_and_then_disappears() {
        assert_eq!(trail_opacity(0.0), 1.0);
        assert_eq!(trail_opacity(TRAIL_HOLD), 1.0);
        assert!((trail_opacity(0.95) - 0.5).abs() < 0.001);
        assert_eq!(trail_opacity(2.0), 0.0);
    }

    #[test]
    fn the_example_is_drawn_twice_and_then_stays() {
        assert_eq!(demo_progress(0.0), 0.0);
        assert_eq!(demo_progress(DEMO_DELAY + 0.9), 1.0);
        assert!(demo_progress(DEMO_DELAY + DEMO_CYCLE + 0.1) < 1.0);
        assert_eq!(demo_progress(DEMO_END), 1.0);
        assert_eq!(demo_progress(60.0), 1.0);
    }

    #[test]
    fn something_appears_after_its_delay() {
        assert_eq!(appear(0.1, 0.2, 0.4), 0.0);
        assert!(appear(0.4, 0.2, 0.4) > 0.5);
        assert_eq!(appear(1.0, 0.2, 0.4), 1.0);
    }
}
