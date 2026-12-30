//! Follows the page of the browser in front. A hook reports that the title or the address changed,
//! and a thread of its own reads the address, so that a slow browser holds up neither the mouse nor the tray.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use gesto_core::{BlockRules, Browser};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_VALUECHANGE, GetWindowThreadProcessId, OBJID_WINDOW,
    WINEVENT_OUTOFCONTEXT,
};

use crate::address_bar::AddressBar;
use crate::daemon::INPUT;
use crate::foreground_watch::GATE;
use crate::site_gate::Ticket;

/// Firefox describes its window only some time after the first question. So a missing address bar
/// is looked for again, this often and after this time.
const RETRIES: usize = 6;
const RETRY_AFTER: Duration = Duration::from_millis(500);
/// Shortest time between two readings, because a page can report changes without end.
const PAUSE: Duration = Duration::from_millis(100);
/// For how many windows the last state is kept.
const REMEMBERED: usize = 16;

thread_local! {
    /// The window that the page hook reports about. Thread-local, because the callback receives
    /// no user data. It runs on the thread that installed the hook.
    static FOLLOWED: RefCell<Option<Followed>> = const { RefCell::new(None) };
}

#[derive(Debug)]
struct Followed {
    reading: Reading,
    readings: Sender<Reading>,
}

/// One question for the reading thread.
#[derive(Clone, Debug)]
struct Reading {
    window: isize,
    app: String,
    browser: Browser,
    rules: Arc<BlockRules>,
    ticket: Ticket,
}

/// Reads the address of the browser in front whenever its page may have changed.
#[derive(Debug, Default)]
pub struct SiteWatch {
    hook: Option<PageHook>,
    /// The reading thread. It ends when this is dropped, and nobody waits for that.
    readings: Option<Sender<Reading>>,
}

impl SiteWatch {
    /// A watch without a hook and without a thread.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the address of `window` now and whenever its page may have changed. `ticket` is the
    /// question that the first answer belongs to.
    pub fn follow(
        &mut self,
        window: HWND,
        app: String,
        browser: Browser,
        rules: Arc<BlockRules>,
        ticket: Ticket,
    ) {
        let reading = Reading {
            window: window.0 as isize,
            app,
            browser,
            rules,
            ticket,
        };
        // Installed before the first reading, so that no change in between is lost.
        // SAFETY: The process id is not asked for. An invalid window yields 0.
        let thread = unsafe { GetWindowThreadProcessId(window, None) };
        if self.hook.as_ref().is_none_or(|hook| hook.thread != thread) {
            self.hook = None;
            self.hook = PageHook::install(thread);
        }
        if self.hook.is_none() {
            // Without the hook no later change would lift a block, so nothing is read.
            self.stop();
            return;
        }
        // A thread that has ended is replaced.
        let readings = self
            .readings
            .take()
            .filter(|readings| readings.send(reading.clone()).is_ok())
            .or_else(|| {
                let readings = start_reading()?;
                readings.send(reading.clone()).ok()?;
                Some(readings)
            });
        let Some(readings) = readings else {
            // Without the thread gestures stay on.
            self.stop();
            return;
        };
        self.readings = Some(readings.clone());
        FOLLOWED.set(Some(Followed { reading, readings }));
    }

    /// Removes the hook. The thread stays, waits and costs nothing.
    pub fn stop(&mut self) {
        // At the end of the thread the other value may be gone already.
        let _ = FOLLOWED.try_with(|followed| followed.replace(None));
        self.hook = None;
    }

    /// Whether the hook is installed.
    pub fn is_installed(&self) -> bool {
        self.hook.is_some()
    }
}

impl Drop for SiteWatch {
    /// Also lets go of the sender that the hook uses, so that the reading thread ends.
    fn drop(&mut self) {
        self.stop();
    }
}

/// The hook for changed titles and addresses in the windows of one thread.
#[derive(Debug)]
struct PageHook {
    hook: HWINEVENTHOOK,
    thread: u32,
}

impl PageHook {
    /// `None` for no thread, which would mean all of them, or if Windows refuses.
    fn install(thread: u32) -> Option<Self> {
        if thread == 0 {
            return None;
        }
        // SAFETY: The callback is a plain function that lives for the whole program.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_NAMECHANGE,
                EVENT_OBJECT_VALUECHANGE,
                None,
                Some(on_change),
                0,
                thread,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        (!hook.is_invalid()).then_some(Self { hook, thread })
    }
}

impl Drop for PageHook {
    fn drop(&mut self) {
        // SAFETY: The hook was installed by `install` and is removed only here.
        let _ = unsafe { UnhookWinEvent(self.hook) };
    }
}

/// Runs for every changed name or value in the browser. Two tabs can have the same title, and then
/// only the value of the address bar changes.
unsafe extern "system" fn on_change(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    let is_title = event == EVENT_OBJECT_NAMECHANGE && object == OBJID_WINDOW.0 && child == 0;
    if !is_title && event != EVENT_OBJECT_VALUECHANGE {
        return;
    }
    FOLLOWED.with_borrow(|followed| {
        if let Some(followed) = followed
            && followed.reading.window == window.0 as isize
        {
            // If the thread has ended, gestures keep their state until the next window.
            let _ = followed.readings.send(followed.reading.clone());
        }
    });
}

fn start_reading() -> Option<Sender<Reading>> {
    let (readings, received) = mpsc::channel();
    thread::Builder::new()
        .name("address bar".to_owned())
        .spawn(move || {
            // SAFETY: Takes a constant. Ended below on the same thread.
            if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok() {
                // Its objects are gone when it returns.
                read_all(&received);
                // SAFETY: Belongs to the successful call above.
                unsafe { CoUninitialize() };
            }
        })
        .ok()?;
    Some(readings)
}

