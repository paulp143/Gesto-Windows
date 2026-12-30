//! Carries out the steps that the core decides, and talks to the program that started this one.

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use gesto::elevation::is_elevated_by_user;
use gesto::settings_folder::SettingsFolder;
use gesto_core::{
    CONFIRM, Loader, ReleaseVersion, UpdateEvent, UpdateFailure, UpdateFlow, UpdateGoal,
    UpdateMessage, UpdateRequest, UpdateResult, UpdateStep,
};

use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

use crate::http::{self, FetchError};
use crate::setup;
use crate::signature::{PublicKey, is_genuine};

/// Runs until the goal is reached or fails. If the input closes before the user has agreed, the
/// process ends at once. Nothing has been written to the disk by then.
pub fn run(goal: UpdateGoal) -> ExitCode {
    let Ok(confirmations) = listen() else {
        // Without it nothing could be cancelled.
        return ExitCode::FAILURE;
    };
    // Read here as well, not only by the caller: off means no network.
    let enabled = SettingsFolder::locate().is_ok_and(|folder| is_enabled(&folder));
    if enabled && matches!(goal, UpdateGoal::Install(_)) && is_elevated_by_user() {
        let failure = UpdateResult::Failed(UpdateFailure::Elevated);
        say(UpdateMessage::Result(failure));
        return ExitCode::SUCCESS;
    }
    let (mut flow, mut step) = UpdateFlow::start(goal, ReleaseVersion::RUNNING, enabled);
    // The setup file whose signature was checked.
    let mut checked = None;
    loop {
        let event = match step {
            UpdateStep::Fetch(request) => fetch(&request),
            UpdateStep::Verify {
                version,
                setup,
                signature,
            } => {
                say(UpdateMessage::Verifying);
                let genuine = PublicKey::shipped()
                    .is_some_and(|key| is_genuine(&key, version, &setup, &signature));
                if genuine {
                    checked = Some((version, setup));
                }
                UpdateEvent::Verified(genuine)
            }
            UpdateStep::AskUser => {
                say(UpdateMessage::Confirm);
                if confirmations.recv().is_err() {
                    return ExitCode::SUCCESS;
                }
                UpdateEvent::Confirmed
            }
            UpdateStep::Install => {
                let started = checked
                    .as_ref()
                    .is_some_and(|(version, setup)| setup::start(*version, setup).is_ok());
                UpdateEvent::SetupStarted(started)
            }
            UpdateStep::Done(result) => {
                say(UpdateMessage::Result(result));
                return ExitCode::SUCCESS;
            }
        };
        step = flow.next(event);
    }
}

