//! Writes files that only the user of this process can read, and writes them whole: the new
//! content replaces the old one in a single rename.

use std::fs::{self, File};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::FromRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_NONE,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{PCWSTR, PWSTR};

/// Makes the folder at `path` if it does not exist yet. Only the user of this process may enter
/// it, and the rule passes on to everything created inside. An existing folder is left as it is.
pub fn create_folder(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        return Ok(());
    }
    create_owned_folder(path)
}

/// Makes the folder at `path`, which must not exist yet, with the same rights as `create_folder`.
/// What is there already, a folder or a file, is an error, so that nothing is taken over.
pub fn create_new_folder(path: &Path) -> io::Result<()> {
    create_owned_folder(path)
}

/// Makes the folder at `path` for the user of this process only, without looking at what is there.
fn create_owned_folder(path: &Path) -> io::Result<()> {
    let owner_only = OwnerOnly::new("OICI")?;
    let attributes = owner_only.attributes();
    let name = wide(path);
    // SAFETY: `name` is a NUL-terminated wide string that lives across the call, and `attributes`
    // points to a descriptor that `owner_only` keeps alive until the end of this function.
    unsafe { CreateDirectoryW(PCWSTR(name.as_ptr()), Some(&attributes)) }.map_err(io::Error::other)
}

/// Replaces the file at `path` with `content`. The content goes to a new file next to it, which is
/// flushed to disk and then renamed over `path`, so a reader sees either the old or the new file.
/// The new file is readable by the user of this process only. A failure removes the new file and
/// leaves the old one untouched.
pub fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    let temporary = temporary_path(path)?;
    let result = write_flushed(&temporary, content).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        // The temporary file may not exist, when creating it failed.
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_flushed(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = create_new_owner_only(path)?;
    file.write_all(content)?;
    file.sync_all()
}

/// A file that does not exist yet, readable by the user of this process only.
fn create_new_owner_only(path: &Path) -> io::Result<File> {
    let owner_only = OwnerOnly::new("")?;
    let attributes = owner_only.attributes();
    let name = wide(path);
    // SAFETY: `name` is a NUL-terminated wide string that lives across the call, and `attributes`
    // points to a descriptor that `owner_only` keeps alive until the end of this function.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(name.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            Some(&attributes),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(io::Error::other)?;
    // SAFETY: the handle was just returned by CreateFileW, is open, and is owned by nothing else.
    // The File closes it when it is dropped.
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

/// A name in the folder of `path` that no other write uses, starting with a dot so that it does
/// not look like a settings file.
fn temporary_path(path: &Path) -> io::Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let number = COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = format!(
        ".{}.{}.{number}.tmp",
        name.to_string_lossy(),
        std::process::id()
    );
    Ok(path.with_file_name(temporary))
}

/// A security descriptor that grants full access to the user of this process only, and does not
/// take rules from the parent folder.
struct OwnerOnly {
    descriptor: PSECURITY_DESCRIPTOR,
}

