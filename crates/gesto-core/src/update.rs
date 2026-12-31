//! Decides every step of an update check and of an installation. The update program only carries
//! the steps out and reports back what happened.

use std::fmt::Write;

use crate::release_feed::{self, Asset, Feed, MAX_SETUP, SIGNATURE_LENGTH};
use crate::release_version::ReleaseVersion;

/// The repository. Every address is built from it.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const GITHUB: &str = "https://github.com/";
const API: &str = "https://api.github.com/repos/";
/// Where GitHub keeps the files of releases, today and before. Compared exactly.
const STORAGE_HOSTS: [&str; 2] = [
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];
/// The largest answer about a release that is read.
const MAX_ANSWER: usize = 1024 * 1024;
const JSON: &str = "application/vnd.github+json";
const BINARY: &str = "application/octet-stream";

/// The page of the latest release, for when the version is not known.
pub const LATEST_RELEASE_PAGE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");

/// What the update program is started for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateGoal {
    /// Look for a newer version.
    Check,
    /// Install this version, which a check has found before.
    Install(ReleaseVersion),
}

impl UpdateGoal {
    /// The arguments that stand for it.
    pub fn arguments(self) -> Vec<String> {
        match self {
            Self::Check => vec!["check".to_owned()],
            Self::Install(version) => vec!["install".to_owned(), version.to_string()],
        }
    }

    /// The goal that the arguments stand for. `None` for anything else.
    pub fn from_arguments(arguments: &[String]) -> Option<Self> {
        match arguments {
            [goal] if goal == "check" => Some(Self::Check),
            [goal, version] if goal == "install" => {
                ReleaseVersion::parse(version).map(Self::Install)
            }
            _ => None,
        }
    }
}

/// What to fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateRequest {
    /// The address, always HTTPS.
    pub url: String,
    /// The value of the `Accept` header.
    pub accept: &'static str,
    /// The largest body that is read. A longer one is reported as [`UpdateEvent::TooLarge`].
    pub limit: usize,
    /// The size to measure progress against. `None` if no progress is shown.
    pub total: Option<usize>,
}

/// An answer from the network.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpAnswer {
    /// The status code.
    pub status: u16,
    /// The `Location` header.
    pub location: Option<String>,
    /// No requests are left, or the server asks to come back later.
    pub is_rate_limited: bool,
    /// The body. Only read for status 200.
    pub body: Vec<u8>,
}

/// What the update program has to do next.
#[derive(Debug, PartialEq)]
pub enum UpdateStep {
    /// Fetch this. Redirects are not followed.
    Fetch(UpdateRequest),
    /// Check `signature` over [`signed_text`] of `version` and `setup`.
    Verify {
        /// The announced version.
        version: ReleaseVersion,
        /// The downloaded setup file.
        setup: Vec<u8>,
        /// Its signature.
        signature: Vec<u8>,
    },
    /// Ask whether Gesto may be closed now.
    AskUser,
    /// Start the setup file that was verified.
    Install,
    /// Report this and end.
    Done(UpdateResult),
}

/// What came of a step.
#[derive(Debug, PartialEq)]
pub enum UpdateEvent {
    /// The server answered.
    Answered(HttpAnswer),
    /// There was no complete answer.
    Unreachable,
    /// The body is longer than allowed.
    TooLarge,
    /// Whether the signature is genuine.
    Verified(bool),
    /// The user agreed.
    Confirmed,
    /// Whether the setup file was started.
    SetupStarted(bool),
}

/// How it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateResult {
    /// The update check is switched off. Nothing was fetched.
    Off,
    /// There is no newer version.
    UpToDate,
    /// This version is newer.
    Available(ReleaseVersion),
    /// The setup file runs.
    Installing,
    /// It did not work.
    Failed(UpdateFailure),
}

/// Why it did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateFailure {
    /// No connection.
    Unreachable,
    /// GitHub takes no more requests for now.
    RateLimited,
    /// An answer or an order of events that makes no sense.
    Unexpected,
    /// Nothing has been published.
    NoRelease,
    /// The release has no usable setup file or no signature.
    NoSetup,
    /// The latest release is not the announced one, or it is not newer than this Gesto.
    OtherVersion,
    /// More data than announced.
    TooLarge,
    /// The signature does not fit the setup file.
    NotGenuine,
    /// Gesto runs as administrator, which the setup refuses.
    Elevated,
    /// The setup file could not be stored or started.
    CannotStart,
}

