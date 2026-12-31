//! What the update helper tells the program that started it: one line of text per message.

use std::fmt;

use crate::{ReleaseVersion, UpdateFailure, UpdateResult};

/// One message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateMessage {
    /// The helper is done, and this came of it.
    Result(UpdateResult),
}

impl UpdateMessage {
    /// Reads a line. `None` for anything that is no message.
    pub fn parse(line: &str) -> Option<Self> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let result = match words.as_slice() {
            ["result", "off"] => UpdateResult::Off,
            ["result", "up-to-date"] => UpdateResult::UpToDate,
            ["result", "available", version] => {
                UpdateResult::Available(ReleaseVersion::parse(version)?)
            }
            ["result", "failed", name] => UpdateResult::Failed(failure(name)?),
            _ => return None,
        };
        Some(Self::Result(result))
    }
}

/// One line, without the line break.
impl fmt::Display for UpdateMessage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Result(result) = self;
        match result {
            UpdateResult::Off => write!(formatter, "result off"),
            UpdateResult::UpToDate => write!(formatter, "result up-to-date"),
            UpdateResult::Available(version) => write!(formatter, "result available {version}"),
            UpdateResult::Failed(failure) => {
                write!(formatter, "result failed {}", failure_name(*failure))
            }
        }
    }
}

const FAILURES: [UpdateFailure; 4] = [
    UpdateFailure::Unreachable,
    UpdateFailure::RateLimited,
    UpdateFailure::Unexpected,
    UpdateFailure::NoRelease,
];

fn failure(name: &str) -> Option<UpdateFailure> {
    FAILURES
        .into_iter()
        .find(|failure| failure_name(*failure) == name)
}

fn failure_name(failure: UpdateFailure) -> &'static str {
    match failure {
        UpdateFailure::Unreachable => "unreachable",
        UpdateFailure::RateLimited => "rate-limited",
        UpdateFailure::Unexpected => "unexpected",
        UpdateFailure::NoRelease => "no-release",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_is_read_as_it_was_written() {
        let results = [
            UpdateResult::Off,
            UpdateResult::UpToDate,
            UpdateResult::Available(ReleaseVersion::new(0, 3, 0)),
        ]
        .into_iter()
        .chain(FAILURES.map(UpdateResult::Failed));

        for message in results.map(UpdateMessage::Result) {
            let line = message.to_string();
            assert!(!line.contains('\n'));
            assert_eq!(UpdateMessage::parse(&line), Some(message), "{line}");
        }
    }

    #[test]
    fn a_windows_line_break_does_not_matter() {
        assert_eq!(
            UpdateMessage::parse("result up-to-date\r"),
            Some(UpdateMessage::Result(UpdateResult::UpToDate))
        );
    }

    #[test]
    fn other_lines_are_no_message() {
        for line in [
            "",
            "result",
            "result available",
            "result available v0.3.0",
            "result failed",
            "result failed badly",
            "result off now",
            "running 1 test",
        ] {
            assert_eq!(UpdateMessage::parse(line), None, "{line}");
        }
    }
}
