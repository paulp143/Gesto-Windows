//! Holds back a value that the user is still changing, such as that of a slider, so that the
//! settings file is not written for every step.

use std::time::{Duration, Instant};

/// A value that is shown at once and saved when it rests.
#[derive(Debug)]
pub struct Settling<T> {
    pending: Option<(T, Instant)>,
}

impl<T> Default for Settling<T> {
    fn default() -> Self {
        Self { pending: None }
    }
}

impl<T: Copy + PartialEq> Settling<T> {
    /// How long a value has to stay the same.
    pub const REST: Duration = Duration::from_millis(250);

    /// The user chose `value`.
    pub fn propose(&mut self, value: T, now: Instant) {
        self.pending = Some((value, now));
    }

    /// The value to show: the chosen one, else the saved one.
    pub fn shown(&self, saved: T) -> T {
        self.pending.map_or(saved, |(value, _)| value)
    }

    /// The value to save now, once. `released` says that the user let go of the mouse button.
    pub fn take_due(&mut self, now: Instant, released: bool) -> Option<T> {
        let (value, since) = self.pending?;
        if !released && now.saturating_duration_since(since) < Self::REST {
            return None;
        }
        self.pending = None;
        Some(value)
    }

    /// How long until the value is due. `None` if there is none.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.pending
            .map(|(_, since)| Self::REST.saturating_sub(now.saturating_duration_since(since)))
    }

    /// Forgets the value.
    pub fn cancel(&mut self) {
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_shown_at_once_and_saved_once_it_rests() {
        let start = Instant::now();
        let mut settling = Settling::default();
        settling.propose(7, start);

        assert_eq!(settling.shown(4), 7);
        assert_eq!(settling.take_due(start, false), None);
        assert_eq!(settling.wait(start), Some(Settling::<i32>::REST));
        let later = start + Settling::<i32>::REST;
        assert_eq!(settling.take_due(later, false), Some(7));
        assert_eq!(settling.take_due(later, false), None);
        assert_eq!(settling.shown(4), 4);
        assert_eq!(settling.wait(later), None);
    }

    #[test]
    fn releasing_saves_without_waiting() {
        let start = Instant::now();
        let mut settling = Settling::default();
        settling.propose(7, start);

        assert_eq!(settling.take_due(start, true), Some(7));
    }

    #[test]
    fn a_new_value_starts_the_wait_again() {
        let start = Instant::now();
        let mut settling = Settling::default();
        settling.propose(7, start);
        let later = start + Settling::<i32>::REST;
        settling.propose(8, later);

        assert_eq!(settling.take_due(later, false), None);
        assert_eq!(settling.shown(4), 8);
    }

    #[test]
    fn a_cancelled_value_is_not_saved() {
        let start = Instant::now();
        let mut settling = Settling::default();
        settling.propose(7, start);
        settling.cancel();

        assert_eq!(settling.take_due(start, true), None);
    }
}