/// One check or one installation.
#[derive(Debug)]
pub struct UpdateFlow {
    goal: UpdateGoal,
    running: ReleaseVersion,
    state: State,
}

/// What the flow waits for.
#[derive(Debug)]
enum State {
    Release,
    Download(Download),
    Verifying,
    Asking,
    Starting,
    Ended,
}

/// The signature is fetched first: it is small, and without it the setup file is useless.
#[derive(Debug)]
struct Download {
    version: ReleaseVersion,
    setup: Asset,
    signature: Asset,
    /// The signature, once it is here.
    fetched: Option<Vec<u8>>,
    /// One redirect is followed for each file.
    is_redirected: bool,
}

impl Download {
    /// The file that is fetched now.
    fn asset(&self) -> Asset {
        if self.fetched.is_none() {
            self.signature
        } else {
            self.setup
        }
    }

    /// The request to the server that GitHub gives out files from.
    fn first_request(&self) -> UpdateRequest {
        self.request(format!("{}/assets/{}", api(), self.asset().id))
    }

    fn request(&self, url: String) -> UpdateRequest {
        let size = self.asset().size;
        UpdateRequest {
            url,
            accept: BINARY,
            limit: size,
            total: self.fetched.is_some().then_some(size),
        }
    }
}

impl UpdateFlow {
    /// Begins. With `enabled` off, the first step already ends it, before anything is fetched.
    pub fn start(goal: UpdateGoal, running: ReleaseVersion, enabled: bool) -> (Self, UpdateStep) {
        let (state, step) = if enabled {
            let request = UpdateRequest {
                url: format!("{}/latest", api()),
                accept: JSON,
                limit: MAX_ANSWER,
                total: None,
            };
            (State::Release, UpdateStep::Fetch(request))
        } else {
            (State::Ended, UpdateStep::Done(UpdateResult::Off))
        };
        let flow = Self {
            goal,
            running,
            state,
        };
        (flow, step)
    }

    /// The step after `event`. An event that does not fit ends the flow with a failure.
    pub fn next(&mut self, event: UpdateEvent) -> UpdateStep {
        // Whatever does not set a new state has ended.
        match (std::mem::replace(&mut self.state, State::Ended), event) {
            (State::Release, UpdateEvent::Answered(answer)) => self.released(&answer),
            (State::Release, UpdateEvent::TooLarge) => failed(UpdateFailure::Unexpected),
            (State::Download(download), UpdateEvent::Answered(answer)) => {
                self.downloaded(download, answer)
            }
            (State::Download(_), UpdateEvent::TooLarge) => failed(UpdateFailure::TooLarge),
            (State::Release | State::Download(_), UpdateEvent::Unreachable) => {
                failed(UpdateFailure::Unreachable)
            }
            (State::Verifying, UpdateEvent::Verified(true)) => {
                self.state = State::Asking;
                UpdateStep::AskUser
            }
            (State::Verifying, UpdateEvent::Verified(false)) => failed(UpdateFailure::NotGenuine),
            (State::Asking, UpdateEvent::Confirmed) => {
                self.state = State::Starting;
                UpdateStep::Install
            }
            (State::Starting, UpdateEvent::SetupStarted(true)) => {
                UpdateStep::Done(UpdateResult::Installing)
            }
            (State::Starting, UpdateEvent::SetupStarted(false)) => {
                failed(UpdateFailure::CannotStart)
            }
            _ => failed(UpdateFailure::Unexpected),
        }
    }

