//! The low-level mouse hook. Windows waits for it on every mouse event, so it only hands the event
//! to an [`InputQueue`].

use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{E_FAIL, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HHOOK, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE,
    PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_APP,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};
use windows::core::{Error, Result};

use crate::daemon::INPUT;
use gesto_core::TriggerButton;

use crate::input_queue::{InputQueue, MouseEvent, Verdict};
use crate::modifiers::HeldModifiers;

/// Decides about one mouse message. Injected events always pass, which rules out loops with the
/// clicks Gesto replays itself.
pub fn on_mouse(queue: &InputQueue, message: u32, info: &MSLLHOOKSTRUCT) -> Verdict {
    on_mouse_with(queue, message, info, crate::keyboard::held_modifiers)
}

/// [`on_mouse`] with the modifier keys that are held given by `held`.
pub fn on_mouse_with(
    queue: &InputQueue,
    message: u32,
    info: &MSLLHOOKSTRUCT,
    held: impl FnOnce() -> HeldModifiers,
) -> Verdict {
    if info.flags & LLMHF_INJECTED != 0 {
        return Verdict::Pass;
    }
    let event = match message {
        WM_MOUSEMOVE => MouseEvent::Move,
        WM_LBUTTONDOWN => MouseEvent::Press(TriggerButton::Left),
        WM_LBUTTONUP => MouseEvent::Release(TriggerButton::Left),
        WM_RBUTTONDOWN => MouseEvent::Press(TriggerButton::Right),
        WM_RBUTTONUP => MouseEvent::Release(TriggerButton::Right),
        WM_MBUTTONDOWN => MouseEvent::Press(TriggerButton::Middle),
        WM_MBUTTONUP => MouseEvent::Release(TriggerButton::Middle),
        WM_XBUTTONDOWN | WM_XBUTTONUP => {
            // The side button is in the high word of `mouseData`: 1 for the first, 2 for the second.
            let button = match (info.mouseData >> 16) & 0xFFFF {
                1 => TriggerButton::X1,
                2 => TriggerButton::X2,
                _ => return Verdict::Pass,
            };
            if message == WM_XBUTTONDOWN {
                MouseEvent::Press(button)
            } else {
                MouseEvent::Release(button)
            }
        }
        _ => return Verdict::Pass,
    };
    queue.offer(event, info.pt.x, info.pt.y, held)
}

/// Tells the hook thread to remove the hook and end.
const STOP: u32 = WM_APP;

/// The installed hook. It runs on a thread of its own, so that nothing else can hold up mouse
/// events, and hands them to [`INPUT`]. Dropping it removes the hook.
#[derive(Debug)]
pub struct MouseHook {
    thread: u32,
    handle: Option<JoinHandle<()>>,
}

impl MouseHook {
    /// Starts the hook thread and returns once the hook is in place.
    pub fn install() -> Result<Self> {
        let (ready, started) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("hook".to_owned())
            .spawn(move || run(&ready))?;
        // The channel only closes without an answer if the thread is gone.
        let thread = started.recv().map_err(|_| Error::from(E_FAIL))??;
        Ok(Self {
            thread,
            handle: Some(handle),
        })
    }
}

impl Drop for MouseHook {
    /// Removes the hook and waits until it is gone.
    fn drop(&mut self) {
        // SAFETY: Takes plain values and touches no memory. The open join handle keeps the ID from
        // being given to another thread.
        let posted = unsafe { PostThreadMessageW(self.thread, STOP, WPARAM(0), LPARAM(0)) };
        // A thread that did not get the message would be waited for in vain.
        if posted.is_ok()
            && let Some(handle) = self.handle.take()
        {
            // The hook thread does not panic.
            let _ = handle.join();
        }
    }
}

/// The hook thread: installs the hook, reports its own ID or the failure, and removes the hook
/// when it is asked to stop.
fn run(ready: &Sender<Result<u32>>) {
    let mut message = MSG::default();
    // Creates the message queue, so that no request to stop can get lost.
    // SAFETY: The pointer refers to a live local variable.
    let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
    let hook = match set_hook() {
        Ok(hook) => hook,
        Err(error) => {
            // `install` is waiting for it.
            let _ = ready.send(Err(error));
            return;
        }
    };
    // SAFETY: Has no preconditions.
    let thread = unsafe { GetCurrentThreadId() };
    if ready.send(Ok(thread)).is_ok() {
        process_messages();
    }

    // SAFETY: The hook was installed above and is removed only here. A failure leaves nothing to
    // do, because Windows removes the hooks of a thread that ends.
    let _ = unsafe { UnhookWindowsHookEx(hook) };
    // No release arrives any more, so an open stroke must not wait for one.
    INPUT.abort();
}

