//! Asks a settings window that is already open to show a certain place. Each place has an event
//! that only programs of the same Windows session know.

use std::io;
use std::sync::mpsc;
use std::thread;

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
};
use windows::core::{HSTRING, Result};

use crate::start_page::StartPage;

/// Begin of the names of the events. The argument of the place follows.
const PREFIX: &str = "Local\\Gesto.Settings.Page";

/// Calls `asked` for every request, on a thread that lives as long as the program.
pub fn listen(asked: impl Fn(StartPage) + Send + 'static) -> io::Result<()> {
    listen_to(PREFIX.to_owned(), asked)
}

/// Asks the open window for `page`. `false` if no window listens, or for the first page, which
/// needs no request.
pub fn send(page: StartPage) -> bool {
    send_to(PREFIX, page)
}

fn name(prefix: &str, page: StartPage) -> Option<HSTRING> {
    page.argument()
        .map(|argument| HSTRING::from(format!("{prefix}{argument}")))
}

fn send_to(prefix: &str, page: StartPage) -> bool {
    let Some(name) = name(prefix, page) else {
        return false;
    };
    // SAFETY: The name is zero-terminated and outlives the call.
    let Ok(event) = (unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &name) }).map(Event) else {
        return false;
    };
    // SAFETY: The event is open and may be set.
    unsafe { SetEvent(event.0) }.is_ok()
}

fn listen_to(prefix: String, asked: impl Fn(StartPage) + Send + 'static) -> io::Result<()> {
    let (started, outcome) = mpsc::channel();
    thread::Builder::new()
        .name("page requests".to_owned())
        .spawn(move || {
            let (pages, names): (Vec<StartPage>, Vec<HSTRING>) = StartPage::ALL
                .into_iter()
                .filter_map(|page| Some((page, name(&prefix, page)?)))
                .unzip();
            // Created here, because a handle cannot be passed to another thread.
            let events: Result<Vec<Event>> = names.iter().map(Event::create).collect();
            let events = match events {
                Ok(events) => events,
                Err(error) => {
                    let _ = started.send(Err(io::Error::other(error)));
                    return;
                }
            };
            let _ = started.send(Ok(()));
            let handles: Vec<HANDLE> = events.iter().map(|event| event.0).collect();
            loop {
                // SAFETY: The events stay open as long as `events` lives.
                let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                let index = woken.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
                let Some(page) = pages.get(index) else {
                    return;
                };
                asked(*page);
            }
        })?;
    outcome.recv().map_err(io::Error::other)?
}

/// An event that resets itself once a wait has seen it.
struct Event(HANDLE);

impl Event {
    fn create(name: &HSTRING) -> Result<Self> {
        // SAFETY: The name is zero-terminated and outlives the call.
        unsafe { CreateEventW(None, false, false, name) }.map(Self)
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: The handle was opened by us and is closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// Names of its own, so that an open settings window is not in the way.
    fn prefix(test: &str) -> String {
        format!("Local\\Gesto.Test.Page.{test}.{}", std::process::id())
    }

    #[test]
    fn every_request_arrives() {
        let prefix = prefix("arrives");
        let (sender, pages) = mpsc::channel();
        listen_to(prefix.clone(), move |page| {
            let _ = sender.send(page);
        })
        .expect("the events are created");

        for _ in 0..2 {
            assert!(send_to(&prefix, StartPage::Update));
            assert_eq!(
                pages.recv_timeout(Duration::from_secs(5)),
                Ok(StartPage::Update)
            );
        }
        assert!(!send_to(&prefix, StartPage::Settings));
    }

    #[test]
    fn without_a_window_nobody_is_asked() {
        assert!(!send_to(&prefix("nobody"), StartPage::Update));
    }
}
