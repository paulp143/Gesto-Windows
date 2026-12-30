//! The course of an update check. `gesto-update` only carries out the steps, so every decision is
//! made and tested here, without a network.

use crate::ReleaseVersion;
use crate::release_feed::published_version;

/// Most bytes of an answer that are read.
const ANSWER_LIMIT: usize = 1024 * 1024;

/// What the update helper is started for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateGoal {
    /// Find out whether there is a newer version.
    Check,
}

impl UpdateGoal {
    /// The arguments that start the helper for this goal.
    pub fn arguments(self) -> Vec<String> {
        match self {
            Self::Check => vec!["check".to_owned()],
        }
    }

    /// The goal that these arguments name.
    pub fn from_arguments(arguments: &[String]) -> Option<Self> {
        match arguments {
            [goal] if goal == "check" => Some(Self::Check),
            _ => None,
        }
    }
}

/// What the helper does next.
#[derive(Debug, PartialEq)]
pub enum UpdateStep {
    /// Send this request and pass on the answer.
    Fetch(UpdateRequest),
    /// Report the result and end.
    Done(UpdateResult),
}

/// A request over HTTPS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateRequest {
    /// The full address.
    pub url: String,
    /// The media type to ask for.
    pub accept: &'static str,
    /// Most bytes to read. A longer answer is [`UpdateEvent::TooLarge`].
    pub limit: usize,
}

/// What came of a step.
#[derive(Debug, PartialEq)]
pub enum UpdateEvent {
    /// The server answered.
    Answered(HttpAnswer),
    /// There was no answer: no connection, a time limit, or a certificate that does not hold.
    Unreachable,
    /// The answer was longer than allowed.
    TooLarge,
}

/// An answer over HTTPS.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpAnswer {
    /// The status code.
    pub status: u16,
    /// Whether the headers say that there were too many requests.
    pub is_rate_limited: bool,
    /// The content.
    pub body: Vec<u8>,
}

/// How an update check ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateResult {
    /// The user has not switched update checks on. Nothing was sent.
    Off,
    /// There is nothing newer.
    UpToDate,
    /// This version is newer.
    Available(ReleaseVersion),
    /// The check failed.
    Failed(UpdateFailure),
}

/// Why it failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateFailure {
    /// GitHub cannot be reached.
    Unreachable,
    /// GitHub limits the requests at the moment.
    RateLimited,
    /// Something answered in a way that Gesto does not understand.
    Unexpected,
    /// There is no published release.
    NoRelease,
}

/// The course of one run of the helper.
#[derive(Debug)]
pub struct UpdateFlow {
    running: ReleaseVersion,
    /// Whether an answer is still to come.
    is_waiting: bool,
}

impl UpdateFlow {
    /// The first step. If the user has not `enabled` update checks, it is already the last one.
    pub fn start(goal: UpdateGoal, running: ReleaseVersion, enabled: bool) -> (Self, UpdateStep) {
        let step = match goal {
            _ if !enabled => UpdateStep::Done(UpdateResult::Off),
            UpdateGoal::Check => UpdateStep::Fetch(latest_release()),
        };
        let flow = Self {
            running,
            is_waiting: matches!(step, UpdateStep::Fetch(_)),
        };
        (flow, step)
    }

    /// The step after `event`. An event that nothing asked for ends the run as a failure.
    pub fn next(&mut self, event: UpdateEvent) -> UpdateStep {
        if !std::mem::take(&mut self.is_waiting) {
            return UpdateStep::Done(UpdateResult::Failed(UpdateFailure::Unexpected));
        }
        let result = match event {
            UpdateEvent::Answered(answer) => self.checked(&answer),
            UpdateEvent::Unreachable => Err(UpdateFailure::Unreachable),
            UpdateEvent::TooLarge => Err(UpdateFailure::Unexpected),
        };
        UpdateStep::Done(result.unwrap_or_else(UpdateResult::Failed))
    }

    fn checked(&self, answer: &HttpAnswer) -> Result<UpdateResult, UpdateFailure> {
        match answer.status {
            200 => {
                let version = published_version(&answer.body)?;
                Ok(if version > self.running {
                    UpdateResult::Available(version)
                } else {
                    UpdateResult::UpToDate
                })
            }
            404 => Err(UpdateFailure::NoRelease),
            429 => Err(UpdateFailure::RateLimited),
            403 if answer.is_rate_limited => Err(UpdateFailure::RateLimited),
            _ => Err(UpdateFailure::Unexpected),
        }
    }
}

/// Whether the user has not been told about `found` yet.
pub fn should_announce(announced: Option<ReleaseVersion>, found: ReleaseVersion) -> bool {
    announced.is_none_or(|announced| announced < found)
}

