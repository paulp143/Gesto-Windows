//! Starting Gesto at login. The value under the Run key is the only state: there is no second copy
//! that could disagree with it.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_FILENAME_EXCED_RANGE, HANDLE,
};
use windows::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_SZ, RRF_NOEXPAND,
    RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW, RegGetValueW, RegNotifyChangeKeyValue,
    RegOpenKeyExW, RegSetKeyValueW,
};
use windows::Win32::System::Threading::CreateEventW;
use windows::core::{HSTRING, PCWSTR, Result, w};

/// Windows starts what the current user has listed here.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The name of the value that belongs to Gesto.
const VALUE: PCWSTR = w!("Gesto");
/// The background process, which the entry starts.
const PROGRAM: &str = "gesto.exe";
/// The longest command that Windows runs from the Run key, in UTF-16 units.
const MAX_COMMAND: usize = 260;

/// The entry that starts one program at login.
#[derive(Debug)]
pub struct Autostart {
    key: HSTRING,
    /// The quoted path, without a terminating zero.
    command: Vec<u16>,
}

impl Autostart {
    /// The entry for the running program.
    pub fn for_this_program() -> Result<Self> {
        Ok(Self::new(RUN_KEY, &std::env::current_exe()?))
    }

    /// The entry for the background process in the folder of the running program. Fails if it is
    /// not there, because the entry would start nothing.
    pub fn for_gesto() -> Result<Self> {
        let program = gesto_beside(&std::env::current_exe()?)?;
        Ok(Self::new(RUN_KEY, &program))
    }

    /// The entry under `key` of the current user that starts `executable`.
    pub fn new(key: &str, executable: &Path) -> Self {
        let quote = u16::from(b'"');
        // Quoted, so that a path with spaces is not taken for a program and its arguments.
        let command = std::iter::once(quote)
            .chain(executable.as_os_str().encode_wide())
            .chain([quote])
            .collect();
        Self {
            key: HSTRING::from(key),
            command,
        }
    }

    /// Whether the entry starts exactly this program. An entry that cannot be read does not.
    pub fn is_enabled(&self) -> bool {
        // Anything longer than this cannot be ours and fails to be read.
        let mut data = [0_u16; MAX_COMMAND + 1];
        let mut size = size_of_val(&data) as u32;
        // SAFETY: Both names are zero-terminated, and the pointers refer to live local variables
        // of the stated size.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &self.key,
                VALUE,
                // A string that would first have to be expanded is not what Gesto writes.
                RRF_RT_REG_SZ | RRF_NOEXPAND,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if read.is_err() {
            return false;
        }
        // The size is in bytes and counts the terminating zero.
        let length = (size as usize / size_of::<u16>()).saturating_sub(1);
        // Windows does not distinguish the case of paths.
        // SAFETY: Both slices are valid for their length.
        let order = unsafe { CompareStringOrdinal(&data[..length], &self.command, true) };
        order == CSTR_EQUAL
    }

    /// Writes the entry, replacing whatever it held. Fails for a path that is too long for
    /// Windows to run.
    pub fn enable(&self) -> Result<()> {
        if self.command.len() > MAX_COMMAND {
            return Err(ERROR_FILENAME_EXCED_RANGE.into());
        }
        let data: Vec<u16> = self.command.iter().copied().chain([0]).collect();
        // SAFETY: Both names are zero-terminated, and the data is valid for the given length.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &self.key,
                VALUE,
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                size_of_val(data.as_slice()) as u32,
            )
        }
        .ok()
    }

    /// Removes the entry if it starts this program. Any other entry stays.
    pub fn disable(&self) -> Result<()> {
        if !self.is_enabled() {
            return Ok(());
        }
        // SAFETY: Both names are zero-terminated.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &self.key, VALUE) }.ok()
    }
}

/// The background process in the folder of `program`.
fn gesto_beside(program: &Path) -> Result<PathBuf> {
    let gesto = program.with_file_name(PROGRAM);
    if gesto.is_file() {
        Ok(gesto)
    } else {
        Err(ERROR_FILE_NOT_FOUND.into())
    }
}

/// A change notification for the entries that start at login. The handle is signaled once after a
/// change, and again only after `rearm`.
pub struct AutostartWatch {
    key: HKEY,
    changed: HANDLE,
}