impl OwnerOnly {
    /// `inheritance` is empty for a file and `OICI` for a folder whose contents inherit the rule.
    fn new(inheritance: &str) -> io::Result<Self> {
        let sid = current_user_sid()?;
        let text = format!("D:P(A;{inheritance};FA;;;{sid})");
        let text = wide_str(&text);
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `text` is a NUL-terminated wide string, and `descriptor` receives a pointer that
        // `Drop` frees with LocalFree.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(text.as_ptr()),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }
        .map_err(io::Error::other)?;
        Ok(Self { descriptor })
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: u32::try_from(std::mem::size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: self.descriptor.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for OwnerOnly {
    fn drop(&mut self) {
        // SAFETY: the descriptor was allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW,
        // which requires LocalFree, and is freed only here.
        unsafe { LocalFree(Some(HLOCAL(self.descriptor.0))) };
    }
}

/// The SID of the user who runs this process, as text such as `S-1-5-21-...`.
fn current_user_sid() -> io::Result<String> {
    let mut token = HANDLE::default();
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: `process` is the pseudo handle of this process, and `token` receives the handle that
    // is closed below.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.map_err(io::Error::other)?;
    let text = user_sid_of_token(token);
    // SAFETY: `token` was opened above and is closed exactly once here.
    unsafe { CloseHandle(token) }.map_err(io::Error::other)?;
    text
}

fn user_sid_of_token(token: HANDLE) -> io::Result<String> {
    let mut needed = 0_u32;
    // SAFETY: a null buffer with length zero only asks for the size of the answer.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut needed) };
    // Eight-byte units keep the buffer aligned for TOKEN_USER, which holds pointers.
    let mut buffer = vec![0_u64; (needed as usize).div_ceil(8).max(1)];
    // SAFETY: the buffer holds at least `needed` bytes and is aligned for TOKEN_USER.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            u32::try_from(buffer.len() * 8).unwrap_or(u32::MAX),
            &mut needed,
        )
    }
    .map_err(io::Error::other)?;
    // SAFETY: the buffer now holds a TOKEN_USER written by GetTokenInformation, and it stays alive
    // while the reference is used.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let mut sid = PWSTR::null();
    // SAFETY: `user.User.Sid` points into `buffer`, which is alive here, and `sid` receives a
    // string that is freed with LocalFree below.
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid) }.map_err(io::Error::other)?;
    // SAFETY: `sid` is the NUL-terminated string that ConvertSidToStringSidW just allocated.
    let text = unsafe { sid.to_string() }.map_err(io::Error::other);
    // SAFETY: `sid` was allocated by ConvertSidToStringSidW and is freed exactly once.
    unsafe { LocalFree(Some(HLOCAL(sid.0.cast()))) };
    text
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn wide_str(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;

    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
    };
    use windows::Win32::Security::{DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR};

    use super::*;

    /// A folder for one test, removed again by `Scratch::drop`.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("gesto-private-file-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("the temporary folder can be created");
            Self(path)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The DACL of `path` as SDDL text.
    fn sddl_of(path: &Path) -> String {
        let name = wide(path);
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `name` is a NUL-terminated wide string that lives across the call, and the
        // descriptor is freed with LocalFree below.
        let status = unsafe {
            GetNamedSecurityInfoW(
                PCWSTR(name.as_ptr()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                None,
                None,
                &mut descriptor,
            )
        };
        assert_eq!(status, ERROR_SUCCESS, "the DACL can be read");
        let mut text = PWSTR::null();
        // SAFETY: `descriptor` was returned by GetNamedSecurityInfoW, and `text` receives a string
        // that is read and freed below.
        unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                descriptor,
                SDDL_REVISION_1,
                DACL_SECURITY_INFORMATION,
                &mut text,
                None,
            )
        }
        .expect("the DACL converts to text");
        // SAFETY: `text` is the NUL-terminated string allocated by the call above.
        let result = unsafe { text.to_string() }.expect("the text is UTF-16");
        // SAFETY: `text` came from the call above and is freed exactly once.
        unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
        // SAFETY: `descriptor` came from GetNamedSecurityInfoW and is freed exactly once.
        unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
        result
    }

    /// The SID of the test user as SDDL writes it. SDDL writes the built-in administrator as its
    /// alias `LA`, which is the account the CI runners use.
    fn own_sid() -> String {
        let sid = current_user_sid().expect("the SID of the test user");
        if sid.ends_with("-500") {
            "LA".to_owned()
        } else {
            sid
        }
    }

    #[test]
    fn file_gets_one_protected_rule_for_the_current_user() {
        let scratch = Scratch::new("file-rule");
        let file = scratch.file("settings.json");

        write(&file, b"{}").expect("the file is written");

        assert_eq!(sddl_of(&file), format!("D:P(A;;FA;;;{})", own_sid()));
    }

    #[test]
    fn folder_rule_is_inherited_by_what_is_created_inside() {
        let scratch = Scratch::new("folder-rule");
        let folder = scratch.file("Gesto");

        create_folder(&folder).expect("the folder is created");

        assert_eq!(sddl_of(&folder), format!("D:P(A;OICI;FA;;;{})", own_sid()));
    }

    #[test]
    fn existing_folder_is_left_as_it_is() {
        let scratch = Scratch::new("existing-folder");
        let folder = scratch.file("plain");
        fs::create_dir(&folder).expect("the folder exists");
        let before = sddl_of(&folder);

        create_folder(&folder).expect("an existing folder is accepted");

        assert_eq!(sddl_of(&folder), before);
    }

    #[test]
    fn a_new_folder_refuses_an_existing_one() {
        let scratch = Scratch::new("new-folder");
        let folder = scratch.file("plain");
        create_new_folder(&folder).expect("the folder is made");

        assert!(create_new_folder(&folder).is_err());
    }

    #[test]
    fn write_replaces_an_existing_file() {
        let scratch = Scratch::new("replace");
        let file = scratch.file("settings.json");
        write(&file, b"old content, longer than the new one").expect("first write");

        write(&file, b"new").expect("second write");

        assert_eq!(fs::read(&file).expect("the file is readable"), b"new");
    }

    #[test]
    fn empty_content_gives_an_empty_file() {
        let scratch = Scratch::new("empty");
        let file = scratch.file("settings.json");

        write(&file, b"").expect("the empty file is written");

        assert_eq!(fs::metadata(&file).expect("the file exists").len(), 0);
    }

    #[test]
    fn no_temporary_file_is_left_after_success() {
        let scratch = Scratch::new("success");
        let file = scratch.file("settings.json");

        write(&file, b"{}").expect("the file is written");

        let names: Vec<String> = fs::read_dir(&scratch.0)
            .expect("the folder is readable")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names, ["settings.json"]);
    }

    #[test]
    fn failed_write_keeps_the_old_content_and_leaves_no_temporary_file() {
        let scratch = Scratch::new("failure");
        let file = scratch.file("settings.json");
        write(&file, b"old").expect("first write");
        // Opened without delete sharing, so that the rename over it fails.
        let held = OpenOptions::new()
            .read(true)
            .share_mode(0x1 | 0x2)
            .open(&file)
            .expect("the file is opened");

        let result = write(&file, b"new");
        drop(held);

        assert!(result.is_err());
        assert_eq!(fs::read(&file).expect("the old file is readable"), b"old");
        let names = fs::read_dir(&scratch.0)
            .expect("the folder is readable")
            .count();
        assert_eq!(names, 1);
    }

    #[test]
    fn write_into_a_missing_folder_fails_without_creating_it() {
        let scratch = Scratch::new("missing-folder");
        let file = scratch.file("absent").join("settings.json");

        assert!(write(&file, b"{}").is_err());
        assert!(!scratch.file("absent").exists());
    }
}
