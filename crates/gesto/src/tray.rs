//! The icon in the notification area and its menu.
//!
//! The window procedure also runs while the menu is open, so it only notes what happened in
//! [`Signals`] and wakes the loop of [`Tray::next_command`], which does the work.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    HANDLE, HWND, LPARAM, LRESULT, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIIF_RESPECT_QUIET_TIME,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT, NINF_KEY,
    NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONDATAW_0,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, ChangeWindowMessageFilterEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, EndMenu, GWLP_USERDATA,
    GetWindowLongPtrW, HICON, HMENU, IMAGE_ICON, KillTimer, LR_DEFAULTCOLOR, LoadImageW,
    MF_CHECKED, MF_STRING, MF_UNCHECKED, MSG, MSGFLT_ALLOW, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, PostMessageW, QS_ALLINPUT,
    RegisterClassExW, RegisterWindowMessageW, SC_CLOSE, SM_CXSMICON, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
    WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_NULL, WM_QUIT, WM_SYSCOMMAND, WM_TIMER,
    WNDCLASSEXW, WS_POPUP,
};
use windows::core::{Error, HRESULT, HSTRING, PCWSTR, Result, w};

use gesto_core::ReleaseVersion;

use crate::practice::practice_message;
use crate::retry::Retry;
use crate::tray_menu::{Command, Language, MenuState, menu, tooltip, update_notification};

/// Name of the window class. `installer/gesto.iss` closes Gesto by it, also older versions.
pub(crate) const CLASS_NAME: PCWSTR = w!("GestoTray");

/// The shell tells an icon apart by its window and this number.
const ICON_ID: u16 = 1;
/// The message with which the shell reports events on the icon.
const CALLBACK: u32 = WM_APP;
/// The message with which other threads wake the loop.
const WAKE: u32 = WM_APP + 1;
/// The timer that runs only while adding the icon is retried.
const RETRY_TIMER: usize = 1;
/// How long it waits between two attempts.
const RETRY_PERIOD_MS: u32 = 3000;
/// The icon was chosen with the keyboard.
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
/// Resource IDs of the icons that `build.rs` embeds.
const ACTIVE_ICON: u16 = 1;
const PAUSED_ICON: u16 = 2;

/// What the window procedure has seen and the loop has not yet acted on.
#[derive(Debug)]
struct Signals {
    /// The message that announces a new taskbar, for example after Explorer restarted.
    taskbar_created_message: u32,
    taskbar_created: Cell<bool>,
    closed: Cell<bool>,
    /// The retry timer has fired.
    retry: Cell<bool>,
    /// Where the menu was asked for.
    menu: Cell<Option<(i32, i32)>>,
    /// The message with which the settings window reports that the user practices there.
    practice_message: u32,
    /// The window from that message, 0 for none.
    practice: Cell<Option<isize>>,
    /// The notification was clicked.
    notification: Cell<bool>,
    /// Another thread has something for the loop.
    woken: Cell<bool>,
}

impl Signals {
    /// Notes a message for the loop. `false` if it is none of its concern.
    fn note(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        if message == WM_CLOSE {
            self.closed.set(true);
        } else if message == self.taskbar_created_message {
            self.taskbar_created.set(true);
        } else if message == WM_TIMER && wparam.0 == RETRY_TIMER {
            self.retry.set(true);
        } else if message == self.practice_message {
            self.practice.set(Some(wparam.0 as isize));
        } else if message == WAKE {
            self.woken.set(true);
        } else if message == CALLBACK && lparam.0 as u32 & 0xFFFF == NIN_BALLOONUSERCLICK {
            // `wparam` holds no position for this event.
            self.notification.set(true);
        } else if message == CALLBACK
            // Left click, keyboard, and right click or the menu key.
            && matches!(
                lparam.0 as u32 & 0xFFFF,
                NIN_SELECT | NIN_KEYSELECT | WM_CONTEXTMENU
            )
        {
            // Two signed halves: displays left of or above the primary one are negative.
            let x = wparam.0 as u16 as i16;
            let y = (wparam.0 >> 16) as u16 as i16;
            self.menu.set(Some((i32::from(x), i32::from(y))));
        } else {
            return false;
        }
        true
    }
}