/// Asks GitHub for the newest release that is neither a draft nor a preview.
fn latest_release() -> UpdateRequest {
    let repository = env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/");
    UpdateRequest {
        url: format!("https://api.github.com/repos/{repository}/releases/latest"),
        accept: "application/vnd.github+json",
        limit: ANSWER_LIMIT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING: ReleaseVersion = ReleaseVersion::new(0, 2, 0);

    /// The result of a check that gets `event`.
    fn check(event: UpdateEvent) -> UpdateResult {
        let (mut flow, first) = UpdateFlow::start(UpdateGoal::Check, RUNNING, true);
        assert!(matches!(first, UpdateStep::Fetch(_)), "{first:?}");
        match flow.next(event) {
            UpdateStep::Done(result) => result,
            step => panic!("unexpected step {step:?}"),
        }
    }

    fn answered(status: u16, is_rate_limited: bool, body: &str) -> UpdateEvent {
        UpdateEvent::Answered(HttpAnswer {
            status,
            is_rate_limited,
            body: body.as_bytes().to_vec(),
        })
    }

    #[test]
    fn switched_off_asks_for_nothing() {
        let (_, step) = UpdateFlow::start(UpdateGoal::Check, RUNNING, false);

        assert_eq!(step, UpdateStep::Done(UpdateResult::Off));
    }

    #[test]
    fn the_check_asks_github_for_this_repository() {
        let (_, step) = UpdateFlow::start(UpdateGoal::Check, RUNNING, true);

        let UpdateStep::Fetch(request) = step else {
            panic!("no request");
        };
        assert_eq!(
            request.url,
            "https://api.github.com/repos/paulp143/Gesto-Windows/releases/latest"
        );
        assert_eq!(request.limit, 1024 * 1024);
    }

    #[test]
    fn only_a_newer_version_is_an_update() {
        for (tag, expected) in [
            (
                "v0.3.0",
                UpdateResult::Available(ReleaseVersion::new(0, 3, 0)),
            ),
            ("v0.2.0", UpdateResult::UpToDate),
            ("v0.1.9", UpdateResult::UpToDate),
        ] {
            let body = format!(r#"{{"tag_name":"{tag}"}}"#);
            assert_eq!(check(answered(200, false, &body)), expected, "{tag}");
        }
    }

    #[test]
    fn failures_are_told_apart() {
        for (event, expected) in [
            (UpdateEvent::Unreachable, UpdateFailure::Unreachable),
            (UpdateEvent::TooLarge, UpdateFailure::Unexpected),
            (answered(404, false, ""), UpdateFailure::NoRelease),
            (answered(429, false, ""), UpdateFailure::RateLimited),
            (answered(403, true, ""), UpdateFailure::RateLimited),
            (answered(403, false, ""), UpdateFailure::Unexpected),
            (answered(302, false, ""), UpdateFailure::Unexpected),
            (answered(500, false, ""), UpdateFailure::Unexpected),
            (answered(200, false, "<html>"), UpdateFailure::Unexpected),
            (
                answered(200, false, r#"{"tag_name":"v9.0.0","draft":true}"#),
                UpdateFailure::NoRelease,
            ),
        ] {
            let shown = format!("{event:?}");
            assert_eq!(check(event), UpdateResult::Failed(expected), "{shown}");
        }
    }

    #[test]
    fn an_event_after_the_end_is_a_failure() {
        let (mut flow, _) = UpdateFlow::start(UpdateGoal::Check, RUNNING, true);
        flow.next(UpdateEvent::Unreachable);

        assert_eq!(
            flow.next(answered(200, false, r#"{"tag_name":"v9.0.0"}"#)),
            UpdateStep::Done(UpdateResult::Failed(UpdateFailure::Unexpected))
        );
    }

    #[test]
    fn a_goal_survives_the_command_line() {
        let goal = UpdateGoal::Check;
        assert_eq!(UpdateGoal::from_arguments(&goal.arguments()), Some(goal));

        let wrong: [&[&str]; 3] = [&[], &["install"], &["check", "0.3.0"]];
        for arguments in wrong {
            let arguments: Vec<String> = arguments.iter().map(|text| (*text).to_owned()).collect();
            assert_eq!(UpdateGoal::from_arguments(&arguments), None);
        }
    }

    #[test]
    fn each_version_is_announced_once() {
        let version = |patch| ReleaseVersion::new(0, 3, patch);

        assert!(should_announce(None, version(0)));
        assert!(should_announce(Some(version(0)), version(1)));
        assert!(!should_announce(Some(version(1)), version(1)));
        assert!(!should_announce(Some(version(1)), version(0)));
    }
}