/// Reads the input on a thread of its own. Its end cancels everything. After the user has agreed
/// nothing is read any more, because the setup closes the window that holds the other end.
fn listen() -> io::Result<Receiver<()>> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("input".to_owned())
        .spawn(move || {
            for line in io::stdin().lines() {
                match line {
                    Ok(line) if line == CONFIRM => {
                        // Nobody receives it if the process is ending.
                        let _ = sender.send(());
                        return;
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            end_now();
        })?;
    Ok(receiver)
}

/// Ends the process, whatever the other threads are doing.
fn end_now() {
    // SAFETY: Has no preconditions.
    let process = unsafe { GetCurrentProcess() };
    // Not `std::process::exit`: that runs clean-up code of the system libraries, which may wait for
    // the thread that is in the middle of a request.
    // SAFETY: The handle stands for this process. There is nothing to save or release.
    let _ = unsafe { TerminateProcess(process, 1) };
}

/// Whether the user has switched update checks on. A file that cannot be used counts as off.
fn is_enabled(folder: &SettingsFolder) -> bool {
    let (loader, _) = Loader::start(folder.read());
    loader.view().checks_for_updates
}

/// Fetches, and reports each full percent once.
fn fetch(request: &UpdateRequest) -> UpdateEvent {
    let mut last = None;
    let answer = http::get(request, |received| {
        let Some(total) = request.total else {
            return;
        };
        let percent = percent(received, total);
        if last != Some(percent) {
            last = Some(percent);
            say(UpdateMessage::Progress(percent));
        }
    });
    match answer {
        Ok(answer) => UpdateEvent::Answered(answer),
        Err(FetchError::Unreachable) => UpdateEvent::Unreachable,
        Err(FetchError::TooLarge) => UpdateEvent::TooLarge,
    }
}

fn percent(received: usize, total: usize) -> u8 {
    let percent = received.saturating_mul(100) / total.max(1);
    u8::try_from(percent.min(100)).unwrap_or(100)
}

/// Tells the program that started this one. If it is gone, the closed input ends this one too.
fn say(message: UpdateMessage) {
    let mut output = io::stdout().lock();
    let _ = writeln!(output, "{message}").and_then(|()| output.flush());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_stays_between_0_and_100() {
        assert_eq!(percent(0, 200), 0);
        assert_eq!(percent(199, 200), 99);
        assert_eq!(percent(200, 200), 100);
        assert_eq!(percent(300, 200), 100);
        assert_eq!(percent(0, 0), 0);
    }

    use std::io::Read;
    use std::net::{TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};
    use std::{env, fs};

    use gesto_core::UpdateRequest;

    /// Tells the test below that it runs as the child, and where the silent server listens.
    const PORT: &str = "GESTO_TEST_SILENT_SERVER";

    /// Waits for `ready`, at most `limit`.
    fn wait_for<T>(limit: Duration, mut ready: impl FnMut() -> Option<T>) -> Option<T> {
        let started = Instant::now();
        loop {
            if let Some(value) = ready() {
                return Some(value);
            }
            if started.elapsed() > limit {
                return None;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn has_ended(child: &mut Child) -> Option<()> {
        child
            .try_wait()
            .expect("the child can be asked")
            .map(|_| ())
    }

    /// Does nothing in a normal test run. As the child it waits for a server that never answers.
    #[test]
    fn child_that_waits_for_an_answer() {
        let Ok(port) = env::var(PORT) else {
            return;
        };
        let _confirmations = listen().expect("the input is watched");
        let request = UpdateRequest {
            url: String::new(),
            accept: "*/*",
            limit: 1,
            total: None,
        };
        let _ = http::fetch(
            "127.0.0.1",
            port.parse().expect("a port"),
            "/",
            &request,
            |_| {},
        );
    }

    #[test]
    fn closing_the_input_ends_a_request_that_waits() {
        let server = TcpListener::bind("127.0.0.1:0").expect("a free port");
        server
            .set_nonblocking(true)
            .expect("accepting can be polled");
        let port = server.local_addr().expect("the port is known").port();
        let mut child = Command::new(env::current_exe().expect("the running program is known"))
            .args(["--exact", "run::tests::child_that_waits_for_an_answer"])
            .env(PORT, port.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the child starts");

        let connection: Option<TcpStream> = wait_for(Duration::from_secs(60), || {
            server.accept().ok().map(|(stream, _)| stream)
        });
        // The first byte of the greeting shows that the child is inside the request.
        let greeted = connection.as_ref().is_some_and(|mut stream| {
            stream.set_nonblocking(false).is_ok()
                && stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .is_ok()
                && stream.read_exact(&mut [0]).is_ok()
        });
        let was_running = has_ended(&mut child).is_none();
        drop(child.stdin.take());
        // Far below the time limits of the request.
        let ended = wait_for(Duration::from_secs(5), || has_ended(&mut child)).is_some();
        let _ = child.kill();
        let _ = child.wait();

        assert!(greeted, "the child never sent its request");
        assert!(was_running, "the child ended by itself");
        assert!(ended, "the child still waits for the answer");
    }

    #[test]
    fn only_a_usable_file_switches_the_check_on() {
        let path = env::temp_dir().join(format!("gesto-update-switch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the temporary folder can be created");
        let folder = SettingsFolder::at(PathBuf::from(&path));

        let missing = is_enabled(&folder);
        let mut results = Vec::new();
        for text in ["{}", "{", r#"{"checksForUpdates":true}"#] {
            fs::write(path.join("settings.json"), text).expect("the file is written");
            results.push(is_enabled(&folder));
        }
        let _ = fs::remove_dir_all(&path);

        assert!(!missing);
        assert_eq!(results, [false, false, true]);
    }
}