/// Answers questions until nobody can ask any more. Only the newest one counts.
fn read_all(received: &Receiver<Reading>) {
    let Ok(mut bar) = AddressBar::new() else {
        return;
    };
    let mut states = States::default();
    let mut rules_seen = None;
    let mut current = None;
    let mut failures = 0;
    let mut next = received.recv().ok();
    while let Some(reading) = next.take() {
        // What was remembered is only true for the rules it was found under.
        states.follow_rules(&mut rules_seen, &reading.rules);
        if current != Some(reading.ticket) {
            current = Some(reading.ticket);
            failures = 0;
        }
        let window = HWND(reading.window as *mut c_void);
        let address = bar.read(window, reading.browser);
        let is_found = address.is_some();
        // Without an address gestures are on, but the state of the window is not forgotten.
        let blocked = address.is_some_and(|address| {
            let before = states.of(reading.window);
            let blocked = reading.rules.blocks(&reading.app, &address, before);
            states.remember(reading.window, blocked);
            blocked
        });
        let counts = GATE.settle(&INPUT, reading.ticket, blocked);
        failures = if is_found { 0 } else { failures + 1 };
        let pause = if is_found { PAUSE } else { RETRY_AFTER };
        next = match newest_after(received, reading.ticket, pause) {
            Ok(Some(newer)) => Some(newer),
            // Only for the window that is still in front. Another window has its own questions.
            Ok(None) if counts && !is_found && failures <= RETRIES => Some(reading),
            Ok(None) => received.recv().ok(),
            Err(_) => None,
        };
    }
}

/// The newest question that comes in during `pause`. Another window ends the wait at once.
fn newest_after(
    received: &Receiver<Reading>,
    current: Ticket,
    pause: Duration,
) -> Result<Option<Reading>, RecvTimeoutError> {
    let end = Instant::now() + pause;
    let mut newest = None;
    loop {
        match received.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(newer) => {
                let is_other_window = newer.ticket != current;
                newest = Some(newer);
                if is_other_window {
                    return Ok(newest);
                }
            }
            Err(RecvTimeoutError::Timeout) => return Ok(newest),
            Err(error) => return Err(error),
        }
    }
}

/// Whether gestures were off in the last few windows. No addresses.
#[derive(Debug, Default)]
struct States(Vec<(isize, bool)>);

impl States {
    /// Whether gestures were off in `window` the last time, `None` if that is not known.
    fn of(&self, window: isize) -> Option<bool> {
        self.0
            .iter()
            .find(|(known, _)| *known == window)
            .map(|(_, blocked)| *blocked)
    }

    /// Forgets everything when the rules differ from the ones of the last question. Compared by
    /// value, because each load of the settings builds new rules.
    fn follow_rules(&mut self, last: &mut Option<Arc<BlockRules>>, rules: &Arc<BlockRules>) {
        if last.as_deref() != Some(rules.as_ref()) {
            self.0.clear();
            *last = Some(Arc::clone(rules));
        }
    }

    fn remember(&mut self, window: isize, blocked: bool) {
        self.0.retain(|(known, _)| *known != window);
        if self.0.len() == REMEMBERED {
            self.0.remove(0);
        }
        self.0.push((window, blocked));
    }
}

#[cfg(test)]
mod tests {
    use gesto_core::BlockedSite;

    use super::*;
    use crate::input_queue::InputQueue;
    use crate::site_gate::SiteGate;

    #[test]
    fn a_new_watch_has_no_hook_and_stopping_it_does_nothing() {
        let mut watch = SiteWatch::new();
        assert!(!watch.is_installed());

        watch.stop();

        assert!(!watch.is_installed());
        assert!(watch.readings.is_none());
    }

    #[test]
    fn a_window_that_is_gone_gets_no_hook() {
        let mut watch = SiteWatch::new();
        let ticket = SiteGate::new().enter(&InputQueue::new(), false);

        watch.follow(
            HWND::default(),
            "chrome.exe".to_owned(),
            Browser::Chromium,
            Arc::default(),
            ticket,
        );

        assert!(!watch.is_installed());
    }

    #[test]
    fn the_state_of_each_window_is_kept_for_a_while() {
        let mut states = States::default();
        states.remember(1, true);
        states.remember(2, false);
        assert_eq!(states.of(1), Some(true));
        assert_eq!(states.of(2), Some(false));
        assert_eq!(states.of(3), None);

        states.remember(1, false);
        assert_eq!(states.of(1), Some(false));

        states.remember(1, true);
        for window in 10..10 + REMEMBERED as isize {
            states.remember(window, false);
        }
        assert_eq!(states.of(1), None);
        assert_eq!(states.0.len(), REMEMBERED);
    }

    #[test]
    fn new_rules_forget_what_was_remembered() {
        let rules = Arc::new(BlockRules::new(
            Vec::new(),
            vec![BlockedSite::parse("figma.com").expect("an address")],
        ));
        let mut states = States::default();
        let mut last = None;
        states.follow_rules(&mut last, &rules);
        states.remember(1, true);

        // The same rules in a new Arc keep the state.
        states.follow_rules(&mut last, &Arc::new((*rules).clone()));
        assert_eq!(states.of(1), Some(true));

        // Other rules forget it.
        states.follow_rules(&mut last, &Arc::new(BlockRules::default()));
        assert_eq!(states.of(1), None);
    }
}
