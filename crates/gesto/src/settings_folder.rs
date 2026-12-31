//! The folder with `settings.json` and the load report, `%APPDATA%\Gesto`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gesto_core::{FileState, Files, LoadReport, Rewrite};
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::CoTaskMemFree;

use windows::Win32::UI::Shell::{
    FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, PWSTR, w};

/// The UTF-16 text of `path`, NUL-terminated.
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

use crate::private_file;

/// The file the user edits.
const SETTINGS_FILE: &str = "settings.json";

/// The folder of profile files, next to the settings.
const PROFILES_FOLDER: &str = "profiles";

/// Where a broken settings file is kept when Gesto writes a new one over it.
const INVALID_FILE: &str = "settings.json.invalid";

/// What the last load found, written next to the settings. Replaced on every write.
const REPORT_FILE: &str = "load-report.txt";

/// The folder that holds the settings. Its path is fixed by Windows.
pub struct SettingsFolder {
    path: PathBuf,
}

impl SettingsFolder {
    /// The `Gesto` folder in the roaming application data of the user, created if it is missing.
    pub fn locate() -> io::Result<Self> {
        let folder = Self::at(roaming_app_data()?.join("Gesto"));
        private_file::create_folder(&folder.path)?;
        Ok(folder)
    }

    /// The folder at `path`. Nothing is created.
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// Creates the folder if it is missing.
    pub fn create(&self) -> io::Result<()> {
        private_file::create_folder(&self.path)
    }

