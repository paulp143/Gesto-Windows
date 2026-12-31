//! What the update program tells the program that started it: one line of text for each message.

use std::fmt;

use crate::release_version::ReleaseVersion;
use crate::update::{UpdateFailure, UpdateResult};

/// The only line that the update program reads: the user agreed to close Gesto.
pub const CONFIRM: &str = "confirm";

/// One message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateMessage {
    /// So many percent of the setup file are here.
    Progress(u8),
    /// The signature is being checked.
    Verifying,
    /// Waits for [`CONFIRM`].
    Confirm,
    /// The last message.
    Result(UpdateResult),
}

/// The failures with their names.
const FAILURES: [(UpdateFailure, &str); 10] = [
    (UpdateFailure::Unreachable, "unreachable"),
    (UpdateFailure::RateLimited, "rate-limited"),
    (UpdateFailure::Unexpected, "unexpected"),
    (UpdateFailure::NoRelease, "no-release"),
    (UpdateFailure::NoSetup, "no-setup"),
    (UpdateFailure::OtherVersion, "other-version"),
    (UpdateFailure::TooLarge, "too-large"),
    (UpdateFailure::NotGenuine, "not-genuine"),
    (UpdateFailure::Elevated, "elevated"),
    (UpdateFailure::CannotStart, "cannot-start"),
];

impl fmt::Display for UpdateMessage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Progress(percent) => write!(formatter, "progress {percent}"),
            Self::Verifying => formatter.write_str("verifying"),
            Self::Confirm => formatter.write_str("confirm"),
            Self::Result(UpdateResult::Off) => formatter.write_str("result off"),
            Self::Result(UpdateResult::UpToDate) => formatter.write_str("result up-to-date"),
            Self::Result(UpdateResult::Available(version)) => {
                write!(formatter, "result available {version}")
            }
            Self::Result(UpdateResult::Installing) => formatter.write_str("result installing"),
            Self::Result(UpdateResult::Failed(failure)) => {
                let name = FAILURES
                    .iter()
                    .find(|(known, _)| known == failure)
                    .map_or("unexpected", |(_, name)| name);
                write!(formatter, "result failed {name}")
            }
        }
    }
}

impl UpdateMessage {
    /// Reads one line. `None` if it is not a message.
    pub fn parse(line: &str) -> Option<Self> {
        let words: Vec<&str> = line.split_whitespace().collect();
        Some(match words.as_slice() {
            ["progress", percent] => {
                Self::Progress(percent.parse().ok().filter(|percent| *percent <= 100)?)
            }
            ["verifying"] => Self::Verifying,
            ["confirm"] => Self::Confirm,
            ["result", "off"] => Self::Result(UpdateResult::Off),
            ["result", "up-to-date"] => Self::Result(UpdateResult::UpToDate),
            ["result", "available", version] => {
                Self::Result(UpdateResult::Available(ReleaseVersion::parse(version)?))
            }
            ["result", "installing"] => Self::Result(UpdateResult::Installing),
            ["result", "failed", name] => {
                let (failure, _) = FAILURES.iter().find(|(_, known)| known == name)?;
                Self::Result(UpdateResult::Failed(*failure))
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_survives_the_way_as_one_line() {
        let mut messages = vec![
            UpdateMessage::Progress(0),
            UpdateMessage::Progress(100),
            UpdateMessage::Verifying,
            UpdateMessage::Confirm,
            UpdateMessage::Result(UpdateResult::Off),
            UpdateMessage::Result(UpdateResult::UpToDate),
            UpdateMessage::Result(UpdateResult::Available(ReleaseVersion::new(0, 3, 0))),
            UpdateMessage::Result(UpdateResult::Installing),
        ];
        messages.extend(
            FAILURES.map(|(failure, _)| UpdateMessage::Result(UpdateResult::Failed(failure))),
        );
        for message in messages {
            let line = message.to_string();
            assert!(!line.contains('\n'));
            assert_eq!(UpdateMessage::parse(&line), Some(message), "{line}");
            assert_eq!(UpdateMessage::parse(&format!("{line}\r\n")), Some(message));
        }
    }

    #[test]
    fn failures_have_names_of_their_own() {
        for (index, (failure, name)) in FAILURES.iter().enumerate() {
            for (other, other_name) in &FAILURES[index + 1..] {
                assert_ne!(failure, other);
                assert_ne!(name, other_name);
            }
        }
    }

    #[test]
    fn anything_else_is_no_message() {
        for line in [
            "",
            " ",
            "progress",
            "progress 101",
            "progress -1",
            "progress x",
            "verifying now",
            "off",
            "result",
            "result available",
            "result available 0.3",
            "result failed",
            "result failed badly",
            "Confirm",
        ] {
            assert_eq!(UpdateMessage::parse(line), None, "{line}");
        }
    }
}