impl AutostartWatch {
    /// Watches the key that Windows reads at login.
    pub fn new() -> Result<Self> {
        Self::on(RUN_KEY)
    }

    /// Watches `key` of the current user. Fails if it does not exist.
    pub fn on(key: &str) -> Result<Self> {
        let name = HSTRING::from(key);
        // SAFETY: Has no preconditions. The event resets itself after a wait, and `Drop` closes it.
        let changed = unsafe { CreateEventW(None, false, false, PCWSTR::null()) }?;
        let mut watch = Self {
            key: HKEY::default(),
            changed,
        };
        // SAFETY: The name is zero-terminated, and the key is written to a live field. `Drop`
        // closes it.
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &name, None, KEY_NOTIFY, &mut watch.key) }
            .ok()?;
        watch.rearm()?;
        Ok(watch)
    }

    /// The handle to wait on.
    pub fn handle(&self) -> HANDLE {
        self.changed
    }

    /// Waits for the next change.
    pub fn rearm(&self) -> Result<()> {
        // SAFETY: Key and event are open until `Drop`. The call returns at once and signals the
        // event later.
        unsafe {
            RegNotifyChangeKeyValue(
                self.key,
                false,
                REG_NOTIFY_CHANGE_LAST_SET,
                Some(self.changed),
                true,
            )
        }
        .ok()
    }
}

impl Drop for AutostartWatch {
    fn drop(&mut self) {
        if !self.key.is_invalid() {
            // SAFETY: The key was opened by `on` and is closed only here. It goes first, because
            // closing it signals the event.
            let _ = unsafe { RegCloseKey(self.key) };
        }
        // SAFETY: The event was created by `on` and is closed only here.
        let _ = unsafe { CloseHandle(self.changed) };
    }
}

#[cfg(test)]
mod tests {

