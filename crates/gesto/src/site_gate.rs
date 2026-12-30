//! Keeps a late answer about one window from deciding about the next one.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::input_queue::InputQueue;

/// Passes on whether gestures are off, but only from the newest question. The mouse hook never
/// takes this lock; it reads the flag of the queue.
#[derive(Debug)]
pub struct SiteGate {
    newest: Mutex<u64>,
}

/// Names one question about the address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

impl Default for SiteGate {
    fn default() -> Self {
        Self::new()
    }
}

impl SiteGate {
    /// A gate that nobody has asked yet.
    pub const fn new() -> Self {
        Self {
            newest: Mutex::new(0),
        }
    }

    /// Another window came to the front. `blocked` holds at once, and older questions no longer
    /// count.
    pub fn enter(&self, queue: &InputQueue, blocked: bool) -> Ticket {
        let mut newest = self.lock();
        *newest += 1;
        queue.set_blocked(blocked);
        Ticket(*newest)
    }

    /// The page may have changed. What holds stays until the answer, and older questions no longer
    /// count.
    pub fn read_again(&self) -> Ticket {
        let mut newest = self.lock();
        *newest += 1;
        Ticket(*newest)
    }

    /// The answer to the question `ticket`. `false` if a newer question made it worthless.
    pub fn settle(&self, queue: &InputQueue, ticket: Ticket, blocked: bool) -> bool {
        let newest = self.lock();
        let counts = *newest == ticket.0;
        if counts {
            queue.set_blocked(blocked);
        }
        counts
    }

    /// The number is valid at any time, so a panic elsewhere does not matter.
    fn lock(&self) -> MutexGuard<'_, u64> {
        self.newest.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entering_a_window_decides_at_once() {
        let (gate, queue) = (SiteGate::new(), InputQueue::new());

        gate.enter(&queue, true);
        assert!(queue.is_blocked());
        gate.enter(&queue, false);
        assert!(!queue.is_blocked());
    }

    #[test]
    fn the_answer_to_the_newest_question_counts() {
        let (gate, queue) = (SiteGate::new(), InputQueue::new());
        let ticket = gate.enter(&queue, false);

        assert!(gate.settle(&queue, ticket, true));
        assert!(queue.is_blocked());
    }

    #[test]
    fn an_answer_about_the_window_before_changes_nothing() {
        let (gate, queue) = (SiteGate::new(), InputQueue::new());
        let browser = gate.enter(&queue, false);
        gate.enter(&queue, false);

        assert!(!gate.settle(&queue, browser, true));
        assert!(!queue.is_blocked());
    }

    #[test]
    fn reading_again_keeps_the_state_and_voids_the_older_question() {
        let (gate, queue) = (SiteGate::new(), InputQueue::new());
        let first = gate.enter(&queue, true);

        let second = gate.read_again();
        assert!(queue.is_blocked());
        assert!(!gate.settle(&queue, first, false));
        assert!(queue.is_blocked());
        assert!(gate.settle(&queue, second, false));
        assert!(!queue.is_blocked());
    }
}
