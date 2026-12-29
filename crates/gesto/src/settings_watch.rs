//! Tells the settings window that something it shows changed outside of it: the settings files or
//! the entry that starts Gesto at login. It waits for Windows to report a change and never polls.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::System::Threading::{INFINITE, WaitForMultipleObjects};

use crate::autostart::AutostartWatch;
use crate::folder_watch::FolderWatch;

/// How long to wait after the first change, because saving a file reports several of them.
const SETTLE: Duration = Duration::from_millis(150);

/// A thread that waits for changes of the settings folder. It ends with the program, or once the
/// folder can no longer be watched.
pub struct SettingsWatch {
    thread: JoinHandle<()>,
}

impl SettingsWatch {
    /// Watches `folder`. `changed` runs on the watching thread, a moment after a change. Fails if
    /// the folder does not exist.
    pub fn start(folder: PathBuf, changed: impl Fn() + Send + 'static) -> io::Result<Self> {
        let (started, outcome) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("settings watch".to_owned())
            .spawn(move || {
                // Created here, because a handle cannot be passed to another thread.
                let watch = match FolderWatch::new(&folder) {
                    Ok(watch) => watch,
                    Err(error) => {
                        let _ = started.send(Err(error));
                        return;
                    }
                };
                let _ = started.send(Ok(()));
                // Without it only a change made at the tray meanwhile is shown late.
                report_changes(&watch, AutostartWatch::new().ok(), &changed);
            })?;
        outcome.recv().map_err(io::Error::other)??;
        Ok(Self { thread })
    }

    /// `false` once the folder can no longer be watched, for example because it was deleted.
    pub fn is_running(&self) -> bool {
        !self.thread.is_finished()
    }
}

/// Returns once the folder can no longer be watched.
fn report_changes(folder: &FolderWatch, mut login: Option<AutostartWatch>, changed: &impl Fn()) {
    loop {
        let mut handles = vec![folder.handle()];
        handles.extend(login.as_ref().map(AutostartWatch::handle));
        // SAFETY: The handles are open for as long as `folder` and `login` live.
        let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        let by_folder = woken == WAIT_OBJECT_0;
        let by_login = login.is_some() && woken.0 == WAIT_OBJECT_0.0 + 1;
        if !by_folder && !by_login {
            return;
        }
        thread::sleep(SETTLE);
        // Armed before the report, so that a change during the reading is seen as well.
        let is_armed = by_login || folder.rearm().is_ok();
        if by_login && login.as_ref().is_some_and(|login| login.rearm().is_err()) {
            login = None;
        }
        changed();
        if !is_armed {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// How long a test waits for a change that must come.
    const EXPECTED: Duration = Duration::from_secs(5);

    /// A folder for one test, removed again when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "gesto-settings-watch-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("the temporary folder can be created");
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn every_change_is_reported() {
        let scratch = Scratch::new("change");
        let (sender, changes) = mpsc::channel();
        let watch = SettingsWatch::start(scratch.0.clone(), move || {
            let _ = sender.send(());
        })
        .expect("the folder is watched");

        for text in ["{}", "{\"gesturesEnabled\": false}"] {
            // Reports of the change before are taken out first.
            while changes.recv_timeout(SETTLE * 4).is_ok() {}
            fs::write(scratch.0.join("settings.json"), text).expect("the file is written");

            changes
                .recv_timeout(EXPECTED)
                .expect("the change is reported");
        }
        assert!(watch.is_running());
    }

    #[test]
    fn folder_that_does_not_exist_cannot_be_watched() {
        let scratch = Scratch::new("missing");

        assert!(SettingsWatch::start(scratch.0.join("absent"), || {}).is_err());
    }
}
