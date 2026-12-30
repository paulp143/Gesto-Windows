//! Finds out whether the user chose "Run as administrator". The setup refuses to run then.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TokenElevationType,
    TokenElevationTypeFull,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Whether this process has administrator rights that the user granted for it. Without UAC there is
/// no such choice, and the answer is no. The same rule as `IsElevatedByUser` in installer/gesto.iss.
pub fn is_elevated_by_user() -> bool {
    let mut token = HANDLE::default();
    // SAFETY: Returns a pseudo handle that needs no closing.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: `process` is the pseudo handle of this process, and `token` receives the handle that
    // is closed below.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut kind = TOKEN_ELEVATION_TYPE::default();
    let mut length = 0;
    // SAFETY: The token is open, and the buffer is a live local variable of the stated size.
    let read = unsafe {
        GetTokenInformation(
            token,
            TokenElevationType,
            Some((&raw mut kind).cast()),
            size_of::<TOKEN_ELEVATION_TYPE>() as u32,
            &mut length,
        )
    };
    // SAFETY: `token` was opened above and is closed exactly once here.
    let _ = unsafe { CloseHandle(token) };
    read.is_ok() && kind == TokenElevationTypeFull
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_does_not_change_while_the_process_runs() {
        // Which answer is right depends on how the tests were started.
        assert_eq!(is_elevated_by_user(), is_elevated_by_user());
    }
}
