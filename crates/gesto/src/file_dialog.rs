//! The dialog of Windows that chooses a file.

use std::path::PathBuf;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog,
    SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{HSTRING, Result, w};

/// Lets the user choose a program file. Returns when the dialog is closed, so it belongs on a
/// thread of its own. `None` if the user cancels or there can be no dialog.
pub fn choose_executable(title: &str) -> Option<PathBuf> {
    let _com = Com::start()?;
    ask(title).ok()
}

/// COM on this thread, for as long as the value lives.
struct Com;

impl Com {
    fn start() -> Option<Self> {
        let kind = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
        // SAFETY: Takes a constant. A success is balanced in `drop`.
        let started = unsafe { CoInitializeEx(None, kind) };
        started.is_ok().then_some(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: Balances the successful call in `start` on the same thread. Every COM object of
        // this module is gone by now, because they live only in `ask`.
        unsafe { CoUninitialize() };
    }
}

/// The chosen file. Cancelling is an error, too.
fn ask(title: &str) -> Result<PathBuf> {
    // SAFETY: COM is started on this thread.
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }?;
    let title = HSTRING::from(title);
    // SAFETY: The dialog is alive, and the text outlives the call.
    unsafe { dialog.SetTitle(&title) }?;
    let programs = [COMDLG_FILTERSPEC {
        pszName: w!("*.exe"),
        pszSpec: w!("*.exe"),
    }];
    // SAFETY: The dialog is alive, and its texts are static.
    unsafe { dialog.SetFileTypes(&programs) }?;
    // SAFETY: The dialog is alive.
    let options = unsafe { dialog.GetOptions() }?;
    let options = options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_DONTADDTORECENT;
    // SAFETY: The dialog is alive.
    unsafe { dialog.SetOptions(options) }?;
    // SAFETY: The dialog is alive. An owner that is gone makes the call fail.
    unsafe { dialog.Show(own_window()) }?;

    // SAFETY: The dialog is alive and was closed with a choice.
    let item = unsafe { dialog.GetResult() }?;
    // SAFETY: The item is alive.
    let path = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }?;
    // SAFETY: The call before gave a zero-terminated text.
    let chosen = unsafe { path.to_hstring() };
    // SAFETY: The text belongs to the caller and is not used afterwards.
    unsafe { CoTaskMemFree(Some(path.as_ptr().cast())) };
    Ok(PathBuf::from(chosen.to_os_string()))
}

/// The window in front, if it belongs to this program. The dialog stays above it and blocks it.
fn own_window() -> Option<HWND> {
    // SAFETY: Has no preconditions.
    let window = unsafe { GetForegroundWindow() };
    let mut process = 0;
    // SAFETY: The pointer refers to a live local variable. An invalid window yields 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    // SAFETY: Has no preconditions.
    (process == unsafe { GetCurrentProcessId() }).then_some(window)
}