    /// The answer about the latest release is here.
    fn released(&mut self, answer: &HttpAnswer) -> UpdateStep {
        let release = match answer.status {
            200 => match release_feed::parse(&answer.body) {
                Feed::Release(release) => release,
                Feed::NoRelease => return failed(UpdateFailure::NoRelease),
                Feed::Invalid => return failed(UpdateFailure::Unexpected),
            },
            404 => return failed(UpdateFailure::NoRelease),
            _ => return failed(refused(answer)),
        };
        let is_newer = release.version > self.running;
        match self.goal {
            UpdateGoal::Check if is_newer => {
                UpdateStep::Done(UpdateResult::Available(release.version))
            }
            UpdateGoal::Check => UpdateStep::Done(UpdateResult::UpToDate),
            UpdateGoal::Install(announced) if !is_newer || release.version != announced => {
                failed(UpdateFailure::OtherVersion)
            }
            UpdateGoal::Install(version) => {
                let (Some(setup), Some(signature)) = (release.setup, release.signature) else {
                    return failed(UpdateFailure::NoSetup);
                };
                self.fetch(Download {
                    version,
                    setup,
                    signature,
                    fetched: None,
                    is_redirected: false,
                })
            }
        }
    }

    fn fetch(&mut self, download: Download) -> UpdateStep {
        let request = download.first_request();
        self.state = State::Download(download);
        UpdateStep::Fetch(request)
    }

    /// A file is here, or the address where it lies.
    fn downloaded(&mut self, mut download: Download, answer: HttpAnswer) -> UpdateStep {
        match answer.status {
            200 if answer.body.len() == download.asset().size => {}
            200 => return failed(UpdateFailure::Unexpected),
            302 => {
                let target = answer.location.filter(|url| is_storage(url));
                let Some(url) = target.filter(|_| !download.is_redirected) else {
                    return failed(UpdateFailure::Unexpected);
                };
                download.is_redirected = true;
                let request = download.request(url);
                self.state = State::Download(download);
                return UpdateStep::Fetch(request);
            }
            _ => return failed(refused(&answer)),
        }
        match download.fetched.take() {
            None => {
                download.fetched = Some(answer.body);
                download.is_redirected = false;
                self.fetch(download)
            }
            Some(signature) => {
                self.state = State::Verifying;
                UpdateStep::Verify {
                    version: download.version,
                    setup: answer.body,
                    signature,
                }
            }
        }
    }
}

fn failed(failure: UpdateFailure) -> UpdateStep {
    UpdateStep::Done(UpdateResult::Failed(failure))
}

/// Why a status other than 200 came.
fn refused(answer: &HttpAnswer) -> UpdateFailure {
    if answer.status == 429 || (answer.status == 403 && answer.is_rate_limited) {
        UpdateFailure::RateLimited
    } else {
        UpdateFailure::Unexpected
    }
}

/// The address of the releases in the interface of GitHub.
fn api() -> String {
    format!("{}/releases", REPOSITORY.replacen(GITHUB, API, 1))
}

/// Whether a redirect leads to a server on which GitHub keeps files: HTTPS, the exact name, no port
/// and no user name.
fn is_storage(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    // Programs disagree about blanks and control characters in addresses, so there must be none.
    if !url.bytes().all(|byte| byte.is_ascii_graphic()) {
        return false;
    }
    let server = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = server;
    STORAGE_HOSTS
        .iter()
        .any(|allowed| host.eq_ignore_ascii_case(allowed))
}

