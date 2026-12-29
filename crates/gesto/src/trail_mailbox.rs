//! Hands trail points from recognition to the overlay thread.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gesto_core::{GesturePoint, TrailLook};

/// Most points that wait for the overlay. Further ones are dropped, they only serve the display.
const CAPACITY: usize = 1024;

/// What the overlay has to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Extend the trail by the points that were taken.
    Draw,
    /// Remove the trail and confirm that.
    Hide,
    /// Nothing waits.
    Nothing,
}

/// The points and requests that wait for the overlay. Its lock is never held while anything is
/// drawn or a message is sent.
#[derive(Debug, Default)]
pub struct TrailMailbox {
    state: Mutex<State>,
    confirmed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    points: Vec<GesturePoint>,
    /// Whether the start of the current stroke has been queued.
    started: bool,
    /// A wake-up is on its way and not yet answered by `take`. It may also have got lost.
    woken: bool,
    hide_requested: bool,
    /// A hide was requested and not yet confirmed.
    hiding: bool,
    closed: bool,
    /// How the next stroke looks.
    look: TrailLook,
}

impl State {
    /// `true` if the overlay has to be woken for the points that were just queued.
    fn wake(&mut self) -> bool {
        !std::mem::replace(&mut self.woken, true)
    }
}

impl TrailMailbox {
    /// Queues `to`, preceded by `start` for the first point of a stroke. Ignored while a hide is
    /// not confirmed. Returns `true` if the overlay has to be woken.
    pub fn push(&self, start: GesturePoint, to: GesturePoint) -> bool {
        let mut state = self.lock();
        if state.closed || state.hiding {
            return false;
        }
        if !state.started {
            state.points.push(start);
            state.started = true;
        }
        if state.points.len() < CAPACITY {
            state.points.push(to);
        }
        state.wake()
    }

    /// Ends the stroke: drops the waiting points and asks for the trail to be removed. Returns
    /// `true` if the overlay has to be woken, which is the case even while a wake-up is
    /// outstanding: that one may have got lost, and the overlay would never be woken again.
    pub fn request_hide(&self) -> bool {
        let mut state = self.lock();
        if state.closed {
            return false;
        }
        state.points.clear();
        state.started = false;
        state.hide_requested = true;
        state.hiding = true;
        state.woken = true;
        true
    }

    /// Waits until the requested hide is confirmed. `false` if that takes longer than `timeout`.
    pub fn wait_hidden(&self, timeout: Duration) -> bool {
        let state = self.lock();
        let (state, _) = self
            .confirmed
            .wait_timeout_while(state, timeout, |state| state.hiding)
            .unwrap_or_else(PoisonError::into_inner);
        !state.hiding
    }

    /// Empties `points`, then moves the waiting ones into it.
    pub fn take(&self, points: &mut Vec<GesturePoint>) -> Request {
        points.clear();
        let mut state = self.lock();
        state.woken = false;
        if std::mem::take(&mut state.hide_requested) {
            Request::Hide
        } else if state.points.is_empty() {
            Request::Nothing
        } else {
            std::mem::swap(points, &mut state.points);
            Request::Draw
        }
    }

    /// The trail is gone. A newer hide that was not taken yet stays outstanding.
    pub fn confirm_hidden(&self) {
        let mut state = self.lock();
        state.hiding = state.hide_requested;
        self.confirmed.notify_all();
    }

    /// Sets how strokes look from the next one on.
    pub fn set_look(&self, look: TrailLook) {
        self.lock().look = look;
    }

    /// How a stroke that starts now looks.
    pub fn look(&self) -> TrailLook {
        self.lock().look
    }

    /// The overlay has ended. From now on nothing is queued, woken or waited for.
    pub fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        state.points.clear();
        state.hide_requested = false;
        state.hiding = false;
        self.confirmed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread;
    use std::time::Instant;

    use super::*;

    /// Long enough that only a missing confirmation can use it up.
    const PATIENT: Duration = Duration::from_secs(10);

    fn point(x: f64) -> GesturePoint {
        GesturePoint { x, y: 0.0 }
    }

    fn taken(mailbox: &TrailMailbox) -> (Request, Vec<GesturePoint>) {
        let mut points = vec![point(-1.0)];
        let request = mailbox.take(&mut points);
        (request, points)
    }

    #[test]
    fn one_wake_up_is_outstanding_until_the_points_are_taken() {
        let mailbox = TrailMailbox::default();

        assert!(mailbox.push(point(0.0), point(30.0)));
        assert!(!mailbox.push(point(0.0), point(40.0)));
        assert_eq!(
            taken(&mailbox),
            (Request::Draw, vec![point(0.0), point(30.0), point(40.0)])
        );
        assert_eq!(taken(&mailbox), (Request::Nothing, vec![]));
        assert!(mailbox.push(point(0.0), point(50.0)));
        assert_eq!(taken(&mailbox), (Request::Draw, vec![point(50.0)]));
    }

