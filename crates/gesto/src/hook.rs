//! The low-level mouse hook. Windows waits for it on every mouse event, so it only hands the event
//! to an [`InputQueue`].

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, SetWindowsHookExW,
    UnhookWindowsHookEx, WH_MOUSE_LL, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP,
};
use windows::core::{Error, Result};

use crate::daemon::INPUT;
use crate::input_queue::{InputQueue, Phase, RawEvent, Verdict};

/// Decides about one mouse message. Injected events always pass, which rules out loops with the
/// clicks Gesto replays itself.
pub fn on_mouse(queue: &InputQueue, message: u32, info: &MSLLHOOKSTRUCT) -> Verdict {
    if info.flags & LLMHF_INJECTED != 0 {
        return Verdict::Pass;
    }
    let phase = match message {
        WM_MOUSEMOVE => Phase::Move,
        WM_RBUTTONDOWN => Phase::Down,
        WM_RBUTTONUP => Phase::Up,
        _ => return Verdict::Pass,
    };
    queue.offer(RawEvent {
        phase,
        x: info.pt.x,
        y: info.pt.y,
    })
}

/// Installs the hook on the calling thread and processes messages until the thread is asked to
/// quit. Mouse events go to [`INPUT`].
pub fn run_message_loop() -> Result<()> {
    // SAFETY: Has no preconditions and returns a pseudo handle that need not be closed.
    let thread = unsafe { GetCurrentThread() };
    // SAFETY: The pseudo handle is always valid on its own thread.
    unsafe { SetThreadPriority(thread, THREAD_PRIORITY_HIGHEST) }?;
    // SAFETY: Without a name it returns the handle of the running program, which stays loaded.
    let module = unsafe { GetModuleHandleW(None) }?;
    // SAFETY: `mouse_hook` has the signature of a mouse hook and lives as long as the program.
    let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), Some(module.into()), 0) }?;

    let result = process_messages();

    // SAFETY: The hook was installed above and is removed only here.
    let removed = unsafe { UnhookWindowsHookEx(hook) };
    result.and(removed)
}

/// Windows calls the hook while this thread waits for messages. No message needs a reaction.
fn process_messages() -> Result<()> {
    let mut message = MSG::default();
    loop {
        // SAFETY: The pointer refers to a live local variable.
        let received = unsafe { GetMessageW(&mut message, None, 0, 0) };
        match received.0 {
            0 => return Ok(()),
            -1 => return Err(Error::from_thread()),
            _ => {}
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

    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL};

    use super::*;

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
            expected.map(|(phase, x, y)| RawEvent { phase, x, y })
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
}