/// An icon loaded from the resources.
#[derive(Debug)]
struct Icon(HICON);

impl Icon {
    /// In the size that the notification area of the display of `window` uses.
    fn load(id: u16, window: HWND) -> Option<Self> {
        // SAFETY: Takes a plain handle.
        let dpi = unsafe { GetDpiForWindow(window) };
        // SAFETY: Takes plain values.
        let edge = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
        // SAFETY: Without a name it returns the handle of the running program.
        let module = unsafe { GetModuleHandleW(None) }.ok()?;
        // SAFETY: The name is a numeric resource ID.
        let icon = unsafe {
            LoadImageW(
                Some(module.into()),
                PCWSTR(usize::from(id) as *const u16),
                IMAGE_ICON,
                edge,
                edge,
                LR_DEFAULTCOLOR,
            )
        }
        .ok()?;
        Some(Self(HICON(icon.0)))
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: The icon was loaded without sharing and is destroyed only here.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

/// A menu that is destroyed on every way out.
struct PopupMenu(HMENU);

impl Drop for PopupMenu {
    fn drop(&mut self) {
        // SAFETY: The menu was created by us and is destroyed only here.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

/// The tray icon with its invisible window. It belongs to the thread that creates it.
#[derive(Debug)]
pub struct Tray {
    window: HWND,
    language: Language,
    /// What the icon shows.
    active: bool,
    /// The icon last given to the shell.
    icon: Option<Icon>,
    /// What is left of the attempts to add the icon.
    retry: Retry,
    /// Also reached by the window procedure, through the user data of the window.
    signals: Rc<Signals>,
    /// When the settings folder has been quiet long enough to be read, set by [`Tray::settle`].
    settle_at: Option<Instant>,
}

/// How long after the first change the settings folder is read. Editors write a file in several
/// steps, and a read in the middle would see half of it.
const SETTLE: Duration = Duration::from_millis(150);

/// What the tray loop tells the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// The user chose an entry of the menu.
    Command(Command),
    /// The watched folder changed. The caller rearms the watch and asks for [`Tray::settle`].
    FilesChanged,
    /// [`SETTLE`] has passed since the first change that asked for [`Tray::settle`].
    FilesSettled,
    /// The user started or stopped practicing in this window, 0 for stopped. The number comes from
    /// another process, so the caller checks it with [`crate::practice::reported`].
    Practice(isize),
    /// The window was asked to close, so the loop ends.
    Closed,
    /// [`TrayWaker::wake`] was called from another thread.
    Woken,
}

impl Tray {
    /// Creates the window and shows the icon for active gestures. An icon that cannot be shown is
    /// no error: [`next_command`](Self::next_command) tries again every 3 s, up to 10 times, and
    /// whenever there is a new taskbar.
    pub fn new(language: Language, active: bool) -> Result<Self> {
        register_class()?;
        // SAFETY: The name is zero-terminated.
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        // 0 is also the message that wakes the loop.
        if taskbar_created == 0 {
            return Err(Error::from_thread());
        }
        let practice = practice_message();
        if practice == 0 {
            return Err(Error::from_thread());
        }
        // SAFETY: Without a name it returns the handle of the running program.
        let module = unsafe { GetModuleHandleW(None) }?;
        // A top-level window that is never shown: a message-only window would not hear of a new
        // taskbar.
        // SAFETY: The class is registered, and it takes no creation data.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS_NAME,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module.into()),
                None,
            )
        }?;
        let signals = Rc::new(Signals {
            taskbar_created_message: taskbar_created,
            taskbar_created: Cell::new(false),
            closed: Cell::new(false),
            retry: Cell::new(false),
            menu: Cell::new(None),
            notification: Cell::new(false),
            woken: Cell::new(false),
            practice_message: practice,
            practice: Cell::new(None),
        });
        // SAFETY: The window is alive. The pointer stays valid as long as the window, because
        // the tray destroys the window before it releases the signals.
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Rc::as_ptr(&signals) as isize) };
        // Explorer does not run elevated, so its message would not reach Gesto if Gesto did.
        // SAFETY: The window is alive.
        let _ = unsafe { ChangeWindowMessageFilterEx(window, taskbar_created, MSGFLT_ALLOW, None) };
        // The settings window does not run elevated either.
        // SAFETY: The window is alive.
        let _ = unsafe { ChangeWindowMessageFilterEx(window, practice, MSGFLT_ALLOW, None) };
        let mut tray = Self {
            window,
            language,
            active,
            icon: None,
            retry: Retry::default(),
            signals,
            settle_at: None,
        };
        tray.add_icon();
        Ok(tray)
    }

    /// Waits for the next event: a menu choice, a change in `changes`, or the end of the settle
    /// time. `state` is asked every time the menu opens.
    pub fn next_event(
        &mut self,
        state: impl Fn() -> MenuState,
        changes: Option<HANDLE>,
    ) -> Result<TrayEvent> {
        let mut message = MSG::default();
        loop {
            // Messages are taken before anything else, so that a handle that stays signaled cannot
            // starve the menu, the icon timer or the events of other processes.
            // SAFETY: The pointer refers to a live local variable, and the window is not named.
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                if message.message == WM_QUIT {
                    return Ok(TrayEvent::Closed);
                }
                // SAFETY: The message was just received.
                unsafe { DispatchMessageW(&message) };
            }
            if self.signals.closed.get() {
                return Ok(TrayEvent::Closed);
            }
            if self.signals.taskbar_created.take() {
                // Removed first, because the message also comes when only the scaling changed.
                self.remove_icon();
                self.add_icon();
            }
            if self.signals.retry.take() && self.retry.claim() {
                self.try_icon();
            }
            if let Some(window) = self.signals.practice.take() {
                return Ok(TrayEvent::Practice(window));
            }
            if self.signals.notification.take() {
                return Ok(TrayEvent::Command(Command::ShowUpdate));
            }
            if self.signals.woken.take() {
                return Ok(TrayEvent::Woken);
            }
            if let Some(at) = self.signals.menu.take() {
                let command = self.show_menu(state(), at);
                // Clicks on the icon while the menu was open are dropped.
                self.signals.menu.set(None);
                if let Some(command) = command {
                    return Ok(TrayEvent::Command(command));
                }
                // Something may have happened while the menu was open.
                continue;
            }
            let timeout = match self.settle_at {
                Some(deadline) => {
                    let now = Instant::now();
                    if now >= deadline {
                        self.settle_at = None;
                        return Ok(TrayEvent::FilesSettled);
                    }
                    u32::try_from((deadline - now).as_millis()).unwrap_or(u32::MAX)
                }
                None => INFINITE,
            };
            let handles: Vec<HANDLE> = changes.into_iter().collect();
            let count = u32::try_from(handles.len()).unwrap_or(0);
            // SAFETY: The handles belong to the caller, who keeps them open for the call, and the
            // slice lives across it.
            let result = unsafe {
                MsgWaitForMultipleObjectsEx(
                    Some(&handles),
                    timeout,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };
            if result == WAIT_FAILED {
                return Err(Error::from_thread());
            }
            if result == WAIT_TIMEOUT {
                continue;
            }
            if result.0 < WAIT_OBJECT_0.0 + count {
                return Ok(TrayEvent::FilesChanged);
            }
            // Messages are waiting: the loop takes them first and then looks at the flags.
        }
    }

    /// Waits until the user chooses an entry of the menu. `state` is asked every time the menu
    /// opens. `None` once the window was asked to close.
    pub fn next_command(&mut self, state: impl Fn() -> MenuState) -> Result<Option<Command>> {
        loop {
            match self.next_event(&state, None)? {
                TrayEvent::Command(command) => return Ok(Some(command)),
                TrayEvent::Closed => return Ok(None),
                TrayEvent::FilesChanged
                | TrayEvent::FilesSettled
                | TrayEvent::Woken
                | TrayEvent::Practice(_) => {}
            }
        }
    }

    /// Starts the settle time: the folder is read [`SETTLE`] later. Changes that come in the
    /// meantime do not extend it.
    pub fn settle(&mut self) {
        if self.settle_at.is_none() {
            self.settle_at = Some(Instant::now() + SETTLE);
        }
    }

    /// Makes the icon and its tooltip show whether gestures are active.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        // A refused change would leave the old state on screen, so it is retried like a missing icon.
        if !self.publish(NIM_MODIFY) {
            self.add_icon();
        }
    }

    /// Lets another thread wake the loop.
    pub fn waker(&self) -> TrayWaker {
        TrayWaker {
            window: self.window.0 as isize,
        }
    }

    /// Shows a notification about a newer version. `false` if the shell refused. Windows may hold
    /// it back, for example while the user does not want to be disturbed.
    pub fn announce(&mut self, version: ReleaseVersion) -> bool {
        let (title, text) = update_notification(version, self.language);
        let mut data = self.identity();
        // Only this flag, so that the icon and its tooltip stay as they are.
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
        write_text(&mut data.szInfoTitle, &title);
        write_text(&mut data.szInfo, text);
        // SAFETY: The structure states its size.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
    }

    /// Adds the icon, with all retries ahead if that fails.
    fn add_icon(&mut self) {
        self.retry.begin();
        self.try_icon();
    }

    /// One attempt to add the icon. The retry timer runs only as long as one is still to come.
    fn try_icon(&mut self) {
        let added = self.show_icon();
        if self.retry.settle(added) {
            // Setting a running timer again only restarts its period.
            // SAFETY: The window is alive, and the timer reports by message.
            unsafe { SetTimer(Some(self.window), RETRY_TIMER, RETRY_PERIOD_MS, None) };
        } else {
            // There is usually none to stop.
            // SAFETY: The window is alive.
            let _ = unsafe { KillTimer(Some(self.window), RETRY_TIMER) };
        }
    }

    /// Whether the shell has the icon and reports its events in the form of version 4, without
    /// which the menu does not open.
    fn show_icon(&mut self) -> bool {
        // An attempt that timed out may have added the icon all the same, and then only a change
        // succeeds.
        if !self.publish(NIM_ADD) && !self.publish(NIM_MODIFY) {
            return false;
        }
        let mut data = self.identity();
        data.Anonymous = NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        };
        // SAFETY: The structure states its size.
        unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) }.as_bool()
    }

    fn remove_icon(&self) {
        // SAFETY: The structure states its size.
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.identity()) };
    }

    /// What names the icon in every call to the shell.
    fn identity(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: u32::from(ICON_ID),
            ..NOTIFYICONDATAW::default()
        }
    }

    /// Adds or changes the icon. `false` if the shell refused; gestures work without the icon.
    fn publish(&mut self, action: NOTIFY_ICON_MESSAGE) -> bool {
        let id = if self.active {
            ACTIVE_ICON
        } else {
            PAUSED_ICON
        };
        let icon = Icon::load(id, self.window);
        let mut data = self.identity();
        data.uFlags = NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = CALLBACK;
        if let Some(icon) = &icon {
            data.uFlags |= NIF_ICON;
            data.hIcon = icon.0;
        }
        write_text(&mut data.szTip, tooltip(self.active, self.language));
        // SAFETY: The structure states its size, and the icon is alive.
        let is_shown = unsafe { Shell_NotifyIconW(action, &data) }.as_bool();
        // Releases the previous icon only once the shell has the new one.
        if is_shown {
            self.icon = icon;
        }
        is_shown
    }

    /// Shows the menu at a point of the screen and waits until it is closed.
    fn show_menu(&self, state: MenuState, (x, y): (i32, i32)) -> Option<Command> {
        let items = menu(state, self.language);
        // SAFETY: Has no preconditions.
        let popup = PopupMenu(unsafe { CreatePopupMenu() }.ok()?);
        // 0 stands for no choice, so the entries are numbered from 1.
        for (id, item) in (1..).zip(&items) {
            let check = if item.checked {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            let text = HSTRING::from(item.text);
            // SAFETY: The menu is alive, and the text is zero-terminated and copied.
            unsafe { AppendMenuW(popup.0, MF_STRING | check, id, &text) }.ok()?;
        }
        // Without the foreground the menu would stay open when the user clicks elsewhere.
        // SAFETY: Takes a plain handle.
        let _ = unsafe { SetForegroundWindow(self.window) };
        // SAFETY: The menu and the window are alive.
        let chosen = unsafe {
            TrackPopupMenu(
                popup.0,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                x,
                y,
                None,
                self.window,
                None,
            )
        };
        // Lets the next menu open properly, as the documentation of `TrackPopupMenu` asks.
        // SAFETY: The window is alive, and the message carries no data.
        let _ = unsafe { PostMessageW(Some(self.window), WM_NULL, WPARAM(0), LPARAM(0)) };
        let index = usize::try_from(chosen.0).ok()?.checked_sub(1)?;
        items.get(index).map(|item| item.command)
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove_icon();
        // SAFETY: The window was created on this thread and is destroyed only here.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// Wakes the loop of a [`Tray`] from another thread.
#[derive(Clone, Copy, Debug)]
pub struct TrayWaker {
    /// The window handle as a number, because a handle cannot be passed to another thread.
    window: isize,
}

impl TrayWaker {
    /// Makes the loop return [`TrayEvent::Woken`]. Nothing happens once the tray is gone.
    pub fn wake(&self) {
        let window = HWND(self.window as *mut _);
        // SAFETY: Posting works from any thread and carries no data. A window that is gone only
        // yields an error.
        let _ = unsafe { PostMessageW(Some(window), WAKE, WPARAM(0), LPARAM(0)) };
    }
}

/// Copies `text` into a field of the shell. One unit stays zero and ends it.
fn write_text(target: &mut [u16], text: &str) {
    target.fill(0);
    let room = target.len().saturating_sub(1);
    for (target, unit) in target[..room].iter_mut().zip(text.encode_utf16()) {
        *target = unit;
    }
}

/// Registers the window class once for the whole process.
fn register_class() -> Result<()> {
    static REGISTERED: OnceLock<std::result::Result<(), HRESULT>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            // SAFETY: Without a name it returns the handle of the running program.
            let module = unsafe { GetModuleHandleW(None) }.map_err(|error| error.code())?;
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_procedure),
                hInstance: module.into(),
                lpszClassName: CLASS_NAME,
                ..WNDCLASSEXW::default()
            };
            // SAFETY: The structure states its size; its texts and procedure are static.
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(Error::from_thread().code());
            }
            Ok(())
        })
        .map_err(Error::from_hresult)
}

