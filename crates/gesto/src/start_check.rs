//! The update check that runs once when Gesto starts. It stays silent unless it finds something.

use std::sync::mpsc::{self, Receiver};

use gesto_core::{ReleaseVersion, UpdateGoal, UpdateMessage, UpdateResult};

use crate::update_helper::UpdateHelper;

/// The check and what it found.
#[derive(Debug, Default)]
pub struct StartCheck {
    /// Only held: dropping it ends the helper.
    _helper: Option<UpdateHelper>,
    messages: Option<Receiver<UpdateMessage>>,
    found: Option<ReleaseVersion>,
}

impl StartCheck {
    /// Starts the helper if the user has `enabled` update checks. `wake` runs on another thread
    /// when there is something to [`take`](Self::take).
    pub fn start(enabled: bool, wake: impl Fn() + Send + 'static) -> Self {
        if !enabled {
            return Self::default();
        }
        let (sender, messages) = mpsc::channel();
        let helper = UpdateHelper::start(UpdateGoal::Check, move |message| {
            let _ = sender.send(message);
            wake();
        });
        Self {
            _helper: helper.ok(),
            messages: Some(messages),
            found: None,
        }
    }

    /// The newer version, if the check has just found one.
    pub fn take(&mut self) -> Option<ReleaseVersion> {
        let message = self.messages.as_ref()?.try_iter().last()?;
        self._helper = None;
        self.messages = None;
        if let UpdateMessage::Result(UpdateResult::Available(version)) = message {
            self.found = Some(version);
        }
        self.found
    }

    /// The newer version found since the start.
    pub fn found(&self) -> Option<ReleaseVersion> {
        self.found
    }

    /// Ends the check and forgets what it found, because the user has switched it off.
    pub fn stop(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use gesto_core::UpdateFailure;

    use super::*;

    const NEWER: ReleaseVersion = ReleaseVersion::new(0, 3, 0);

    /// A check whose helper has reported `result`.
    fn after(result: UpdateResult) -> StartCheck {
        let (sender, messages) = mpsc::channel();
        sender
            .send(UpdateMessage::Result(result))
            .expect("the receiver lives");
        StartCheck {
            messages: Some(messages),
            ..StartCheck::default()
        }
    }

    #[test]
    fn switched_off_starts_nothing() {
        let mut check = StartCheck::start(false, || {});

        assert!(check.messages.is_none());
        assert_eq!(check.take(), None);
    }

    #[test]
    fn a_newer_version_is_taken_once_and_remembered() {
        let mut check = after(UpdateResult::Available(NEWER));

        assert_eq!(check.take(), Some(NEWER));
        assert_eq!(check.take(), None);
        assert_eq!(check.found(), Some(NEWER));
    }

    #[test]
    fn everything_else_stays_silent() {
        for result in [
            UpdateResult::Off,
            UpdateResult::UpToDate,
            UpdateResult::Failed(UpdateFailure::Unreachable),
        ] {
            let mut check = after(result);
            assert_eq!(check.take(), None);
            assert_eq!(check.found(), None);
        }
    }

    #[test]
    fn stopping_forgets_the_version_and_late_messages() {
        let mut check = after(UpdateResult::Available(NEWER));
        check.stop();
        assert_eq!(check.take(), None);

        let mut check = after(UpdateResult::Available(NEWER));
        check.take();
        check.stop();
        assert_eq!(check.found(), None);
    }
}