fn set_hook() -> Result<HHOOK> {
    // SAFETY: Has no preconditions and returns a pseudo handle that need not be closed.
    let thread = unsafe { GetCurrentThread() };
    // SAFETY: The pseudo handle is always valid on its own thread.
    unsafe { SetThreadPriority(thread, THREAD_PRIORITY_HIGHEST) }?;
    // SAFETY: Without a name it returns the handle of the running program, which stays loaded.
    let module = unsafe { GetModuleHandleW(None) }?;
    // SAFETY: `mouse_hook` has the signature of a mouse hook and lives as long as the program.
    unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), Some(module.into()), 0) }
}

/// Windows calls the hook while this thread waits for messages. Only the request to stop needs a
/// reaction.
fn process_messages() {
    let mut message = MSG::default();
    loop {
        // SAFETY: The pointer refers to a live local variable.
        let received = unsafe { GetMessageW(&mut message, None, 0, 0) };
        // 0 asks the thread to quit, -1 is an error.
        if received.0 <= 0 || message.message == STOP {
            return;
        }
    }
}

/// # Safety
///
/// Only Windows may call this, as a `WH_MOUSE_LL` hook.
unsafe extern "system" fn mouse_hook(code: i32, message: WPARAM, info: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: For a code that is not negative, Windows passes a pointer to this structure
        // that is valid during the call.
        let info = unsafe { &*(info.0 as *const MSLLHOOKSTRUCT) };
        if on_mouse(&INPUT, message.0 as u32, info) == Verdict::Swallow {
            return LRESULT(1);
        }
    }
    // SAFETY: Passes on the unchanged arguments; the hook handle is ignored.
    unsafe { CallNextHookEx(None, code, message, info) }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{POINT, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{OpenThread, THREAD_SYNCHRONIZE, WaitForSingleObject};
    use windows::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL};
    use windows::core::Owned;

    use super::*;
    use crate::input_queue::{Phase, RawEvent};
    use gesto_core::TriggerModifiers;

    fn at(x: i32, y: i32) -> MSLLHOOKSTRUCT {
        MSLLHOOKSTRUCT {
            pt: POINT { x, y },
            ..MSLLHOOKSTRUCT::default()
        }
    }

    fn injected(x: i32, y: i32) -> MSLLHOOKSTRUCT {
        MSLLHOOKSTRUCT {
            flags: LLMHF_INJECTED,
            ..at(x, y)
        }
    }

    fn attached_queue() -> InputQueue {
        let queue = InputQueue::new();
        queue.attach(thread::current());
        queue
    }

    fn drained(queue: &InputQueue) -> Vec<RawEvent> {
        let mut events = Vec::new();
        queue.drain(|event| events.push(event));
        events
    }

    #[test]
    fn right_button_stroke_is_queued_with_its_positions() {
        let queue = attached_queue();

        assert_eq!(
            on_mouse(&queue, WM_RBUTTONDOWN, &at(-5, 6)),
            Verdict::Swallow
        );
        assert_eq!(on_mouse(&queue, WM_MOUSEMOVE, &at(7, 8)), Verdict::Pass);
        assert_eq!(on_mouse(&queue, WM_RBUTTONUP, &at(9, 10)), Verdict::Swallow);

        let expected = [
            (Phase::Down, -5, 6),
            (Phase::Move, 7, 8),
            (Phase::Up, 9, 10),
        ];
        assert_eq!(
            drained(&queue),
            expected.map(|(phase, x, y)| RawEvent {
                phase,
                button: TriggerButton::Right,
                modifiers: TriggerModifiers::default(),
                x,
                y,
            })
        );
    }

    #[test]
    fn injected_events_pass_and_are_not_queued() {
        let queue = attached_queue();

        for message in [WM_RBUTTONDOWN, WM_MOUSEMOVE, WM_RBUTTONUP] {
            assert_eq!(on_mouse(&queue, message, &injected(1, 2)), Verdict::Pass);
        }

        assert_eq!(drained(&queue), []);
    }

    #[test]
    fn injected_release_does_not_end_a_real_stroke() {
        let queue = attached_queue();
        on_mouse(&queue, WM_RBUTTONDOWN, &at(0, 0));

        assert_eq!(
            on_mouse(&queue, WM_RBUTTONUP, &injected(0, 0)),
            Verdict::Pass
        );
        assert_eq!(on_mouse(&queue, WM_RBUTTONUP, &at(0, 0)), Verdict::Swallow);
    }

    #[test]
    fn left_button_and_wheel_pass_even_during_a_stroke() {
        let queue = attached_queue();
        on_mouse(&queue, WM_RBUTTONDOWN, &at(0, 0));

        for message in [WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL] {
            assert_eq!(on_mouse(&queue, message, &at(1, 2)), Verdict::Pass);
        }

        assert_eq!(drained(&queue).len(), 1);
    }

    /// Windows removes the hook of a thread that has ended.
    #[test]
    fn removing_the_hook_ends_its_thread_and_it_can_be_installed_again() {
        for _ in 0..2 {
            let hook = MouseHook::install().expect("the hook installs");
            // SAFETY: Takes plain values.
            let thread = unsafe { OpenThread(THREAD_SYNCHRONIZE, false, hook.thread) }
                .expect("the hook thread runs");
            // SAFETY: The handle was just opened and has no other owner.
            let thread = unsafe { Owned::new(thread) };

            drop(hook);

            // SAFETY: The handle is open.
            assert_eq!(unsafe { WaitForSingleObject(*thread, 0) }, WAIT_OBJECT_0);
        }
    }

    #[test]
    fn hook_stays_below_one_millisecond() {
        const EVENTS: usize = 100_000;
        const STROKE_LENGTH: usize = 100;

        let queue = Arc::new(InputQueue::new());
        let is_done = Arc::new(AtomicBool::new(false));
        let received = Arc::new(AtomicUsize::new(0));
        let consumer = thread::spawn({
            let queue = Arc::clone(&queue);
            let is_done = Arc::clone(&is_done);
            let received = Arc::clone(&received);
            move || {
                while !is_done.load(Ordering::Acquire) {
                    queue.drain(|event| {
                        std::hint::black_box(event);
                        received.fetch_add(1, Ordering::Release);
                    });
                    thread::park();
                }
            }
        });
        queue.attach(consumer.thread().clone());

        let mut durations: Vec<Duration> = (0..EVENTS)
            .map(|index| {
                let message = match index % STROKE_LENGTH {
                    0 => WM_RBUTTONDOWN,
                    99 => WM_RBUTTONUP,
                    _ => WM_MOUSEMOVE,
                };
                let info = at(index as i32, 0);
                let start = Instant::now();
                on_mouse(&queue, message, &info);
                let duration = start.elapsed();
                // Between strokes, so that the ring never fills and every event takes the whole path.
                if message == WM_RBUTTONUP {
                    let waiting = Instant::now();
                    while received.load(Ordering::Acquire) <= index {
                        assert!(
                            waiting.elapsed() < Duration::from_secs(20),
                            "consumer stalled"
                        );
                        thread::yield_now();
                    }
                }
                duration
            })
            .collect();
        is_done.store(true, Ordering::Release);
        consumer.thread().unpark();
        consumer.join().expect("the consumer does not panic");

        durations.sort_unstable();
        let p99 = durations[EVENTS * 99 / 100];
        assert!(p99 < Duration::from_millis(1), "p99 is {p99:?}");
    }

    #[test]
    fn a_press_that_reads_the_held_keys_stays_below_one_millisecond() {
        const EVENTS: usize = 10_000;

        let queue = attached_queue();
        let alt = gesto_core::TriggerModifiers {
            control: false,
            shift: false,
            alt: true,
        };
        queue.set_trigger(gesto_core::Trigger::new(TriggerButton::Left, alt).unwrap());
        // No key is held, so every press passes after the keys have been read.
        let mut durations: Vec<Duration> = (0..EVENTS)
            .map(|_| {
                let start = Instant::now();
                on_mouse(&queue, WM_LBUTTONDOWN, &at(0, 0));
                start.elapsed()
            })
            .collect();

        durations.sort_unstable();
        let p99 = durations[EVENTS * 99 / 100];
        assert!(p99 < Duration::from_millis(1), "p99 is {p99:?}");
    }

    #[test]
    fn side_buttons_are_read_from_mouse_data_and_swallowed_only_as_the_trigger() {
        let queue = attached_queue();
        queue.set_trigger(gesto_core::Trigger::new(TriggerButton::X1, Default::default()).unwrap());
        let first = MSLLHOOKSTRUCT {
            mouseData: 1 << 16,
            ..at(0, 0)
        };
        let second = MSLLHOOKSTRUCT {
            mouseData: 2 << 16,
            ..at(0, 0)
        };

        assert_eq!(on_mouse(&queue, WM_XBUTTONDOWN, &first), Verdict::Swallow);
        assert_eq!(on_mouse(&queue, WM_XBUTTONUP, &first), Verdict::Swallow);
        assert_eq!(on_mouse(&queue, WM_XBUTTONDOWN, &second), Verdict::Pass);
        assert_eq!(on_mouse(&queue, WM_XBUTTONUP, &second), Verdict::Pass);
    }

    #[test]
    fn a_press_with_the_trigger_modifier_is_swallowed_only_when_exactly_those_keys_are_held() {
        let queue = attached_queue();
        let alt = gesto_core::TriggerModifiers {
            control: false,
            shift: false,
            alt: true,
        };
        queue.set_trigger(gesto_core::Trigger::new(TriggerButton::Left, alt).unwrap());
        let info = at(0, 0);
        let only_alt = HeldModifiers {
            alt: true,
            ..HeldModifiers::default()
        };

        assert_eq!(
            on_mouse_with(&queue, WM_LBUTTONDOWN, &info, || only_alt),
            Verdict::Swallow
        );
        assert_eq!(
            on_mouse_with(&queue, WM_LBUTTONUP, &info, || only_alt),
            Verdict::Swallow
        );
        assert_eq!(
            on_mouse_with(&queue, WM_LBUTTONDOWN, &info, HeldModifiers::default),
            Verdict::Pass
        );
    }
}
