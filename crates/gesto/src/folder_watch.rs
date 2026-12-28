//! Watches a folder and everything below it for changes to names, sizes and write times.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FindCloseChangeNotification, FindFirstChangeNotificationW,
    FindNextChangeNotification,
};
use windows::core::PCWSTR;

/// A change notification for a folder. The handle becomes signaled on a change and stays signaled
/// until `rearm` is called, so a change made while it is not armed is still seen.
pub struct FolderWatch {
    handle: HANDLE,
}

impl FolderWatch {
    /// Watches `folder` and its subfolders. Fails if the folder does not exist.
    pub fn new(folder: &Path) -> io::Result<Self> {
        let name: Vec<u16> = folder.as_os_str().encode_wide().chain(Some(0)).collect();
        let filter = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE;
        // SAFETY: `name` is a NUL-terminated wide string that lives across the call, and the
        // handle it returns is closed by `Drop`.
        let handle = unsafe { FindFirstChangeNotificationW(PCWSTR(name.as_ptr()), true, filter) }
            .map_err(io::Error::other)?;
        Ok(Self { handle })
    }

    /// The handle to wait on. It is signaled after a change, until `rearm`.
    pub fn handle(&self) -> HANDLE {
        self.handle
    }

    /// Waits for the next change after the current one.
    pub fn rearm(&self) -> io::Result<()> {
        // SAFETY: `self.handle` is the notification handle that `new` opened and `Drop` has not
        // closed yet.
        unsafe { FindNextChangeNotification(self.handle) }.map_err(io::Error::other)
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `new` and is closed exactly once, here.
        let _ = unsafe { FindCloseChangeNotification(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::WaitForSingleObject;

    use super::*;

    /// How long a test waits for a change that must come, and how long it waits for one that
    /// must not.
    const EXPECTED: u32 = 3_000;
    const QUIET: u32 = 300;

    /// A folder for one test, removed again when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("gesto-folder-watch-{name}-{}", std::process::id()));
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

    /// Waits up to `millis` for the watch, and tells whether it was signaled.
    fn signaled(watch: &FolderWatch, millis: u32) -> bool {
        // SAFETY: the handle is open for as long as `watch` lives, and the wait is time limited.
        let result = unsafe { WaitForSingleObject(watch.handle(), millis) };
        if result == WAIT_OBJECT_0 {
            true
        } else {
            assert_eq!(result, WAIT_TIMEOUT, "the wait itself failed");
            false
        }
    }

    #[test]
    fn overwriting_a_file_signals_the_watch() {
        let scratch = Scratch::new("overwrite");
        let file = scratch.0.join("settings.json");
        fs::write(&file, "{}").expect("the file is written");
        let watch = FolderWatch::new(&scratch.0).expect("the folder is watched");

        fs::write(&file, r#"{"gesturesEnabled":false}"#).expect("the file is overwritten");

        assert!(signaled(&watch, EXPECTED));
    }

    #[test]
    fn replacing_a_file_by_renaming_signals_the_watch() {
        let scratch = Scratch::new("rename");
        let file = scratch.0.join("settings.json");
        fs::write(&file, "{}").expect("the file is written");
        let watch = FolderWatch::new(&scratch.0).expect("the folder is watched");
        let temporary = scratch.0.join("settings.json.tmp");
        fs::write(&temporary, "{}").expect("the new file is written");
        assert!(signaled(&watch, EXPECTED));
        watch.rearm().expect("the watch is armed again");

        fs::rename(&temporary, &file).expect("the file is replaced");

        assert!(signaled(&watch, EXPECTED));
    }

    #[test]
    fn a_new_profiles_folder_signals_the_watch() {
        let scratch = Scratch::new("subfolder");
        let watch = FolderWatch::new(&scratch.0).expect("the folder is watched");

        fs::create_dir(scratch.0.join("profiles")).expect("the folder is created");

        assert!(signaled(&watch, EXPECTED));
    }

    #[test]
    fn a_file_in_a_subfolder_signals_the_watch() {
        let scratch = Scratch::new("nested");
        let profiles = scratch.0.join("profiles");
        fs::create_dir(&profiles).expect("the folder is created");
        let watch = FolderWatch::new(&scratch.0).expect("the folder is watched");

        fs::write(profiles.join("work.json"), "{}").expect("the file is written");

        assert!(signaled(&watch, EXPECTED));
    }

    #[test]
    fn nothing_signals_without_a_change() {
        let scratch = Scratch::new("quiet");
        let watch = FolderWatch::new(&scratch.0).expect("the folder is watched");

        assert!(!signaled(&watch, QUIET));
    }

    #[test]
    fn rearm_catches_the_next_change() {
        let scratch = Scratch::new("rearm");
        let file = scratch.0.join("settings.json");
        let watch = FolderWatch::new(&scratch.0).expect("the folder is watched");
        fs::write(&file, "{}").expect("the first change");
        assert!(signaled(&watch, EXPECTED));
        watch.rearm().expect("the watch is armed again");
        // Writing a file can report a few more changes after the first one, so they are drained
        // before the watch is expected to be quiet.
        while signaled(&watch, QUIET) {
            watch.rearm().expect("the watch is armed again");
        }

        fs::write(&file, r#"{"gesturesEnabled":true}"#).expect("the second change");

        assert!(signaled(&watch, EXPECTED));
    }

    #[test]
    fn a_deleted_folder_does_not_signal_forever_and_can_be_watched_again() {
        let scratch = Scratch::new("deleted");
        let folder = scratch.0.join("Gesto");
        fs::create_dir(&folder).expect("the folder is created");
        let watch = FolderWatch::new(&folder).expect("the folder is watched");

        fs::remove_dir_all(&folder).expect("the folder is deleted");
        let mut quiet_or_broken = false;
        for _ in 0..20 {
            if !signaled(&watch, QUIET) || watch.rearm().is_err() {
                quiet_or_broken = true;
                break;
            }
        }
        assert!(quiet_or_broken, "a deleted folder must not signal forever");
        drop(watch);
        fs::create_dir(&folder).expect("the folder is created again");
        let watch = FolderWatch::new(&folder).expect("the new folder is watched");

        fs::write(folder.join("settings.json"), "{}").expect("the file is written");

        assert!(signaled(&watch, EXPECTED));
    }

    #[test]
    fn a_folder_that_does_not_exist_cannot_be_watched() {
        let scratch = Scratch::new("missing");

        assert!(FolderWatch::new(&scratch.0.join("absent")).is_err());
    }
}