    use windows::Win32::Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_FILENAME_EXCED_RANGE, WAIT_OBJECT_0,
    };
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_DWORD, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE, RRF_NOEXPAND,
        RRF_RT_ANY, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
    };
    use windows::Win32::System::Threading::WaitForSingleObject;
    use windows::core::{HSTRING, w};

    use super::*;

    const EXECUTABLE: &str = r"C:\Programs\Gesto\gesto.exe";
    const COMMAND: &str = r#""C:\Programs\Gesto\gesto.exe""#;

    /// A registry key that belongs to one test of one test run. Dropping it removes the key, also
    /// when the test fails.
    struct TestKey(String);

    impl TestKey {
        fn new(test: &str) -> Self {
            let key = Self(format!(
                r"Software\Gesto-Test\{test}.{}",
                std::process::id()
            ));
            key.remove();
            key
        }

        fn autostart(&self, executable: &str) -> Autostart {
            Autostart::new(&self.0, &PathBuf::from(executable))
        }

        /// Writes the entry directly, as somebody else would.
        fn write(&self, kind: REG_VALUE_TYPE, data: &[u8]) {
            let key = HSTRING::from(&self.0);
            // SAFETY: Both names are zero-terminated, and the data is valid for the given length.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &key,
                    w!("Gesto"),
                    kind.0,
                    Some(data.as_ptr().cast()),
                    data.len() as u32,
                )
            }
            .ok()
            .expect("the test value is written");
        }

        fn write_text(&self, kind: REG_VALUE_TYPE, text: &str) {
            let data: Vec<u8> = text
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            self.write(kind, &data);
        }

        /// The type and text of the entry, `None` if there is none.
        fn read(&self) -> Option<(REG_VALUE_TYPE, String)> {
            let key = HSTRING::from(&self.0);
            let mut kind = REG_VALUE_TYPE::default();
            let mut data = [0_u16; 1024];
            let mut size = size_of_val(&data) as u32;
            // SAFETY: Both names are zero-terminated, and the pointers refer to live local
            // variables of the stated size.
            let result = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    &key,
                    w!("Gesto"),
                    RRF_RT_ANY | RRF_NOEXPAND,
                    Some(&mut kind),
                    Some(data.as_mut_ptr().cast()),
                    Some(&mut size),
                )
            };
            if result == ERROR_FILE_NOT_FOUND {
                return None;
            }
            result.ok().expect("the test value is read");
            let length = (size as usize / 2).saturating_sub(1);
            Some((kind, String::from_utf16_lossy(&data[..length])))
        }

        fn remove(&self) {
            let key = HSTRING::from(&self.0);
            // It may not exist, which is just as good.
            // SAFETY: The name is zero-terminated.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &key) };
        }
    }

    impl Drop for TestKey {
        fn drop(&mut self) {
            self.remove();
        }
    }

    fn entry(command: &str) -> Option<(REG_VALUE_TYPE, String)> {
        Some((REG_SZ, command.to_owned()))
    }

    #[test]
    fn a_missing_entry_is_off() {
        let key = TestKey::new("missing");

        assert!(!key.autostart(EXECUTABLE).is_enabled());
    }

    #[test]
    fn enabling_writes_the_quoted_path() {
        let key = TestKey::new("enable");
        let autostart = key.autostart(EXECUTABLE);

        autostart.enable().expect("the entry is written");

        assert!(autostart.is_enabled());
        assert_eq!(key.read(), entry(COMMAND));
    }

    #[test]
    fn enabling_twice_changes_nothing() {
        let key = TestKey::new("twice");
        let autostart = key.autostart(EXECUTABLE);

        autostart.enable().expect("the entry is written");
        autostart.enable().expect("the entry is written again");

        assert!(autostart.is_enabled());
        assert_eq!(key.read(), entry(COMMAND));
    }

    #[test]
    fn disabling_removes_the_entry() {
        let key = TestKey::new("disable");
        let autostart = key.autostart(EXECUTABLE);
        autostart.enable().expect("the entry is written");

        autostart.disable().expect("the entry is removed");

        assert!(!autostart.is_enabled());
        assert_eq!(key.read(), None);
    }

    #[test]
    fn disabling_without_an_entry_succeeds() {
        let key = TestKey::new("nothing");

        key.autostart(EXECUTABLE)
            .disable()
            .expect("there is nothing to remove");

        assert_eq!(key.read(), None);
    }

    #[test]
    fn a_path_with_spaces_stays_one_command() {
        let key = TestKey::new("spaces");
        let autostart = key.autostart(r"C:\Program Files\My Gesto\gesto.exe");

        autostart.enable().expect("the entry is written");

        assert!(autostart.is_enabled());
        assert_eq!(
            key.read(),
            entry(r#""C:\Program Files\My Gesto\gesto.exe""#)
        );
    }

    #[test]
    fn a_moved_program_is_off_until_enabled_again() {
        let key = TestKey::new("moved");
        key.autostart(r"C:\Old\gesto.exe")
            .enable()
            .expect("the entry is written");
        let moved = key.autostart(EXECUTABLE);

        assert!(!moved.is_enabled());
        moved.enable().expect("the entry is replaced");

        assert!(moved.is_enabled());
        assert_eq!(key.read(), entry(COMMAND));
    }

    #[test]
    fn a_foreign_entry_is_never_removed_but_is_replaced_on_request() {
        let key = TestKey::new("foreign");
        let foreign = r#""C:\Other\other.exe" --background"#;
        key.write_text(REG_SZ, foreign);
        let autostart = key.autostart(EXECUTABLE);

        assert!(!autostart.is_enabled());
        autostart.disable().expect("nothing of ours to remove");
        assert_eq!(key.read(), entry(foreign));

        autostart.enable().expect("the entry is replaced");
        assert_eq!(key.read(), entry(COMMAND));
    }

    /// It does not fit the buffer of a comparison, so reading it fails.
    #[test]
    fn a_foreign_entry_that_is_too_long_to_compare_stays() {
        let key = TestKey::new("long-foreign");
        let foreign = format!("{COMMAND} {}", "a".repeat(300));
        key.write_text(REG_SZ, &foreign);
        let autostart = key.autostart(EXECUTABLE);

        assert!(!autostart.is_enabled());
        autostart.disable().expect("nothing of ours to remove");

        assert_eq!(key.read(), entry(&foreign));
    }

    #[test]
    fn a_longer_command_that_begins_like_ours_is_foreign() {
        let key = TestKey::new("arguments");
        key.write_text(REG_SZ, &format!("{COMMAND} --other"));

        assert!(!key.autostart(EXECUTABLE).is_enabled());
    }

    #[test]
    fn the_spelling_of_the_path_does_not_matter() {
        let key = TestKey::new("case");
        key.write_text(REG_SZ, r#""c:\PROGRAMS\gesto\GESTO.EXE""#);
        let autostart = key.autostart(EXECUTABLE);

        assert!(autostart.is_enabled());
        autostart.disable().expect("the entry is removed");

        assert_eq!(key.read(), None);
    }

    #[test]
    fn an_entry_of_another_type_is_off_and_stays() {
        let key = TestKey::new("type");
        let autostart = key.autostart(EXECUTABLE);

        key.write(REG_DWORD, &1_u32.to_le_bytes());
        assert!(!autostart.is_enabled());
        autostart.disable().expect("nothing of ours to remove");
        assert!(matches!(key.read(), Some((REG_DWORD, _))));

        // The right text, but not as a plain string.
        key.write_text(REG_EXPAND_SZ, COMMAND);
        assert!(!autostart.is_enabled());
        autostart.disable().expect("nothing of ours to remove");
        assert_eq!(key.read(), Some((REG_EXPAND_SZ, COMMAND.to_owned())));
    }

    /// A path whose quoted form has `length` UTF-16 units.
    fn path_for_command_of(length: usize) -> String {
        // Two quotes, the drive and the extension take nine units.
        format!(r"C:\{}.exe", "a".repeat(length - 9))
    }

    #[test]
    fn a_command_of_260_units_is_accepted() {
        let key = TestKey::new("longest");
        let autostart = key.autostart(&path_for_command_of(260));

        autostart.enable().expect("the entry is written");

        assert!(autostart.is_enabled());
    }

    #[test]
    fn a_longer_command_is_refused_and_nothing_is_written() {
        let key = TestKey::new("too-long");
        let autostart = key.autostart(&path_for_command_of(261));

        let error = autostart.enable().expect_err("the command is too long");

        assert_eq!(error.code(), ERROR_FILENAME_EXCED_RANGE.to_hresult());
        assert!(!autostart.is_enabled());
        assert_eq!(key.read(), None);
    }

    /// A folder for one test, removed again when dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("gesto-autostart-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("the temporary folder can be created");
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn gesto_is_found_next_to_the_settings_program() {
        let folder = Folder::new("beside");
        let gesto = folder.0.join("gesto.exe");
        std::fs::write(&gesto, "").expect("the file is written");

        let found = gesto_beside(&folder.0.join("gesto-settings.exe"));

        assert_eq!(found.expect("gesto.exe is there"), gesto);
    }

    #[test]
    fn without_gesto_next_to_it_there_is_no_entry() {
        let folder = Folder::new("alone");

        let error =
            gesto_beside(&folder.0.join("gesto-settings.exe")).expect_err("gesto.exe is missing");

        assert_eq!(error.code(), ERROR_FILE_NOT_FOUND.to_hresult());
    }

    /// Waits up to `millis` for the watch, and tells whether it was signaled.
    fn signaled(watch: &AutostartWatch, millis: u32) -> bool {
        // SAFETY: The handle is open for as long as `watch` lives, and the wait is time limited.
        (unsafe { WaitForSingleObject(watch.handle(), millis) }) == WAIT_OBJECT_0
    }

    #[test]
    fn every_change_of_the_entry_signals_the_watch() {
        let key = TestKey::new("watch");
        let autostart = key.autostart(EXECUTABLE);
        autostart.enable().expect("the entry is written");
        let watch = AutostartWatch::on(&key.0).expect("the key is watched");
        assert!(!signaled(&watch, 200));

        autostart.disable().expect("the entry is removed");
        assert!(signaled(&watch, 3_000));

        watch.rearm().expect("the watch is armed again");
        autostart.enable().expect("the entry is written again");
        assert!(signaled(&watch, 3_000));
    }

    #[test]
    fn key_that_does_not_exist_cannot_be_watched() {
        let key = TestKey::new("watch-missing");

        assert!(AutostartWatch::on(&key.0).is_err());
    }
}
