//! One run of the helper: it carries out the steps that the core decides.

use std::io::{self, Write};
use std::process::ExitCode;
use std::thread;

use gesto::settings_folder::SettingsFolder;
use gesto_core::{
    Loader, ReleaseVersion, UpdateEvent, UpdateFlow, UpdateGoal, UpdateMessage, UpdateResult,
    UpdateStep,
};
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

use crate::http::{self, FetchError};

/// Works towards `goal` and writes the result as one line. If the program that started the helper
/// ends or closes the input, the helper ends at once.
pub fn run(goal: UpdateGoal) -> ExitCode {
    if end_with_input().is_err() {
        return ExitCode::FAILURE;
    }
    // Read here as well, so that nothing is ever sent while the user has it switched off.
    let enabled = SettingsFolder::locate().is_ok_and(|folder| is_enabled(&folder));
    let (mut flow, mut step) = UpdateFlow::start(goal, ReleaseVersion::RUNNING, enabled);
    loop {
        step = match step {
            UpdateStep::Fetch(request) => flow.next(match http::get(&request) {
                Ok(answer) => UpdateEvent::Answered(answer),
                Err(FetchError::Unreachable) => UpdateEvent::Unreachable,
                Err(FetchError::TooLarge) => UpdateEvent::TooLarge,
            }),
            // Only a check runs so far, and it never gets here. An event that does not fit ends it.
            UpdateStep::Verify { .. } | UpdateStep::AskUser | UpdateStep::Install => {
                flow.next(UpdateEvent::SetupStarted(false))
            }
            UpdateStep::Done(result) => return report(result),
        };
    }
}

/// Whether the user has switched update checks on. A file that cannot be used counts as off.
fn is_enabled(folder: &SettingsFolder) -> bool {
    let (loader, _) = Loader::start(folder.read());
    loader.view().checks_for_updates
}

fn report(result: UpdateResult) -> ExitCode {
    let mut output = io::stdout();
    let written = writeln!(output, "{}", UpdateMessage::Result(result));
    if written.and_then(|()| output.flush()).is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Ends the process as soon as its input is closed, whatever the other threads are doing.
fn end_with_input() -> io::Result<()> {
    thread::Builder::new()
        .name("input".to_owned())
        .spawn(|| {
            // Nothing is expected, so what arrives is dropped. An error counts as closed.
            let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
            // SAFETY: Has no preconditions.
            let process = unsafe { GetCurrentProcess() };
            // Not `std::process::exit`: that runs clean-up code of the system libraries, which may
            // wait for the thread that is in the middle of a request.
            // SAFETY: The handle stands for this process. There is nothing to save or release.
            let _ = unsafe { TerminateProcess(process, 1) };
        })
        .map(drop)
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::net::{TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};
    use std::{env, fs};

    use gesto_core::UpdateRequest;

    use super::*;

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
        end_with_input().expect("the input is watched");
        let request = UpdateRequest {
            url: String::new(),
            accept: "*/*",
            limit: 1,
            total: None,
        };
        let _ = http::fetch("127.0.0.1", port.parse().expect("a port"), "/", &request);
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
