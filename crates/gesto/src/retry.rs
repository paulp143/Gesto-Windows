//! How often a failed step is tried again. Free of Windows calls, so that it is tested on every
//! platform.

/// Retries after a failed attempt, driven by a timer of the caller.
#[derive(Debug, Default)]
pub struct Retry {
    /// Retries the timer may still ask for. None are left while nothing has failed.
    left: u32,
}

impl Retry {
    /// How many retries follow one failed attempt.
    pub const LIMIT: u32 = 10;

    /// Announces an attempt that is not a retry, which starts the count anew.
    pub fn begin(&mut self) {
        self.left = Self::LIMIT;
    }

    /// Whether the timer may try once more. Uses up one retry.
    pub fn claim(&mut self) -> bool {
        let is_left = self.left > 0;
        self.left = self.left.saturating_sub(1);
        is_left
    }

    /// Records the outcome of an attempt. `true` if the timer has to run.
    pub fn settle(&mut self, succeeded: bool) -> bool {
        if succeeded {
            self.left = 0;
        }
        self.left > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A first attempt that fails, after which the timer is wanted.
    fn failed() -> Retry {
        let mut retry = Retry::default();
        retry.begin();
        assert!(retry.settle(false));
        retry
    }

    #[test]
    fn nothing_is_retried_before_anything_failed() {
        assert!(!Retry::default().claim());
    }

    #[test]
    fn a_first_attempt_that_succeeds_needs_no_timer() {
        let mut retry = Retry::default();
        retry.begin();

        assert!(!retry.settle(true));
        assert!(!retry.claim());
    }

    #[test]
    fn retries_end_after_the_tenth() {
        let mut retry = failed();

        for attempt in 1..=10 {
            assert!(retry.claim(), "retry {attempt}");
            assert_eq!(retry.settle(false), attempt < 10, "retry {attempt}");
        }

        assert!(!retry.claim());
    }

    #[test]
    fn a_retry_that_succeeds_stops_the_timer() {
        let mut retry = failed();
        assert!(retry.claim());

        assert!(!retry.settle(true));

        // A message of the stopped timer may still be on its way.
        assert!(!retry.claim());
    }

    #[test]
    fn a_new_first_attempt_starts_the_count_anew() {
        let mut retry = failed();
        while retry.claim() {
            retry.settle(false);
        }

        retry.begin();
        assert!(retry.settle(false));

        let mut retries = 0;
        while retry.claim() {
            retry.settle(false);
            retries += 1;
        }
        assert_eq!(retries, 10);
    }
}
