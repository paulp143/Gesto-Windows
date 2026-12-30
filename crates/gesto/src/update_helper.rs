//! Starts the update helper and passes on what it reports. The helper has all network code, and it
//! ends as soon as its input is closed.

use std::io::{self, BufRead, BufReader, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::thread;

use gesto_core::{CONFIRM, UpdateFailure, UpdateGoal, UpdateMessage, UpdateResult};

/// The program that asks GitHub. It lies next to `gesto.exe`.
pub const UPDATE_PROGRAM: &str = "gesto-update.exe";

/// A running helper. Dropping it closes the input of the helper, which ends whatever it does.
#[derive(Debug)]
pub struct UpdateHelper {
    input: ChildStdin,
}

impl UpdateHelper {
    /// Tells the helper that the user agreed to close Gesto.
    pub fn confirm(&mut self) -> io::Result<()> {
        writeln!(self.input, "{CONFIRM}")?;
        self.input.flush()
    }

    /// Starts the helper. `report` runs on a thread of its own for every message. The last one is
    /// always a result, also if the helper ends without one or is dropped.
    pub fn start(
        goal: UpdateGoal,
        report: impl Fn(UpdateMessage) + Send + 'static,
    ) -> io::Result<Self> {
        let program = std::env::current_exe()?.with_file_name(UPDATE_PROGRAM);
        let mut command = Command::new(program);
        command.args(goal.arguments());
        Self::run(command, report)
    }

    fn run(
        mut command: Command,
        report: impl Fn(UpdateMessage) + Send + 'static,
    ) -> io::Result<Self> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let missing = || io::Error::other("the helper has no pipes");
        let input = child.stdin.take().ok_or_else(missing)?;
        let output = child.stdout.take().ok_or_else(missing)?;
        thread::Builder::new()
            .name("update helper".to_owned())
            .spawn(move || {
                let mut has_result = false;
                for line in BufReader::new(output).lines() {
                    let Ok(line) = line else {
                        break;
                    };
                    // Lines that are no message are passed over.
                    if let Some(message) = UpdateMessage::parse(&line) {
                        has_result |= matches!(message, UpdateMessage::Result(_));
                        report(message);
                    }
                }
                if !has_result {
                    let failure = UpdateResult::Failed(UpdateFailure::Unexpected);
                    report(UpdateMessage::Result(failure));
                }
                // The output is closed, so the helper is ending.
                let _ = child.wait();
            })?;
        Ok(Self { input })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
    use std::time::Duration;

    use super::*;

    /// Tells the test below what to do as the child.
    const ROLE: &str = "GESTO_TEST_UPDATE_HELPER";
    /// How long a test waits for something that must come.
    const EXPECTED: Duration = Duration::from_secs(30);

    /// Does nothing in a normal test run. As the child it stands in for the helper.
    #[test]
    fn stand_in() {
        match std::env::var(ROLE).as_deref() {
            Ok("result") => {
                writeln!(io::stdout(), "\nnoise\nresult up-to-date").expect("the line is written");
            }
            Ok("wait") => {
                let _ = io::stdin().read_to_end(&mut Vec::new());
            }
            Ok("confirm") => {
                let mut line = String::new();
                io::stdin().read_line(&mut line).expect("a line arrives");
                if line == format!("{CONFIRM}\n") {
                    writeln!(io::stdout(), "\nresult installing").expect("the line is written");
                }
            }
            _ => {}
        }
    }

    fn start(role: &str) -> (UpdateHelper, Receiver<UpdateMessage>) {
        let mut command = Command::new(std::env::current_exe().expect("the running program"));
        command
            .args(["--exact", "update_helper::tests::stand_in", "--nocapture"])
            .env(ROLE, role);
        let (sender, messages) = mpsc::channel();
        let helper = UpdateHelper::run(command, move |message| {
            let _ = sender.send(message);
        })
        .expect("the helper starts");
        (helper, messages)
    }

    const NO_RESULT: UpdateMessage =
        UpdateMessage::Result(UpdateResult::Failed(UpdateFailure::Unexpected));

    #[test]
    fn a_result_is_passed_on_and_is_the_last_message() {
        let (_helper, messages) = start("result");

        assert_eq!(
            messages.recv_timeout(EXPECTED),
            Ok(UpdateMessage::Result(UpdateResult::UpToDate))
        );
        assert_eq!(
            messages.recv_timeout(EXPECTED),
            Err(RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn a_helper_that_ends_without_a_result_is_a_failure() {
        let (_helper, messages) = start("nothing");

        assert_eq!(messages.recv_timeout(EXPECTED), Ok(NO_RESULT));
    }

    #[test]
    fn dropping_the_helper_ends_it() {
        let (helper, messages) = start("wait");
        assert_eq!(
            messages.recv_timeout(Duration::from_millis(500)),
            Err(RecvTimeoutError::Timeout)
        );

        drop(helper);

        assert_eq!(messages.recv_timeout(EXPECTED), Ok(NO_RESULT));
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let command = Command::new("gesto-there-is-no-such-program");

        assert!(UpdateHelper::run(command, |_| {}).is_err());
    }

    #[test]
    fn the_helper_hears_that_the_user_agreed() {
        let (mut helper, messages) = start("confirm");

        helper.confirm().expect("the helper listens");

        assert_eq!(
            messages.recv_timeout(EXPECTED),
            Ok(UpdateMessage::Result(UpdateResult::Installing))
        );
    }
}