/// # Safety
///
/// Only Windows may call this, as the procedure of the window class.
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Takes a plain handle.
    let data = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const Signals;
    // SAFETY: Either null, as during creation, or the signals that the tray keeps alive as long
    // as the window. Only shared references exist, and everything that changes is a `Cell`.
    let signals = unsafe { data.as_ref() };
    if let Some(signals) = signals
        && signals.note(message, wparam, lparam)
    {
        if message == WM_CLOSE {
            // The loop only goes on once the menu is closed. There is usually none.
            // SAFETY: Has no preconditions.
            let _ = unsafe { EndMenu() };
        }
        // A message that was sent rather than posted does not end the wait for messages.
        // SAFETY: The window is alive, and the message carries no data.
        let _ = unsafe { PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0)) };
        return LRESULT(0);
    }
    // The window can keep the foreground after the menu was closed. Alt+F4 is then meant for the
    // window the user sees, not for Gesto. The low four bits belong to Windows.
    if message == WM_SYSCOMMAND && wparam.0 as u32 & 0xFFF0 == SC_CLOSE {
        return LRESULT(0);
    }
    // SAFETY: Passes on exactly what Windows handed over.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::CreateEventW;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsWindow, PM_REMOVE, PeekMessageW, SendMessageW, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
    };

    use super::*;

    fn tray() -> Tray {
        Tray::new(Language::English, true).expect("the window is created")
    }

    fn state() -> MenuState {
        MenuState {
            active: true,
            autostart: false,
            update_available: false,
        }
    }

    fn send(tray: &Tray, message: u32, wparam: usize, lparam: isize) {
        // SAFETY: The window is alive and belongs to this thread; the messages carry plain values.
        unsafe {
            SendMessageW(
                tray.window,
                message,
                Some(WPARAM(wparam)),
                Some(LPARAM(lparam)),
            )
        };
    }

    /// The two 16-bit halves in which the shell packs positions and events.
    fn halves(low: i16, high: i16) -> isize {
        (low as u16 as u32 | (high as u16 as u32) << 16) as isize
    }

    /// What the shell sends for an event on the icon.
    fn notify(tray: &Tray, event: u32, x: i16, y: i16) {
        let lparam = halves(event as i16, ICON_ID as i16);
        send(tray, CALLBACK, halves(x, y) as usize, lparam);
    }

    #[test]
    fn closing_the_window_ends_the_commands() {
        let mut tray = tray();
        // SAFETY: The window is alive, and the message carries no data.
        unsafe { PostMessageW(Some(tray.window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .expect("the message is posted");

        let command = tray.next_command(state).expect("the loop ends");

        assert_eq!(command, None);
        // SAFETY: Takes a plain handle.
        assert!(unsafe { IsWindow(Some(tray.window)) }.as_bool());
    }

    #[test]
    fn alt_f4_does_not_close_the_window() {
        let tray = tray();

        send(&tray, WM_SYSCOMMAND, SC_CLOSE as usize, 0);
        // A request to close could also have been posted.
        let mut message = MSG::default();
        // SAFETY: The pointer refers to a live local variable.
        while unsafe { PeekMessageW(&mut message, Some(tray.window), 0, 0, PM_REMOVE) }.as_bool() {
            // SAFETY: The message was just received.
            unsafe { DispatchMessageW(&message) };
        }

        assert!(!tray.signals.closed.get());
    }

    #[test]
    fn a_new_taskbar_is_noted() {
        let tray = tray();
        // SAFETY: The name is zero-terminated.
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        assert!(!tray.signals.taskbar_created.get());

        send(&tray, taskbar_created, 0, 0);

        assert!(tray.signals.taskbar_created.get());
    }

    #[test]
    fn only_the_retry_timer_is_noted() {
        let tray = tray();

        send(&tray, WM_TIMER, RETRY_TIMER + 1, 0);
        assert!(!tray.signals.retry.get());

        send(&tray, WM_TIMER, RETRY_TIMER, 0);
        assert!(tray.signals.retry.get());
    }

    #[test]
    fn left_click_right_click_and_keyboard_ask_for_the_menu_at_the_icon() {
        let tray = tray();

        for event in [NIN_SELECT, WM_CONTEXTMENU, NIN_KEYSELECT] {
            notify(&tray, event, -1200, 700);

            assert_eq!(tray.signals.menu.take(), Some((-1200, 700)), "{event:#x}");
        }
    }

    #[test]
    fn other_events_on_the_icon_open_nothing() {
        let tray = tray();

        for event in [WM_MOUSEMOVE, WM_LBUTTONUP, WM_RBUTTONUP] {
            notify(&tray, event, 10, 10);
        }

        assert_eq!(tray.signals.menu.take(), None);
    }

    #[test]
    fn dropping_the_tray_destroys_its_window() {
        let tray = tray();
        let window = tray.window;

        drop(tray);

        // SAFETY: Takes a plain handle.
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());
    }

    #[test]
    fn a_changed_folder_is_reported_before_anything_else() {
        let folder =
            std::env::temp_dir().join(format!("gesto-tray-changed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("the temporary folder can be created");
        let watch = crate::folder_watch::FolderWatch::new(&folder).expect("the folder is watched");
        std::fs::write(folder.join("settings.json"), "{}").expect("the change is written");
        let mut tray = tray();

        let event = tray
            .next_event(state, Some(watch.handle()))
            .expect("an event");

        assert_eq!(event, TrayEvent::FilesChanged);
        drop(watch);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn settling_is_reported_once_after_the_quiet_time() {
        let mut tray = tray();
        tray.settle();
        tray.settle();
        let started = Instant::now();

        let event = tray.next_event(state, None).expect("an event");

        assert_eq!(event, TrayEvent::FilesSettled);
        assert!(started.elapsed() >= SETTLE / 2);
        assert_eq!(tray.settle_at, None);
    }

    #[test]
    fn a_handle_that_stays_signaled_does_not_starve_messages_or_the_settle_time() {
        // SAFETY: A manual-reset event that starts signaled, closed at the end of the test.
        let signaled = unsafe { CreateEventW(None, true, true, PCWSTR::null()) }
            .expect("the event is created");
        let mut tray = tray();
        tray.settle();
        let started = Instant::now();

        loop {
            match tray.next_event(state, Some(signaled)).expect("an event") {
                TrayEvent::FilesChanged => {}
                TrayEvent::FilesSettled => break,
                other => panic!("unexpected event {other:?}"),
            }
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "the settle time never came"
            );
        }
        assert_eq!(tray.settle_at, None);
        // SAFETY: The window is alive.
        unsafe { PostMessageW(Some(tray.window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .expect("the message is posted");

        let event = tray.next_event(state, Some(signaled)).expect("an event");

        assert_eq!(event, TrayEvent::Closed);
        // SAFETY: The event was created above and is closed once.
        unsafe { CloseHandle(signaled) }.expect("the event is closed");
    }

    #[test]
    fn a_click_on_the_notification_asks_for_the_update() {
        let mut tray = tray();
        // The position is undefined for this event.
        notify(&tray, NIN_BALLOONUSERCLICK, 0, 0);

        let event = tray.next_event(state, None).expect("an event");

        assert_eq!(event, TrayEvent::Command(Command::ShowUpdate));
        assert_eq!(tray.signals.menu.take(), None);
    }

    #[test]
    fn another_thread_wakes_the_loop() {
        let mut tray = tray();
        let waker = tray.waker();
        let thread = std::thread::spawn(move || waker.wake());

        let event = tray.next_event(state, None).expect("an event");

        assert_eq!(event, TrayEvent::Woken);
        thread.join().expect("the thread ends");
    }

    #[test]
    fn a_text_that_is_too_long_is_cut_and_stays_terminated() {
        let mut target = [1_u16; 4];

        write_text(&mut target, "abcdef");

        assert_eq!(target, [0x61, 0x62, 0x63, 0]);
    }

    #[test]
    fn a_window_that_practices_is_reported() {
        let mut tray = tray();

        send(&tray, practice_message(), 42, 0);
        let event = tray.next_event(state, None).expect("an event");
        assert_eq!(event, TrayEvent::Practice(42));

        send(&tray, practice_message(), 0, 0);
        let event = tray.next_event(state, None).expect("an event");
        assert_eq!(event, TrayEvent::Practice(0));
    }
}
