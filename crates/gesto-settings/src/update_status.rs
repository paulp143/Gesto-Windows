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
    /// Whether the helper is at work.
    pub fn is_busy(self) -> bool {
        self == Self::Checking
    }

    /// The status after a message of the helper.
    pub fn after(self, message: UpdateMessage) -> Self {
        let UpdateMessage::Result(result) = message;
        match result {
            UpdateResult::UpToDate => Self::UpToDate,
            UpdateResult::Available(version) => Self::Available(version),
            UpdateResult::Failed(failure) => Self::Failed(failure),
            // The window only asks while the switch is on, so the helper could not read the file.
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
}