    /// Opens the folder in Explorer. It is created first if it has been deleted.
    pub fn open(&self) -> io::Result<()> {
        private_file::create_folder(&self.path)?;
        let folder = wide(&self.path);
        // SAFETY: `folder` and the verb are NUL-terminated wide strings that live across the call,
        // and the other arguments are optional and not used.
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(folder.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // Windows returns a value above 32 when the folder was opened.
        if result.0 as isize > 32 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// The folder itself.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads `settings.json`. A missing file counts as deleted, and a file that cannot be read as
    /// text is reported as such.
    pub fn read(&self) -> Files {
        Files {
            settings: read_file(&self.path.join(SETTINGS_FILE)),
            profiles: self.read_profiles(),
        }
    }

    /// The `.json` files directly in the `profiles` folder, sorted by name. A missing folder has
    /// no files.
    fn read_profiles(&self) -> Vec<(String, FileState)> {
        let Ok(entries) = fs::read_dir(self.path.join(PROFILES_FOLDER)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| {
                Path::new(name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            })
            .collect();
        names.sort();
        names
            .into_iter()
            .map(|name| {
                let state = read_file(&self.path.join(PROFILES_FOLDER).join(&name));
                (name, state)
            })
            .collect()
    }

    /// Saves a changed settings file. A broken file is kept as `settings.json.invalid` first. If
    /// anything fails, the file on disk stays as it was.
    pub fn save(&self, rewrite: &Rewrite) -> io::Result<()> {
        let path = self.path.join(SETTINGS_FILE);
        if rewrite.keep_invalid {
            match fs::read(&path) {
                Ok(old) => private_file::write(&self.path.join(INVALID_FILE), &old)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        private_file::write(&path, rewrite.text.as_bytes())
    }

    /// Replaces the load report with `report`.
    pub fn write_report(&self, report: &LoadReport) -> io::Result<()> {
        private_file::write(&self.path.join(REPORT_FILE), report.to_string().as_bytes())
    }

    /// Whether Gesto has never run with this folder. Every version writes the load report at every
    /// start, so ask before that.
    pub fn is_first_start(&self) -> bool {
        // An error other than a missing file does not make a new user.
        matches!(self.path.join(REPORT_FILE).try_exists(), Ok(false))
    }
}

fn read_file(path: &Path) -> FileState {
    match fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => FileState::Text(text),
            Err(_) => FileState::NotUtf8,
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => FileState::Missing,
        Err(_) => FileState::Unreadable,
    }
}

/// The roaming application data folder of the user, `%APPDATA%`.
fn roaming_app_data() -> io::Result<PathBuf> {
    // SAFETY: `FOLDERID_RoamingAppData` is a constant GUID, the flag is a constant, and no token
    // is passed, which means the current user. The returned string is freed below.
    let text = unsafe { SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, None) }
        .map_err(io::Error::other)?;
    // SAFETY: the string is NUL-terminated, and it was allocated by SHGetKnownFolderPath.
    let path = unsafe { text.to_string() };
    free(text);
    path.map(PathBuf::from).map_err(io::Error::other)
}

fn free(text: PWSTR) {
    // SAFETY: the string was allocated by SHGetKnownFolderPath with the task allocator, and it is
    // freed exactly once, by this function.
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
}

/// The code to show for an I/O error: that of Windows if it has one, wrapped the way the
/// `HRESULT_FROM_WIN32` macro does it, or a generic failure.
pub fn error_code(error: &io::Error) -> i32 {
    const FACILITY_WIN32: i32 = 0x8007_0000_u32 as i32;
    match error.raw_os_error() {
        Some(code) if code > 0 => FACILITY_WIN32 | (code & 0xFFFF),
        _ => E_FAIL.0,
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use gesto_core::{LoadReport, Problem};

    use super::*;

    /// A folder for one test, removed again when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "gesto-settings-folder-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("the temporary folder can be created");
            Self(path)
        }

        fn folder(&self) -> SettingsFolder {
            SettingsFolder::at(self.0.clone())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_settings_file_is_missing() {
        let scratch = Scratch::new("missing");

        assert_eq!(scratch.folder().read().settings, FileState::Missing);
    }

    #[test]
    fn valid_settings_file_is_read_as_text() {
        let scratch = Scratch::new("text");
        fs::write(scratch.0.join(SETTINGS_FILE), "{}").expect("the file is written");

        assert_eq!(
            scratch.folder().read().settings,
            FileState::Text("{}".to_owned())
        );
    }

    #[test]
    fn settings_file_that_is_not_utf_8_is_reported_as_such() {
        let scratch = Scratch::new("not-utf8");
        fs::write(scratch.0.join(SETTINGS_FILE), [0xFF, 0xFE, 0x00]).expect("the file is written");

        assert_eq!(scratch.folder().read().settings, FileState::NotUtf8);
    }

    #[test]
    fn locked_settings_file_is_unreadable() {
        let scratch = Scratch::new("locked");
        let file = scratch.0.join(SETTINGS_FILE);
        fs::write(&file, "{}").expect("the file is written");
        // Opened without any sharing, so that reading it fails.
        let _held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&file)
            .expect("the file is opened");

        assert_eq!(scratch.folder().read().settings, FileState::Unreadable);
    }

    #[test]
    fn report_is_written_next_to_the_settings() {
        let scratch = Scratch::new("report");
        let report = LoadReport::new(vec![Problem::new(
            SETTINGS_FILE,
            "top level",
            "not a JSON object",
        )]);

        scratch
            .folder()
            .write_report(&report)
            .expect("the report is written");

        assert_eq!(
            fs::read_to_string(scratch.0.join(REPORT_FILE)).expect("the report is readable"),
            report.to_string()
        );
    }

    #[test]
    fn a_new_report_replaces_the_old_one_and_does_not_grow_it() {
        let scratch = Scratch::new("replace-report");
        let long = LoadReport::new(vec![
            Problem::new(SETTINGS_FILE, "globalBindingOverrides[0]", "unknown action"),
            Problem::new(SETTINGS_FILE, "globalBindingOverrides[1]", "unknown action"),
        ]);
        let short = LoadReport::new(vec![Problem::new(
            SETTINGS_FILE,
            "top level",
            "not a JSON object",
        )]);
        let folder = scratch.folder();
        folder
            .write_report(&long)
            .expect("the first report is written");

        folder
            .write_report(&short)
            .expect("the second report is written");

        assert_eq!(
            fs::read_to_string(scratch.0.join(REPORT_FILE)).expect("the report is readable"),
            short.to_string()
        );
    }

    #[test]
    fn profile_files_are_the_json_files_of_the_profiles_folder_sorted_by_name() {
        let scratch = Scratch::new("profiles");
        let profiles = scratch.0.join(PROFILES_FOLDER);
        fs::create_dir(&profiles).expect("the profiles folder is created");
        fs::write(profiles.join("b.json"), "{}").expect("b.json is written");
        fs::write(profiles.join("A.JSON"), "{}").expect("A.JSON is written");
        fs::write(profiles.join("notes.txt"), "text").expect("notes.txt is written");
        fs::create_dir(profiles.join("nested.json")).expect("a folder is created");

        let names: Vec<String> = scratch
            .folder()
            .read()
            .profiles
            .into_iter()
            .map(|(name, _)| name)
            .collect();

        assert_eq!(names, ["A.JSON", "b.json"]);
    }

    #[test]
    fn missing_profiles_folder_has_no_profiles() {
        let scratch = Scratch::new("no-profiles");

        assert!(scratch.folder().read().profiles.is_empty());
    }

    #[test]
    fn roaming_app_data_is_an_existing_absolute_folder() {
        let path = roaming_app_data().expect("the folder is known");

        assert!(path.is_absolute());
        assert!(path.is_dir());
    }

    #[test]
    fn save_replaces_the_settings_file() {
        let scratch = Scratch::new("save");
        fs::write(scratch.0.join(SETTINGS_FILE), "{}").expect("the file is written");

        scratch
            .folder()
            .save(&Rewrite {
                text: "{\"gesturesEnabled\": false}".to_owned(),
                keep_invalid: false,
            })
            .expect("the file is saved");

        assert_eq!(
            fs::read_to_string(scratch.0.join(SETTINGS_FILE)).expect("the file is readable"),
            "{\"gesturesEnabled\": false}"
        );
        assert!(!scratch.0.join(INVALID_FILE).exists());
    }

    #[test]
    fn save_keeps_a_broken_file_as_invalid() {
        let scratch = Scratch::new("save-invalid");
        fs::write(scratch.0.join(SETTINGS_FILE), "{").expect("the broken file is written");

        scratch
            .folder()
            .save(&Rewrite {
                text: "{\"gesturesEnabled\": true}".to_owned(),
                keep_invalid: true,
            })
            .expect("the file is saved");

        assert_eq!(
            fs::read_to_string(scratch.0.join(INVALID_FILE)).expect("the broken text is kept"),
            "{"
        );
        assert_eq!(
            fs::read_to_string(scratch.0.join(SETTINGS_FILE)).expect("the file is readable"),
            "{\"gesturesEnabled\": true}"
        );
    }

    #[test]
    fn failed_save_leaves_the_old_file_in_place() {
        let scratch = Scratch::new("save-failure");
        let file = scratch.0.join(SETTINGS_FILE);
        fs::write(&file, "old").expect("the file is written");
        // Opened without delete sharing, so that the rename over it fails.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0x1 | 0x2)
            .open(&file)
            .expect("the file is opened");

        let result = scratch.folder().save(&Rewrite {
            text: "new".to_owned(),
            keep_invalid: false,
        });
        drop(held);

        assert!(result.is_err());
        assert_eq!(
            fs::read_to_string(&file).expect("the old file is readable"),
            "old"
        );
    }

    #[test]
    fn create_makes_a_deleted_folder_again() {
        let scratch = Scratch::new("create");
        let folder = SettingsFolder::at(scratch.0.join("Gesto"));
        folder.create().expect("the folder is created");
        fs::remove_dir(folder.path()).expect("the folder is deleted");

        folder.create().expect("the folder is created again");

        assert!(folder.path().is_dir());
    }

    #[test]
    fn the_load_report_ends_the_first_start() {
        let scratch = Scratch::new("first-start");
        let folder = scratch.folder();
        assert!(folder.is_first_start());

        // Settings alone do not count: they may come from another PC.
        fs::write(scratch.0.join(SETTINGS_FILE), "{}").expect("the file is written");
        assert!(folder.is_first_start());

        folder
            .write_report(&LoadReport::default())
            .expect("the report is written");
        assert!(!folder.is_first_start());
    }
}
