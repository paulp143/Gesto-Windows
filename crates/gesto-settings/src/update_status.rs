//! Where an update stands, as the window shows it.

use gesto_core::{ReleaseVersion, UpdateFailure, UpdateMessage, UpdateResult};

/// The state of the update section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    /// Nothing has been checked since the window was opened.
    #[default]
    Idle,
    /// Asks GitHub.
    Checking,
    /// There is no newer version.
    UpToDate,
    /// This version is newer.
    Available(ReleaseVersion),
    /// So many percent of this version are here.
    Downloading(ReleaseVersion, u8),
    /// Checks the signature.
    Verifying(ReleaseVersion),
    /// Waits for the user.
    Confirm(ReleaseVersion),
    /// The setup is about to close this window.
    Installing,
    /// It did not work.
    Failed(UpdateFailure),
}

impl UpdateStatus {
    /// The status before the window has asked itself: what the background process `announced`.
    pub fn known(announced: Option<ReleaseVersion>, running: ReleaseVersion) -> Self {
        announced
            .filter(|version| *version > running)
            .map_or(Self::Idle, Self::Available)
    }

    /// The state after a message of the update program.
    pub fn after(self, message: UpdateMessage) -> Self {
        match (message, self) {
            (UpdateMessage::Progress(percent), Self::Downloading(version, _)) => {
                Self::Downloading(version, percent)
            }
            (UpdateMessage::Verifying, Self::Downloading(version, _)) => Self::Verifying(version),
            (UpdateMessage::Confirm, Self::Verifying(version)) => Self::Confirm(version),
            (UpdateMessage::Result(result), _) => match result {
                // The window only asks while the switch is on, so the helper could not read
                // the file.
                UpdateResult::Off => Self::Failed(UpdateFailure::Unexpected),
                UpdateResult::UpToDate => Self::UpToDate,
                UpdateResult::Available(version) => Self::Available(version),
                UpdateResult::Installing => Self::Installing,
                UpdateResult::Failed(failure) => Self::Failed(failure),
            },
            // Out of order: it changes nothing, and the question does not appear.
            _ => self,
        }
    }

    /// The status after the user cancels. What was found stays, if the check is still on, because
    /// the user may still want it. Otherwise the status starts over.
    pub fn cancelled(self, checks_on: bool) -> Self {
        match self {
            Self::Downloading(version, _) | Self::Verifying(version) | Self::Confirm(version)
                if checks_on =>
            {
                Self::Available(version)
            }
            _ => Self::Idle,
        }
    }

    /// Whether the page of the release may be offered after this status. Not after a failure that
    /// says the file of this version cannot be trusted.
    pub fn offers_page(self) -> bool {
        !matches!(
            self,
            Self::Failed(
                UpdateFailure::NotGenuine | UpdateFailure::TooLarge | UpdateFailure::NoSetup
            )
        )
    }

    /// Whether the update program is at work.
    pub fn is_busy(self) -> bool {
        match self {
            Self::Checking
            | Self::Downloading(..)
            | Self::Verifying(_)
            | Self::Confirm(_)
            | Self::Installing => true,
            Self::Idle | Self::UpToDate | Self::Available(_) | Self::Failed(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: ReleaseVersion = ReleaseVersion::new(0, 3, 0);

    fn after(start: UpdateStatus, messages: &[UpdateMessage]) -> UpdateStatus {
        messages
            .iter()
            .fold(start, |status, message| status.after(*message))
    }

    #[test]
    fn what_the_background_process_found_is_shown() {
        let running = ReleaseVersion::new(0, 2, 0);

        assert_eq!(
            UpdateStatus::known(Some(NEW), running),
            UpdateStatus::Available(NEW)
        );
        // Installed in the meantime, or never found.
        assert_eq!(
            UpdateStatus::known(Some(running), running),
            UpdateStatus::Idle
        );
        assert_eq!(UpdateStatus::known(None, running), UpdateStatus::Idle);
    }

    #[test]
    fn a_check_ends_with_its_result() {
        for (result, status) in [
            (
                UpdateResult::Off,
                UpdateStatus::Failed(UpdateFailure::Unexpected),
            ),
            (UpdateResult::UpToDate, UpdateStatus::UpToDate),
            (UpdateResult::Available(NEW), UpdateStatus::Available(NEW)),
            (
                UpdateResult::Failed(UpdateFailure::Unreachable),
                UpdateStatus::Failed(UpdateFailure::Unreachable),
            ),
        ] {
            let message = UpdateMessage::Result(result);
            assert_eq!(after(UpdateStatus::Checking, &[message]), status);
        }
    }

    #[test]
    fn an_installation_goes_from_download_to_question() {
        let start = UpdateStatus::Downloading(NEW, 0);

        let loading = after(start, &[UpdateMessage::Progress(40)]);
        assert_eq!(loading, UpdateStatus::Downloading(NEW, 40));
        let asking = after(loading, &[UpdateMessage::Verifying, UpdateMessage::Confirm]);
        assert_eq!(asking, UpdateStatus::Confirm(NEW));
        let done = after(asking, &[UpdateMessage::Result(UpdateResult::Installing)]);
        assert_eq!(done, UpdateStatus::Installing);
    }

    #[test]
    fn a_question_without_a_checked_download_does_not_appear() {
        for status in [
            UpdateStatus::Idle,
            UpdateStatus::Checking,
            UpdateStatus::Available(NEW),
            UpdateStatus::Downloading(NEW, 100),
        ] {
            assert_eq!(after(status, &[UpdateMessage::Confirm]), status);
        }
    }

    #[test]
    fn a_setup_that_does_not_start_is_shown() {
        let failure = UpdateFailure::CannotStart;
        let message = UpdateMessage::Result(UpdateResult::Failed(failure));

        assert_eq!(
            after(UpdateStatus::Installing, &[message]),
            UpdateStatus::Failed(failure)
        );
    }

    #[test]
    fn only_work_in_progress_is_busy() {
        assert!(UpdateStatus::Checking.is_busy());
        assert!(UpdateStatus::Confirm(NEW).is_busy());
        assert!(!UpdateStatus::Available(NEW).is_busy());
        assert!(!UpdateStatus::Failed(UpdateFailure::NoSetup).is_busy());
        assert!(!UpdateStatus::default().is_busy());
    }

    #[test]
    fn a_failed_check_offers_the_page_unless_the_file_is_unusable() {
        for failure in [
            UpdateFailure::NotGenuine,
            UpdateFailure::TooLarge,
            UpdateFailure::NoSetup,
        ] {
            assert!(!UpdateStatus::Failed(failure).offers_page(), "{failure:?}");
        }
        assert!(UpdateStatus::Failed(UpdateFailure::Unreachable).offers_page());
        assert!(UpdateStatus::Failed(UpdateFailure::NoRelease).offers_page());
    }

    #[test]
    fn cancelling_keeps_the_version_that_was_found() {
        for status in [
            UpdateStatus::Downloading(NEW, 40),
            UpdateStatus::Verifying(NEW),
            UpdateStatus::Confirm(NEW),
        ] {
            assert_eq!(
                status.cancelled(true),
                UpdateStatus::Available(NEW),
                "{status:?}"
            );
            assert_eq!(status.cancelled(false), UpdateStatus::Idle, "{status:?}");
        }
        assert_eq!(UpdateStatus::Checking.cancelled(true), UpdateStatus::Idle);
    }
}