    #[test]
    fn hiding_drops_the_waiting_points() {
        let mailbox = TrailMailbox::default();
        mailbox.push(point(0.0), point(30.0));

        assert!(mailbox.request_hide());

        assert_eq!(taken(&mailbox), (Request::Hide, vec![]));
        assert_eq!(taken(&mailbox), (Request::Nothing, vec![]));
    }

    #[test]
    fn hiding_wakes_and_the_next_stroke_starts_with_its_start() {
        let mailbox = TrailMailbox::default();
        mailbox.push(point(0.0), point(30.0));
        taken(&mailbox);

        assert!(mailbox.request_hide());
        taken(&mailbox);
        mailbox.confirm_hidden();

        assert!(mailbox.push(point(100.0), point(130.0)));
        assert_eq!(
            taken(&mailbox),
            (Request::Draw, vec![point(100.0), point(130.0)])
        );
    }

    /// A wake-up can get lost. Hiding sends another one, so the overlay recovers.
    #[test]
    fn hiding_wakes_even_if_an_earlier_wake_up_was_never_answered() {
        let mailbox = TrailMailbox::default();
        assert!(mailbox.push(point(0.0), point(30.0)));

        assert!(mailbox.request_hide());

        assert_eq!(taken(&mailbox), (Request::Hide, vec![]));
        mailbox.confirm_hidden();
        assert!(mailbox.wait_hidden(Duration::ZERO));
        assert!(mailbox.push(point(100.0), point(130.0)));
        assert_eq!(
            taken(&mailbox),
            (Request::Draw, vec![point(100.0), point(130.0)])
        );
    }

    /// If the earlier wake-up does arrive, one of the two finds nothing to do.
    #[test]
    fn a_surplus_wake_up_takes_nothing_and_confirms_nothing() {
        let mailbox = TrailMailbox::default();
        mailbox.push(point(0.0), point(30.0));
        mailbox.request_hide();
        assert_eq!(taken(&mailbox).0, Request::Hide);

        assert_eq!(taken(&mailbox), (Request::Nothing, vec![]));
        assert!(!mailbox.wait_hidden(Duration::ZERO));
        mailbox.confirm_hidden();

        mailbox.request_hide();
        assert_eq!(taken(&mailbox).0, Request::Hide);
        assert_eq!(taken(&mailbox), (Request::Nothing, vec![]));
        assert!(!mailbox.wait_hidden(Duration::ZERO));
    }

    #[test]
    fn at_most_1024_points_wait() {
        let mailbox = TrailMailbox::default();
        for step in 0..2000 {
            mailbox.push(point(0.0), point(f64::from(step)));
        }

        let (_, points) = taken(&mailbox);

        assert_eq!(points.len(), 1024);
        assert_eq!(points[0], point(0.0));
    }

    #[test]
    fn waiting_ends_with_the_confirmation_of_the_other_thread() {
        let mailbox = Arc::new(TrailMailbox::default());
        mailbox.request_hide();
        let overlay = Arc::clone(&mailbox);
        let thread = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            assert_eq!(taken(&overlay).0, Request::Hide);
            overlay.confirm_hidden();
        });

        assert!(mailbox.wait_hidden(PATIENT));

        thread.join().expect("the other thread succeeds");
    }

    #[test]
    fn without_a_confirmation_waiting_times_out_and_points_are_ignored() {
        let mailbox = TrailMailbox::default();
        mailbox.request_hide();
        taken(&mailbox);

        assert!(!mailbox.wait_hidden(Duration::from_millis(20)));
        assert!(!mailbox.push(point(0.0), point(30.0)));
        assert_eq!(taken(&mailbox), (Request::Nothing, vec![]));
    }

    #[test]
    fn confirming_an_older_hide_leaves_a_newer_one_outstanding() {
        let mailbox = TrailMailbox::default();
        mailbox.request_hide();
        taken(&mailbox);
        mailbox.request_hide();

        mailbox.confirm_hidden();

        assert!(!mailbox.wait_hidden(Duration::ZERO));
        assert_eq!(taken(&mailbox).0, Request::Hide);
        mailbox.confirm_hidden();
        assert!(mailbox.wait_hidden(Duration::ZERO));
    }

    #[test]
    fn after_closing_nothing_is_woken_or_waited_for() {
        let mailbox = TrailMailbox::default();
        mailbox.request_hide();

        mailbox.close();

        let started = Instant::now();
        assert!(mailbox.wait_hidden(PATIENT));
        assert!(started.elapsed() < PATIENT);
        assert!(!mailbox.push(point(0.0), point(30.0)));
        assert!(!mailbox.request_hide());
        assert_eq!(taken(&mailbox), (Request::Nothing, vec![]));
    }

    #[test]
    fn the_look_is_kept_across_strokes_and_after_closing() {
        let mailbox = TrailMailbox::default();
        assert_eq!(mailbox.look(), TrailLook::default());
        let look = TrailLook {
            width: 9,
            ..TrailLook::default()
        };

        mailbox.set_look(look);
        mailbox.push(point(0.0), point(30.0));
        mailbox.request_hide();
        taken(&mailbox);
        mailbox.confirm_hidden();

        assert_eq!(mailbox.look(), look);
        mailbox.close();
        assert_eq!(mailbox.look(), look);
    }
}