/// The text that is signed for a setup file. It holds the version, so that an old file with a
/// genuine signature cannot pass for a new version. scripts/release signs the same text.
pub fn signed_text(version: ReleaseVersion, sha256: &[u8; 32]) -> String {
    let mut text = format!("Gesto-Setup\n{version}\n");
    for byte in sha256 {
        // Writing to a `String` cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text.push('\n');
    text
}

/// Whether the user has not been told about `found` yet. Only the newest version the user was told
/// about counts, not the highest one: a version that was published briefly and then replaced must
/// not silence the messages about the later ones for good. That `found` is newer than the running
/// version is decided by the caller.
pub fn should_announce(announced: Option<ReleaseVersion>, found: ReleaseVersion) -> bool {
    announced != Some(found)
}

// The largest file must fit into the limit of a request on every platform.
const _: () = assert!(SIGNATURE_LENGTH < MAX_SETUP);

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING: ReleaseVersion = ReleaseVersion::new(0, 2, 0);
    const NEW: ReleaseVersion = ReleaseVersion::new(0, 3, 0);
    const LATEST: &str = "https://api.github.com/repos/paulp143/Gesto-Windows/releases/latest";
    const SETUP_FILE: &[u8] = b"setup";
    const STORAGE: &str = "https://release-assets.githubusercontent.com/file?sig=a%2Fb";

    fn answered(status: u16, body: &[u8]) -> UpdateEvent {
        UpdateEvent::Answered(HttpAnswer {
            status,
            body: body.to_vec(),
            ..HttpAnswer::default()
        })
    }

    fn redirected(location: &str) -> UpdateEvent {
        UpdateEvent::Answered(HttpAnswer {
            status: 302,
            location: Some(location.to_owned()),
            ..HttpAnswer::default()
        })
    }

    fn release(version: &str) -> UpdateEvent {
        let size = SETUP_FILE.len();
        let body = format!(
            r#"{{"tag_name":"v{version}","assets":[
            {{"name":"Gesto-Setup-{version}.exe","id":11,"size":{size},"state":"uploaded"}},
            {{"name":"Gesto-Setup-{version}.exe.sig","id":12,"size":64,"state":"uploaded"}}]}}"#
        );
        answered(200, body.as_bytes())
    }

    fn check() -> UpdateFlow {
        UpdateFlow::start(UpdateGoal::Check, RUNNING, true).0
    }

    fn install() -> UpdateFlow {
        UpdateFlow::start(UpdateGoal::Install(NEW), RUNNING, true).0
    }

    /// The request of a step.
    fn request(step: UpdateStep) -> UpdateRequest {
        match step {
            UpdateStep::Fetch(request) => request,
            other => panic!("no request: {other:?}"),
        }
    }

    /// An installation that has fetched the signature.
    fn with_signature() -> UpdateFlow {
        let mut flow = install();
        flow.next(release("0.3.0"));
        flow.next(answered(200, &[7; 64]));
        flow
    }

    /// An installation that waits for the check of the signature.
    fn verifying() -> UpdateFlow {
        let mut flow = with_signature();
        flow.next(answered(200, SETUP_FILE));
        flow
    }

    #[test]
    fn a_switched_off_check_fetches_nothing() {
        for goal in [UpdateGoal::Check, UpdateGoal::Install(NEW)] {
            let (mut flow, step) = UpdateFlow::start(goal, RUNNING, false);

            assert_eq!(step, UpdateStep::Done(UpdateResult::Off));
            // It cannot be continued either.
            assert_eq!(
                flow.next(release("0.3.0")),
                failed(UpdateFailure::Unexpected)
            );
        }
    }

    #[test]
    fn both_goals_begin_with_the_latest_release() {
        for goal in [UpdateGoal::Check, UpdateGoal::Install(NEW)] {
            let first = request(UpdateFlow::start(goal, RUNNING, true).1);

            assert_eq!(first.url, LATEST);
            assert_eq!(first.accept, "application/vnd.github+json");
            assert_eq!(first.limit, 1024 * 1024);
            assert_eq!(first.total, None);
        }
    }

    #[test]
    fn a_check_compares_the_versions() {
        for (found, result) in [
            ("0.3.0", UpdateResult::Available(NEW)),
            (
                "0.10.0",
                UpdateResult::Available(ReleaseVersion::new(0, 10, 0)),
            ),
            ("0.2.0", UpdateResult::UpToDate),
            ("0.1.0", UpdateResult::UpToDate),
        ] {
            assert_eq!(
                check().next(release(found)),
                UpdateStep::Done(result),
                "{found}"
            );
        }
    }

    #[test]
    fn a_check_does_not_need_a_setup_file() {
        let answer = answered(200, br#"{"tag_name":"v0.3.0"}"#);

        assert_eq!(
            check().next(answer),
            UpdateStep::Done(UpdateResult::Available(NEW))
        );
    }

    #[test]
    fn failures_of_the_first_request_are_told_apart() {
        let limited = UpdateEvent::Answered(HttpAnswer {
            status: 403,
            is_rate_limited: true,
            ..HttpAnswer::default()
        });
        for (event, failure) in [
            (UpdateEvent::Unreachable, UpdateFailure::Unreachable),
            (limited, UpdateFailure::RateLimited),
            (answered(429, b""), UpdateFailure::RateLimited),
            (answered(403, b""), UpdateFailure::Unexpected),
            (answered(404, b""), UpdateFailure::NoRelease),
            (
                answered(200, br#"{"tag_name":"v0.3.0","draft":true}"#),
                UpdateFailure::NoRelease,
            ),
            (answered(200, b"<html>"), UpdateFailure::Unexpected),
            (answered(500, b""), UpdateFailure::Unexpected),
            (redirected(STORAGE), UpdateFailure::Unexpected),
            (UpdateEvent::TooLarge, UpdateFailure::Unexpected),
        ] {
            let text = format!("{event:?}");
            assert_eq!(check().next(event), failed(failure), "{text}");
        }
    }

    #[test]
    fn an_installation_goes_through_every_step() {
        let mut flow = install();

        let signature = request(flow.next(release("0.3.0")));
        assert_eq!(
            signature.url,
            "https://api.github.com/repos/paulp143/Gesto-Windows/releases/assets/12"
        );
        assert_eq!(signature.accept, "application/octet-stream");
        assert_eq!((signature.limit, signature.total), (64, None));
        assert_eq!(request(flow.next(redirected(STORAGE))).url, STORAGE);

        let setup = request(flow.next(answered(200, &[7; 64])));
        assert!(setup.url.ends_with("/releases/assets/11"));
        assert_eq!((setup.limit, setup.total), (5, Some(5)));
        let setup = request(flow.next(redirected(STORAGE)));
        assert_eq!(
            (setup.url.as_str(), setup.limit, setup.total),
            (STORAGE, 5, Some(5))
        );

        assert_eq!(
            flow.next(answered(200, SETUP_FILE)),
            UpdateStep::Verify {
                version: NEW,
                setup: SETUP_FILE.to_vec(),
                signature: vec![7; 64],
            }
        );
        assert_eq!(flow.next(UpdateEvent::Verified(true)), UpdateStep::AskUser);
        assert_eq!(flow.next(UpdateEvent::Confirmed), UpdateStep::Install);
        assert_eq!(
            flow.next(UpdateEvent::SetupStarted(true)),
            UpdateStep::Done(UpdateResult::Installing)
        );
    }

    #[test]
    fn only_the_announced_newer_version_is_installed() {
        for found in ["0.4.0", "0.2.5", "0.2.0", "0.1.0"] {
            assert_eq!(
                install().next(release(found)),
                failed(UpdateFailure::OtherVersion),
                "{found}"
            );
        }
        // Going back is refused even if it was asked for.
        let old = ReleaseVersion::new(0, 1, 0);
        let mut back = UpdateFlow::start(UpdateGoal::Install(old), RUNNING, true).0;
        assert_eq!(
            back.next(release("0.1.0")),
            failed(UpdateFailure::OtherVersion)
        );
    }

    #[test]
    fn a_release_without_setup_or_signature_is_not_installed() {
        let setup = r#"{"name":"Gesto-Setup-0.3.0.exe","id":1,"size":5,"state":"uploaded"}"#;
        for assets in ["", setup] {
            let body = format!(r#"{{"tag_name":"v0.3.0","assets":[{assets}]}}"#);
            assert_eq!(
                install().next(answered(200, body.as_bytes())),
                failed(UpdateFailure::NoSetup)
            );
        }
    }

    #[test]
    fn a_second_redirect_is_refused() {
        let mut flow = install();
        flow.next(release("0.3.0"));
        flow.next(redirected(STORAGE));

        assert_eq!(
            flow.next(redirected(STORAGE)),
            failed(UpdateFailure::Unexpected)
        );
    }

    #[test]
    fn redirects_lead_only_to_the_storage_of_github() {
        for url in [STORAGE, "https://objects.githubusercontent.com/x"] {
            assert!(is_storage(url), "{url}");
        }
        for url in [
            "",
            "http://release-assets.githubusercontent.com/x",
            "https://example.org/x",
            "https://release-assets.githubusercontent.com.example.org/x",
            "https://example.org/release-assets.githubusercontent.com",
            "https://release-assets.githubusercontent.com@example.org/x",
            "https://user@release-assets.githubusercontent.com/x",
            "https://release-assets.githubusercontent.com:8443/x",
            "https://RELEASE-assets.githubusercontent.com:443/x",
            "https://release-assets.githubusercontent.com\\@example.org/x",
            "https://release-assets.githubusercontent.com/a b",
            "https://release-assets.githubusercontent.com/\r\nx",
        ] {
            assert!(!is_storage(url), "{url}");
        }
    }

    #[test]
    fn a_redirect_without_a_target_is_refused() {
        let mut flow = install();
        flow.next(release("0.3.0"));

        assert_eq!(
            flow.next(answered(302, b"")),
            failed(UpdateFailure::Unexpected)
        );
    }

    #[test]
    fn failures_of_a_download_are_told_apart() {
        for (event, failure) in [
            (UpdateEvent::Unreachable, UpdateFailure::Unreachable),
            (UpdateEvent::TooLarge, UpdateFailure::TooLarge),
            (answered(200, b"set"), UpdateFailure::Unexpected),
            (answered(200, b""), UpdateFailure::Unexpected),
            (answered(404, b""), UpdateFailure::Unexpected),
            (answered(429, b""), UpdateFailure::RateLimited),
        ] {
            let text = format!("{event:?}");
            assert_eq!(with_signature().next(event), failed(failure), "{text}");
        }
    }

    #[test]
    fn a_wrong_signature_is_never_installed() {
        let mut flow = verifying();

        assert_eq!(
            flow.next(UpdateEvent::Verified(false)),
            failed(UpdateFailure::NotGenuine)
        );
        assert_eq!(
            flow.next(UpdateEvent::Confirmed),
            failed(UpdateFailure::Unexpected)
        );
    }

    #[test]
    fn a_confirmation_does_not_replace_the_check_of_the_signature() {
        assert_eq!(
            verifying().next(UpdateEvent::Confirmed),
            failed(UpdateFailure::Unexpected)
        );
        assert_eq!(
            with_signature().next(UpdateEvent::Verified(true)),
            failed(UpdateFailure::Unexpected)
        );
    }

    #[test]
    fn a_setup_that_does_not_start_is_reported() {
        let mut flow = verifying();
        flow.next(UpdateEvent::Verified(true));
        flow.next(UpdateEvent::Confirmed);

        assert_eq!(
            flow.next(UpdateEvent::SetupStarted(false)),
            failed(UpdateFailure::CannotStart)
        );
    }

    #[test]
    fn goals_survive_the_command_line() {
        for goal in [UpdateGoal::Check, UpdateGoal::Install(NEW)] {
            assert_eq!(UpdateGoal::from_arguments(&goal.arguments()), Some(goal));
        }
        for arguments in [
            &[][..],
            &["install"],
            &["install", "0.3"],
            &["check", "x"],
            &["x"],
        ] {
            let arguments: Vec<String> = arguments.iter().map(|text| (*text).to_owned()).collect();
            assert_eq!(UpdateGoal::from_arguments(&arguments), None);
        }
    }

    #[test]
    fn the_signed_text_names_version_and_hash() {
        let mut hash = [0; 32];
        hash[0] = 0xAB;
        hash[31] = 0x01;

        let expected = format!("Gesto-Setup\n0.3.0\nab{}01\n", "00".repeat(30));
        assert_eq!(signed_text(NEW, &hash), expected);
    }

    #[test]
    fn a_version_is_announced_once() {
        assert!(should_announce(None, NEW));
        assert!(should_announce(Some(RUNNING), NEW));
        assert!(!should_announce(Some(NEW), NEW));
        assert!(should_announce(Some(ReleaseVersion::new(0, 4, 0)), NEW));
    }

    #[test]
    fn the_page_of_the_latest_release_belongs_to_this_repository() {
        assert_eq!(
            LATEST_RELEASE_PAGE,
            "https://github.com/paulp143/Gesto-Windows/releases/latest"
        );
    }
}
