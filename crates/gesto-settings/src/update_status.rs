//! What the window knows about updates.

use gesto_core::{ReleaseVersion, UpdateFailure, UpdateMessage, UpdateResult};

/// Where the update check stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    /// Nothing was checked yet.
    #[default]
    Idle,
    /// The helper is asking GitHub.
    Checking,
    /// There is nothing newer.
    UpToDate,
    /// This version is newer.
    Available(ReleaseVersion),
    /// The check failed.
    Failed(UpdateFailure),
}

impl UpdateStatus {
    /// The status before the window has asked itself: what the background process `announced`.
    pub fn known(announced: Option<ReleaseVersion>, running: ReleaseVersion) -> Self {
        announced
            .filter(|version| *version > running)
            .map_or(Self::Idle, Self::Available)
    }

    /// Whether the helper is at work.
    pub fn is_busy(self) -> bool {
        self == Self::Checking
    }

    /// The status after a message of the helper.
    pub fn after(self, message: UpdateMessage) -> Self {
        let UpdateMessage::Result(result) = message else {
            return self;
        };
        match result {
            UpdateResult::UpToDate => Self::UpToDate,
            UpdateResult::Available(version) => Self::Available(version),
            UpdateResult::Failed(failure) => Self::Failed(failure),
            // The window only asks while the switch is on, so the helper could not read the file.
            UpdateResult::Installing => self,
            UpdateResult::Off => Self::Failed(UpdateFailure::Unexpected),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_result_is_shown() {
        let version = ReleaseVersion::new(0, 3, 0);
        for (result, expected) in [
            (UpdateResult::UpToDate, UpdateStatus::UpToDate),
            (
                UpdateResult::Available(version),
                UpdateStatus::Available(version),
            ),
            (
                UpdateResult::Failed(UpdateFailure::RateLimited),
                UpdateStatus::Failed(UpdateFailure::RateLimited),
            ),
            (
                UpdateResult::Off,
                UpdateStatus::Failed(UpdateFailure::Unexpected),
            ),
        ] {
            let status = UpdateStatus::Checking.after(UpdateMessage::Result(result));
            assert_eq!(status, expected);
            assert!(!status.is_busy());
        }
    }

    #[test]
    fn only_a_running_check_is_busy() {
        assert!(UpdateStatus::Checking.is_busy());
        assert!(!UpdateStatus::default().is_busy());
    }

    #[test]
    fn what_the_background_process_found_is_shown() {
        let running = ReleaseVersion::new(0, 2, 0);
        let newer = ReleaseVersion::new(0, 3, 0);

        assert_eq!(
            UpdateStatus::known(Some(newer), running),
            UpdateStatus::Available(newer)
        );
        // Installed in the meantime, or never found.
        assert_eq!(
            UpdateStatus::known(Some(running), running),
            UpdateStatus::Idle
        );
        assert_eq!(UpdateStatus::known(None, running), UpdateStatus::Idle);
    }
}
