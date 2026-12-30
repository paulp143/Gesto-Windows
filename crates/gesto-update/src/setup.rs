//! Starts a verified setup file, and cleans up when it has ended.
//!
//! The file is checked in memory and has to be on the disk to be started. In between nobody may
//! exchange it. A program that already runs with the rights of the user could replace Gesto itself
//! just as well; this does not protect against it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use gesto::tray_menu::Language;
use gesto::{message_box, private_file, web_page};
use gesto_core::{LATEST_RELEASE_PAGE, ReleaseVersion};

/// How the setup runs: without questions, but with a window that shows the progress.
/// installer/gesto.iss knows `GestoUpdate`: it then starts Gesto and calls `finish`.
pub const ARGUMENTS: [&str; 6] = [
    "/SP-",
    "/SILENT",
    "/SUPPRESSMSGBOXES",
    "/NOCANCEL",
    "/NORESTART",
    "/GestoUpdate=1",
];
/// `FILE_SHARE_READ`: others may read the file, but not write, rename or delete it.
const SHARE_READ: u32 = 1;
/// How often `finish` tries to delete the folder. The setup ends a moment after calling it.
const ATTEMPTS: u32 = 40;
const PAUSE: Duration = Duration::from_millis(250);

/// Where the setup file lies. scripts/test-installer.ps1 knows the name.
fn folder() -> PathBuf {
    std::env::temp_dir().join("Gesto-Update")
}

/// Stores the verified file `setup` and starts it.
pub fn start(version: ReleaseVersion, setup: &[u8]) -> io::Result<()> {
    let folder = folder();
    let started = place(&folder, &format!("Gesto-Setup-{version}.exe"), setup).and_then(
        |(program, _guard)| {
            // The guard lives until the program runs. From then on Windows itself protects the file.
            Command::new(program)
                .args(ARGUMENTS)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        },
    );
    match started {
        // It goes on by itself, so nobody waits for it.
        Ok(_) => Ok(()),
        Err(error) => {
            let _ = remove(&folder);
            Err(error)
        }
    }
}

/// Writes `setup` to a new folder that only the user may enter, and keeps others from changing it
/// as long as the returned file is open. What lies there then is compared with `setup`.
fn place(folder: &Path, name: &str, setup: &[u8]) -> io::Result<(PathBuf, File)> {
    // Whatever is there may come from an update that was cut off, or from somebody else.
    remove(folder)?;
    private_file::create_new_folder(folder)?;
    let path = folder.join(name);
    private_file::write(&path, setup)?;
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(&path)?;
    let mut written = Vec::with_capacity(setup.len());
    file.read_to_end(&mut written)?;
    if written != setup {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((path, file))
}

/// Deletes the folder with everything in it. A missing one is fine. A link is removed without
/// following it.
fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Called by the setup when it ends: deletes its file, and tells the user if it failed. It uses no
/// network.
pub fn finish(outcome: Outcome, language: Language) {
    remove_when_free(&folder());
    let text = match outcome {
        Outcome::Installed => return,
        Outcome::Failed => failure_text(language),
        Outcome::Incomplete => incomplete_text(language),
    };
    // A page that does not open leaves the user with the message, which says enough.
    if message_box::ask(text) {
        let _ = web_page::open(LATEST_RELEASE_PAGE);
    }
}

/// How the setup ended, as the setup reports it to `finish`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The new version is in place.
    Installed,
    /// The setup started to write the files and ended before all were in place.
    Incomplete,
    /// It ended before anything was replaced, or the argument is unknown.
    Failed,
}

impl Outcome {
    /// The outcome that the argument names. Anything unknown counts as a failure.
    pub fn from_argument(argument: &str) -> Self {
        match argument {
            "ok" => Self::Installed,
            "incomplete" => Self::Incomplete,
            _ => Self::Failed,
        }
    }
}

/// The setup file cannot be deleted while it runs. Gives up after ten seconds; the next update
/// deletes the folder then.
fn remove_when_free(folder: &Path) {
    for _ in 0..ATTEMPTS {
        if remove(folder).is_ok() {
            return;
        }
        thread::sleep(PAUSE);
    }
}

fn incomplete_text(language: Language) -> &'static str {
    language.pick(
        "Das Update wurde nicht vollständig installiert. Lade das Setup von der Release-Seite und führe es aus. Jetzt öffnen?",
        "The update was not installed completely. Download the setup from the release page and run it. Open it now?",
    )
}

fn failure_text(language: Language) -> &'static str {
    language.pick(
        "Gesto wurde nicht aktualisiert. Es bleibt bei der bisherigen Version.\n\nVielleicht läuft Gesto als Administrator, oder eine Meldung von Gesto ist noch offen.\n\nSeite mit dem Download öffnen?",
        "Gesto was not updated. The previous version stays.\n\nGesto may be running as administrator, or a message from Gesto may still be open.\n\nOpen the download page?",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for one test, removed again by `Scratch::drop`. It does not exist at first.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("gesto-update-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_file_cannot_be_exchanged_while_it_is_guarded() {
        let scratch = Scratch::new("guard");
        let (path, guard) = place(&scratch.0, "setup.exe", b"genuine").expect("it is stored");

        assert!(fs::write(&path, b"other").is_err());
        assert!(fs::remove_file(&path).is_err());
        assert!(fs::rename(&path, scratch.0.join("moved.exe")).is_err());
        assert!(fs::rename(&scratch.0, scratch.0.with_extension("moved")).is_err());
        assert_eq!(fs::read(&path).expect("reading is allowed"), b"genuine");

        drop(guard);
        assert!(fs::write(&path, b"other").is_ok());
    }

    #[test]
    fn leftovers_are_removed_first() {
        let scratch = Scratch::new("leftovers");
        fs::create_dir_all(scratch.0.join("inner")).expect("the folder can be made");
        fs::write(scratch.0.join("version.dll"), b"x").expect("the file can be written");

        let (path, _guard) = place(&scratch.0, "setup.exe", b"genuine").expect("it is stored");

        let names: Vec<_> = fs::read_dir(&scratch.0)
            .expect("the folder can be read")
            .map(|entry| entry.expect("an entry").path())
            .collect();
        assert_eq!(names, [path]);
    }

    #[test]
    fn a_guarded_program_can_be_started() {
        let scratch = Scratch::new("start");
        let windows = std::env::var_os("WINDIR").expect("Windows names its folder");
        let program = fs::read(Path::new(&windows).join(r"System32\whoami.exe"))
            .expect("the program can be read");
        let (path, _guard) = place(&scratch.0, "setup.exe", &program).expect("it is stored");

        let ended = Command::new(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        assert!(ended.is_ok(), "{ended:?}");
    }

    #[test]
    fn a_missing_folder_counts_as_removed() {
        let scratch = Scratch::new("missing");

        assert!(remove(&scratch.0).is_ok());
    }

    #[test]
    fn the_setup_asks_nothing_and_knows_that_it_is_an_update() {
        assert!(ARGUMENTS.contains(&"/SILENT"));
        assert!(ARGUMENTS.contains(&"/GestoUpdate=1"));
        // It would hide the progress as well.
        assert!(!ARGUMENTS.contains(&"/VERYSILENT"));
    }

    #[test]
    fn the_outcome_is_read_from_the_argument() {
        assert_eq!(Outcome::from_argument("ok"), Outcome::Installed);
        assert_eq!(Outcome::from_argument("incomplete"), Outcome::Incomplete);
        assert_eq!(Outcome::from_argument("failed"), Outcome::Failed);
        assert_eq!(Outcome::from_argument("anything else"), Outcome::Failed);
    }
}
